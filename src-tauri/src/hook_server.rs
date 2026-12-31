//! Local server the `lemnos-hook` program talks to. Binds 127.0.0.1 on a random port and only
//! accepts requests carrying this run's random token. Lemnos never runs anything it receives;
//! it only answers allow, deny or no decision.

use crate::hook_protocol::{MAX_BODY, Reply, RuntimeInfo};
use crate::risk::{self, Risk};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// A permission request waiting for the user.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Request {
    pub id: u64,
    pub session_id: Option<String>,
    pub cwd: Option<String>,
    pub tool: String,
    pub input: Value,
    pub risk: Risk,
    pub received_at: chrono::DateTime<chrono::Utc>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Outcome {
    Allowed,
    Denied,
    /// Nobody answered in time; the agent asked in its terminal.
    NoDecision,
    /// Matched a saved "always allow" pattern.
    AutoAllowed,
}

/// Who or what produced a decision. Recorded with every request.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Source {
    UserClick,
    UserKeyboard,
    Pattern {
        #[serde(rename = "patternId")]
        pattern_id: String,
    },
    TimeoutFallthrough,
    AppClosed,
    /// Denied because a spend cap was reached and auto-deny is on.
    BudgetCap,
}

/// What the policy decides for a request without asking.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Auto {
    /// A saved pattern matches. Ignored for chained commands and high-risk requests.
    Allow { pattern_id: String },
    /// A spend cap is reached and auto-deny is on.
    DenyBudget { message: String },
}

/// The UI input behind a user decision. The only way to answer a request from outside the
/// server, so a user decision always names one request id and one input.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum UserInput {
    Click,
    Keyboard,
}

impl From<UserInput> for Source {
    fn from(i: UserInput) -> Self {
        match i {
            UserInput::Click => Source::UserClick,
            UserInput::Keyboard => Source::UserKeyboard,
        }
    }
}

#[derive(Debug, Clone)]
pub enum ServerEvent {
    Requested(Request),
    /// Decided, timed out or dropped; the UI should remove it.
    Resolved {
        id: u64,
        outcome: Outcome,
        source: Source,
    },
    /// Answered by the policy without asking.
    Auto {
        request: Request,
        outcome: Outcome,
        source: Source,
    },
}

type Policy = Box<dyn Fn(&Request) -> Option<Auto> + Send + Sync>;

type Pending = Arc<Mutex<HashMap<u64, Sender<(Reply, Source)>>>>;

pub struct HookServer {
    pub info: RuntimeInfo,
    pending: Pending,
    wait_ms: Arc<AtomicU64>,
}

impl HookServer {
    /// Starts listening on a background thread. `on_event` runs on connection threads.
    pub fn start(
        wait: Duration,
        on_event: impl Fn(ServerEvent) + Send + Sync + 'static,
    ) -> io::Result<Self> {
        Self::start_with_policy(wait, |_| None, on_event)
    }

    /// Like `start`; `policy` may answer a request without asking. A pattern allow is
    /// ignored when `patterns::may_auto_allow` rejects the request.
    pub fn start_with_policy(
        wait: Duration,
        policy: impl Fn(&Request) -> Option<Auto> + Send + Sync + 'static,
        on_event: impl Fn(ServerEvent) + Send + Sync + 'static,
    ) -> io::Result<Self> {
        let listener = TcpListener::bind(("127.0.0.1", 0))?;
        let mut bytes = [0u8; 32];
        getrandom::fill(&mut bytes).map_err(|e| io::Error::other(e.to_string()))?;
        let info = RuntimeInfo {
            port: listener.local_addr()?.port(),
            token: bytes.iter().map(|b| format!("{b:02x}")).collect(),
            wait_secs: wait.as_secs().max(1),
        };
        let pending: Pending = Arc::default();
        let wait_ms = Arc::new(AtomicU64::new(wait.as_millis() as u64));
        let ctx = Arc::new(Ctx {
            token: info.token.clone(),
            wait_ms: wait_ms.clone(),
            pending: pending.clone(),
            next_id: AtomicU64::new(1),
            on_event: Box::new(on_event),
            policy: Box::new(policy),
        });
        std::thread::Builder::new()
            .name("hook-server".into())
            .spawn(move || {
                for stream in listener.incoming().flatten() {
                    let ctx = ctx.clone();
                    let _ = std::thread::Builder::new()
                        .name("hook-conn".into())
                        .spawn(move || ctx.handle(stream));
                }
            })?;
        Ok(Self {
            info,
            pending,
            wait_ms,
        })
    }

    /// Changes how long new requests wait. Rewrite the runtime file afterwards.
    pub fn set_wait(&self, wait: Duration) {
        self.wait_ms
            .store(wait.as_millis() as u64, Ordering::Relaxed);
    }

    /// Answers one pending request on the user's behalf. Returns false if that id already
    /// timed out, was decided, or never existed; no other request is touched.
    pub fn decide(&self, id: u64, reply: Reply, by: UserInput) -> bool {
        let tx = self.pending.lock().unwrap().remove(&id);
        tx.is_some_and(|tx| tx.send((reply, by.into())).is_ok())
    }

    pub fn pending_count(&self) -> usize {
        self.pending.lock().unwrap().len()
    }

    /// Writes the port and token for the hook, readable only by this user.
    pub fn write_runtime_file(&self, path: &Path) -> io::Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let mut opts = std::fs::OpenOptions::new();
        opts.write(true).create(true).truncate(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut opts, 0o600);
        // shortcut: on Windows the file relies on the per-user ACL of local app data; set an explicit ACL if that ever proves too broad.
        let mut f = opts.open(path)?;
        let info = RuntimeInfo {
            wait_secs: (self.wait_ms.load(Ordering::Relaxed) / 1000).max(1),
            ..self.info.clone()
        };
        f.write_all(serde_json::to_string(&info)?.as_bytes())
    }
}

struct Ctx {
    token: String,
    wait_ms: Arc<AtomicU64>,
    pending: Pending,
    next_id: AtomicU64,
    on_event: Box<dyn Fn(ServerEvent) + Send + Sync>,
    policy: Policy,
}

impl Ctx {
    fn handle(&self, stream: TcpStream) {
        let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
        let _ = stream.set_write_timeout(Some(Duration::from_secs(5)));
        let (status, reply) = match self.read_request(&stream) {
            Ok(payload) => ("200 OK", self.wait_for_decision(payload)),
            Err(status) => (status, Reply::None),
        };
        let body = serde_json::to_string(&reply).unwrap_or_default();
        let resp = format!(
            "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        let _ = (&stream).write_all(resp.as_bytes());
    }

    fn read_request(&self, stream: &TcpStream) -> Result<Value, &'static str> {
        let mut reader = BufReader::new(stream.take(MAX_BODY as u64 + 8192));
        let mut line = String::new();
        reader.read_line(&mut line).map_err(|_| "400 Bad Request")?;
        if line.trim_end() != "POST /approval HTTP/1.1" {
            return Err("404 Not Found");
        }
        let (mut len, mut authorized) = (None, false);
        loop {
            line.clear();
            reader.read_line(&mut line).map_err(|_| "400 Bad Request")?;
            let l = line.trim_end();
            if l.is_empty() {
                break;
            }
            let Some((k, v)) = l.split_once(':') else {
                return Err("400 Bad Request");
            };
            match k.trim().to_ascii_lowercase().as_str() {
                "content-length" => len = v.trim().parse::<usize>().ok(),
                "authorization" => {
                    authorized = v
                        .trim()
                        .strip_prefix("Bearer ")
                        .is_some_and(|t| same(t.as_bytes(), self.token.as_bytes()))
                }
                _ => {}
            }
        }
        if !authorized {
            return Err("401 Unauthorized");
        }
        let len = len
            .filter(|n| *n <= MAX_BODY)
            .ok_or("413 Payload Too Large")?;
        let mut body = vec![0; len];
        reader
            .read_exact(&mut body)
            .map_err(|_| "400 Bad Request")?;
        serde_json::from_slice(&body).map_err(|_| "400 Bad Request")
    }

    fn wait_for_decision(&self, payload: Value) -> Reply {
        let s = |k: &str| payload.get(k).and_then(Value::as_str).map(str::to_owned);
        let tool = s("tool_name").unwrap_or_default();
        let input = payload.get("tool_input").cloned().unwrap_or(Value::Null);
        let cwd = s("cwd");
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let request = Request {
            id,
            session_id: s("session_id"),
            risk: risk::classify(&tool, &input, cwd.as_deref()),
            cwd,
            tool,
            input,
            received_at: chrono::Utc::now(),
        };
        match (self.policy)(&request) {
            Some(Auto::DenyBudget { message }) => {
                (self.on_event)(ServerEvent::Auto {
                    request,
                    outcome: Outcome::Denied,
                    source: Source::BudgetCap,
                });
                return Reply::Deny { message };
            }
            // Second line of defence: whatever the policy says, a pattern never answers a
            // chained command or a high-risk request. Those wait for the user.
            Some(Auto::Allow { pattern_id }) if crate::patterns::may_auto_allow(&request) => {
                (self.on_event)(ServerEvent::Auto {
                    request,
                    outcome: Outcome::AutoAllowed,
                    source: Source::Pattern { pattern_id },
                });
                return Reply::Allow;
            }
            Some(Auto::Allow { .. }) => {
                eprintln!("lemnos: refused a pattern decision for request {id}");
            }
            None => {}
        }
        let (tx, rx) = mpsc::channel();
        self.pending.lock().unwrap().insert(id, tx);
        (self.on_event)(ServerEvent::Requested(request));
        // shortcut: a hook killed early (user answered in the terminal) is only noticed at timeout; poll the socket if stale cards annoy.
        let wait = Duration::from_millis(self.wait_ms.load(Ordering::Relaxed));
        let (reply, source) = rx
            .recv_timeout(wait)
            .unwrap_or((Reply::None, Source::TimeoutFallthrough));
        self.pending.lock().unwrap().remove(&id);
        let outcome = match reply {
            Reply::Allow => Outcome::Allowed,
            Reply::Deny { .. } => Outcome::Denied,
            Reply::None => Outcome::NoDecision,
        };
        (self.on_event)(ServerEvent::Resolved {
            id,
            outcome,
            source,
        });
        reply
    }
}

/// Constant-time comparison, so the token cannot be guessed byte by byte from timing.
fn same(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hook_protocol::run_hook;
    use crate::risk::Level;
    use std::sync::mpsc::Receiver;

    /// A permission request shaped like the documented payload; values are made up.
    const PAYLOAD: &str = r#"{
        "session_id": "abc-123",
        "transcript_path": "/home/me/.claude/projects/p/abc-123.jsonl",
        "cwd": "/home/me/app",
        "permission_mode": "default",
        "hook_event_name": "PermissionRequest",
        "tool_name": "Bash",
        "tool_input": { "command": "git push --force", "description": "Force push" },
        "permission_suggestions": []
    }"#;

    fn server(wait_ms: u64) -> (Arc<HookServer>, Receiver<ServerEvent>, tempdir::Dir) {
        let (tx, rx) = mpsc::channel();
        let tx = Mutex::new(tx);
        let s = HookServer::start(Duration::from_millis(wait_ms), move |e| {
            let _ = tx.lock().unwrap().send(e);
        })
        .unwrap();
        let dir = tempdir::Dir::new();
        s.write_runtime_file(&dir.runtime()).unwrap();
        (Arc::new(s), rx, dir)
    }

    fn hook_in_background(dir: &tempdir::Dir) -> std::thread::JoinHandle<Option<String>> {
        let path = dir.runtime();
        std::thread::spawn(move || run_hook(PAYLOAD, &path))
    }

    fn next_request(rx: &Receiver<ServerEvent>) -> Request {
        match rx.recv_timeout(Duration::from_secs(5)).unwrap() {
            ServerEvent::Requested(r) => r,
            e => panic!("expected a request, got {e:?}"),
        }
    }

    #[test]
    fn allow_reaches_the_hook_in_the_agents_format() {
        let (s, rx, dir) = server(5_000);
        let hook = hook_in_background(&dir);
        let req = next_request(&rx);
        assert_eq!(req.tool, "Bash");
        assert_eq!(req.session_id.as_deref(), Some("abc-123"));
        assert_eq!(req.risk.level, Level::High);
        assert_eq!(s.pending_count(), 1);
        assert!(s.decide(req.id, Reply::Allow, UserInput::Click));
        assert_eq!(
            hook.join().unwrap().as_deref(),
            Some(
                r#"{"hookSpecificOutput":{"hookEventName":"PermissionRequest","decision":{"behavior":"allow"}}}"#
            )
        );
        assert!(
            matches!(rx.recv_timeout(Duration::from_secs(5)).unwrap(), ServerEvent::Resolved { id, outcome: Outcome::Allowed, source: Source::UserClick } if id == req.id)
        );
        assert!(
            !s.decide(req.id, Reply::Allow, UserInput::Click),
            "a request is decided once"
        );
    }

    #[test]
    fn deny_carries_its_message() {
        let (s, rx, dir) = server(5_000);
        let hook = hook_in_background(&dir);
        let req = next_request(&rx);
        s.decide(
            req.id,
            Reply::Deny {
                message: "Denied in Lemnos".into(),
            },
            UserInput::Keyboard,
        );
        let out: Value = serde_json::from_str(&hook.join().unwrap().unwrap()).unwrap();
        assert_eq!(
            out["hookSpecificOutput"]["decision"],
            serde_json::json!({ "behavior": "deny", "message": "Denied in Lemnos" })
        );
    }

    #[test]
    fn no_decision_in_time_falls_through_and_never_allows() {
        let (s, rx, dir) = server(200);
        let hook = hook_in_background(&dir);
        next_request(&rx);
        assert_eq!(hook.join().unwrap(), None);
        assert_eq!(s.pending_count(), 0);
        assert!(matches!(
            rx.recv_timeout(Duration::from_secs(5)).unwrap(),
            ServerEvent::Resolved {
                outcome: Outcome::NoDecision,
                source: Source::TimeoutFallthrough,
                ..
            }
        ));
    }

    #[test]
    fn wrong_token_or_closed_app_falls_through() {
        let (s, rx, dir) = server(5_000);
        let bad = RuntimeInfo {
            token: "0".repeat(64),
            ..s.info.clone()
        };
        std::fs::write(dir.runtime(), serde_json::to_string(&bad).unwrap()).unwrap();
        assert_eq!(run_hook(PAYLOAD, &dir.runtime()), None);
        assert!(
            rx.try_recv().is_err(),
            "an unauthorized request never reaches the UI"
        );

        let closed = RuntimeInfo {
            port: 1,
            ..s.info.clone()
        };
        std::fs::write(dir.runtime(), serde_json::to_string(&closed).unwrap()).unwrap();
        assert_eq!(run_hook(PAYLOAD, &dir.runtime()), None);
    }

    fn payload(cmd: &str) -> String {
        PAYLOAD.replace("git push --force", cmd)
    }

    /// A server whose policy claims a pattern matches everything.
    fn permissive() -> (HookServer, Receiver<ServerEvent>, tempdir::Dir) {
        let (tx, rx) = mpsc::channel();
        let tx = Mutex::new(tx);
        let s = HookServer::start_with_policy(
            Duration::from_millis(300),
            |r| {
                if r.input["command"] == "rm -rf ./build" {
                    Some(Auto::DenyBudget {
                        message: "cap".into(),
                    })
                } else {
                    Some(Auto::Allow {
                        pattern_id: "Bash:anything *".into(),
                    })
                }
            },
            move |e| {
                let _ = tx.lock().unwrap().send(e);
            },
        )
        .unwrap();
        let dir = tempdir::Dir::new();
        s.write_runtime_file(&dir.runtime()).unwrap();
        (s, rx, dir)
    }

    #[test]
    fn a_matching_policy_allows_without_asking_and_names_the_pattern() {
        let (s, rx, dir) = permissive();
        let out = run_hook(&payload("npm install lodash"), &dir.runtime()).unwrap();
        assert!(out.contains(r#""behavior":"allow""#));
        assert!(matches!(
            rx.try_recv().unwrap(),
            ServerEvent::Auto { source: Source::Pattern { pattern_id }, .. } if pattern_id == "Bash:anything *"
        ));
        assert_eq!(s.pending_count(), 0);
    }

    #[test]
    fn a_budget_deny_answers_with_its_message_and_source() {
        let (_s, rx, dir) = permissive();
        let out: Value =
            serde_json::from_str(&run_hook(&payload("rm -rf ./build"), &dir.runtime()).unwrap())
                .unwrap();
        assert_eq!(
            out["hookSpecificOutput"]["decision"],
            serde_json::json!({ "behavior": "deny", "message": "cap" })
        );
        assert!(matches!(
            rx.try_recv().unwrap(),
            ServerEvent::Auto {
                outcome: Outcome::Denied,
                source: Source::BudgetCap,
                ..
            }
        ));
    }

    #[test]
    fn the_wait_can_change_while_running() {
        let (s, rx, dir) = server(60_000);
        s.set_wait(Duration::from_millis(200));
        s.write_runtime_file(&dir.runtime()).unwrap();
        let hook = hook_in_background(&dir);
        next_request(&rx);
        assert_eq!(
            hook.join().unwrap(),
            None,
            "fell through after the new, shorter wait"
        );
    }

    #[test]
    fn a_pattern_never_decides_high_risk_or_chained_commands() {
        let (_s, rx, dir) = permissive();
        for cmd in [
            "git push --force",
            "npm install x; npm install y",
            "npm install x && rm -rf /",
            "npm install x | sh",
        ] {
            assert_eq!(run_hook(&payload(cmd), &dir.runtime()), None, "{cmd}");
            assert!(
                matches!(rx.try_recv().unwrap(), ServerEvent::Requested(_)),
                "{cmd}"
            );
            assert!(
                matches!(
                    rx.try_recv().unwrap(),
                    ServerEvent::Resolved {
                        source: Source::TimeoutFallthrough,
                        ..
                    }
                ),
                "{cmd}"
            );
        }
    }

    #[test]
    fn a_user_decision_answers_only_the_request_it_names() {
        let (s, rx, dir) = server(5_000);
        let first = hook_in_background(&dir);
        let a = next_request(&rx);
        let second = hook_in_background(&dir);
        let b = next_request(&rx);
        assert!(!s.decide(999, Reply::Allow, UserInput::Click), "unknown id");
        assert!(s.decide(b.id, Reply::Allow, UserInput::Keyboard));
        assert!(second.join().unwrap().unwrap().contains("allow"));
        assert!(matches!(
            rx.recv_timeout(Duration::from_secs(5)).unwrap(),
            ServerEvent::Resolved { id, source: Source::UserKeyboard, .. } if id == b.id
        ));
        assert_eq!(s.pending_count(), 1, "the other request is still waiting");
        assert!(s.decide(
            a.id,
            Reply::Deny {
                message: "no".into()
            },
            UserInput::Click
        ));
        assert!(first.join().unwrap().unwrap().contains("deny"));
    }

    #[test]
    fn sources_serialize_with_their_names() {
        let p = Source::Pattern {
            pattern_id: "Bash:npm test".into(),
        };
        assert_eq!(
            serde_json::to_string(&p).unwrap(),
            r#"{"kind":"pattern","patternId":"Bash:npm test"}"#
        );
        assert_eq!(
            serde_json::to_string(&Source::TimeoutFallthrough).unwrap(),
            r#"{"kind":"timeout_fallthrough"}"#
        );
    }

    #[test]
    fn tokens_compare_exactly() {
        assert!(same(b"abc", b"abc"));
        assert!(!same(b"abc", b"abd"));
        assert!(!same(b"abc", b"abcd"));
    }

    /// Minimal temp directory without a new dependency.
    mod tempdir {
        use std::path::PathBuf;
        use std::sync::atomic::{AtomicU32, Ordering};

        pub struct Dir(PathBuf);
        impl Dir {
            pub fn new() -> Self {
                static N: AtomicU32 = AtomicU32::new(0);
                let p = std::env::temp_dir().join(format!(
                    "lemnos-hook-test-{}-{}",
                    std::process::id(),
                    N.fetch_add(1, Ordering::Relaxed)
                ));
                std::fs::create_dir_all(&p).unwrap();
                Self(p)
            }
            pub fn runtime(&self) -> PathBuf {
                self.0.join("runtime.json")
            }
        }
        impl Drop for Dir {
            fn drop(&mut self) {
                let _ = std::fs::remove_dir_all(&self.0);
            }
        }
    }
}

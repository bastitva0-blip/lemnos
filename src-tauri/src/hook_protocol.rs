//! What the Lemnos app and the `lemnos-hook` program share: the runtime file and the hook's client side.
//!
//! The hook must never block an agent by mistake. Any failure (no app, wrong token, timeout,
//! bad input) produces no output, so the agent falls back to its own terminal prompt.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Written by the app on start; read by the hook to find it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RuntimeInfo {
    pub port: u16,
    pub token: String,
    /// How long the app holds a request open before letting the agent fall back.
    pub wait_secs: u64,
}

/// `<local app data>/lemnos/runtime.json`.
pub fn runtime_file() -> Option<PathBuf> {
    dirs::data_local_dir().map(|d| d.join("lemnos").join("runtime.json"))
}

/// The decision the app sends back to the hook.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "behavior", rename_all = "lowercase")]
pub enum Reply {
    Allow,
    Deny {
        message: String,
    },
    /// No decision: let the agent ask in its terminal.
    None,
}

/// Size limit for a request body, in bytes.
pub const MAX_BODY: usize = 1 << 20;

/// Runs one hook invocation: `stdin` is the agent's JSON payload. Returns what to print, if anything.
pub fn run_hook(stdin: &str, runtime: &Path) -> Option<String> {
    let payload: Value = serde_json::from_str(stdin).ok()?;
    let event = payload.get("hook_event_name")?.as_str()?;
    if event != "PermissionRequest" {
        return None;
    }
    let info: RuntimeInfo = serde_json::from_str(&std::fs::read_to_string(runtime).ok()?).ok()?;
    match request(&info, stdin)? {
        Reply::Allow => Some(output(json!({ "behavior": "allow" }))),
        Reply::Deny { message } => Some(output(json!({ "behavior": "deny", "message": message }))),
        Reply::None => None,
    }
}

fn output(decision: Value) -> String {
    json!({
        "hookSpecificOutput": { "hookEventName": "PermissionRequest", "decision": decision }
    })
    .to_string()
}

fn request(info: &RuntimeInfo, body: &str) -> Option<Reply> {
    let addr = SocketAddr::from(([127, 0, 0, 1], info.port));
    let mut stream = TcpStream::connect_timeout(&addr, Duration::from_secs(1)).ok()?;
    // A little longer than the app's own wait, so the app's "no decision" arrives first.
    let wait = Duration::from_secs(info.wait_secs.saturating_add(5));
    stream.set_read_timeout(Some(wait)).ok()?;
    stream
        .set_write_timeout(Some(Duration::from_secs(5)))
        .ok()?;
    let head = format!(
        "POST /approval HTTP/1.1\r\nHost: 127.0.0.1\r\nAuthorization: Bearer {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        info.token,
        body.len()
    );
    stream.write_all(head.as_bytes()).ok()?;
    stream.write_all(body.as_bytes()).ok()?;
    let mut resp = Vec::new();
    stream.take(MAX_BODY as u64).read_to_end(&mut resp).ok()?;
    let resp = String::from_utf8(resp).ok()?;
    let (status, body) = resp.split_once("\r\n\r\n")?;
    if !status.starts_with("HTTP/1.1 200 ") {
        return None;
    }
    serde_json::from_str(body).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn non_permission_events_and_bad_input_print_nothing() {
        let missing = Path::new("does-not-exist.json");
        assert_eq!(run_hook("not json", missing), None);
        assert_eq!(
            run_hook(r#"{"hook_event_name":"PreToolUse"}"#, missing),
            None
        );
        // A permission request with no app running also falls through.
        assert_eq!(
            run_hook(r#"{"hook_event_name":"PermissionRequest"}"#, missing),
            None
        );
    }

    #[test]
    fn decisions_use_the_documented_output_shape() {
        let allow: Value = serde_json::from_str(&output(json!({ "behavior": "allow" }))).unwrap();
        assert_eq!(
            allow,
            json!({ "hookSpecificOutput": { "hookEventName": "PermissionRequest", "decision": { "behavior": "allow" } } })
        );
    }

    #[test]
    fn replies_round_trip() {
        for r in [
            Reply::Allow,
            Reply::Deny {
                message: "no".into(),
            },
            Reply::None,
        ] {
            let s = serde_json::to_string(&r).unwrap();
            assert_eq!(serde_json::from_str::<Reply>(&s).unwrap(), r);
        }
    }
}

//! Decides which desktop alerts to show: one per new permission request, error, finished
//! turn and budget threshold. Alert text never carries file contents, and commands are
//! shortened with likely secrets masked.

use crate::hook_server::Request;
use crate::humanize::{is_env_assignment, last_segment, truncate};
use crate::model::{Snapshot, Status};
use crate::prefs::{Billing, Prefs};
use chrono::NaiveDate;
use serde::Serialize;
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum AlertKind {
    Approval,
    Error,
    Finished,
    Budget,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Alert {
    pub kind: AlertKind,
    pub title: String,
    pub body: String,
    /// The session to open when the alert is clicked.
    pub session_id: Option<String>,
}

/// Longest command shown in an alert.
const COMMAND_CHARS: usize = 80;

#[derive(Default)]
pub struct Alerter {
    started: bool,
    seen_requests: HashSet<u64>,
    status: HashMap<String, Status>,
    fired: HashSet<String>,
}

impl Alerter {
    /// Compares with the previous call and returns the alerts to show now. State always
    /// advances, so pausing or quiet hours drop alerts instead of saving them for later.
    pub fn step(
        &mut self,
        snap: &Snapshot,
        pending: &[Request],
        prefs: &Prefs,
        today: NaiveDate,
        minute: u16,
    ) -> Vec<Alert> {
        let mut out = Vec::new();
        let project = |session_id: Option<&str>, cwd: Option<&str>| {
            session_id
                .and_then(|id| snap.sessions.iter().find(|s| s.id == id))
                .and_then(|s| s.project_name.clone())
                .or_else(|| cwd.map(last_segment))
                .unwrap_or_else(|| "a session".to_owned())
        };

        for r in pending {
            if self.seen_requests.insert(r.id) && self.started {
                let p = crate::approvals::pending(r);
                let mut body = p.label.clone();
                if let Some(cmd) = &p.command {
                    body = format!("{body}: {}", mask_secrets(cmd));
                } else if let Some(f) = &p.file_path {
                    body = format!("{body}: {f}");
                }
                let high = if r.risk.level == crate::risk::Level::High {
                    "High risk · "
                } else {
                    ""
                };
                out.push(Alert {
                    kind: AlertKind::Approval,
                    title: format!(
                        "{high}Approval needed · {}",
                        project(r.session_id.as_deref(), r.cwd.as_deref())
                    ),
                    body,
                    session_id: r.session_id.clone(),
                });
            }
        }
        self.seen_requests
            .retain(|id| pending.iter().any(|r| r.id == *id));

        for s in &snap.sessions {
            let prev = self.status.insert(s.id.clone(), s.status);
            let name = s.project_name.clone().unwrap_or_else(|| "a session".into());
            let title = truncate(s.title.as_deref().unwrap_or("Session"), COMMAND_CHARS);
            let alert = |kind, head: &str, body: String| Alert {
                kind,
                title: format!("{head} · {name}"),
                body,
                session_id: Some(s.id.clone()),
            };
            match (prev, s.status) {
                (Some(p), Status::Error) if p != Status::Error => out.push(alert(
                    AlertKind::Error,
                    "Error",
                    format!("{title} stopped with an error."),
                )),
                (Some(Status::Running | Status::Waiting), Status::Idle) => out.push(alert(
                    AlertKind::Finished,
                    "Finished",
                    format!("{title} is waiting for your next prompt."),
                )),
                _ => {}
            }
        }

        out.extend(self.budget(snap, prefs, today));
        self.started = true;
        let quiet = prefs.quiet_hours.is_some_and(|q| q.contains(minute));
        if prefs.pause_alerts || quiet {
            return Vec::new();
        }
        out
    }

    fn budget(&mut self, snap: &Snapshot, prefs: &Prefs, today: NaiveDate) -> Vec<Alert> {
        let estimate = if prefs.billing == Some(Billing::Subscription) {
            " (API equivalent)"
        } else {
            ""
        };
        let mut out = Vec::new();
        let mut check =
            |key: String, spent: f64, cap: f64, what: &str, session_id: Option<String>| {
                let pct = spent / cap * 100.0;
                let level = if pct >= 100.0 {
                    "cap"
                } else if pct >= prefs.warn_pct as f64 {
                    "warn"
                } else {
                    return;
                };
                // Reaching the cap also covers the warning, so the warning never follows it.
                let cap_key = format!("{key}-cap");
                if self.fired.contains(&cap_key) || !self.fired.insert(format!("{key}-{level}")) {
                    return;
                }
                if level == "cap" {
                    self.fired.insert(format!("{key}-warn"));
                }
                let head = if level == "cap" {
                    format!("Budget reached: {what}")
                } else {
                    format!("Budget at {}%: {what}", prefs.warn_pct)
                };
                let deny = if level == "cap" && prefs.auto_deny_at_cap {
                    " New permission requests are denied until you raise the cap."
                } else {
                    ""
                };
                out.push(Alert {
                    kind: AlertKind::Budget,
                    title: head,
                    body: format!("${spent:.2} of ${cap:.2}{estimate}.{deny}"),
                    session_id,
                });
            };
        if let Some(cap) = prefs.daily_cap_usd {
            check(
                format!("day-{today}"),
                snap.totals.today_usd,
                cap,
                "today",
                None,
            );
        }
        if let Some(cap) = prefs.session_cap_usd {
            for s in &snap.sessions {
                if let Some(spent) = s.cost_usd {
                    let name = s.project_name.clone().unwrap_or_else(|| "a session".into());
                    check(
                        format!("session-{}", s.id),
                        spent,
                        cap,
                        &name,
                        Some(s.id.clone()),
                    );
                }
            }
        }
        out
    }
}

/// The command shortened for an alert, with values that look like secrets replaced.
pub fn mask_secrets(cmd: &str) -> String {
    const SECRET_WORDS: &[&str] = &[
        "token",
        "secret",
        "password",
        "passwd",
        "key",
        "auth",
        "credential",
    ];
    let looks_secret = |name: &str| {
        let n = name.to_ascii_lowercase();
        SECRET_WORDS.iter().any(|w| n.contains(w))
    };
    let mut out: Vec<String> = Vec::new();
    let mut mask_next = false;
    for w in cmd.lines().next().unwrap_or("").split_whitespace() {
        if mask_next {
            out.push("•••".into());
            mask_next = false;
            continue;
        }
        let masked = if is_env_assignment(w) {
            let (k, v) = w.split_once('=').unwrap_or((w, ""));
            if v.is_empty() {
                w.to_owned()
            } else {
                format!("{k}=•••")
            }
        } else if let Some((flag, v)) = w.split_once('=').filter(|(f, _)| f.starts_with('-')) {
            if looks_secret(flag) && !v.is_empty() {
                format!("{flag}=•••")
            } else {
                w.to_owned()
            }
        } else if w.starts_with('-') && looks_secret(w) || w.eq_ignore_ascii_case("bearer") {
            mask_next = true;
            w.to_owned()
        } else if let Some((scheme, rest)) = w.split_once("://").filter(|(_, r)| r.contains('@')) {
            let host = rest.rsplit_once('@').map_or(rest, |(_, h)| h);
            format!("{scheme}://•••@{host}")
        } else if w.len() >= 24
            && w.chars()
                .all(|c| c.is_ascii_alphanumeric() || "_-+/=.".contains(c))
            && w.chars().any(|c| c.is_ascii_digit())
            && w.chars().any(|c| c.is_ascii_alphabetic())
            && !w.contains('/')
        {
            "•••".into()
        } else {
            w.to_owned()
        };
        out.push(masked);
    }
    truncate(&out.join(" "), COMMAND_CHARS)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Capabilities, Session, Totals};
    use crate::prefs::QuietHours;
    use serde_json::json;

    fn session(id: &str, status: Status, cost: f64) -> Session {
        Session {
            id: id.into(),
            agent: "claude-code",
            capabilities: Capabilities::MONITOR_ONLY,
            project_path: None,
            project_name: Some(format!("proj-{id}")),
            title: Some("Fix the login bug".into()),
            model: None,
            model_family: None,
            status,
            started_at: None,
            last_activity_at: None,
            last_action: None,
            cost_usd: Some(cost),
            reported_cost_usd: None,
            context_pct: None,
            usage: Default::default(),
            activity: vec![],
            subagents: vec![],
            error: None,
            turn_count: 1,
            last_turn_error: false,
            pending_approval: None,
            possibly_waiting: false,
        }
    }

    fn snap(sessions: Vec<Session>, today: f64) -> Snapshot {
        Snapshot {
            sessions,
            totals: Totals {
                today_usd: today,
                ..Totals::default()
            },
            ..Snapshot::default()
        }
    }

    fn request(id: u64, cmd: &str) -> Request {
        let input = json!({ "command": cmd });
        Request {
            id,
            session_id: Some("a".into()),
            cwd: Some("/w/proj-a".into()),
            risk: crate::risk::classify("Bash", &input, Some("/w/proj-a")),
            tool: "Bash".into(),
            input,
            received_at: chrono::Utc::now(),
        }
    }

    fn day() -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 12, 31).unwrap()
    }

    #[test]
    fn one_alert_per_new_request_never_repeated() {
        let mut a = Alerter::default();
        let p = Prefs::default();
        let s = snap(vec![session("a", Status::Running, 1.0)], 1.0);
        assert!(a.step(&s, &[], &p, day(), 600).is_empty());
        let r = [request(1, "npm test")];
        let out = a.step(&s, &r, &p, day(), 600);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].kind, AlertKind::Approval);
        assert_eq!(out[0].title, "Approval needed · proj-a");
        assert_eq!(out[0].session_id.as_deref(), Some("a"));
        assert!(
            a.step(&s, &r, &p, day(), 600).is_empty(),
            "same request again"
        );
    }

    #[test]
    fn errors_and_finished_turns_alert_on_change_only() {
        let mut a = Alerter::default();
        let p = Prefs::default();
        a.step(
            &snap(
                vec![
                    session("a", Status::Running, 0.0),
                    session("b", Status::Running, 0.0),
                ],
                0.0,
            ),
            &[],
            &p,
            day(),
            600,
        );
        let out = a.step(
            &snap(
                vec![
                    session("a", Status::Idle, 0.0),
                    session("b", Status::Error, 0.0),
                ],
                0.0,
            ),
            &[],
            &p,
            day(),
            600,
        );
        let kinds: Vec<_> = out.iter().map(|x| x.kind).collect();
        assert_eq!(kinds, vec![AlertKind::Finished, AlertKind::Error]);
        assert_eq!(out[1].body, "Fix the login bug stopped with an error.");
        assert!(
            a.step(
                &snap(
                    vec![
                        session("a", Status::Idle, 0.0),
                        session("b", Status::Error, 0.0)
                    ],
                    0.0
                ),
                &[],
                &p,
                day(),
                600
            )
            .is_empty()
        );
    }

    #[test]
    fn nothing_from_the_first_look_except_budget() {
        let mut a = Alerter::default();
        let p = Prefs {
            daily_cap_usd: Some(10.0),
            ..Prefs::default()
        };
        let out = a.step(
            &snap(vec![session("a", Status::Error, 9.0)], 9.0),
            &[],
            &p,
            day(),
            600,
        );
        assert_eq!(
            out.iter().map(|x| x.kind).collect::<Vec<_>>(),
            vec![AlertKind::Budget]
        );
    }

    #[test]
    fn budget_warns_once_then_caps_once_per_day() {
        let mut a = Alerter::default();
        let mut p = Prefs {
            daily_cap_usd: Some(10.0),
            billing: Some(Billing::Subscription),
            ..Prefs::default()
        };
        let at = |a: &mut Alerter, p: &Prefs, usd: f64, d: NaiveDate| {
            a.step(&snap(vec![], usd), &[], p, d, 600)
        };
        assert!(at(&mut a, &p, 7.9, day()).is_empty());
        let w = at(&mut a, &p, 8.0, day());
        assert_eq!(w[0].title, "Budget at 80%: today");
        assert_eq!(w[0].body, "$8.00 of $10.00 (API equivalent).");
        assert!(at(&mut a, &p, 9.0, day()).is_empty());
        p.auto_deny_at_cap = true;
        let c = at(&mut a, &p, 10.5, day());
        assert_eq!(c[0].title, "Budget reached: today");
        assert!(c[0].body.contains("denied until you raise the cap"));
        assert!(at(&mut a, &p, 11.0, day()).is_empty());
        let next = day().succ_opt().unwrap();
        assert_eq!(at(&mut a, &p, 10.0, next).len(), 1, "a new day starts over");
    }

    #[test]
    fn session_cap_goes_straight_to_reached_without_a_late_warning() {
        let mut a = Alerter::default();
        let p = Prefs {
            session_cap_usd: Some(2.0),
            ..Prefs::default()
        };
        let out = a.step(
            &snap(vec![session("a", Status::Running, 2.5)], 0.0),
            &[],
            &p,
            day(),
            600,
        );
        assert_eq!(out[0].title, "Budget reached: proj-a");
        assert!(
            a.step(
                &snap(vec![session("a", Status::Running, 1.9)], 0.0),
                &[],
                &p,
                day(),
                600
            )
            .is_empty()
        );
    }

    #[test]
    fn paused_or_quiet_hours_drop_alerts_without_replaying_them() {
        let mut a = Alerter::default();
        let s = snap(vec![], 0.0);
        let quiet = Prefs {
            quiet_hours: Some(QuietHours {
                start: 22 * 60,
                end: 7 * 60,
            }),
            ..Prefs::default()
        };
        a.step(&s, &[], &quiet, day(), 23 * 60);
        assert!(
            a.step(&s, &[request(1, "npm test")], &quiet, day(), 23 * 60)
                .is_empty()
        );
        assert!(
            a.step(
                &s,
                &[request(1, "npm test")],
                &Prefs::default(),
                day(),
                9 * 60
            )
            .is_empty(),
            "not replayed"
        );
        let paused = Prefs {
            pause_alerts: true,
            ..Prefs::default()
        };
        assert!(
            a.step(&s, &[request(2, "npm test")], &paused, day(), 600)
                .is_empty()
        );
    }

    #[test]
    fn commands_are_shortened_and_secrets_masked() {
        assert_eq!(
            mask_secrets("API_KEY=abc123 npm run deploy"),
            "API_KEY=••• npm run deploy"
        );
        assert_eq!(
            mask_secrets("curl -H Bearer sk1234 https://api.x.dev"),
            "curl -H Bearer ••• https://api.x.dev"
        );
        assert_eq!(
            mask_secrets("mysql --password=hunter2 -u root"),
            "mysql --password=••• -u root"
        );
        assert_eq!(
            mask_secrets("gh auth login --with-token abc"),
            "gh auth login --with-token •••"
        );
        assert_eq!(
            mask_secrets("git clone https://me:pw@github.com/a/b"),
            "git clone https://•••@github.com/a/b"
        );
        assert_eq!(
            mask_secrets("echo ghp_1a2b3c4d5e6f7g8h9i0jklmnop"),
            "echo •••"
        );
        assert_eq!(
            mask_secrets("npm test -- src/auth/middleware.test.ts"),
            "npm test -- src/auth/middleware.test.ts"
        );
        let long = mask_secrets(&format!("echo {}", "word ".repeat(40)));
        assert_eq!(long.chars().count(), COMMAND_CHARS);
        assert!(long.ends_with('…'));
        assert_eq!(mask_secrets("cat a\nsecret second line"), "cat a");
    }
}

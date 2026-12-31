//! Joins pending permission requests to the sessions they came from.

use crate::hook_server::Request;
use crate::humanize;
use crate::model::{PendingApproval, Snapshot, Status};
use crate::parser::ToolCall;
use serde_json::Value;

pub fn pending(r: &Request) -> PendingApproval {
    let s = |k: &str| r.input.get(k).and_then(Value::as_str).map(str::to_owned);
    let call = ToolCall {
        name: r.tool.clone(),
        command: s("command"),
        file_path: s("file_path").or_else(|| s("notebook_path")),
    };
    let action = humanize::action(&call, r.cwd.as_deref());
    let file_path = call
        .file_path
        .as_deref()
        .map(|p| humanize::relative(p, r.cwd.as_deref()).to_owned());
    PendingApproval {
        why: s("description").filter(|d| !d.trim().is_empty()),
        file_path,
        more: 0,
        id: r.id,
        tool: r.tool.clone(),
        label: action
            .as_ref()
            .map_or_else(|| format!("Use {}", r.tool), |a| a.label.clone()),
        command: action.and_then(|a| a.command),
        risk: r.risk.clone(),
        received_at: r.received_at,
    }
}

/// Marks sessions with a pending request as waiting (oldest request first) and re-sorts.
/// With the hook installed, real requests replace the "possibly waiting" guess.
pub fn apply(snapshot: &mut Snapshot, requests: &[Request], hook_installed: bool) {
    if hook_installed {
        for s in &mut snapshot.sessions {
            s.possibly_waiting = false;
        }
    }
    if requests.is_empty() {
        return;
    }
    for s in &mut snapshot.sessions {
        let mine: Vec<&Request> = requests
            .iter()
            .filter(|r| r.session_id.as_deref() == Some(s.id.as_str()))
            .collect();
        if let Some(r) = mine.iter().min_by_key(|r| r.id) {
            let mut p = pending(r);
            p.more = mine.len() - 1;
            s.status = Status::Waiting;
            s.last_action = Some(p.label.clone());
            s.pending_approval = Some(p);
            s.possibly_waiting = false;
        }
    }
    snapshot.sessions.sort_by(|a, b| {
        a.status
            .attention_rank()
            .cmp(&b.status.attention_rank())
            .then(b.last_activity_at.cmp(&a.last_activity_at))
    });
    let count = |st| snapshot.sessions.iter().filter(|s| s.status == st).count();
    snapshot.totals.waiting = count(Status::Waiting);
    snapshot.totals.running = count(Status::Running);
    snapshot.totals.errors = count(Status::Error);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Capabilities, Session, Totals, Usage};
    use crate::risk;
    use serde_json::json;

    fn session(id: &str, status: Status) -> Session {
        Session {
            id: id.into(),
            agent: "claude-code",
            capabilities: Capabilities::MONITOR_ONLY,
            project_path: None,
            project_name: None,
            title: None,
            model: None,
            model_family: None,
            status,
            started_at: None,
            last_activity_at: None,
            last_action: Some("Editing a.rs".into()),
            cost_usd: None,
            reported_cost_usd: None,
            context_pct: None,
            usage: Usage::default(),
            activity: vec![],
            subagents: vec![],
            error: None,
            turn_count: 1,
            last_turn_error: false,
            pending_approval: None,
            possibly_waiting: false,
        }
    }

    fn request(id: u64, session: &str, cmd: &str) -> Request {
        let input = json!({ "command": cmd, "description": "Publish the branch" });
        Request {
            id,
            session_id: Some(session.into()),
            cwd: Some("/app".into()),
            risk: risk::classify("Bash", &input, Some("/app")),
            tool: "Bash".into(),
            input,
            received_at: chrono::Utc::now(),
        }
    }

    #[test]
    fn a_pending_request_makes_its_session_waiting_and_first() {
        let mut snap = Snapshot {
            sessions: vec![session("a", Status::Running), session("b", Status::Idle)],
            totals: Totals {
                running: 1,
                ..Totals::default()
            },
            costs: Default::default(),
            debug: Default::default(),
        };
        snap.sessions[0].possibly_waiting = true;
        snap.sessions[1].possibly_waiting = true;
        apply(
            &mut snap,
            &[request(7, "b", "git push --force"), request(9, "b", "ls")],
            false,
        );
        assert!(
            !snap.sessions[0].possibly_waiting,
            "a real request replaces the guess"
        );
        let b = &snap.sessions[0];
        assert_eq!((b.id.as_str(), b.status), ("b", Status::Waiting));
        let p = b.pending_approval.as_ref().unwrap();
        assert_eq!(p.id, 7, "the oldest request is answered first");
        assert_eq!(p.more, 1);
        assert_eq!(p.risk.level, risk::Level::High);
        assert_eq!(p.command.as_deref(), Some("git push --force"));
        assert_eq!(p.why.as_deref(), Some("Publish the branch"));
        assert_eq!(p.file_path, None);
        assert_eq!(b.last_action.as_deref(), Some(p.label.as_str()));
        assert_eq!((snap.totals.waiting, snap.totals.running), (1, 1));
        assert!(snap.sessions[1].pending_approval.is_none());
        assert!(
            snap.sessions[1].possibly_waiting,
            "the guess stays without the hook"
        );
        apply(&mut snap, &[], true);
        assert!(
            !snap.sessions[1].possibly_waiting,
            "the hook replaces the guess"
        );
    }
}

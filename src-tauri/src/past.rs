//! Lemnos's own compact list of every session it has seen, kept in the app's config folder so
//! the History screen still lists sessions after the agent deletes their transcripts.

use crate::model::{Session, Status};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;

/// Sessions kept; the least recently active are dropped.
pub const CAP: usize = 5_000;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PastSession {
    pub id: String,
    pub title: Option<String>,
    pub project_name: Option<String>,
    pub model_family: Option<String>,
    pub started_at: Option<DateTime<Utc>>,
    pub last_activity_at: Option<DateTime<Utc>>,
    pub cost_usd: Option<f64>,
    pub status: Status,
    /// The session's transcript file when Lemnos last read it.
    pub transcript: Option<PathBuf>,
}

#[derive(Debug, Default)]
pub struct PastSessions {
    path: Option<PathBuf>,
    map: HashMap<String, PastSession>,
    dirty: bool,
}

impl PastSessions {
    /// Loads the saved index; a missing or unreadable file means none. A session saved while
    /// running or waiting was cut off by the app closing, so it is shown as idle.
    pub fn load(path: PathBuf) -> Self {
        let list: Vec<PastSession> = std::fs::read_to_string(&path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();
        let map = list
            .into_iter()
            .map(|mut p| {
                if matches!(p.status, Status::Running | Status::Waiting) {
                    p.status = Status::Idle;
                }
                (p.id.clone(), p)
            })
            .collect();
        Self {
            path: Some(path),
            map,
            dirty: false,
        }
    }

    /// Adds or refreshes sessions read from the logs. An entry keeps its last known
    /// transcript path when the logs no longer give one.
    pub fn merge(&mut self, sessions: Vec<(Session, Option<PathBuf>)>) {
        for (s, path) in sessions {
            let old = self.map.get(&s.id);
            let entry = PastSession {
                transcript: path.or_else(|| old.and_then(|o| o.transcript.clone())),
                id: s.id,
                title: s.title,
                project_name: s.project_name,
                model_family: s.model_family,
                started_at: s.started_at,
                last_activity_at: s.last_activity_at,
                cost_usd: s.cost_usd,
                status: s.status,
            };
            if old != Some(&entry) {
                self.map.insert(entry.id.clone(), entry);
                self.dirty = true;
            }
        }
    }

    /// Newest activity first, at most `CAP`.
    pub fn list(&self) -> Vec<PastSession> {
        let mut v: Vec<PastSession> = self.map.values().cloned().collect();
        v.sort_by_key(|s| std::cmp::Reverse(s.last_activity_at));
        v.truncate(CAP);
        v
    }

    pub fn transcript(&self, id: &str) -> Option<PathBuf> {
        self.map.get(id)?.transcript.clone()
    }

    /// Writes the index if anything changed since the last save.
    pub fn save(&mut self) -> std::io::Result<()> {
        let Some(path) = &self.path else {
            return Ok(());
        };
        if !self.dirty {
            return Ok(());
        }
        let list = self.list();
        self.map = list.iter().map(|p| (p.id.clone(), p.clone())).collect();
        crate::patterns::write_atomic(path, &serde_json::to_string(&list)?)?;
        self.dirty = false;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn session(id: &str, status: Status, minutes_ago: i64) -> Session {
        Session {
            id: id.into(),
            agent: "claude-code",
            capabilities: crate::model::Capabilities::MONITOR_ONLY,
            project_path: None,
            project_name: Some("geo-tiles".into()),
            title: Some("Tile cache".into()),
            model: None,
            model_family: Some("Sonnet".into()),
            status,
            started_at: None,
            last_activity_at: Some(Utc::now() - chrono::Duration::minutes(minutes_ago)),
            last_action: None,
            cost_usd: Some(1.5),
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

    #[test]
    fn keeps_sessions_and_their_last_transcript_across_restarts() {
        let file =
            std::env::temp_dir().join(format!("lemnos-sessions-{}.json", std::process::id()));
        let _ = std::fs::remove_file(&file);
        let mut p = PastSessions::load(file.clone());
        p.merge(vec![
            (
                session("a", Status::Running, 1),
                Some(PathBuf::from("a.jsonl")),
            ),
            (session("b", Status::Done, 90), None),
        ]);
        p.save().unwrap();

        let mut again = PastSessions::load(file);
        let list = again.list();
        assert_eq!(
            list.iter().map(|s| s.id.as_str()).collect::<Vec<_>>(),
            ["a", "b"]
        );
        assert_eq!(list[0].status, Status::Idle, "cut off by the app closing");
        // The logs drop the transcript; the index keeps the path it last saw.
        again.merge(vec![(session("a", Status::Done, 1), None)]);
        assert_eq!(again.transcript("a"), Some(PathBuf::from("a.jsonl")));
        let _ = std::fs::remove_file(again.path.as_ref().unwrap());
    }
}

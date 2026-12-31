//! Past permission requests and how each was decided, kept as JSON in the app's config folder.

use crate::hook_server::{Outcome, Source};
use crate::model::PendingApproval;
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::path::PathBuf;

/// Entries kept; older ones are dropped.
pub const CAP: usize = 1_000;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryEntry {
    #[serde(flatten)]
    pub approval: PendingApproval,
    pub session_id: Option<String>,
    pub outcome: Outcome,
    pub source: Source,
    pub decided_at: chrono::DateTime<chrono::Utc>,
}

#[derive(Debug, Default)]
pub struct History {
    path: Option<PathBuf>,
    /// Newest first.
    pub list: VecDeque<HistoryEntry>,
}

impl History {
    /// Loads saved history; a missing or unreadable file means none.
    pub fn load(path: PathBuf) -> Self {
        let list = std::fs::read_to_string(&path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();
        Self {
            path: Some(path),
            list,
        }
    }

    fn save(&self) -> std::io::Result<()> {
        let Some(path) = &self.path else {
            return Ok(());
        };
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        crate::patterns::write_atomic(path, &serde_json::to_string(&self.list)?)
    }

    pub fn push(&mut self, e: HistoryEntry) -> std::io::Result<()> {
        self.list.push_front(e);
        self.list.truncate(CAP);
        self.save()
    }

    pub fn clear(&mut self) -> std::io::Result<()> {
        self.list.clear();
        self.save()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::risk::{Level, Risk};

    fn entry(n: u64, source: Source) -> HistoryEntry {
        HistoryEntry {
            approval: PendingApproval {
                id: n,
                tool: "Bash".into(),
                label: "Running npm test".into(),
                command: Some("npm test".into()),
                risk: Risk {
                    level: Level::Low,
                    reason: "Read-only or test command".into(),
                },
                received_at: chrono::Utc::now(),
                why: None,
                file_path: None,
                more: 0,
            },
            session_id: None,
            outcome: Outcome::Allowed,
            source,
            decided_at: chrono::Utc::now(),
        }
    }

    #[test]
    fn history_persists_with_sources_caps_and_clears() {
        let path = std::env::temp_dir().join(format!("lemnos-history-{}.json", std::process::id()));
        let mut h = History::load(path.clone());
        for n in 0..(CAP as u64 + 5) {
            h.push(entry(n, Source::UserClick)).unwrap();
        }
        h.push(entry(
            9_999,
            Source::Pattern {
                pattern_id: "Bash:npm test".into(),
            },
        ))
        .unwrap();
        let again = History::load(path.clone());
        assert_eq!(again.list.len(), CAP);
        assert_eq!(again.list[0].approval.id, 9_999, "newest first");
        assert_eq!(
            again.list[0].source,
            Source::Pattern {
                pattern_id: "Bash:npm test".into()
            }
        );
        let mut again = again;
        again.clear().unwrap();
        assert!(History::load(path.clone()).list.is_empty());
        let _ = std::fs::remove_file(path);
    }
}

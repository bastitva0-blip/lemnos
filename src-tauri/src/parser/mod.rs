//! Turns agent transcript lines into events. One source per agent; only Claude Code exists today.

pub mod claude_code;

use crate::model::Usage;
use chrono::{DateTime, Utc};
use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq)]
pub struct ToolCall {
    pub name: String,
    pub command: Option<String>,
    pub file_path: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    /// Emitted first for every timestamped line. Later events of the same line share it.
    Seen {
        ts: DateTime<Utc>,
        cwd: Option<String>,
        sidechain: bool,
        agent_id: Option<String>,
    },
    /// One line of an API response. Several lines can share a `message_id` and repeat its usage.
    Assistant {
        message_id: String,
        model: String,
        usage: Usage,
        end_turn: bool,
        tool: Option<ToolCall>,
    },
    UserPrompt,
    ToolResult {
        is_error: bool,
    },
    TurnEnd,
    ApiError {
        message: String,
        final_attempt: bool,
    },
    Compacted,
    /// The agent's own running cost total for the session.
    ReportedCost {
        total_usd: f64,
    },
}

/// Per-file parser state.
#[derive(Debug, Default)]
pub struct SessionCtx {
    /// Lines that were not valid JSON or did not match a known shape.
    pub skipped: u64,
}

pub trait AgentSource: Send + Sync {
    fn id(&self) -> &'static str;
    fn discover_roots(&self) -> Vec<PathBuf>;
    fn parse_line(&self, ctx: &mut SessionCtx, line: &str) -> Vec<Event>;
}

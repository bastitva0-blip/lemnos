//! Data sent to the UI. Serialised as camelCase JSON and mirrored by hand in `src/lib/types.ts`.

use chrono::{DateTime, Utc};
use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Waiting,
    Running,
    Idle,
    Done,
    Error,
}

impl Status {
    /// Sort key for "sorted by attention": waiting, error, running, idle, done.
    pub fn attention_rank(self) -> u8 {
        match self {
            Status::Waiting => 0,
            Status::Error => 1,
            Status::Running => 2,
            Status::Idle => 3,
            Status::Done => 4,
        }
    }
}

/// Token counts for one API response, or summed over many.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Usage {
    pub input: u64,
    pub output: u64,
    pub cache_read: u64,
    pub cache_write_5m: u64,
    pub cache_write_1h: u64,
}

impl Usage {
    pub fn add(&mut self, o: &Usage) {
        self.input += o.input;
        self.output += o.output;
        self.cache_read += o.cache_read;
        self.cache_write_5m += o.cache_write_5m;
        self.cache_write_1h += o.cache_write_1h;
    }

    /// Everything sent to the model in one request: fresh, cached and newly cached input.
    pub fn prompt_tokens(&self) -> u64 {
        self.input + self.cache_read + self.cache_write_5m + self.cache_write_1h
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Session {
    pub id: String,
    pub agent: &'static str,
    pub project_path: Option<String>,
    pub project_name: Option<String>,
    pub model: Option<String>,
    pub model_family: Option<String>,
    pub status: Status,
    pub started_at: Option<DateTime<Utc>>,
    pub last_activity_at: Option<DateTime<Utc>>,
    pub last_action: Option<String>,
    /// Computed from transcript usage and bundled prices. `None` when a model has no known price.
    pub cost_usd: Option<f64>,
    /// Claude Code's own running total, when the transcript has one. Shown for comparison only.
    pub reported_cost_usd: Option<f64>,
    pub context_pct: Option<f64>,
    pub usage: Usage,
    /// Output tokens per second, one sample per second for the last 60 s, oldest first.
    pub activity: Vec<u32>,
    pub subagents: Vec<String>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Totals {
    pub sessions: usize,
    pub waiting: usize,
    pub running: usize,
    pub errors: usize,
    pub today_usd: f64,
    pub week_usd: f64,
    pub month_usd: f64,
    /// True when some spend could not be priced, so the totals are a lower bound.
    pub incomplete: bool,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DebugInfo {
    pub roots: Vec<String>,
    pub files: usize,
    pub lines: u64,
    pub skipped_lines: u64,
    /// Roots that do not exist (Claude Code not installed or never run).
    pub missing_roots: Vec<String>,
    /// Folders that could not be read, e.g. permission denied.
    pub unreadable: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub sessions: Vec<Session>,
    pub totals: Totals,
    pub debug: DebugInfo,
}

/// One user prompt and everything the agent did for it.
#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Turn {
    pub index: u32,
    pub started_at: Option<DateTime<Utc>>,
    pub ended_at: Option<DateTime<Utc>>,
    /// Tool calls in order, as short descriptions. Capped per turn.
    pub actions: Vec<String>,
    pub cost_usd: f64,
    pub output_tokens: u64,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Subagent {
    pub id: String,
    pub cost_usd: f64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionDetail {
    pub session: Session,
    /// Most recent turns, oldest first.
    pub turns: Vec<Turn>,
    pub subagents: Vec<Subagent>,
}

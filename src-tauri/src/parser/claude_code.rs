//! Claude Code transcripts (`<config>/projects/<project>/<session>.jsonl`).
//!
//! The format is undocumented and changes between versions. Only fields observed in
//! real transcripts are read; unknown line types and unknown keys are ignored, and
//! lines that fail to parse are counted and skipped.

use super::{AgentSource, Event, SessionCtx, ToolCall};
use crate::model::Usage;
use crate::paths;
use chrono::{DateTime, Utc};
use serde::Deserialize;
use serde_json::Value;
use std::path::PathBuf;

pub struct ClaudeCodeSource {
    pub override_dir: Option<PathBuf>,
}

impl AgentSource for ClaudeCodeSource {
    fn id(&self) -> &'static str {
        "claude-code"
    }

    fn discover_roots(&self) -> Vec<PathBuf> {
        paths::default_roots(self.override_dir.as_deref())
    }

    fn parse_line(&self, ctx: &mut SessionCtx, line: &str) -> Vec<Event> {
        let line = line.trim();
        if line.is_empty() {
            return Vec::new();
        }
        match serde_json::from_str::<Line>(line) {
            Ok(l) => events(l),
            Err(_) => {
                ctx.skipped += 1;
                Vec::new()
            }
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Line {
    #[serde(rename = "type")]
    kind: String,
    subtype: Option<String>,
    timestamp: Option<String>,
    cwd: Option<String>,
    #[serde(default)]
    is_sidechain: bool,
    agent_id: Option<String>,
    #[serde(default)]
    is_meta: bool,
    #[serde(default)]
    is_api_error_message: bool,
    message: Option<Message>,
    retry_attempt: Option<u32>,
    max_retries: Option<u32>,
    error: Option<Value>,
    #[serde(rename = "totalCostUSD")]
    total_cost_usd: Option<f64>,
}

#[derive(Deserialize)]
struct Message {
    id: Option<String>,
    model: Option<String>,
    stop_reason: Option<String>,
    usage: Option<RawUsage>,
    content: Option<Content>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Content {
    // Blocks first: untagged tries variants in order, and Other accepts anything.
    Blocks(Vec<Block>),
    Other(serde::de::IgnoredAny),
}

#[derive(Deserialize)]
struct Block {
    #[serde(rename = "type")]
    kind: String,
    name: Option<String>,
    input: Option<ToolInput>,
    is_error: Option<bool>,
}

#[derive(Deserialize)]
struct ToolInput {
    command: Option<String>,
    file_path: Option<String>,
}

#[derive(Deserialize)]
struct RawUsage {
    #[serde(default)]
    input_tokens: u64,
    #[serde(default)]
    output_tokens: u64,
    #[serde(default)]
    cache_read_input_tokens: u64,
    #[serde(default)]
    cache_creation_input_tokens: u64,
    cache_creation: Option<CacheCreation>,
}

#[derive(Deserialize)]
struct CacheCreation {
    #[serde(default)]
    ephemeral_5m_input_tokens: u64,
    #[serde(default)]
    ephemeral_1h_input_tokens: u64,
}

impl From<RawUsage> for Usage {
    fn from(u: RawUsage) -> Self {
        // Older lines only have the combined cache-write count; price it at the 5-minute rate.
        let (w5, w1) = match u.cache_creation {
            Some(c) => (c.ephemeral_5m_input_tokens, c.ephemeral_1h_input_tokens),
            None => (u.cache_creation_input_tokens, 0),
        };
        Usage {
            input: u.input_tokens,
            output: u.output_tokens,
            cache_read: u.cache_read_input_tokens,
            cache_write_5m: w5,
            cache_write_1h: w1,
        }
    }
}

fn events(l: Line) -> Vec<Event> {
    let mut out = Vec::new();
    if let Some(ts) = l.timestamp.as_deref().and_then(parse_ts) {
        out.push(Event::Seen {
            ts,
            cwd: l.cwd,
            sidechain: l.is_sidechain,
            agent_id: l.agent_id,
        });
    }
    match (l.kind.as_str(), l.subtype.as_deref()) {
        ("assistant", _) => {
            let Some(msg) = l.message else { return out };
            if l.is_api_error_message {
                out.push(Event::ApiError {
                    message: "API error".into(),
                    final_attempt: true,
                });
            }
            let (Some(message_id), Some(model)) = (msg.id, msg.model) else {
                return out;
            };
            let tool = match msg.content {
                Some(Content::Blocks(blocks)) => blocks
                    .into_iter()
                    .filter(|b| b.kind == "tool_use")
                    .filter_map(|b| {
                        let input = b.input;
                        b.name.map(|name| ToolCall {
                            name,
                            command: input.as_ref().and_then(|i| i.command.clone()),
                            file_path: input.and_then(|i| i.file_path),
                        })
                    })
                    .next_back(),
                _ => None,
            };
            out.push(Event::Assistant {
                message_id,
                model,
                usage: msg.usage.map(Usage::from).unwrap_or_default(),
                end_turn: msg.stop_reason.as_deref() == Some("end_turn"),
                tool,
            });
        }
        ("user", _) => match l.message.and_then(|m| m.content) {
            Some(Content::Blocks(blocks)) if blocks.iter().any(|b| b.kind == "tool_result") => {
                let is_error = blocks
                    .iter()
                    .any(|b| b.kind == "tool_result" && b.is_error == Some(true));
                out.push(Event::ToolResult { is_error });
            }
            Some(_) if !l.is_meta => out.push(Event::UserPrompt),
            _ => {}
        },
        ("system", Some("turn_duration" | "stop_hook_summary")) => out.push(Event::TurnEnd),
        ("system", Some("compact_boundary")) => out.push(Event::Compacted),
        ("system", Some("api_error")) => {
            let message = l
                .error
                .as_ref()
                .and_then(|e| e.get("message"))
                .and_then(Value::as_str)
                .unwrap_or("API error")
                .to_owned();
            let final_attempt =
                matches!((l.retry_attempt, l.max_retries), (Some(a), Some(m)) if a >= m);
            out.push(Event::ApiError {
                message,
                final_attempt,
            });
        }
        ("cost-state", _) => {
            if let Some(total_usd) = l.total_cost_usd {
                out.push(Event::ReportedCost { total_usd });
            }
        }
        _ => {}
    }
    out
}

fn parse_ts(s: &str) -> Option<DateTime<Utc>> {
    DateTime::parse_from_rfc3339(s)
        .ok()
        .map(|t| t.with_timezone(&Utc))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(line: &str) -> (Vec<Event>, u64) {
        let src = ClaudeCodeSource { override_dir: None };
        let mut ctx = SessionCtx::default();
        let ev = src.parse_line(&mut ctx, line);
        (ev, ctx.skipped)
    }

    #[test]
    fn garbage_and_partial_lines_are_skipped_not_fatal() {
        assert_eq!(parse("not json").1, 1);
        assert_eq!(parse(r#"{"type":"assistant","message":{"id":"m"#).1, 1);
        assert_eq!(parse(r#"{"no_type":1}"#).1, 1);
        assert_eq!(parse("").1, 0);
        assert_eq!(parse(r#"[1,2,3]"#).1, 1);
    }

    #[test]
    fn unknown_types_and_keys_are_ignored() {
        let (ev, skipped) = parse(
            r#"{"type":"brand-new-type","timestamp":"2026-12-30T10:00:00.000Z","whatever":{"x":1}}"#,
        );
        assert_eq!(skipped, 0);
        assert_eq!(ev.len(), 1);
        assert!(matches!(ev[0], Event::Seen { .. }));
    }

    #[test]
    fn assistant_line_with_tool_use() {
        let (ev, _) = parse(
            r#"{"type":"assistant","timestamp":"2026-12-30T10:00:00.000Z","cwd":"C:\\dev\\api","isSidechain":false,"newField":true,
            "message":{"id":"msg_1","model":"claude-opus-5-5","stop_reason":"tool_use",
            "content":[{"type":"tool_use","id":"t1","name":"Bash","input":{"command":"npm test","description":"x"}}],
            "usage":{"input_tokens":10,"output_tokens":20,"cache_read_input_tokens":30,"cache_creation_input_tokens":40,
            "cache_creation":{"ephemeral_5m_input_tokens":15,"ephemeral_1h_input_tokens":25}}}}"#,
        );
        assert_eq!(
            ev[1],
            Event::Assistant {
                message_id: "msg_1".into(),
                model: "claude-opus-5-5".into(),
                usage: Usage {
                    input: 10,
                    output: 20,
                    cache_read: 30,
                    cache_write_5m: 15,
                    cache_write_1h: 25
                },
                end_turn: false,
                tool: Some(ToolCall {
                    name: "Bash".into(),
                    command: Some("npm test".into()),
                    file_path: None
                }),
            }
        );
        let Event::Seen { cwd, .. } = &ev[0] else {
            panic!()
        };
        assert_eq!(cwd.as_deref(), Some(r"C:\dev\api"));
    }

    #[test]
    fn tool_results_prompts_and_meta() {
        let err = r#"{"type":"user","timestamp":"2026-12-30T10:00:01Z","message":{"role":"user","content":[{"type":"tool_result","tool_use_id":"t1","content":"boom","is_error":true}]}}"#;
        assert_eq!(parse(err).0[1], Event::ToolResult { is_error: true });
        let prompt = r#"{"type":"user","timestamp":"2026-12-30T10:00:01Z","message":{"role":"user","content":"fix it"}}"#;
        assert_eq!(parse(prompt).0[1], Event::UserPrompt);
        let meta = r#"{"type":"user","isMeta":true,"timestamp":"2026-12-30T10:00:01Z","message":{"role":"user","content":"x"}}"#;
        assert_eq!(parse(meta).0.len(), 1);
    }

    #[test]
    fn system_lines() {
        let retry = r#"{"type":"system","subtype":"api_error","timestamp":"2026-12-30T10:00:01Z","error":{"message":"overloaded"},"retryAttempt":1,"maxRetries":10}"#;
        assert_eq!(
            parse(retry).0[1],
            Event::ApiError {
                message: "overloaded".into(),
                final_attempt: false
            }
        );
        let end = r#"{"type":"system","subtype":"turn_duration","timestamp":"2026-12-30T10:00:01Z","durationMs":5}"#;
        assert_eq!(parse(end).0[1], Event::TurnEnd);
        let cost = r#"{"type":"cost-state","totalCostUSD":1.25,"modelUsage":{}}"#;
        assert_eq!(parse(cost).0, vec![Event::ReportedCost { total_usd: 1.25 }]);
    }
}

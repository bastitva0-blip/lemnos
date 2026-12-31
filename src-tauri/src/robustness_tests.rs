//! Damaged input never panics the parser or the store, and never produces impossible numbers.

use crate::parser::AgentSource;
use crate::parser::SessionCtx;
use crate::parser::claude_code::ClaudeCodeSource;
use crate::pricing::Pricing;
use crate::store::Store;
use chrono::{Duration, Local, TimeZone, Utc};

const PRICES: &str = r#"{ "models": { "claude-opus-5-5": { "input": 4, "output": 20, "cache_write_5m": 5, "cache_write_1h": 8, "cache_read": 0.2, "context_window": 1000000 } } }"#;

/// A short session: prompt, tool call, error result, retry, reply, title, and a far-future line.
const LINES: [&str; 8] = [
    r#"{"type":"user","timestamp":"2026-12-30T10:00:00Z","cwd":"C:\\dev\\api","message":{"role":"user","content":"fix the login bug — ünïcödé ✓"}}"#,
    r#"{"type":"assistant","timestamp":"2026-12-30T10:00:01Z","cwd":"C:\\dev\\api","message":{"id":"m1","model":"claude-opus-5-5","stop_reason":"tool_use","content":[{"type":"tool_use","id":"t1","name":"Bash","input":{"command":"npm test"}}],"usage":{"input_tokens":10,"output_tokens":20,"cache_read_input_tokens":30,"cache_creation_input_tokens":40}}}"#,
    r#"{"type":"user","timestamp":"2026-12-30T10:00:02Z","message":{"role":"user","content":[{"type":"tool_result","tool_use_id":"t1","content":"boom","is_error":true}]}}"#,
    r#"{"type":"system","subtype":"api_error","timestamp":"2026-12-30T10:00:03Z","retryAttempt":1,"maxRetries":10,"error":{"status":529}}"#,
    r#"{"type":"assistant","timestamp":"2026-12-30T10:00:04Z","isSidechain":true,"agentId":"a1","message":{"id":"m2","model":"claude-unknown-9","content":[{"type":"text","text":"done"}],"usage":{"input_tokens":5,"output_tokens":7}}}"#,
    r#"{"type":"ai-title","aiTitle":"Fix login","sessionId":"s"}"#,
    r#"{"type":"assistant","timestamp":"2099-01-01T00:00:00Z","message":{"id":"m3","model":"claude-opus-5-5","content":[],"usage":{"input_tokens":1,"output_tokens":1}}}"#,
    r#"{"type":"assistant","timestamp":"not a time","message":{"id":"m4","model":"claude-opus-5-5","content":[],"usage":{"input_tokens":-5,"output_tokens":1e999}}}"#,
];

/// Small deterministic generator, so a failure always reproduces.
struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
}

fn check(store: &Store) {
    let now = Local.with_ymd_and_hms(2026, 12, 30, 12, 0, 0).unwrap();
    let snap = store.snapshot(now, Duration::days(36500));
    for s in &snap.sessions {
        if let Some(c) = s.cost_usd {
            assert!(c.is_finite() && c >= 0.0, "cost {c}");
        }
        if let Some(p) = s.context_pct {
            assert!(p.is_finite() && p >= 0.0, "context {p}");
        }
        let _ = store.detail(&s.id, Utc::now());
    }
    for v in [
        snap.totals.today_usd,
        snap.totals.week_usd,
        snap.totals.month_usd,
    ] {
        assert!(v.is_finite() && v >= 0.0);
    }
}

fn feed(store: &mut Store, key: &str, line: &str) {
    let src = ClaudeCodeSource { override_dir: None };
    let mut ctx = SessionCtx::default();
    let events = src.parse_line(&mut ctx, line);
    store.apply(key, events);
}

#[test]
fn every_prefix_of_every_line_is_survived() {
    let mut store = Store::new(Pricing::from_json(PRICES).unwrap());
    for (i, line) in LINES.iter().enumerate() {
        for cut in (0..=line.len()).filter(|c| line.is_char_boundary(*c)) {
            feed(&mut store, &format!("proj/s{i}"), &line[..cut]);
        }
    }
    check(&store);
}

#[test]
fn random_byte_damage_is_survived() {
    let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
    let mut store = Store::new(Pricing::from_json(PRICES).unwrap());
    for round in 0..4000 {
        let mut bytes = LINES[rng.below(LINES.len())].as_bytes().to_vec();
        for _ in 0..=rng.below(6) {
            if bytes.is_empty() {
                break;
            }
            let at = rng.below(bytes.len());
            match rng.below(3) {
                0 => bytes[at] = rng.next() as u8,
                1 => {
                    bytes.remove(at);
                }
                _ => bytes.insert(at, b"{}[]\",:\\\n\0"[rng.below(10)]),
            }
        }
        // The tailer hands lines over through a lossy UTF-8 conversion, as here.
        feed(
            &mut store,
            &format!("proj/r{}", round % 7),
            &String::from_utf8_lossy(&bytes),
        );
    }
    check(&store);
}

#[test]
fn a_huge_line_and_deep_nesting_are_survived() {
    let mut store = Store::new(Pricing::from_json(PRICES).unwrap());
    let deep = format!("{}{}", "[".repeat(100_000), "]".repeat(100_000));
    feed(&mut store, "proj/deep", &deep);
    let big = LINES[0].replace("fix the login bug", &"x".repeat(5_000_000));
    feed(&mut store, "proj/big", &big);
    check(&store);
}

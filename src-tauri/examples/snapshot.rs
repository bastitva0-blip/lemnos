//! Scans this machine's Claude Code transcripts and prints what Lemnos sees.
//!
//!     cargo run --example snapshot            # summary table
//!     cargo run --example snapshot -- --json  # full snapshot JSON

use lemnos_lib::parser::claude_code::ClaudeCodeSource;
use lemnos_lib::pricing::Pricing;
use lemnos_lib::store::Store;
use lemnos_lib::watcher::Engine;
use std::time::Instant;

fn main() {
    let engine = Engine::new(
        Box::new(ClaudeCodeSource { override_dir: None }),
        Store::new(Pricing::bundled()),
    );
    let started = Instant::now();
    engine.scan();
    let took = started.elapsed();
    let snap = engine.snapshot();

    if std::env::args().any(|a| a == "--json") {
        println!("{}", serde_json::to_string_pretty(&snap).unwrap());
        return;
    }

    let d = &snap.debug;
    println!(
        "scanned {} files, {} lines ({} skipped) in {:.2?} from {:?}",
        d.files, d.lines, d.skipped_lines, took, d.roots
    );
    let t = &snap.totals;
    println!(
        "today ${:.2} · week ${:.2} · month ${:.2}{} · {} sessions, {} running, {} errors\n",
        t.today_usd,
        t.week_usd,
        t.month_usd,
        if t.incomplete { " (incomplete)" } else { "" },
        t.sessions,
        t.running,
        t.errors
    );
    println!(
        "{:<8} {:<22} {:<7} {:>9} {:>9} {:>7} {:>6}  last action",
        "status", "project", "model", "cost", "claude", "diff", "ctx"
    );
    for s in &snap.sessions {
        let cost = s.cost_usd.map_or("—".into(), |c| format!("${c:.2}"));
        let reported = s
            .reported_cost_usd
            .map_or("—".into(), |c| format!("${c:.2}"));
        let diff = match (s.cost_usd, s.reported_cost_usd) {
            (Some(c), Some(r)) if r > 0.0 => format!("{:+.1}%", (c / r - 1.0) * 100.0),
            _ => "".into(),
        };
        let ctx = s.context_pct.map_or("".into(), |p| format!("{p:.0}%"));
        println!(
            "{:<8} {:<22} {:<7} {:>9} {:>9} {:>7} {:>6}  {}",
            format!("{:?}", s.status).to_lowercase(),
            s.project_name
                .as_deref()
                .unwrap_or("?")
                .chars()
                .take(22)
                .collect::<String>(),
            s.model_family.as_deref().unwrap_or("?"),
            cost,
            reported,
            diff,
            ctx,
            s.last_action
                .as_deref()
                .unwrap_or("")
                .chars()
                .take(50)
                .collect::<String>()
        );
    }
}

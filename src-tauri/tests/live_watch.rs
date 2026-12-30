//! End to end: a line appended to a transcript shows up in the snapshot within 2 s.

use lemnos_lib::parser::claude_code::ClaudeCodeSource;
use lemnos_lib::pricing::Pricing;
use lemnos_lib::store::Store;
use lemnos_lib::watcher::Engine;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::time::{Duration, Instant};

const LINE: &str = r#"{"type":"assistant","timestamp":"TS","cwd":"/dev/api-refactor","sessionId":"abc","message":{"id":"msg_1","model":"claude-opus-5-5","role":"assistant","stop_reason":"tool_use","content":[{"type":"tool_use","id":"t","name":"Bash","input":{"command":"npm test"}}],"usage":{"input_tokens":1000,"output_tokens":500,"cache_read_input_tokens":0,"cache_creation_input_tokens":0}}}"#;

#[test]
fn appended_line_appears_within_two_seconds() {
    let root = std::env::temp_dir().join(format!("lemnos-live-{}", std::process::id()));
    let project = root.join("-dev-api-refactor");
    fs::create_dir_all(&project).unwrap();
    let file = project.join("abc.jsonl");
    fs::write(&file, "").unwrap();

    let engine = Engine::new(
        Box::new(ClaudeCodeSource {
            override_dir: Some(root.clone()),
        }),
        Store::new(Pricing::bundled()),
    );
    engine.scan();
    engine.watch();
    assert!(
        engine
            .snapshot()
            .sessions
            .iter()
            .all(|s| s.usage.output == 0)
    );

    let ts = chrono::Utc::now().to_rfc3339();
    let mut f = OpenOptions::new().append(true).open(&file).unwrap();
    writeln!(f, "{}", LINE.replace("TS", &ts)).unwrap();
    drop(f);

    let start = Instant::now();
    let session = loop {
        if let Some(s) = engine
            .snapshot()
            .sessions
            .into_iter()
            .find(|s| s.usage.output == 500)
        {
            break s;
        }
        assert!(
            start.elapsed() < Duration::from_secs(2),
            "not seen within 2 s"
        );
        std::thread::sleep(Duration::from_millis(50));
    };
    assert_eq!(session.id, "abc");
    assert_eq!(session.project_name.as_deref(), Some("api-refactor"));
    assert_eq!(session.last_action.as_deref(), Some("Running npm test"));
    assert_eq!(format!("{:?}", session.status), "Running");
    fs::remove_dir_all(&root).ok();
}

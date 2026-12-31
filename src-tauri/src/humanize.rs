//! Plain-language labels for what an agent is doing: tool calls, shell commands, prompts.
//! The one place raw tool names are turned into UI text.

use crate::parser::ToolCall;

/// Tools that only manage the agent's own session. They never replace the last meaningful action.
const INTERNAL_TOOLS: &[&str] = &[
    "wrap_up",
    "ToolSearch",
    "SubagentHandback",
    "TaskOutput",
    "BashOutput",
    "ScheduleWakeup",
];

/// Programs whose first argument is a subcommand worth showing ("git push", "npm test").
/// For anything else the first non-flag argument is shown as the target ("python script.py").
const RUN_WORDS: &[&str] = &["run", "exec", "x", "dlx"];

/// One tool call, as shown in the UI.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Action {
    /// Short label, e.g. "Running npm test" or "Editing src/auth/jwt.ts".
    pub label: String,
    /// The full shell command, for the detail view only.
    pub command: Option<String>,
}

/// Describes a tool call, or `None` for internal tools that should not be shown.
pub fn action(t: &ToolCall, cwd: Option<&str>) -> Option<Action> {
    let name = t.name.as_str();
    let bare = name.rsplit("__").next().unwrap_or(name);
    if INTERNAL_TOOLS.contains(&name) || INTERNAL_TOOLS.contains(&bare) {
        return None;
    }
    let file = t.file_path.as_deref().map(|p| relative(p, cwd));
    let label = match (name, file) {
        ("Bash" | "PowerShell", _) => match t.command.as_deref() {
            Some(cmd) => format!("Running {}", summarize_command(cmd, cwd)),
            None => "Running a command".to_owned(),
        },
        ("Edit" | "Write" | "MultiEdit" | "NotebookEdit", Some(f)) => format!("Editing {f}"),
        ("Edit" | "Write" | "MultiEdit" | "NotebookEdit", None) => "Editing a file".to_owned(),
        ("Read", Some(f)) => format!("Reading {f}"),
        ("Read", None) => "Reading a file".to_owned(),
        ("Grep" | "Glob", _) => "Searching".to_owned(),
        ("WebFetch" | "WebSearch", _) => "Browsing".to_owned(),
        ("TodoWrite" | "update_plan" | "TaskCreate" | "TaskUpdate", _) => {
            "Updating plan".to_owned()
        }
        ("Agent" | "Task", _) => "Running a subagent".to_owned(),
        ("AskUserQuestion", _) => "Asking a question".to_owned(),
        _ => match name.strip_prefix("mcp__").and_then(|r| r.split_once("__")) {
            Some((server, tool)) => format!("Using {}: {}", spaced(server), spaced(tool)),
            None => format!("Using {}", spaced(name)),
        },
    };
    Some(Action {
        label: truncate(&label, 70),
        command: t
            .command
            .clone()
            .filter(|_| matches!(name, "Bash" | "PowerShell")),
    })
}

fn spaced(s: &str) -> String {
    s.replace('_', " ")
}

/// "cd /repo && FOO=1 npm test -- --watch" -> "npm test". Program plus its target,
/// without env assignments, `cd … &&` prefixes or absolute paths.
pub fn summarize_command(cmd: &str, cwd: Option<&str>) -> String {
    let first_line = cmd
        .lines()
        .find(|l| !l.trim().is_empty())
        .unwrap_or("")
        .trim();
    let segment = first_line
        .split("&&")
        .map(str::trim)
        .find(|s| {
            let word = s.split_whitespace().next().unwrap_or("");
            !s.is_empty() && !matches!(word, "cd" | "pushd" | "Set-Location" | "export")
        })
        .unwrap_or(first_line);
    let words: Vec<String> = tokens(segment)
        .into_iter()
        .skip_while(|w| is_env_assignment(w))
        .collect();
    let Some(program) = words.first() else {
        return "a command".to_owned();
    };
    let program = file_name(program);
    let program = program
        .strip_suffix(".exe")
        .or_else(|| program.strip_suffix(".EXE"))
        .unwrap_or(program);
    let args: Vec<&str> = words[1..]
        .iter()
        .map(String::as_str)
        .take_while(|w| !matches!(*w, "|" | ";" | "||" | ">" | ">>" | "2>&1"))
        .filter(|w| !w.starts_with('-'))
        .collect();
    let mut out = vec![program.to_owned()];
    if let Some(first) = args.first() {
        out.push(short_path(first, cwd));
        if RUN_WORDS.contains(first)
            && let Some(second) = args.get(1)
        {
            out.push(short_path(second, cwd));
        }
    }
    truncate(&out.join(" "), 60)
}

pub(crate) fn is_env_assignment(w: &str) -> bool {
    match w.split_once('=') {
        Some((k, _)) => {
            !k.is_empty()
                && k.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
                && !k.starts_with(|c: char| c.is_ascii_digit())
        }
        None => false,
    }
}

/// Whitespace-separated words; quotes group words and are removed.
pub(crate) fn tokens(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut quote: Option<char> = None;
    for c in s.chars() {
        match (quote, c) {
            (Some(q), c) if c == q => quote = None,
            (Some(_), c) => cur.push(c),
            (None, '"' | '\'') => quote = Some(c),
            (None, c) if c.is_whitespace() => {
                if !cur.is_empty() {
                    out.push(std::mem::take(&mut cur));
                }
            }
            (None, c) => cur.push(c),
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

fn is_absolute(p: &str) -> bool {
    p.starts_with('/')
        || p.starts_with('~')
        || p.starts_with('\\')
        || p.get(1..3) == Some(":\\")
        || p.get(1..3) == Some(":/")
}

/// Relative to the project when inside it, else just the file name for absolute paths.
fn short_path(p: &str, cwd: Option<&str>) -> String {
    if !is_absolute(p) {
        return p.to_owned();
    }
    let rel = relative(p, cwd);
    if rel != p {
        rel.to_owned()
    } else {
        file_name(p).to_owned()
    }
}

pub(crate) fn file_name(p: &str) -> &str {
    let trimmed = p.trim_end_matches(['/', '\\']);
    trimmed
        .rsplit(['/', '\\'])
        .next()
        .filter(|s| !s.is_empty())
        .unwrap_or(p)
}

/// Last folder of a path: "/Users/me/dev/api/" -> "api".
pub fn last_segment(path: &str) -> String {
    file_name(path).to_owned()
}

/// `path` relative to `cwd` when it is inside it, unchanged otherwise.
pub fn relative<'a>(path: &'a str, cwd: Option<&str>) -> &'a str {
    cwd.and_then(|c| path.strip_prefix(c))
        .filter(|p| p.starts_with(['/', '\\']) || p.is_empty())
        .map(|p| p.trim_start_matches(['/', '\\']))
        .filter(|p| !p.is_empty())
        .unwrap_or(path)
}

/// First line, at most `max` characters, with an ellipsis when cut.
pub fn truncate(s: &str, max: usize) -> String {
    let line = s.lines().next().unwrap_or("");
    if line.chars().count() <= max {
        line.to_owned()
    } else {
        format!("{}…", line.chars().take(max - 1).collect::<String>())
    }
}

/// One-line excerpt of free text, cut on a word boundary near `max` characters.
pub fn excerpt(text: &str, max: usize) -> Option<String> {
    let flat = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if flat.is_empty() {
        return None;
    }
    if flat.chars().count() <= max {
        return Some(flat);
    }
    let cut: String = flat.chars().take(max).collect();
    let cut = match cut.rfind(' ') {
        Some(i) if i > max / 2 => &cut[..i],
        _ => cut.as_str(),
    };
    Some(format!(
        "{}…",
        cut.trim_end_matches([',', '.', ':', ';', ' '])
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tool(name: &str, command: Option<&str>, file: Option<&str>) -> ToolCall {
        ToolCall {
            name: name.into(),
            command: command.map(Into::into),
            file_path: file.map(Into::into),
        }
    }

    fn label(t: ToolCall, cwd: Option<&str>) -> Option<String> {
        action(&t, cwd).map(|a| a.label)
    }

    #[test]
    fn maps_tool_names_to_plain_language() {
        let cwd = Some(r"C:\dev\api");
        assert_eq!(
            label(tool("Edit", None, Some(r"C:\dev\api\src\x.ts")), cwd).unwrap(),
            r"Editing src\x.ts"
        );
        assert_eq!(
            label(tool("Write", None, Some("/other/y.md")), cwd).unwrap(),
            "Editing /other/y.md"
        );
        assert_eq!(
            label(tool("Read", None, Some(r"C:\dev\api\a.rs")), cwd).unwrap(),
            "Reading a.rs"
        );
        assert_eq!(label(tool("Glob", None, None), cwd).unwrap(), "Searching");
        assert_eq!(
            label(tool("WebSearch", None, None), cwd).unwrap(),
            "Browsing"
        );
        assert_eq!(
            label(tool("TodoWrite", None, None), cwd).unwrap(),
            "Updating plan"
        );
        assert_eq!(
            label(tool("update_plan", None, None), cwd).unwrap(),
            "Updating plan"
        );
        assert_eq!(
            label(tool("mcp__claude_ai_Karm__list_projects", None, None), cwd).unwrap(),
            "Using claude ai Karm: list projects"
        );
        assert_eq!(
            label(tool("some_custom_tool", None, None), cwd).unwrap(),
            "Using some custom tool"
        );
    }

    #[test]
    fn internal_tools_are_hidden() {
        assert_eq!(label(tool("wrap_up", None, None), None), None);
        assert_eq!(label(tool("mcp__session__wrap_up", None, None), None), None);
        assert_eq!(label(tool("ToolSearch", None, None), None), None);
    }

    #[test]
    fn shell_commands_keep_the_full_text_for_the_detail_view() {
        let a = action(
            &tool("Bash", Some("cd /repo && npm test -- --watch"), None),
            None,
        )
        .unwrap();
        assert_eq!(a.label, "Running npm test");
        assert_eq!(
            a.command.as_deref(),
            Some("cd /repo && npm test -- --watch")
        );
        assert_eq!(
            action(&tool("Read", None, Some("a")), None)
                .unwrap()
                .command,
            None
        );
    }

    #[test]
    fn summarizes_shell_commands_to_program_and_target() {
        let s = |c: &str| summarize_command(c, Some("/home/me/repo"));
        assert_eq!(s("npm test"), "npm test");
        assert_eq!(s("npm run build -- --prod"), "npm run build");
        assert_eq!(s("FOO=1 BAR=x python script.py --fast"), "python script.py");
        assert_eq!(
            s(r#"cd "/home/me/repo" && git push origin main"#),
            "git push"
        );
        assert_eq!(
            s("/usr/bin/python3 /home/me/repo/tools/gen.py"),
            "python3 tools/gen.py"
        );
        assert_eq!(s(r"C:\Python\python.exe C:\other\job.py"), "python job.py");
        assert_eq!(s("cargo test --lib 2>&1 | tail -5"), "cargo test");
        assert_eq!(s("ls -la"), "ls");
        assert_eq!(s("rm -rf dist/"), "rm dist/");
        assert_eq!(s("\n  echo hi\nsecond line"), "echo hi");
        assert_eq!(s(""), "a command");
    }

    #[test]
    fn excerpts_cut_on_word_boundaries_and_stay_on_one_line() {
        assert_eq!(
            excerpt("  fix the\n tray icon  ", 50).unwrap(),
            "fix the tray icon"
        );
        let long =
            "Please refactor the authentication middleware so that tokens refresh automatically";
        let e = excerpt(long, 50).unwrap();
        assert!(e.chars().count() <= 51, "{e}");
        assert!(e.ends_with('…'));
        assert_eq!(e, "Please refactor the authentication middleware so…");
        assert_eq!(excerpt("   ", 50), None);
    }

    #[test]
    fn paths() {
        assert_eq!(last_segment("/Users/me/dev/api/"), "api");
        assert_eq!(
            relative("/dev/apiary/x", Some("/dev/api")),
            "/dev/apiary/x",
            "prefix must end at a separator"
        );
        assert_eq!(truncate("abcdef", 4), "abc…");
    }
}

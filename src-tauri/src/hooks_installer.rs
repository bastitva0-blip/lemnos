//! Adds or removes the Lemnos permission hook in an agent's settings file.
//!
//! Nothing is written without a preview: `plan_*` computes the new file and a line diff, and
//! `apply` writes it only if the file has not changed since, after backing it up. Other hooks
//! and settings are kept as they are.

use serde::Serialize;
use serde_json::{Map, Value, json};
use std::io;
use std::path::{Path, PathBuf};

const EVENT: &str = "PermissionRequest";

#[derive(Debug)]
pub enum InstallError {
    Io(io::Error),
    /// The settings file is not valid JSON; Lemnos will not touch it.
    InvalidJson(String),
    /// The file is JSON but not shaped like a settings file (e.g. `hooks` is not an object).
    UnexpectedShape(&'static str),
    /// The file changed after the preview was made.
    ChangedSincePreview,
}

impl std::fmt::Display for InstallError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io(e) => write!(f, "Could not read or write the settings file: {e}"),
            Self::InvalidJson(e) => write!(
                f,
                "The settings file is not valid JSON ({e}). Fix it first; Lemnos will not change it."
            ),
            Self::UnexpectedShape(what) => {
                write!(f, "The settings file has an unexpected shape: {what}.")
            }
            Self::ChangedSincePreview => write!(
                f,
                "The settings file changed after the preview. Review the new preview."
            ),
        }
    }
}

impl From<io::Error> for InstallError {
    fn from(e: io::Error) -> Self {
        Self::Io(e)
    }
}

/// A previewed change to the settings file.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Plan {
    pub path: PathBuf,
    /// File contents now; `None` if the file does not exist.
    pub before: Option<String>,
    pub after: String,
    pub diff: Vec<DiffLine>,
    pub changed: bool,
    /// Permission hooks from other tools; how they combine with Lemnos is not documented.
    pub other_hooks: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiffLine {
    /// ' ' unchanged, '+' added, '-' removed.
    pub kind: char,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "state", rename_all = "camelCase")]
pub enum Status {
    NotInstalled,
    Installed {
        command: String,
        timeout: Option<u64>,
    },
}

/// The hook command for a program path, quoted when it contains spaces.
pub fn hook_command(program: &Path) -> String {
    let p = program.display().to_string();
    if p.contains(' ') {
        format!("\"{p}\"")
    } else {
        p
    }
}

/// The program a hook command runs, without the quotes `hook_command` adds.
pub fn program_of(command: &str) -> PathBuf {
    PathBuf::from(command.trim().trim_matches('"'))
}

/// A handler is ours if it runs a program named `lemnos-hook`, wherever it lives.
fn is_ours(handler: &Value) -> bool {
    handler
        .get("command")
        .and_then(Value::as_str)
        .is_some_and(|c| {
            let c = c.trim().trim_matches('"');
            let name = c.rsplit(['/', '\\']).next().unwrap_or(c);
            name == "lemnos-hook" || name == "lemnos-hook.exe"
        })
}

fn read(path: &Path) -> Result<Option<String>, InstallError> {
    match std::fs::read_to_string(path) {
        Ok(s) => Ok(Some(s)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.into()),
    }
}

fn parse(text: Option<&str>) -> Result<Map<String, Value>, InstallError> {
    let Some(text) = text.filter(|t| !t.trim().is_empty()) else {
        return Ok(Map::new());
    };
    match serde_json::from_str(text).map_err(|e| InstallError::InvalidJson(e.to_string()))? {
        Value::Object(m) => Ok(m),
        _ => Err(InstallError::UnexpectedShape(
            "the top level is not an object",
        )),
    }
}

/// The groups array for the permission event, created if missing.
fn groups(root: &mut Map<String, Value>) -> Result<&mut Vec<Value>, InstallError> {
    let hooks = root.entry("hooks").or_insert_with(|| json!({}));
    let hooks = hooks
        .as_object_mut()
        .ok_or(InstallError::UnexpectedShape("`hooks` is not an object"))?;
    hooks
        .entry(EVENT)
        .or_insert_with(|| json!([]))
        .as_array_mut()
        .ok_or(InstallError::UnexpectedShape(
            "`hooks.PermissionRequest` is not a list",
        ))
}

/// Removes our handlers; drops groups left empty. Returns how many other handlers remain.
fn remove_ours(groups: &mut Vec<Value>) -> usize {
    let mut others = 0;
    groups.retain_mut(|g| {
        let Some(hs) = g.get_mut("hooks").and_then(Value::as_array_mut) else {
            return true; // not ours to judge
        };
        let had = hs.len();
        hs.retain(|h| !is_ours(h));
        others += hs.len();
        !(hs.is_empty() && had > 0)
    });
    others
}

fn finish(path: &Path, before: Option<String>, root: Map<String, Value>, others: usize) -> Plan {
    let after = serde_json::to_string_pretty(&Value::Object(root)).unwrap_or_default() + "\n";
    let changed = match &before {
        Some(b) => {
            serde_json::from_str::<Value>(b).ok() != serde_json::from_str::<Value>(&after).ok()
        }
        None => true,
    };
    Plan {
        path: path.to_owned(),
        diff: diff(before.as_deref().unwrap_or(""), &after),
        before,
        after,
        changed,
        other_hooks: others,
    }
}

/// Preview adding (or updating) the Lemnos hook.
pub fn plan_install(path: &Path, command: &str, timeout_secs: u64) -> Result<Plan, InstallError> {
    let before = read(path)?;
    let mut root = parse(before.as_deref())?;
    let gs = groups(&mut root)?;
    let others = remove_ours(gs);
    gs.push(json!({
        "matcher": "*",
        "hooks": [{ "type": "command", "command": command, "timeout": timeout_secs }]
    }));
    Ok(finish(path, before, root, others))
}

/// Preview removing every Lemnos hook, leaving everything else.
pub fn plan_uninstall(path: &Path) -> Result<Plan, InstallError> {
    let before = read(path)?;
    let mut root = parse(before.as_deref())?;
    let mut others = 0;
    if let Some(hooks) = root.get_mut("hooks").and_then(Value::as_object_mut)
        && let Some(gs) = hooks.get_mut(EVENT).and_then(Value::as_array_mut)
    {
        others = remove_ours(gs);
        if gs.is_empty() {
            hooks.remove(EVENT);
            if hooks.is_empty() {
                root.remove("hooks");
            }
        }
    }
    let mut plan = finish(path, before, root, others);
    if plan.before.is_none() {
        plan.changed = false; // nothing to remove; do not create a file
    }
    Ok(plan)
}

/// Writes a previewed plan. Backs up the existing file first and returns the backup path.
pub fn apply(plan: &Plan) -> Result<Option<PathBuf>, InstallError> {
    if read(&plan.path)? != plan.before {
        return Err(InstallError::ChangedSincePreview);
    }
    if !plan.changed {
        return Ok(None);
    }
    let backup = match &plan.before {
        Some(text) => {
            let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S");
            let mut name = plan.path.file_name().unwrap_or_default().to_os_string();
            name.push(format!(".lemnos-backup-{stamp}"));
            let b = plan.path.with_file_name(name);
            std::fs::write(&b, text)?;
            Some(b)
        }
        None => None,
    };
    if let Some(dir) = plan.path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    // Write beside the target, then rename, so a crash never leaves a half-written settings file.
    let tmp = plan.path.with_extension("json.lemnos-tmp");
    std::fs::write(&tmp, &plan.after)?;
    std::fs::rename(&tmp, &plan.path)?;
    Ok(backup)
}

pub fn status(path: &Path) -> Result<Status, InstallError> {
    let root = parse(read(path)?.as_deref())?;
    let ours = root
        .get("hooks")
        .and_then(|h| h.get(EVENT))
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|g| g.get("hooks").and_then(Value::as_array))
        .flatten()
        .find(|h| is_ours(h));
    Ok(match ours {
        Some(h) => Status::Installed {
            command: h["command"].as_str().unwrap_or_default().to_owned(),
            timeout: h.get("timeout").and_then(Value::as_u64),
        },
        None => Status::NotInstalled,
    })
}

/// Line diff by longest common subsequence; settings files are small.
pub fn diff(a: &str, b: &str) -> Vec<DiffLine> {
    let (a, b): (Vec<&str>, Vec<&str>) = (a.lines().collect(), b.lines().collect());
    let mut lcs = vec![vec![0u32; b.len() + 1]; a.len() + 1];
    for i in (0..a.len()).rev() {
        for j in (0..b.len()).rev() {
            lcs[i][j] = if a[i] == b[j] {
                lcs[i + 1][j + 1] + 1
            } else {
                lcs[i + 1][j].max(lcs[i][j + 1])
            };
        }
    }
    let line = |kind, text: &str| DiffLine {
        kind,
        text: text.to_owned(),
    };
    let (mut i, mut j, mut out) = (0, 0, Vec::new());
    while i < a.len() || j < b.len() {
        if i < a.len() && j < b.len() && a[i] == b[j] {
            out.push(line(' ', a[i]));
            (i, j) = (i + 1, j + 1);
        } else if j < b.len() && (i == a.len() || lcs[i][j + 1] >= lcs[i + 1][j]) {
            out.push(line('+', b[j]));
            j += 1;
        } else {
            out.push(line('-', a[i]));
            i += 1;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const CMD: &str = "/home/me/.local/share/lemnos/bin/lemnos-hook";

    struct Tmp(PathBuf);
    impl Tmp {
        fn new(contents: Option<&str>) -> Self {
            use std::sync::atomic::{AtomicU32, Ordering};
            static N: AtomicU32 = AtomicU32::new(0);
            let dir = std::env::temp_dir().join(format!(
                "lemnos-install-test-{}-{}",
                std::process::id(),
                N.fetch_add(1, Ordering::Relaxed)
            ));
            std::fs::create_dir_all(&dir).unwrap();
            let path = dir.join("settings.json");
            if let Some(c) = contents {
                std::fs::write(&path, c).unwrap();
            }
            Self(path)
        }
        fn text(&self) -> String {
            std::fs::read_to_string(&self.0).unwrap()
        }
        fn json(&self) -> Value {
            serde_json::from_str(&self.text()).unwrap()
        }
    }
    impl Drop for Tmp {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(self.0.parent().unwrap());
        }
    }

    const EXISTING: &str = r#"{
  "model": "opus",
  "permissions": { "allow": ["Bash(npm test)"] },
  "hooks": {
    "PermissionRequest": [
      { "matcher": "Bash", "hooks": [{ "type": "command", "command": "other-tool" }] }
    ],
    "Stop": [{ "hooks": [{ "type": "command", "command": "notify" }] }]
  }
}
"#;

    #[test]
    fn install_merges_backs_up_and_keeps_everything_else() {
        let f = Tmp::new(Some(EXISTING));
        let plan = plan_install(&f.0, CMD, 40).unwrap();
        assert!(plan.changed);
        assert_eq!(plan.other_hooks, 1);
        assert!(
            plan.diff
                .iter()
                .any(|l| l.kind == '+' && l.text.contains("lemnos-hook"))
        );
        assert_eq!(f.text(), EXISTING, "a preview writes nothing");

        let backup = apply(&plan).unwrap().expect("existing file is backed up");
        assert_eq!(std::fs::read_to_string(&backup).unwrap(), EXISTING);
        let v = f.json();
        assert_eq!(v["model"], "opus");
        assert_eq!(v["permissions"]["allow"][0], "Bash(npm test)");
        assert_eq!(v["hooks"]["Stop"][0]["hooks"][0]["command"], "notify");
        let groups = v["hooks"]["PermissionRequest"].as_array().unwrap();
        assert_eq!(groups[0]["hooks"][0]["command"], "other-tool");
        assert_eq!(
            groups[1],
            json!({ "matcher": "*", "hooks": [{ "type": "command", "command": CMD, "timeout": 40 }] })
        );
        // Key order is kept, so the diff only shows the new hook.
        assert!(f.text().find("\"model\"").unwrap() < f.text().find("\"hooks\"").unwrap());
        assert_eq!(
            status(&f.0).unwrap(),
            Status::Installed {
                command: CMD.into(),
                timeout: Some(40)
            }
        );
    }

    #[test]
    fn reinstalling_updates_in_place_without_duplicates() {
        let f = Tmp::new(Some(EXISTING));
        apply(&plan_install(&f.0, "/old/place/lemnos-hook", 40).unwrap()).unwrap();
        apply(&plan_install(&f.0, CMD, 70).unwrap()).unwrap();
        let groups = f.json()["hooks"]["PermissionRequest"]
            .as_array()
            .unwrap()
            .clone();
        assert_eq!(groups.len(), 2);
        assert_eq!(groups[1]["hooks"][0]["timeout"], 70);
        assert!(
            !plan_install(&f.0, CMD, 70).unwrap().changed,
            "same install again is a no-op"
        );
    }

    #[test]
    fn uninstall_restores_the_original_settings() {
        let f = Tmp::new(Some(EXISTING));
        apply(&plan_install(&f.0, CMD, 40).unwrap()).unwrap();
        apply(&plan_uninstall(&f.0).unwrap()).unwrap();
        assert_eq!(f.json(), serde_json::from_str::<Value>(EXISTING).unwrap());
        assert_eq!(status(&f.0).unwrap(), Status::NotInstalled);
    }

    #[test]
    fn missing_file_is_created_and_uninstall_leaves_it_clean() {
        let f = Tmp::new(None);
        assert!(!plan_uninstall(&f.0).unwrap().changed, "nothing to remove");
        let plan = plan_install(&f.0, CMD, 40).unwrap();
        assert_eq!(apply(&plan).unwrap(), None, "no backup for a new file");
        apply(&plan_uninstall(&f.0).unwrap()).unwrap();
        assert_eq!(f.json(), json!({}));
    }

    #[test]
    fn invalid_or_odd_files_are_never_touched() {
        let f = Tmp::new(Some("{ not json"));
        assert!(matches!(
            plan_install(&f.0, CMD, 40),
            Err(InstallError::InvalidJson(_))
        ));
        let f = Tmp::new(Some(r#"{"hooks": []}"#));
        assert!(matches!(
            plan_install(&f.0, CMD, 40),
            Err(InstallError::UnexpectedShape(_))
        ));
        let f = Tmp::new(Some("[1]"));
        assert!(matches!(
            plan_install(&f.0, CMD, 40),
            Err(InstallError::UnexpectedShape(_))
        ));
    }

    #[test]
    fn apply_refuses_when_the_file_changed_after_preview() {
        let f = Tmp::new(Some(EXISTING));
        let plan = plan_install(&f.0, CMD, 40).unwrap();
        std::fs::write(&f.0, "{}").unwrap();
        assert!(matches!(
            apply(&plan),
            Err(InstallError::ChangedSincePreview)
        ));
        assert_eq!(f.text(), "{}");
    }

    #[test]
    fn commands_with_spaces_are_quoted_and_still_recognised() {
        let cmd = hook_command(Path::new(
            r"C:\Users\A B\AppData\Local\lemnos\bin\lemnos-hook.exe",
        ));
        assert_eq!(
            cmd,
            r#""C:\Users\A B\AppData\Local\lemnos\bin\lemnos-hook.exe""#
        );
        assert!(is_ours(&json!({ "command": cmd })));
        assert_eq!(
            program_of(&cmd),
            PathBuf::from(r"C:\Users\A B\AppData\Local\lemnos\bin\lemnos-hook.exe")
        );
        assert!(!is_ours(&json!({ "command": "not-lemnos-hook-wrapper" })));
    }

    #[test]
    fn diff_marks_added_and_removed_lines() {
        let d = diff("a\nb\nc", "a\nx\nc");
        let kinds: String = d.iter().map(|l| l.kind).collect();
        assert_eq!(kinds, " +- ");
    }
}

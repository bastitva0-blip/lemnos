//! Where Claude Code keeps transcripts, and how a transcript file maps to a session.

use std::ffi::OsStr;
use std::path::{Component, Path, PathBuf};

/// Transcript roots in priority order: a manual override from Settings, then
/// `$CLAUDE_CONFIG_DIR/projects`, then `<home>/.claude/projects`.
pub fn claude_projects_roots(
    override_dir: Option<&Path>,
    config_dir_env: Option<&OsStr>,
    home: Option<&Path>,
) -> Vec<PathBuf> {
    if let Some(dir) = override_dir {
        return vec![dir.to_path_buf()];
    }
    if let Some(dir) = config_dir_env.filter(|d| !d.is_empty()) {
        return vec![PathBuf::from(dir).join("projects")];
    }
    home.map(|h| vec![h.join(".claude").join("projects")])
        .unwrap_or_default()
}

/// Roots for this machine, reading the environment and home directory.
pub fn default_roots(override_dir: Option<&Path>) -> Vec<PathBuf> {
    claude_projects_roots(
        override_dir,
        std::env::var_os("CLAUDE_CONFIG_DIR").as_deref(),
        dirs::home_dir().as_deref(),
    )
}

/// Claude Code's user settings file: `$CLAUDE_CONFIG_DIR/settings.json`, else `<home>/.claude/settings.json`.
pub fn claude_settings_file() -> Option<PathBuf> {
    match std::env::var_os("CLAUDE_CONFIG_DIR").filter(|d| !d.is_empty()) {
        Some(dir) => Some(PathBuf::from(dir).join("settings.json")),
        None => dirs::home_dir().map(|h| h.join(".claude").join("settings.json")),
    }
}

/// Session id for a transcript file under `root`.
///
/// `<root>/<project>/<id>.jsonl` is the main transcript. Anything deeper under
/// `<root>/<project>/<id>/` (subagents, workflows) belongs to the same session.
/// Returns `None` for files outside that layout.
pub fn session_key(root: &Path, file: &Path) -> Option<String> {
    if file.extension() != Some(OsStr::new("jsonl")) {
        return None;
    }
    let rel = file.strip_prefix(root).ok()?;
    let parts: Vec<&OsStr> = rel
        .components()
        .filter_map(|c| match c {
            Component::Normal(p) => Some(p),
            _ => None,
        })
        .collect();
    match parts.as_slice() {
        [_project, file] => Path::new(file)
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned()),
        [_project, dir, _, ..] => Some(dir.to_string_lossy().into_owned()),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn override_wins() {
        let roots = claude_projects_roots(
            Some(Path::new("/custom")),
            Some(OsStr::new("/cfg")),
            Some(Path::new("/home/me")),
        );
        assert_eq!(roots, vec![PathBuf::from("/custom")]);
    }

    #[test]
    fn config_dir_env_beats_home_and_empty_env_is_ignored() {
        let roots =
            claude_projects_roots(None, Some(OsStr::new("/cfg")), Some(Path::new("/home/me")));
        assert_eq!(roots, vec![PathBuf::from("/cfg").join("projects")]);
        let roots = claude_projects_roots(None, Some(OsStr::new("")), Some(Path::new("/home/me")));
        assert_eq!(
            roots,
            vec![PathBuf::from("/home/me").join(".claude").join("projects")]
        );
    }

    #[test]
    fn no_home_means_no_roots() {
        assert!(claude_projects_roots(None, None, None).is_empty());
    }

    #[test]
    fn session_key_for_main_and_nested_transcripts() {
        let root = PathBuf::from("projects");
        let main = root.join("C--dev-api").join("abc-123.jsonl");
        let sub = root
            .join("C--dev-api")
            .join("abc-123")
            .join("subagents")
            .join("agent-1.jsonl");
        let wf = root
            .join("C--dev-api")
            .join("abc-123")
            .join("subagents")
            .join("workflows")
            .join("wf_1")
            .join("a.jsonl");
        assert_eq!(session_key(&root, &main).as_deref(), Some("abc-123"));
        assert_eq!(session_key(&root, &sub).as_deref(), Some("abc-123"));
        assert_eq!(session_key(&root, &wf).as_deref(), Some("abc-123"));
    }

    #[test]
    fn session_key_rejects_other_files() {
        let root = PathBuf::from("projects");
        assert_eq!(session_key(&root, &root.join("top.jsonl")), None);
        assert_eq!(
            session_key(&root, &root.join("p").join("abc").join("x.json")),
            None
        );
        assert_eq!(session_key(&root, Path::new("elsewhere/p/abc.jsonl")), None);
    }
}

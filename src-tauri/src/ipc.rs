//! Tauri commands and events for the UI.

use crate::hook_protocol::Reply;
use crate::hook_server::{HookServer, Outcome, Request, ServerEvent};
use crate::hooks_installer::{self, Plan, Status as HookStatus};
use crate::model::PendingApproval;
use crate::model::{SessionDetail, Snapshot};
use crate::patterns::{self, Pattern, Patterns};
use crate::watcher::Engine;
use serde::Serialize;
use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, State};

// Async so they run off the main thread: during the first scan they wait for the engine lock.
#[tauri::command]
pub async fn get_snapshot(
    engine: State<'_, Arc<Engine>>,
    approvals: State<'_, Arc<Approvals>>,
) -> Result<Snapshot, ()> {
    Ok(approvals.snapshot(&engine))
}

#[tauri::command]
pub async fn get_session_detail(
    engine: State<'_, Arc<Engine>>,
    id: String,
) -> Result<Option<SessionDetail>, ()> {
    Ok(engine.detail(&id))
}

#[tauri::command]
pub async fn rescan(engine: State<'_, Arc<Engine>>) -> Result<(), ()> {
    let engine = Arc::clone(&engine);
    // Runs off the UI thread; a full scan can take a few seconds on large logs.
    std::thread::spawn(move || engine.scan());
    Ok(())
}

/// How long a request waits in Lemnos before the agent falls back to its own prompt.
const WAIT: Duration = Duration::from_secs(30);
/// The hook entry's own timeout: longer than the wait, so the agent never cuts it short.
const HOOK_TIMEOUT_SECS: u64 = WAIT.as_secs() + 10;

/// Requests kept in the history list (this run only).
const HISTORY: usize = 200;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryEntry {
    #[serde(flatten)]
    pub approval: PendingApproval,
    pub session_id: Option<String>,
    pub outcome: Outcome,
    pub decided_at: chrono::DateTime<chrono::Utc>,
}

/// Pending permission requests and the server that receives them.
pub struct Approvals {
    server: Option<HookServer>,
    pending: Mutex<Vec<Request>>,
    patterns: Mutex<Patterns>,
    // shortcut: history lives in memory and is lost on quit; persist it if users ask for older entries.
    history: Mutex<VecDeque<HistoryEntry>>,
    /// Re-read at start and after the hook is installed or removed.
    hook_installed: std::sync::atomic::AtomicBool,
}

impl Approvals {
    fn record(&self, r: &Request, outcome: Outcome) {
        let mut h = self.history.lock().unwrap();
        h.push_front(HistoryEntry {
            approval: crate::approvals::pending(r),
            session_id: r.session_id.clone(),
            outcome,
            decided_at: chrono::Utc::now(),
        });
        h.truncate(HISTORY);
    }

    /// Starts the hook server. If it cannot start, approvals stay off and hooks fall through.
    pub fn start(engine: Arc<Engine>, patterns_file: Option<PathBuf>) -> Arc<Self> {
        let this = Arc::new_cyclic(|weak: &std::sync::Weak<Approvals>| {
            let (w1, w2) = (weak.clone(), weak.clone());
            let server = HookServer::start_with_policy(
                WAIT,
                move |r| {
                    w1.upgrade()
                        .is_some_and(|a| a.patterns.lock().unwrap().allows(r))
                },
                move |e| {
                    let Some(this) = w2.upgrade() else { return };
                    match e {
                        ServerEvent::Requested(r) => this.pending.lock().unwrap().push(r),
                        ServerEvent::Resolved { id, outcome } => {
                            let mut pending = this.pending.lock().unwrap();
                            if let Some(i) = pending.iter().position(|r| r.id == id) {
                                let r = pending.remove(i);
                                drop(pending);
                                this.record(&r, outcome);
                            }
                        }
                        ServerEvent::AutoAllowed(r) => this.record(&r, Outcome::AutoAllowed),
                    }
                    engine.dirty.store(true, Ordering::Release);
                },
            )
            .ok();
            Approvals {
                server,
                pending: Mutex::default(),
                patterns: Mutex::new(patterns_file.map(Patterns::load).unwrap_or_default()),
                history: Mutex::default(),
                hook_installed: Default::default(),
            }
        });
        this.refresh_hook_status();
        // Refresh the installed copy of the hook program after an update.
        let _ = hook_program();
        if let (Some(server), Some(file)) = (&this.server, crate::hook_protocol::runtime_file()) {
            let _ = server.write_runtime_file(&file);
        }
        this
    }

    pub fn snapshot(&self, engine: &Engine) -> Snapshot {
        let mut snap = engine.snapshot();
        crate::approvals::apply(
            &mut snap,
            &self.pending.lock().unwrap(),
            self.hook_installed.load(Ordering::Relaxed),
        );
        snap
    }

    fn refresh_hook_status(&self) {
        let installed = settings_file()
            .ok()
            .and_then(|f| hooks_installer::status(&f).ok())
            .is_some_and(|s| matches!(s, HookStatus::Installed { .. }));
        self.hook_installed.store(installed, Ordering::Relaxed);
    }
}

#[tauri::command]
pub async fn decide_approval(
    approvals: State<'_, Arc<Approvals>>,
    id: u64,
    allow: bool,
) -> Result<bool, ()> {
    let reply = if allow {
        Reply::Allow
    } else {
        Reply::Deny {
            message: "Denied in Lemnos.".into(),
        }
    };
    Ok(approvals
        .server
        .as_ref()
        .is_some_and(|s| s.decide(id, reply)))
}

/// Saves an "always allow" pattern for a pending request and approves it.
#[tauri::command]
pub async fn always_allow(
    approvals: State<'_, Arc<Approvals>>,
    id: u64,
    matcher: String,
) -> Result<(), String> {
    let request = approvals
        .pending
        .lock()
        .unwrap()
        .iter()
        .find(|r| r.id == id)
        .cloned()
        .ok_or("This request was already answered.")?;
    if let Some(why) = patterns::refuse(&request, &matcher) {
        return Err(why.into());
    }
    approvals
        .patterns
        .lock()
        .unwrap()
        .add(&request.tool, &matcher)
        .map_err(|e| e.to_string())?;
    if let Some(s) = &approvals.server {
        s.decide(id, Reply::Allow);
    }
    Ok(())
}

#[tauri::command]
pub async fn list_patterns(approvals: State<'_, Arc<Approvals>>) -> Result<Vec<Pattern>, ()> {
    Ok(approvals.patterns.lock().unwrap().list.clone())
}

#[tauri::command]
pub async fn remove_pattern(
    approvals: State<'_, Arc<Approvals>>,
    tool: String,
    matcher: String,
) -> Result<(), String> {
    approvals
        .patterns
        .lock()
        .unwrap()
        .remove(&tool, &matcher)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn approval_history(
    approvals: State<'_, Arc<Approvals>>,
) -> Result<Vec<HistoryEntry>, ()> {
    Ok(approvals.history.lock().unwrap().iter().cloned().collect())
}

/// Copies the hook program to a fixed per-user path, so the settings entry survives app updates.
fn hook_program() -> Result<PathBuf, String> {
    let name = if cfg!(windows) {
        "lemnos-hook.exe"
    } else {
        "lemnos-hook"
    };
    let bundled = std::env::current_exe()
        .map_err(|e| e.to_string())?
        .with_file_name(name);
    let shim = dirs::data_local_dir()
        .ok_or("No local app data folder")?
        .join("lemnos")
        .join("bin")
        .join(name);
    if bundled.exists() {
        std::fs::create_dir_all(shim.parent().unwrap()).map_err(|e| e.to_string())?;
        // A running hook locks the file on Windows; the existing copy is then kept.
        let _ = std::fs::copy(&bundled, &shim);
    }
    if shim.exists() {
        Ok(shim)
    } else {
        Err("The lemnos-hook program was not found next to Lemnos.".into())
    }
}

fn settings_file() -> Result<PathBuf, String> {
    crate::paths::claude_settings_file().ok_or_else(|| "No home folder".into())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HookState {
    #[serde(flatten)]
    pub status: HookStatus,
    /// False when the settings entry points to a program that no longer exists.
    pub program_found: bool,
}

#[tauri::command]
pub async fn hooks_status() -> Result<HookState, String> {
    let status = hooks_installer::status(&settings_file()?).map_err(|e| e.to_string())?;
    let program_found = match &status {
        HookStatus::Installed { command, .. } => hooks_installer::program_of(command).exists(),
        HookStatus::NotInstalled => true,
    };
    Ok(HookState {
        status,
        program_found,
    })
}

/// Launch at login. Off unless the user turns it on; development builds never register.
#[tauri::command]
pub async fn get_autostart(app: AppHandle) -> Result<bool, String> {
    use tauri_plugin_autostart::ManagerExt;
    app.autolaunch().is_enabled().map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn set_autostart(app: AppHandle, enabled: bool) -> Result<(), String> {
    use tauri_plugin_autostart::ManagerExt;
    if cfg!(debug_assertions) {
        return Err("Start at login is not available in development builds.".into());
    }
    let launcher = app.autolaunch();
    if enabled {
        launcher.enable()
    } else {
        launcher.disable()
    }
    .map_err(|e| e.to_string())
}

fn first_run_marker(app: &AppHandle) -> Option<PathBuf> {
    use tauri::Manager;
    app.path()
        .app_config_dir()
        .ok()
        .map(|d| d.join("first-run-done"))
}

#[tauri::command]
pub async fn first_run_needed(app: AppHandle) -> Result<bool, ()> {
    Ok(first_run_marker(&app).is_some_and(|m| !m.exists()))
}

#[tauri::command]
pub async fn first_run_done(app: AppHandle) -> Result<(), String> {
    let marker = first_run_marker(&app).ok_or("No app config folder")?;
    if let Some(dir) = marker.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    std::fs::write(marker, b"").map_err(|e| e.to_string())
}

/// Computes the change without writing anything.
#[tauri::command]
pub async fn hooks_preview(install: bool) -> Result<Plan, String> {
    let file = settings_file()?;
    let plan = if install {
        let cmd = hooks_installer::hook_command(&hook_program()?);
        hooks_installer::plan_install(&file, &cmd, HOOK_TIMEOUT_SECS)
    } else {
        hooks_installer::plan_uninstall(&file)
    };
    plan.map_err(|e| e.to_string())
}

/// Writes the change the user confirmed. `after` is the previewed text: if a fresh plan differs,
/// nothing is written and the user is asked to review again.
#[tauri::command]
pub async fn hooks_apply(
    approvals: State<'_, Arc<Approvals>>,
    install: bool,
    after: String,
) -> Result<Option<PathBuf>, String> {
    let plan = hooks_preview(install).await?;
    if plan.after != after {
        return Err(hooks_installer::InstallError::ChangedSincePreview.to_string());
    }
    let backup = hooks_installer::apply(&plan).map_err(|e| e.to_string());
    approvals.refresh_hook_status();
    backup
}

/// Scans, starts watching, and pushes `sessions:update` to the UI: right away when state
/// changes (at most 4 times a second) and once a second otherwise, so statuses and
/// activity lines age even when no file changes.
pub fn start(app: AppHandle, engine: Arc<Engine>, approvals: Arc<Approvals>) {
    std::thread::spawn(move || {
        engine.scan();
        engine.watch();
        let mut last = Instant::now() - Duration::from_secs(1);
        loop {
            std::thread::sleep(Duration::from_millis(250));
            let changed = engine.dirty.swap(false, Ordering::AcqRel);
            if changed || last.elapsed() >= Duration::from_secs(1) {
                // shortcut: sends the full snapshot, not a diff; fine for dozens of sessions, revisit if payloads grow.
                let snapshot = approvals.snapshot(&engine);
                crate::windows::update_tray(&app, &snapshot.totals);
                let _ = app.emit("sessions:update", snapshot);
                last = Instant::now();
            }
        }
    });
}

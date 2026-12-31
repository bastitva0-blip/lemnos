//! Tauri commands and events for the UI.

use crate::history::{History, HistoryEntry};
use crate::hook_protocol::Reply;
use crate::hook_server::{Auto, HookServer, Outcome, Request, ServerEvent, Source, UserInput};
use crate::hooks_installer::{self, Plan, Status as HookStatus};
use crate::model::{SessionDetail, Snapshot};
use crate::past::{PastSession, PastSessions};
use crate::patterns::{self, Pattern, Patterns};
use crate::prefs::Prefs;
use crate::watcher::Engine;
use chrono::Timelike;
use serde::Serialize;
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

/// Pending permission requests and the server that receives them.
pub struct Approvals {
    server: Option<HookServer>,
    pending: Mutex<Vec<Request>>,
    patterns: Mutex<Patterns>,
    history: Mutex<History>,
    prefs: Mutex<Prefs>,
    prefs_file: Option<PathBuf>,
    past: Mutex<PastSessions>,
    /// Re-read at start and after the hook is installed or removed.
    hook_installed: std::sync::atomic::AtomicBool,
}

impl Approvals {
    fn record(&self, r: &Request, outcome: Outcome, source: Source) {
        let entry = HistoryEntry {
            approval: crate::approvals::pending(r),
            session_id: r.session_id.clone(),
            outcome,
            source,
            decided_at: chrono::Utc::now(),
        };
        // A failed write keeps the entry in memory; the next write retries the whole list.
        let _ = self.history.lock().unwrap().push(entry);
    }

    /// On quit: requests still waiting fall back to the agent's own prompt.
    pub fn close(&self, engine: &Engine) {
        let pending = std::mem::take(&mut *self.pending.lock().unwrap());
        for r in &pending {
            self.record(r, Outcome::NoDecision, Source::AppClosed);
        }
        self.index(engine);
    }

    /// Copies every session the engine has read into Lemnos's own index and saves it.
    fn index(&self, engine: &Engine) {
        let mut past = self.past.lock().unwrap();
        past.merge(engine.all_sessions());
        let _ = past.save();
    }

    /// Starts the hook server. If it cannot start, approvals stay off and hooks fall through.
    pub fn start(engine: Arc<Engine>, config_dir: Option<PathBuf>) -> Arc<Self> {
        let file = |name: &str| config_dir.as_ref().map(|d| d.join(name));
        let prefs_file = file("settings.json");
        let prefs = prefs_file
            .as_deref()
            .map(crate::prefs::load)
            .unwrap_or_default();
        let wait = Duration::from_secs(prefs.wait_secs);
        let policy_engine = engine.clone();
        let this = Arc::new_cyclic(|weak: &std::sync::Weak<Approvals>| {
            let (w1, w2) = (weak.clone(), weak.clone());
            let server = HookServer::start_with_policy(
                wait,
                move |r| {
                    let a = w1.upgrade()?;
                    a.policy(&policy_engine, r)
                },
                move |e| {
                    let Some(this) = w2.upgrade() else { return };
                    match e {
                        ServerEvent::Requested(r) => this.pending.lock().unwrap().push(r),
                        ServerEvent::Resolved {
                            id,
                            outcome,
                            source,
                        } => {
                            let mut pending = this.pending.lock().unwrap();
                            if let Some(i) = pending.iter().position(|r| r.id == id) {
                                let r = pending.remove(i);
                                drop(pending);
                                this.record(&r, outcome, source);
                            }
                        }
                        ServerEvent::Auto {
                            request,
                            outcome,
                            source,
                        } => this.record(&request, outcome, source),
                    }
                    engine.dirty.store(true, Ordering::Release);
                },
            )
            .ok();
            Approvals {
                server,
                pending: Mutex::default(),
                patterns: Mutex::new(
                    file("patterns.json")
                        .map(Patterns::load)
                        .unwrap_or_default(),
                ),
                history: Mutex::new(file("history.json").map(History::load).unwrap_or_default()),
                prefs: Mutex::new(prefs),
                prefs_file,
                past: Mutex::new(
                    file("sessions.json")
                        .map(PastSessions::load)
                        .unwrap_or_default(),
                ),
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

    /// Budget first (a reached cap stops everything when auto-deny is on), then patterns.
    fn policy(&self, engine: &Engine, r: &Request) -> Option<Auto> {
        let prefs = self.prefs();
        if prefs.auto_deny_at_cap {
            let snap = engine.snapshot();
            let session = r
                .session_id
                .as_deref()
                .and_then(|id| snap.sessions.iter().find(|s| s.id == id))
                .and_then(|s| s.cost_usd);
            if let Some(message) = prefs.over_cap(snap.totals.today_usd, session) {
                return Some(Auto::DenyBudget { message });
            }
        }
        let pattern_id = self.patterns.lock().unwrap().allows(r)?;
        Some(Auto::Allow { pattern_id })
    }

    pub fn prefs(&self) -> Prefs {
        self.prefs.lock().unwrap().clone()
    }

    /// Saves new settings and applies the ones the server uses.
    pub fn set_prefs(&self, p: Prefs) -> Result<Prefs, String> {
        let p = p.normalized();
        if let Some(f) = &self.prefs_file {
            crate::prefs::save(f, &p).map_err(|e| e.to_string())?;
        }
        *self.prefs.lock().unwrap() = p.clone();
        if let Some(s) = &self.server {
            s.set_wait(Duration::from_secs(p.wait_secs));
            if let Some(file) = crate::hook_protocol::runtime_file() {
                let _ = s.write_runtime_file(&file);
            }
        }
        Ok(p)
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
    via: UserInput,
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
        .is_some_and(|s| s.decide(id, reply, via)))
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
        s.decide(id, Reply::Allow, UserInput::Click);
    }
    Ok(())
}

#[tauri::command]
pub async fn get_prefs(approvals: State<'_, Arc<Approvals>>) -> Result<Prefs, ()> {
    Ok(approvals.prefs())
}

#[tauri::command]
pub async fn set_prefs(
    app: AppHandle,
    approvals: State<'_, Arc<Approvals>>,
    prefs: Prefs,
) -> Result<Prefs, String> {
    let p = approvals.set_prefs(prefs)?;
    prefs_changed(&app, &p);
    Ok(p)
}

/// Tells every window and the tray menu about new settings.
fn prefs_changed(app: &AppHandle, p: &Prefs) {
    crate::windows::set_pause_checked(app, p.pause_alerts);
    let _ = app.emit("prefs:update", p);
}

/// Shows one alert as a desktop notification. A click opens its session (see below).
fn notify(app: &AppHandle, alert: &crate::alerts::Alert) {
    use tauri_plugin_notification::NotificationExt;
    let mut n = app
        .notification()
        .builder()
        .title(&alert.title)
        .body(&alert.body);
    if let Some(id) = &alert.session_id {
        n = n.extra("sessionId", id);
    }
    let _ = n.show();
}

/// A click on a notification opens its session's detail, which shows the approval; without a
/// session (a daily budget alert) it opens the oldest waiting approval, or just the window.
pub fn on_notification_click(app: &AppHandle) {
    use tauri::Manager;
    use tauri_plugin_notification::NotificationExt;
    let handle = app.clone();
    let _ = app.notification().on_action(move |a| {
        if a.action_id() != "tap" {
            return;
        }
        let session = a
            .notification()
            .and_then(|n| n.extra().get("sessionId"))
            .and_then(|v| v.as_str())
            .map(str::to_owned)
            .or_else(|| {
                let approvals = handle.state::<Arc<Approvals>>();
                let pending = approvals.pending.lock().unwrap();
                pending
                    .iter()
                    .min_by_key(|r| r.received_at)
                    .and_then(|r| r.session_id.clone())
            });
        match session {
            Some(id) => crate::windows::show_main_at(&handle, crate::windows::Open::Session(&id)),
            None => crate::windows::show_main(&handle),
        }
    });
}

/// The tray's "Pause alerts" item.
pub fn toggle_pause(app: &AppHandle) {
    use tauri::Manager;
    let approvals = app.state::<Arc<Approvals>>();
    let mut p = approvals.prefs();
    p.pause_alerts = !p.pause_alerts;
    if let Ok(p) = approvals.set_prefs(p) {
        prefs_changed(app, &p);
    }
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
    Ok(approvals
        .history
        .lock()
        .unwrap()
        .list
        .iter()
        .cloned()
        .collect())
}

#[tauri::command]
pub async fn past_sessions(
    engine: State<'_, Arc<Engine>>,
    approvals: State<'_, Arc<Approvals>>,
) -> Result<Vec<PastSession>, ()> {
    approvals.index(&engine);
    Ok(approvals.past.lock().unwrap().list())
}

/// A session's detail from the logs, reading its transcript again if the scan skipped it.
/// `None` when the agent has deleted the transcript.
#[tauri::command]
pub async fn past_session_detail(
    engine: State<'_, Arc<Engine>>,
    approvals: State<'_, Arc<Approvals>>,
    id: String,
) -> Result<Option<SessionDetail>, ()> {
    if let Some(d) = engine.detail(&id) {
        return Ok(Some(d));
    }
    let path = approvals.past.lock().unwrap().transcript(&id);
    Ok(path
        .filter(|p| engine.load_transcript(p))
        .and_then(|_| engine.detail(&id)))
}

/// Shows a desktop notification about the most recent session; clicking it should open that
/// session. Pausing doesn't apply, since the user asked for it.
#[tauri::command]
pub async fn test_notification(app: AppHandle, engine: State<'_, Arc<Engine>>) -> Result<(), ()> {
    let newest = engine
        .snapshot()
        .sessions
        .into_iter()
        .max_by_key(|s| s.last_activity_at);
    let title = newest
        .as_ref()
        .and_then(|s| s.title.clone())
        .unwrap_or_else(|| "Lemnos".into());
    notify(
        &app,
        &crate::alerts::Alert {
            kind: crate::alerts::AlertKind::Finished,
            title: "Lemnos test".into(),
            body: crate::alerts::mask_secrets(&format!("Click to open: {title}")),
            session_id: newest.map(|s| s.id),
        },
    );
    Ok(())
}

/// Sends a test alert to the ntfy settings given, saved or not; pausing doesn't apply.
#[tauri::command]
pub async fn ntfy_test(ntfy: crate::prefs::Ntfy) -> Result<(), String> {
    let n = Prefs {
        ntfy,
        ..Prefs::default()
    }
    .normalized()
    .ntfy;
    tauri::async_runtime::spawn_blocking(move || {
        crate::ntfy::send(&n, "Lemnos test", "Phone alerts from Lemnos are working.")
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn clear_history(approvals: State<'_, Arc<Approvals>>) -> Result<(), String> {
    approvals
        .history
        .lock()
        .unwrap()
        .clear()
        .map_err(|e| e.to_string())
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
    /// False when the installed entry's timeout no longer fits the wait time in settings.
    pub timeout_matches: bool,
}

#[tauri::command]
pub async fn hooks_status(approvals: State<'_, Arc<Approvals>>) -> Result<HookState, String> {
    let want = approvals.prefs().hook_timeout_secs();
    let status = hooks_installer::status(&settings_file()?).map_err(|e| e.to_string())?;
    let (program_found, timeout_matches) = match &status {
        HookStatus::Installed { command, timeout } => (
            hooks_installer::program_of(command).exists(),
            *timeout == Some(want),
        ),
        HookStatus::NotInstalled => (true, true),
    };
    Ok(HookState {
        status,
        program_found,
        timeout_matches,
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
pub async fn hooks_preview(
    approvals: State<'_, Arc<Approvals>>,
    install: bool,
) -> Result<Plan, String> {
    preview(install, approvals.prefs().hook_timeout_secs())
}

fn preview(install: bool, timeout_secs: u64) -> Result<Plan, String> {
    let file = settings_file()?;
    let plan = if install {
        let cmd = hooks_installer::hook_command(&hook_program()?);
        hooks_installer::plan_install(&file, &cmd, timeout_secs)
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
    let plan = preview(install, approvals.prefs().hook_timeout_secs())?;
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
/// True when wall time between two ticks moved more than 30 s either way: the machine slept,
/// or the clock was changed.
fn clock_jumped(before: std::time::SystemTime, after: std::time::SystemTime) -> bool {
    let limit = Duration::from_secs(30);
    match after.duration_since(before) {
        Ok(d) => d > limit,
        Err(e) => e.duration() > limit,
    }
}

/// How often the session index is refreshed and saved while the app runs.
const INDEX_EVERY: Duration = Duration::from_secs(30);

pub fn start(app: AppHandle, engine: Arc<Engine>, approvals: Arc<Approvals>) {
    std::thread::spawn(move || {
        engine.scan();
        engine.watch();
        let mut last = Instant::now() - Duration::from_secs(1);
        let mut alerter = crate::alerts::Alerter::default();
        let mut last_index = Instant::now();
        let mut wall = std::time::SystemTime::now();
        loop {
            std::thread::sleep(Duration::from_millis(250));
            let now_wall = std::time::SystemTime::now();
            if clock_jumped(wall, now_wall) {
                // After sleep or a clock change, file events may have been missed and "today"
                // may have moved, so read everything again.
                engine.scan();
            }
            wall = now_wall;
            let changed = engine.dirty.swap(false, Ordering::AcqRel);
            if changed || last.elapsed() >= Duration::from_secs(1) {
                // shortcut: sends the full snapshot, not a diff; fine for dozens of sessions, revisit if payloads grow.
                let snapshot = approvals.snapshot(&engine);
                crate::windows::update_tray(&app, &snapshot.totals);
                let now = chrono::Local::now();
                let minute = (now.hour() * 60 + now.minute()) as u16;
                let pending = approvals.pending.lock().unwrap().clone();
                for alert in alerter.step(
                    &snapshot,
                    &pending,
                    &approvals.prefs(),
                    now.date_naive(),
                    minute,
                ) {
                    notify(&app, &alert);
                    let prefs = approvals.prefs();
                    if prefs.ntfy.enabled {
                        let (title, body) = (alert.title.clone(), alert.body.clone());
                        std::thread::spawn(move || crate::ntfy::send(&prefs.ntfy, &title, &body));
                    }
                    let _ = app.emit("alert", alert);
                }
                if last_index.elapsed() >= INDEX_EVERY {
                    approvals.index(&engine);
                    last_index = Instant::now();
                }
                let _ = app.emit("sessions:update", snapshot);
                last = Instant::now();
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::clock_jumped;
    use std::time::{Duration, SystemTime};

    #[test]
    fn sleep_and_clock_changes_count_as_jumps_but_ticks_do_not() {
        let t = SystemTime::now();
        assert!(!clock_jumped(t, t + Duration::from_millis(300)));
        assert!(
            !clock_jumped(t, t - Duration::from_secs(2)),
            "small NTP step back"
        );
        assert!(
            clock_jumped(t, t + Duration::from_secs(3600)),
            "woke after an hour"
        );
        assert!(
            clock_jumped(t, t - Duration::from_secs(3600)),
            "clock set back"
        );
    }
}

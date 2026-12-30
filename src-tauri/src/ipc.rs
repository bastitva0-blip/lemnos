//! Tauri commands and events for the UI.

use crate::model::{SessionDetail, Snapshot};
use crate::watcher::Engine;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, State};

// Async so they run off the main thread: during the first scan they wait for the engine lock.
#[tauri::command]
pub async fn get_snapshot(engine: State<'_, Arc<Engine>>) -> Result<Snapshot, ()> {
    Ok(engine.snapshot())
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

/// Scans, starts watching, and pushes `sessions:update` to the UI: right away when state
/// changes (at most 4 times a second) and once a second otherwise, so statuses and
/// activity lines age even when no file changes.
pub fn start(app: AppHandle, engine: Arc<Engine>) {
    std::thread::spawn(move || {
        engine.scan();
        engine.watch();
        let mut last = Instant::now() - Duration::from_secs(1);
        loop {
            std::thread::sleep(Duration::from_millis(250));
            let changed = engine.dirty.swap(false, Ordering::AcqRel);
            if changed || last.elapsed() >= Duration::from_secs(1) {
                // shortcut: sends the full snapshot, not a diff; fine for dozens of sessions, revisit if payloads grow.
                let snapshot = engine.snapshot();
                crate::windows::update_tray(&app, &snapshot.totals);
                let _ = app.emit("sessions:update", snapshot);
                last = Instant::now();
            }
        }
    });
}

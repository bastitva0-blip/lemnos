pub mod approvals;
pub mod hook_protocol;
pub mod hook_server;
pub mod hooks_installer;
pub mod humanize;
pub mod model;
pub mod parser;
pub mod paths;
pub mod patterns;
pub mod pricing;
pub mod risk;
pub mod store;
pub mod tray_icon;
pub mod watcher;

mod ipc;
mod windows;

use parser::claude_code::ClaudeCodeSource;
use tauri::Manager;
use tauri_plugin_autostart::{MacosLauncher, ManagerExt};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

/// Passed by the login item so the app starts in the tray without opening its window.
const HIDDEN_ARG: &str = "--hidden";

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(tauri_plugin_autostart::init(
            MacosLauncher::LaunchAgent,
            Some(vec![HIDDEN_ARG]),
        ))
        .setup(|app| {
            let hidden = std::env::args().any(|a| a == HIDDEN_ARG);
            windows::create(app.handle(), hidden)?;

            // A shortcut taken by another app is not fatal; the tray still works.
            let _ = app
                .global_shortcut()
                .on_shortcut("CommandOrControl+Alt+L", |app, _, e| {
                    if e.state == ShortcutState::Pressed {
                        windows::toggle_popover(app, None);
                    }
                });
            // Off until the first-run screen exists and the user opts in there.
            enable_autostart_once(app, false);

            let engine = watcher::Engine::new(
                Box::new(ClaudeCodeSource { override_dir: None }),
                store::Store::new(pricing::Pricing::bundled()),
            );
            app.manage(engine.clone());
            let patterns = app
                .path()
                .app_config_dir()
                .ok()
                .map(|d| d.join("patterns.json"));
            let approvals = ipc::Approvals::start(engine.clone(), patterns);
            app.manage(approvals.clone());
            ipc::start(app.handle().clone(), engine, approvals);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            ipc::get_snapshot,
            ipc::get_session_detail,
            ipc::rescan,
            ipc::decide_approval,
            ipc::always_allow,
            ipc::list_patterns,
            ipc::remove_pattern,
            ipc::approval_history,
            ipc::hooks_status,
            ipc::hooks_preview,
            ipc::hooks_apply,
            windows::fit_popover,
            windows::open_main,
        ])
        .build(tauri::generate_context!())
        .expect("error while running tauri application")
        .run(|_, event| {
            if let tauri::RunEvent::Exit = event
                && let Some(f) = hook_protocol::runtime_file()
            {
                // A stale file is harmless (the hook falls through), but leave nothing behind.
                let _ = std::fs::remove_file(f);
            }
        });
}

/// Turns on launch at login once, after the user opted in. Never again after that, so a user
/// who switches it off in the OS keeps it off. Dev builds never register.
fn enable_autostart_once(app: &tauri::App, opted_in: bool) {
    if !opted_in || cfg!(debug_assertions) {
        return;
    }
    let Ok(dir) = app.path().app_config_dir() else {
        return;
    };
    let marker = dir.join("autostart-initialized");
    if marker.exists() {
        return;
    }
    if app.autolaunch().enable().is_ok() {
        let _ = std::fs::create_dir_all(&dir).and_then(|_| std::fs::write(&marker, b""));
    }
}

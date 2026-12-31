pub mod alerts;
pub mod approvals;
pub mod history;
pub mod hook_protocol;
pub mod hook_server;
pub mod hooks_installer;
pub mod humanize;
pub mod model;
pub mod ntfy;
pub mod parser;
pub mod past;
pub mod paths;
pub mod patterns;
pub mod prefs;
pub mod pricing;
pub mod risk;
#[cfg(test)]
mod robustness_tests;
pub mod store;
pub mod tray_icon;
pub mod watcher;

mod ipc;
mod windows;

use parser::claude_code::ClaudeCodeSource;
use tauri::Manager;
use tauri_plugin_autostart::MacosLauncher;
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

/// Passed by the login item so the app starts in the tray without opening its window.
const HIDDEN_ARG: &str = "--hidden";

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        // First, so a second launch stops before anything else starts: it never opens a
        // second hook server or rewrites the runtime file. The running copy comes forward
        // instead, unless the second launch was the login item.
        .plugin(tauri_plugin_single_instance::init(|app, args, _cwd| {
            if !args.iter().any(|a| a == HIDDEN_ARG) {
                windows::show_main(app);
            }
        }))
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_notification::init())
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

            let engine = watcher::Engine::new(
                Box::new(ClaudeCodeSource { override_dir: None }),
                store::Store::new(pricing::Pricing::bundled()),
            );
            app.manage(engine.clone());
            let approvals = ipc::Approvals::start(engine.clone(), app.path().app_config_dir().ok());
            windows::set_pause_checked(app.handle(), approvals.prefs().pause_alerts);
            ipc::on_notification_click(app.handle());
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
            ipc::clear_history,
            ipc::past_sessions,
            ipc::past_session_detail,
            ipc::ntfy_test,
            ipc::test_notification,
            ipc::get_prefs,
            ipc::set_prefs,
            ipc::hooks_status,
            ipc::get_autostart,
            ipc::set_autostart,
            ipc::first_run_needed,
            ipc::first_run_done,
            ipc::hooks_preview,
            ipc::hooks_apply,
            windows::fit_popover,
            windows::open_main,
            windows::open_session,
        ])
        .build(tauri::generate_context!())
        .expect("error while running tauri application")
        .run(|app, event| {
            if let tauri::RunEvent::Exit = event {
                if let (Some(a), Some(e)) = (
                    app.try_state::<std::sync::Arc<ipc::Approvals>>(),
                    app.try_state::<std::sync::Arc<watcher::Engine>>(),
                ) {
                    a.close(&e);
                }
                if let Some(f) = hook_protocol::runtime_file() {
                    // A stale file is harmless (the hook falls through), but leave nothing behind.
                    let _ = std::fs::remove_file(f);
                }
            }
        });
}

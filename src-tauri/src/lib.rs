pub mod model;
pub mod parser;
pub mod paths;
pub mod pricing;
pub mod store;
pub mod watcher;

mod ipc;

use parser::claude_code::ClaudeCodeSource;
use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let engine = watcher::Engine::new(
                Box::new(ClaudeCodeSource { override_dir: None }),
                store::Store::new(pricing::Pricing::bundled()),
            );
            app.manage(engine.clone());
            ipc::start(app.handle().clone(), engine);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            ipc::get_snapshot,
            ipc::get_session,
            ipc::rescan
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

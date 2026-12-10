//! Application entry point. Module map (see README):
//!   config    persisted settings (window state now; audio/EQ/skin sections later)
//!   windows   registry and lifecycle of the three native windows
//!   commands  the IPC surface exposed to the frontend
//!   platform  the only place for OS-specific facts
//! Later phases add `audio`, `playlist`, `equalizer`, `skin` as sibling modules.

mod commands;
mod config;
mod platform;
mod windows;

use config::ConfigStore;
use tauri::Manager;

pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            let config_dir = app.path().app_config_dir()?;
            app.manage(ConfigStore::load(config_dir.join("config.json")));
            windows::create_all(app.handle())?;
            Ok(())
        })
        .on_window_event(windows::handle_window_event)
        .invoke_handler(tauri::generate_handler![
            commands::get_window_visibility,
            commands::set_window_visible,
            commands::toggle_window,
            commands::quit_app,
            commands::get_platform_info,
        ])
        .build(tauri::generate_context!())
        .expect("error while building the application")
        .run(|app, event| {
            if let tauri::RunEvent::Exit = event {
                if let Some(store) = app.try_state::<ConfigStore>() {
                    store.save_now();
                }
            }
        });
}

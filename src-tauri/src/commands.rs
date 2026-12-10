//! IPC surface exposed to the frontend. Keep this thin: logic lives in the domain modules.

use tauri::{AppHandle, State};

use crate::{
    config::ConfigStore,
    platform::{self, PlatformInfo},
    windows::{self, VisibilityPayload, WindowId},
};

#[tauri::command]
pub fn get_window_visibility(store: State<'_, ConfigStore>) -> Vec<VisibilityPayload> {
    WindowId::ALL
        .into_iter()
        .map(|id| VisibilityPayload { id, visible: windows::is_visible(&store, id) })
        .collect()
}

#[tauri::command]
pub fn set_window_visible(app: AppHandle, id: WindowId, visible: bool) -> Result<(), String> {
    windows::set_visible(&app, id, visible)
}

/// Returns the new visibility.
#[tauri::command]
pub fn toggle_window(app: AppHandle, store: State<'_, ConfigStore>, id: WindowId) -> Result<bool, String> {
    let visible = !windows::is_visible(&store, id);
    windows::set_visible(&app, id, visible)?;
    Ok(visible)
}

#[tauri::command]
pub fn quit_app(app: AppHandle) {
    app.exit(0);
}

#[tauri::command]
pub fn get_platform_info() -> PlatformInfo {
    platform::describe()
}

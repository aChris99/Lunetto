//! OS-specific facts live here so the rest of the backend stays portable.

use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlatformInfo {
    pub os: &'static str,
    pub session_type: Option<String>,
    /// True when running as a native Wayland client.
    pub is_wayland: bool,
    /// Whether the application may place its own windows at chosen desktop coordinates. False on native
    /// Wayland, where the compositor owns placement. Features that depend on it (restoring positions,
    /// snapping, docking, group move) are enabled only where this is true.
    pub can_position_windows: bool,
}

pub fn describe() -> PlatformInfo {
    let session_type = std::env::var("XDG_SESSION_TYPE").ok().filter(|s| !s.is_empty());
    let forced_x11 = std::env::var("GDK_BACKEND").map(|v| v.starts_with("x11")).unwrap_or(false);
    let wayland_session =
        session_type.as_deref() == Some("wayland") || std::env::var_os("WAYLAND_DISPLAY").is_some();
    let is_wayland = cfg!(target_os = "linux") && wayland_session && !forced_x11;

    PlatformInfo {
        os: std::env::consts::OS,
        session_type,
        is_wayland,
        can_position_windows: !is_wayland,
    }
}

pub fn can_position_windows() -> bool {
    describe().can_position_windows
}

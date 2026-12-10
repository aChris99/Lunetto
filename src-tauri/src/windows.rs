//! Registry and lifecycle of the three native windows.
//!
//! Rules enforced here:
//! * Windows are normal, opaque, rectangular and undecorated. Transparency exists only
//!   *inside* skin graphics (alpha PNG / SVG composited by the webview), never on the window.
//! * Main player and equalizer have a fixed 480x180 logical size; only the playlist resizes.
//! * Equalizer and playlist are hidden, never destroyed, so closing them cannot touch playback.
//! * Closing the main window quits the app.
//! * Position, size (playlist) and visibility persist via `ConfigStore`.

use serde::{Deserialize, Serialize};
use tauri::{
    window::Color, AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, WebviewUrl,
    WebviewWindow, WebviewWindowBuilder, Window, WindowEvent,
};

use crate::{
    config::{ConfigStore, WindowState},
    platform,
};

pub const PLAYER_SIZE: (f64, f64) = (480.0, 180.0);
const PLAYLIST_INITIAL_SIZE: (f64, f64) = (480.0, 320.0);
const PLAYLIST_MIN_SIZE: (f64, f64) = (320.0, 160.0);
const PLAYLIST_MAX_SIZE: f64 = 8192.0; // guards against a corrupted config value
const CASCADE_ORIGIN: (f64, f64) = (60.0, 60.0);
/// A restored window must overlap a monitor by at least this much (physical px).
const MIN_VISIBLE_PX: (i32, i32) = (96, 48);

/// Opaque colour shown before the page paints (avoids a white flash). It must match
/// `--window` in ui/styles/base.css; later it will come from the active skin's theme.
const WINDOW_BACKGROUND: Color = Color(27, 29, 35, 255);

pub const VISIBILITY_EVENT: &str = "window-visibility";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WindowId {
    Main,
    Equalizer,
    Playlist,
}

#[derive(Debug, Clone, Serialize)]
pub struct VisibilityPayload {
    pub id: WindowId,
    pub visible: bool,
}

impl WindowId {
    pub const ALL: [WindowId; 3] = [WindowId::Main, WindowId::Equalizer, WindowId::Playlist];

    pub fn label(self) -> &'static str {
        match self {
            WindowId::Main => "main",
            WindowId::Equalizer => "equalizer",
            WindowId::Playlist => "playlist",
        }
    }

    pub fn from_label(label: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|id| id.label() == label)
    }

    pub fn is_resizable(self) -> bool {
        self == WindowId::Playlist
    }

    fn title(self) -> &'static str {
        match self {
            WindowId::Main => "Lunetto",
            WindowId::Equalizer => "Lunetto Equalizer",
            WindowId::Playlist => "Lunetto Playlist",
        }
    }

    fn page(self) -> &'static str {
        match self {
            WindowId::Main => "player.html",
            WindowId::Equalizer => "equalizer.html",
            WindowId::Playlist => "playlist.html",
        }
    }

    fn default_size(self) -> (f64, f64) {
        if self.is_resizable() { PLAYLIST_INITIAL_SIZE } else { PLAYER_SIZE }
    }

    fn min_size(self) -> (f64, f64) {
        if self.is_resizable() { PLAYLIST_MIN_SIZE } else { PLAYER_SIZE }
    }

    /// First-run layout: the three windows stacked, as in classic Winamp.
    fn default_position(self) -> (f64, f64) {
        let (x, y) = CASCADE_ORIGIN;
        match self {
            WindowId::Main => (x, y),
            WindowId::Equalizer => (x, y + PLAYER_SIZE.1),
            WindowId::Playlist => (x, y + PLAYER_SIZE.1 * 2.0),
        }
    }
}

pub fn create_all(app: &AppHandle) -> tauri::Result<()> {
    let store = app.state::<ConfigStore>();
    for id in WindowId::ALL {
        create_window(app, &store, id)?;
    }
    Ok(())
}

fn create_window(app: &AppHandle, store: &ConfigStore, id: WindowId) -> tauri::Result<()> {
    let saved = store.window_state(id.label());
    let (width, height) = initial_size(id, &saved);
    let (min_w, min_h) = id.min_size();
    let (x, y) = id.default_position();

    let mut builder =
        WebviewWindowBuilder::new(app, id.label(), WebviewUrl::App(id.page().into()))
            .title(id.title())
            .inner_size(width, height)
            .min_inner_size(min_w, min_h)
            .position(x, y)
            .decorations(false)
            .transparent(false)
            .background_color(WINDOW_BACKGROUND)
            // No OS shadow: the outer rectangle must equal the visible frame so windows
            // can butt against each other exactly (needed for docking later).
            .shadow(false)
            // GTK sizes a non-resizable window from its content's natural size (200 px tall here, not
            // 180), so on Linux the fixed windows stay resizable at toolkit level and are pinned by the
            // equal min/max size hints below. Elsewhere `resizable(false)` is exact.
            .resizable(id.is_resizable() || cfg!(target_os = "linux"))
            .maximizable(false)
            .skip_taskbar(id != WindowId::Main)
            .visible(false); // shown only after the saved position has been applied

    if !id.is_resizable() {
        // Pins the size: the real mechanism on Linux, a harmless extra guard elsewhere.
        builder = builder.max_inner_size(PLAYER_SIZE.0, PLAYER_SIZE.1);
    }

    let window = builder.build()?;
    restore_position(&window, &saved, (width, height));

    let visible = id == WindowId::Main || saved.visible;
    if visible {
        window.show()?;
    }
    store.update_window(id.label(), |state| state.visible = visible);
    Ok(())
}

fn initial_size(id: WindowId, saved: &WindowState) -> (f64, f64) {
    let (default_w, default_h) = id.default_size();
    if !id.is_resizable() {
        return (default_w, default_h); // fixed windows ignore saved sizes
    }
    let (min_w, min_h) = id.min_size();
    let pick = |value: Option<f64>, default: f64, min: f64| {
        value.filter(|v| v.is_finite()).unwrap_or(default).clamp(min, PLAYLIST_MAX_SIZE)
    };
    (pick(saved.width, default_w, min_w), pick(saved.height, default_h, min_h))
}

fn restore_position(window: &WebviewWindow, saved: &WindowState, logical_size: (f64, f64)) {
    if !platform::can_position_windows() {
        return; // native Wayland: the compositor decides where windows go
    }
    let (Some(x), Some(y)) = (saved.x, saved.y) else { return };
    // `outer_size()` is not reliable for a window that has not been shown yet (GTK reports ~0),
    // so use the size we asked for, converted to physical pixels.
    let scale = window.scale_factor().unwrap_or(1.0);
    let size = PhysicalSize::new(
        (logical_size.0 * scale).round() as u32,
        (logical_size.1 * scale).round() as u32,
    );
    if is_on_screen(window, x, y, size) {
        // No effect on Wayland, which does not let clients place their own windows.
        let _ = window.set_position(PhysicalPosition::new(x, y));
    }
}

/// Rejects positions saved for a monitor that is no longer connected.
fn is_on_screen(window: &WebviewWindow, x: i32, y: i32, size: PhysicalSize<u32>) -> bool {
    let Ok(monitors) = window.available_monitors() else { return true };
    if monitors.is_empty() {
        return true;
    }
    monitors.iter().any(|monitor| {
        let origin = monitor.position();
        let extent = monitor.size();
        let overlap_w = (x + size.width as i32).min(origin.x + extent.width as i32) - x.max(origin.x);
        let overlap_h = (y + size.height as i32).min(origin.y + extent.height as i32) - y.max(origin.y);
        overlap_w >= MIN_VISIBLE_PX.0 && overlap_h >= MIN_VISIBLE_PX.1
    })
}

pub fn is_visible(store: &ConfigStore, id: WindowId) -> bool {
    id == WindowId::Main || store.window_state(id.label()).visible
}

pub fn set_visible(app: &AppHandle, id: WindowId, visible: bool) -> Result<(), String> {
    if id == WindowId::Main && !visible {
        return Err("the main player window cannot be hidden".into());
    }
    let window = app
        .get_webview_window(id.label())
        .ok_or_else(|| format!("window '{}' does not exist", id.label()))?;

    let result = if visible { window.show() } else { window.hide() };
    result.map_err(|err| err.to_string())?;

    app.state::<ConfigStore>().update_window(id.label(), |state| state.visible = visible);
    app.emit(VISIBILITY_EVENT, VisibilityPayload { id, visible }).map_err(|err| err.to_string())
}

pub fn handle_window_event(window: &Window, event: &WindowEvent) {
    let Some(id) = WindowId::from_label(window.label()) else { return };
    let Some(store) = window.try_state::<ConfigStore>() else { return };

    match event {
        WindowEvent::Moved(position) => {
            // Windows reports (-32000, -32000) while minimized; never persist that.
            // Native Wayland reports no meaningful position either.
            if window.is_minimized().unwrap_or(false) || !platform::can_position_windows() {
                return;
            }
            store.update_window(id.label(), |state| {
                state.x = Some(position.x);
                state.y = Some(position.y);
            });
        }
        WindowEvent::Resized(size) => {
            if !id.is_resizable() || size.width == 0 || size.height == 0 {
                return;
            }
            if window.is_minimized().unwrap_or(false) {
                return;
            }
            if let Ok(scale) = window.scale_factor() {
                let logical = size.to_logical::<f64>(scale);
                store.update_window(id.label(), |state| {
                    state.width = Some(logical.width);
                    state.height = Some(logical.height);
                });
            }
        }
        WindowEvent::CloseRequested { api, .. } => {
            if id == WindowId::Main {
                // Hidden windows would keep the process alive, so exit explicitly.
                store.save_now();
                window.app_handle().exit(0);
            } else {
                api.prevent_close();
                if let Err(err) = set_visible(window.app_handle(), id, false) {
                    eprintln!("[windows] could not hide '{}': {err}", id.label());
                }
            }
        }
        _ => {}
    }
}

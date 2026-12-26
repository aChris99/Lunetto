#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod audio;
mod eq;
mod skin;
mod assoc;
mod state;
mod spectrum;
mod presets;
mod snap;
mod playlist;
use audio::Cmd;
use slint::winit_030::{winit::event::WindowEvent, EventResult, WinitWindowAccessor};
use slint::{ComponentHandle, Model, ModelRc, VecModel};
use std::{cell::RefCell, rc::Rc, collections::HashMap, path::PathBuf};
use std::sync::{Arc, Mutex, atomic::{AtomicBool, Ordering::Relaxed}};
slint::include_modules!();

fn state_path() -> PathBuf { presets::Presets::default_path().with_file_name("state.txt") }

/// Drags one window, carrying and snapping whatever the snapping rules say.
fn drag(windows: [&slint::Window; 3], dragged: usize, dx: f32, dy: f32, detach: bool, area: Option<snap::Rect>) {
    let scale = windows[dragged].scale_factor();
    let visible: Vec<usize> = (0..3).filter(|&i| windows[i].is_visible()).collect();
    let mut rects: Vec<snap::Rect> = visible.iter().map(|&i| {
        let (p, s) = (windows[i].position(), windows[i].size());
        snap::Rect { x: p.x, y: p.y, w: s.width as i32, h: s.height as i32 }
    }).collect();
    let Some(index) = visible.iter().position(|&i| i == dragged) else { return };
    snap::drag(&mut rects, index, (dx * scale).round() as i32, (dy * scale).round() as i32, detach, (10.0 * scale).round() as i32, area);
    for (&i, r) in visible.iter().zip(&rects) {
        windows[i].set_position(slint::PhysicalPosition::new(r.x, r.y));
    }
}

#[cfg(windows)]
fn native(w: &slint::Window) -> Option<*mut core::ffi::c_void> {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    let handle = w.window_handle();
    let raw = handle.window_handle().map(|h| h.as_raw());
    match raw { Ok(RawWindowHandle::Win32(h)) => Some(h.hwnd.get() as *mut core::ffi::c_void), _ => None }
}

/// The monitor minus the taskbar, wherever the taskbar is.
#[cfg(windows)]
fn work_area(w: &slint::Window) -> Option<snap::Rect> {
    use windows_sys::Win32::Graphics::Gdi::*;
    let hwnd = native(w)?;
    // SAFETY: MONITORINFO is plain data and the handle is a live window
    unsafe {
        let mut info: MONITORINFO = std::mem::zeroed();
        info.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        if GetMonitorInfoW(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST), &mut info) == 0 { return None; }
        let r = info.rcWork;
        Some(snap::Rect { x: r.left, y: r.top, w: r.right - r.left, h: r.bottom - r.top })
    }
}
#[cfg(not(windows))]
fn work_area(_: &slint::Window) -> Option<snap::Rect> { None }

/// Window height from the absolute cursor position, so stale mouse events cannot feed back.
#[cfg(windows)]
fn cursor_height(w: &slint::Window, grip: &mut Option<i32>, min: f32) -> Option<u32> {
    use windows_sys::Win32::{Foundation::POINT, UI::WindowsAndMessaging::GetCursorPos};
    let mut p = POINT { x: 0, y: 0 };
    // SAFETY: p is a valid output location
    if unsafe { GetCursorPos(&mut p) } == 0 { return None; }
    let offset = *grip.get_or_insert(w.position().y + w.size().height as i32 - p.y);
    Some((p.y + offset - w.position().y).max((min * w.scale_factor()) as i32) as u32)
}

/// Makes a window owned by the player, so Windows gives them a single taskbar entry.
#[cfg(windows)]
fn share_taskbar(owner: &slint::Window, child: &slint::Window) {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use windows_sys::Win32::UI::WindowsAndMessaging::*;
    let (Some(o), Some(c)) = (native(owner), native(child)) else { return };
    // SAFETY: both handles belong to live windows on this (the UI) thread
    unsafe {
        // winit sets WS_EX_APPWINDOW, which forces a taskbar button even on owned windows
        let style = GetWindowLongPtrW(c, GWL_EXSTYLE);
        if GetWindowLongPtrW(c, GWLP_HWNDPARENT) != o as isize || style as u32 & WS_EX_APPWINDOW != 0 {
            ShowWindow(c, SW_HIDE); // re-showing refreshes the taskbar
            SetWindowLongPtrW(c, GWLP_HWNDPARENT, o as isize);
            SetWindowLongPtrW(c, GWL_EXSTYLE, style & !(WS_EX_APPWINDOW as isize));
            ShowWindow(c, SW_SHOWNA);
        }
    }
}

/// The player's native window, once it exists. Secondary windows are born owned by it.
static OWNER: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(0);

fn main() -> Result<(), slint::PlatformError> {
    slint::BackendSelector::new().backend_name("winit".into()).with_winit_window_attributes_hook(|attributes| {
        #[cfg(windows)]
        {
            use slint::winit_030::winit::platform::windows::WindowAttributesExtWindows;
            let owner = OWNER.load(std::sync::atomic::Ordering::Relaxed);
            if owner != 0 { return attributes.with_owner_window(owner as _).with_skip_taskbar(true); }
        }
        attributes
    }).select()?;
    let main = Main::new()?;
    let saved = state::State::load(&state_path());
    if let (Some(x), Some(y)) = (saved.get("main_x"), saved.get("main_y")) { main.window().set_position(slint::PhysicalPosition::new(x, y)); }
    main.show()?;
    let starter = Rc::new(slint::Timer::default());
    let (handle, weak) = (starter.clone(), main.as_weak());
    starter.start(slint::TimerMode::Repeated, std::time::Duration::from_millis(20), move || {
        let Some(m) = weak.upgrade() else { return };
        #[cfg(windows)]
        {
            let Some(h) = native(m.window()) else { return };
            OWNER.store(h as isize, std::sync::atomic::Ordering::Relaxed);
        }
        handle.stop();
        if let Err(e) = setup(&m) { m.set_message(e.to_string().into()); }
    });
    slint::run_event_loop()
}

/// Everything else. Window attributes are fixed at construction, so this must run after OWNER is set.
fn setup(main: &Main) -> Result<(), slint::PlatformError> {
    let pl = Playlist::new()?;
    let equalizer = Equalizer::new()?;
    let dialog = PresetDialog::new()?;
    let config = Config::new()?;
    let checks = Rc::new(VecModel::from(vec![false; assoc::FORMATS.len()]));
    config.set_formats(ModelRc::new(VecModel::from(assoc::FORMATS.map(slint::SharedString::from).to_vec())));
    config.set_checked(ModelRc::from(checks.clone()));
    config.set_version(env!("CARGO_PKG_VERSION").into());
    let folder = state_path().with_file_name("skins");
    let choice = state_path().with_file_name("skin.txt");
    let kept = Rc::new(RefCell::new(std::fs::read_to_string(&choice).unwrap_or_default()));
    let current = Rc::new(RefCell::new(String::new()));
    let wear = {
        let (folder, w, c) = (folder.clone(), main.as_weak(), config.as_weak());
        let (wear_eq, wear_pl) = (equalizer.as_weak(), pl.as_weak());
        Rc::new(move |name: &str| -> bool {
            let (Some(m), Some(c), Some(q), Some(p)) = (w.upgrade(), c.upgrade(), wear_eq.upgrade(), wear_pl.upgrade()) else { return false };
            if name.is_empty() { m.set_skinned(false); q.set_skinned(false); p.set_skinned(false); p.set_min_tall(180.0); c.set_status("".into()); return true; }
            match skin::load(&folder.join(name)) {
                Ok(s) => {
                    let model = |v: Vec<SkinEl>| ModelRc::new(VecModel::from(v));
                    m.set_skin_w(s.main.size[0] as f32);
                    m.set_skin_h(s.main.size[1] as f32);
                    m.set_skin_bg(s.main.background);
                    m.set_elements(model(s.main.elements));
                    m.set_skinned(true);
                    q.set_skinned(s.equalizer.is_some());
                    if let Some(e) = s.equalizer {
                        q.set_skin_w(e.size[0] as f32);
                        q.set_skin_h(e.size[1] as f32);
                        q.set_skin_bg(e.background);
                        q.set_elements(model(e.elements));
                    }
                    p.set_skinned(s.playlist.is_some());
                    p.set_min_tall(180.0);
                    if let Some(l) = s.playlist {
                        p.set_skin_w(l.size[0] as f32);
                        p.set_skin_h(l.size[1] as f32);
                        p.set_skin_bg(l.background);
                        p.set_min_tall(l.min_height as f32);
                        p.set_tall(p.get_tall().max(l.min_height as f32));
                        if let Some(list) = l.elements.iter().find(|e| e.id == "list") { p.set_list(list.clone()); }
                        p.set_elements(model(l.elements.into_iter().filter(|e| e.kind != 7).collect()));
                    }
                    c.set_status(if s.warnings > 0 { format!("{} skin items could not be used", s.warnings).into() } else { "".into() });
                    true
                }
                Err(e) => { c.set_status(e.into()); false }
            }
        })
    };
    // Holding the fallback in a flag file means a skin that crashes on trial is never saved
    if !std::env::args().any(|a| a == "--default-skin") {
        let name = kept.borrow().clone();
        if !wear(&name) { wear(""); }
    }
    let revert = Rc::new(slint::Timer::default());
    config.on_choose({ let (c, wear, revert, kept, current) = (config.as_weak(), wear.clone(), revert.clone(), kept.clone(), current.clone()); move |i| {
        let Some(c) = c.upgrade() else { return };
        let Some(name) = c.get_skins().row_data(i as usize) else { return };
        let name = if i == 0 { String::new() } else { name.to_string() };
        if !wear(&name) { return; }
        *current.borrow_mut() = name;
        c.set_trial(true);
        let (c, wear, kept) = (c.as_weak(), wear.clone(), kept.clone());
        revert.start(slint::TimerMode::SingleShot, std::time::Duration::from_secs(15), move || {
            wear(&kept.borrow());
            if let Some(c) = c.upgrade() { c.set_trial(false); }
        });
    } });
    config.on_keep({ let (c, revert) = (config.as_weak(), revert.clone()); move || {
        revert.stop();
        *kept.borrow_mut() = current.borrow().clone();
        let saved = choice.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|_| std::fs::write(&choice, current.borrow().as_bytes()));
        if let Some(c) = c.upgrade() { c.set_trial(false); if let Err(e) = saved { c.set_status(e.to_string().into()); } }
    } });
    config.on_open_folder({ let folder = folder.clone(); move || { let _ = std::fs::create_dir_all(&folder); assoc::open(&folder.display().to_string()); } });
    let skins_in = move || {
        let mut names: Vec<slint::SharedString> = std::fs::read_dir(&folder).into_iter().flatten().flatten()
            .map(|f| f.file_name().to_string_lossy().into_owned()).filter(|n| n.to_ascii_lowercase().ends_with(".zip")).map(Into::into).collect();
        names.sort();
        names.insert(0, "Default".into());
        ModelRc::new(VecModel::from(names))
    };
    config.on_toggle({ let checks = checks.clone(); move |i| if let Some(v) = checks.row_data(i as usize) { checks.set_row_data(i as usize, !v); } });
    config.on_apply({ let (c, checks) = (config.as_weak(), checks.clone()); move || {
        let wanted: Vec<bool> = checks.iter().collect();
        let text = assoc::apply(&wanted).map_or_else(|e| e, |_| "Saved. To make Lunetto the default, choose it in Windows.".into());
        if let Some(c) = c.upgrade() { c.set_status(text.into()); }
    } });
    config.on_open_defaults(|| assoc::open("ms-settings:defaultapps"));
    config.on_open_repo(|| assoc::open("https://github.com/aChris99/Lunetto"));
    config.on_hide_me({ let c = config.as_weak(); move || if let Some(c) = c.upgrade() { let _ = c.hide(); } });
    config.on_drag({ let c = config.as_weak(); move |x, y| if let Some(c) = c.upgrade() {
        let (w, s) = (c.window(), c.window().scale_factor());
        let p = w.position();
        w.set_position(slint::PhysicalPosition::new(p.x + (x * s) as i32, p.y + (y * s) as i32));
    } });
    let settings = std::sync::Arc::new(eq::Settings::default());
    let gains = Rc::new(VecModel::from(vec![0.0f32; 11]));
    equalizer.set_gains(ModelRc::from(gains.clone()));
    let apply = {
        let (e, gains, settings) = (equalizer.as_weak(), gains.clone(), settings.clone());
        Rc::new(move || {
            let Some(e) = e.upgrade() else { return };
            let mut g = [0.0; 11];
            for (i, v) in gains.iter().enumerate().take(11) { g[i] = v; }
            settings.set(e.get_enabled(), g);
        })
    };
    apply();
    equalizer.on_toggled({ let apply = apply.clone(); move || apply() });
    equalizer.on_band({ let (apply, gains) = (apply.clone(), gains.clone()); move |i, v| { gains.set_row_data(i as usize, v); apply(); } });
    let store = Rc::new(RefCell::new(presets::Presets::load(presets::Presets::default_path())));
    let names = {
        let (e, store) = (dialog.as_weak(), store.clone());
        Rc::new(move || {
            let Some(e) = e.upgrade() else { return };
            let s = store.borrow();
            let model = |v: Vec<String>| ModelRc::new(VecModel::from(v.into_iter().map(slint::SharedString::from).collect::<Vec<_>>()));
            e.set_names(model(s.names()));
            e.set_user_names(model(s.user.iter().map(|u| u.0.clone()).collect()));
            e.set_marks(ModelRc::new(VecModel::from(vec![false; s.user.len()])));
            e.set_error("".into());
        })
    };
    names();
    dialog.on_load({ let eq_name = equalizer.as_weak(); let (apply, gains, store, d) = (apply.clone(), gains.clone(), store.clone(), dialog.as_weak()); move |i| {
        if let Some(v) = store.borrow().get(i as usize) { gains.set_vec(v.to_vec()); apply(); }
        if let (Some(e), Some(name)) = (eq_name.upgrade(), store.borrow().names().get(i as usize)) { e.set_preset(name.as_str().into()); }
        if let Some(d) = d.upgrade() { let _ = d.hide(); }
    } });
    dialog.on_save({ let eq_name = equalizer.as_weak(); let (e, gains, store, names) = (dialog.as_weak(), gains.clone(), store.clone(), names.clone()); move |name| {
        let Some(e) = e.upgrade() else { return };
        let mut v = [0.0; 11];
        for (i, g) in gains.iter().enumerate().take(11) { v[i] = g; }
        let result = store.borrow_mut().save(&name, v);
        if result.is_ok() { if let Some(q) = eq_name.upgrade() { q.set_preset(name.trim().into()); } }
        match result { Ok(()) => { names(); { let _ = e.hide(); }; } Err(err) => e.set_error(err.into()) }
    } });
    dialog.on_mark({ let e = dialog.as_weak(); move |i| if let Some(e) = e.upgrade() {
        let marks = e.get_marks();
        if let Some(v) = marks.row_data(i as usize) { marks.set_row_data(i as usize, !v); }
    } });
    dialog.on_delete({ let (e, store, names) = (dialog.as_weak(), store.clone(), names.clone()); move || {
        let Some(e) = e.upgrade() else { return };
        let marks: Vec<bool> = e.get_marks().iter().collect();
        let result = store.borrow_mut().delete(&marks);
        match result { Ok(()) => { names(); { let _ = e.hide(); }; } Err(err) => e.set_error(err.into()) }
    } });
    dialog.on_cancel({ let d = dialog.as_weak(); move || if let Some(d) = d.upgrade() { let _ = d.hide(); } });
    equalizer.on_open({ let (d, names, owner) = (dialog.as_weak(), names.clone(), main.as_weak()); move |mode| {
        let (Some(d), Some(m)) = (d.upgrade(), owner.upgrade()) else { return };
        names();
        d.set_mode(mode);
        d.set_name("".into());
        if let Some(a) = work_area(m.window()) {
            let s = m.window().scale_factor();
            d.window().set_position(slint::PhysicalPosition::new(a.x + (a.w - (300.0 * s) as i32) / 2, a.y + (a.h - (260.0 * s) as i32) / 2));
        }
        let _ = d.show();
    } });
    equalizer.on_hide_me({ let w = equalizer.as_weak(); move || if let Some(w) = w.upgrade() { let _ = w.hide(); } });
    let (tx, status) = audio::start(settings.clone());
    let file = state_path();
    let mut saved = state::State::load(&file);
    let place = |w: &slint::Window, key: &str, saved: &state::State| {
        if let (Some(x), Some(y)) = (saved.get(&format!("{key}_x")), saved.get(&format!("{key}_y"))) { w.set_position(slint::PhysicalPosition::new(x, y)); }
    };
    place(equalizer.window(), "eq", &saved);
    place(pl.window(), "pl", &saved);
    if let Some(h) = saved.get::<f32>("pl_h") { pl.set_tall(h.max(180.0)); }
    let volume = saved.get::<f32>("volume").unwrap_or(0.8).clamp(0.0, 1.0);
    let muted = saved.get("muted").unwrap_or(false);
    main.set_volume(volume);
    main.set_muted(muted);
    let _ = tx.send(Cmd::Volume(if muted { 0.0 } else { volume }));
    let values: Vec<f32> = saved.get::<String>("eq_values").unwrap_or_default().split(' ').filter_map(|v| v.parse().ok()).collect();
    if values.len() == 11 { gains.set_vec(values); }
    equalizer.set_enabled(saved.get("eq_on").unwrap_or(true));
    equalizer.set_preset(saved.get::<String>("preset").unwrap_or_default().into());
    apply();
    if saved.get("eq_open").unwrap_or(false) { let _ = equalizer.show(); }
    let want_pl = saved.get("pl_open").unwrap_or(true);
    let list = Rc::new(RefCell::new(playlist::List::default()));

    let lengths = Arc::new(Mutex::new(HashMap::<PathBuf, String>::new()));
    let stale = Arc::new(AtomicBool::new(false));
    let refresh = {
        let (list, pl, lengths, stale) = (list.clone(), pl.as_weak(), lengths.clone(), stale.clone());
        move || {
            let (Some(pl), l) = (pl.upgrade(), list.borrow()) else { return };
            let names: Vec<slint::SharedString> = l.tracks.iter().map(|p| playlist::name(p).into()).collect();
            pl.set_tracks(ModelRc::new(VecModel::from(names)));
            let mut known = lengths.lock().unwrap();
            let mut missing = vec![];
            let times: Vec<slint::SharedString> = l.tracks.iter().map(|p| known.entry(p.clone()).or_insert_with(|| { missing.push(p.clone()); String::new() }).as_str().into()).collect();
            pl.set_times(ModelRc::new(VecModel::from(times)));
            drop(known);
            if !missing.is_empty() {
                let (lengths, stale) = (lengths.clone(), stale.clone());
                std::thread::spawn(move || for p in missing {
                    let text = audio::duration(&p).map_or("--:--".into(), |t| format!("{}:{:02}", t as u32 / 60, t as u32 % 60));
                    lengths.lock().unwrap().insert(p, text);
                    stale.store(true, Relaxed);
                });
            }
            pl.set_current(l.current.map_or(-1, |i| i as i32));
        }
    };
    let play = {
        let tap = settings.clone();
        let (list, tx, main, refresh) = (list.clone(), tx.clone(), main.as_weak(), refresh.clone());
        Rc::new(move |i: usize| {
            let Some(path) = list.borrow().tracks.get(i).cloned() else { return };
            list.borrow_mut().current = Some(i);
            if let Some(m) = main.upgrade() { m.set_track(playlist::name(&path).into()); }
            tap.tap.clear();
            let _ = tx.send(Cmd::Load(path));
            let _ = tx.send(Cmd::Play);
            refresh();
        })
    };

    main.on_command({
        let weak_main = main.as_weak();
        let (list, tx, play, pl) = (list.clone(), tx.clone(), play.clone(), pl.as_weak());
        let weak_eq = equalizer.as_weak();
        let (weak_config, checks) = (config.as_weak(), checks.clone());
        move |c| {
            let cur = list.borrow().current;
            if let (true, Some(m)) = (c < 5, weak_main.upgrade()) { m.set_message("".into()); }
            match c {
                0 => {
                    let shuffle = weak_main.upgrade().is_some_and(|m| m.get_shuffle());
                    let i = list.borrow_mut().previous(shuffle);
                    play(i)
                }
                1 => match cur { Some(_) => { let _ = tx.send(Cmd::Toggle); } None => play(0) },
                3 => { let _ = tx.send(Cmd::Stop); }
                4 => if let Some(m) = weak_main.upgrade() {
                    let next = list.borrow_mut().next(m.get_shuffle(), m.get_repeat());
                    if let Some(i) = next { play(i) }
                },
                5 => if let Some(pl) = pl.upgrade() {
                    let _ = if pl.window().is_visible() { pl.hide() } else { pl.show() };
                },
                7 => if let Some(e) = weak_eq.upgrade() {
                    let _ = if e.window().is_visible() { e.hide() } else { e.show() };
                },
                9 => if let Some(c) = weak_config.upgrade() {
                    checks.set_vec(assoc::FORMATS.map(assoc::is_registered).to_vec());
                    c.set_skins(skins_in());
                    let _ = c.show();
                },
                8 => { if let Some(m) = weak_main.upgrade() { m.invoke_menu(4.0, 22.0); } }
                _ => { let _ = slint::quit_event_loop(); }
            }
        }
    });
    main.window().on_close_requested(|| { let _ = slint::quit_event_loop(); slint::CloseRequestResponse::HideWindow });
    main.on_seek({ let (tx, w) = (tx.clone(), main.as_weak()); move |t| { if let Some(m) = w.upgrade() { m.set_message("".into()); } let _ = tx.send(Cmd::Seek(t)); } });
    main.on_set_volume({ let tx = tx.clone(); move |v| { let _ = tx.send(Cmd::Volume(v)); } });
    macro_rules! wire_drag {
        ($window:ident, $index:expr) => {{
            let (m, e, p) = (main.as_weak(), equalizer.as_weak(), pl.as_weak());
            $window.on_drag(move |x, y| {
                let (Some(m), Some(e), Some(p)) = (m.upgrade(), e.upgrade(), p.upgrade()) else { return };
                drag([m.window(), e.window(), p.window()], $index, x, y, $index != 0, work_area([m.window(), e.window(), p.window()][$index]));
            });
        }};
    }
    wire_drag!(main, 0);
    wire_drag!(equalizer, 1);
    wire_drag!(pl, 2);
    pl.on_hide_me({ let w = pl.as_weak(); move || if let Some(w) = w.upgrade() { let _ = w.hide(); } });
    let grip = Rc::new(std::cell::Cell::new(None::<i32>));
    pl.on_resize_end({ let grip = grip.clone(); move || grip.set(None) });
    pl.on_resize({ let w = pl.as_weak(); move |dy| if let Some(w) = w.upgrade() {
        #[cfg(windows)]
        {
            let mut g = grip.get();
            if let Some(h) = cursor_height(w.window(), &mut g, w.get_min_tall()) { w.set_tall(h as f32 / w.window().scale_factor()); }
            grip.set(g);
            let _ = dy;
        }
        #[cfg(not(windows))]
        w.set_tall((w.get_tall() + dy).max(w.get_min_tall()));
    }});
    pl.on_play({ let (play, w, list) = (play.clone(), main.as_weak(), list.clone()); move |i| { if let Some(m) = w.upgrade() { m.set_message("".into()); } list.borrow_mut().history.clear(); play(i as usize) } });
    pl.on_edit({
        let (list, tx, pl, refresh) = (list.clone(), tx.clone(), pl.as_weak(), refresh.clone());
        move |op| {
            let Some(pl) = pl.upgrade() else { return };
            let sel = usize::try_from(pl.get_selected()).ok();
            // The dialog is opened before borrowing the list, as the timer keeps running
            let files = if op == 0 {
                rfd::FileDialog::new().add_filter("Audio", &["mp3","flac","wav","aac","ogg","m4a"]).pick_files().unwrap_or_default()
            } else { vec![] };
            let was = list.borrow().current;
            let new_sel = list.borrow_mut().edit(op, sel, files);
            if op == 2 || (op == 1 && was.is_some() && was == sel) { let _ = tx.send(Cmd::Stop); }
            pl.set_selected(new_sel.map_or(-1, |i| i as i32));
            refresh();
        }
    });

    let drop_list = list.clone();
    let tracks_file = state_path().with_file_name("playlist.txt");
    let opened: Vec<PathBuf> = std::env::args_os().skip(1).map(PathBuf::from).filter(|p| p.is_file()).collect();
    let tracks = if opened.is_empty() {
        std::fs::read_to_string(&tracks_file).unwrap_or_default().lines().map(PathBuf::from).collect()
    } else { opened.clone() };
    list.borrow_mut().edit(0, None, tracks.clone());
    refresh();
    if !opened.is_empty() { play(0); }
    let mut stored = if opened.is_empty() { tracks } else { vec![] };
    let timer_refresh = refresh.clone();
    let menu_list = list.clone();
    let (main_list, main_play) = (list.clone(), play.clone());
    let timer = slint::Timer::default();
    let (weak_state_eq, weak_state_pl, state_gains) = (equalizer.as_weak(), pl.as_weak(), gains.clone());
    let (mut written, mut placed) = (saved.clone(), [false; 3]);
    let weak = main.as_weak();
    let weak_first = pl.as_weak();
    let weak_eq_open = equalizer.as_weak();
    let (mut shown, mut failures) = (false, 0);
    #[cfg(windows)]
    let (weak_pl, weak_eq) = (pl.as_weak(), equalizer.as_weak());
    timer.start(slint::TimerMode::Repeated, std::time::Duration::from_millis(200), move || {
        let Some(m) = weak.upgrade() else { return };
        #[cfg(windows)]
        if let Some(h) = native(m.window()) { OWNER.store(h as isize, std::sync::atomic::Ordering::Relaxed); }
        // The playlist waits for the player's window, so it never gets its own taskbar button
        if want_pl && !shown && (!cfg!(windows) || OWNER.load(std::sync::atomic::Ordering::Relaxed) != 0) {
            if let Some(pl) = weak_first.upgrade() { shown = pl.show().is_ok(); }
        }
        // Checked on every tick: the native window appears late and may be recreated
        #[cfg(windows)]
        if let Some(pl) = weak_pl.upgrade() {
            if pl.window().is_visible() { share_taskbar(m.window(), pl.window()); }
        }
        #[cfg(windows)]
        if let Some(e) = weak_eq.upgrade() {
            if e.window().is_visible() { share_taskbar(m.window(), e.window()); }
        }
        let st = {
            let mut s = status.lock().unwrap();
            let copy = s.clone();
            s.finished = false;
            s.error = None;
            copy
        };
        let fmt = |t: f32| format!("{}:{:02}", t as u32 / 60, t as u32 % 60);
        m.set_time(fmt(st.position).into());
        m.set_total(fmt(st.duration).into());
        m.set_duration(st.duration.max(1.0));
        if !m.get_seeking() { m.set_position(st.position); }
        m.set_state(st.state.into());
        if let Some(e) = weak_eq_open.upgrade() { m.set_eq_open(e.window().is_visible()); }
        if let Some(p) = weak_first.upgrade() { m.set_pl_open(p.window().is_visible()); }
        if stale.swap(false, Relaxed) { timer_refresh(); }
        if list.borrow().tracks != stored {
            let now = list.borrow().tracks.clone();
            let text: String = now.iter().map(|p| format!("{}\n", p.display())).collect();
            let tmp = tracks_file.with_extension("tmp");
            let written = std::fs::create_dir_all(tracks_file.parent().unwrap_or(&tracks_file))
                .and_then(|_| std::fs::write(&tmp, text)).and_then(|_| std::fs::rename(&tmp, &tracks_file));
            if written.is_ok() { stored = now; }
        }
        if let (Some(e), Some(p), false) = (weak_state_eq.upgrade(), weak_state_pl.upgrade(), m.window().is_minimized()) {
            for (i, (w, key)) in [(m.window(), "main"), (e.window(), "eq"), (p.window(), "pl")].into_iter().enumerate() {
                if !w.is_visible() { placed[i] = false; continue; }
                let (at, size) = (w.position(), w.size());
                if !placed[i] {
                    // Just opened: never leave it somewhere unreachable
                    let Some(area) = work_area(w) else { placed[i] = !cfg!(windows); continue };
                    let tall = if key == "pl" { saved.get::<f32>("pl_h").unwrap_or(300.0) } else { 0.0 };
                    let want = snap::Rect {
                        x: saved.get(&format!("{key}_x")).unwrap_or(at.x), y: saved.get(&format!("{key}_y")).unwrap_or(at.y),
                        w: size.width as i32, h: (size.height as i32).max((tall * w.scale_factor()).round() as i32),
                    };
                    let (x, y) = snap::keep_on_screen(want, area);
                    w.set_position(slint::PhysicalPosition::new(x, y));
                    placed[i] = true;
                    continue;
                }
                saved.set(&format!("{key}_x"), at.x);
                saved.set(&format!("{key}_y"), at.y);
                if key == "pl" { saved.set("pl_h", size.height as f32 / w.scale_factor()); }
            }
            saved.set("volume", m.get_volume());
            saved.set("muted", m.get_muted());
            saved.set("eq_open", e.window().is_visible());
            if want_pl && !shown { saved.set("pl_open", true); } else { saved.set("pl_open", p.window().is_visible()); }
            saved.set("eq_on", e.get_enabled());
            saved.set("eq_values", state_gains.iter().map(|v| v.to_string()).collect::<Vec<_>>().join(" "));
            saved.set("preset", e.get_preset());
            if saved != written && saved.save(&file).is_ok() { written = saved.clone(); }
        }
        if let Some(e) = &st.error {
            // Stays visible after auto-advance, until the next user action
            let l = list.borrow();
            let name = l.current.and_then(|i| l.tracks.get(i)).map(|p| playlist::name(p)).unwrap_or_default();
            m.set_message(format!("{name}: {e}").into());
        }
        // Stop once every track has failed in a row, so Repeat cannot loop on broken files
        if st.error.is_some() && st.finished { failures += 1; } else if st.position > 0.0 { failures = 0; }
        if st.finished && failures < list.borrow().tracks.len().max(1) {
            let next = list.borrow_mut().next(m.get_shuffle(), m.get_repeat());
            if let Some(i) = next { play(i) }
        }
    });

    pl.window().on_winit_window_event({
        let (list, pl, refresh) = (drop_list, pl.as_weak(), refresh.clone());
        move |_, event| {
            // Windows reports one event per file, in drop order
            if let (WindowEvent::DroppedFile(file), Some(pl)) = (event, pl.upgrade()) {
                let known = file.extension().and_then(|e| e.to_str())
                    .is_some_and(|e| ["mp3","flac","wav","aac","ogg","m4a"].contains(&e.to_ascii_lowercase().as_str()));
                if known {
                    let sel = usize::try_from(pl.get_selected()).ok();
                    list.borrow_mut().edit(0, sel, vec![file.clone()]);
                    refresh();
                }
            }
            EventResult::Propagate
        }
    });
    let bars = Rc::new(VecModel::from(vec![0.0f32; 24]));
    main.set_levels(ModelRc::from(bars.clone()));
    let analyzer = slint::Timer::default();
    let weak = main.as_weak();
    analyzer.start(slint::TimerMode::Repeated, std::time::Duration::from_millis(33), move || {
        let Some(m) = weak.upgrade() else { return };
        let state = m.get_state();
        if state == "Stopped" { settings.tap.clear(); }
        let levels = if state == "Playing" { settings.tap.levels(24) } else { vec![0.0; 24] };
        for (i, level) in levels.into_iter().enumerate() {
            let old = bars.row_data(i).unwrap_or(0.0);
            let new = level.max(old - 0.06); // bars fall smoothly
            if new != old { bars.set_row_data(i, new); }
        }
    });

    main.on_minimize({ let w = main.as_weak(); move || if let Some(w) = w.upgrade() { w.window().set_minimized(true); } });
    // Several dropped files arrive as separate events: only the first of a batch clears the list
    let last_drop = std::cell::Cell::new(None::<std::time::Instant>);
    main.window().on_winit_window_event({
        let (list, pl, refresh, play, tx) = (main_list, pl.as_weak(), refresh.clone(), main_play, tx.clone());
        move |_, event| {
            if let (WindowEvent::DroppedFile(file), Some(pl)) = (event, pl.upgrade()) {
                let known = file.extension().and_then(|e| e.to_str())
                    .is_some_and(|e| ["mp3","flac","wav","aac","ogg","m4a"].contains(&e.to_ascii_lowercase().as_str()));
                if known {
                    let first = last_drop.replace(Some(std::time::Instant::now())).map_or(true, |t| t.elapsed().as_millis() > 500);
                    if first { let _ = tx.send(Cmd::Stop); list.borrow_mut().edit(2, None, vec![]); }
                    list.borrow_mut().edit(0, None, vec![file.clone()]);
                    pl.set_selected(-1);
                    refresh();
                    if first { play(0) }
                }
            }
            EventResult::Propagate
        }
    });
    pl.on_move({ let (list, pl, refresh) = (menu_list.clone(), pl.as_weak(), refresh.clone()); move |from, to| {
        list.borrow_mut().move_track(from as usize, to as usize);
        if let Some(pl) = pl.upgrade() { pl.set_selected(to); }
        refresh();
    } });
    pl.on_reveal(move |i| {
        let Some(path) = menu_list.borrow().tracks.get(i as usize).cloned() else { return };
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            let _ = std::process::Command::new("explorer").raw_arg(format!("/select,\"{}\"", path.display())).spawn();
        }
        #[cfg(not(windows))]
        if let Some(dir) = path.parent() { let _ = std::process::Command::new("xdg-open").arg(dir).spawn(); }
    });
    main.global::<Hit>().on_test(skin::hit);
    equalizer.global::<Hit>().on_test(skin::hit);
    pl.global::<Hit>().on_test(skin::hit);
    let main_shown = Rc::new(std::cell::Cell::new(true));
    // A new menu window each time: a reused one keeps stale pointer state and drops clicks
    let show_menu = {
        let (e, p, w, shown) = (equalizer.as_weak(), pl.as_weak(), main.as_weak(), main_shown.clone());
        let slot = Rc::new(RefCell::new(None::<WindowMenu>));
        Rc::new(move |spot: slint::PhysicalPosition| {
            let (Some(eq), Some(list), Ok(menu)) = (e.upgrade(), p.upgrade(), WindowMenu::new()) else { return };
            menu.set_checks(ModelRc::new(VecModel::from(vec![shown.get(), eq.window().is_visible(), list.window().is_visible()])));
            // Some systems report "not focused" while the menu is still being created
            let mut focused = false;
            menu.window().on_winit_window_event(move |w, event| {
                if let WindowEvent::Focused(now) = event {
                    if focused && !now { let _ = w.hide(); }
                    focused = *now;
                }
                EventResult::Propagate
            });
            menu.on_choose({ let (menu, w, e, p, shown) = (menu.as_weak(), w.clone(), e.clone(), p.clone(), shown.clone()); move |i| {
                let (Some(menu), Some(m), Some(e), Some(p)) = (menu.upgrade(), w.upgrade(), e.upgrade(), p.upgrade()) else { return };
                let _ = menu.hide();
                match i {
                    // Hidden rather than closed: the other windows belong to it. Never hide the last window.
                    0 => if !shown.get() || e.window().is_visible() || p.window().is_visible() {
                        shown.set(!shown.get());
                        m.window().with_winit_window(|w| w.set_visible(shown.get()));
                    },
                    1 => m.invoke_command(7),
                    2 => m.invoke_command(5),
                    _ => m.invoke_command(9),
                }
            } });
            menu.window().set_position(spot);
            let _ = menu.show();
            menu.window().set_position(spot); // some systems place new windows themselves
            menu.window().with_winit_window(|w| w.focus_window());
            *slot.borrow_mut() = Some(menu); // drops the previous one
        })
    };
    // A hidden player comes back if the last other window is closed
    let rescue = slint::Timer::default();
    rescue.start(slint::TimerMode::Repeated, std::time::Duration::from_millis(200), {
        let (e, p, w, shown) = (equalizer.as_weak(), pl.as_weak(), main.as_weak(), main_shown.clone());
        move || {
            let (Some(e), Some(p), Some(m)) = (e.upgrade(), p.upgrade(), w.upgrade()) else { return };
            if !shown.get() && !e.window().is_visible() && !p.window().is_visible() {
                shown.set(true);
                m.window().with_winit_window(|w| w.set_visible(true));
            }
        }
    });
    std::mem::forget(rescue);
    macro_rules! wire_menu {
        ($window:ident) => {{
            let (from, show_menu) = ($window.as_weak(), show_menu.clone());
            $window.on_menu(move |x, y| {
                let Some(from) = from.upgrade() else { return };
                let (at, s) = (from.window().position(), from.window().scale_factor());
                let spot = slint::PhysicalPosition::new(at.x + (x * s) as i32, at.y + (y * s) as i32);
                // Opened after the click has finished, so the clicked window keeps its pointer state
                let show_menu = show_menu.clone();
                slint::Timer::single_shot(std::time::Duration::from_millis(30), move || {
                    show_menu(spot)
                });
            });
        }};
    }
    wire_menu!(main);
    wire_menu!(equalizer);
    wire_menu!(pl);
    // These live as long as the process
    std::mem::forget((timer, analyzer, equalizer, pl, dialog, config));
    Ok(())
}

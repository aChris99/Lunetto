#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod audio;
mod playlist;
use audio::Cmd;
use slint::{ComponentHandle, ModelRc, VecModel};
use std::{cell::RefCell, rc::Rc};
slint::include_modules!();

fn move_by(w: &slint::Window, dx: f32, dy: f32) {
    let (p, s) = (w.position(), w.scale_factor());
    w.set_position(slint::PhysicalPosition::new(p.x + (dx * s) as i32, p.y + (dy * s) as i32));
}

/// Makes the playlist an owned window, so Windows gives both a single taskbar entry.
#[cfg(windows)]
fn share_taskbar(owner: &slint::Window, child: &slint::Window) {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use windows_sys::Win32::UI::WindowsAndMessaging::*;
    let hwnd = |w: &slint::Window| {
        let handle = w.window_handle();
        let raw = handle.window_handle().map(|h| h.as_raw());
        match raw { Ok(RawWindowHandle::Win32(h)) => Some(h.hwnd.get() as *mut core::ffi::c_void), _ => None }
    };
    let (Some(o), Some(c)) = (hwnd(owner), hwnd(child)) else { return };
    // SAFETY: both handles belong to live windows on this (the UI) thread
    unsafe {
        if GetWindowLongPtrW(c, GWLP_HWNDPARENT) != o as isize {
            ShowWindow(c, SW_HIDE); // re-showing refreshes the taskbar
            SetWindowLongPtrW(c, GWLP_HWNDPARENT, o as isize);
            ShowWindow(c, SW_SHOWNA);
        }
    }
}

fn main() -> Result<(), slint::PlatformError> {
    let main = Main::new()?;
    let pl = Playlist::new()?;
    let (tx, status) = audio::start();
    let list = Rc::new(RefCell::new(playlist::List::default()));

    let refresh = {
        let (list, pl) = (list.clone(), pl.as_weak());
        move || {
            let (Some(pl), l) = (pl.upgrade(), list.borrow()) else { return };
            let names: Vec<slint::SharedString> = l.tracks.iter().map(|p| playlist::name(p).into()).collect();
            pl.set_tracks(ModelRc::new(VecModel::from(names)));
            pl.set_current(l.current.map_or(-1, |i| i as i32));
        }
    };
    let play = {
        let (list, tx, main, refresh) = (list.clone(), tx.clone(), main.as_weak(), refresh.clone());
        Rc::new(move |i: usize| {
            let Some(path) = list.borrow().tracks.get(i).cloned() else { return };
            list.borrow_mut().current = Some(i);
            if let Some(m) = main.upgrade() { m.set_track(playlist::name(&path).into()); }
            let _ = tx.send(Cmd::Load(path));
            let _ = tx.send(Cmd::Play);
            refresh();
        })
    };

    main.on_command({
        let weak_main = main.as_weak();
        let (list, tx, play, pl) = (list.clone(), tx.clone(), play.clone(), pl.as_weak());
        move |c| {
            let cur = list.borrow().current;
            if let (true, Some(m)) = (c < 5, weak_main.upgrade()) { m.set_message("".into()); }
            match c {
                // On the first track, or with none selected, (re)start the first one
                0 => play(cur.and_then(|i| i.checked_sub(1)).unwrap_or(0)),
                1 => match cur { Some(_) => { let _ = tx.send(Cmd::Play); } None => play(0) },
                2 => { let _ = tx.send(Cmd::Pause); }
                3 => { let _ = tx.send(Cmd::Stop); }
                4 => play(cur.map_or(0, |i| i + 1)),
                5 => if let Some(pl) = pl.upgrade() {
                    let _ = if pl.window().is_visible() { pl.hide() } else { pl.show() };
                },
                _ => { let _ = slint::quit_event_loop(); }
            }
        }
    });
    main.window().on_close_requested(|| { let _ = slint::quit_event_loop(); slint::CloseRequestResponse::HideWindow });
    main.on_seek({ let (tx, w) = (tx.clone(), main.as_weak()); move |t| { if let Some(m) = w.upgrade() { m.set_message("".into()); } let _ = tx.send(Cmd::Seek(t)); } });
    main.on_set_volume({ let tx = tx.clone(); move |v| { let _ = tx.send(Cmd::Volume(v)); } });
    main.on_drag({ let w = main.as_weak(); move |x, y| if let Some(w) = w.upgrade() { move_by(w.window(), x, y) } });
    pl.on_drag({ let w = pl.as_weak(); move |x, y| if let Some(w) = w.upgrade() { move_by(w.window(), x, y) } });
    pl.on_hide_me({ let w = pl.as_weak(); move || if let Some(w) = w.upgrade() { let _ = w.hide(); } });
    pl.on_resize({ let w = pl.as_weak(); move |dy| if let Some(w) = w.upgrade() {
        let win = w.window();
        let size = win.size().to_logical(win.scale_factor());
        win.set_size(slint::LogicalSize::new(360.0, (size.height + dy).max(160.0)));
    }});
    pl.on_play({ let (play, w) = (play.clone(), main.as_weak()); move |i| { if let Some(m) = w.upgrade() { m.set_message("".into()); } play(i as usize) } });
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

    let timer = slint::Timer::default();
    let weak = main.as_weak();
    #[cfg(windows)]
    let weak_pl = pl.as_weak();
    timer.start(slint::TimerMode::Repeated, std::time::Duration::from_millis(200), move || {
        let Some(m) = weak.upgrade() else { return };
        // Checked on every tick: the native window appears late and may be recreated
        #[cfg(windows)]
        if let Some(pl) = weak_pl.upgrade() {
            if pl.window().is_visible() { share_taskbar(m.window(), pl.window()); }
        }
        let st = {
            let mut s = status.lock().unwrap();
            let copy = s.clone();
            s.finished = false;
            s.error = None;
            copy
        };
        let fmt = |t: f32| format!("{}:{:02}", t as u32 / 60, t as u32 % 60);
        m.set_time(format!("{} / {}", fmt(st.position), fmt(st.duration)).into());
        m.set_duration(st.duration.max(1.0));
        if !m.get_seeking() { m.set_position(st.position); }
        m.set_state(st.state.into());
        if let Some(e) = &st.error {
            // Stays visible after auto-advance, until the next user action
            let l = list.borrow();
            let name = l.current.and_then(|i| l.tracks.get(i)).map(|p| playlist::name(p)).unwrap_or_default();
            m.set_message(format!("{name}: {e}").into());
        }
        if st.finished {
            let next = list.borrow().current.map(|i| i + 1);
            if let Some(i) = next { play(i) }
        }
    });

    main.show()?;
    pl.show()?;
    slint::run_event_loop()
}

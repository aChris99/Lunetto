# Phase 1 test checklist: Windows 10 IoT Enterprise LTSC 2021

Tick each item and note anything unexpected. Each window shows a small readout (size, scale, position, OS).
Nothing has been run on Windows yet, so failures are useful information, not a surprise.

## A. Environment and reproducible build
- [ ] OS is Windows 10 IoT Enterprise LTSC, 21H2, build 19044.x
- [ ] WebView2 runtime present. Version: ______
- [ ] Display scaling: ____ %   Monitors: ____
- [ ] `npm ci` succeeds with no warnings about the lockfile
- [ ] `npm run build` succeeds
- [ ] `cargo test --locked` (in `src-tauri`) compiles and reports **15 passed, 0 failed**. On Linux it is 14; the extra Windows-only test, `destination_held_open_is_retried_until_released`, exercises the locked-file case. Paste the final summary lines
- [ ] `git status` (or comparing files) shows `Cargo.lock` and `package-lock.json` unchanged after the builds

## B. Startup
- [ ] `npm run tauri dev` opens three windows stacked vertically
- [ ] No console or error dialogs; no white flash (a dark flash is fine)
- [ ] Only **one** taskbar button (Main)

## C. Window shape (opaque, undecorated)
- [ ] All three windows are **opaque rectangles** with square corners and no title bar or OS border
- [ ] In the Main window the two test buttons (PNG and SVG) have smooth rounded ends and a soft shadow, and the striped background shows through the soft edges
- [ ] Windows touch edge to edge with no gap

## D. Sizes
- [ ] Readouts: Main `480 x 180`, Equalizer `480 x 180`, Playlist `480 x 320` (logical)
- [ ] At 125% and 150% scaling the logical sizes are unchanged
- [ ] Main and Equalizer cannot be resized from any edge or corner
- [ ] Playlist resizes from all four edges and corners, stops at `320 x 160`, and the "rows would fit" number follows the height

## E. Moving
- [ ] Dragging any non-button area moves that window only
- [ ] Buttons and the playlist list area do not start a drag
- [ ] Windows can be placed apart or overlapping

## F. Closing and reopening
- [ ] EQ / PL buttons show and hide the windows; pressed state matches
- [ ] x on Equalizer hides it, Main stays, EQ button un-presses
- [ ] x on Playlist hides it, Main stays, PL button un-presses
- [ ] Reopening restores the previous position and size
- [ ] x on Main quits the whole app (no leftover process in Task Manager)

## G. Persistence
- [ ] Move all windows, resize the Playlist, hide the Equalizer, quit via Main, relaunch: positions, Playlist size and the hidden state are restored
- [ ] Quit the app from Task Manager right after moving a window: on relaunch it is at (or within a fraction of a second of) the last position
- [ ] Open `%APPDATA%\io.github.achris99.lunetto` after several moves: `config.json` and `config.json.bak` exist, **no leftover `*.tmp` files** (temp names look like `config.json.1234-7.tmp`)
- [ ] The settings folder is named exactly `io.github.achris99.lunetto`, under `%APPDATA%`. After the app has run, `%LOCALAPPDATA%\io.github.achris99.lunetto` (WebView2 data) exists too

## H. Reliable saving on Windows (the replace-over-existing-file question)
Background: `std::fs::rename` replaces an existing file on Windows. The real risk is another program holding `config.json` open without
allowing replacement, so the save retries for about a second before giving up and trying again at the next change.
- [ ] Move a window 30 times in a row: after each pause `config.json` is updated (check the `x` value change); never an error
- [ ] Hold the file open, then move a window (PowerShell, leave the window open):
      `$fs = [IO.File]::Open("$env:APPDATA\io.github.achris99.lunetto\config.json",'Open','Read','Read')`
      Move a window, wait 3 seconds: the app keeps running normally (a message may appear in the console if you run `tauri dev`).
      Then `$fs.Close()`, move the window once more: the new position is saved
- [ ] With the file held open as above, quit via Main's x: the app still exits (within a couple of seconds)

## I. Versioning and recovery
- [ ] Delete the `"version"` line in `config.json`, relaunch: app starts normally, a `config.json.pre-migration-v0.bak` file appears, and the new file has `"version": 1`
- [ ] Set `"version": 99`, relaunch: the app starts with default positions, `config.json` is **not modified** (still says 99), `config.json.v99.bak` exists. Restore your file afterwards
- [ ] Replace the file content with `garbage`, relaunch: defaults (or the last backup if present), and `config.json.corrupt` exists
- [ ] Set a window `x` to `-5000`, relaunch: the window appears on screen at its default position
- [ ] Minimize Main from the taskbar and restore it: its position is unchanged and `config.json` never contains `-32000`
- [ ] Two monitors (if available): move a window to monitor 2, quit, disable monitor 2, relaunch: it comes back on a visible monitor

## J. Resources (informational, idle)
- [ ] CPU ____ %   Memory (app plus WebView2 processes) ____ MB   Alt+Tab shows: ______

## K. Release build
- [ ] `npm run tauri build` succeeds
- [ ] `src-tauri\target\release\lunetto.exe` runs and behaves as above, with no console window
- [ ] The NSIS installer installs, launches and uninstalls cleanly (note any SmartScreen / security prompts)
- [ ] Installed app metadata: Settings > Apps shows publisher "Lunetto contributors"; `lunetto.exe` Properties > Details shows product name "Lunetto" and the copyright line "Copyright (c) 2026 Lunetto contributors"
- [ ] Uninstalling and reinstalling keeps using the same `%APPDATA%\io.github.achris99.lunetto` folder (same installer identity)

## Report back
Send: every failed item with what you saw, the exact build error text if a build failed, the `cargo test` summary lines, and the numbers from A and J.

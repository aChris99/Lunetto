# Architecture (Phase 1)

Status key used below: **Implemented** (and how it was verified), **Planned** (designed, not built), **Open** (needs a decision).

## 1. Principles
- The Rust backend is the single source of truth. Windows are views that send requests and listen to events.
- Window geometry (create, show, hide, position, size) is owned by `windows.rs`. Nothing else moves windows.
- OS-specific code lives in `platform.rs` (later `platform/windows.rs`, `platform/linux.rs` behind `cfg`).
- Modules: `config` (persistence, no Tauri dependency), `windows`, `commands` (thin IPC), `platform`.
  Later phases add `audio`, `playlist`, `equalizer`, `skin` beside them.

## 2. Window chrome: decided
- **All three windows are undecorated.** The player draws its own frames, title bars and controls, so skins define them.
- **Desktop windows are opaque and rectangular.** There is no window transparency and no irregular window shape.
  Alpha exists only inside skin graphics (PNG/SVG composited by the webview over a skin-defined background).
  The native `background_color` is a pre-paint fallback and will later come from the active skin.
- No OS shadow, so a window's outer rectangle equals its visible frame (needed for exact docking).

Consequences, all handled in Phase 1 or planned:
| Concern | Mechanism |
|---|---|
| Moving | `startDragging()` from `ui/src/shared/drag.ts`: any non-interactive area drags. Interactive controls opt out with `data-nodrag` (skins will declare drag regions in their layout). |
| Resizing (Playlist only) | Eight grips call `startResizeDragging(direction)`. Works on Windows, X11 and Wayland because the OS/compositor performs the resize. |
| Close / minimize / system menu | Drawn by the skin and routed to backend commands. There is no native title bar, so no Alt+Space menu or Windows snap layouts. Alt+F4 still produces a close request that we handle. |
| Safety net | The skin validator (future) must guarantee a draggable area and a close control; otherwise the host injects a fallback. A broken skin must never produce an unmovable, unclosable window. |

## 3. Window rules (Implemented)
| Window | Size | Resizable | Close | Taskbar |
|---|---|---|---|---|
| Main | 480x180 logical, fixed | no | quits the app | yes |
| Equalizer | 480x180 logical, fixed | no | hides it | no |
| Playlist | 480x320 initial, min 320x160 | yes, freely | hides it | no |

Equalizer and Playlist are hidden, never destroyed, so reopening is instant and playback is untouched.

Platform finding from the Linux runtime test: with `resizable(false)`, GTK sized the fixed windows from their content (200 px
tall instead of 180). On Linux the fixed windows therefore stay resizable at toolkit level and are pinned with equal min and max
size hints. On Windows `resizable(false)` is used as normal. This is covered by the smoke test, and must be confirmed on Windows (checklist section D).

## 4. Platform policy: decided
Native Wayland is supported and X11/XWayland is **not** forced. Features that need the application to place its own windows
are implemented where the platform allows it and are disabled, without error, where it does not. `platform::can_position_windows()`
is the single switch; the backend reports it to the frontend as `canPositionWindows`.

| Feature | Windows 10/11 | Linux X11 | Linux native Wayland |
|---|---|---|---|
| Independent move and resize (OS-driven) | yes | yes | yes (compositor-driven) |
| Restore window positions | yes | yes | **no**: compositor decides placement |
| Restore Playlist size and visibility | yes | yes | yes |
| Edge snapping | planned | planned | **no** |
| Docking and group move | planned | planned | **no** |
| Group minimize/restore | planned | planned | **limited, to be evaluated per compositor**: clients can ask to minimize but cannot unminimize a window |
| Always-on-top (if ever wanted) | yes | WM-dependent | **no** standard API |

On Wayland the windows remain three fully usable independent windows; they just cannot be glued together. This is accepted and
must not be "fixed" by switching the whole app to XWayland.

## 5. Docking, snapping, group movement, group minimize (Planned, nothing implemented)

### 5.1 Why `startDragging()` is a dead end for group movement, and what replaces it
`startDragging()` hands the move to the OS. While the OS owns the loop we cannot reliably change the dragged window's position:
snapping it, or keeping other windows glued to it, means calling `set_position` from `Moved` events, which arrive late and
visibly lag or jitter, and on X11 the window manager's own loop competes with us. So docking needs a different drag mechanism
per platform, chosen at runtime from capabilities, behind one frontend function in `drag.ts`:

| Mode | Where | How | Consequence |
|---|---|---|---|
| A. OS drag (today) | everywhere, and the only mode on Wayland | `startDragging()` | independent windows only |
| B. Cooperative native hook | Windows | Subclass the window (`WM_ENTERSIZEMOVE`, `WM_MOVING`, `WM_EXITSIZEMOVE`) in `platform/windows.rs`. In `WM_MOVING` we may edit the proposed rectangle (snap) and reposition the other group windows in the same pass (`DeferWindowPos`). We work *inside* the OS loop instead of against it. | smoothest; Windows-only code and `unsafe` |
| C. App-controlled drag | X11 (and optionally Windows) | Do **not** start an OS drag. On mousedown the frontend captures the pointer and reports screen coordinates; the backend computes target positions for the dragged window, snap result and group members, and applies them with `set_position`. | no competing loop; needs per-move IPC (or the backend polling the cursor) |

Decision deferred to the docking phase: prototype B on Windows and C on X11 first and measure jitter. `drag.ts` picks A, B or C from
`PlatformInfo`, so no other frontend code changes.

### 5.2 Docking is an explicit relationship, not "windows that touch"
Two windows whose edges happen to align are **not** docked. A dock link is created only when the user drops a window while a snap
was engaged (the window was inside the snap threshold of another window's edge, and the "no snap" modifier was not held).
A link is removed when the user drags a window beyond the detach threshold from its partner, or explicitly detaches it.
A link can survive while a window is hidden (dormant). When it is shown again it returns to its docked slot.
Open question: Winamp's exact rule for which windows travel when a docked window is dragged. Proposed default: dragging any window
moves every window connected to it through links; a modifier key drags one window alone and breaks its links.

### 5.3 Representation and persistence
Persisted in `config.json` as an additive `layout` section (no version bump; older builds preserve it as an unknown field):

    "layout": { "docks": [ { "child": "equalizer", "parent": "main", "side": "below", "offset": 0 } ] }

- `side` is one of `above | below | left | right`; `offset` is the child's alignment along the shared edge, in logical pixels, so it survives DPI changes.
- Links form a graph; restoration walks it from Main, placing each linked window from its relation. Unlinked windows use their absolute saved position.
- On restore, a link whose geometry cannot be satisfied (monitor missing, position clamped) is dropped rather than half-applied.
- Not persisted: group-minimize state and any in-progress drag. Group minimize uses a transient `suspended` set, so the persisted `visible` flag (user intent) is never touched and an abnormal exit cannot leave a window "hidden forever".
- Native Wayland never creates links.

Hazards to resolve when we get there: windows on monitors with different scale factors (relations must be evaluated in physical pixels at runtime), resizing a docked Playlist from its docked edge, and focus/raise behavior for a group.

### 5.4 Extension points that exist today
- `drag.ts`: single place where a drag begins (selects mode A/B/C later).
- `windows.rs`: single place that moves, shows and hides windows; `handle_window_event` receives every move and resize.
- `platform.rs`: capability flag and the home for `platform/windows.rs` and `platform/linux.rs`.
- `config.rs`: preserves unknown sections, so `layout` can be added without a migration.
- New pure module `layout.rs` (rectangles, snapping, dock graph) with unit tests, independent of Tauri.

## 6. Skins
See `SKIN-REQUIREMENTS.md`. Nothing is implemented in Phase 1; the requirements are recorded so Phase 1 does not conflict with them.
Phase 1 already respects them: undecorated opaque windows, the strict content-security policy, the `data-nodrag` convention, and a frontend
split into shared modules that a skin renderer can build on.

## 7. Persistence
`config.json` in the OS app-config directory (Windows: `%APPDATA%\io.github.achris99.lunetto`). Writes are serialized by a dedicated write mutex that covers the whole operation (serialize current state, back up, replace), so a
slow writer can never overwrite newer state; every temp file has a unique name. Written atomically (temp file, flush, rename with
retry for files briefly locked by other processes), debounced 400 ms, flushed on exit, previous version kept as `config.json.bak`.
Versioning policy (also at the top of `config.rs`): breaking changes bump `CONFIG_VERSION` and add a migration step; an older file is
backed up and migrated; a **newer** file is never touched (kept as `config.json.vN.bak`, saving disabled); a corrupt file is quarantined as
`config.json.corrupt` and the last good backup is tried; unknown fields are preserved.

## 8. What has and has not been verified
| Area | Status |
|---|---|
| Rust backend compiles (Tauri 2.13.0, rustc 1.97.1, Ubuntu 24.04, Linux debug build) | verified |
| 14 config unit tests: repeated saves, versioning, corruption, backup, unknown fields, unique temp names, stale temp cleanup, concurrent saves, and a deterministic write-lock test that fails if the lock is removed (checked by deliberately removing it) | pass on Linux |
| Runtime smoke test on Linux X11 with Openbox (16 checks: sizes, refusal to resize, persistence, hide, quit, restore) | pass |
| Screenshot of the running app (opaque windows, alpha PNG/SVG test) | checked |
| Frontend typecheck, `npm ci`, Vite build | verified |
| Windows build and runtime (including the Windows-only locked-file test) | **not verified, you will test** |
| Release build and installers (`tauri build`) | **not run** |
| Native Wayland runtime | **not tested** |

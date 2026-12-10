> Superseded: the identifier is now decided (`io.github.achris99.lunetto`); see `IDENTIFIER.md` and `CHANGES-final.md`.

# Changes in this revision (r4)

## Configuration writes are now serialized
- A dedicated `write_lock` covers the whole write operation: serialize the current state, back up the previous file, replace it. State is serialized *inside* the lock, so the last writer always writes the newest state.
- Temporary files have unique names (`config.json.<pid>-<counter>.tmp`). The backup is also written through a unique temp file and renamed, so a crash cannot leave a half-written `config.json.bak`.
- Leftover temp files from a crash are removed at startup (only those older than a minute, in case a second instance is writing).
- `ConfigStore` now shuts its saver thread down in `Drop`, which flushes any pending change deterministically.
- Atomic replacement and the Windows sharing-error retry are unchanged.

### Tests (14 on Linux, 15 on Windows)
New: unique temp names; stale temp cleanup; a concurrent-saves stress test (8 writers plus a reader that must never see a partial file); a stress test of `save_now` racing the background saver; and a **deterministic** test that freezes one writer after it serialized old state while another writes new state.
Honest note on test quality: I checked the tests by deliberately removing the lock. The two stress tests still passed (on Linux an atomic rename hides the overlap), so they only detect torn files. The deterministic test failed as it should and is the one that proves the lock.

## Renamed to Lunetto
Product name, window titles, Rust package `lunetto` (library `lunetto_lib`, binary `lunetto` / `lunetto.exe`), npm package, HTML titles, scripts and all documentation.
`Cargo.lock` and `package-lock.json` updated and verified with `cargo test --locked` and `npm ci`. Added bundle category and short description.
The application identifier is **provisional** (`dev.lunetto.player`); options are in `IDENTIFIER.md`. The data folder is `%APPDATA%\dev.lunetto.player`.

## Tested vs not tested
| | Status |
|---|---|
| Rust backend compiles (Linux, rustc 1.97.1, Tauri 2.13.0), no warnings | verified |
| 14 unit tests, with `--locked` | pass on Linux |
| Runtime smoke test, Linux X11 with Openbox, 16 checks, renamed binary | pass |
| `npm ci`, typecheck, frontend build | verified |
| Windows build, runtime, and the Windows-only locked-file test | **not tested** |
| Release build and installers | **not run** |
| Native Wayland | **not tested** |

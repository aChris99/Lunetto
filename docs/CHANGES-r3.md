# Changes in this revision (r3)

## Fixed, found by compiling and running the app on Linux
- **Fixed windows were 200 px tall instead of 180 on Linux** (GTK sizes non-resizable windows from content). Fixed by pinning with min/max size hints.
- **Saved window positions were not restored on relaunch** (the size of a not-yet-shown window was read as ~0, so the on-screen check always failed). Now uses the known size.

## Persistence
- `config.rs` rewritten: version policy and migration chain, newer files never overwritten, backups, quarantine of corrupt files, unknown fields preserved, implausible values dropped.
- Replace strategy: temp file, flush to disk, rename with retry for Windows sharing errors. Correction to the review comment: `std::fs::rename` already replaces an existing file on Windows; the genuine
  failure mode is a briefly locked destination, which is what the retry handles.
- 9 unit tests (+1 Windows-only), including 300 repeated saves over an existing file.

## Architecture and documentation
- `ARCHITECTURE.md` rewritten: undecorated and opaque decision, platform policy (native Wayland supported, no XWayland), corrected docking design (explicit links, three drag modes, persistence model).
- New: `SKIN-REQUIREMENTS.md`, `LICENSING.md`. Updated: `FFMPEG-INVESTIGATION.md` (WMA optional, HE-AAC under investigation).
- New `samples/` (CC0, synthetic, reproducible, verified) for APE, WavPack, HE-AAC, Opus, WMA.

## Reproducibility
- `npm ci` documented and verified; `Cargo.lock` generated and included; `rust-toolchain.toml` pins 1.97.1 (minimum 1.92); `.nvmrc`; `engines` in `package.json`.
- Platform capability `canPositionWindows` reported to the UI; position persistence is skipped where the platform does not allow positioning.

## Known limitations
- Windows: not compiled or run. Release build and installers not run on any platform. Native Wayland not run.
- Docking, snapping, group movement and the skin system are not implemented (by design).
- Linux fixed-window sizing relies on min/max hints; the Openbox test passes, other window managers untested.

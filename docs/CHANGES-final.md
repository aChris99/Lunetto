# Final Phase 1 revision: summary of changes

No feature changes. This revision only sets the permanent identifier and adds licensing.

## 1. Permanent application identifier: `io.github.achris99.lunetto`
- Set in `src-tauri/tauri.conf.json`; replaces the provisional `dev.lunetto.player` everywhere.
- Windows data folders are now `%APPDATA%\io.github.achris99.lunetto` (settings) and `%LOCALAPPDATA%\io.github.achris99.lunetto` (WebView2 data).
  The installer identity is derived from the identifier by Tauri's bundler.
- Updated: build guide, Windows test checklist, architecture notes, README, the runtime smoke-test script. `docs/IDENTIFIER.md` is now a decision record.
- Also added to the bundle metadata: publisher "Lunetto contributors" and copyright "Copyright (c) 2026 Lunetto contributors".

## 2. License: MIT OR Apache-2.0
- Added `LICENSE-MIT` (standard text, "Copyright (c) 2026 Lunetto contributors") and `LICENSE-APACHE` (the unmodified canonical Apache License 2.0, 11,358 bytes, SHA-256 `cfc7749b...523d30`, identical to the apache.org text).
- `license = "MIT OR Apache-2.0"` in `src-tauri/Cargo.toml` (and in `package.json`).
- README: License section explaining that recipients may use either license, plus the standard Rust contribution wording (contributions are dual licensed unless stated otherwise).
  That wording is a policy choice you can remove or replace.
- `THIRD-PARTY-LICENSES.md`: third-party components keep their own licenses; the Lunetto license does not replace or override them; the repository contains no vendored third-party source and no notice was removed;
  separate obligations for **MPL-2.0** (Symphonia, planned) and for the planned dynamically linked **LGPL FFmpeg**; the samples stay **CC0 1.0**.
- Facts found while preparing it, worth knowing:
  - **Five MPL-2.0 crates are already in the Phase 1 dependency tree** (`cssparser`, `cssparser-macros`, `dtoa-short`, `option-ext`, `selectors`), pulled in by Tauri. Which of them end up in each platform's binary is to be confirmed before release.
  - No dependency is GPL, AGPL or undeclared (405 Rust crates checked). `r-efi` offers an optional LGPL choice that we do not rely on.
  - Linux packages that bundle GTK/WebKitGTK (for example AppImage) would carry LGPL obligations for those libraries; to be reviewed in Phase 6.
- `scripts/list-rust-licenses.py` regenerates `docs/third-party/rust-dependencies.csv` (every crate with its declared license).
- `docs/LICENSING.md` is now the decision record; `docs/FFMPEG-INVESTIGATION.md` updated accordingly.

## 3. Not done in Phase 1 (by design)
- The complete third-party notices file (full license texts for everything actually distributed) is a pre-release task. Nothing is distributed yet.
- No SPDX headers in individual source files.

## 4. Verification of this package (Linux only)
Run from a clean extraction of the delivered ZIP: `npm ci`, `npm run build` (typecheck and bundle), `cargo test --locked`, `cargo build --locked`, the runtime smoke test, a check that both lockfiles are unchanged,
a regeneration of the license inventory, and a check of the license files. Results are in the delivery message. **Not tested:** Windows (build, runtime, the Windows-only test), release build and installers, native Wayland.

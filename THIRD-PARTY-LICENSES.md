# Third-party licenses

Lunetto's own source code is available under **MIT OR Apache-2.0** (see `LICENSE-MIT`, `LICENSE-APACHE` and the README).
Lunetto also uses third-party software and data. **Each third-party component keeps its own license, copyright and notices.**
Lunetto's license does not replace, relax or override any of them, and nothing in this repository relicenses a dependency.
This document is an explanation, not legal advice.

## 1. What this repository contains
| Part | License |
|---|---|
| Lunetto source code, build scripts and documentation | MIT OR Apache-2.0, copyright Lunetto contributors, unless a file or folder says otherwise |
| Placeholder application icon (`app-icon.png` and the icons generated from it) | created for the project, same license as the code; to be replaced by real artwork |
| `samples/` (synthetic test audio) | **CC0 1.0**, unchanged. Not covered by MIT/Apache. See `samples/README.md` |
| Third-party dependencies (Rust crates, npm packages) | **not included in this repository.** They are fetched at build time according to `Cargo.lock` and `package-lock.json` and keep their own licenses and notices inside their own packages |

This repository contains no vendored third-party source files. No third-party copyright or license notice has been removed or altered.

## 2. Dependencies in the current Phase 1 build
**Rust:** 405 crates (all platforms, from `Cargo.lock`). The complete list with each crate's declared license is in
`docs/third-party/rust-dependencies.csv` (regenerate with `python3 scripts/list-rust-licenses.py`). Declared licenses, grouped:

| Declared license (SPDX) | Crates |
|---|---|
| MIT OR Apache-2.0 (including the spellings `Apache-2.0 OR MIT`, `MIT/Apache-2.0`) | 228 |
| MIT | 96 |
| Unicode-3.0 | 18 |
| Choices that include MIT or Apache-2.0 plus others (Zlib, BSD-3-Clause, 0BSD, CC0-1.0 / MIT-0, LLVM exception, optional LGPL-2.1+) | 30 |
| Unlicense OR MIT | 16 |
| BSD-3-Clause (alone, or "AND MIT", or "/MIT") | 4 |
| Apache-2.0 (alone, or with the LLVM exception) | 3 |
| ISC, Zlib (alone) | 3 |
| **MPL-2.0** | **5** |
| Combined expressions (`Apache-2.0 AND MIT`, `(MIT OR Apache-2.0) AND Unicode-3.0`) | 2 |
| **Total** | **405** |

No crate is declared GPL or AGPL, and none is undeclared. The permissive licenses above require that their copyright and license
notices are kept with binary distributions; see section 6.

**npm:** one runtime package is bundled into the frontend, `@tauri-apps/api` (Apache-2.0 OR MIT). 77 further packages are build tools
(TypeScript, Vite, the Tauri CLI and their dependencies). They are used on the developer's machine and are not distributed in the application.

**Notable items**
- **Five MPL-2.0 crates are already in the dependency tree:** `cssparser`, `cssparser-macros`, `dtoa-short`, `option-ext` and `selectors`, which Tauri pulls in.
  Until each is confirmed to be build-time only, treat them as part of the distributed binary. Obligations: section 3.
- `r-efi` (two versions) is offered as "MIT OR Apache-2.0 OR LGPL-2.1-or-later". We rely on the MIT or Apache-2.0 option, so the LGPL option does not apply to us.

## 3. MPL-2.0 (the five crates above, and Symphonia in Phase 2)
Symphonia, the planned decoder library, is licensed MPL-2.0. MPL-2.0 is a file-level ("weak") copyleft license:
- It applies **only to the MPL-covered files**. Lunetto's own files can stay under MIT OR Apache-2.0 when combined with them in one program; the MPL does not extend to them.
- **Unmodified use:** keep the copyright and license notices, include the MPL-2.0 text in the distribution's notices, and when distributing the executable, tell recipients that the
  source of the MPL-covered files is available under MPL-2.0 and where to get it (for example the exact crate version on crates.io or the upstream repository; `Cargo.lock` records it).
- **Modified files:** any file you modify stays under MPL-2.0, its source must be made available to recipients of the executable, and the modification should be identified.
  The plan is not to modify Symphonia, and to add behavior through Lunetto's own decoder interface.
- Lunetto's MIT OR Apache-2.0 license grants nothing beyond what the MPL grants for these files, and cannot be used to avoid the MPL's terms for them.

## 4. FFmpeg (LGPL, planned, not yet in this repository)
Phase 2 plans a dynamically linked, LGPL-only FFmpeg build for the formats Symphonia does not cover (see `docs/FFMPEG-INVESTIGATION.md`).
These obligations begin when FFmpeg binaries are first distributed, whether as libraries or as a helper executable:
1. Build with `--disable-gpl --disable-nonfree`; never enable GPL or non-free components. Avoid `--enable-version3` unless needed, because it makes the build LGPL-3.0-or-later.
2. Link dynamically, so a user can replace the FFmpeg libraries with their own build.
3. Ship the LGPL license text and credit FFmpeg in the About screen and documentation.
4. Distribute the exact FFmpeg source used (and any patches) together with a record of the configure options.
5. Do not impose terms that forbid modification for personal use or reverse engineering to debug such modifications.
Patent licensing for codecs is separate from copyright and is not addressed by any of these licenses. Lunetto's MIT OR Apache-2.0 license does not alter FFmpeg's license, and FFmpeg's LGPL does not apply to Lunetto's own files.

## 5. Components Lunetto uses but does not ship
- **Windows:** the Microsoft WebView2 runtime, under Microsoft's terms. Whether it is downloaded or embedded depends on the installer mode chosen in Phase 6.
- **Linux:** GTK 3, WebKitGTK and GLib, LGPL-2.1-or-later system libraries linked dynamically. If a package format bundles them (for example an AppImage),
  the LGPL obligations for those libraries apply to that package. To be reviewed in Phase 6.

## 6. Skins
Skins are data created by their authors and carry their own licenses, which Lunetto does not control. The default skin's artwork and fonts will be chosen with licenses that permit redistribution
and recorded here when they exist.

## 7. What will be produced before a public release (not done in Phase 1)
A complete notices file (full license texts and copyright notices for every dependency that is actually distributed, generated with a tool such as `cargo-about`, plus the npm runtime package),
shipped with the installer and reachable from the About screen; a check that no dependency has a license the project cannot satisfy (for example with `cargo-deny`); and confirmation of which of the five MPL-2.0 crates are linked into each platform's binary.

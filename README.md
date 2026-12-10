# Lunetto, Phase 1 (Foundation)

Three independent, undecorated, opaque native windows (Main player, Equalizer, Playlist editor) with fixed and resizable sizing,
persisted position and visibility, and a modular backend that later phases plug into. No audio, playlist logic, equalizer DSP or skin
system yet; the on-screen UI is diagnostic placeholder chrome. **Lunetto** is the project name; the application identifier is `io.github.achris99.lunetto` (`docs/IDENTIFIER.md`).

## Quick start
See `docs/BUILD-WINDOWS.md` (reproducible build: `npm ci`, `cargo test --locked`, `npm run tauri dev`) and `docs/TEST-CHECKLIST-WINDOWS.md`.
Linux needs `libwebkit2gtk-4.1-dev libgtk-3-dev build-essential libssl-dev librsvg2-dev` (Ubuntu 22.04 / Debian 12 or newer).

## Layout
```
ui/                      three HTML entry points + shared TypeScript
src-tauri/src/           lib.rs, windows.rs, config.rs, commands.rs, platform.rs
src-tauri/Cargo.lock     committed on purpose
scripts/smoke-linux-x11.sh   runtime smoke test (Linux, Xvfb + Openbox)
samples/                 CC0 synthetic test audio for Phase 2
docs/                    architecture, skin requirements, licensing, FFmpeg plan, Windows guides
```

## Decisions recorded
- Windows are undecorated and opaque; alpha lives only inside skin graphics.
- Native Wayland is supported; XWayland is not forced. Window-placement features work on Windows and X11 only.
- WMA is optional; DRM'd WMA is out of scope; HE-AAC is under investigation.
- Open source, dual-licensed **MIT OR Apache-2.0** (see License below). Application identifier: `io.github.achris99.lunetto`.
- Closing Main quits; closing Equalizer or Playlist hides them. Playlist minimum is 320x160.

## Documentation index
`docs/ARCHITECTURE.md` | `docs/SKIN-REQUIREMENTS.md` | `docs/LICENSING.md` | `THIRD-PARTY-LICENSES.md` | `docs/CHANGES-final.md` | `docs/FFMPEG-INVESTIGATION.md` |
`docs/BUILD-WINDOWS.md` | `docs/TEST-CHECKLIST-WINDOWS.md` | `docs/IDENTIFIER.md` | `docs/CHANGES-r3.md` | `docs/CHANGES-r4.md` | `samples/README.md`

## License
Copyright (c) 2026 Lunetto contributors.

Lunetto is licensed under either of

- the Apache License, Version 2.0 ([`LICENSE-APACHE`](LICENSE-APACHE) or <http://www.apache.org/licenses/LICENSE-2.0>)
- the MIT license ([`LICENSE-MIT`](LICENSE-MIT) or <http://opensource.org/licenses/MIT>)

**at your option.** You may use, copy, modify and distribute Lunetto under the terms of whichever one of the two licenses you choose.

Third-party software keeps its own licenses. The Lunetto license does not replace or override them; see [`THIRD-PARTY-LICENSES.md`](THIRD-PARTY-LICENSES.md),
which also describes the separate obligations for Symphonia (MPL-2.0) and the planned dynamically linked FFmpeg (LGPL). The synthetic audio files in `samples/` are
dedicated to the public domain under CC0 1.0 and are not covered by the licenses above.

### Contribution
Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in Lunetto by you, as defined in the Apache-2.0 license,
shall be dual licensed as above, without any additional terms or conditions.

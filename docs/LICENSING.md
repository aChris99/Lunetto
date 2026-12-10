# Licensing: decision record and rationale

**Decision:** Lunetto is dual-licensed **MIT OR Apache-2.0**. Recipients may use, modify and redistribute it under either license, at their choice.
Copyright is held by "Lunetto contributors". The license texts are `LICENSE-MIT` and `LICENSE-APACHE`. Third-party components keep their own licenses:
see `THIRD-PARTY-LICENSES.md`. The synthetic audio samples remain CC0 1.0. This is not legal advice.

The rest of this document is the comparison that led to the decision, kept as rationale.

## 1. Short answer on FFmpeg
Dynamically linking an LGPL FFmpeg does **not** force a license on the player. Both MIT and Apache-2.0 work. The LGPL obligations attach to the
act of distributing FFmpeg's binaries and are the same whichever you choose:
- ship the LGPL text and credit FFmpeg; distribute the exact FFmpeg source and build configuration;
- link dynamically so a user can replace the FFmpeg libraries;
- do not forbid modification for personal use or reverse engineering to debug such modifications (LGPL section 6). Neither MIT nor Apache-2.0 forbids either.
A separate sidecar executable has the same duties. Details of the FFmpeg build are in `FFMPEG-INVESTIGATION.md`.

## 2. Practical differences
| | MIT | Apache-2.0 |
|---|---|---|
| Length and clarity | One short paragraph | Long, precise |
| Patent grant | None stated (a court may imply one; this is debated) | **Explicit** grant from each contributor, ends for anyone who sues over patents in the work |
| Attribution duties | Keep the copyright and license notice | Keep the license, keep any `NOTICE` file, mark changed files |
| Trademark | Silent | Explicitly grants no trademark rights |
| Contributions | Nothing says on what terms they come in | Section 5: contributions are under Apache-2.0 unless stated otherwise, which works without a CLA |
| Proprietary reuse | Allowed | Allowed |
| Compatibility with GPL | GPL-2.0 and GPL-3.0 | **GPL-3.0 only, not GPL-2.0-only** (one-way) |
| Convention in the Rust ecosystem | Common | Common; most core crates are dual `MIT OR Apache-2.0` |

Dual licensing (`MIT OR Apache-2.0`, as Tauri and many Rust crates do) lets each downstream user choose. It costs a second license file
and slightly more explanation, and is the lowest-friction choice for people who want to reuse parts of the code.

## 3. Compatibility with what we plan to depend on
| Component | License | Effect |
|---|---|---|
| Tauri, serde, Lofty (verify) | MIT or Apache-2.0 | fine with either |
| CPAL | Apache-2.0 | fine with either |
| Symphonia | **MPL-2.0** (file-level copyleft) | fine with either. Unmodified use needs notices and a way to obtain its source. If we modify Symphonia files, those files stay MPL-2.0 |
| FFmpeg (LGPL build) | LGPL-2.1+ (LGPL-3 if built with `--enable-version3`) | dynamic linking: see section 1. Never enable GPL or non-free options |
| WebView2 runtime | Microsoft redistribution terms | separate from our license; not part of our source |
| Fonts and artwork in the default skin | each has its own license (e.g. SIL OFL for fonts) | choose assets whose licenses allow redistribution |

Whichever license is chosen, the app needs a third-party notices file (generated from Cargo and npm metadata) and an About screen
listing FFmpeg, Symphonia and the others.

## 4. Things that are separate decisions
- **Skin content license.** Skins are data; their authors choose their own license. Decide the license for the default skin's artwork and for documentation (often a content license such as CC BY or CC0 rather than a code license).
- **Contribution policy:** a Developer Certificate of Origin sign-off or Apache's built-in contribution clause, or a CLA.
- **Copyleft alternatives** (MPL-2.0, GPL-3.0) exist if you later want modifications to stay open. They were not part of the requested comparison.

## 5. How the dual license answers the open questions
1. *Combining with GPL-2.0-only code:* possible, because a recipient can take the code under MIT.
2. *Explicit patent grant:* available to recipients who choose Apache-2.0 (it covers contributors' patents, not patents in the codecs themselves).
3. *Short text vs convention:* the dual license is the common Rust convention, and lets each user pick.

Remaining policy decisions, not yet made: whether to accept contributions under the standard Rust wording (contributions are dual licensed as above unless stated otherwise;
this wording is in the README) or to require a sign-off or CLA, and which license the default skin's artwork will use.

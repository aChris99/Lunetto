# FFmpeg investigation (Phase 2 planning document). Nothing here is implemented or decided.

Status after your review: WMA is **optional**; DRM-protected WMA is out of scope; HE-AAC stays **under investigation**; the project is open source and dual-licensed MIT OR Apache-2.0 (see `LICENSING.md`; FFmpeg's separate obligations are in `THIRD-PARTY-LICENSES.md`).

Goal: keep the specified formats: MP3, FLAC, WAV, AAC, OGG Vorbis, Opus, M4A (AAC and ALAC), APE, WavPack, AIFF, and WMA as an
**optional, best-effort** format. Nothing is dropped silently. This document compares ways to cover the ones Symphonia does not.

## 1. Who covers what
Symphonia status is from its published tables (docs.rs / GitHub README). Verify against the exact version when Phase 2 starts.

| Format | Symphonia | FFmpeg (native decoder) | Conclusion |
|---|---|---|---|
| MP3 | Excellent, gapless | yes | Symphonia |
| FLAC | Excellent, gapless | yes | Symphonia |
| WAV (PCM/ADPCM) | Excellent, gapless | yes | Symphonia |
| OGG Vorbis | Excellent, gapless | yes | Symphonia |
| AIFF | supported (non-default feature), gapless | yes | Symphonia |
| AAC-LC (.aac, .m4a) | Great, **no gapless** | yes | Symphonia, or FFmpeg if gapless matters |
| HE-AAC / HE-AACv2 | no status listed | yes (SBR/PS in native decoder) | **FFmpeg** (or fdk-aac adapter, which is non-free: avoid) |
| ALAC (.m4a) | Great, gapless | yes | Symphonia |
| Opus | no stable status listed; libopus adapter exists | yes (native) | **FFmpeg** or libopus adapter |
| WavPack | crate listed, no status | yes | **FFmpeg** |
| WMA (v1/v2, Pro, Lossless), **optional** | none | yes (wmav1, wmav2, wmapro, wmalossless) | **FFmpeg, no alternative known.** Droppable: build flag and a graceful "unsupported format" message. DRM'd WMA is out of scope |
| APE (Monkey's Audio) | tags only, no decoder | yes (ape) | **FFmpeg**, no practical alternative known |

So FFmpeg is mandatory for **APE**, and the pragmatic path for WavPack, Opus and HE-AAC. WMA, now optional, is the only format that would exist purely because of FFmpeg, and it can be compiled out of the build without touching anything else.

## 2. Which FFmpeg components are actually needed
Libraries: `libavformat`, `libavcodec`, `libavutil`. `libswresample` is optional: sample-format conversion and
resampling can be done in Rust (e.g. `rubato`), which also removes a DLL. No `avfilter`, `swscale`, `avdevice`, `postproc`.

Starting configure line (to validate in the spike; modelled on public minimal LGPL builds):

    ./configure --disable-gpl --disable-nonfree --disable-autodetect --disable-everything \
      --disable-programs --disable-doc --disable-network --disable-debug \
      --disable-avdevice --disable-avfilter --disable-swscale --disable-postproc \
      --enable-shared --disable-static \
      --enable-protocol=file \
      --enable-demuxer=asf,ape,wv,ogg,mov,aac \
      --enable-parser=aac,opus,vorbis \
      --enable-decoder=wmav1,wmav2,wmapro,wmalossless,ape,wavpack,opus,aac,alac

- **Tier A (gaps only):** the list above. Symphonia plays everything else. The WMA decoders and the ASF demuxer are a separable group: remove them if WMA is dropped.
- **Tier B (universal fallback):** add `mp3,flac,vorbis,pcm_*` decoders and their demuxers so FFmpeg could play every
  format, enabling an FFmpeg-only backend if that proves simpler.
- `--disable-autodetect` guarantees no accidental external libraries; `--disable-gpl --disable-nonfree` keeps the
  build LGPL. Never enable libx264/libx265/fdk-aac or similar.

**Size.** No authoritative figure found for this exact set. Public evidence: a static audio-only FFmpeg *executable*
with a broader decoder list and the CLI came to about 4.5 MB. My estimate, to be measured: Tier A roughly 2-4 MB of
DLLs in total, Tier B roughly 3-6 MB. Either is small next to the app's WebView dependency.

## 3. Is a minimal LGPL build practical?
Yes, with high confidence for the technical part: public builds exist using `--disable-gpl --disable-nonfree
--enable-shared` with ASF/WMA, APE, WavPack and Opus decoders enabled and no GPL flag. The spike must still confirm
by actually configuring with `--disable-gpl` and listing the resulting decoders (`ffmpeg -decoders` on a test build).

## 4. Licensing obligations (dynamic linking, LGPL v2.1+). This is not legal advice.
From FFmpeg's own legal checklist and common practice:
1. Do not use GPL or non-free options.
2. Link dynamically (DLLs on Windows, `.so` on Linux) so users can substitute their own build.
3. Ship the license text (COPYING.LGPLv2.1) and credit FFmpeg in the About box / documentation.
4. Distribute the exact FFmpeg source you built (tarball), plus a text file with the configure line.
5. Do not forbid reverse engineering for debugging modifications in your license terms.

A sidecar does **not** remove these duties: distributing FFmpeg binaries in any form triggers them. Patent licensing of
codecs is a separate question from copyright; get advice before commercial distribution. The project is dual-licensed MIT OR Apache-2.0
(`LICENSING.md`); neither license conflicts with dynamic LGPL linking or changes FFmpeg's own license. The obligations are summarized in `THIRD-PARTY-LICENSES.md`.

## 5. Platform dependencies and packaging

### Windows 10 IoT Enterprise LTSC 2021 (21H2, build 19044), primary target
- Build FFmpeg with MinGW-w64 (UCRT) cross-compiled or in MSYS2: `--target-os=mingw32 --arch=x86_64`, `--enable-w32threads`.
  Such DLLs use the Windows UCRT, which is part of Windows 10, so no VC++ redistributable is needed (my understanding; verify on a clean machine).
  An MSVC-built FFmpeg would instead need the VC++ runtime or `/MT`.
- Rust links against import libraries (`.lib`). With MinGW builds create them with `lib.exe /def:`. The DLLs have versioned
  names (for FFmpeg 8.x e.g. `avcodec-62.dll`, `avformat-62.dll`, `avutil-60.dll`; verify).
- DLLs must sit next to the executable (default loader search path). Verify how Tauri's `bundle.resources` places them on Windows.
- Build FFmpeg **once in CI** and publish the artifacts; developer machines download them and never compile FFmpeg.
- Hardened LTSC/IoT machines may run AppLocker or WDAC: unsigned DLLs can be blocked, so sign the DLLs along with the exe.
- The existing static-CRT Rust setting (`.cargo/config.toml`) is compatible as long as memory allocated by FFmpeg is only freed by FFmpeg.

### Linux
- Ship our own `.so` files in the package with an `$ORIGIN` rpath rather than depend on the distro's `libavcodec`
  (ABI and codec set vary between distros). AppImage and deb both need the libraries added through Tauri resources and rpath settings.
- Build in a container with an old glibc baseline (Ubuntu 22.04 / Debian 12 class) for compatibility.
- Cost: our own binaries per architecture and a security-update duty for FFmpeg (it handles untrusted files and has a CVE history).

## 5b. HE-AAC (under investigation)
- Symphonia lists no status for HE-AAC. FFmpeg's native AAC decoder handles SBR and Parametric Stereo, to be confirmed with the supplied samples.
- Not an option: the `fdk-aac` adapter for Symphonia (non-free under FFmpeg's definition).
- Gapless is subtle for HE-AAC. FFmpeg's tracker has a report that the priming and remainder values written for HE-AAC files can disagree between tools, so trimming must be validated against the samples.
- Samples (v1 in MP4 and ADTS, v2 in MP4) are in `samples/`. Decision on support level is part of the spike, after the Phase 1 testing.

## 6. Integration with the Rust audio engine
Both approaches sit behind one trait so the choice stays reversible:

    trait Decoder { open(path), info() -> {sample_rate, channels, duration, gapless_info},
                    read(&mut [f32]) -> frames, seek(position), }

- A router picks the backend by probing content (not only extension): Symphonia first, FFmpeg for the formats in section 1.
- Output is interleaved `f32`, resampled to the device rate in Rust. Decoding runs on its own thread feeding a lock-free
  ring buffer read by the CPAL callback, so the UI can never stall audio.
- Gapless: Symphonia supports it for MP3/FLAC/Vorbis/ALAC/WAV. For FFmpeg, encoder delay/padding arrives as skip-samples
  side data and must be applied by our code (risk to validate: WMA, APE, Opus). AAC and Opus in Symphonia are not gapless, which fits "gapless where supported".
- Metadata: Lofty for tags. Verify whether Lofty reads WMA/ASF tags; if not, read them through FFmpeg's metadata dictionary.
- Rust bindings: `ffmpeg-the-third` 5.0 lists support for FFmpeg 5.1 to 8.1; `rsmpeg` lists 6.x and 7.x in its README;
  `rusty_ffmpeg` is the low-level option and supports dynamic linking via `FFMPEG_DLL_PATH` (with the `.lib` next to the `.dll` on Windows).
  Bindgen normally needs libclang on the build machine unless prebuilt bindings are supplied.

## 7. Approaches compared
| | A. In-process FFI (e.g. `ffmpeg-the-third` + DLLs) | B. Custom helper process (our own small `wp-decode` exe linking the same DLLs) | C. FFmpeg CLI sidecar (`ffmpeg.exe` piping PCM) |
|---|---|---|---|
| Latency / data path | Best, direct memory | Good: PCM over a pipe is trivial bandwidth | Process spawn per track, pipe |
| Seeking | Precise, native API | Precise, we implement the protocol | Restart with `-ss`, coarse and slower |
| Gapless / duration / tags | Full control | Full control | Weak, needs `ffprobe` and heuristics |
| Crash isolation (untrusted files) | None: a decoder crash kills the app | Yes | Yes |
| Build complexity | Highest (bindgen, import libs, DLL placement) | Medium (extra binary + protocol) | Lowest code, but the CLI needs more FFmpeg components (filters), so a larger binary |
| Licensing duty | LGPL duties (section 4) | Same | Same; replacing the exe is trivial |
| Tauri packaging | DLLs as resources | `externalBin` per target triple, plus DLLs | `externalBin` per target triple |
| Fit with "lightweight, reliable" | Good if fuzz-hardened | Very good | Weakest for seek/gapless |

Reading: C is the weakest for a music player (seek, gapless, tags). A and B are close; B buys isolation at the price of a protocol
and a second binary. The `Decoder` trait lets us start with A and move to B without touching the audio engine.

## 8. Proposed Phase 2 spike (time-boxed, before any engine code)
0. Use the files in `samples/` (see its README): all decode correctly with a stock FFmpeg 6.1.1; lossless ones are bit-exact.
1. Build Tier A LGPL FFmpeg for Windows x64 (MinGW UCRT) and Linux x64. Record exact DLL/`.so` sizes.
2. Decode sample files for each format: WMA (v2, Pro, Lossless), APE (several compression levels), WavPack (lossy/hybrid and lossless), Opus, HE-AAC, ALAC.
3. Measure seek accuracy and time, duration accuracy and gapless trim for each.
4. Run both approach A and B on your Windows 10 IoT Enterprise LTSC 2021 machine, including a locked-down DLL check.
5. Decide, then record the decision and the exact configure line in the repo.

Remaining input from you: real files from your own collection for APE (several compression levels), WavPack (including hybrid) and HE-AAC. The synthetic samples cover correctness, not real-world variety.

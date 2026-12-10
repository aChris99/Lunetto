# Test samples (for Phase 2, not used by Phase 1)

Small audio files for the formats that need an extra decoder: **APE, WavPack, HE-AAC**, plus Opus, and one optional WMA.
They are not used by the application yet.

## Licensing
**CC0 1.0 (public domain dedication).** Every file is synthetic: pure sine tones computed by FFmpeg's `aevalsrc` and encoded by us with the
tools listed in `TOOLS.txt`. They contain no recording, music or third-party creative work, so there is nothing to attribute or license from anyone else.
Encoder licenses apply to the encoder software, not to the files it produces. Because HE-AAC and WMA are patent-encumbered formats, this is not legal
advice about decoder patents; the files themselves are our own signal.

Everything is reproducible: run `generate.sh` (needs ffmpeg, wavpack, fdkaac built with HE-AAC support, opusenc, and the Monkey's Audio `mac` encoder), then `verify.sh`.
`SHA256SUMS` lists the checksums of the shipped files.

## Signal design
`steps-*`: 6 s, 44.1 kHz stereo. During second N (0 to 5) the left channel is a sine at 200*(N+1) Hz and the right at 300*(N+1) Hz.
After a seek to a given time, the dominant frequency must match that second, which tests **seek accuracy**, and the left/right pair detects **channel mix-ups**.
`gapless-a` / `gapless-b`: one continuous 440 Hz sine split into two exact 3.0 s halves. Played back to back, a gapless player has no click, gap or phase jump at the join.

## Files
| File | Format | Purpose |
|---|---|---|
| `steps-44k1-16bit-stereo.wav` | PCM reference | ground truth for bit-exact checks |
| `steps-c1000.ape`, `steps-c2000.ape`, `steps-c4000.ape` | APE (fast, normal, extra high) | decoder, compression levels |
| `gapless-a.ape`, `gapless-b.ape` | APE | gapless |
| `steps-lossless.wv` | WavPack lossless | decoder |
| `steps-hybrid192.wv` + `steps-hybrid192.wvc` | WavPack hybrid (lossy file plus correction file) | lossy playback; `.wvc` makes it lossless |
| `gapless-a.wv`, `gapless-b.wv` | WavPack | gapless |
| `steps-heaac-v1.m4a`, `steps-heaac-v1.aac` | HE-AAC v1 (SBR) in MP4 and in raw ADTS | HE-AAC investigation |
| `steps-heaac-v2.m4a` | HE-AAC v2 (SBR + Parametric Stereo) | HE-AAC investigation |
| `steps-opus.opus` | Opus | Opus backend |
| `steps-wmav2.wma` | WMA v2 | optional |
| `gapless-a.wav`, `gapless-b.wav` | PCM reference | gapless ground truth |

## Verification already done (stock FFmpeg 6.1.1, not our future LGPL build)
- APE at all three levels, WavPack lossless and the gapless pairs decode **bit-exactly** to the reference WAV.
- WavPack hybrid, HE-AAC v1/v2, Opus and WMA decode with the right duration and the correct dominant frequency in every second.
- Not verified: seeking, gapless trimming for lossy formats, and playback in our own engine. Those belong to the Phase 2 spike.

## Other sources I looked at and did **not** include
Public test corpora exist (FFmpeg's FATE sample server, Fraunhofer's AAC test bitstreams, Espressif ADF samples, KDE and MusicBrainz Picard test data,
Xiph Opus test vectors), but their redistribution terms are unclear or tied to GPL repositories, so they are only pointers. Check each license before using them.
Your own collection is the best complement, and is never uploaded or redistributed.

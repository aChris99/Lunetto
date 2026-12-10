#!/usr/bin/env bash
# Regenerates every sample in this folder from scratch. All audio is synthetic (pure sine tones
# computed by ffmpeg's aevalsrc), so it contains no third-party creative content and is dedicated
# to the public domain under CC0 1.0. Required tools: ffmpeg, wavpack, fdkaac, opusenc, and the
# Monkey's Audio command-line encoder ("mac"; set MAC_BIN if it is not on PATH).
# HE-AAC: the Ubuntu 24.04 libfdk-aac package rejects profiles 5 and 29, so the samples were made
# with libfdk-aac built from https://github.com/mstorsjo/fdk-aac (put it on LD_LIBRARY_PATH).
set -euo pipefail
cd "$(dirname "$0")"
MAC_BIN="${MAC_BIN:-mac}"
# Plain 44-byte WAV headers (no LIST chunk): the old Monkey's Audio encoder crashes on extra chunks.
PLAIN="-map_metadata -1 -fflags +bitexact -flags:a +bitexact"
rm -f *.wav *.ape *.wv *.wvc *.m4a *.aac *.opus *.wma SHA256SUMS TOOLS.txt

# Reference signal, 6 s, 44.1 kHz, 16-bit stereo. During second N (0-based) the left channel plays
# 200*(N+1) Hz and the right channel 300*(N+1) Hz. After a seek to time t, the dominant frequency
# of the decoded audio must match the step for that second, so seek accuracy can be checked by ear
# or by FFT. The left/right frequencies also detect swapped or mis-mapped channels.
ffmpeg -v error -y -f lavfi -i "aevalsrc='0.5*sin(2*PI*t*200*(floor(t)+1))|0.5*sin(2*PI*t*300*(floor(t)+1))':s=44100:d=6" $PLAIN -c:a pcm_s16le steps-44k1-16bit-stereo.wav

# Gapless pair: one continuous 440 Hz sine cut into two exact 3.0 s halves. Played back to back
# with true gapless support there must be no click, silence or phase jump at the join.
ffmpeg -v error -y -f lavfi -i "aevalsrc='0.5*sin(2*PI*440*t)':s=44100:d=3" -ac 2 $PLAIN -c:a pcm_s16le gapless-a.wav
ffmpeg -v error -y -f lavfi -i "aevalsrc='0.5*sin(2*PI*440*(t+3))':s=44100:d=3" -ac 2 $PLAIN -c:a pcm_s16le gapless-b.wav

# APE (Monkey's Audio): three compression levels
for lvl in 1000 2000 4000; do "$MAC_BIN" steps-44k1-16bit-stereo.wav "steps-c${lvl}.ape" -c"${lvl}" >/dev/null; done
for g in a b; do "$MAC_BIN" "gapless-$g.wav" "gapless-$g.ape" -c2000 >/dev/null; done

# WavPack: lossless, hybrid lossy (with correction file), and the gapless pair
wavpack -q -y -f steps-44k1-16bit-stereo.wav -o steps-lossless.wv
wavpack -q -y -b192 -c steps-44k1-16bit-stereo.wav -o steps-hybrid192.wv
for g in a b; do wavpack -q -y -f "gapless-$g.wav" -o "gapless-$g.wv"; done

# HE-AAC: v1 (AAC-LC + SBR) in MP4 and raw ADTS, and v2 (adds Parametric Stereo)
fdkaac -p 5  -b 64000 -o steps-heaac-v1.m4a steps-44k1-16bit-stereo.wav
fdkaac -p 5  -b 64000 -f 2 -o steps-heaac-v1.aac steps-44k1-16bit-stereo.wav
fdkaac -p 29 -b 32000 -o steps-heaac-v2.m4a steps-44k1-16bit-stereo.wav

# Opus (Symphonia has no stable Opus decoder; used to test whichever backend handles it)
opusenc --quiet --bitrate 96 steps-44k1-16bit-stereo.wav steps-opus.opus

# WMA is optional for this project; one file for completeness
ffmpeg -v error -y -i steps-44k1-16bit-stereo.wav -c:a wmav2 -b:a 128k steps-wmav2.wma

{
  echo "Generated: $(date -u +%Y-%m-%dT%H:%M:%SZ)"
  ffmpeg -version | head -1
  wavpack --version 2>&1 | head -1 || true
  fdkaac --help 2>&1 | head -1 || true
  opusenc --version | head -1
  "$MAC_BIN" 2>&1 | head -1 || true
} > TOOLS.txt

sha256sum *.wav *.ape *.wv *.m4a *.aac *.opus *.wma > SHA256SUMS

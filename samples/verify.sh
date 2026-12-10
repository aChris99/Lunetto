#!/usr/bin/env bash
# Decodes every sample with ffmpeg and checks it. Lossless files must decode bit-exactly to the
# reference WAV. Lossy files are checked for duration and, with python3+numpy, for the expected
# dominant frequency in the middle of seconds 0..5 (left channel 200*(N+1) Hz).
set -uo pipefail
cd "$(dirname "$0")"
pcm_md5() { ffmpeg -v error -i "$1" -f s16le -acodec pcm_s16le - | md5sum | cut -d' ' -f1; }
ref=$(pcm_md5 steps-44k1-16bit-stereo.wav); fail=0
for f in steps-c1000.ape steps-c2000.ape steps-c4000.ape steps-lossless.wv; do
  [ "$(pcm_md5 $f)" = "$ref" ] && echo "PASS bit-exact  $f" || { echo "FAIL bit-exact  $f"; fail=1; }
done
for g in ape wv; do
  a=$( { pcm_md5 gapless-a.$g; pcm_md5 gapless-b.$g; } | tr '\n' ' ')
  b=$( { pcm_md5 gapless-a.wav; pcm_md5 gapless-b.wav; } | tr '\n' ' ')
  [ "$a" = "$b" ] && echo "PASS bit-exact  gapless-a/b.$g" || { echo "FAIL bit-exact  gapless-a/b.$g"; fail=1; }
done
for f in steps-hybrid192.wv steps-heaac-v1.m4a steps-heaac-v1.aac steps-heaac-v2.m4a steps-opus.opus steps-wmav2.wma; do
  python3 - "$f" <<'PY' || fail=1
import subprocess, sys
f = sys.argv[1]
raw = subprocess.run(["ffmpeg","-v","error","-i",f,"-ar","44100","-f","s16le","-acodec","pcm_s16le","-"],capture_output=True).stdout
n = len(raw)//4
if n < 44100*5.5: print(f"FAIL decode      {f} (only {n/44100:.2f}s)"); sys.exit(1)
try:
    import numpy as np
except ImportError:
    print(f"PASS decodes     {f} ({n/44100:.2f}s, frequency check skipped: numpy missing)"); sys.exit(0)
x = np.frombuffer(raw[:n*4], dtype="<i2").reshape(-1,2)[:,0].astype(float)
bad = []
for sec in range(6):
    seg = x[int((sec+0.25)*44100):int((sec+0.75)*44100)]
    spec = np.abs(np.fft.rfft(seg*np.hanning(len(seg))))
    freq = np.argmax(spec)*44100/len(seg)
    if abs(freq-200*(sec+1)) > 20: bad.append((sec,round(freq)))
print(("PASS" if not bad else "FAIL")+f" decodes+freq   {f} ({n/44100:.2f}s)"+(f" mismatches {bad}" if bad else ""))
sys.exit(1 if bad else 0)
PY
done
exit $fail

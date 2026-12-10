#!/usr/bin/env bash
# Runtime smoke test for Linux/X11 under a virtual display with the Openbox window manager.
# Usage: scripts/smoke-linux-x11.sh /path/to/debug/lunetto
# Needs: Xvfb openbox xdotool wmctrl, and `npm ci` already run.
# A debug binary loads the Vite dev server, so this script starts one on port 1420.
set -u
BIN="${1:?path to the lunetto binary}"
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
export DISPLAY=:99 GDK_BACKEND=x11 WEBKIT_DISABLE_COMPOSITING_MODE=1 WEBKIT_DISABLE_DMABUF_RENDERER=1 LIBGL_ALWAYS_SOFTWARE=1
export XDG_CONFIG_HOME="$(mktemp -d)"
CFG="$XDG_CONFIG_HOME/io.github.achris99.lunetto/config.json"
pass=0; fail=0
check() { if [ "$2" = "$3" ]; then echo "PASS  $1 ($2)"; pass=$((pass+1)); else echo "FAIL  $1 (expected '$3', got '$2')"; fail=$((fail+1)); fi; }
wid()  { xdotool search --onlyvisible --name "^$1\$" 2>/dev/null | head -1; }
geom() { local id; id=$(wid "$1"); [ -n "$id" ] && xdotool getwindowgeometry --shell "$id" | awk -F= '/^(X|Y|WIDTH|HEIGHT)=/{printf "%s ", $2}' | sed 's/ $//'; }
closewin() { wmctrl -i -c "$(printf "0x%x" "$(wid "$1")")"; }
cleanup() { kill ${APP:-} ${WM:-} ${VITE:-} ${XVFB:-} 2>/dev/null; wait 2>/dev/null; rm -rf "$XDG_CONFIG_HOME"; }
trap cleanup EXIT

Xvfb :99 -screen 0 1920x1080x24 >/dev/null 2>&1 & XVFB=$!
sleep 1; openbox >/dev/null 2>&1 & WM=$!
(cd "$ROOT" && exec npx vite --port 1420 --strictPort >/tmp/vite.log 2>&1) & VITE=$!
for _ in $(seq 40); do curl -s -o /dev/null http://localhost:1420/player.html && break; sleep 0.5; done

start() { "$BIN" >/tmp/app.log 2>&1 & APP=$!; for _ in $(seq 60); do [ -n "$(wid Lunetto)" ] && [ -n "$(wid 'Lunetto Playlist')" ] && break; sleep 0.5; done; sleep 2; }
start
echo "--- first run (defaults)"
check "main geometry (x y w h)"      "$(geom Lunetto)"             "60 60 480 180"
check "equalizer geometry"           "$(geom 'Lunetto Equalizer')" "60 240 480 180"
check "playlist geometry"            "$(geom 'Lunetto Playlist')"  "60 420 480 320"

echo "--- sizing rules"
xdotool windowsize "$(wid Lunetto)" 900 700; xdotool windowsize "$(wid 'Lunetto Equalizer')" 900 700; xdotool windowsize "$(wid 'Lunetto Playlist')" 100 50; sleep 1
check "main refuses to resize"        "$(geom Lunetto | awk '{print $3"x"$4}')"             "480x180"
check "equalizer refuses to resize"   "$(geom 'Lunetto Equalizer' | awk '{print $3"x"$4}')" "480x180"
check "playlist stops at its minimum" "$(geom 'Lunetto Playlist' | awk '{print $3"x"$4}')"  "320x160"

echo "--- persistence"
xdotool windowmove "$(wid Lunetto)" 700 100
xdotool windowsize "$(wid 'Lunetto Playlist')" 600 400
sleep 1.5
cfgget() { python3 -c "import json,sys; print(json.load(open(sys.argv[1]))['windows'][sys.argv[2]][sys.argv[3]])" "$CFG" "$1" "$2" 2>/dev/null; }
check "main x saved"         "$(cfgget main x)"          "700"
check "playlist width saved" "$(cfgget playlist width)"  "600.0"

echo "--- hide equalizer through its close request (as the x button / Alt+F4 does)"
closewin 'Lunetto Equalizer'; sleep 1
check "equalizer hidden"              "$(wid 'Lunetto Equalizer')" ""
check "main still visible"            "$([ -n "$(wid Lunetto)" ] && echo yes)" "yes"
check "app still running"             "$(kill -0 $APP 2>/dev/null && echo yes)" "yes"
check "equalizer visible=false saved" "$(cfgget equalizer visible)" "False"

echo "--- quit through Main, then relaunch"
closewin Lunetto; sleep 2
check "app exited when main closed"   "$(kill -0 $APP 2>/dev/null && echo yes || echo no)" "no"
start
check "main restored"                 "$(geom Lunetto)"             "700 100 480 180"
check "playlist size restored"        "$(geom 'Lunetto Playlist' | awk '{print $3"x"$4}')" "600x400"
check "equalizer stays hidden"        "$(wid 'Lunetto Equalizer')" ""

echo; echo "passed=$pass failed=$fail"
exit $fail

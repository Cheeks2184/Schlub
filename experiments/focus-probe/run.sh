#!/usr/bin/env bash
# Focus behaviour probe (D14). Investigation only: nothing here ships or runs in CI.
#
# Serves one probe page on two loopback sites (127.0.0.1 and 127.0.0.2, so the
# second navigation is cross-site and swaps the renderer process), then drives
# Chrome over the DevTools protocol in each mode and prints the page's own log
# of focus events. The headed reference runs on a private Xvfb display with no
# window manager.
#
#   experiments/focus-probe/run.sh > experiments/focus-probe/results.txt
#
# Needs: node 24 (global WebSocket), python3, /usr/bin/google-chrome, Xvfb.
# Uses --remote-debugging-port=0 on loopback for brevity; Schlub itself uses a pipe.
set -euo pipefail
cd "$(dirname "$0")"
display=${PROBE_DISPLAY:-:141}
(cd www && exec python3 -m http.server 8731 --bind 127.0.0.1 >/dev/null 2>&1) & s1=$!
(cd www && exec python3 -m http.server 8732 --bind 127.0.0.2 >/dev/null 2>&1) & s2=$!
Xvfb "$display" -screen 0 1600x1000x24 -nolisten tcp >/dev/null 2>&1 & xv=$!
trap 'kill $s1 $s2 $xv 2>/dev/null' EXIT
sleep 1
echo "# $(/usr/bin/google-chrome --version)"
for kind in headless headed; do
  for mode in none emulation front both; do
    echo "######## $kind $mode"
    PROBE_DISPLAY=$display timeout 60 node probe.mjs "$mode" "$kind" http://127.0.0.1:8731/ http://127.0.0.2:8732/
  done
done

#!/usr/bin/env bash
# Two-tab focus probe (D14, S4b). Investigation only: nothing here ships or runs in CI.
#
# Serves one page on two loopback sites (127.0.0.1 and 127.0.0.2, so a
# navigation between them swaps the renderer process) and drives Chrome over
# the DevTools protocol through tab creation, switches, popups, a navigation
# and a close during a switch, and a second window. The headed reference runs
# on a private Xvfb display with no window manager.
#
#   experiments/tabs-probe/run.sh > experiments/tabs-probe/results.txt
#
# Needs: node 24 (global WebSocket), python3, /usr/bin/google-chrome, Xvfb, openbox.
# The headed reference without a window manager is kept for comparison with D14.
set -euo pipefail
cd "$(dirname "$0")"
display=${PROBE_DISPLAY:-:142}
(cd www && exec python3 -m http.server 8741 --bind 127.0.0.1 >/dev/null 2>&1) & s1=$!
(cd www && exec python3 -m http.server 8742 --bind 127.0.0.2 >/dev/null 2>&1) & s2=$!
Xvfb "$display" -screen 0 1600x1000x24 -nolisten tcp >/dev/null 2>&1 & xv=$!
# A second display with a window manager (openbox), so window focus moves
# between windows the way it does on a desktop. Without one, X keeps every
# window "active" and the headed reference shows two focused windows.
wmdisplay=${PROBE_WM_DISPLAY:-:143}
Xvfb "$wmdisplay" -screen 0 1600x1000x24 -nolisten tcp >/dev/null 2>&1 & xv2=$!
sleep 1
DISPLAY=$wmdisplay openbox >/dev/null 2>&1 & wm=$!
trap 'kill $s1 $s2 $xv $xv2 $wm 2>/dev/null' EXIT
sleep 1
echo "# $(/usr/bin/google-chrome --version)"
for run in ${RUNS:-headed-wm:front headed:front headless:front headless:new-first headless:old-first headless:old-emu-front headed:front headless:old-first}; do
  kind=${run%%:*} d=$display
  if [ "$kind" = headed-wm ]; then kind=headed d=$wmdisplay; fi
  echo "######## ${run%%:*} ${run##*:}"
  PROBE_DISPLAY=$d timeout 120 node probe.mjs "${run##*:}" "$kind" http://127.0.0.1:8741/ http://127.0.0.2:8742/
done

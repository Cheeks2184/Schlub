# Tabs probe (D14, S4b)

Investigation only: nothing here ships or runs in CI. `run.sh` drives Chrome over the DevTools protocol through tab creation, switches, popups, a navigation, a close during a switch and a second window. It records every focus, blur and visibility event each page sees, for headed Chrome (with and without a window manager) and for several headless switch orders. [results.txt](results.txt) is the recorded run on Google Chrome 159.0.8154.112. Its "headed-wm front" section is the reference that `switching_tabs_matches_the_headed_order` compares against ([S4b transition order](../../docs/s4b.md#transition-order)).

```sh
experiments/tabs-probe/run.sh > experiments/tabs-probe/results.txt
```

Needs Node 24, Python 3, `/usr/bin/google-chrome`, Xvfb and openbox. openbox was installed for this run (`sudo apt-get install openbox`), so that window focus moves between windows as on a desktop. Without a window manager, X keeps every window "active" and the headed reference shows two focused windows. That run is kept only for comparison with D14. Record it again when Chrome changes focus emulation.

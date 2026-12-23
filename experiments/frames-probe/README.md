# Frames probe (S4b)

Investigation only: nothing here ships or runs in CI. These two scripts answered the questions the [S4b frame design](../../docs/s4b.md#frames) depends on, on headless Google Chrome 159, before any frame code was written.

Serve `www/` on two loopback sites, so the Shipping and Inner frames are out of process:

```sh
(cd www && python3 -m http.server 8751 --bind 127.0.0.1) &
(cd www && python3 -m http.server 8752 --bind 127.0.0.2) &
node probe.mjs  http://127.0.0.1:8751/   # targets, frame tree, accessibility trees, a process swap
node probe2.mjs http://127.0.0.1:8751/   # dialogs, hit testing and keys across frames
```

Needs Node 24 (global `WebSocket`) and `/usr/bin/google-chrome`. Each run uses a fresh temporary profile.

What was measured and is relied on:

- Same-site frames share the tab's session. Cross-site and sandboxed frames are separate `iframe` targets with their own sessions under auto-attach.
- `DOM.getNodeForLocation` on the tab's session descends into same-process frames. For an out-of-process frame it returns the `<iframe>` element, so Schlub hit-tests level by level.
- Keys sent to the tab's session reach an element focused inside an out-of-process frame.
- A dialog opened by an out-of-process frame is reported on the tab's session. `Page.handleJavaScriptDialog` works only on the top-level session.
- Swapping a frame to another site keeps its frame ID and detaches the old out-of-process target.

// Two-tab focus probe over the DevTools protocol (D14 S4b clarification).
// Investigation only, not shipped.
// usage: node probe.mjs <mode> <headless|headed> <url1> <url2-cross-site>
//   modes: front       bringToFront on the new foreground tab only (headed reference uses this)
//          new-first   bringToFront(new), emulation on (new), emulation off (old)
//          old-first   emulation off (old), bringToFront(new), emulation on (new)
//          old-emu-front  emulation off (old), emulation on (new), bringToFront(new)
// Each scenario prints every tab's events since the last checkpoint, merged in
// time order, then each tab's document.hasFocus(), visibility and active element.
import { spawn } from 'node:child_process';
import { mkdtempSync, rmSync } from 'node:fs';
const [mode, kind, url1, url2] = process.argv.slice(2);
const dir = mkdtempSync('/tmp/tabsprobe-');
const args = [`--user-data-dir=${dir}`, '--remote-debugging-port=0', '--no-first-run', '--no-default-browser-check', '--window-size=1000,700', '--disable-popup-blocking', 'about:blank'];
if (kind === 'headless') args.unshift('--headless');
const env = { ...process.env }; if (kind === 'headed') env.DISPLAY = process.env.PROBE_DISPLAY;
const chrome = spawn('/usr/bin/google-chrome', args, { env, stdio: ['ignore', 'ignore', 'pipe'] });
const wsUrl = await new Promise((res) => { let b = ''; chrome.stderr.on('data', (d) => { b += d; const m = b.match(/ws:\/\/\S+/); if (m) res(m[0]); }); });
const ws = new WebSocket(wsUrl); await new Promise((r) => ws.addEventListener('open', r));
let id = 0; const pend = new Map(); const tabs = new Map(); // targetId -> {sid, name}
const created = [];
ws.addEventListener('message', (e) => {
  const m = JSON.parse(e.data);
  if (m.id && pend.has(m.id)) { pend.get(m.id)(m); pend.delete(m.id); return; }
  if (m.method === 'Target.targetCreated' && m.params.targetInfo.type === 'page') created.push(m.params.targetInfo);
  if (m.method === 'Target.targetDestroyed') { for (const [t, v] of tabs) if (t === m.params.targetId) v.gone = true; }
});
// Every command has a deadline: a command sent to a target that is closing may
// never be answered (seen in the first runs), so a missing reply is reported.
const call = (method, params = {}, sessionId) => new Promise((r) => {
  const i = ++id; pend.set(i, r); ws.send(JSON.stringify({ id: i, method, params, sessionId }));
  setTimeout(() => { if (pend.has(i)) { pend.delete(i); console.log(`   (no reply to ${method} within 2 s)`); r({ error: 'timeout' }); } }, 2000);
});
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
await call('Target.setDiscoverTargets', { discover: true });
const attach = async (targetId, name, emulate) => {
  const { result: { sessionId: sid } } = await call('Target.attachToTarget', { targetId, flatten: true });
  await call('Page.enable', {}, sid);
  if (emulate) await call('Emulation.setFocusEmulationEnabled', { enabled: true }, sid);
  tabs.set(targetId, { sid, name, emu: emulate });
  return targetId;
};
const ev = async (t, expr) => (await call('Runtime.evaluate', { expression: expr, returnByValue: true }, tabs.get(t).sid)).result?.result?.value;
const t0 = Date.now();
const checkpoint = async (label) => {
  await sleep(500);
  const lines = [];
  for (const [t, v] of tabs) {
    if (v.gone) continue;
    const l = await ev(t, 'window.__log ? window.__log.splice(0) : []');
    for (const s of l || []) { const [ts, ...rest] = s.split(' '); lines.push([Number(ts), rest.join(' ')]); }
  }
  lines.sort((a, b) => a[0] - b[0]);
  console.log('==', label);
  for (const [ts, s] of lines) console.log(`   ${String(Math.round(ts - t0)).padStart(6)} ${s}`);
  for (const [t, v] of tabs) {
    if (v.gone) { console.log(`   [${v.name}] closed`); continue; }
    const st = await ev(t, '({f: document.hasFocus(), v: document.visibilityState, a: document.activeElement && (document.activeElement.id || document.activeElement.tagName)})');
    console.log(`   [${v.name}] hasFocus=${st?.f} vis=${st?.v} active=${st?.a} emu=${v.emu}`);
  }
};
// Make `to` the foreground tab, the way the mode says.
const switchTo = async (to, from) => {
  const s = (t) => tabs.get(t).sid;
  const emu = async (t, on) => { if (kind === 'headless') { await call('Emulation.setFocusEmulationEnabled', { enabled: on }, s(t)); tabs.get(t).emu = on; } };
  if (mode === 'front') { await call('Page.bringToFront', {}, s(to)); return; }
  if (mode === 'new-first') { await call('Page.bringToFront', {}, s(to)); await emu(to, true); if (from && !tabs.get(from).gone) await emu(from, false); return; }
  if (mode === 'old-emu-front') { if (from && !tabs.get(from).gone) await emu(from, false); await emu(to, true); await call('Page.bringToFront', {}, s(to)); return; }
  if (mode === 'old-first') { if (from && !tabs.get(from).gone) await emu(from, false); await call('Page.bringToFront', {}, s(to)); await emu(to, true); return; }
  throw new Error('mode ' + mode);
};
const newTarget = async (pred, name) => {
  for (let i = 0; i < 100; i++) { const c = created.find(pred); if (c) { created.splice(created.indexOf(c), 1); return attach(c.targetId, name, false); } await sleep(20); }
  throw new Error('no new target ' + name);
};
const click = async (t, sel) => {
  const box = await ev(t, `(()=>{const r=document.querySelector(${JSON.stringify(sel)}).getBoundingClientRect();return [r.x+r.width/2,r.y+r.height/2]})()`);
  for (const type of ['mousePressed', 'mouseReleased']) await call('Input.dispatchMouseEvent', { type, x: box[0], y: box[1], button: 'left', clickCount: 1 }, tabs.get(t).sid);
};

// Attach the initial page as Schlub does: front + emulation (headless) or front (headed).
const { result: { targetInfos } } = await call('Target.getTargets');
created.length = 0;
const t1 = await attach(targetInfos.find((t) => t.type === 'page').targetId, 't1', kind === 'headless');
await call('Page.bringToFront', {}, tabs.get(t1).sid);
await call('Page.navigate', { url: url1 + '?name=t1' }, tabs.get(t1).sid);
await checkpoint('1 t1 loaded (single tab)');

// 2. A second tab opened by the controller, then made foreground.
const { result: { targetId: t2id } } = await call('Target.createTarget', { url: url1 + '?name=t2', background: true });
await sleep(50); created.splice(0);
const t2 = await attach(t2id, 't2', false);
await checkpoint('2 t2 created in the background (before any switch)');
await switchTo(t2, t1);
await checkpoint('3 switch t1 -> t2');
await switchTo(t1, t2);
await checkpoint('4 switch back t2 -> t1');

// 3. A click that opens a popup window, then one that opens a tab.
await click(t1, '#pop');
const p1 = await newTarget((c) => c.openerId === t1, 'popup');
await checkpoint('5 popup opened by a click in t1 (before any switch)');
await switchTo(p1, t1);
await checkpoint('6 switch t1 -> popup');
await switchTo(t1, p1);
await click(t1, '#tab');
const nt = await newTarget((c) => c.openerId === t1, 'newtab');
await checkpoint('7 back to t1, then a target=_blank click (before any switch)');
await switchTo(nt, t1);
await checkpoint('8 switch t1 -> newtab');

// 4. A navigation of the target during the switch (cross-site, process swap).
const nav = call('Page.navigate', { url: url2 + '?name=t2' }, tabs.get(t2).sid);
await switchTo(t2, nt);
await nav;
await checkpoint('9 switch newtab -> t2 while t2 navigates cross-site');

// 5. Closing the foreground tab during the transition back to t1.
const closing = call('Target.closeTarget', { targetId: t2 });
await switchTo(t1, t2);
await closing; tabs.get(t2).gone = true;
await checkpoint('10 close t2 while switching to t1');

// 6. The foreground tab closes itself (window.close from the page) -> what gains focus?
await switchTo(p1, t1);
await sleep(100);
await click(p1, '#close');
await sleep(300); tabs.get(p1).gone = true;
await checkpoint('11 popup in front closes itself (no switch by the controller)');

// 7. A new window opened by the controller.
const { result: { targetId: w2id } } = await call('Target.createTarget', { url: url1 + '?name=w2', newWindow: true, background: true });
await sleep(50); created.splice(0);
const w2 = await attach(w2id, 'w2', false);
await checkpoint('12 new window created in the background');
await switchTo(w2, t1);
await checkpoint('13 switch t1 -> w2 (other window)');
// 8. Headless keeps window-level focus per window: try minimizing the
// background window, then restoring it as the switch back.
const { result: win1 } = await call('Browser.getWindowForTarget', { targetId: t1 });
const { result: win2 } = await call('Browser.getWindowForTarget', { targetId: w2 });
console.log('   windows', JSON.stringify({ t1: win1?.windowId, w2: win2?.windowId }));
await call('Browser.setWindowBounds', { windowId: win1.windowId, bounds: { windowState: 'minimized' } });
await checkpoint('14 minimize the t1 window while w2 is in front');
await call('Browser.setWindowBounds', { windowId: win1.windowId, bounds: { windowState: 'normal' } });
await switchTo(t1, w2);
await checkpoint('15 restore the t1 window and switch w2 -> t1');
const { result: { targetInfos: final } } = await call('Target.getTargets');
console.log('   targets', JSON.stringify(final.filter((t) => t.type === 'page').map((t) => ({ name: [...tabs].find(([k]) => k === t.targetId)?.[1].name, opener: t.openerId ? [...tabs].find(([k]) => k === t.openerId)?.[1].name : undefined }))));
ws.close(); chrome.kill('SIGTERM'); await sleep(300); rmSync(dir, { recursive: true, force: true });

// Focus behaviour probe over the DevTools protocol (D14). Investigation only, not shipped.
// usage: node probe.mjs <none|emulation|front|both> <headless|headed> <url1> <url2-cross-site>
import { spawn } from 'node:child_process';
import { mkdtempSync, rmSync } from 'node:fs';
const [mode, kind, url1, url2] = process.argv.slice(2);
const dir = mkdtempSync('/tmp/focusprobe-');
const args = [`--user-data-dir=${dir}`, '--remote-debugging-port=0', '--no-first-run', '--no-default-browser-check', '--window-size=1280,720', 'about:blank'];
if (kind === 'headless') args.unshift('--headless');
const env = { ...process.env }; if (kind === 'headed') env.DISPLAY = process.env.PROBE_DISPLAY;
const chrome = spawn('/usr/bin/google-chrome', args, { env, stdio: ['ignore', 'ignore', 'pipe'] });
const wsUrl = await new Promise((res) => { let b = ''; chrome.stderr.on('data', (d) => { b += d; const m = b.match(/ws:\/\/\S+/); if (m) res(m[0]); }); });
const ws = new WebSocket(wsUrl); await new Promise((r) => ws.addEventListener('open', r));
let id = 0; const pend = new Map();
ws.addEventListener('message', (e) => { const m = JSON.parse(e.data); if (m.id && pend.has(m.id)) { pend.get(m.id)(m); pend.delete(m.id); } });
const call = (method, params = {}, sessionId) => new Promise((r) => { const i = ++id; pend.set(i, r); ws.send(JSON.stringify({ id: i, method, params, sessionId })); });
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const { result: { targetInfos } } = await call('Target.getTargets');
const page = targetInfos.find((t) => t.type === 'page');
const { result: { sessionId: sid } } = await call('Target.attachToTarget', { targetId: page.targetId, flatten: true });
await call('Page.enable', {}, sid);
if (mode === 'emulation' || mode === 'both') console.log('setFocusEmulationEnabled', JSON.stringify((await call('Emulation.setFocusEmulationEnabled', { enabled: true }, sid)).error || 'ok'));
if (mode === 'front' || mode === 'both') console.log('bringToFront', JSON.stringify((await call('Page.bringToFront', {}, sid)).error || 'ok'));
const ev = async (expr) => (await call('Runtime.evaluate', { expression: expr, returnByValue: true }, sid)).result?.result?.value;
const log = async (label) => { console.log('--', label, JSON.stringify(await ev('window.__log.splice(0)'))); };
for (const [n, url] of [[1, url1], [2, url2]]) {
  await call('Page.navigate', { url }, sid); await sleep(600);
  console.log(`== page ${n} ${new URL(url).host}`);
  await log('after load');
  console.log('   state', JSON.stringify(await ev('({hasFocus: document.hasFocus(), vis: document.visibilityState, active: document.activeElement && (document.activeElement.id||document.activeElement.tagName)})')));
  await ev("document.getElementById('a').focus()"); await log('el.focus() a');
  const { result: { root } } = await call('DOM.getDocument', {}, sid);
  const { result: { nodeId } } = await call('DOM.querySelector', { nodeId: root.nodeId, selector: '#b' }, sid);
  await call('DOM.focus', { nodeId }, sid); await sleep(50); await log('DOM.focus b');
  const box = await ev("(()=>{const r=document.getElementById('btn').getBoundingClientRect();return [r.x+r.width/2,r.y+r.height/2]})()");
  for (const type of ['mousePressed', 'mouseReleased']) await call('Input.dispatchMouseEvent', { type, x: box[0], y: box[1], button: 'left', clickCount: 1 }, sid);
  await sleep(50); await log('mouse click btn');
  await call('Input.dispatchKeyEvent', { type: 'rawKeyDown', key: 'Tab', code: 'Tab', windowsVirtualKeyCode: 9 }, sid);
  await call('Input.dispatchKeyEvent', { type: 'keyUp', key: 'Tab', code: 'Tab', windowsVirtualKeyCode: 9 }, sid);
  await sleep(50); await log('Tab key');
  console.log('   after', JSON.stringify(await ev("({hasFocus: document.hasFocus(), active: document.activeElement.id, focusVisible: document.activeElement.matches(':focus-visible')})")));
}
ws.close(); chrome.kill('SIGTERM'); await sleep(300); rmSync(dir, { recursive: true, force: true });

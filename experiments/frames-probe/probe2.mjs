// Frames probe 2 (S4b): dialogs, hit testing and keys across frames. Investigation only.
import { spawn } from 'node:child_process';
import { mkdtempSync } from 'node:fs';
const [url] = process.argv.slice(2);
const chrome = spawn('/usr/bin/google-chrome', ['--headless', `--user-data-dir=${mkdtempSync('/tmp/framesprobe-')}`, '--remote-debugging-port=0', '--no-first-run', 'about:blank'], { stdio: ['ignore', 'ignore', 'pipe'] });
const wsUrl = await new Promise((res) => { let b = ''; chrome.stderr.on('data', (d) => { b += d; const m = b.match(/ws:\/\/\S+/); if (m) res(m[0]); }); });
const ws = new WebSocket(wsUrl); await new Promise((r) => ws.addEventListener('open', r));
let id = 0; const pend = new Map(); const events = [];
ws.addEventListener('message', (e) => { const m = JSON.parse(e.data); if (m.id && pend.has(m.id)) { pend.get(m.id)(m); pend.delete(m.id); return; } events.push(m); });
const call = (method, params = {}, sessionId) => new Promise((r) => { const i = ++id; pend.set(i, r); ws.send(JSON.stringify({ id: i, method, params, sessionId }));
  setTimeout(() => { if (pend.has(i)) { pend.delete(i); r({ error: 'timeout ' + method }); } }, 3000); });
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const page = (await call('Target.getTargets')).result.targetInfos.find((t) => t.type === 'page');
const sid = (await call('Target.attachToTarget', { targetId: page.targetId, flatten: true })).result.sessionId;
await call('Page.enable', {}, sid);
await call('Emulation.setFocusEmulationEnabled', { enabled: true }, sid);
await call('Target.setAutoAttach', { autoAttach: true, waitForDebuggerOnStart: false, flatten: true }, sid);
await call('Page.navigate', { url }, sid);
await sleep(1500);
const kids = events.filter((m) => m.method === 'Target.attachedToTarget').map((m) => m.params);
for (const k of kids) await call('Page.enable', {}, k.sessionId);
const urlOf = async (s) => (await call('Runtime.evaluate', { expression: 'location.href', returnByValue: true }, s)).result.result.value;
const ship = []; for (const k of kids) ship.push([await urlOf(k.sessionId), k.sessionId]);
console.log('children', ship.map(([u]) => u).join(' '));
const shipSid = ship.find(([u]) => u.includes('shipping'))[1];
// Hit tests in top-session page coordinates.
const doc = await call('DOM.getDocument', { depth: -1, pierce: true }, sid);
const btns = []; const walk = (n, f) => { if (n.localName === 'button' || n.localName === 'input' || n.localName === 'iframe') btns.push([n.localName, n.backendNodeId, f, n.attributes?.join(' ')]); (n.children || []).forEach((c) => walk(c, f)); if (n.contentDocument) walk(n.contentDocument, n.contentDocument.documentURL); };
walk(doc.result.root, 'top');
for (const [tag, b, f, a] of btns) { const q = (await call('DOM.getContentQuads', { backendNodeId: b }, sid)).result?.quads?.[0]; if (!q) continue; const x = (q[0] + q[2]) / 2, y = (q[1] + q[5]) / 2;
  const h = await call('DOM.getNodeForLocation', { x: Math.round(x), y: Math.round(y), includeUserAgentShadowDOM: true }, sid);
  console.log(`hit ${tag} ${b} in ${f} ${a?.slice(0, 40)} @${Math.round(x)},${Math.round(y)} ->`, JSON.stringify(h.result ?? h.error)); }
// Keys after DOM.focus inside the cross-site frame.
const sdoc = await call('DOM.getDocument', { depth: -1 }, shipSid);
let inp; const w2 = (n) => { if (n.localName === 'input') inp = n.backendNodeId; (n.children || []).forEach(w2); }; w2(sdoc.result.root);
console.log('focus', JSON.stringify(await call('DOM.focus', { backendNodeId: inp }, shipSid)));
for (const c of 'abc') { await call('Input.dispatchKeyEvent', { type: 'keyDown', key: c, text: c }, sid); await call('Input.dispatchKeyEvent', { type: 'keyUp', key: c }, sid); }
console.log('shipping value via top-session keys:', (await call('Runtime.evaluate', { expression: "document.getElementById('n').value + ' hasFocus=' + document.hasFocus()", returnByValue: true }, shipSid)).result.result.value);
console.log('top hasFocus', (await call('Runtime.evaluate', { expression: 'document.hasFocus() + " active=" + document.activeElement.title', returnByValue: true }, sid)).result.result.value);
// A dialog from the cross-site frame: which session reports it?
const e0 = events.length;
call('Runtime.evaluate', { expression: "document.querySelector('button').click()" }, shipSid);
await sleep(800);
console.log('dialog events:', events.slice(e0).filter((m) => m.method.includes('Dialog')).map((m) => `${m.method} sid=${m.sessionId === sid ? 'top' : m.sessionId === shipSid ? 'shipping' : m.sessionId} url=${m.params.url}`).join(' ; '));
const onTop = await call('Page.handleJavaScriptDialog', { accept: true }, sid); console.log('handle on top:', JSON.stringify(onTop.error ?? onTop.result));
const onShip = await call('Page.handleJavaScriptDialog', { accept: true }, shipSid); console.log('handle on shipping:', JSON.stringify(onShip.error ?? onShip.result));
await sleep(300);
console.log('after:', events.slice(e0).filter((m) => m.method.includes('Dialog')).map((m) => `${m.method} sid=${m.sessionId === sid ? 'top' : m.sessionId === shipSid ? 'shipping' : m.sessionId}`).join(' ; '));
// Overlay over the billing frame in the top document: hit test.
await call('Runtime.evaluate', { expression: "const d=document.createElement('div');d.style='position:absolute;left:0;top:0;width:400px;height:400px;background:rgba(0,0,0,.1)';d.id='ov';document.body.append(d)" }, sid);
for (const [tag, b, f] of btns.filter(([t]) => t === 'button')) { const q = (await call('DOM.getContentQuads', { backendNodeId: b }, sid)).result?.quads?.[0]; if (!q) continue;
  const h = await call('DOM.getNodeForLocation', { x: Math.round((q[0] + q[2]) / 2), y: Math.round((q[1] + q[5]) / 2) }, sid); console.log(`overlay hit ${b} ${f} ->`, JSON.stringify(h.result)); }
chrome.kill();

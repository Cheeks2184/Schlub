// Frames probe over the DevTools protocol (S4b). Investigation only, not shipped.
// usage: node probe.mjs <url>
import { spawn } from 'node:child_process';
import { mkdtempSync } from 'node:fs';
const [url] = process.argv.slice(2);
const dir = mkdtempSync('/tmp/framesprobe-');
const chrome = spawn('/usr/bin/google-chrome', ['--headless', `--user-data-dir=${dir}`, '--remote-debugging-port=0', '--no-first-run', 'about:blank'], { stdio: ['ignore', 'ignore', 'pipe'] });
const wsUrl = await new Promise((res) => { let b = ''; chrome.stderr.on('data', (d) => { b += d; const m = b.match(/ws:\/\/\S+/); if (m) res(m[0]); }); });
const ws = new WebSocket(wsUrl); await new Promise((r) => ws.addEventListener('open', r));
let id = 0; const pend = new Map(); const events = [];
ws.addEventListener('message', (e) => { const m = JSON.parse(e.data); if (m.id && pend.has(m.id)) { pend.get(m.id)(m); pend.delete(m.id); return; } events.push(m); });
const call = (method, params = {}, sessionId) => new Promise((r) => { const i = ++id; pend.set(i, r); ws.send(JSON.stringify({ id: i, method, params, sessionId }));
  setTimeout(() => { if (pend.has(i)) { pend.delete(i); r({ error: 'timeout ' + method }); } }, 3000); });
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const { result: { targetInfos } } = await call('Target.getTargets');
const page = targetInfos.find((t) => t.type === 'page');
const { result: { sessionId: sid } } = await call('Target.attachToTarget', { targetId: page.targetId, flatten: true });
await call('Page.enable', {}, sid);
await call('Target.setAutoAttach', { autoAttach: true, waitForDebuggerOnStart: false, flatten: true }, sid);
await call('Page.navigate', { url }, sid);
await sleep(1500);
const att = events.filter((m) => m.method === 'Target.attachedToTarget');
console.log('attached:', att.map((m) => `${m.params.targetInfo.type} ${m.params.targetInfo.url} sid=${m.params.sessionId.slice(0, 6)} parent=${m.sessionId?.slice(0, 6)}`).join('\n  '));
const tree = (await call('Page.getFrameTree', {}, sid)).result.frameTree;
const walk = (t, d = 0) => { console.log(' '.repeat(d * 2) + `frame ${t.frame.id.slice(0, 8)} ${t.frame.url} cross=${t.frame.crossOriginIsolatedContextType} sec=${t.frame.securityOrigin}`); (t.childFrames || []).forEach((c) => walk(c, d + 1)); };
walk(tree);
const ax = (await call('Accessibility.getFullAXTree', {}, sid)).result.nodes;
console.log('top AX:', ax.filter((n) => !n.ignored).map((n) => `${n.role?.value}:${n.name?.value ?? ''}${n.frameId ? '@' + n.frameId.slice(0, 6) : ''}${n.childIds?.length ? '' : ''}`).join(' | '));
for (const n of ax.filter((n) => n.role?.value === 'Iframe')) console.log('iframe node', JSON.stringify(n).slice(0, 300));
const walkf = async (t) => { for (const c of t.childFrames || []) { const r = await call('Accessibility.getFullAXTree', { frameId: c.frame.id }, sid);
  console.log(`frame ${c.frame.url} AX via top:`, r.error ? JSON.stringify(r.error) : r.result.nodes.filter((n) => !n.ignored).map((n) => `${n.role?.value}:${n.name?.value ?? ''}`).join(' | ')); await walkf(c); } };
await walkf(tree);
for (const a of att) { const s = a.params.sessionId; await call('Runtime.runIfWaitingForDebugger', {}, s); await call('Page.enable', {}, s);
  const ft = (await call('Page.getFrameTree', {}, s)).result?.frameTree; console.log('oopif session tree:', JSON.stringify(ft?.frame?.id?.slice(0,8)), ft?.frame?.url, 'parent', ft?.frame?.parentId?.slice(0,8), 'children', (ft?.childFrames||[]).length);
  const r = await call('Accessibility.getFullAXTree', {}, s); console.log('  AX:', r.error ? JSON.stringify(r.error) : r.result.nodes.filter((n) => !n.ignored).map((n) => `${n.role?.value}:${n.name?.value ?? ''}`).join(' | '));
  const doc = await call('DOM.getDocument', { depth: -1, pierce: false }, s);
  const find = (n) => n.localName === 'button' ? n : (n.children || []).map(find).find(Boolean) || (n.contentDocument && find(n.contentDocument));
  const b = find(doc.result.root); if (b) { const q = await call('DOM.getContentQuads', { backendNodeId: b.backendNodeId }, s); console.log('  button backend', b.backendNodeId, 'quads in child session', JSON.stringify(q.result?.quads)); }
}
// Owner element and its quads in the top session.
for (const c of tree.childFrames || []) { const o = await call('DOM.getFrameOwner', { frameId: c.frame.id }, sid); const q = await call('DOM.getContentQuads', { backendNodeId: o.result?.backendNodeId }, sid);
  console.log(`owner of ${c.frame.url}: backend ${o.result?.backendNodeId} quads ${JSON.stringify(q.result?.quads)}`); }
// Same-process child frame: does the top session see its button by backend id?
const doc = await call('DOM.getDocument', { depth: -1, pierce: true }, sid);
const all = []; const walkd = (n, f) => { if (n.localName === 'button') all.push([n.backendNodeId, f]); (n.children || []).forEach((c) => walkd(c, f)); if (n.contentDocument) walkd(n.contentDocument, n.contentDocument.documentURL); };
walkd(doc.result.root, 'top'); console.log('buttons from top pierce:', JSON.stringify(all));
for (const [b] of all) { const q = await call('DOM.getContentQuads', { backendNodeId: b }, sid); console.log('  top-session quads', b, JSON.stringify(q.result?.quads ?? q.error)); }
const ev0 = events.length;
await call('Runtime.evaluate', { expression: "document.getElementById('swap').click()" }, sid);
await sleep(1500);
console.log('after swap:', events.slice(ev0).filter((m) => m.method.startsWith('Target.') || m.method === 'Page.frameAttached' || m.method === 'Page.frameDetached' || m.method === 'Page.frameNavigated').map((m) => `${m.method} ${m.params.targetInfo?.url ?? m.params.frame?.url ?? m.params.frameId ?? ''} ${m.params.reason ?? ''} sid=${(m.sessionId||'').slice(0,6)}`).join('\n  '));
walk((await call('Page.getFrameTree', {}, sid)).result.frameTree);
chrome.kill();

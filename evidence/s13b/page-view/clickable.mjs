// node clickable.mjs: which elements without a role respond to a click, as told by
// Chrome's `isClickable`, by the pointer cursor, and by both. Talks to Chrome directly.
// T… responds to input, F… does not. Chose the rule in src/browser/page.rs (`roleless`).
import { spawn } from "node:child_process";
import { existsSync, mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";

const PAGE = `<!doctype html><title>Click</title><style>.p{cursor:pointer}</style>
<div id=T01-attribute onclick=1>onclick attribute</div><div id=T02-listener>listener, no pointer</div>
<div id=T03-listener+pointer class=p>listener and pointer</div><div id=F04-pointer-only class=p>pointer, nothing listens</div>
<ul id=deleg-ptr><li id=T05-served-by-list-pointer class=p>a</li><li class=p>b</li></ul>
<ul id=deleg-plain><li id=T06-served-by-list-plain>a</li><li>b</li></ul>
<div id=T07-card class=p><h3 id=F07-card-title>Card title</h3><a href=#x>Inner link</a></div>
<section id=F08-analytics><p>Section with an analytics listener</p></section>
<label id=T10-label-of-hidden-box><input type=checkbox hidden id=x10> Styled hidden checkbox</label>
<div id=T11-mousedown>mousedown only</div><div id=T12-pointerdown>pointerdown only</div><div id=T13-tabindex tabindex=0>tabindex with keydown</div>
<div id=T15-contenteditable contenteditable>editable</div><button><span id=F16-inside-button>inside button</span></button>
<span id=T17-icon class=p><svg width=10 height=10><rect width=10 height=10 /></svg></span>
<table><tr id=T18-row><td>row cell</td><td>two</td></tr></table>
<div id=F19-dialog-wrapper><div>stops clicks from leaving</div></div><div id=T20-double-click>dblclick only</div><div id=F21-hover>mouseover only</div>
<script>const on=(i,e,f=()=>{})=>document.getElementById(i).addEventListener(e,f);
on('T02-listener','click');on('T03-listener+pointer','click');on('deleg-ptr','click');on('deleg-plain','click');on('T07-card','click');on('F08-analytics','click');on('T11-mousedown','mousedown');on('T12-pointerdown','pointerdown');on('T13-tabindex','keydown');on('T17-icon','click');on('T18-row','click');on('F19-dialog-wrapper','click',e=>e.stopPropagation());on('T20-double-click','dblclick');on('F21-hover','mouseover');</script>`;

const dir = mkdtempSync(path.join(tmpdir(), "clickable-"));
const chrome = spawn(process.env.CHROME ?? "google-chrome", ["--headless=new", "--remote-debugging-port=0", "--no-first-run", `--user-data-dir=${dir}`, "about:blank"], { stdio: "ignore" });
const portFile = path.join(dir, "DevToolsActivePort");
for (let i = 0; !existsSync(portFile) || !readFileSync(portFile, "utf8").includes("\n"); i++) { if (i > 200) throw new Error("Chrome did not start"); await new Promise((r) => setTimeout(r, 50)); }
const tab = (await (await fetch(`http://127.0.0.1:${readFileSync(portFile, "utf8").split("\n")[0]}/json`)).json()).find((t) => t.type === "page");
const ws = new WebSocket(tab.webSocketDebuggerUrl);
await new Promise((r) => (ws.onopen = r));
let id = 0;
const pending = new Map();
ws.onmessage = (m) => { const d = JSON.parse(m.data); pending.get(d.id)?.(d.result); };
const send = (method, params = {}) => new Promise((r) => { pending.set(++id, r); ws.send(JSON.stringify({ id, method, params })); });
const frame = (await send("Page.getFrameTree")).frameTree.frame.id;
await send("Page.setDocumentContent", { frameId: frame, html: PAGE });
await new Promise((r) => setTimeout(r, 300));
const snap = await send("DOMSnapshot.captureSnapshot", { computedStyles: ["cursor"] });
const str = (i) => snap.strings[i] ?? "", d = snap.documents[0];
const clickable = new Set(d.nodes.isClickable.index), pointer = new Map(d.layout.nodeIndex.map((n, j) => [n, str(d.layout.styles[j][0]) === "pointer"]));
console.log("element | isClickable | pointer begins here | either");
d.nodes.attributes.forEach((a, i) => {
  const at = a.findIndex((k, j) => j % 2 === 0 && str(k) === "id"), name = at < 0 ? "" : str(a[at + 1]);
  if (!/^[TF]\d/.test(name)) return;
  const c = clickable.has(i), p = !!pointer.get(i) && !pointer.get(d.nodes.parentIndex[i]), want = name[0] === "T";
  const say = (v) => (v === want ? (v ? "yes" : "no") : v ? "FALSE MARK" : "MISS");
  console.log([name.slice(4), say(c), say(p), say(c || p)].join(" | "));
});
ws.close(); chrome.kill(); setTimeout(() => { rmSync(dir, { recursive: true, force: true }); process.exit(); }, 500);

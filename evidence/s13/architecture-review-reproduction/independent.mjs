// A second, separately written check of the architecture review's two central
// findings. It shares no page, client or helper with the review's probes.
//
//   node independent.mjs LABEL=path/to/schlub [LABEL=path ...]      (about 10 s)
//
// One sentence is put in one kind of element at a time:
//   standing  it is there when the page opens
//   answer    it appears 150 ms after a click
// Ground truth does not come from any browser tool: the page itself posts its
// `innerText` to this script's server, before and after the click. The kinds
// `status` and `heading` are the positive controls: if they were missed too,
// the probe would be blind rather than Schlub's default view.
import http from "node:http";
import { spawn } from "node:child_process";
import { createInterface } from "node:readline";
import { writeFileSync } from "node:fs";

const KINDS = {
  paragraph: (t) => `<p>${t}</p>`,
  box: (t) => `<div><div>${t}</div></div>`,
  cell: (t) => `<table><tr><td>${t}</td></tr></table>`,
  status: (t) => `<p role="status">${t}</p>`,
  heading: (t) => `<h2>${t}</h2>`,
};
const STANDING = "Ferry 6 leaves from pier 2 today";
const ANSWER = "Seat 14C is held until noon";
// Sentences that would tell a caller the page did not answer.
const DENIALS = [/no message or visible change/i, /nothing (visibly )?changed/i, /"unchanged":true(?![^]*does not hold all)/];

const shown = new Map(); // "<label>/<kind>" -> { before, after }, posted by the page
const page = (key, kind) => `<!doctype html><title>Crossing</title><h1>Crossing</h1>${KINDS[kind](STANDING)}
<button id="b">Hold a seat</button><div id="out"></div><script>
const tell = (when) => fetch('/shown?key=${key}&when=' + when, { method: 'POST', body: document.body.innerText });
tell('before');
b.onclick = () => setTimeout(() => { out.innerHTML = ${JSON.stringify(KINDS[kind](ANSWER))}; tell('after'); }, 150);
</script>`;
const server = http.createServer((q, r) => {
  const u = new URL(q.url, "http://x");
  if (u.pathname === "/shown") {
    let body = "";
    q.on("data", (d) => (body += d)).on("end", () => {
      const key = u.searchParams.get("key");
      shown.set(key, { ...shown.get(key), [u.searchParams.get("when")]: body });
      r.end();
    });
    return;
  }
  const [, label, kind] = u.pathname.split("/");
  const known = kind in KINDS;
  r.writeHead(known ? 200 : 404, { "content-type": "text/html; charset=utf-8" });
  r.end(known ? page(`${label}/${kind}`, kind) : "");
});
await new Promise((ok) => server.listen(0, "127.0.0.1", ok));
const origin = `http://127.0.0.1:${server.address().port}`;

/** A minimal MCP client: one JSON line per message. Any failure ends the run. */
async function start(bin) {
  const child = spawn(bin, ["mcp", "--allow-origin", origin], { stdio: ["pipe", "pipe", "inherit"] });
  const waiting = new Map();
  let n = 0;
  createInterface({ input: child.stdout }).on("line", (l) => {
    const m = JSON.parse(l);
    if (waiting.has(m.id)) { waiting.get(m.id)(m); waiting.delete(m.id); }
  });
  const ask = (method, params) => new Promise((ok) => {
    waiting.set(++n, ok);
    child.stdin.write(JSON.stringify({ jsonrpc: "2.0", id: n, method, params }) + "\n");
  });
  await ask("initialize", { protocolVersion: "2025-06-18", capabilities: {}, clientInfo: { name: "probe", version: "1" } });
  child.stdin.write(JSON.stringify({ jsonrpc: "2.0", method: "notifications/initialized" }) + "\n");
  return {
    async call(name, args) {
      const m = await ask("tools/call", { name, arguments: args });
      if (!m.result) throw new Error(JSON.stringify(m.error));
      return m.result.content[0].text;
    },
    close: () => { child.stdin.end(); return new Promise((ok) => child.on("exit", ok)); },
  };
}

const rows = [];
for (const arg of process.argv.slice(2)) {
  const at = arg.indexOf("=");
  const label = arg.slice(0, at);
  const c = await start(arg.slice(at + 1));
  for (const kind of Object.keys(KINDS)) {
    const key = `${label}/${kind}`;
    await c.call("schlub_navigate", { kind: "go", url: `${origin}/${key}` });
    const read = await c.call("schlub_observe", { view: "semantic" });
    const revision = JSON.parse(read).data?.revision;
    if (!revision) throw new Error(`no first read: ${read}`);
    const click = { kind: "click", target: { role: "button", name: "Hold a seat" } };
    // `changedSince` is what Schlub offers as the general "did anything happen".
    const act = await c.call("schlub_act", { ...click, expect: { kind: "changedSince", revision }, timeoutMs: 5000 });
    const delta = await c.call("schlub_observe", { view: "delta", since: revision });
    const again = await c.call("schlub_observe", { view: "semantic" });
    const text = await c.call("schlub_observe", { view: "text" });
    const has = (reply, s) => reply.includes(s);
    const truth = shown.get(key) ?? {};
    rows.push({
      build: label, kind,
      pageShowed: { standing: !!truth.before?.includes(STANDING), answer: !!truth.after?.includes(ANSWER) },
      standing: { defaultRead: has(read, STANDING), textView: has(text, STANDING), omitted: +(read.match(/"omitted":(\d+)/)?.[1] ?? -1), truncated: read.includes('"truncated":true') },
      answer: { actReply: has(act, ANSWER), delta: has(delta, ANSWER), nextDefaultRead: has(again, ANSWER), textView: has(text, ANSWER) },
      denials: Object.entries({ act, delta }).filter(([, r]) => DENIALS.some((d) => d.test(r))).map(([k]) => k),
      replies: { act: JSON.parse(act), delta: JSON.parse(delta) },
    });
  }
  await c.close();
}
server.close();
if (process.env.OUT) writeFileSync(process.env.OUT, JSON.stringify(rows, null, 1).replaceAll(origin, "http://site") + "\n");
const y = (b) => (b ? "yes" : "no ");
console.log("build      kind       page showed | default read (omitted) text view | after click: act delta next-read text view | denies");
for (const r of rows) {
  console.log(`${r.build.padEnd(10)} ${r.kind.padEnd(10)} ${y(r.pageShowed.standing && r.pageShowed.answer).padEnd(11)} | ${y(r.standing.defaultRead).padEnd(12)} ${String(r.standing.omitted).padEnd(9)} ${y(r.standing.textView).padEnd(9)} | ${" ".repeat(12)} ${y(r.answer.actReply)} ${y(r.answer.delta).padEnd(5)} ${y(r.answer.nextDefaultRead).padEnd(9)} ${y(r.answer.textView).padEnd(9)} | ${r.denials.join(",") || "-"}`);
}

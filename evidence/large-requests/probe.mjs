// What happens to a session when the page sends a large request?
// Model-free: node probe.mjs <label>=<schlub binary> ... [--only=text:18,form:8]
// For each case a fresh session clicks "Send" and then "Count" on a local page.
// Prints the answer to the click, what the server received, whether the session
// still works, and the controller's peak memory.
import http from "node:http";
import { spawn } from "node:child_process";
import { createInterface } from "node:readline";
import { readFileSync } from "node:fs";
import { createHash } from "node:crypto";

const args = process.argv.slice(2);
const only = args.find((a) => a.startsWith("--only="))?.slice(7).split(",");
const cases = only ?? ["text:6", "text:8", "text:18", "text:60", "binary:2", "binary:3", "binary:18", "form:8", "form:18", "headers:18"];
const make = { text: "'A'.repeat(N)", binary: "new Uint8Array(N)" };

let got = [];
const page = (kind, n) => `<!doctype html><title>Send</title><form method="post" action="/x" id="f"><input type="hidden" name="t" id="t"></form>
<button id="s">Send</button><button id="c">Count</button><p role="status" id="o">-</p><p id="k">0</p><script>const N=${n};let k=0;
c.onclick=()=>{document.getElementById('k').textContent=++k};
s.onclick=()=>{${
  kind === "form" ? "t.value='A'.repeat(N);f.submit()"
  : kind === "headers" ? "fetch('/x',{method:'POST',headers:{'X-Long':'A'.repeat(N)}}).then(()=>o.textContent='Sent',()=>o.textContent='Not sent')"
  : `fetch('/x',{method:'POST',body:${make[kind]}}).then(()=>o.textContent='Sent',()=>o.textContent='Not sent')`}}</script>`;
const server = http.createServer((q, r) => {
  let n = 0; const h = createHash("sha256");
  q.on("data", (d) => { n += d.length; h.update(d); }).on("end", () => {
    if (q.url === "/x" && q.method === "POST") got.push([n, h.digest("hex")]);
    const [, kind, mb] = q.url.split("/");
    r.writeHead(200, { "content-type": "text/html" }); r.end(mb ? page(kind, Math.round(mb * 1048576)) : "ok");
  });
});
await new Promise((o) => server.listen(0, "127.0.0.1", o));
const origin = `http://127.0.0.1:${server.address().port}`;
const expected = (kind, mb) => {
  const n = Math.round(mb * 1048576);
  if (kind === "headers") return "0";
  const b = Buffer.alloc(n, kind === "binary" ? 0 : "A");
  return createHash("sha256").update(kind === "form" ? Buffer.concat([Buffer.from("t="), b]) : b).digest("hex");
};

console.log("| Build | Request | Click | ms | Arrived | Session after | Controller peak |\n| --- | --- | --- | --- | --- | --- | --- |");
for (const c of cases) {
  const [kind, mb] = c.split(":");
  for (const [label, bin] of args.filter((a) => !a.startsWith("--")).map((a) => a.split("="))) {
    got = [];
    const p = spawn(bin, ["mcp", "--allow-origin", origin], { stdio: ["pipe", "pipe", "ignore"] });
    const waiting = new Map(); let id = 0;
    createInterface({ input: p.stdout }).on("line", (l) => { const m = JSON.parse(l); waiting.get(m.id)?.(m); });
    const ask = (method, params) => new Promise((o) => { waiting.set(++id, o); p.stdin.write(JSON.stringify({ jsonrpc: "2.0", id, method, params }) + "\n"); });
    await ask("initialize", { protocolVersion: "2025-06-18", capabilities: {}, clientInfo: { name: "probe", version: "1" } });
    p.stdin.write('{"jsonrpc":"2.0","method":"notifications/initialized"}\n');
    const call = async (tool, a) => JSON.parse((await ask("tools/call", { name: tool, arguments: a })).result.content[0].text);
    const say = (a) => (a.ok ? "ok" : a.error.code);
    await call("schlub_navigate", { kind: "go", url: `${origin}/${kind}/${mb}` });
    const expect = kind === "form" ? { kind: "urlMatches", pathPrefix: "/x" }
      : { kind: "textEquals", target: { role: "status" }, text: kind === "headers" ? "Not sent" : "Sent" };
    const t0 = performance.now();
    const click = await call("schlub_act", { kind: "click", target: { role: "button", name: "Send" }, expect, timeoutMs: 6000 });
    const ms = Math.round(performance.now() - t0);
    const after = await call("schlub_navigate", { kind: "go", url: `${origin}/text/0` });
    const peak = /VmHWM:\s+(\d+)/.exec(readFileSync(`/proc/${p.pid}/status`, "utf8"))?.[1];
    const whole = got.length === 1 && got[0][1] === expected(kind, mb);
    console.log(`| ${label} | ${kind} ${mb} MB | ${say(click)}, effect ${click.effect} | ${ms} | ${got.length === 0 ? "nothing" : whole ? "whole, once" : "WRONG " + JSON.stringify(got)} | ${say(after)} | ${Math.round(peak / 1024)} MB |`);
    p.stdin.end(); await new Promise((o) => p.on("exit", o));
  }
}
server.close(); server.closeAllConnections();

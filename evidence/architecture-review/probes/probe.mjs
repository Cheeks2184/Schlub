// What does an agent know after each call? A model-free comparison.
//
//   node probe.mjs <schlub-main> <schlub-candidate-a> <chrome-devtools-mcp.js> <playwright-mcp cli.js> <agent-browser> [chrome]
//
// ("-" skips a tool.) For every page in pages.mjs and every tool it records:
//   arrive   the reply to "open this address"
//   read     the reply to the tool's own default page read
//   act      the reply to one click on a control named on the page
//   next     the read the tool itself recommends after that click, or its
//            default read when it recommends none
//   settled  the default read again 1.2 s later
// and checks which of the page's facts appear in that text, and how many bytes
// it cost. This measures what a caller is shown. It does not measure what a
// model would do with it, and it is not a benchmark score.
import { mkdtempSync, readFileSync, existsSync, writeFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { execFile } from "node:child_process";
import { PAGES, serve } from "./pages.mjs";
import { connect } from "./mcp.mjs";

const here = dirname(fileURLToPath(import.meta.url));
const [main, candidate, cdt, pw, ab, chrome = "/usr/bin/google-chrome"] = process.argv.slice(2);
const abs = (p) => (!p || p === "-" ? null : resolve(p));
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const site = await serve();
const scratch = mkdtempSync(join(tmpdir(), "schlub-probe-"));
process.chdir(scratch); // Playwright MCP writes its snapshot files to the working directory.

const schlub = (bin) => async () => {
  const c = await connect(bin, ["mcp", "--allow-origin", site.origin, "--engine", chrome]);
  const read = () => c.call("schlub_observe", { view: "semantic" });
  return {
    c, open: (url) => c.call("schlub_navigate", { kind: "go", url }), read,
    // Not defaults: the fuller reads a caller can ask for by name.
    more: { full: () => c.call("schlub_observe", { view: "semantic", interactive: false }), text: () => c.call("schlub_observe", { view: "text" }) },
    click: (name) => c.call("schlub_act", { kind: "click", target: name === "Team" ? { text: name } : { role: name.startsWith("Review") ? "link" : "button", name } }),
    // Schlub's reply may carry the read it wants made next (`check` or `next`).
    async next(reply) {
      let o; try { o = JSON.parse(reply.text); } catch { return { ...(await read()), how: "default read" }; }
      let found = null;
      const walk = (v) => { if (v && typeof v === "object") { if (!found && (v.view || v.observe) && !v.nodes) found = v.observe ?? v; Object.values(v).forEach(walk); } };
      for (const k of ["check", "next"]) { walk(o[k]); walk(o.result?.[k]); walk(o.data?.[k]); walk(o.error?.detail?.[k]); }
      if (!found) return { ...(await read()), how: "default read" };
      const { op, operation, ...args } = found;
      return { ...(await c.call("schlub_observe", args.args ?? args)), how: `recommended: ${JSON.stringify(args.args ?? args)}` };
    },
  };
};

const TOOLS = {
  "schlub-main": abs(main) && schlub(abs(main)),
  "schlub-a": abs(candidate) && schlub(abs(candidate)),
  "chrome-devtools-mcp": abs(cdt) && (async () => {
    const c = await connect("node", [abs(cdt), "--headless", "--isolated", "--executablePath", chrome, "--no-usage-statistics", "--no-performance-crux"], { CHROME_DEVTOOLS_MCP_NO_USAGE_STATISTICS: "1" });
    await c.call("list_pages");
    let last = "";
    const read = async () => { const r = await c.call("take_snapshot", { pageId: 1 }); last = r.text; return r; };
    return {
      c, open: (url) => c.call("navigate_page", { pageId: 1, url }), read,
      click: (name) => c.call("click", { pageId: 1, uid: last.split("\n").find((l) => l.includes(`"${name}"`) && !/RootWebArea|heading/.test(l))?.match(/uid=(\S+)/)?.[1] ?? "none" }),
      next: async () => ({ ...(await read()), how: "default read" }),
    };
  }),
  "playwright-mcp": abs(pw) && (async () => {
    const c = await connect("node", [abs(pw), "--headless", "--isolated", "--executable-path", chrome, "--sandbox"]);
    let last = "";
    // Actions answer with a link to a snapshot file. A caller with no file tool
    // sees only the reply, so only the reply is counted.
    const read = async () => { const r = await c.call("browser_snapshot"); last = r.text; return r; };
    return {
      c, open: (url) => c.call("browser_navigate", { url }), read,
      click: (name) => {
        // The ref is on the text's own line, or on the nearest enclosing line.
        const ls = last.split("\n"); let i = ls.findIndex((x) => new RegExp(`(: |")${name}"?( \\[|:|$)`).test(x) && !/heading/.test(x));
        const depth = (x) => x.search(/\S/); let d = i < 0 ? 0 : depth(ls[i]);
        while (i > 0 && !ls[i].includes("[ref=")) { i--; while (i > 0 && depth(ls[i]) >= d) i--; d = depth(ls[i]); }
        return c.call("browser_click", { element: name, target: ls[i]?.match(/\[ref=([^\]]+)\]/)?.[1] ?? "none" });
      },
      next: async () => ({ ...(await read()), how: "default read" }),
    };
  }),
  "agent-browser": abs(ab) && (async () => {
    const run = (...args) => new Promise((ok) => {
      const t0 = performance.now();
      execFile(abs(ab), args, { env: { ...process.env, AGENT_BROWSER_SESSION: "schlub-probe", AGENT_BROWSER_EXECUTABLE_PATH: chrome }, timeout: 40000 }, (e, so, se) => ok({ text: (so + se).trim(), isError: !!e, ms: Math.round(performance.now() - t0) }));
    });
    let last = "";
    const read = async () => { const r = await run("snapshot"); last = r.text; return r; };
    return {
      c: { tools: [], instructions: "", close: () => run("close") }, open: (url) => run("open", url), read,
      click: (name) => { const l = last.split("\n").find((x) => x.includes(name) && x.includes("ref=") && !/heading/.test(x)); return l ? run("click", `@${l.match(/ref=(\w+)/)[1]}`) : run("find", "text", name, "click"); },
      next: async () => ({ ...(await read()), how: "default read" }),
    };
  }),
};

const plain = (t) => t.replaceAll("\\\"", '"').replaceAll("\\u0026", "&");
const seen = (t, facts) => facts.filter((f) => plain(t).includes(f));
const out = { date: new Date().toISOString().slice(0, 10), rows: [], lists: {} };
const raw = [];
// Tools run side by side, each with its own browser; pages run in order within a tool.
await Promise.all(Object.entries(TOOLS).filter(([, start]) => start).map(async ([tool, start]) => {
  const t = await start();
  out.lists[tool] = { tools: t.c.tools.length, listBytes: t.c.tools.length ? Buffer.byteLength(JSON.stringify(t.c.tools)) : null, instructionBytes: Buffer.byteLength(t.c.instructions) };
  for (const [name, p] of Object.entries(PAGES)) {
    if (p.hidden) continue;
    const row = { tool, page: name, facts: p.facts.length, controls: p.controls.length };
    const note = (step, r) => { raw.push(`### ${tool} · ${name} · ${step}${r.how ? ` · ${r.how}` : ""} · ${r.isError ? "error" : "ok"}\n${r.text.replaceAll(site.origin, "http://site")}\n`); return r; };
    const rec = (step, r, facts) => { row[step] = { bytes: Buffer.byteLength(r.text), ms: r.ms, error: r.isError, seen: seen(r.text, facts).length, missing: facts.filter((f) => !seen(r.text, facts).includes(f)), ...(r.how ? { how: r.how } : {}) }; };
    rec("arrive", note("arrive", await t.open(`${site.origin}/${name}`)), p.facts);
    const r = note("read", await t.read()); rec("read", r, p.facts);
    row.read.controls = seen(r.text, p.controls).length;
    if (tool.startsWith("schlub")) { const m = r.text.match(/"omitted":(\d+)/); row.read.saysOmitted = m ? +m[1] : null; row.read.saysTruncated = /"truncated":true/.test(r.text); }
    if (p.act) {
      const a = note("act", await t.click(p.act.on)); rec("act", a, [p.act.result]);
      rec("next", note("next", await t.next(a)), [p.act.result]);
      await sleep(1200);
      rec("settled", note("settled", await t.read()), [p.act.result]);
      if (t.more) rec("settledText", note("settled text", await t.more.text()), [p.act.result]);
    }
    // Last, on the page opened again: a delta read follows the kind of read before
    // it, so a fuller read made earlier would change what `next` shows.
    if (t.more) {
      await t.open(`${site.origin}/${name}`);
      for (const [k, f] of Object.entries(t.more ?? {})) { const m = note(k, await f()); rec(k, m, p.facts); row[k].controls = seen(m.text, p.controls).length; }
    }
    out.rows.push(row);
  }
  await t.c.close();
}));
const order = Object.keys(TOOLS);
out.rows.sort((a, b) => order.indexOf(a.tool) - order.indexOf(b.tool)); // stable: keeps page order
out.lists = Object.fromEntries(order.filter((k) => out.lists[k]).map((k) => [k, out.lists[k]]));
raw.sort((a, b) => order.findIndex((k) => a.startsWith(`### ${k} ·`)) - order.findIndex((k) => b.startsWith(`### ${k} ·`)));
site.close();
process.chdir(here); rmSync(scratch, { recursive: true, force: true });
const dir = join(here, "..");
writeFileSync(join(dir, "probe-results.json"), JSON.stringify(out, null, 1) + "\n");
writeFileSync(join(dir, "probe-replies.md"), "# Raw replies\n\nEvery reply behind `probe-results.json`, with the local address replaced.\n\n````text\n" + raw.join("\n") + "````\n");
const cell = (s) => (s ? `${s.seen}` : "–");
for (const tool of Object.keys(out.lists)) {
  const rs = out.rows.filter((r) => r.tool === tool); const sum = (f) => rs.reduce((a, r) => a + (f(r) ?? 0), 0);
  console.log(`${tool}: facts ${sum((r) => r.arrive.seen)} on arrival, ${sum((r) => r.read.seen)} after read, of ${sum((r) => r.facts)}; controls ${sum((r) => r.read.controls)}/${sum((r) => r.controls)}; arrive+read ${sum((r) => r.arrive.bytes + r.read.bytes)} B; results act ${sum((r) => r.act?.seen)} next ${sum((r) => r.next?.seen)} settled ${sum((r) => r.settled?.seen)} of ${rs.filter((r) => r.act).length}`);
  if (rs[0].full) console.log(`  fuller reads: interactive:false ${sum((r) => r.full.seen)} facts ${sum((r) => r.full.bytes)} B; text ${sum((r) => r.text.seen)} facts ${sum((r) => r.text.bytes)} B; result in text view after 1.2 s ${sum((r) => r.settledText?.seen)}`);
  for (const r of rs) console.log(`  ${r.page.padEnd(13)} arrive ${r.arrive.seen}/${r.facts} ${r.arrive.bytes}B | read ${r.read.seen}/${r.facts} ${r.read.bytes}B omitted=${r.read.saysOmitted} | act ${cell(r.act)}${r.act?.error ? "!" : ""} ${r.act?.bytes ?? ""} next ${cell(r.next)} ${r.next?.bytes ?? ""} settled ${cell(r.settled)}`);
}

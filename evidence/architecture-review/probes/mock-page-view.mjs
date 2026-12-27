// A throwaway sketch of the "page" view the review proposes. NOT product code.
// It answers one question: what would a complete, plain-text page with handles
// cost on the same pages, and what would it show?
//
//   node mock-page-view.mjs <playwright-core directory> [chrome]
//
// It uses only protocol data Schlub's adapter could also read (the accessibility
// tree, and DOMSnapshot's `isClickable`), and runs no script in the page.
import { createRequire } from "node:module";
import { writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { PAGES, serve } from "./pages.mjs";
const [dir, chrome = "/usr/bin/google-chrome"] = process.argv.slice(2);
const { chromium } = createRequire(import.meta.url)(resolve(dir));

const OPERABLE = new Set(["button", "link", "textbox", "combobox", "checkbox", "radio", "switch", "tab", "menuitem", "option", "slider", "spinbutton", "searchbox", "Date", "DateTime", "InputTime"]);
const SKIP = new Set(["InlineTextBox", "LineBreak"]);
const val = (x) => x?.value ?? "";

async function trees(cdp) {
  const { frameTree } = await cdp.send("Page.getFrameTree");
  const ids = []; (function f(t) { ids.push(t.frame.id); (t.childFrames ?? []).forEach(f); })(frameTree);
  return Promise.all(ids.map((frameId) => cdp.send("Accessibility.getFullAXTree", { frameId }).then((r) => r.nodes)));
}

function render(title, url, axs, clickable) {
  let n = 0; const lines = [`${title}  ${url}`];
  for (const nodes of axs) {
    const by = new Map(nodes.map((x) => [x.nodeId, x]));
    const text = (x) => (x.role?.value === "StaticText" ? val(x.name) : (x.childIds ?? []).map((c) => by.get(c)).filter(Boolean).map(text).filter(Boolean).join(" "));
    const props = (x) => (x.properties ?? []).filter((p) => ["checked", "disabled", "expanded", "selected", "invalid", "required"].includes(p.name) && p.value.value && p.value.value !== "false").map((p) => (p.value.value === true || p.value.value === "true" ? p.name : `${p.name}=${p.value.value}`));
    const operable = (x) => OPERABLE.has(x.role?.value);
    const inner = (x) => (x.childIds ?? []).map((c) => by.get(c)).filter(Boolean).some((c) => operable(c) || clickable.has(c.backendDOMNodeId) || inner(c));
    const mark = () => `[${++n}]`;
    const walk = (x, inLabel) => {
      const role = x.role?.value; const kids = () => (x.childIds ?? []).map((c) => by.get(c)).filter(Boolean).forEach((c) => walk(c, inLabel));
      if (SKIP.has(role)) return;
      if (role === "StaticText") { const t = val(x.name).trim(); if (t && !inLabel) lines.push(t); return; }
      if (role === "LabelText") { (x.childIds ?? []).map((c) => by.get(c)).filter(Boolean).forEach((c) => walk(c, true)); return; }
      if (operable(x)) {
        const url2 = (x.properties ?? []).find((p) => p.name === "url")?.value.value;
        const u = url2 ? new URL(url2) : null;
        const opts = role === "combobox" ? nodes.filter((o) => o.role?.value === "option" && under(o, x)).map((o) => val(o.name)) : [];
        lines.push([mark(), role.toLowerCase(), `"${val(x.name)}"`, val(x.value) && `= ${val(x.value)}`, ...props(x), opts.length && `(${opts.join(" / ")})`, u && `-> ${u.pathname}${u.search}`].filter(Boolean).join(" "));
        return;
      }
      if (role === "heading") { lines.push(`${"#".repeat((x.properties ?? []).find((p) => p.name === "level")?.value.value ?? 1)} ${val(x.name)}`); return; }
      if (role === "row") { // one line per row, with the row's controls at the end
        const cells = (x.childIds ?? []).map((c) => by.get(c)).filter(Boolean);
        const btn = []; const find = (c) => { if (operable(c)) btn.push(`${mark()} ${c.role.value} "${val(c.name)}"`); else (c.childIds ?? []).map((k) => by.get(k)).filter(Boolean).forEach(find); };
        const txt = cells.map((c) => (inner(c) ? "" : text(c))).filter(Boolean); cells.forEach(find);
        lines.push([...txt, ...btn].join(" | ")); return;
      }
      if (clickable.has(x.backendDOMNodeId) && !inner(x) && text(x)) { lines.push(`${mark()} clickable "${text(x)}"`); return; }
      kids();
    };
    const under = (o, x) => { for (let p = o; p; p = by.get(p.parentId)) if (p === x) return true; return false; };
    walk(nodes[0], false);
  }
  return lines.join("\n");
}

const site = await serve();
const browser = await chromium.launch({ executablePath: chrome, headless: true, chromiumSandbox: true });
const page = await browser.newPage(); const cdp = await page.context().newCDPSession(page);
await cdp.send("Accessibility.enable");
const rows = []; const raw = [];
const view = async () => {
  const snap = await cdp.send("DOMSnapshot.captureSnapshot", { computedStyles: [] });
  const clickable = new Set(snap.documents.flatMap((d) => (d.nodes.isClickable?.index ?? []).map((i) => d.nodes.backendNodeId[i])));
  return render(await page.title(), page.url().replace(site.origin, "http://site"), await trees(cdp), clickable);
};
for (const [name, p] of Object.entries(PAGES)) {
  if (p.hidden) continue;
  await page.goto(`${site.origin}/${name}`);
  const t = await view(); raw.push(`### ${name}\n${t}\n`);
  const has = (s, l) => l.filter((f) => s.includes(f));
  const row = { page: name, facts: p.facts.length, seen: has(t, p.facts).length, missing: p.facts.filter((f) => !t.includes(f)), controls: p.controls.length, handles: p.controls.filter((c) => t.split("\n").some((l) => /\[\d+\]/.test(l) && l.includes(c))).length, bytes: Buffer.byteLength(t) };
  rows.push(row); console.log(JSON.stringify(row));
}
console.log(JSON.stringify({ seen: rows.reduce((a, r) => a + r.seen, 0), facts: rows.reduce((a, r) => a + r.facts, 0), handles: rows.reduce((a, r) => a + r.handles, 0), controls: rows.reduce((a, r) => a + r.controls, 0), bytes: rows.reduce((a, r) => a + r.bytes, 0) }));
await browser.close(); site.close();
const out = join(dirname(fileURLToPath(import.meta.url)), "..");
writeFileSync(join(out, "mock-page-view.md"), "# Sketch of the proposed page view on the probe pages\n\nOutput of `probes/mock-page-view.mjs`: a throwaway renderer, not product code.\n\n````text\n" + raw.join("\n") + "````\n");
writeFileSync(join(out, "mock-page-view.json"), JSON.stringify(rows, null, 1) + "\n");

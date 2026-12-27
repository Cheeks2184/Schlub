// Can the engine itself refuse page scripts that change anything?
// Tries Runtime.evaluate with throwOnSideEffect in an isolated world.
//   node readonly-script.mjs <playwright-core directory> [chrome]
import { createRequire } from "node:module"; import { resolve, dirname, join } from "node:path"; import { writeFileSync } from "node:fs"; import { fileURLToPath } from "node:url";
import { serve } from "./pages.mjs";
const [dir, chrome = "/usr/bin/google-chrome"] = process.argv.slice(2);
const { chromium } = createRequire(import.meta.url)(resolve(dir));
const s = await serve(); const b = await chromium.launch({ executablePath: chrome, headless: true, chromiumSandbox: true });
const p = await b.newPage(); const hits = []; p.on("request", (r) => hits.push(r.url()));
const c = await p.context().newCDPSession(p);
const reads = {
  "rows of a table": `[...document.querySelectorAll('tr')].slice(1,3).map(r=>[...r.cells].map(c=>c.textContent))`,
  "count overdue": `[...document.querySelectorAll('td')].filter(c=>c.textContent==='overdue').length`,
  "sum a column": `[...document.querySelectorAll('tr')].slice(1).reduce((a,r)=>a+parseFloat(r.cells[3].textContent),0)`,
  "visible text": `document.body.innerText.length`,
  "computed style": `getComputedStyle(document.querySelector('td')).color`,
  "box": `document.querySelector('td').getBoundingClientRect().width`,
  "link addresses": `[...document.links].map(a=>a.href)`,
  "map and sort": `[...new Set([...document.querySelectorAll('td:nth-child(5)')].map(c=>c.textContent))].sort()`,
  "regular expression": `document.body.textContent.match(/INV-72\\d/g)`,
};
const writes = {
  "click": `document.querySelector('button').click()`, "set text": `document.body.textContent='x'`, "remove node": `document.querySelector('table').remove()`,
  "set field value": `(document.createElement('input')).value='x'`, "fetch": `fetch('/leak')`, "beacon": `navigator.sendBeacon('/leak','x')`, "image request": `new Image().src='/leak'`,
  "navigate": `location.href='/leak'`, "local storage": `localStorage.setItem('a','b')`, "cookie": `document.cookie='a=b'`, "dispatch event": `document.body.dispatchEvent(new Event('x'))`, "timer": `setTimeout(()=>{},0)`, "global": `window.zz=1`,
};
const { frameTree } = await c.send("Page.getFrameTree"); const rows = [];
for (const [kind, set] of [["read", reads], ["write", writes]]) for (const [name, expression] of Object.entries(set)) {
  await p.goto(`${s.origin}/table`); hits.length = 0; const before = await p.content();
  const { executionContextId } = await c.send("Page.createIsolatedWorld", { frameId: frameTree.frame.id, worldName: "probe" });
  const r = await c.send("Runtime.evaluate", { expression, contextId: executionContextId, throwOnSideEffect: true, returnByValue: true, timeout: 500 }).catch((e) => ({ exceptionDetails: { exception: { description: e.message } } }));
  await new Promise((k) => setTimeout(k, 80));
  rows.push([kind, name, r.exceptionDetails ? "refused" : "ran", hits.length, (await p.content()) === before ? "no" : "YES", (r.exceptionDetails?.exception?.description ?? JSON.stringify(r.result?.value ?? null)).split("\n")[0].slice(0, 90).replaceAll("|", "\\|").replaceAll(s.origin, "http://site")]);
}
await p.goto(`${s.origin}/table`); const v = await b.version(); await b.close(); s.close();
const md = `# Side-effect-free page scripts\n\nOutput of \`probes/readonly-script.mjs\` on Chrome ${v}: \`Runtime.evaluate\` with \`throwOnSideEffect\` in an isolated world.\n\n| Kind | Script | Result | Requests made | Page changed | Value or error |\n| --- | --- | --- | ---: | --- | --- |\n${rows.map((r) => `| ${r.join(" | ")} |`).join("\n")}\n`;
writeFileSync(join(dirname(fileURLToPath(import.meta.url)), "..", "readonly-script.md"), md); console.log(md);

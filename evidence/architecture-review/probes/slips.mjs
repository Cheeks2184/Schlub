// Near-miss calls, constructed by the reviewer (not taken from any transcript):
// the shapes a caller used to flat browser tools might try first. Shows which
// Schlub accepts and what a refusal says.
//   node slips.mjs <schlub> [chrome]
import { serve } from "./pages.mjs"; import { connect } from "./mcp.mjs"; import { resolve, dirname, join } from "node:path"; import { writeFileSync } from "node:fs"; import { fileURLToPath } from "node:url";
const [bin, chrome = "/usr/bin/google-chrome"] = process.argv.slice(2);
const s = await serve(); const c = await connect(resolve(bin), ["mcp", "--allow-origin", s.origin, "--engine", chrome]);
const open = () => c.call("schlub_navigate", { kind: "go", url: `${s.origin}/inlineError` });
const ref = async (n) => { const r = await c.call("schlub_observe", { view: "semantic" }); return JSON.parse(r.text).data.nodes.find((x) => x.name === n)?.ref; };
const cases = [
  ["open with only a url", "schlub_navigate", () => ({ url: `${s.origin}/inlineError` })],
  ["read with no arguments", "schlub_observe", () => ({})],
  ["click, ref given flat", "schlub_act", (r) => ({ kind: "click", ref: r.save })],
  ["click, target is the ref string", "schlub_act", (r) => ({ kind: "click", target: r.save })],
  ["click, target {ref}", "schlub_act", (r) => ({ kind: "click", target: { ref: r.save } })],
  ["click, name in another case", "schlub_act", () => ({ kind: "click", target: { role: "button", name: "save supplier" } })],
  ["click, part of the name", "schlub_act", () => ({ kind: "click", target: { role: "button", name: "Save" } })],
  ["click, name without role", "schlub_act", () => ({ kind: "click", target: { name: "Save supplier" } })],
  ["fill with text", "schlub_act", (r) => ({ kind: "fill", target: { ref: r.tax }, text: "123456789" })],
  ["fill with value", "schlub_act", (r) => ({ kind: "fill", target: { ref: r.tax }, value: "123456789" })],
  ["type into a field", "schlub_act", (r) => ({ kind: "type", target: { ref: r.tax }, text: "123456789" })],
  ["expect given as a string", "schlub_act", (r) => ({ kind: "click", target: { ref: r.save }, expect: "Saved" })],
];
const rows = [];
for (const [label, tool, args] of cases) {
  await open(); const a = args({ save: await ref("Save supplier"), tax: await ref("Tax code") });
  const r = await c.call(tool, a); let j = {}; try { j = JSON.parse(r.text); } catch {}
  rows.push([label, `${tool} ${JSON.stringify(a).replaceAll(s.origin, "http://site")}`, j.ok ? "accepted" : `refused: ${j.error?.code}`, `${r.ms} ms`, (j.error?.message ?? "").replaceAll("|", "\\|").replaceAll(s.origin, "http://site")]);
}
await c.close(); s.close();
const md = `# Constructed near-miss calls\n\nOutput of \`probes/slips.mjs\`. The calls were written by the reviewer, not taken from a transcript.\n\n| Case | Call | Result | Time | Message |\n| --- | --- | --- | ---: | --- |\n${rows.map((r) => `| ${r[0]} | \`${r[1]}\` | ${r[2]} | ${r[3]} | ${r[4]} |`).join("\n")}\n`;
writeFileSync(join(dirname(fileURLToPath(import.meta.url)), "..", "near-misses.md"), md); console.log(md);

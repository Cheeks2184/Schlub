// What Candidate A says when a page answers a click in plain text and the
// caller asked for proof of change.   node silence.mjs <schlub> [chrome]
import { serve } from "./pages.mjs"; import { connect } from "./mcp.mjs"; import { resolve, dirname, join } from "node:path"; import { writeFileSync } from "node:fs"; import { fileURLToPath } from "node:url";
const [bin, chrome = "/usr/bin/google-chrome"] = process.argv.slice(2);
const s = await serve(); const c = await connect(resolve(bin), ["mcp", "--allow-origin", s.origin, "--engine", chrome]);
const out = [];
const step = async (title, tool, args) => { const r = await c.call(tool, args); out.push(`### ${title}\n> ${tool} ${JSON.stringify(args)}\n${r.text}\n`.replaceAll(s.origin, "http://site")); return JSON.parse(r.text); };
const o = await step("Open the form", "schlub_navigate", { kind: "go", url: `${s.origin}/inlineError` });
const rev = o.data.view?.revision ?? JSON.stringify(o).match(/"revision":"(r\d+)"/)?.[1] ?? "r1";
await step("Save, expecting any change", "schlub_act", { kind: "click", target: { role: "button", name: "Save supplier" }, expect: { kind: "changedSince", revision: rev } });
await step("What the page shows", "schlub_observe", { view: "text" });
await c.close(); s.close();
const md = "# An error the page shows and Candidate A denies\n\nOutput of `probes/silence.mjs`.\n\n````text\n" + out.join("\n") + "````\n";
writeFileSync(join(dirname(fileURLToPath(import.meta.url)), "..", "silence.md"), md); console.log(md);

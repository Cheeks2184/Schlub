// node eleven-pages.mjs <schlub> [-v]: what the page view shows of the architecture
// review's eleven pages, in one default read each. No model is involved.
import { PAGES, serve } from "../../architecture-review/probes/pages.mjs";
import { start } from "./mcp.mjs";

const site = await serve();
const s = await start(process.argv[2], site.origin, ["page-view"]);
const sum = { text: 0, ofText: 0, query: 0, ofQuery: 0, controls: 0, ofControls: 0 };
for (const [name, page] of Object.entries(PAGES).filter(([, p]) => !p.hidden)) {
  await s.call("navigate", { kind: "go", url: `${site.origin}/${name}` });
  const r = await s.call("observe", {});
  const text = r.data.page;
  // A fact that is a link's query is withheld by the output policy and shown as `?…`.
  const isQuery = (f) => /^\w+=/.test(f);
  const words = page.facts.filter((f) => !isQuery(f)), queries = page.facts.filter(isQuery);
  const missing = words.filter((f) => !text.includes(f));
  const queriesShown = queries.length ? (text.match(/\?…/g) ?? []).length : 0;
  const bare = page.controls.filter((c) => !text.split("\n").some((l) => /\[e\d+ /.test(l) && l.includes(c)));
  sum.text += words.length - missing.length; sum.ofText += words.length;
  sum.query += Math.min(queriesShown, queries.length); sum.ofQuery += queries.length;
  sum.controls += page.controls.length - bare.length; sum.ofControls += page.controls.length;
  console.log(JSON.stringify({ name, bytes: Buffer.byteLength(text), missing, withoutHandle: bare, truncated: r.data.truncated, note: r.data.note }));
  if (process.argv.includes("-v")) console.log(text + "\n");
}
console.log(JSON.stringify(sum));
await s.close();
site.close();

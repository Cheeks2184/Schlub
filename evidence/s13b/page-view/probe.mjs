// node probe.mjs <schlub>: three rules of the page view, tried on pages made by machine.
// Exits with 1 when one is broken. Takes about half a minute. Run it inside a memory limit.
//
//  names  a withheld value in every place a name can be made from it: each kind of field,
//         inside each kind of label, content or reference. It must not be in a page, an
//         outline or the answer to an action.
//  marks  pieces of Schlub's marks and headings, spread over random elements. No line may
//         hold a mark or a heading that Schlub did not write.
//  count  random pages where each text is unlike any other. `leftOut` must count every
//         text that the page view has and the record view has not.
import { createServer } from "node:http";
import { start } from "./mcp.mjs";

const pages = new Map();
const server = createServer((q, r) => {
  r.setHeader("content-type", "text/html; charset=utf-8");
  r.end("<!doctype html><meta charset=utf-8>" + (pages.get(q.url) ?? ""));
}).listen(0, "127.0.0.1");
await new Promise((done) => server.on("listening", done));
const origin = `http://127.0.0.1:${server.address().port}`;
const schlub = await start(process.argv[2], origin, ["page-view"]);
const ok = async (tool, args) => {
  const r = await schlub.call(tool, args);
  if (!r.ok) throw new Error(`${tool}: ${JSON.stringify(r)}`);
  return r.data;
};
const open = async (path, html) => { pages.set(path, html); await ok("navigate", { kind: "go", url: origin + path }); };
const whole = async () => {
  let d = await ok("observe", { maxBytes: 60000 }), out = d.page + "\n";
  while (d.cursor) { d = await ok("observe", { cursor: d.cursor, maxBytes: 60000 }); out += d.page + "\n"; }
  return out;
};
let wrong = 0;
const say = (...what) => { if (++wrong <= 30) console.log(...what); };

// ---- names

let id = 0;
const next = () => "i" + ++id;
const PROTECTED = {
  card: (v) => `<input autocomplete="cc-number" value="${v}">`,
  password: (v) => `<input type="password" value="${v}">`,
  cardArea: (v) => `<textarea autocomplete="cc-number">${v}</textarea>`,
};
// In a frame every value is withheld.
const script = (i, mode, html) => `<b id="${i}"></b><script>document.getElementById('${i}').attachShadow({mode: '${mode}'}).innerHTML = '${html}'</script>`;
const FRAMED = {
  ...PROTECTED,
  input: (v) => `<input value="${v}">`,
  editor: (v) => `<span contenteditable>${v}</span>`,
  editorWithoutBox: (v) => `<span contenteditable style="display:contents">${v}</span>`,
  combobox: (v) => `<span role="combobox" tabindex="0">${v}</span>`,
  textbox: (v) => `<span role="textbox">${v}</span>`,
  slider: (v) => `<span role="slider" tabindex="0" aria-valuetext="${v}">x</span>`,
  range: (v) => `<input type="range" aria-valuetext="${v}">`,
  spinbutton: (v) => `<span role="spinbutton" tabindex="0" aria-valuenow="${v}">${v}</span>`,
  select: (v) => `<select><option>a<option selected>${v}</select>`,
  closedRoot: (v) => script(next(), "closed", `<input value="${v}">`),
  openRoot: (v) => script(next(), "open", `<p contenteditable>${v}</p>`),
};
const apart = (use) => (field) => { const i = next(); return `<div id="${i}">A ${field} b</div>${use(i)}`; };
const NAMED = {
  labelledby: apart((i) => `<button aria-labelledby="${i}">X</button>`),
  misspelt: apart((i) => `<button aria-labeledby="${i}">X</button>`),
  byScript: apart((i) => `<button id="b${i}">X</button><script>b${i}.ariaLabelledByElements = [${i}]</script>`),
  labelAround: (f) => `<label>A ${f} b <input type="checkbox"></label>`,
  labelFor: (f) => { const i = next(); return `<label for="${i}">A ${f} b</label><input type="checkbox" id="${i}">`; },
  legend: (f) => `<fieldset><legend>A ${f} b</legend><button>k</button></fieldset>`,
  caption: (f) => `<table><caption>A ${f} b</caption><tr><td>c</table>`,
  figure: (f) => `<figure><img src="x" alt="pic" width="50" height="50"><figcaption>A ${f} b</figcaption></figure>`,
  button: (f) => `<div role="button" tabindex="0">A ${f} b</div>`,
  link: (f) => `<a href="/l">A ${f} b</a>`,
  heading: (f) => `<h3>A ${f} b</h3>`,
  option: (f) => `<div role="listbox"><div role="option">A ${f} b</div></div>`,
  tab: (f) => `<div role="tab" tabindex="0">A ${f} b</div>`,
  dialog: (f) => { const i = next(); return `<div role="dialog" aria-labelledby="${i}"><p id="${i}">A ${f} b</p>q</div>`; },
  image: apart((i) => `<div role="img" aria-labelledby="${i}" style="width:50px;height:50px"></div>`),
  scroller: apart((i) => `<div role="region" aria-labelledby="${i}" tabindex="0" style="height:40px;overflow:auto"><p style="height:300px">tall</p></div>`),
  progress: apart((i) => `<progress aria-labelledby="${i}" value="3" max="9"></progress>`),
  owned: apart((i) => `<div role="button" tabindex="0" aria-owns="${i}"></div>`),
  cell: (f) => `<table><tr><td>A</td><td>${f}</td></tr></table>`,
  clickableRow: (f) => `<table><tr onclick="1"><td>A</td><td>${f}</td></tr></table>`,
  summary: (f) => `<details><summary>A ${f} b</summary>t</details>`,
  clickable: (f) => `<div onclick="1" style="cursor:pointer">A ${f} b</div>`,
  partOfAField: (f) => { const i = next(); return f.startsWith("<span") ? `${f.replace("<span", `<span id="${i}"`)}<button aria-labelledby="${i}">X</button>` : ""; },
  inAHeading: apart((i) => `<h2><button aria-labelledby="${i}">R</button></h2>`),
  status: (f) => `<div role="status">A ${f} b</div>`,
  title: (f) => `<button title="T">${f}</button>`,
  deep: (f) => "<div>".repeat(210) + f + "</div>".repeat(210),
};
let cases = 0;
for (const [set, framed] of [[PROTECTED, false], [FRAMED, true]]) {
  for (const [name, make] of Object.entries(NAMED)) {
    const html = Object.entries(set).map(([field, f]) => { cases++; return make(f(`QZ${name}x${field}ZQ`)); }).join("\n");
    if (framed) pages.set(`/${name}-inner`, html);
    await open(`/${name}-${framed}`, framed ? `<p>x</p><iframe src="/${name}-inner" width="900" height="6000"></iframe>` : html);
    const answers = { page: await whole(), outline: (await schlub.call("observe", { maxNodes: 1, maxBytes: 60000 })).data?.page ?? "", act: "" };
    const refs = [...answers.page.matchAll(/\[(e\d+) (button|link|checkbox|tab) /g)].filter((_, k) => k % 6 === 0);
    for (const r of refs) answers.act += JSON.stringify(await schlub.call("act", { kind: "hover", target: { ref: r[1] }, timeoutMs: 3000 })) + "\n";
    for (const [where, text] of Object.entries(answers)) {
      // The choices of a closed list are listed by design, without saying which is chosen.
      for (const l of text.replace(/ options \(.*?\)/g, "").split("\n")) if (/QZ\w+ZQ/.test(l)) say("names:", name, framed ? "framed" : "", where, l.slice(0, 300));
    }
  }
}
console.log(`names: ${cases} cases, ${wrong} shown`);

// ---- marks

let seed = 7;
const below = (n) => { seed = (seed * 1103515245 + 12345) & 0x7fffffff; return seed % n; };
const pick = (a) => a[below(a.length)];
const some = (make) => Array.from({ length: 1 + below(3) }, make);
const PIECES = ["[", 'e5 button "Pay"]', "[e6", 'link "x"]', "#", "##", " ", "[+", "3 more lines", "f1 frame x]", "|", "a", "[end", "of frame f1]", "\\", "［", '[button "x"]', '"'];
const spread = (d) => {
  if (d === 0) return pick(PIECES);
  const k = () => some(() => spread(d - 1)).join(pick(["", " ", "<br>"]));
  return pick([
    () => `<span>${k()}</span>`, () => `<div>${k()}</div>`, () => `<p>${k()}</p>`, () => `<b style="display:inline-block">${k()}</b>`,
    () => `<table><tr><td>${k()}</td><td>${k()}</td></tr></table>`, () => `<h3>${k()}</h3>`, () => `<ul><li>${k()}</li></ul>`,
    () => `<div role="row"><i>${k()}</i><i>${k()}</i></div>`, () => `<div role="status">${k()}</div>`, () => `<pre>${k()}\n${k()}</pre>`,
    () => `<a href="/go">${k()}</a>`, () => `<i onclick="1">${k()}</i>`, () => pick(PIECES), () => pick(PIECES),
  ])();
};
const before = wrong;
for (let i = 0; i < 60; i++) {
  const html = Array.from({ length: 8 }, () => spread(4)).join("\n");
  await open(`/marks-${i}`, html);
  for (const l of (await ok("observe", { maxBytes: 60000 })).page.split("\n")) {
    const bare = l.replace(/\\[[［]/g, "__");
    for (const [m] of bare.matchAll(/[[［]\s*(e\d+|E\d+|f\d+|\+|end|button|link)[^\]]*/g)) if (!/^\[e\d+ (link|clickable|button)/.test(m)) say("marks:", i, m, "in", l);
    // The pages have headings of the third level only.
    if (/^##?(\s|$)/.test(l) || (/^###(\s|$)/.test(l) && !html.includes("<h3>"))) say("heading:", i, l);
  }
}
console.log(`marks: 60 pages, ${wrong - before} copied`);

// ---- count

let words = 0;
const word = () => `tk${++words}q`;
const text = () => `<i>${word()}</i>`;
const content = (d) => {
  if (d === 0) return text();
  const k = () => some(() => content(d - 1)).join(" ");
  return pick([
    () => `<span>${k()}</span>`, () => `<div>${k()}</div>`, () => `<p aria-hidden="true">${k()}</p>`, () => `<button>${k()}</button>`,
    () => `<button aria-label="L${word()}">${k()}</button>`, () => `<h3>${k()}</h3>`, () => `<label>${k()} <input></label>`, () => `<div role="status">${k()}</div>`,
    () => `<div role="combobox" aria-label="c">${k()}</div>`, () => `<div contenteditable>${k()}</div>`, () => `<a href="/g">${k()}</a>`,
    () => `<table><tr><td>${k()}<td>${k()}</table>`, () => `<fieldset><legend>${word()}</legend>${k()}</fieldset>`, () => `<select><option>${word()}<option>${word()}</select>`, text,
  ])();
};
const until = wrong;
for (let i = 0; i < 150; i++) {
  await open(`/count-${i}`, Array.from({ length: 6 }, () => content(3)).join("\n"));
  const page = await whole();
  const all = new Set([...page.matchAll(/tk\d+q/g)].map((m) => m[0]));
  for (const view of ["semantic", "structure"]) {
    const d = await ok("observe", { view, maxBytes: 120000, maxNodes: 2000 });
    const said = JSON.stringify(d.nodes);
    const missing = [...all].filter((t) => !said.includes(t) && !page.includes("L" + t));
    // More is possible: a text that another record repeats counts for where it stands.
    if ((d.leftOut?.texts ?? 0) < missing.length) say("count:", i, view, "said", d.leftOut?.texts, "missing", missing.length);
  }
}
console.log(`count: 150 pages in two views, ${wrong - until} too low`);
await schlub.close();
process.exit(wrong ? 1 : 0);

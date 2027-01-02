// node probe.mjs <schlub> [seed] [names,marks,count,same,labels,parts,captions,scrolled,sides,reach]: ten rules of the page view, tried on pages made by machine.
// Exits with 1 when one is broken. Takes about a minute. Run it inside a memory limit. A debug
// build of Schlub also compares the digest of every control with its finished line.
//
//  names  a withheld value in every place a name can be made from it: each kind of field,
//         inside each kind of label, content or reference. It must not be in a page, an
//         outline or the answer to an action.
//  marks  pieces of Schlub's marks and headings, spread over random elements. No line may
//         hold a mark or a heading that Schlub did not write.
//  count  random pages where each text is unlike any other. `leftOut` must count every
//         text that the page view has and the record view has not.
//  same   controls whose content changes a little: a space, a word, a wrapper, something
//         nobody sees. A handle must live exactly as long as its line says the same. On
//         every third page the old handles are used before the page is read again: each
//         element is read by its own, which checks it as an action does.
//  labels fields with a name of their author's beside a label that is nearly that. The
//         label's words, as a paragraph with the same content shows them, must be the name
//         to the letter, or on the page. And fields that the browser names by two labels:
//         together they are the name but for spaces, or both are on the page.
//  parts  clickable cards with the labels of fields elsewhere in them. Read on its own, a card
//         has the handle and the lines that it has on the whole page.
//  captions  what a browser draws from an attribute, from what is typed or for a choice, in
//         elements with any role and a name that is nearly the same, much longer or none.
//         The page writes beside each what its own script reads as the text. That must be in
//         the line to the letter. A masked caption must not be, and a handle must live exactly
//         as long as the line of its button says the same. Behind a dialog the texts are the
//         same, and a record view counts those that it does not say.
//  scrolled  boxes that scroll, in each direction and inside one another, and lists longer than
//         their window, above and beside the edge of the document. Scrolled to the start, to
//         the end or between, the page has the same lines, with each text in them and none that
//         no scrolling leads to. In a frame it is the same also whichever choice is chosen.
//  sides  840 boxes, one for each combination of display, direction, writing mode, order,
//         wrapping and alignment, at the start or the end of their content. The page tries
//         to which sides each can be scrolled. Its line must name exactly those.
//  reach  boxes of every kind in one another: each overflow, position, direction, writing mode
//         and order, and what holds placed content. The page itself scrolls to each text in
//         many ways and asks the browser what stands at its place. The page view must have
//         exactly the texts that were found there. In every fourth page parts are turned,
//         mirrored or cut elsewhere than at their edge: there it may have more, but not less.
import { createServer } from "node:http";
import { start } from "./mcp.mjs";

const pages = new Map();
let heard;
const server = createServer((q, r) => {
  if (q.method === "POST") {
    let body = "";
    q.on("data", (d) => (body += d)).on("end", () => { heard?.(JSON.parse(body)); r.end(); });
    return;
  }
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
// With its frames, so that nothing is read too early.
const open = async (path, html) => { pages.set(path, html); await ok("navigate", { kind: "go", until: "load", url: origin + path }); };
const whole = async () => {
  let d = await ok("observe", { maxBytes: 60000 }), out = d.page + "\n";
  while (d.cursor) { d = await ok("observe", { cursor: d.cursor, maxBytes: 60000 }); out += d.page + "\n"; }
  return out;
};
const chosen = process.argv[4]?.split(",");
const on = (part) => !chosen || chosen.includes(part);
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
  closedOption: apart((i) => `<select aria-label="S"><option>k</option><option aria-labelledby="${i}">X</option></select>`),
  chosenOption: apart((i) => `<select aria-label="S"><option>k</option><option selected aria-labelledby="${i}">X</option></select>`),
  valueOfAList: apart((i) => `<div role="combobox" aria-expanded="true" aria-label="S" tabindex="0"><div role="listbox"><div role="option" aria-selected="true" aria-labelledby="${i}">X</div></div></div>`),
  closedList: (f) => `<div role="combobox" aria-expanded="false" aria-label="S" tabindex="0"><div role="option">A ${f} b</div></div>`,
  deep: (f) => "<div>".repeat(210) + f + "</div>".repeat(210),
};
let cases = 0;
for (const [set, framed] of on("names") ? [[PROTECTED, false], [FRAMED, true]] : []) {
  for (const [name, make] of Object.entries(NAMED)) {
    const html = Object.entries(set).map(([field, f]) => { cases++; return make(f(`QZ${name}x${field}ZQ`)); }).join("\n");
    if (framed) pages.set(`/${name}-inner`, html);
    await open(`/${name}-${framed}`, framed ? `<p>x</p><iframe src="/${name}-inner" width="900" height="6000"></iframe>` : html);
    const answers = { page: await whole(), outline: (await schlub.call("observe", { maxNodes: 1, maxBytes: 60000 })).data?.page ?? "", act: "" };
    const refs = [...answers.page.matchAll(/\[(e\d+) (button|link|checkbox|tab) /g)].filter((_, k) => k % 6 === 0);
    for (const r of refs) answers.act += JSON.stringify(await schlub.call("act", { kind: "hover", target: { ref: r[1] }, timeoutMs: 3000 })) + "\n";
    for (const [where, text] of Object.entries(answers)) {
      // The choices of a closed list are listed by design, without saying which is chosen.
      for (const l of text.replace(/ options \(.*?\)/g, (o) => o.replace(/QZ[A-Za-z]*xselectZQ/g, "")).split("\n")) if (/QZ\w+ZQ/.test(l)) say("names:", name, framed ? "framed" : "", where, l.slice(0, 300));
    }
  }
}
if (on("names")) console.log(`names: ${cases} cases, ${wrong} shown`);

// Lists in frames, twice: only another choice is chosen. Nothing may tell them apart.
const CHOICE = [(t) => [`>${t}`, t], (t) => [` label="${t} b">${t}`, t], (t) => [` aria-label="${t} c">${t}`, t], (t) => [` title="${t}"><b hidden>h</b>${t}`, t], (t) => [`><i aria-hidden="true">+</i> ${t}`, t]];
const LISTS = [
  (o, n) => `<select aria-label="L">${o.map((a, k) => `<option${k === n ? " selected" : ""}${a}</option>`).join("")}</select>`,
  (o, n) => `<select size="4" aria-label="L">${o.map((a, k) => `<option${k === n ? " selected" : ""}${a}</option>`).join("")}</select>`,
  ...["true", "false"].map((open) => (o, n) => `<div role="combobox" tabindex="0" aria-label="L" aria-expanded="${open}"><div role="listbox">${o.map((a, k) => `<div role="option" aria-selected="${k === n}"${a}</div>`).join("")}</div></div>`),
];
const told = wrong;
if (on("names")) {
  const all = LISTS.flatMap((list) => CHOICE.flatMap((c) => CHOICE.map((d) => [list, [c("Rome")[0], d("Oslo")[0], c("Lima")[0]]])));
  const pages2 = [];
  for (const n of [0, 1, 2]) {
    pages.set(`/lists-in-${n}`, all.map(([list, o]) => `<p>${list(o, n)}</p>`).join("\n"));
    await open(`/lists-${n}`, `<iframe src="/lists-in-${n}" width="900" height="9000"></iframe>`);
    pages2.push((await whole()).replace(/\[e\d+ /g, "[").replace(/\bf\d+\b/g, "f").split("\n"));
  }
  pages2[0].forEach((l, k) => (l === pages2[1][k] && l === pages2[2][k]) || say("names: chosen", k, pages2.map((p) => p[k])));
  console.log(`names: ${all.length} lists in frames, ${wrong - told} lines tell which choice is chosen`);
}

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
for (let i = 0; i < 60 && on("marks"); i++) {
  const html = Array.from({ length: 8 }, () => spread(4)).join("\n");
  await open(`/marks-${i}`, html);
  for (const l of (await ok("observe", { maxBytes: 60000 })).page.split("\n")) {
    const bare = l.replace(/\\[[［]/g, "__");
    for (const [m] of bare.matchAll(/[[［]\s*(e\d+|E\d+|f\d+|\+|end|button|link)[^\]]*/g)) if (!/^\[e\d+ (link|clickable|button)/.test(m)) say("marks:", i, m, "in", l);
    // The pages have headings of the third level only.
    if (/^##?(\s|$)/.test(l) || (/^###(\s|$)/.test(l) && !html.includes("<h3>"))) say("heading:", i, l);
  }
}
if (on("marks")) console.log(`marks: 60 pages, ${wrong - before} copied`);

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
for (let i = 0; i < 150 && on("count"); i++) {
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
if (on("count")) console.log(`count: 150 pages in two views, ${wrong - until} too low`);

// ---- same

// The low bits of `below` repeat after a few steps, which is too few for choices this small.
let state = Number(process.argv[3] ?? 11);
const upto = (n) => { state = (state + 0x6d2b79f5) | 0; let x = Math.imul(state ^ (state >>> 15), 1 | state); x ^= x + Math.imul(x ^ (x >>> 7), 61 | x); return ((x ^ (x >>> 14)) >>> 0) % n; };
const any = (a) => a[upto(a.length)];

const PARTS = ["1", "2", "3", "23", "12", "Order", "USD", "a", "✓", "é", "1,5", "|"];
const JOINS = [
  "", "", " ", " ", "&nbsp;", "<br>", "<wbr>", "<img hidden>", "<input hidden>", "<i style='display:none'>9</i>", "<i style='visibility:hidden'>9</i>", 
  "<i></i>", "<i> </i>", "<i style='display:inline-block'></i>", "<i style='display:inline-block;width:20px'></i>", "<svg width=9 height=9><rect width=9 height=9 /></svg>", "<img width=9 height=9>", "<!-- -->", "<div></div>",
  "<span role=status></span>", "<i role=heading aria-level=3></i>", "<img width=9 height=9 alt=12>", "<img width=1 height=1 alt=''>", "<i style='font-size:0'>&nbsp;</i>", "<canvas width=1 height=1></canvas>", "<i class='gone'></i>", "<i class='box'></i>",
];
// Nobody sees these, but the browser puts them in a name that it makes of the text, and a
// changed name ends a handle in every view. So only where the name is the author's.
const UNSEEN = ["\u200b", "<i style='opacity:0'>9</i>"];
const WRAPS = [
  (t) => t, (t) => t, (t) => `<b>${t}</b>`, (t) => `<mark>${t}</mark>`, (t) => `<b style="margin-left:12px">${t}</b>`, (t) => `<b style="padding:0 1px">${t}</b>`, (t) => `<div>${t}</div>`,
  (t) => `<b style="display:inline-block">${t}</b>`, (t) => `<b class="pre">${t}</b>`, (t) => `<b class="post">${t}</b>`, (t) => `<b class="count">${t}</b>`, (t) => `<sup>${t}</sup>`, (t) => `<b style="float:right">${t}</b>`, (t) => `<i><b>${t}</b></i>`,
  (t) => `<b class="euro">${t}</b>`, (t) => `<b class="dollar">${t}</b>`, (t) => `<b class="one">${t}</b>`,
];
const piece = (named) => [any(named ? [...JOINS, ...UNSEEN] : JOINS), any(WRAPS), any(PARTS)];
const html = (c) => c.map(([j, w, t]) => j + w(t)).join("");
const HOLDERS = [
  (w, c) => `<button aria-label="Open" class="t" style="width:${w}px">${c}</button>`, (w, c) => `<button aria-label="From 1 23 to 2 USD" class="t" style="width:${w}px">${c}</button>`, (w, c) => `<button class="t" style="width:${w}px">${c}</button>`,
  (w, c) => `<div onclick="1" class="t" style="width:${w}px">${c}</div>`, (w, c) => `<div onclick="1" style="cursor:pointer;width:${w}px" class="t">${c}<input type=checkbox></div>`, (w, c) => `<a href="/go" aria-label="Open" class="t" style="display:block;width:${w}px">${c}</a>`,
  // A row of cells, each with one of the parts.
  Object.assign((w, c) => `<table><tr onclick="1" class="t">${c}</tr></table>`, { cells: true }),
];
const filled = (hold, c) => (hold.cells ? c.map((p) => `<td>${html([p])}</td>`).join("") : html(c));
// What a tooltip may say. Only a symbol or an empty box is told by it.
const TITLES = [null, null, null, "Delete 17", "Delete 42", "Delete  17"];
const from = wrong;
let [lived, ended, renamed] = [0, 0, 0];
for (let i = 0; i < 60 && on("same"); i++) {
  const now = [], next = [], titles = [];
  for (let k = 0; k < 30; k++) {
    const hold = any(HOLDERS), named = hold(0, "").includes("aria-label");
    const c = Array.from({ length: 2 + upto(3) }, () => piece(named)), d = c.map((p) => [...p]);
    // One thing changes, or nothing but the elements are made anew.
    const [at, what] = [upto(c.length), upto(4)];
    if (what < 3) d[at][what] = piece(named)[what];
    const title = any(TITLES);
    // The tooltip of a row is its name to the browser.
    titles.push(upto(3) || hold.cells ? title : any(TITLES));
    now.push(hold(40 + 20 * upto(12), filled(hold, c)).replace('class="t"', title ? `class="t" title="${title}"` : 'class="t"'));
    next.push(filled(hold, d));
  }
  const style = `<style>.pre::before{content:"Nr. "} .post::after{content:"%"} .count{counter-increment:n} .count::before{content:"(" counter(n) ") "}
    .gone::before{content:" ";font-size:0} .box::before{content:"";display:inline-block;width:9px;height:9px} .one::before{content:"1";display:inline-block}
    .euro,.dollar{display:inline list-item;list-style-position:inside} .euro::marker{content:"€"} .dollar::marker{content:"$"}</style>`;
  const swap = `<button id="swap">Swap</button><script>swap.onclick = () => document.querySelectorAll(".t").forEach((e, k) => { const box = e.querySelector(":scope > input[type=checkbox]"); e.innerHTML = ${JSON.stringify(next)}[k]; if (box) e.append(box); const title = ${JSON.stringify(titles)}[k]; title ? (e.title = title) : e.removeAttribute("title"); });</script>`;
  await open(`/same-${i}`, style + swap + now.map((h, k) => `<h3>At ${k}</h3>${h}`).join("\n"));
  const read = async () => (await whole()).split(/^### At \d+$/m).slice(1).map((part) => {
    const at = part.match(/\[(e\d+) (button|clickable|link)/);
    // What the line says, without its number. Beside a name a mere symbol is a state, and
    // the same words may stand in the mark or after it.
    // A guess at what an unnamed box is for is not what the element says.
    const said = part.replace(/\[e\d+ /g, "").replaceAll("[image ", "").replace(/, perhaps for "[^"]*"/g, "").replace(/("[^"]*[a-zé0-9][^"]*") shows "[^"a-zé0-9]*"/gi, "$1").replace(/ shows "([^"]*)"(.*?\])/, "$2 $1")
      .replace(/["\]]/g, " ").replace(/\s+/g, " ").trim();
    return { ref: at?.[1], said };
  });
  // The browser's names, which the lines of a longer button do not show. One that changes
  // ends a handle in every view.
  const names = async (of) => {
    const d = await ok("observe", { view: "semantic", maxBytes: 120000, maxNodes: 2000 });
    const at = new Map(d.nodes.map((n) => [n.ref, n.name]));
    return of.map((x) => at.get(x.ref));
  };
  const a = await read(), before = await names(a);
  await ok("act", { kind: "click", target: { role: "button", name: "Swap" } });
  // What a line says beside its name. Nothing but symbols there is a state ("✓"), unless
  // the name is no more than that.
  const beside = (x, name) => {
    const own = (name ?? "").replace(/\s+/g, " ").trim(), rest = own ? x.said.replace(/ \/go/, "").replace(` ${own}`, "") : x.said;
    return /[a-z0-9é]/i.test(own) && !/[a-z0-9é]/i.test(rest.replace(/^\w+/, "")) ? rest.match(/^\w+/)[0] : rest;
  };
  const used = [];
  if (i % 3 === 0) for (const x of a) used.push(x.ref && (await schlub.call("observe", { scope: { ref: x.ref } })));
  const b = await read(), after = await names(b);
  if (a.length !== 30 || b.length !== 30) say("same:", i, a.length, b.length, "parts read");
  a.forEach((x, k) => {
    const use = used[k], kept = use ? use.ok : x.ref === b[k].ref;
    if (use && !use.ok && (use.error.code !== "stale_ref" || use.effect !== "none")) say("same:", i, k, JSON.stringify(use));
    // A button known by the name that the browser made of its text lives as long as that
    // name when it is used, though its line may by then say more.
    const byName = use && kept && /^<button class/.test(now[k]) && a[k].said.split(" ").every((w) => b[k].said.replaceAll(" ", "").includes(w));
    if (!x.ref || !b[k].ref) say("same:", i, k, "no handle", now[k], next[k]);
    else if (!kept && before[k] !== after[k]) renamed++;
    else if (!byName && kept !== (before[k] === after[k] && beside(x, before[k]) === beside(b[k], after[k]))) say("same:", i, k, kept ? "kept" : "ended", JSON.stringify(x.said), "->", JSON.stringify(b[k].said), "\n   ", now[k], "\n   ", next[k]);
    kept ? lived++ : ended++;
  });
}
if (on("same")) console.log(`same: ${lived} handles lived and ${ended} ended (${renamed} with the browser's name), ${wrong - from} wrongly`);

// ---- labels

const since = wrong;
let [left, both] = [0, 0];
for (let i = 0; i < 20 && on("labels"); i++) {
  const style = `<style>.pre::before{content:"Nr. "} .post::after{content:"%"} .euro{display:inline list-item;list-style-position:inside} .euro::marker{content:"€"}</style>`;
  const some = Array.from({ length: 30 }, () => Array.from({ length: 2 + upto(3) }, () => piece(true)).map(([j, w, t]) => [j.includes("input") ? "" : j, w, t]));
  // The names: the words of the label with or without its spaces, its capitals, its signs.
  const plain = (c) => c.map(([j, , t]) => (/[ ;]|br/.test(j) ? " " : "") + t).join("");
  const named = some.map((c) => any([(t) => t, (t) => t, (t) => t.replaceAll(" ", ""), (t) => t.toUpperCase(), (t) => "A " + t + " b"])(plain(c)));
  await open(`/labels-${i}`, style + some.map((c, k) => `<h3>P ${k}</h3><p>${html(c)}</p><h3>L ${k}</h3><label for="f${k}">${html(c)}</label><hr><input type="checkbox" id="f${k}" aria-label="${named[k]}">`).join("\n"));
  const parts = (await whole()).split(/^### [PL] \d+$/m).slice(1).map((t) => t.trim());
  for (let k = 0; k < 30; k++) {
    const shown = parts[2 * k].replace(/\s+/g, " "), at = parts[2 * k + 1].search(/\[e\d+ checkbox/);
    const label = parts[2 * k + 1].slice(0, at).trim().replace(/\s+/g, " "), name = parts[2 * k + 1].slice(at).match(/checkbox "(.*?)" unchecked/)?.[1] ?? "";
    const said = name === shown;
    if (label ? label !== shown || said : !said) say("labels:", i, k, JSON.stringify({ shown, label, name }), html(some[k]));
    label ? both++ : left++;
  }
}
// Two labels make one name. Both are left out if they are that name together. Spaces
// and capitals may differ in it, and nothing else.
let [within, beside2] = [0, 0];
const like = (shown) => {
  const parts = shown.trim().split(" ").map((w) => [...w].map((c) => c.replace(/[$()*+./?[\\\]^{|}]/, "\\$&")).join("\\s*").replace(/(\d)\\s\*(?=\d)/g, "$1"));
  const body = parts.reduce((a, p) => a + (/\d$/.test(a) && /^\d/.test(p) ? "\\s+" : "\\s*") + p);
  return new RegExp(`(?<!${/^\d/.test(body) ? "\\d" : "[]"})${body}(?!${/\d$/.test(body) ? "\\d" : "[]"})`, "iu");
};
for (let i = 0; i < 20 && on("labels"); i++) {
  const some = Array.from({ length: 30 }, () => {
    const c = Array.from({ length: 2 + upto(3) }, () => piece(false)).map(([j, w, t]) => [j.includes("input") ? "" : j, w, t]);
    // The second is the first with one other space, so that either may hide the other.
    const d = c.map((p) => [...p]);
    d[upto(d.length)][0] = any(["", " ", "&nbsp;", "<i style='display:inline-block;width:20px'></i>"]);
    return [html(c), html(d)];
  });
  await open(`/two-${i}`, some.map(([c, d], k) => `<h3>P ${k}</h3><p>${c}</p><h3>P ${k}</h3><p>${d}</p><h3>L ${k}</h3><label for="f${k}">${c}</label><hr><label for="f${k}">${d}</label><hr><input type="checkbox" id="f${k}">`).join("\n"));
  const parts = (await whole()).split(/^### [PL] \d+$/m).slice(1).map((t) => t.trim().replace(/\[image "(.*?)"\]/g, "$1").replace(/\s+/g, " "));
  for (let k = 0; k < 30; k++) {
    const [one, two, all] = parts.slice(3 * k, 3 * k + 3), at = all.search(/\[e\d+ checkbox/);
    const label = all.slice(0, at), name = all.slice(at).match(/checkbox "(.*?)" unchecked/)?.[1] ?? "";
    if (label.trim() === `${one} ${two}`.trim()) beside2 += 2;
    else if (!label.trim() && like(`${one} ${two}`).exec(name)?.[0] === name) within += 2;
    else say("labels: two", i, k, JSON.stringify({ one, two, label, name }), some[k]);
  }
}
if (on("labels")) {
  console.log(`labels: ${left} left to the name of the field and ${both} shown, ${wrong - since} wrongly`);
  console.log(`        of two for one field ${within} are in its name and ${beside2} shown`);
}

// ---- parts

const earlier = wrong;
let cards = 0;
for (let i = 0; i < 20 && on("parts"); i++) {
  const card = (k) => {
    const bits = Array.from({ length: 2 + upto(4) }, (_, n) => {
      const c = html(Array.from({ length: 1 + upto(2) }, () => piece(true))).replaceAll("<input hidden>", "");
      const label = `<label for="o${i}x${k}x${n}"${upto(4) ? "" : ' style="cursor:pointer"'}>${c}${any(["", `<span style="cursor:pointer" tabindex="-1">${html([piece(true)])}</span>`, "<button>Go</button>"])}</label>`;
      return any([c, label, label, `<p>${label}</p>`, `<button aria-label="Open">${c}</button>`, `<div onclick="1" style="cursor:pointer">${label}</div>`]);
    });
    // Each label names a field that stands outside the card, by the same words or by its own.
    const fields = bits.map((_, n) => `<input type="checkbox" id="o${i}x${k}x${n}"${upto(3) ? "" : ' aria-label="Other"'}>`).join("");
    return `<h3>At ${k}</h3><div onclick="1" id="c${k}" style="cursor:pointer">${bits.join(any(["", " ", "<br>"]))}</div><h3>Fields</h3>${fields}`;
  };
  await open(`/parts-${i}`, Array.from({ length: 10 }, (_, k) => card(k)).join("\n"));
  const all = (await whole()).split(/^### At \d+$/m).slice(1).map((t) => t.split("### Fields")[0].trim());
  for (let k = 0; k < 10; k++, cards++) {
    const part = (await ok("observe", { scope: { css: `#c${k}` }, maxBytes: 60000 })).page.trim();
    if (part !== all[k]) say("parts:", i, k, JSON.stringify(all[k]), "alone", JSON.stringify(part));
  }
  // None of it is another element for having been read twice.
  const again = (await whole()).split(/^### At \d+$/m).slice(1).map((t) => t.split("### Fields")[0].trim());
  all.forEach((t, k) => t === again[k] || say("parts:", i, k, JSON.stringify(t), "later", JSON.stringify(again[k])));
}
if (on("parts")) console.log(`parts: ${cards} cards, ${wrong - earlier} differ when read alone`);

// ---- captions

const last = wrong;
let [drawn, secrets, alive, over] = [0, 0, 0, 0];
const WORDS = ["Order", "1", "23", "12", "3", "mW", "MW", "Pay", "pay", "$5", "é", "✓"];
// Of a choice only its text counts, whatever stands between the pieces.
const GAPS = ["", " ", "  "], BREAKS = [...GAPS, "<!-- -->", "<b></b>", "<b> </b>", "<wbr>"];
const caption = (gaps) => Array.from({ length: 2 + upto(3) }, (_, k) => (k ? any(gaps) : "") + any(WORDS)).join("");
const bareText = (t) => t.replace(/<!--.*?-->|<.*?>/g, "");
const NAMES = [
  () => null, (t) => t, (t) => t.toUpperCase(), (t) => t.toLowerCase(), (t) => t.replaceAll(" ", ""), (t) => t.split("").join(" "), (t) => `${t} or not`, () => "Open", (t) => `${t} `.repeat(300), () => "Terms and conditions. ".repeat(60),
];
const ROLES = [null, null, null, "button", "link", "textbox", "combobox", "switch", "none"];
const attrs = (t, roles) => {
  const [name, role] = [any(NAMES)(bareText(t)), any(roles)];
  return (name ? ` aria-label="${name}"` : "") + (role ? ` role="${role}"` : "");
};
const quotedIn = (line) => [...line.matchAll(/"((?:\\.|[^"\\])*)"/g)].map((m) => m[1].replace(/\\(.)/g, "$1"));
const oneLine = (t) => t.replace(/\s+/g, " ").trim();
for (let i = 0; i < 20 && on("captions"); i++) {
  const framed = i % 4 === 3, covered = i % 4 === 1, next = [], kinds = [];
  const list = Array.from({ length: 30 }, (_, k) => {
    const [t, u] = [caption(GAPS), caption(GAPS)];
    const kind = any(["button", "button", "secret", "field", "area", "list", "open", "hint"]);
    kinds.push(kind);
    next.push(upto(3) ? u : t);
    const type = any(["button", "submit", "reset"]);
    if (kind === "button") return `<input class="t" type="${type}" value="${t}"${attrs(t, ROLES.slice(0, 5))}>`;
    if (kind === "secret") return `<input class="t" type="${type}" value="QZ${k}x${t}ZQ"${attrs("Open", ROLES)}${any([' style="-webkit-text-security:disc"', ' autocomplete="one-time-code"'])}>`;
    if (kind === "field") return `<input class="t" value="${t}"${attrs(t, ROLES)}>`;
    if (kind === "hint") return `<input class="t" placeholder="${t}"${attrs(t, ROLES)}>`;
    if (kind === "area") return `<textarea class="t"${attrs(t, ROLES)}>${t}</textarea>`;
    const at = upto(3), choices = Array.from({ length: 3 }, () => caption(BREAKS));
    return `<select class="t"${kind === "open" ? ` size="3"${attrs("Open", [null, null, "menu", "combobox", "none"])}` : attrs("Open", [null, null, "button", "listbox", "none"])}>${choices.map((c, n) => `<option${n === at ? " selected" : ""}${attrs(c, [null])}${upto(4) ? "" : ` label="${caption(GAPS)}"`}>${c}</option>`).join("")}</select>`;
  });
  // What the page itself reads as the text of each: for a list the choices, the chosen one last.
  const truth = `<script>document.querySelectorAll(".t").forEach((e) => { const p = document.createElement("pre"); const say = (x) => x.replace(/\\s+/g, " ").trim();
    p.textContent = e.options ? [...e.options, ...(e.size > 1 ? [] : e.selectedOptions)].map((o) => say(o.label)).join("\\n") : say(e.value.startsWith("QZ") ? "" : e.value || e.placeholder); e.after(document.createElement("hr"), p); });</script>`;
  const swap = `<button id="swap">Swap</button><script>swap.onclick = () => document.querySelectorAll("input.t").forEach((e) => { if (e.type !== "text" && !e.value.startsWith("QZ")) e.value = ${JSON.stringify(next)}[e.dataset.k]; });</script>`;
  const html = list.map((h, k) => `<h3>At ${k}</h3>${h.replace('class="t"', `class="t" data-k="${k}"`)}`).join("\n");
  pages.set(`/captions-in-${i}`, html);
  await open(`/captions-${i}`, framed ? `<iframe src="/captions-in-${i}" width="900" height="9000"></iframe>` : swap + html + truth + (covered ? `<dialog id="over">Over it</dialog><script>over.showModal()</script>` : ""));
  const read = async () => (await whole()).split(/^### At \d+$/m).slice(1);
  const a = await read(), texts = [];
  if (a.length !== 30) say("captions:", i, a.length, "parts read");
  const b = framed || covered ? a : (await ok("act", { kind: "click", target: { role: "button", name: "Swap" } }), await read());
  a.forEach((part, k) => {
    if (/QZ\d+x/.test(part) || /QZ\d+x/.test(b[k])) say("captions: secret", i, k, part.slice(0, 300), list[k]);
    if (kinds[k] === "secret") secrets++;
    // Behind a dialog there are no handles, and the same texts. In a frame values are
    // withheld, and nothing beside them says what they are.
    if (framed || kinds[k] === "secret") return;
    const at = part.search(/\n(?!\[e\d+ option)/g), cut = kinds[k] === "open" ? part.lastIndexOf("]") + 1 : part.indexOf("]\n") + 1;
    const line = part.slice(0, cut || at), lines = part.slice(cut || at).split("\n").map(oneLine).filter((l) => l && !/^-+$/.test(l));
    const said = quotedIn(line);
    // Of a closed list only the chosen one is drawn.
    texts.push(...(kinds[k] === "list" ? lines.slice(-1) : lines));
    // The others are listed too where the list can be used.
    if (kinds[k] === "list" && covered) lines.splice(0, lines.length - 1);
    for (const t of lines) {
      drawn++;
      const have = said.filter((q) => q === t).length, want = lines.filter((x) => x === t).length;
      if (have < want) say("captions:", i, k, JSON.stringify(t), "is not in", line.slice(0, 600), list[k].slice(0, 300));
    }
    if (kinds[k] !== "button" || covered) return;
    const of = (x) => x.match(/\[(e\d+) /)?.[1], bare = (x) => x.slice(0, x.indexOf("]\n")).replace(/\[e\d+ /, "[").replace(/, perhaps for "[^"]*"/, "");
    const same = bare(part) === bare(b[k]), field = /^\s*\[(textbox|combobox)/.test(bare(part));
    if (!field && (of(part) === of(b[k])) !== same) say("captions: handle", i, k, bare(part).slice(0, 300), "->", bare(b[k]).slice(0, 300));
    same ? alive++ : over++;
  });
  // The same elements alone, in the record views: what they do not say, they count.
  if (framed || covered) continue;
  await open(`/captions-bare-${i}`, html);
  for (const view of ["semantic", "structure"]) {
    const d = await ok("observe", { view, maxBytes: 120000, maxNodes: 2000 });
    const said = new Set(d.nodes.flatMap((n) => [n.name, n.value, ...(n.options ?? [])]).filter(Boolean).map(oneLine));
    const missing = texts.filter((t) => !said.has(t));
    if ((d.leftOut?.texts ?? 0) < missing.length) say("captions: count", i, view, "said", d.leftOut?.texts, "missing", missing.length, JSON.stringify(missing).slice(0, 300));
  }
}
if (on("captions")) console.log(`captions: ${drawn} texts and ${secrets} secrets, ${alive} buttons stayed and ${over} changed, ${wrong - last} wrong`);

// ---- scrolled

const already = wrong;
let [boxes, texts] = [0, 0];
for (let i = 0; i < 20 && on("scrolled"); i++) {
  const framed = i % 2 === 1;
  const shown = [], lists = [];
  // Some pages begin at the right. Their window scrolls to the left, so there a text far to
  // the left can be scrolled to, and one far to the right cannot.
  const side = any(["", "", "", "html{direction:rtl}", "body{direction:rtl}"]);
  const word = () => { shown.push(`zq${i}x${shown.length}z`); return shown.at(-1); };
  const far = () => (upto(3) ? "" : `<span style="position:absolute;${any(["top:-9999px", ...(side ? ["left:9999px", "right:-9999px"] : ["left:-9999px", "right:9999px"])])}">HIDDEN</span>`);
  // A box that has room for what is in it scrolls nothing.
  const still = () => `<div style="overflow:auto;flex-shrink:0"><p>${word()}</p></div>`;
  const rows = (depth) => Array.from({ length: 4 + upto(5) }, () => (depth < 2 && !upto(6) ? box(depth + 1) : !upto(6) ? still() : `<p>${word()}${far()}</p>`)).join("");
  const KINDS = [
    (s, d) => `<div class="b" style="${s}">${rows(d)}</div>`,
    (s, d) => `<div class="b" style="${s};display:flex;flex-direction:column-reverse">${rows(d)}</div>`,
    (s, d) => `<div class="b" dir="rtl" style="${s}"><div style="width:1500px;display:flex;justify-content:space-between">${rows(d)}</div></div>`,
    (s, d) => `<div class="b" style="${s}"><div style="width:1500px;display:flex;justify-content:space-between">${rows(d)}</div></div>`,
    // The rows of a long list, each at a place of its own.
    (s) => `<div class="b" style="${s};position:relative">${[0, 1, 2].map((k) => `<p style="position:absolute;top:${k * 300}px">${word()}</p>`).join("")}</div>`,
    (s) => `<div class="b" dir="${any(["ltr", "rtl"])}" style="${s};position:relative">${[0, 1, 2].map((k) => `<p style="position:absolute;inset-inline-start:${k * 400}px">${word()}</p>`).join("")}</div>`,
    () => { lists.push(1); return `<select class="l" size="${2 + upto(2)}" style="${any(["", "overflow:hidden"])}">${Array.from({ length: 9 }, () => `<option>${word()}</option>`).join("")}</select>`; },
  ];
  // High enough for two bars, which leave no room in a lower one.
  const box = (depth) => { boxes++; return any(KINDS)(`height:${45 + upto(60)}px;width:${90 + upto(200)}px;${any(["", "border:3px solid", "padding:9px", "overflow:scroll"])}`, depth); };
  // Some pages are drawn at another size, and some scroll in their `<body>`.
  const size = any(["", "", "zoom:1.5", "zoom:.7", `transform:scale(2);transform-origin:${side ? "100%" : "0"} 0`]);
  const app = upto(3) ? "" : "html{overflow:hidden;height:100%} body{overflow:auto;height:100%;margin:0}";
  const html = `<style>.b{overflow:auto} .b,.l{flex-shrink:0} p{margin:3px} ${app} ${side}</style><div style="${size}">` + Array.from({ length: 5 }, () => box(0)).join("") + "</div>";
  texts += shown.length;
  const read = async (to) => {
    // A scroll offset counts down from zero where the content begins at the other end.
    const how = { start: "0", end: "1", between: "(r = (r * 16807) % 2147483647) / 2147483647" }[to];
    const move = `<script>let r = ${1 + upto(1e6)}; for (const b of document.querySelectorAll('.b, body')) { const s = getComputedStyle(b), f = ${how};
      b.scrollTop = (b.scrollHeight - b.clientHeight) * f * (s.flexDirection === 'column-reverse' ? -1 : 1); b.scrollLeft = (b.scrollWidth - b.clientWidth) * f * (s.direction === 'rtl' ? -1 : 1); }
      for (const l of document.querySelectorAll('.l')) { const k = { start: 0, end: 8, between: 4 }['${to}']; if (${framed}) l.selectedIndex = k; else l.scrollTop = k * 99; }</script>`;
    pages.set(`/scrolled-in-${i}-${to}`, html + move);
    await open(`/scrolled-${i}-${to}`, framed ? `<iframe src="/scrolled-in-${i}-${to}" width="700" height="700"></iframe>` : html + move);
    // Which way a box still scrolls is all that may be another.
    return (await whole()).replace(/ scrolls [a-z ,]+/g, "").replace(/\/scrolled-\S+/g, "").replace(/\[(e\d+ )?(area|listbox)\]/g, "").replace(/\bf\d+/g, "f").replace(/\[e\d+ /g, "[").split("\n").map((l) => l.trim()).filter(Boolean).join("\n");
  };
  const at = {};
  for (const to of ["start", "end", "between"]) at[to] = await read(to);
  for (const to of ["start", "end", "between"]) {
    const lost = shown.filter((w) => !at[to].includes(w));
    if (lost.length) say("scrolled:", i, to, "lost", lost.length, "of", shown.length, lost.slice(0, 5).join(" "));
    if (at[to].includes("HIDDEN")) say("scrolled:", i, to, "shows a text that is far away");
    if (at[to] !== at.start) say("scrolled:", i, to, "differs from the start", at[to].split("\n").filter((l) => !at.start.includes(l)).slice(0, 3));
  }
}
if (on("scrolled")) console.log(`scrolled: ${boxes} boxes, ${texts} texts, ${wrong - already} wrong`);
// ---- sides

const combinations = [];
for (const display of ["block", "flex", "grid"]) for (const direction of ["ltr", "rtl"])
  for (const mode of ["horizontal-tb", "vertical-rl", "vertical-lr", "sideways-rl", "sideways-lr"])
    for (const order of display === "flex" ? ["row", "row-reverse", "column", "column-reverse"] : ["row"])
      for (const wrap of display === "flex" ? ["nowrap", "wrap", "wrap-reverse"] : ["nowrap"])
        for (const place of ["normal", "end", "center"]) for (const size of [60, 300])
          combinations.push([`display:${display};direction:${direction};writing-mode:${mode};flex-flow:${order} ${wrap};justify-content:${place};align-content:${place}`, size]);
const unsided = wrong;
// A few on a page, so that a mistake is easy to find.
for (let at = 0; at < combinations.length && on("sides"); at += 16) {
  const some = combinations.slice(at, at + 16);
  const html = some.map(([style, size], k) => `<div role="region" aria-label="box ${k}" style="${style};overflow:auto;width:100px;height:100px">${`<i style="flex:none;width:${size}px;height:${size}px"></i>`.repeat(5)}</div>`).join("");
  const answer = new Promise((done) => (heard = done));
  await open(`/sides-${at}`, `<style>i{display:block} *{scrollbar-width:none}</style>${html}<script>addEventListener('load', () => {
    const all = [...document.querySelectorAll('div')].map((b, k) => {
      if (k % 2) b.scrollTo(9999, 9999);
      const [x, y] = [b.scrollLeft, b.scrollTop];
      // A step of one pixel is a matter of rounding.
      const moves = (dx, dy) => { b.scrollTo(x + dx, y + dy); const far = Math.abs(b.scrollLeft - x) + Math.abs(b.scrollTop - y) > 1; b.scrollTo(x, y); return far; };
      return [['up', 0, -999], ['down', 0, 999], ['left', -999, 0], ['right', 999, 0]].filter(([, dx, dy]) => moves(dx, dy)).map(([to]) => to).join(', ');
    });
    fetch('/told', {method: 'POST', body: JSON.stringify(all)});
  })</script>`);
  const sides = await answer, page = await whole();
  some.forEach(([style], k) => {
    const said = page.match(new RegExp(`region "box ${k}" scrolls ([a-z, ]+)`))?.[1] ?? "";
    if (said !== sides[k]) say("sides:", style, "says", said, "and scrolls", sides[k]);
  });
}
if (on("sides")) console.log(`sides: ${combinations.length} boxes, ${wrong - unsided} wrong`);

// ---- reach

// Runs in the page. It knows nothing of Schlub's rules: it scrolls and looks.
const LOOK = `(seed, tries, grid, only) => {
  const next = () => (seed = (seed * 16807) % 2147483647) / 2147483647;
  const all = [...document.querySelectorAll('div, body')], seen = {};
  const can = (e, k) => e !== document.scrollingElement && /auto|scroll/.test(getComputedStyle(e)[k]);
  // A person cannot scroll a window that hides its overflow, as a script can.
  const locked = getComputedStyle(document.documentElement).overflowY === 'hidden';
  const shut = locked || /hidden|clip/.test([document.documentElement, document.body].map((e) => getComputedStyle(e).overflowX).find((o) => o !== 'visible'));
  for (const e of document.querySelectorAll('[popover]')) e.showPopover();
  for (const t of document.querySelectorAll('b')) {
    if (only && !only.includes(t.textContent)) continue;
    let best = 0;
    for (let k = 0; k < tries; k++) {
      // First to each side and the middle, the same in all boxes, then anywhere, also
      // partly out of a box.
      const at = (n, room, own) => (k < 9 ? n / 2 * (room - own) : next() * (room + own) - own);
      // From the inside out, bring it to one side of each box, and of the window. Twice,
      // for boxes that are drawn at another size.
      // In a part that is turned or mirrored that leads away from it, so every other time
      // each box is put at an offset of its own, whichever way it counts.
      const way = (room) => (next() < .3 ? Math.round(next()) : next()) * room * (next() < .5 ? -1 : 1);
      if (k > 8 && k % 2) for (let e = t.parentElement; e; e = e.parentElement) {
        if (can(e, 'overflowX')) { const to = way(e.scrollWidth - e.clientWidth); e.scrollLeft = to; if (!e.scrollLeft) e.scrollLeft = -to; }
        if (can(e, 'overflowY')) { const to = way(e.scrollHeight - e.clientHeight); e.scrollTop = to; if (!e.scrollTop) e.scrollTop = -to; }
      } else for (const again of [0, 1]) for (let e = t.parentElement; e; e = e.parentElement) {
        const r = t.getBoundingClientRect(), b = e.getBoundingClientRect();
        if (can(e, 'overflowX')) e.scrollLeft += r.left - b.left - at(k % 3, b.width, r.width);
        if (can(e, 'overflowY')) e.scrollTop += r.top - b.top - at(k / 3 | 0, b.height, r.height);
      }
      const r = t.getBoundingClientRect();
      scrollBy(shut ? 0 : r.left - at(k % 3, innerWidth, r.width), locked ? 0 : r.top - at(k / 3 | 0, innerHeight, r.height));
      const q = t.getBoundingClientRect();
      let hit = 0;
      for (let i = 0; i < grid; i++) for (let j = 0; j < grid; j++) hit += document.elementsFromPoint(q.left + .5 + i / (grid - 1) * (q.width - 1), q.top + .5 + j / (grid - 1) * (q.height - 1)).includes(t);
      best = Math.max(best, hit / grid ** 2);
    }
    seen[t.textContent] = best;
  }
  const far = () => next() * 1800 - 900;
  for (const e of all) { if (can(e, 'overflowX')) e.scrollLeft = far(); if (can(e, 'overflowY')) e.scrollTop = far(); }
  scrollTo(shut ? 0 : far(), locked ? 0 : far());
  fetch('/told', {method: 'POST', body: JSON.stringify(seen)});
}`;
const unlooked = wrong;
let [reached, hidden, doubtful, spare] = [0, 0, 0, 0];
for (let i = 0; i < 80 && on("reach"); i++) {
  let n = 0;
  // What is turned or mirrored, or cut elsewhere than at its edge, is shown when in doubt.
  // On these pages nothing that can be seen may be missing, and the rest is counted.
  const loose = i % 4 === 2;
  // A camera does nothing to what is flat, nor does depth without one. Only the two together
  // are a turned part.
  const near = i % 8 < 4;
  const px = () => upto(900) - 350;
  const text = (style = "") => `<b style="${style}">zr${i}x${n++}z</b>`;
  const placed = () => `position:${any(["absolute", "absolute", "fixed"])};${any(["left", "right"])}:${px()}px;${any(["top", "bottom"])}:${px()}px`;
  // A clip margin stands with what it works on. On a box that scrolls it does nothing, but
  // Chrome says of a text in that margin that it can be hit, though it is not drawn.
  const box = (depth) => {
    const style = [
      `width:${60 + upto(240)}px;height:${30 + upto(140)}px`,
      `overflow:${any(["visible", "auto", "auto", "scroll", "clip", "hidden", "auto hidden", "hidden auto"])}`,
      any(["", "", "position:relative", "position:relative", placed()]),
      any(["", "", "", "transform:translateZ(0)", "transform:scale(.8)", "rotate:0deg", near || loose ? "perspective:500px" : "", near && !loose ? "" : `transform:translateZ(${loose ? 80 : 5}px)`, "translate:9px", "will-change:transform", "will-change:opacity", "contain:paint", "filter:blur(0)", "isolation:isolate", "zoom:1.3", any(["clip-path:inset(50%)", "clip-path:inset(0 100% 0 0)", loose ? "clip-path:inset(40% 0 0)" : ""])]),
      loose ? any(["", "", "scale:-1 1", "scale:1 -1", "rotate:4deg", "rotate:-90deg", "rotate:180deg", "transform:rotate(30deg)", "transform:scaleY(-1)", "transform:skewX(20deg)", "transform:perspective(500px) rotateY(30deg)", "overflow:clip;overflow-clip-margin:25px", "overflow:visible;contain:paint;overflow-clip-margin:border-box 9px"]) : "",
      any(["", "", "", "direction:rtl", "direction:ltr", "writing-mode:vertical-rl", "writing-mode:vertical-lr", "writing-mode:horizontal-tb"]),
      any(["", "", `display:flex;flex-flow:${any(["row", "row-reverse", "column", "column-reverse"])} ${any(["nowrap", "wrap", "wrap-reverse"])}`]),
      any(["", "", "border:5px solid", "padding:12px"]),
    ].join(";");
    const inside = Array.from({ length: 2 + upto(4) }, () => (depth < 3 && !upto(3) ? box(depth + 1) : text(any(["", "", `margin:${upto(300)}px`, placed()])))).join("");
    return `<div${upto(12) ? "" : " popover=manual"} style="${style}">${inside}</div>`;
  };
  const root = any(["", "", "html{direction:rtl}", "body{direction:rtl}", "body{writing-mode:vertical-rl}", "html{overflow-x:hidden}", "body{overflow-x:hidden}", "html,body{overflow-x:hidden}", "html,body{overflow:auto}", "html{overflow:auto} body{overflow:clip;height:100vh}",
    "html{transform:translateZ(0)}", "html{will-change:transform}", "html{filter:blur(0)}", "html{overflow:hidden;height:100%} body{overflow:auto;height:100%;margin:0}"]);
  const html = `<style>*{scrollbar-width:none} div{flex:none} b{display:block;flex:none;width:max-content;height:max-content;font:12px monospace;white-space:nowrap} ${root}</style>`
    + Array.from({ length: 4 }, () => box(0)).join("");
  const seed = 1 + upto(1e6);
  const look = async (...how) => {
    const answer = new Promise((done) => (heard = done));
    pages.set(`/reach-in-${i}`, html + `<script>addEventListener('load', () => (${LOOK})(${[seed, ...how].map((a) => JSON.stringify(a)).join()}))</script>`);
    await open(`/reach-${i}`, i % 4 === 3 ? `<iframe src="/reach-in-${i}" width="800" height="500"></iframe>` : pages.get(`/reach-in-${i}`));
    return answer;
  };
  // In what is turned only offsets of their own find a text, so more of those.
  const at = await look(loose ? 40 : 9, 5), page = await whole();
  const differ = (best, word) => (best > 0) !== page.includes(word) && (best > 0 || !loose);
  // Where the two disagree the text may pass a gap of a few pixels, or need another
  // offset in each box. Look closer.
  const closer = Object.keys(at).filter((w) => differ(at[w], w) && !(at[w] > 0 && at[w] < (loose ? 0.2 : 0.5)));
  if (closer.length) Object.assign(at, await look(Math.ceil(2000 / Math.max(1, closer.length / 10)), 12, closer));
  for (const [word, best] of Object.entries(at)) {
    // One of which only a little can be seen may be counted either way.
    // Two of twelve rows of points hit a strip that is little more than a pixel high.
    if (best > 0 && best < (loose ? 0.2 : 0.5)) doubtful++;
    else if (loose && !best && page.includes(word)) spare++;
    else if (differ(best, word)) say("reach:", i, word, best ? "is missing" : "is shown and cannot be seen", root);
    else if (best) reached++; else hidden++;
  }
}
if (on("reach")) console.log(`reach: ${reached} texts that can be seen, ${hidden} that cannot, ${doubtful} doubtful, ${spare} shown to be safe, ${wrong - unlooked} wrong`);

await schlub.close();
process.exit(wrong ? 1 : 0);

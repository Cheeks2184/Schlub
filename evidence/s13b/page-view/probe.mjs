// node probe.mjs <schlub> [seed]: five rules of the page view, tried on pages made by machine.
// Exits with 1 when one is broken. Takes about half a minute. Run it inside a memory limit.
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
//         label's words, as a paragraph with the same content shows them, must be in the
//         name to the letter, or on the page.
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

// ---- same

// The low bits of `below` repeat after a few steps, which is too few for choices this small.
let state = Number(process.argv[3] ?? 11);
const upto = (n) => { state = (state + 0x6d2b79f5) | 0; let x = Math.imul(state ^ (state >>> 15), 1 | state); x ^= x + Math.imul(x ^ (x >>> 7), 61 | x); return ((x ^ (x >>> 14)) >>> 0) % n; };
const any = (a) => a[upto(a.length)];

const PARTS = ["1", "2", "3", "23", "12", "Order", "USD", "a", "✓", "é", "1,5"];
const JOINS = [
  "", "", " ", " ", "&nbsp;", "<br>", "<wbr>", "<img hidden>", "<input hidden>", "<i style='display:none'>9</i>", "<i style='visibility:hidden'>9</i>", 
  "<i></i>", "<i> </i>", "<i style='display:inline-block'></i>", "<i style='display:inline-block;width:20px'></i>", "<svg width=9 height=9><rect width=9 height=9 /></svg>", "<img width=9 height=9>", "<!-- -->", "<div></div>",
  "<img width=1 height=1 alt=''>", "<i style='font-size:0'>&nbsp;</i>", "<canvas width=1 height=1></canvas>", "<i class='gone'></i>", "<i class='box'></i>",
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
  (w, c) => `<button aria-label="Open" class="t" style="width:${w}px">${c}</button>`, (w, c) => `<button class="t" style="width:${w}px">${c}</button>`,
  (w, c) => `<div onclick="1" class="t" style="width:${w}px">${c}</div>`, (w, c) => `<div onclick="1" style="cursor:pointer;width:${w}px" class="t">${c}<input type=checkbox></div>`, (w, c) => `<a href="/go" aria-label="Open" class="t" style="display:block;width:${w}px">${c}</a>`,
];
const from = wrong;
let [lived, ended, renamed] = [0, 0, 0];
for (let i = 0; i < 60; i++) {
  const now = [], next = [];
  for (let k = 0; k < 30; k++) {
    const hold = any(HOLDERS), named = hold(0, "").includes("aria-label");
    const c = Array.from({ length: 2 + upto(3) }, () => piece(named)), d = c.map((p) => [...p]);
    // One thing changes, or nothing but the elements are made anew.
    const [at, what] = [upto(c.length), upto(4)];
    if (what < 3) d[at][what] = piece(named)[what];
    now.push(hold(40 + 20 * upto(12), html(c)));
    next.push(html(d));
  }
  const style = `<style>.pre::before{content:"Nr. "} .post::after{content:"%"} .count{counter-increment:n} .count::before{content:"(" counter(n) ") "}
    .gone::before{content:" ";font-size:0} .box::before{content:"";display:inline-block;width:9px;height:9px} .one::before{content:"1";display:inline-block}
    .euro,.dollar{display:inline list-item;list-style-position:inside} .euro::marker{content:"€"} .dollar::marker{content:"$"}</style>`;
  const swap = `<button id="swap">Swap</button><script>swap.onclick = () => document.querySelectorAll(".t").forEach((e, k) => { const box = e.querySelector(":scope > input[type=checkbox]"); e.innerHTML = ${JSON.stringify(next)}[k]; if (box) e.append(box); });</script>`;
  await open(`/same-${i}`, style + swap + now.map((h, k) => `<h3>At ${k}</h3>${h}`).join("\n"));
  const read = async () => (await whole()).split(/^### At \d+$/m).slice(1).map((part) => {
    const at = part.match(/\[(e\d+) (button|clickable|link)/);
    // What the line says, without its number. Beside a name a mere symbol is a state, and
    // the same words may stand in the mark or after it.
    // A guess at what an unnamed box is for is not what the element says.
    const said = part.replace(/\[e\d+ /g, "").replace(/, perhaps for "[^"]*"/g, "").replace(/ shows "[^"a-zé0-9]*"/gi, "").replace(/ shows "([^"]*)"(.*?\])/, "$2 $1")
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
  // What a line says beside its name. Nothing but symbols there is a state ("✓").
  const beside = (x, name) => {
    const own = (name ?? "").replace(/\s+/g, " ").trim(), rest = own ? x.said.replace(/ \/go/, "").replace(` ${own}`, "") : x.said;
    return own && !/[a-z0-9é]/i.test(rest.replace(/^\w+/, "")) ? rest.match(/^\w+/)[0] : rest;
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
console.log(`same: ${lived} handles lived and ${ended} ended (${renamed} with the browser's name), ${wrong - from} wrongly`);

// ---- labels

const since = wrong;
let [left, both] = [0, 0];
for (let i = 0; i < 20; i++) {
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
    const said = ` ${name} `.includes(` ${shown} `);
    if (label ? label !== shown || said : !said) say("labels:", i, k, JSON.stringify({ shown, label, name }), html(some[k]));
    label ? both++ : left++;
  }
}
console.log(`labels: ${left} left to the name of the field and ${both} shown, ${wrong - since} wrongly`);
await schlub.close();
process.exit(wrong ? 1 : 0);

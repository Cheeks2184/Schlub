// node cost.mjs <schlub before S13b> <schlub> [pages]: time, answer bytes and Schlub's
// own memory of one read, for the semantic view of the older build (A0), the same view of
// this build with its switches off, and the page view. No model is involved.
//
// Run it inside a memory limit. The 5 MB and 50,000 node pages take the browser to 2 GB,
// and a defect in a view can take far more (README.md):
//   systemd-run --user --scope -p MemoryMax=3G -p MemorySwapMax=0 node cost.mjs ...
import { createServer } from "node:http";
import { PAGES } from "../../architecture-review/probes/pages.mjs";
import { start } from "./mcp.mjs";

const doc = (script) => `<!doctype html><title>h</title><body><h1>Top</h1><script>${script}</script><h2>Last section</h2><button>End</button>`;
const write = (each, n, around = ["", ""]) => doc(`let h='';for(let i=0;i<${n};i++)h+=\`${each}\`;document.write('${around[0]}'+h+'${around[1]}')`);
const LARGE = {
  "1,000 rows": write("<tr><td>${i}<td>Name ${i}<td><button>Edit ${i}</button>", 1000, ["<table>", "</table>"]),
  "3,000 plain rows": write("<tr><td>${i}<td>Name ${i}", 3000, ["<table>", "</table>"]),
  // At the top of the page, in a box that was scrolled to its end.
  "3,000 plain rows, scrolled": "<style>h1{display:none}</style>" + write("<tr><td>${i}<td>Name ${i}", 3000, ['<div id=b style="overflow:auto;height:300px"><table>', "</table></div>"]).replace("</script>", ";b.scrollTop=1e9</script>"),
  "50,000 nodes": write("<p>Row ${i} <button>Del ${i}</button></p>", 12500),
  "10,000 buttons in a line": write("<button>B${i}</button>", 10000, ["<div>", "</div>"]),
  "one 5 MB text": doc("document.write('<p>'+'word '.repeat(1e6)+'</p>')"),
  "nested 400 deep": doc("let e=document.body;for(let i=0;i<400;i++){const d=document.createElement('div');e.append(d);e=d;if(i%100==0)e.append('depth '+i)}e.innerHTML='<button>Deep</button> bottom'"),
  "changes without end": doc("document.write('<ul id=u></ul>');setInterval(()=>{const l=document.createElement('li');l.innerHTML='t'+performance.now()+' <button>x</button>';u.prepend(l);if(u.children.length>200)u.lastChild.remove()},0)"),
  "1,000 frames": doc("for(let i=0;i<1000;i++){const f=document.createElement('iframe');f.srcdoc='<p>frame '+i+'</p><button>F'+i+'</button>';f.height=30;document.body.append(f)}"),
};
const pages = { ...Object.fromEntries(Object.entries(PAGES).filter(([, p]) => !p.hidden).map(([k, p]) => [k, p.html])), ...LARGE };
const server = createServer((q, r) => {
  r.setHeader("content-type", "text/html; charset=utf-8");
  const at = decodeURIComponent(q.url.slice(1));
  r.end(pages[at] ?? (at === "frameInner" ? PAGES.frameInner.html : ""));
}).listen(0, "127.0.0.1");
await new Promise((done) => server.on("listening", done));
const origin = `http://127.0.0.1:${server.address().port}`;

const [, , before, now, only] = process.argv;
const arms = { A0: [before, [], { view: "semantic" }], off: [now, [], { view: "semantic" }], page: [now, ["page-view"], {}] };
const at = (sorted, q) => sorted[Math.min(sorted.length - 1, Math.floor(q * sorted.length))];
const wanted = only ? only.split(";").flatMap((o) => (o === "ordinary" ? Object.keys(PAGES).filter((k) => !PAGES[k].hidden) : [o])) : Object.keys(pages);
for (const name of wanted) {
  const row = { name };
  for (const [arm, [bin, switches, args]] of Object.entries(arms)) {
    const s = await start(bin, origin, switches);
    await s.call("navigate", { kind: "go", url: `${origin}/${encodeURIComponent(name)}`, until: "load", timeoutMs: 60000 });
    await new Promise((r) => setTimeout(r, name === "1,000 frames" ? 3000 : 200));
    const ms = [];
    let r;
    const reads = name in LARGE ? 7 : 40;
    for (let i = 0; i < reads; i++) {
      const t = performance.now();
      r = await s.call("observe", { ...args, timeoutMs: 60000 });
      ms.push(performance.now() - t);
    }
    const first = ms[0];
    ms.sort((a, b) => a - b);
    row[arm] = { median: +at(ms, 0.5).toFixed(1), p95: +at(ms, 0.95).toFixed(1), first: +first.toFixed(1), bytes: JSON.stringify(r).length, peakMB: s.peakMB(), ...(r.ok ? {} : { refused: r.error.code }) };
    await s.close();
  }
  console.log(JSON.stringify(row));
}
server.close();
process.exit();

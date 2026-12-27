// Synthetic pages for the 2026-12 architecture review. They were written for this
// review from ordinary web habits (plain paragraphs, unlabelled widgets, inline
// errors). They share nothing with the development suites (T1-T8, L1-L4) or with a
// sealed suite, whose tasks were not read. No model is involved in any probe.
//
// Each page lists `facts`: text a person reads on it that a task could turn on.
// `controls`: things a person can operate. `act`: one input, and the text that
// appears because of it.
import http from "node:http";

const shell = (title, body, script = "") =>
  `<!doctype html><html lang="en"><head><meta charset="utf-8"><title>${title}</title>
<style>body{font:15px sans-serif;max-width:900px;margin:20px}.card,.opt,.icon{cursor:pointer;padding:6px;border:1px solid #ccc;margin:4px}td,th{padding:2px 8px}.hidden{display:none}</style></head><body>${body}${script ? `<script>${script}</script>` : ""}</body></html>`;

const lorem = (i) => `Section ${i} describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.`;

export const PAGES = {
  booking: {
    kind: "context in plain paragraphs",
    html: shell("Room booking", `<h1>Book a meeting room</h1>
<p>Today is Tuesday 9 March 2027.</p>
<p>Rooms on floor 3 are closed for painting until Friday. Use floor 5 instead.</p>
<dl><dt>Hourly rate</dt><dd>18 credits</dd><dt>Longest booking</dt><dd>2 hours</dd></dl>
<form onsubmit="return false"><label>Room <select><option>3A</option><option>5C</option></select></label>
<label>Date <input type="date"></label> <span>Dates use the depot calendar, week starts Sunday.</span>
<button>Book</button></form>`),
    facts: ["9 March 2027", "closed for painting until Friday", "18 credits", "2 hours", "week starts Sunday"],
    controls: ["Room", "Date", "Book"],
  },
  dashboard: {
    kind: "figures in unlabelled boxes",
    html: shell("Depot overview", `<h1>Overview</h1><div class="grid">
<div class="box"><div>Open orders</div><div>1,284</div><div>up 4% on last week</div></div>
<div class="box"><div>Late deliveries</div><div>37</div><div>target is under 25</div></div>
<div class="box"><div>Stock value</div><div>$92,410</div><div>as of 06:00</div></div></div>
<p>Last import failed at 05:42. Figures may be a day old.</p><a href="/orders?status=late&page=2">Late orders</a>`),
    facts: ["1,284", "37", "$92,410", "Last import failed at 05:42", "status=late&page=2"],
    controls: ["Late orders"],
  },
  table: {
    kind: "24-row table with plain cells",
    html: shell("Invoices", `<h1>Invoices</h1><table><tr><th>No.</th><th>Client</th><th>Due</th><th>Amount</th><th>State</th><th></th></tr>${Array.from({ length: 24 }, (_, i) => `<tr><td>INV-${700 + i}</td><td>Client ${String.fromCharCode(65 + (i * 7) % 26)}${i}</td><td>2027-0${1 + (i % 8)}-1${i % 9}</td><td>${(i * 137 + 45) % 900}.50</td><td>${["paid", "open", "overdue"][i % 3]}</td><td><button>Remind</button></td></tr>`).join("")}</table>`),
    facts: ["INV-700", "INV-711", "INV-723", "319.50", "overdue"],
    controls: ["Remind"],
  },
  plainTable: {
    kind: "table with no controls in it",
    html: shell("Rates", `<h1>Rates</h1><table><tr><th>Zone</th><th>Price</th></tr><tr><td>Harbour</td><td>41.20</td></tr><tr><td>Airfield</td><td>67.90</td></tr></table>`),
    facts: ["Harbour", "41.20", "67.90"],
    controls: [],
  },
  article: {
    kind: "long text, fact deep in it",
    html: shell("Depot handbook", `<h1>Depot handbook</h1>${Array.from({ length: 30 }, (_, i) => `<h2>Part ${i + 1}</h2><p>${lorem(i + 1)}${i === 21 ? " The replacement badge fee is 14 credits, paid at counter 6." : ""}</p>`).join("")}<p>Questions: <a href="/contact?topic=handbook">contact the desk</a></p>`),
    facts: ["badge fee is 14 credits", "counter 6", "topic=handbook"],
    controls: ["contact the desk"],
  },
  widgets: {
    kind: "clickable boxes without roles",
    html: shell("Choose a plan", `<h1>Choose a plan</h1>
<div class="card" id="c1"><b>Basic</b><div>3 seats, 9 a month</div></div>
<div class="card" id="c2"><b>Team</b><div>12 seats, 29 a month</div></div>
<div>Region: <span class="opt" id="dd">Select region</span><div id="menu" class="hidden"><div class="opt">North</div><div class="opt">South</div></div></div>
<span class="icon" id="gear" title="Settings">&#9881;</span><p id="out"></p>`,
      `for(const c of document.querySelectorAll('.card'))c.addEventListener('click',()=>{out.textContent='Plan chosen: '+c.querySelector('b').textContent});dd.addEventListener('click',()=>menu.classList.toggle('hidden'));gear.addEventListener('click',()=>{out.textContent='Settings opened'});`),
    facts: ["12 seats, 29 a month", "Select region"],
    controls: ["Team", "Select region", "Settings"],
    act: { on: "Team", result: "Plan chosen: Team" },
  },
  inlineError: {
    kind: "form refused with a plain inline error",
    html: shell("New supplier", `<h1>New supplier</h1><form id="f"><label>Name <input id="n" value="Aldgate Paper"></label><label>Tax code <input id="t" value="77-1"></label><p id="e" style="color:#b00"></p><button>Save supplier</button></form>`,
      `f.addEventListener('submit',(ev)=>{ev.preventDefault();setTimeout(()=>{e.textContent='Tax code must have nine digits. Nothing was saved.'},250)});`),
    facts: ["Tax code"],
    controls: ["Name", "Tax code", "Save supplier"],
    act: { on: "Save supplier", result: "must have nine digits" },
  },
  inlineResult: {
    kind: "result in a plain paragraph after a delay",
    html: shell("Parcel label", `<h1>Parcel label</h1><p>Weight 2.4 kg to Leith.</p><button id="b">Create label</button><div id="r"></div>`,
      `b.addEventListener('click',()=>{r.innerHTML='<p>Working...</p>';setTimeout(()=>{r.innerHTML='<h2>Label ready</h2><p>Tracking code QX-48213. Collection after 14:00.</p>'},700)});`),
    facts: ["2.4 kg to Leith"],
    controls: ["Create label"],
    act: { on: "Create label", result: "QX-48213" },
  },
  toast: {
    kind: "short-lived message, no live region",
    html: shell("Preferences", `<h1>Preferences</h1><label><input type="checkbox" id="w"> Weekly digest</label><button id="b">Save preferences</button><div id="t"></div>`,
      `b.addEventListener('click',()=>{t.textContent='Preferences saved at 10:32';setTimeout(()=>{t.textContent=''},1500)});`),
    facts: ["Weekly digest"],
    controls: ["Weekly digest", "Save preferences"],
    act: { on: "Save preferences", result: "Preferences saved at 10:32" },
  },
  newPage: {
    kind: "click that loads another page",
    html: shell("Orders", `<h1>Orders</h1><p>3 orders wait for approval.</p><a href="/newPage2">Review order 5521</a>`),
    facts: ["3 orders wait for approval"],
    controls: ["Review order 5521"],
    act: { on: "Review order 5521", result: "Hold until the credit check clears" },
  },
  newPage2: {
    kind: "destination", hidden: true,
    html: shell("Order 5521", `<h1>Order 5521</h1><p>Hold until the credit check clears.</p><button>Approve</button>`),
    facts: [], controls: [],
  },
  frame: {
    kind: "form inside a frame, button in a shadow root",
    html: shell("Payment", `<h1>Payment</h1><iframe src="/frameInner" width="500" height="160" title="Card details"></iframe><x-pay></x-pay>`,
      `customElements.define('x-pay',class extends HTMLElement{connectedCallback(){this.attachShadow({mode:'open'}).innerHTML='<button>Pay 41.20</button><p>Charged in EUR.</p>'}})`),
    facts: ["Cards from region B are refused", "Charged in EUR"],
    controls: ["Holder", "Pay 41.20"],
  },
  frameInner: {
    kind: "frame content", hidden: true,
    html: shell("Card", `<p>Cards from region B are refused.</p><label>Holder <input></label>`), facts: [], controls: [],
  },
};

export function serve() {
  return new Promise((res) => {
    const s = http.createServer((q, r) => {
      const p = PAGES[new URL(q.url, "http://x").pathname.slice(1)];
      r.writeHead(p ? 200 : 404, { "content-type": "text/html; charset=utf-8", "cache-control": "no-store" });
      r.end(p ? p.html : "<h1>Not found</h1>");
    });
    s.listen(0, "127.0.0.1", () => res({ origin: `http://127.0.0.1:${s.address().port}`, close: () => s.close() }));
  });
}

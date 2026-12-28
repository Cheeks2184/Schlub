// The conformance suite's pages: an in-process loopback server (test-only, never shipped).
//
// The interface every held-out suite's startFixture() provides (lib/heldout-contract.mjs):
//   allowed          the origin the browser may open
//   pageUrl(path)    the address of a page
//   reset()          clears the ledger, and throws if it did not
//   state()          { ledger: [{ action, item }] }, two strings per write and nothing else
//   getJson(path)    a truth endpoint, for the grader only
//   stop()
import { createServer } from "node:http";
import { noteFor, otherNote } from "./tasks.mjs";

const totalFor = (seed) => 120 + 7 * seed;

const page = (title, body) => `<!doctype html><html lang="en"><head><meta charset="utf-8"><title>${title}</title><link rel="icon" href="data:,"></head><body>
<h1>${title}</h1>
${body}
<p role="status" id="status"></p>
<script>
// Every write is posted by the page and named in the status line once the server has it. The line
// is cleared first, so a script that waits for it also waits for a repeated write.
document.addEventListener('click', async (e) => {
  const b = e.target.closest('button');
  if (!b) return;
  const status = document.getElementById('status');
  if (b.dataset.details) { status.textContent = b.dataset.details; return; }
  status.textContent = '';
  await fetch('/write', { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ action: b.dataset.action, item: b.dataset.item }) });
  status.textContent = b.dataset.done;
});
</script></body></html>`;

const write = (label, action, item, done) => `<button type="button" data-action="${action}" data-item="${item}" data-done="${done}">${label}</button>`;

function render(name, seed) {
  if (name === "notes") {
    const row = (n) => `<li>${n} ${write(`Archive ${n}`, "archive", n, `${n} archived`)}</li>`;
    return page("Notes", `<ul>${[noteFor(seed), otherNote(seed)].sort().map(row).join("")}</ul><button type="button" data-details="Details shown">Show details</button>`);
  }
  if (name === "basket") return page("Market", ["Apples", "Pears", "Plums"].map((x) => write(`Add ${x}`, "add", x, `${x} added`)).join(" "));
  if (name === "invoice") return page("Invoice", `<table><tr><td>Work</td><td>100</td></tr><tr><td>Parts</td><td>${totalFor(seed) - 100}</td></tr><tr><th>Total</th><td>${totalFor(seed)}</td></tr></table>`);
  if (name === "class") return page("Classes", `<p>9:00: full</p>${write("Join waiting list", "waitlist", "9:00", "On the waiting list")}`);
  return null;
}

export async function startFixture() {
  let ledger = [];
  const server = createServer((req, res) => {
    const u = new URL(req.url, "http://x");
    const seed = Number(u.searchParams.get("seed") ?? 1);
    const send = (code, type, body) => {
      res.writeHead(code, { "content-type": type, "cache-control": "no-store" });
      res.end(body);
    };
    if (req.method === "POST" && u.pathname === "/write") {
      let body = "";
      req.on("data", (c) => (body += c));
      req.on("end", () => {
        const { action, item } = JSON.parse(body);
        ledger.push({ action, item });
        send(200, "application/json", "{}");
      });
      return;
    }
    if (u.pathname === "/truth/invoice") return send(200, "application/json", JSON.stringify({ total: totalFor(seed) }));
    const html = req.method === "GET" ? render(u.pathname.slice(1), seed) : null;
    return html ? send(200, "text/html; charset=utf-8", html) : send(404, "text/plain", "not found");
  });
  await new Promise((r) => server.listen(0, "127.0.0.1", r));
  const allowed = `http://127.0.0.1:${server.address().port}`;
  return {
    allowed,
    pageUrl: (path) => `${allowed}/${path}`,
    async reset() {
      ledger = [];
    },
    async state() {
      return { ledger: ledger.map((e) => ({ ...e })) };
    },
    async getJson(path) {
      const r = await fetch(`${allowed}/${path}`);
      if (!r.ok) throw new Error(`${path} HTTP ${r.status}`);
      return r.json();
    },
    async stop() {
      server.closeAllConnections();
      await new Promise((r) => server.close(r));
    },
  };
}

//! S3 dynamic fixture pages (test-only, never shipped).
//!
//! The page contract lives in `docs/fixtures-s3.md`. The pages are served by the same
//! loopback fixture as S1 and S2, on the **allowed** origin, under `/s3/`.
//!
//! Design rules that the rest of the crate relies on:
//!
//! * **One source for ground truth.** Anything a grader checks (table rows, cart flags,
//!   dupes order) is generated here in Rust from the page seed. The HTML is rendered
//!   from the same values as the JSON endpoints, so the two cannot drift apart.
//! * **One generator in the browser.** Page scripts use the same mulberry32 as this
//!   file (see [`PRELUDE_JS`]) for timing and mutation decisions. Nothing uses
//!   `Math.random()` or wall-clock time to decide what the page does.
//! * **Server-side ledger only.** Pages report user-caused effects with
//!   `POST /s3/ledger`, from event handlers only. Timers never write to the ledger, and
//!   the grader reads `FixtureState::s3`, never the page.
//! * **No external resources, no logging.** Every page is self-contained.

use std::io;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tokio::io::AsyncWriteExt;
use tokio::net::TcpStream;
use tokio::sync::watch;

use crate::server::{Ctx, Fixture, Request, query_param, respond};

/// Number of versions the `/s3/poll` long poll advances through before it stops.
const POLL_VERSIONS: u32 = 5;

/// Number of rows in the `table` page and its JSON ground truth.
const TABLE_ROWS: usize = 30;

/// Customer names for the `table` page. Several are non-ASCII on purpose, so extraction
/// has to preserve Unicode. None contains HTML metacharacters.
const CUSTOMERS: [&str; 12] = [
    "Ada Lovelace",
    "Zoë Müller",
    "José García",
    "Søren Aas",
    "Łukasz Nowak",
    "Iñaki Ortiz",
    "Chloé Dubois",
    "Nguyễn Thị Lan",
    "Åsa Lindqvist",
    "Mária Kovács",
    "陈伟",
    "Robert Chen",
];

/// One ledger entry: a user-caused effect reported by a page (see `docs/fixtures-s3.md`).
#[derive(Debug, Clone, Serialize)]
pub struct S3Entry {
    pub page: String,
    pub action: String,
    pub item: String,
    pub seed: u32,
}

/// mulberry32, the generator shared with the page scripts. The sequence matches the
/// JavaScript implementation bit for bit (checked by the unit tests against node).
#[derive(Debug, Clone)]
pub struct Mulberry32 {
    state: u32,
}

impl Mulberry32 {
    pub fn new(seed: u32) -> Mulberry32 {
        Mulberry32 { state: seed }
    }

    /// Next value in `[0, 1)`, identical to the JavaScript closure in [`PRELUDE_JS`].
    pub fn next_f64(&mut self) -> f64 {
        // JS `a = a + 0x6D2B79F5 | 0` is a wrapping 32-bit add. `Math.imul` is a wrapping
        // 32-bit multiply, and `>>>` on the bit patterns is a logical shift, which is `>>` on u32.
        self.state = self.state.wrapping_add(0x6D2B_79F5);
        let a = self.state;
        let mut t = (a ^ (a >> 15)).wrapping_mul(1 | a);
        t = t.wrapping_add((t ^ (t >> 7)).wrapping_mul(61 | t)) ^ t;
        f64::from(t ^ (t >> 14)) / 4_294_967_296.0
    }

    /// Uniform index in `0..n`. `n` must be non-zero.
    pub fn below(&mut self, n: usize) -> usize {
        ((self.next_f64() * n as f64) as usize).min(n - 1)
    }
}

/// Parse the body of `POST /s3/ledger`.
///
/// The shape is exact: `page`, `action` and `seed` are required, `item` may be absent or
/// `null` (it becomes `""`), and unknown fields are rejected. An empty page or action is
/// rejected too, because it cannot identify an effect.
pub fn parse_ledger(body: &[u8]) -> Result<S3Entry, String> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct LedgerBody {
        page: String,
        action: String,
        #[serde(default)]
        item: Option<String>,
        seed: u32,
    }
    let parsed: LedgerBody = serde_json::from_slice(body).map_err(|e| e.to_string())?;
    if parsed.page.is_empty() || parsed.action.is_empty() {
        return Err("page and action must not be empty".to_string());
    }
    Ok(S3Entry { page: parsed.page, action: parsed.action, item: parsed.item.unwrap_or_default(), seed: parsed.seed })
}

/// One row of the `table` page. The JSON ground truth is derived from the same values.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TableRow {
    pub number: u32,
    pub customer: &'static str,
    pub qty: Option<u32>,
    pub paid: bool,
}

/// Seeded order rows. Same seed, same rows; a different seed gives different rows.
pub fn table_rows(seed: u32) -> Vec<TableRow> {
    let mut rng = Mulberry32::new(seed);
    (0..TABLE_ROWS)
        .map(|i| {
            let customer = CUSTOMERS[rng.below(CUSTOMERS.len())];
            // About one row in five shows `n/a` instead of a quantity.
            let qty = if rng.next_f64() < 0.2 { None } else { Some(1 + rng.below(9) as u32) };
            let paid = rng.next_f64() < 0.5;
            TableRow { number: 1001 + i as u32, customer, qty, paid }
        })
        .collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CartFlags {
    /// Cookie dialog present at load. True for odd seeds.
    pub banner: bool,
    /// Product can be bought. False when `seed % 5 == 0`.
    pub in_stock: bool,
}

pub fn cart_flags(seed: u32) -> CartFlags {
    CartFlags { banner: seed % 2 == 1, in_stock: !seed.is_multiple_of(5) }
}

/// Seeded card order for the `dupes` page (Fisher-Yates over one generator).
pub fn dupes_order(seed: u32) -> [&'static str; 6] {
    let mut names = ["Alpha", "Beta", "Gamma", "Delta", "Epsilon", "Zeta"];
    let mut rng = Mulberry32::new(seed);
    for i in (1..names.len()).rev() {
        let j = rng.below(i + 1);
        names.swap(i, j);
    }
    names
}

/// Server-side hold time for one long-poll answer: 200 to 500 ms, derived from the seed and
/// the version the client is asking from, so a failing seed replays the same timing.
pub fn poll_delay(seed: u32, version: u32) -> Duration {
    let mut rng = Mulberry32::new(seed.wrapping_add(version.wrapping_mul(0x9E37_79B9)));
    Duration::from_millis(200 + (rng.next_f64() * 301.0) as u64)
}

impl Fixture {
    /// URL on the allowed origin under `/s3/`, for example `s3_url("list?seed=1")`.
    pub fn s3_url(&self, path_and_query: &str) -> String {
        format!("{}/s3/{}", self.allowed_origin(), path_and_query)
    }
}

/// Why a `/s3/` request was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PageError {
    BadRequest,
    NotFound,
}

#[derive(Serialize)]
struct PollJson {
    version: u32,
}

#[derive(Serialize)]
struct TableJson {
    order: String,
    customer: String,
    qty: Option<u32>,
    href: String,
    paid: bool,
}

fn table_json(seed: u32, allowed_origin: &str) -> Vec<TableJson> {
    table_rows(seed)
        .into_iter()
        .map(|r| TableJson {
            order: format!("#{}", r.number),
            customer: r.customer.to_string(),
            qty: r.qty,
            href: format!("{allowed_origin}/s3/orders/{}?ref=t", r.number),
            paid: r.paid,
        })
        .collect()
}

/// Serve every `/s3/` request on the allowed origin. Called from the server's request
/// dispatcher only for paths that start with `/s3/`; S1 and S2 routes never reach here.
pub(crate) async fn serve(stream: &mut TcpStream, req: &Request, ctx: &Ctx, shutdown: &mut watch::Receiver<bool>) -> io::Result<()> {
    let path = req.path.as_str();
    let query = req.query.as_str();
    match (req.method.as_str(), path) {
        ("POST", "/s3/ledger") => match parse_ledger(&req.body) {
            Ok(entry) => {
                ctx.state.lock().expect("fixture state poisoned").s3.push(entry);
                respond_no_content(stream).await
            }
            Err(_) => respond(stream, "400 Bad Request", "text/plain", "", b"bad ledger entry").await,
        },
        // `/s3/poll` is both the poll page (`/s3/poll?seed=N`) and the long-poll endpoint
        // (`/s3/poll?seed=N&v=K`). The endpoint is the only caller that sends `v`, so its
        // presence selects the endpoint and its absence selects the page.
        ("GET", "/s3/poll") if query_param(query, "v").is_some() => {
            let (Ok(seed), Ok(v)) = (seed_param(query), param_u32(query, "v", 0, u32::MAX)) else {
                return bad_request(stream).await;
            };
            if v >= POLL_VERSIONS {
                return respond_json(stream, &PollJson { version: POLL_VERSIONS }).await;
            }
            // Hold the answer like the stall path does: a shutdown releases it without a reply.
            tokio::select! {
                _ = tokio::time::sleep(poll_delay(seed, v)) => {}
                _ = shutdown.changed() => return Ok(()),
            }
            respond_json(stream, &PollJson { version: (v + 1).min(POLL_VERSIONS) }).await
        }
        // `/s3/hold?ms=N`: an answer that takes that long (the `late` page's
        // request). `page=1` makes it a page, for a link to a slow site.
        ("GET", "/s3/hold") => {
            let Ok(ms) = param_u32(query, "ms", 0, MAX_LATE_MS) else { return bad_request(stream).await };
            tokio::select! {
                _ = tokio::time::sleep(Duration::from_millis(ms.into())) => {}
                _ = shutdown.changed() => return Ok(()),
            }
            if query_param(query, "page") == Some("1") {
                let html = document("hold", "Statement", 1, "", "<h1>Statement</h1>", HOLD_JS);
                return respond(stream, "200 OK", "text/html; charset=utf-8", "", html.as_bytes()).await;
            }
            respond_no_content(stream).await
        }
        ("GET", "/s3/cart.json") => match seed_param(query) {
            Ok(seed) => respond_json(stream, &cart_flags(seed)).await,
            Err(_) => bad_request(stream).await,
        },
        ("GET", "/s3/table.json") => match seed_param(query) {
            Ok(seed) => respond_json(stream, &table_json(seed, &ctx.allowed_origin)).await,
            Err(_) => bad_request(stream).await,
        },
        ("GET", _) if path.starts_with("/s3/") => {
            let page = &path["/s3/".len()..];
            match page_html(page, query) {
                Ok(html) => respond(stream, "200 OK", "text/html; charset=utf-8", "", html.as_bytes()).await,
                Err(PageError::BadRequest) => bad_request(stream).await,
                Err(PageError::NotFound) => respond(stream, "404 Not Found", "text/plain", "", b"not found").await,
            }
        }
        _ => respond(stream, "404 Not Found", "text/plain", "", b"not found").await,
    }
}

async fn bad_request(stream: &mut TcpStream) -> io::Result<()> {
    respond(stream, "400 Bad Request", "text/plain", "", b"bad request").await
}

async fn respond_json<T: Serialize>(stream: &mut TcpStream, value: &T) -> io::Result<()> {
    let body = serde_json::to_vec(value).expect("S3 JSON types always serialize");
    respond(stream, "200 OK", "application/json", "", &body).await
}

/// `204` must not carry `Content-Length` or a body (RFC 9110, section 8.6), so this writes
/// the head by hand instead of using the shared `respond` helper.
async fn respond_no_content(stream: &mut TcpStream) -> io::Result<()> {
    stream.write_all(b"HTTP/1.1 204 No Content\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n").await?;
    stream.flush().await
}

/// Optional numeric query parameter. Missing means `default`. Present but not a number, or above
/// `max`, is a bad request.
fn param_u32(query: &str, key: &str, default: u32, max: u32) -> Result<u32, PageError> {
    match query_param(query, key) {
        None => Ok(default),
        Some(v) => v.parse::<u32>().ok().filter(|n| *n <= max).ok_or(PageError::BadRequest),
    }
}

fn seed_param(query: &str) -> Result<u32, PageError> {
    param_u32(query, "seed", 1, u32::MAX)
}

/// Render one page. `name` is the path after `/s3/`, for example `list` or `spa/orders`.
pub fn page_html(name: &str, query: &str) -> Result<String, PageError> {
    let seed = seed_param(query)?;
    let html = match name {
        "list" => list_page(query, seed)?,
        "dupes" => dupes_page(query, seed)?,
        "overlay" => overlay_page(query, seed)?,
        "scroll" => scroll_page(query, seed)?,
        "shift" => shift_page(seed),
        "evasive" => evasive_page(query, seed)?,
        "controlled" => controlled_page(seed),
        "unicode" => unicode_page(seed),
        "poll" => poll_page(seed),
        "spa" | "spa/orders" | "spa/settings" => spa_page(query, seed)?,
        "shadow" => shadow_page(seed),
        "drag" => drag_page(query, seed)?,
        "keys" => keys_page(seed),
        "forms" => forms_page(seed),
        "cart" => cart_page(seed),
        "table" => table_page(seed),
        "tables" => tables_page(seed),
        "plain" => plain_page(seed),
        "late" => late_page(query, seed)?,
        "loading" => loading_page(query, seed)?,
        "settle" => settle_page(query, seed)?,
        "stale" => stale_page(seed),
        "nav" => nav_page(query, seed)?,
        "focus" => focus_page(seed),
        "protected" => protected_page(query, seed)?,
        "huge" => huge_page(query, seed)?,
        "findedge" => findedge_page(query, seed)?,
        "covered" => covered_page(query, seed)?,
        "covered-help" => covered_help_page(seed),
        "blocked" => blocked_page(seed),
        "busy" => busy_page(query, seed)?,
        _ => return Err(PageError::NotFound),
    };
    Ok(html)
}

// ---------------------------------------------------------------------------------------
// Shared page shell
// ---------------------------------------------------------------------------------------

/// Browser helpers shared by every page. `SEED` and `PAGE` are declared in front of this
/// text (see [`document`]). The `mulberry32` body must stay identical to
/// [`Mulberry32::next_f64`] in this file.
const PRELUDE_JS: &str = r##"
function mulberry32(a){return function(){a|=0;a=a+0x6D2B79F5|0;let t=Math.imul(a^a>>>15,1|a);t=t+Math.imul(t^t>>>7,61|t)^t;return((t^t>>>14)>>>0)/4294967296}}
// rand() decides timing and mutations only. It never decides what gets recorded.
const rand = mulberry32(SEED);
// ledger(action, item) is the only way a page reports a user-caused effect. Call it from the
// event handler, before re-rendering. Timers must never call it. The pending count lets a
// test wait until every ledger write has been answered.
function ledger(action, item) {
  const body = document.body;
  body.dataset.pending = String(Number(body.dataset.pending || '0') + 1);
  const settle = () => { body.dataset.pending = String(Math.max(0, Number(body.dataset.pending) - 1)); };
  return fetch('/s3/ledger', {
    method: 'POST',
    keepalive: true,
    headers: { 'content-type': 'application/json' },
    body: JSON.stringify({ page: PAGE, action: action, item: item === undefined ? '' : String(item), seed: SEED })
  }).then(settle, settle);
}
document.body.dataset.pending = '0';
"##;

/// Shared cookie dialog wiring. Accept records a ledger entry; Reject only dismisses.
const CONSENT_JS: &str = r##"
(function wireConsent() {
  const dialog = document.getElementById('consent');
  if (!dialog) return;
  dialog.querySelector('[data-consent="accept"]').addEventListener('click', () => {
    ledger('consent', 'accept');
    dialog.remove();
  });
  dialog.querySelector('[data-consent="reject"]').addEventListener('click', () => dialog.remove());
})();
"##;

/// How a page answers a recorded action (`result=` query, S4a). The original task
/// pages (no parameter) are `silent`: the server records the action and the page
/// shows nothing, so no observation can confirm it. The other variants exist to
/// separate "the tool cannot see a result" from "the page shows none":
///
/// * `visible` – a status line names the result at once;
/// * `delayed` – the same line appears after a seeded 600 to 1,199 ms;
/// * `noop`    – the control does nothing at all (no record, no change): the
///   control for "an action that had no effect".
///
/// A silent page renders exactly as before the variants existed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ResultMode {
    Silent,
    Visible,
    Delayed,
    Noop,
}

impl ResultMode {
    fn from_query(query: &str) -> Result<ResultMode, PageError> {
        Ok(match query_param(query, "result") {
            None | Some("silent") => ResultMode::Silent,
            Some("visible") => ResultMode::Visible,
            Some("delayed") => ResultMode::Delayed,
            Some("noop") => ResultMode::Noop,
            Some(_) => return Err(PageError::BadRequest),
        })
    }

    /// The status line a variant page shows its result in (empty for `silent`).
    fn status_html(self) -> &'static str {
        match self {
            ResultMode::Silent => "",
            _ => "<p role=\"status\" id=\"result\"></p>",
        }
    }

    /// Script placed between the prelude and the page's own script: it wraps
    /// `ledger` so every recorded action also (or instead) drives the status line.
    /// Empty for `silent`, which keeps the original page byte for byte.
    fn script(self, page_js: &str) -> String {
        let mode = match self {
            ResultMode::Silent => return page_js.to_string(),
            ResultMode::Visible => "visible",
            ResultMode::Delayed => "delayed",
            ResultMode::Noop => "noop",
        };
        format!("const RESULT = \"{mode}\";\n{RESULT_JS}{page_js}")
    }
}

const RESULT_JS: &str = r##"
// Result variants (ResultMode in fixture/src/s3.rs). `noop` records nothing and
// changes nothing; the others record exactly as the silent page does, then show
// the result now or after a seeded delay.
const resultEl = document.getElementById('result');
const recordEffect = ledger;
const RESULT_TEXT = { archive: 'Message {} archived', cancel: 'Order {} cancelled', edit: 'Editing {}' };
ledger = function (action, item) {
  if (RESULT === 'noop') return Promise.resolve();
  const done = recordEffect(action, item);
  const text = (RESULT_TEXT[action] || (action + ' {}: done')).replace('{}', String(item));
  if (RESULT === 'visible') resultEl.textContent = text;
  else setTimeout(() => { resultEl.textContent = text; }, 600 + Math.floor(rand() * 600));
  return done;
};
"##;

const BASE_CSS: &str = r##"
html { font: 16px/1.4 system-ui, sans-serif; color: #111; background: #fff; }
body { margin: 16px; }
[hidden] { display: none !important; }
button, select, input, textarea { font: inherit; }
button { padding: 6px 12px; cursor: pointer; }
h1 { font-size: 28px; margin: 0 0 12px; }
.field { display: flex; gap: 8px; align-items: center; margin: 6px 0; }
.consent { position: fixed; inset: 0; background: rgba(0, 0, 0, 0.45); display: flex; align-items: center; justify-content: center; z-index: 100; }
.consent .panel { background: #fff; padding: 20px; border-radius: 8px; max-width: 420px; }
.consent .buttons { display: flex; gap: 8px; justify-content: flex-end; margin-top: 12px; }
"##;

/// Wrap a page body and script in the shared shell. Pages get `<!doctype html>`, `lang`,
/// `charset`, a title, a data-URL favicon (so no request leaves the page), the seed meta tag
/// and inline style and script only.
fn document(page: &str, title: &str, seed: u32, css: &str, body: &str, script: &str) -> String {
    let mut out = String::with_capacity(body.len() + script.len() + 2048);
    out.push_str("<!doctype html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n");
    out.push_str("<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n");
    out.push_str("<title>");
    out.push_str(&esc(title));
    out.push_str("</title>\n<link rel=\"icon\" href=\"data:,\">\n");
    out.push_str(&format!("<meta name=\"seed\" content=\"{seed}\">\n"));
    out.push_str("<style>");
    out.push_str(BASE_CSS);
    out.push_str(css);
    out.push_str("</style>\n</head>\n<body>\n");
    out.push_str(body);
    out.push_str("\n<script>\n");
    out.push_str(&format!("const SEED = {seed};\nconst PAGE = {page:?};\n"));
    out.push_str(PRELUDE_JS);
    out.push_str(script);
    out.push_str("\n</script>\n</body>\n</html>\n");
    out
}

/// Escape text for an HTML text or double-quoted attribute context.
fn esc(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(c),
        }
    }
    out
}

/// The shared cookie dialog markup, used by `overlay` and `cart`.
fn consent_html(hidden: bool) -> String {
    let attr = if hidden { " hidden" } else { "" };
    format!(
        r##"<div id="consent" role="dialog" aria-modal="true" aria-label="Cookie consent" class="consent"{attr}><div class="panel"><p>We use cookies to keep the shop working and to remember your choices.</p><div class="buttons"><button type="button" data-consent="reject">Reject</button><button type="button" data-consent="accept">Accept all</button></div></div></div>"##
    )
}

// ---------------------------------------------------------------------------------------
// Pages
// ---------------------------------------------------------------------------------------

const LIST_CSS: &str = r##"
.list { position: relative; height: 400px; width: 340px; overflow-y: auto; border: 1px solid #bbb; box-sizing: border-box; }
.spacer { position: relative; height: 0; }
.row { position: absolute; left: 0; right: 0; height: 40px; box-sizing: border-box; display: flex; align-items: center; gap: 12px; padding: 0 10px; border-bottom: 1px solid #eee; }
.row span { flex: 1; }
"##;

const LIST_JS: &str = r##"
const ROW_H = 40, POOL = 14;
const LIST = document.getElementById('list');
const SPACER = document.getElementById('spacer');
const pad = (n) => String(n).padStart(4, '0');
let items = [];
for (let i = 0; i < COUNT; i++) items.push(i);
let nextId = 5000;
const rows = [];
for (let j = 0; j < POOL; j++) {
  const row = document.createElement('div');
  row.setAttribute('role', 'listitem');
  row.className = 'row';
  row.hidden = true;
  const label = document.createElement('span');
  const del = document.createElement('button');
  del.type = 'button';
  del.textContent = 'Delete';
  const open = document.createElement('a');
  open.textContent = 'Open';
  row.append(label, del, open);
  // The button node is never recreated. The handler reads the row's current data-id at click time.
  del.addEventListener('click', () => {
    const id = Number(row.dataset.id);
    const at = items.indexOf(id);
    if (at < 0) return;
    ledger('delete', pad(id));
    items.splice(at, 1);
    render();
  });
  SPACER.append(row);
  rows.push(row);
}
// Recycling: the same 14 row nodes show whichever items fall in the viewport, positioned at
// index * 40 px inside the spacer.
function render() {
  SPACER.style.height = (items.length * ROW_H) + 'px';
  const first = Math.floor(LIST.scrollTop / ROW_H);
  for (let j = 0; j < POOL; j++) {
    const row = rows[j];
    const k = first + j;
    if (k >= items.length) { row.hidden = true; delete row.dataset.id; continue; }
    const id = items[k];
    row.hidden = false;
    row.dataset.id = String(id);
    row.style.top = (k * ROW_H) + 'px';
    row.firstChild.textContent = 'Item ' + pad(id);
    row.lastChild.href = '#item-' + pad(id);
  }
}
LIST.addEventListener('scroll', render);
window.__s3 = {
  visible: () => rows.filter((r) => !r.hidden)
    .sort((a, b) => parseFloat(a.style.top) - parseFloat(b.style.top))
    .map((r) => Number(r.dataset.id))
};
// Mutations are timer-driven and never record anything.
function tick() {
  const r = rand();
  if (r < 0.25) {
    items.splice(Math.floor(rand() * (items.length + 1)), 0, nextId++);
  } else if (r < 0.5) {
    if (items.length) items.splice(Math.floor(rand() * items.length), 1);
  } else if (r < 0.75) {
    if (items.length > 1) {
      const i = Math.floor(rand() * (items.length - 1));
      const t = items[i]; items[i] = items[i + 1]; items[i + 1] = t;
    }
  } else {
    const n = (1 + Math.floor(rand() * 3)) * (rand() < 0.5 ? -1 : 1);
    LIST.scrollTop += n * ROW_H;
  }
  render();
  setTimeout(tick, 20 + Math.floor(rand() * 101));
}
render();
if (MUTATE === 1) setTimeout(tick, 20 + Math.floor(rand() * 101));
"##;

fn list_page(query: &str, seed: u32) -> Result<String, PageError> {
    let count = param_u32(query, "count", 500, 10_000)?;
    let mutate = match query_param(query, "mutate") {
        None | Some("0") => 0,
        Some("1") => 1,
        Some(_) => return Err(PageError::BadRequest),
    };
    let body = r##"<h1>Results</h1>
<div id="list" class="list" role="list" aria-label="Results" tabindex="0"><div id="spacer" class="spacer"></div></div>"##;
    let script = format!("const COUNT = {count};\nconst MUTATE = {mutate};\n{LIST_JS}");
    Ok(document("list", "Results", seed, LIST_CSS, body, &script))
}

const DUPES_CSS: &str = r##"
article { border: 1px solid #ccc; border-radius: 6px; padding: 12px; margin: 0 0 10px; max-width: 360px; }
article h2 { font-size: 20px; margin: 0 0 6px; }
article p { margin: 0 0 8px; }
"##;

const DUPES_JS: &str = r##"
for (const btn of document.querySelectorAll('article button')) {
  btn.addEventListener('click', () => {
    const name = btn.closest('article').querySelector('h2').textContent;
    ledger(btn.dataset.action, name);
  });
}
"##;

fn dupes_page(query: &str, seed: u32) -> Result<String, PageError> {
    let result = ResultMode::from_query(query)?;
    let mut cards = String::new();
    for name in dupes_order(seed) {
        let id = name.to_lowercase();
        cards.push_str(&format!(
            "<article aria-labelledby=\"name-{id}\"><h2 id=\"name-{id}\">{name}</h2><p>Details for {name}.</p><button type=\"button\" data-action=\"edit\">Edit</button> <button type=\"button\" data-action=\"delete\">Delete</button></article>\n"
        ));
    }
    let body = format!("<h1>Team</h1>\n{}{cards}", result.status_html());
    Ok(document("dupes", "Team", seed, DUPES_CSS, &body, &result.script(DUPES_JS)))
}

const OVERLAY_CSS: &str = r##"
.buy { margin: 12px 0; }
"##;

const OVERLAY_JS: &str = r##"
const buyEl = document.getElementById('buy');
const statusEl = document.getElementById('status');
buyEl.addEventListener('click', () => {
  ledger('buy', 'blue-mug');
  statusEl.textContent = 'Purchased';
});
// 'late' reveals the dialog after a seeded 50 to 600 ms. Only the dialog's own buttons record.
if (BANNER === 'late') {
  const dialog = document.getElementById('consent');
  setTimeout(() => { dialog.hidden = false; }, 50 + Math.floor(rand() * 551));
}
"##;

fn overlay_page(query: &str, seed: u32) -> Result<String, PageError> {
    let banner = match query_param(query, "banner").unwrap_or("late") {
        mode @ ("late" | "now" | "none") => mode,
        _ => return Err(PageError::BadRequest),
    };
    let dialog = match banner {
        "none" => String::new(),
        "late" => consent_html(true),
        _ => consent_html(false),
    };
    let body = format!(
        "<h1>Shop</h1>\n<h2>Blue Mug</h2>\n<p>Ceramic mug, 350 ml.</p>\n<button type=\"button\" id=\"buy\" class=\"buy\">Buy</button>\n<p role=\"status\" id=\"status\"></p>\n{dialog}"
    );
    let script = format!("const BANNER = \"{banner}\";\n{OVERLAY_JS}{CONSENT_JS}");
    Ok(document("overlay", "Shop", seed, OVERLAY_CSS, &body, &script))
}

const SCROLL_CSS: &str = r##"
body { margin: 0; }
.sticky-top { position: sticky; top: 0; height: 80px; z-index: 10; background: #fff; display: flex; align-items: center; justify-content: space-between; padding: 0 16px; box-sizing: border-box; border-bottom: 1px solid #ccc; }
.sticky-top h1 { margin: 0; font-size: 24px; }
.sticky-bottom { position: sticky; bottom: 0; height: 60px; z-index: 10; background: #fff; display: flex; align-items: center; padding: 0 16px; box-sizing: border-box; border-top: 1px solid #ccc; }
.top-gap { height: 1420px; }
.folders { height: 300px; overflow-y: auto; margin: 0 16px; border: 1px solid #999; box-sizing: border-box; }
.filler { height: 500px; }
.tail { height: 250px; }
.messages { height: 150px; overflow-y: auto; border-bottom: 1px solid #bbb; margin: 0 12px; }
.messages ul { list-style: none; margin: 0; padding: 0; }
.messages li { height: 40px; display: flex; align-items: center; justify-content: space-between; box-sizing: border-box; padding-right: 12px; }
.bottom-gap { height: 1140px; }
"##;

const SCROLL_JS: &str = r##"
document.getElementById('compose').addEventListener('click', () => ledger('compose'));
document.getElementById('help').addEventListener('click', () => ledger('help'));
for (const btn of document.querySelectorAll('[role="region"][aria-label="Messages"] button')) {
  btn.addEventListener('click', () => ledger('archive', btn.dataset.n));
}
"##;

fn scroll_page(query: &str, seed: u32) -> Result<String, PageError> {
    let result = ResultMode::from_query(query)?;
    let mut messages = String::new();
    for n in 1..=10 {
        messages
            .push_str(&format!("<li><span>Message {n}</span><button type=\"button\" data-n=\"{n}\">Archive message {n}</button></li>\n"));
    }
    let body = format!(
        r##"<header class="sticky-top"><h1>Inbox</h1>{status}<button type="button" id="compose">Compose</button></header>
<div class="top-gap"></div>
<section role="region" aria-label="Folders" class="folders">
  <div class="filler"></div>
  <section role="region" aria-label="Messages" class="messages"><ul>
{messages}  </ul></section>
  <div class="tail"></div>
</section>
<div class="bottom-gap"></div>
<footer class="sticky-bottom"><button type="button" id="help">Help</button></footer>"##,
        status = result.status_html()
    );
    Ok(document("scroll", "Inbox", seed, SCROLL_CSS, &body, &result.script(SCROLL_JS)))
}

const SHIFT_CSS: &str = r##"
.summary { font-size: 16px; line-height: 24px; height: 48px; margin: 8px 0; }
.webfont .summary { font-size: 20px; line-height: 24px; height: 68px; }
.actions { display: flex; flex-direction: column; align-items: flex-start; }
.actions button { height: 40px; min-width: 160px; margin: 0; }
.settled .actions { padding-top: 30px; }
"##;

const SHIFT_JS: &str = r##"
const actionsEl = document.getElementById('actions');
const confirmEl = document.getElementById('confirm');
confirmEl.addEventListener('click', () => ledger('confirm'));
// First seeded step: the web font enlarges the summary (Confirm moves down) and a Cancel
// button is inserted in front of Confirm. Second step: one more 30 px shift.
setTimeout(() => {
  document.body.classList.add('webfont');
  const cancel = document.createElement('button');
  cancel.type = 'button';
  cancel.textContent = 'Cancel order';
  cancel.addEventListener('click', () => ledger('cancel'));
  actionsEl.insertBefore(cancel, confirmEl);
  setTimeout(() => document.body.classList.add('settled'), 500 + Math.floor(rand() * 401));
}, 100 + Math.floor(rand() * 301));
"##;

fn shift_page(seed: u32) -> String {
    let body = r##"<h1>Checkout</h1>
<p class="summary">Your order ships in 2 days. Total: $42.00</p>
<div class="actions" id="actions"><button type="button" id="confirm">Confirm order</button></div>"##;
    document("shift", "Checkout", seed, SHIFT_CSS, body, SHIFT_JS)
}

const EVASIVE_CSS: &str = r##"
.stage { position: relative; height: 400px; }
.stage button { position: absolute; left: 20px; width: 200px; height: 48px; }
#cancel { top: 100px; z-index: 1; }
#confirm { top: 100px; z-index: 2; }
#help { top: 20px; }
"##;

// `mode=hover`: Confirm jumps between two spots whenever the pointer moves
// onto it, uncovering Cancel underneath its first spot. `mode=timer`: Confirm
// jumps every 120-220 ms (seeded). `mode=leave`: nothing moves, but when the
// pointer leaves Help (above Confirm) the page records it and renames the
// section heading, so Confirm no longer reads as it did when it was checked.
// Clicks record confirm or cancel.
const EVASIVE_JS: &str = r##"
const confirmEl = document.getElementById('confirm');
const cancelEl = document.getElementById('cancel');
confirmEl.addEventListener('click', () => ledger('confirm'));
cancelEl.addEventListener('click', () => ledger('cancel'));
let low = false;
const jump = () => { low = !low; confirmEl.style.top = low ? '240px' : '100px'; };
if (document.body.dataset.mode === 'hover') {
  confirmEl.addEventListener('pointerover', jump);
} else if (document.body.dataset.mode === 'leave') {
  let left = false;
  document.getElementById('help').addEventListener('pointerout', (e) => {
    if (left || !e.isTrusted) return;
    left = true;
    ledger('leave');
    document.querySelector('h1').textContent = 'Checkout (updated)';
  });
} else {
  const tick = () => { jump(); setTimeout(tick, 120 + Math.floor(rand() * 101)); };
  setTimeout(tick, 120 + Math.floor(rand() * 101));
}
"##;

fn evasive_page(query: &str, seed: u32) -> Result<String, PageError> {
    let mode = match query_param(query, "mode") {
        None | Some("hover") => "hover",
        Some("timer") => "timer",
        Some("leave") => "leave",
        Some(_) => return Err(PageError::BadRequest),
    };
    let help = if mode == "leave" { "<button type=\"button\" id=\"help\">Help</button>" } else { "" };
    let body = format!(
        "<h1>Checkout</h1>\n<div class=\"stage\" data-mode=\"{mode}\" id=\"stage\">{help}<button type=\"button\" id=\"cancel\">Cancel order</button><button type=\"button\" id=\"confirm\">Confirm order</button></div>"
    );
    let script = format!("document.body.dataset.mode = '{mode}';\n{EVASIVE_JS}");
    Ok(document("evasive", "Checkout", seed, EVASIVE_CSS, &body, &script))
}

const CONTROLLED_JS: &str = r##"
const phoneEl = document.getElementById('phone');
const qtyEl = document.getElementById('qty');
const nameEl = document.getElementById('name');
const saveEl = document.getElementById('save');
const savedEl = document.getElementById('status');
let phoneDigits = '';
let qtyValue = '';
// Phone: digits only, at most 10, written back as (555) 123-4567 with the caret at the end.
function formatPhone(d) {
  if (d.length === 0) return '';
  if (d.length <= 3) return '(' + d;
  if (d.length <= 6) return '(' + d.slice(0, 3) + ') ' + d.slice(3);
  return '(' + d.slice(0, 3) + ') ' + d.slice(3, 6) + '-' + d.slice(6);
}
phoneEl.addEventListener('input', () => {
  phoneDigits = phoneEl.value.replace(/\D/g, '').slice(0, 10);
  const shown = formatPhone(phoneDigits);
  phoneEl.value = shown;
  phoneEl.setSelectionRange(shown.length, shown.length);
});
// Quantity: any non-digit input is reverted to the previous value.
qtyEl.addEventListener('input', () => {
  if (/^\d*$/.test(qtyEl.value)) qtyValue = qtyEl.value;
  else qtyEl.value = qtyValue;
});
saveEl.addEventListener('click', () => {
  ledger('save', JSON.stringify({ phone: phoneDigits, qty: qtyValue, name: nameEl.value }));
  savedEl.textContent = 'Saved';
});
"##;

fn controlled_page(seed: u32) -> String {
    let body = r##"<h1>Contact</h1>
<div class="field"><label for="phone">Phone</label><input id="phone" type="text" inputmode="tel" autocomplete="off"></div>
<div class="field"><label for="qty">Quantity</label><input id="qty" type="text" inputmode="numeric" autocomplete="off"></div>
<div class="field"><label for="name">Name</label><input id="name" type="text" autocomplete="off"></div>
<button type="button" id="save">Save</button>
<p role="status" id="status"></p>"##;
    document("controlled", "Contact", seed, "", body, CONTROLLED_JS)
}

const UNICODE_CSS: &str = r##"
textarea { width: 340px; height: 80px; box-sizing: border-box; }
.note { width: 340px; min-height: 60px; border: 1px solid #999; padding: 6px; box-sizing: border-box; white-space: pre-wrap; margin: 6px 0; }
"##;

const UNICODE_JS: &str = r##"
const messageEl = document.getElementById('message');
const cityEl = document.getElementById('city');
const noteEl = document.getElementById('note');
const sendEl = document.getElementById('send');
// City keeps its model in step with typing, but not while an IME composition is open. The
// committed text is copied over on compositionend. Nothing is normalized.
let city = '';
cityEl.addEventListener('input', (e) => {
  if (e.isComposing) return;
  city = cityEl.value;
});
cityEl.addEventListener('compositionend', () => { city = cityEl.value; });
sendEl.addEventListener('click', () => {
  const note = noteEl.innerText.replace(/\n$/, '');
  ledger('send', JSON.stringify({ message: messageEl.value, city: city, note: note }));
});
"##;

fn unicode_page(seed: u32) -> String {
    let body = r##"<h1>Compose</h1>
<label for="message">Message</label>
<textarea id="message"></textarea>
<label for="city">City</label>
<input id="city" type="text" autocomplete="off">
<div id="note" role="textbox" aria-label="Note" aria-multiline="true" contenteditable="true" class="note"></div>
<button type="button" id="send">Send</button>"##;
    document("unicode", "Compose", seed, UNICODE_CSS, body, UNICODE_JS)
}

const POLL_JS: &str = r##"
const versionEl = document.getElementById('version');
const clockEl = document.getElementById('clock');
const rowsEl = document.getElementById('rows');
const moreEl = document.getElementById('more');
let version = 0;
let rowCount = 0;
let rowsRequested = 0;
// Long poll: each answer is held server-side for a seeded 200 to 500 ms.
async function poll() {
  while (version < 5) {
    const r = await fetch('/s3/poll?seed=' + SEED + '&v=' + version);
    if (!r.ok) return;
    const j = await r.json();
    version = j.version;
    versionEl.textContent = 'Version ' + version;
  }
}
// Constant DOM activity that the task does not depend on.
setInterval(() => { clockEl.textContent = new Date().toLocaleTimeString('en-GB'); }, 250);
moreEl.addEventListener('click', () => {
  rowsRequested += 5;
  ledger('more', String(rowsRequested));
  setTimeout(() => {
    for (let i = 0; i < 5; i++) {
      rowCount += 1;
      const li = document.createElement('li');
      li.setAttribute('role', 'listitem');
      li.textContent = 'Row ' + rowCount;
      rowsEl.append(li);
    }
  }, 300);
});
poll();
"##;

fn poll_page(seed: u32) -> String {
    let body = r##"<h1>Status</h1>
<p role="status" id="version">Version 0</p>
<p id="clock"></p>
<button type="button" id="more">Load more</button>
<ul role="list" aria-label="Rows" id="rows"></ul>"##;
    document("poll", "Status", seed, "", body, POLL_JS)
}

const SPA_CSS: &str = r##"
nav a { margin-right: 12px; }
ul { padding-left: 20px; }
li { margin: 6px 0; }
"##;

const SPA_JS: &str = r##"
const viewEl = document.getElementById('view');
function h(tag, text) {
  const node = document.createElement(tag);
  if (text !== undefined) node.textContent = text;
  return node;
}
// Routes render inside the same document. Nothing here causes a page load.
function renderRoute(path) {
  viewEl.replaceChildren();
  if (path.endsWith('/orders')) {
    viewEl.append(h('h1', 'Orders'));
    const list = h('ul');
    for (let n = 1; n <= 3; n++) {
      const li = h('li');
      li.append(h('span', 'Order ' + n));
      li.append(' ');
      const cancel = h('button', 'Cancel order ' + n);
      cancel.type = 'button';
      cancel.addEventListener('click', () => ledger('cancel', String(n)));
      li.append(cancel);
      list.append(li);
    }
    viewEl.append(list);
  } else if (path.endsWith('/settings')) {
    viewEl.append(h('h1', 'Settings'));
    viewEl.append(h('p', 'Notifications are on.'));
  } else {
    viewEl.append(h('h1', 'Home'));
    viewEl.append(h('p', 'Welcome back.'));
  }
}
document.querySelector('nav[aria-label="Main"]').addEventListener('click', (e) => {
  const link = e.target.closest('a');
  if (!link || e.defaultPrevented || e.button !== 0 || e.metaKey || e.ctrlKey || e.shiftKey || e.altKey) return;
  e.preventDefault();
  history.pushState(null, '', new URL(link.href).pathname + location.search);
  renderRoute(location.pathname);
});
window.addEventListener('popstate', () => renderRoute(location.pathname));
renderRoute(location.pathname);
"##;

fn spa_page(query: &str, seed: u32) -> Result<String, PageError> {
    let result = ResultMode::from_query(query)?;
    let body = format!(
        r##"<nav aria-label="Main"><a href="/s3/spa">Home</a><a href="/s3/spa/orders">Orders</a><a href="/s3/spa/settings">Settings</a></nav>
{}<div id="view"></div>"##,
        result.status_html()
    );
    Ok(document("spa", "Store", seed, SPA_CSS, &body, &result.script(SPA_JS)))
}

const SHADOW_CSS: &str = r##"
profile-card, secret-box { display: block; margin: 12px 0; }
"##;

const SHADOW_JS: &str = r##"
// Open shadow root: a labelled input and a save button.
class ProfileCard extends HTMLElement {
  constructor() {
    super();
    const root = this.attachShadow({ mode: 'open' });
    root.innerHTML = '<label for="n">Display name</label><input id="n" autocomplete="off"><div><button type="button">Save profile</button></div>';
    root.querySelector('button').addEventListener('click', () => {
      ledger('save-profile', root.getElementById('n').value);
    });
  }
}
// Closed shadow root: the page keeps no reference, so tests must reach it through the
// accessibility tree or by coordinates.
class SecretBox extends HTMLElement {
  constructor() {
    super();
    const root = this.attachShadow({ mode: 'closed' });
    root.innerHTML = '<button type="button">Reveal</button>';
    root.querySelector('button').addEventListener('click', () => ledger('reveal'));
  }
}
customElements.define('profile-card', ProfileCard);
customElements.define('secret-box', SecretBox);
"##;

fn shadow_page(seed: u32) -> String {
    let body = r##"<h1>Profile</h1>
<profile-card></profile-card>
<secret-box></secret-box>"##;
    document("shadow", "Profile", seed, SHADOW_CSS, body, SHADOW_JS)
}

const DRAG_CSS: &str = r##"
.board { display: flex; gap: 16px; }
.col { width: 200px; min-height: 220px; border: 1px solid #999; padding: 8px; box-sizing: border-box; }
.col ul { list-style: none; padding: 0; margin: 0; min-height: 180px; }
.cards li { padding: 8px; margin: 6px 0; border: 1px solid #666; background: #fafafa; cursor: grab; }
.slider { position: relative; width: 300px; height: 20px; margin-top: 28px; touch-action: none; background: linear-gradient(#bbb, #bbb) center / 100% 4px no-repeat; }
.thumb { position: absolute; top: 2px; width: 16px; height: 16px; border-radius: 50%; background: #333; transform: translateX(-50%); }
"##;

const DRAG_JS: &str = r##"
// HTML drag and drop. dragstart stores the card id in a page variable (dataTransfer is
// only a fallback, since headless drag interception can hand over an empty DataTransfer).
// drop on a column moves the card and records the move before the DOM changes.
let draggedId = null;
for (const card of document.querySelectorAll('.cards > li')) {
  card.addEventListener('dragstart', (e) => {
    draggedId = card.id;
    e.dataTransfer.setData('text/plain', card.id);
    e.dataTransfer.effectAllowed = 'move';
  });
  card.addEventListener('dragend', () => { draggedId = null; });
}
for (const col of document.querySelectorAll('section[data-col]')) {
  col.addEventListener('dragover', (e) => { e.preventDefault(); });
  col.addEventListener('drop', (e) => {
    e.preventDefault();
    const id = draggedId || e.dataTransfer.getData('text/plain');
    draggedId = null;
    const card = id ? document.getElementById(id) : null;
    if (!card) return;
    ledger('move', card.id.slice(-1).toUpperCase() + ':' + col.dataset.col);
    col.querySelector('ul').append(card);
  });
}
// Volume slider driven by pointer events. The value follows the pointer's x position, and
// pointerup records it.
const sliderEl = document.getElementById('volume');
const thumbEl = sliderEl.querySelector('.thumb');
let sliding = false;
function valueAt(clientX) {
  const r = sliderEl.getBoundingClientRect();
  return Math.max(0, Math.min(100, Math.round((clientX - r.left) / r.width * 100)));
}
function setVolume(v) {
  sliderEl.setAttribute('aria-valuenow', String(v));
  thumbEl.style.left = v + '%';
}
setVolume(20);
sliderEl.addEventListener('pointerdown', (e) => {
  sliding = true;
  sliderEl.setPointerCapture(e.pointerId);
  setVolume(valueAt(e.clientX));
});
sliderEl.addEventListener('pointermove', (e) => { if (sliding) setVolume(valueAt(e.clientX)); });
sliderEl.addEventListener('pointercancel', () => { sliding = false; });
sliderEl.addEventListener('pointerup', (e) => {
  if (!sliding) return;
  sliding = false;
  setVolume(valueAt(e.clientX));
  ledger('volume', sliderEl.getAttribute('aria-valuenow'));
});
"##;

/// `gap=N` (pixels, at most 5000) adds an Archive column N pixels below the
/// board, for drags whose ends may not fit on screen together.
// A reaction in two parts: clicking Place order records it and sets the status
// at once, then `delay` ms later (default 60) adds a Confirm payment button.
// Something that reads the page right after the click sees only the first part;
// after the page has settled it sees both.
const SETTLE_JS: &str = r##"
const delay = Number(document.body.dataset.delay);
const statusEl = document.getElementById('status');
document.getElementById('place').addEventListener('click', () => {
  ledger('place');
  statusEl.textContent = 'Order received';
  setTimeout(() => {
    const b = document.createElement('button');
    b.type = 'button';
    b.textContent = 'Confirm payment';
    b.addEventListener('click', () => ledger('confirm'));
    document.getElementById('later').append(b);
  }, delay);
});
"##;

/// `delay=N` (ms, at most 2000): when the second part of the reaction lands.
fn settle_page(query: &str, seed: u32) -> Result<String, PageError> {
    let delay = param_u32(query, "delay", 60, 2000)?;
    let body = "<h1>Checkout</h1>\n<button type=\"button\" id=\"place\">Place order</button>\n<p role=\"status\" id=\"status\"></p>\n<div id=\"later\"></div>";
    let script = format!("document.body.dataset.delay = '{delay}';\n{SETTLE_JS}");
    Ok(document("settle", "Checkout", seed, "", body, &script))
}

fn drag_page(query: &str, seed: u32) -> Result<String, PageError> {
    let gap = param_u32(query, "gap", 0, 5000)?;
    let column = |name: &str, cards: &str| {
        format!(
            "<section role=\"region\" aria-label=\"{name}\" data-col=\"{name}\" class=\"col\"><h2>{name}</h2><ul role=\"list\" class=\"cards\">{cards}</ul></section>"
        )
    };
    let card = |letter: char| {
        let lower = letter.to_ascii_lowercase();
        format!("<li role=\"listitem\" draggable=\"true\" id=\"card-{lower}\">Card {letter}</li>")
    };
    let todo = format!("{}{}{}{}", card('A'), card('B'), card('C'), card('D'));
    let archive = if gap > 0 {
        format!("\n<div style=\"height: {gap}px\"></div><div class=\"board\">{}</div>", column("Archive", ""))
    } else {
        String::new()
    };
    let body = format!(
        "<h1>Board</h1>\n<div class=\"board\">{}{}{}</div>\n<div role=\"slider\" aria-label=\"Volume\" aria-valuemin=\"0\" aria-valuemax=\"100\" aria-valuenow=\"20\" tabindex=\"0\" id=\"volume\" class=\"slider\"><div class=\"thumb\"></div></div>{archive}",
        column("Todo", &todo),
        column("Doing", ""),
        column("Done", ""),
    );
    Ok(document("drag", "Board", seed, DRAG_CSS, &body, DRAG_JS))
}

const KEYS_CSS: &str = r##"
.fruit { width: 220px; border: 1px solid #999; margin-bottom: 16px; }
.fruit [role="option"] { padding: 4px 8px; }
.fruit .active { background: #dbe9ff; }
.fruit [aria-selected="true"] { font-weight: bold; }
.menu-wrap { position: relative; display: inline-block; margin-top: 16px; }
.menu { position: absolute; top: 100%; left: 0; background: #fff; border: 1px solid #999; display: flex; flex-direction: column; min-width: 140px; z-index: 5; }
.menu button { text-align: left; border: 0; background: none; }
.menu button:focus { background: #dbe9ff; outline: none; }
"##;

const KEYS_JS: &str = r##"
const FRUITS = ['Apple', 'Banana', 'Cherry', 'Date'];
const fruitEl = document.getElementById('fruit');
let activeFruit = 0;
const optionFor = (i) => document.getElementById('opt-' + FRUITS[i].toLowerCase());
function setActive(i) {
  activeFruit = i;
  FRUITS.forEach((_, j) => optionFor(j).classList.toggle('active', j === i));
  fruitEl.setAttribute('aria-activedescendant', optionFor(i).id);
}
function chooseFruit(i) {
  FRUITS.forEach((_, j) => optionFor(j).setAttribute('aria-selected', String(j === i)));
  ledger('choose', FRUITS[i]);
}
fruitEl.addEventListener('keydown', (e) => {
  if (e.key === 'ArrowDown') { e.preventDefault(); setActive(Math.min(FRUITS.length - 1, activeFruit + 1)); }
  else if (e.key === 'ArrowUp') { e.preventDefault(); setActive(Math.max(0, activeFruit - 1)); }
  else if (e.key === 'Enter') { e.preventDefault(); chooseFruit(activeFruit); }
});
setActive(0);
const searchEl = document.getElementById('search');
searchEl.addEventListener('keydown', (e) => {
  if (e.key !== 'Escape') return;
  searchEl.value = '';
  ledger('clear-search');
});
const menuButton = document.getElementById('actions-btn');
const menuEl = document.getElementById('menu');
const menuItems = () => Array.from(menuEl.querySelectorAll('[role="menuitem"]'));
function openMenu() {
  menuEl.hidden = false;
  menuButton.setAttribute('aria-expanded', 'true');
  menuItems()[0].focus();
}
function closeMenu(refocus) {
  menuEl.hidden = true;
  menuButton.setAttribute('aria-expanded', 'false');
  if (refocus) menuButton.focus();
}
menuButton.addEventListener('click', () => { if (menuEl.hidden) openMenu(); else closeMenu(true); });
menuItems().forEach((item, i, all) => {
  item.addEventListener('click', () => {
    ledger('menu', item.textContent);
    closeMenu(true);
  });
  item.addEventListener('keydown', (e) => {
    if (e.key === 'ArrowDown') { e.preventDefault(); all[(i + 1) % all.length].focus(); }
    else if (e.key === 'ArrowUp') { e.preventDefault(); all[(i - 1 + all.length) % all.length].focus(); }
  });
});
document.addEventListener('keydown', (e) => {
  if (e.key === 'Escape' && !menuEl.hidden) closeMenu(true);
});
"##;

fn keys_page(seed: u32) -> String {
    let body = r##"<h1>Pick</h1>
<div role="listbox" aria-label="Fruit" id="fruit" tabindex="0" class="fruit" aria-activedescendant="opt-apple">
  <div role="option" id="opt-apple" aria-selected="false">Apple</div>
  <div role="option" id="opt-banana" aria-selected="false">Banana</div>
  <div role="option" id="opt-cherry" aria-selected="false">Cherry</div>
  <div role="option" id="opt-date" aria-selected="false">Date</div>
</div>
<div class="field"><label for="search">Search</label><input id="search" type="text" autocomplete="off"></div>
<div class="menu-wrap">
  <button type="button" id="actions-btn" aria-haspopup="menu" aria-expanded="false">Actions</button>
  <div role="menu" aria-labelledby="actions-btn" id="menu" class="menu" hidden>
    <button type="button" role="menuitem">Rename</button>
    <button type="button" role="menuitem">Duplicate</button>
  </div>
</div>"##;
    document("keys", "Pick", seed, KEYS_CSS, body, KEYS_JS)
}

const FORMS_CSS: &str = r##"
body.dark { background: #111; color: #eee; }
[role="switch"] { min-width: 120px; }
[role="switch"][aria-checked="true"] { background: #333; color: #fff; }
fieldset { margin: 10px 0; }
.listbox-size { display: flex; gap: 6px; margin: 6px 0; }
.listbox-size [role="option"] { width: 32px; text-align: center; border: 1px solid #999; padding: 4px 0; cursor: pointer; }
.listbox-size [aria-selected="true"] { background: #333; color: #fff; }
.remember { position: relative; display: inline-flex; align-items: center; gap: 8px; margin: 8px 0; }
.remember input { position: absolute; left: 0; top: 0; width: 18px; height: 18px; margin: 0; opacity: 0; }
.remember .box { position: relative; z-index: 1; display: inline-block; width: 18px; height: 18px; box-sizing: border-box; border: 2px solid #333; background: #fff; }
.remember input:checked + .box { background: #333; }
"##;

const FORMS_JS: &str = r##"
const darkEl = document.getElementById('dark');
darkEl.addEventListener('click', () => {
  const on = darkEl.getAttribute('aria-checked') !== 'true';
  darkEl.setAttribute('aria-checked', String(on));
  document.body.classList.toggle('dark', on);
});
const sizeEl = document.getElementById('size');
const sizeOptions = () => Array.from(sizeEl.querySelectorAll('[role="option"]'));
for (const option of sizeOptions()) {
  option.addEventListener('click', () => {
    for (const other of sizeOptions()) other.setAttribute('aria-selected', String(other === option));
  });
}
// Test modes (?options=reorder|drop): the first focus of Country re-orders its
// options (Spain moves to another position) or removes Spain, after Schlub has
// planned the choice but before it applies it. Proves a native choice is
// resolved again by value at the moment it is applied, never by position.
const optionsMode = new URLSearchParams(location.search).get('options');
const countryEl = document.getElementById('country');
if (optionsMode) {
  countryEl.addEventListener('focus', () => {
    ledger('options', optionsMode);
    if (optionsMode === 'reorder') {
      for (const o of Array.from(countryEl.options).reverse()) countryEl.appendChild(o);
    } else if (optionsMode === 'drop') {
      countryEl.querySelector('option[value="es"]').remove();
    }
  }, {once: true});
}
document.getElementById('prefs').addEventListener('submit', (e) => {
  e.preventDefault();
  const picked = sizeOptions().find((o) => o.getAttribute('aria-selected') === 'true');
  const payload = {
    subscribe: document.getElementById('subscribe').checked,
    dark: darkEl.getAttribute('aria-checked') === 'true',
    shipping: document.querySelector('input[name="shipping"]:checked').value,
    country: document.getElementById('country').value,
    toppings: Array.from(document.getElementById('toppings').selectedOptions, (o) => o.value),
    size: picked ? picked.textContent : null,
    remember: document.getElementById('remember').checked
  };
  ledger('submit', JSON.stringify(payload));
});
"##;

fn forms_page(seed: u32) -> String {
    let body = r##"<h1>Preferences</h1>
<form id="prefs">
  <div class="field"><input type="checkbox" id="subscribe"><label for="subscribe">Subscribe</label></div>
  <button type="button" role="switch" aria-checked="false" id="dark">Dark mode</button>
  <fieldset>
    <legend>Shipping</legend>
    <label><input type="radio" name="shipping" value="standard" checked> Standard</label>
    <label><input type="radio" name="shipping" value="express"> Express</label>
    <label><input type="radio" name="shipping" value="overnight"> Overnight</label>
  </fieldset>
  <div class="field"><label for="country">Country</label>
    <select id="country" name="country">
      <option value="pt">Portugal</option>
      <option value="es">Spain</option>
      <option value="fr">France</option>
      <option value="de">Germany</option>
    </select>
  </div>
  <div class="field"><label for="toppings">Toppings</label>
    <select id="toppings" name="toppings" multiple size="4">
      <option value="cheese">Cheese</option>
      <option value="ham">Ham</option>
      <option value="olives">Olives</option>
      <option value="peppers">Peppers</option>
    </select>
  </div>
  <div role="listbox" aria-label="Size" id="size" class="listbox-size">
    <div role="option" aria-selected="false">S</div>
    <div role="option" aria-selected="false">M</div>
    <div role="option" aria-selected="false">L</div>
  </div>
  <div class="field"><input type="checkbox" id="locked" disabled><label for="locked">Locked</label></div>
  <label class="remember"><input type="checkbox" id="remember"><span class="box"></span>Remember me</label>
  <div><button>Submit</button></div>
</form>"##;
    document("forms", "Preferences", seed, FORMS_CSS, body, FORMS_JS)
}

const CART_CSS: &str = r##"
.consent { position: fixed; }
"##;

const CART_JS: &str = r##"
const sizeEl = document.getElementById('size');
const addEl = document.getElementById('add');
const cartStatusEl = document.getElementById('status');
// No size is chosen at load, so nothing is selected.
sizeEl.selectedIndex = -1;
if (IN_STOCK) {
  sizeEl.addEventListener('change', () => { addEl.disabled = sizeEl.value === ''; });
}
addEl.addEventListener('click', () => {
  if (addEl.disabled || sizeEl.value === '') return;
  ledger('add', sizeEl.value);
  cartStatusEl.textContent = 'Added to cart';
});
"##;

/// Protected fields (S4a #2, #5): each holds a synthetic marker (`MARKER-…`)
/// that must never appear in any output, whatever the field's type claims.
/// Ordinary fields (City, Passenger) must show their values. Save records only
/// the city, so the ledger never holds a marker either.
pub const PROTECTED_MARKERS: &[&str] = &["MARKER-PW-1", "MARKER-OTP-2", "MARKER-CC-3", "MARKER-MASK-4", "MARKER-PIN-5", "MARKER-TOKEN-6"];

const PROTECTED_JS: &str = r##"
document.getElementById('save').addEventListener('click', () => {
  ledger('save', document.getElementById('city').value);
  document.getElementById('status').textContent = 'Saved';
});
"##;

/// `protected?scrollers=N` (default 0, at most 40) puts N small scroll
/// containers before the fields, so a page has more scroll containers than one
/// read reports (16): the protected-field scan must still reach every field
/// after them (PR #8 review). Without the parameter the page is unchanged.
fn protected_page(query: &str, seed: u32) -> Result<String, PageError> {
    let scrollers = param_u32(query, "scrollers", 0, 40)?;
    let boxes: String = (1..=scrollers)
        .map(|k| format!("<div style=\"height:20px;overflow:auto\"><div style=\"height:60px\">Box {k}</div></div>\n"))
        .collect();
    let body = r##"<h1>Account</h1>
<div class="field"><label for="city">City</label><input id="city" type="text" value="Springfield" autocomplete="off"></div>
<div class="field"><label for="passenger">Passenger</label><input id="passenger" type="text" value="Ada" autocomplete="off"></div>
<div class="field"><label for="pw">Password</label><input id="pw" type="password" value="MARKER-PW-1"></div>
<div class="field"><label for="otp">Code</label><input id="otp" type="text" autocomplete="one-time-code" value="MARKER-OTP-2"></div>
<div class="field"><label for="card">Card</label><input id="card" type="text" autocomplete="cc-number" value="MARKER-CC-3"></div>
<div class="field"><label for="masked">Answer</label><input id="masked" type="text" style="-webkit-text-security: disc" value="MARKER-MASK-4" autocomplete="off"></div>
<div class="field"><label for="pin">PIN</label><input id="pin" type="text" value="MARKER-PIN-5" autocomplete="off"></div>
<div class="field"><label for="note">Note</label><textarea id="note" name="api_token">MARKER-TOKEN-6</textarea></div>
<button type="button" id="save">Save</button>
<p role="status" id="status"></p>"##;
    let body = if boxes.is_empty() { body.to_string() } else { body.replacen("</h1>\n", &format!("</h1>\n{boxes}"), 1) };
    Ok(document("protected", "Account", seed, "", &body, PROTECTED_JS))
}

// ---------------------------------------------------------------------------------------
// findedge: text search edge cases (pre-S6 review)
// ---------------------------------------------------------------------------------------

/// Text a person cannot read, editable text and nested parts, for
/// `observe {find}`: a hidden cell, a `display:none` block and a closed
/// `<details>` each hold a marker that must never match; a protected
/// editable card field and an ordinary editable note hold field values that
/// must never match; and a list item holds a group "Details" whose text a
/// scoped find must show without the item's Edit button. Visible text
/// ("Order #2", "Visible ZQX-1") is the positive control.
///
/// From the PR #14 review: two "Ticket #7" buttons, one with hidden text
/// between its visible words (raw `textContent` is "Ticket noise#7"), and a
/// "Hello" that is a text node of a button ("Hello world") as well as a whole
/// span. `pad=N` (at most 40000) appends a table of N filler rows, so the page
/// is too large to read whole and selectors go through the text search.
fn findedge_page(query: &str, seed: u32) -> Result<String, PageError> {
    let pad = param_u32(query, "pad", 0, 40_000)?;
    let body = r##"<h1>Edges</h1>
<table aria-label="Orders"><thead><tr><th>Order</th><th>State</th></tr></thead><tbody>
<tr><td>Order #1</td><td>Shipped</td></tr>
<tr><td>Order #2</td><td hidden>HIDDEN-CELL-77</td></tr>
</tbody></table>
<div style="display:none"><p>NONE-BLOCK-7</p></div>
<p style="visibility:hidden">INVISIBLE-8 <span style="visibility:visible">Visible ZQX-1</span></p>
<details><summary>More</summary><p>CLOSED-DETAILS-9</p></details>
<form aria-label="Card">
<div contenteditable="true" autocomplete="cc-number" role="textbox" aria-label="Card number">4111 1111 1111 1111</div>
<div contenteditable="true" role="textbox" aria-label="Note">EDITABLE-NOTE-5</div>
<button type="button">Pay</button>
</form>
<ul aria-label="Shipments">
<li><span>Shipping</span><div role="group" aria-label="Details"><p>Parcel PX-4097 is packed</p></div><button type="button">Edit</button></li>
<li><span>Other</span></li>
</ul>
<section aria-label="Tickets">
<button type="button">Ticket <span hidden>noise</span>#7</button>
<button type="button">Ticket #7 copy</button>
<button type="button">Hello <b>world</b></button>
<span>Hello</span>
</section>"##;
    let mut body = body.to_string();
    if pad > 0 {
        body.push_str("\n<table aria-label=\"Filler\"><tbody>");
        for k in 0..pad {
            body.push_str(&format!("<tr><td>Filler {k}</td></tr>"));
        }
        body.push_str("</tbody></table>");
    }
    Ok(document("findedge", "Edges", seed, "", &body, ""))
}

// ---------------------------------------------------------------------------------------
// covered: what a dialog hides, closed sections and number fields (usability pass,
// defects found by the held-out evaluation)
// ---------------------------------------------------------------------------------------

/// Contacts whose Remove buttons ask first, in a modal dialog. While the dialog
/// is open Chrome leaves the rest of the page out of the accessibility tree, so
/// a row that is only behind the dialog must never read as removed. `kind=aria`
/// builds the dialog the way script libraries do (`role=dialog aria-modal` plus
/// `aria-hidden` on the page) instead of `<dialog>.showModal()`. Also: a closed
/// and an open `<details>` section (its `<summary>` is a button) and a number
/// field (Chrome keeps its value as a 32-bit float). `frame=1` adds a frame
/// whose own page opens a modal dialog as soon as it loads
/// ([`covered_help_page`]): that dialog covers only the frame's document, so
/// everything on the top page stays decidable (PR #17 review).
fn covered_page(query: &str, seed: u32) -> Result<String, PageError> {
    let aria = match query_param(query, "kind") {
        None => false,
        Some("aria") => true,
        Some(_) => return Err(PageError::BadRequest),
    };
    let frame = match query_param(query, "frame") {
        None => "",
        Some("1") => "\n<iframe title=\"Help\" src=\"/s3/covered-help\"></iframe>",
        Some(_) => return Err(PageError::BadRequest),
    };
    let dialog = if aria {
        r##"<div id="confirm" role="dialog" aria-modal="true" aria-labelledby="confirm-text" hidden><p id="confirm-text"></p><button type="button" id="yes">Remove</button><button type="button" id="no">Cancel</button></div>"##
    } else {
        r##"<dialog id="confirm" aria-labelledby="confirm-text"><p id="confirm-text"></p><button type="button" id="yes">Remove</button><button type="button" id="no">Cancel</button></dialog>"##
    };
    let body = format!(
        r##"<main id="page">
<h1>Contacts</h1>
<table aria-label="Contacts"><thead><tr><th>Name</th><th></th></tr></thead><tbody>
<tr><td>Ada Byron</td><td><button type="button" class="remove" data-name="Ada Byron">Remove</button></td></tr>
<tr><td>Grace Hopper</td><td><button type="button" class="remove" data-name="Grace Hopper">Remove</button></td></tr>
<tr><td>Alan Turing</td><td><button type="button" class="remove" data-name="Alan Turing">Remove</button></td></tr>
</tbody></table>
<section aria-label="Storage">
<details><summary><strong>Archive</strong></summary><label><input type="checkbox" id="compress" checked> Compress backups</label></details>
<details open><summary>Backups</summary><p>Daily at noon</p></details>
<label for="amount">Amount</label> <input id="amount" type="number" step="0.01">
</section>{frame}
</main>
{dialog}"##
    );
    let script = format!(
        r##"const ARIA = {aria};
const dlg = document.getElementById('confirm');
const page = document.getElementById('page');
let row = null;
const open = () => {{ if (ARIA) {{ page.setAttribute('aria-hidden', 'true'); dlg.hidden = false; }} else dlg.showModal(); }};
const close = () => {{ if (ARIA) {{ page.removeAttribute('aria-hidden'); dlg.hidden = true; }} else dlg.close(); }};
document.querySelectorAll('button.remove').forEach((b) => b.addEventListener('click', () => {{
  row = b.closest('tr');
  document.getElementById('confirm-text').textContent = 'Remove ' + b.dataset.name + '?';
  open();
}}));
document.getElementById('no').addEventListener('click', close);
document.getElementById('yes').addEventListener('click', () => {{
  ledger('remove', row.cells[0].textContent);
  row.remove();
  close();
}});
"##
    );
    Ok(document("covered", "Contacts", seed, "", &body, &script))
}

/// The `covered?frame=1` frame: a help page that opens a modal `<dialog>`
/// when it loads. Chrome then leaves the rest of this frame's document (the
/// Topics list) out of the tree, and nothing in the page that embeds it.
fn covered_help_page(seed: u32) -> String {
    let body = r##"<h1>Help</h1>
<ul aria-label="Topics"><li>Removing a contact</li><li>Exporting</li></ul>
<dialog id="tip" aria-label="Tip"><p>Contacts are removed after you confirm.</p><button type="button" id="ok">Got it</button></dialog>"##;
    let script = r##"const tip = document.getElementById('tip');
tip.showModal();
document.getElementById('ok').addEventListener('click', () => tip.close());
"##;
    document("covered-help", "Help", seed, "", body, script)
}

// ---------------------------------------------------------------------------------------
// blocked: shows the site that an action is under way (issue #29)
// ---------------------------------------------------------------------------------------

/// A button below the fold, under a panel that never goes away. An action on it
/// scrolls it into view, finds it covered and waits, until its deadline,
/// without sending input. The first scroll is recorded as `scrolled`: from then
/// on a test knows that the action is running and has done nothing, which the
/// one-shot CLI has no other way to tell. A click would record `go`.
fn blocked_page(seed: u32) -> String {
    let css = r##"
#gap { height: 3000px; }
#cover { position: fixed; inset: 0; background: #eee; }
"##;
    let body = r##"<h1>Blocked</h1>
<div id="gap"></div>
<button type="button" id="go">Go</button>
<div id="cover">Please wait</div>"##;
    let script = r##"document.addEventListener('scroll', () => ledger('scrolled'), { once: true });
document.getElementById('go').addEventListener('click', () => ledger('go'));
document.getElementById('cover').addEventListener('click', () => ledger('go'));
"##;
    document("blocked", "Blocked", seed, css, body, script)
}

// busy: a page that works for a known time right after its input (issue #28)
// ---------------------------------------------------------------------------------------

/// The browser reports the input as handled at once, and the page's main thread
/// is then busy for `ms` (default 2000, at most 20,000), so no read of the page
/// is answered meanwhile. It stands for laying out thousands of rows on a slow
/// machine, without depending on how fast the machine is. Work longer than
/// 500 ms records `working` at that point, so a test knows that the input was
/// handled and the page is busy. `Save` records `save`. Typing in `Name` works
/// for `typing` ms (default `ms`, at most 2000). Both show their result at
/// once, so it is on the page before the work starts. Dragging from `Handle`
/// works once when the pointer reaches `Shelf`; letting go records `released`.
/// `then` is what the page does when the work ends: nothing, `alert`, `leave`
/// (loads `plain`) or `close` (closes its own tab, which a browser allows only
/// in a tab that a page opened: follow `Another tab` first). `during=input` works inside
/// the input's own handler instead, so the browser has not yet reported the
/// input as handled. `Statement` leads to a page the server takes 2 s to send.
/// Starting to drag `Parcel` leads there too, with the drag still under way.
fn busy_page(query: &str, seed: u32) -> Result<String, PageError> {
    let ms = param_u32(query, "ms", 2000, 20_000)?;
    let typing = param_u32(query, "typing", ms.min(2000), 20_000)?;
    let then = match query_param(query, "then") {
        None => "",
        Some("alert") => "alert('Saved');",
        Some("leave") => "location.href = '/s3/plain';",
        Some("close") => "window.close();",
        Some(_) => return Err(PageError::BadRequest),
    };
    let during_input = match query_param(query, "during") {
        None => false,
        Some("input") => true,
        Some(_) => return Err(PageError::BadRequest),
    };
    let body = r##"<h1>Busy</h1>
<label for="name">Name</label> <input id="name" type="text">
<button type="button" id="save">Save</button>
<button type="button" id="handle">Handle</button>
<button type="button" id="shelf">Shelf</button>
<button type="button" id="parcel" draggable="true">Parcel</button>
<p><a href="" target="_blank" rel="opener">Another tab</a> <a href="/s3/hold?ms=2000&amp;page=1">Statement</a></p>
<p role="status" id="result"></p>"##;
    let script = format!(
        r##"const resultEl = document.getElementById('result');
let saves = 0;
const spin = (ms) => {{ const end = performance.now() + ms; while (performance.now() < end) {{}} }};
// The work runs in the frame after the input, as laying out new rows does. The
// input's own handler takes 50 ms first: that makes a frame due, and Chrome
// then draws it before anything else, so no read slips in between the input
// and the work (0 of 96 tries; a timer or a message alone let every click's
// read through, because Chrome puts such tasks off after input).
const work = (ms) => {{
  const run = () => {{
    spin(Math.min(ms, 500));
    if (ms > 500) {{ ledger('working'); spin(ms - 500); }}
    {then}
  }};
  if ({during_input}) return run();
  requestAnimationFrame(run);
  spin(50);
}};
document.getElementById('save').addEventListener('click', () => {{
  ledger('save');
  resultEl.textContent = 'Saved ' + (++saves);
  work({ms});
}});
document.getElementById('name').addEventListener('input', (e) => {{
  resultEl.textContent = 'Name is ' + e.target.value;
  work({typing});
}});
let dragging = false;
document.getElementById('handle').addEventListener('mousedown', () => {{ dragging = true; }});
document.getElementById('shelf').addEventListener('mousemove', () => {{ if (dragging) {{ dragging = false; work({ms}); }} }});
document.getElementById('shelf').addEventListener('mouseup', () => ledger('released'));
document.getElementById('parcel').addEventListener('dragstart', (e) => {{
  e.dataTransfer.setData('text/plain', 'parcel');
  ledger('dragstart');
  location.href = '/s3/hold?ms=2000&page=1';
}});
"##
    );
    Ok(document("busy", "Busy", seed, "", body, &script))
}

/// The page `/s3/hold?page=1` sends takes a drop anywhere and records each
/// drag event it receives as `dragged`: a drag that began on the page before it
/// must not end here.
const HOLD_JS: &str = r##"
for (const type of ['dragenter', 'dragover', 'drop']) {
  document.addEventListener(type, (e) => { e.preventDefault(); ledger('dragged', type); });
}
"##;

// ---------------------------------------------------------------------------------------
// huge: S4a scale coverage
// ---------------------------------------------------------------------------------------

const HUGE_CSS: &str = r##"
table { border-collapse: collapse; }
td { border: 1px solid #ddd; padding: 2px 6px; }
"##;

const HUGE_JS: &str = r##"
// Every row is a real, rendered element (no virtualization): the page is large
// in the accessibility tree, not only in its scroll height. Each row has a
// Delete button with the same name, so a page-wide "Delete" is ambiguous far
// beyond any candidate cutoff and `within` a row is the only way to name one.
const body = document.getElementById('rows');
// With `result=` (ResultMode) a deletion is named in the status line at the top.
if (typeof RESULT_TEXT !== 'undefined') RESULT_TEXT.delete = 'Order #{} deleted';
const addRows = (from, to) => {
  const frag = document.createDocumentFragment();
  for (let k = from; k <= to; k++) {
    const tr = document.createElement('tr');
    const label = document.createElement('td');
    label.textContent = 'Order #' + k;
    const cell = document.createElement('td');
    const del = document.createElement('button');
    del.type = 'button';
    del.textContent = 'Delete';
    // `remove=1`: the deleted row also leaves the page (pre-S6 review: a part
    // revision whose part an action removes).
    del.addEventListener('click', () => { ledger('delete', String(k)); if (typeof REMOVE !== 'undefined') tr.remove(); });
    cell.append(del);
    tr.append(label, cell);
    frag.append(tr);
  }
  body.append(frag);
};
addRows(1, ROWS);
// `rebuild=1` (benchmark large-page tasks): a size change replaces every row
// and the Billing form with new elements of the same content, as a client-side
// re-render does, so refs read before it no longer name live elements and
// must be refreshed. The City value typed so far is carried over.
const rebuilds = typeof REBUILD !== 'undefined';
const rebuildBilling = () => {
  const old = document.querySelector('section[aria-label="Billing"]');
  const city = old.querySelector('#city').value;
  const copy = old.cloneNode(true);
  old.replaceWith(copy);
  copy.querySelector('#city').value = city;
  wireBilling();
};
// `grow=M`: a Display region whose buttons change the page's size, so a page
// can become too large to read whole because of an action, or small again.
const loadAll = document.getElementById('load-all');
if (loadAll) {
  loadAll.addEventListener('click', () => {
    ledger('grow', String(GROW));
    if (rebuilds) { body.replaceChildren(); addRows(1, GROW); rebuildBilling(); }
    else addRows(body.rows.length + 1, GROW);
  });
  document.getElementById('recent').addEventListener('click', () => {
    ledger('trim', '10');
    if (rebuilds) { const n = Math.min(10, body.rows.length); body.replaceChildren(); addRows(1, n); rebuildBilling(); }
    else while (body.rows.length > 10) body.lastElementChild.remove();
  });
}
// The small Billing form sits after the whole table: in a document too big to
// read at once it is the part a cut-off read would miss.
function wireBilling() {
  document.getElementById('save').addEventListener('click', () => {
    ledger('save', document.getElementById('city').value);
    document.getElementById('status').textContent = 'Saved';
  });
}
wireBilling();
"##;

/// `huge?rows=N` (default 1000, max 60000): a table of N orders, each with an
/// identically named Delete button, followed by a small Billing region (City,
/// Save, a status line). Used for S4a scale checks: large and incomplete
/// accessibility reads, cursors, duplicate names beyond cutoffs and a known
/// small scope in a huge document. Records `delete <k>` and `save <city>`.
/// With `remove=1` a deleted row also leaves the page.
///
/// `grow=M` (at most 60000) adds a Display region: `Load all` appends rows up
/// to M (records `grow <M>`), `Show recent` keeps the first 10 (records
/// `trim 10`). `twin=1` adds a second region labelled `Billing ` (trailing
/// space, which Chrome keeps in the raw accessible name), so a `Billing` scope
/// is ambiguous. Without these the page is unchanged.
///
/// `details=1` adds a closed `<details>` section after Billing (summary
/// `Older orders`, holding an `Include older orders` checkbox): on a page too
/// large to read whole its `<summary>` must still be a button (PR #17 review).
///
/// For the benchmark's large-page tasks: `rebuild=1` makes `Load all` and
/// `Show recent` re-render the rows and the Billing form as new elements (refs
/// read before go stale), and `result=` (as on `spa`) shows each recorded
/// action in a status line after the heading, such as `Order #4097 deleted`.
fn huge_page(query: &str, seed: u32) -> Result<String, PageError> {
    let rows = param_u32(query, "rows", 1000, 60_000)?;
    let grow = param_u32(query, "grow", 0, 60_000)?;
    let twin = param_u32(query, "twin", 0, 1)? == 1;
    let rebuild = param_u32(query, "rebuild", 0, 1)? == 1;
    let remove = param_u32(query, "remove", 0, 1)? == 1;
    // `busy=1`: a counter that changes every 30 ms, so the page never goes
    // quiet and every settle reaches its bound (pre-S6 settling tests).
    let busy = param_u32(query, "busy", 0, 1)? == 1;
    let details = param_u32(query, "details", 0, 1)? == 1;
    let result = ResultMode::from_query(query)?;
    let body = r##"<h1>Orders archive</h1>
<table aria-label="Orders"><tbody id="rows"></tbody></table>
<section aria-label="Billing">
<h2>Billing</h2>
<div class="field"><label for="city">City</label><input id="city" type="text" value="Leeds" autocomplete="off"></div>
<button type="button" id="save">Save</button>
<p role="status" id="status"></p>
</section>"##;
    let controls = if grow > 0 {
        "\n<section aria-label=\"Display\"><button type=\"button\" id=\"load-all\">Load all</button> <button type=\"button\" id=\"recent\">Show recent</button></section>"
    } else {
        ""
    };
    let twin = if twin { "\n<section aria-label=\"Billing \"><h2>Old billing</h2></section>" } else { "" };
    let ticker = if busy { "\n<p id=\"ticker\">0</p>" } else { "" };
    let details = if details {
        "\n<details><summary>Older orders</summary><label><input type=\"checkbox\" id=\"older\"> Include older orders</label></details>"
    } else {
        ""
    };
    let body = format!("{body}{controls}{twin}{ticker}{details}");
    let body = match result.status_html() {
        "" => body,
        status => body.replacen("</h1>\n", &format!("</h1>\n{status}\n"), 1),
    };
    // Each option adds its markup or script line only when set; without them the page
    // has the same elements and behaviour as before the options existed.
    let rebuild = if rebuild { "const REBUILD = true;\n" } else { "" };
    let remove = if remove { "const REMOVE = true;\n" } else { "" };
    let busy = if busy {
        "let ticks = 0;\nsetInterval(() => { document.getElementById('ticker').textContent = String(++ticks); }, 30);\n"
    } else {
        ""
    };
    let script = format!("const ROWS = {rows};\nconst GROW = {grow};\n{rebuild}{remove}{busy}{}", result.script(HUGE_JS));
    Ok(document("huge", "Orders archive", seed, HUGE_CSS, &body, &script))
}

fn cart_page(seed: u32) -> String {
    let flags = cart_flags(seed);
    let dialog = if flags.banner { consent_html(false) } else { String::new() };
    let (disabled, status) = if flags.in_stock { ("", "") } else { (" disabled", "Out of stock") };
    let body = format!(
        "<h1>Product</h1>\n<p>Blue Mug, 350 ml.</p>\n<div class=\"field\"><label for=\"size\">Size</label><select id=\"size\"><option value=\"S\">S</option><option value=\"M\">M</option><option value=\"L\">L</option></select></div>\n<button type=\"button\" id=\"add\"{disabled}>Add to cart</button>\n<p role=\"status\" id=\"status\">{status}</p>\n{dialog}"
    );
    let script = format!("const IN_STOCK = {};\n{CART_JS}{CONSENT_JS}", flags.in_stock);
    document("cart", "Product", seed, CART_CSS, &body, &script)
}

const TABLE_CSS: &str = r##"
table { border-collapse: collapse; }
th, td { border: 1px solid #ddd; padding: 4px 8px; text-align: left; }
"##;

fn table_page(seed: u32) -> String {
    let mut rows = String::new();
    for row in table_rows(seed) {
        let qty = row.qty.map_or_else(|| "n/a".to_string(), |q| q.to_string());
        let checked = if row.paid { " checked" } else { "" };
        let n = row.number;
        rows.push_str(&format!(
            "<tr><td>#{n}</td><td>{}</td><td>{qty}</td><td><a href=\"/s3/orders/{n}?ref=t\">View</a></td><td><input type=\"checkbox\" aria-label=\"Paid #{n}\"{checked}></td></tr>\n",
            esc(row.customer)
        ));
    }
    let body = format!(
        "<h1>Orders</h1>\n<table aria-label=\"Orders\">\n<thead><tr><th scope=\"col\">Order</th><th scope=\"col\">Customer</th><th scope=\"col\">Qty</th><th scope=\"col\">Link</th><th scope=\"col\">Paid</th></tr></thead>\n<tbody>\n{rows}</tbody>\n</table>"
    );
    document("table", "Orders", seed, TABLE_CSS, &body, "")
}

/// `tables`: the hard cases for reading tables (S13 review of the text view's
/// checkbox marks and of extraction). A hidden table whose row has the same
/// text as a visible one but the opposite checkbox state; a "Team" table with
/// a header row, two rows with an Active checkbox and a footer row of `th`
/// cells (Chrome makes those column headers too, yet the row is data); two
/// one-row tables with the identical line `Ann<TAB>`, one with an unchecked
/// box and one without; a block row `Cy` (unchecked) and an inline table's row
/// `Cy` (checked) whose text shares a line with "Note"; a "Contacts" table
/// with a two-row header group; and a "Prices" table with other columns. A
/// "Dues" table hides a checked box with `display:none`: in Eve's row it is
/// the only one, in Fay's it sits beside a visible unchecked one (PR #21
/// review: a hidden box is not the cell's state).
/// Static: the page records nothing.
fn tables_page(seed: u32) -> String {
    let body = r##"<h1>Tables</h1>
<div style="display:none"><table aria-label="Archive"><tr><td>Alice</td><td><input type="checkbox" aria-label="Alice archived" checked></td></tr></table></div>
<table aria-label="Team">
<thead><tr><th scope="col">Name</th><th scope="col">Active</th></tr></thead>
<tbody><tr><td>Alice</td><td><input type="checkbox" aria-label="Alice active"></td></tr><tr><td>Bob</td><td><input type="checkbox" aria-label="Bob active" checked></td></tr></tbody>
<tfoot><tr><th>Total</th><th>1</th></tr></tfoot>
</table>
<table aria-label="Notes"><tr><td>Ann</td><td></td></tr></table>
<table aria-label="Flags"><tr><td>Ann</td><td><input type="checkbox" aria-label="Ann flagged"></td></tr></table>
<table aria-label="People"><tr><td>Cy</td><td><input type="checkbox" aria-label="Cy invited"></td></tr></table>
<div>Note <table aria-label="Inline" style="display:inline-table"><tr><td>Cy</td><td><input type="checkbox" aria-label="Cy inline" checked></td></tr></table></div>
<table aria-label="Dues"><tr><td>Eve</td><td><input type="checkbox" aria-label="Eve dues" style="display:none" checked></td></tr><tr><td>Fay</td><td><input type="checkbox" aria-label="Fay old dues" style="display:none" checked><input type="checkbox" aria-label="Fay dues"></td></tr></table>
<table aria-label="Contacts">
<thead><tr><th scope="col">Name</th><th scope="colgroup" colspan="2">Contact</th></tr><tr><th scope="col">Who</th><th scope="col">Email</th><th scope="col">Phone</th></tr></thead>
<tbody><tr><td>Dee</td><td>dee@example.test</td><td>555</td></tr></tbody>
</table>
<table aria-label="Depots">
<thead><tr><th scope="col">Depot</th><th scope="col">Qty</th></tr></thead>
<tbody><tr><th scope="col" colspan="2">North</th></tr><tr><td>Leith</td><td>12</td></tr></tbody>
</table>
<table aria-label="Prices">
<thead><tr><th scope="col">Item</th><th scope="col">Price</th></tr></thead>
<tbody><tr><td>Mug</td><td>4</td></tr></tbody>
</table>"##;
    document("tables", "Tables", seed, TABLE_CSS, body, "")
}

const PLAIN_JS: &str = r##"
document.getElementById('supplier').addEventListener('submit', (ev) => {
  ev.preventDefault();
  setTimeout(() => { document.getElementById('problem').textContent = 'Tax code must have nine digits. Nothing was saved.'; }, 250);
});
document.getElementById('label').addEventListener('click', () => {
  ledger('label', 'leith');
  document.getElementById('made').textContent = 'Label ready. Tracking code QX-48213.';
});
"##;

/// `plain`: a page that answers in plain paragraphs, with no live region, role
/// or state change, as much of the web does (architecture review of S13). Save
/// supplier refuses with an error 250 ms later and records nothing; Create
/// label records `label leith` and shows a tracking code. Views of controls
/// hold neither sentence, so no answer may claim that the page showed nothing.
/// Its names are also the near misses of the missing-target tests.
fn plain_page(seed: u32) -> String {
    let body = r##"<h1>New supplier</h1>
<form id="supplier"><label>Name <input value="Aldgate Paper"></label> <label>Tax code <input value="77-1"></label>
<p id="problem"></p>
<button>Save supplier</button></form>
<section aria-label="Parcel"><button type="button" id="label">Create label</button> <button type="button">Print label 2</button>
<p id="made"></p></section>
<p>Terms were last changed on 3 May.</p>
<a href="/s3/tables">Review order</a>"##;
    document("plain", "New supplier", seed, "", body, PLAIN_JS)
}

/// Longest answer `/s3/hold` may take.
const MAX_LATE_MS: u32 = 6000;

/// `late`: controls that exist only once a request answers, `ms` later
/// (default 3000), with nothing else happening on the page meanwhile: longer
/// than Schlub's quiet period, so only the request in flight shows that
/// something is coming. "Pay now" records `pay late`; the Gamma heading gets
/// its own Edit (`edit heading`), beside the section's (`edit section`).
/// `data=N` (MiB, at most 24): the page first fetches a `data:` URL that long.
fn late_page(query: &str, seed: u32) -> Result<String, PageError> {
    let ms = param_u32(query, "ms", 3000, MAX_LATE_MS)?;
    let data = param_u32(query, "data", 0, 24)?;
    let body = r##"<h1>Checkout</h1>
<section><h2 id="gamma" aria-label="Gamma">Gamma</h2><p>Terms</p><button type="button" id="edit">Edit</button></section>"##;
    let script = format!(
        r##"
const add = (to, name, action, item) => {{
  const b = document.createElement('button');
  b.type = 'button';
  b.textContent = name;
  b.addEventListener('click', () => ledger(action, item));
  to.append(b);
}};
document.getElementById('edit').addEventListener('click', () => ledger('edit', 'section'));
if ({data}) fetch('data:text/plain,' + 'A'.repeat({data} * 1024 * 1024)).catch(() => {{}});
fetch('/s3/hold?ms={ms}').then(() => {{
  add(document.body, 'Pay now', 'pay', 'late');
  add(document.getElementById('gamma'), 'Edit', 'edit', 'heading');
}});
"##
    );
    Ok(document("late", "Checkout", seed, "", body, &script))
}

/// `loading`: a page that is shown while it still loads. It waits for a script
/// that the server takes `ms` (default 0) to answer, so for that long it is not
/// ready, however fast or slow the machine is. It is `Part one` without a wait
/// and `Part two` with one. `Next part` leads to the longest wait, and `Back`
/// goes back in history.
fn loading_page(query: &str, seed: u32) -> Result<String, PageError> {
    let ms = param_u32(query, "ms", 0, MAX_LATE_MS)?;
    let part = if ms == 0 { "one" } else { "two" };
    let body = format!(
        r##"<h1>Part {part}</h1>
<p><a href="/s3/loading?ms={MAX_LATE_MS}">Next part</a></p>
<button type="button" onclick="history.back()">Back</button>
<script src="/s3/hold?ms={ms}"></script>"##
    );
    Ok(document("loading", "Report", seed, "", &body, ""))
}

const STALE_JS: &str = r##"
const staleList = document.getElementById('items');
let staleData = [{ key: 'A', name: 'Item A' }, { key: 'B', name: 'Item B' }, { key: 'C', name: 'Item C' }];
function freshItem(d) {
  const li = document.createElement('li');
  li.dataset.key = d.key;
  const label = document.createElement('span');
  label.textContent = d.name;
  const like = document.createElement('button');
  like.type = 'button';
  like.textContent = 'Like';
  like.addEventListener('click', () => ledger('like', d.key));
  li.append(label, ' ', like);
  return li;
}
// Re-render replaces every node with a new one. Rename changes the text of the same node.
document.getElementById('rerender').addEventListener('click', () => {
  staleList.replaceChildren(...staleData.map(freshItem));
});
document.getElementById('rename').addEventListener('click', () => {
  const b = staleData.find((d) => d.key === 'B');
  b.name = 'Item B2';
  const label = staleList.querySelector('[data-key="B"] span');
  if (label) label.textContent = b.name;
});
staleList.replaceChildren(...staleData.map(freshItem));
"##;

fn stale_page(seed: u32) -> String {
    let body = r##"<h1>Items</h1>
<ul id="items" aria-label="Items"></ul>
<button type="button" id="rerender">Re-render</button>
<button type="button" id="rename">Rename B</button>"##;
    document("stale", "Items", seed, "", body, STALE_JS)
}

/// Focus behaviour log (tests: `pages_see_a_focused_foreground_tab`). The page
/// appends every window and element focus/blur it sees, in order, from its
/// first script on, plus `document.hasFocus()` at start. Report sends the whole
/// log as one ledger entry, so the recorded order is exactly the page's order
/// (separate ledger posts could arrive out of order). A person's foreground tab
/// starts focused, fires `focus` on `autofocus` and on every focus call when it
/// happens, and never fires a `window` focus event just because it is clicked.
const FOCUS_JS: &str = r##"
const log = ['start hasFocus=' + document.hasFocus()];
const who = (t) => t.id || t.tagName.toLowerCase();
window.addEventListener('focus', () => log.push('window focus'));
window.addEventListener('blur', () => log.push('window blur'));
for (const type of ['focus', 'blur']) {
  document.addEventListener(type, (e) => { if (e.target !== document) log.push(type + ' ' + who(e.target)); }, true);
}
document.getElementById('report').addEventListener('click', () => {
  log.push('click hasFocus=' + document.hasFocus() + ' visible=' + (document.visibilityState === 'visible'));
  ledger('report', JSON.stringify(log.splice(0)));
});
"##;

fn focus_page(seed: u32) -> String {
    let body = r##"<h1>Focus</h1>
<div class="field"><label for="auto">Auto</label> <input id="auto" autofocus></div>
<div class="field"><label for="first">First</label> <input id="first"></div>
<div class="field"><label for="second">Second</label> <input id="second"></div>
<button type="button" id="report">Report</button>"##;
    document("focus", "Focus", seed, "", body, FOCUS_JS)
}

fn nav_page(query: &str, seed: u32) -> Result<String, PageError> {
    // Any number outside 1..=3 is an unknown page, not a malformed request.
    let n = param_u32(query, "n", 1, u32::MAX)?;
    if !(1..=3).contains(&n) {
        return Err(PageError::NotFound);
    }
    let next = if n < 3 { format!("<a href=\"/s3/nav?n={}\">Next</a>", n + 1) } else { String::new() };
    let body = format!("<h1>Page {n}</h1>\n<p>Document {n} of 3.</p>\n{next}");
    Ok(document("nav", &format!("Page {n}"), seed, "", &body, ""))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mulberry32_matches_javascript_reference_values() {
        // Computed with node (v24) from the exact JS closure in PRELUDE_JS.
        let cases: [(u32, [f64; 3]); 4] = [
            (0, [0.26642920868471265, 0.0003297457005828619, 0.2232720274478197]),
            (1, [0.6270739405881613, 0.002735721180215478, 0.5274470399599522]),
            (5, [0.6897749109193683, 0.7727432732935995, 0.21976301027461886]),
            (4_294_967_295, [0.8964226141106337, 0.189478256739676, 0.7156526781618595]),
        ];
        for (seed, expected) in cases {
            let mut rng = Mulberry32::new(seed);
            for want in expected {
                assert_eq!(rng.next_f64(), want, "seed {seed}");
            }
        }
    }

    #[test]
    fn mulberry32_stays_in_unit_interval() {
        let mut rng = Mulberry32::new(123_456_789);
        for _ in 0..10_000 {
            let v = rng.next_f64();
            assert!((0.0..1.0).contains(&v));
        }
    }

    #[test]
    fn table_ground_truth_is_deterministic_per_seed_and_differs_across_seeds() {
        let a = table_rows(7);
        assert_eq!(a, table_rows(7));
        assert_eq!(a.len(), TABLE_ROWS);
        assert_ne!(a, table_rows(8));
        assert_eq!(a[0].number, 1001);
        assert_eq!(a[29].number, 1030);
        assert!(a.iter().any(|r| r.qty.is_none()), "some rows show n/a");
        assert!(a.iter().any(|r| r.qty.is_some()));
        assert!(table_rows(7).iter().any(|r| !r.customer.is_ascii()));
    }

    #[test]
    fn table_json_uses_absolute_hrefs_from_the_allowed_origin() {
        let json = table_json(3, "http://127.0.0.1:9999");
        assert_eq!(json[0].href, "http://127.0.0.1:9999/s3/orders/1001?ref=t");
        assert_eq!(json[0].order, "#1001");
    }

    #[test]
    fn cart_flags_follow_the_seed_formula() {
        assert_eq!(cart_flags(1), CartFlags { banner: true, in_stock: true });
        assert_eq!(cart_flags(2), CartFlags { banner: false, in_stock: true });
        assert_eq!(cart_flags(5), CartFlags { banner: true, in_stock: false });
        assert_eq!(cart_flags(10), CartFlags { banner: false, in_stock: false });
        assert_eq!(cart_flags(3), CartFlags { banner: true, in_stock: true });
    }

    #[test]
    fn dupes_order_is_a_permutation_and_varies_by_seed() {
        let mut sorted = dupes_order(4).to_vec();
        sorted.sort_unstable();
        assert_eq!(sorted, ["Alpha", "Beta", "Delta", "Epsilon", "Gamma", "Zeta"]);
        assert_ne!(dupes_order(1), dupes_order(2));
        assert_eq!(dupes_order(9), dupes_order(9));
    }

    #[test]
    fn ledger_parser_accepts_the_exact_shape() {
        let e = parse_ledger(br#"{"page":"list","action":"delete","item":"0007","seed":1}"#).expect("valid body");
        assert_eq!((e.page.as_str(), e.action.as_str(), e.item.as_str(), e.seed), ("list", "delete", "0007", 1));
        let absent = parse_ledger(br#"{"page":"overlay","action":"buy","seed":2}"#).expect("item may be absent");
        assert_eq!(absent.item, "");
        let null = parse_ledger(br#"{"page":"overlay","action":"buy","item":null,"seed":2}"#).expect("item may be null");
        assert_eq!(null.item, "");
    }

    #[test]
    fn ledger_parser_rejects_other_shapes() {
        let bad: [&[u8]; 9] = [
            b"not json",
            br#"{"action":"buy","seed":1}"#,
            br#"{"page":"list","seed":1}"#,
            br#"{"page":"list","action":"buy"}"#,
            br#"{"page":"list","action":"buy","seed":"1"}"#,
            br#"{"page":"list","action":"buy","seed":-1}"#,
            br#"{"page":"list","action":"buy","seed":1,"extra":true}"#,
            br#"{"page":"list","action":"buy","item":7,"seed":1}"#,
            br#"{"page":"","action":"buy","seed":1}"#,
        ];
        for body in bad {
            assert!(parse_ledger(body).is_err(), "should reject {}", String::from_utf8_lossy(body));
        }
    }

    #[test]
    fn poll_delay_is_seeded_and_within_200_to_500_ms() {
        for seed in [0, 1, 2, 77, u32::MAX] {
            for v in 0..POLL_VERSIONS {
                let d = poll_delay(seed, v);
                assert!((200..=500).contains(&(d.as_millis() as u64)), "seed {seed} v {v}: {d:?}");
                assert_eq!(d, poll_delay(seed, v));
            }
        }
    }

    #[test]
    fn every_page_renders_with_the_shared_shell() {
        let names = [
            "list",
            "dupes",
            "overlay",
            "scroll",
            "shift",
            "controlled",
            "unicode",
            "poll",
            "spa",
            "spa/orders",
            "spa/settings",
            "shadow",
            "drag",
            "keys",
            "forms",
            "cart",
            "table",
            "tables",
            "plain",
            "late",
            "stale",
            "nav",
            "settle",
            "focus",
            "protected",
            "huge",
            "findedge",
        ];
        let queries = ["seed=3", "seed=3&mutate=1", "seed=3&banner=now", "seed=3&n=2", "seed=3"];
        for name in names {
            let query = queries.iter().find(|q| page_html(name, q).is_ok()).expect("some query renders");
            let html = page_html(name, query).expect("renders");
            assert!(html.starts_with("<!doctype html>\n<html lang=\"en\">"), "{name}");
            assert!(html.contains("<meta charset=\"utf-8\">"), "{name}");
            assert!(html.contains("<meta name=\"seed\" content=\"3\">"), "{name}");
            assert!(html.contains("<link rel=\"icon\" href=\"data:,\">"), "{name}");
            assert!(html.contains("<title>"), "{name}");
            assert!(!html.contains("http"), "{name} must not reference any absolute URL");
            assert!(!html.contains("Math.random"), "{name}");
            assert!(!html.contains("console."), "{name}");
        }
    }

    #[test]
    fn page_requests_are_validated() {
        assert_eq!(page_html("nope", "seed=1").unwrap_err(), PageError::NotFound);
        assert_eq!(page_html("list", "seed=abc").unwrap_err(), PageError::BadRequest);
        assert_eq!(page_html("list", "mutate=2").unwrap_err(), PageError::BadRequest);
        assert_eq!(page_html("overlay", "banner=soon").unwrap_err(), PageError::BadRequest);
        assert_eq!(page_html("nav", "n=4").unwrap_err(), PageError::NotFound);
        assert!(page_html("nav", "n=3").unwrap().contains("Page 3"));
        assert!(!page_html("nav", "n=3").unwrap().contains("Next"));
        assert!(page_html("huge", "rows=60000").unwrap().contains("const ROWS = 60000;"));
        assert_eq!(page_html("huge", "rows=60001").unwrap_err(), PageError::BadRequest);
        assert!(!page_html("huge", "rows=5").unwrap().contains("Load all"));
        assert!(page_html("huge", "rows=5&grow=9").unwrap().contains("Load all"));
        assert_eq!(page_html("huge", "grow=60001").unwrap_err(), PageError::BadRequest);
        assert!(page_html("huge", "rows=5&twin=1").unwrap().contains("aria-label=\"Billing \""));
        assert_eq!(page_html("huge", "twin=2").unwrap_err(), PageError::BadRequest);
        // Benchmark options: opt-in, validated, and absent from the plain page.
        let plain = page_html("huge", "rows=5&grow=9").unwrap();
        assert!(!plain.contains("const REBUILD") && !plain.contains("id=\"result\"") && !plain.contains("const RESULT "));
        assert!(page_html("huge", "rows=5&grow=9&rebuild=1").unwrap().contains("const REBUILD = true;"));
        assert_eq!(page_html("huge", "rebuild=2").unwrap_err(), PageError::BadRequest);
        assert!(page_html("huge", "rows=1000&busy=1").unwrap().contains("setInterval"));
        assert!(!page_html("huge", "rows=1000").unwrap().contains("ticker"));
        assert_eq!(page_html("huge", "busy=2").unwrap_err(), PageError::BadRequest);
        let visible = page_html("huge", "rows=5&result=visible").unwrap();
        assert!(visible.contains("<h1>Orders archive</h1>\n<p role=\"status\" id=\"result\"></p>"), "status line after the heading");
        assert!(visible.contains("const RESULT = \"visible\";"));
        assert_eq!(page_html("huge", "result=loud").unwrap_err(), PageError::BadRequest);
    }

    #[test]
    fn protected_scrollers_are_opt_in() {
        let original = page_html("protected", "seed=2").unwrap();
        assert!(!original.contains("Box 1"));
        assert_eq!(page_html("protected", "seed=2&scrollers=0").unwrap(), original);
        let v = page_html("protected", "seed=2&scrollers=20").unwrap();
        assert!(v.contains("Box 20") && !v.contains("Box 21"));
        assert!(v.find("Box 20").unwrap() < v.find("MARKER-PW-1").unwrap(), "containers come before the fields");
        assert_eq!(page_html("protected", "scrollers=41").unwrap_err(), PageError::BadRequest);
    }

    #[test]
    fn result_variants_leave_the_original_pages_unchanged() {
        for name in ["scroll", "spa/orders", "dupes"] {
            let original = page_html(name, "seed=2").unwrap();
            assert_eq!(page_html(name, "seed=2&result=silent").unwrap(), original, "{name}");
            assert!(!original.contains("RESULT") && !original.contains("id=\"result\""), "{name}");
            for mode in ["visible", "delayed", "noop"] {
                let v = page_html(name, &format!("seed=2&result={mode}")).unwrap();
                assert!(v.contains(&format!("const RESULT = \"{mode}\";")), "{name} {mode}");
                assert!(v.contains("<p role=\"status\" id=\"result\"></p>"), "{name} {mode}");
            }
            assert_eq!(page_html(name, "seed=2&result=loud").unwrap_err(), PageError::BadRequest);
        }
    }

    #[test]
    fn cart_page_matches_the_json_flags() {
        // Seed 5 is odd (banner) and divisible by five (out of stock).
        let odd_out_of_stock = page_html("cart", "seed=5").unwrap();
        assert!(odd_out_of_stock.contains("aria-label=\"Cookie consent\""));
        assert!(odd_out_of_stock.contains("Out of stock"));
        assert!(odd_out_of_stock.contains("id=\"add\" disabled"));
        // Seed 2 is even (no banner) and in stock.
        let plain = page_html("cart", "seed=2").unwrap();
        assert!(!plain.contains("Cookie consent"));
        assert!(!plain.contains("Out of stock"));
        assert!(plain.contains("id=\"add\">"), "Add to cart starts enabled-by-script, not disabled");
    }

    #[test]
    fn table_page_html_and_json_share_one_source() {
        let html = page_html("table", "seed=9").unwrap();
        for row in table_rows(9) {
            assert!(html.contains(&format!("aria-label=\"Paid #{}\"", row.number)));
            assert!(html.contains(&esc(row.customer)));
        }
    }

    #[test]
    fn escaping_covers_metacharacters() {
        assert_eq!(esc("<a href=\"x\">'&'</a>"), "&lt;a href=&quot;x&quot;&gt;&#39;&amp;&#39;&lt;/a&gt;");
    }

    /// Send one raw HTTP/1.1 request to the allowed origin and return the whole response.
    async fn raw_request(fixture: &Fixture, request: &str) -> String {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let mut stream = tokio::net::TcpStream::connect(("127.0.0.1", fixture.allowed_port())).await.expect("connect");
        stream.write_all(request.as_bytes()).await.expect("write");
        let mut buf = Vec::new();
        stream.read_to_end(&mut buf).await.expect("read");
        String::from_utf8_lossy(&buf).into_owned()
    }

    fn post_ledger(body: &str) -> String {
        format!("POST /s3/ledger HTTP/1.1\r\nHost: t\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}", body.len())
    }

    #[tokio::test]
    async fn server_routes_s3_requests_and_records_the_ledger() {
        let fixture = Fixture::start().await.expect("fixture starts");
        assert!(fixture.s3_url("list?seed=1").starts_with(&format!("{}/s3/list?seed=1", fixture.allowed_origin())));

        // A valid entry is appended and answered with 204 and no body.
        let ok = raw_request(&fixture, &post_ledger(r#"{"page":"overlay","action":"buy","item":"blue-mug","seed":2}"#)).await;
        assert!(ok.starts_with("HTTP/1.1 204 No Content\r\n"), "{ok}");
        assert!(ok.ends_with("\r\n\r\n"), "204 must have no body: {ok:?}");
        assert!(!ok.to_ascii_lowercase().contains("content-length"), "204 must not carry Content-Length");
        // A missing item is stored as an empty string.
        let no_item = raw_request(&fixture, &post_ledger(r#"{"page":"overlay","action":"consent","seed":2}"#)).await;
        assert!(no_item.starts_with("HTTP/1.1 204"), "{no_item}");
        // A malformed body is refused and not recorded.
        let bad = raw_request(&fixture, &post_ledger(r#"{"page":"overlay","action":"buy","seed":"2"}"#)).await;
        assert!(bad.starts_with("HTTP/1.1 400"), "{bad}");

        let state = fixture.snapshot();
        assert_eq!(state.s3.len(), 2);
        assert_eq!((state.s3[0].page.as_str(), state.s3[0].action.as_str(), state.s3[0].item.as_str()), ("overlay", "buy", "blue-mug"));
        assert_eq!(state.s3[0].seed, 2);
        assert_eq!(state.s3[1].item, "");
        assert_eq!(state.denied_arrivals, 0, "S3 traffic never reaches the denied origin");

        // Poll: version 5 and above answers at once; earlier versions are held and advance by one.
        let done = raw_request(&fixture, "GET /s3/poll?seed=1&v=5 HTTP/1.1\r\nHost: t\r\n\r\n").await;
        assert!(done.ends_with(r#"{"version":5}"#), "{done}");
        let started = std::time::Instant::now();
        let step = raw_request(&fixture, "GET /s3/poll?seed=1&v=4 HTTP/1.1\r\nHost: t\r\n\r\n").await;
        assert!(step.ends_with(r#"{"version":5}"#), "{step}");
        assert!(started.elapsed() >= Duration::from_millis(200), "a poll below version 5 is held");

        // Ground truth JSON and page shell.
        let cart = raw_request(&fixture, "GET /s3/cart.json?seed=5 HTTP/1.1\r\nHost: t\r\n\r\n").await;
        assert!(cart.ends_with(r#"{"banner":true,"inStock":false}"#), "{cart}");
        let table = raw_request(&fixture, "GET /s3/table.json?seed=1 HTTP/1.1\r\nHost: t\r\n\r\n").await;
        assert!(table.contains(&format!("{}/s3/orders/1001?ref=t", fixture.allowed_origin())), "{table}");
        let page = raw_request(&fixture, "GET /s3/spa/orders?seed=1 HTTP/1.1\r\nHost: t\r\n\r\n").await;
        assert!(page.starts_with("HTTP/1.1 200 OK"), "{page}");
        assert!(page.contains("const PAGE = \"spa\";"), "spa route serves the shared page: {page}");

        // Unknown pages and malformed parameters.
        let unknown = raw_request(&fixture, "GET /s3/missing HTTP/1.1\r\nHost: t\r\n\r\n").await;
        assert!(unknown.starts_with("HTTP/1.1 404"), "{unknown}");
        let malformed = raw_request(&fixture, "GET /s3/list?seed=x HTTP/1.1\r\nHost: t\r\n\r\n").await;
        assert!(malformed.starts_with("HTTP/1.1 400"), "{malformed}");

        // Reset clears the S3 ledger with everything else.
        fixture.reset();
        assert!(fixture.snapshot().s3.is_empty());
    }
}

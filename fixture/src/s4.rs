//! S4b fixture pages: tabs, popups, dialogs, history, slow loads, frames and
//! a service worker.
//!
//! Served under `/s4/` on both allowed listeners: the main site
//! (`http://127.0.0.1:<port>`) and the second site (`http://127.0.0.2:<port>`).
//! The two are different *sites* (ports do not count), so a frame or
//! navigation between them runs in another renderer process: the
//! out-of-process frame and process-swap cases.
//!
//! Every user-caused effect is posted to the shared server-side ledger
//! (`POST /s3/ledger`) with the page's name, so tests grade against the server,
//! never against what Schlub reports. The tab pages also post each focus,
//! blur and visibility change they see, with an absolute timestamp, from
//! their first script on: the independently recorded event sequence that the
//! S4b transition tests compare with the headed reference
//! (experiments/tabs-probe/results.txt).
//!
//! Posts use `mode: 'no-cors'` with a plain-text body, a request every frame
//! may make (a sandboxed frame has an opaque origin, so a JSON post would need
//! a preflight this tiny server does not answer).

use std::io;
use std::time::Duration;

use tokio::io::AsyncWriteExt;
use tokio::net::TcpStream;
use tokio::sync::watch;

use crate::server::{Ctx, Fixture, Request, query_param, respond};

impl Fixture {
    /// URL of an S4b page on the main site, e.g. `s4_url("tabs?name=a")`.
    pub fn s4_url(&self, path_and_query: &str) -> String {
        format!("{}/s4/{}", self.allowed_origin(), path_and_query)
    }

    /// The same page on the second site (another site, another process).
    pub fn s4_second_url(&self, path_and_query: &str) -> String {
        format!("{}/s4/{}", self.second_origin(), path_and_query)
    }
}

/// How long `/s4/slow` holds the rest of its page back.
const SLOW_FOR: Duration = Duration::from_secs(30);

/// Names are short words so they can go into URLs and ledger items unescaped.
fn name_param(query: &str, default: &str) -> Option<String> {
    let n = query_param(query, "name").unwrap_or(default);
    (!n.is_empty() && n.len() <= 24 && n.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')).then(|| n.to_string())
}

pub(crate) async fn serve(stream: &mut TcpStream, req: &Request, ctx: &Ctx, shutdown: &mut watch::Receiver<bool>) -> io::Result<()> {
    let query = req.query.as_str();
    let page = &req.path["/s4/".len()..];
    let html = match page {
        "tabs" => name_param(query, "t").map(|n| tabs_page(&n)),
        "dialogs" => Some(dialogs_page()),
        "history" => query_param(query, "n").and_then(|n| n.parse::<u32>().ok()).filter(|n| (1..=3).contains(n)).map(history_page),
        "frames" => Some(frames_page(&ctx.second_origin, &ctx.allowed_origin, FramesVariant::of(query))),
        "late-frame" => Some(shell(
            "Late frame",
            &format!("<h1>Late frame</h1>\n<iframe title=\"Checkout\" src=\"{}/s3/late\"></iframe>", ctx.second_origin),
            "",
        )),
        "drag" => Some(drag_page(query_param(query, "from"), query_param(query, "leave"), &ctx.second_origin)),
        "drag-part" => {
            Some(drag_part(query_param(query, "item") == Some("1"), query_param(query, "leave") == Some("1"), &ctx.allowed_origin))
        }
        "frame" => name_param(query, "f").map(|n| frame_page(&n, FrameVariant::of(query))),
        "pickers" => Some(pickers_page()),
        "slow" => return slow_page(stream, shutdown, query_param(query, "close") == Some("1")).await,
        "tone.wav" => return respond(stream, "200 OK", "audio/wav", "", &tone_wav()).await,
        "worker" => Some(worker_page()),
        "sw.js" => return respond(stream, "200 OK", "text/javascript", "", worker_script(&ctx.allowed_origin).as_bytes()).await,
        _ => None,
    };
    match html {
        // History pages may be kept by the back/forward cache: no `no-store`.
        Some(h) if page == "history" => respond_cacheable(stream, h.as_bytes()).await,
        Some(h) => respond(stream, "200 OK", "text/html; charset=utf-8", "", h.as_bytes()).await,
        None => respond(stream, "404 Not Found", "text/plain", "", b"not found").await,
    }
}

async fn respond_cacheable(stream: &mut TcpStream, body: &[u8]) -> io::Result<()> {
    let head = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nCache-Control: private, max-age=0\r\nConnection: close\r\n\r\n",
        body.len()
    );
    stream.write_all(head.as_bytes()).await?;
    stream.write_all(body).await?;
    stream.flush().await
}

/// A page that starts rendering and then holds the rest back, so its `load`
/// never comes until `navigate stop` (or the fixture's shutdown) ends it.
async fn slow_page(stream: &mut TcpStream, shutdown: &mut watch::Receiver<bool>, close: bool) -> io::Result<()> {
    stream
        .write_all(b"HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n")
        .await?;
    stream.write_all(b"<!doctype html><html lang=\"en\"><head><title>Slow</title></head><body><h1>Slow page</h1><p>Loading the rest\xe2\x80\xa6</p>\n").await?;
    if close {
        // `close=1`: the tab closes itself while the page is still loading
        // (only a window a script opened may).
        stream.write_all(b"<script>setTimeout(() => window.close(), 300);</script>\n").await?;
    }
    stream.flush().await?;
    tokio::select! {
        _ = tokio::time::sleep(SLOW_FOR) => {}
        _ = shutdown.changed() => return Ok(()),
    }
    stream.write_all(b"<p>Done.</p></body></html>\n").await?;
    stream.flush().await
}

/// Shared script: `post(action, item)` to the ledger, and `T()` an absolute
/// time in milliseconds that orders events across tabs.
const POST_JS: &str = r#"
const T = () => (performance.timeOrigin + performance.now()).toFixed(1);
function post(page, action, item) {
  return fetch('/s3/ledger', { method: 'POST', mode: 'no-cors', keepalive: true, body: JSON.stringify({ page, action, item: String(item), seed: 1 }) }).catch(() => {});
}
"#;

fn shell(title: &str, body: &str, script: &str) -> String {
    format!(
        "<!doctype html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n<title>{title}</title>\n<link rel=\"icon\" href=\"data:,\">\n<style>body{{font:16px/1.4 system-ui,sans-serif;margin:16px}} iframe{{width:420px;height:160px;border:1px solid #888;display:block;margin:8px 0}}</style>\n</head>\n<body>\n{body}\n<script>\n{POST_JS}{script}\n</script>\n</body>\n</html>\n"
    )
}

/// Every page of the `drag` group takes drops anywhere and records each one as
/// `dropped` with the page's name. Starting to drag `Parcel` records `dragstart`.
fn drag_script(page: &str, leave: &str) -> String {
    format!(
        r#"
for (const type of ['dragenter', 'dragover']) document.addEventListener(type, (e) => e.preventDefault());
document.addEventListener('drop', (e) => {{ e.preventDefault(); post('{page}', 'dropped', ''); }});
document.getElementById('parcel')?.addEventListener('dragstart', (e) => {{
  e.dataTransfer.setData('text/plain', 'parcel');
  post('{page}', 'dragstart', '');
  {leave}
}});
"#
    )
}

const PARCEL: &str = r#"<button type="button" id="parcel" draggable="true">Parcel</button>"#;
const SHELF: &str = r#"<button type="button">Shelf</button>"#;

/// `/s4/drag`: `Parcel` on the page and `Shelf` in a frame from the second
/// site, or with `from=frame` the other way round. With `leave=1` the frame
/// goes to another page as the drag starts.
/// With the parcel on the page, the page is then busy for 1 s, so the frame's
/// new page is there before the drag can go on.
fn drag_page(from: Option<&str>, leave: Option<&str>, second: &str) -> String {
    let in_frame = from == Some("frame");
    let leaving = leave == Some("1");
    let here = if in_frame { SHELF } else { PARCEL };
    let src = format!("{second}/s4/drag-part?item={}&amp;leave={}", u8::from(in_frame), u8::from(leaving));
    let go = if leaving && !in_frame {
        format!(
            "document.querySelector('iframe').src = '{second}/s4/drag-part?item=0'; const end = performance.now() + 1000; while (performance.now() < end) {{}}"
        )
    } else {
        String::new()
    };
    shell("Drag", &format!("<h1>Drag</h1>\n{here}\n<iframe title=\"Part\" src=\"{src}\"></iframe>"), &drag_script("top", &go))
}

/// The framed half of [`drag_page`]. A parcel that leaves goes to a page of the
/// main site: another process, so the frame's own browser session ends. The
/// server takes 1.5 s to send it, so that the pointer has arrived by then:
/// Chrome never answers a mouse move whose frame goes away under it, and the
/// drag would end at its deadline, before the part under test.
fn drag_part(item: bool, leave: bool, main: &str) -> String {
    let go = if leave { format!("location.href = '{main}/s3/hold?ms=1500&page=1';") } else { String::new() };
    shell("Part", if item { PARCEL } else { SHELF }, &drag_script("part", &go))
}

/// `/s4/tabs?name=N`: a tab that logs every focus change it sees and can open
/// a popup window, a new tab (with and without an opener), close itself and
/// focus its opener. Save records `N:<note>` so a misrouted input shows up as
/// the wrong name in the ledger. With `close=1` the page closes itself from
/// its first script (only a script-opened window may). "Focus me soon" calls
/// `window.focus()` from a timer once the tab has gone to the background.
fn tabs_page(name: &str) -> String {
    let body = format!(
        r#"<h1>Tab {name}</h1>
<label>Note <input id="note" autofocus></label>
<button type="button" id="save">Save</button>
<button type="button" id="popup">Open popup</button>
<button type="button" id="closing">Open closing popup</button>
<a id="newtab" href="/s4/tabs?name={name}-t" target="_blank">Open tab</a>
<a id="noopener" href="/s4/tabs?name={name}-n" target="_blank" rel="noopener">Open without opener</a>
<button type="button" id="close">Close this tab</button>
<button type="button" id="focusopener">Focus opener</button>
<button type="button" id="focussoon">Focus me soon</button>
<button type="button" id="popalert">Open popup and alert</button>
<button type="button" id="alertsoon">Alert soon</button>
<p role="status" id="status"></p>"#
    );
    let script = format!(
        r#"
const NAME = {name:?};
// `<page time> <per-page sequence> <name> <event>`: the time orders events
// across tabs, the sequence orders this page's own (times can tie).
let SEQ = 0;
const log = (e) => post('tabs', 'focus', T() + ' ' + (++SEQ) + ' ' + NAME + ' ' + e);
log('script hasFocus=' + document.hasFocus() + ' vis=' + document.visibilityState + ' opener=' + (window.opener ? 'yes' : 'no'));
window.addEventListener('focus', () => log('window focus'));
window.addEventListener('blur', () => log('window blur'));
document.addEventListener('visibilitychange', () => log('visibility ' + document.visibilityState));
document.addEventListener('focusin', (e) => log('focusin ' + (e.target.id || e.target.tagName)), true);
document.addEventListener('focusout', (e) => log('focusout ' + (e.target.id || e.target.tagName)), true);
document.getElementById('save').addEventListener('click', () => {{
  post('tabs', 'save', NAME + ':' + document.getElementById('note').value);
  document.getElementById('status').textContent = 'Saved ' + NAME;
}});
document.getElementById('popup').addEventListener('click', () => {{ window.open('/s4/tabs?name=' + NAME + '-p', 'p_' + NAME, 'popup,width=500,height=400'); }});
// A popup that closes itself from its first script: the switch to it races its close.
document.getElementById('closing').addEventListener('click', () => {{ window.open('/s4/tabs?name=' + NAME + '-c&close=1', 'c_' + NAME, 'popup,width=500,height=400'); }});
if (new URLSearchParams(location.search).get('close') === '1') {{ log('closing'); window.close(); }}
document.getElementById('close').addEventListener('click', () => window.close());
// Opens a popup, then an alert in this (now background) tab: the switch to
// the popup cannot read this tab while its dialog is open.
document.getElementById('popalert').addEventListener('click', () => {{
  window.open('/s4/tabs?name=' + NAME + '-a', 'a_' + NAME, 'popup,width=500,height=400');
  alert('Popup opened');
  post('tabs', 'popalert', NAME);
}});
// An alert from a timer, 200 ms after the click has been answered: it pauses
// this tab while it is in front, or while the agent is switching away from it.
document.getElementById('alertsoon').addEventListener('click', () => {{ setTimeout(() => {{ alert('Reminder'); log('alert closed'); }}, 200); }});
document.getElementById('focusopener').addEventListener('click', () => {{ if (window.opener) window.opener.focus(); }});
// A page that tries to take the focus back later, from a timer (no input),
// once it is in the background: asking while still in front would prove
// nothing (and could race a slow switch away).
document.getElementById('focussoon').addEventListener('click', () => {{
  const ask = () => setTimeout(() => {{ log('asks focus ' + document.visibilityState); window.focus(); }}, 400);
  if (document.visibilityState === 'hidden') ask();
  else document.addEventListener('visibilitychange', ask, {{ once: true }});
}});
"#
    );
    shell(&format!("Tab {name}"), &body, &script)
}

/// `/s4/dialogs`: each kind of JavaScript dialog, two in a row, one opened by
/// a timer (no input), and a leave-page guard. Every answer the page receives
/// is recorded.
fn dialogs_page() -> String {
    let body = r#"<h1>Dialogs</h1>
<button type="button" id="alert">Notify</button>
<button type="button" id="confirm">Delete draft</button>
<button type="button" id="prompt">Rename</button>
<button type="button" id="twice">Two questions</button>
<button type="button" id="later">Remind me</button>
<label><input type="checkbox" id="guard"> Unsaved changes</label>
<a id="away" href="/s4/tabs?name=away">Leave</a>
<p role="status" id="status"></p>"#;
    let script = r#"
const status = (t) => { document.getElementById('status').textContent = t; };
document.getElementById('alert').addEventListener('click', () => { alert('Draft saved'); post('dialogs', 'alert', 'closed'); status('Notified'); });
document.getElementById('confirm').addEventListener('click', () => { const ok = confirm('Delete the draft?'); post('dialogs', 'confirm', ok ? 'yes' : 'no'); status(ok ? 'Deleted' : 'Kept'); });
document.getElementById('prompt').addEventListener('click', () => { const v = prompt('New name?', 'Draft'); post('dialogs', 'prompt', v === null ? '(cancelled)' : v); status(v === null ? 'Not renamed' : 'Renamed to ' + v); });
document.getElementById('twice').addEventListener('click', () => { alert('First question'); const ok = confirm('Second question?'); post('dialogs', 'twice', ok ? 'yes' : 'no'); status('Answered'); });
document.getElementById('later').addEventListener('click', () => { setTimeout(() => { alert('Reminder'); post('dialogs', 'later', 'closed'); }, 300); status('Reminder set'); });
const guard = (e) => { e.preventDefault(); e.returnValue = ''; };
document.getElementById('guard').addEventListener('change', (e) => {
  if (e.target.checked) window.addEventListener('beforeunload', guard); else window.removeEventListener('beforeunload', guard);
});
window.addEventListener('pagehide', () => post('dialogs', 'left', 'yes'));
"#;
    shell("Dialogs", body, script)
}

/// `/s4/history?n=K` (K = 1..3): a draft field, a link to the next page and a
/// same-document step. Cacheable, so going back may restore it from the
/// back/forward cache; `pageshow` records whether it did.
fn history_page(n: u32) -> String {
    let next = if n < 3 { format!("<a id=\"next\" href=\"/s4/history?n={}\">Next</a>", n + 1) } else { String::new() };
    let body = format!(
        r#"<h1>History {n}</h1>
<label>Draft <input id="draft"></label>
{next}
<button type="button" id="step">Next step</button>
<p role="status" id="status">Step 0</p>"#
    );
    let script = format!(
        r#"
const N = {n};
let step = 0;
window.addEventListener('pageshow', (e) => post('history', 'show', N + (e.persisted ? ' restored' : ' loaded')));
document.getElementById('step').addEventListener('click', () => {{ step += 1; history.pushState({{ step }}, '', '?n=' + N + '&step=' + step); document.getElementById('status').textContent = 'Step ' + step; }});
window.addEventListener('popstate', (e) => {{ step = (e.state && e.state.step) || 0; document.getElementById('status').textContent = 'Step ' + step; }});
"#
    );
    shell(&format!("History {n}"), &body, &script)
}

/// Variants of `/s4/frames`, from its query.
#[derive(Debug, Clone, Copy, Default)]
struct FramesVariant {
    /// `blocked=1`: a further frame from a site no session grants.
    blocked: bool,
    /// `trap=1`: the Billing and Shipping frames get a "Trap" button.
    trap: bool,
    /// `churn=1`: a further frame ("Ticker") that reloads itself continually.
    churn: bool,
    /// `wide=1`: the Shipping frame scrolls and has a small "Far" button at
    /// its right edge, next to its scrollbar.
    wide: bool,
    /// `late=1`: the page's own "Save" button appears 300 ms after load
    /// (every frame already has one).
    late: bool,
}

impl FramesVariant {
    fn of(query: &str) -> Self {
        let on = |k| query_param(query, k) == Some("1");
        FramesVariant { blocked: on("blocked"), trap: on("trap"), churn: on("churn"), wide: on("wide"), late: on("late") }
    }
}

/// Variants of `/s4/frame`, from its query.
#[derive(Debug, Clone, Copy, Default)]
struct FrameVariant {
    nest: bool,
    trap: bool,
    churn: bool,
    wide: bool,
}

impl FrameVariant {
    fn of(query: &str) -> Self {
        let on = |k| query_param(query, k) == Some("1");
        FrameVariant { nest: on("nest"), trap: on("trap"), churn: on("churn"), wide: on("wide") }
    }
}

/// `/s4/frames`: frames that each hold the same "Name" field and "Save"
/// button: a same-site frame, a cross-site frame (another process), a
/// sandboxed frame (opaque origin, also another process in Chrome 159) and a
/// frame nested in a frame. "Swap shipping" moves the cross-site frame to
/// the main site and back, which moves it between processes. "Cover frames"
/// lays a dialog over the whole page (frames included) until "Close cover".
/// See [`FramesVariant`] for the query switches.
fn frames_page(second: &str, main: &str, v: FramesVariant) -> String {
    let extra = match (v.trap, v.wide) {
        (true, true) => "&trap=1&wide=1",
        (true, false) => "&trap=1",
        (false, true) => "&wide=1",
        (false, false) => "",
    };
    let billing_extra = if v.trap { "&trap=1" } else { "" };
    let late = v.late;
    let ticker = if v.churn { "\n<iframe title=\"Ticker\" src=\"/s4/frame?name=ticker&churn=1\"></iframe>" } else { "" };
    let elsewhere = if v.blocked {
        // Same port, an address no test grants (127.0.0.3).
        let port = main.rsplit(':').next().unwrap_or("9");
        format!("\n<iframe title=\"Elsewhere\" src=\"http://127.0.0.3:{port}/s4/frame?name=elsewhere\"></iframe>")
    } else {
        String::new()
    };
    let body = format!(
        r#"<h1>Frames</h1>
<iframe title="Billing" src="/s4/frame?name=billing{billing_extra}"></iframe>
<iframe id="shipping" title="Shipping" src="{second}/s4/frame?name=shipping{extra}"></iframe>
<iframe title="Sandboxed" sandbox="allow-scripts" src="/s4/frame?name=sandboxed"></iframe>
<iframe title="Outer" src="/s4/frame?name=outer&nest=1"></iframe>{elsewhere}{ticker}
<button type="button" id="swap">Swap shipping</button>
<button type="button" id="cover">Cover frames</button>
<p role="status" id="status">Shipping on the second site</p>"#
    );
    let script = format!(
        r#"
const SECOND = {second:?}, MAIN = {main:?}, EXTRA = {extra:?};
let away = true;
if ({late}) setTimeout(() => {{
  const b = document.createElement('button');
  b.type = 'button';
  b.textContent = 'Save';
  b.addEventListener('click', () => post('frames', 'topsave', 'page'));
  document.body.prepend(b);
}}, 300);
document.getElementById('swap').addEventListener('click', () => {{
  away = !away;
  post('frames', 'swap', away ? 'second' : 'main');
  document.getElementById('shipping').src = (away ? SECOND : MAIN) + '/s4/frame?name=shipping' + EXTRA;
  document.getElementById('status').textContent = away ? 'Shipping on the second site' : 'Shipping on the main site';
}});
document.getElementById('cover').addEventListener('click', () => {{
  const d = document.createElement('div');
  d.setAttribute('role', 'dialog');
  d.setAttribute('aria-label', 'Cover');
  d.style.cssText = 'position:fixed;inset:0;background:rgba(0,0,0,.2)';
  const b = document.createElement('button');
  b.type = 'button';
  b.textContent = 'Close cover';
  b.addEventListener('click', () => d.remove());
  d.append(b);
  document.body.append(d);
}});
"#
    );
    shell("Frames", &body, &script)
}

/// `/s4/frame?name=F[&nest=1][&trap=1][&churn=1][&wide=1]`: the frame
/// content. Save records `F:<name>`; Check opens an alert from the frame.
/// - `trap=1`: "Trap" lays a cover over itself when the pointer first moves
///   onto it, so a press aimed at it lands on the cover ("Covered"); either
///   one records what it received.
/// - `churn=1`: the page reloads itself every 60 ms (a new document each time).
/// - `wide=1`: the page is taller than the frame (a scrollbar) and has a
///   small "Far" button at its right edge.
fn frame_page(name: &str, v: FrameVariant) -> String {
    let inner = if v.nest { "<iframe title=\"Inner\" src=\"/s4/frame?name=inner\"></iframe>" } else { "" };
    let trap = if v.trap { "\n<button type=\"button\" id=\"trap\">Trap</button>" } else { "" };
    let wide = if v.wide {
        "\n<button type=\"button\" id=\"far\" aria-label=\"Far\" style=\"position:absolute;right:0;top:8px;width:14px;height:14px;padding:0;border:0;background:#36c\"></button>\n<div style=\"height:900px\"></div>"
    } else {
        ""
    };
    let body = format!(
        r#"<h2>{name}</h2>
<label>Name <input id="n"></label>
<button type="button" id="save">Save</button>
<button type="button" id="check">Check</button>{trap}
<p role="status" id="status"></p>
{inner}{wide}"#
    );
    let (trap_js, churn_js, wide_js) = (v.trap, v.churn, v.wide);
    let script = format!(
        r#"
const NAME = {name:?};
if ({trap_js}) {{
  const t = document.getElementById('trap');
  t.addEventListener('click', () => post('frames', 'trap', NAME));
  t.addEventListener('mousemove', () => {{
    if (document.getElementById('cover')) return;
    const c = document.createElement('button');
    c.type = 'button';
    c.id = 'cover';
    c.textContent = 'Covered';
    c.style.cssText = 'position:fixed;inset:0;opacity:.5';
    c.addEventListener('click', () => post('frames', 'covered', NAME));
    document.body.append(c);
  }}, {{ once: true }});
}}
if ({churn_js}) setTimeout(() => location.reload(), 60);
if ({wide_js}) document.getElementById('far').addEventListener('click', () => post('frames', 'far', NAME));
document.getElementById('save').addEventListener('click', () => {{
  post('frames', 'save', NAME + ':' + document.getElementById('n').value);
  document.getElementById('status').textContent = 'Saved ' + NAME;
}});
document.getElementById('check').addEventListener('click', () => {{ alert('Checked ' + NAME); post('frames', 'checked', NAME); }});
"#
    );
    shell(name, &body, &script)
}

/// `/s4/worker`: registers a service worker for `/s4/` and reports when it
/// controls the page. "Ask worker" fetches `/s4/sw-elsewhere`, which the
/// worker answers by fetching a site no session grants (127.0.0.3): the
/// status and the ledger say `reached` or `blocked`. The worker also serves
/// `/s4/sw-page` itself, a navigation that never reaches the network.
fn worker_page() -> String {
    let body = r#"<h1>Worker</h1>
<button type="button" id="ask">Ask worker</button>
<p role="status" id="status">Starting</p>"#;
    let script = r#"
const status = (t) => { document.getElementById('status').textContent = t; };
navigator.serviceWorker.register('/s4/sw.js', { scope: '/s4/' }).then(() => navigator.serviceWorker.ready).then(() => {
  if (navigator.serviceWorker.controller) { status('Worker ready'); return; }
  navigator.serviceWorker.addEventListener('controllerchange', () => status('Worker ready'));
}).catch((e) => status('Worker failed'));
document.getElementById('ask').addEventListener('click', async () => {
  const t = await fetch('/s4/sw-elsewhere').then((r) => r.text()).catch(() => 'failed');
  status('Worker says ' + t);
  post('worker', 'result', t);
});
"#;
    shell("Worker", body, script)
}

/// The service worker for [`worker_page`].
fn worker_script(main: &str) -> String {
    let port = main.rsplit(':').next().unwrap_or("9");
    format!(
        r#"self.addEventListener('install', (e) => self.skipWaiting());
self.addEventListener('activate', (e) => e.waitUntil(self.clients.claim()));
self.addEventListener('fetch', (e) => {{
  const u = new URL(e.request.url);
  if (u.pathname === '/s4/sw-elsewhere') {{
    e.respondWith(fetch('http://127.0.0.3:{port}/s4/frame?name=elsewhere', {{ mode: 'no-cors' }}).then(() => new Response('reached'), () => new Response('blocked')));
  }} else if (u.pathname === '/s4/sw-page') {{
    e.respondWith(new Response('<!doctype html><title>From worker</title><h1>Served by the worker</h1>', {{ headers: {{ 'content-type': 'text/html' }} }}));
  }}
}});
"#
    )
}

/// Two seconds of a quiet 440 Hz tone: 8 kHz, 8-bit mono PCM (16 KiB), so
/// the native audio controls have something to play.
fn tone_wav() -> Vec<u8> {
    const RATE: u32 = 8000;
    let samples: Vec<u8> =
        (0..RATE * 2).map(|i| (128.0 + 8.0 * (f64::from(i) * 440.0 * std::f64::consts::TAU / f64::from(RATE)).sin()) as u8).collect();
    let len = samples.len() as u32;
    let mut w = Vec::with_capacity(44 + samples.len());
    w.extend_from_slice(b"RIFF");
    w.extend_from_slice(&(36 + len).to_le_bytes());
    w.extend_from_slice(b"WAVEfmt ");
    w.extend_from_slice(&16u32.to_le_bytes()); // fmt chunk size
    w.extend_from_slice(&1u16.to_le_bytes()); // PCM
    w.extend_from_slice(&1u16.to_le_bytes()); // mono
    w.extend_from_slice(&RATE.to_le_bytes());
    w.extend_from_slice(&RATE.to_le_bytes()); // bytes per second
    w.extend_from_slice(&1u16.to_le_bytes()); // block align
    w.extend_from_slice(&8u16.to_le_bytes()); // bits per sample
    w.extend_from_slice(b"data");
    w.extend_from_slice(&len.to_le_bytes());
    w.extend_from_slice(&samples);
    w
}

/// `/s4/pickers`: controls that open browser-drawn pickers or ask for
/// permissions, and native media controls.
fn pickers_page() -> String {
    let body = r##"<h1>Pickers</h1>
<label>Photo <input type="file" id="photo"></label>
<label>Colour <input type="color" id="colour" value="#336699"></label>
<label>Date <input type="date" id="date"></label>
<button type="button" id="locate">Find me</button>
<button type="button" id="notify">Allow notifications</button>
<audio id="tone" controls src="/s4/tone.wav" aria-label="Tone"></audio>
<p role="status" id="status"></p>"##;
    let script = r#"
const status = (t) => { document.getElementById('status').textContent = t; };
document.getElementById('photo').addEventListener('change', (e) => { post('pickers', 'file', e.target.files.length); status('Chose ' + e.target.files.length); });
document.getElementById('locate').addEventListener('click', () => {
  navigator.geolocation.getCurrentPosition(() => { post('pickers', 'geo', 'granted'); status('Located'); }, (err) => { post('pickers', 'geo', 'denied:' + err.code); status('Location refused'); });
});
// Native media controls: record what the player did, not what was clicked.
const tone = document.getElementById('tone');
tone.addEventListener('play', () => post('pickers', 'media', 'play'));
// The browser rebuilds its media controls as the audio loads; tests read the
// controls only after this (once, even if loading finished before this ran).
let mediaReady = false;
const ready = () => { if (!mediaReady && tone.readyState >= 4) { mediaReady = true; post('pickers', 'mediaready', 'yes'); } };
tone.addEventListener('canplaythrough', ready);
ready();
tone.addEventListener('pause', () => post('pickers', 'media', 'pause'));
tone.addEventListener('volumechange', () => post('pickers', 'media', tone.muted ? 'muted' : 'unmuted'));
document.getElementById('notify').addEventListener('click', async () => {
  const r = await Notification.requestPermission(); post('pickers', 'notify', r); status('Notifications ' + r);
});
"#;
    shell("Pickers", body, script)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_plain_words() {
        assert_eq!(name_param("name=t1-p", "x").as_deref(), Some("t1-p"));
        assert_eq!(name_param("", "x").as_deref(), Some("x"));
        assert!(name_param("name=%3Cb%3E", "x").is_none());
        assert!(name_param("name=Tab", "x").is_none());
        assert!(name_param(&format!("name={}", "a".repeat(25)), "x").is_none());
    }

    #[test]
    fn pages_render_with_their_controls() {
        let t = tabs_page("t1");
        for id in ["id=\"save\"", "id=\"popup\"", "target=\"_blank\"", "rel=\"noopener\"", "window.close()"] {
            assert!(t.contains(id), "tabs page lacks {id}");
        }
        let f = frames_page("http://127.0.0.2:9", "http://127.0.0.1:8", FramesVariant::default());
        assert!(f.contains("http://127.0.0.2:9/s4/frame?name=shipping"));
        assert!(f.contains("sandbox=\"allow-scripts\""));
        assert!(frame_page("outer", FrameVariant { nest: true, ..Default::default() }).contains("name=inner"));
        assert!(!frame_page("billing", FrameVariant::default()).contains("<iframe"));
        assert!(dialogs_page().contains("beforeunload"));
        assert!(history_page(3).find("id=\"next\"").is_none());
    }
}

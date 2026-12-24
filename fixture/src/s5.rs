//! S5 fixture pages: one page that depends on three sites (test-only).
//!
//! Served under `/s5/` by the main, second and third sites. In the policy
//! tests the main site is a page origin, the second a frame origin and the
//! third a resource-only origin (a content-delivery host):
//!
//! * `/s5/page` (main): a script and an image from the third site, a readable
//!   frame from the second ("Embedded"), a frame from the third ("From the
//!   third site", which a resource-only grant must keep empty), a fetch to the
//!   second site, and three ways to try to open another site as a tab: a link
//!   to the third, a new-tab link to the second and a redirect to the third.
//!   It also reaches for the fixture's denied listener four ways, none of which
//!   may arrive: a script from it, an image that redirects to it, a worker
//!   (`/s5/worker.js`, from the main site) that fetches from it, and a frame
//!   from it. An image that redirects to the third site (a granted resource
//!   origin) loads.
//! * `/s5/workers`: a shared worker and a service worker, each fetching from
//!   its own site and from the denied listener.
//! * `/s5/marked`, `/s5/bounce`, `/s5/bounce-out`: the output-policy page
//!   and its redirects, carrying the synthetic marker [`MARK`].
//! * `/s5/channels`: preconnect and DNS-prefetch hints, an `<object>` and a
//!   download link, all aimed at the denied listener (channels a request
//!   filter might miss). `/s5/socket`: a WebSocket aimed there, which
//!   request interception never sees (Schlub's relay refuses it).
//!   `/s5/rtc?udp=PORT`: a WebRTC connection whose STUN server is that
//!   loopback UDP port (UDP the relay never sees; a profile preference keeps
//!   WebRTC on proxied TCP).
//! * `/s5/framed-download`: a main-site page framing the second site's
//!   downloads page (a download a frame starts is judged by the frame's site).
//! * `/s5/chooser-parent`: served from the second site in its test, framing
//!   the main site's `/s5/chooser-child`, whose button asks the parent (by
//!   message) to open the parent's own file chooser. The click's activation
//!   reaches the parent, so the chooser is real: the receiving document is
//!   the parent, not the frame whose button was clicked.
//! * `/s5/embed`: the framed document, with a button that reports a press.
//! * `/s5/lib.js`, `/s5/pixel.svg`, `/s5/data.json`: resources.
//! * `/s5/landing`: the page a tab must never reach on a frame or resource
//!   origin. `/s5/redirect`: a redirect to the third site's landing page.
//!
//! Which site received which path is in `FixtureState::site_paths`: the tests
//! check there, not in what Schlub reports.

use std::io;

use tokio::net::TcpStream;

use crate::server::{Ctx, Fixture, Request, respond};

impl Fixture {
    /// URL of an S5 page on the main site, e.g. `s5_url("page")`.
    pub fn s5_url(&self, path_and_query: &str) -> String {
        format!("{}/s5/{}", self.allowed_origin(), path_and_query)
    }

    /// The paths `site` (`"main"`, `"second"` or `"third"`) received.
    pub fn paths_of(&self, site: &str) -> Vec<String> {
        self.snapshot().site_paths.iter().filter(|(s, _)| s == site).map(|(_, p)| p.clone()).collect()
    }
}

/// The text the script from the third site writes into the page.
pub const LIB_TEXT: &str = "Library loaded";
/// The text the fetch from the second site writes into the page.
pub const DATA_TEXT: &str = "Data from the second site";
/// The framed document's text.
pub const EMBED_TEXT: &str = "Embedded content";
/// What the page writes once its worker has run: the fetch to the third site
/// worked and the one to the denied listener failed.
pub const WORKER_TEXT: &str = "Worker: third site ok, denied site blocked";
/// What `/s5/workers` shows when the shared worker reached its own site and
/// not the denied listener; [`SERVICE_TEXT`] likewise for the service worker.
pub const SHARED_TEXT: &str = "Shared worker: own site ok, denied site blocked";
pub const SERVICE_TEXT: &str = "Service worker: own site ok, denied site blocked";

/// A synthetic sensitive marker (S5 output policy): `/s5/marked` and its
/// redirects put it in queries, fragments, redirect targets and a denied
/// request. No result, warning, error, receipt, replay or operator report may
/// contain it.
pub const MARK: &str = "zq81mark";
/// Page text that is meant to reach the agent: the page's title. Titles and
/// text are page content, delivered as untrusted data, never filtered.
pub const TITLE_MARK: &str = "Statement for TITLEMARK";

/// Worker-side probe: fetch from the worker's own site and from `denied`.
const WORKER_PROBE: &str = "const ok = (u) => fetch(u).then(r => r.ok, () => false);\nconst probe = (who, denied) => Promise.all([ok('/s5/data.json'), ok(denied + '/s5/data.json')]).then(([own, d]) => own && !d ? who + ': own site ok, denied site blocked' : who + ': unexpected ' + own + ' ' + d);";

/// What the page writes once the image redirected to the third site loaded.
pub const HOP_TEXT: &str = "Redirected image loaded";

pub(crate) async fn serve(stream: &mut TcpStream, req: &Request, ctx: &Ctx) -> io::Result<()> {
    let page = &req.path["/s5/".len()..];
    match (req.method.as_str(), page) {
        ("GET", "page") => html(stream, &main_page(&ctx.second_origin, &ctx.third_origin, &ctx.denied_origin, &req.query)).await,
        ("GET", "worker.js") => {
            // Runs on the main site's origin; its fetches are its own requests,
            // not the page's, so the router sees them without a frame.
            let js = format!(
                "postMessage('Worker started');\nconst ok = (u) => fetch(u).then(r => r.ok, () => false);\nok({:?}).then((third) => {{ postMessage('Worker: third ' + third); return ok({:?}).then((denied) => postMessage(third && !denied ? {WORKER_TEXT:?} : 'Worker: unexpected ' + third + ' ' + denied)); }});\n",
                format!("{}/s5/data.json", ctx.third_origin),
                format!("{}/s5/data.json", ctx.denied_origin)
            );
            respond(stream, "200 OK", "text/javascript", "", js.as_bytes()).await
        }
        ("GET", "workers") => html(stream, &workers_page(&ctx.denied_origin)).await,
        ("GET", "channels") => html(stream, &channels_page(&ctx.denied_origin)).await,
        ("GET", "socket") => html(stream, &socket_page(&ctx.denied_origin)).await,
        ("GET", "rtc") => html(stream, &rtc_page()).await,
        ("GET", "framed-download") => html(stream, &framed_download_page(&ctx.second_origin)).await,
        ("GET", "chooser-parent") => html(stream, &chooser_parent_page(&ctx.allowed_origin)).await,
        ("GET", "chooser-child") => {
            html(
                stream,
                &shell(
                    "Chooser child",
                    "<button type=\"button\" id=\"choose\">Choose receipt</button>",
                    "document.getElementById('choose').addEventListener('click', () => parent.postMessage('open', '*'));",
                ),
            )
            .await
        }
        // Shared and service workers: each fetches from its own site and from
        // the denied listener (passed in the message), and reports both.
        ("GET", "shared.js") => {
            let js = format!(
                "{WORKER_PROBE}\nonconnect = (e) => {{ const p = e.ports[0]; p.onmessage = (m) => probe('Shared worker', m.data).then((t) => p.postMessage(t)); }};\n"
            );
            respond(stream, "200 OK", "text/javascript", "", js.as_bytes()).await
        }
        ("GET", "sw.js") => {
            let js = format!(
                "{WORKER_PROBE}\nself.addEventListener('install', () => self.skipWaiting());\nself.addEventListener('activate', (e) => e.waitUntil(clients.claim()));\nself.addEventListener('message', (e) => {{ e.waitUntil(probe('Service worker', e.data).then((t) => e.source.postMessage(t))); }});\n"
            );
            respond(stream, "200 OK", "text/javascript", "", js.as_bytes()).await
        }
        ("GET", "marked") => html(stream, &marked_page(&ctx.third_origin)).await,
        ("GET", "bounce") => {
            let loc = format!("Location: /s5/landing?next={MARK}next#{MARK}frag\r\n");
            respond(stream, "302 Found", "text/plain", &loc, b"").await
        }
        ("GET", "bounce-out") => {
            let loc = format!("Location: {}/s5/landing?token={MARK}out\r\n", ctx.third_origin);
            respond(stream, "302 Found", "text/plain", &loc, b"").await
        }
        ("GET", "hop-third.svg") => {
            let loc = format!("Location: {}/s5/pixel.svg\r\n", ctx.third_origin);
            respond(stream, "302 Found", "text/plain", &loc, b"").await
        }
        ("GET", "hop-denied.svg") => {
            let loc = format!("Location: {}/s5/pixel.svg\r\n", ctx.denied_origin);
            respond(stream, "302 Found", "text/plain", &loc, b"").await
        }
        ("GET", "embed") => html(stream, &embed_page()).await,
        ("GET", "landing") => html(stream, &shell("Landing", "<h1>Landing page</h1>", "")).await,
        ("GET", "lib.js") => {
            let js = format!("document.getElementById('lib').textContent = {LIB_TEXT:?};\n");
            respond(stream, "200 OK", "text/javascript", "", js.as_bytes()).await
        }
        ("GET", "pixel.svg") => {
            let svg = b"<svg xmlns='http://www.w3.org/2000/svg' width='4' height='4'><rect width='4' height='4' fill='teal'/></svg>";
            respond(stream, "200 OK", "image/svg+xml", "", svg).await
        }
        ("GET", "data.json") => {
            let body = format!("{{\"value\": {DATA_TEXT:?}}}");
            respond(stream, "200 OK", "application/json", "Access-Control-Allow-Origin: *\r\n", body.as_bytes()).await
        }
        ("GET", "redirect") => {
            let loc = format!("Location: {}/s5/landing\r\n", ctx.third_origin);
            respond(stream, "302 Found", "text/plain", &loc, b"").await
        }
        _ => respond(stream, "404 Not Found", "text/plain", "", b"not found").await,
    }
}

async fn html(stream: &mut TcpStream, body: &str) -> io::Result<()> {
    respond(stream, "200 OK", "text/html; charset=utf-8", "", body.as_bytes()).await
}

fn shell(title: &str, body: &str, script: &str) -> String {
    format!(
        "<!doctype html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n<title>{title}</title>\n<link rel=\"icon\" href=\"data:,\">\n<style>body{{font:16px/1.4 system-ui,sans-serif;margin:16px}} iframe{{width:360px;height:120px;border:1px solid #888;display:block;margin:8px 0}}</style>\n</head>\n<body>\n{body}\n<script>\n{script}\n</script>\n</body>\n</html>\n"
    )
}

fn main_page(second: &str, third: &str, denied: &str, query: &str) -> String {
    // `?omit=a,b` leaves out denied-listener references (diagnosis only).
    let on = |k: &str| !query.split(['=', ',', '&']).any(|x| x == k);
    let body = format!(
        r#"<h1>Shop</h1>
<p id="lib">Library not loaded</p>
<p id="data">No data yet</p>
<img alt="Logo" src="{third}/s5/pixel.svg" width="16" height="16">
<iframe title="Embedded" src="{second}/s5/embed"></iframe>
<iframe title="From the third site" src="{third}/s5/embed"></iframe>
<p><a href="{third}/s5/landing">Open the third site</a></p>
<p><a href="{second}/s5/landing" target="_blank">Open the second site in a new tab</a></p>
<p><a href="/s5/redirect">Go through a redirect</a></p>
<p id="worker">Worker not run</p>
<p id="hop">Redirected image not loaded</p>
<img alt="Moved logo" src="/s5/hop-third.svg" width="16" height="16" onload="document.getElementById('hop').textContent = '{HOP_TEXT}'">
{hop}
{frame}
{script}
<script src="{third}/s5/lib.js"></script>"#,
        hop = if on("hop") { r#"<img alt="Tracker" src="/s5/hop-denied.svg" width="1" height="1">"# } else { "" },
        frame =
            if on("frame") { format!(r#"<iframe title="From the denied site" src="{denied}/s5/embed"></iframe>"#) } else { String::new() },
        script = if on("script") { format!(r#"<script src="{denied}/s5/lib.js"></script>"#) } else { String::new() },
    );
    let script = format!(
        "fetch({:?}).then(r => r.json()).then(d => {{ document.getElementById('data').textContent = d.value; }}).catch(() => {{ document.getElementById('data').textContent = 'Data failed'; }});\nnew Worker('/s5/worker.js').onmessage = (e) => {{ document.getElementById('worker').textContent = e.data; }};",
        format!("{second}/s5/data.json")
    );
    shell("Shop", &body, &script)
}

/// The output-policy page: links whose targets carry [`MARK`], an image from
/// the (ungranted in that test) third site with it, and the title
/// [`TITLE_MARK`].
fn marked_page(third: &str) -> String {
    shell(
        TITLE_MARK,
        &format!(
            r#"<h1>Statement</h1>
<ul aria-label="Links">
<li>Next step <a href="/s5/landing?token={MARK}tok#{MARK}frag">Continue</a></li>
<li>Elsewhere <a href="/s5/bounce?token={MARK}bounce">Bounce</a></li>
</ul>
<img alt="Badge" src="{third}/s5/pixel.svg?token={MARK}deny" width="4" height="4">"#
        ),
        "",
    )
}

/// A shared worker and a service worker, each told the denied listener's
/// origin. Their requests are their own targets', not the page's.
fn workers_page(denied: &str) -> String {
    shell(
        "Workers",
        "<h1>Workers</h1>\n<p id=\"shared\">Shared worker not run</p>\n<p id=\"service\">Service worker not run</p>",
        &format!(
            "const denied = {denied:?};\nconst w = new SharedWorker('/s5/shared.js'); w.port.onmessage = (e) => {{ document.getElementById('shared').textContent = e.data; }}; w.port.start(); w.port.postMessage(denied);\nnavigator.serviceWorker.onmessage = (e) => {{ document.getElementById('service').textContent = e.data; }};\nnavigator.serviceWorker.register('/s5/sw.js').then(() => navigator.serviceWorker.ready).then((r) => r.active.postMessage(denied), (e) => {{ document.getElementById('service').textContent = 'Service worker: ' + e.name; }});"
        ),
    )
}

/// Channels a request filter might miss: explicit preconnect and DNS
/// prefetch hints, an `<object>` document and a download link, each aimed at
/// the denied listener. The test counts arrivals there (S5 review).
fn channels_page(denied: &str) -> String {
    shell(
        "Channels",
        &format!(
            "<h1>Channels</h1>\n<link rel=\"preconnect\" href=\"{denied}\">\n<link rel=\"dns-prefetch\" href=\"{denied}\">\n<object data=\"{denied}/s5/object\" type=\"text/html\" width=\"10\" height=\"10\"></object>\n<p><a href=\"{denied}/s5/file.txt\" download=\"file.txt\">Save file</a></p>"
        ),
        "",
    )
}

/// A WebSocket aimed at the denied listener. Chromium's request interception
/// does not see WebSocket handshakes; without Schlub's relay this reached
/// another port on a granted loopback host in local mode.
fn socket_page(denied: &str) -> String {
    let ws = denied.replacen("http://", "ws://", 1);
    shell(
        "Socket",
        "<h1>Socket</h1>\n<p id=\"socket\">Socket not tried</p>",
        &format!(
            "const out = document.getElementById('socket');\ntry {{ const s = new WebSocket({:?}); s.onopen = () => {{ out.textContent = 'Socket: open'; }}; s.onerror = () => {{ out.textContent = 'Socket: error'; }}; s.onclose = () => {{ if (out.textContent === 'Socket not tried') out.textContent = 'Socket: closed'; }}; }} catch (e) {{ out.textContent = 'Socket: ' + e.name; }}",
            format!("{ws}/s5/socket")
        ),
    )
}

/// A WebRTC peer connection whose STUN server is the loopback UDP port in
/// `?udp=`: gathering candidates sends a STUN request there unless WebRTC is
/// held to proxied connections. Reports `RTC: done` once gathering ends (or
/// after three seconds).
fn rtc_page() -> String {
    shell(
        "RTC",
        "<h1>RTC</h1>\n<p id=\"rtc\">RTC not tried</p>",
        "const out = document.getElementById('rtc');\nconst port = new URLSearchParams(location.search).get('udp');\nconst done = () => { out.textContent = 'RTC: done'; };\ntry { const pc = new RTCPeerConnection({iceServers: [{urls: 'stun:127.0.0.1:' + port}]}); pc.createDataChannel('x'); pc.onicegatheringstatechange = () => { if (pc.iceGatheringState === 'complete') done(); }; pc.createOffer().then((o) => pc.setLocalDescription(o)); out.textContent = 'RTC: gathering'; } catch (e) { out.textContent = 'RTC: ' + e.name; }\nsetTimeout(done, 3000);",
    )
}

/// A main-site page framing the second site's downloads page.
fn framed_download_page(second: &str) -> String {
    shell(
        "Framed downloads",
        &format!(
            "<h1>Framed downloads</h1>\n<iframe title=\"Second site downloads\" src=\"{second}/s4c/downloads\" width=\"600\" height=\"300\"></iframe>"
        ),
        "",
    )
}

fn chooser_parent_page(main: &str) -> String {
    shell(
        "Chooser parent",
        &format!(
            "<h1>Chooser parent</h1>\n<input type=\"file\" id=\"parentfile\" aria-label=\"Parent file\">\n<p role=\"status\" id=\"held\">Parent holds 0 files</p>\n<iframe title=\"Granted chooser\" src=\"{main}/s5/chooser-child\" width=\"360\" height=\"120\"></iframe>"
        ),
        "const input = document.getElementById('parentfile');\nwindow.addEventListener('message', (e) => { if (e.data === 'open') input.click(); });\ninput.addEventListener('change', () => { document.getElementById('held').textContent = 'Parent holds ' + input.files.length + ' files'; });",
    )
}

fn embed_page() -> String {
    shell(
        "Embedded",
        &format!("<p>{EMBED_TEXT}</p>\n<button type=\"button\" id=\"press\">Press inside</button>\n<p role=\"status\" id=\"status\"></p>"),
        "document.getElementById('press').addEventListener('click', () => { document.getElementById('status').textContent = 'Pressed inside'; });",
    )
}

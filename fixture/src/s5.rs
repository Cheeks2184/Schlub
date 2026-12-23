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

pub(crate) async fn serve(stream: &mut TcpStream, req: &Request, ctx: &Ctx) -> io::Result<()> {
    let page = &req.path["/s5/".len()..];
    match (req.method.as_str(), page) {
        ("GET", "page") => html(stream, &main_page(&ctx.second_origin, &ctx.third_origin)).await,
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

fn main_page(second: &str, third: &str) -> String {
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
<script src="{third}/s5/lib.js"></script>"#
    );
    let script = format!(
        "fetch({:?}).then(r => r.json()).then(d => {{ document.getElementById('data').textContent = d.value; }}).catch(() => {{ document.getElementById('data').textContent = 'Data failed'; }});",
        format!("{second}/s5/data.json")
    );
    shell("Shop", &body, &script)
}

fn embed_page() -> String {
    shell(
        "Embedded",
        &format!("<p>{EMBED_TEXT}</p>\n<button type=\"button\" id=\"press\">Press inside</button>\n<p role=\"status\" id=\"status\"></p>"),
        "document.getElementById('press').addEventListener('click', () => { document.getElementById('status').textContent = 'Pressed inside'; });",
    )
}

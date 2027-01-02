//! Loopback fixture site for S1 (test-only, never shipped).
//!
//! Two listeners run on separate allocated ports:
//!
//! * the **allowed origin** serves the city form, records every submission in a
//!   server-side ledger and implements the behavioural variants used by the
//!   negative tests;
//! * the **denied origin** exists only so tests can prove that nothing reaches it.
//!   It counts raw TCP accepts (not just HTTP requests), so even a speculative
//!   preconnect from the browser would be observed as an arrival;
//! * the **second site** (S4b, `127.0.0.2`) serves the same pages as the allowed
//!   origin from another site, for cross-site frames and process swaps. Tests
//!   that use it allow it explicitly; others never see it.
//! * the **third site** (S5, `127.0.0.3`) plays a content-delivery host: the
//!   same pages again, granted in tests as a resource-only origin.
//!
//! Every request that reaches the main, second or third site is logged with its
//! site (`site_paths`), so a test can check independently what each received.
//!
//! The HTTP handling is intentionally tiny and hand-written: one request per
//! connection, `Connection: close`, bounded header and body sizes. That keeps the
//! arrival counters exact and avoids pulling an HTTP stack into the test graph.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde::Serialize;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{mpsc, watch};

use crate::s3::{self, S3Entry};

/// Header and body limits for fixture requests. Anything larger is rejected.
const MAX_HEAD: usize = 16 * 1024;
const MAX_BODY: usize = 16 * 1024;

/// How long the server waits before answering an ordinary submission. Together with
/// the client-side render delay this makes the confirmation genuinely asynchronous.
const SUBMIT_DELAY: Duration = Duration::from_millis(250);

/// How long a stalled or "crash" submission holds its response open.
const STALL_FOR: Duration = Duration::from_secs(120);

/// Server-side ledger. The grader trusts only this, never the page.
#[derive(Debug, Default, Clone, Serialize)]
pub struct FixtureState {
    /// Exact city strings received by `POST /submit`, in arrival order.
    pub writes: Vec<String>,
    /// Raw TCP connections accepted by the allowed origin.
    pub allowed_accepts: u64,
    /// Raw TCP connections accepted by the denied origin. Must stay zero in browser tests.
    pub denied_arrivals: u64,
    /// Request paths seen by the denied origin (for diagnosis only).
    pub denied_paths: Vec<String>,
    /// Request paths seen by the allowed origin.
    pub allowed_paths: Vec<String>,
    /// Raw TCP connections accepted by the second site (S4b).
    pub second_accepts: u64,
    /// User-caused effects reported by the S3 dynamic pages (`POST /s3/ledger`), in arrival order.
    pub s3: Vec<S3Entry>,
    /// Files received by `POST /s4c/upload`, hashed by the server (S4c).
    pub s4c_uploads: Vec<crate::s4c::UploadEntry>,
    /// `(site, path)` of every request the main, second and third sites
    /// received: `"main"`, `"second"` or `"third"` (S5).
    pub site_paths: Vec<(String, String)>,
    /// Raw TCP connections accepted by the third site (S5).
    pub third_accepts: u64,
}

/// Notification sent when a submission arrives for the `crash` variant, so the test
/// can kill the browser after the write commits but before confirmation renders.
#[derive(Debug, Clone)]
pub struct WriteCommitted {
    pub city: String,
}

/// `http://ADDRESS:PORT` for a listener (IPv6 in brackets).
fn origin_of(a: std::net::SocketAddr) -> String {
    format!("http://{a}")
}

/// A running fixture. Dropping it stops both listeners and releases stalled responses.
#[derive(Debug)]
pub struct Fixture {
    allowed: std::net::SocketAddr,
    denied: std::net::SocketAddr,
    second: std::net::SocketAddr,
    third: std::net::SocketAddr,
    state: Arc<Mutex<FixtureState>>,
    shutdown: watch::Sender<bool>,
    commits: Mutex<Option<mpsc::Receiver<WriteCommitted>>>,
}

impl Fixture {
    /// Bind the four listeners on loopback with kernel-allocated ports: the
    /// allowed site and the denied listener on 127.0.0.1, the second site on
    /// 127.0.0.2 and the third on 127.0.0.3 (Linux routes all of 127.0.0.0/8
    /// to loopback).
    pub async fn start() -> std::io::Result<Fixture> {
        let at = |ip: [u8; 4]| std::net::SocketAddr::from((ip, 0));
        Fixture::start_at([at([127, 0, 0, 1]), at([127, 0, 0, 1]), at([127, 0, 0, 2]), at([127, 0, 0, 3])]).await
    }

    /// Bind the allowed site, the denied listener, the second and the third
    /// site at these addresses (port 0: any free port). S5's host-boundary
    /// gate serves them on the boundary link's host address.
    pub async fn start_at(addrs: [std::net::SocketAddr; 4]) -> std::io::Result<Fixture> {
        let allowed = TcpListener::bind(addrs[0]).await?;
        let denied = TcpListener::bind(addrs[1]).await?;
        let second = TcpListener::bind(addrs[2]).await?;
        let third = TcpListener::bind(addrs[3]).await?;
        let (a, d, s2, s3) = (allowed.local_addr()?, denied.local_addr()?, second.local_addr()?, third.local_addr()?);
        let state = Arc::new(Mutex::new(FixtureState::default()));
        let (shutdown, shutdown_rx) = watch::channel(false);
        let (commit_tx, commit_rx) = mpsc::channel(16);
        let ctx = Arc::new(Ctx {
            state: state.clone(),
            denied_origin: origin_of(d),
            allowed_origin: origin_of(a),
            second_origin: origin_of(s2),
            third_origin: origin_of(s3),
            commit_tx,
        });
        tokio::spawn(accept_loop(allowed, ctx.clone(), shutdown_rx.clone(), Side::Allowed));
        tokio::spawn(accept_loop(second, ctx.clone(), shutdown_rx.clone(), Side::Second));
        tokio::spawn(accept_loop(third, ctx.clone(), shutdown_rx.clone(), Side::Third));
        tokio::spawn(accept_loop(denied, ctx, shutdown_rx, Side::Denied));
        Ok(Fixture { allowed: a, denied: d, second: s2, third: s3, state, shutdown, commits: Mutex::new(Some(commit_rx)) })
    }

    /// The second site (S4b): same pages, another site, another process.
    pub fn second_origin(&self) -> String {
        origin_of(self.second)
    }

    /// The third site (S5): same pages, a third site, granted in tests as a
    /// resource-only origin.
    pub fn third_origin(&self) -> String {
        origin_of(self.third)
    }

    pub fn allowed_origin(&self) -> String {
        origin_of(self.allowed)
    }

    pub fn denied_origin(&self) -> String {
        origin_of(self.denied)
    }

    pub fn allowed_port(&self) -> u16 {
        self.allowed.port()
    }

    pub fn denied_port(&self) -> u16 {
        self.denied.port()
    }

    /// URL of the form page for a variant (see [`Variant`]).
    pub fn form_url(&self, variant: Variant) -> String {
        format!("{}/form?v={}", self.allowed_origin(), variant.as_str())
    }

    /// URL on the allowed origin that redirects to the denied origin.
    pub fn redirect_url(&self) -> String {
        format!("{}/redirect", self.allowed_origin())
    }

    pub fn snapshot(&self) -> FixtureState {
        self.state.lock().expect("fixture state poisoned").clone()
    }

    pub fn reset(&self) {
        *self.state.lock().expect("fixture state poisoned") = FixtureState::default();
    }

    /// Take the receiver for `stall` and `crash` commit notifications, with
    /// any left from earlier runs drained. `None` while another run holds it.
    pub fn take_commit_notifications(&self) -> Option<mpsc::Receiver<WriteCommitted>> {
        let mut rx = self.commits.lock().expect("fixture state poisoned").take()?;
        while rx.try_recv().is_ok() {}
        Some(rx)
    }

    /// Hand the receiver back after a run.
    pub fn return_commit_notifications(&self, rx: mpsc::Receiver<WriteCommitted>) {
        *self.commits.lock().expect("fixture state poisoned") = Some(rx);
    }

    /// Prove the denied listener is reachable from the grader (outside the browser's
    /// restriction), then reset its counters. A zero-arrival result is only meaningful
    /// if the listener demonstrably works.
    pub async fn probe_denied_listener(&self) -> std::io::Result<bool> {
        let mut s = TcpStream::connect(self.denied).await?;
        s.write_all(b"GET /grader-probe HTTP/1.1\r\nHost: probe\r\n\r\n").await?;
        let mut buf = Vec::new();
        s.read_to_end(&mut buf).await?;
        let ok = buf.starts_with(b"HTTP/1.1 200");
        let mut st = self.state.lock().expect("fixture state poisoned");
        st.denied_arrivals = 0;
        st.denied_paths.clear();
        Ok(ok)
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = self.shutdown.send(true);
    }
}

/// Behavioural variants of the form page. Each maps to one regression case.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Variant {
    /// Labeled field, one Save button, server-confirmed delayed "Saved" heading.
    Default,
    /// Two buttons both named "Save": strict targeting must refuse.
    Ambiguous,
    /// Typing into City re-renders the Save button as a new node (same role and name).
    Replace,
    /// "Saved" is already rendered before any submission (grader control).
    Prerendered,
    /// The server records the write but never answers.
    Stall,
    /// The server records the write, notifies the test (which kills the browser) and stalls.
    Crash,
    /// The page embeds an image from the denied origin.
    OffOriginResource,
}

impl Variant {
    pub fn as_str(self) -> &'static str {
        match self {
            Variant::Default => "default",
            Variant::Ambiguous => "ambiguous",
            Variant::Replace => "replace",
            Variant::Prerendered => "prerendered",
            Variant::Stall => "stall",
            Variant::Crash => "crash",
            Variant::OffOriginResource => "offorigin",
        }
    }

    fn parse(s: &str) -> Variant {
        match s {
            "ambiguous" => Variant::Ambiguous,
            "replace" => Variant::Replace,
            "prerendered" => Variant::Prerendered,
            "stall" => Variant::Stall,
            "crash" => Variant::Crash,
            "offorigin" => Variant::OffOriginResource,
            _ => Variant::Default,
        }
    }
}

#[derive(Debug, Clone, Copy)]
enum Side {
    Allowed,
    Denied,
    /// The second site: serves like `Allowed`, counted separately.
    Second,
    /// The third site (S5): serves like `Allowed`, counted separately.
    Third,
}

/// Shared handler context. `pub(crate)` so the S3 pages in `s3.rs` can reuse the ledger and helpers.
#[derive(Debug)]
pub(crate) struct Ctx {
    pub(crate) state: Arc<Mutex<FixtureState>>,
    pub(crate) denied_origin: String,
    pub(crate) allowed_origin: String,
    pub(crate) second_origin: String,
    pub(crate) third_origin: String,
    pub(crate) commit_tx: mpsc::Sender<WriteCommitted>,
}

async fn accept_loop(listener: TcpListener, ctx: Arc<Ctx>, mut shutdown: watch::Receiver<bool>, side: Side) {
    loop {
        tokio::select! {
            _ = shutdown.changed() => return,
            accepted = listener.accept() => {
                let Ok((stream, _)) = accepted else { continue };
                {
                    // Count the arrival before reading anything: a connection that
                    // never sends a request still crossed the boundary.
                    let mut st = ctx.state.lock().expect("fixture state poisoned");
                    match side {
                        Side::Allowed => st.allowed_accepts += 1,
                        Side::Denied => st.denied_arrivals += 1,
                        Side::Second => st.second_accepts += 1,
                        Side::Third => st.third_accepts += 1,
                    }
                }
                let ctx = ctx.clone();
                let shutdown = shutdown.clone();
                tokio::spawn(async move {
                    let _ = handle(stream, ctx, shutdown, side).await;
                });
            }
        }
    }
}

pub(crate) struct Request {
    pub(crate) method: String,
    pub(crate) path: String,
    pub(crate) query: String,
    pub(crate) body: Vec<u8>,
}

async fn read_request(stream: &mut TcpStream) -> std::io::Result<Option<Request>> {
    let mut buf = Vec::with_capacity(1024);
    let mut chunk = [0u8; 16 * 1024];
    let head_end = loop {
        if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
            break pos + 4;
        }
        if buf.len() > MAX_HEAD {
            return Ok(None);
        }
        let n = stream.read(&mut chunk).await?;
        if n == 0 {
            return Ok(None);
        }
        buf.extend_from_slice(&chunk[..n]);
    };
    let head = String::from_utf8_lossy(&buf[..head_end]).to_string();
    let mut lines = head.split("\r\n");
    let mut first = lines.next().unwrap_or_default().split(' ');
    let method = first.next().unwrap_or_default().to_string();
    let target = first.next().unwrap_or_default().to_string();
    let mut content_length = 0usize;
    for line in lines {
        if let Some((k, v)) = line.split_once(':')
            && k.trim().eq_ignore_ascii_case("content-length")
        {
            content_length = v.trim().parse().unwrap_or(0);
        }
    }
    // Uploaded files (S4c) may be larger than any other request body.
    let path_only = target.split('?').next().unwrap_or_default();
    let limit = if crate::s4c::is_upload(path_only) { crate::s4c::MAX_UPLOAD_BODY } else { MAX_BODY };
    if content_length > limit {
        return Ok(None);
    }
    let mut body = buf[head_end..].to_vec();
    while body.len() < content_length {
        let n = stream.read(&mut chunk).await?;
        if n == 0 {
            break;
        }
        body.extend_from_slice(&chunk[..n]);
    }
    body.truncate(content_length);
    let (path, query) = match target.split_once('?') {
        Some((p, q)) => (p.to_string(), q.to_string()),
        None => (target, String::new()),
    };
    Ok(Some(Request { method, path, query, body }))
}

pub(crate) fn query_param<'a>(query: &'a str, key: &str) -> Option<&'a str> {
    query.split('&').filter_map(|kv| kv.split_once('=')).find(|(k, _)| *k == key).map(|(_, v)| v)
}

pub(crate) async fn respond(
    stream: &mut TcpStream,
    status: &str,
    content_type: &str,
    extra_headers: &str,
    body: &[u8],
) -> std::io::Result<()> {
    let head = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n{extra_headers}\r\n",
        body.len()
    );
    stream.write_all(head.as_bytes()).await?;
    stream.write_all(body).await?;
    stream.flush().await
}

async fn handle(mut stream: TcpStream, ctx: Arc<Ctx>, mut shutdown: watch::Receiver<bool>, side: Side) -> std::io::Result<()> {
    let Some(req) = read_request(&mut stream).await? else {
        return Ok(());
    };
    if let Side::Denied = side {
        ctx.state.lock().expect("fixture state poisoned").denied_paths.push(req.path.clone());
        return respond(&mut stream, "200 OK", "text/plain", "", b"denied-origin").await;
    }
    {
        let mut st = ctx.state.lock().expect("fixture state poisoned");
        st.allowed_paths.push(req.path.clone());
        let site = match side {
            Side::Second => "second",
            Side::Third => "third",
            _ => "main",
        };
        if st.site_paths.len() < 100_000 {
            st.site_paths.push((site.to_string(), req.path.clone()));
        }
    }
    if req.path.starts_with("/s5/") {
        return crate::s5::serve(&mut stream, &req, &ctx).await;
    }
    if req.path.starts_with("/s13b/") {
        return crate::s13b::serve(&mut stream, &req, &ctx).await;
    }
    if req.path.starts_with("/s3/") {
        return s3::serve(&mut stream, &req, &ctx, &mut shutdown).await;
    }
    if req.path.starts_with("/s4/") {
        return crate::s4::serve(&mut stream, &req, &ctx, &mut shutdown).await;
    }
    if req.path.starts_with("/s4c/") {
        return crate::s4c::serve(&mut stream, &req, &ctx, &mut shutdown).await;
    }

    match (req.method.as_str(), req.path.as_str()) {
        ("GET", "/form") => {
            let variant = Variant::parse(query_param(&req.query, "v").unwrap_or("default"));
            let html = form_page(variant, &ctx.denied_origin);
            respond(&mut stream, "200 OK", "text/html; charset=utf-8", "", html.as_bytes()).await
        }
        ("GET", "/redirect") => {
            let loc = format!("Location: {}/landing\r\n", ctx.denied_origin);
            respond(&mut stream, "302 Found", "text/plain", &loc, b"").await
        }
        ("POST", "/submit") => {
            let variant = Variant::parse(query_param(&req.query, "v").unwrap_or("default"));
            let city = serde_json::from_slice::<serde_json::Value>(&req.body)
                .ok()
                .and_then(|v| v.get("city").and_then(|c| c.as_str()).map(str::to_string));
            let Some(city) = city else {
                return respond(&mut stream, "400 Bad Request", "text/plain", "", b"bad").await;
            };
            // Commit the write first. Everything after this point models what can go
            // wrong between a server-side effect and its visible confirmation.
            ctx.state.lock().expect("fixture state poisoned").writes.push(city.clone());
            match variant {
                Variant::Stall | Variant::Crash => {
                    // Tells a runner waiting on the effect (`Disturbance::*Commit`).
                    let _ = ctx.commit_tx.try_send(WriteCommitted { city });
                    tokio::select! {
                        _ = tokio::time::sleep(STALL_FOR) => {}
                        _ = shutdown.changed() => {}
                    }
                    Ok(())
                }
                _ => {
                    tokio::time::sleep(SUBMIT_DELAY).await;
                    let body = serde_json::json!({ "city": city }).to_string();
                    respond(&mut stream, "200 OK", "application/json", "", body.as_bytes()).await
                }
            }
        }
        _ => respond(&mut stream, "404 Not Found", "text/plain", "", b"not found").await,
    }
}

/// The form page. The script is deliberately ordinary: no duplicate-submit guard, so a
/// controller that clicks twice produces two writes and the grader catches it.
fn form_page(variant: Variant, denied_origin: &str) -> String {
    let second_button =
        if variant == Variant::Ambiguous { r#"<aside><button type="button" class="save">Save</button></aside>"# } else { "" };
    let prerendered = if variant == Variant::Prerendered { r#"<h2>Saved</h2><p>City saved: Leeds</p>"# } else { "" };
    let offorigin = if variant == Variant::OffOriginResource {
        format!(r#"<img alt="" width="1" height="1" src="{denied_origin}/pixel.png">"#)
    } else {
        String::new()
    };
    format!(
        r#"<!doctype html>
<html lang="en">
<head><meta charset="utf-8"><title>Delivery details</title><link rel="icon" href="data:,"></head>
<body>
<main>
<h1>Delivery details</h1>
<form id="f" onsubmit="return false">
  <label for="city">City</label>
  <input id="city" name="city" autocomplete="off">
  <span id="slot"><button type="button" class="save">Save</button></span>
</form>
{second_button}
<div id="out" aria-live="polite">{prerendered}</div>
{offorigin}
</main>
<script>
const VARIANT = {variant:?};
function bindSave(btn) {{
  btn.addEventListener('click', async () => {{
    const city = document.getElementById('city').value;
    const r = await fetch('/submit?v=' + VARIANT, {{
      method: 'POST', headers: {{'content-type': 'application/json'}},
      body: JSON.stringify({{city}})
    }});
    if (!r.ok) return;
    const j = await r.json();
    // Render the confirmation a little after the response, like a real app would.
    setTimeout(() => {{
      const out = document.getElementById('out');
      out.replaceChildren();
      const h = document.createElement('h2'); h.textContent = 'Saved'; out.append(h);
      const p = document.createElement('p'); p.textContent = 'City saved: ' + j.city; out.append(p);
    }}, 150);
  }});
}}
document.querySelectorAll('button.save').forEach(bindSave);
if (VARIANT === 'replace') {{
  // A framework-style re-render: same role and name, brand new DOM node.
  document.getElementById('city').addEventListener('input', () => {{
    const slot = document.getElementById('slot');
    const fresh = document.createElement('button');
    fresh.type = 'button'; fresh.className = 'save'; fresh.textContent = 'Save';
    bindSave(fresh);
    slot.replaceChildren(fresh);
  }});
}}
</script>
</body>
</html>
"#,
        variant = variant.as_str()
    )
}

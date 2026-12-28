//! S4c fixture pages: uploads, downloads and printing (`docs/s4c.md`).
//!
//! Served under `/s4c/` on the main site and the second site. Grading never
//! trusts the page or Schlub:
//!
//! * **Uploads.** "Send" posts each chosen file's raw bytes to
//!   `POST /s4c/upload?field=F&name=N`; the *server* hashes what arrived and
//!   records it in [`FixtureState::s4c_uploads`](crate::FixtureState). A test
//!   compares that SHA-256 with the operator's file on disk.
//! * **Downloads.** The bytes each download serves are fixed and public here
//!   ([`REPORT_CSV`], [`pdf_bytes`], [`pattern`]), so a test computes the
//!   expected digest itself and compares it with the file that landed in the
//!   operator's folder.
//! * **Printing.** `/s4c/print` lays out exactly [`PRINT_PAGES`] pages, for an
//!   independent page count of the printed PDF.
//!
//! The negative cases are server behaviours: a download that never finishes
//! (`slow`), one cut off half way (`cut`), one larger than a test's transfer
//! limit (`big`, with or without a declared length), a hostile suggested name
//! (`evil`) and a Linux program that calls itself `invoice.pdf` (`invoice`).

use std::io;
use std::time::Duration;

use serde::Serialize;
use sha2::{Digest, Sha256};
use tokio::io::AsyncWriteExt;
use tokio::net::TcpStream;
use tokio::sync::watch;

use crate::server::{Ctx, Fixture, Request, query_param, respond};

/// What `report` serves (as `report.csv`).
pub const REPORT_CSV: &[u8] = b"id,city,total\n1,Leeds,12.50\n2,York,8.00\n3,Bath,19.99\n";

/// Pages in `/s4c/print` when printed on Letter or A4 paper.
pub const PRINT_PAGES: u64 = 3;

/// Pages in the PDF that `/s4c/doc.pdf` serves.
pub const DOC_PDF_PAGES: u64 = 2;

/// Largest upload body the fixture accepts (the S1 limit is 16 KiB). Above
/// what the `send` page posts, whose large bodies are the point of it.
pub const MAX_UPLOAD_BODY: usize = 40 * 1024 * 1024;

/// Largest body the `send` page makes.
const MAX_SEND: usize = 32 * 1024 * 1024;

/// `slow` declares this many bytes, sends [`SLOW_SENT`] and holds the rest back.
pub const SLOW_TOTAL: usize = 1024 * 1024;
pub const SLOW_SENT: usize = 64 * 1024;
/// `cut` declares this many bytes and closes after [`CUT_SENT`].
pub const CUT_TOTAL: usize = 256 * 1024;
pub const CUT_SENT: usize = 32 * 1024;
const SLOW_FOR: Duration = Duration::from_secs(60);

/// One upload as the server received it.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct UploadEntry {
    /// Which input it came from (`receipt`, `photos`, `hidden`, `framed`).
    pub field: String,
    /// The file name the browser sent.
    pub name: String,
    pub bytes: u64,
    /// SHA-256 the fixture computed from the bytes it received (hex).
    pub sha256: String,
}

impl Fixture {
    /// URL of an S4c page on the main site, e.g. `s4c_url("downloads")`.
    pub fn s4c_url(&self, path_and_query: &str) -> String {
        format!("{}/s4c/{}", self.allowed_origin(), path_and_query)
    }
}

/// Byte `i` of a `big` download (a repeating, non-zero pattern, so a file of
/// zeros cannot pass for it).
pub fn pattern(i: usize) -> u8 {
    (i.wrapping_mul(31) % 251) as u8 + 1
}

/// SHA-256 (hex) of `b`, for tests.
pub fn sha256_hex(b: &[u8]) -> String {
    Sha256::digest(b).iter().map(|x| format!("{x:02x}")).collect()
}

/// Whether the upload body limit applies to this request target.
pub(crate) fn is_upload(path: &str) -> bool {
    path == "/s4c/upload"
}

pub(crate) async fn serve(stream: &mut TcpStream, req: &Request, ctx: &Ctx, shutdown: &mut watch::Receiver<bool>) -> io::Result<()> {
    let query = req.query.as_str();
    let page = &req.path["/s4c/".len()..];
    match (req.method.as_str(), page) {
        ("POST", "upload") => {
            let field = query_param(query, "field").unwrap_or_default();
            let name = query_param(query, "name").map(percent_decode).unwrap_or_default();
            if field.is_empty() || field.len() > 16 || !field.bytes().all(|b| b.is_ascii_lowercase()) {
                return respond(stream, "400 Bad Request", "text/plain", "", b"bad field").await;
            }
            let entry = UploadEntry { field: field.to_string(), name, bytes: req.body.len() as u64, sha256: sha256_hex(&req.body) };
            ctx.state.lock().expect("fixture state poisoned").s4c_uploads.push(entry);
            respond(stream, "200 OK", "text/plain", "", b"ok").await
        }
        ("GET", "uploads") => html(stream, &uploads_page(&ctx.second_origin)).await,
        ("GET", "upload-frame") => html(stream, &upload_frame_page()).await,
        ("GET", "send") => {
            let bytes = query_param(query, "bytes").and_then(|v| v.parse::<usize>().ok()).unwrap_or(1024).min(MAX_SEND);
            let to = if query_param(query, "to") == Some("denied") { ctx.denied_origin.as_str() } else { "" };
            let auto = query_param(query, "auto") == Some("1");
            let delay = query_param(query, "delay").and_then(|v| v.parse().ok()).unwrap_or(0);
            html(stream, &send_page(query_param(query, "kind").unwrap_or("text"), bytes, to, delay, auto)).await
        }
        ("GET", "downloads") => html(stream, &downloads_page()).await,
        ("GET", "print") => {
            let (card, frame) = (query_param(query, "card") == Some("1"), query_param(query, "frame") == Some("1"));
            let frames = query_param(query, "frames").and_then(|v| v.parse::<usize>().ok()).unwrap_or(0).min(MAX_PRINT_FRAMES);
            html(stream, &print_page(card, frame, frames, &ctx.second_origin)).await
        }
        ("GET", "card-frame") => {
            html(stream, &shell("Card", r#"<label>Card number <input id="card" autocomplete="cc-number"></label>"#, "")).await
        }
        ("GET", "doc.pdf") => respond(stream, "200 OK", "application/pdf", "", &pdf_bytes(DOC_PDF_PAGES)).await,
        ("GET", "dl/report") => attachment(stream, "text/csv", "report.csv", REPORT_CSV).await,
        // A name that tries to climb out of the folder and hide itself.
        ("GET", "dl/evil") => attachment(stream, "text/plain", "../../.bashrc", b"echo hello\n").await,
        // An ELF header under a PDF's name.
        ("GET", "dl/invoice") => {
            let mut b = b"\x7fELF\x02\x01\x01\0".to_vec();
            b.extend_from_slice(&[0u8; 120]);
            attachment(stream, "application/pdf", "invoice.pdf", &b).await
        }
        ("GET", "dl/big") => {
            let n = query_param(query, "bytes").and_then(|v| v.parse::<usize>().ok()).unwrap_or(2 * 1024 * 1024).min(64 << 20);
            let declared = query_param(query, "unknown") != Some("1");
            big(stream, n, declared, shutdown).await
        }
        ("GET", "dl/slow") => partial(stream, "slow.bin", SLOW_TOTAL, SLOW_SENT, shutdown, true).await,
        ("GET", "dl/cut") => partial(stream, "cut.bin", CUT_TOTAL, CUT_SENT, shutdown, false).await,
        _ => respond(stream, "404 Not Found", "text/plain", "", b"not found").await,
    }
}

async fn html(stream: &mut TcpStream, body: &str) -> io::Result<()> {
    respond(stream, "200 OK", "text/html; charset=utf-8", "", body.as_bytes()).await
}

async fn attachment(stream: &mut TcpStream, ty: &str, name: &str, body: &[u8]) -> io::Result<()> {
    respond(stream, "200 OK", ty, &format!("Content-Disposition: attachment; filename=\"{name}\"\r\n"), body).await
}

/// `big`: `n` pattern bytes as `big.bin`, with or without `Content-Length`
/// (without, the browser learns the size only as bytes arrive).
async fn big(stream: &mut TcpStream, n: usize, declared: bool, shutdown: &mut watch::Receiver<bool>) -> io::Result<()> {
    let len = if declared { format!("Content-Length: {n}\r\n") } else { String::new() };
    let head = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nContent-Disposition: attachment; filename=\"big.bin\"\r\n{len}Cache-Control: no-store\r\nConnection: close\r\n\r\n"
    );
    stream.write_all(head.as_bytes()).await?;
    let mut sent = 0;
    while sent < n {
        if *shutdown.borrow() {
            return Ok(());
        }
        let k = (n - sent).min(64 * 1024);
        let chunk: Vec<u8> = (sent..sent + k).map(pattern).collect();
        // The browser cancelling closes the connection: stop quietly.
        if stream.write_all(&chunk).await.is_err() {
            return Ok(());
        }
        sent += k;
    }
    stream.flush().await
}

/// Declare `total` bytes, send `sent` of them, then either hold the rest back
/// (`hold`, until the fixture stops or a minute passes) or close at once.
async fn partial(
    stream: &mut TcpStream,
    name: &str,
    total: usize,
    sent: usize,
    shutdown: &mut watch::Receiver<bool>,
    hold: bool,
) -> io::Result<()> {
    let head = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nContent-Disposition: attachment; filename=\"{name}\"\r\nContent-Length: {total}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n"
    );
    stream.write_all(head.as_bytes()).await?;
    let chunk: Vec<u8> = (0..sent).map(pattern).collect();
    stream.write_all(&chunk).await?;
    stream.flush().await?;
    if hold {
        tokio::select! {
            _ = tokio::time::sleep(SLOW_FOR) => {}
            _ = shutdown.changed() => {}
        }
    }
    // Closing short of Content-Length interrupts the download.
    stream.shutdown().await
}

fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%'
            && i + 2 < b.len()
            && let Ok(v) = u8::from_str_radix(std::str::from_utf8(&b[i + 1..i + 3]).unwrap_or("zz"), 16)
        {
            out.push(v);
            i += 3;
        } else {
            out.push(if b[i] == b'+' { b' ' } else { b[i] });
            i += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// A minimal, valid PDF with `pages` pages (one line of text each) and a
/// correct cross-reference table.
pub fn pdf_bytes(pages: u64) -> Vec<u8> {
    let mut objs: Vec<String> = Vec::new();
    let kids: Vec<String> = (0..pages).map(|i| format!("{} 0 R", 4 + 2 * i)).collect();
    objs.push("<< /Type /Catalog /Pages 2 0 R >>".into());
    objs.push(format!("<< /Type /Pages /Kids [{}] /Count {pages} >>", kids.join(" ")));
    objs.push("<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".into());
    for i in 0..pages {
        let content = format!("BT /F1 24 Tf 72 700 Td (Fixture page {}) Tj ET", i + 1);
        objs.push(format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << /Font << /F1 3 0 R >> >> /Contents {} 0 R >>",
            5 + 2 * i
        ));
        objs.push(format!("<< /Length {} >>\nstream\n{content}\nendstream", content.len()));
    }
    let mut out = b"%PDF-1.4\n".to_vec();
    let mut offsets = Vec::new();
    for (i, o) in objs.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n{o}\nendobj\n", i + 1).as_bytes());
    }
    let xref = out.len();
    out.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f \n", objs.len() + 1).as_bytes());
    for off in offsets {
        out.extend_from_slice(format!("{off:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(format!("trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n", objs.len() + 1).as_bytes());
    out
}

fn shell(title: &str, body: &str, script: &str) -> String {
    format!(
        "<!doctype html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n<title>{title}</title>\n<link rel=\"icon\" href=\"data:,\">\n<style>body{{font:16px/1.4 system-ui,sans-serif;margin:16px}} iframe{{width:420px;height:180px;border:1px solid #888;display:block;margin:8px 0}} label{{display:block;margin:6px 0}}</style>\n</head>\n<body>\n{body}\n<script>\n{script}\n</script>\n</body>\n</html>\n"
    )
}

/// Shared upload script: "Send" posts every chosen file of the listed inputs
/// and then says how many went.
const SEND_JS: &str = r#"
async function send(ids) {
  let n = 0;
  for (const id of ids) {
    const input = document.getElementById(id);
    for (const f of Array.from(input.files)) {
      const r = await fetch('/s4c/upload?field=' + id + '&name=' + encodeURIComponent(f.name), { method: 'POST', body: f });
      if (r.ok) n++;
    }
  }
  document.getElementById('status').textContent = 'Sent ' + n + (n === 1 ? ' file' : ' files');
}
function show(input) {
  input.addEventListener('change', () => {
    const names = Array.from(input.files).map((f) => f.name).join(', ');
    document.getElementById(input.id + '-chosen').textContent = names ? 'Chosen: ' + names : 'Nothing chosen';
  });
}
"#;

/// `/s4c/uploads`: a single-file input, a multiple-file input, a hidden input
/// opened by a button (the chooser path), a disabled input and a cross-site
/// frame with its own input.
fn uploads_page(second: &str) -> String {
    let body = format!(
        r#"<h1>Uploads</h1>
<label>Receipt <input type="file" id="receipt"></label>
<p id="receipt-chosen">Nothing chosen</p>
<label>Photos <input type="file" id="photos" multiple></label>
<p id="photos-chosen">Nothing chosen</p>
<input type="file" id="hidden" hidden aria-hidden="true">
<button type="button" id="attach">Attach a document</button>
<p id="hidden-chosen">Nothing chosen</p>
<label>Archive <input type="file" id="archive" disabled></label>
<button type="button" id="send">Send</button>
<p role="status" id="status">Nothing sent</p>
<iframe title="Framed upload" src="{second}/s4c/upload-frame"></iframe>"#
    );
    let script = format!(
        r#"{SEND_JS}
for (const id of ['receipt', 'photos', 'hidden']) show(document.getElementById(id));
document.getElementById('attach').addEventListener('click', () => document.getElementById('hidden').click());
document.getElementById('send').addEventListener('click', () => send(['receipt', 'photos', 'hidden']));
"#
    );
    shell("Uploads", &body, &script)
}

/// `/s4c/upload-frame`: the framed input (served from the second site).
fn upload_frame_page() -> String {
    let body = r#"<label>Statement <input type="file" id="framed"></label>
<p id="framed-chosen">Nothing chosen</p>
<button type="button" id="send-framed">Send statement</button>
<p role="status" id="status">Nothing sent</p>"#;
    let script = format!(
        r#"{SEND_JS}
show(document.getElementById('framed'));
document.getElementById('send-framed').addEventListener('click', () => send(['framed']));
"#
    );
    shell("Framed upload", body, &script)
}

/// `/s4c/send?kind=K&bytes=N&to=denied`: a page whose own request has a body of
/// N bytes. "Send" posts it to `/s4c/upload?field=send` (on the denied origin
/// with `to=denied`) and says "Sent" or "Not sent". Kinds: `text` (N times
/// `A`), `binary` (N zero bytes, which the browser's request event writes in
/// its longest form), `headers` (one header of N bytes instead of a body) and
/// `form` (a form navigation with N times `A` in the field `t`). With `delay=MS` the
/// request (not a form) starts that long after the click. With `auto=1` the
/// page sends by itself shortly after it loads. "Count" shows that the page still
/// answers. The page reads the answer to its request: one left unread counts
/// as in flight, so the page would never look quiet.
fn send_page(kind: &str, bytes: usize, to: &str, delay: u32, auto: bool) -> String {
    let url = format!("{to}/s4c/upload?field=send");
    let send = match kind {
        "binary" => format!("fetch('{url}', {{ method: 'POST', body: new Uint8Array({bytes}) }})"),
        "headers" => format!("fetch('{url}', {{ method: 'POST', headers: {{ 'X-Long': 'A'.repeat({bytes}) }} }})"),
        _ => format!("fetch('{url}', {{ method: 'POST', body: 'A'.repeat({bytes}) }})"),
    };
    let body = format!(
        r#"<h1>Send</h1>
<form method="post" action="{url}" id="form"><input type="hidden" name="t" id="t"></form>
<button type="button" id="send">Send</button>
<button type="button" id="count">Count</button>
<p role="status" id="status">Nothing sent</p>
<p id="counted">Counted 0</p>"#
    );
    let script = if kind == "form" {
        format!(
            "document.getElementById('send').addEventListener('click', () => {{\n  document.getElementById('t').value = 'A'.repeat({bytes});\n  document.getElementById('form').submit();\n}});"
        )
    } else {
        format!(
            "const say = (t) => {{ document.getElementById('status').textContent = t; }};\ndocument.getElementById('send').addEventListener('click', () => {{\n  setTimeout(() => {send}.then((r) => r.text().then(() => say(r.ok ? 'Sent' : 'Not sent')), () => say('Not sent')), {delay});\n}});"
        )
    };
    let count = "let n = 0;\ndocument.getElementById('count').addEventListener('click', () => { document.getElementById('counted').textContent = 'Counted ' + ++n; });";
    let auto = if auto { "addEventListener('load', () => setTimeout(() => document.getElementById('send').click(), 300));" } else { "" };
    shell("Send", &body, &format!("{script}\n{count}\n{auto}"))
}

/// `/s4c/downloads`: one link per download case, plus a script-made file.
fn downloads_page() -> String {
    let body = r#"<h1>Downloads</h1>
<ul>
<li><a id="report" href="/s4c/dl/report">Download report</a></li>
<li><a id="evil" href="/s4c/dl/evil">Download settings</a></li>
<li><a id="invoice" href="/s4c/dl/invoice">Download invoice</a></li>
<li><a id="big" href="/s4c/dl/big">Download archive</a></li>
<li><a id="big-unknown" href="/s4c/dl/big?unknown=1">Download archive (streamed)</a></li>
<li><a id="slow" href="/s4c/dl/slow">Download large file</a></li>
<li><a id="cut" href="/s4c/dl/cut">Download backup</a></li>
<li><a id="doc" href="/s4c/doc.pdf">Open statement (PDF)</a></li>
</ul>
<button type="button" id="export">Export notes</button>
<p role="status" id="status">Ready</p>"#;
    let script = r#"
document.getElementById('export').addEventListener('click', () => {
  const blob = new Blob(['Notes exported by the page\n'], { type: 'text/plain' });
  const a = document.createElement('a');
  a.href = URL.createObjectURL(blob);
  a.download = 'notes.txt';
  document.body.append(a);
  a.click();
  a.remove();
  document.getElementById('status').textContent = 'Exported';
});
"#;
    shell("Downloads", body, script)
}

/// Most empty second-site frames `/s4c/print?frames=N` adds.
const MAX_PRINT_FRAMES: usize = 40;

/// `/s4c/print`: exactly [`PRINT_PAGES`] printed pages. `card=1` adds a
/// card-number field (a protected field); `frame=1` adds one inside a frame
/// from the second site. `frames=N` adds N empty second-site frames (more
/// than a tab observes, so the print check cannot cover them all). Page
/// counts are graded only without any of these.
fn print_page(card: bool, frame: bool, frames: usize, second: &str) -> String {
    let mut body = String::from(
        "<style>@page{margin:0.5in} section{break-after:page;height:9in;overflow:hidden} section:last-child{break-after:auto}</style>\n",
    );
    if card {
        body.push_str("<label>Card number <input id=\"card\" autocomplete=\"cc-number\"></label>\n");
    }
    if frame {
        body.push_str(&format!("<iframe title=\"Payment\" src=\"{second}/s4c/card-frame\"></iframe>\n"));
    }
    for i in 0..frames {
        body.push_str(&format!(
            "<iframe title=\"Filler {i}\" src=\"{second}/s4c/card-frame?n={i}\" width=\"40\" height=\"20\"></iframe>\n"
        ));
    }
    for i in 1..=PRINT_PAGES {
        body.push_str(&format!("<section><h1>Printed page {i}</h1><p>Line for page {i}.</p></section>\n"));
    }
    shell("Print me", &body, "")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_fixture_pdf_has_its_pages() {
        let b = pdf_bytes(DOC_PDF_PAGES);
        let s = String::from_utf8_lossy(&b);
        assert!(s.starts_with("%PDF-1.4"));
        assert_eq!(s.matches("/Type /Page ").count() as u64, DOC_PDF_PAGES);
        // The xref offsets point at the objects.
        let at: usize = s.rsplit("startxref\n").next().unwrap().lines().next().unwrap().parse().unwrap();
        assert!(s[at..].starts_with("xref"));
    }

    #[test]
    fn names_decode_and_patterns_are_not_zero() {
        assert_eq!(percent_decode("a%20b+c.txt"), "a b c.txt");
        assert_eq!(percent_decode("bad%zz"), "bad%zz");
        assert!((0..10_000).all(|i| pattern(i) != 0));
        assert_eq!(sha256_hex(b"abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    }
}

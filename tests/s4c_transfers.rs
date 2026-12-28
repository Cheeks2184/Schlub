//! S4c browser tests: uploads, downloads and printing under operator file
//! grants (`docs/s4c.md`, roadmap S4c).
//!
//! Every test drives a real Chromium against the loopback fixture's `/s4c/`
//! pages. Nothing is graded on Schlub's word alone:
//!
//! * an upload is checked against the SHA-256 the **fixture server** computed
//!   from the bytes it received;
//! * a download is checked against bytes the fixture is known to serve, read
//!   back from the operator's folder by the test and hashed by the test (and,
//!   once per run, by `sha256sum`);
//! * a printed PDF's pages are counted by the test's own structural count and,
//!   where installed, by `pdfinfo`.
//!
//! | S4c requirement | tests |
//! |---|---|
//! | granted uploads through visible inputs, several files, a chooser and a cross-site frame; downloads with an independent digest; printing with an independent page count. Ten seeded runs, alternating the stdio and MCP adapters | `seeded_transfers_across_adapters` |
//! | duplicate names are numbered, an existing file is never replaced, hostile names stay in the folder | `collected_names_never_replace_or_escape` |
//! | a replaced download folder does not redirect writes | `a_replaced_folder_does_not_redirect_collection` |
//! | oversized, interrupted and cancelled downloads leave nothing behind | `failed_downloads_leave_nothing` |
//! | content and name must agree | `a_program_named_like_a_pdf_is_not_kept_as_one` |
//! | no grants: no file tool, refused downloads, refused requests | `without_grants_transfers_are_off` |
//! | grants expire; a changed file is not sent | `expired_grants_and_changed_files_are_refused` |
//! | unsafe grants are refused at launch | `unsafe_grants_are_refused_at_launch` |
//! | `downloadComplete` in `wait` and `expect`; download navigation | `download_complete_and_pdf_navigation` |
//! | PDF text is refused, not guessed; `tab` refused on session kinds | `pdf_text_is_refused` |
//! | printing never exports a protected value (page or cross-site frame) | `printing_refuses_protected_values` |
//!
//! Requires a supported Chromium (`SCHLUB_TEST_ENGINE` selects one). Never
//! silently skipped.

use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use schlub::client::{Call, Client};
use schlub_fixture::Fixture;
use schlub_fixture::s4c::{self, UploadEntry};
use serde_json::{Map, Value, json};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader, Lines};
use tokio::process::{Child, ChildStdin, ChildStdout, Command};

fn exe() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_schlub"))
}

fn engine() -> Option<String> {
    std::env::var("SCHLUB_TEST_ENGINE").ok().filter(|e| !e.is_empty())
}

/// A fresh folder owned by this user, removed on drop.
struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> TempDir {
        static N: AtomicU64 = AtomicU64::new(0);
        let p = std::env::temp_dir().join(format!("schlub-s4c-{}-{tag}-{}", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        TempDir(p)
    }

    fn path(&self) -> &Path {
        &self.0
    }

    /// Sorted names in the folder.
    fn names(&self) -> Vec<String> {
        names_in(&self.0)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        // A folder used as a session's TMPDIR can still hold its data root for
        // a moment after the session is dropped: the controller removes it as
        // it exits, which can race this removal and leave the folder behind.
        // Retry briefly instead of leaking it into the system temp directory.
        for _ in 0..50 {
            match std::fs::remove_dir_all(&self.0) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => std::thread::sleep(Duration::from_millis(100)),
                _ => return,
            }
        }
    }
}

fn names_in(p: &Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(p)
        .map(|r| r.filter_map(|e| Some(e.ok()?.file_name().to_string_lossy().into_owned())).collect())
        .unwrap_or_default();
    v.sort();
    v
}

/// The operator's launch-time grants for one session.
#[derive(Default, Clone)]
struct Grants {
    uploads: Vec<(String, PathBuf)>,
    download_dir: Option<PathBuf>,
    max_bytes: Option<u64>,
    ttl: Option<u64>,
    /// MCP only: the controller's `TMPDIR`, so a test can look inside the
    /// session's data root (quarantine) from outside.
    tmpdir: Option<PathBuf>,
}

impl Grants {
    fn any(&self) -> bool {
        !self.uploads.is_empty() || self.download_dir.is_some()
    }

    fn args(&self) -> Vec<String> {
        let mut a = Vec::new();
        for (n, p) in &self.uploads {
            a.push("--upload".into());
            a.push(format!("{n}={}", p.display()));
        }
        if let Some(d) = &self.download_dir {
            a.push("--download-dir".into());
            a.push(d.display().to_string());
        }
        if let Some(m) = self.max_bytes {
            a.push("--transfer-max-bytes".into());
            a.push(m.to_string());
        }
        if let Some(t) = self.ttl {
            a.push("--grant-ttl".into());
            a.push(t.to_string());
        }
        a
    }
}

// ---------------------------------------------------------------------------
// Adapters: the Rust client over `stdio`, or a minimal MCP peer.

const MODERN: &str = "2026-07-28";

struct McpPeer {
    _child: Child,
    stdin: ChildStdin,
    lines: Lines<BufReader<ChildStdout>>,
    next: i64,
}

/// A peer that goes out of scope ends its controller with SIGTERM, which
/// still closes the browser and removes the data root; SIGKILL (the old
/// `kill_on_drop`) left one root per session behind in `$TMPDIR`.
impl Drop for McpPeer {
    fn drop(&mut self) {
        if let Some(pid) = self._child.id() {
            // SAFETY: plain kill(2) on our own unreaped child.
            unsafe { libc::kill(pid as i32, libc::SIGTERM) };
        }
    }
}

impl McpPeer {
    async fn request(&mut self, method: &str, params: Value) -> Value {
        self.next += 1;
        let id = self.next;
        let msg = json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params});
        self.stdin.write_all(&serde_json::to_vec(&msg).unwrap()).await.unwrap();
        self.stdin.write_all(b"\n").await.unwrap();
        self.stdin.flush().await.unwrap();
        let line = tokio::time::timeout(Duration::from_secs(90), self.lines.next_line())
            .await
            .expect("no MCP response within 90 s")
            .unwrap()
            .expect("MCP server ended");
        let r: Value = serde_json::from_str(&line).unwrap();
        assert_eq!(r["id"], id, "{r}");
        r
    }

    async fn tool_names(&mut self) -> Vec<String> {
        let r = self.request("tools/list", json!({"_meta": {"io.modelcontextprotocol/protocolVersion": MODERN}})).await;
        r["result"]["tools"].as_array().unwrap().iter().map(|t| t["name"].as_str().unwrap().to_string()).collect()
    }
}

enum Driver {
    Stdio(Client),
    Mcp(Box<McpPeer>),
}

static IDS: AtomicU64 = AtomicU64::new(0);

/// One session under test, on either adapter.
struct S {
    fx: Fixture,
    d: tokio::sync::Mutex<Driver>,
}

impl S {
    async fn start(g: &Grants, mcp: bool) -> S {
        let fx = Fixture::start().await.expect("fixture starts");
        S::start_with(fx, g, mcp).await
    }

    async fn start_with(fx: Fixture, g: &Grants, mcp: bool) -> S {
        let d = if mcp {
            let mut cmd = Command::new(exe());
            cmd.args(["mcp", "--allow-origin", &fx.allowed_origin(), "--allow-origin", &fx.second_origin()]);
            if let Some(e) = engine() {
                cmd.args(["--engine", &e]);
            }
            cmd.args(g.args());
            // Two sites are allowed, so file grants name the sites that may
            // take part (S5); both do here (the framed upload is on the second).
            if g.any() {
                cmd.args(["--transfer-origin", &fx.allowed_origin(), "--transfer-origin", &fx.second_origin()]);
            }
            if let Some(t) = &g.tmpdir {
                cmd.env("TMPDIR", t);
            }
            let mut child = cmd.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::inherit()).spawn().unwrap();
            let stdin = child.stdin.take().unwrap();
            let lines = BufReader::new(child.stdout.take().unwrap()).lines();
            Driver::Mcp(Box::new(McpPeer { _child: child, stdin, lines, next: 0 }))
        } else {
            assert!(g.tmpdir.is_none(), "TMPDIR is set only for MCP sessions");
            let mut b = Client::builder(exe()).allow_origin(&fx.allowed_origin()).allow_origin(&fx.second_origin());
            if let Some(e) = engine() {
                b = b.engine(&e);
            }
            for (n, p) in &g.uploads {
                b = b.upload(n, p);
            }
            if let Some(d) = &g.download_dir {
                b = b.download_dir(d);
            }
            if let Some(m) = g.max_bytes {
                b = b.transfer_max_bytes(m);
            }
            if let Some(t) = g.ttl {
                b = b.grant_ttl(t);
            }
            if g.any() {
                b = b.transfer_origin(&fx.allowed_origin()).transfer_origin(&fx.second_origin());
            }
            Driver::Stdio(b.spawn().await.expect("controller starts"))
        };
        S { fx, d: tokio::sync::Mutex::new(d) }
    }

    /// Call an operation; returns the outcome as JSON. A `timeoutMs` key in
    /// `args` is the request's own timeout.
    async fn call(&self, op: &str, mut args: Value) -> Value {
        let timeout = args.as_object_mut().and_then(|m| m.remove("timeoutMs")).and_then(|v| v.as_u64());
        let id = format!("s4c-{}", IDS.fetch_add(1, Ordering::Relaxed));
        let mut d = self.d.lock().await;
        match &mut *d {
            Driver::Stdio(c) => {
                let mut call = Call::new(op, args).with_id(&id);
                if let Some(ms) = timeout {
                    call = call.with_timeout(Duration::from_millis(ms));
                }
                serde_json::to_value(c.call(call).await.expect("transport works")).unwrap()
            }
            Driver::Mcp(p) => {
                let mut a: Map<String, Value> = args.as_object().cloned().unwrap_or_default();
                a.insert("id".into(), json!(id));
                if let Some(ms) = timeout {
                    a.insert("timeoutMs".into(), json!(ms));
                }
                let r = p
                    .request(
                        "tools/call",
                        json!({"_meta": {"io.modelcontextprotocol/protocolVersion": MODERN}, "name": format!("schlub_{op}"), "arguments": a}),
                    )
                    .await;
                let res = r.get("result").unwrap_or_else(|| panic!("tools/call failed at the protocol level: {r}"));
                // The text copy: the only one by default since S13 (`single-copy`).
                let o: Value = serde_json::from_str(res["content"][0]["text"].as_str().expect("text content")).unwrap();
                assert_eq!(res["isError"], json!(o["ok"] != json!(true)), "{res}");
                o
            }
        }
    }

    async fn ok(&self, op: &str, args: Value) -> Value {
        let o = self.call(op, args.clone()).await;
        assert_eq!(o["ok"], true, "{op} {args} failed: {o}");
        o
    }

    async fn go(&self, page: &str) {
        self.ok("navigate", json!({"kind": "go", "url": self.fx.s4c_url(page)})).await;
    }

    async fn file(&self, args: Value) -> Value {
        self.call("file", args).await
    }

    async fn tool_names(&self) -> Option<Vec<String>> {
        match &mut *self.d.lock().await {
            Driver::Mcp(p) => Some(p.tool_names().await),
            Driver::Stdio(_) => None,
        }
    }

    /// Uploads the server received, waiting (bounded) for `n`.
    async fn uploads(&self, n: usize) -> Vec<UploadEntry> {
        let end = tokio::time::Instant::now() + Duration::from_secs(5);
        loop {
            let u = self.fx.snapshot().s4c_uploads;
            if u.len() >= n || tokio::time::Instant::now() > end {
                return u;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    }

    /// Click a control and wait for the download it starts to complete;
    /// returns that download's handle.
    async fn download(&self, name: &str) -> String {
        let o = self
            .ok(
                "act",
                json!({"kind": "click", "target": {"role": "link", "name": name}, "expect": {"kind": "downloadComplete"}, "timeoutMs": 20000}),
            )
            .await;
        assert_eq!(o["effect"], "verified", "{o}");
        let d = o["data"]["downloads"].as_array().unwrap_or_else(|| panic!("the click reports its download: {o}"));
        assert_eq!(d.len(), 1, "{o}");
        d[0]["handle"].as_str().unwrap().to_string()
    }

    async fn collect(&self, handle: &str, name: Option<&str>) -> Value {
        let mut a = json!({"kind": "collect", "handle": handle});
        if let Some(n) = name {
            a["name"] = json!(n);
        }
        self.file(a).await
    }

    /// The transfer record with this handle.
    async fn transfer(&self, handle: &str) -> Value {
        let l = self.ok("file", json!({"kind": "downloads"})).await;
        l["data"]["transfers"].as_array().unwrap().iter().find(|t| t["handle"] == handle).cloned().unwrap_or(Value::Null)
    }

    /// The transfer record with this handle once it is no longer `inProgress` or
    /// `checking` (its decision has been made). Bounded at 20 s; on timeout the
    /// last record is returned so the caller's assertion shows it.
    async fn transfer_settled(&self, handle: &str) -> Value {
        let end = tokio::time::Instant::now() + Duration::from_secs(20);
        loop {
            let t = self.transfer(handle).await;
            let pending = matches!(t["state"].as_str(), Some("inProgress" | "checking") | None);
            if !pending || tokio::time::Instant::now() > end {
                return t;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    }

    /// Frame handle of the `<iframe>` with this title.
    async fn frame(&self, title: &str) -> String {
        let v = self.ok("observe", json!({"view": "structure"})).await;
        v["data"]["nodes"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["role"] == "frame" && r["name"] == title)
            .and_then(|r| r["holds"].as_str())
            .unwrap_or_else(|| panic!("no frame {title}: {v}"))
            .to_string()
    }
}

/// Deterministic pseudo-random bytes for a seed (xorshift; not crypto).
fn seeded_bytes(seed: u64, len: usize) -> Vec<u8> {
    let mut x = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
    (0..len)
        .map(|_| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            x as u8
        })
        .collect()
}

fn write(dir: &Path, name: &str, bytes: &[u8]) -> PathBuf {
    let p = dir.join(name);
    std::fs::write(&p, bytes).unwrap();
    p
}

/// Pages in a PDF, counted by this test (independently of Schlub): page
/// objects in the file's text, which holds for the uncompressed object
/// tables Chrome and the fixture write.
fn count_pages(pdf: &[u8]) -> u64 {
    let s = String::from_utf8_lossy(pdf);
    let mut n = 0;
    let mut rest = s.as_ref();
    while let Some(i) = rest.find("/Type") {
        rest = rest[i + 5..].trim_start();
        if let Some(r) = rest.strip_prefix("/Page")
            && !r.starts_with('s')
        {
            n += 1;
        }
    }
    n
}

/// `pdfinfo`'s page count, when poppler-utils is installed.
fn pdfinfo_pages(p: &Path) -> Option<u64> {
    let out = std::process::Command::new("pdfinfo").arg(p).output().ok()?;
    let s = String::from_utf8_lossy(&out.stdout);
    s.lines().find_map(|l| l.strip_prefix("Pages:")).and_then(|v| v.trim().parse().ok())
}

/// Files in every session quarantine under `tmp` (`schlub-*/transfers/q`).
fn quarantine_files(tmp: &Path) -> Vec<String> {
    let mut out = Vec::new();
    for root in names_in(tmp) {
        let q = tmp.join(&root).join("transfers/q");
        out.extend(names_in(&q).into_iter().map(|n| format!("{root}/{n}")));
    }
    out
}

fn sha256sum(p: &Path) -> String {
    let out = std::process::Command::new("sha256sum").arg(p).output().expect("sha256sum runs");
    String::from_utf8_lossy(&out.stdout).split_whitespace().next().unwrap_or_default().to_string()
}

fn sha_of_file(p: &Path) -> String {
    s4c::sha256_hex(&std::fs::read(p).unwrap_or_else(|e| panic!("{}: {e}", p.display())))
}

// ---------------------------------------------------------------------------

/// The mandatory flows, ten seeded runs, alternating adapters (even seeds on
/// stdio through the Rust client, odd seeds on MCP).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn seeded_transfers_across_adapters() {
    let mut pdfinfo_checked = false;
    for seed in 0..10u64 {
        let mcp = seed % 2 == 1;
        let src = TempDir::new("src");
        let out = TempDir::new("out");
        // Different sizes and contents each run; one name has a space.
        let files = [
            ("receipt", format!("receipt-{seed}.pdf"), seeded_bytes(seed * 10 + 1, 1000 + 997 * seed as usize)),
            ("photo-a", format!("photo a {seed}.png"), seeded_bytes(seed * 10 + 2, 70_000 + 13 * seed as usize)),
            ("photo-b", format!("photo-b-{seed}.png"), seeded_bytes(seed * 10 + 3, 1)),
            ("doc", format!("doc-{seed}.txt"), seeded_bytes(seed * 10 + 4, 200_000 + seed as usize)),
            ("statement", format!("statement-{seed}.csv"), seeded_bytes(seed * 10 + 5, 4096)),
        ];
        let g = Grants {
            uploads: files.iter().map(|(n, f, b)| (n.to_string(), write(src.path(), f, b))).collect(),
            download_dir: Some(out.path().to_path_buf()),
            ..Grants::default()
        };
        let s = S::start(&g, mcp).await;
        let tag = format!("seed {seed} ({})", if mcp { "mcp" } else { "stdio" });

        if let Some(tools) = s.tool_names().await {
            assert!(tools.contains(&"schlub_file".to_string()), "{tag}: granted sessions list the file tool: {tools:?}");
        }
        // describe shows the grants by name, never by path.
        let d = s.ok("describe", json!({})).await;
        let shown = d["data"]["grants"]["files"].to_string();
        assert!(shown.contains("\"receipt\"") && !shown.contains(src.path().to_str().unwrap()), "{tag}: {shown}");

        // ---- uploads: a visible input, several files, a chooser, a frame.
        s.go("uploads").await;
        let one = s.file(json!({"kind": "upload", "target": {"label": "Receipt"}, "files": ["receipt"]})).await;
        assert_eq!((one["ok"].clone(), one["effect"].clone()), (json!(true), json!("verified")), "{tag}: {one}");
        assert_eq!(one["data"]["via"], "input", "{tag}: {one}");
        let many = s.file(json!({"kind": "upload", "target": {"label": "Photos"}, "files": ["photo-a", "photo-b"]})).await;
        assert_eq!(many["effect"], "verified", "{tag}: {many}");
        let chooser = s.file(json!({"kind": "upload", "target": {"role": "button", "name": "Attach a document"}, "files": ["doc"]})).await;
        assert_eq!((chooser["effect"].clone(), chooser["data"]["via"].clone()), (json!("verified"), json!("chooser")), "{tag}: {chooser}");
        // No "a chooser was refused" warning for the chooser Schlub answered.
        assert!(!chooser.to_string().contains("file_chooser_refused"), "{tag}: {chooser}");
        s.ok("act", json!({"kind": "click", "target": {"role": "button", "name": "Send"}})).await;
        let f = s.frame("Framed upload").await;
        let framed = s.file(json!({"kind": "upload", "target": {"label": "Statement", "frame": f}, "files": ["statement"]})).await;
        assert_eq!(framed["effect"], "verified", "{tag}: {framed}");
        s.ok("act", json!({"kind": "click", "target": {"role": "button", "name": "Send statement", "frame": f}})).await;

        let got = s.uploads(5).await;
        let mut want: Vec<(String, String, u64, String)> = vec![
            ("receipt".into(), files[0].1.clone(), files[0].2.len() as u64, s4c::sha256_hex(&files[0].2)),
            ("photos".into(), files[1].1.clone(), files[1].2.len() as u64, s4c::sha256_hex(&files[1].2)),
            ("photos".into(), files[2].1.clone(), files[2].2.len() as u64, s4c::sha256_hex(&files[2].2)),
            ("hidden".into(), files[3].1.clone(), files[3].2.len() as u64, s4c::sha256_hex(&files[3].2)),
            ("framed".into(), files[4].1.clone(), files[4].2.len() as u64, s4c::sha256_hex(&files[4].2)),
        ];
        let mut have: Vec<(String, String, u64, String)> =
            got.iter().map(|u| (u.field.clone(), u.name.clone(), u.bytes, u.sha256.clone())).collect();
        want.sort();
        have.sort();
        assert_eq!(have, want, "{tag}: the server received exactly the granted bytes");

        // ---- downloads: fixed content, digest checked here.
        s.go("downloads").await;
        let h = s.download("Download report").await;
        let c = s.collect(&h, None).await;
        assert_eq!(
            (c["ok"].clone(), c["effect"].clone(), c["data"]["collected"].clone()),
            (json!(true), json!("verified"), json!("report.csv")),
            "{tag}: {c}"
        );
        let kept = out.path().join("report.csv");
        assert_eq!(sha_of_file(&kept), s4c::sha256_hex(s4c::REPORT_CSV), "{tag}");
        assert_eq!(c["data"]["sha256"], json!(s4c::sha256_hex(s4c::REPORT_CSV)), "{tag}: {c}");
        if seed == 0 {
            assert_eq!(sha256sum(&kept), s4c::sha256_hex(s4c::REPORT_CSV), "an outside tool agrees");
        }
        // A page-made (blob) download.
        let o = s
            .ok("act", json!({"kind": "click", "target": {"role": "button", "name": "Export notes"}, "expect": {"kind": "downloadComplete"}, "timeoutMs": 20000}))
            .await;
        let notes = o["data"]["downloads"][0]["handle"].as_str().unwrap_or_else(|| panic!("{tag}: {o}")).to_string();
        let c = s.ok("file", json!({"kind": "collect", "handle": notes})).await;
        assert_eq!(c["data"]["collected"], "notes.txt", "{tag}: {c}");
        assert_eq!(std::fs::read(out.path().join("notes.txt")).unwrap(), b"Notes exported by the page\n", "{tag}");

        // ---- printing: page count checked here.
        s.go("print").await;
        let p = s.ok("file", json!({"kind": "printPdf"})).await;
        assert_eq!(p["effect"], "none", "{tag}: {p}");
        assert_eq!(p["data"]["pages"], json!(s4c::PRINT_PAGES), "{tag}: {p}");
        let ph = p["data"]["handle"].as_str().unwrap().to_string();
        let c = s.ok("file", json!({"kind": "collect", "handle": ph, "name": format!("printed-{seed}.pdf")})).await;
        let pdf_path = out.path().join(c["data"]["collected"].as_str().unwrap());
        let pdf = std::fs::read(&pdf_path).unwrap();
        assert!(pdf.starts_with(b"%PDF-"), "{tag}");
        assert_eq!(count_pages(&pdf), s4c::PRINT_PAGES, "{tag}: the test's own count");
        assert_eq!(c["data"]["sha256"], json!(s4c::sha256_hex(&pdf)), "{tag}: {c}");
        if let Some(n) = pdfinfo_pages(&pdf_path) {
            assert_eq!(n, s4c::PRINT_PAGES, "{tag}: pdfinfo");
            pdfinfo_checked = true;
        }
        let part = s.ok("file", json!({"kind": "printPdf", "pages": "2-3", "paper": "a4", "landscape": true})).await;
        assert_eq!(part["data"]["pages"], 2, "{tag}: {part}");
        let none = s.file(json!({"kind": "printPdf", "pages": "9"})).await;
        assert_eq!(none["error"]["code"], "invalid_request", "{tag}: {none}");

        // Nothing else reached the folder.
        let mut expected = vec!["notes.txt".to_string(), format!("printed-{seed}.pdf"), "report.csv".to_string()];
        expected.sort();
        assert_eq!(out.names(), expected, "{tag}");
    }
    eprintln!("pdfinfo cross-check: {}", if pdfinfo_checked { "ran" } else { "not installed; the test's own count only" });
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn collected_names_never_replace_or_escape() {
    let root = TempDir::new("names");
    let out = root.path().join("out");
    std::fs::create_dir(&out).unwrap();
    // An existing file with the download's name: it must survive untouched.
    std::fs::write(out.join("report.csv"), b"operator's own file\n").unwrap();
    let g = Grants { download_dir: Some(out.clone()), ..Grants::default() };
    let s = S::start(&g, false).await;
    s.go("downloads").await;

    let d1 = s.download("Download report").await;
    let c1 = s.ok("file", json!({"kind": "collect", "handle": d1})).await;
    assert_eq!(
        (c1["data"]["collected"].clone(), c1["data"]["renamedFrom"].clone()),
        (json!("report (1).csv"), json!("report.csv")),
        "{c1}"
    );
    // The same download again, and a second download of the same file.
    let again = s.ok("file", json!({"kind": "collect", "handle": d1})).await;
    assert_eq!(again["data"]["collected"], "report (2).csv", "{again}");
    let d2 = s.download("Download report").await;
    assert_ne!(d1, d2);
    let c2 = s.ok("file", json!({"kind": "collect", "handle": d2})).await;
    assert_eq!(c2["data"]["collected"], "report (3).csv", "{c2}");
    assert_eq!(std::fs::read(out.join("report.csv")).unwrap(), b"operator's own file\n", "never replaced");
    for n in ["report (1).csv", "report (2).csv", "report (3).csv"] {
        assert_eq!(sha_of_file(&out.join(n)), s4c::sha256_hex(s4c::REPORT_CSV), "{n}");
    }

    // A page name that climbs out of the folder and hides itself.
    let d3 = s.download("Download settings").await;
    let c3 = s.ok("file", json!({"kind": "collect", "handle": d3})).await;
    let kept = c3["data"]["collected"].as_str().unwrap().to_string();
    assert!(!kept.contains('/') && !kept.starts_with('.'), "{c3}");
    assert_eq!(std::fs::read(out.join(&kept)).unwrap(), b"echo hello\n");
    // An agent-chosen name with a path in it stays in the folder too.
    let c4 = s.ok("file", json!({"kind": "collect", "handle": d3, "name": "../escape.txt"})).await;
    let kept4 = c4["data"]["collected"].as_str().unwrap();
    assert!(!kept4.contains('/'), "{c4}");
    assert_eq!(names_in(root.path()), vec!["out".to_string()], "nothing outside the folder");
    let bad = s.file(json!({"kind": "collect", "handle": d3, "name": "..."})).await;
    assert_eq!(bad["error"]["code"], "invalid_request", "{bad}");
    // Copies per session are bounded: collecting again and again stops.
    let mut made = names_in(&out).len() - 1; // without the operator's own file
    let refusal = loop {
        let c = s.file(json!({"kind": "collect", "handle": d1, "name": format!("copy-{made}.csv")})).await;
        if c["ok"] != true {
            break c;
        }
        made += 1;
        assert!(made <= 128, "no bound on copies");
    };
    assert_eq!(refusal["error"]["code"], "budget_exceeded", "{refusal}");
    assert_eq!(made, 128);
    assert_eq!(names_in(&out).len(), 129);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_replaced_folder_does_not_redirect_collection() {
    let root = TempDir::new("swap");
    let out = root.path().join("out");
    let elsewhere = root.path().join("elsewhere");
    std::fs::create_dir(&out).unwrap();
    std::fs::create_dir(&elsewhere).unwrap();
    let g = Grants { download_dir: Some(out.clone()), ..Grants::default() };
    let s = S::start(&g, false).await;
    s.go("downloads").await;
    let d = s.download("Download report").await;
    // After launch, the granted folder moves and a link to another folder
    // takes its name. Schlub holds the folder it checked, not the name.
    std::fs::rename(&out, root.path().join("moved")).unwrap();
    std::os::unix::fs::symlink(&elsewhere, &out).unwrap();
    let c = s.ok("file", json!({"kind": "collect", "handle": d})).await;
    assert_eq!(c["data"]["collected"], "report.csv", "{c}");
    assert!(names_in(&elsewhere).is_empty(), "nothing was written through the link");
    assert_eq!(names_in(&root.path().join("moved")), vec!["report.csv".to_string()]);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn failed_downloads_leave_nothing() {
    let out = TempDir::new("fail");
    let tmp = TempDir::new("fail-tmp");
    // 1 MiB limit: `big` (2 MiB) is over it; `slow` declares exactly 1 MiB.
    // On MCP, with the data root under a folder this test can list.
    let g = Grants {
        download_dir: Some(out.path().to_path_buf()),
        max_bytes: Some(1024 * 1024),
        tmpdir: Some(tmp.path().to_path_buf()),
        ..Grants::default()
    };
    let s = S::start(&g, true).await;
    s.go("downloads").await;

    // An expectation that a download completes, after a click, follows the
    // S4a rule for every unmet expectation after input: `outcome_unknown`
    // (the site's state is not known), with the transfer's failure as the
    // reason and the condition decided false.
    for (link, state) in [("Download archive", "tooLarge"), ("Download archive (streamed)", "tooLarge"), ("Download backup", "interrupted")]
    {
        let o = s
            .call("act", json!({"kind": "click", "target": {"role": "link", "name": link}, "expect": {"kind": "downloadComplete"}, "timeoutMs": 20000}))
            .await;
        assert_eq!(
            (o["ok"].clone(), o["error"]["code"].clone(), o["effect"].clone()),
            (json!(false), json!("outcome_unknown"), json!("unknown")),
            "{link}: {o}"
        );
        let detail = &o["error"]["detail"];
        assert_eq!((detail["last"].clone(), detail["permanent"].clone()), (json!("false"), json!(true)), "{link}: {o}");
        assert!(detail["reason"].as_str().unwrap_or_default().contains(state), "{link}: {o}");
        let list = s.ok("file", json!({"kind": "downloads"})).await;
        let t = list["data"]["transfers"].as_array().unwrap().last().cloned().unwrap();
        assert_eq!(t["state"], state, "{link}: {list}");
        let c = s.collect(t["handle"].as_str().unwrap(), None).await;
        assert_eq!(c["error"]["code"], "transfer_failed", "{c}");
        // `wait` (no input) answers with the transfer's own failure.
        let w = s.call("wait", json!({"until": {"kind": "downloadComplete", "download": t["handle"]}, "timeoutMs": 2000})).await;
        assert_eq!(w["error"]["code"], "transfer_failed", "{w}");
        assert!(quarantine_empty_soon(tmp.path()).await, "{link}: partial file left: {:?}", quarantine_files(tmp.path()));
    }

    // Still arriving: cancel it; the browser confirms.
    let o = s.ok("act", json!({"kind": "click", "target": {"role": "link", "name": "Download large file"}})).await;
    let h = o["data"]["downloads"][0]["handle"].as_str().unwrap_or_else(|| panic!("{o}")).to_string();
    let w = s.call("wait", json!({"until": {"kind": "downloadComplete", "download": h}, "timeoutMs": 800})).await;
    assert_eq!(w["error"]["code"], "deadline", "not complete: {w}");
    let c = s.ok("file", json!({"kind": "cancel", "handle": h})).await;
    assert_eq!((c["effect"].clone(), c["data"]["state"].clone()), (json!("verified"), json!("cancelled")), "{c}");
    let again = s.ok("file", json!({"kind": "cancel", "handle": h})).await;
    assert_eq!(again["effect"], "none", "already stopped: {again}");
    let w = s.call("wait", json!({"until": {"kind": "downloadComplete", "download": h}, "timeoutMs": 5000})).await;
    assert_eq!(w["error"]["code"], "transfer_failed", "a cancelled download never completes: {w}");

    // Quarantine holds nothing for these, on record and on disk, and the
    // folder got nothing.
    assert_eq!(s.ok("file", json!({"kind": "downloads"})).await["data"]["quarantineBytes"], 0);
    assert!(quarantine_empty_soon(tmp.path()).await, "partial files left: {:?}", quarantine_files(tmp.path()));
    assert!(!names_in(tmp.path()).is_empty(), "the session's data root was found");
    assert!(out.names().is_empty(), "{:?}", out.names());
}

/// Whether quarantine under `tmp` is empty within a few seconds (the
/// browser's cancel and Schlub's deletion run after the answer).
async fn quarantine_empty_soon(tmp: &Path) -> bool {
    for _ in 0..50 {
        if quarantine_files(tmp).is_empty() {
            return true;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    false
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn printing_refuses_protected_values() {
    let out = TempDir::new("protect");
    let g = Grants { download_dir: Some(out.path().to_path_buf()), ..Grants::default() };
    let s = S::start(&g, false).await;
    s.go("print?card=1&frame=1").await;
    // Nothing typed yet: printing is fine.
    s.ok("file", json!({"kind": "printPdf"})).await;
    // A card number in the page itself.
    s.ok("act", json!({"kind": "fill", "target": {"label": "Card number"}, "text": "4111111111111111"})).await;
    let p = s.file(json!({"kind": "printPdf"})).await;
    assert_eq!((p["error"]["code"].clone(), p["error"]["detail"]["reason"].clone()), (json!("denied"), json!("protected_values")), "{p}");
    assert_eq!(p["effect"], "none", "{p}");
    // A card number inside a cross-site frame.
    s.go("print?frame=1").await;
    let f = s.frame("Payment").await;
    s.ok("act", json!({"kind": "fill", "target": {"label": "Card number", "frame": f}, "text": "4111111111111111"})).await;
    let p = s.file(json!({"kind": "printPdf"})).await;
    assert_eq!(p["error"]["detail"]["reason"], "protected_values", "{p}");
    // More frames than a tab observes (32 out-of-process frames): the page
    // cannot be checked completely, so it is refused, after a bounded wait.
    s.go("print?frames=33").await;
    let p = s.file(json!({"kind": "printPdf"})).await;
    assert_eq!(
        (p["error"]["code"].clone(), p["error"]["detail"]["reason"].clone()),
        (json!("denied"), json!("protected_unchecked")),
        "{p}"
    );
    assert_eq!(p["effect"], "none", "{p}");
    // Only the first print exists.
    let l = s.ok("file", json!({"kind": "downloads"})).await;
    assert_eq!(l["data"]["transfers"].as_array().unwrap().len(), 1, "{l}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_program_named_like_a_pdf_is_not_kept_as_one() {
    let out = TempDir::new("sniff");
    let g = Grants { download_dir: Some(out.path().to_path_buf()), ..Grants::default() };
    let s = S::start(&g, false).await;
    s.go("downloads").await;
    let d = s.download("Download invoice").await;
    assert_eq!(s.transfer(&d).await["content"], "executable");
    let page_named = s.collect(&d, None).await;
    assert_eq!(page_named["error"]["code"], "denied", "{page_named}");
    let agent_named = s.collect(&d, Some("invoice-copy.pdf")).await;
    assert_eq!(agent_named["error"]["code"], "invalid_request", "{agent_named}");
    assert!(out.names().is_empty());
    let honest = s.ok("file", json!({"kind": "collect", "handle": d, "name": "invoice.bin"})).await;
    assert_eq!(honest["data"]["collected"], "invoice.bin", "{honest}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn without_grants_transfers_are_off() {
    for mcp in [false, true] {
        let s = S::start(&Grants::default(), mcp).await;
        if let Some(tools) = s.tool_names().await {
            assert!(!tools.contains(&"schlub_file".to_string()), "no file tool without grants: {tools:?}");
        }
        s.go("downloads").await;
        // The browser refuses the download, and says so.
        let o = s.ok("act", json!({"kind": "click", "target": {"role": "link", "name": "Download report"}})).await;
        if !mcp {
            let f = s.file(json!({"kind": "downloads"})).await;
            assert_eq!(
                (f["error"]["code"].clone(), f["error"]["detail"]["reason"].clone()),
                (json!("denied"), json!("not_granted")),
                "{f}"
            );
            let u = s.file(json!({"kind": "upload", "target": {"label": "Receipt"}, "files": ["anything"]})).await;
            assert_eq!(u["error"]["code"], "denied", "{u}");
            assert_eq!(u["effect"], "none", "{u}");
            let p = s.file(json!({"kind": "printPdf"})).await;
            assert_eq!(p["error"]["code"], "denied", "{p}");
        }
        let d = o["data"]["downloads"].as_array().cloned().unwrap_or_default();
        assert!(d.iter().all(|x| x["state"] == "refused"), "{o}");
        let w = s.call("wait", json!({"until": {"kind": "downloadComplete"}, "timeoutMs": 3000})).await;
        assert_ne!(w["ok"], true, "a refused download never completes: {w}");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn expired_grants_and_changed_files_are_refused() {
    let src = TempDir::new("chg");
    let out = TempDir::new("chg-out");
    let a = write(src.path(), "a.txt", b"approved\n");
    let b = write(src.path(), "b.txt", b"approved too\n");
    let g = Grants {
        uploads: vec![("a".into(), a.clone()), ("b".into(), b.clone())],
        download_dir: Some(out.path().to_path_buf()),
        ttl: Some(10),
        ..Grants::default()
    };
    let s = S::start(&g, false).await;
    s.go("uploads").await;
    // Changed after launch (same size, new content): not sent.
    std::fs::write(&a, b"tampered\n").unwrap();
    let u = s.file(json!({"kind": "upload", "target": {"label": "Receipt"}, "files": ["a"]})).await;
    assert_eq!((u["error"]["code"].clone(), u["error"]["detail"]["reason"].clone()), (json!("denied"), json!("changed")), "{u}");
    // A refused file does not block the next upload (each attempt is staged apart).
    let ok = s.file(json!({"kind": "upload", "target": {"label": "Photos"}, "files": ["b"]})).await;
    assert_eq!(ok["effect"], "verified", "{ok}");
    let held = s.ok("act", json!({"kind": "click", "target": {"role": "button", "name": "Send"}})).await;
    let _ = held;
    let got = s.uploads(1).await;
    assert_eq!(got.len(), 1, "only the unchanged file reached the server: {got:?}");
    assert_eq!((got[0].field.as_str(), got[0].sha256.clone()), ("photos", s4c::sha256_hex(b"approved too\n")));
    // A file that is not granted.
    let u = s.file(json!({"kind": "upload", "target": {"label": "Receipt"}, "files": ["c"]})).await;
    assert_eq!(u["error"]["detail"]["reason"], "not_granted", "{u}");
    // The TTL passes: every transfer is refused.
    let d = s.ok("describe", json!({})).await;
    let left = d["data"]["grants"]["files"]["expiresInS"].as_u64().unwrap_or_else(|| panic!("{d}"));
    assert!(left <= 10, "{d}");
    tokio::time::sleep(Duration::from_secs(left + 1)).await;
    let u = s.file(json!({"kind": "upload", "target": {"label": "Receipt"}, "files": ["b"]})).await;
    assert_eq!(u["error"]["detail"]["reason"], "expired", "{u}");
    let p = s.file(json!({"kind": "printPdf"})).await;
    assert_eq!(p["error"]["detail"]["reason"], "expired", "{p}");
    s.go("downloads").await;
    let o = s.ok("act", json!({"kind": "click", "target": {"role": "link", "name": "Download report"}})).await;
    let h = o["data"]["downloads"][0]["handle"].as_str().unwrap_or_else(|| panic!("{o}")).to_string();
    // Wait for the transfer's decision (it is not yet `refused` at the click).
    assert_eq!(s.transfer_settled(&h).await["state"], "refused");
    assert!(out.names().is_empty());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn unsafe_grants_are_refused_at_launch() {
    let src = TempDir::new("unsafe");
    let real = write(src.path(), "real.txt", b"x");
    let link = src.path().join("link.txt");
    std::os::unix::fs::symlink(&real, &link).unwrap();
    let dir_link = src.path().join("dir-link");
    std::os::unix::fs::symlink(src.path(), &dir_link).unwrap();
    let big = write(src.path(), "big.bin", &vec![1u8; 2048]);
    let cases: Vec<(Vec<String>, &str)> = vec![
        (vec!["--upload".into(), format!("x={}", link.display())], "symlink upload"),
        (vec!["--upload".into(), format!("x={}", src.path().display())], "folder upload"),
        (vec!["--upload".into(), format!("Bad={}", real.display())], "bad grant name"),
        (vec!["--upload".into(), format!("x={}", real.display()), "--upload".into(), format!("x={}", real.display())], "duplicate name"),
        (vec!["--upload".into(), format!("x={}", big.display()), "--transfer-max-bytes".into(), "1024".into()], "over the limit"),
        (vec!["--download-dir".into(), dir_link.display().to_string()], "symlink folder"),
        (vec!["--download-dir".into(), "/".into()], "a folder another user owns"),
        (vec!["--download-dir".into(), "relative".into()], "relative folder"),
        (vec!["--grant-ttl".into(), "0".into(), "--download-dir".into(), src.path().display().to_string()], "zero ttl"),
    ];
    for (args, what) in cases {
        let out = std::process::Command::new(exe()).arg("stdio").args(&args).stdin(Stdio::null()).output().unwrap();
        assert_eq!(out.status.code(), Some(2), "{what}: {}", String::from_utf8_lossy(&out.stderr));
        assert!(out.stdout.is_empty(), "{what}");
    }
    // One-shot runs cannot hold grants.
    let out =
        std::process::Command::new(exe()).args(["run", "--json", "--download-dir"]).arg(src.path()).stdin(Stdio::null()).output().unwrap();
    assert_eq!(out.status.code(), Some(2), "{}", String::from_utf8_lossy(&out.stderr));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn download_complete_and_pdf_navigation() {
    let out = TempDir::new("nav");
    let g = Grants { download_dir: Some(out.path().to_path_buf()), ..Grants::default() };
    let s = S::start(&g, false).await;
    s.go("downloads").await;
    // `wait` without a handle: the tab's newest download.
    s.ok("act", json!({"kind": "click", "target": {"role": "link", "name": "Download report"}})).await;
    s.ok("wait", json!({"until": {"kind": "downloadComplete"}, "timeoutMs": 20000})).await;
    // A PDF link downloads instead of opening a viewer; the tab stays put.
    let n = s.ok("navigate", json!({"kind": "go", "url": s.fx.s4c_url("doc.pdf"), "timeoutMs": 20000})).await;
    assert_eq!(n["effect"], "dispatched", "{n}");
    assert_eq!(n["data"]["navigated"], false, "{n}");
    let h = n["data"]["download"]["handle"].as_str().unwrap_or_else(|| panic!("{n}")).to_string();
    s.ok("wait", json!({"until": {"kind": "downloadComplete", "download": h}, "timeoutMs": 20000})).await;
    let t = s.transfer(&h).await;
    assert_eq!((t["content"].clone(), t["name"].clone()), (json!("pdf"), json!("doc.pdf")), "{t}");
    let c = s.ok("file", json!({"kind": "collect", "handle": h})).await;
    let p = out.path().join(c["data"]["collected"].as_str().unwrap());
    let bytes = std::fs::read(&p).unwrap();
    assert_eq!(bytes, s4c::pdf_bytes(s4c::DOC_PDF_PAGES));
    assert_eq!(count_pages(&bytes), s4c::DOC_PDF_PAGES);
    if let Some(n) = pdfinfo_pages(&p) {
        assert_eq!(n, s4c::DOC_PDF_PAGES);
    }
    // The page the agent was on is still there.
    let v = s.ok("observe", json!({"view": "text", "maxBytes": 2000})).await;
    assert!(v.to_string().contains("Downloads"), "{v}");
    // Events report downloads on the tab that began them.
    let e = s.ok("events", json!({"after": 0})).await;
    assert!(e.to_string().contains("\"download\""), "{e}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn pdf_text_is_refused() {
    let out = TempDir::new("pdftext");
    let g = Grants { download_dir: Some(out.path().to_path_buf()), ..Grants::default() };
    let s = S::start(&g, true).await;
    // Transfers belong to the session: a tab is refused, not ignored.
    let t = s.file(json!({"kind": "downloads", "tab": "t1"})).await;
    assert_eq!(t["error"]["code"], "invalid_request", "{t}");
    let o = s.file(json!({"kind": "readPdf", "handle": "d1"})).await;
    assert_eq!(o["error"]["code"], "unsupported", "{o}");
    assert_eq!(o["error"]["detail"]["coverage"], "docs/s4c.md#pdf-coverage", "{o}");
}

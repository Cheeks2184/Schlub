//! S5 origin policy (docs/s5.md#origin-policy): page, frame and resource-only
//! origins, the operator's blocked-origin report and a reviewed relaunch, and
//! file transfers bound to sites.
//!
//! Grading never takes Schlub's word for what reached a site: the fixture logs
//! every request per site (`FixtureState::site_paths`), and the tests check
//! there. Three loopback sites: main (`127.0.0.1`), second (`127.0.0.2`) and
//! third (`127.0.0.3`).
//!
//! | Requirement | Test |
//! | --- | --- |
//! | Each kind of access is enforced for navigation, links, new tabs, redirects, frames, loads, redirected loads and a worker; the denied listener receives nothing, not even a preconnect for a denied frame | `three_kinds_of_access` |
//! | Blocked origins are reported per kind of access, granted only after review | `three_kinds_of_access`, `a_reviewed_relaunch_widens_only_what_was_accepted` |
//! | Policy files, transfer sites and their errors are checked at launch | `launch_checks_policy_files_and_transfer_sites` |
//! | Files go only to, and come only from, the granted sites | `transfers_are_bound_to_sites` |
//! | Dedicated, shared and service workers run, under the same policy | `three_kinds_of_access`, `workers_run_under_the_policy` |
//! | Output policy: a marker in queries, fragments, redirects and denied requests reaches no result, link extraction, diagnostic, receipt, replay or report; a link whose target is withheld is still usable through its ref | `addresses_never_carry_a_withheld_marker` |

use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use schlub::client::{Call, Client, ClientBuilder};
use schlub_fixture::Fixture;
use schlub_fixture::s5::{DATA_TEXT, EMBED_TEXT, HOP_TEXT, LIB_TEXT, MARK, SERVICE_TEXT, SHARED_TEXT, TITLE_MARK, WORKER_TEXT};
use serde_json::{Value, json};

fn exe() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_schlub"))
}

fn engine() -> Option<String> {
    std::env::var("SCHLUB_TEST_ENGINE").ok().filter(|e| !e.is_empty())
}

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> TempDir {
        static N: AtomicU64 = AtomicU64::new(0);
        let p = std::env::temp_dir().join(format!("schlub-s5-{}-{tag}-{}", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        TempDir(p)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

static IDS: AtomicU64 = AtomicU64::new(0);

struct S {
    c: Client,
}

impl S {
    async fn start(b: ClientBuilder) -> S {
        let b = match engine() {
            Some(e) => b.engine(&e),
            None => b,
        };
        S { c: b.spawn().await.expect("controller starts") }
    }

    /// Call an operation; a `timeoutMs` key in `args` is the request's own
    /// timeout (the envelope field, not an operation argument).
    async fn call(&self, op: &str, mut args: Value) -> Value {
        let timeout = args.as_object_mut().and_then(|m| m.remove("timeoutMs")).and_then(|v| v.as_u64());
        let id = format!("s5-{}", IDS.fetch_add(1, Ordering::Relaxed));
        let mut call = Call::new(op, args).with_id(&id);
        if let Some(ms) = timeout {
            call = call.with_timeout(Duration::from_millis(ms));
        }
        serde_json::to_value(self.c.call(call).await.expect("transport works")).unwrap()
    }

    async fn ok(&self, op: &str, args: Value) -> Value {
        let o = self.call(op, args.clone()).await;
        assert_eq!(o["ok"], true, "{op} {args} failed: {o}");
        o
    }

    async fn visible(&self, target: Value) -> Value {
        self.call("wait", json!({"until": {"kind": "visible", "target": target}, "timeoutMs": 5000})).await
    }

    /// `file downloads` once `n` download transfers are listed and none is still
    /// `inProgress` or `checking` (bounded at 20 s), then a short settle so a
    /// download that arrives late is listed too. The caller asserts the exact count.
    async fn settled_downloads(&self, n: usize) -> Value {
        let downloads = |l: &Value| -> Vec<Value> {
            l["data"]["transfers"].as_array().unwrap().iter().filter(|t| t["type"] == "download").cloned().collect()
        };
        let end = tokio::time::Instant::now() + Duration::from_secs(20);
        loop {
            let l = self.ok("file", json!({"kind": "downloads"})).await;
            let items = downloads(&l);
            let decided = items.iter().all(|t| !matches!(t["state"].as_str(), Some("inProgress" | "checking")));
            if (items.len() >= n && decided) || tokio::time::Instant::now() > end {
                break;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        tokio::time::sleep(Duration::from_millis(300)).await;
        self.ok("file", json!({"kind": "downloads"})).await
    }

    async fn frame(&self, title: &str) -> Option<String> {
        let v = self.ok("observe", json!({"view": "structure"})).await;
        v["data"]["nodes"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["role"] == "frame" && r["name"] == title)
            .and_then(|r| r["holds"].as_str())
            .map(str::to_string)
    }

    /// Call with a chosen request ID (for replay).
    async fn call_id(&self, id: &str, op: &str, args: Value) -> Value {
        serde_json::to_value(self.c.call(Call::new(op, args).with_id(id)).await.expect("transport works")).unwrap()
    }

    async fn close(self) {
        self.c.close().await.expect("closes");
    }
}

fn builder() -> ClientBuilder {
    Client::builder(exe())
}

/// Wait (bounded) until `site` has received `path`, or give up.
async fn received(fx: &Fixture, site: &str, path: &str) -> bool {
    let end = tokio::time::Instant::now() + Duration::from_secs(5);
    loop {
        if fx.paths_of(site).iter().any(|p| p == path) {
            return true;
        }
        if tokio::time::Instant::now() > end {
            return false;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn three_kinds_of_access() {
    let fx = Fixture::start().await.unwrap();
    let dir = TempDir::new("tiers");
    let report = dir.path().join("blocked.txt");
    let (main, second, third) = (fx.allowed_origin(), fx.second_origin(), fx.third_origin());
    let s = S::start(builder().allow_origin(&main).allow_frame_origin(&second).allow_resource_origin(&third).blocked_report(&report)).await;
    let d = s.ok("describe", json!({})).await;
    assert_eq!(d["data"]["grants"]["origins"], json!([main]), "{d}");
    assert_eq!(d["data"]["grants"]["frameOrigins"], json!([second]), "{d}");
    assert_eq!(d["data"]["grants"]["resourceOrigins"], json!([third]), "{d}");

    // The page uses all three: a script and image from the resource origin, a
    // readable frame and a fetch from the frame origin.
    s.ok("navigate", json!({"kind": "go", "url": fx.s5_url("page")})).await;
    assert_eq!(s.visible(json!({"text": LIB_TEXT})).await["ok"], true, "the script from the resource origin ran");
    assert_eq!(s.visible(json!({"text": DATA_TEXT})).await["ok"], true, "the fetch to the frame origin worked");
    // A worker's own requests are checked too: its fetch to the resource
    // origin works, its fetch to the denied listener does not.
    assert_eq!(s.visible(json!({"text": WORKER_TEXT})).await["ok"], true, "the worker ran under the same policy");
    // A resource redirected to a granted resource origin loads; one redirected
    // to the denied listener does not arrive (checked below).
    assert_eq!(s.visible(json!({"text": HOP_TEXT})).await["ok"], true);
    let f = s.frame("Embedded").await.expect("the frame-origin frame is observed");
    assert_eq!(s.visible(json!({"text": EMBED_TEXT, "frame": f})).await["ok"], true);
    s.ok("act", json!({"kind": "click", "target": {"role": "button", "name": "Press inside", "frame": f}})).await;
    assert_eq!(s.visible(json!({"text": "Pressed inside", "frame": f})).await["ok"], true);
    // The resource origin's frame stays empty: its document was never fetched.
    if let Some(t) = s.frame("From the third site").await {
        let w = s.call("wait", json!({"until": {"kind": "visible", "target": {"text": EMBED_TEXT, "frame": t}}, "timeoutMs": 1000})).await;
        assert_ne!(w["ok"], true, "a resource-only origin was shown as a frame: {w}");
    }

    // Neither the frame origin nor the resource origin can be opened as a tab:
    // directly, by a link, in a new tab, or through a redirect.
    for url in [format!("{third}/s5/landing"), format!("{second}/s5/landing")] {
        let n = s.call("navigate", json!({"kind": "go", "url": url})).await;
        assert_eq!((n["error"]["code"].clone(), n["effect"].clone()), (json!("denied"), json!("none")), "{n}");
        assert!(n["error"]["message"].as_str().unwrap().contains("only inside other pages"), "{n}");
    }
    for link in ["Open the third site", "Go through a redirect", "Open the second site in a new tab"] {
        s.ok("navigate", json!({"kind": "go", "url": fx.s5_url("page")})).await;
        let _ = s.call("act", json!({"kind": "click", "target": {"role": "link", "name": link}})).await;
    }
    tokio::time::sleep(Duration::from_millis(500)).await;

    // What each site actually received.
    assert!(received(&fx, "third", "/s5/lib.js").await && received(&fx, "third", "/s5/pixel.svg").await);
    assert!(received(&fx, "second", "/s5/embed").await && received(&fx, "second", "/s5/data.json").await);
    assert!(received(&fx, "third", "/s5/data.json").await, "the worker's fetch to the resource origin");
    let third_paths = fx.paths_of("third");
    let second_paths = fx.paths_of("second");
    assert!(!third_paths.iter().any(|p| p == "/s5/embed" || p == "/s5/landing"), "the resource origin served a document: {third_paths:?}");
    assert!(!second_paths.iter().any(|p| p == "/s5/landing"), "the frame origin was opened as a tab: {second_paths:?}");
    let st = fx.snapshot();
    assert_eq!((st.denied_arrivals, st.denied_paths.clone()), (0, vec![]), "the denied listener was reached");
    s.close().await;

    // The operator's report: each origin and kind of access that was refused,
    // nothing granted, origins only.
    let text = std::fs::read_to_string(&report).expect("report written");
    for want in [format!("# page {third} "), format!("# frame {third} "), format!("# page {second} ")] {
        assert!(text.contains(&want), "missing {want:?} in:\n{text}");
    }
    assert!(text.contains("granted only as resource") && text.contains("granted only as frame"), "{text}");
    assert!(!text.contains("/s5/"), "the report carries paths: {text}");
    assert!(schlub::policy::parse_policy_file(&text).unwrap().is_empty(), "the report grants something:\n{text}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_reviewed_relaunch_widens_only_what_was_accepted() {
    let fx = Fixture::start().await.unwrap();
    let dir = TempDir::new("review");
    let report = dir.path().join("blocked.txt");
    let (main, third) = (fx.allowed_origin(), fx.third_origin());
    // First run: only the main site. The page's dependencies are blocked.
    let s = S::start(builder().allow_origin(&main).blocked_report(&report)).await;
    s.ok("navigate", json!({"kind": "go", "url": fx.s5_url("page")})).await;
    let w = s.call("wait", json!({"until": {"kind": "visible", "target": {"text": LIB_TEXT}}, "timeoutMs": 1000})).await;
    assert_ne!(w["ok"], true, "{w}");
    tokio::time::sleep(Duration::from_millis(300)).await;
    s.close().await;
    let text = std::fs::read_to_string(&report).unwrap();
    assert!(text.contains(&format!("# resource {third} ")), "{text}");
    assert!(text.contains(&format!("# frame {third} ")), "{text}");

    // The operator accepts the third site as a resource and nothing else.
    let reviewed: String = text
        .lines()
        .map(|l| match l.strip_prefix("# resource ") {
            Some(rest) if rest.starts_with(&third) => format!("resource {rest}"),
            _ => l.to_string(),
        })
        .collect::<Vec<_>>()
        .join("\n");
    let policy = dir.path().join("policy.txt");
    std::fs::write(&policy, format!("page {main}\n{reviewed}\n")).unwrap();
    let s = S::start(builder().policy_file(&policy)).await;
    let d = s.ok("describe", json!({})).await;
    assert_eq!(d["data"]["grants"]["resourceOrigins"], json!([third]), "{d}");
    assert!(d["data"]["grants"].get("frameOrigins").is_none(), "{d}");
    s.ok("navigate", json!({"kind": "go", "url": fx.s5_url("page")})).await;
    assert_eq!(s.visible(json!({"text": LIB_TEXT})).await["ok"], true);
    // Still not a frame, still not a page.
    if let Some(t) = s.frame("From the third site").await {
        let w = s.call("wait", json!({"until": {"kind": "visible", "target": {"text": EMBED_TEXT, "frame": t}}, "timeoutMs": 1000})).await;
        assert_ne!(w["ok"], true, "{w}");
    }
    let n = s.call("navigate", json!({"kind": "go", "url": format!("{third}/s5/landing")})).await;
    assert_eq!(n["error"]["code"], "denied", "{n}");
    s.close().await;
    assert!(!fx.paths_of("third").iter().any(|p| p == "/s5/embed" || p == "/s5/landing"));
}

/// Launch `schlub stdio` with `args` and no input; returns (exit code, stderr).
fn launch(args: &[&str]) -> (i32, String) {
    let out = std::process::Command::new(exe()).arg("stdio").args(args).stdin(Stdio::null()).output().unwrap();
    (out.status.code().unwrap_or(-1), String::from_utf8_lossy(&out.stderr).into_owned())
}

#[test]
fn launch_checks_policy_files_and_transfer_sites() {
    let dir = TempDir::new("launch");
    let bad = dir.path().join("bad.txt");
    std::fs::write(&bad, "page http://127.0.0.1:9\nframes http://127.0.0.2:9\n").unwrap();
    let (code, err) = launch(&["--policy", bad.to_str().unwrap()]);
    assert_eq!(code, 2, "{err}");
    assert!(err.contains("line 2"), "{err}");
    let (code, err) = launch(&["--policy", dir.path().join("missing.txt").to_str().unwrap()]);
    assert_eq!(code, 2, "{err}");

    let out = dir.path().join("out");
    std::fs::create_dir(&out).unwrap();
    let out = out.to_str().unwrap();
    // Two sites and a file grant: the operator must say which sites get files.
    let (code, err) = launch(&["--allow-origin", "http://127.0.0.1:9", "--allow-origin", "http://127.0.0.2:9", "--download-dir", out]);
    assert_eq!(code, 2, "{err}");
    assert!(err.contains("--transfer-origin"), "{err}");
    // A transfer site must be a page or frame origin.
    let (code, err) = launch(&[
        "--allow-origin",
        "http://127.0.0.1:9",
        "--allow-resource-origin",
        "http://127.0.0.3:9",
        "--download-dir",
        out,
        "--transfer-origin",
        "http://127.0.0.3:9",
    ]);
    assert_eq!(code, 2, "{err}");
    assert!(err.contains("page or frame origin"), "{err}");
    // A transfer site needs a file grant.
    let (code, err) = launch(&["--allow-origin", "http://127.0.0.1:9", "--transfer-origin", "http://127.0.0.1:9"]);
    assert_eq!(code, 2, "{err}");
    assert!(err.contains("needs a file grant"), "{err}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn transfers_are_bound_to_sites() {
    let fx = Fixture::start().await.unwrap();
    let dir = TempDir::new("sites");
    let file = dir.path().join("receipt.txt");
    std::fs::write(&file, b"receipt for the main site\n").unwrap();
    let out = dir.path().join("out");
    std::fs::create_dir(&out).unwrap();
    let (main, second) = (fx.allowed_origin(), fx.second_origin());
    let s =
        S::start(builder().allow_origin(&main).allow_origin(&second).upload("receipt", &file).download_dir(&out).transfer_origin(&main))
            .await;
    let d = s.ok("describe", json!({})).await;
    assert_eq!(d["data"]["grants"]["files"]["sites"], json!([main]), "{d}");

    // The main site's input takes the file; the second site's framed input,
    // on the same page, does not.
    s.ok("navigate", json!({"kind": "go", "url": fx.s4c_url("uploads")})).await;
    let up = s.ok("file", json!({"kind": "upload", "target": {"label": "Receipt"}, "files": ["receipt"]})).await;
    assert_eq!(up["effect"], "verified", "{up}");
    s.ok("act", json!({"kind": "click", "target": {"role": "button", "name": "Send"}})).await;
    let f = s.frame("Framed upload").await.expect("framed upload");
    let refused = s.call("file", json!({"kind": "upload", "target": {"label": "Statement", "frame": f}, "files": ["receipt"]})).await;
    assert_eq!(
        (refused["error"]["code"].clone(), refused["error"]["detail"]["reason"].clone(), refused["effect"].clone()),
        (json!("denied"), json!("site_not_granted"), json!("none")),
        "{refused}"
    );
    assert_eq!(refused["error"]["detail"]["site"], json!(second), "{refused}");
    // The page's own send finds no file to send.
    s.ok("act", json!({"kind": "click", "target": {"role": "button", "name": "Send statement", "frame": f}})).await;

    // A chooser is judged by the document that receives the files, not by
    // the frame whose button was clicked: here the granted main site's frame
    // asks its ungranted second-site parent to open the parent's chooser.
    s.ok("navigate", json!({"kind": "go", "url": format!("{second}/s5/chooser-parent")})).await;
    let f = s.frame("Granted chooser").await.expect("chooser frame");
    let refused = s
        .call("file", json!({"kind": "upload", "target": {"role": "button", "name": "Choose receipt", "frame": f}, "files": ["receipt"]}))
        .await;
    assert_eq!(
        (refused["error"]["code"].clone(), refused["error"]["detail"]["reason"].clone(), refused["error"]["detail"]["site"].clone()),
        (json!("denied"), json!("site_not_granted"), json!(second)),
        "{refused}"
    );
    let text = s.ok("observe", json!({"view": "text"})).await;
    assert!(text.to_string().contains("Parent holds 0 files"), "no file reached the parent: {text}");

    // Printing: the main site yes, the second site no.
    s.ok("navigate", json!({"kind": "go", "url": fx.s4c_url("print")})).await;
    s.ok("file", json!({"kind": "printPdf"})).await;
    s.ok("navigate", json!({"kind": "go", "url": format!("{second}/s4c/print")})).await;
    let p = s.call("file", json!({"kind": "printPdf"})).await;
    assert_eq!(p["error"]["detail"]["reason"], "site_not_granted", "{p}");

    // A download the second site starts is not kept.
    s.ok("navigate", json!({"kind": "go", "url": format!("{second}/s4c/downloads")})).await;
    let _ = s.call("act", json!({"kind": "click", "target": {"role": "link", "name": "Download report"}})).await;
    // Wait for the one download to be listed and decided (exact count below).
    let l = s.settled_downloads(1).await;
    let items: Vec<Value> = l["data"]["transfers"].as_array().unwrap().iter().filter(|t| t["type"] == "download").cloned().collect();
    assert_eq!(items.len(), 1, "{l}");
    assert_eq!(items[0]["state"], "refused", "{l}");
    assert!(items[0]["reason"].as_str().unwrap_or_default().contains("other sites"), "{l}");

    // On a granted page, a frame from the second site is judged by its own
    // site: its download is not kept, and the page is not printed with it.
    s.ok("navigate", json!({"kind": "go", "url": fx.s5_url("framed-download")})).await;
    let f = s.frame("Second site downloads").await.expect("framed downloads");
    let _ = s.call("act", json!({"kind": "click", "target": {"role": "link", "name": "Download report", "frame": f}})).await;
    // Wait for the framed download to be listed and decided: two in all.
    let l = s.settled_downloads(2).await;
    let items: Vec<Value> = l["data"]["transfers"].as_array().unwrap().iter().filter(|t| t["type"] == "download").cloned().collect();
    assert_eq!(items.len(), 2, "{l}");
    assert!(items.iter().all(|t| t["state"] == "refused"), "{l}");
    let p = s.call("file", json!({"kind": "printPdf"})).await;
    assert_eq!(
        (p["error"]["detail"]["reason"].clone(), p["error"]["detail"]["site"].clone(), p["effect"].clone()),
        (json!("site_not_granted"), json!(second), json!("none")),
        "{p}"
    );
    s.close().await;

    // Server-side: exactly one upload, the receipt, to the main site's field.
    tokio::time::sleep(Duration::from_millis(300)).await;
    let ups = fx.snapshot().s4c_uploads;
    assert_eq!(ups.len(), 1, "{ups:?}");
    assert_eq!(ups[0].field, "receipt", "{ups:?}");
    assert!(std::fs::read_dir(&out).unwrap().next().is_none(), "nothing was collected");
}

/// Workers are attached and let run (dedicated workers were held paused before
/// S5: the tab's auto-attach waited for a debugger on every child, and only
/// frames were released), and their own requests are under the same policy.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn workers_run_under_the_policy() {
    let fx = Fixture::start().await.unwrap();
    let s = S::start(builder().allow_origin(&fx.allowed_origin())).await;
    s.ok("navigate", json!({"kind": "go", "url": fx.s5_url("workers")})).await;
    for text in [SHARED_TEXT, SERVICE_TEXT] {
        let w = s.visible(json!({"text": text})).await;
        assert_eq!(w["ok"], true, "{text}: {w}");
    }
    s.close().await;
    let st = fx.snapshot();
    assert_eq!((st.denied_arrivals, st.denied_paths.clone()), (0, vec![]), "a worker reached the denied listener");
    assert_eq!(fx.paths_of("main").iter().filter(|p| *p == "/s5/data.json").count(), 2, "each worker reached its own site");
}

/// Channels a request filter might miss (S5 review): explicit preconnect
/// and DNS-prefetch hints, an `<object>` document and a download link, each
/// aimed at the denied listener on loopback. Counted at the listener itself.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn other_channels_do_not_reach_a_denied_port() {
    let fx = Fixture::start().await.unwrap();
    let dir = TempDir::new("channels");
    let s = S::start(builder().allow_origin(&fx.allowed_origin()).download_dir(dir.path())).await;
    s.ok("navigate", json!({"kind": "go", "url": fx.s5_url("channels")})).await;
    let click = s.call("act", json!({"kind": "click", "target": {"role": "link", "name": "Save file"}})).await;
    // Give the hints, the object and the download time to arrive.
    tokio::time::sleep(Duration::from_millis(1500)).await;
    s.close().await;
    let st = fx.snapshot();
    assert_eq!((st.denied_arrivals, st.denied_paths.clone()), (0, vec![]), "a channel reached the denied listener; click: {click}");
}

/// A known gap (docs/s5.md#remaining-limits): Chromium's request
/// interception does not see WebSocket handshakes, and its URL blocking was
/// unreliable for them, so in local mode a page on a granted loopback host
/// can open a socket to another port there. The host boundary's firewall
/// covers a broader setup. Ignored so the suite stays honest; run it with
/// `--ignored` to see the gap.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_socket_does_not_reach_a_denied_port() {
    let fx = Fixture::start().await.unwrap();
    let dir = TempDir::new("socket");
    let report = dir.path().join("blocked.txt");
    let s = S::start(builder().allow_origin(&fx.allowed_origin()).blocked_report(&report)).await;
    s.ok("navigate", json!({"kind": "go", "url": fx.s5_url("socket")})).await;
    let settled = s.visible(json!({"text": "Socket: error"})).await;
    // The page must have tried the socket, or the test below would pass vacuously.
    assert_eq!(settled["ok"], true, "the page never reported its socket attempt: {settled}");
    tokio::time::sleep(Duration::from_millis(500)).await;
    s.close().await;
    let st = fx.snapshot();
    assert_eq!((st.denied_arrivals, st.denied_paths.clone()), (0, vec![]), "the socket reached the denied listener; {settled}");
    // The operator's report names the refused destination (host and port).
    let text = std::fs::read_to_string(&report).unwrap();
    let denied = fx.denied_origin().trim_start_matches("http://").to_string();
    assert!(text.contains("Direct connections refused") && text.contains(&format!("#   {denied}")), "{text}");
}

/// WebRTC's UDP passes neither the request policy nor the relay. A page's
/// STUN request to a loopback UDP port arrived there on Chrome 159 until the
/// profile held WebRTC to proxied connections (`engine::launch`).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn webrtc_sends_no_udp() {
    let fx = Fixture::start().await.unwrap();
    let udp = std::net::UdpSocket::bind("127.0.0.1:0").unwrap();
    udp.set_read_timeout(Some(Duration::from_millis(200))).unwrap();
    let port = udp.local_addr().unwrap().port();
    let s = S::start(builder().allow_origin(&fx.allowed_origin())).await;
    s.ok("navigate", json!({"kind": "go", "url": fx.s5_url(&format!("rtc?udp={port}"))})).await;
    let settled = s.visible(json!({"text": "RTC: done"})).await;
    // The page reports `RTC: done` once gathering ends (or after 3 s). Without
    // that, the page may never have run its WebRTC code, and the test would pass
    // vacuously.
    assert_eq!(settled["ok"], true, "the page never reported RTC: done: {settled}");
    s.close().await;
    let mut buf = [0u8; 2048];
    let got = udp.recv_from(&mut buf).ok().map(|(n, from)| format!("{n} bytes from {from}"));
    assert_eq!(got, None, "a datagram reached the UDP port; {settled}");
}

/// Output policy (docs/s5.md#output-policy). Every address Schlub reports is
/// origin and path; a marker placed in queries, fragments, redirect targets
/// and a denied request appears nowhere: not in results, extracted links,
/// warnings, errors, receipts, replays or the operator's report. Page text is
/// page content: the title marker is delivered, as untrusted page data.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn addresses_never_carry_a_withheld_marker() {
    let fx = Fixture::start().await.unwrap();
    let dir = TempDir::new("marks");
    let report = dir.path().join("blocked.txt");
    let s = S::start(builder().allow_origin(&fx.allowed_origin()).blocked_report(&report)).await;
    let mut seen: Vec<Value> = Vec::new();

    let n = s.ok("navigate", json!({"kind": "go", "url": fx.s5_url(&format!("marked?token={MARK}page#{MARK}"))})).await;
    assert!(n["data"]["url"].as_str().unwrap().starts_with(&fx.s5_url("marked?…")), "{n}");
    assert_eq!(n["data"]["title"], TITLE_MARK, "page text is delivered: {n}");
    seen.push(n);
    seen.push(s.ok("observe", json!({"view": "semantic"})).await);
    // The ungranted image's request was refused: the warning names its origin.
    seen.push(s.ok("observe", json!({"view": "text"})).await);

    // Extracted links: origin and path only.
    let x = s
        .call_id(
            "s5-extract-links",
            "extract",
            json!({"rows": {"role": "listitem", "within": {"role": "list", "name": "Links"}},
                   "fields": [{"key": "link", "selector": {"role": "link"}, "read": "href", "type": "url"},
                              {"key": "raw", "selector": {"role": "link"}, "read": "href", "type": "string"}]}),
        )
        .await;
    assert_eq!(x["ok"], true, "{x}");
    let rows = x["data"]["rows"].as_array().unwrap().clone();
    assert_eq!(rows.len(), 2, "{x}");
    assert_eq!(rows[0][1], json!(fx.s5_url("landing?…#…")), "{x}");
    assert_eq!(rows[0][2], rows[0][1], "a string read is the same withheld address: {x}");
    assert_eq!(rows[1][1], json!(fx.s5_url("bounce?…")), "{x}");
    seen.push(x.clone());
    // The same request again is a replay of the same withheld data.
    let again = s
        .call_id(
            "s5-extract-links",
            "extract",
            json!({"rows": {"role": "listitem", "within": {"role": "list", "name": "Links"}},
                   "fields": [{"key": "link", "selector": {"role": "link"}, "read": "href", "type": "url"},
                              {"key": "raw", "selector": {"role": "link"}, "read": "href", "type": "string"}]}),
        )
        .await;
    assert_eq!(again["data"], x["data"], "{again}");
    seen.push(again);

    // The withheld link is still usable: act on it through its row's ref.
    let row_ref = rows[0][0].as_str().unwrap().to_string();
    let c = s.ok("act", json!({"kind": "click", "target": {"role": "link", "within": {"ref": row_ref}}, "expect": {"kind": "urlMatches", "pathPrefix": "/s5/landing"}})).await;
    seen.push(c);
    assert!(fx.paths_of("main").iter().any(|p| p == "/s5/landing"), "the click reached the target");
    seen.push(s.ok("tab", json!({"kind": "list"})).await);

    // Redirects: the final address is reported without the redirect's query.
    let b = s.ok("navigate", json!({"kind": "go", "url": fx.s5_url(&format!("bounce?token={MARK}b"))})).await;
    assert!(b["data"]["url"].as_str().unwrap().starts_with(&fx.s5_url("landing?…")), "{b}");
    seen.push(b);
    // A redirect to a site that is not granted: refused, and the error names
    // no address.
    let out = s.call("navigate", json!({"kind": "go", "url": fx.s5_url("bounce-out")})).await;
    assert_ne!(out["ok"], true, "{out}");
    seen.push(out);
    // A refused navigation with the marker in its own address.
    seen.push(s.call("navigate", json!({"kind": "go", "url": format!("{}/s5/x?token={MARK}", fx.third_origin())})).await);
    seen.push(s.ok("describe", json!({})).await);
    seen.push(s.ok("request", json!({"kind": "recent", "limit": 32})).await);
    seen.push(s.ok("request", json!({"kind": "status", "requestId": "s5-extract-links"})).await);
    s.close().await;

    for v in &seen {
        assert!(!v.to_string().contains(MARK), "a withheld marker was reported: {v}");
    }
    let text = std::fs::read_to_string(&report).unwrap();
    assert!(text.contains(&fx.third_origin()) && !text.contains(MARK), "{text}");
}

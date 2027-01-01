//! Requests with large bodies (`docs/security.md`, "Origin policy").
//!
//! Every request waits for the origin policy, and Chrome puts the whole body
//! into the event that asks for the decision, 2.3 to 7.3 times over. A page
//! that sent a few megabytes used to end the browser session. These tests send
//! a small and a large body through the same steps and require the same answer:
//! what is allowed arrives whole, what is not granted never leaves, and the
//! outcome says the same about both. Each large body fails on the build before
//! the fix.

use std::path::PathBuf;
use std::time::Duration;

use schlub::client::{Call, Client};
use schlub::protocol::outcome::{Effect, Outcome};
use schlub_fixture::Fixture;
use schlub_fixture::s4c::sha256_hex;
use serde_json::{Value, json};

const SMALL: usize = 1000;
const MB: usize = 1024 * 1024;
/// Bodies whose events are just past the 16 MB a message may have: 20 MB for
/// text, 23 MB for zero bytes, which Chrome writes as `\u0000`. Larger bodies
/// take the same path and only cost time, much of it Chrome's own.
const TEXT: usize = 8 * MB;
const ZEROS: usize = 3 * MB;

/// The page starts its request a second after the click, and the action waits
/// for the result. Chrome's work on a large request delays every other answer,
/// also the one that confirms where the click landed. When that had a limit of
/// 500 ms, a slow machine could miss it: an honest `outcome_unknown` that says
/// nothing about requests (issue #28, seen on CI, since fixed). The two are
/// still kept apart, so that a failure here is about the request.
const LATER: &str = "delay=1000";

struct H {
    fx: Fixture,
    c: Client,
}

impl H {
    async fn start() -> H {
        Self::with(|b| b).await
    }

    async fn with(more: impl FnOnce(schlub::client::ClientBuilder) -> schlub::client::ClientBuilder) -> H {
        let fx = Fixture::start().await.expect("fixture starts");
        let mut b = Client::builder(PathBuf::from(env!("CARGO_BIN_EXE_schlub"))).allow_origin(&fx.allowed_origin());
        if let Ok(e) = std::env::var("SCHLUB_TEST_ENGINE")
            && !e.is_empty()
        {
            b = b.engine(&e);
        }
        let c = more(b).spawn().await.expect("controller starts");
        H { fx, c }
    }

    async fn call(&self, op: &str, args: Value) -> Outcome {
        let o = self.c.call(Call::new(op, args).with_timeout(Duration::from_secs(20))).await.expect("transport works");
        // The page's data never comes back in an answer.
        assert!(!show(&o).contains("AAAAAAAAAA"), "an answer carries the request body");
        o
    }

    async fn open(&self, query: &str) {
        let o = self.call("navigate", json!({"kind": "go", "url": self.fx.s4c_url(&format!("send?{query}"))})).await;
        assert!(o.ok, "{}", show(&o));
    }

    /// Click "Send" and wait for `expect`. Open the page with [`LATER`] first.
    async fn send(&self, expect: Value) -> Outcome {
        self.call("act", json!({"kind": "click", "target": {"role": "button", "name": "Send"}, "expect": expect})).await
    }

    /// The page still takes an action and shows its result.
    async fn still_works(&self) {
        let expect = json!({"kind": "textEquals", "target": {"css": "#counted"}, "text": "Counted 1"});
        let o = self.call("act", json!({"kind": "click", "target": {"role": "button", "name": "Count"}, "expect": expect})).await;
        assert!(o.ok, "the session goes on: {}", show(&o));
    }

    /// The answer says which site was refused, and nothing reached it.
    fn names_the_refused_site(&self, o: &Outcome) {
        let blocked = o.warnings.iter().find(|w| w.code == "blocked_requests").unwrap_or_else(|| panic!("{}", show(o)));
        assert_eq!(blocked.detail.as_ref().unwrap()["origins"], json!([self.fx.denied_origin()]));
        assert_eq!(self.fx.snapshot().denied_arrivals, 0);
    }

    fn arrived(&self) -> Vec<(u64, String)> {
        self.fx.snapshot().s4c_uploads.iter().map(|u| (u.bytes, u.sha256.clone())).collect()
    }

    async fn close(self) {
        self.c.close().await.expect("controller exits cleanly");
    }
}

fn show(o: &Outcome) -> String {
    serde_json::to_string(o).unwrap_or_default()
}

fn status(text: &str) -> Value {
    json!({"kind": "textEquals", "target": {"role": "status"}, "text": text})
}

/// What an outcome claims, without what differs from call to call.
fn claims(o: &Outcome) -> (bool, Effect, Option<String>, Vec<(String, u64)>) {
    let code = o.error.as_ref().map(|e| e.code.as_str().to_string());
    let warnings =
        o.warnings.iter().map(|w| (w.code.to_string(), w.detail.as_ref().and_then(|d| d["count"].as_u64()).unwrap_or(0))).collect();
    (o.ok, o.effect, code, warnings)
}

/// Allowed: the server receives every byte, once, and the action is confirmed
/// as for a small body.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_allowed_body_arrives_whole_whatever_its_size() {
    let h = H::start().await;
    for (kind, byte, large) in [("text", b'A', TEXT), ("binary", 0, ZEROS)] {
        let mut said = Vec::new();
        for bytes in [SMALL, large] {
            let before = h.arrived().len();
            h.open(&format!("{LATER}&kind={kind}&bytes={bytes}")).await;
            let o = h.send(status("Sent")).await;
            assert!(o.ok, "{kind} {bytes}: {}", show(&o));
            assert_eq!(h.arrived()[before..], [(bytes as u64, sha256_hex(&vec![byte; bytes]))], "{kind} {bytes}");
            h.still_works().await;
            said.push(claims(&o));
        }
        assert_eq!(said[0], said[1], "{kind}: size changes nothing in the answer");
    }
    h.close().await;
}

/// The body stays out of the request events behind the quiet stop too. If it
/// came with them, that event would be dropped for its size, and a missing
/// target would take the whole deadline from then on.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_large_body_does_not_cost_the_quiet_stop() {
    let h = H::start().await;
    h.open(&format!("{LATER}&kind=text&bytes={TEXT}")).await;
    assert!(h.send(status("Sent")).await.ok);
    let o = h.call("act", json!({"kind": "click", "target": {"role": "button", "name": "Archive"}})).await;
    let e = o.error.as_ref().unwrap_or_else(|| panic!("{}", show(&o)));
    assert_eq!((e.code.as_str(), o.effect), ("not_found", Effect::None));
    assert!(e.detail.as_ref().is_some_and(|d| d.get("quiet").is_some()), "stopped early: {}", show(&o));
    h.close().await;
}

/// Not granted: nothing leaves the machine, the page learns that its request
/// failed, and the answer names the site, whatever the size. Each body has a
/// session of its own, because an answer names a refused site only once.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_denied_body_never_leaves_whatever_its_size() {
    for (kind, large) in [("text", TEXT), ("binary", ZEROS)] {
        let mut said = Vec::new();
        for bytes in [SMALL, large] {
            let h = H::start().await;
            h.open(&format!("{LATER}&kind={kind}&bytes={bytes}&to=denied")).await;
            let o = h.send(status("Not sent")).await;
            assert!(o.ok, "{kind} {bytes}: {}", show(&o));
            h.names_the_refused_site(&o);
            h.still_works().await;
            said.push(claims(&o));
            h.close().await;
        }
        assert_eq!(said[0], said[1], "{kind}: size changes nothing in the answer");
    }
}

/// A form submission is a navigation: a different kind of request, decided
/// against the page grants. Allowed, it arrives once and the tab follows; not
/// granted, it is refused. The page submits by itself (see [`LATER`]); the tests
/// above cover clicks and their warnings.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_large_form_navigates_or_is_refused_like_a_small_one() {
    for bytes in [SMALL, TEXT] {
        let h = H::start().await;
        h.open(&format!("kind=form&auto=1&bytes={bytes}")).await;
        let o = h.call("wait", json!({"until": {"kind": "urlMatches", "pathPrefix": "/s4c/upload"}})).await;
        assert!(o.ok, "{bytes}: {}", show(&o));
        let body = [b"t=".as_slice(), &vec![b'A'; bytes]].concat();
        assert_eq!(h.arrived(), [(body.len() as u64, sha256_hex(&body))], "{bytes}");
        assert!(o.warnings.is_empty(), "{bytes}: {}", show(&o));

        h.open(&format!("kind=form&auto=1&bytes={bytes}&to=denied")).await;
        // Chrome puts its own "blocked" page in place of the form.
        let o = h.call("wait", json!({"until": {"kind": "hidden", "target": {"role": "button", "name": "Send"}}})).await;
        assert!(o.ok, "{bytes}: {}", show(&o));
        let o = h.call("observe", json!({"view": "text"})).await;
        assert!(show(&o).contains("ERR_BLOCKED_BY_CLIENT"), "{bytes}: {}", show(&o));
        assert_eq!(h.fx.snapshot().denied_arrivals, 0, "{bytes}");
        h.open("kind=text&bytes=1").await;
        h.still_works().await;
        assert_eq!(h.arrived().len(), 1, "{bytes}: only the allowed one arrived");
        h.close().await;
    }
}

/// The headers are the page's data too. One that no server would take fails
/// for the page and leaves the session alone. The page sends it by itself
/// (see [`LATER`]).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_huge_header_does_not_end_the_session() {
    let h = H::start().await;
    h.open(&format!("kind=headers&auto=1&bytes={}", 18 * MB)).await;
    let o = h.call("wait", json!({"until": status("Not sent")})).await;
    assert!(o.ok, "{}", show(&o));
    h.still_works().await;
    h.close().await;
}

/// The everyday case: a file the operator granted, sent by the page.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_granted_file_of_several_megabytes_is_sent() {
    let bytes: Vec<u8> = (0..8 * MB).map(|i| (i.wrapping_mul(2_654_435_761) >> 13) as u8).collect();
    let file = std::env::temp_dir().join(format!("schlub-large-{}.bin", std::process::id()));
    std::fs::write(&file, &bytes).unwrap();
    let h = H::with(|b| b.upload("scan", &file)).await;
    let o = h.call("navigate", json!({"kind": "go", "url": h.fx.s4c_url("uploads")})).await;
    assert!(o.ok, "{}", show(&o));
    let o = h.call("file", json!({"kind": "upload", "target": {"label": "Receipt"}, "files": ["scan"]})).await;
    let _ = std::fs::remove_file(&file);
    assert!(o.ok, "{}", show(&o));
    // This page sends at once, so only the result is checked here, not what
    // the click could confirm (see `LATER`).
    h.call("act", json!({"kind": "click", "target": {"role": "button", "name": "Send"}})).await;
    let o = h.call("wait", json!({"until": status("Sent 1 file")})).await;
    assert!(o.ok, "{}", show(&o));
    assert_eq!(h.arrived(), [(bytes.len() as u64, sha256_hex(&bytes))]);
    h.close().await;
}

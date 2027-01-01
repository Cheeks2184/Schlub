//! After input Schlub reads back where it landed. That read waits for as long
//! as the action may still take, not a fixed half second (issue #28,
//! `docs/actionability.md#the-dispatch-guard`).
//!
//! | case | test |
//! | --- | --- |
//! | busy for 2 s after a click, or after typing | `a_busy_page_is_waited_for_within_the_deadline` |
//! | busy past the deadline | `a_page_busy_past_the_deadline_stays_unknown` |
//! | cancelled while the read waits | `a_cancel_during_the_read_is_answered_at_once` |
//! | the page closes, leaves or opens a dialog meanwhile | `the_read_ends_when_no_answer_can_come` |
//!
//! The page is busy for a time the test chooses, so nothing here depends on how
//! fast the machine is. Upper bounds on answers are far from both the time
//! expected and the time the defect would take. What the site received is
//! judged by the fixture's own ledger. Requires a supported Chromium
//! (`SCHLUB_TEST_ENGINE` selects one). Never silently skipped.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use schlub::client::{Call, Client};
use schlub::protocol::outcome::{Effect, Outcome};
use schlub_fixture::Fixture;
use serde_json::{Value, json};

struct H {
    fx: Fixture,
    c: Client,
}

impl H {
    async fn start() -> H {
        let fx = Fixture::start().await.expect("fixture starts");
        let mut b = Client::builder(PathBuf::from(env!("CARGO_BIN_EXE_schlub"))).allow_origin(&fx.allowed_origin());
        if let Ok(e) = std::env::var("SCHLUB_TEST_ENGINE")
            && !e.is_empty()
        {
            b = b.engine(&e);
        }
        let c = b.spawn().await.expect("controller starts");
        H { fx, c }
    }

    async fn call(&self, op: &str, args: Value, timeout_ms: u64) -> Outcome {
        self.c.call(Call::new(op, args).with_timeout(Duration::from_millis(timeout_ms))).await.expect("transport works")
    }

    async fn go(&self, query: &str) {
        let o = self.call("navigate", json!({"kind": "go", "url": self.fx.s3_url(&format!("busy?{query}"))}), 30_000).await;
        assert!(o.ok, "{}", show(&o));
    }

    /// The saves the site received, waiting for at least `n`.
    async fn saves(&self, n: usize) -> usize {
        let deadline = Instant::now() + Duration::from_secs(10);
        while self.fx.snapshot().s3.len() < n && Instant::now() < deadline {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        self.fx.snapshot().s3.iter().filter(|e| e.action == "save").count()
    }

    async fn close(self) {
        self.c.close().await.expect("controller exits cleanly");
    }
}

fn show(o: &Outcome) -> String {
    serde_json::to_string(o).unwrap_or_default()
}

fn code(o: &Outcome) -> &str {
    o.error.as_ref().map_or("", |e| e.code.as_str())
}

fn save(expect: Option<&str>) -> Value {
    let mut a = json!({"kind": "click", "target": {"role": "button", "name": "Save"}});
    if let Some(t) = expect {
        a["expect"] = json!({"kind": "visible", "target": {"role": "status", "hasText": t}});
    }
    a
}

fn fill(text: &str) -> Value {
    json!({"kind": "fill", "target": {"role": "textbox", "name": "Name"}, "text": text,
           "expect": {"kind": "visible", "target": {"role": "status", "hasText": format!("Name is {text}")}}})
}

/// The action was answered while the page was still busy, or before it began:
/// the case under test did not happen, and the test must not pass.
fn was_busy_for(o: &Outcome, ms: u64) {
    assert!(o.elapsed_ms >= ms, "the page was not busy during the action: {}", show(o));
}

/// The page is busy for four times the old limit, and the action has far more
/// time than that: the click and the typing are confirmed, and sent once.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_busy_page_is_waited_for_within_the_deadline() {
    let h = H::start().await;
    h.go("ms=2000").await;
    let o = h.call("act", save(Some("Saved 1")), 30_000).await;
    assert!(o.ok, "{}", show(&o));
    was_busy_for(&o, 2000);
    assert_eq!(o.effect, Effect::Verified, "{}", show(&o));
    assert_eq!(h.saves(1).await, 1, "sent once");
    let o = h.call("act", fill("Ada"), 30_000).await;
    assert!(o.ok, "{}", show(&o));
    was_busy_for(&o, 2000);
    assert_eq!(o.effect, Effect::Verified, "{}", show(&o));
    h.close().await;
}

/// Without a verdict the destination stays unknown: the answer comes at the
/// deadline, claims nothing and repeats nothing. The next action waits for the
/// page within its own deadline, takes the old guard away and works.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_page_busy_past_the_deadline_stays_unknown() {
    let h = H::start().await;
    h.go("ms=10000").await;
    let started = Instant::now();
    let o = h.call("act", save(Some("Saved 1")), 4000).await;
    let took = started.elapsed();
    assert_eq!((code(&o), o.effect), ("outcome_unknown", Effect::Unknown), "{}", show(&o));
    assert!(took >= Duration::from_millis(3500), "the action's time was used: {took:?}");
    assert!(took < Duration::from_secs(8), "answered at the deadline, not when the page was free: {took:?}");
    // Nothing is sent to a page that does not answer.
    let o = h.call("act", fill("Eve"), 1500).await;
    assert_eq!((code(&o), o.effect), ("not_actionable", Effect::None), "{}", show(&o));
    let o = h.call("act", fill("Ada"), 45_000).await;
    assert_eq!((code(&o), o.effect), ("", Effect::Verified), "{}", show(&o));
    assert_eq!(h.saves(1).await, 1, "the uncertain click was never repeated");
    h.close().await;
}

/// Cancelling does not wait for the page either, and says the click may have
/// arrived. The guard it leaves behind does not stop the next action's input.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_cancel_during_the_read_is_answered_at_once() {
    let h = H::start().await;
    h.go("ms=10000").await;
    let call = Call::new("act", save(None)).with_id("busy-click").with_timeout(Duration::from_secs(60));
    let c = h.c.clone();
    let run = tokio::spawn(async move { c.call(call).await });
    // The site has the click, so the input was sent and the page is at work.
    assert_eq!(h.saves(1).await, 1);
    let started = Instant::now();
    let o = h.call("request", json!({"kind": "cancel", "requestId": "busy-click"}), 10_000).await;
    assert!(o.ok, "{}", show(&o));
    let r = run.await.unwrap().unwrap();
    let took = started.elapsed();
    assert_eq!((code(&r), r.effect), ("cancelled", Effect::Unknown), "{}", show(&r));
    assert!(took < Duration::from_secs(6), "the cancel did not wait for the page: {took:?}");
    let o = h.call("act", fill("Ada"), 60_000).await;
    assert!(o.ok, "{}", show(&o));
    assert_eq!(o.effect, Effect::Verified, "{}", show(&o));
    assert_eq!(h.saves(1).await, 1, "the cancelled click was not sent again");
    h.close().await;
}

/// Things after which the page can no longer answer end the wait at once; the
/// action has a minute here, so waiting for the deadline cannot pass.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_read_ends_when_no_answer_can_come() {
    let h = H::start().await;
    let bound = Duration::from_secs(30);
    // The page leaves for another document: the guard went with the old one.
    h.go("ms=1500&then=leave").await;
    let started = Instant::now();
    let o = h
        .call(
            "act",
            json!({"kind": "click", "target": {"role": "button", "name": "Save"},
                                 "expect": {"kind": "urlMatches", "origin": h.fx.allowed_origin(), "pathPrefix": "/s3/plain"}}),
            60_000,
        )
        .await;
    assert!(o.ok, "{}", show(&o));
    assert_eq!(o.effect, Effect::Verified, "{}", show(&o));
    assert!(started.elapsed() < bound, "{:?}", started.elapsed());
    // A dialog pauses the page. The click is not claimed to have worked.
    h.go("ms=1500&then=alert").await;
    let started = Instant::now();
    let o = h.call("act", save(None), 60_000).await;
    assert!(started.elapsed() < bound, "{:?}", started.elapsed());
    assert_ne!(o.effect, Effect::Verified, "{}", show(&o));
    let info = h.call("dialog", json!({"kind": "info"}), 10_000).await.data.unwrap_or_default();
    let handle = info["dialog"].as_str().unwrap_or_else(|| panic!("a dialog is open: {info}"));
    let o = h.call("dialog", json!({"kind": "accept", "dialog": handle}), 10_000).await;
    assert!(o.ok, "{}", show(&o));
    // The page closes its own tab.
    h.go("ms=1500&then=close").await;
    let started = Instant::now();
    let o = h.call("act", save(None), 60_000).await;
    assert!(o.ok, "{}", show(&o));
    assert_eq!(o.effect, Effect::Dispatched, "sent, then the tab closed: {}", show(&o));
    assert!(started.elapsed() < bound, "{:?}", started.elapsed());
    assert_eq!(h.saves(3).await, 3, "each click was sent once");
    h.close().await;
}

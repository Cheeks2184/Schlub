//! After input Schlub reads back where it landed. That read waits for as long
//! as the action may still take, not a fixed half second (issue #28,
//! `docs/actionability.md#the-dispatch-guard`).
//!
//! | case | test |
//! | --- | --- |
//! | busy for 2 s after a click, or after typing | `a_busy_page_is_waited_for_within_the_deadline` |
//! | a link whose page takes 2 s to come | `a_link_to_a_slow_page_is_waited_for` |
//! | busy past the deadline | `a_page_busy_past_the_deadline_stays_unknown` |
//! | cancelled while the read waits | `a_cancel_during_the_read_is_answered_at_once` |
//! | what a cancelled action leaves in the page | `a_cancelled_action_leaves_no_guard_behind`, `a_cancelled_drag_lets_go` |
//! | the page is replaced during a drag | `a_drag_never_drops_on_the_page_that_came_next`, `a_drag_between_frames_ends_when_either_page_leaves` |
//! | the browser dies meanwhile | `a_browser_lost_during_the_read_is_not_a_closed_tab` |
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
use schlub_fixture::{Fixture, procs};
use serde_json::{Value, json};

struct H {
    fx: Fixture,
    c: Client,
}

impl H {
    async fn start() -> H {
        let fx = Fixture::start().await.expect("fixture starts");
        let mut b = Client::builder(PathBuf::from(env!("CARGO_BIN_EXE_schlub")))
            .allow_origin(&fx.allowed_origin())
            .allow_origin(&fx.second_origin());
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

    /// How often the site received `action`, waiting for at least `n`.
    async fn recorded(&self, action: &str, n: usize) -> usize {
        let count = || self.fx.snapshot().s3.iter().filter(|e| e.action == action).count();
        let deadline = Instant::now() + Duration::from_secs(10);
        while count() < n && Instant::now() < deadline {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        count()
    }

    async fn saves(&self, n: usize) -> usize {
        self.recorded("save", n).await
    }

    /// Start an action with a minute to spare and cancel it once the page says
    /// it has been busy for half a second. The input was handled by then, and
    /// the page answers nothing more, so the action is waiting for its read
    /// (with `during=input`, still for the input itself).
    async fn cancel_while_busy(&self, id: &str, args: Value) {
        let before = self.recorded("working", 0).await;
        let call = Call::new("act", args).with_id(id).with_timeout(Duration::from_secs(60));
        let c = self.c.clone();
        let run = tokio::spawn(async move { c.call(call).await });
        assert_eq!(self.recorded("working", before + 1).await, before + 1, "the page is busy");
        let started = Instant::now();
        let o = self.call("request", json!({"kind": "cancel", "requestId": id}), 10_000).await;
        assert!(o.ok, "{}", show(&o));
        let r = run.await.unwrap().unwrap();
        let took = started.elapsed();
        assert_eq!((code(&r), r.effect), ("cancelled", Effect::Unknown), "{}", show(&r));
        assert!(took < Duration::from_secs(6), "the cancel did not wait for the page: {took:?}");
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

/// Chrome answers no read of a page while a navigation it started waits for its
/// server. So a click on a link to a page that took longer than the old limit
/// was answered as unknown, even when that page had been expected and came,
/// unless the read got in before the navigation began (seen once, on CI). Then
/// the click is confirmed at once, and only an expectation waits for the page.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_link_to_a_slow_page_is_waited_for() {
    let h = H::start().await;
    for (expect, effect) in [(true, Effect::Verified), (false, Effect::Dispatched)] {
        h.go("ms=0").await;
        let mut a = json!({"kind": "click", "target": {"role": "link", "name": "Statement"}});
        if expect {
            a["expect"] = json!({"kind": "visible", "target": {"role": "heading", "name": "Statement"}});
        }
        let o = h.call("act", a, 30_000).await;
        assert!(o.ok, "{}", show(&o));
        if expect {
            was_busy_for(&o, 1900);
        }
        assert_eq!(o.effect, effect, "{}", show(&o));
    }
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
/// arrived. The next action works and the click is not sent again.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_cancel_during_the_read_is_answered_at_once() {
    let h = H::start().await;
    h.go("ms=10000").await;
    h.cancel_while_busy("busy-click", save(None)).await;
    let o = h.call("act", fill("Ada"), 60_000).await;
    assert!(o.ok, "{}", show(&o));
    assert_eq!(o.effect, Effect::Verified, "{}", show(&o));
    assert_eq!(h.saves(1).await, 1, "the cancelled click was not sent again");
    h.close().await;
}

/// The guard of an action cancelled before it could read it is taken out of the
/// page before the next input. (A read that was sent still runs, and removes
/// the guard, once the page is free; here the input's own handler is at work,
/// so none was sent.) Typing arms a guard that lets keys reach only the field.
/// Keys without a target arm none of their own, so the old one would still
/// judge them: it would let `Tab` leave the field and then stop `Enter` on the
/// Save button.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_cancelled_action_leaves_no_guard_behind() {
    let h = H::start().await;
    h.go("ms=0&typing=10000&during=input").await;
    h.cancel_while_busy("busy-typing", fill("Ada")).await;
    for key in ["Tab", "Enter"] {
        let o = h.call("act", json!({"kind": "key", "key": key}), 60_000).await;
        assert!(o.ok, "{key}: {}", show(&o));
    }
    assert_eq!(h.saves(1).await, 1, "Enter reached the button");
    h.close().await;
}

/// A drag reads its guard with the mouse button still down. Cancelled there,
/// it lets go: a button left down would turn every later move into a drag.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_cancelled_drag_lets_go() {
    let h = H::start().await;
    h.go("ms=10000").await;
    let button = |name: &str| json!({"role": "button", "name": name});
    h.cancel_while_busy("busy-drag", json!({"kind": "drag", "target": button("Handle"), "to": button("Shelf")})).await;
    let o = h.call("act", fill("Ada"), 60_000).await;
    assert!(o.ok, "{}", show(&o));
    assert_eq!(h.recorded("released", 1).await, 1, "let go, once");
    h.close().await;
}

/// The page leaves while it is being dragged from, and the drag waits for its
/// guard until the next page is there. That page takes drops, in the same
/// place, and must receive nothing: the item was picked up on another page.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_drag_never_drops_on_the_page_that_came_next() {
    let h = H::start().await;
    h.go("ms=0").await;
    let button = |name: &str| json!({"role": "button", "name": name});
    let o = h.call("act", json!({"kind": "drag", "target": button("Parcel"), "to": button("Shelf")}), 30_000).await;
    assert_eq!(h.recorded("dragstart", 1).await, 1, "the page's own drag began: {}", show(&o));
    // The next page is there, and another action on it works: whatever it was
    // sent before that, it has recorded.
    let heading = json!({"kind": "visible", "target": {"role": "heading", "name": "Statement"}});
    let w = h.call("wait", json!({"until": heading}), 10_000).await;
    assert!(w.ok, "{}", show(&w));
    let next = h.call("act", json!({"kind": "key", "key": "Tab"}), 10_000).await;
    assert!(next.ok, "{}", show(&next));
    assert_eq!(h.recorded("dragged", 0).await, 0, "nothing was dropped on it: {:?}", h.fx.snapshot().s3);
    assert_eq!((code(&o), o.effect), ("outcome_unknown", Effect::Unknown), "{}", show(&o));
    h.close().await;
}

/// The same across frames: either end may be in a frame of another site. While
/// both pages stay, the item is dropped. If the frame leaves as the drag
/// starts, nothing is dropped anywhere.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_drag_between_frames_ends_when_either_page_leaves() {
    for from in ["top", "frame"] {
        for leave in [0, 1] {
            let h = H::start().await;
            let o = h.call("navigate", json!({"kind": "go", "url": h.fx.s4_url(&format!("drag?from={from}&leave={leave}"))}), 30_000).await;
            assert!(o.ok, "{}", show(&o));
            let button = |name: &str| match (name, from) {
                ("Parcel", "frame") | ("Shelf", "top") => json!({"role": "button", "name": name, "frame": "f1"}),
                _ => json!({"role": "button", "name": name}),
            };
            let o = h.call("act", json!({"kind": "drag", "target": button("Parcel"), "to": button("Shelf")}), 30_000).await;
            let case = format!("from {from}, leave {leave}: {} {:?}", show(&o), h.fx.snapshot().s3);
            assert_eq!(h.recorded("dragstart", 1).await, 1, "the page's own drag began: {case}");
            if leave == 0 {
                assert_eq!((code(&o), o.effect), ("", Effect::Dispatched), "{case}");
                assert_eq!(h.recorded("dropped", 1).await, 1, "{case}");
                // Both pages take drops: it must be the one with the shelf.
                let shelf = if from == "top" { "part" } else { "top" };
                assert!(h.fx.snapshot().s3.iter().any(|e| e.action == "dropped" && e.page == shelf), "{case}");
            } else {
                // Another action works: whatever a page was sent before it, it
                // has recorded.
                let next = h.call("act", json!({"kind": "click", "target": button("Shelf")}), 10_000).await;
                assert!(next.ok, "{} after {case}", show(&next));
                assert_eq!(h.recorded("dropped", 0).await + h.recorded("dragged", 0).await, 0, "{case}");
                assert_eq!((code(&o), o.effect), ("outcome_unknown", Effect::Unknown), "{case}");
                assert!(o.elapsed_ms < 15_000, "the page's leaving ended it, not the deadline: {case}");
            }
            h.close().await;
        }
    }
}

/// The browser going away ends the wait at once. Every tab is gone with it, but
/// that is not the page closing its tab in answer to the click, which is
/// answered as sent: here nobody knows what became of the click.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_browser_lost_during_the_read_is_not_a_closed_tab() {
    tokio::join!(lose_browser_during(save(None)), lose_browser_during(fill("Ada")));
}

async fn lose_browser_during(action: Value) {
    let h = H::start().await;
    h.go("ms=10000&typing=10000").await;
    let call = Call::new("act", action).with_timeout(Duration::from_secs(60));
    let c = h.c.clone();
    let run = tokio::spawn(async move { c.call(call).await });
    assert_eq!(h.recorded("working", 1).await, 1, "the page is busy");
    // Several tests share this process, so this test's controller is the child
    // that was given this fixture's address. Its first process is the browser.
    let cmdline = |pid: i32| String::from_utf8_lossy(&std::fs::read(format!("/proc/{pid}/cmdline")).unwrap_or_default()).into_owned();
    let controller = procs::descendants(std::process::id() as i32)
        .into_iter()
        .find(|p| cmdline(p.pid).contains(&h.fx.allowed_origin()))
        .expect("the controller runs");
    let browser = procs::descendants(controller.pid)
        .into_iter()
        .find(|p| cmdline(p.pid).contains("--remote-debugging-pipe") && !cmdline(p.pid).contains("--type="))
        .expect("the browser runs");
    let started = Instant::now();
    // SAFETY: plain kill(2) on a process of this test's own controller.
    unsafe { libc::kill(browser.pid, libc::SIGKILL) };
    let o = run.await.unwrap().unwrap();
    assert_eq!((code(&o), o.effect), ("session_lost", Effect::Unknown), "{}", show(&o));
    assert!(started.elapsed() < Duration::from_secs(30), "{:?}", started.elapsed());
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
    // The page closes its own tab, which Chrome allows only in a tab that a
    // page opened.
    h.go("ms=1500&then=close").await;
    let o = h.call("act", json!({"kind": "click", "target": {"role": "link", "name": "Another tab"}}), 30_000).await;
    let tab = o.data.as_ref().and_then(|d| d["newTabs"][0]["tab"].as_str()).unwrap_or_else(|| panic!("{}", show(&o))).to_string();
    let started = Instant::now();
    let call = Call::new("act", save(None)).with_timeout(Duration::from_secs(60)).with_tab(&tab);
    let o = h.c.call(call).await.expect("transport works");
    assert!(o.ok, "{}", show(&o));
    assert_eq!(o.effect, Effect::Dispatched, "sent, then the tab closed: {}", show(&o));
    assert!(started.elapsed() < bound, "{:?}", started.elapsed());
    // The close can reach Schlub just after the answer, but it did happen.
    let closed_by = Instant::now() + Duration::from_secs(10);
    loop {
        let list = h.call("tab", json!({"kind": "list"}), 10_000).await.data.unwrap_or_default();
        if list["tabs"].as_array().is_some_and(|l| l.iter().any(|t| t["tab"] == json!(tab) && t["state"] == "closed")) {
            break;
        }
        assert!(Instant::now() < closed_by, "the tab never closed: {list}");
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert_eq!(h.saves(3).await, 3, "each click was sent once");
    h.close().await;
}

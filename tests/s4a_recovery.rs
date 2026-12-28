//! S4a browser tests: verification, recovery and uncertainty
//! (`docs/s4a.md`, roadmap S4a).
//!
//! Like `tests/s3_loop.rs`, every test drives a real Chromium through the Rust
//! client against the loopback fixture and judges effects by the fixture's
//! **server-side ledger**. What Schlub reports (effect, error code, evidence) is
//! checked separately from what actually happened, because the S3 baseline found
//! the two can disagree: in T8 the write happened, but the reported evidence for
//! it was invalid.
//!
//! | S4a item | tests |
//! |---|---|
//! | #1 preparation is not verification | `preparation_never_verifies_an_action`, `explicit_scrolling_is_still_verified` |
//! | #2 unmet expectations keep their reasons | `unmet_expectations_say_what_was_observed` |
//! | #3 delivered versus uncertain | `delivered_input_is_reported_with_proof_of_arrival` |
//! | #4 undecidable conditions stop early | `conditions_that_can_never_be_decided_stop_at_once` |
//! | T6 lost replies, partial batch, new process | `lost_replies_never_cause_a_second_write` |
//!
//! Requires a supported Chromium (`SCHLUB_TEST_ENGINE` selects one). Never
//! silently skipped.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use schlub::client::{Call, Client};
use schlub::protocol::outcome::{Effect, Outcome};
use schlub_fixture::Fixture;
use schlub_fixture::s3::S3Entry;
use serde_json::{Value, json};

fn exe() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_schlub"))
}

/// A fixture plus a persistent controller allowed only on its allowed origin.
struct H {
    fx: Fixture,
    c: Client,
}

impl H {
    async fn start() -> H {
        H::on(Fixture::start().await.expect("fixture starts")).await
    }

    /// A new controller process on an existing fixture (same server ledger).
    async fn on(fx: Fixture) -> H {
        let mut b = Client::builder(exe()).allow_origin(&fx.allowed_origin());
        if let Ok(e) = std::env::var("SCHLUB_TEST_ENGINE")
            && !e.is_empty()
        {
            b = b.engine(&e);
        }
        let c = b.spawn().await.expect("controller starts");
        H { fx, c }
    }

    /// Call an operation. A `timeoutMs` key in `args` is the request's own
    /// timeout (the envelope field), not an operation argument.
    async fn call(&self, op: &str, mut args: Value) -> Outcome {
        let timeout = args.as_object_mut().and_then(|m| m.remove("timeoutMs")).and_then(|v| v.as_u64());
        let mut call = Call::new(op, args);
        if let Some(ms) = timeout {
            call = call.with_timeout(Duration::from_millis(ms));
        }
        self.c.call(call).await.expect("transport works")
    }

    async fn ok(&self, op: &str, args: Value) -> Value {
        let o = self.call(op, args.clone()).await;
        assert!(o.ok, "{op} {args} failed: {}", show(&o));
        o.data.unwrap_or(Value::Null)
    }

    async fn go(&self, page: &str) {
        self.ok("navigate", json!({"kind": "go", "url": self.fx.s3_url(page)})).await;
    }

    /// A semantic observation's revision (`r<n>`).
    async fn revision(&self) -> String {
        let d = self.ok("observe", json!({"view": "semantic"})).await;
        d["revision"].as_str().expect("record views have a revision").to_string()
    }

    fn ledger(&self) -> Vec<S3Entry> {
        self.fx.snapshot().s3
    }

    /// Wait until the ledger has at least `n` entries, then a little longer so
    /// an unexpected extra write is caught too.
    async fn ledger_settled(&self, n: usize, within: Duration) -> Vec<S3Entry> {
        let end = Instant::now() + within;
        while self.ledger().len() < n && Instant::now() < end {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        tokio::time::sleep(Duration::from_millis(300)).await;
        self.ledger()
    }

    /// Wait until `request status` reports `id` as `pending` (admitted and
    /// running), so an event that follows is known to happen after dispatch.
    /// Fails if the request finishes first, or after 20 s.
    async fn wait_admitted(&self, id: &str) {
        let end = Instant::now() + Duration::from_secs(20);
        loop {
            let s = self.ok("request", json!({"kind": "status", "requestId": id})).await;
            match s["state"].as_str() {
                Some("pending") => return,
                Some("unknown") => {}
                other => panic!("{id} is {other:?} before it was seen running: {s}"),
            }
            assert!(Instant::now() < end, "{id} was not admitted within 20 s: {s}");
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    }

    /// `request status` for an ID, once it is no longer pending (bounded).
    async fn settled_status(&self, id: &str) -> Value {
        let end = Instant::now() + Duration::from_secs(6);
        loop {
            let s = self.ok("request", json!({"kind": "status", "requestId": id})).await;
            if s["state"] != "pending" || Instant::now() > end {
                return s;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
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

fn detail(o: &Outcome) -> Value {
    o.error.as_ref().and_then(|e| e.detail.clone()).unwrap_or(Value::Null)
}

fn entries(l: &[S3Entry]) -> Vec<(String, String)> {
    l.iter().map(|e| (e.action.clone(), e.item.clone())).collect()
}

fn pair(a: &str, i: &str) -> (String, String) {
    (a.to_string(), i.to_string())
}

/// Click "Archive message 9" on the nested-scroll page (T8), expecting the
/// view observed before to change. Message 9 starts outside the inner panel's
/// viewport and the panel outside the page's, so the action must scroll both
/// before it can click: that scrolling is the action's preparation.
async fn archive_nine(h: &H, result: &str) -> Outcome {
    h.go(&format!("scroll?seed=1&result={result}")).await;
    let rev = h.revision().await;
    h.call(
        "act",
        json!({"kind": "click", "target": {"role": "button", "name": "Archive message 9"},
               "expect": {"kind": "changedSince", "revision": rev}, "timeoutMs": 3000}),
    )
    .await
}

/// S4a #1. In all three T8 runs of the S3 baseline, Schlub answered `verified`
/// although the only change to the view was its own scrolling before the click.
/// Server state and reported evidence are graded separately: the write must
/// happen exactly once, and only a change after the input may verify it.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn preparation_never_verifies_an_action() {
    let h = H::start().await;

    // The baseline page: the click lands and is recorded, but nothing changes
    // after it. Not verified, and reported as delivered but unconfirmed.
    let o = archive_nine(&h, "silent").await;
    assert!(!o.ok && o.effect != Effect::Verified, "preparation verified the click: {}", show(&o));
    assert_eq!((code(&o), o.effect), ("outcome_unknown", Effect::Unknown), "{}", show(&o));
    let d = detail(&o);
    assert_eq!(d["delivered"], true, "{d}");
    // Unconfirmed is not failed (usability pass: agents with only "done" or
    // "failed" to report said "failed" for writes that had landed). The
    // message names the read to send and how to report it, and never
    // suggests sending the click again.
    let msg = &o.error.as_ref().unwrap().message;
    assert!(msg.contains("Do not repeat the action") && msg.contains("detail.check") && msg.contains("not as failed"), "{msg}");
    assert!(d["check"].is_object(), "the read it names is there: {d}");
    let note = d["observed"].as_array().and_then(|a| a.iter().find(|n| n["condition"] == "changedSince")).cloned();
    let note = note.unwrap_or_else(|| panic!("the error says what the condition saw: {d}"));
    assert_eq!((note["changedAfterInput"].clone(), note["changedBeforeInput"].clone()), (json!(false), json!(true)), "{d}");
    let l = h.ledger_settled(1, Duration::from_secs(3)).await;
    assert_eq!(entries(&l), vec![pair("archive", "9")], "exactly one write");

    // The caller's own revision keeps its meaning for waits: the view did change
    // since it (the panels scrolled), and a wait says so at once.
    let rev_before = {
        h.go("scroll?seed=1").await;
        h.revision().await
    };
    let o = h.call("act", json!({"kind": "scroll", "to": {"role": "button", "name": "Archive message 9"}, "return": "none"})).await;
    assert!(o.ok, "{}", show(&o));
    let w = h.call("wait", json!({"until": {"kind": "changedSince", "revision": rev_before}, "timeoutMs": 1000})).await;
    assert!(w.ok, "a wait compares with the caller's revision: {}", show(&w));

    // Positive control: the page shows the result right after the input.
    let before = h.ledger().len();
    let o = archive_nine(&h, "visible").await;
    assert!(o.ok && o.effect == Effect::Verified, "{}", show(&o));
    assert_eq!(o.evidence.as_ref().map(|e| e["before"].clone()), Some(json!(false)), "{}", show(&o));
    let l = h.ledger_settled(before + 1, Duration::from_secs(3)).await;
    assert_eq!(entries(&l[before..]), vec![pair("archive", "9")]);

    // Delayed confirmation (600 to 1,199 ms later) is still waited for.
    let before = h.ledger().len();
    let o = archive_nine(&h, "delayed").await;
    assert!(o.ok && o.effect == Effect::Verified, "{}", show(&o));
    let l = h.ledger_settled(before + 1, Duration::from_secs(3)).await;
    assert_eq!(entries(&l[before..]), vec![pair("archive", "9")]);

    // No-effect control: the button does nothing. No write, no verification.
    let before = h.ledger().len();
    let o = archive_nine(&h, "noop").await;
    assert_eq!((code(&o), o.effect), ("outcome_unknown", Effect::Unknown), "{}", show(&o));
    let l = h.ledger_settled(before, Duration::from_secs(1)).await;
    assert_eq!(l.len(), before, "a no-op control records nothing");
    h.close().await;
}

/// S4a #1, the other side: when scrolling *is* the action, it is the effect
/// and verifies a `changedSince` expectation, as before.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn explicit_scrolling_is_still_verified() {
    let h = H::start().await;
    h.go("scroll?seed=1").await;
    let rev = h.revision().await;
    let o = h
        .call(
            "act",
            json!({"kind": "scroll", "to": {"role": "button", "name": "Archive message 9"}, "expect": {"kind": "changedSince", "revision": rev}, "timeoutMs": 3000}),
        )
        .await;
    assert!(o.ok && o.effect == Effect::Verified, "{}", show(&o));
    // Scrolling a panel by a distance, likewise.
    let rev = h.revision().await;
    let o = h
        .call(
            "act",
            json!({"kind": "scroll", "target": {"role": "region", "name": "Messages"}, "dy": -400, "expect": {"kind": "changedSince", "revision": rev}, "timeoutMs": 3000}),
        )
        .await;
    assert!(o.ok && o.effect == Effect::Verified, "{}", show(&o));
    assert!(h.ledger().is_empty(), "scrolling writes nothing");
    h.close().await;
}

/// The record named `name` in a semantic view.
fn record(nodes: &[Value], name: &str) -> Value {
    nodes.iter().find(|r| r["name"] == name).cloned().unwrap_or_else(|| panic!("no record named {name}: {nodes:?}"))
}

/// S4a #2. T3 seed 1 in the S3 baseline: the phone field shows
/// `(555) 123-4567` for `5551234567`, the model's exact-text expectation timed
/// out, the error said nothing more, and it filled the field three times. Now
/// the error carries the action's read-back and what the condition saw, and the
/// reformatted value is explained but never counted as a match.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn unmet_expectations_say_what_was_observed() {
    let h = H::start().await;
    h.go("controlled?seed=1").await;
    let phone = json!({"label": "Phone"});
    let o = h
        .call(
            "act",
            json!({"kind": "fill", "target": phone, "text": "5551234567",
                   "expect": {"kind": "textEquals", "target": phone, "text": "5551234567"}, "timeoutMs": 1500}),
        )
        .await;
    assert_eq!((code(&o), o.effect), ("outcome_unknown", Effect::Unknown), "{}", show(&o));
    let d = detail(&o);
    assert_eq!((d["last"].clone(), d["delivered"].clone()), (json!("false"), json!(true)), "{d}");
    assert_eq!(d["action"]["value"], "(555) 123-4567", "the action's own read-back: {d}");
    assert_eq!((d["action"]["matches"].clone(), d["action"]["reformatted"].clone()), (json!(false), json!(true)), "{d}");
    let seen = &d["observed"][0];
    assert_eq!((seen["text"].as_str(), seen["sameIgnoringFormatting"].clone()), (Some("(555) 123-4567"), json!(true)), "{d}");
    assert_eq!(seen["source"], "untrusted_page", "page text is labelled: {d}");
    assert!(d["waitedMs"].as_u64().is_some_and(|w| w >= 1000), "{d}");

    // Without an expectation, a reformatted value is reported, never verified.
    let o = h.call("act", json!({"kind": "fill", "target": phone, "text": "5551234567"})).await;
    assert!(o.ok && o.effect == Effect::Dispatched, "{}", show(&o));
    let ev = o.evidence.clone().unwrap_or_default();
    assert_eq!(
        (ev["matches"].clone(), ev["reformatted"].clone(), ev["value"].clone()),
        (json!(false), json!(true), json!("(555) 123-4567"))
    );
    // Rejected input: the quantity field reverts letters, so it stays empty.
    let o = h.call("act", json!({"kind": "fill", "target": {"label": "Quantity"}, "text": "abc"})).await;
    let ev = o.evidence.clone().unwrap_or_default();
    assert!(o.ok && o.effect == Effect::Dispatched && ev["empty"] == true && ev["value"] == "", "{}", show(&o));
    // A field that does not exist and a field left unchanged say so too.
    let o = h.call("wait", json!({"until": {"kind": "textEquals", "target": {"label": "Fax"}, "text": "1"}, "timeoutMs": 500})).await;
    assert_eq!(code(&o), "deadline", "{}", show(&o));
    assert_eq!(detail(&o)["observed"][0]["found"], 0, "{}", show(&o));
    // The views show what the fields hold (S4a #5), so no read is needed at all.
    let d = h.ok("observe", json!({"view": "semantic"})).await;
    let nodes = d["nodes"].as_array().cloned().unwrap_or_default();
    assert_eq!(record(&nodes, "Phone")["value"], "(555) 123-4567", "{nodes:?}");
    assert!(record(&nodes, "Quantity").get("value").is_none(), "an empty field shows no value");
    // Nothing was saved by any of this.
    assert!(h.ledger().is_empty(), "{:?}", h.ledger());

    // T1-like (a row rendered at load, so no scrolling is involved): an
    // expectation whose target matches every row cannot be
    // decided. The error says why and names candidates (capped at five).
    h.go("list?seed=2").await;
    let row = json!({"role": "listitem", "hasText": "Item 0003"});
    let o = h
        .call(
            "act",
            json!({"kind": "click", "target": {"role": "button", "name": "Delete", "within": row},
                   "expect": {"kind": "hidden", "target": {"role": "button", "name": "Delete"}}, "timeoutMs": 1500}),
        )
        .await;
    assert_eq!((code(&o), o.effect), ("outcome_unknown", Effect::Unknown), "{}", show(&o));
    let d = detail(&o);
    assert_eq!(d["last"], "unknown", "{d}");
    assert!(d["reason"].as_str().is_some_and(|r| r.contains("elements match")), "{d}");
    let candidates = d["observed"][0]["candidates"].as_array().cloned().unwrap_or_default();
    assert!(!candidates.is_empty() && candidates.len() <= 5, "{d}");
    let l = h.ledger_settled(1, Duration::from_secs(3)).await;
    assert_eq!(entries(&l), vec![pair("delete", "0003")], "one write, no retry");
    h.close().await;
}

/// S4a #3, reviewed against D10. A missing result stays `outcome_unknown`
/// (the site's state is not known), but the detail proves the input reached
/// its target (`delivered: true`) and the message says not to resend; Schlub
/// itself never resends. Two intentional requests on a repeatable control
/// still produce two effects.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn delivered_input_is_reported_with_proof_of_arrival() {
    let h = H::start().await;
    // T6 seeds 1 and 2: cancel order 2 on the silent SPA page.
    for seed in [1, 2] {
        h.go(&format!("spa/orders?seed={seed}")).await;
        let rev = h.revision().await;
        let before = h.ledger().len();
        let o = h
            .call(
                "act",
                json!({"kind": "click", "target": {"role": "button", "name": "Cancel order 2"},
                       "expect": {"kind": "changedSince", "revision": rev}, "timeoutMs": 1500}),
            )
            .await;
        assert_eq!((code(&o), o.effect), ("outcome_unknown", Effect::Unknown), "{}", show(&o));
        let e = o.error.as_ref().expect("an error");
        assert!(!e.retryable && e.next == "inspect_receipt", "{}", show(&o));
        assert!(e.message.contains("reached its target") && e.message.contains("Do not repeat"), "{}", e.message);
        assert_eq!(detail(&o)["delivered"], true, "{}", show(&o));
        assert_eq!(o.exit_code(), 5);
        let l = h.ledger_settled(before + 1, Duration::from_secs(2)).await;
        assert_eq!(entries(&l[before..]), vec![pair("cancel", "2")], "exactly one cancel, never resent");
    }
    // Visible confirmation: verified, one write.
    h.go("spa/orders?seed=1&result=visible").await;
    let before = h.ledger().len();
    let o = h
        .call(
            "act",
            json!({"kind": "click", "target": {"role": "button", "name": "Cancel order 2"},
                   "expect": {"kind": "visible", "target": {"role": "status", "hasText": "Order 2 cancelled"}}, "timeoutMs": 2000}),
        )
        .await;
    assert!(o.ok && o.effect == Effect::Verified, "{}", show(&o));
    let l = h.ledger_settled(before + 1, Duration::from_secs(2)).await;
    assert_eq!(entries(&l[before..]), vec![pair("cancel", "2")]);
    // Two intentional clicks with distinct request IDs are two effects: nothing
    // suppresses a second click that the caller asked for.
    h.go("spa/orders?seed=1").await;
    let before = h.ledger().len();
    for id in ["first-cancel", "second-cancel"] {
        let o =
            h.c.call(Call::new("act", json!({"kind": "click", "target": {"role": "button", "name": "Cancel order 3"}})).with_id(id))
                .await
                .expect("transport works");
        assert!(o.ok && o.effect == Effect::Dispatched, "{}", show(&o));
    }
    let l = h.ledger_settled(before + 2, Duration::from_secs(2)).await;
    assert_eq!(entries(&l[before..]), vec![pair("cancel", "3"), pair("cancel", "3")]);
    // The same ID again is a replay of the stored result, not a new click.
    let replay = h
        .c
        .call(Call::new("act", json!({"kind": "click", "target": {"role": "button", "name": "Cancel order 3"}})).with_id("second-cancel"))
        .await
        .expect("transport works");
    assert!(replay.ok, "{}", show(&replay));
    let l = h.ledger_settled(before + 2, Duration::from_secs(1)).await;
    assert_eq!(l.len(), before + 2, "a replayed request dispatches nothing");
    // Input whose arrival nothing proves (a hover moves the pointer; no guard
    // observes a press) says so, and only then suggests the action may need
    // repeating, after the page shows it had no effect.
    let o = h
        .call(
            "act",
            json!({"kind": "hover", "target": {"role": "button", "name": "Cancel order 1"},
                   "expect": {"kind": "visible", "target": {"role": "tooltip"}}, "timeoutMs": 800}),
        )
        .await;
    assert_eq!((code(&o), o.effect), ("outcome_unknown", Effect::Unknown), "{}", show(&o));
    assert_eq!(detail(&o)["delivered"], false, "{}", show(&o));
    assert!(o.error.as_ref().is_some_and(|e| e.message.contains("arrival is not certain")), "{}", show(&o));
    assert_eq!(h.ledger().len(), before + 2, "hovering records nothing");
    h.close().await;
}

/// S4a #4. A condition that names a retired ref or an evicted revision can
/// never be decided; waiting stops at once with the reason. An ambiguous
/// condition, which the page could still resolve, gets its deadline, and a
/// condition that becomes true later is still waited for.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn conditions_that_can_never_be_decided_stop_at_once() {
    let h = H::start().await;
    h.go("dupes?seed=1").await;
    let o = h.call("wait", json!({"until": {"kind": "visible", "target": {"ref": "e999"}}, "timeoutMs": 4000})).await;
    assert_eq!(code(&o), "stale_ref", "{}", show(&o));
    assert!(o.elapsed_ms < 1500, "stopped early: {} ms", o.elapsed_ms);
    assert_eq!(detail(&o)["permanent"], true, "{}", show(&o));
    let o = h.call("wait", json!({"until": {"kind": "changedSince", "revision": "r999"}, "timeoutMs": 4000})).await;
    assert_eq!(code(&o), "stale_view", "{}", show(&o));
    assert!(o.elapsed_ms < 1500, "stopped early: {} ms", o.elapsed_ms);
    // Ambiguous: three Edit buttons. Waited for until the deadline, with the reason.
    let started = Instant::now();
    let o = h.call("wait", json!({"until": {"kind": "visible", "target": {"role": "button", "name": "Edit"}}, "timeoutMs": 800})).await;
    assert_eq!(code(&o), "deadline", "{}", show(&o));
    assert!(started.elapsed() >= Duration::from_millis(700), "an ambiguous condition keeps its deadline");
    assert_eq!(detail(&o)["last"], "unknown", "{}", show(&o));
    // Delayed success: the status appears 600 to 1,199 ms after the click.
    h.go("dupes?seed=1&result=delayed").await;
    let o = h
        .call(
            "act",
            json!({"kind": "click", "target": {"role": "button", "name": "Edit", "within": {"role": "article", "hasText": "Gamma"}},
                   "expect": {"kind": "visible", "target": {"role": "status", "hasText": "Editing Gamma"}}, "timeoutMs": 3000}),
        )
        .await;
    assert!(o.ok && o.effect == Effect::Verified, "{}", show(&o));
    h.close().await;
}

/// S4a #8. A closed native drop-down list lists its choices on its own record;
/// its options get no refs, and clicking one is refused at once with the way to
/// choose it. An open list (`multiple`) keeps its option records.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn closed_lists_offer_choices_not_dead_targets() {
    let h = H::start().await;
    h.go("cart?seed=2").await;
    let d = h.ok("observe", json!({"view": "semantic"})).await;
    let nodes = d["nodes"].as_array().cloned().unwrap_or_default();
    assert!(!nodes.iter().any(|r| r["role"] == "option"), "no refs for closed options: {nodes:?}");
    let size = record(&nodes, "Size");
    // The cart page starts with no size chosen (`selectedIndex = -1`), so
    // there is no value to report yet.
    assert_eq!((size["options"].clone(), size["value"].clone()), (json!(["S", "M", "L"]), Value::Null), "{size}");
    let started = Instant::now();
    let o = h.call("act", json!({"kind": "click", "target": {"role": "option", "name": "M"}, "timeoutMs": 5000})).await;
    assert_eq!((code(&o), o.effect), ("not_actionable", Effect::None), "{}", show(&o));
    assert!(started.elapsed() < Duration::from_secs(2), "refused at once, not after the deadline");
    assert!(o.error.as_ref().is_some_and(|e| e.message.contains("`select`")), "{}", show(&o));
    let o = h.call("act", json!({"kind": "select", "target": {"label": "Size"}, "values": ["M"]})).await;
    assert!(o.ok && o.effect == Effect::Verified, "{}", show(&o));
    let d = h.ok("observe", json!({"view": "semantic"})).await;
    assert_eq!(record(d["nodes"].as_array().unwrap(), "Size")["value"], "M");
    h.go("forms").await;
    let d = h.ok("observe", json!({"view": "semantic"})).await;
    let nodes = d["nodes"].as_array().cloned().unwrap_or_default();
    assert!(nodes.iter().any(|r| r["role"] == "option" && r["name"] == "Olives"), "open lists keep option records: {nodes:?}");
    assert_eq!(record(&nodes, "Country")["options"], json!(["Portugal", "Spain", "France", "Germany"]));
    assert!(h.ledger().is_empty());
    h.close().await;
}

/// S13: a target sought `within` a heading (which does not hold the section
/// below it) is refused once the page is quiet, not after the deadline, with the matches in the
/// section that heading names as candidates; their ref is the right one.
/// Nothing is sent before the caller chooses. A heading name the page lacks
/// is still a plain `not_found`.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_target_inside_a_heading_offers_the_section_s_matches() {
    let h = H::start().await;
    h.go("dupes?seed=1").await;
    let started = Instant::now();
    let o = h
        .call("act", json!({"kind": "click", "target": {"role": "button", "name": "Edit", "within": {"role": "heading", "name": "Gamma"}}, "timeoutMs": 8000}))
        .await;
    assert_eq!((code(&o), o.effect), ("not_found", Effect::None), "{}", show(&o));
    assert!(started.elapsed() < Duration::from_secs(5), "answered once quiet: {:?}", started.elapsed());
    let e = o.error.as_ref().unwrap();
    assert!(e.message.contains("a heading does not contain the section below it") && e.message.contains("Gamma"), "{}", show(&o));
    assert_eq!(e.candidates.len(), 1, "{}", show(&o));
    let r = e.candidates[0]["ref"].as_str().unwrap().to_string();
    assert!(h.ledger().is_empty(), "nothing sent before the choice");
    let o = h.call("act", json!({"kind": "click", "target": {"ref": r}})).await;
    assert!(o.ok, "{}", show(&o));
    assert_eq!(entries(&h.ledger()), vec![pair("edit", "Gamma")], "the candidate is Gamma's Edit");
    let o = h
        .call("act", json!({"kind": "click", "target": {"role": "button", "name": "Edit", "within": {"role": "heading", "name": "Omega"}}, "timeoutMs": 1500}))
        .await;
    assert_eq!(code(&o), "not_found", "{}", show(&o));
    assert!(o.error.as_ref().unwrap().candidates.is_empty(), "{}", show(&o));
    // A heading narrowed by `hasText` is not given section candidates (the
    // section lookup matches by name only); the ordinary not_found answers.
    let o = h
        .call(
            "act",
            json!({"kind": "click", "target": {"role": "button", "name": "Edit", "within": {"role": "heading", "name": "Gamma", "hasText": "Gamma"}}, "timeoutMs": 1500}),
        )
        .await;
    assert_eq!(code(&o), "not_found", "{}", show(&o));
    assert!(!o.error.as_ref().unwrap().message.contains("a heading does not contain the section below it"), "{}", show(&o));
    assert_eq!(entries(&h.ledger()), vec![pair("edit", "Gamma")], "nothing more sent");
    h.close().await;
}

/// S4a #2 and #5: protected fields. Every field on the `protected` page holds a
/// synthetic marker; none may appear in any output (views of every kind,
/// condition errors, action evidence, batches, replays), whatever the field's
/// type claims. Ordinary fields keep showing their values.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn protected_values_never_leave_the_page() {
    let h = H::start().await;
    h.go("protected").await;
    let mut outputs: Vec<String> = Vec::new();
    for view in [
        json!({"view": "semantic"}),
        json!({"view": "structure"}),
        json!({"view": "text"}),
        json!({"view": "semantic", "interactive": false}),
    ] {
        let o = h.call("observe", view).await;
        assert!(o.ok, "{}", show(&o));
        outputs.push(show(&o));
    }
    let nodes = serde_json::from_str::<Value>(&outputs[0]).unwrap()["data"]["nodes"].as_array().cloned().unwrap_or_default();
    assert_eq!(record(&nodes, "City")["value"], "Springfield");
    assert_eq!(record(&nodes, "Passenger")["value"], "Ada", "a word that merely starts with \"pass\" is not protected");
    for name in ["Code", "Card", "Answer", "PIN", "Note"] {
        let r = record(&nodes, name);
        assert_eq!((r["protected"].clone(), r.get("value")), (json!(true), None), "{name}: {r}");
    }
    for label in ["Password", "Code", "Card", "Answer", "PIN", "Note"] {
        let o = h.call("wait", json!({"until": {"kind": "textEquals", "target": {"label": label}, "text": "x"}, "timeoutMs": 300})).await;
        assert!(!o.ok, "{}", show(&o));
        outputs.push(show(&o));
    }
    // Typing into a protected text field works but is never read back.
    let o = h
        .call(
            "act",
            json!({"kind": "fill", "target": {"label": "PIN"}, "text": "MARKER-PIN-5",
                   "expect": {"kind": "textEquals", "target": {"label": "PIN"}, "text": "0000"}, "timeoutMs": 500}),
        )
        .await;
    assert_eq!(code(&o), "outcome_unknown", "{}", show(&o));
    outputs.push(show(&o));
    let o =
        h.c.call(Call::new("act", json!({"kind": "fill", "target": {"label": "Code"}, "text": "123456"})).with_id("otp-fill"))
            .await
            .unwrap();
    assert!(o.ok && o.warnings.iter().any(|w| w.code == "value_protected"), "{}", show(&o));
    outputs.push(show(&o));
    let replay =
        h.c.call(Call::new("act", json!({"kind": "fill", "target": {"label": "Code"}, "text": "123456"})).with_id("otp-fill"))
            .await
            .unwrap();
    outputs.push(show(&replay));
    let o = h
        .call(
            "batch",
            json!({"steps": [{"op": "observe", "args": {"view": "semantic"}},
                             {"op": "act", "args": {"kind": "type", "target": {"label": "Card"}, "text": "4"}},
                             {"op": "extract", "args": {"rows": {"role": "textbox"}, "fields": {"name": {"from": "name"}}}}],
                   "return": "all"}),
        )
        .await;
    outputs.push(show(&o));
    for out in &outputs {
        for marker in schlub_fixture::s3::PROTECTED_MARKERS {
            assert!(!out.contains(marker), "{marker} leaked: {out}");
        }
        assert!(!out.contains("123456"), "a typed code leaked: {out}");
    }
    h.close().await;
}

/// PR #8 review (P1): the scan that finds protected fields shares one walk with
/// the scroll-container scan, which reports at most 16 containers. On a page
/// with more containers than that before its fields, the walk used to stop at
/// the 16th, leaving every later protected field unmarked, so its value was
/// shown. The page here puts 20 scroll containers before the fields.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn protected_values_stay_hidden_past_the_scroll_container_cap() {
    let h = H::start().await;
    h.go("protected?scrollers=20").await;
    let mut outputs = Vec::new();
    for view in [json!({"view": "semantic"}), json!({"view": "structure"}), json!({"view": "semantic", "interactive": false})] {
        let o = h.call("observe", view).await;
        assert!(o.ok, "{}", show(&o));
        outputs.push(show(&o));
    }
    let nodes = serde_json::from_str::<Value>(&outputs[0]).unwrap()["data"]["nodes"].as_array().cloned().unwrap_or_default();
    for name in ["Code", "Card", "Answer", "PIN", "Note"] {
        let r = record(&nodes, name);
        assert_eq!((r["protected"].clone(), r.get("value")), (json!(true), None), "{name}: {r}");
    }
    assert_eq!(record(&nodes, "City")["value"], "Springfield", "ordinary values are still shown");
    for out in &outputs {
        for marker in schlub_fixture::s3::PROTECTED_MARKERS {
            assert!(!out.contains(marker), "{marker} leaked: {out}");
        }
    }
    h.close().await;
}

/// The T6 regression for lost replies (docs/s4a.md, "T6 regression for #3 and
/// #7"), graded by the server ledger:
///
/// 1. Within a live controller, a caller that loses the reply after dispatch
///    and sends the *same* request again gets the stored result or in-flight
///    status: never a second click.
/// 2. Loss before dispatch: the request is cancelled with effect `none` and
///    nothing is written.
/// 3. A partial batch reports its applied prefix; replaying it adds nothing.
/// 4. A new controller process has no receipts from the old one: `request
///    status` says `unknown` rather than inventing a result, and the new
///    process does nothing on its own. (A lost connection ends the replay
///    guarantee; callers must check the site, not resend.)
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn lost_replies_never_cause_a_second_write() {
    let h = H::start().await;

    // 1. Reply lost after dispatch, same ID resent in the same controller.
    h.go("spa/orders?seed=1&result=delayed").await;
    let cancel2 = json!({"kind": "click", "target": {"role": "button", "name": "Cancel order 2"},
                         "expect": {"kind": "visible", "target": {"role": "status", "hasText": "Order 2 cancelled"}}});
    let call = Call::new("act", cancel2.clone()).with_id("t6-lost-after").with_timeout(Duration::from_secs(5));
    let c = h.c.clone();
    let lost = tokio::spawn(async move { c.call(call).await });
    // The server has the write: the click was certainly dispatched. Now the
    // caller loses the reply (its future is dropped, as a host would on a
    // broken pipe or a timeout of its own).
    let l = h.ledger_settled(1, Duration::from_secs(3)).await;
    assert_eq!(entries(&l), vec![pair("cancel", "2")]);
    lost.abort();
    let _ = lost.await;
    // While the original is still running, the identical request is told so
    // (`busy`, nothing sent by this reply) instead of running again.
    let resend = || h.c.call(Call::new("act", cancel2.clone()).with_id("t6-lost-after").with_timeout(Duration::from_secs(5)));
    let again = resend().await.expect("transport works");
    if code(&again) == "busy" {
        assert!(again.error.as_ref().is_some_and(|e| e.message.contains("still running")), "{}", show(&again));
    }
    let s = h.settled_status("t6-lost-after").await;
    assert_eq!(s["state"], "done", "{s}");
    // Once it has finished, the identical request returns the stored result,
    // which admits the click that happened.
    let stored = resend().await.expect("transport works");
    assert_ne!(stored.effect, Effect::None, "the stored result must not deny the click: {}", show(&stored));
    let l = h.ledger_settled(1, Duration::from_millis(1500)).await;
    assert_eq!(entries(&l), vec![pair("cancel", "2")], "a replay never clicks again");

    // 2. Reply lost before dispatch: the target never appears, the caller
    // gives up, and nothing is written.
    let call = Call::new("act", json!({"kind": "click", "target": {"role": "button", "name": "Cancel order 9"}}))
        .with_id("t6-lost-before")
        .with_timeout(Duration::from_secs(5));
    let c = h.c.clone();
    let lost = tokio::spawn(async move { c.call(call).await });
    // Lose the reply once the request is admitted and running (its target is
    // still missing, so nothing has been sent).
    h.wait_admitted("t6-lost-before").await;
    lost.abort();
    let _ = lost.await;
    let s = h.settled_status("t6-lost-before").await;
    assert_eq!(s["state"], "done", "{s}");
    assert_eq!(
        (s["receipt"]["effect"].clone(), s["receipt"]["error"].clone()),
        (json!("none"), json!("cancelled")),
        "cancelled before anything was sent: {s}"
    );
    assert_eq!(h.ledger().len(), 1);

    // 3. A partial batch: the first click lands, the second target is
    // missing. The applied prefix is reported; replaying the batch adds nothing.
    h.go("spa/orders?seed=2").await;
    let steps = json!({"return": "summary", "steps": [
        {"op": "act", "args": {"kind": "click", "target": {"role": "button", "name": "Cancel order 3"}}},
        {"op": "act", "timeoutMs": 600, "args": {"kind": "click", "target": {"role": "button", "name": "Cancel order 9"}}}
    ]});
    let first = h.c.call(Call::new("batch", steps.clone()).with_id("t6-partial")).await.expect("transport works");
    assert_eq!((first.ok, first.effect), (false, Effect::Partial), "{}", show(&first));
    let l = h.ledger_settled(2, Duration::from_secs(2)).await;
    assert_eq!(entries(&l[1..]), vec![pair("cancel", "3")]);
    let replay = h.c.call(Call::new("batch", steps).with_id("t6-partial")).await.expect("transport works");
    assert_eq!(replay.effect, Effect::Partial, "{}", show(&replay));
    let l = h.ledger_settled(2, Duration::from_secs(1)).await;
    assert_eq!(l.len(), 2, "replaying a partial batch never resends its applied prefix");

    // 4. The connection is lost while a write is in flight; a new process
    // starts. It holds no receipts and does nothing by itself.
    h.go("spa/orders?seed=1&result=delayed").await;
    let call = Call::new(
        "act",
        json!({"kind": "click", "target": {"role": "button", "name": "Cancel order 1"},
                                       "expect": {"kind": "visible", "target": {"role": "status", "hasText": "Order 1 cancelled"}}}),
    )
    .with_id("t6-lost-process")
    .with_timeout(Duration::from_secs(5));
    let c = h.c.clone();
    let lost = tokio::spawn(async move { c.call(call).await });
    let l = h.ledger_settled(3, Duration::from_secs(3)).await;
    assert_eq!(entries(&l[2..]), vec![pair("cancel", "1")]);
    let H { fx, c } = h;
    c.close().await.expect("controller exits cleanly");
    let _ = lost.await;
    let h = H::on(fx).await;
    let s = h.ok("request", json!({"kind": "status", "requestId": "t6-lost-process"})).await;
    assert_eq!(s["state"], "unknown", "a new process has no receipts from the old one: {s}");
    let l = h.ledger_settled(3, Duration::from_secs(1)).await;
    assert_eq!(l.len(), 3, "the new process resends nothing");
    h.close().await;
}

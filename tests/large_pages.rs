//! Pre-S6 optimization pass: finding things on pages too large to read whole
//! (`docs/optimization.md`). On the `huge` fixture page (a table of N orders,
//! each with a Delete button, then a small Billing form):
//!
//! * `observe {find}` returns the rows that hold a text, with refs that work;
//! * `hasText` and `text` selectors resolve over the whole document, exactly
//!   as on a page that reads whole, and stay strict (ambiguous, not guessed);
//! * an ambiguous target offers candidates whose refs work on that page;
//! * `changedSince` and deltas compare a part read on its own.
//!
//! Effects are judged by the fixture's server ledger. Requires a supported
//! Chromium (`SCHLUB_TEST_ENGINE` selects one). Never silently skipped.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use schlub::client::{Call, Client};
use schlub::protocol::outcome::{Effect, Outcome};
use schlub_fixture::Fixture;
use serde_json::{Value, json};

/// Rows well past the whole-page limit (about 5,000 rows on Chrome 158/159).
const HUGE: u32 = 12_000;

fn exe() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_schlub"))
}

struct H {
    fx: Fixture,
    c: Client,
}

impl H {
    async fn start() -> H {
        let fx = Fixture::start().await.expect("fixture starts");
        let mut b = Client::builder(exe()).allow_origin(&fx.allowed_origin());
        if let Ok(e) = std::env::var("SCHLUB_TEST_ENGINE")
            && !e.is_empty()
        {
            b = b.engine(&e);
        }
        let c = b.spawn().await.expect("controller starts");
        H { fx, c }
    }

    async fn call(&self, op: &str, args: Value) -> Outcome {
        self.c.call(Call::new(op, args).with_timeout(Duration::from_secs(30))).await.expect("transport works")
    }

    async fn call_within(&self, op: &str, args: Value, ms: u64) -> Outcome {
        self.c.call(Call::new(op, args).with_timeout(Duration::from_millis(ms))).await.expect("transport works")
    }

    async fn ok(&self, op: &str, args: Value) -> Value {
        let o = self.call(op, args.clone()).await;
        assert!(o.ok, "{op} {args} failed: {}", show(&o));
        o.data.unwrap_or(Value::Null)
    }

    async fn open(&self, query: &str) {
        self.ok("navigate", json!({"kind": "go", "url": self.fx.s3_url(&format!("huge?{query}"))})).await;
    }

    /// The ledger, waiting briefly for `n` entries.
    async fn ledger(&self, n: usize) -> Vec<String> {
        let deadline = Instant::now() + Duration::from_secs(3);
        while self.fx.snapshot().s3.len() < n && Instant::now() < deadline {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        self.fx.snapshot().s3.iter().map(|e| format!("{} {}", e.action, e.item)).collect()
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

/// A row deep in a huge table, found by its text: one find call returns the
/// row with its Delete button's ref, and that ref deletes exactly that row.
/// Text search is case and whitespace insensitive; counts are reported.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn find_returns_the_row_and_a_ref_that_works() {
    let h = H::start().await;
    h.open(&format!("rows={HUGE}")).await;
    // The whole page is too large to read (the starting point of every task here).
    let o = h.call("observe", json!({"view": "semantic"})).await;
    assert_eq!(code(&o), "budget_exceeded", "{}", show(&o));
    let m = &o.error.as_ref().unwrap().message;
    assert!(m.contains("`find`"), "the refusal names the search: {m}");

    let started = Instant::now();
    let d = h.ok("observe", json!({"find": "order #8097"})).await;
    let took = started.elapsed();
    assert_eq!(d["view"], "find", "{d}");
    assert_eq!(d["source"], "untrusted_page");
    assert_eq!(d["total"], 1, "{d}");
    let matches = d["matches"].as_array().cloned().unwrap_or_default();
    assert_eq!(matches.len(), 1, "{d}");
    let row = &matches[0];
    assert_eq!(row["role"], "row", "{d}");
    assert!(row["text"].as_str().unwrap().contains("Order #8097"), "{d}");
    assert_eq!(row["in"][0], json!({"role": "table", "name": "Orders"}), "{d}");
    let nodes = row["nodes"].as_array().cloned().unwrap_or_default();
    let del = nodes.iter().find(|r| r["name"] == "Delete").expect("the row's button");
    let del = del["ref"].as_str().expect("a ref").to_string();
    assert!(took < Duration::from_secs(5), "find took {took:?}");
    assert!(serde_json::to_string(&d).unwrap().len() < 2048, "the answer is small: {d}");

    let o = h.call("act", json!({"kind": "click", "target": {"ref": del}})).await;
    assert!(o.ok, "{}", show(&o));
    assert_eq!(h.ledger(1).await, vec!["delete 8097"]);
    // Sent but unconfirmed (the page shows nothing): the answer names the one
    // read that would show the result, the row it was found in, and that
    // read works on this page.
    assert_eq!(o.effect, Effect::Dispatched, "{}", show(&o));
    let check = o.data.as_ref().unwrap()["check"].clone();
    assert_eq!(check["view"], "semantic", "{check}");
    assert_eq!(check["scope"]["ref"], row["ref"], "the row: {check}");
    let d = h.ok("observe", check).await;
    assert!(d["nodes"].as_array().unwrap().iter().any(|r| r["name"] == "Delete"), "{d}");

    // A text in many rows: the first places, the total and `truncated`.
    let d = h.ok("observe", json!({"find": "Order #11", "maxBytes": 4096})).await;
    assert_eq!(d["total"], 1111, "Order #11 and #110..#119 and #1100..#1199 and #11000..#11999: {}", d["total"]);
    assert_eq!(d["truncated"], true);
    let shown = d["matches"].as_array().unwrap();
    assert!(!shown.is_empty() && shown.len() <= 10, "{d}");
    assert!(serde_json::to_string(&d).unwrap().len() <= 4096 + 512, "within its budget");
    // Nothing there: an empty answer, not an error.
    let d = h.ok("observe", json!({"find": "Order #99999"})).await;
    assert_eq!((d["total"].clone(), d["matches"].as_array().unwrap().len()), (json!(0), 0), "{d}");
    // Within a part: only that part is searched (Billing holds "City", the table does not).
    let d = h.ok("observe", json!({"find": "city", "scope": {"role": "region", "name": "Billing"}})).await;
    assert_eq!(d["total"], 1, "{d}");
    let d = h.ok("observe", json!({"find": "Delete", "scope": {"role": "region", "name": "Billing"}})).await;
    assert_eq!(d["total"], 0, "{d}");
    assert_eq!(h.ledger(1).await.len(), 1, "reads never write");
    h.close().await;
}

/// `hasText` and `text` resolve over the whole document on a huge page, with
/// the same meaning as on a page that reads whole: a row named by its text,
/// a button `within` it, an exact text, and ambiguity that is never guessed.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn text_selectors_work_at_any_size() {
    let h = H::start().await;
    h.open(&format!("rows={HUGE}")).await;
    let row = json!({"role": "row", "hasText": "Order #4097"});
    // A scope named by its text: read on its own.
    let d = h.ok("observe", json!({"view": "semantic", "scope": row})).await;
    let nodes = d["nodes"].as_array().cloned().unwrap_or_default();
    assert!(nodes.iter().any(|r| r["name"] == "Delete"), "{d}");
    assert!(nodes.len() < 6, "only the row was read: {d}");
    // Counts are counted over the whole document, as on a small page: css
    // exactly, a text form exactly while its search is complete. Reading the
    // target as its own part demanded one match and answered `ambiguous`.
    let rows = HUGE;
    let css = json!({"css": "table tbody tr"});
    let w = h.call_within("wait", json!({"until": {"kind": "count", "target": css, "min": 200}}), 10_000).await;
    assert!(w.ok, "a css count: {}", show(&w));
    let w = h.call_within("wait", json!({"until": {"kind": "count", "target": css, "min": rows, "max": rows}}), 10_000).await;
    assert!(w.ok, "an exact css count past the match cap: {}", show(&w));
    // "Order #1199" is in rows 1199 and 11990-11999.
    let text = json!({"role": "row", "hasText": "Order #1199"});
    let w = h.call_within("wait", json!({"until": {"kind": "count", "target": text, "min": 11, "max": 11}}), 10_000).await;
    assert!(w.ok, "a text count: {}", show(&w));
    let w = h.call_within("wait", json!({"until": {"kind": "count", "target": text, "max": 3}}), 1_500).await;
    assert_eq!(code(&w), "deadline", "{}", show(&w));
    assert_eq!(
        w.error.as_ref().unwrap().detail.as_ref().unwrap()["last"],
        "false",
        "a count above max is false, not undecided: {}",
        show(&w)
    );
    // A button within it, with an expectation confined to the same row.
    let o = h.call("act", json!({"kind": "click", "target": {"role": "button", "name": "Delete", "within": row}})).await;
    assert!(o.ok, "{}", show(&o));
    assert_eq!(h.ledger(1).await, vec!["delete 4097"]);
    // An exact text, as a target's `within`.
    let o = h.call("act", json!({"kind": "click", "target": {"role": "button", "name": "Delete", "within": {"text": "Order #10"}}})).await;
    // The text "Order #10" is the label cell, which holds no button.
    assert_eq!(code(&o), "not_found", "{}", show(&o));
    // A text in several rows is ambiguous, with candidates whose refs work here.
    let o = h
        .call(
            "act",
            json!({"kind": "click", "target": {"role": "button", "name": "Delete", "within": {"role": "row", "hasText": "Order #12"}}}),
        )
        .await;
    assert_eq!((code(&o), o.effect), ("ambiguous", Effect::None), "{}", show(&o));
    // An extraction of rows named by text works too.
    let x = h.ok("extract", json!({"rows": {"role": "row", "hasText": "Order #11999"}, "fields": [{"key": "label", "selector": {"role": "cell"}, "nth": 0, "read": "text"}]})).await;
    assert_eq!(x["rows"].as_array().map(Vec::len), Some(1), "{x}");
    assert_eq!(x["rows"][0][1], "Order #11999", "{x}");
    assert!(x["rows"][0][0].as_str().is_some_and(|r| r.starts_with('e')), "rows carry refs: {x}");
    assert_eq!(h.ledger(1).await, vec!["delete 4097"], "exactly one write");
    h.close().await;
}

/// An ambiguous target on a huge page lists candidates read in their own
/// rows: each has a ref that acts on that row and context that names it.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn candidates_on_a_huge_page_can_be_used() {
    let h = H::start().await;
    h.open(&format!("rows={HUGE}")).await;
    let o = h.call("act", json!({"kind": "click", "target": {"role": "button", "name": "Delete"}})).await;
    assert_eq!((code(&o), o.effect), ("ambiguous", Effect::None), "{}", show(&o));
    let e = o.error.as_ref().unwrap();
    assert!(e.message.starts_with(&format!("{HUGE} elements match")), "{}", e.message);
    assert_eq!(e.candidates.len(), 5, "{}", show(&o));
    assert_eq!(e.candidates[1]["context"], "Order #2", "{}", show(&o));
    let r = e.candidates[1]["ref"].as_str().expect("a ref").to_string();
    let o = h.call("act", json!({"kind": "click", "target": {"ref": r}})).await;
    assert!(o.ok, "{}", show(&o));
    assert_eq!(h.ledger(1).await, vec!["delete 2"]);
    // An unconfined target that is unique in the document resolves directly.
    let o = h.call("act", json!({"kind": "fill", "target": {"role": "textbox", "name": "City"}, "text": "Ely"})).await;
    assert!(o.ok && o.effect == Effect::Verified, "{}", show(&o));
    let o = h.call("act", json!({"kind": "click", "target": {"role": "button", "name": "Save"}})).await;
    assert!(o.ok, "{}", show(&o));
    assert_eq!(h.ledger(2).await, vec!["delete 2", "save Ely"]);
    // The button was read as its own part (no row or item around it), and
    // reading only the button cannot show the result, so the check is not
    // that part: with no whole-page revision it is a plain semantic read.
    assert_eq!(o.effect, Effect::Dispatched, "{}", show(&o));
    assert_eq!(o.data.as_ref().unwrap()["check"], json!({"view": "semantic"}), "{}", show(&o));
    // A part revision whose part the action removes has changed (the whole
    // page path already said so for a vanished scope; this said not_found).
    h.open(&format!("rows={HUGE}&remove=1")).await;
    let row = json!({"role": "row", "hasText": "Order #77 Delete"});
    let rev = h.ok("observe", json!({"view": "semantic", "scope": row})).await["revision"].clone();
    let o = h
        .call("act", json!({"kind": "click", "target": {"role": "button", "name": "Delete", "within": row}, "expect": {"kind": "changedSince", "revision": rev}}))
        .await;
    assert!(o.ok && o.effect == Effect::Verified, "{}", show(&o));
    assert_eq!(h.ledger(3).await, vec!["delete 2", "save Ely", "delete 77"]);
    h.close().await;
}

/// `changedSince` and deltas on a revision of a part compare that part again,
/// so an action's own result can be checked on a huge page.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_part_revision_is_compared_in_its_part() {
    let h = H::start().await;
    h.open(&format!("rows={HUGE}")).await;
    let billing = json!({"role": "region", "name": "Billing"});
    let d = h.ok("observe", json!({"view": "semantic", "scope": billing})).await;
    let rev = d["revision"].as_str().unwrap().to_string();
    let save = d["nodes"].as_array().unwrap().iter().find(|r| r["name"] == "Save").unwrap()["ref"].as_str().unwrap().to_string();
    // Nothing changed yet: an expectation that the part changes is false
    // before the input, and an action that changes nothing is not verified.
    let o = h.call("act", json!({"kind": "focus", "target": {"ref": save}, "expect": {"kind": "changedSince", "revision": rev}})).await;
    assert!(o.effect != Effect::Verified, "{}", show(&o));
    let o = h.call("act", json!({"kind": "click", "target": {"ref": save}, "expect": {"kind": "changedSince", "revision": rev}})).await;
    assert!(o.ok && o.effect == Effect::Verified, "{}", show(&o));
    assert_eq!(h.ledger(1).await, vec!["save Leeds"]);
    let d = h.ok("observe", json!({"view": "delta", "since": rev})).await;
    assert_eq!(d["unchanged"], false, "{d}");
    assert!(serde_json::to_string(&d).unwrap().contains("Saved"), "the status line is in the delta: {d}");
    // A whole-page revision cannot be compared once the page is too large:
    // refused before anything is sent, with advice that names a part.
    h.open(&format!("rows=2000&grow={HUGE}")).await;
    let whole = h.ok("observe", json!({"view": "semantic", "maxNodes": 5})).await["revision"].as_str().unwrap().to_string();
    let display = json!({"role": "region", "name": "Display"});
    // An exact text found over the whole document verifies an action that
    // made the page too large to read whole.
    let o = h
        .call(
            "act",
            json!({"kind": "click", "target": {"role": "button", "name": "Load all", "within": display},
                   "expect": {"kind": "visible", "target": {"text": format!("Order #{HUGE}")}}}),
        )
        .await;
    assert!(o.ok && o.effect == Effect::Verified, "{}", show(&o));
    let o = h.call("act", json!({"kind": "click", "target": {"role": "button", "name": "Show recent", "within": display}, "expect": {"kind": "changedSince", "revision": whole}})).await;
    assert_eq!((code(&o), o.effect), ("budget_exceeded", Effect::None), "{}", show(&o));
    assert!(o.error.as_ref().unwrap().message.contains("with a `scope`"), "{}", show(&o));
    // A revision never issued is stale, not "a view of the whole page".
    let o = h.call("act", json!({"kind": "click", "target": {"role": "button", "name": "Show recent", "within": display}, "expect": {"kind": "changedSince", "revision": "r999"}})).await;
    assert_eq!((code(&o), o.effect), ("stale_view", Effect::None), "{}", show(&o));
    // It says where revisions come from, so the next try is not another guess
    // (usability pass: agents invented `r1` after reading only with find).
    let msg = &o.error.as_ref().unwrap().message;
    assert!(msg.contains("never issued") && msg.contains("find answers have none"), "{msg}");
    assert_eq!(h.ledger(2).await, vec!["save Leeds", format!("grow {HUGE}").as_str()]);
    h.close().await;
}

/// An expectation whose target has no `within` on a page too large to read
/// whole is refused before input with advice about the expectation, not the
/// action's (already scoped) target; the same expectation scoped to the part
/// verifies (S13 targeted runs: 29 of 29 such refusals were the expectation).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_unscoped_expectation_on_a_huge_page_is_named_in_the_refusal() {
    let h = H::start().await;
    h.open(&format!("rows={HUGE}")).await;
    let billing = json!({"role": "region", "name": "Billing"});
    let save = json!({"role": "button", "name": "Save", "within": billing});
    let o = h
        .call(
            "act",
            json!({"kind": "click", "target": save, "expect": {"kind": "textEquals", "target": {"role": "status"}, "text": "Saved"}}),
        )
        .await;
    assert_eq!((code(&o), o.effect), ("budget_exceeded", Effect::None), "{}", show(&o));
    let e = o.error.as_ref().unwrap();
    assert!(e.message.contains("`expect`") && e.message.contains("Nothing was sent"), "{}", show(&o));
    let d = e.detail.as_ref().unwrap();
    assert_eq!(d["in"], "expect", "{d}");
    assert!(d["scopes"].as_array().is_some_and(|s| s.iter().any(|x| x["name"] == "Billing")), "{d}");
    assert!(h.ledger(0).await.is_empty(), "nothing was sent");
    // Scoped to the part, the same expectation verifies.
    let o = h
        .call("act", json!({"kind": "click", "target": save, "expect": {"kind": "textEquals", "target": {"role": "status", "within": billing}, "text": "Saved"}}))
        .await;
    assert!(o.ok && o.effect == Effect::Verified, "{}", show(&o));
    assert_eq!(h.ledger(1).await, vec!["save Leeds"]);
    h.close().await;
}

/// An expectation on a part that is itself too large is refused before input,
/// and the refusal says that the action did not happen. The old message ("The
/// part of the page you chose is itself too large to read") was read as an
/// answer about a click that had worked: a false success in S13's final
/// matched run. The same holds for the action's own target.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_refusal_before_input_never_reads_as_a_done_action() {
    let h = H::start().await;
    h.open(&format!("rows={HUGE}&grow=100")).await;
    let recent = json!({"role": "button", "name": "Show recent", "within": {"role": "region", "name": "Display"}});
    let orders = json!({"role": "table", "name": "Orders"});
    let save = json!({"role": "button", "name": "Save", "within": {"role": "region", "name": "Billing"}});
    for expect in [
        json!({"kind": "hidden", "target": {"role": "row", "hasText": "Order #9", "within": orders}}),
        json!({"kind": "textEquals", "target": orders, "text": "x"}),
    ] {
        for target in [&recent, &save] {
            let o = h.call("act", json!({"kind": "click", "target": target, "expect": expect})).await;
            assert_eq!((code(&o), o.effect), ("budget_exceeded", Effect::None), "{}", show(&o));
            let e = o.error.as_ref().unwrap();
            assert!(e.message.starts_with("Nothing was sent, so the action has not happened"), "{}", e.message);
            assert!(e.message.contains("`expect`") && e.message.contains("send the action again"), "{}", e.message);
            assert_eq!(e.detail.as_ref().unwrap()["in"], "expect", "{}", show(&o));
        }
    }
    // A `when` that cannot be read: the refusal is about the condition, and
    // says that the step did not run.
    let when = json!({"kind": "visible", "target": {"role": "status"}});
    let o = h.call("batch", json!({"steps": [{"op": "act", "args": {"kind": "click", "target": save}, "when": when}]})).await;
    assert_eq!((code(&o), o.effect), ("budget_exceeded", Effect::None), "{}", show(&o));
    let e = o.error.as_ref().unwrap();
    assert!(e.message.starts_with("This step did not run: its `when` condition could not be checked."), "{}", e.message);
    assert_eq!(e.detail.as_ref().unwrap()["in"], "when", "{}", show(&o));
    // The action's own target in a part too large to read.
    let o = h.call("act", json!({"kind": "click", "target": {"role": "button", "name": "Delete", "within": orders}})).await;
    assert_eq!((code(&o), o.effect), ("budget_exceeded", Effect::None), "{}", show(&o));
    assert!(o.error.as_ref().unwrap().message.starts_with("Nothing was sent, so the action has not happened"), "{}", show(&o));
    assert!(h.ledger(0).await.is_empty(), "nothing was sent");
    h.close().await;
}

/// Hidden text is not found, and a page that reads whole gives the same
/// answers through the same search.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn find_on_a_small_page_matches_what_is_shown() {
    let h = H::start().await;
    h.open("rows=20").await;
    let d = h.ok("observe", json!({"find": "ORDER #7"})).await;
    assert_eq!(d["total"], 1, "{d}");
    assert_eq!(d["matches"][0]["role"], "row", "{d}");
    // The inline script that builds the rows holds "Delete" too: never searched.
    let d = h.ok("observe", json!({"find": "Delete"})).await;
    assert_eq!(d["total"], 20, "{d}");
    // Text that only the script holds is never a match, not even of <body>.
    let d = h.ok("observe", json!({"find": "createDocumentFragment"})).await;
    assert_eq!((d["total"].clone(), d["matches"].as_array().unwrap().len()), (json!(0), 0), "{d}");
    // Text inside the Billing form is found with its form controls.
    let d = h.ok("observe", json!({"find": "Billing"})).await;
    assert!(d["total"].as_u64().unwrap() >= 1, "{d}");
    // On a page that reads whole, an unconfirmed write's check is the change
    // since the latest whole-page revision.
    let rev = h.ok("observe", json!({"view": "semantic"})).await["revision"].clone();
    let o = h
        .call(
            "act",
            json!({"kind": "click", "target": {"role": "button", "name": "Delete", "within": {"role": "row", "hasText": "Order #3"}}}),
        )
        .await;
    assert_eq!(o.effect, Effect::Dispatched, "{}", show(&o));
    assert_eq!(o.data.as_ref().unwrap()["check"], json!({"view": "delta", "since": rev}), "{}", show(&o));
    assert_eq!(h.ledger(1).await, vec!["delete 3"]);
    // An expectation that can never be checked (a revision never issued) is
    // refused before any input: nothing is sent.
    let o = h
        .call(
            "act",
            json!({"kind": "click", "target": {"role": "button", "name": "Delete", "within": {"role": "row", "hasText": "Order #4"}},
                   "expect": {"kind": "changedSince", "revision": "r999"}}),
        )
        .await;
    assert_eq!((code(&o), o.effect), ("stale_view", Effect::None), "{}", show(&o));
    assert_eq!(o.error.as_ref().unwrap().detail.as_ref().unwrap()["permanent"], true, "{}", show(&o));
    let o = h.call("observe", json!({"view": "semantic", "find": "Order #4"})).await;
    assert!(o.ok, "a find may name the semantic view: {}", show(&o));
    assert_eq!(h.ledger(1).await, vec!["delete 3"], "nothing was sent");
    // Invalid requests.
    let o = h.call("observe", json!({"find": "   "})).await;
    assert_eq!(code(&o), "invalid_request", "{}", show(&o));
    let o = h.call("observe", json!({"view": "text", "find": "x"})).await;
    assert_eq!(code(&o), "invalid_request", "{}", show(&o));
    // A budget above the maximum is reduced to it, not refused.
    let d = h.ok("observe", json!({"view": "semantic", "maxBytes": 100000})).await;
    assert!(d["nodes"].is_array(), "{d}");
    h.close().await;
}

/// `find` matches only text a person could read: never hidden content, and
/// never text typed into a field (a protected value could otherwise be
/// recovered by counting matches). A scoped find shows nothing from outside
/// its scope.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn find_matches_only_readable_text() {
    let h = H::start().await;
    h.ok("navigate", json!({"kind": "go", "url": h.fx.s3_url("findedge")})).await;
    for hidden in ["HIDDEN-CELL-77", "NONE-BLOCK-7", "INVISIBLE-8", "CLOSED-DETAILS-9", "4111", "1111 1111", "EDITABLE-NOTE-5"] {
        let d = h.ok("observe", json!({"find": hidden})).await;
        assert_eq!(d["total"], 0, "{hidden}: {d}");
    }
    // Positive controls: a visible child of a hidden paragraph, and a row.
    let d = h.ok("observe", json!({"find": "Visible ZQX-1"})).await;
    assert_eq!(d["total"], 1, "{d}");
    let d = h.ok("observe", json!({"find": "Order #2"})).await;
    assert_eq!((d["total"].clone(), d["matches"][0]["role"].clone()), (json!(1), json!("row")), "{d}");
    // Unscoped, the place is its list item, with the item's Edit button.
    let names = |d: &Value| serde_json::to_string(&d["matches"][0]["nodes"]).unwrap();
    let d = h.ok("observe", json!({"find": "PX-4097"})).await;
    assert_eq!(d["matches"][0]["role"], "listitem", "{d}");
    assert!(names(&d).contains("Edit"), "{d}");
    // Scoped to the group inside it, nothing from outside the group.
    let d = h.ok("observe", json!({"find": "PX-4097", "scope": {"role": "group", "name": "Details"}})).await;
    assert_eq!(d["total"], 1, "{d}");
    assert_ne!(d["matches"][0]["role"], "listitem", "{d}");
    assert!(!names(&d).contains("Edit"), "{d}");
    h.close().await;
}

/// PR #14 review. Hidden text between visible words does not hide a match,
/// and a `text` target matches a text node inside a larger element, as on a
/// page that reads whole. On a page too large to read whole, both decide
/// whether a target is unique, so missing one would act on the other.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn hidden_text_and_text_nodes_do_not_hide_matches() {
    let h = H::start().await;
    h.ok("navigate", json!({"kind": "go", "url": h.fx.s3_url("findedge")})).await;
    // "Ticket <span hidden>noise</span>#7" reads "Ticket #7".
    let d = h.ok("observe", json!({"find": "Ticket #7"})).await;
    assert_eq!(d["total"], 2, "{d}");
    h.ok("navigate", json!({"kind": "go", "url": h.fx.s3_url("findedge?pad=20000")})).await;
    let o = h.call("observe", json!({"view": "semantic"})).await;
    assert_eq!(code(&o), "budget_exceeded", "the padded page must not read whole: {}", show(&o));
    let o = h.call("act", json!({"kind": "click", "target": {"role": "button", "hasText": "Ticket #7"}})).await;
    assert_eq!((code(&o), o.effect), ("ambiguous", Effect::None), "{}", show(&o));
    // "Hello" is a text node of the "Hello world" button and a whole span.
    let o = h.call("act", json!({"kind": "click", "target": {"text": "Hello"}})).await;
    assert_eq!((code(&o), o.effect), ("ambiguous", Effect::None), "{}", show(&o));
    let d = h.ok("observe", json!({"find": "Ticket #7"})).await;
    assert_eq!(d["total"], 2, "{d}");
    h.close().await;
}

/// PR #14 review: the first `find` match keeps to `maxBytes`. Its records go
/// first (counted as omitted); a match that does not fit even then is refused.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_find_match_keeps_to_its_byte_budget() {
    let h = H::start().await;
    h.ok("navigate", json!({"kind": "go", "url": h.fx.s3_url("findedge")})).await;
    let d = h.ok("observe", json!({"find": "PX-4097"})).await;
    let mut bare = d["matches"][0].clone();
    assert!(bare["nodes"].is_array(), "the match has records: {d}");
    let records = bare["nodes"].as_array().unwrap().len();
    bare.as_object_mut().unwrap().remove("nodes");
    bare["omitted"] = json!(records);
    let budget = serde_json::to_string(&bare).unwrap().len() + 1;
    let d = h.ok("observe", json!({"find": "PX-4097", "maxBytes": budget})).await;
    let m = &d["matches"][0];
    assert!(m.get("nodes").is_none() && m["omitted"] == json!(records), "{d}");
    assert!(serde_json::to_string(m).unwrap().len() < budget, "{d}");
    let o = h.call("observe", json!({"find": "PX-4097", "maxBytes": 64})).await;
    assert_eq!(code(&o), "budget_exceeded", "{}", show(&o));
    h.close().await;
}

/// A list that draws only the rows in view has not drawn a far row's text, so
/// `find` cannot see it. The empty answer names the panel that scrolls, with
/// a ref that scrolls it, so the agent can scroll and search again directly.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_empty_find_names_the_panels_that_scroll() {
    let h = H::start().await;
    h.ok("navigate", json!({"kind": "go", "url": h.fx.s3_url("list?seed=1")})).await;
    let d = h.ok("observe", json!({"find": "Item 0047"})).await;
    assert_eq!(d["total"], 0, "not drawn yet: {d}");
    let panel = d["scrollable"][0].clone();
    assert_eq!(panel["scroll"], json!(["down"]), "{d}");
    // The panel is a list, so the answer offers the action that scrolls it
    // until an item holding the text is drawn: sent as is, it brings the
    // row into view in one request, and a find then sees it.
    let to = panel["scrollTo"].clone();
    assert!(d["next"].as_str().is_some_and(|n| n.contains("scrollTo")), "{d}");
    // Only an item inside this panel can answer it.
    assert_eq!(to["to"], json!({"role": "listitem", "hasText": "Item 0047", "within": {"ref": panel["ref"]}}), "{d}");
    assert_eq!(to["target"]["ref"], panel["ref"], "{d}");
    let o = h.call("act", to).await;
    assert!(o.ok, "the offered scroll finds the row: {}", show(&o));
    assert_eq!(o.data.as_ref().unwrap()["target"]["role"], "listitem", "{}", show(&o));
    // The answer shows what it found, with refs and a revision, so the next
    // action needs no second find (usability pass).
    let found = &o.data.as_ref().unwrap()["found"];
    assert!(found["revision"].as_str().is_some_and(|r| r.starts_with('r')), "{}", show(&o));
    let nodes = found["nodes"].as_array().expect("the found item's nodes");
    assert!(nodes.iter().any(|n| n["ref"].is_string() && n["role"] == "button"), "its controls, with refs: {found}");
    assert!(found.to_string().contains("Item 0047"), "{found}");
    // It is Schlub's own read: never the page's reported revision or the
    // default base of a later delta.
    let e = h.ok("events", json!({"after": 0})).await;
    assert_ne!(e["revision"], found["revision"], "{e}");
    let d = h.ok("observe", json!({"find": "Item 0047"})).await;
    assert_eq!(d["total"], 1, "drawn now: {d}");
    let o = h.call("act", json!({"kind": "scroll", "target": {"ref": panel["ref"]}, "dy": 2000})).await;
    assert!(o.ok, "the panel's ref scrolls it: {}", show(&o));
    // Text that no item holds: the offered scroll searches the whole list
    // and answers not_found, having sent only scrolling.
    let d = h.ok("observe", json!({"find": "Item 9999"})).await;
    let o = h.call("act", d["scrollable"][0]["scrollTo"].clone()).await;
    assert_eq!(code(&o), "not_found", "{}", show(&o));
    // A find that matches lists no panels.
    let d = h.ok("observe", json!({"find": "Results"})).await;
    assert!(d["total"].as_u64().unwrap() >= 1 && d.get("scrollable").is_none() && d.get("next").is_none(), "{d}");
    // Refs from a find work on a page that reads whole (they read as changed
    // when resolved in a whole-page read). This list reuses an item's element
    // for the next item after a delete, so the result is named by its text:
    // the item's own ref then rightly names a changed element.
    h.ok("navigate", json!({"kind": "go", "url": h.fx.s3_url("list?seed=1")})).await;
    let d = h.ok("observe", json!({"find": "Item 0003"})).await;
    let del = d["matches"][0]["nodes"].as_array().unwrap().iter().find(|n| n["name"] == "Delete").expect("a Delete button")["ref"].clone();
    let gone = json!({"kind": "hidden", "target": {"role": "listitem", "hasText": "Item 0003"}});
    let o = h.call("act", json!({"kind": "click", "target": {"ref": del}, "expect": gone})).await;
    assert!(o.ok && o.effect == Effect::Verified, "{}", show(&o));
    // Expecting the deleted item's own ref to be hidden cannot be decided
    // (its element now holds the next item, and an element holding other
    // text is no proof the item went away). The answer stays unconfirmed,
    // but says what the element holds now (usability pass, T1), as page
    // content, so the next step needs no extra read.
    let d = h.ok("observe", json!({"find": "Item 0004"})).await;
    let item = d["matches"][0]["ref"].clone();
    let del = d["matches"][0]["nodes"].as_array().unwrap().iter().find(|n| n["name"] == "Delete").expect("a Delete button")["ref"].clone();
    let o = h.call("act", json!({"kind": "click", "target": {"ref": del}, "expect": {"kind": "hidden", "target": {"ref": item}}})).await;
    assert_eq!((code(&o), o.effect), ("outcome_unknown", Effect::Unknown), "{}", show(&o));
    let detail = o.error.as_ref().unwrap().detail.clone().unwrap();
    let now =
        detail["observed"].as_array().unwrap().iter().find(|v| v["nowHolds"].is_object()).expect("what the element holds now").clone();
    assert_eq!((now["ref"].clone(), now["source"].clone()), (item, json!("untrusted_page")), "{now}");
    assert!(!now["nowHolds"].to_string().contains("Item 0004"), "it holds another item now: {now}");
    h.close().await;
}

/// Page activity reaches Schlub (pre-S6 run 3). The report binding never
/// reached the isolated world, so an unconfirmed click that replaced 6,000
/// rows answered `changed: false`, `events` listed no activity, and agents
/// clicked "Show recent" again (L4). An unconfirmed answer's `changed` is the
/// caller's only sign of a reaction, so both directions are checked: a click
/// that changes the page says so, and one that changes nothing does not.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn unconfirmed_answers_report_page_changes() {
    let h = H::start().await;
    h.open("rows=6000&grow=6000&rebuild=1").await;
    // A click on plain text changes nothing.
    let o = h.call("act", json!({"kind": "click", "target": {"text": "Orders archive"}})).await;
    assert!(o.ok && o.effect == Effect::Dispatched, "{}", show(&o));
    assert_eq!(o.data.as_ref().unwrap()["changed"], false, "nothing changed: {}", show(&o));
    let d = h.ok("observe", json!({"find": "Show recent"})).await;
    let o = h.call("act", json!({"kind": "click", "target": {"ref": d["matches"][0]["ref"]}})).await;
    assert!(o.ok && o.effect == Effect::Dispatched, "{}", show(&o));
    assert_eq!(h.ledger(1).await, vec!["trim 10"]);
    assert_eq!(o.data.as_ref().unwrap()["changed"], true, "6,000 rows were replaced: {}", show(&o));
    let e = h.ok("events", json!({"after": 0})).await;
    assert!(e["events"].as_array().unwrap().iter().any(|v| v["type"] == "changed"), "activity is listed: {e}");
    h.close().await;
}

/// A find reads parts, and a part's ref for an element is not the whole
/// page's ref for it. Issuing one must not retire the other (benchmark run 3,
/// T1 s5: the list ref from a semantic read answered `stale_ref` after a find
/// named the same list again).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_find_keeps_refs_from_an_earlier_view_working() {
    let h = H::start().await;
    h.ok("navigate", json!({"kind": "go", "url": h.fx.s3_url("list?seed=1")})).await;
    let v = h.ok("observe", json!({"view": "semantic"})).await;
    let list = v["nodes"].as_array().unwrap().iter().find(|n| n["role"] == "list").expect("the list")["ref"].clone();
    let del =
        v["nodes"].as_array().unwrap().iter().find(|n| n["in"] == "Item 0002" && n["name"] == "Delete").expect("a Delete")["ref"].clone();
    let d = h.ok("observe", json!({"find": "Item 0047"})).await;
    assert_ne!(d["scrollable"][0]["ref"], list, "a part's ref is its own: {d}");
    let d = h.ok("observe", json!({"find": "Item 0002"})).await;
    assert_eq!(d["total"], 1, "{d}");
    let o = h.call("act", json!({"kind": "scroll", "target": {"ref": list}, "dy": 1})).await;
    assert!(o.ok, "the view's list ref still works: {}", show(&o));
    let gone = json!({"kind": "hidden", "target": {"role": "listitem", "hasText": "Item 0002"}});
    let o = h.call("act", json!({"kind": "click", "target": {"ref": del}, "expect": gone})).await;
    assert!(o.ok && o.effect == Effect::Verified, "the view's button ref still works: {}", show(&o));
    h.close().await;
}

/// A virtual list draws its rows again once a scroll stops, so the row a
/// scroll-to found is at once reused for another item. The answer must still
/// name the item it found, with a found view whose refs act on that item, on
/// every seed (S13 baseline: on T1 each scroll-to answered a stale target and
/// no found view, because reading the found item again by its description
/// resolved the list's ref from `find` in a whole-page read, which retired it).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_scroll_to_on_a_virtual_list_names_the_item_it_found() {
    let h = H::start().await;
    for (n, seed) in [1, 2, 4, 5, 6, 7].into_iter().enumerate() {
        let item = format!("Item {:04}", 40 + 7 * seed);
        h.ok("navigate", json!({"kind": "go", "url": h.fx.s3_url(&format!("list?seed={seed}"))})).await;
        let d = h.ok("observe", json!({"find": item})).await;
        assert_eq!(d["total"], 0, "seed {seed}: not drawn yet: {d}");
        let list = d["scrollable"][0]["ref"].clone();
        let o = h.call("act", d["scrollable"][0]["scrollTo"].clone()).await;
        assert!(o.ok, "seed {seed}: {}", show(&o));
        let data = o.data.clone().unwrap();
        let found = &data["found"];
        assert!(found.to_string().contains(&item), "seed {seed}: the found view shows the item: {}", show(&o));
        // The answer's target is the found item as it is now: readable.
        let v = h.ok("observe", json!({"view": "semantic", "scope": {"ref": data["target"]["ref"]}, "interactive": false})).await;
        assert!(v.to_string().contains(&item), "seed {seed}: {v}");
        // The list's ref from `find` survived the read inside it.
        let o = h.call("act", json!({"kind": "scroll", "target": {"ref": list}, "dy": 1})).await;
        assert!(code(&o) != "stale_ref", "seed {seed}: the list ref still works: {}", show(&o));
        // The found view's Delete deletes that item and no other.
        let del =
            found["nodes"].as_array().unwrap().iter().find(|n| n["name"] == "Delete").expect("a Delete in the found view")["ref"].clone();
        let gone = json!({"kind": "hidden", "target": {"role": "listitem", "hasText": item, "within": {"ref": list}}});
        let o = h.call("act", json!({"kind": "click", "target": {"ref": del}, "expect": gone})).await;
        assert!(o.ok && o.effect == Effect::Verified, "seed {seed}: {}", show(&o));
        let ledger = h.ledger(n + 1).await;
        assert_eq!(ledger.len(), n + 1, "seed {seed}: one delete per seed: {ledger:?}");
        assert_eq!(ledger[n], format!("delete {}", &item[5..]), "seed {seed}");
    }
    h.close().await;
}

/// With activity reports working, a page that never goes quiet holds every
/// settle to its 1.5 s bound. An answer that waits is bounded by it, and a
/// settle owed to the next operation takes at most half that operation's time,
/// so a short timeout still leaves time for the read itself (review of the
/// pre-S6 branch). `busy=1` changes a counter every 30 ms.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_busy_page_bounds_every_settle() {
    let h = H::start().await;
    // A small table: the test is about the settle's share of the budget, so
    // the read itself must be cheap even on a slow debug runner (PR #14 CI:
    // a 1,000-row read took more than its 750 ms half there).
    h.open("rows=20&busy=1").await;
    for _ in 0..3 {
        // A verified fill owes its settle to the next operation.
        let o = h.call("act", json!({"kind": "fill", "target": {"label": "City"}, "text": "York"})).await;
        assert!(o.ok && o.effect == Effect::Verified, "{}", show(&o));
        // 1.5 s: without the cap the owed settle alone would take nearly all
        // of it; with the cap the read keeps half, enough on a debug build.
        let o = h.call_within("observe", json!({"view": "text", "scope": {"role": "region", "name": "Billing"}}), 1500).await;
        assert!(o.ok, "the owed settle left the read its time: {}", show(&o));
    }
    // The page's changes reach Schlub: that is what holds a settle. How long
    // they hold it, no less and no more, is tested without a browser, against a
    // clock of the test's own (`settle_tests` in `src/browser/session.rs`). Here
    // a loaded machine decides too (issue #29): the page's timer can stall, and
    // the page is then quiet for real, and every other part of the click slows.
    let e = h.ok("events", json!({"after": 0})).await;
    assert!(e["events"].as_array().unwrap().iter().any(|v| v["type"] == "changed"), "changes are reported: {e}");
    let t = Instant::now();
    let o = h.call("act", json!({"kind": "click", "target": {"text": "Orders archive"}})).await;
    assert!(o.ok && o.effect == Effect::Dispatched, "{}", show(&o));
    let took = t.elapsed();
    if o.warnings.iter().any(|w| w.code == "page_busy") {
        assert!(took >= Duration::from_millis(1400), "only a wait to the bound says so: {took:?} {}", show(&o));
    }
    assert_eq!(o.data.as_ref().unwrap()["changed"], true, "the counter kept changing: {}", show(&o));
    h.close().await;
}

/// An answer that could not wait for the page to settle says so. The page here
/// is not ready for 6 s because the server keeps it waiting, four times the
/// bound on settling, so a slow machine does not decide whether it is (issue
/// #29: the counter of `busy=1` can stall, so the test above cannot demand it).
/// It is reached by going back: after a link, Schlub takes a page that is
/// still loading for a finished one (issue #35).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_answer_given_while_the_page_loads_says_so() {
    let h = H::start().await;
    let first = json!({"kind": "go", "url": h.fx.s3_url("loading")});
    let o = h.call("navigate", first.clone()).await;
    assert!(o.ok, "{}", show(&o));
    let part_two = json!({"kind": "visible", "target": {"role": "heading", "name": "Part two"}});
    let o = h.call("act", json!({"kind": "click", "target": {"role": "link", "name": "Next part"}, "expect": part_two})).await;
    assert!(o.ok && o.effect == Effect::Verified, "{}", show(&o));
    // Leave before it is ready, so that going back has to load it again.
    let o = h.call("navigate", first).await;
    assert!(o.ok, "{}", show(&o));
    let t = Instant::now();
    let o = h.call("act", json!({"kind": "click", "target": {"role": "button", "name": "Back"}})).await;
    assert!(o.ok && o.effect == Effect::Dispatched, "{}", show(&o));
    assert!(o.warnings.iter().any(|w| w.code == "page_busy"), "{}", show(&o));
    assert!(t.elapsed() >= Duration::from_millis(1400), "it waited to the bound first: {:?} {}", t.elapsed(), show(&o));
    h.close().await;
}

/// PR #17 review: a `<summary>` is a button on a page too large to read
/// whole, as on one read whole. Chrome calls it `DisclosureTriangle`, so both
/// whole-document lookups (by role and name, and by role and text) must ask
/// for that role too; before the fix neither found it.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_closed_section_is_a_button_on_a_huge_page() {
    let h = H::start().await;
    h.open(&format!("rows={HUGE}&details=1")).await;
    let o = h
        .call("act", json!({"kind": "click", "target": {"role": "button", "name": "Older orders"}, "expect": {"kind": "visible", "target": {"role": "checkbox", "name": "Include older orders"}}}))
        .await;
    assert!(o.ok && o.effect == Effect::Verified, "{}", show(&o));
    let w = h
        .call_within(
            "wait",
            json!({"until": {"kind": "count", "target": {"role": "button", "hasText": "Older orders"}, "min": 1, "max": 1}}),
            10_000,
        )
        .await;
    assert!(w.ok, "{}", show(&w));
    h.close().await;
}

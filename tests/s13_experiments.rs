//! S13 behaviour (`docs/s13.md#increments-3-to-5-as-built`). Four switches were
//! measured as experiments and adopted as the default (candidate A):
//! `outcome-evidence`, `quiet-stop`, `orient` and `single-copy`; each keeps an
//! operator-only `no-…` switch. `strict-expect` and `compact-tools` stay
//! experiments, off by default. These tests check the defaults and switches,
//! that each does what it says, and that the safety properties hold: an effect
//! is never reported as more certain than it is, nothing is sent twice, and
//! page text stays page text.
//!
//! | experiment | hypothesis | what changes |
//! |---|---|---|
//! | `outcome-evidence` | H5 | a writing action reports what the page showed after its input (`changes`) |
//! | `quiet-stop` | H6 | an unmet expectation stops waiting once the page has stayed quiet |
//! | `strict-expect` | — | an expectation already true before the input is refused, nothing sent |
//! | `orient` | H1 | a navigation answers with a first view of the page, or for a page too large to read whole its headings and parts |

use std::path::PathBuf;
use std::time::{Duration, Instant};

use schlub::client::{Call, Client};
use schlub::protocol::outcome::{Effect, Outcome};
use schlub_fixture::{Fixture, Variant};
use serde_json::{Value, json};

fn exe() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_schlub"))
}

struct H {
    fx: Fixture,
    c: Client,
}

impl H {
    async fn start(experiments: &[&str]) -> H {
        let fx = Fixture::start().await.expect("fixture starts");
        let mut b = Client::builder(exe()).allow_origin(&fx.allowed_origin());
        if let Ok(e) = std::env::var("SCHLUB_TEST_ENGINE")
            && !e.is_empty()
        {
            b = b.engine(&e);
        }
        for x in experiments {
            b = b.experiment(x);
        }
        let c = b.spawn().await.expect("controller starts");
        H { fx, c }
    }

    async fn call_for(&self, op: &str, args: Value, timeout: Duration) -> Outcome {
        self.c.call(Call::new(op, args).with_timeout(timeout)).await.expect("transport works")
    }

    async fn call(&self, op: &str, args: Value) -> Outcome {
        self.call_for(op, args, Duration::from_secs(10)).await
    }

    async fn ok(&self, op: &str, args: Value) -> Value {
        let o = self.call(op, args.clone()).await;
        assert!(o.ok, "{op} {args} failed: {}", show(&o));
        o.data.unwrap_or(Value::Null)
    }

    async fn go(&self, page: &str) {
        self.ok("navigate", json!({"kind": "go", "url": self.fx.s3_url(page)})).await;
    }

    fn ledger(&self) -> Vec<String> {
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

fn detail(o: &Outcome) -> Value {
    o.error.as_ref().and_then(|e| e.detail.clone()).unwrap_or(Value::Null)
}

/// Cancel order 2 on the orders page, expecting its button to go away, which
/// that page never does: the expectation stays false whatever the page shows.
fn cancel2_expect_hidden() -> Value {
    json!({"kind": "click", "target": {"role": "button", "name": "Cancel order 2"},
           "expect": {"kind": "hidden", "target": {"role": "button", "name": "Cancel order 2"}}})
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn s13_adoptions_are_on_by_default_and_each_can_be_turned_off() {
    // The default build: candidate A's four switches are on, and `session
    // info` reports no switch, since none departs from the default.
    let h = H::start(&[]).await;
    h.go("spa/orders?seed=1&result=visible").await;
    let o = h.call("act", json!({"kind": "click", "target": {"role": "button", "name": "Cancel order 3"}})).await;
    assert!(o.ok && o.data.as_ref().is_some_and(|d| d.get("changes").is_some()), "{}", show(&o));
    let d = h.ok("navigate", json!({"kind": "go", "url": h.fx.s3_url("spa/orders?seed=1")})).await;
    assert!(d.get("view").is_some(), "{d}");
    let info = h.ok("session", json!({"kind": "info"})).await;
    assert!(info.get("experiments").is_none(), "{info}");
    h.close().await;

    // The `no-` switches restore the earlier behaviour, and every switch that
    // departs from the default is reported, in a fixed order.
    let all = ["no-outcome-evidence", "no-quiet-stop", "strict-expect", "no-orient", "compact-tools", "no-single-copy"];
    let h = H::start(&all).await;
    h.go("spa/orders?seed=1&result=visible").await;
    let o = h.call("act", json!({"kind": "click", "target": {"role": "button", "name": "Cancel order 3"}})).await;
    assert!(o.ok && o.data.as_ref().is_some_and(|d| d.get("changes").is_none()), "{}", show(&o));
    let d = h.ok("navigate", json!({"kind": "go", "url": h.fx.s3_url("spa/orders?seed=1")})).await;
    assert!(d.get("view").is_none() && d.get("orientation").is_none(), "{d}");
    let info = h.ok("session", json!({"kind": "info"})).await;
    assert_eq!(info["experiments"], json!(all), "every switch that departs from the default is reported: {info}");
    h.close().await;

    // A former experiment's name is refused with a message that says it is
    // the default now, so a benchmark arm is never labelled with a no-op.
    for name in ["outcome-evidence", "quiet-stop", "orient", "single-copy"] {
        let out = std::process::Command::new(exe()).args(["stdio", "--experiment", name]).output().unwrap();
        assert!(!out.status.success(), "{name}");
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(err.contains("on by default since S13") && err.contains(&format!("no-{name}")), "{name}: {err}");
    }
}

/// The page's own status line reaches the caller with the unconfirmed result,
/// marked as page content, and the effect stays `unknown`: a page's words are
/// evidence, not verification. A silent page says so with an empty list and
/// the request it started. A
/// verified action carries the record too, and a non-writing one does not.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn outcome_evidence_reports_what_the_page_showed_and_verifies_nothing() {
    let h = H::start(&[]).await;
    h.go("spa/orders?seed=1&result=visible").await;
    let o = h.call_for("act", cancel2_expect_hidden(), Duration::from_secs(3)).await;
    assert_eq!((code(&o), o.effect), ("outcome_unknown", Effect::Unknown), "{}", show(&o));
    let changes = &detail(&o)["changes"];
    assert_eq!(changes["source"], "untrusted_page", "{changes}");
    assert_eq!(changes["items"][0], json!({"kind": "message", "role": "status", "text": "Order 2 cancelled"}), "{changes}");
    // The page's own confirmation may be reported as done, on the page's
    // word, and never repeated; the effect above stays unknown.
    let msg = &o.error.as_ref().unwrap().message;
    assert!(msg.contains("detail.changes") && msg.contains("on the page's word") && msg.contains("do not repeat"), "{msg}");

    // The silent page: the write happens, nothing shows, and the record says so.
    h.go("spa/orders?seed=2").await;
    let o = h.call_for("act", cancel2_expect_hidden(), Duration::from_secs(3)).await;
    assert_eq!(code(&o), "outcome_unknown", "{}", show(&o));
    assert_eq!(detail(&o)["changes"]["items"], json!([]), "{}", show(&o));
    assert_eq!(detail(&o)["changes"]["requests"], 1, "the page's one request to record it: {}", show(&o));
    assert!(o.error.as_ref().unwrap().message.contains("no message or visible change"), "{}", show(&o));

    // Verified and unexpected answers carry it as data.changes.
    h.go("spa/orders?seed=3&result=visible").await;
    let o = h
        .call(
            "act",
            json!({"kind": "click", "target": {"role": "button", "name": "Cancel order 1"},
                   "expect": {"kind": "visible", "target": {"role": "status", "hasText": "Order 1 cancelled"}}}),
        )
        .await;
    assert!(o.ok && o.effect == Effect::Verified, "{}", show(&o));
    assert_eq!(o.data.as_ref().unwrap()["changes"]["items"][0]["text"], "Order 1 cancelled", "{}", show(&o));
    let o = h.call("act", json!({"kind": "hover", "target": {"role": "button", "name": "Cancel order 3"}})).await;
    assert!(o.ok && o.data.as_ref().unwrap().get("changes").is_none(), "hover writes nothing: {}", show(&o));
    assert_eq!(h.ledger(), vec!["cancel 2", "cancel 2", "cancel 1"]);
    h.close().await;
}

/// A typed value is never read into the record: the field's value is not page
/// text, and the record reads none.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn outcome_evidence_never_reads_field_values() {
    let h = H::start(&[]).await;
    h.ok("navigate", json!({"kind": "go", "url": h.fx.form_url(Variant::Default)})).await;
    let o = h.call("act", json!({"kind": "fill", "target": {"label": "City"}, "text": "Zanzibar-7731"})).await;
    assert!(o.ok, "{}", show(&o));
    let all = show(&o);
    let changes = serde_json::to_string(&o.data.as_ref().unwrap()["changes"]).unwrap();
    assert!(!changes.contains("Zanzibar-7731"), "{all}");
    h.close().await;
}

/// A page that records an action without showing it is not reported as if
/// nothing happened: the requests it started after the input are counted,
/// and the advice says silence is no sign of failure and not to repeat. A
/// control that does nothing starts no request. (S13 final runs: an agent
/// read "no message appeared" as failure and deleted again.)
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn outcome_evidence_counts_the_requests_a_silent_page_sent() {
    let h = H::start(&[]).await;
    let never = |name: &str| json!({"kind": "visible", "target": {"text": format!("Editing {name} now")}});
    let edit = |name: &str| json!({"role": "button", "name": "Edit", "within": {"role": "article", "name": name}});
    h.go("dupes?seed=1").await;
    let o = h.call_for("act", json!({"kind": "click", "target": edit("Gamma"), "expect": never("Gamma")}), Duration::from_secs(3)).await;
    assert_eq!((code(&o), o.effect), ("outcome_unknown", Effect::Unknown), "{}", show(&o));
    let d = detail(&o);
    assert!(d["changes"]["requests"].as_u64().is_some_and(|n| n >= 1), "{}", show(&o));
    let msg = &o.error.as_ref().unwrap().message;
    assert!(msg.contains("made 1 network request") && msg.contains("do not repeat it"), "{msg}");
    assert_eq!(h.ledger(), ["edit Gamma"]);
    h.go("dupes?seed=1&result=noop").await;
    let o = h.call_for("act", json!({"kind": "click", "target": edit("Gamma"), "expect": never("Gamma")}), Duration::from_secs(3)).await;
    assert_eq!(code(&o), "outcome_unknown", "{}", show(&o));
    assert_eq!(detail(&o)["changes"]["requests"], 0, "{}", show(&o));
    let msg = &o.error.as_ref().unwrap().message;
    // A zero count is not described: some requests are not counted.
    assert!(msg.contains("not a sign that the action failed") && !msg.contains("network request"), "{msg}");
    assert_eq!(h.ledger(), ["edit Gamma"], "noop records nothing");
    h.close().await;
}

/// Text inside fields the page adds after an action (a text area, an editable
/// region, also inside an added section) never appears in `changes`; the
/// section's ordinary text does (S13 review).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn outcome_evidence_never_reads_text_in_added_fields() {
    let h = H::start(&[]).await;
    h.go("protected?reveal=1").await;
    let o = h.call("act", json!({"kind": "click", "target": {"role": "button", "name": "Save"}})).await;
    assert!(o.ok, "{}", show(&o));
    let all = show(&o);
    assert!(all.contains("Draft ready"), "the positive control is reported: {all}");
    // A live region inside an added wrapper is reported; a status holding an
    // output is one message, not two (PR #21 review).
    let items = o.data.as_ref().unwrap()["changes"]["items"].as_array().cloned().unwrap_or_default();
    let messages: Vec<&str> = items.iter().filter(|i| i["kind"] == "message").filter_map(|i| i["text"].as_str()).collect();
    assert!(messages.contains(&"Link copied"), "{all}");
    assert_eq!(messages.iter().filter(|m| m.contains("3 files")).count(), 1, "{all}");
    for m in ["MARKER-DRAFT-7", "MARKER-MEMO-8", "MARKER-LONE-9", "MARKER-LABEL-10"] {
        assert!(!all.contains(m), "{m} leaked: {all}");
    }
    // Several watched attributes on one element: the toggle is disabled, flips
    // aria-pressed and is enabled again. The press is reported; the restored
    // disabled state is not (PR #21 review).
    let o = h.call("act", json!({"kind": "click", "target": {"role": "button", "name": "Mute"}})).await;
    assert!(o.ok, "{}", show(&o));
    let items = o.data.as_ref().unwrap()["changes"]["items"].as_array().cloned().unwrap_or_default();
    assert!(
        items.iter().any(|i| i["kind"] == "state" && i["state"] == "pressed" && i["value"] == "true"),
        "the press is reported: {}",
        show(&o)
    );
    assert!(!items.iter().any(|i| i["state"] == "disabled"), "a restored attribute is not a change: {}", show(&o));
    h.close().await;
}

/// A silent page stops waiting once quiet, well before the deadline, and says
/// why; a result that comes late (0.6-1.2 s) still verifies; a response the
/// server holds open keeps the wait going to the deadline.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn quiet_stop_ends_early_only_on_a_quiet_page() {
    let h = H::start(&[]).await;
    h.go("spa/orders?seed=2").await;
    let t = Instant::now();
    let o = h.call_for("act", cancel2_expect_hidden(), Duration::from_secs(10)).await;
    let took = t.elapsed();
    assert_eq!((code(&o), o.effect), ("outcome_unknown", Effect::Unknown), "{}", show(&o));
    assert!(detail(&o)["quiet"]["quietMs"].as_u64() == Some(2000), "{}", show(&o));
    assert!(took < Duration::from_secs(5), "stopped early: {took:?}");
    assert!(o.error.as_ref().unwrap().message.contains("stopped waiting"), "{}", show(&o));
    assert_eq!(h.ledger(), vec!["cancel 2"], "nothing resent");

    // Delayed confirmations are not lost: every seed's late result verifies.
    for seed in 1..=5 {
        h.go(&format!("spa/orders?seed={seed}&result=delayed")).await;
        let o = h
            .call(
                "act",
                json!({"kind": "click", "target": {"role": "button", "name": "Cancel order 2"},
                       "expect": {"kind": "visible", "target": {"role": "status", "hasText": "Order 2 cancelled"}}}),
            )
            .await;
        assert!(o.ok && o.effect == Effect::Verified, "seed {seed}: {}", show(&o));
    }
    h.close().await;

    // A held-open response: the request is in flight, so the page is never
    // quiet, and the wait runs to its deadline as without the experiment.
    let h = H::start(&[]).await;
    h.ok("navigate", json!({"kind": "go", "url": h.fx.form_url(Variant::Stall)})).await;
    h.ok("act", json!({"kind": "fill", "target": {"label": "City"}, "text": "Leeds"})).await;
    let t = Instant::now();
    let o = h
        .call_for(
            "act",
            json!({"kind": "click", "target": {"role": "button", "name": "Save"},
                   "expect": {"kind": "visible", "target": {"role": "heading", "name": "Saved"}}}),
            Duration::from_secs(5),
        )
        .await;
    let took = t.elapsed();
    assert_eq!(code(&o), "outcome_unknown", "{}", show(&o));
    assert!(detail(&o).get("quiet").is_none(), "{}", show(&o));
    assert!(took >= Duration::from_millis(4500), "waited to the deadline: {took:?}");
    h.close().await;
}

/// An expectation already true before any input is refused with nothing sent;
/// one that is false is sent as usual.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn strict_expect_refuses_an_expectation_already_met() {
    let h = H::start(&["strict-expect"]).await;
    h.go("spa/orders?seed=1&result=visible").await;
    let o = h
        .call(
            "act",
            json!({"kind": "click", "target": {"role": "button", "name": "Cancel order 2"},
                   "expect": {"kind": "hidden", "target": {"role": "heading", "name": "No such heading"}}}),
        )
        .await;
    assert_eq!((code(&o), o.effect), ("invalid_request", Effect::None), "{}", show(&o));
    assert_eq!(detail(&o)["alreadyMet"], true, "{}", show(&o));
    assert!(h.ledger().is_empty(), "nothing sent");
    let o = h
        .call(
            "act",
            json!({"kind": "click", "target": {"role": "button", "name": "Cancel order 2"},
                   "expect": {"kind": "visible", "target": {"role": "status", "hasText": "Order 2 cancelled"}}}),
        )
        .await;
    assert!(o.ok && o.effect == Effect::Verified, "{}", show(&o));
    assert_eq!(h.ledger(), vec!["cancel 2"]);
    h.close().await;
}

/// The first view comes with the navigation: an ordinary semantic view with
/// refs that act and a revision a later delta can start from; a cursor when
/// the page holds more than the small budget; and for a page too large to read
/// whole, its headings and parts instead of a read that would be refused.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn orient_answers_a_navigation_with_a_first_view() {
    let h = H::start(&[]).await;
    let d = h.ok("navigate", json!({"kind": "go", "url": h.fx.s3_url("spa/orders?seed=1")})).await;
    let v = &d["view"];
    assert_eq!(v["source"], "untrusted_page", "{d}");
    let rev = v["revision"].as_str().expect("a revision").to_string();
    let cancel =
        v["nodes"].as_array().unwrap().iter().find(|n| n["name"] == "Cancel order 2").expect("its buttons, with refs")["ref"].clone();
    let o = h.call("act", json!({"kind": "click", "target": {"ref": cancel}})).await;
    assert!(o.ok, "a ref from the first view acts: {}", show(&o));
    let delta = h.call("observe", json!({"view": "delta", "since": rev})).await;
    assert!(delta.ok, "a delta starts from it: {}", show(&delta));

    // Just over the budget (61 records) is cut too, with a cursor: a page is
    // never shown past the budget, because a model misreads long flat lists
    // it answers from in one look (see ORIENT_NODES in navigate.rs).
    let d = h.ok("navigate", json!({"kind": "go", "url": h.fx.s3_url("table?seed=1")})).await;
    let v = &d["view"];
    assert_eq!(v["truncated"], true, "{d}");
    assert!(v["nodes"].as_array().unwrap().len() <= 60 && v["cursor"].is_string(), "cut at the budget: {d}");

    // Well over the budget: cut at it, the rest a cursor away, and the pages
    // put together are the whole view, the same as an observe would give.
    let d = h.ok("navigate", json!({"kind": "go", "url": h.fx.s3_url("huge?seed=1&rows=100")})).await;
    let v = &d["view"];
    assert!(v["nodes"].as_array().unwrap().len() <= 60 && v.to_string().len() <= 6 * 1024 + 512, "within its budget: {d}");
    assert_eq!(d["outline"]["source"], "untrusted_page", "the outline of a cut view: {d}");
    let mut all = v["nodes"].as_array().unwrap().clone();
    let mut cursor = v["cursor"].as_str().expect("a cursor for the rest").to_string();
    loop {
        let more = h.ok("observe", json!({"cursor": cursor, "maxNodes": 500, "maxBytes": 32768})).await;
        all.extend(more["nodes"].as_array().unwrap().iter().cloned());
        match more["cursor"].as_str() {
            Some(c) => cursor = c.to_string(),
            None => break,
        }
    }
    let whole = h.ok("observe", json!({"view": "semantic", "maxNodes": 500, "maxBytes": 32768})).await;
    assert_eq!(whole["truncated"], false, "{whole}");
    assert_eq!(json!(all), whole["nodes"], "the cursor reconstructs the full view");

    // Protected values stay withheld.
    let d = h.ok("navigate", json!({"kind": "go", "url": h.fx.s3_url("protected?seed=1")})).await;
    let text = d.to_string();
    assert!(text.contains("\"protected\":true"), "{d}");
    for m in ["MARKER-PW-1", "MARKER-OTP-2", "MARKER-CC-3", "MARKER-MASK-4", "MARKER-PIN-5", "MARKER-TOKEN-6"] {
        assert!(!text.contains(m), "{m} withheld: {d}");
    }

    // Too large to read whole: headings and parts, never the refused read.
    let d = h.ok("navigate", json!({"kind": "go", "url": h.fx.s3_url("huge?seed=1&rows=6000")})).await;
    assert!(d.get("view").is_none(), "{d}");
    let or = &d["orientation"];
    assert_eq!((or["tooLarge"].clone(), or["source"].clone()), (json!(true), json!("untrusted_page")), "{d}");
    let heads = or["headings"].to_string();
    assert!(heads.contains("Orders archive") && heads.contains("Billing"), "{d}");
    assert!(or["scopes"].as_array().is_some_and(|s| !s.is_empty()), "named parts to read: {d}");
    // A scope it names reads on its own.
    let billing = or["scopes"].as_array().unwrap().iter().find(|s| s["name"] == "Billing").expect("the Billing part").clone();
    let scope = json!({"role": billing["role"], "name": billing["name"]});
    let part = h.call("observe", json!({"view": "semantic", "scope": scope})).await;
    assert!(part.ok, "{}", show(&part));
    h.close().await;
}

/// The text view writes a table cell's checkbox state (`[x]`, `[ ]`), which
/// `innerText` leaves blank: S13's orders page showed an empty Paid column in
/// every row. The page is not changed by the read.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn text_view_shows_checkbox_states_in_table_rows() {
    let h = H::start(&[]).await;
    for seed in [1u32, 7] {
        h.go(&format!("table?seed={seed}")).await;
        let before = h.ok("observe", json!({"view": "semantic", "maxNodes": 500, "maxBytes": 32768})).await;
        let d = h.ok("observe", json!({"view": "text", "maxBytes": 32768})).await;
        let text = d["text"].as_str().unwrap();
        for row in schlub_fixture::s3::table_rows(seed) {
            let line =
                text.lines().find(|l| l.starts_with(&format!("#{}\t", row.number))).unwrap_or_else(|| panic!("row {}: {text}", row.number));
            let mark = if row.paid { "[x]" } else { "[ ]" };
            assert!(line.ends_with(&format!("\t{mark}")), "row {} paid={}: {line:?}", row.number, row.paid);
        }
        assert!(text.lines().any(|l| l == "Order\tCustomer\tQty\tLink\tPaid"), "the header row is unchanged: {text}");
        // Scoped to the table, the same marks.
        let part = h.ok("observe", json!({"view": "text", "scope": {"role": "table", "name": "Orders"}})).await;
        assert_eq!(part["text"].as_str().unwrap().matches("[x]").count(), text.matches("[x]").count(), "{part}");
        let after = h.ok("observe", json!({"view": "semantic", "maxNodes": 500, "maxBytes": 32768})).await;
        assert_eq!(before["nodes"], after["nodes"], "reading the text changes nothing on the page");
    }
    h.close().await;
}

/// The cases where a mark could land on the wrong line get no mark instead:
/// a hidden row with the same text, and two identical lines. A footer row of
/// `th` cells keeps its text.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn text_view_marks_only_rows_it_can_place() {
    let h = H::start(&[]).await;
    h.go("tables?seed=1").await;
    let d = h.ok("observe", json!({"view": "text"})).await;
    let text = d["text"].as_str().unwrap();
    let lines: Vec<&str> = text.lines().collect();
    assert!(lines.contains(&"Alice\t[ ]"), "the visible row's own state, not the hidden row's: {text:?}");
    assert!(!text.contains("[x]\nBob") && !text.contains("Alice\t[x]"), "{text:?}");
    assert!(lines.contains(&"Bob\t[x]"), "{text:?}");
    assert!(lines.contains(&"Total\t1"), "{text:?}");
    assert_eq!(lines.iter().filter(|l| **l == "Ann\t").count(), 2, "an identical line twice: neither is marked: {text:?}");
    // An inline table's row shares a line with other text, so its own line is
    // never a whole line: the block row whose line it resembles keeps its own
    // state, and the inline one is not marked.
    assert!(lines.contains(&"Cy\t[ ]"), "{text:?}");
    assert!(lines.contains(&"Note Cy\t"), "{text:?}");
    // A hidden checkbox in a visible cell is not the cell's state: Eve's cell
    // looks empty and reads empty; Fay's shows only the visible box.
    assert!(lines.contains(&"Eve\t") && lines.contains(&"Fay\t[ ]"), "{text:?}");
    assert!(!text.contains("Eve\t[x]") && !text.contains("Fay\t[x]"), "{text:?}");
    h.close().await;
}

/// Extraction of a table: the header row is not a data row; a column name is
/// matched ignoring letter case; a column no header has is reported once, with
/// the table's headers, rather than as a null and an issue in every row.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn extraction_names_unknown_columns_and_skips_the_header_row() {
    let h = H::start(&[]).await;
    h.go("table?seed=1").await;
    let truth = schlub_fixture::s3::table_rows(1);
    let d = h
        .ok(
            "extract",
            json!({"rows": {"role": "row"}, "limit": 100, "fields": [
                {"key": "order", "column": "order"},
                {"key": "quantity", "column": "Quantity", "type": "integer"},
                {"key": "paid", "column": "PAID", "selector": {"role": "checkbox"}, "read": "checked", "type": "boolean"}
            ]}),
        )
        .await;
    assert_eq!(d["total"], truth.len(), "the header row is not counted: {d}");
    let rows = d["rows"].as_array().unwrap();
    for (row, t) in rows.iter().zip(&truth) {
        assert_eq!(row[1], format!("#{}", t.number), "{d}");
        assert_eq!(row[2], Value::Null, "{d}");
        assert_eq!(row[3], t.paid, "{d}");
    }
    assert_eq!(
        d["unmatched"],
        json!([{"field": "quantity", "column": "Quantity", "headers": ["Order", "Customer", "Qty", "Link", "Paid"]}]),
        "{d}"
    );
    assert!(d.get("issues").is_none(), "no per-row issue for a column the table lacks: {d}");
    // A column whose cells hold only a checkbox reads as its state, as the
    // checkbox itself would, rather than the cell's empty text (Luna read a
    // blank Paid column in S13's matched runs). The Link column, a link with
    // text, still reads as text.
    let d = h
        .ok(
            "extract",
            json!({"rows": {"role": "row"}, "limit": 100, "fields": [
                {"key": "paid", "column": "Paid", "type": "boolean"},
                {"key": "paid_text", "column": "Paid"},
                {"key": "link", "column": "Link"}
            ]}),
        )
        .await;
    let rows = d["rows"].as_array().unwrap();
    assert_eq!(rows.len(), truth.len(), "{d}");
    for (row, t) in rows.iter().zip(&truth) {
        assert_eq!(row[1], t.paid, "{d}");
        assert_eq!(row[2], t.paid.to_string(), "{d}");
        assert!(row[3].as_str().is_some_and(|l| !l.is_empty()), "{d}");
    }
    assert!(truth.iter().any(|t| t.paid) && truth.iter().any(|t| !t.paid), "both states occur");
    assert!(d.get("issues").is_none(), "{d}");
    // An integer of a toggle has no meaning: the text path's answer stands.
    let d =
        h.ok("extract", json!({"rows": {"role": "row"}, "limit": 3, "fields": [{"key": "n", "column": "Paid", "type": "integer"}]})).await;
    assert!(d["rows"].as_array().unwrap().iter().all(|r| r[1].is_null()), "{d}");
    assert!(d["issues"].as_array().unwrap().iter().all(|i| i["reason"] == "not_integer"), "{d}");
    // Asking for the header rows themselves still finds them.
    let d = h.ok("extract", json!({"rows": {"role": "row", "hasText": "Customer"}, "fields": [{"key": "t"}]})).await;
    assert_eq!(d["total"], 1, "{d}");
    h.close().await;
}

/// Only the row that names a table's columns is skipped (a footer row of `th`
/// cells is data); a column one table has and another lacks is a per-row
/// issue, not an `unmatched` claim that no row has it.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn extraction_keeps_footer_rows_and_reports_columns_per_table() {
    let h = H::start(&[]).await;
    h.go("tables?seed=1").await;
    let d = h
        .ok(
            "extract",
            json!({"rows": {"role": "row", "within": {"role": "table", "name": "Team"}}, "fields": [
                {"key": "name", "column": "Name"},
                {"key": "active", "column": "Active", "selector": {"role": "checkbox"}, "read": "checked", "type": "boolean"}
            ]}),
        )
        .await;
    let rows = d["rows"].as_array().unwrap();
    let names: Vec<&Value> = rows.iter().map(|r| &r[1]).collect();
    assert_eq!(names, [&json!("Alice"), &json!("Bob"), &json!("Total")], "header skipped, footer kept: {d}");
    // A two-row header group is skipped whole.
    let d = h
        .ok("extract", json!({"rows": {"role": "row", "within": {"role": "table", "name": "Contacts"}}, "fields": [{"key": "who"}]}))
        .await;
    assert_eq!(d["total"], 1, "{d}");
    assert_eq!((rows[0][2].clone(), rows[1][2].clone()), (json!(false), json!(true)), "{d}");

    let d = h.ok("extract", json!({"rows": {"role": "row"}, "fields": [{"key": "price", "column": "Price", "type": "integer"}]})).await;
    assert!(d.get("unmatched").is_none(), "one table has the column: {d}");
    let rows = d["rows"].as_array().unwrap();
    assert!(rows.iter().any(|r| r[1] == 4), "the Prices row has its value: {d}");
    let issues = d["issues"].as_array().unwrap();
    assert_eq!(issues.len(), rows.len() - 1, "every other row has a per-row reason: {d}");
    assert!(issues.iter().all(|i| i["reason"] == "no_column"), "{d}");
    h.close().await;
}

/// A target that has not appeared is reported once the page has stayed quiet,
/// with nothing sent; a target that a quiet timer adds within the quiet period
/// is still found and acted on. (Baseline: a button sought inside a heading,
/// which holds none, waited the full 10 s twelve times. That case now answers
/// at once with candidates by default, `tests/s3_targeting.rs`, so a name
/// the page lacks stands in for it here.)
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn quiet_stop_reports_a_missing_target_early_only_on_a_quiet_page() {
    let h = H::start(&[]).await;
    h.go("dupes?seed=1").await;
    let t0 = Instant::now();
    let o = h.call("act", json!({"kind": "click", "target": {"role": "button", "name": "Archive"}})).await;
    assert_eq!((code(&o), o.effect), ("not_found", Effect::None), "{}", show(&o));
    assert!(t0.elapsed() < Duration::from_secs(5), "stopped early: {:?}", t0.elapsed());
    assert_eq!(detail(&o)["quiet"]["quietMs"], 2000, "{}", show(&o));
    assert!(h.ledger().is_empty());
    // A button added by a timer 1.5 s after the click, with no other activity:
    // still waited for and clicked.
    h.go("settle?seed=1&delay=1500").await;
    h.ok("act", json!({"kind": "click", "target": {"role": "button", "name": "Place order"}})).await;
    let o = h.call("act", json!({"kind": "click", "target": {"role": "button", "name": "Confirm payment"}})).await;
    assert!(o.ok, "{}", show(&o));
    assert_eq!(h.ledger(), ["place ", "confirm "], "one of each");
    h.close().await;
}

//! S13 correctness changes (`docs/s13.md#correctness-changes`), taken from
//! PR #21 without its interface experiments: table reading, the missing-target
//! stop with similar elements, refusals that say the action did not run, and
//! answers that never claim the page showed nothing.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use schlub::client::{Call, Client};
use schlub::protocol::outcome::{Effect, Outcome};
use schlub_fixture::Fixture;
use serde_json::{Value, json};

fn exe() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_schlub"))
}

struct H {
    fx: Fixture,
    c: Client,
}

impl H {
    /// Both fixture sites are granted: pages may hold a cross-site frame.
    async fn start(experiments: &[&str]) -> H {
        let fx = Fixture::start().await.expect("fixture starts");
        let mut b = Client::builder(exe()).allow_origin(&fx.allowed_origin()).allow_origin(&fx.second_origin());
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
        // Scoped to one row, its own mark.
        let row = &schlub_fixture::s3::table_rows(seed)[0];
        let one = h.ok("observe", json!({"view": "text", "scope": {"role": "row", "hasText": format!("#{}", row.number)}})).await;
        assert!(one["text"].as_str().unwrap().ends_with(if row.paid { "\t[x]" } else { "\t[ ]" }), "{one}");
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
        .ok(
            "extract",
            json!({"rows": {"role": "row", "within": {"role": "table", "name": "Contacts"}}, "fields": [{"key": "email", "column": "Email"}]}),
        )
        .await;
    assert_eq!(d["total"], 1, "{d}");
    assert_eq!(d["rows"][0][1], "dee@example.test", "the lower header row lines up with the cells: {d}");
    assert!(d.get("unmatched").is_none(), "{d}");
    // The title of a group of rows, a lone `th`, is data.
    let d =
        h.ok("extract", json!({"rows": {"role": "row", "within": {"role": "table", "name": "Depots"}}, "fields": [{"key": "text"}]})).await;
    assert_eq!((d["total"].clone(), d["rows"][0][1].clone()), (json!(2), json!("North")), "{d}");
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

/// The operator's switches: both defaults can be turned off, every departure
/// is reported in a fixed order, and none of PR #21's excluded experiments is
/// a name this build knows.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn defaults_can_be_turned_off_and_departures_are_reported() {
    let h = H::start(&[]).await;
    h.go("plain").await;
    assert!(h.ok("session", json!({"kind": "info"})).await.get("experiments").is_none());
    h.close().await;
    let off = ["no-quiet-stop", "no-single-copy"];
    let h = H::start(&off).await;
    h.go("plain").await;
    assert_eq!(h.ok("session", json!({"kind": "info"})).await["experiments"], json!(off));
    // Without the quiet stop, a missing target waits for the deadline.
    let t0 = Instant::now();
    let o = h.call_for("act", json!({"kind": "click", "target": {"role": "button", "name": "Archive"}}), Duration::from_millis(3500)).await;
    assert_eq!(code(&o), "not_found", "{}", show(&o));
    assert!(t0.elapsed() >= Duration::from_millis(3000), "{:?}", t0.elapsed());
    assert!(detail(&o).get("quiet").is_none(), "{}", show(&o));
    h.close().await;
    for name in ["orient", "outcome-evidence", "compact-tools", "strict-expect", "quiet-stop", "single-copy"] {
        let out = std::process::Command::new(exe()).args(["stdio", "--experiment", name]).output().unwrap();
        assert!(!out.status.success() && String::from_utf8_lossy(&out.stderr).contains("unknown experiment"), "{name}");
    }
}

/// A target that has not appeared is reported once the page has stayed quiet,
/// with nothing sent, and says what Schlub saw rather than what the page is
/// doing. A target that a timer adds within the quiet period is still found.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_missing_target_is_reported_once_the_page_is_quiet() {
    let h = H::start(&[]).await;
    h.go("dupes?seed=1").await;
    let t0 = Instant::now();
    let o = h.call("act", json!({"kind": "click", "target": {"role": "button", "name": "Archive"}})).await;
    let took = t0.elapsed();
    assert_eq!((code(&o), o.effect), ("not_found", Effect::None), "{}", show(&o));
    assert!(took >= Duration::from_secs(2) && took < Duration::from_secs(5), "{took:?}");
    assert_eq!(detail(&o)["quiet"]["quietMs"], 2000, "{}", show(&o));
    let e = o.error.as_ref().unwrap();
    assert!(e.message.contains("Nothing was sent") && e.message.contains("saw no page activity"), "{}", e.message);
    assert!(e.candidates.is_empty() && detail(&o).get("similar").is_none(), "nothing similar: {}", show(&o));
    assert!(h.ledger().is_empty());
    // A button added 1.5 s after a click, with no other activity: waited for.
    h.go("settle?seed=1&delay=1500").await;
    h.ok("act", json!({"kind": "click", "target": {"role": "button", "name": "Place order"}})).await;
    let o = h.call("act", json!({"kind": "click", "target": {"role": "button", "name": "Confirm payment"}})).await;
    assert!(o.ok, "{}", show(&o));
    assert_eq!(h.ledger(), ["place ", "confirm "], "one of each");
    h.close().await;
}

/// The quiet stop waits for a request in flight: the button comes with the
/// answer, 3 s after the page last did anything. A target in a frame of
/// another process, whose requests are not seen, is never stopped early; nor
/// is one sought in a heading, where candidates below it are only a guess.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_target_that_a_request_will_bring_is_waited_for() {
    let h = H::start(&[]).await;
    let pay = json!({"role": "button", "name": "Pay now"});
    h.go("late?ms=3000").await;
    let o = h.call("act", json!({"kind": "click", "target": pay})).await;
    assert!(o.ok, "{}", show(&o));
    h.go("late?ms=3000").await;
    let o = h
        .call("act", json!({"kind": "click", "target": {"role": "button", "name": "Edit", "within": {"role": "heading", "name": "Gamma"}}}))
        .await;
    assert!(o.ok, "{}", show(&o));
    h.ok("navigate", json!({"kind": "go", "url": h.fx.s4_url("late-frame")})).await;
    let mut framed = pay.clone();
    framed["frame"] = json!("f1");
    let o = h.call("act", json!({"kind": "click", "target": framed})).await;
    assert!(o.ok, "{}", show(&o));
    assert_eq!(h.ledger(), ["pay late", "edit heading", "pay late"]);
    // The frame's own request does not keep the page around it from ever
    // counting as quiet: it moved to the frame's process.
    let o = h.call("act", json!({"kind": "click", "target": {"role": "button", "name": "Archive"}})).await;
    assert_eq!(detail(&o)["quiet"]["quietMs"], 2000, "{}", show(&o));
    h.close().await;
}

/// The quiet stop listens to the page's requests, and a request for a `data:`
/// URL carries all of its data. One larger than a browser message may be must
/// not end the session (it did); Schlub then no longer knows what is in
/// flight, so nothing is stopped early.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_huge_data_url_costs_the_quiet_stop_and_not_the_session() {
    let h = H::start(&[]).await;
    h.go("late?ms=0&data=18").await;
    let o = h.call("act", json!({"kind": "click", "target": {"role": "button", "name": "Pay now"}})).await;
    assert!(o.ok, "{}", show(&o));
    let t0 = Instant::now();
    let o = h.call_for("act", json!({"kind": "click", "target": {"role": "button", "name": "Archive"}}), Duration::from_secs(4)).await;
    assert_eq!(code(&o), "not_found", "{}", show(&o));
    assert!(t0.elapsed() >= Duration::from_millis(3500) && detail(&o).get("quiet").is_none(), "{:?} {}", t0.elapsed(), show(&o));
    h.close().await;
}

/// A batch whose earlier step acted never says that nothing was sent: a
/// caller that sent the whole batch again would repeat that step.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_failed_batch_says_what_its_earlier_steps_did() {
    let h = H::start(&[]).await;
    h.go("plain").await;
    let missing = json!({"op": "act", "args": {"kind": "click", "target": {"role": "button", "name": "Archive"}}});
    let label = json!({"op": "act", "args": {"kind": "click", "target": {"role": "button", "name": "Create label"}}});
    let o = h.call("batch", json!({"steps": [label, missing]})).await;
    let e = o.error.as_ref().unwrap();
    assert_eq!((code(&o), e.step), ("not_found", Some(1)), "{}", show(&o));
    assert!(e.message.starts_with("Earlier steps of this batch already acted on the page: do not send them again."), "{}", e.message);
    assert!(!show(&o).contains("Nothing was sent") && e.message.contains("This step sent nothing"), "{}", show(&o));
    assert_eq!(h.ledger(), ["label leith"]);
    // Nothing acted before: no such warning.
    let look = json!({"op": "observe", "args": {"view": "semantic"}});
    let o = h.call("batch", json!({"steps": [look, missing]})).await;
    assert!(!o.error.as_ref().unwrap().message.contains("Earlier steps"), "{}", show(&o));
    h.close().await;
}

/// Only a target that was never found stops early. An action already sent
/// waits for its `expect` until the deadline, however quiet the page is (the
/// early stop for unconfirmed actions is not part of this change).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_sent_action_still_waits_for_its_expectation() {
    let h = H::start(&[]).await;
    h.go("spa/orders?seed=2").await;
    let t0 = Instant::now();
    let o = h
        .call_for(
            "act",
            json!({"kind": "click", "target": {"role": "button", "name": "Cancel order 2"},
                   "expect": {"kind": "hidden", "target": {"role": "button", "name": "Cancel order 2"}}}),
            Duration::from_secs(5),
        )
        .await;
    assert_eq!((code(&o), o.effect), ("outcome_unknown", Effect::Unknown), "{}", show(&o));
    assert!(t0.elapsed() >= Duration::from_millis(4500), "waited to the deadline: {:?}", t0.elapsed());
    assert!(detail(&o).get("quiet").is_none() && detail(&o).get("changes").is_none(), "{}", show(&o));
    assert_eq!(h.ledger(), ["cancel 2"]);
    h.close().await;
}

/// A missing target's refusal lists elements with a similar name, with refs
/// that work, and uses none of them. Nothing is offered on a looser match.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_missing_target_names_similar_elements_and_uses_none() {
    let h = H::start(&[]).await;
    h.go("plain").await;
    let click = |target: Value| json!({"kind": "click", "target": target});
    let names = |o: &Outcome| -> Vec<(String, String)> {
        o.error
            .as_ref()
            .unwrap()
            .candidates
            .iter()
            .map(|c| (c["role"].as_str().unwrap().to_string(), c["name"].as_str().unwrap().to_string()))
            .collect()
    };
    let pair = |r: &str, n: &str| (r.to_string(), n.to_string());
    let cases = [
        // Another letter case and spacing.
        (json!({"role": "button", "name": "create  Label"}), vec![pair("button", "Create label")]),
        // Part of a name.
        (json!({"role": "button", "name": "Save"}), vec![pair("button", "Save supplier")]),
        // More than the name.
        (json!({"role": "button", "name": "Save supplier now"}), vec![pair("button", "Save supplier")]),
        // The right name on another kind of control.
        (json!({"role": "button", "name": "Review order"}), vec![pair("link", "Review order")]),
        // A label, and an exact text that is part of a sentence.
        (json!({"label": "tax code"}), vec![pair("textbox", "Tax code")]),
        // The container is what is missing, so the similar one is offered.
        (json!({"role": "button", "name": "Create label", "within": {"role": "region", "name": "parcel"}}), vec![pair("region", "Parcel")]),
        // Within a container, only what is inside it.
        (
            json!({"role": "button", "name": "label", "within": {"role": "region", "name": "Parcel"}}),
            vec![pair("button", "Create label"), pair("button", "Print label 2")],
        ),
        // Never a near number or part of a word.
        (json!({"role": "button", "name": "Print label 3"}), vec![]),
        (json!({"role": "button", "name": "Sup"}), vec![]),
    ];
    for (target, want) in cases {
        let o = h.call("act", click(target.clone())).await;
        assert_eq!((code(&o), o.effect), ("not_found", Effect::None), "{target}: {}", show(&o));
        assert_eq!(names(&o), want, "{target}: {}", show(&o));
        assert_eq!(detail(&o).get("similar").is_some(), !want.is_empty(), "{target}: {}", show(&o));
        if !want.is_empty() {
            let m = &o.error.as_ref().unwrap().message;
            assert!(m.contains("None was used"), "{m}");
            // A missing container is said to be that: its candidates are
            // places to look in, not the control to act on.
            let container = want[0].0 == "region";
            assert_eq!(m.contains("its `within` may have meant"), container, "{m}");
            assert_eq!(detail(&o)["in"] == "within", container, "{}", show(&o));
        }
    }
    let o = h.call("act", click(json!({"text": "Terms were last"}))).await;
    assert_eq!(o.error.as_ref().unwrap().candidates.len(), 1, "{}", show(&o));
    assert!(h.ledger().is_empty(), "nothing was clicked");
    // At the deadline as after the quiet stop, and for `check`, which does not wait.
    let o = h.call_for("act", click(json!({"role": "button", "name": "Save"})), Duration::from_millis(900)).await;
    assert_eq!(names(&o), [pair("button", "Save supplier")], "{}", show(&o));
    let o = h.call("act", json!({"kind": "check", "target": {"label": "tax code"}})).await;
    assert_eq!(names(&o), [pair("textbox", "Tax code")], "{}", show(&o));
    // The caller picks: the ref it was given acts.
    let o = h.call("act", click(json!({"role": "button", "name": "create label"}))).await;
    let r = o.error.as_ref().unwrap().candidates[0]["ref"].clone();
    let o = h.call("act", click(json!({"ref": r}))).await;
    assert!(o.ok, "{}", show(&o));
    assert_eq!(h.ledger(), ["label leith"]);
    h.close().await;
}

/// Sentences no answer may contain: a view does not hold all of a page's
/// text, so Schlub cannot know that the page showed nothing.
fn claims_nothing_was_shown(o: &Outcome) -> bool {
    let all = show(o).to_lowercase();
    ["no message", "visible change", "nothing changed", "did not change", "no change", "nothing appeared", "showed nothing"]
        .iter()
        .any(|p| all.contains(p))
}

/// A page that answers in a plain sentence (the architecture review's
/// `silence.mjs`). Before this, a delta said `"unchanged": true` and nothing
/// else while the page showed its answer, and an unmet `changedSince` said
/// the result "did not appear".
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn no_answer_claims_that_a_plain_text_page_showed_nothing() {
    let h = H::start(&[]).await;
    h.go("plain").await;
    let rev = h.ok("observe", json!({"view": "semantic"})).await["revision"].clone();
    let o = h
        .call_for(
            "act",
            json!({"kind": "click", "target": {"role": "button", "name": "Save supplier"}, "expect": {"kind": "changedSince", "revision": rev}}),
            Duration::from_secs(3),
        )
        .await;
    assert_eq!((code(&o), o.effect), ("outcome_unknown", Effect::Unknown), "{}", show(&o));
    let m = &o.error.as_ref().unwrap().message;
    assert!(m.contains("the page may have changed without it") && m.contains(r#"view "text""#), "{m}");
    assert!(m.contains("Do not repeat"), "{m}");
    assert!(detail(&o)["observed"][0]["note"].as_str().unwrap().contains("not plain text"), "{}", show(&o));
    assert!(!claims_nothing_was_shown(&o), "{}", show(&o));
    // The read the answer recommends has the same blind spot, and says so.
    let o = h.call("observe", detail(&o)["check"].clone()).await;
    let d = o.data.clone().unwrap();
    assert!(!d.to_string().contains("nine digits"), "the view leaves the sentence out: {d}");
    assert!(d["note"].as_str().unwrap().contains(r#"view "text""#), "{d}");
    assert!(!claims_nothing_was_shown(&o), "{}", show(&o));
    let d = h.ok("observe", json!({"view": "text"})).await;
    assert!(d["text"].as_str().unwrap().contains("Tax code must have nine digits. Nothing was saved."), "{d}");

    // A delta with no changed record at all carries the note too.
    let rev = h.ok("observe", json!({"view": "semantic"})).await["revision"].clone();
    let d = h.ok("observe", json!({"view": "delta", "since": rev})).await;
    assert_eq!(d["unchanged"], true, "{d}");
    assert!(d["note"].as_str().unwrap().contains("not plain text"), "{d}");
    // A wait that ends unmet says what it compared.
    let o = h.call_for("wait", json!({"until": {"kind": "changedSince", "revision": rev}}), Duration::from_millis(500)).await;
    assert!(detail(&o)["observed"][0]["note"].as_str().is_some_and(|n| n.contains("not plain text")), "{}", show(&o));
    assert!(!claims_nothing_was_shown(&o), "{}", show(&o));
    // A view with text says that some text is still outside it.
    let rev = h.ok("observe", json!({"view": "semantic", "interactive": false})).await["revision"].clone();
    let d = h.ok("observe", json!({"view": "delta", "since": rev})).await;
    assert!(d["note"].as_str().unwrap().contains("plain table cells"), "{d}");
    assert!(h.ledger().is_empty(), "the refused save recorded nothing");
    h.close().await;
}

//! S13b increment 2: the visibility check (`docs/s13b.md`).
//!
//! S13 measured how well agents used a view that did not show what some tasks
//! needed: results in plain text, a table's words. No test said so. This one
//! does, without a model. `fixture/visibility.json` lists, for every page an
//! agent task uses, the facts the task needs and what its actions show. The
//! scripted client walks the recommended path and each of them must be in an
//! answer it gets by default.
//!
//! | test | what it holds |
//! |---|---|
//! | `the_page_view_shows_every_fact_and_result` | The page view passes, for every page |
//! | `todays_view_misses_exactly_what_is_recorded` | The check can fail: the default view without the switch misses what `missedToday` lists, no more and no less |
//!
//! `bench/lib/visibility.test.mjs` fails when a task of the benchmark has no
//! entry, so a new task cannot be added without its facts.
//!
//! An entry:
//!
//! * `facts`: text that must be in the first read, on one line. A list means
//!   that all its parts stand on the same line, as an order and its amount do.
//! * `steps`, in order, each followed by the read that the answer recommends:
//!   `act` (the arguments of the call), `wait` (a condition, for a page that
//!   changes by itself), or `part` (a section the last read named with a
//!   cursor; `scope` is the way there in a view that names none), or `read`
//!   (the page again, when the last answer showed a part of it).
//! * After a step: `facts` must be there, `shows` must be there and must not
//!   have been before, `gone` must have been there and not any more. `silent`
//!   marks an action whose page shows nothing, as some tasks intend. `proved`
//!   marks one whose own answer must say that it worked: a field that was
//!   filled is compared with what it was to hold, and needs no second read.
//!
//! `missedToday` and `missedByPageView` record what each view does not show.
//! The second must stay empty, with one exception: on a page too large to read
//! whole, the read after an action covers the row it was in, and a result that
//! appears elsewhere is not in it. Showing what changed (increment 3) closes it,
//! and then this test demands that the entry goes.
//!
//! To add a page, write the entry from what a person sees on it, not from what
//! Schlub answers. `VISIBILITY_SHOW=<id>` prints the answers of one entry.

use std::path::PathBuf;
use std::time::Duration;

use schlub::client::{Call, Client};
use schlub::protocol::outcome::{Effect, Outcome};
use schlub_fixture::Fixture;
use serde_json::{Value, json};

/// Parts of one page that are read by following its cursor. A page that needs
/// more is read by its sections instead, as its answer says.
const PARTS: usize = 4;

/// Which default answers are judged.
#[derive(Clone, Copy, PartialEq)]
enum Arm {
    /// `--experiment page-view`.
    PageView,
    /// No switch: the semantic view, and `delta` after an action.
    Today,
}

struct Walk {
    fx: Fixture,
    c: Client,
    arm: Arm,
}

fn cases() -> Vec<Value> {
    let v: Value = serde_json::from_str(include_str!("../fixture/visibility.json")).expect("visibility.json is JSON");
    v["cases"].as_array().expect("cases").clone()
}

fn list<'a>(v: &'a Value, key: &str) -> &'a [Value] {
    v[key].as_array().map_or(&[], Vec::as_slice)
}

/// The parts of a fact: one text, or several that belong on one line.
fn parts(fact: &Value) -> Vec<&str> {
    match fact {
        Value::Array(a) => a.iter().filter_map(Value::as_str).collect(),
        f => vec![f.as_str().expect("a fact is text or a list of texts")],
    }
}

/// Whether the line has this text as whole words: `Order #1` is not in
/// `Order #10`.
fn has(line: &str, text: &str) -> bool {
    line.match_indices(text).any(|(at, _)| {
        let inside = |c: Option<char>| c.is_some_and(char::is_alphanumeric);
        !inside(line[..at].chars().next_back()) && !inside(line[at + text.len()..].chars().next())
    })
}

fn shown(lines: &[String], fact: &Value) -> bool {
    lines.iter().any(|l| parts(fact).iter().all(|p| has(l, p)))
}

/// An answer as lines of text. The page view has them. In the other views one
/// record is one line, with everything it says: an agent reads it whole.
fn lines(data: &Value) -> Vec<String> {
    fn words(v: &Value, out: &mut String) {
        match v {
            Value::String(s) => {
                out.push_str(s);
                out.push_str(" ; ");
            }
            Value::Array(a) => a.iter().for_each(|v| words(v, out)),
            Value::Object(m) => m.iter().for_each(|(k, v)| match v {
                // A state is said by its key: `"checked": "true"`.
                Value::String(s) if s == "true" => out.push_str(&format!("{k} ; ")),
                v => words(v, out),
            }),
            _ => {}
        }
    }
    if let Some(page) = data["page"].as_str() {
        return page.lines().map(str::to_string).collect();
    }
    let mut out = Vec::new();
    for v in data.as_object().into_iter().flat_map(|m| m.values()) {
        for record in v.as_array().map_or(std::slice::from_ref(v), Vec::as_slice) {
            let mut line = String::new();
            words(record, &mut line);
            out.push(line);
        }
    }
    out
}

impl Walk {
    async fn start(arm: Arm) -> Walk {
        let fx = Fixture::start().await.expect("fixture starts");
        let mut b = Client::builder(PathBuf::from(env!("CARGO_BIN_EXE_schlub"))).allow_origin(&fx.allowed_origin());
        if let Ok(e) = std::env::var("SCHLUB_TEST_ENGINE")
            && !e.is_empty()
        {
            b = b.engine(&e);
        }
        if arm == Arm::PageView {
            b = b.experiment("page-view");
        }
        Walk { fx, c: b.spawn().await.expect("controller starts"), arm }
    }

    async fn call(&self, op: &str, args: &Value) -> Outcome {
        self.c.call(Call::new(op, args.clone()).with_timeout(Duration::from_secs(20))).await.expect("transport works")
    }

    async fn ok(&self, op: &str, args: &Value) -> Value {
        let o = self.call(op, args).await;
        assert!(o.ok, "{op} {args} failed: {}", serde_json::to_string(&o).unwrap_or_default());
        o.data.unwrap_or(Value::Null)
    }

    /// A read and what follows it under its cursor. Today's view refuses a page
    /// that is too large, which shows nothing. The page view never may.
    async fn read(&self, args: &Value) -> Vec<String> {
        let first = self.call("observe", args).await;
        assert!(first.ok || self.arm == Arm::Today, "observe {args} failed: {}", serde_json::to_string(&first).unwrap_or_default());
        let mut data = first.data.unwrap_or(Value::Null);
        let mut all = lines(&data);
        for _ in 1..PARTS {
            let Some(cursor) = data["cursor"].as_str() else { break };
            data = self.ok("observe", &json!({"cursor": cursor})).await;
            all.extend(lines(&data));
        }
        all
    }

    /// Walk one entry. Returns what was missing, as `<step>: <fact>`, with step
    /// 0 for the first read.
    async fn walk(&self, case: &Value) -> Vec<String> {
        let id = case["id"].as_str().expect("id");
        let show = std::env::var("VISIBILITY_SHOW").is_ok_and(|v| v == id);
        let mut missing = Vec::new();
        let url = format!("{}{}", self.fx.allowed_origin(), case["page"].as_str().expect("page"));
        self.ok("navigate", &json!({"kind": "go", "url": url})).await;
        let default = match self.arm {
            Arm::PageView => json!({}),
            Arm::Today => json!({"view": "semantic"}),
        };
        let mut seen = self.read(&default).await;
        let need = |n: usize, seen: &[String], facts: &[Value], missing: &mut Vec<String>| {
            missing.extend(facts.iter().filter(|f| !shown(seen, f)).map(|f| format!("{n}: {}", parts(f).join(" + "))));
        };
        need(0, &seen, list(case, "facts"), &mut missing);
        let mut told_so_far = seen.clone();
        if show {
            println!("{id} 0\n{}", seen.join("\n"));
        }
        for (i, step) in list(case, "steps").iter().enumerate() {
            let n = i + 1;
            let before = seen;
            let mut told = Vec::new();
            let next = if step["read"] == "page" {
                default.clone()
            } else if let Some(name) = step["part"].as_str() {
                match section_cursor(&before, name) {
                    Some(cursor) => json!({"cursor": cursor}),
                    // Nothing was cut, so the part was in the last read already.
                    None if self.arm == Arm::PageView => default.clone(),
                    None => json!({"view": "semantic", "scope": step["scope"]}),
                }
            } else if step["wait"].is_object() {
                self.ok("wait", &json!({"until": step["wait"]})).await;
                default.clone()
            } else {
                let o = self.call("act", &step["act"]).await;
                assert!(o.ok, "{id} step {n} failed: {}", serde_json::to_string(&o).unwrap_or_default());
                assert!(step["proved"] != true || o.effect == Effect::Verified, "{id} step {n}: not proved");
                let whole = serde_json::to_value(&o).unwrap_or_default();
                let done = o.data.unwrap_or(Value::Null);
                // An answer that already proved its effect recommends no read;
                // then the default one is next.
                let proved = !done["check"].is_object();
                let check = if proved { default.clone() } else { done["check"].clone() };
                // For today's view the action's own answer counts as well, so
                // that the record of what it misses is not exaggerated. The
                // page view is held to the page.
                if self.arm == Arm::Today || proved {
                    told = lines(&whole);
                }
                check
            };
            seen = self.read(&next).await;
            seen.extend(told);
            if show {
                println!("{id} {n}\n{}", seen.join("\n"));
            }
            // `delta` reports changes only, so for today's view a fact counts
            // from wherever it was first told.
            told_so_far.extend(seen.iter().cloned());
            let known = if self.arm == Arm::Today { &told_so_far } else { &seen };
            need(n, known, list(step, "facts"), &mut missing);
            need(n, &seen, list(step, "shows"), &mut missing);
            // A text that was there all along proves nothing, and a text that
            // never was cannot be gone. Both would be mistakes in the entry.
            if self.arm == Arm::PageView {
                // (What is waited for may have come before the first read.)
                for f in list(step, "shows").iter().filter(|_| step["wait"].is_null()) {
                    assert!(!shown(&before, f), "{id} step {n}: {f} was shown before the step");
                }
                for f in list(step, "gone") {
                    assert!(shown(&before, f), "{id} step {n}: {f} was not shown before the step");
                    assert!(!shown(&seen, f), "{id} step {n}: {f} is still shown");
                }
            }
        }
        missing
    }
}

/// The cursor of a section, from the page view's last line:
/// `[+ sections below, each with its cursor: "Billing" r2+6001]`.
fn section_cursor(lines: &[String], name: &str) -> Option<String> {
    let line = lines.iter().rev().find(|l| l.starts_with("[+ sections below"))?;
    let rest = line.split(&format!("\"{name}\" ")).nth(1)?;
    Some(rest.split([',', ']', ' ']).next()?.to_string())
}

/// Walk every page and compare what was missing with the entries' record of it.
async fn walk_all(arm: Arm, record: &str) {
    let w = Walk::start(arm).await;
    let mut wrong = Vec::new();
    for case in cases() {
        let missed = json!(w.walk(&case).await);
        let known = json!(list(&case, record));
        if missed != known {
            wrong.push(format!("{} {}\n  not shown {missed}\n  {record} {known}", case["id"], case["page"]));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    w.c.close().await.expect("controller exits cleanly");
}

#[tokio::test(flavor = "multi_thread")]
async fn the_page_view_shows_every_fact_and_result() {
    walk_all(Arm::PageView, "missedByPageView").await;
}

#[tokio::test(flavor = "multi_thread")]
async fn todays_view_misses_exactly_what_is_recorded() {
    walk_all(Arm::Today, "missedToday").await;
}

/// Every entry says something that can fail, and an action without a shown
/// result says so.
#[test]
fn every_entry_is_complete() {
    for c in cases() {
        assert!(!list(&c, "facts").is_empty(), "{c}");
        assert!(list(&c, "missedByPageView").is_empty() || c["id"] == "L2-visible", "{c}");
        for s in list(&c, "steps") {
            let kinds = ["act", "wait", "part", "read"].iter().filter(|k| !s[**k].is_null()).count();
            assert_eq!(kinds, 1, "one of act, wait, part and read: {s}");
            let says = ["facts", "shows", "gone"].iter().any(|k| !list(s, k).is_empty());
            assert!(
                s["act"].is_null() || says != (s["silent"] == true || s["proved"] == true),
                "an action shows something or is marked: {s}"
            );
        }
    }
}

/// The rows listed for the table task are the ones its answer is made of.
#[test]
fn the_rows_of_the_table_task_are_all_listed() {
    let want: Vec<Value> = schlub_fixture::s3::table_rows(1)
        .iter()
        .filter(|r| !r.paid)
        .filter_map(|r| Some((r.number, r.qty.filter(|q| *q >= 5)?)))
        .flat_map(|(n, q)| [json!([format!("#{n}"), q.to_string()]), json!([format!("Paid #{n}"), "unchecked"])])
        .collect();
    let all = cases();
    let table = all.iter().find(|c| c["id"] == "T5").expect("T5");
    assert_eq!(list(table, "facts")[1..], want);
}

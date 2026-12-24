//! S4a scale checks (roadmap S4a item 4, `docs/s4a.md`): large and incomplete
//! accessibility reads, cursor expiry, duplicate names beyond cutoffs and a
//! known small scope in a huge document, on the `huge` fixture page (a table of
//! N orders, each with a Delete button, followed by a small Billing form).
//!
//! Effects are judged by the fixture's server ledger, as in `s4a_recovery.rs`.
//!
//! The measurements behind the size limits (bytes and time of a whole-page read
//! against a scoped read at each size) are `scale_measurements`, ignored by
//! default because it takes minutes:
//!
//! ```text
//! cargo test --release --locked --test s4a_scale -- --ignored --nocapture
//! ```
//!
//! Requires a supported Chromium (`SCHLUB_TEST_ENGINE` selects one). Never
//! silently skipped.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use schlub::client::{Call, Client};
use schlub::protocol::outcome::{Effect, Outcome};
use schlub_fixture::Fixture;
use serde_json::{Value, json};

/// Rows past the whole-page limit: about 3.3 KB of accessibility tree per row
/// (evidence/s4a/scale), so 12,000 rows is roughly 40 MB against a 16 MiB cap.
const HUGE: u32 = 12_000;
/// Rows that still read whole, with more Delete buttons than any cutoff
/// (candidates: 5, records per stored view: 2,000).
const LARGE: u32 = 2_500;

fn exe() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_schlub"))
}

struct H {
    fx: Fixture,
    c: Client,
}

impl H {
    async fn start() -> H {
        H::with(&[]).await
    }

    async fn with(experiments: &[String]) -> H {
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

    async fn call(&self, op: &str, args: Value) -> Outcome {
        self.c.call(Call::new(op, args).with_timeout(Duration::from_secs(30))).await.expect("transport works")
    }

    async fn ok(&self, op: &str, args: Value) -> Value {
        let o = self.call(op, args.clone()).await;
        assert!(o.ok, "{op} {args} failed: {}", show(&o));
        o.data.unwrap_or(Value::Null)
    }

    /// Open `huge?rows=n` and wait until every row exists (the rows are built
    /// by a script after the document is ready).
    async fn huge(&self, rows: u32) {
        self.ok("navigate", json!({"kind": "go", "url": self.fx.s3_url(&format!("huge?rows={rows}"))})).await;
        // The rows are built by an inline script at the end of the body,
        // which runs before DOMContentLoaded, so they all exist once the
        // navigation returns. (A `wait` or `extract` here would need the whole
        // tree, which the largest size cannot provide.)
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

fn record<'a>(nodes: &'a [Value], name: &str) -> &'a Value {
    nodes.iter().find(|r| r["name"] == name).unwrap_or_else(|| panic!("no record named {name}: {nodes:?}"))
}

/// A page whose accessibility tree is too large for one protocol message.
/// Before S4a the reply closed the browser connection (`session_lost`). Now a
/// whole-page read is refused with advice, the session survives, a scoped read
/// of a small part works, and refs from it can be acted on. Nothing is ever
/// resolved from partial data.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_page_too_large_to_read_whole_is_read_in_parts() {
    let h = H::start().await;
    h.huge(HUGE).await;

    // Whole-page read: refused, with the labelled parts of the page offered.
    let o = h.call("observe", json!({"view": "semantic"})).await;
    assert_eq!((code(&o), o.effect), ("budget_exceeded", Effect::None), "{}", show(&o));
    let d = detail(&o);
    assert_eq!(d["reason"], "page_too_large", "{d}");
    let scopes = d["scopes"].as_array().cloned().unwrap_or_default();
    assert!(scopes.iter().any(|s| s["role"] == "region" && s["name"] == "Billing"), "{d}");
    assert!(scopes.iter().all(|s| s["source"] == "untrusted_page"), "{d}");
    assert_eq!(o.error.as_ref().unwrap().next, "narrow_request");
    // The refusal is remembered for this document: the second one is quick.
    let started = Instant::now();
    let again = h.call("observe", json!({"view": "semantic"})).await;
    assert_eq!(code(&again), "budget_exceeded");
    assert!(started.elapsed() < Duration::from_millis(800), "repeat refusal took {:?}", started.elapsed());

    // A known small part: read on its own, values included.
    let d = h.ok("observe", json!({"view": "semantic", "scope": {"role": "region", "name": "Billing"}})).await;
    let nodes = d["nodes"].as_array().cloned().unwrap_or_default();
    assert_eq!(record(&nodes, "City")["value"], "Leeds", "{d}");
    let save = record(&nodes, "Save")["ref"].as_str().expect("a ref").to_string();
    let city = record(&nodes, "City")["ref"].as_str().expect("a ref").to_string();
    assert!(nodes.len() < 10, "only the part was read: {d}");

    // Refs from the part can be acted on; fill checks its own result.
    let o = h.call("act", json!({"kind": "fill", "target": {"ref": city}, "text": "York"})).await;
    assert!(o.ok && o.effect == Effect::Verified, "{}", show(&o));
    // A target confined to the part with `within` works too, and so does an
    // expectation confined the same way: it is read in that part only.
    let billing = json!({"role": "region", "name": "Billing"});
    let o = h
        .call(
            "act",
            json!({"kind": "click", "target": {"role": "button", "name": "Save", "within": billing},
                   "expect": {"kind": "textEquals", "target": {"role": "status", "within": billing}, "text": "Saved"}}),
        )
        .await;
    assert!(o.ok && o.effect == Effect::Verified, "{}", show(&o));
    let deadline = Instant::now() + Duration::from_secs(3);
    while h.fx.snapshot().s3.is_empty() && Instant::now() < deadline {
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    let l: Vec<(String, String)> = h.fx.snapshot().s3.iter().map(|e| (e.action.clone(), e.item.clone())).collect();
    assert_eq!(l, vec![("save".to_string(), "York".to_string())]);

    // An expectation on the whole page cannot be checked here, so it is
    // refused before any input is sent.
    let o = h
        .call(
            "act",
            json!({"kind": "click", "target": {"ref": save},
                   "expect": {"kind": "visible", "target": {"role": "heading", "name": "Done"}}}),
        )
        .await;
    assert_eq!((code(&o), o.effect), ("budget_exceeded", Effect::None), "{}", show(&o));
    assert_eq!(h.fx.snapshot().s3.len(), 1, "nothing was sent");
    // So is `changedSince`, even on a revision of a part: comparing needs the
    // whole page. The advice names what works here instead of `within`, which
    // cannot narrow it (S5, from the S4 benchmark transcripts).
    let rev = d["revision"].as_str().expect("the part's read has a revision").to_string();
    let o = h.call("act", json!({"kind": "click", "target": {"ref": save}, "expect": {"kind": "changedSince", "revision": rev}})).await;
    assert_eq!((code(&o), o.effect), ("budget_exceeded", Effect::None), "{}", show(&o));
    let m = &o.error.as_ref().unwrap().message;
    assert!(m.contains("changedSince compares the whole page") && m.contains("observe that part with a `scope`"), "{m}");
    assert_eq!(h.fx.snapshot().s3.len(), 1, "nothing was sent");

    // Duplicate names: 12,000 Delete buttons. Without a part to search, no
    // target is guessed, not even one that a partial read would find once.
    let o = h.call("act", json!({"kind": "click", "target": {"role": "button", "name": "Delete"}})).await;
    assert_eq!((code(&o), o.effect), ("budget_exceeded", Effect::None), "{}", show(&o));
    // A scope that matches many elements is counted over the whole document.
    let o = h.call("observe", json!({"view": "semantic", "scope": {"role": "button", "name": "Delete"}})).await;
    assert_eq!(code(&o), "ambiguous", "{}", show(&o));
    assert!(o.error.as_ref().unwrap().message.starts_with(&format!("{HUGE} elements match")), "{}", show(&o));
    // A part that is itself too large is refused explicitly.
    let o = h.call("observe", json!({"view": "semantic", "scope": {"role": "table", "name": "Orders"}})).await;
    assert_eq!(code(&o), "budget_exceeded", "{}", show(&o));
    assert_eq!(detail(&o)["reason"], "scope_too_large", "{}", show(&o));
    // Forms that need the whole tree to resolve are refused, not guessed.
    let o = h.call("observe", json!({"view": "semantic", "scope": {"label": "City"}})).await;
    assert_eq!(code(&o), "budget_exceeded", "{}", show(&o));

    // The session is intact throughout.
    let info = h.ok("session", json!({"kind": "info"})).await;
    assert_eq!(info["state"], "open", "{info}");
    assert_eq!(h.fx.snapshot().s3.len(), 1, "exactly one write in the whole test");
    h.close().await;
}

/// A page that still reads whole but has more duplicates than any cutoff:
/// ambiguity is counted in full, candidates are capped, the stored view says
/// it is incomplete, and cursors expire with their document or revision.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn duplicates_and_cursors_beyond_the_cutoffs() {
    let h = H::start().await;
    h.huge(LARGE).await;
    let o = h.call("act", json!({"kind": "click", "target": {"role": "button", "name": "Delete"}})).await;
    assert_eq!((code(&o), o.effect), ("ambiguous", Effect::None), "{}", show(&o));
    let e = o.error.as_ref().unwrap();
    assert!(e.message.starts_with(&format!("{LARGE} elements match")), "{}", e.message);
    assert_eq!(e.candidates.len(), 5, "candidates are capped");

    // More records than a stored view holds: marked incomplete, never silently cut.
    let d = h.ok("observe", json!({"view": "semantic", "maxNodes": 100})).await;
    assert_eq!(d["complete"], false, "{}", d["revision"]);
    assert_eq!(d["truncated"], true);
    let cursor = d["cursor"].as_str().expect("a cursor").to_string();
    let next = h.ok("observe", json!({"cursor": cursor})).await;
    assert_eq!(next["revision"], d["revision"]);
    // A known small part of the same page is complete on its own.
    let part = h.ok("observe", json!({"view": "semantic", "scope": {"role": "region", "name": "Billing"}})).await;
    assert!(part.get("complete").is_none(), "{part}");

    // Cursor expiry: older revisions are evicted (16 kept). An unchanged view
    // keeps its revision, so change the form between reads.
    for i in 0..16 {
        h.ok("act", json!({"kind": "fill", "target": {"label": "City"}, "text": format!("Town {i}")})).await;
        h.ok("observe", json!({"view": "semantic", "scope": {"role": "region", "name": "Billing"}, "maxNodes": 1})).await;
    }
    let o = h.call("observe", json!({"cursor": cursor})).await;
    assert_eq!(code(&o), "stale_view", "{}", show(&o));
    // ... and a cursor never crosses into a new document.
    let d = h.ok("observe", json!({"view": "semantic", "maxNodes": 50})).await;
    let fresh = d["cursor"].as_str().expect("a cursor").to_string();
    h.huge(LARGE).await;
    let o = h.call("observe", json!({"cursor": fresh})).await;
    assert_eq!(code(&o), "stale_view", "{}", show(&o));
    assert!(h.fx.snapshot().s3.is_empty());
    h.close().await;
}

/// The page's size changes under the session (S4a review findings F2 and F3).
/// An action that makes the page too large to read whole leaves its effect
/// unknown, with a "do not repeat" message, never a plain "ask for less"; and a
/// page that was too large is read whole again once it has shrunk.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn page_size_changes_keep_refusals_honest() {
    let h = H::start().await;
    let display = json!({"role": "region", "name": "Display"});
    // Fits at first; `Load all` grows it to 12,000 rows.
    h.ok("navigate", json!({"kind": "go", "url": h.fx.s3_url("huge?rows=2000&grow=12000")})).await;
    h.ok("observe", json!({"view": "semantic", "maxNodes": 5})).await;
    let o = h
        .call(
            "act",
            json!({"kind": "click", "target": {"role": "button", "name": "Load all", "within": display},
                   "expect": {"kind": "visible", "target": {"text": "Order #12000"}}}),
        )
        .await;
    assert_eq!((code(&o), o.effect), ("outcome_unknown", Effect::Unknown), "{}", show(&o));
    let d = detail(&o);
    assert_eq!(d["unreadable"], true, "{d}");
    let msg = &o.error.as_ref().unwrap().message;
    assert!(msg.contains("Do not repeat"), "{msg}");
    // The page is now too large; shrinking it makes it readable again.
    let o = h.call("observe", json!({"view": "semantic"})).await;
    assert_eq!(detail(&o)["reason"], "page_too_large", "{}", show(&o));
    let o = h.call("act", json!({"kind": "click", "target": {"role": "button", "name": "Show recent", "within": display}})).await;
    assert!(o.ok, "{}", show(&o));
    let d = h.ok("observe", json!({"view": "semantic"})).await;
    assert!(d["nodes"].as_array().unwrap().iter().any(|r| r["name"] == "Show recent"), "{d}");
    let entries: Vec<String> = h.fx.snapshot().s3.iter().map(|e| format!("{} {}", e.action, e.item)).collect();
    assert_eq!(entries, vec!["grow 12000", "trim 10"], "one write each, never repeated");
    h.close().await;
}

/// Uniqueness over the whole document uses the same name comparison as a
/// whole-page read (S4a review F5): a region labelled "Billing " (Chrome keeps
/// the trailing space in its raw name) is a second "Billing", so a scope on a
/// page too large to read whole is ambiguous, never the first one found.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn whole_document_counts_compare_names_like_whole_reads() {
    let h = H::start().await;
    h.ok("navigate", json!({"kind": "go", "url": h.fx.s3_url("huge?rows=12000&twin=1")})).await;
    let o = h.call("observe", json!({"view": "semantic", "scope": {"role": "region", "name": "Billing"}})).await;
    assert_eq!((code(&o), o.effect), ("ambiguous", Effect::None), "{}", show(&o));
    assert!(o.error.as_ref().unwrap().message.contains("2 elements match"), "{}", show(&o));
    // The same page read whole (small) agrees.
    h.ok("navigate", json!({"kind": "go", "url": h.fx.s3_url("huge?rows=5&twin=1")})).await;
    let o = h.call("observe", json!({"view": "semantic", "scope": {"role": "region", "name": "Billing"}})).await;
    assert_eq!(code(&o), "ambiguous", "{}", show(&o));
    h.close().await;
}

/// Size sweep for the S4a evidence: per size, the time and answer bytes of a
/// whole-page semantic observe and of a scoped one (Billing), over repeated
/// runs, and the controller's peak resident memory. Prints one JSON line per
/// size. Not a pass/fail gate: it records where the whole-page read stops
/// working and what a scoped read costs beyond that.
///
/// `SCALE_EXPERIMENTS=scoped-reads` measures that experiment arm instead of the
/// default; `SCALE_SKIP_WHOLE=1` leaves out the whole-page reads, so the peak
/// memory is that of scoped reads alone.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "measurement, minutes; run explicitly with --ignored --nocapture"]
async fn scale_measurements() {
    let sizes: Vec<u32> = std::env::var("SCALE_SIZES")
        .ok()
        .map(|s| s.split(',').filter_map(|x| x.parse().ok()).collect())
        .unwrap_or_else(|| vec![500, 1000, 2000, 4000, 8000, 16000, 32000]);
    let reps: usize = std::env::var("SCALE_REPS").ok().and_then(|s| s.parse().ok()).unwrap_or(10);
    let experiments: Vec<String> =
        std::env::var("SCALE_EXPERIMENTS").unwrap_or_default().split(',').filter(|s| !s.is_empty()).map(String::from).collect();
    let skip_whole = std::env::var("SCALE_SKIP_WHOLE").is_ok_and(|v| v == "1");
    for n in sizes {
        // A fresh controller per size, so peak memory is per size.
        let h = H::with(&experiments).await;
        h.huge(n).await;
        let mut whole = Vec::new();
        let mut scoped = Vec::new();
        let mut whole_bytes = 0usize;
        let mut scoped_bytes = 0usize;
        let mut whole_code = String::new();
        for _ in 0..reps {
            if !skip_whole {
                let t = Instant::now();
                let o = h.call("observe", json!({"view": "semantic"})).await;
                whole.push(t.elapsed().as_secs_f64() * 1000.0);
                whole_bytes = show(&o).len();
                whole_code = if o.ok { "ok".into() } else { code(&o).to_string() };
            }
            let t = Instant::now();
            let o = h.call("observe", json!({"view": "semantic", "scope": {"role": "region", "name": "Billing"}})).await;
            scoped.push(t.elapsed().as_secs_f64() * 1000.0);
            assert!(o.ok, "scoped read failed at {n} rows: {}", show(&o));
            scoped_bytes = show(&o).len();
        }
        let peak_kib = controller_peak_kib();
        println!(
            "{}",
            json!({"rows": n, "reps": reps, "experiments": experiments,
                   "whole": if skip_whole { Value::Null } else { json!({"result": whole_code, "p50Ms": pct(&whole, 50), "p95Ms": pct(&whole, 95), "answerBytes": whole_bytes}) },
                   "scoped": {"p50Ms": pct(&scoped, 50), "p95Ms": pct(&scoped, 95), "answerBytes": scoped_bytes},
                   "controllerPeakRssKiB": peak_kib})
        );
        h.close().await;
    }
}

fn pct(v: &[f64], p: usize) -> f64 {
    let mut s = v.to_vec();
    s.sort_by(f64::total_cmp);
    let i = ((p as f64 / 100.0) * (s.len() as f64 - 1.0)).round() as usize;
    (s[i] * 10.0).round() / 10.0
}

/// Peak resident memory (VmHWM) of this test's `schlub` child, from /proc.
fn controller_peak_kib() -> Option<u64> {
    let me = std::process::id().to_string();
    for entry in std::fs::read_dir("/proc").ok()?.flatten() {
        let status = std::fs::read_to_string(entry.path().join("status")).unwrap_or_default();
        let field = |k: &str| status.lines().find(|l| l.starts_with(k)).map(|l| l[k.len()..].trim().to_string());
        if field("Name:").as_deref() == Some("schlub") && field("PPid:").as_deref() == Some(me.as_str()) {
            return field("VmHWM:").and_then(|v| v.trim_end_matches("kB").trim().parse().ok());
        }
    }
    None
}

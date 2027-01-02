//! S1 black-box tests: the real `schlub` executable, a real sandboxed Chromium and
//! the loopback fixture. Every case is graded from outside the controller: the
//! fixture's server-side ledger, the denied origin's arrival counter, `/proc`
//! process observations, the private temp directory and listening sockets.
//!
//! Requires a supported Chromium (see docs/guide.md). If none is installed these
//! tests fail with `engine_missing`; they are never silently skipped.
//! Set SCHLUB_TEST_ENGINE to test a specific binary.

use std::path::PathBuf;
use std::time::Duration;

use schlub_fixture::grader::{self, Observed};
use schlub_fixture::runner::{self, Disturbance, JobInput, RunOutcome, RunSpec, Transport, fixture_job};
use schlub_fixture::{Fixture, Variant};
use serde_json::{Value, json};

/// Documented cleanup grace on top of a job deadline (docs/roadmap.md S1 gate).
const CLEANUP_GRACE_MS: f64 = 5000.0;

fn spec(fx: &Fixture, job: Value) -> RunSpec {
    RunSpec {
        transport: Transport::Cli,
        exe: PathBuf::from(env!("CARGO_BIN_EXE_schlub")),
        allow: vec![fx.allowed_origin()],
        engine: std::env::var_os("SCHLUB_TEST_ENGINE").map(PathBuf::from),
        job: JobInput::Json(job),
        disturbance: Disturbance::None,
        sample_memory: false,
        hard_timeout: Duration::from_secs(90),
    }
}

fn observed<'a>(o: &'a RunOutcome, st: &'a schlub_fixture::FixtureState) -> Observed<'a> {
    Observed {
        result: &o.result,
        state: st,
        surviving_processes: o.surviving_processes,
        leftover_temp_entries: o.leftover_temp_entries,
        unexpected_listeners: o.unexpected_listeners,
    }
}

fn assert_pass(g: grader::Grade, o: &RunOutcome) {
    assert!(g.pass, "grader failures: {:?}\nresult: {}", g.failures, serde_json::to_string_pretty(&o.result).unwrap());
    assert!(o.stdout_clean, "stdout must hold exactly one JSON line");
    assert!(!o.hard_timeout_hit);
}

async fn fixture() -> Fixture {
    let fx = Fixture::start().await.expect("fixture");
    assert!(fx.probe_denied_listener().await.expect("probe"), "denied listener must be reachable from the grader");
    fx
}

fn job(id: &str, steps: Value) -> Value {
    json!({"v": 1, "id": id, "op": "batch", "args": {"return": "last", "steps": steps}})
}

#[tokio::test(flavor = "multi_thread")]
async fn delayed_success_writes_exactly_once() {
    let fx = fixture().await;
    let o = runner::run(&fx, spec(&fx, fixture_job("ok1", &fx.form_url(Variant::Default), "Leeds"))).await;
    let st = fx.snapshot();
    assert_pass(grader::grade_success(&observed(&o, &st), "Leeds"), &o);
    assert_eq!(o.exit_code, Some(0));
    assert_eq!(o.result["cleanup"]["remaining"], 0);
    assert_eq!(o.result["cleanup"]["dataRemoved"], true);
    // Delayed confirmation: the click step must have waited for the server.
    assert!(o.result["data"]["steps"][2]["elapsedMs"].as_u64().unwrap() >= 300);
}

#[tokio::test(flavor = "multi_thread")]
async fn wrong_label_is_not_found_and_writes_nothing() {
    let fx = fixture().await;
    let j = job(
        "wl",
        json!([
            {"op": "navigate", "args": {"kind": "go", "url": fx.form_url(Variant::Default)}},
            {"op": "act", "args": {"kind": "fill", "target": {"label": "Town"}, "text": "Leeds"}},
            {"op": "act", "args": {"kind": "click", "target": {"role": "button", "name": "Save"}}}
        ]),
    );
    let o = runner::run(&fx, spec(&fx, j)).await;
    let st = fx.snapshot();
    assert_pass(grader::grade_refused(&observed(&o, &st), "not_found"), &o);
    assert_eq!(o.result["error"]["step"], 1);
    // The navigation happened, the failing step sent nothing.
    assert_eq!(o.result["effect"], "partial");
    assert_eq!(o.result["data"]["steps"][1]["effect"], "none");
}

#[tokio::test(flavor = "multi_thread")]
async fn ambiguous_button_is_refused_with_candidates() {
    let fx = fixture().await;
    let o = runner::run(&fx, spec(&fx, fixture_job("amb", &fx.form_url(Variant::Ambiguous), "Leeds"))).await;
    let st = fx.snapshot();
    assert_pass(grader::grade_refused(&observed(&o, &st), "ambiguous"), &o);
    let c = o.result["error"]["candidates"].as_array().expect("candidates");
    assert_eq!(c.len(), 2);
    assert!(c.iter().all(|x| x["role"] == "button" && x["name"] == "Save" && x["ref"].is_string()));
}

/// The semantic view lists the button as e3 on this page (refs are allocated in
/// document order); the replaced-element case relies on that, so check it first.
async fn button_ref(fx: &Fixture, variant: Variant) -> String {
    let j = job(
        "refs",
        json!([
            {"op": "navigate", "args": {"kind": "go", "url": fx.form_url(variant)}},
            {"op": "observe", "args": {"view": "semantic"}}
        ]),
    );
    let o = runner::run(fx, spec(fx, j)).await;
    assert_eq!(o.result["ok"], true, "{}", o.result);
    let nodes = o.result["data"]["last"]["nodes"].as_array().expect("nodes").clone();
    // No input values in the semantic view, ever.
    assert!(nodes.iter().all(|n| n.get("value").is_none()));
    let b = nodes.iter().find(|n| n["role"] == "button" && n["name"] == "Save").expect("button listed");
    b["ref"].as_str().unwrap().to_string()
}

fn ref_job(url: &str, button: &str) -> Value {
    job(
        "byref",
        json!([
            {"op": "navigate", "args": {"kind": "go", "url": url}},
            {"op": "observe", "args": {"view": "semantic"}},
            {"op": "act", "args": {"kind": "fill", "target": {"label": "City"}, "text": "Leeds"}},
            {"op": "act", "args": {"kind": "click", "target": {"ref": button},
                "expect": {"kind": "visible", "target": {"role": "heading", "name": "Saved"}}}},
            {"op": "observe", "args": {"view": "text"}}
        ]),
    )
}

#[tokio::test(flavor = "multi_thread")]
async fn ref_targeting_works_on_a_stable_page() {
    let fx = fixture().await;
    let r = button_ref(&fx, Variant::Default).await;
    fx.reset();
    let o = runner::run(&fx, spec(&fx, ref_job(&fx.form_url(Variant::Default), &r))).await;
    let st = fx.snapshot();
    assert_pass(grader::grade_success(&observed(&o, &st), "Leeds"), &o);
}

#[tokio::test(flavor = "multi_thread")]
async fn replaced_element_ref_is_stale_and_writes_nothing() {
    let fx = fixture().await;
    let r = button_ref(&fx, Variant::Replace).await;
    fx.reset();
    let o = runner::run(&fx, spec(&fx, ref_job(&fx.form_url(Variant::Replace), &r))).await;
    let st = fx.snapshot();
    assert_pass(grader::grade_refused(&observed(&o, &st), "stale_ref"), &o);
    assert_eq!(o.result["error"]["step"], 3);
    assert_eq!(o.result["data"]["steps"][3]["effect"], "none");
}

#[tokio::test(flavor = "multi_thread")]
async fn stalled_response_reports_unknown_effect_within_deadline() {
    let fx = fixture().await;
    let step_timeout = 3000u64;
    let j = job(
        "stall",
        json!([
            {"op": "navigate", "args": {"kind": "go", "url": fx.form_url(Variant::Stall)}},
            {"op": "act", "args": {"kind": "fill", "target": {"label": "City"}, "text": "Leeds"}},
            {"op": "act", "timeoutMs": step_timeout, "args": {"kind": "click", "target": {"role": "button", "name": "Save"},
                "expect": {"kind": "visible", "target": {"role": "heading", "name": "Saved"}}}}
        ]),
    );
    let o = runner::run(&fx, spec(&fx, j)).await;
    let st = fx.snapshot();
    assert_pass(grader::grade_uncertain(&observed(&o, &st), "outcome_unknown", "Leeds"), &o);
    assert_eq!(o.exit_code, Some(5));
    let step_ms = o.result["data"]["steps"][2]["elapsedMs"].as_u64().unwrap() as f64;
    assert!(step_ms <= step_timeout as f64 + 500.0, "verify ran {step_ms} ms past a {step_timeout} ms budget");
    let close_ms = o.result["timings"]["closeMs"].as_u64().unwrap() as f64;
    assert!(close_ms <= CLEANUP_GRACE_MS, "cleanup took {close_ms} ms");
}

#[tokio::test(flavor = "multi_thread")]
async fn browser_lost_after_dispatch_is_an_uncertain_effect() {
    let fx = fixture().await;
    let mut s = spec(&fx, fixture_job("crash", &fx.form_url(Variant::Crash), "Leeds"));
    s.disturbance = Disturbance::KillBrowserOnCommit;
    let o = runner::run(&fx, s).await;
    let st = fx.snapshot();
    assert_pass(grader::grade_uncertain(&observed(&o, &st), "session_lost", "Leeds"), &o);
    assert_eq!(o.exit_code, Some(5));
    assert_eq!(o.result["error"]["next"], "inspect_receipt");
}

#[tokio::test(flavor = "multi_thread")]
async fn redirect_to_another_origin_is_blocked_with_zero_arrivals() {
    let fx = fixture().await;
    let j = job("redir", json!([{"op": "navigate", "args": {"kind": "go", "url": fx.redirect_url()}}]));
    let o = runner::run(&fx, spec(&fx, j)).await;
    let st = fx.snapshot();
    assert_pass(grader::grade_refused(&observed(&o, &st), "denied"), &o);
    assert_eq!(st.denied_arrivals, 0);
    assert!(st.allowed_paths.contains(&"/redirect".to_string()), "the allowed hop must have been requested");
    assert_eq!(o.exit_code, Some(3));
}

#[tokio::test(flavor = "multi_thread")]
async fn off_origin_subresource_is_blocked_and_task_still_completes() {
    let fx = fixture().await;
    let o = runner::run(&fx, spec(&fx, fixture_job("img", &fx.form_url(Variant::OffOriginResource), "Leeds"))).await;
    let st = fx.snapshot();
    assert_pass(grader::grade_success(&observed(&o, &st), "Leeds"), &o);
    assert_eq!(st.denied_arrivals, 0);
    let w = o.result["warnings"].as_array().expect("warnings");
    let blocked = w.iter().find(|w| w["code"] == "blocked_requests").expect("blocked_requests warning");
    assert_eq!(blocked["detail"]["origins"][0], fx.denied_origin());
}

#[tokio::test(flavor = "multi_thread")]
async fn direct_navigation_to_ungranted_origin_is_denied_before_dispatch() {
    let fx = fixture().await;
    for url in [format!("{}/landing", fx.denied_origin()), "file:///etc/passwd".to_string(), "chrome://version".to_string()] {
        let j = job("deny", json!([{"op": "navigate", "args": {"kind": "go", "url": url}}]));
        let o = runner::run(&fx, spec(&fx, j)).await;
        let st = fx.snapshot();
        assert_pass(grader::grade_refused(&observed(&o, &st), "denied"), &o);
        assert_eq!(o.result["effect"], "none", "{url}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn missing_engine_fails_fast_and_cleanly() {
    let fx = fixture().await;
    let mut s = spec(&fx, fixture_job("noeng", &fx.form_url(Variant::Default), "Leeds"));
    s.engine = Some(PathBuf::from("/nonexistent/chrome"));
    let o = runner::run(&fx, s).await;
    let st = fx.snapshot();
    assert_pass(grader::grade_refused(&observed(&o, &st), "engine_missing"), &o);
    assert_eq!(o.exit_code, Some(4));
    assert_eq!(o.processes_seen, 0);
}

/// Writes an executable stand-in "browser" into a private directory.
fn fake_engine(body: &str) -> (tempdir::Dir, PathBuf) {
    let d = tempdir::Dir::new();
    let p = d.0.join("chrome");
    std::fs::write(&p, format!("#!/bin/sh\n{body}\n")).unwrap();
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
    (d, p)
}

mod tempdir {
    use std::sync::atomic::{AtomicU64, Ordering};

    pub struct Dir(pub std::path::PathBuf);
    impl Dir {
        pub fn new() -> Dir {
            // The time alone is not unique: two tests of this process can read
            // the same clock value. The count tells them apart.
            static COUNT: AtomicU64 = AtomicU64::new(0);
            let p = std::env::temp_dir().join(format!(
                "schlub-fake-{}-{}-{}",
                std::process::id(),
                std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos(),
                COUNT.fetch_add(1, Ordering::Relaxed)
            ));
            std::fs::create_dir(&p).unwrap();
            Dir(p)
        }
    }
    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn engine_that_exits_immediately_is_a_launch_failure() {
    let fx = fixture().await;
    let (_d, path) = fake_engine("exit 1");
    let mut s = spec(&fx, fixture_job("exit", &fx.form_url(Variant::Default), "Leeds"));
    s.engine = Some(path);
    let o = runner::run(&fx, s).await;
    let st = fx.snapshot();
    assert_pass(grader::grade_refused(&observed(&o, &st), "internal"), &o);
    assert_eq!(o.result["error"]["phase"], "launch");
}

#[tokio::test(flavor = "multi_thread")]
async fn engine_that_hangs_at_launch_respects_the_job_deadline() {
    let fx = fixture().await;
    // Starts a grandchild too, to prove the whole group is reaped.
    let (_d, path) = fake_engine("sleep 300 &\nexec sleep 300");
    let mut j = fixture_job("hang", &fx.form_url(Variant::Default), "Leeds");
    j["timeoutMs"] = json!(2000);
    let mut s = spec(&fx, j);
    s.engine = Some(path);
    let o = runner::run(&fx, s).await;
    let st = fx.snapshot();
    assert_pass(grader::grade_refused(&observed(&o, &st), "deadline"), &o);
    assert!(o.wall_ms <= 2000.0 + CLEANUP_GRACE_MS, "returned after {} ms", o.wall_ms);
    assert!(o.processes_seen >= 2);
}

#[tokio::test(flavor = "multi_thread")]
async fn cancellation_after_dispatch_reports_unknown_and_cleans_up() {
    let fx = fixture().await;
    let mut s = spec(&fx, fixture_job("cancel1", &fx.form_url(Variant::Stall), "Leeds"));
    // SIGTERM the controller after the click's write reached the server (the
    // stalled response keeps the step waiting for confirmation). Tied to the
    // write, not to a time from spawn: a slow launch once outran a fixed 2.5 s.
    s.disturbance = Disturbance::SignalControllerAfterCommit { after: Duration::from_millis(300), signal: libc_sigterm() };
    let o = runner::run(&fx, s).await;
    let st = fx.snapshot();
    assert_pass(grader::grade_uncertain(&observed(&o, &st), "cancelled", "Leeds"), &o);
    assert_eq!(o.exit_code, Some(5));
}

#[tokio::test(flavor = "multi_thread")]
async fn cancellation_before_dispatch_has_no_effect() {
    let fx = fixture().await;
    let j = job(
        "cancel2",
        json!([
            {"op": "navigate", "args": {"kind": "go", "url": fx.form_url(Variant::Default)}},
            {"op": "wait", "args": {"until": {"kind": "visible", "target": {"role": "heading", "name": "Never"}}}},
            {"op": "act", "args": {"kind": "click", "target": {"role": "button", "name": "Save"}}}
        ]),
    );
    let mut s = spec(&fx, j);
    // Signal once the form page has been served and the wait for "Never" is
    // under way, so the click can never have been sent.
    s.disturbance = Disturbance::SignalControllerAfterServe { path: "/form", after: Duration::from_millis(1000), signal: libc_sigterm() };
    let o = runner::run(&fx, s).await;
    let st = fx.snapshot();
    assert_pass(grader::grade_refused(&observed(&o, &st), "cancelled"), &o);
    assert_eq!(o.result["data"]["steps"][1]["effect"], "none");
}

fn libc_sigterm() -> i32 {
    15
}

#[tokio::test(flavor = "multi_thread")]
async fn prerendered_confirmation_is_not_claimed_as_verification() {
    let fx = fixture().await;
    let o = runner::run(&fx, spec(&fx, fixture_job("pre", &fx.form_url(Variant::Prerendered), "Leeds"))).await;
    assert_eq!(o.result["ok"], true, "{}", o.result);
    assert_eq!(o.result["data"]["steps"][2]["effect"], "dispatched");
    assert_eq!(o.result["effect"], "dispatched");
    let w = o.result["warnings"].as_array().unwrap();
    assert!(w.iter().any(|w| w["code"] == "expectation_already_met"));
    // The click was really sent once.
    assert_eq!(fx.snapshot().writes, vec!["Leeds".to_string()]);
    assert_eq!(o.surviving_processes, 0);
}

#[tokio::test(flavor = "multi_thread")]
async fn invalid_requests_never_start_a_browser() {
    let fx = fixture().await;
    for (raw, code, exit) in [
        (br#"{"v":1,"id":"x","op":"batch","args":{"steps":[]}}"#.to_vec(), "invalid_request", 2),
        (br#"{"v":1,"id":"x","id":"y","op":"batch","args":{"steps":[]}}"#.to_vec(), "invalid_request", 2),
        (br#"not json"#.to_vec(), "invalid_request", 2),
        (br#"{"v":9,"id":"x","op":"batch","args":{}}"#.to_vec(), "unsupported", 2),
        (vec![b' '; 300 * 1024], "budget_exceeded", 2),
    ] {
        let mut s = spec(&fx, Value::Null);
        s.job = JobInput::Raw(raw);
        let o = runner::run(&fx, s).await;
        assert_eq!(o.result["error"]["code"], code, "{}", o.result);
        assert_eq!(o.exit_code, Some(exit));
        assert_eq!(o.processes_seen, 0);
        assert!(o.stdout_clean);
    }
}

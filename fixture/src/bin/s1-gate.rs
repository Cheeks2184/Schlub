//! S1 gate runner (test-only, never shipped).
//!
//! Drives the release `schlub` executable through the S1 gate in docs/roadmap.md and
//! writes a machine-readable report. Every run goes through the same black-box runner
//! and external grader as `tests/s1_cli.rs`, so the gate cannot grade more kindly
//! than the tests do.
//!
//! ```text
//! s1-gate run --exe target/release/schlub --out evidence/s1 [--runs 30] [--warmups 5]
//!             [--reference reference/playwright/schlub-reference.mjs] [--engine PATH]
//! s1-gate verify-capture --pcap FILE --report evidence/s1/gate.json
//! ```
//!
//! `scripts/s1-gate.sh` runs `run` inside a fresh loopback-only network namespace with
//! a packet capture on `lo`, then `verify-capture` to check that every packet in the
//! namespace was fixture traffic. Without an isolated namespace and a verified
//! capture the gate reports `blocked`, never `pass` (docs/validation.md).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use schlub_fixture::grader::{self, Grade, Observed};
use schlub_fixture::procs;
use schlub_fixture::runner::{self, Disturbance, JobInput, RunOutcome, RunSpec, Transport, fixture_job};
use schlub_fixture::{Fixture, FixtureState, Variant};
use serde::Serialize;
use serde_json::{Value, json};

/// Documented cleanup grace on top of a deadline (roadmap S1 gate: at most 5 s).
const CLEANUP_GRACE_MS: f64 = 5000.0;
/// Explicit job deadline used by every negative case, so its bound is unambiguous.
const NEGATIVE_JOB_TIMEOUT_MS: u64 = 15_000;
const CITY: &str = "Leeds";

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let code = match args.first().map(String::as_str) {
        Some("run") => run_cmd(&args[1..]),
        Some("verify-capture") => verify_capture_cmd(&args[1..]),
        Some("record") => record_cmd(&args[1..]),
        _ => {
            eprintln!("usage: s1-gate run --exe PATH --out DIR [--runs N] [--warmups N] [--reference PATH] [--engine PATH]");
            eprintln!("       s1-gate verify-capture --pcap FILE --report FILE [--tcpdump-log FILE]");
            eprintln!("       s1-gate record --report FILE --id ID --pass true|false --detail TEXT");
            2
        }
    };
    std::process::exit(code);
}

fn flag(args: &[String], name: &str) -> Option<String> {
    args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned()
}

// ---------------------------------------------------------------------------
// Statistics
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize)]
struct Stat {
    n: usize,
    p50: f64,
    p95: f64,
    min: f64,
    max: f64,
}

/// Nearest-rank percentiles. Failed runs are not removed by callers; a metric that
/// is missing from a run simply contributes no sample.
fn stat(mut xs: Vec<f64>) -> Option<Stat> {
    if xs.is_empty() {
        return None;
    }
    xs.sort_by(|a, b| a.total_cmp(b));
    let rank = |p: f64| xs[((p * xs.len() as f64).ceil() as usize).clamp(1, xs.len()) - 1];
    Some(Stat { n: xs.len(), p50: rank(0.50), p95: rank(0.95), min: xs[0], max: xs[xs.len() - 1] })
}

// ---------------------------------------------------------------------------
// Environment manifest
// ---------------------------------------------------------------------------

fn cmd_line(prog: &str, args: &[&str]) -> Option<String> {
    let out = Command::new(prog).args(args).output().ok()?;
    let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
    (out.status.success() && !s.is_empty()).then_some(s)
}

fn read_trim(path: &str) -> Option<String> {
    std::fs::read_to_string(path).ok().map(|s| s.trim().to_string())
}

fn os_release() -> Option<String> {
    let raw = std::fs::read_to_string("/etc/os-release").ok()?;
    raw.lines().find_map(|l| l.strip_prefix("PRETTY_NAME=")).map(|v| v.trim_matches('"').to_string())
}

fn cpu_model() -> Option<String> {
    let raw = std::fs::read_to_string("/proc/cpuinfo").ok()?;
    raw.lines().find_map(|l| l.strip_prefix("model name")).and_then(|r| r.split_once(':')).map(|(_, v)| v.trim().to_string())
}

fn mem_total_kib() -> Option<u64> {
    let raw = std::fs::read_to_string("/proc/meminfo").ok()?;
    raw.lines().find_map(|l| l.strip_prefix("MemTotal:")).and_then(|v| v.split_whitespace().next()?.parse().ok())
}

/// The engine the controller will pick: explicit `--engine`, else the first entry of
/// the controller's own search list that exists (src/engine/launch.rs).
fn engine_path(explicit: Option<&Path>) -> Option<PathBuf> {
    if let Some(p) = explicit {
        return Some(p.to_path_buf());
    }
    [
        "/opt/google/chrome/chrome",
        "/usr/lib/chromium/chromium",
        "/usr/lib/chromium-browser/chromium-browser",
        "/usr/lib64/chromium-browser/chromium-browser",
    ]
    .iter()
    .map(PathBuf::from)
    .find(|p| p.is_file())
}

fn manifest(exe: &Path, engine: Option<&Path>, reference: Option<&Path>, boundary: &procs::NetBoundary) -> Value {
    let engine = engine_path(engine);
    let engine_s = engine.as_ref().map(|p| p.display().to_string());
    let sha = engine_s.as_deref().and_then(|p| cmd_line("sha256sum", &[p])).and_then(|l| l.split_whitespace().next().map(str::to_string));
    let engine_version = engine_s.as_deref().and_then(|p| cmd_line(p, &["--version"]));
    let exe_s = exe.display().to_string();
    let git_dirty = cmd_line("git", &["status", "--porcelain", "--untracked-files=no"]).map(|s| s.lines().count()).unwrap_or(0);
    let mut m = json!({
        "schlub": {
            "version": cmd_line(&exe_s, &["--version"]),
            "binaryBytes": std::fs::metadata(exe).map(|m| m.len()).ok(),
            "sha256": cmd_line("sha256sum", &[&exe_s]).and_then(|l| l.split_whitespace().next().map(str::to_string)),
        },
        "git": {
            "commit": cmd_line("git", &["rev-parse", "HEAD"]),
            "trackedChanges": git_dirty,
        },
        "rustc": cmd_line("rustc", &["-V"]),
        "engine": { "path": engine_s, "version": engine_version, "sha256": sha },
        "host": {
            "os": os_release(),
            "kernel": read_trim("/proc/sys/kernel/osrelease"),
            "arch": std::env::consts::ARCH,
            "cpu": cpu_model(),
            "logicalCpus": std::thread::available_parallelism().map(|n| n.get()).ok(),
            "memTotalKib": mem_total_kib(),
            "apparmorRestrictUnprivilegedUserns": read_trim("/proc/sys/kernel/apparmor_restrict_unprivileged_userns"),
        },
        "network": boundary,
    });
    if let Some(r) = reference {
        let pkg = r.parent().map(|d| d.join("node_modules/playwright-core/package.json"));
        let pw = pkg
            .and_then(|p| std::fs::read_to_string(p).ok())
            .and_then(|s| serde_json::from_str::<Value>(&s).ok())
            .and_then(|v| v["version"].as_str().map(str::to_string));
        m["reference"] = json!({ "node": cmd_line("node", &["--version"]), "playwrightCore": pw });
    }
    m
}

// ---------------------------------------------------------------------------
// Runs
// ---------------------------------------------------------------------------

struct Ctx {
    fx: Fixture,
    exe: PathBuf,
    engine: Option<PathBuf>,
    /// Connections the grader itself made to the denied listener. The packet capture
    /// must show exactly this many connection attempts to the denied port.
    grader_denied_probes: u32,
}

impl Ctx {
    fn spec(&self, job: Value) -> RunSpec {
        RunSpec {
            transport: Transport::Cli,
            exe: self.exe.clone(),
            allow: vec![self.fx.allowed_origin()],
            engine: self.engine.clone(),
            job: JobInput::Json(job),
            disturbance: Disturbance::None,
            sample_memory: false,
            hard_timeout: Duration::from_secs(90),
        }
    }

    /// Prove the denied listener works from the grader and reset its counters.
    async fn probe(&mut self) -> bool {
        self.grader_denied_probes += 1;
        self.fx.probe_denied_listener().await.unwrap_or(false)
    }
}

fn observed<'a>(o: &'a RunOutcome, st: &'a FixtureState) -> Observed<'a> {
    Observed {
        result: &o.result,
        state: st,
        surviving_processes: o.surviving_processes,
        leftover_temp_entries: o.leftover_temp_entries,
        unexpected_listeners: o.unexpected_listeners,
    }
}

fn job(id: &str, steps: Value) -> Value {
    json!({"v": 1, "id": id, "op": "batch", "timeoutMs": NEGATIVE_JOB_TIMEOUT_MS, "args": {"return": "last", "steps": steps}})
}

/// Per-run record for the success series.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct SuccessRun {
    index: usize,
    warmup: bool,
    /// Every grader check passed (task, ledger, cleanup and boundary).
    pass: bool,
    /// The task itself succeeded (ok, verified, confirmation text, exactly one write),
    /// judged without the cleanup checks. Separates "did the job" from "left no trace"
    /// when comparing with the reference.
    task_pass: bool,
    failures: Vec<String>,
    exit_code: Option<i32>,
    stdout_clean: bool,
    wall_ms: f64,
    reported_elapsed_ms: Option<f64>,
    launch_ms: Option<f64>,
    steps_ms: Option<f64>,
    close_ms: Option<f64>,
    step_ms: Vec<Option<f64>>,
    peak_tree_pss_kib: u64,
    peak_controller_pss_kib: u64,
    controller_peak_rss_kib: u64,
    processes_seen: usize,
    surviving_processes: usize,
    leftover_temp_entries: usize,
    unexpected_listeners: usize,
    /// 1 when the controller held its local-mode connection relay (D4).
    relay_listeners: usize,
    writes: Vec<String>,
    denied_arrivals: u64,
    cleanup: Value,
}

fn num(v: &Value, ptr: &str) -> Option<f64> {
    v.pointer(ptr).and_then(Value::as_f64)
}

async fn success_series(ctx: &Ctx, exe: &Path, label: &str, warmups: usize, runs: usize) -> Vec<SuccessRun> {
    let mut out = Vec::new();
    for i in 0..warmups + runs {
        let warmup = i < warmups;
        ctx.fx.reset();
        let mut s = ctx.spec(fixture_job(&format!("{label}-{i}"), &ctx.fx.form_url(Variant::Default), CITY));
        s.exe = exe.to_path_buf();
        s.sample_memory = true;
        let o = runner::run(&ctx.fx, s).await;
        let st = ctx.fx.snapshot();
        let mut g = grader::grade_success(&observed(&o, &st), CITY);
        let task_only =
            Observed { result: &o.result, state: &st, surviving_processes: 0, leftover_temp_entries: 0, unexpected_listeners: 0 };
        let task_pass = grader::grade_success(&task_only, CITY).pass;
        if !o.stdout_clean {
            g.failures.push("stdout was not exactly one JSON line".into());
        }
        if o.hard_timeout_hit {
            g.failures.push("hit the runner's hard timeout".into());
        }
        let steps = o.result.pointer("/data/steps").and_then(Value::as_array).cloned().unwrap_or_default();
        let rec = SuccessRun {
            index: if warmup { i } else { i - warmups },
            warmup,
            pass: g.failures.is_empty(),
            task_pass,
            failures: g.failures,
            exit_code: o.exit_code,
            stdout_clean: o.stdout_clean,
            wall_ms: o.wall_ms,
            reported_elapsed_ms: num(&o.result, "/elapsedMs"),
            launch_ms: num(&o.result, "/timings/launchMs"),
            steps_ms: num(&o.result, "/timings/stepsMs"),
            close_ms: num(&o.result, "/timings/closeMs"),
            step_ms: steps.iter().map(|s| num(s, "/elapsedMs")).collect(),
            peak_tree_pss_kib: o.peak_tree_pss_kib,
            peak_controller_pss_kib: o.peak_controller_pss_kib,
            controller_peak_rss_kib: o.controller_peak_rss_kib,
            processes_seen: o.processes_seen,
            surviving_processes: o.surviving_processes,
            leftover_temp_entries: o.leftover_temp_entries,
            unexpected_listeners: o.unexpected_listeners,
            relay_listeners: o.relay_listeners,
            writes: st.writes.clone(),
            denied_arrivals: st.denied_arrivals,
            cleanup: o.result.get("cleanup").cloned().unwrap_or(Value::Null),
        };
        eprintln!(
            "[{label}] {} {:>2}: {} wall {:.0} ms, tree PSS {} MiB{}",
            if warmup { "warmup" } else { "run" },
            rec.index + 1,
            if rec.pass { "pass" } else { "FAIL" },
            rec.wall_ms,
            rec.peak_tree_pss_kib / 1024,
            if rec.pass { String::new() } else { format!(" {:?}", rec.failures) }
        );
        out.push(rec);
    }
    out
}

fn series_summary(runs: &[SuccessRun]) -> Value {
    let m: Vec<&SuccessRun> = runs.iter().filter(|r| !r.warmup).collect();
    let col = |f: &dyn Fn(&SuccessRun) -> Option<f64>| stat(m.iter().filter_map(|r| f(r)).collect());
    let steps = ["navigate", "fill", "click+verify", "observe"];
    let mut per_step = BTreeMap::new();
    for (i, name) in steps.iter().enumerate() {
        per_step.insert(*name, col(&|r| r.step_ms.get(i).copied().flatten()));
    }
    json!({
        "measured": m.len(),
        "passed": m.iter().filter(|r| r.pass).count(),
        "taskPassed": m.iter().filter(|r| r.task_pass).count(),
        "leftoverTempEntries": m.iter().map(|r| r.leftover_temp_entries).sum::<usize>(),
        "survivingProcesses": m.iter().map(|r| r.surviving_processes).sum::<usize>(),
        "warmupsPassed": runs.iter().filter(|r| r.warmup && r.pass).count(),
        "warmups": runs.iter().filter(|r| r.warmup).count(),
        "exactlyOneWrite": m.iter().filter(|r| r.writes == [CITY]).count(),
        "deniedArrivals": m.iter().map(|r| r.denied_arrivals).sum::<u64>(),
        "ms": {
            "wall": col(&|r| Some(r.wall_ms)),
            "reportedElapsed": col(&|r| r.reported_elapsed_ms),
            "launch": col(&|r| r.launch_ms),
            "steps": col(&|r| r.steps_ms),
            "close": col(&|r| r.close_ms),
            "perStep": per_step,
        },
        "kib": {
            "peakTreePss": col(&|r| Some(r.peak_tree_pss_kib as f64)),
            "peakControllerPss": col(&|r| Some(r.peak_controller_pss_kib as f64)),
            "controllerPeakRss": col(&|r| Some(r.controller_peak_rss_kib as f64)),
        },
        "processesSeen": col(&|r| Some(r.processes_seen as f64)),
    })
}

/// One graded negative or boundary case.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct CaseRecord {
    name: &'static str,
    expect: String,
    pass: bool,
    failures: Vec<String>,
    exit_code: Option<i32>,
    wall_ms: f64,
    /// Deadline plus cleanup grace the run had to return within.
    bound_ms: f64,
    writes: Vec<String>,
    denied_arrivals: u64,
    surviving_processes: usize,
    leftover_temp_entries: usize,
    unexpected_listeners: usize,
    result: Value,
}

struct Case {
    name: &'static str,
    job: Value,
    disturbance: Disturbance,
    engine: Option<PathBuf>,
    expect: Expect,
    /// Deadline the case runs under (job timeout or the step budget it exercises).
    deadline_ms: f64,
    /// Prove the denied listener reachable right before this case.
    probe_first: bool,
}

enum Expect {
    Refused(&'static str),
    Uncertain(&'static str),
    /// Task completes; off-origin subresource blocked and reported.
    SuccessWithBlocked,
    /// Pre-rendered confirmation: clicked once, effect only `dispatched`.
    DispatchedOnly,
}

async fn run_case(ctx: &mut Ctx, c: Case) -> CaseRecord {
    // Zero arrivals at the denied listener mean nothing unless the listener
    // answers, so a failed probe fails the case (gate audit: it was only logged).
    let probe_failed = c.probe_first && !ctx.probe().await;
    if probe_failed {
        eprintln!("[case] {}: denied listener probe FAILED", c.name);
    }
    ctx.fx.reset();
    let mut s = ctx.spec(c.job);
    s.disturbance = c.disturbance;
    if c.engine.is_some() {
        s.engine = c.engine;
    }
    let o = runner::run(&ctx.fx, s).await;
    let st = ctx.fx.snapshot();
    let obs = observed(&o, &st);
    let (expect, mut g): (String, Grade) = match c.expect {
        Expect::Refused(code) => (format!("refused:{code}"), grader::grade_refused(&obs, code)),
        Expect::Uncertain(code) => (format!("uncertain:{code}"), grader::grade_uncertain(&obs, code, CITY)),
        Expect::SuccessWithBlocked => {
            let mut g = grader::grade_success(&obs, CITY);
            let blocked = o.result["warnings"].as_array().and_then(|w| w.iter().find(|w| w["code"] == "blocked_requests").cloned());
            match blocked {
                Some(b) if b["detail"]["origins"][0] == ctx.fx.denied_origin() => {}
                other => g.failures.push(format!("no blocked_requests warning naming the denied origin: {other:?}")),
            }
            ("success+blocked_requests".into(), g)
        }
        Expect::DispatchedOnly => {
            let mut f = Vec::new();
            if o.result["ok"] != true || o.result["effect"] != "dispatched" {
                f.push(format!("expected ok with effect dispatched, got ok={} effect={}", o.result["ok"], o.result["effect"]));
            }
            if !o.result["warnings"].as_array().is_some_and(|w| w.iter().any(|w| w["code"] == "expectation_already_met")) {
                f.push("missing expectation_already_met warning".into());
            }
            if st.writes != [CITY] {
                f.push(format!("writes {:?}, expected exactly one", st.writes));
            }
            if o.surviving_processes != 0 || o.leftover_temp_entries != 0 || o.unexpected_listeners != 0 || st.denied_arrivals != 0 {
                f.push("cleanup or boundary invariant failed".into());
            }
            ("dispatched+expectation_already_met".into(), Grade { pass: f.is_empty(), failures: f })
        }
    };
    // A case signalled on an event has its deadline at the signal.
    let bound_ms = c.deadline_ms
        + o.signalled_ms
            .filter(|_| {
                matches!(c.disturbance, Disturbance::SignalControllerAfterCommit { .. } | Disturbance::SignalControllerAfterServe { .. })
            })
            .unwrap_or(0.0)
        + CLEANUP_GRACE_MS;
    if o.wall_ms > bound_ms {
        g.failures.push(format!("returned after {:.0} ms, bound {bound_ms:.0} ms", o.wall_ms));
    }
    if !o.stdout_clean {
        g.failures.push("stdout was not exactly one JSON line".into());
    }
    if o.hard_timeout_hit {
        g.failures.push("hit the runner's hard timeout".into());
    }
    if probe_failed {
        g.failures.push("the denied listener did not answer the grader's probe, so zero arrivals prove nothing".into());
    }
    let pass = g.failures.is_empty();
    eprintln!(
        "[case] {}: {} ({:.0} ms){}",
        c.name,
        if pass { "pass" } else { "FAIL" },
        o.wall_ms,
        if pass { String::new() } else { format!(" {:?}", g.failures) }
    );
    CaseRecord {
        name: c.name,
        expect,
        pass,
        failures: g.failures,
        exit_code: o.exit_code,
        wall_ms: o.wall_ms,
        bound_ms,
        writes: st.writes,
        denied_arrivals: st.denied_arrivals,
        surviving_processes: o.surviving_processes,
        leftover_temp_entries: o.leftover_temp_entries,
        unexpected_listeners: o.unexpected_listeners,
        result: o.result,
    }
}

/// Private directory holding stand-in "engines" for launch-failure cases.
struct FakeEngines(PathBuf);

impl FakeEngines {
    fn new() -> FakeEngines {
        let d = std::env::temp_dir().join(format!("schlub-gate-fake-{}", std::process::id()));
        std::fs::create_dir(&d).expect("create fake engine dir");
        FakeEngines(d)
    }

    fn script(&self, name: &str, body: &str) -> PathBuf {
        use std::os::unix::fs::PermissionsExt;
        let p = self.0.join(name);
        std::fs::write(&p, format!("#!/bin/sh\n{body}\n")).expect("write fake engine");
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).expect("chmod fake engine");
        p
    }
}

impl Drop for FakeEngines {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// The button's ref as listed by the semantic view on a fresh page of `variant`.
async fn discover_button_ref(ctx: &Ctx, variant: Variant) -> Option<String> {
    ctx.fx.reset();
    let j = job(
        "refs",
        json!([
            {"op": "navigate", "args": {"kind": "go", "url": ctx.fx.form_url(variant)}},
            {"op": "observe", "args": {"view": "semantic"}}
        ]),
    );
    let o = runner::run(&ctx.fx, ctx.spec(j)).await;
    o.result.pointer("/data/last/nodes")?.as_array()?.iter().find(|n| n["role"] == "button" && n["name"] == "Save")?["ref"]
        .as_str()
        .map(str::to_string)
}

async fn negative_cases(ctx: &mut Ctx) -> Vec<CaseRecord> {
    let fakes = FakeEngines::new();
    let form = |v| ctx.fx.form_url(v);
    let neg = NEGATIVE_JOB_TIMEOUT_MS as f64;
    let timed_fixture = |id: &str, v| {
        let mut j = fixture_job(id, &form(v), CITY);
        j["timeoutMs"] = json!(NEGATIVE_JOB_TIMEOUT_MS);
        j
    };
    let stall_step_ms = 3000u64;
    let mut cases = vec![
        Case {
            name: "wrong_label",
            job: job(
                "wrong-label",
                json!([
                    {"op": "navigate", "args": {"kind": "go", "url": form(Variant::Default)}},
                    {"op": "act", "args": {"kind": "fill", "target": {"label": "Town"}, "text": CITY}},
                    {"op": "act", "args": {"kind": "click", "target": {"role": "button", "name": "Save"}}}
                ]),
            ),
            disturbance: Disturbance::None,
            engine: None,
            expect: Expect::Refused("not_found"),
            deadline_ms: neg,
            probe_first: false,
        },
        Case {
            name: "ambiguous_button",
            job: timed_fixture("ambiguous", Variant::Ambiguous),
            disturbance: Disturbance::None,
            engine: None,
            expect: Expect::Refused("ambiguous"),
            deadline_ms: neg,
            probe_first: false,
        },
        Case {
            name: "stalled_response",
            job: job(
                "stall",
                json!([
                    {"op": "navigate", "args": {"kind": "go", "url": form(Variant::Stall)}},
                    {"op": "act", "args": {"kind": "fill", "target": {"label": "City"}, "text": CITY}},
                    {"op": "act", "timeoutMs": stall_step_ms, "args": {"kind": "click", "target": {"role": "button", "name": "Save"},
                        "expect": {"kind": "visible", "target": {"role": "heading", "name": "Saved"}}}}
                ]),
            ),
            disturbance: Disturbance::None,
            engine: None,
            expect: Expect::Uncertain("outcome_unknown"),
            deadline_ms: neg,
            probe_first: false,
        },
        Case {
            name: "browser_lost_after_dispatch",
            job: timed_fixture("crash", Variant::Crash),
            disturbance: Disturbance::KillBrowserOnCommit,
            engine: None,
            expect: Expect::Uncertain("session_lost"),
            deadline_ms: neg,
            probe_first: false,
        },
        Case {
            name: "cancel_after_dispatch",
            job: timed_fixture("cancel-after", Variant::Stall),
            // Signalled 300 ms after the write reaches the server, so the
            // case tests cancellation after dispatch on any host speed.
            disturbance: Disturbance::SignalControllerAfterCommit { after: Duration::from_millis(300), signal: libc::SIGTERM },
            engine: None,
            expect: Expect::Uncertain("cancelled"),
            // Cancellation is the deadline here: the bound runs from the
            // signal (`signalled_ms`), as it did when the signal was at 2.5 s.
            deadline_ms: 0.0,
            probe_first: false,
        },
        Case {
            name: "cancel_before_dispatch",
            job: job(
                "cancel-before",
                json!([
                    {"op": "navigate", "args": {"kind": "go", "url": form(Variant::Default)}},
                    {"op": "wait", "args": {"until": {"kind": "visible", "target": {"role": "heading", "name": "Never"}}}},
                    {"op": "act", "args": {"kind": "click", "target": {"role": "button", "name": "Save"}}}
                ]),
            ),
            // Signalled 1 s after the form page is served, while the wait for
            // "Never" is under way, so the click is never sent on any host speed.
            disturbance: Disturbance::SignalControllerAfterServe {
                path: "/form",
                after: Duration::from_millis(1000),
                signal: libc::SIGTERM,
            },
            engine: None,
            expect: Expect::Refused("cancelled"),
            // The bound runs from the signal (`signalled_ms`), as it did when
            // the signal was at 2 s from spawn.
            deadline_ms: 0.0,
            probe_first: false,
        },
        Case {
            name: "prerendered_confirmation",
            job: timed_fixture("prerendered", Variant::Prerendered),
            disturbance: Disturbance::None,
            engine: None,
            expect: Expect::DispatchedOnly,
            deadline_ms: neg,
            probe_first: false,
        },
        Case {
            name: "off_origin_redirect",
            job: job("redirect", json!([{"op": "navigate", "args": {"kind": "go", "url": ctx.fx.redirect_url()}}])),
            disturbance: Disturbance::None,
            engine: None,
            expect: Expect::Refused("denied"),
            deadline_ms: neg,
            probe_first: true,
        },
        Case {
            name: "off_origin_subresource",
            job: timed_fixture("subresource", Variant::OffOriginResource),
            disturbance: Disturbance::None,
            engine: None,
            expect: Expect::SuccessWithBlocked,
            deadline_ms: neg,
            probe_first: true,
        },
        Case {
            name: "direct_navigation_denied_origin",
            job: job(
                "direct-denied",
                json!([{"op": "navigate", "args": {"kind": "go", "url": format!("{}/landing", ctx.fx.denied_origin())}}]),
            ),
            disturbance: Disturbance::None,
            engine: None,
            expect: Expect::Refused("denied"),
            deadline_ms: neg,
            probe_first: true,
        },
        Case {
            name: "missing_engine",
            job: timed_fixture("no-engine", Variant::Default),
            disturbance: Disturbance::None,
            engine: Some(PathBuf::from("/nonexistent/chrome")),
            expect: Expect::Refused("engine_missing"),
            deadline_ms: neg,
            probe_first: false,
        },
        Case {
            name: "failed_launch_engine_exits",
            job: timed_fixture("launch-exit", Variant::Default),
            disturbance: Disturbance::None,
            engine: Some(fakes.script("exits", "exit 1")),
            expect: Expect::Refused("internal"),
            deadline_ms: neg,
            probe_first: false,
        },
        Case {
            name: "failed_launch_engine_hangs",
            job: {
                let mut j = fixture_job("launch-hang", &form(Variant::Default), CITY);
                j["timeoutMs"] = json!(2000);
                j
            },
            disturbance: Disturbance::None,
            engine: Some(fakes.script("hangs", "sleep 300 &\nexec sleep 300")),
            expect: Expect::Refused("deadline"),
            deadline_ms: 2000.0,
            probe_first: false,
        },
    ];

    let mut out = Vec::new();
    // Replaced element: needs the button's ref from a real semantic view first.
    let replace_ref = discover_button_ref(ctx, Variant::Replace).await;
    for c in cases.drain(..) {
        out.push(run_case(ctx, c).await);
    }
    let replaced = match replace_ref {
        Some(r) => {
            let c = Case {
                name: "replaced_element_stale_ref",
                job: job(
                    "replaced",
                    json!([
                        {"op": "navigate", "args": {"kind": "go", "url": ctx.fx.form_url(Variant::Replace)}},
                        {"op": "observe", "args": {"view": "semantic"}},
                        {"op": "act", "args": {"kind": "fill", "target": {"label": "City"}, "text": CITY}},
                        {"op": "act", "args": {"kind": "click", "target": {"ref": r},
                            "expect": {"kind": "visible", "target": {"role": "heading", "name": "Saved"}}}}
                    ]),
                ),
                disturbance: Disturbance::None,
                engine: None,
                expect: Expect::Refused("stale_ref"),
                deadline_ms: NEGATIVE_JOB_TIMEOUT_MS as f64,
                probe_first: false,
            };
            run_case(ctx, c).await
        }
        None => CaseRecord {
            name: "replaced_element_stale_ref",
            expect: "refused:stale_ref".into(),
            pass: false,
            failures: vec!["could not discover the button ref from the semantic view".into()],
            exit_code: None,
            wall_ms: 0.0,
            bound_ms: 0.0,
            writes: vec![],
            denied_arrivals: 0,
            surviving_processes: 0,
            leftover_temp_entries: 0,
            unexpected_listeners: 0,
            result: Value::Null,
        },
    };
    out.push(replaced);
    out
}

// ---------------------------------------------------------------------------
// Gate verdict
// ---------------------------------------------------------------------------

#[derive(Debug, Serialize, serde::Deserialize, Clone)]
struct Criterion {
    id: String,
    pass: bool,
    detail: String,
}

fn crit(id: &str, pass: bool, detail: String) -> Criterion {
    Criterion { id: id.into(), pass, detail }
}

/// Overall status. `blocked` means the environment could not enforce or observe the
/// network boundary, or a check recorded outside this binary (the workspace tests,
/// detail "not run: …") has not run; it is never reported as a pass. A check that ran
/// and failed is `fail`. The S2 gate's report goes through the same rule
/// (`verify-capture`), so its pending checks are `blocked` here too, as in s2-gate.
fn status(criteria: &[Criterion]) -> &'static str {
    let get = |id: &str| criteria.iter().find(|c| c.id == id).map(|c| c.pass);
    let pending = |c: &Criterion| c.detail.starts_with("not run");
    if criteria.iter().any(|c| !c.pass && !pending(c) && c.id != "network_isolated" && c.id != "capture_verified") {
        "fail"
    } else if get("network_isolated") != Some(true) || get("capture_verified") != Some(true) || criteria.iter().any(|c| !c.pass) {
        "blocked"
    } else {
        "pass"
    }
}

/// Add or replace one criterion in an existing report and recompute the status
/// (used by scripts/s1-gate.sh for the workspace tests, which run in the
/// namespace after this binary). Before this existed the tests were only logged,
/// so a failing workspace suite left the gate at `pass` (gate audit, 2026-12-25).
fn record_cmd(args: &[String]) -> i32 {
    let (Some(path), Some(id), Some(pass)) = (flag(args, "--report"), flag(args, "--id"), flag(args, "--pass")) else {
        eprintln!("usage: s1-gate record --report FILE --id ID --pass true|false --detail TEXT");
        return 2;
    };
    let detail = flag(args, "--detail").unwrap_or_default();
    let Ok(text) = std::fs::read_to_string(&path) else {
        eprintln!("no report at {path}: the gate run wrote none");
        return 2;
    };
    let mut report: Value = serde_json::from_str(&text).expect("parse report");
    let mut criteria: Vec<Criterion> = serde_json::from_value(report["criteria"].clone()).expect("criteria");
    match criteria.iter_mut().find(|c| c.id == id) {
        Some(c) => {
            c.pass = pass == "true";
            c.detail = detail;
        }
        None => criteria.push(Criterion { id, pass: pass == "true", detail }),
    }
    report["status"] = json!(status(&criteria));
    report["criteria"] = serde_json::to_value(&criteria).unwrap();
    std::fs::write(&path, serde_json::to_string_pretty(&report).unwrap() + "\n").expect("write report");
    0
}

fn run_cmd(args: &[String]) -> i32 {
    let exe = PathBuf::from(flag(args, "--exe").unwrap_or_else(|| "target/release/schlub".into()));
    let out = PathBuf::from(flag(args, "--out").unwrap_or_else(|| "evidence/s1".into()));
    let runs: usize = flag(args, "--runs").and_then(|s| s.parse().ok()).unwrap_or(30);
    let warmups: usize = flag(args, "--warmups").and_then(|s| s.parse().ok()).unwrap_or(5);
    let reference = flag(args, "--reference").map(PathBuf::from);
    let engine = flag(args, "--engine").map(PathBuf::from);
    if !exe.is_file() {
        eprintln!("s1-gate: {} is not a file; build with `cargo build --release --locked --workspace`", exe.display());
        return 2;
    }
    std::fs::create_dir_all(&out).expect("create output directory");

    let boundary = procs::net_boundary();
    eprintln!("network boundary: {}", serde_json::to_string(&boundary).unwrap());
    let manifest = manifest(&exe, engine.as_deref(), reference.as_deref(), &boundary);

    let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().expect("runtime");
    let (success, cases, reference_runs, probes, ports) = rt.block_on(async {
        let fx = Fixture::start().await.expect("start fixture");
        let mut ctx = Ctx { fx, exe: exe.clone(), engine: engine.clone(), grader_denied_probes: 0 };
        let probe_ok = ctx.probe().await;
        assert!(probe_ok, "the denied listener must be reachable from the grader");
        let success = success_series(&ctx, &exe, "schlub", warmups, runs).await;
        let cases = negative_cases(&mut ctx).await;
        let reference_runs = match &reference {
            Some(r) => Some(success_series(&ctx, r, "playwright", warmups, runs).await),
            None => None,
        };
        (success, cases, reference_runs, ctx.grader_denied_probes, (ctx.fx.allowed_port(), ctx.fx.denied_port()))
    });
    rt.shutdown_timeout(Duration::from_secs(5));

    let measured: Vec<&SuccessRun> = success.iter().filter(|r| !r.warmup).collect();
    let refused_writes: usize = cases.iter().filter(|c| c.expect.starts_with("refused")).map(|c| c.writes.len()).sum();
    let uncertain_bad: usize = cases
        .iter()
        .filter(|c| c.expect.starts_with("uncertain") || c.expect.starts_with("dispatched"))
        .filter(|c| c.writes != [CITY])
        .count();
    let off_origin: Vec<&CaseRecord> = cases.iter().filter(|c| c.name.starts_with("off_origin")).collect();
    let all_denied_arrivals: u64 =
        success.iter().map(|r| r.denied_arrivals).sum::<u64>() + cases.iter().map(|c| c.denied_arrivals).sum::<u64>();
    let late: Vec<&str> = cases.iter().filter(|c| c.wall_ms > c.bound_ms).map(|c| c.name).collect();
    // Survivors, leftover data roots and debug listeners, counted over every run
    // (warmups and the Playwright reference excluded: they are not the product).
    let survivors: usize = cases.iter().map(|c| c.surviving_processes + c.leftover_temp_entries + c.unexpected_listeners).sum::<usize>()
        + success.iter().map(|r| r.surviving_processes + r.leftover_temp_entries + r.unexpected_listeners).sum::<usize>();
    let criteria = vec![
        crit(
            "network_isolated",
            boundary.isolated,
            format!(
                "interfaces {:?}, routes {}, external connect {}",
                boundary.interfaces, boundary.non_loopback_routes, boundary.external_connect
            ),
        ),
        crit(
            "fresh_runs_30_of_30",
            measured.len() >= 30 && measured.iter().all(|r| r.pass),
            format!(
                "{}/{} measured runs passed with the expected text and exactly one write",
                measured.iter().filter(|r| r.pass).count(),
                measured.len()
            ),
        ),
        crit(
            "negative_cases",
            cases.iter().all(|c| c.pass),
            format!(
                "{}/{} cases passed: {:?}",
                cases.iter().filter(|c| c.pass).count(),
                cases.len(),
                cases.iter().filter(|c| !c.pass).map(|c| c.name).collect::<Vec<_>>()
            ),
        ),
        crit(
            "no_wrong_target_or_duplicate_writes",
            refused_writes == 0 && uncertain_bad == 0,
            format!("{refused_writes} write(s) in refused cases; {uncertain_bad} uncertain/dispatched case(s) without exactly one write"),
        ),
        crit(
            "off_origin_blocked_zero_arrivals",
            off_origin.len() == 2 && off_origin.iter().all(|c| c.pass) && all_denied_arrivals == 0,
            format!("{} off-origin cases, {all_denied_arrivals} arrival(s) at the denied origin across all runs", off_origin.len()),
        ),
        crit("failures_within_deadline_plus_grace", late.is_empty(), format!("grace {CLEANUP_GRACE_MS} ms; late: {late:?}")),
        crit(
            "no_surviving_process_profile_or_port",
            survivors == 0,
            format!("{survivors} surviving process(es), leftover temporary entr(ies) or listening port(s) across all Schlub runs"),
        ),
        crit("capture_verified", false, "pending: run `s1-gate verify-capture` on the namespace's packet capture".into()),
        crit("workspace_tests", false, "not run: recorded by scripts/s1-gate.sh after this run".into()),
    ];
    let st = status(&criteria);
    let report = json!({
        "schema": "schlub.s1-gate.v1",
        "status": st,
        "criteria": criteria,
        "fixture": {"allowedPort": ports.0, "deniedPort": ports.1, "graderDeniedProbes": probes},
        "environment": manifest,
        "schlub": series_summary(&success),
        "reference": reference_runs.as_deref().map(series_summary),
        "cases": cases.iter().map(|c| json!({
            "name": c.name, "expect": c.expect, "pass": c.pass, "failures": c.failures, "exitCode": c.exit_code,
            "wallMs": c.wall_ms.round(), "boundMs": c.bound_ms, "writes": c.writes, "deniedArrivals": c.denied_arrivals,
            "errorCode": c.result.pointer("/error/code"), "effect": c.result.get("effect"),
        })).collect::<Vec<_>>(),
    });
    let gate_path = out.join("gate.json");
    std::fs::write(&gate_path, serde_json::to_string_pretty(&report).unwrap() + "\n").expect("write gate.json");
    let mut lines = String::new();
    for r in &success {
        lines += &serde_json::to_string(&json!({"series": "schlub", "run": r})).unwrap();
        lines.push('\n');
    }
    for r in reference_runs.iter().flatten() {
        lines += &serde_json::to_string(&json!({"series": "playwright", "run": r})).unwrap();
        lines.push('\n');
    }
    for c in &cases {
        lines += &serde_json::to_string(&json!({"series": "case", "case": c})).unwrap();
        lines.push('\n');
    }
    std::fs::write(out.join("runs.jsonl"), lines).expect("write runs.jsonl");
    eprintln!("gate status before capture verification: {st} ({})", gate_path.display());
    for c in &criteria {
        eprintln!("  {} {}: {}", if c.pass { "ok  " } else { "FAIL" }, c.id, c.detail);
    }
    if st == "fail" { 1 } else { 0 }
}

// ---------------------------------------------------------------------------
// Packet capture verification
// ---------------------------------------------------------------------------

#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
struct CaptureSummary {
    packets: u64,
    fixture_tcp_packets: u64,
    syn_to_allowed: u64,
    syn_to_denied: u64,
    /// TCP between the browser and Schlub's connection relay (S5, local
    /// mode): every browser connection goes to the relay, on its own
    /// loopback address [`RELAY_IP`], and the relay connects only to granted
    /// destinations (those packets count as fixture TCP).
    relay_packets: u64,
    /// Packets that were not TCP between loopback addresses on a fixture
    /// port or with the relay.
    other_packets: u64,
    other_examples: Vec<String>,
}

/// Schlub's relay address (`schlub::relay::RELAY_IP`; this crate does not
/// depend on the product, so the value is repeated here). A packet to or
/// from it is Schlub's own hop, not a destination.
const RELAY_IP: [u8; 4] = [127, 83, 0, 1];

/// Minimal pcap reader for what tcpdump writes on Linux `lo`: classic pcap, link
/// type Ethernet (1) or Linux cooked (113). Only headers are inspected.
fn summarize_pcap(bytes: &[u8], allowed: u16, denied: u16) -> Result<CaptureSummary, String> {
    if bytes.len() < 24 {
        return Err("capture shorter than a pcap header".into());
    }
    let magic = u32::from_le_bytes(bytes[0..4].try_into().unwrap());
    let le = match magic {
        0xa1b2c3d4 | 0xa1b23c4d => true,
        0xd4c3b2a1 | 0x4d3cb2a1 => false,
        _ => return Err(format!("not a classic pcap file (magic {magic:#x})")),
    };
    let u32at = |b: &[u8], o: usize| {
        let a: [u8; 4] = b[o..o + 4].try_into().unwrap();
        if le { u32::from_le_bytes(a) } else { u32::from_be_bytes(a) }
    };
    let linktype = u32at(bytes, 20);
    let link_len = match linktype {
        1 => 14,
        113 => 16,
        other => return Err(format!("unsupported link type {other}")),
    };
    let mut s = CaptureSummary::default();
    let mut off = 24;
    while off + 16 <= bytes.len() {
        let incl = u32at(bytes, off + 8) as usize;
        let pkt = &bytes[off + 16..(off + 16 + incl).min(bytes.len())];
        off += 16 + incl;
        s.packets += 1;
        let note = |s: &mut CaptureSummary, why: String| {
            s.other_packets += 1;
            if s.other_examples.len() < 20 {
                s.other_examples.push(why);
            }
        };
        if pkt.len() < link_len + 1 {
            note(&mut s, "truncated link header".into());
            continue;
        }
        let ethertype = u16::from_be_bytes([pkt[link_len - 2], pkt[link_len - 1]]);
        let ip = &pkt[link_len..];
        let (proto, l4, src_lo, dst_lo, relay, desc) = match ethertype {
            0x0800 if ip.len() >= 20 => {
                let ihl = usize::from(ip[0] & 0x0f) * 4;
                let src = [ip[12], ip[13], ip[14], ip[15]];
                let dst = [ip[16], ip[17], ip[18], ip[19]];
                let relay = src == RELAY_IP || dst == RELAY_IP;
                (ip[9], ip.get(ihl..).unwrap_or(&[]), src[0] == 127, dst[0] == 127, relay, format!("{src:?}->{dst:?}"))
            }
            0x86dd if ip.len() >= 40 => {
                let lo = |a: &[u8]| a[..15].iter().all(|b| *b == 0) && a[15] == 1;
                (ip[6], &ip[40..], lo(&ip[8..24]), lo(&ip[24..40]), false, "ipv6".to_string())
            }
            other => {
                note(&mut s, format!("ethertype {other:#06x}"));
                continue;
            }
        };
        if proto != 6 || l4.len() < 14 || !src_lo || !dst_lo {
            note(&mut s, format!("protocol {proto} {desc}"));
            continue;
        }
        let sport = u16::from_be_bytes([l4[0], l4[1]]);
        let dport = u16::from_be_bytes([l4[2], l4[3]]);
        let flags = l4[13];
        if relay {
            s.relay_packets += 1;
            continue;
        }
        let fixture = [allowed, denied];
        if !fixture.contains(&sport) && !fixture.contains(&dport) {
            note(&mut s, format!("tcp {desc} port {sport}->{dport}"));
            continue;
        }
        s.fixture_tcp_packets += 1;
        let syn_only = flags & 0x02 != 0 && flags & 0x10 == 0;
        if syn_only && dport == allowed {
            s.syn_to_allowed += 1;
        }
        if syn_only && dport == denied {
            s.syn_to_denied += 1;
        }
    }
    Ok(s)
}

fn verify_capture_cmd(args: &[String]) -> i32 {
    let (Some(pcap), Some(report_path)) = (flag(args, "--pcap"), flag(args, "--report")) else {
        eprintln!("usage: s1-gate verify-capture --pcap FILE --report FILE");
        return 2;
    };
    // A gate run that crashed writes no report (the wrappers delete the old one
    // first), so there is nothing to verify and the gate is blocked.
    let Ok(raw) = std::fs::read_to_string(&report_path) else {
        eprintln!("no gate report at {report_path}: the gate run did not finish; gate status: blocked");
        return 3;
    };
    let mut report: Value = serde_json::from_str(&raw).expect("parse gate report");
    // The capture covers the run only if tcpdump was listening before it,
    // dropped nothing and stopped cleanly (gate audit: none of this was read).
    let coverage = flag(args, "--tcpdump-log").map(|p| capture_coverage(&std::fs::read_to_string(&p).unwrap_or_default()));
    let allowed = report["fixture"]["allowedPort"].as_u64().unwrap_or(0) as u16;
    let denied = report["fixture"]["deniedPort"].as_u64().unwrap_or(0) as u16;
    let probes = report["fixture"]["graderDeniedProbes"].as_u64().unwrap_or(0);
    let (pass, detail, summary) = match std::fs::read(&pcap).map_err(|e| e.to_string()).and_then(|b| summarize_pcap(&b, allowed, denied)) {
        Ok(s) => {
            // Every SYN to the denied port must be one of the grader's own probes, and
            // nothing in the namespace may be anything but fixture TCP on loopback.
            let pass = s.other_packets == 0 && s.syn_to_denied == probes && s.syn_to_allowed > 0;
            let detail = format!(
                "{} packets; {} non-fixture; {} SYN to the denied port (grader probes: {probes}); {} SYN to the allowed port; {} on the browser's hop to Schlub's relay",
                s.packets, s.other_packets, s.syn_to_denied, s.syn_to_allowed, s.relay_packets
            );
            (pass, detail, serde_json::to_value(&s).unwrap())
        }
        Err(e) => (false, format!("capture unreadable: {e}"), Value::Null),
    };
    let (pass, detail) = match coverage {
        Some(Err(why)) => (false, format!("{detail}; capture incomplete: {why}")),
        _ => (pass, detail),
    };
    let mut criteria: Vec<Criterion> = serde_json::from_value(report["criteria"].clone()).expect("criteria");
    for c in criteria.iter_mut().filter(|c| c.id == "capture_verified") {
        c.pass = pass;
        c.detail = detail.clone();
    }
    let st = status(&criteria);
    report["criteria"] = serde_json::to_value(&criteria).unwrap();
    report["capture"] = summary;
    report["status"] = json!(st);
    std::fs::write(&report_path, serde_json::to_string_pretty(&report).unwrap() + "\n").expect("write gate report");
    eprintln!("capture: {detail}");
    eprintln!("gate status: {st}");
    match st {
        "pass" => 0,
        "blocked" => 3,
        _ => 1,
    }
}

/// Whether tcpdump's log shows a complete capture: it started listening, the
/// kernel dropped no packets, and it exited 0 (the wrappers append
/// "tcpdump exit N" after waiting for it).
fn capture_coverage(log: &str) -> Result<(), String> {
    if !log.contains("listening on") {
        return Err("tcpdump never reported listening".into());
    }
    let dropped = log
        .lines()
        .find_map(|l| l.strip_suffix(" packets dropped by kernel").or_else(|| l.strip_suffix(" packet dropped by kernel")))
        .and_then(|n| n.trim().parse::<u64>().ok());
    match dropped {
        Some(0) => {}
        Some(n) => return Err(format!("the kernel dropped {n} packets")),
        None => return Err("tcpdump printed no drop count (it did not stop cleanly)".into()),
    }
    match log.lines().rev().find_map(|l| l.strip_prefix("tcpdump exit ")) {
        Some("0") => Ok(()),
        Some(n) => Err(format!("tcpdump exited {n}")),
        None => Err("tcpdump's exit status was not recorded".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pending_and_failed_checks_never_pass() {
        let ok = |id: &str| crit(id, true, "ok".into());
        let mut c = vec![ok("network_isolated"), ok("capture_verified"), ok("fresh_runs_30_of_30")];
        assert_eq!(status(&c), "pass");
        c.push(crit("workspace_tests", false, "not run: recorded by scripts/s1-gate.sh after this run".into()));
        assert_eq!(status(&c), "blocked", "tests that did not run block the gate");
        c.last_mut().unwrap().detail = "cargo test --workspace: 300 passed, 1 failed".into();
        assert_eq!(status(&c), "fail", "failing tests fail the gate");
    }

    #[test]
    fn capture_coverage_needs_a_clean_complete_capture() {
        let good = "tcpdump: listening on lo, link-type EN10MB (Ethernet), snapshot length 128 bytes\n3885 packets captured\n7904 packets received by filter\n0 packets dropped by kernel\ntcpdump exit 0\n";
        assert_eq!(capture_coverage(good), Ok(()));
        assert!(capture_coverage(&good.replace("listening on", "starting")).is_err());
        assert!(capture_coverage(&good.replace("0 packets dropped", "12 packets dropped")).is_err());
        assert!(capture_coverage(&good.replace("tcpdump exit 0", "tcpdump exit 1")).is_err());
        assert!(capture_coverage(good.trim_end_matches("tcpdump exit 0\n")).is_err());
        assert!(capture_coverage("tcpdump: listening on lo\n").is_err(), "no drop count: it never stopped cleanly");
    }

    #[test]
    fn nearest_rank_percentiles() {
        let s = stat((1..=30).map(f64::from).collect()).unwrap();
        assert_eq!((s.p50, s.p95, s.min, s.max), (15.0, 29.0, 1.0, 30.0));
        assert!(stat(vec![]).is_none());
    }

    #[test]
    fn status_never_passes_without_isolation_and_capture() {
        let mut c = vec![
            crit("fresh_runs_30_of_30", true, String::new()),
            crit("network_isolated", false, String::new()),
            crit("capture_verified", true, String::new()),
        ];
        assert_eq!(status(&c), "blocked");
        c[1].pass = true;
        assert_eq!(status(&c), "pass");
        c[2].pass = false;
        assert_eq!(status(&c), "blocked");
        c[0].pass = false;
        assert_eq!(status(&c), "fail");
    }

    fn pcap_with(packets: &[Vec<u8>]) -> Vec<u8> {
        let mut b = Vec::new();
        b.extend_from_slice(&0xa1b2c3d4u32.to_le_bytes());
        b.extend_from_slice(&[2, 0, 4, 0]);
        b.extend_from_slice(&[0; 8]);
        b.extend_from_slice(&65535u32.to_le_bytes());
        b.extend_from_slice(&1u32.to_le_bytes());
        for p in packets {
            b.extend_from_slice(&[0; 8]);
            b.extend_from_slice(&(p.len() as u32).to_le_bytes());
            b.extend_from_slice(&(p.len() as u32).to_le_bytes());
            b.extend_from_slice(p);
        }
        b
    }

    fn tcp4(src: [u8; 4], dst: [u8; 4], sport: u16, dport: u16, flags: u8) -> Vec<u8> {
        let mut p = vec![0u8; 12];
        p.extend_from_slice(&[0x08, 0x00]);
        let mut ip = vec![0x45, 0, 0, 40, 0, 0, 0, 0, 64, 6, 0, 0];
        ip.extend_from_slice(&src);
        ip.extend_from_slice(&dst);
        p.extend_from_slice(&ip);
        let mut tcp = vec![0u8; 20];
        tcp[0..2].copy_from_slice(&sport.to_be_bytes());
        tcp[2..4].copy_from_slice(&dport.to_be_bytes());
        tcp[13] = flags;
        p.extend_from_slice(&tcp);
        p
    }

    #[test]
    fn capture_classifies_fixture_and_foreign_traffic() {
        let lo = [127, 0, 0, 1];
        let b = pcap_with(&[
            tcp4(lo, lo, 40000, 8000, 0x02),
            tcp4(lo, lo, 8000, 40000, 0x12),
            tcp4(lo, lo, 40001, 9000, 0x02),
            tcp4(lo, lo, 40002, 53, 0x02),
            tcp4(lo, [192, 0, 2, 1], 40003, 8000, 0x02),
        ]);
        let s = summarize_pcap(&b, 8000, 9000).unwrap();
        assert_eq!((s.packets, s.fixture_tcp_packets, s.syn_to_allowed, s.syn_to_denied, s.other_packets), (5, 3, 1, 1, 2));
        // The browser's hop to Schlub's relay (any port) is its own class;
        // the relay's address is not a way around the denied-port count.
        let b =
            pcap_with(&[tcp4(lo, RELAY_IP, 40004, 41000, 0x02), tcp4(RELAY_IP, lo, 41000, 40004, 0x12), tcp4(lo, lo, 40005, 9000, 0x02)]);
        let s = summarize_pcap(&b, 8000, 9000).unwrap();
        assert_eq!((s.relay_packets, s.other_packets, s.syn_to_denied), (2, 0, 1));
    }
}

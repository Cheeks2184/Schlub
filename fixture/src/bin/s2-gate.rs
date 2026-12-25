//! S2 gate runner (test-only, never shipped).
//!
//! Runs the S1 task through every S2 interface — one-shot CLI, `schlub stdio`,
//! `schlub mcp` and the Rust client — N consecutive times each (default 10).
//! Every run is an independent lifetime (fresh controller process, fresh
//! browser) graded by the same black-box runner and external grader as the S1
//! gate: fixture ledger (exactly one write), final text, stdout cleanliness, no
//! surviving processes, no leftover temp entries, no listening sockets.
//!
//! ```text
//! s2-gate run --exe target/release/schlub --client target/release/examples/client_run
//!             --out evidence/s2 [--runs 10] [--engine BROWSER]
//! s2-gate record --report evidence/s2/gate.json --id ID --pass true|false --detail TEXT
//! ```
//!
//! The report has the same `fixture` and `criteria` shape as the S1 gate's, so
//! `s1-gate verify-capture` checks its packet capture. `scripts/s2-gate.sh` runs
//! everything inside a loopback-only network namespace and records the golden
//! replay, workspace tests and independent MCP clients with `record`. Without a
//! verified capture the gate is `blocked`, never `pass`.

use std::path::PathBuf;
use std::process::Command;
use std::time::Duration;

use schlub_fixture::grader::{self, Observed};
use schlub_fixture::procs;
use schlub_fixture::runner::{self, Disturbance, JobInput, RunSpec, Transport, fixture_job};
use schlub_fixture::{Fixture, Variant};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

const CITY: &str = "Lisbon";

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let code = match args.first().map(String::as_str) {
        Some("run") => run_cmd(&args[1..]),
        Some("record") => record_cmd(&args[1..]),
        _ => {
            eprintln!("usage: s2-gate run --exe PATH --client PATH --out DIR [--runs N] [--engine BROWSER]");
            eprintln!("       s2-gate record --report FILE --id ID --pass true|false --detail TEXT");
            2
        }
    };
    std::process::exit(code);
}

fn flag(args: &[String], name: &str) -> Option<String> {
    args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned()
}

#[derive(Debug, Clone, Serialize)]
struct Stat {
    n: usize,
    p50: f64,
    p95: f64,
    min: f64,
    max: f64,
}

/// Nearest-rank percentiles, as in the S1 gate.
fn stat(mut xs: Vec<f64>) -> Option<Stat> {
    if xs.is_empty() {
        return None;
    }
    xs.sort_by(|a, b| a.total_cmp(b));
    let rank = |p: f64| xs[((p * xs.len() as f64).ceil() as usize).clamp(1, xs.len()) - 1];
    Some(Stat { n: xs.len(), p50: rank(0.50), p95: rank(0.95), min: xs[0], max: xs[xs.len() - 1] })
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct Run {
    adapter: &'static str,
    index: usize,
    pass: bool,
    failures: Vec<String>,
    exit_code: Option<i32>,
    wall_ms: f64,
    launch_ms: Option<f64>,
    steps_ms: Option<f64>,
    stderr_bytes: usize,
    peak_tree_pss_kib: u64,
    peak_controller_pss_kib: u64,
    processes_seen: usize,
    surviving_processes: usize,
    leftover_temp_entries: usize,
    unexpected_listeners: usize,
    writes: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Criterion {
    id: String,
    pass: bool,
    detail: String,
}

fn crit(id: &str, pass: bool, detail: String) -> Criterion {
    Criterion { id: id.into(), pass, detail }
}

/// Same rule as the S1 gate: a failure anywhere is `fail`; otherwise anything
/// not yet observed (isolation, capture, externally recorded checks) is `blocked`.
fn status(criteria: &[Criterion]) -> &'static str {
    let pending = |c: &Criterion| c.detail.starts_with("not run");
    if criteria.iter().any(|c| !c.pass && !pending(c) && c.id != "network_isolated" && c.id != "capture_verified") {
        "fail"
    } else if criteria.iter().any(|c| !c.pass) {
        "blocked"
    } else {
        "pass"
    }
}

/// Externally recorded criteria, filled in by `record` from scripts/s2-gate.sh.
const RECORDED: [&str; 3] = ["golden_replay", "workspace_tests", "independent_mcp_clients"];

fn doctor(exe: &PathBuf, engine: Option<&str>) -> Value {
    let mut cmd = Command::new(exe);
    cmd.args(["doctor", "--json", "--no-launch"]);
    if let Some(e) = engine {
        cmd.args(["--engine", e]);
    }
    // Doctor is operator-facing and names local paths (the font cache under
    // $HOME). The report is committed evidence, so the home directory is
    // replaced with `~` before it is parsed.
    let Ok(o) = cmd.output() else { return Value::Null };
    let mut text = String::from_utf8_lossy(&o.stdout).into_owned();
    if let Some(home) = std::env::var_os("HOME").and_then(|h| h.into_string().ok()).filter(|h| h.len() > 1) {
        text = text.replace(&home, "~");
    }
    serde_json::from_str(&text).unwrap_or(Value::Null)
}

fn run_cmd(args: &[String]) -> i32 {
    let exe = PathBuf::from(flag(args, "--exe").unwrap_or_else(|| "target/release/schlub".into()));
    let client = PathBuf::from(flag(args, "--client").unwrap_or_else(|| "target/release/examples/client_run".into()));
    let out = PathBuf::from(flag(args, "--out").unwrap_or_else(|| "evidence/s2".into()));
    let runs: usize = flag(args, "--runs").and_then(|s| s.parse().ok()).unwrap_or(10);
    let engine = flag(args, "--engine");
    for p in [&exe, &client] {
        if !p.is_file() {
            eprintln!("s2-gate: {} is not a file; see scripts/s2-gate.sh for the build commands", p.display());
            return 2;
        }
    }
    std::fs::create_dir_all(out.join("raw")).expect("create output directory");
    let boundary = procs::net_boundary();
    eprintln!("network boundary: {}", serde_json::to_string(&boundary).unwrap());
    let doctor = doctor(&exe, engine.as_deref());

    let transports = [Transport::Cli, Transport::Stdio, Transport::Mcp, Transport::Client(client.clone())];
    let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().expect("runtime");
    let (records, ports, probes) = rt.block_on(async {
        let fx = Fixture::start().await.expect("start fixture");
        let mut probes = 0u32;
        let mut records = Vec::new();
        for t in &transports {
            for i in 0..runs {
                // Prove the denied listener answers the grader before each run, so
                // "zero denied arrivals" means something.
                probes += 1;
                let probe_ok = fx.probe_denied_listener().await.unwrap_or(false);
                fx.reset();
                let spec = RunSpec {
                    exe: exe.clone(),
                    transport: t.clone(),
                    allow: vec![fx.allowed_origin()],
                    engine: engine.as_ref().map(PathBuf::from),
                    job: JobInput::Json(fixture_job(&format!("{}-{i}", t.name()), &fx.form_url(Variant::Default), CITY)),
                    disturbance: Disturbance::None,
                    sample_memory: true,
                    hard_timeout: Duration::from_secs(90),
                };
                let o = runner::run(&fx, spec).await;
                let st = fx.snapshot();
                let obs = Observed {
                    result: &o.result,
                    state: &st,
                    surviving_processes: o.surviving_processes,
                    leftover_temp_entries: o.leftover_temp_entries,
                    unexpected_listeners: o.unexpected_listeners,
                };
                let mut g = grader::grade_success(&obs, CITY);
                if !o.stdout_clean {
                    g.failures.push("stdout was not exactly the one expected message".into());
                }
                if o.stderr_bytes > 0 {
                    g.failures.push(format!("{} bytes on stderr", o.stderr_bytes));
                }
                if o.hard_timeout_hit {
                    g.failures.push("hit the runner's hard timeout".into());
                }
                if !probe_ok {
                    g.failures.push("the denied listener did not answer the grader's probe".into());
                }
                let rec = Run {
                    adapter: t.name(),
                    index: i,
                    pass: g.failures.is_empty(),
                    failures: g.failures,
                    exit_code: o.exit_code,
                    wall_ms: o.wall_ms,
                    launch_ms: o.result.pointer("/timings/launchMs").and_then(Value::as_f64),
                    steps_ms: o.result.pointer("/timings/stepsMs").and_then(Value::as_f64),
                    stderr_bytes: o.stderr_bytes,
                    peak_tree_pss_kib: o.peak_tree_pss_kib,
                    peak_controller_pss_kib: o.peak_controller_pss_kib,
                    processes_seen: o.processes_seen,
                    surviving_processes: o.surviving_processes,
                    leftover_temp_entries: o.leftover_temp_entries,
                    unexpected_listeners: o.unexpected_listeners,
                    writes: st.writes.clone(),
                };
                eprintln!(
                    "[{}] run {:>2}: {} wall {:.0} ms, tree PSS {} MiB{}",
                    rec.adapter,
                    i + 1,
                    if rec.pass { "pass" } else { "FAIL" },
                    rec.wall_ms,
                    rec.peak_tree_pss_kib / 1024,
                    if rec.pass { String::new() } else { format!(" {:?}", rec.failures) }
                );
                records.push(rec);
            }
        }
        (records, (fx.allowed_port(), fx.denied_port()), probes)
    });

    let mut lines = String::new();
    for r in &records {
        lines.push_str(&serde_json::to_string(r).unwrap());
        lines.push('\n');
    }
    std::fs::write(out.join("runs.jsonl"), lines).expect("write runs");

    let mut adapters = serde_json::Map::new();
    let mut criteria = Vec::new();
    for t in &transports {
        let rs: Vec<&Run> = records.iter().filter(|r| r.adapter == t.name()).collect();
        let passed = rs.iter().filter(|r| r.pass).count();
        // "Consecutive": the longest unbroken run of passes must cover them all.
        let consecutive = rs.iter().take_while(|r| r.pass).count();
        let col = |f: &dyn Fn(&Run) -> Option<f64>| stat(rs.iter().filter_map(|r| f(r)).collect());
        adapters.insert(
            t.name().into(),
            json!({
                "runs": rs.len(), "passed": passed, "consecutivePasses": consecutive,
                "survivingProcesses": rs.iter().map(|r| r.surviving_processes).sum::<usize>(),
                "leftoverTempEntries": rs.iter().map(|r| r.leftover_temp_entries).sum::<usize>(),
                "ms": {"wall": col(&|r| Some(r.wall_ms)), "launch": col(&|r| r.launch_ms), "steps": col(&|r| r.steps_ms)},
                "kib": {"peakTreePss": col(&|r| Some(r.peak_tree_pss_kib as f64)),
                        "peakControllerPss": col(&|r| Some(r.peak_controller_pss_kib as f64))},
                "processesSeen": col(&|r| Some(r.processes_seen as f64)),
            }),
        );
        criteria.push(crit(
            &format!("adapter_{}", t.name()),
            consecutive == runs && runs >= 10,
            format!("{consecutive} consecutive of {runs} independent runs passed (gate requires 10 of 10)"),
        ));
    }
    let isolated = boundary.isolated;
    criteria.push(crit("network_isolated", isolated, serde_json::to_string(&boundary).unwrap()));
    criteria.push(crit("capture_verified", false, "not run: needs `s1-gate verify-capture` on the namespace capture".into()));
    for id in RECORDED {
        criteria.push(crit(id, false, "not run: recorded by scripts/s2-gate.sh".into()));
    }
    let st = status(&criteria);
    let report = json!({
        "gate": "S2",
        "status": st,
        "schlub": Command::new(&exe).arg("--version").output().ok().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()),
        "doctor": doctor,
        "host": {
            "kernel": std::fs::read_to_string("/proc/sys/kernel/osrelease").ok().map(|s| s.trim().to_string()),
            "os": std::fs::read_to_string("/etc/os-release").ok().and_then(|r| r.lines().find_map(|l| l.strip_prefix("PRETTY_NAME=")).map(|v| v.trim_matches('"').to_string())),
        },
        "fixture": {"allowedPort": ports.0, "deniedPort": ports.1, "graderDeniedProbes": probes},
        "runsPerAdapter": runs,
        "adapters": adapters,
        "criteria": criteria,
    });
    std::fs::write(out.join("gate.json"), serde_json::to_string_pretty(&report).unwrap() + "\n").expect("write gate report");
    eprintln!("gate status (before capture and recorded checks): {st}");
    if st == "fail" { 1 } else { 0 }
}

fn record_cmd(args: &[String]) -> i32 {
    let (Some(path), Some(id), Some(pass)) = (flag(args, "--report"), flag(args, "--id"), flag(args, "--pass")) else {
        eprintln!("usage: s2-gate record --report FILE --id ID --pass true|false --detail TEXT");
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
        None => criteria.push(crit(&id, pass == "true", detail)),
    }
    report["status"] = json!(status(&criteria));
    report["criteria"] = serde_json::to_value(&criteria).unwrap();
    std::fs::write(&path, serde_json::to_string_pretty(&report).unwrap() + "\n").expect("write report");
    0
}

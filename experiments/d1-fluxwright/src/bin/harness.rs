//! D1 spike harness: runs `d1-run` once per fresh browser against the S1 fixture.
//!
//! Evidence only, never shipped. For each run it:
//!   1. resets the fixture ledger (`POST /reset`);
//!   2. spawns `d1-run` and samples the process-tree PSS every ~40 ms (the run process plus all
//!      descendants, summed from /proc/<pid>/smaps_rollup);
//!   3. waits for it (hard cap, then SIGKILL);
//!   4. reads the ledger (`GET /state`) and asserts `writes == ["Leeds"]`;
//!   5. looks for survivors: any process whose command line names this run's profile prefix
//!      `fluxwright-<d1-run pid>-`. Survivors are recorded, then killed so later runs stay clean.
//!
//! Failures are recorded and counted, never dropped. Warmups are run and checked the same way
//! but excluded from the statistics.
//!
//! Usage: harness [--warmups 5] [--runs 30] [--fixture <path>] [--out <dir>]
//! Outputs: <out>/results.json (all runs + summary) and <out>/raw/ (runs.jsonl, per-run
//! stdout/stderr, harness.log).

use std::collections::{BTreeMap, HashMap, VecDeque};
use std::fs::{self, File};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use serde_json::{json, Value};

const CHROME: &str = "/opt/google/chrome/chrome";
/// Interval between PSS samples. Each sample reads /proc for every process on the host, so the
/// achieved interval is recorded per run as `pss_interval_ms_actual`.
const PSS_INTERVAL: Duration = Duration::from_millis(40);
/// A run that has not exited by now is killed. d1-run's own steps time out well before this.
const RUN_HARD_CAP: Duration = Duration::from_secs(90);
/// How long to wait for a run's processes to vanish after d1-run exits, before harness cleanup.
const SURVIVOR_GRACE: Duration = Duration::from_secs(5);
/// Phases reported in the summary, in task order, plus the totals.
const PHASES: [&str; 9] = ["launch", "page", "navigate", "read_text", "fill", "click", "wait_saved", "close", "reap"];

struct Args {
    warmups: usize,
    runs: usize,
    fixture: PathBuf,
    out: PathBuf,
}

fn main() {
    let args = parse_args();
    let raw = args.out.join("raw");
    let runs_dir = raw.join("runs");
    fs::create_dir_all(&runs_dir).expect("create raw/runs");
    let mut log = File::create(raw.join("harness.log")).expect("create harness.log");
    let d1_run = std::env::current_exe()
        .expect("current exe")
        .parent()
        .expect("exe dir")
        .join("d1-run");

    let (mut fixture, allowed, admin) = start_fixture(&args.fixture);
    say(&mut log, &format!("fixture allowed={allowed} admin={admin}"));
    let chrome_version = Command::new(CHROME)
        .arg("--version")
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_else(|e| format!("error: {e}"));
    let kernel = fs::read_to_string("/proc/sys/kernel/osrelease").unwrap_or_default().trim().to_string();
    let cores = thread::available_parallelism().map(|n| n.get()).unwrap_or(0);

    let total = args.warmups + args.runs;
    let mut runs: Vec<Value> = Vec::with_capacity(total);
    for i in 0..total {
        let measured = i >= args.warmups;
        let phase = if measured { "measured" } else { "warmup" };
        let number = if measured { i - args.warmups + 1 } else { i + 1 };
        let label = format!("{phase}-{number:02}");
        let run = one_run(&d1_run, &allowed, &admin, &runs_dir, &label, measured, number);
        say(
            &mut log,
            &format!(
                "{label}: ok={} writes_ok={} survivors={} total_ms={:.1} pss_peak_mb={:.1} err={}",
                run["ok"], run["writes_ok"], run["harness_survivors"].as_array().map_or(0, |a| a.len()),
                run["total_ms"].as_f64().unwrap_or(f64::NAN),
                run["pss_peak_kb"].as_f64().unwrap_or(0.0) / 1024.0,
                run["err"].as_str().unwrap_or("-"),
            ),
        );
        runs.push(run);
    }

    let _ = fixture.kill();
    let _ = fixture.wait();

    let summary = summarize(&runs);
    let results = json!({
        "spike": "D1 fluxwright-cdp pipe transport on the S1 fixture task (evidence only, not shipped)",
        "environment": {
            "kernel": kernel,
            "logical_cores": cores,
            "chrome_binary": CHROME,
            "chrome_version": chrome_version,
            "fixture_binary": args.fixture.display().to_string(),
            "fixture_allowed_origin": allowed,
        },
        "config": {
            "warmups": args.warmups,
            "measured_runs": args.runs,
            "step_timeout_ms": 10000,
            "pss_interval_ms_target": PSS_INTERVAL.as_millis(),
            "run_hard_cap_ms": RUN_HARD_CAP.as_millis(),
            "survivor_grace_ms": SURVIVOR_GRACE.as_millis(),
            "chrome_flags": "fluxwright defaults; sandbox on; no --no-sandbox; executable pinned",
        },
        "summary": summary,
        "runs": runs,
    });
    fs::write(args.out.join("results.json"), serde_json::to_string_pretty(&results).unwrap() + "\n")
        .expect("write results.json");
    let mut jsonl = File::create(raw.join("runs.jsonl")).expect("create runs.jsonl");
    for run in results["runs"].as_array().unwrap() {
        writeln!(jsonl, "{run}").expect("write runs.jsonl");
    }
    say(&mut log, "wrote results.json and raw/runs.jsonl");
}

/// One fresh browser: reset, run d1-run under PSS sampling, check ledger and survivors.
fn one_run(
    d1_run: &Path,
    allowed: &str,
    admin: &str,
    runs_dir: &Path,
    label: &str,
    measured: bool,
    number: usize,
) -> Value {
    let reset_ok = http(admin, "POST", "/reset").is_ok();
    let stdout_path = runs_dir.join(format!("{label}.stdout"));
    let stderr_path = runs_dir.join(format!("{label}.stderr"));
    let stdout = File::create(&stdout_path).expect("stdout file");
    let stderr = File::create(&stderr_path).expect("stderr file");

    let started = Instant::now();
    let mut child: Child = Command::new(d1_run)
        .arg("--allowed")
        .arg(allowed)
        .stdin(Stdio::null())
        .stdout(stdout)
        .stderr(stderr)
        .spawn()
        .expect("spawn d1-run");
    let pid = child.id();
    let stop = Arc::new(AtomicBool::new(false));
    let sampler = spawn_sampler(pid, stop.clone());

    let exit = wait_capped(&mut child, RUN_HARD_CAP);
    let wall_ms = started.elapsed().as_secs_f64() * 1000.0;
    stop.store(true, Ordering::Relaxed);
    let pss = sampler.join().expect("sampler thread");

    // The run's stdout holds exactly one JSON line when d1-run got to the end.
    let out_text = fs::read_to_string(&stdout_path).unwrap_or_default();
    let parsed = out_text.lines().rev().find(|l| !l.trim().is_empty()).and_then(|l| serde_json::from_str::<Value>(l).ok());
    let mut run = match parsed {
        Some(Value::Object(map)) => Value::Object(map),
        _ => json!({
            "ok": false,
            "err": "d1-run produced no result line",
            "failed_step": "harness",
            "phases_ms": {},
        }),
    };

    // Ledger: the grader trusts only the server-side writes.
    let (state, ledger_err) = match http(admin, "GET", "/state").and_then(|b| {
        serde_json::from_str::<Value>(&b).map_err(|e| e.to_string())
    }) {
        Ok(state) => (state, None),
        Err(e) => (Value::Null, Some(e)),
    };
    let writes: Vec<String> = state["writes"]
        .as_array()
        .map(|a| a.iter().filter_map(|w| w.as_str().map(String::from)).collect())
        .unwrap_or_default();
    let denied_arrivals = state["denied_arrivals"].as_u64();
    let writes_ok = writes == ["Leeds"];

    // Survivors by the fluxwright profile prefix of this d1-run process. Polled for a grace
    // period (SIGKILL'd Chrome processes exit within moments), then killed and recorded.
    let prefix = format!("fluxwright-{pid}-");
    let survivors = poll_survivors(&prefix, SURVIVOR_GRACE);
    let survivor_list: Vec<Value> = survivors.iter().map(|(p, cmd)| json!({"pid": p, "cmd": cmd})).collect();
    for (p, _) in &survivors {
        let _ = Command::new("kill").arg("-9").arg(p.to_string()).status();
    }

    let ok = run["ok"].as_bool().unwrap_or(false);
    let tree_gone = run["tree_gone"].as_bool().unwrap_or(false);
    let pass = ok && writes_ok && survivors.is_empty() && tree_gone && ledger_err.is_none() && reset_ok;

    if let Value::Object(map) = &mut run {
        map.insert("label".into(), json!(label));
        map.insert("measured".into(), json!(measured));
        map.insert("number".into(), json!(number));
        map.insert("pass".into(), json!(pass));
        map.insert("reset_ok".into(), json!(reset_ok));
        map.insert("writes".into(), json!(writes));
        map.insert("writes_ok".into(), json!(writes_ok));
        map.insert("ledger_err".into(), json!(ledger_err));
        map.insert("denied_arrivals".into(), json!(denied_arrivals));
        // Request paths and raw connection count seen by the allowed origin during this run. Used to
        // tell a repeated POST on a new connection from a repeated click (see RESULTS.md).
        map.insert("allowed_paths".into(), state["allowed_paths"].clone());
        map.insert("allowed_accepts".into(), state["allowed_accepts"].clone());
        map.insert("harness_survivors".into(), json!(survivor_list));
        map.insert("exit_status".into(), json!(exit_string(exit)));
        map.insert("hard_cap_hit".into(), json!(exit.is_none()));
        map.insert("wall_ms".into(), json!(wall_ms));
        map.insert("pss_peak_kb".into(), json!(pss.peak_kb));
        map.insert("pss_peak_procs".into(), json!(pss.peak_procs));
        map.insert("pss_samples".into(), json!(pss.samples));
        map.insert(
            "pss_interval_ms_actual".into(),
            json!(if pss.samples > 1 { pss.elapsed_ms / pss.samples as f64 } else { 0.0 }),
        );
    }
    run
}

/// Peak and sample count for the PSS sampler thread.
struct PssSummary {
    peak_kb: u64,
    peak_procs: usize,
    samples: u64,
    elapsed_ms: f64,
}

/// Samples the summed PSS of `root` and its descendants every PSS_INTERVAL until `stop` is set.
/// The peak is the maximum of the per-sample sums; processes are read one at a time, so a sample
/// is a close approximation of the instantaneous tree total, not an atomic snapshot.
fn spawn_sampler(root: u32, stop: Arc<AtomicBool>) -> JoinHandle<PssSummary> {
    thread::spawn(move || {
        let mut peak_kb = 0u64;
        let mut peak_procs = 0usize;
        let mut samples = 0u64;
        let started = Instant::now();
        while !stop.load(Ordering::Relaxed) {
            let tick = Instant::now();
            let pids = tree_pids(root);
            let total: u64 = pids.iter().filter_map(|p| pss_kb(*p)).sum();
            peak_kb = peak_kb.max(total);
            peak_procs = peak_procs.max(pids.len());
            samples += 1;
            let spent = tick.elapsed();
            if spent < PSS_INTERVAL {
                thread::sleep(PSS_INTERVAL - spent);
            }
        }
        PssSummary { peak_kb, peak_procs, samples, elapsed_ms: started.elapsed().as_secs_f64() * 1000.0 }
    })
}

/// `root` plus every descendant by parent pid, read from /proc.
fn tree_pids(root: u32) -> Vec<u32> {
    let mut children: HashMap<u32, Vec<u32>> = HashMap::new();
    for pid in all_pids() {
        if let Some(ppid) = proc_ppid(pid) {
            children.entry(ppid).or_default().push(pid);
        }
    }
    let mut out = vec![root];
    let mut queue = VecDeque::from([root]);
    while let Some(p) = queue.pop_front() {
        if let Some(kids) = children.get(&p) {
            for &k in kids {
                out.push(k);
                queue.push_back(k);
            }
        }
    }
    out
}

/// `Pss:` from /proc/<pid>/smaps_rollup, in kB. None if the process has gone or is unreadable.
fn pss_kb(pid: u32) -> Option<u64> {
    let text = fs::read_to_string(format!("/proc/{pid}/smaps_rollup")).ok()?;
    text.lines()
        .find(|l| l.starts_with("Pss:"))
        .and_then(|l| l.split_whitespace().nth(1))
        .and_then(|v| v.parse().ok())
}

fn proc_ppid(pid: u32) -> Option<u32> {
    let s = fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    let close = s.rfind(')')?;
    s[close + 2..].split_whitespace().nth(1)?.parse().ok()
}

fn all_pids() -> Vec<u32> {
    fs::read_dir("/proc")
        .map(|dir| dir.filter_map(|e| e.ok()?.file_name().to_str()?.parse().ok()).collect())
        .unwrap_or_default()
}

/// Processes whose command line contains `prefix`, polled until none remain or `grace` passes.
/// Zombies are ignored. Returns (pid, command line) pairs.
fn poll_survivors(prefix: &str, grace: Duration) -> Vec<(u32, String)> {
    let deadline = Instant::now() + grace;
    loop {
        let found = named_processes(prefix);
        if found.is_empty() || Instant::now() >= deadline {
            return found;
        }
        thread::sleep(Duration::from_millis(50));
    }
}

fn named_processes(prefix: &str) -> Vec<(u32, String)> {
    let me = std::process::id();
    let mut out = Vec::new();
    for pid in all_pids() {
        if pid == me {
            continue;
        }
        let Ok(stat) = fs::read_to_string(format!("/proc/{pid}/stat")) else { continue };
        let state = stat.rfind(')').and_then(|c| stat[c + 2..].chars().next()).unwrap_or('?');
        if state == 'Z' {
            continue;
        }
        let cmd = fs::read(format!("/proc/{pid}/cmdline")).unwrap_or_default();
        let cmd = String::from_utf8_lossy(&cmd).replace('\0', " ");
        if cmd.contains(prefix) {
            out.push((pid, cmd.trim().to_string()));
        }
    }
    out
}

/// Waits for `child` up to `cap`. On timeout it is killed and None is returned.
fn wait_capped(child: &mut Child, cap: Duration) -> Option<ExitStatus> {
    let deadline = Instant::now() + cap;
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return Some(status),
            Ok(None) if Instant::now() < deadline => thread::sleep(Duration::from_millis(50)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    }
}

fn exit_string(status: Option<ExitStatus>) -> String {
    match status {
        None => "killed at hard cap".into(),
        Some(s) => s.code().map_or_else(|| "signal".into(), |c| c.to_string()),
    }
}

/// Starts the fixture, reads its one-line JSON header and returns (child, allowed, admin).
fn start_fixture(bin: &Path) -> (Child, String, String) {
    let mut child = Command::new(bin)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .spawn()
        .unwrap_or_else(|e| panic!("spawn fixture {}: {e}", bin.display()));
    let mut line = String::new();
    BufReader::new(child.stdout.as_mut().expect("fixture stdout"))
        .read_line(&mut line)
        .expect("fixture header");
    let header: Value = serde_json::from_str(&line).expect("fixture header JSON");
    let allowed = header["allowed"].as_str().expect("allowed origin").to_string();
    let admin = header["admin"].as_str().expect("admin origin").to_string();
    assert!(allowed.starts_with("http://127.0.0.1:") && admin.starts_with("http://127.0.0.1:"),
        "fixture must bind loopback only");
    (child, allowed, admin)
}

/// Minimal HTTP/1.1 client for the loopback admin listener. Returns the response body.
fn http(admin: &str, method: &str, path: &str) -> Result<String, String> {
    let addr = admin.strip_prefix("http://").ok_or("admin origin is not http")?;
    let mut stream = TcpStream::connect(addr).map_err(|e| e.to_string())?;
    stream.set_read_timeout(Some(Duration::from_secs(5))).map_err(|e| e.to_string())?;
    // One write_all, not write!: an unbuffered TcpStream sends each format piece as its own
    // segment, and the fixture's single read can then see a partial request and reset the socket.
    let request = format!("{method} {path} HTTP/1.1\r\nHost: {addr}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
    stream.write_all(request.as_bytes()).map_err(|e| e.to_string())?;
    let mut response = String::new();
    stream.read_to_string(&mut response).map_err(|e| e.to_string())?;
    response
        .split_once("\r\n\r\n")
        .map(|(_, body)| body.to_string())
        .ok_or_else(|| "malformed admin response".to_string())
}

fn say(log: &mut File, line: &str) {
    eprintln!("{line}");
    let _ = writeln!(log, "{line}");
}

/// Nearest-rank percentile over a sorted slice.
fn percentile(sorted: &[f64], p: f64) -> f64 {
    let rank = (p * sorted.len() as f64).ceil() as usize;
    sorted[rank.clamp(1, sorted.len()) - 1]
}

/// Summary over measured runs. Phase statistics use only runs where that phase completed, and
/// report the count; failures are listed, not removed.
fn summarize(runs: &[Value]) -> Value {
    let measured: Vec<&Value> = runs.iter().filter(|r| r["measured"].as_bool() == Some(true)).collect();
    let passed = measured.iter().filter(|r| r["pass"].as_bool() == Some(true)).count();
    let failures: Vec<Value> = measured
        .iter()
        .filter(|r| r["pass"].as_bool() != Some(true))
        .map(|r| {
            json!({
                "label": r["label"],
                "failed_step": r["failed_step"],
                "err": r["err"],
                "writes": r["writes"],
                "writes_ok": r["writes_ok"],
                "tree_gone": r["tree_gone"],
                "harness_survivors": r["harness_survivors"].as_array().map_or(0, |a| a.len()),
                "exit_status": r["exit_status"],
            })
        })
        .collect();

    let mut phase_stats = BTreeMap::new();
    let mut keys: Vec<String> = PHASES.iter().map(|p| format!("{p}_ms")).collect();
    keys.push("total_ms".into());
    for key in keys {
        let mut values: Vec<f64> = measured
            .iter()
            .filter_map(|r| {
                if key == "total_ms" {
                    r["total_ms"].as_f64()
                } else {
                    r["phases_ms"][&key].as_f64()
                }
            })
            .collect();
        values.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let stats = if values.is_empty() {
            json!({"n": 0})
        } else {
            json!({
                "n": values.len(),
                "p50": percentile(&values, 0.50),
                "p95": percentile(&values, 0.95),
                "min": values[0],
                "max": values[values.len() - 1],
            })
        };
        phase_stats.insert(key, stats);
    }

    let mut pss_mb: Vec<f64> = measured.iter().filter_map(|r| r["pss_peak_kb"].as_f64()).map(|kb| kb / 1024.0).collect();
    pss_mb.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let pss = if pss_mb.is_empty() {
        json!({"n": 0})
    } else {
        json!({
            "n": pss_mb.len(),
            "p50": percentile(&pss_mb, 0.50),
            "p95": percentile(&pss_mb, 0.95),
            "min": pss_mb[0],
            "max": pss_mb[pss_mb.len() - 1],
        })
    };

    json!({
        "measured_runs": measured.len(),
        "passed": passed,
        "failed": measured.len() - passed,
        "failures": failures,
        "phase_ms": phase_stats,
        "pss_peak_mb": pss,
        "warmup_runs": runs.len() - measured.len(),
        "warmup_passed": runs.iter().filter(|r| r["measured"].as_bool() == Some(false) && r["pass"].as_bool() == Some(true)).count(),
    })
}

fn parse_args() -> Args {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut args = Args {
        warmups: 5,
        runs: 30,
        fixture: manifest.join("../../target/release/schlub-fixture"),
        out: manifest.to_path_buf(),
    };
    let mut it = std::env::args().skip(1);
    while let Some(flag) = it.next() {
        let value = it.next().unwrap_or_else(|| panic!("{flag} needs a value"));
        match flag.as_str() {
            "--warmups" => args.warmups = value.parse().expect("--warmups N"),
            "--runs" => args.runs = value.parse().expect("--runs N"),
            "--fixture" => args.fixture = PathBuf::from(value),
            "--out" => args.out = PathBuf::from(value),
            other => panic!("unknown flag {other}"),
        }
    }
    args
}

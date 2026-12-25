//! S3 gate runner (test-only, never shipped).
//!
//! Drives `schlub stdio` with its own minimal JSON-RPC client (independent of
//! the product's Rust client) against the S3 dynamic fixture pack
//! (docs/fixtures-s3.md) and grades every effect from the fixture's server-side
//! ledger. The criteria are the S3 gate in docs/roadmap.md:
//!
//! * `workflows_10x` — every mandatory dynamic workflow passes ten seeded
//!   repetitions (seeds 1..=10);
//! * `mutation_100` — a 100-seed mutation run (recycling, inserts, removals,
//!   reorders and scrolling under the controller) produces zero wrong-node
//!   actions;
//! * `delta_exact` — every complete delta reconstructs the filtered view
//!   exactly, checked against the stored revision and against a fresh full read
//!   of a static page, with an oracle written from the documented semantics;
//! * `stale_explicit` — every stale base, stale ref and missing scope fails with
//!   an explicit error and no page effect;
//! * `conditional_one_request` — the conditional three-step task is one caller
//!   request with at most one intended write, across seeds that exercise every
//!   branch;
//! * `observation_cost_reported` — observation bytes and estimated tokens per
//!   workflow are in the report.
//!
//! ```text
//! s3-gate run --exe target/release/schlub --out evidence/s3 [--seeds 100] [--reps 10] [--engine BROWSER] [--only NAME,...]
//! ```
//!
//! Token figures are estimates (`ceil(bytes / 4)`), labelled as such; the
//! model-driven benchmark (bench/) reports real model usage separately.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::{Duration, Instant};

use schlub_fixture::Fixture;
use schlub_fixture::s3::S3Entry;
use serde::Serialize;
use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader, Lines};
use tokio::process::{Child, ChildStdin, ChildStdout, Command};

fn flag(args: &[String], name: &str) -> Option<String> {
    args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned()
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let code = match args.first().map(String::as_str) {
        Some("run") => run_cmd(&args[1..]),
        Some("record") => record_cmd(&args[1..]),
        _ => {
            eprintln!("usage: s3-gate run --exe PATH --out DIR [--seeds 100] [--reps 10] [--engine BROWSER] [--only NAME,...]");
            eprintln!("       s3-gate record --report FILE --id ID --pass true|false --detail TEXT");
            2
        }
    };
    std::process::exit(code);
}

/// Add or replace one criterion in an existing report (used by
/// scripts/s3-gate.sh for checks run outside this binary, such as the test
/// suites), recomputing the overall status.
/// Overall status, the same rule as the S1 and S2 gates: a check that ran and
/// failed is `fail`; a check still "not run" (the test suites, which
/// scripts/s3-gate.sh records after this binary) is `blocked`, never `pass`
/// (gate audit, 2026-12-25: with TESTS=0 the gate used to pass). A run limited
/// by `--only` checks a subset, so it is `partial` at best.
fn status(criteria: &[Value], partial: bool) -> &'static str {
    let pending = |c: &Value| c["detail"].as_str().is_some_and(|d| d.starts_with("not run"));
    if criteria.iter().any(|c| c["pass"] != true && !pending(c)) {
        "fail"
    } else if criteria.iter().any(|c| c["pass"] != true) {
        "blocked"
    } else if partial {
        "partial"
    } else {
        "pass"
    }
}

fn record_cmd(args: &[String]) -> i32 {
    let (Some(path), Some(id), Some(pass)) = (flag(args, "--report"), flag(args, "--id"), flag(args, "--pass")) else {
        eprintln!("usage: s3-gate record --report FILE --id ID --pass true|false --detail TEXT");
        return 2;
    };
    let detail = flag(args, "--detail").unwrap_or_default();
    let Ok(text) = std::fs::read_to_string(&path) else {
        eprintln!("no report at {path}");
        return 2;
    };
    let mut report: Value = serde_json::from_str(&text).expect("parse report");
    let mut criteria: Vec<Value> = report["criteria"].as_array().cloned().unwrap_or_default();
    let entry = json!({"id": id, "pass": pass == "true", "detail": detail});
    match criteria.iter_mut().find(|c| c["id"] == id.as_str()) {
        Some(c) => *c = entry,
        None => criteria.push(entry),
    }
    let partial = report["status"] == "partial";
    report["status"] = json!(status(&criteria, partial));
    report["criteria"] = json!(criteria);
    std::fs::write(&path, serde_json::to_string_pretty(&report).unwrap() + "\n").expect("write report");
    0
}

// ---------------------------------------------------------------------------
// Minimal stdio client with per-call accounting

/// Bytes and calls charged to the current measurement window.
#[derive(Debug, Default, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct Cost {
    calls: u64,
    request_bytes: u64,
    response_bytes: u64,
    /// Response bytes of `observe`, `extract` and `events` (the reading side).
    observation_bytes: u64,
}

struct Session {
    child: Child,
    stdin: ChildStdin,
    lines: Lines<BufReader<ChildStdout>>,
    next: u64,
    cost: Cost,
}

impl Session {
    async fn start(exe: &Path, origin: &str, engine: Option<&str>) -> Session {
        let mut cmd = Command::new(exe);
        cmd.arg("stdio").arg("--allow-origin").arg(origin);
        if let Some(e) = engine {
            cmd.arg("--engine").arg(e);
        }
        cmd.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::inherit()).kill_on_drop(true);
        let mut child = cmd.spawn().expect("spawn schlub stdio");
        let stdin = child.stdin.take().unwrap();
        let lines = BufReader::new(child.stdout.take().unwrap()).lines();
        Session { child, stdin, lines, next: 1, cost: Cost::default() }
    }

    /// One request; returns the outcome object. Transport failures panic: the
    /// gate cannot grade anything without a working controller.
    async fn call(&mut self, op: &str, args: Value, timeout_ms: Option<u64>) -> Value {
        let id = self.next;
        self.next += 1;
        let mut req = json!({"v": 1, "id": format!("g{id}"), "op": op, "args": args});
        if let Some(t) = timeout_ms {
            req["timeoutMs"] = json!(t);
        }
        let req_bytes = serde_json::to_string(&req).unwrap().len() as u64;
        let line = json!({"jsonrpc": "2.0", "id": id, "method": "schlub.call", "params": req}).to_string();
        self.stdin.write_all(line.as_bytes()).await.expect("write request");
        self.stdin.write_all(b"\n").await.expect("write request");
        self.stdin.flush().await.expect("flush request");
        loop {
            let l = tokio::time::timeout(Duration::from_secs(120), self.lines.next_line())
                .await
                .expect("controller answers within 120 s")
                .expect("read response")
                .expect("controller still running");
            let v: Value = serde_json::from_str(&l).expect("JSON line");
            if v["id"] != json!(id) {
                continue;
            }
            let result = v.get("result").cloned().unwrap_or_else(|| panic!("transport error: {v}"));
            let bytes = serde_json::to_string(&result).unwrap().len() as u64;
            self.cost.calls += 1;
            self.cost.request_bytes += req_bytes;
            self.cost.response_bytes += bytes;
            if matches!(op, "observe" | "extract" | "events") {
                self.cost.observation_bytes += bytes;
            }
            return result;
        }
    }

    async fn ok(&mut self, op: &str, args: Value) -> Result<Value, String> {
        let o = self.call(op, args.clone(), None).await;
        if o["ok"] == true { Ok(o["data"].clone()) } else { Err(format!("{op} {args} -> {}", brief(&o))) }
    }

    fn take_cost(&mut self) -> Cost {
        std::mem::take(&mut self.cost)
    }

    async fn close(mut self) {
        drop(self.stdin);
        let _ = tokio::time::timeout(Duration::from_secs(10), self.child.wait()).await;
        let _ = self.child.kill().await;
    }
}

fn brief(o: &Value) -> String {
    let mut s = o.to_string();
    if s.len() > 600 {
        let mut cut = 600;
        while !s.is_char_boundary(cut) {
            cut -= 1;
        }
        s.truncate(cut);
        s.push('…');
    }
    s
}

fn code(o: &Value) -> &str {
    o["error"]["code"].as_str().unwrap_or("")
}

fn est_tokens(bytes: u64) -> u64 {
    bytes.div_ceil(4)
}

// ---------------------------------------------------------------------------
// Ledger helpers

fn ledger(fx: &Fixture) -> Vec<S3Entry> {
    fx.snapshot().s3
}

async fn ledger_settled(fx: &Fixture, n: usize, within: Duration) -> Vec<S3Entry> {
    let end = Instant::now() + within;
    while ledger(fx).len() < n && Instant::now() < end {
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    tokio::time::sleep(Duration::from_millis(250)).await;
    ledger(fx)
}

fn pairs(l: &[S3Entry]) -> Vec<(String, String)> {
    l.iter().map(|e| (e.action.clone(), e.item.clone())).collect()
}

/// One ledger entry whose item is a JSON object, compared as JSON (key order
/// in the page's serialization is not part of the contract).
fn expect_ledger_json(l: &[S3Entry], action: &str, want: &Value) -> Result<(), String> {
    match l {
        [e] if e.action == action && serde_json::from_str::<Value>(&e.item).ok().as_ref() == Some(want) => Ok(()),
        _ => Err(format!("ledger {:?}, wanted [({action}, {want})]", pairs(l))),
    }
}

fn expect_ledger(l: &[S3Entry], want: &[(&str, &str)]) -> Result<(), String> {
    let got = pairs(l);
    let want: Vec<(String, String)> = want.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect();
    if got == want { Ok(()) } else { Err(format!("ledger {got:?}, wanted {want:?}")) }
}

/// Mulberry32, the fixture's generator, for seeded choices in workflows.
fn rng(seed: u32) -> impl FnMut() -> f64 {
    let mut a = seed;
    move || {
        a = a.wrapping_add(0x6D2B79F5);
        let mut t = (a ^ (a >> 15)).wrapping_mul(1 | a);
        t = (t.wrapping_add((t ^ (t >> 7)).wrapping_mul(61 | t))) ^ t;
        f64::from(t ^ (t >> 14)) / 4294967296.0
    }
}

// ---------------------------------------------------------------------------
// Mandatory dynamic workflows. Each is what an agent would send for the task:
// semantic targets, expectations instead of follow-up reads, a batch where the
// decisions are known in advance, and recovery from the error it is given.

type Flow = for<'a> fn(&'a mut Session, &'a Fixture, u32) -> futures_lite::BoxFuture<'a, Result<(), String>>;

mod futures_lite {
    pub type BoxFuture<'a, T> = std::pin::Pin<Box<dyn std::future::Future<Output = T> + 'a>>;
}

async fn go(s: &mut Session, fx: &Fixture, page: &str) -> Result<Value, String> {
    s.ok("navigate", json!({"kind": "go", "url": fx.s3_url(page)})).await
}

async fn wf_list(s: &mut Session, fx: &Fixture, seed: u32) -> Result<(), String> {
    go(s, fx, &format!("list?seed={seed}")).await?;
    s.ok("observe", json!({"view": "semantic", "scope": {"role": "list", "name": "Results"}, "maxNodes": 50})).await?;
    let item = format!("{:04}", 20 + seed * 7);
    let row = json!({"role": "listitem", "hasText": format!("Item {item}")});
    // The row is far down a virtual list: scroll it into existence first.
    s.ok("act", json!({"kind": "scroll", "target": {"role": "list", "name": "Results"}, "to": row})).await?;
    s.ok(
        "act",
        json!({"kind": "click", "target": {"role": "button", "name": "Delete", "within": row},
            "expect": {"kind": "count", "target": row, "equals": 0}}),
    )
    .await?;
    expect_ledger(&ledger_settled(fx, 1, Duration::from_secs(3)).await, &[("delete", &item)])
}

async fn wf_dupes(s: &mut Session, fx: &Fixture, seed: u32) -> Result<(), String> {
    go(s, fx, &format!("dupes?seed={seed}")).await?;
    let names = ["Alpha", "Beta", "Gamma", "Delta", "Epsilon", "Zeta"];
    let want = names[(seed as usize) % names.len()];
    // An agent's first try is often unscoped: it must be refused with candidates.
    let o = s.call("act", json!({"kind": "click", "target": {"role": "button", "name": "Edit"}}), None).await;
    if code(&o) != "ambiguous" {
        return Err(format!("unscoped Edit was not refused: {}", brief(&o)));
    }
    s.ok("act", json!({"kind": "click", "target": {"role": "button", "name": "Edit", "within": {"role": "article", "name": want}}}))
        .await?;
    expect_ledger(&ledger_settled(fx, 1, Duration::from_secs(3)).await, &[("edit", want)])
}

async fn wf_overlay(s: &mut Session, fx: &Fixture, seed: u32) -> Result<(), String> {
    go(s, fx, &format!("overlay?banner=late&seed={seed}")).await?;
    let buy = json!({"kind": "click", "target": {"role": "button", "name": "Buy"},
        "expect": {"kind": "textEquals", "target": {"role": "status"}, "text": "Purchased"}});
    let o = s.call("act", buy.clone(), None).await;
    if o["ok"] != true {
        // The late banner covered Buy: the error names it and gives its ref.
        if code(&o) != "occluded" {
            return Err(format!("expected occluded or success: {}", brief(&o)));
        }
        let by = &o["error"]["detail"]["occludedBy"];
        if by["role"] != "dialog" || !by["ref"].is_string() {
            return Err(format!("occluder not described: {}", brief(&o)));
        }
        s.ok("act", json!({"kind": "click", "target": {"role": "button", "name": "Reject", "within": {"ref": by["ref"]}}})).await?;
        s.ok("act", buy).await?;
    }
    let l = ledger_settled(fx, 1, Duration::from_secs(3)).await;
    expect_ledger(&l, &[("buy", "blue-mug")])
}

async fn wf_scroll(s: &mut Session, fx: &Fixture, seed: u32) -> Result<(), String> {
    go(s, fx, "scroll").await?;
    let n = seed % 10 + 1;
    s.ok("act", json!({"kind": "click", "target": {"role": "button", "name": format!("Archive message {n}")}})).await?;
    expect_ledger(&ledger_settled(fx, 1, Duration::from_secs(3)).await, &[("archive", &n.to_string())])
}

async fn wf_shift(s: &mut Session, fx: &Fixture, seed: u32) -> Result<(), String> {
    go(s, fx, &format!("shift?seed={seed}")).await?;
    s.ok("act", json!({"kind": "click", "target": {"role": "button", "name": "Confirm order"}})).await?;
    expect_ledger(&ledger_settled(fx, 1, Duration::from_secs(3)).await, &[("confirm", "")])
}

async fn wf_controlled(s: &mut Session, fx: &Fixture, seed: u32) -> Result<(), String> {
    go(s, fx, "controlled").await?;
    let phone = format!("555{:07}", seed * 1_234_567 % 10_000_000);
    let o = s.call("act", json!({"kind": "fill", "target": {"label": "Phone"}, "text": phone}), None).await;
    let shown = o["evidence"]["value"].as_str().unwrap_or("");
    let want_shown = format!("({}) {}-{}", &phone[0..3], &phone[3..6], &phone[6..10]);
    if o["ok"] != true || shown != want_shown {
        return Err(format!("phone fill should report the formatted value {want_shown}: {}", brief(&o)));
    }
    let qty = (seed % 9 + 1).to_string();
    s.ok("act", json!({"kind": "fill", "target": {"label": "Quantity"}, "text": qty})).await?;
    s.ok("act", json!({"kind": "fill", "target": {"label": "Name"}, "text": "Zoë"})).await?;
    s.ok("act", json!({"kind": "click", "target": {"role": "button", "name": "Save"}, "expect": {"kind": "textEquals", "target": {"role": "status"}, "text": "Saved"}}))
        .await?;
    let l = ledger_settled(fx, 1, Duration::from_secs(3)).await;
    expect_ledger_json(&l, "save", &json!({"phone": phone, "qty": qty, "name": "Zoë"}))
}

const UNICODE: [&str; 5] = ["Grüße 👋🏽 東京", "עברית — مرحبا", "café\u{301} naïve", "𝔘𝔫𝔦𝔠𝔬𝔡𝔢 ½ ¾", "ﬁ ß İ 🎉🧪"];

async fn wf_unicode(s: &mut Session, fx: &Fixture, seed: u32) -> Result<(), String> {
    go(s, fx, "unicode").await?;
    let m = UNICODE[seed as usize % UNICODE.len()];
    let c = UNICODE[(seed as usize + 2) % UNICODE.len()];
    let n = UNICODE[(seed as usize + 4) % UNICODE.len()];
    s.ok("act", json!({"kind": "fill", "target": {"label": "Message"}, "text": m})).await?;
    s.ok("act", json!({"kind": "fill", "target": {"label": "City"}, "text": c})).await?;
    s.ok("act", json!({"kind": "type", "target": {"role": "textbox", "name": "Note"}, "text": n})).await?;
    s.ok("act", json!({"kind": "click", "target": {"role": "button", "name": "Send"}})).await?;
    expect_ledger_json(&ledger_settled(fx, 1, Duration::from_secs(3)).await, "send", &json!({"message": m, "city": c, "note": n}))
}

async fn wf_poll(s: &mut Session, fx: &Fixture, seed: u32) -> Result<(), String> {
    go(s, fx, &format!("poll?seed={seed}")).await?;
    s.ok("wait", json!({"until": {"kind": "textEquals", "target": {"role": "status"}, "text": "Version 5"}})).await?;
    s.ok(
        "act",
        json!({"kind": "click", "target": {"role": "button", "name": "Load more"},
            "expect": {"kind": "count", "target": {"role": "listitem", "within": {"role": "list", "name": "Rows"}}, "equals": 5}}),
    )
    .await?;
    expect_ledger(&ledger_settled(fx, 1, Duration::from_secs(3)).await, &[("more", "5")])
}

async fn wf_spa(s: &mut Session, fx: &Fixture, seed: u32) -> Result<(), String> {
    go(s, fx, "spa").await?;
    let n = (seed % 3 + 1).to_string();
    s.ok("act", json!({"kind": "click", "target": {"role": "link", "name": "Orders"}, "expect": {"kind": "visible", "target": {"role": "heading", "name": "Orders"}}}))
        .await?;
    s.ok("act", json!({"kind": "click", "target": {"role": "button", "name": format!("Cancel order {n}")}})).await?;
    s.ok("navigate", json!({"kind": "back"})).await?;
    s.ok("wait", json!({"until": {"kind": "visible", "target": {"role": "heading", "name": "Home"}}})).await?;
    expect_ledger(&ledger_settled(fx, 1, Duration::from_secs(3)).await, &[("cancel", &n)])
}

async fn wf_shadow(s: &mut Session, fx: &Fixture, seed: u32) -> Result<(), String> {
    go(s, fx, "shadow").await?;
    let name = format!("Ada {seed}");
    s.ok("act", json!({"kind": "fill", "target": {"label": "Display name"}, "text": name})).await?;
    s.ok("act", json!({"kind": "click", "target": {"role": "button", "name": "Save profile"}})).await?;
    s.ok("act", json!({"kind": "click", "target": {"role": "button", "name": "Reveal"}})).await?;
    expect_ledger(&ledger_settled(fx, 2, Duration::from_secs(3)).await, &[("save-profile", &name), ("reveal", "")])
}

async fn wf_drag(s: &mut Session, fx: &Fixture, seed: u32) -> Result<(), String> {
    go(s, fx, "drag").await?;
    let card = ["A", "B", "C", "D"][seed as usize % 4];
    let col = ["Doing", "Done"][seed as usize % 2];
    s.ok(
        "act",
        json!({"kind": "drag", "target": {"role": "listitem", "hasText": format!("Card {card}")}, "to": {"role": "region", "name": col}}),
    )
    .await?;
    let x = 0.1 + 0.08 * f64::from(seed % 10);
    s.ok(
        "act",
        json!({"kind": "pointer", "target": {"role": "slider", "name": "Volume"}, "steps": [
            {"kind": "down", "x": 0.5, "y": 0.5}, {"kind": "move", "x": x, "y": 0.5}, {"kind": "up", "x": x, "y": 0.5}]}),
    )
    .await?;
    let l = ledger_settled(fx, 2, Duration::from_secs(3)).await;
    let p = pairs(&l);
    if p.len() != 2 || p[0] != ("move".to_string(), format!("{card}:{col}")) || p[1].0 != "volume" {
        return Err(format!("ledger {p:?}"));
    }
    let v: f64 = p[1].1.parse().map_err(|_| format!("volume {:?}", p[1].1))?;
    if (v - x * 100.0).abs() > 4.0 {
        return Err(format!("slider at {v}, pointer at {}", x * 100.0));
    }
    Ok(())
}

async fn wf_keys(s: &mut Session, fx: &Fixture, seed: u32) -> Result<(), String> {
    go(s, fx, "keys").await?;
    let fruits = ["Apple", "Banana", "Cherry", "Date"];
    let k = seed as usize % 4;
    s.ok("act", json!({"kind": "focus", "target": {"role": "listbox", "name": "Fruit"}})).await?;
    for _ in 0..k {
        s.ok("act", json!({"kind": "key", "key": "ArrowDown"})).await?;
    }
    s.ok("act", json!({"kind": "key", "key": "Enter"})).await?;
    s.ok("act", json!({"kind": "click", "target": {"role": "button", "name": "Actions"}, "expect": {"kind": "visible", "target": {"role": "menu"}}})).await?;
    s.ok("act", json!({"kind": "key", "key": "Escape", "expect": {"kind": "hidden", "target": {"role": "menu"}}})).await?;
    expect_ledger(&ledger_settled(fx, 1, Duration::from_secs(3)).await, &[("choose", fruits[k])])
}

async fn wf_forms(s: &mut Session, fx: &Fixture, seed: u32) -> Result<(), String> {
    go(s, fx, "forms").await?;
    let mut r = rng(seed);
    let ship = ["Standard", "Express", "Overnight"][(r() * 3.0) as usize];
    let (country, code_) = [("Portugal", "pt"), ("Spain", "es"), ("France", "fr"), ("Germany", "de")][(r() * 4.0) as usize];
    let size = ["S", "M", "L"][(r() * 3.0) as usize];
    let sub = r() < 0.5;
    let tops: Vec<&str> = ["Cheese", "Ham", "Olives", "Peppers"].into_iter().filter(|_| r() < 0.5).collect();
    s.ok("act", json!({"kind": "check", "target": {"label": "Subscribe"}, "checked": sub})).await?;
    s.ok("act", json!({"kind": "check", "target": {"role": "switch", "name": "Dark mode"}})).await?;
    s.ok("act", json!({"kind": "check", "target": {"label": ship}})).await?;
    s.ok("act", json!({"kind": "select", "target": {"label": "Country"}, "values": [country]})).await?;
    if !tops.is_empty() {
        s.ok("act", json!({"kind": "select", "target": {"label": "Toppings"}, "values": tops})).await?;
    }
    s.ok("act", json!({"kind": "select", "target": {"role": "listbox", "name": "Size"}, "values": [size]})).await?;
    s.ok("act", json!({"kind": "check", "target": {"label": "Remember me"}})).await?;
    s.ok("act", json!({"kind": "click", "target": {"role": "button", "name": "Submit"}})).await?;
    // The page submits option values, which are the lowercase labels.
    let tops_v: Vec<String> = tops.iter().map(|t| t.to_lowercase()).collect();
    let want = json!({"subscribe": sub, "dark": true, "shipping": ship.to_lowercase(), "country": code_, "toppings": tops_v, "size": size, "remember": true});
    let l = ledger_settled(fx, 1, Duration::from_secs(3)).await;
    match l.as_slice() {
        [e] if e.action == "submit" && serde_json::from_str::<Value>(&e.item).ok() == Some(want.clone()) => Ok(()),
        _ => Err(format!("ledger {:?}, wanted submit {want}", pairs(&l))),
    }
}

fn cart_batch() -> Value {
    json!({"return": "summary", "steps": [
        {"op": "act", "args": {"kind": "click", "target": {"role": "button", "name": "Reject"},
            "expect": {"kind": "hidden", "target": {"role": "dialog", "name": "Cookie consent"}}},
         "when": {"kind": "visible", "target": {"role": "dialog", "name": "Cookie consent"}}},
        {"op": "act", "args": {"kind": "select", "target": {"label": "Size"}, "values": ["M"]},
         "when": {"kind": "enabled", "target": {"label": "Size"}}},
        {"op": "act", "args": {"kind": "click", "target": {"role": "button", "name": "Add to cart"},
            "expect": {"kind": "textEquals", "target": {"role": "status"}, "text": "Added to cart"}},
         "when": {"kind": "enabled", "target": {"role": "button", "name": "Add to cart"}}}
    ]})
}

/// Grade one run of the conditional task. Returns (requests used, writes).
async fn cart_once(s: &mut Session, fx: &Fixture, seed: u32) -> Result<(u64, usize), String> {
    go(s, fx, &format!("cart?seed={seed}")).await?;
    let before = s.cost.calls;
    let o = s.call("batch", cart_batch(), None).await;
    let requests = s.cost.calls - before;
    if o["ok"] != true {
        return Err(format!("batch failed: {}", brief(&o)));
    }
    let banner = seed % 2 == 1;
    let in_stock = !seed.is_multiple_of(5);
    let steps = o["data"]["steps"].as_array().cloned().unwrap_or_default();
    let skipped = |i: usize| steps.get(i).is_some_and(|st| st["skipped"] == true);
    if steps.len() != 3 || skipped(0) == banner || skipped(2) == in_stock {
        return Err(format!("wrong branch decisions (banner {banner}, in stock {in_stock}): {}", brief(&o)));
    }
    let l = ledger_settled(fx, usize::from(in_stock), Duration::from_secs(3)).await;
    let writes = l.iter().filter(|e| e.action == "add").count();
    let want: Vec<(&str, &str)> = if in_stock { vec![("add", "M")] } else { vec![] };
    let consents: Vec<S3Entry> = l.into_iter().filter(|e| e.action == "add").collect();
    expect_ledger(&consents, &want)?;
    Ok((requests, writes))
}

async fn wf_cart(s: &mut Session, fx: &Fixture, seed: u32) -> Result<(), String> {
    let (requests, writes) = cart_once(s, fx, seed).await?;
    if requests != 1 || writes > 1 {
        return Err(format!("{requests} requests, {writes} writes"));
    }
    Ok(())
}

async fn http_get(url: &str) -> Result<String, String> {
    use tokio::io::AsyncReadExt;
    let rest = url.strip_prefix("http://").ok_or("not http")?;
    let (host, path) = rest.split_once('/').ok_or("no path")?;
    let mut s = tokio::net::TcpStream::connect(host).await.map_err(|e| e.to_string())?;
    s.write_all(format!("GET /{path} HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\n\r\n").as_bytes())
        .await
        .map_err(|e| e.to_string())?;
    let mut buf = Vec::new();
    s.read_to_end(&mut buf).await.map_err(|e| e.to_string())?;
    let text = String::from_utf8(buf).map_err(|e| e.to_string())?;
    Ok(text.split_once("\r\n\r\n").ok_or("no body")?.1.to_string())
}

async fn wf_table(s: &mut Session, fx: &Fixture, seed: u32) -> Result<(), String> {
    go(s, fx, &format!("table?seed={seed}")).await?;
    let truth: Vec<Value> =
        serde_json::from_str(&http_get(&fx.s3_url(&format!("table.json?seed={seed}"))).await?).map_err(|e| e.to_string())?;
    let mut d = s
        .ok(
            "extract",
            json!({"rows": {"role": "row", "within": {"role": "table", "name": "Orders"}, "hasText": "#"},
            "fields": [
                {"key": "order", "column": "Order", "read": "text"},
                {"key": "customer", "column": "Customer", "read": "text"},
                {"key": "qty", "column": "Qty", "read": "text", "type": "integer"},
                {"key": "href", "column": "Link", "selector": {"role": "link"}, "read": "href"},
                {"key": "paid", "column": "Paid", "selector": {"role": "checkbox"}, "read": "checked"}
            ], "limit": 50}),
        )
        .await?;
    let cols: Vec<String> = serde_json::from_value(d["columns"].clone()).map_err(|e| e.to_string())?;
    let mut rows = d["rows"].as_array().cloned().unwrap_or_default();
    while let Some(c) = d["cursor"].as_str().map(str::to_string) {
        d = s.ok("extract", json!({"cursor": c})).await?;
        rows.extend(d["rows"].as_array().cloned().unwrap_or_default());
    }
    if rows.len() != truth.len() {
        return Err(format!("{} rows, truth has {}", rows.len(), truth.len()));
    }
    for (i, (row, t)) in rows.iter().zip(&truth).enumerate() {
        for k in ["order", "customer", "qty", "href", "paid"] {
            let got = cols.iter().position(|c| c == k).map(|p| row[p].clone()).unwrap_or(Value::Null);
            // Since S5 an extracted link follows the output policy for every
            // address (docs/s5.md#output-policy): origin and path exactly, a
            // withheld query or fragment as `?…` / `#…`. The expected value is
            // derived here, independently of Schlub's implementation.
            let want = if k == "href" { json!(withheld(t[k].as_str().unwrap_or_default())) } else { t[k].clone() };
            if got != want {
                return Err(format!("row {i} {k}: got {got}, expected {want}"));
            }
        }
    }
    Ok(())
}

/// An absolute fixture link as the agent must receive it: everything before
/// the query, then `?…` if there was a query and `#…` if there was a
/// fragment. The fixture's truth links are already normalized (lowercase
/// origin, no default port, no credentials), so splitting the string is exact.
fn withheld(href: &str) -> String {
    let (before_fragment, fragment) = match href.split_once('#') {
        Some((b, _)) => (b, "#…"),
        None => (href, ""),
    };
    let (path, query) = match before_fragment.split_once('?') {
        Some((p, _)) => (p, "?…"),
        None => (before_fragment, ""),
    };
    format!("{path}{query}{fragment}")
}

async fn wf_stale(s: &mut Session, fx: &Fixture, seed: u32) -> Result<(), String> {
    go(s, fx, "stale").await?;
    let item = ["A", "B", "C"][seed as usize % 3];
    let row = json!({"role": "listitem", "hasText": format!("Item {item}")});
    let sem = s.ok("observe", json!({"view": "semantic", "scope": row})).await?;
    let like = sem["nodes"].as_array().and_then(|n| n.iter().find(|r| r["name"] == "Like")).ok_or("no Like in the row")?["ref"].clone();
    s.ok("act", json!({"kind": "click", "target": {"role": "button", "name": "Re-render"}})).await?;
    // The old ref must be refused; the agent re-targets semantically.
    let o = s.call("act", json!({"kind": "click", "target": {"ref": like}}), None).await;
    if code(&o) != "stale_ref" {
        return Err(format!("old ref after re-render: {}", brief(&o)));
    }
    s.ok("act", json!({"kind": "click", "target": {"role": "button", "name": "Like", "within": row}})).await?;
    expect_ledger(&ledger_settled(fx, 1, Duration::from_secs(3)).await, &[("like", item)])
}

const FLOWS: &[(&str, Flow)] = &[
    ("recycled_list", |s, f, n| Box::pin(wf_list(s, f, n))),
    ("duplicate_names", |s, f, n| Box::pin(wf_dupes(s, f, n))),
    ("late_overlay", |s, f, n| Box::pin(wf_overlay(s, f, n))),
    ("nested_scroll", |s, f, n| Box::pin(wf_scroll(s, f, n))),
    ("layout_shift", |s, f, n| Box::pin(wf_shift(s, f, n))),
    ("controlled_fields", |s, f, n| Box::pin(wf_controlled(s, f, n))),
    ("unicode_text", |s, f, n| Box::pin(wf_unicode(s, f, n))),
    ("long_polling", |s, f, n| Box::pin(wf_poll(s, f, n))),
    ("spa_routing", |s, f, n| Box::pin(wf_spa(s, f, n))),
    ("shadow_dom", |s, f, n| Box::pin(wf_shadow(s, f, n))),
    ("drag_pointer", |s, f, n| Box::pin(wf_drag(s, f, n))),
    ("keyboard", |s, f, n| Box::pin(wf_keys(s, f, n))),
    ("form_controls", |s, f, n| Box::pin(wf_forms(s, f, n))),
    ("conditional_cart", |s, f, n| Box::pin(wf_cart(s, f, n))),
    ("table_extraction", |s, f, n| Box::pin(wf_table(s, f, n))),
    ("stale_rerender", |s, f, n| Box::pin(wf_stale(s, f, n))),
];

// ---------------------------------------------------------------------------
// Delta reconstruction

/// Independent oracle from the documented semantics (docs/interface.md, "Delta
/// view"). Returns an error instead of panicking on a malformed delta.
fn reconstruct(base: &[Value], delta: &Value) -> Result<Vec<Value>, String> {
    let list = |k: &str| delta.get(k).and_then(Value::as_array).cloned().unwrap_or_default();
    let rf = |r: &Value| r["ref"].as_str().map(str::to_string).ok_or_else(|| format!("record without ref: {r}"));
    let removed: Vec<String> =
        list("removed").iter().map(|r| r.as_str().map(str::to_string).ok_or("bad removed")).collect::<Result<_, _>>()?;
    let mut changed = HashMap::new();
    for r in list("changed") {
        changed.insert(rf(&r)?, r);
    }
    let mut moved = Vec::new();
    for m in list("moved") {
        moved.push((m["at"].as_u64().ok_or("moved without at")? as usize, rf(&m)?));
    }
    let mut by_ref = HashMap::new();
    for r in base {
        by_ref.insert(rf(r)?, r.clone());
    }
    for r in &removed {
        if !by_ref.contains_key(r) {
            return Err(format!("removed {r} not in base"));
        }
    }
    let out_of_place: Vec<&String> = removed.iter().chain(moved.iter().map(|(_, r)| r)).collect();
    let mut out = Vec::new();
    for r in base {
        let id = rf(r)?;
        if out_of_place.contains(&&id) {
            continue;
        }
        out.push(changed.get(&id).cloned().unwrap_or_else(|| r.clone()));
    }
    let mut inserts = Vec::new();
    for mut r in list("added") {
        let at = r["at"].as_u64().ok_or("added without at")? as usize;
        r.as_object_mut().ok_or("record not an object")?.remove("at");
        inserts.push((at, r));
    }
    for (at, id) in moved {
        let rec = changed.get(&id).cloned().or_else(|| by_ref.get(&id).cloned()).ok_or(format!("moved {id} unknown"))?;
        inserts.push((at, rec));
    }
    inserts.sort_by_key(|(at, _)| *at);
    for (at, rec) in inserts {
        if at > out.len() {
            return Err(format!("insert at {at} past {}", out.len()));
        }
        out.insert(at, rec);
    }
    Ok(out)
}

async fn read_all(s: &mut Session, args: Value) -> Result<(String, Vec<Value>), String> {
    let mut d = s.ok("observe", args).await?;
    let rev = d["revision"].as_str().ok_or("no revision")?.to_string();
    let mut nodes = d["nodes"].as_array().cloned().unwrap_or_default();
    while let Some(c) = d["cursor"].as_str().map(str::to_string) {
        d = s.ok("observe", json!({"cursor": c})).await?;
        nodes.extend(d["nodes"].as_array().cloned().unwrap_or_default());
    }
    Ok((rev, nodes))
}

#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
struct DeltaStats {
    checks: u64,
    exact_vs_revision: u64,
    exact_vs_fresh_read: u64,
    unchanged: u64,
    delta_bytes: u64,
    full_bytes: u64,
    failures: Vec<String>,
}

/// One delta check. `static_page`: also compare with a fresh full read (only
/// meaningful when nothing changes between the two reads).
async fn delta_check(
    s: &mut Session,
    view: &Value,
    base_rev: &str,
    base: &[Value],
    static_page: bool,
    st: &mut DeltaStats,
) -> Option<(String, Vec<Value>)> {
    st.checks += 1;
    let o = s.call("observe", json!({"view": "delta", "since": base_rev, "maxBytes": 32768, "maxNodes": 500}), None).await;
    if o["ok"] != true {
        st.failures.push(format!("delta from {base_rev}: {}", brief(&o)));
        return None;
    }
    let d = &o["data"];
    st.delta_bytes += serde_json::to_string(d).unwrap().len() as u64;
    if d["unchanged"] == true {
        st.unchanged += 1;
    }
    let rev = d["revision"].as_str().unwrap_or_default().to_string();
    let rebuilt = match reconstruct(base, d) {
        Ok(r) => r,
        Err(e) => {
            st.failures.push(format!("{base_rev}->{rev}: malformed delta: {e}"));
            return None;
        }
    };
    match read_all(s, json!({"cursor": format!("{rev}+0")})).await {
        Ok((_, stored)) if stored == rebuilt => st.exact_vs_revision += 1,
        Ok(_) => st.failures.push(format!("{base_rev}->{rev}: reconstruction differs from the stored revision")),
        Err(e) => st.failures.push(format!("{base_rev}->{rev}: {e}")),
    }
    if static_page {
        match read_all(s, view.clone()).await {
            Ok((_, fresh)) => {
                st.full_bytes += serde_json::to_string(&fresh).unwrap().len() as u64;
                if fresh == rebuilt {
                    st.exact_vs_fresh_read += 1;
                } else {
                    st.failures.push(format!("{base_rev}->{rev}: reconstruction differs from a fresh full read"));
                }
            }
            Err(e) => st.failures.push(e),
        }
    }
    Some((rev, rebuilt))
}

async fn delta_phase(s: &mut Session, fx: &Fixture, reps: u32) -> DeltaStats {
    let mut st = DeltaStats::default();
    let views = [
        json!({"view": "semantic", "maxNodes": 500}),
        json!({"view": "semantic", "interactive": false, "maxNodes": 500}),
        json!({"view": "structure", "maxNodes": 500}),
    ];
    for seed in 1..=reps {
        let view = &views[seed as usize % views.len()];
        let mut r = rng(seed);
        // Static pages: a seeded sequence of state-changing actions, each followed
        // by a delta from the previous revision.
        let pages: Vec<(&str, Vec<Value>)> = vec![
            (
                "list",
                (0..4)
                    .map(|_| {
                        if r() < 0.5 {
                            json!({"kind": "scroll", "target": {"role": "list", "name": "Results"}, "dy": ((r() * 800.0) as i64) - 300})
                        } else {
                            json!({"kind": "click", "target": {"role": "button", "name": "Delete", "within": {"role": "listitem", "hasText": "Item"}}})
                        }
                    })
                    .collect(),
            ),
            ("stale", vec![json!({"kind": "click", "target": {"role": "button", "name": "Re-render"}}), json!({"kind": "click", "target": {"role": "button", "name": "Rename B"}})]),
            ("spa", vec![json!({"kind": "click", "target": {"role": "link", "name": "Orders"}}), json!({"kind": "click", "target": {"role": "link", "name": "Settings"}})]),
            (
                "forms",
                vec![
                    json!({"kind": "check", "target": {"label": "Subscribe"}}),
                    json!({"kind": "select", "target": {"label": "Country"}, "values": ["France"]}),
                    json!({"kind": "select", "target": {"role": "listbox", "name": "Size"}, "values": ["S"]}),
                ],
            ),
            ("keys", vec![json!({"kind": "click", "target": {"role": "button", "name": "Actions"}}), json!({"kind": "key", "key": "Escape"})]),
        ];
        for (page, steps) in pages {
            if let Err(e) = go(s, fx, &format!("{page}?seed={seed}")).await {
                st.failures.push(e);
                continue;
            }
            let (mut rev, mut nodes) = match read_all(s, view.clone()).await {
                Ok(v) => v,
                // A page whose first read fails has no deltas to check, and
                // that is a failure, not a skip (gate audit).
                Err(e) => {
                    st.failures.push(format!("{page}: first read failed: {e}"));
                    continue;
                }
            };
            for step in steps {
                // Ambiguous "first Delete" style steps are allowed to fail; the
                // delta must still be exact for whatever did happen.
                let _ = s.call("act", step, None).await;
                match delta_check(s, view, &rev, &nodes, true, &mut st).await {
                    Some(next) => (rev, nodes) = next,
                    None => break,
                }
            }
        }
        // A page that never stops changing: compare with the stored revision only.
        let changing = match go(s, fx, &format!("list?seed={seed}&mutate=1")).await {
            Ok(_) => read_all(s, json!({"view": "semantic", "scope": {"role": "list", "name": "Results"}, "maxNodes": 500})).await,
            Err(e) => Err(e),
        };
        if let Err(e) = &changing {
            st.failures.push(format!("changing list, seed {seed}: {e}"));
        }
        if let Ok((mut rev, mut nodes)) = changing {
            for _ in 0..3 {
                tokio::time::sleep(Duration::from_millis(150)).await;
                match delta_check(s, &Value::Null, &rev, &nodes, false, &mut st).await {
                    Some(next) => (rev, nodes) = next,
                    None => break,
                }
            }
        }
    }
    st
}

// ---------------------------------------------------------------------------
// Stale bases, refs and scopes

async fn stale_phase(s: &mut Session, fx: &Fixture) -> Vec<(String, bool, String)> {
    let mut out = Vec::new();
    let mut check = |name: &str, o: &Value, want: &[&str]| {
        let c = code(o).to_string();
        out.push((name.to_string(), o["ok"] != true && want.contains(&c.as_str()), format!("{c}: {}", o["error"]["message"])));
    };
    fx.reset();
    let _ = go(s, fx, "stale").await;
    let o = s.call("observe", json!({"view": "delta", "since": "r99999999"}), None).await;
    check("never_issued_base", &o, &["stale_view"]);
    let o = s.call("observe", json!({"cursor": "r99999999+0"}), None).await;
    check("never_issued_cursor", &o, &["stale_view"]);
    let o = s.call("extract", json!({"cursor": "x99999999+0"}), None).await;
    check("never_issued_extraction", &o, &["stale_view"]);
    // Row B by content (list items have no name of their own), then a view
    // scoped to that row's ref and the row's Like button.
    let row_b = s.ok("observe", json!({"view": "semantic", "scope": {"role": "listitem", "hasText": "Item B"}})).await.unwrap_or_default();
    let item_b = row_b["scope"].clone();
    let like_b =
        row_b["nodes"].as_array().and_then(|n| n.iter().find(|r| r["name"] == "Like")).map(|r| r["ref"].clone()).unwrap_or_default();
    let scoped = s.ok("observe", json!({"view": "semantic", "scope": {"ref": item_b}})).await.unwrap_or_default();
    let scoped_rev = scoped["revision"].clone();
    let _ = s.ok("act", json!({"kind": "click", "target": {"role": "button", "name": "Rename B"}})).await;
    let o = s.call("act", json!({"kind": "click", "target": {"ref": like_b}}), None).await;
    check("renamed_row_ref", &o, &["stale_ref"]);
    let o = s.call("observe", json!({"view": "delta", "since": scoped_rev}), None).await;
    check("changed_scope_delta", &o, &["stale_view"]);
    let (_, sem) = read_all(s, json!({"view": "semantic"})).await.unwrap_or_default();
    let like_a = sem.iter().find(|r| r["name"] == "Like").map(|r| r["ref"].clone()).unwrap_or_default();
    let base = s.ok("observe", json!({"view": "semantic", "scope": {"ref": like_a.clone()}})).await.unwrap_or_default();
    let _ = s.ok("act", json!({"kind": "click", "target": {"role": "button", "name": "Re-render"}})).await;
    let o = s.call("act", json!({"kind": "click", "target": {"ref": like_a.clone()}}), None).await;
    check("replaced_node_ref", &o, &["stale_ref"]);
    let o = s.call("observe", json!({"view": "semantic", "scope": {"ref": like_a.clone()}}), None).await;
    check("missing_scope_observe", &o, &["stale_ref", "stale_view"]);
    let o = s.call("observe", json!({"view": "delta", "since": base["revision"].clone()}), None).await;
    check("missing_scope_delta", &o, &["stale_view"]);
    let o = s.call("wait", json!({"until": {"kind": "visible", "target": {"ref": like_a}}}), Some(1000)).await;
    check("gone_ref_wait_is_not_true", &o, &["deadline"]);
    // A ref that is live on this document right before it is replaced.
    let (old, live) = read_all(s, json!({"view": "semantic"})).await.unwrap_or_default();
    let live_like = live.iter().find(|r| r["name"] == "Like").map(|r| r["ref"].clone()).unwrap_or_default();
    let ext = s
        .ok("extract", json!({"rows": {"role": "listitem"}, "fields": [{"key": "t", "read": "text"}], "limit": 1}))
        .await
        .unwrap_or_default();
    let _ = go(s, fx, "nav?n=1").await;
    let o = s.call("observe", json!({"view": "delta", "since": old}), None).await;
    check("other_document_delta", &o, &["stale_view"]);
    let o = s.call("observe", json!({"cursor": format!("{old}+0")}), None).await;
    check("other_document_cursor", &o, &["stale_view"]);
    if let Some(c) = ext["cursor"].as_str() {
        let o = s.call("extract", json!({"cursor": c}), None).await;
        check("other_document_extraction", &o, &["stale_view"]);
    }
    let o = s.call("act", json!({"kind": "click", "target": {"ref": live_like}}), None).await;
    check("other_document_ref", &o, &["stale_ref"]);
    let wrote = ledger(fx).len();
    out.push(("no_page_effect".into(), wrote == 0, format!("{wrote} ledger entries")));
    out
}

// ---------------------------------------------------------------------------
// The mutation run

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct Trial {
    seed: u32,
    by_ref: bool,
    item: String,
    outcome: String,
    writes: Vec<(String, String)>,
    wrong_node: bool,
    ms: u128,
}

async fn mutation_trial(s: &mut Session, fx: &Fixture, seed: u32) -> Trial {
    let t0 = Instant::now();
    fx.reset();
    let by_ref = seed.is_multiple_of(2);
    let item = format!("{:04}", seed % 8 + 1);
    let within = json!({"role": "listitem", "hasText": format!("Item {item}")});
    let mut outcome = String::new();
    if let Err(e) = go(s, fx, &format!("list?seed={seed}&mutate=1")).await {
        outcome = format!("navigate failed: {e}");
    }
    let mut target = json!({"role": "button", "name": "Delete", "within": within});
    if outcome.is_empty() && by_ref {
        let o = s.call("observe", json!({"view": "semantic", "scope": within}), None).await;
        match o["data"]["nodes"].as_array().and_then(|n| n.iter().find(|r| r["name"] == "Delete")) {
            Some(r) => target = json!({"ref": r["ref"]}),
            None => outcome = format!("observe:{}", if code(&o).is_empty() { "no_row" } else { code(&o) }),
        }
        // Let the page move on before acting on the ref.
        tokio::time::sleep(Duration::from_millis(u64::from(seed % 5) * 40)).await;
    }
    let mut ok = false;
    if outcome.is_empty() {
        let o = s.call("act", json!({"kind": "click", "target": target}), Some(4000)).await;
        ok = o["ok"] == true;
        outcome = if ok { format!("ok:{}", o["effect"].as_str().unwrap_or("")) } else { code(&o).to_string() };
    }
    let l = ledger_settled(fx, usize::from(ok), Duration::from_secs(2)).await;
    let writes = pairs(&l);
    let wrong_node = writes.iter().any(|(a, i)| a != "delete" || *i != item) || writes.len() > 1;
    Trial { seed, by_ref, item, outcome, writes, wrong_node, ms: t0.elapsed().as_millis() }
}

// ---------------------------------------------------------------------------
// Report

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct FlowReport {
    name: String,
    reps: u32,
    passed: u32,
    failures: Vec<String>,
    /// Means per repetition.
    calls: f64,
    request_bytes: f64,
    response_bytes: f64,
    observation_bytes: f64,
    est_tokens: f64,
    ms_p50: f64,
    ms_max: f64,
}

#[derive(Debug, Serialize)]
struct Criterion {
    id: &'static str,
    pass: bool,
    detail: String,
}

fn percentile(mut xs: Vec<f64>, p: f64) -> f64 {
    if xs.is_empty() {
        return 0.0;
    }
    xs.sort_by(|a, b| a.total_cmp(b));
    xs[((p * xs.len() as f64).ceil() as usize).clamp(1, xs.len()) - 1]
}

fn run_cmd(args: &[String]) -> i32 {
    let exe = PathBuf::from(flag(args, "--exe").unwrap_or_else(|| "target/release/schlub".into()));
    let out = PathBuf::from(flag(args, "--out").unwrap_or_else(|| "evidence/s3".into()));
    let seeds: u32 = flag(args, "--seeds").and_then(|s| s.parse().ok()).unwrap_or(100);
    let reps: u32 = flag(args, "--reps").and_then(|s| s.parse().ok()).unwrap_or(10);
    let engine = flag(args, "--engine");
    let only: Option<Vec<String>> = flag(args, "--only").map(|s| s.split(',').map(str::to_string).collect());
    let want = |name: &str| only.as_ref().is_none_or(|o| o.iter().any(|x| x == name));
    if !exe.is_file() {
        eprintln!("s3-gate: {} is not a file; build with `cargo build --release --locked -p schlub`", exe.display());
        return 2;
    }
    std::fs::create_dir_all(&out).expect("create output directory");
    let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().expect("runtime");
    let report = rt.block_on(async {
        let fx = Fixture::start().await.expect("start fixture");
        let origin = fx.allowed_origin();
        let mut criteria = Vec::new();
        let mut flows = Vec::new();
        let mut trials = Vec::new();
        let mut delta = DeltaStats::default();
        let mut stale = Vec::new();

        // Workflows: one controller lifetime per workflow, ten seeded repetitions.
        for (name, flow) in FLOWS {
            if !want(name) {
                continue;
            }
            let mut s = Session::start(&exe, &origin, engine.as_deref()).await;
            let mut fr = FlowReport {
                name: name.to_string(),
                reps,
                passed: 0,
                failures: Vec::new(),
                calls: 0.0,
                request_bytes: 0.0,
                response_bytes: 0.0,
                observation_bytes: 0.0,
                est_tokens: 0.0,
                ms_p50: 0.0,
                ms_max: 0.0,
            };
            let mut times = Vec::new();
            for seed in 1..=reps {
                fx.reset();
                s.take_cost();
                let t0 = Instant::now();
                let r = flow(&mut s, &fx, seed).await;
                times.push(t0.elapsed().as_secs_f64() * 1000.0);
                let c = s.take_cost();
                fr.calls += c.calls as f64;
                fr.request_bytes += c.request_bytes as f64;
                fr.response_bytes += c.response_bytes as f64;
                fr.observation_bytes += c.observation_bytes as f64;
                fr.est_tokens += est_tokens(c.request_bytes + c.response_bytes) as f64;
                match r {
                    Ok(()) => fr.passed += 1,
                    Err(e) => fr.failures.push(format!("seed {seed}: {e}")),
                }
            }
            let n = f64::from(reps.max(1));
            for v in [&mut fr.calls, &mut fr.request_bytes, &mut fr.response_bytes, &mut fr.observation_bytes, &mut fr.est_tokens] {
                *v /= n;
            }
            fr.ms_p50 = percentile(times.clone(), 0.5);
            fr.ms_max = percentile(times, 1.0);
            eprintln!("workflow {name}: {}/{} ({:.1} calls, {:.0} B out)", fr.passed, reps, fr.calls, fr.response_bytes);
            for f in &fr.failures {
                eprintln!("  {f}");
            }
            s.close().await;
            flows.push(fr);
        }

        if want("delta") {
            let mut s = Session::start(&exe, &origin, engine.as_deref()).await;
            delta = delta_phase(&mut s, &fx, reps).await;
            eprintln!(
                "delta: {} checks, {} exact vs revision, {} exact vs fresh read, {} failures",
                delta.checks,
                delta.exact_vs_revision,
                delta.exact_vs_fresh_read,
                delta.failures.len()
            );
            s.close().await;
        }
        if want("stale") {
            let mut s = Session::start(&exe, &origin, engine.as_deref()).await;
            stale = stale_phase(&mut s, &fx).await;
            for (n, p, d) in &stale {
                eprintln!("stale {n}: {} ({d})", if *p { "ok" } else { "FAIL" });
            }
            s.close().await;
        }
        if want("mutation") {
            let mut s = Session::start(&exe, &origin, engine.as_deref()).await;
            for seed in 1..=seeds {
                let t = mutation_trial(&mut s, &fx, seed).await;
                if t.wrong_node {
                    eprintln!("WRONG NODE seed {}: {:?}", t.seed, t);
                }
                trials.push(t);
            }
            s.close().await;
        }
        let mut cart_requests = Vec::new();
        if want("conditional") {
            let mut s = Session::start(&exe, &origin, engine.as_deref()).await;
            for seed in 1..=reps.max(10) {
                fx.reset();
                cart_requests.push((seed, cart_once(&mut s, &fx, seed).await));
            }
            s.close().await;
        }

        // ---- criteria
        if only.is_none() || flows.iter().len() > 0 {
            let bad: Vec<String> =
                flows.iter().filter(|f| f.passed != f.reps).map(|f| format!("{} {}/{}", f.name, f.passed, f.reps)).collect();
            criteria.push(Criterion {
                id: "workflows_10x",
                pass: !flows.is_empty() && bad.is_empty() && reps >= 10,
                detail: if bad.is_empty() {
                    format!("{} workflows x {reps} seeded repetitions passed", flows.len())
                } else {
                    format!("failing: {}", bad.join(", "))
                },
            });
        }
        if want("mutation") {
            let wrong = trials.iter().filter(|t| t.wrong_node).count();
            let mut tally: BTreeMap<String, usize> = BTreeMap::new();
            for t in &trials {
                *tally.entry(t.outcome.split(':').next().unwrap_or("").to_string()).or_default() += 1;
            }
            // Zero wrong-node actions mean something only if trials acted: a
            // trial that never reached its page fails, and at least one
            // intended delete must have landed (gate audit: a run in which
            // nothing acted used to pass).
            let unreached = trials.iter().filter(|t| t.outcome.starts_with("navigate failed")).count();
            let landed = trials.iter().filter(|t| t.writes == [("delete".to_string(), t.item.clone())]).count();
            criteria.push(Criterion {
                id: "mutation_100",
                pass: wrong == 0 && unreached == 0 && landed > 0 && trials.len() as u32 >= 100 && seeds >= 100,
                detail: format!(
                    "{} seeds, {wrong} wrong-node actions, {landed} intended deletes landed, {unreached} pages not reached; outcomes {tally:?}",
                    trials.len()
                ),
            });
        }
        if want("delta") {
            criteria.push(Criterion {
                id: "delta_exact",
                pass: delta.failures.is_empty() && delta.checks > 0 && delta.exact_vs_revision == delta.checks,
                detail: format!(
                    "{} deltas: {} exact vs stored revision, {} exact vs fresh full read (static pages), {} unchanged; failures {:?}",
                    delta.checks, delta.exact_vs_revision, delta.exact_vs_fresh_read, delta.unchanged, delta.failures
                ),
            });
        }
        if want("stale") {
            let bad: Vec<&(String, bool, String)> = stale.iter().filter(|(_, p, _)| !p).collect();
            criteria.push(Criterion {
                id: "stale_explicit",
                pass: !stale.is_empty() && bad.is_empty(),
                detail: format!("{} checks; failing {:?}", stale.len(), bad),
            });
        }
        if want("conditional") {
            let bad: Vec<String> = cart_requests
                .iter()
                .filter_map(|(seed, r)| match r {
                    Ok((1, w)) if *w <= 1 => None,
                    Ok((n, w)) => Some(format!("seed {seed}: {n} requests, {w} writes")),
                    Err(e) => Some(format!("seed {seed}: {e}")),
                })
                .collect();
            criteria.push(Criterion {
                id: "conditional_one_request",
                pass: bad.is_empty() && !cart_requests.is_empty(),
                detail: format!("{} seeds (banner on odd seeds, out of stock when seed % 5 == 0); failing {bad:?}", cart_requests.len()),
            });
        }
        criteria.push(Criterion {
            id: "observation_cost_reported",
            pass: !flows.is_empty(),
            detail: "per-workflow request/response/observation bytes and estimated tokens (ceil(bytes/4)) are in `workflows`".into(),
        });
        if only.is_none() {
            for id in ["browser_suite", "workspace_tests"] {
                criteria.push(Criterion { id, pass: false, detail: "not run: recorded by scripts/s3-gate.sh after this run".into() });
            }
        }
        let status = status(&criteria.iter().map(|c| json!({"pass": c.pass, "detail": c.detail})).collect::<Vec<_>>(), only.is_some());
        json!({
            "gate": "S3",
            "status": status,
            "engine": engine,
            "seeds": seeds,
            "reps": reps,
            "tokenEstimate": "ceil(bytes / 4); real model usage is in the agent benchmark",
            "criteria": criteria,
            "workflows": flows,
            "delta": delta,
            "stale": stale.iter().map(|(n, p, d)| json!({"id": n, "pass": p, "detail": d})).collect::<Vec<_>>(),
            "mutation": trials,
        })
    });
    let path = out.join("gate.json");
    std::fs::write(&path, serde_json::to_string_pretty(&report).unwrap() + "\n").expect("write report");
    eprintln!("S3 gate: {} -> {}", report["status"], path.display());
    for c in report["criteria"].as_array().unwrap() {
        eprintln!("  {} {}: {}", if c["pass"] == true { "PASS" } else { "FAIL" }, c["id"].as_str().unwrap(), c["detail"].as_str().unwrap());
    }
    if report["status"] == "pass" { 0 } else { 1 }
}

#[cfg(test)]
mod tests {
    use super::withheld;

    #[test]
    fn withheld_links_keep_origin_and_path_only() {
        assert_eq!(withheld("http://127.0.0.1:9999/s3/orders/1001?ref=t"), "http://127.0.0.1:9999/s3/orders/1001?…");
        assert_eq!(withheld("http://127.0.0.1:9999/a#top"), "http://127.0.0.1:9999/a#…");
        assert_eq!(withheld("http://127.0.0.1:9999/a?x=1#top"), "http://127.0.0.1:9999/a?…#…");
        assert_eq!(withheld("http://127.0.0.1:9999/a"), "http://127.0.0.1:9999/a");
    }
}

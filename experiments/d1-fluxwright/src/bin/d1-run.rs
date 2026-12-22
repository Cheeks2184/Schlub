//! D1 spike: one fresh-browser run of Schlub's S1 fixture task through `fluxwright-cdp`.
//!
//! Evidence only, never shipped. Launches the real Google Chrome binary through fluxwright's
//! default pipe transport (`--remote-debugging-pipe`), headless, with a fresh profile and the
//! sandbox ON (no `--no-sandbox`). It runs the task, closes the browser, waits for the Chrome
//! process group to disappear, and prints ONE JSON line on stdout with per-phase timings.
//!
//! Task failures are data: they are reported with `ok: false` and exit 0. Only usage errors
//! exit non-zero. The harness (`harness.rs`) runs this binary once per fresh browser.
//!
//! Usage: d1-run --allowed http://127.0.0.1:<port> [--diagnose]
//!
//! `--diagnose` (never used by the measured harness) adds a capture-phase `click` counter to the
//! page before navigation and reports it as `page_clicks`, so a duplicated write can be traced to
//! duplicated click events or to a repeated network request.

use std::fmt::Display;
use std::time::{Duration, Instant};

use fluxwright_cdp::{CdpBrowser, CdpPage, LaunchOptions, Selector, WaitState, WaitUntil};
use serde_json::{json, Map, Value};

/// The real binary, not a wrapper. The Chrome sandbox AppArmor profile applies to this path,
/// so the sandbox works here and nowhere else. Never add --no-sandbox to this run.
const CHROME: &str = "/opt/google/chrome/chrome";
/// Per-step budget. The "Saved" wait uses the S1 task's 10 s limit; other steps share it.
const STEP: Duration = Duration::from_secs(10);
/// How long we wait for Chrome's process group to empty after `close()` returns.
const REAP_CAP: Duration = Duration::from_secs(5);
const FORM_PATH: &str = "/form?v=default";

/// A failed step: which step failed and the fluxwright error text.
struct Failure {
    step: &'static str,
    error: String,
}

fn fail(step: &'static str, e: impl Display) -> Failure {
    Failure { step, error: e.to_string() }
}

/// Per-run record of phase timings and cleanup evidence.
#[derive(Default)]
struct Record {
    phases: Map<String, Value>,
    profile_dir: Option<String>,
    chrome_pid: Option<u32>,
    /// Set if `Browser.close` itself returned an error (the process may still have been reaped).
    close_error: Option<String>,
    /// Diagnostic only: `click` events the page saw during the task (`--diagnose`).
    page_clicks: Option<Value>,
    survivors: Vec<String>,
}

impl Record {
    fn phase(&mut self, name: &str, started: Instant) {
        let ms = started.elapsed().as_secs_f64() * 1000.0;
        self.phases.insert(format!("{name}_ms"), json!(ms));
    }
}

#[tokio::main(flavor = "current_thread")]
async fn main() {
    let Some((allowed, diagnose)) = parse_args() else {
        eprintln!("usage: d1-run --allowed http://127.0.0.1:<port> [--diagnose]");
        std::process::exit(2);
    };

    let total = Instant::now();
    let mut rec = Record::default();

    // Phase 1: launch. fluxwright spawns Chrome with fd 3/4 pipes and waits for Browser.getVersion.
    let started = Instant::now();
    let launched = CdpBrowser::launch(launch_options()).await;
    rec.phase("launch", started);

    let outcome = match launched {
        Ok(browser) => {
            // Chrome is our direct child named "chrome". Fluxwright does not expose its pid, so
            // find it in /proc; its process group id equals its pid (`process_group(0)`).
            rec.chrome_pid = find_chrome_child();
            rec.profile_dir = browser.profile_dir().map(|p| p.display().to_string());
            let result = task(&browser, &allowed, diagnose, &mut rec).await;

            // Phase: close. Browser.close, then fluxwright kills the main process and waits.
            let started = Instant::now();
            if let Err(e) = browser.close().await {
                rec.close_error = Some(e.to_string());
            }
            rec.phase("close", started);

            // Phase: reap. Poll until no process of ours is left. A process counts if it is in
            // Chrome's process group or its command line names this run's profile dir. Zombies
            // are already dead and are ignored.
            let started = Instant::now();
            rec.survivors = wait_for_tree_gone(rec.chrome_pid, rec.profile_dir.as_deref()).await;
            rec.phase("reap", started);

            // Dropping the last Arc deletes the fluxwright profile dir (TempDir).
            drop(browser);
            result
        }
        Err(e) => Err(fail("launch", e)),
    };

    let total_ms = total.elapsed().as_secs_f64() * 1000.0;
    let (ok, err, failed_step, confirmation) = match outcome {
        Ok(confirmation) => (true, None, None, Some(confirmation)),
        Err(f) => (false, Some(f.error), Some(f.step), None),
    };
    let line = json!({
        "ok": ok,
        "err": err,
        "failed_step": failed_step,
        "phases_ms": rec.phases,
        "total_ms": total_ms,
        "pid": std::process::id(),
        "chrome_pid": rec.chrome_pid,
        "profile_dir": rec.profile_dir,
        "close_error": rec.close_error,
        "page_clicks": rec.page_clicks,
        "tree_gone": rec.survivors.is_empty(),
        "survivors": rec.survivors,
        "confirmation": confirmation,
    });
    println!("{line}");
}

fn parse_args() -> Option<(String, bool)> {
    let mut args = std::env::args().skip(1);
    let mut allowed = None;
    let mut diagnose = false;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--allowed" => allowed = args.next(),
            "--diagnose" => diagnose = true,
            _ => return None,
        }
    }
    // The spike may only contact the loopback fixture. Refuse any other origin up front.
    allowed.filter(|a| a.starts_with("http://127.0.0.1:")).map(|a| (a, diagnose))
}

/// Fluxwright's default launch options, with only the executable pinned. Every other flag is
/// fluxwright's own default set (reviewed in RESULTS.md). Sandbox stays on.
fn launch_options() -> LaunchOptions {
    LaunchOptions {
        executable: Some(CHROME.into()),
        headless: true,
        ..LaunchOptions::default()
    }
}

/// The S1 task. Each step is timed; the first failing step ends the task.
async fn task(browser: &CdpBrowser, allowed: &str, diagnose: bool, rec: &mut Record) -> Result<String, Failure> {
    // Get a page: a fresh browser context (isolated storage) and one target in it.
    let started = Instant::now();
    let ctx = browser.create_context(None).await.map_err(|e| fail("page", e))?;
    let page: CdpPage = browser.create_page(&ctx, STEP).await.map_err(|e| fail("page", e))?;
    rec.phase("page", started);
    if diagnose {
        // Runs before any page script: counts every real click event on the document.
        let counter = "document.addEventListener('click', () => { window.__d1Clicks = (window.__d1Clicks || 0) + 1; }, true);";
        page.add_init_script(counter, STEP).await.map_err(|e| fail("page", e))?;
    }

    let started = Instant::now();
    page.goto(&format!("{allowed}{FORM_PATH}"), WaitUntil::DomContentLoaded, STEP)
        .await
        .map_err(|e| fail("navigate", e))?;
    rec.phase("navigate", started);

    // Read the page text (body innerText) and check the form is really there.
    let started = Instant::now();
    let body = page
        .inner_text(&Selector::new("body"), STEP)
        .await
        .map_err(|e| fail("read_text", e))?;
    rec.phase("read_text", started);
    if !body.contains("City") {
        return Err(fail("read_text", format!("page text has no 'City' ({} chars)", body.len())));
    }

    // Locator for the labelled input. Label-based locator (fluxwright `get_by_label`); strict, so
    // two matches would be an error rather than a silent first-match.
    let city = Selector::new(Selector::label("City", true)).strict(true);
    let started = Instant::now();
    page.fill(&city, "Leeds", STEP).await.map_err(|e| fail("fill", e))?;
    rec.phase("fill", started);

    // Role locator for the button named Save (`get_by_role('button', name)`), strict.
    let save = Selector::new(Selector::role("button", Some("Save"), true)).strict(true);
    let started = Instant::now();
    page.click(&save, STEP).await.map_err(|e| fail("click", e))?;
    rec.phase("click", started);

    // Wait for the server-confirmed heading. The fixture renders it only after the POST answers.
    let saved = Selector::new(Selector::role("heading", Some("Saved"), true)).strict(true);
    let started = Instant::now();
    page.wait_for_selector_state(&saved, WaitState::Visible, STEP)
        .await
        .map_err(|e| fail("wait_saved", e))?;
    rec.phase("wait_saved", started);

    let confirmation = page
        .inner_text(&Selector::new("#out"), STEP)
        .await
        .map_err(|e| fail("wait_saved", e))?;
    if diagnose {
        let clicks = page.evaluate("window.__d1Clicks || 0", STEP).await.map_err(|e| fail("wait_saved", e))?;
        rec.page_clicks = Some(clicks);
    }
    Ok(confirmation)
}

/// Finds Chrome's main process as a direct child of this process with comm "chrome".
fn find_chrome_child() -> Option<u32> {
    let me = std::process::id();
    all_pids().into_iter().find(|&pid| {
        matches!(proc_stat(pid), Some(s) if s.ppid == me && s.comm == "chrome")
    })
}

/// Processes of ours still alive: in Chrome's process group, or with this run's profile dir in
/// their command line. Zombies are excluded (dead, awaiting reap).
async fn wait_for_tree_gone(chrome_pid: Option<u32>, profile_dir: Option<&str>) -> Vec<String> {
    let deadline = Instant::now() + REAP_CAP;
    loop {
        let found = survivors(chrome_pid, profile_dir);
        if found.is_empty() || Instant::now() >= deadline {
            return found;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
}

fn survivors(chrome_pid: Option<u32>, profile_dir: Option<&str>) -> Vec<String> {
    let me = std::process::id();
    let mut out = Vec::new();
    for pid in all_pids() {
        if pid == me {
            continue;
        }
        let Some(stat) = proc_stat(pid) else { continue };
        if stat.state == 'Z' {
            continue;
        }
        let in_group = chrome_pid.is_some_and(|c| stat.pgrp == c);
        let cmdline = std::fs::read(format!("/proc/{pid}/cmdline")).unwrap_or_default();
        let cmdline = String::from_utf8_lossy(&cmdline).replace('\0', " ");
        let has_profile = profile_dir.is_some_and(|p| cmdline.contains(p));
        if in_group || has_profile {
            out.push(format!("pid={pid} state={} comm={} cmd={}", stat.state, stat.comm, cmdline.trim()));
        }
    }
    out
}

struct Stat {
    comm: String,
    state: char,
    ppid: u32,
    pgrp: u32,
}

/// Parses /proc/<pid>/stat: "pid (comm) state ppid pgrp ...". The comm may contain spaces or
/// parentheses, so split at the first '(' and the last ')'.
fn proc_stat(pid: u32) -> Option<Stat> {
    let s = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    let open = s.find('(')?;
    let close = s.rfind(')')?;
    let comm = s[open + 1..close].to_string();
    let mut fields = s[close + 2..].split_whitespace();
    let state = fields.next()?.chars().next()?;
    let ppid = fields.next()?.parse().ok()?;
    let pgrp = fields.next()?.parse().ok()?;
    Some(Stat { comm, state, ppid, pgrp })
}

fn all_pids() -> Vec<u32> {
    std::fs::read_dir("/proc")
        .map(|dir| {
            dir.filter_map(|e| e.ok()?.file_name().to_str()?.parse().ok())
                .collect()
        })
        .unwrap_or_default()
}

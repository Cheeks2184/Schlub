//! `schlub doctor`: can this host run Schlub, with which browser, and if not, what
//! exactly should the operator do?
//!
//! Doctor is an operator tool: unlike agent-facing results it shows host paths.
//! It never installs, downloads, updates or downgrades anything, and never visits
//! a site: the optional launch check opens `about:blank` in a fresh disposable
//! profile with every origin blocked, runs every capability check and tears the
//! browser down again.

use std::sync::Arc;
use std::time::Duration;

use serde::Serialize;
use serde_json::{Value, json};
use tokio::time::Instant;

use crate::compat::detect::{self, Choice};
use crate::compat::{self, Manifest, RunPolicy, Status};
use crate::exec::ms;
use crate::policy::OriginPolicy;
use crate::runtime::{self, RunConfig};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Level {
    Ok,
    Info,
    Warn,
    Fail,
}

#[derive(Debug, Clone, Serialize)]
pub struct Item {
    pub name: &'static str,
    pub level: Level,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub remedy: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    /// ok, warn or fail: whether Schlub can run with the selected browser.
    pub status: Level,
    pub schlub: &'static str,
    pub manifest: Value,
    pub checks: Vec<Item>,
    /// Installed browsers Schlub recognizes, with version-based status.
    pub browsers: Vec<Value>,
    /// Full compatibility verdict for the selected browser, after the launch
    /// check when it ran.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub compatibility: Option<Value>,
    /// Whether the launch check ran. Without it (`--no-launch`, or a refusal
    /// before launch), an `ok` status says nothing about the sandbox.
    pub launch_checked: bool,
}

impl Report {
    /// CLI exit status: 0 usable (possibly with warnings), 4 not usable.
    pub fn exit_code(&self) -> i32 {
        if self.status == Level::Fail { 4 } else { 0 }
    }
}

fn item(name: &'static str, level: Level, message: impl Into<String>, remedy: Option<String>) -> Item {
    Item { name, level, message: message.into(), remedy }
}

fn platform() -> Item {
    let (os, arch) = (std::env::consts::OS, std::env::consts::ARCH);
    if os == "linux" && arch == "x86_64" {
        item("platform", Level::Ok, format!("{os} {arch}"), None)
    } else {
        item("platform", Level::Warn, format!("{os} {arch} is untested; Linux x86-64 is the tested platform."), None)
    }
}

/// Whether this process runs inside a container (Docker, Podman, Kubernetes, LXC).
fn in_container() -> bool {
    if std::path::Path::new("/.dockerenv").exists() || std::path::Path::new("/run/.containerenv").exists() {
        return true;
    }
    std::fs::read_to_string("/proc/1/cgroup").is_ok_and(|c| cgroup_says_container(&c))
}

fn cgroup_says_container(cgroup: &str) -> bool {
    ["docker", "kubepods", "containerd", "libpod", "lxc"].iter().any(|k| cgroup.contains(k))
}

/// Whether a seccomp filter applies to this process (`Seccomp: 2`). Docker's
/// default filter refuses unprivileged user-namespace creation, which Chrome's
/// sandbox needs; the browser inherits the filter from us.
fn seccomp_filtered() -> bool {
    std::fs::read_to_string("/proc/self/status").is_ok_and(|s| status_says_filtered(&s))
}

fn status_says_filtered(status: &str) -> bool {
    status.lines().any(|l| l.starts_with("Seccomp:") && l.split_whitespace().nth(1) == Some("2"))
}

/// Remedy for a browser that could not start its sandbox. In a filtered container
/// the browser is usually fine and the container's system-call filter is the
/// cause, so pointing at the browser would send the operator in a circle.
fn sandbox_remedy() -> String {
    if in_container() && seccomp_filtered() {
        "This is a container whose system-call filter blocks the user namespaces the browser sandbox needs. \
         Start it with a seccomp profile that allows them (or --security-opt seccomp=unconfined); see docs/guide.md#containers. \
         Never disable the browser sandbox itself."
            .into()
    } else {
        "Use a packaged Google Chrome or distribution Chromium whose sandbox works on this host (see docs/guide.md#troubleshooting). \
         Never disable the sandbox."
            .into()
    }
}

fn user_namespaces() -> Item {
    let read = |p: &str| std::fs::read_to_string(p).ok().map(|s| s.trim().to_string());
    if in_container() && seccomp_filtered() {
        // Informational: some runtimes' filters allow user namespaces. The launch
        // check decides, and its remedy names the container when it fails.
        return item(
            "user_namespaces",
            Level::Info,
            "Running in a container with a system-call filter. Docker's default filter blocks the user namespaces the browser sandbox needs; the launch check will tell.",
            None,
        );
    }
    match read("/proc/sys/kernel/apparmor_restrict_unprivileged_userns").as_deref() {
        Some("1") => item(
            "user_namespaces",
            Level::Info,
            "AppArmor restricts unprivileged user namespaces. Packaged Google Chrome is allowed by its AppArmor profile; downloaded builds such as Chrome for Testing need a setuid sandbox helper or a matching profile.",
            None,
        ),
        _ => item("user_namespaces", Level::Ok, "Unprivileged user namespaces are available to the browser sandbox.", None),
    }
}

fn temp_dir() -> Item {
    match crate::engine::launch::DataRoot::create() {
        Ok(mut root) => {
            root.remove();
            item("temp_dir", Level::Ok, format!("Private data roots can be created in {}.", std::env::temp_dir().display()), None)
        }
        Err(e) => item(
            "temp_dir",
            Level::Fail,
            format!("Cannot create a private data root in {}: {e}.", std::env::temp_dir().display()),
            Some("Set TMPDIR to a short, writable directory such as /tmp.".into()),
        ),
    }
}

fn font_cache() -> Item {
    match crate::engine::launch::font_cache_dir() {
        Some(p) => item("font_cache", Level::Ok, format!("Shared font cache at {}.", p.display()), None),
        None => item(
            "font_cache",
            Level::Warn,
            "No usable shared font cache; each launch will rebuild it (about 230 ms slower).",
            Some("Make sure $XDG_CACHE_HOME (or ~/.cache) is a private directory you own.".into()),
        ),
    }
}

/// Leftovers of Schlub processes that were killed (S5): proven ones can be
/// removed with `schlub cleanup`; unproven ones are only mentioned.
fn leftovers() -> Item {
    let dir = std::env::temp_dir();
    match crate::cleanup::scan(&dir) {
        Ok(s) if !s.leftovers.is_empty() => item(
            "leftovers",
            Level::Warn,
            format!(
                "{} private folder(s) in {} belong to Schlub processes that ended abruptly ({} browser process(es) still running).",
                s.leftovers.len(),
                dir.display(),
                s.leftovers.iter().map(|(_, p)| p.len()).sum::<usize>()
            ),
            Some("Run `schlub cleanup` (add --dry-run to see what it would remove first).".into()),
        ),
        Ok(s) if !s.unproven.is_empty() => item(
            "leftovers",
            Level::Info,
            format!(
                "{} folder(s) named schlub-* in {} have no record of their owner, so cleanup leaves them alone.",
                s.unproven.len(),
                dir.display()
            ),
            Some("`schlub cleanup --dry-run` lists them; remove them by hand once you know no Schlub process uses them.".into()),
        ),
        Ok(_) => item("leftovers", Level::Ok, "Nothing left behind by earlier runs.", None),
        Err(e) => item("leftovers", Level::Info, format!("Could not look for leftovers in {}: {e}.", dir.display()), None),
    }
}

/// Run every check. `launch` adds a real browser start with capability checks.
pub async fn run(choice: &Choice, launch: bool) -> Report {
    let m = Manifest::embedded();
    let mut checks = vec![platform(), user_namespaces(), temp_dir(), font_cache(), leftovers()];

    let survey = detect::survey(m);
    let browsers: Vec<Value> = survey
        .iter()
        .map(|f| json!({"engine": f.engine, "channel": f.channel, "path": f.path, "version": f.version, "status": f.status}))
        .collect();
    let compatible: Vec<Value> = survey
        .iter()
        .filter(|f| f.assessment.as_ref().is_some_and(|a| a.policy != RunPolicy::Refuse))
        .map(|f| json!({"engine": f.engine, "version": f.version, "status": f.status}))
        .collect();

    let selected = match detect::select(choice) {
        Ok(s) => s,
        Err(message) => {
            // Doctor is operator-facing, so it may name the path the operator chose.
            let message = match choice {
                Choice::Path(p) => format!("There is no executable browser program at {}.", p.display()),
                _ => message,
            };
            checks.push(item(
                "browser",
                Level::Fail,
                message,
                Some(if compatible.is_empty() {
                    "Install Google Chrome (stable) from Google's package repository, or pass --engine /path/to/chrome.".into()
                } else {
                    "Select one of the compatible browsers listed below with --engine.".into()
                }),
            ));
            return finish(checks, browsers, None, m);
        }
    };
    checks.push(item(
        "browser",
        Level::Ok,
        format!("Selected {} ({}) at {}.", selected.id, selected.channel, selected.path.display()),
        None,
    ));

    // Version-only verdict first; it decides whether a launch is even attempted.
    let line = detect::version_of(&selected.path, Duration::from_secs(5));
    let mut assessment = compat::classify(line.as_deref().unwrap_or(""), None, m);
    let others: Vec<Value> = compatible.iter().filter(|c| c["engine"] != json!(selected.id)).cloned().collect();
    assessment.suggest(others);
    if assessment.policy == RunPolicy::Refuse || !launch {
        checks.push(version_item(&assessment, launch));
        if !launch && assessment.policy != RunPolicy::Refuse {
            checks.push(item(
                "launch",
                Level::Info,
                "Not started (--no-launch), so the sandbox and capability checks did not run.",
                Some("Run `schlub doctor` without --no-launch to test them.".into()),
            ));
        }
        return finish(checks, browsers, Some(assessment.to_value()), m);
    }

    // Launch check: sandbox, protocol, and every capability, on about:blank.
    let cfg = RunConfig {
        engine: Choice::Path(selected.path.clone()),
        policy: Arc::new(OriginPolicy::default()),
        always_check: true,
        experiments: Default::default(),
        grants: Default::default(),
    };
    let started = Instant::now();
    let deadline = started + crate::limits::LAUNCH_BUDGET + Duration::from_secs(5);
    let (_tx, mut cancel) = tokio::sync::watch::channel(false);
    match runtime::open(&cfg, deadline, &mut cancel).await {
        Ok(live) => {
            let launch_ms = live.launch_ms;
            let a = live.engine.assessment.clone();
            let ev = live.engine.sandbox;
            let how = if ev.by_inheritance > 0 { ", isolated through the setuid sandbox helper" } else { "" };
            let cleanup = live.close().await;
            checks.push(item(
                "launch",
                Level::Ok,
                format!("The browser started sandboxed ({} sandboxed helper processes{how}) in {launch_ms} ms.", ev.sandboxed),
                None,
            ));
            checks.push(version_item(&a, true));
            checks.push(if cleanup.remaining == 0 && cleanup.data_removed {
                item("cleanup", Level::Ok, format!("Closed cleanly in {} ms.", ms(started.elapsed()).saturating_sub(launch_ms)), None)
            } else {
                item(
                    "cleanup",
                    Level::Warn,
                    format!("{} process(es) or the data root survived cleanup.", cleanup.remaining),
                    Some("Report this with the output of `schlub doctor --json`.".into()),
                )
            });
            finish(checks, browsers, Some(a.to_value()), m)
        }
        Err(f) => {
            let detail = f.error.detail.as_ref().and_then(|d| d.get("compatibility")).cloned();
            let remedy = match f.error.code {
                crate::protocol::outcome::ErrorCode::SandboxUnavailable => Some(sandbox_remedy()),
                crate::protocol::outcome::ErrorCode::EngineIncompatible => {
                    detail.as_ref().and_then(|d| d["remedy"]["message"].as_str()).map(str::to_string)
                }
                _ => None,
            };
            checks.push(item("launch", Level::Fail, f.error.message.clone(), remedy));
            finish(checks, browsers, detail.or(Some(assessment.to_value())), m)
        }
    }
}

fn version_item(a: &compat::Assessment, launched: bool) -> Item {
    let level = match (a.status, a.policy) {
        (_, RunPolicy::Refuse) => Level::Fail,
        (Status::Tested | Status::Supported, _) => Level::Ok,
        (Status::Unverified, RunPolicy::AllowAfterChecks) if !launched => Level::Warn,
        (Status::Unverified, _) => Level::Warn,
        _ => Level::Warn,
    };
    let checked = if a.checks.is_empty() { "" } else { " All capability checks passed." };
    let message = format!("{} [{}]{}", a.reason, serde_json::to_value(a.status).unwrap_or_default().as_str().unwrap_or(""), checked);
    let remedy = (a.remedy.action != compat::RemedyAction::None || level != Level::Ok).then(|| a.remedy.message.clone());
    item("compatibility", level, message, remedy)
}

fn finish(checks: Vec<Item>, browsers: Vec<Value>, compatibility: Option<Value>, m: &Manifest) -> Report {
    let status = checks.iter().map(|c| c.level).filter(|l| *l != Level::Info).max().unwrap_or(Level::Ok);
    let launch_checked = checks.iter().any(|c| c.name == "launch" && c.level != Level::Info);
    Report { status, schlub: env!("CARGO_PKG_VERSION"), manifest: m.summary(), checks, browsers, compatibility, launch_checked }
}

/// Human-readable rendering for the terminal.
pub fn render(r: &Report) -> String {
    let mut out = String::new();
    let mark = |l: Level| match l {
        Level::Ok => "ok  ",
        Level::Info => "info",
        Level::Warn => "warn",
        Level::Fail => "FAIL",
    };
    out.push_str(&format!("Schlub {} · compatibility manifest revision {}\n\n", r.schlub, r.manifest["revision"].as_u64().unwrap_or(0)));
    for c in &r.checks {
        out.push_str(&format!("[{}] {:<15} {}\n", mark(c.level), c.name, c.message));
        if let Some(rem) = &c.remedy {
            out.push_str(&format!("       {:<15} → {}\n", "", rem));
        }
    }
    out.push_str("\nInstalled browsers:\n");
    if r.browsers.is_empty() {
        out.push_str("  none found at the known locations\n");
    }
    for b in &r.browsers {
        out.push_str(&format!(
            "  {:<17} {:<16} {:<12} {}\n",
            b["engine"].as_str().unwrap_or(""),
            b["version"].as_str().unwrap_or("unknown"),
            b["status"].as_str().unwrap_or(""),
            b["path"].as_str().unwrap_or("")
        ));
    }
    out.push_str(&format!(
        "\nResult: {}\n",
        match r.status {
            Level::Ok | Level::Info if !r.launch_checked => "installation looks ready; the browser was not started",
            Level::Warn if !r.launch_checked => "installation looks ready, with warnings; the browser was not started",
            Level::Ok | Level::Info => "ready",
            Level::Warn => "ready, with warnings",
            Level::Fail => "not ready",
        }
    ));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognizes_a_filtered_container() {
        assert!(status_says_filtered("Name:\tschlub\nSeccomp:\t2\nSeccomp_filters:\t1\n"));
        assert!(!status_says_filtered("Seccomp:\t0\n"));
        assert!(!status_says_filtered("Name:\tschlub\n"));
        assert!(cgroup_says_container("0::/system.slice/docker-3f2a.scope\n"));
        assert!(cgroup_says_container("12:pids:/kubepods/burstable/pod1\n"));
        assert!(!cgroup_says_container("0::/init.scope\n"));
    }

    #[test]
    fn a_skipped_launch_never_reads_as_ready() {
        let m = Manifest::embedded();
        let checks = vec![item("launch", Level::Info, "Not started", None)];
        let r = finish(checks, Vec::new(), None, m);
        assert!(!r.launch_checked);
        assert!(render(&r).contains("the browser was not started"));
        let r = finish(vec![item("launch", Level::Ok, "started", None)], Vec::new(), None, m);
        assert!(r.launch_checked);
        assert!(render(&r).ends_with("Result: ready\n"));
    }
}

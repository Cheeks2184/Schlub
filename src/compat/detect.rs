//! Finding browser installations and selecting one.
//!
//! Only real binaries at well-known system locations are considered, plus whatever
//! the operator names explicitly. There is no `$PATH` search, no wrapper script and
//! no download. The default selection is deterministic (first installed entry of
//! [`DEFAULT_ORDER`]); Schlub never switches to a different browser on its own when
//! the selected one is incompatible. It reports compatible alternatives instead.

use std::ffi::CString;
use std::io::Read;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use serde::Serialize;
use serde_json::{Value, json};

use super::{Assessment, Manifest, RunPolicy, Version, classify};

/// A known installation location. `id` is what operators pass to `--engine`.
#[derive(Debug, Clone, Copy)]
pub struct Known {
    pub id: &'static str,
    pub path: &'static str,
    pub channel: &'static str,
}

/// Every location Schlub recognizes, by installation ID.
pub const KNOWN: &[Known] = &[
    Known { id: "chrome", path: "/opt/google/chrome/chrome", channel: "stable" },
    Known { id: "chrome-beta", path: "/opt/google/chrome-beta/chrome", channel: "beta" },
    Known { id: "chrome-dev", path: "/opt/google/chrome-unstable/chrome", channel: "dev" },
    Known { id: "chrome-canary", path: "/opt/google/chrome-canary/chrome", channel: "canary" },
    Known { id: "chromium", path: "/usr/lib/chromium/chromium", channel: "distribution" },
    Known { id: "chromium-browser", path: "/usr/lib64/chromium-browser/chromium-browser", channel: "distribution" },
    Known { id: "chromium-browser", path: "/usr/lib/chromium-browser/chromium-browser", channel: "distribution" },
];

/// Default choice when nothing is selected: stable channels first. Development
/// channels (dev, canary) are only used when selected explicitly.
pub const DEFAULT_ORDER: &[&str] = &["chrome", "chrome-beta", "chromium", "chromium-browser"];

/// How the operator chose the browser.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Choice {
    /// No choice: use [`DEFAULT_ORDER`].
    Default,
    /// A known installation ID such as `chrome-beta`.
    Id(String),
    /// An explicit path to a browser binary.
    Path(PathBuf),
}

impl Choice {
    /// Parse an `--engine` / `SCHLUB_ENGINE` value: a path if it contains a slash,
    /// otherwise an installation ID.
    pub fn parse(s: &str) -> Result<Choice, String> {
        if s.is_empty() {
            return Err("the browser selection is empty".into());
        }
        if s.contains('/') {
            return Ok(Choice::Path(PathBuf::from(s)));
        }
        if KNOWN.iter().any(|k| k.id == s) {
            return Ok(Choice::Id(s.to_string()));
        }
        let mut ids: Vec<&str> = KNOWN.iter().map(|k| k.id).collect();
        ids.dedup();
        Err(format!("unknown browser {s:?}; use a path or one of: {}", ids.join(", ")))
    }
}

/// A resolved browser binary.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Selected {
    pub path: PathBuf,
    /// Installation ID, or "custom" for an explicit path.
    pub id: String,
    pub channel: &'static str,
}

pub fn is_executable_file(p: &Path) -> bool {
    let Ok(meta) = std::fs::metadata(p) else { return false };
    if !meta.is_file() {
        return false;
    }
    let Ok(c) = CString::new(p.as_os_str().as_bytes()) else { return false };
    // SAFETY: `c` is a valid NUL-terminated path; access(2) has no other requirements.
    unsafe { libc::access(c.as_ptr(), libc::X_OK) == 0 }
}

/// Installed known locations, in [`KNOWN`] order.
pub fn installed() -> Vec<Selected> {
    KNOWN
        .iter()
        .filter(|k| is_executable_file(Path::new(k.path)))
        .map(|k| Selected { path: PathBuf::from(k.path), id: k.id.to_string(), channel: k.channel })
        .collect()
}

/// Resolve a choice to a binary. Errors are operator-facing and contain no paths
/// other than one the operator supplied.
pub fn select(choice: &Choice) -> Result<Selected, String> {
    match choice {
        Choice::Path(p) => {
            if is_executable_file(p) {
                let known = KNOWN.iter().find(|k| Path::new(k.path) == p.as_path());
                Ok(Selected {
                    path: p.clone(),
                    id: known.map_or("custom", |k| k.id).to_string(),
                    channel: known.map_or("custom", |k| k.channel),
                })
            } else {
                // Agent-facing: no host path. `schlub doctor` adds it for the operator.
                Err("The selected browser program is missing or not executable. Run `schlub doctor` to list installed browsers.".into())
            }
        }
        Choice::Id(id) => installed()
            .into_iter()
            .find(|s| &s.id == id)
            .ok_or_else(|| format!("The browser installation {id:?} is not installed. Run `schlub doctor` to list installed browsers.")),
        Choice::Default => {
            let all = installed();
            DEFAULT_ORDER.iter().find_map(|id| all.iter().find(|s| s.id == *id).cloned()).ok_or_else(|| {
                "No supported Chromium browser was found. Install Google Chrome or Chromium, or select one with --engine.".to_string()
            })
        }
    }
}

/// Run `<browser> --version` without starting a browser. The environment is
/// cleared, output is bounded and the process is killed after `timeout`.
/// Returns the trimmed first line, e.g. "Google Chrome 159.0.8154.112".
pub fn version_of(path: &Path, timeout: Duration) -> Option<String> {
    let mut child = Command::new(path)
        .arg("--version")
        .env_clear()
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .process_group(0)
        .spawn()
        .ok()?;
    let started = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(s)) => break Some(s),
            Ok(None) if started.elapsed() < timeout => std::thread::sleep(Duration::from_millis(5)),
            _ => break None,
        }
    };
    if status.is_none() {
        // SAFETY: killpg on the group of our own child, created by process_group(0).
        unsafe { libc::killpg(child.id() as i32, libc::SIGKILL) };
        let _ = child.wait();
        return None;
    }
    let mut out = Vec::new();
    child.stdout.take()?.take(4096).read_to_end(&mut out).ok()?;
    let line = String::from_utf8_lossy(&out).lines().next()?.trim().to_string();
    (!line.is_empty()).then_some(line)
}

/// One installation with its pre-launch (version-only) compatibility.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Found {
    pub engine: String,
    pub channel: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version: Option<Version>,
    pub status: super::Status,
    #[serde(skip)]
    pub path: PathBuf,
    #[serde(skip)]
    pub assessment: Option<Assessment>,
}

/// Every installed known browser with its version and version-based status.
/// Capability checks need a launch and are left to `doctor`.
pub fn survey(m: &Manifest) -> Vec<Found> {
    installed()
        .into_iter()
        .map(|s| {
            let line = version_of(&s.path, Duration::from_secs(5));
            let a = classify(line.as_deref().unwrap_or(""), None, m);
            Found { engine: s.id, channel: s.channel, version: a.version, status: a.status, path: s.path, assessment: Some(a) }
        })
        .collect()
}

/// Compatible alternatives to `current` for a refusal message (IDs, never paths).
pub fn alternatives(current: &Path, m: &Manifest) -> Vec<Value> {
    survey(m)
        .into_iter()
        .filter(|f| f.path != current && f.assessment.as_ref().is_some_and(|a| a.policy != RunPolicy::Refuse))
        .map(|f| json!({"engine": f.engine, "version": f.version, "status": f.status}))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_choices() {
        assert_eq!(Choice::parse("chrome-beta"), Ok(Choice::Id("chrome-beta".into())));
        assert_eq!(Choice::parse("/opt/x/chrome"), Ok(Choice::Path("/opt/x/chrome".into())));
        assert_eq!(Choice::parse("./chrome"), Ok(Choice::Path("./chrome".into())));
        assert!(Choice::parse("firefox").unwrap_err().contains("chrome-beta"));
        assert!(Choice::parse("").is_err());
    }

    #[test]
    fn explicit_paths_must_be_executable() {
        assert!(select(&Choice::Path("/nonexistent/chrome".into())).is_err());
        assert!(select(&Choice::Path("/etc/hostname".into())).is_err());
    }

    #[test]
    fn version_probe_handles_non_browsers() {
        // A binary that prints nothing recognizable still returns its first line or None.
        assert_eq!(version_of(Path::new("/nonexistent"), Duration::from_secs(1)), None);
        let t = Instant::now();
        // `sleep --version` exits quickly; a hanging binary is bounded by the timeout.
        let _ = version_of(Path::new("/usr/bin/sleep"), Duration::from_millis(500));
        assert!(t.elapsed() < Duration::from_secs(2));
    }
}

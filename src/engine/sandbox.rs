//! Independent verification that the browser's renderer sandbox is active.
//!
//! We never pass a flag that disables the sandbox, but a misconfigured host could
//! still leave Chromium unsandboxed (for example a build that silently falls back).
//! So after launch we check the kernel's view instead of trusting the browser:
//! at least one descendant must run under a seccomp-BPF filter (`Seccomp: 2`) *and*
//! in a different network namespace from the browser main process. Both properties
//! hold for Chromium's renderer sandbox on Linux whether it uses user namespaces or
//! the setuid helper. If they cannot be observed, the job stops with
//! `sandbox_unavailable`; there is no fallback.

use std::time::Duration;

use tokio::time::Instant;

use super::process::descendants;

#[derive(Debug, Clone, Copy, Default)]
pub struct SandboxEvidence {
    /// Descendants that are both seccomp-filtered and network-isolated.
    pub sandboxed: usize,
    pub inspected: usize,
}

fn seccomp_mode(pid: i32) -> Option<u8> {
    let status = std::fs::read_to_string(format!("/proc/{pid}/status")).ok()?;
    status.lines().find_map(|l| l.strip_prefix("Seccomp:")).and_then(|v| v.trim().parse().ok())
}

fn netns(pid: i32) -> Option<std::path::PathBuf> {
    std::fs::read_link(format!("/proc/{pid}/ns/net")).ok()
}

/// One inspection of the current tree.
pub fn inspect(browser_pid: i32) -> SandboxEvidence {
    let Some(browser_ns) = netns(browser_pid) else { return SandboxEvidence::default() };
    let kids = descendants(browser_pid);
    let sandboxed = kids.iter().filter(|&&pid| seccomp_mode(pid) == Some(2) && netns(pid).is_some_and(|ns| ns != browser_ns)).count();
    SandboxEvidence { sandboxed, inspected: kids.len() }
}

/// Poll until a sandboxed renderer is observed or `deadline` passes. Renderer
/// processes start asynchronously, so a short wait after attaching is normal.
pub async fn verify(browser_pid: i32, deadline: Instant) -> Result<SandboxEvidence, SandboxEvidence> {
    loop {
        let ev = inspect(browser_pid);
        if ev.sandboxed > 0 {
            return Ok(ev);
        }
        if Instant::now() >= deadline {
            return Err(ev);
        }
        tokio::time::sleep(Duration::from_millis(15)).await;
    }
}

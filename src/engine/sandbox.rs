//! Independent verification that the browser's renderer sandbox is active.
//!
//! We never pass a flag that disables the sandbox, but a misconfigured host could
//! still leave Chromium unsandboxed (for example a build that silently falls back).
//! So after launch we check the kernel's view instead of trusting the browser: at
//! least one descendant must run under a seccomp-BPF filter (`Seccomp: 2`) *and* in
//! a network namespace other than the browser main process's. If that cannot be
//! observed, the job stops with `sandbox_unavailable`; there is no fallback.
//!
//! The network namespace is established in one of two ways, both read from /proc:
//!
//! 1. **Directly**: the process's `/proc/<pid>/ns/net` differs from the browser's.
//!    This is what the user-namespace sandbox (packaged Chrome on Ubuntu, allowed
//!    by its AppArmor profile) shows.
//! 2. **By inheritance**: with the setuid `chrome-sandbox` helper (Chrome for
//!    Testing, unpacked channel builds), sandboxed processes are non-dumpable, so
//!    their `ns/net` link is unreadable to us. Their `/proc/<pid>/status` stays
//!    readable. Then the process must be seccomp-filtered, sit in a nested PID
//!    namespace (`NSpid` has more levels than the browser's), and have an ancestor
//!    inside the browser tree, itself in a nested PID namespace, whose network
//!    namespace *is* readable and differs from the browser's. Namespaces are
//!    inherited at fork; leaving one needs `setns`/`unshare` privileges that an
//!    unprivileged, seccomp-filtered descendant does not have. Observed on Chrome
//!    for Testing 125–159 and Chrome beta, dev and canary unpacked with a
//!    setuid helper (evidence/s2/compat).
//!
//! An unreadable namespace with no isolated ancestor never counts.

use std::time::Duration;

use tokio::time::Instant;

use super::process::descendant_tree;

#[derive(Debug, Clone, Copy, Default)]
pub struct SandboxEvidence {
    /// Descendants that are both seccomp-filtered and network-isolated.
    pub sandboxed: usize,
    /// Of those, how many were shown isolated through an ancestor (setuid helper).
    pub by_inheritance: usize,
    pub inspected: usize,
}

/// What /proc tells us about one process. `None` means unreadable.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Facts {
    pid: i32,
    ppid: i32,
    seccomp: Option<u8>,
    netns: Option<String>,
    /// Number of PID namespace levels (`NSpid` entries).
    pid_depth: Option<usize>,
}

fn facts(pid: i32, ppid: i32) -> Facts {
    let status = std::fs::read_to_string(format!("/proc/{pid}/status")).unwrap_or_default();
    let field = |name: &str| status.lines().find_map(|l| l.strip_prefix(name)).map(str::trim);
    Facts {
        pid,
        ppid,
        seccomp: field("Seccomp:").and_then(|v| v.parse().ok()),
        netns: std::fs::read_link(format!("/proc/{pid}/ns/net")).ok().map(|p| p.to_string_lossy().into_owned()),
        pid_depth: field("NSpid:").map(|v| v.split_whitespace().count()).filter(|n| *n > 0),
    }
}

/// The decision, on facts alone (unit-tested below).
fn judge(browser: &Facts, tree: &[Facts]) -> SandboxEvidence {
    let mut ev = SandboxEvidence { inspected: tree.len(), ..Default::default() };
    let (Some(browser_ns), Some(browser_depth)) = (&browser.netns, browser.pid_depth) else { return ev };
    let by_pid = |pid: i32| tree.iter().find(|f| f.pid == pid);
    let nested = |f: &Facts| f.pid_depth.is_some_and(|d| d > browser_depth);
    let isolated_ancestor = |f: &Facts| {
        let mut cur = by_pid(f.ppid);
        // The tree is finite and parent links point upward; the bound guards
        // against a pid reused into a cycle between two /proc reads.
        for _ in 0..tree.len() {
            let Some(a) = cur else { return false };
            if nested(a) && a.netns.as_ref().is_some_and(|ns| ns != browser_ns) {
                return true;
            }
            cur = by_pid(a.ppid);
        }
        false
    };
    for f in tree.iter().filter(|f| f.seccomp == Some(2)) {
        match &f.netns {
            Some(ns) if ns != browser_ns => ev.sandboxed += 1,
            Some(_) => {}
            None if nested(f) && isolated_ancestor(f) => {
                ev.sandboxed += 1;
                ev.by_inheritance += 1;
            }
            None => {}
        }
    }
    ev
}

/// One inspection of the current tree.
pub fn inspect(browser_pid: i32) -> SandboxEvidence {
    let browser = facts(browser_pid, 0);
    let tree: Vec<Facts> = descendant_tree(browser_pid).into_iter().map(|(pid, ppid)| facts(pid, ppid)).collect();
    judge(&browser, &tree)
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

#[cfg(test)]
mod tests {
    use super::*;

    fn f(pid: i32, ppid: i32, seccomp: u8, netns: Option<&str>, depth: usize) -> Facts {
        Facts { pid, ppid, seccomp: Some(seccomp), netns: netns.map(str::to_string), pid_depth: Some(depth) }
    }
    const HOST: &str = "net:[1]";
    fn browser() -> Facts {
        f(100, 1, 0, Some(HOST), 1)
    }

    #[test]
    fn user_namespace_sandbox_is_seen_directly() {
        let tree = [f(101, 100, 0, Some(HOST), 1), f(102, 101, 2, Some("net:[9]"), 2)];
        let ev = judge(&browser(), &tree);
        assert_eq!((ev.sandboxed, ev.by_inheritance), (1, 0));
    }

    #[test]
    fn setuid_helper_sandbox_is_seen_through_its_zygote() {
        // Shape observed with Chrome for Testing 159 and a setuid chrome-sandbox.
        let tree = [
            f(101, 100, 0, Some(HOST), 1),      // zygote
            f(102, 100, 2, Some(HOST), 1),      // gpu process: filtered, not isolated
            f(103, 101, 0, Some("net:[9]"), 2), // sandboxed zygote, readable
            f(104, 103, 0, None, 2),            // non-dumpable zygote
            f(105, 104, 2, None, 2),            // renderer
        ];
        let ev = judge(&browser(), &tree);
        assert_eq!((ev.sandboxed, ev.by_inheritance), (1, 1));
    }

    #[test]
    fn filtered_processes_in_the_browser_namespace_do_not_count() {
        let tree = [f(101, 100, 2, Some(HOST), 1), f(102, 100, 2, Some(HOST), 1)];
        assert_eq!(judge(&browser(), &tree).sandboxed, 0);
    }

    #[test]
    fn unreadable_namespaces_need_an_isolated_ancestor() {
        // Unreadable, nested, filtered, but every readable ancestor shares the
        // browser's network namespace.
        let tree = [f(101, 100, 0, Some(HOST), 2), f(102, 101, 2, None, 2)];
        assert_eq!(judge(&browser(), &tree).sandboxed, 0);
        // Isolated ancestor, but the process itself is not in a nested PID namespace.
        let tree = [f(101, 100, 0, Some("net:[9]"), 2), f(102, 101, 2, None, 1)];
        assert_eq!(judge(&browser(), &tree).sandboxed, 0);
        // Isolated ancestor that is not itself in a nested PID namespace.
        let tree = [f(101, 100, 0, Some("net:[9]"), 1), f(102, 101, 2, None, 2)];
        assert_eq!(judge(&browser(), &tree).sandboxed, 0);
        // No seccomp filter.
        let tree = [f(101, 100, 0, Some("net:[9]"), 2), f(102, 101, 0, None, 2)];
        assert_eq!(judge(&browser(), &tree).sandboxed, 0);
    }

    #[test]
    fn an_unreadable_browser_proves_nothing() {
        let b = Facts { netns: None, ..browser() };
        let tree = [f(102, 100, 2, Some("net:[9]"), 2)];
        assert_eq!(judge(&b, &tree).sandboxed, 0);
    }
}

//! Ownership and teardown of the browser process tree.
//!
//! Invariants:
//!
//! * The controller marks itself a **child subreaper** at startup, so when the
//!   browser main process dies its orphaned helpers are re-parented to us instead of
//!   init. We can then find and reap every owned process, and nothing unrelated.
//! * The browser main process is not reaped until its process group has been
//!   signalled. While it is unreaped (alive or zombie) its PID, which is also the
//!   group ID, cannot be recycled, so `killpg` can never hit a stranger.
//! * Exit is observed through a pidfd (Linux >= 5.3), which is event-driven and
//!   immune to PID reuse.
//! * Nothing is ever killed by a stale PID read from disk or from a client.

use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::time::Duration;

use tokio::io::Interest;
use tokio::io::unix::AsyncFd;
use tokio::time::Instant;

/// Mark this process as a child subreaper (see module docs). Call once at startup.
pub fn become_subreaper() -> std::io::Result<()> {
    // SAFETY: plain prctl with integer arguments.
    if unsafe { libc::prctl(libc::PR_SET_CHILD_SUBREAPER, 1, 0, 0, 0) } != 0 {
        return Err(std::io::Error::last_os_error());
    }
    Ok(())
}

/// The browser main process, owned until reaped.
#[derive(Debug)]
pub struct BrowserProcess {
    pid: i32,
    pidfd: AsyncFd<OwnedFd>,
    reaped: bool,
}

/// Evidence from teardown.
#[derive(Debug, Default, Clone, Copy)]
pub struct Teardown {
    /// The main process had exited before we signalled anything.
    pub exited_on_its_own: bool,
    pub killed: usize,
    pub remaining: usize,
}

impl BrowserProcess {
    pub fn adopt(pid: i32) -> std::io::Result<BrowserProcess> {
        // SAFETY: pidfd_open takes a pid and flags; it returns a new fd or -1.
        let fd = unsafe { libc::syscall(libc::SYS_pidfd_open, pid, 0) };
        if fd < 0 {
            return Err(std::io::Error::last_os_error());
        }
        // SAFETY: the syscall returned a fresh descriptor that we now own.
        let owned = unsafe { OwnedFd::from_raw_fd(fd as i32) };
        // SAFETY: `owned` is a valid pidfd that AsyncFd now owns exclusively; it is
        // neither closed nor replaced while registered.
        let pidfd = unsafe { AsyncFd::register_with_interest(owned, Interest::READABLE)? };
        Ok(BrowserProcess { pid, pidfd, reaped: false })
    }

    pub fn pid(&self) -> i32 {
        self.pid
    }

    /// Has the main process exited (without reaping it)?
    pub fn has_exited(&self) -> bool {
        let mut info: libc::siginfo_t = unsafe_zeroed_siginfo();
        // SAFETY: waitid with WNOWAIT|WNOHANG only inspects; `info` is valid storage.
        let r = unsafe {
            libc::waitid(
                libc::P_PIDFD,
                self.pidfd.get_ref().as_raw_fd() as libc::id_t,
                &mut info,
                libc::WEXITED | libc::WNOHANG | libc::WNOWAIT,
            )
        };
        // SAFETY: si_pid is valid to read for a waitid result.
        r == 0 && unsafe { info.si_pid() } != 0
    }

    /// Wait until the main process exits or `deadline` passes. Does not reap.
    pub async fn wait_exit(&self, deadline: Instant) -> bool {
        if self.has_exited() {
            return true;
        }
        matches!(tokio::time::timeout_at(deadline, self.pidfd.readable()).await, Ok(Ok(_)))
    }

    /// Tear down everything we own, within `grace`. Order matters: signal the group
    /// while the leader is unreaped, kill any adopted orphans, then reap.
    pub async fn teardown(&mut self, grace: Duration) -> Teardown {
        let deadline = Instant::now() + grace;
        let mut t = Teardown { exited_on_its_own: self.has_exited(), ..Teardown::default() };
        // Count what is genuinely still running (zombies are already dead) so the
        // cleanup record distinguishes a clean exit from a forced one.
        let mut live: Vec<i32> = descendants(self.pid);
        live.extend(own_children());
        if !t.exited_on_its_own {
            live.push(self.pid);
        }
        live.sort_unstable();
        live.dedup();
        t.killed = live.iter().filter(|p| !is_zombie(**p)).count();
        if !self.reaped {
            // SAFETY: the group leader is our unreaped child, so this group ID is ours.
            unsafe { libc::killpg(self.pid, libc::SIGKILL) };
        }
        loop {
            // Orphaned helpers re-parented to us (we are a subreaper). Each is our
            // unreaped child, so its PID is stable while we signal it.
            for pid in own_children() {
                if pid != self.pid {
                    // SAFETY: plain kill on our own unreaped child.
                    unsafe { libc::kill(pid, libc::SIGKILL) };
                }
            }
            self.reap_all();
            let remaining = own_children().len();
            if remaining == 0 || Instant::now() >= deadline {
                t.remaining = remaining;
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        t
    }

    /// Reap the leader (if exited) and any exited adopted orphans. Never blocks.
    fn reap_all(&mut self) {
        loop {
            let mut status = 0;
            // SAFETY: non-blocking waitpid on any child of ours.
            let r = unsafe { libc::waitpid(-1, &mut status, libc::WNOHANG) };
            if r <= 0 {
                break;
            }
            if r == self.pid {
                self.reaped = true;
            }
        }
    }
}

/// Last-resort cleanup when a `BrowserProcess` is dropped without `teardown` (for
/// example a launch abandoned on cancellation). Synchronous and bounded: kill the
/// group while the leader is unreaped, kill adopted orphans, reap for up to 2 s.
/// A panic with `panic = "abort"` skips this; the parent-death signal covers that.
impl Drop for BrowserProcess {
    fn drop(&mut self) {
        if self.reaped && own_children().is_empty() {
            return;
        }
        if !self.reaped {
            // SAFETY: the group leader is our unreaped child, so the group ID is ours.
            unsafe { libc::killpg(self.pid, libc::SIGKILL) };
        }
        let until = std::time::Instant::now() + Duration::from_secs(2);
        loop {
            for pid in own_children() {
                // SAFETY: plain kill on our own unreaped child.
                unsafe { libc::kill(pid, libc::SIGKILL) };
            }
            self.reap_all();
            if own_children().is_empty() || std::time::Instant::now() >= until {
                break;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}

fn unsafe_zeroed_siginfo() -> libc::siginfo_t {
    // SAFETY: siginfo_t is a plain C struct for which all-zero bytes is valid.
    unsafe { std::mem::zeroed() }
}

fn is_zombie(pid: i32) -> bool {
    std::fs::read_to_string(format!("/proc/{pid}/stat"))
        .ok()
        .and_then(|s| s.rsplit_once(')').and_then(|(_, r)| r.split_whitespace().next().map(|st| st == "Z" || st == "X")))
        .unwrap_or(true)
}

/// PIDs whose parent is this process (live or zombie), from `/proc`.
pub fn own_children() -> Vec<i32> {
    // SAFETY: getpid has no preconditions.
    let me = unsafe { libc::getpid() };
    // A full scan rather than /proc/<pid>/task/<tid>/children: orphans may be
    // re-parented to any thread of a subreaper, and that file is per thread.
    let mut out = Vec::new();
    let Ok(dir) = std::fs::read_dir("/proc") else { return out };
    for e in dir.flatten() {
        let Some(pid) = e.file_name().to_str().and_then(|s| s.parse::<i32>().ok()) else { continue };
        if let Ok(stat) = std::fs::read_to_string(format!("/proc/{pid}/stat"))
            && let Some(ppid) = stat.rsplit_once(')').and_then(|(_, r)| r.split_whitespace().nth(1)).and_then(|p| p.parse::<i32>().ok())
            && ppid == me
        {
            out.push(pid);
        }
    }
    out
}

/// Descendants of `root` (not including it), from `/proc`.
pub fn descendants(root: i32) -> Vec<i32> {
    descendant_tree(root).into_iter().map(|(pid, _)| pid).collect()
}

/// Descendants of `root` (not including it) with each one's parent, from `/proc`.
pub fn descendant_tree(root: i32) -> Vec<(i32, i32)> {
    let mut parent_of = Vec::new();
    if let Ok(dir) = std::fs::read_dir("/proc") {
        for e in dir.flatten() {
            let Some(pid) = e.file_name().to_str().and_then(|s| s.parse::<i32>().ok()) else { continue };
            if let Ok(stat) = std::fs::read_to_string(format!("/proc/{pid}/stat"))
                && let Some(ppid) = stat.rsplit_once(')').and_then(|(_, r)| r.split_whitespace().nth(1)).and_then(|p| p.parse::<i32>().ok())
            {
                parent_of.push((pid, ppid));
            }
        }
    }
    let mut out = Vec::new();
    let mut frontier = vec![root];
    while let Some(p) = frontier.pop() {
        for &(pid, ppid) in &parent_of {
            if ppid == p {
                out.push((pid, ppid));
                frontier.push(pid);
            }
        }
    }
    out
}

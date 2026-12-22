//! Independent process and network observations for graders (Linux `/proc` only).
//!
//! These helpers deliberately do not reuse any controller code: the grader must be
//! able to catch a controller that *believes* it cleaned up but did not. Processes
//! are identified by `(pid, start_time)` so PID reuse cannot produce false passes.

use std::collections::{BTreeSet, HashMap};
use std::fs;

/// A process identity that survives PID reuse checks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ProcId {
    pub pid: i32,
    /// Clock ticks since boot (field 22 of `/proc/<pid>/stat`).
    pub start_time: u64,
}

#[derive(Debug, Clone)]
struct StatLine {
    ppid: i32,
    start_time: u64,
}

fn read_stat(pid: i32) -> Option<StatLine> {
    let raw = fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    // The command name may contain spaces or parentheses; split after the last ')'.
    let rest = raw.rsplit_once(')')?.1;
    let fields: Vec<&str> = rest.split_whitespace().collect();
    // rest[0] = state (field 3), so field N is at index N - 3.
    let ppid = fields.get(1)?.parse().ok()?;
    let start_time = fields.get(19)?.parse().ok()?;
    Some(StatLine { ppid, start_time })
}

fn all_pids() -> Vec<i32> {
    let Ok(dir) = fs::read_dir("/proc") else {
        return Vec::new();
    };
    dir.filter_map(|e| e.ok()?.file_name().to_str()?.parse().ok()).collect()
}

/// All current descendants of `root` (not including `root`).
pub fn descendants(root: i32) -> Vec<ProcId> {
    let mut children: HashMap<i32, Vec<(i32, u64)>> = HashMap::new();
    for pid in all_pids() {
        if let Some(st) = read_stat(pid) {
            children.entry(st.ppid).or_default().push((pid, st.start_time));
        }
    }
    let mut out = Vec::new();
    let mut stack = vec![root];
    while let Some(p) = stack.pop() {
        if let Some(kids) = children.get(&p) {
            for &(pid, start_time) in kids {
                out.push(ProcId { pid, start_time });
                stack.push(pid);
            }
        }
    }
    out
}

/// The identity of a single process, if it exists.
pub fn proc_id(pid: i32) -> Option<ProcId> {
    read_stat(pid).map(|s| ProcId { pid, start_time: s.start_time })
}

/// True if this exact process (same PID and start time) still exists, zombies included.
pub fn is_alive(id: ProcId) -> bool {
    read_stat(id.pid).is_some_and(|s| s.start_time == id.start_time)
}

/// Accumulates every process ever observed under a root, so cleanup can be checked
/// even for short-lived helpers that a single snapshot might miss.
#[derive(Debug, Default)]
pub struct TreeWatch {
    seen: BTreeSet<ProcId>,
}

impl TreeWatch {
    pub fn observe(&mut self, root: i32) {
        self.seen.extend(descendants(root));
    }

    pub fn seen(&self) -> usize {
        self.seen.len()
    }

    /// Observed processes that still exist.
    pub fn survivors(&self) -> Vec<ProcId> {
        self.seen.iter().copied().filter(|p| is_alive(*p)).collect()
    }

    /// SIGKILL every survivor (test cleanup after a failed assertion).
    pub fn kill_survivors(&self) {
        for p in self.survivors() {
            // SAFETY: plain syscall; the identity was just revalidated and the
            // process belongs to this test's tree.
            unsafe {
                libc::kill(p.pid, libc::SIGKILL);
            }
        }
    }
}

/// Proportional set size of the process tree rooted at `root` (root included), in KiB.
/// PSS splits shared pages between processes, so the sum is a fair tree total, unlike RSS.
pub fn tree_pss_kib(root: i32) -> u64 {
    let mut pids: Vec<i32> = descendants(root).into_iter().map(|p| p.pid).collect();
    pids.push(root);
    pids.iter().map(|p| pss_kib(*p)).sum()
}

/// PSS of one process in KiB (0 if unreadable).
pub fn pss_kib(pid: i32) -> u64 {
    let Ok(raw) = fs::read_to_string(format!("/proc/{pid}/smaps_rollup")) else {
        return 0;
    };
    raw.lines().find_map(|l| l.strip_prefix("Pss:")).and_then(|v| v.trim().trim_end_matches("kB").trim().parse().ok()).unwrap_or(0)
}

/// Peak resident set of a process (VmHWM) in KiB.
pub fn peak_rss_kib(pid: i32) -> u64 {
    let Ok(raw) = fs::read_to_string(format!("/proc/{pid}/status")) else {
        return 0;
    };
    raw.lines().find_map(|l| l.strip_prefix("VmHWM:")).and_then(|v| v.trim().trim_end_matches("kB").trim().parse().ok()).unwrap_or(0)
}

/// TCP ports in LISTEN state in the current network namespace (IPv4 and IPv6).
pub fn listening_tcp_ports() -> BTreeSet<u16> {
    let mut out = BTreeSet::new();
    for file in ["/proc/net/tcp", "/proc/net/tcp6"] {
        let Ok(raw) = fs::read_to_string(file) else { continue };
        for line in raw.lines().skip(1) {
            let cols: Vec<&str> = line.split_whitespace().collect();
            if cols.len() > 3
                && cols[3] == "0A"
                && let Some(port) = cols[1].rsplit(':').next()
                && let Ok(p) = u16::from_str_radix(port, 16)
            {
                out.insert(p);
            }
        }
    }
    out
}

/// Evidence about the network boundary the test is running in.
#[derive(Debug, Clone, serde::Serialize)]
pub struct NetBoundary {
    /// Interface names visible in this network namespace.
    pub interfaces: Vec<String>,
    /// Number of IPv4 routes other than loopback.
    pub non_loopback_routes: usize,
    /// Result of trying to open a TCP connection to a public address.
    pub external_connect: String,
    /// True only if the namespace has loopback alone and no route out.
    pub isolated: bool,
}

/// Inspect the current network namespace. `isolated` requires that loopback is the
/// only interface, that no IPv4/IPv6 route leaves the host and that a connection to
/// a public address fails locally with "network unreachable".
pub fn net_boundary() -> NetBoundary {
    // /proc/self/net/* always reflects the reader's network namespace. (/sys/class/net
    // does not: it shows the namespace sysfs was mounted in, i.e. usually the host's.)
    let mut interfaces: Vec<String> = fs::read_to_string("/proc/self/net/dev")
        .map(|d| d.lines().skip(2).filter_map(|l| l.split_once(':').map(|(n, _)| n.trim().to_string())).collect())
        .unwrap_or_default();
    interfaces.sort();
    let non_loopback_routes = fs::read_to_string("/proc/self/net/route")
        .map(|r| r.lines().skip(1).filter(|l| !l.starts_with("lo")).count())
        .unwrap_or(0)
        + fs::read_to_string("/proc/self/net/ipv6_route").map(|r| r.lines().filter(|l| !l.trim_end().ends_with("lo")).count()).unwrap_or(0);
    // 192.0.2.1 is TEST-NET-1 (RFC 5737): never a real host, so this probe cannot
    // contact anyone even on a non-isolated machine. We only look at the local error.
    let external_connect =
        match std::net::TcpStream::connect_timeout(&"192.0.2.1:80".parse().expect("static address"), std::time::Duration::from_millis(300))
        {
            Ok(_) => "connected".to_string(),
            Err(e) => format!("{:?}", e.kind()),
        };
    let isolated = interfaces == ["lo"] && non_loopback_routes == 0 && external_connect == "NetworkUnreachable";
    NetBoundary { interfaces, non_loopback_routes, external_connect, isolated }
}

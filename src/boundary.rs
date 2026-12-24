//! The host boundary for broader browsing (S5, decision D4).
//!
//! Schlub's origin policy runs inside the browser. It decides which requests
//! the browser sends, but it is not a network boundary: a compromised or
//! buggy browser process could still connect anywhere the host lets it. So
//! the host supplies the boundary and Schlub checks for it:
//!
//! * **Local use** — every granted origin is on this machine's loopback
//!   (`127.0.0.0/8`, `[::1]` or `localhost`). Loopback traffic cannot leave
//!   the host, so no boundary is needed. This is the fixture path and stays
//!   low-friction.
//! * **Broader use** — any other origin. Schlub refuses to start unless it
//!   runs inside a host boundary prepared by root and named with
//!   `--boundary NAME`. A flag that merely asserts safety is not enough, and
//!   neither is a page that happens to load.
//!
//! **What a boundary is** (`scripts/boundary.sh` sets one up, docs/s5.md#host-boundary):
//! a named network namespace (`ip netns add NAME`) whose only way out is a
//! firewall (nftables, inside the namespace) that allows TCP to the exact
//! addresses and ports of the allowed sites and rejects everything else —
//! DNS, UDP and QUIC, IPv6, other addresses and ports, private networks — for
//! every process in it, not just the browser. Root writes a record of what it
//! allows to `/etc/schlub/boundaries/NAME`:
//!
//! ```text
//! schlub-boundary 1
//! allow https://example.com 93.184.215.14:443
//! allow http://10.200.0.1:18401 10.200.0.1:18401
//! ```
//!
//! **What Schlub checks** before launching anything, and what each check
//! proves:
//!
//! 1. This process runs inside that namespace: `/proc/self/ns/net` is the
//!    same namespace as `/run/netns/NAME` (same device and inode). Only root
//!    can create the named namespace or put a process into it.
//! 2. The record is root's: a regular file owned by root and not writable by
//!    anyone else, in folders owned by root and not writable by anyone else.
//!    It is written by the same root step that installs the firewall.
//! 3. Every granted origin that is not loopback appears in the record. An
//!    origin the boundary does not allow is refused at launch rather than
//!    failing later in a confusing way.
//!
//! Schlub cannot read the namespace's firewall without privileges, so it
//! trusts the record for what the firewall allows; the gate
//! (`scripts/s5-gate.sh`) probes the real firewall from inside, both
//! with the browser and without it. With a boundary, names resolve only to
//! the recorded addresses (`--host-resolver-rules` maps each granted name to
//! its address), so the browser needs no DNS, which the boundary blocks.

use std::net::{IpAddr, SocketAddr};
use std::os::unix::fs::MetadataExt;
use std::path::Path;

use url::{Host, Origin, Url};

use crate::policy::OriginPolicy;

/// Where root keeps boundary records.
pub const RECORD_DIR: &str = "/etc/schlub/boundaries";
const RECORD_MAGIC: &str = "schlub-boundary 1";
const MAX_RECORD_BYTES: u64 = 64 * 1024;

/// A verified boundary: its name and the addresses it allows per origin.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Boundary {
    pub name: String,
    pub allows: Vec<(Origin, Vec<SocketAddr>)>,
}

impl Boundary {
    /// The recorded addresses of an origin.
    pub fn addresses(&self, o: &Origin) -> Option<&[SocketAddr]> {
        self.allows.iter().find(|(a, _)| a == o).map(|(_, v)| v.as_slice())
    }
}

/// Whether an origin is on this machine's loopback: an address in
/// `127.0.0.0/8`, `[::1]`, or the name `localhost` (which Chrome always
/// resolves to loopback itself).
pub fn is_loopback(o: &Origin) -> bool {
    match o {
        Origin::Tuple(_, Host::Ipv4(a), _) => a.is_loopback(),
        Origin::Tuple(_, Host::Ipv6(a), _) => a.is_loopback(),
        Origin::Tuple(_, Host::Domain(d), _) => d == "localhost",
        Origin::Opaque(_) => false,
    }
}

/// Valid boundary names: what `scripts/boundary.sh` accepts.
pub fn valid_name(name: &str) -> bool {
    !name.is_empty() && name.len() <= 10 && name.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
}

/// Decide whether this launch may proceed and under which boundary.
///
/// `Ok(None)`: local use, no boundary needed or named. `Ok(Some(b))`: the
/// named boundary was verified and allows every non-loopback grant. `Err`:
/// an operator-facing message (the launch is refused).
pub fn require(policy: &OriginPolicy, name: Option<&str>) -> Result<Option<Boundary>, String> {
    let broader: Vec<Origin> = granted(policy).into_iter().filter(|o| !is_loopback(o)).collect();
    let Some(name) = name else {
        if let Some(o) = broader.first() {
            return Err(format!(
                "{} is not on this machine, and sites beyond this machine need a host boundary: run Schlub inside one \
                 set up with scripts/boundary.sh and name it with --boundary NAME (docs/s5.md#host-boundary). \
                 Without one, only loopback origins such as http://127.0.0.1:8400 can be allowed.",
                o.ascii_serialization()
            ));
        }
        return Ok(None);
    };
    let b = verify(name, Path::new("/run/netns"), Path::new(RECORD_DIR))?;
    for o in &broader {
        if b.addresses(o).is_none() {
            return Err(format!(
                "The host boundary {name:?} does not allow {}. Add it with scripts/boundary.sh (as root), then relaunch.",
                o.ascii_serialization()
            ));
        }
    }
    Ok(Some(b))
}

/// Check that this process runs inside the named boundary and read root's
/// record of it. `netns_dir` and `record_dir` are parameters for tests only.
pub fn verify(name: &str, netns_dir: &Path, record_dir: &Path) -> Result<Boundary, String> {
    if !valid_name(name) {
        return Err(format!("{name:?} is not a boundary name (1-10 lowercase letters and digits)."));
    }
    let ns = std::fs::metadata(netns_dir.join(name)).map_err(|_| {
        format!(
            "There is no host boundary {name:?} on this machine (no network namespace {}). Set it up with scripts/boundary.sh.",
            netns_dir.join(name).display()
        )
    })?;
    let mine = std::fs::metadata("/proc/self/ns/net").map_err(|e| format!("Cannot read this process's network namespace: {e}."))?;
    if (ns.dev(), ns.ino()) != (mine.dev(), mine.ino()) {
        return Err(format!(
            "Schlub is not running inside the host boundary {name:?}. Start it with `sudo scripts/boundary.sh run {name} -- schlub ...`."
        ));
    }
    let path = record_dir.join(name);
    root_owned_chain(&path)?;
    let text = read_capped(&path)?;
    let allows = parse_record(&text).map_err(|e| format!("The host boundary record {} is not valid: {e}.", path.display()))?;
    Ok(Boundary { name: name.to_string(), allows })
}

/// The record and every folder above it must be root's and writable by root
/// only; otherwise anyone could have written it.
fn root_owned_chain(path: &Path) -> Result<(), String> {
    let mut p = Some(path);
    let mut first = true;
    while let Some(cur) = p {
        let m = std::fs::symlink_metadata(cur).map_err(|_| {
            format!("The host boundary record {} is missing. Set the boundary up with scripts/boundary.sh.", path.display())
        })?;
        let kind_ok = if first { m.file_type().is_file() } else { m.file_type().is_dir() };
        if !kind_ok || m.uid() != 0 || m.mode() & 0o022 != 0 {
            return Err(format!(
                "The host boundary record {} cannot be trusted: {} must be a {} owned by root and writable only by root.",
                path.display(),
                cur.display(),
                if first { "file" } else { "folder" }
            ));
        }
        first = false;
        p = cur.parent().filter(|q| !q.as_os_str().is_empty());
    }
    Ok(())
}

fn read_capped(path: &Path) -> Result<String, String> {
    use std::io::Read;
    use std::os::unix::fs::OpenOptionsExt;
    let f = std::fs::OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW)
        .open(path)
        .map_err(|e| format!("Cannot read the host boundary record {}: {e}.", path.display()))?;
    let mut s = String::new();
    f.take(MAX_RECORD_BYTES + 1).read_to_string(&mut s).map_err(|e| format!("Cannot read {}: {e}.", path.display()))?;
    if s.len() as u64 > MAX_RECORD_BYTES {
        return Err(format!("The host boundary record {} is too large.", path.display()));
    }
    Ok(s)
}

/// Parse a boundary record (strict; errors name the line).
pub fn parse_record(text: &str) -> Result<Vec<(Origin, Vec<SocketAddr>)>, String> {
    let mut lines = text.lines();
    if lines.next() != Some(RECORD_MAGIC) {
        return Err(format!("the first line must be {RECORD_MAGIC:?}"));
    }
    let mut out: Vec<(Origin, Vec<SocketAddr>)> = Vec::new();
    for (i, line) in lines.enumerate() {
        let n = i + 2;
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let mut w = line.split_whitespace();
        let (Some("allow"), Some(origin), Some(addrs), None) = (w.next(), w.next(), w.next(), w.next()) else {
            return Err(format!("line {n}: expected `allow ORIGIN ADDRESS:PORT[,ADDRESS:PORT...]`"));
        };
        let o = OriginPolicy::parse_grant(origin).map_err(|e| format!("line {n}: {e}"))?;
        let port = match &o {
            // The boundary is IPv4 only (IPv6 is off in its namespace), so an
            // IPv6 address origin could never be reached through it.
            Origin::Tuple(_, Host::Ipv6(_), _) => return Err(format!("line {n}: IPv6 origins are not supported by a host boundary")),
            Origin::Tuple(_, _, p) => *p,
            Origin::Opaque(_) => return Err(format!("line {n}: not a web origin")),
        };
        let mut list = Vec::new();
        for a in addrs.split(',') {
            let sa: SocketAddr = a.parse().map_err(|_| format!("line {n}: {a:?} is not ADDRESS:PORT"))?;
            if !sa.is_ipv4() {
                return Err(format!("line {n}: {a} is not an IPv4 address; a host boundary is IPv4 only"));
            }
            if sa.port() != port {
                return Err(format!("line {n}: {a} does not use the origin's port {port}"));
            }
            if let Origin::Tuple(_, Host::Ipv4(h), _) = &o
                && sa.ip() != IpAddr::V4(*h)
            {
                return Err(format!("line {n}: an address origin must allow its own address"));
            }
            list.push(sa);
        }
        if out.iter().any(|(x, _)| *x == o) {
            return Err(format!("line {n}: {origin} is listed twice"));
        }
        out.push((o, list));
    }
    Ok(out)
}

/// The `(name, address)` pins for a launch under a boundary: each granted
/// name resolves only to its first recorded address
/// ([`OriginPolicy::pin`]). Address origins and `localhost` need none.
pub fn pins(b: &Boundary, policy: &OriginPolicy) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    for o in granted(policy) {
        if let (Origin::Tuple(_, Host::Domain(d), _), Some(addrs)) = (&o, b.addresses(&o))
            && d != "localhost"
            && let Some(first) = addrs.first()
            && !out.iter().any(|(n, _)| n == d)
        {
            let ip = match first.ip() {
                IpAddr::V4(a) => a.to_string(),
                IpAddr::V6(a) => format!("[{a}]"),
            };
            out.push((d.clone(), ip));
        }
    }
    out
}

/// Every granted origin, at any access.
fn granted(policy: &OriginPolicy) -> Vec<Origin> {
    policy.origins().filter_map(|s| Url::parse(&s).ok().map(|u| u.origin())).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn policy(v: &[&str]) -> OriginPolicy {
        OriginPolicy::new(v.iter().map(|s| OriginPolicy::parse_grant(s).unwrap()).collect())
    }

    #[test]
    fn loopback_origins_need_no_boundary() {
        assert_eq!(
            require(&policy(&["http://127.0.0.1:8400", "http://127.0.0.2:1", "http://[::1]:9", "http://localhost:3000"]), None),
            Ok(None)
        );
        assert_eq!(require(&OriginPolicy::default(), None), Ok(None));
    }

    #[test]
    fn broader_origins_are_refused_without_a_boundary() {
        for o in ["https://example.com", "http://10.200.0.1:18401", "http://192.168.1.4", "http://localhost.example"] {
            let e = require(&policy(&["http://127.0.0.1:8400", o]), None).unwrap_err();
            assert!(e.contains("--boundary") && e.contains("docs/s5.md#host-boundary"), "{o}: {e}");
        }
    }

    #[test]
    fn records_are_strict() {
        let ok = "schlub-boundary 1\n# comment\nallow https://example.com 93.184.215.14:443,93.184.215.15:443\nallow http://10.200.0.1:18401 10.200.0.1:18401\n";
        let r = parse_record(ok).unwrap();
        assert_eq!(r.len(), 2);
        assert_eq!(r[0].1.len(), 2);
        for (bad, why) in [
            ("schlub-boundary 2\n", "first line"),
            ("schlub-boundary 1\nallow https://example.com\n", "line 2"),
            ("schlub-boundary 1\nallow https://example.com 93.184.215.14:80\n", "port"),
            ("schlub-boundary 1\nallow http://10.0.0.1:80 10.0.0.2:80\n", "own address"),
            ("schlub-boundary 1\nallow https://example.com/path 1.2.3.4:443\n", "line 2"),
            ("schlub-boundary 1\nallow https://a.test 1.2.3.4:443\nallow https://a.test 1.2.3.4:443\n", "twice"),
            ("schlub-boundary 1\npermit https://a.test 1.2.3.4:443\n", "line 2"),
            ("schlub-boundary 1\nallow http://[::1]:80 [::1]:80\n", "IPv6"),
            ("schlub-boundary 1\nallow https://a.test [2001:db8::1]:443\n", "IPv4 only"),
        ] {
            let e = parse_record(bad).unwrap_err();
            assert!(e.contains(why), "{bad:?}: {e}");
        }
    }

    #[test]
    fn names_map_to_their_recorded_address() {
        let rec = parse_record("schlub-boundary 1\nallow https://example.com 93.184.215.14:443,93.184.215.15:443\n").unwrap();
        let b = Boundary { name: "web".into(), allows: rec };
        let mut p = policy(&["https://example.com", "http://127.0.0.1:8400"]);
        p.pin(pins(&b, &p));
        // The pin first; no EXCLUDE for the pinned name (Chromium would apply
        // it before the MAP); the loopback grant keeps its EXCLUDE.
        assert_eq!(p.host_resolver_rules(), "MAP example.com 93.184.215.14 , MAP * ~NOTFOUND , EXCLUDE 127.0.0.1");
    }

    #[test]
    fn verification_refuses_what_it_cannot_prove() {
        let base = std::env::temp_dir().join(format!("schlub-boundary-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(base.join("netns")).unwrap();
        std::fs::create_dir_all(base.join("records")).unwrap();
        // No such namespace.
        let e = verify("web", &base.join("netns"), &base.join("records")).unwrap_err();
        assert!(e.contains("no network namespace"), "{e}");
        // A "namespace" that is not ours (a plain file).
        std::fs::write(base.join("netns/web"), b"").unwrap();
        let e = verify("web", &base.join("netns"), &base.join("records")).unwrap_err();
        assert!(e.contains("not running inside"), "{e}");
        // Our own namespace, but a record anyone could have written (not root's).
        std::os::unix::fs::symlink("/proc/self/ns/net", base.join("netns/mine")).unwrap();
        std::fs::write(base.join("records/mine"), "schlub-boundary 1\n").unwrap();
        let e = verify("mine", &base.join("netns"), &base.join("records")).unwrap_err();
        assert!(e.contains("cannot be trusted") || e.contains("missing"), "{e}");
        assert!(verify("Bad/Name", &base.join("netns"), &base.join("records")).is_err());
        std::fs::remove_dir_all(&base).unwrap();
    }
}

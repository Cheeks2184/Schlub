//! Owner records and `schlub cleanup`: removing what a dead controller left
//! behind, and nothing else (S5).
//!
//! A controller removes its data root and stops its browser tree itself on
//! every ordinary exit (end of input, a lost reader, a signal; see
//! `docs/s5.md#lifetime`). Only abrupt death (SIGKILL, a crash, power loss)
//! leaves anything: the browser dies with the controller (`PR_SET_PDEATHSIG`
//! in `engine::launch`), but its helpers may outlive it for a moment, and the
//! data root under `$TMPDIR` stays.
//!
//! **Owner record.** Every data root holds `owner` (mode 0600), written right
//! after the root is created and before anything is launched:
//!
//! ```text
//! schlub-root 1
//! controller <pid> <start time in clock ticks since boot>
//! boot <kernel boot id>
//! pidns <pid namespace inode>
//! browser <pid> <start time>    (appended once the browser is spawned)
//! ```
//!
//! **Proof.** A root is a *proven leftover* only when all of these hold: its
//! name is exactly `schlub-XXXXXX` directly in the scanned folder; it is a
//! real directory (not a link) owned by the user running cleanup; its owner
//! record parses; it was written in this boot and this pid namespace; and the
//! recorded controller is gone (no such process, a zombie, or a different
//! process with that number, told apart by its start time). A root without a readable
//! record (another program's, an older Schlub's, or one being created this
//! instant) is reported and never touched.
//!
//! **Processes.** For a proven leftover, cleanup stops (SIGKILL) only
//! processes of the same user that are in the browser's session (the browser
//! calls `setsid`, so its session id is its pid, and Linux does not reuse a
//! pid while a session still uses it as its id) or whose command line names
//! the root's exact profile folder. The session is the browser's only while
//! that pid is free or still held by the process that started at the
//! recorded time: once the whole session is gone, the number can be reused by
//! an unrelated process that starts a session of its own, and that one is
//! left alone. Then it removes the root.
//!
//! This is an operator command: it prints host paths. No agent tool reaches it.

use std::io::Read;
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};

/// The owner record's file name inside a data root.
pub const OWNER_FILE: &str = "owner";
const OWNER_MAGIC: &str = "schlub-root 1";
/// Owner records are a few lines; anything bigger is not ours.
const MAX_OWNER_BYTES: u64 = 1024;

/// What a data root's owner record says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Owner {
    pub controller: i32,
    pub start: u64,
    pub boot: String,
    pub pidns: u64,
    /// The browser's pid (its session id) and start time (0 if unread).
    pub browser: Option<(i32, u64)>,
}

/// The owner record for this process, as written into a new data root.
pub fn owner_record() -> String {
    // SAFETY: getpid has no preconditions.
    let pid = unsafe { libc::getpid() };
    format!(
        "{OWNER_MAGIC}\ncontroller {pid} {}\nboot {}\npidns {}\n",
        start_time(pid).unwrap_or(0),
        boot_id().unwrap_or_default(),
        pid_namespace().unwrap_or(0)
    )
}

/// The line appended once the browser is spawned.
pub fn browser_line(pid: i32) -> String {
    format!("browser {pid} {}\n", start_time(pid).unwrap_or(0))
}

/// Parse an owner record. `None` for anything that is not exactly one.
pub fn parse_owner(text: &str) -> Option<Owner> {
    let mut lines = text.lines();
    if lines.next()? != OWNER_MAGIC {
        return None;
    }
    let (mut controller, mut start, mut boot, mut pidns, mut browser) = (None, None, None, None, None);
    for line in lines {
        let mut w = line.split(' ');
        match (w.next(), w.next(), w.next(), w.next()) {
            (Some("controller"), Some(p), Some(s), None) => {
                controller = p.parse().ok();
                start = s.parse().ok();
            }
            (Some("boot"), Some(b), None, None) if !b.is_empty() => boot = Some(b.to_string()),
            (Some("pidns"), Some(n), None, None) => pidns = n.parse().ok(),
            (Some("browser"), Some(p), Some(s), None) => browser = p.parse().ok().zip(s.parse().ok()),
            _ => return None,
        }
    }
    let owner = Owner { controller: controller?, start: start?, boot: boot?, pidns: pidns?, browser };
    (owner.controller > 0 && owner.start > 0 && owner.browser.is_none_or(|(b, _)| b > 0)).then_some(owner)
}

/// Start time of a process in clock ticks since boot (`/proc/PID/stat` field
/// 22), which tells a process apart from a later one with the same number.
pub fn start_time(pid: i32) -> Option<u64> {
    let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    // The command name (field 2) is in parentheses and may contain spaces.
    let rest = &stat[stat.rfind(')')? + 2..];
    rest.split(' ').nth(19)?.parse().ok()
}

/// Whether the process `pid` that started at `start` is still running. A
/// zombie (dead, not yet reaped by its parent) has ended: its start time is
/// still readable, but it holds nothing and will never clean up.
fn is_running(pid: i32, start: u64) -> bool {
    let Ok(stat) = std::fs::read_to_string(format!("/proc/{pid}/stat")) else { return false };
    let Some(close) = stat.rfind(')') else { return false };
    let mut f = stat[close + 2..].split(' ');
    let state = f.next();
    let started = f.nth(18).and_then(|v| v.parse::<u64>().ok());
    state != Some("Z") && state != Some("X") && started == Some(start)
}

/// Session id of a process (`/proc/PID/stat` field 6).
fn session_of(pid: i32) -> Option<i32> {
    let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    let rest = &stat[stat.rfind(')')? + 2..];
    rest.split(' ').nth(3)?.parse().ok()
}

fn boot_id() -> Option<String> {
    Some(std::fs::read_to_string("/proc/sys/kernel/random/boot_id").ok()?.trim().to_string())
}

fn pid_namespace() -> Option<u64> {
    std::fs::metadata("/proc/self/ns/pid").ok().map(|m| m.ino())
}

/// What cleanup found in one folder.
#[derive(Debug, Default)]
pub struct Scan {
    /// Roots whose controller is still running.
    pub live: Vec<PathBuf>,
    /// Proven leftovers, with the processes still running for each.
    pub leftovers: Vec<(PathBuf, Vec<i32>)>,
    /// Roots cleanup cannot prove anything about, with the reason.
    pub unproven: Vec<(PathBuf, &'static str)>,
}

/// Whether `name` is a data root's name: `schlub-` and six `mkdtemp`
/// characters.
fn is_root_name(name: &str) -> bool {
    name.strip_prefix("schlub-").is_some_and(|s| s.len() == 6 && s.bytes().all(|b| b.is_ascii_alphanumeric()))
}

/// Look at every data root directly in `dir`. Reads only.
pub fn scan(dir: &Path) -> std::io::Result<Scan> {
    // SAFETY: getuid has no preconditions.
    let uid = unsafe { libc::getuid() };
    let (boot, pidns) = (boot_id().unwrap_or_default(), pid_namespace().unwrap_or(0));
    let mut out = Scan::default();
    let mut names: Vec<String> =
        std::fs::read_dir(dir)?.filter_map(|e| e.ok()?.file_name().into_string().ok()).filter(|n| is_root_name(n)).collect();
    names.sort();
    for name in names {
        let path = dir.join(&name);
        let Ok(meta) = std::fs::symlink_metadata(&path) else { continue };
        if !meta.is_dir() || meta.uid() != uid {
            // Not a folder, or not this user's: never ours to touch.
            continue;
        }
        let owner = read_owner(&path);
        let Some(owner) = owner else {
            out.unproven.push((path, "no owner record (another program's, an older Schlub's, or one being created)"));
            continue;
        };
        if owner.boot != boot {
            out.unproven.push((path, "written before the last restart"));
            continue;
        }
        if owner.pidns != pidns {
            out.unproven.push((path, "written in another process namespace (a container?)"));
            continue;
        }
        if is_running(owner.controller, owner.start) {
            out.live.push(path);
            continue;
        }
        let procs = processes_of(&path, owner.browser, uid);
        out.leftovers.push((path, procs));
    }
    Ok(out)
}

fn read_owner(root: &Path) -> Option<Owner> {
    let f = std::fs::OpenOptions::new().read(true).custom_flags(libc::O_NOFOLLOW).open(root.join(OWNER_FILE)).ok()?;
    let mut text = String::new();
    f.take(MAX_OWNER_BYTES).read_to_string(&mut text).ok()?;
    parse_owner(&text)
}

/// This user's processes that belong to a leftover root: in the browser's
/// session, or naming the root's profile folder on their command line.
fn processes_of(root: &Path, browser: Option<(i32, u64)>, uid: u32) -> Vec<i32> {
    let profile = format!("--user-data-dir={}", root.join("profile").display());
    // The browser's session, while its number still means it: free (the
    // leader is gone; members keep the number reserved), or held by the
    // process that started at the recorded time.
    let browser = browser.filter(|&(pid, start)| match start_time(pid) {
        None => true,
        Some(now) => start != 0 && now == start,
    });
    let browser = browser.map(|(pid, _)| pid);
    let mut out = Vec::new();
    let Ok(entries) = std::fs::read_dir("/proc") else { return out };
    for e in entries.flatten() {
        let Some(pid) = e.file_name().to_str().and_then(|s| s.parse::<i32>().ok()) else { continue };
        if std::fs::metadata(e.path()).map(|m| m.uid()).ok() != Some(uid) {
            continue;
        }
        let in_session = browser.is_some() && session_of(pid) == browser;
        let names_root =
            std::fs::read(e.path().join("cmdline")).map(|c| c.split(|b| *b == 0).any(|a| a == profile.as_bytes())).unwrap_or(false);
        if in_session || names_root {
            out.push(pid);
        }
    }
    out.sort_unstable();
    out
}

/// What cleanup did to one leftover.
#[derive(Debug)]
pub struct Removed {
    pub path: PathBuf,
    pub stopped: usize,
    pub removed: bool,
}

/// Stop a proven leftover's processes and remove its root. The caller got
/// `root` from [`scan`]; it is checked again here, immediately before acting.
pub fn remove(root: &Path) -> Removed {
    let mut r = Removed { path: root.to_path_buf(), stopped: 0, removed: false };
    let Some(dir) = root.parent() else { return r };
    // Re-scan this one root: its controller may have been a slow starter, or
    // the folder may have changed since the listing.
    let Ok(again) = scan(dir) else { return r };
    let Some((_, procs)) = again.leftovers.into_iter().find(|(p, _)| p == root) else { return r };
    for pid in &procs {
        // SAFETY: plain kill of a process this user owns, proven to belong to
        // the leftover (see the module comment).
        if unsafe { libc::kill(*pid, libc::SIGKILL) } == 0 {
            r.stopped += 1;
        }
    }
    // Killed processes may hold files open for a moment.
    // SAFETY: getuid has no preconditions.
    let uid = unsafe { libc::getuid() };
    for _ in 0..20 {
        if processes_of(root, None, uid).is_empty() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    for _ in 0..3 {
        if remove_root_tree(root) {
            r.removed = true;
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    r
}

/// Remove a data root with its owner record last, so a removal that fails
/// or is interrupted part-way (a dying helper still writing, a host that
/// kills the controller while it cleans up) leaves a root that can still be
/// proven a leftover and finished by [`remove`]. `std::fs::remove_dir_all`
/// deletes entries in directory order, which could drop the record first and
/// leave the rest unprovable for ever. Entries are never followed through
/// symbolic links. True when the root is gone.
pub fn remove_root_tree(root: &Path) -> bool {
    let entries = match std::fs::read_dir(root) {
        Ok(e) => e,
        Err(e) => return e.kind() == std::io::ErrorKind::NotFound,
    };
    let mut ok = true;
    for e in entries {
        let Ok(e) = e else {
            ok = false;
            continue;
        };
        if e.file_name() == OWNER_FILE {
            continue;
        }
        let p = e.path();
        let real_dir = std::fs::symlink_metadata(&p).map(|m| m.is_dir()).unwrap_or(false);
        let r = if real_dir { std::fs::remove_dir_all(&p) } else { std::fs::remove_file(&p) };
        if let Err(e) = r
            && e.kind() != std::io::ErrorKind::NotFound
        {
            ok = false;
        }
    }
    if !ok {
        return false;
    }
    let gone = |r: std::io::Result<()>| r.is_ok() || r.is_err_and(|e| e.kind() == std::io::ErrorKind::NotFound);
    gone(std::fs::remove_file(root.join(OWNER_FILE))) && gone(std::fs::remove_dir(root))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_root_keeps_its_owner_record_until_everything_else_is_gone() {
        let base = std::env::temp_dir().join(format!("schlub-rmtest-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let root = base.join("root");
        std::fs::create_dir_all(root.join("profile/a/b")).unwrap();
        std::fs::write(root.join("profile/a/b/f"), b"x").unwrap();
        std::fs::write(root.join(OWNER_FILE), b"record").unwrap();
        // A link out of the root: removed as a link, never followed.
        let outside = base.join("outside");
        std::fs::create_dir_all(&outside).unwrap();
        std::fs::write(outside.join("keep"), b"k").unwrap();
        std::os::unix::fs::symlink(&outside, root.join("link")).unwrap();
        // A part that cannot be removed: the record must survive.
        let stuck = root.join("stuck");
        std::fs::create_dir_all(stuck.join("inner")).unwrap();
        std::fs::set_permissions(&stuck, std::os::unix::fs::PermissionsExt::from_mode(0o500)).unwrap();
        let removable = std::fs::remove_dir(stuck.join("inner")).is_ok();
        if !removable {
            assert!(!remove_root_tree(&root));
            assert!(root.join(OWNER_FILE).exists(), "the record outlives a failed removal");
        }
        std::fs::set_permissions(&stuck, std::os::unix::fs::PermissionsExt::from_mode(0o700)).unwrap();
        assert!(remove_root_tree(&root));
        assert!(!root.exists());
        assert!(outside.join("keep").exists(), "nothing outside the root was touched");
        assert!(remove_root_tree(&root), "an absent root counts as removed");
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn owner_records_round_trip_and_are_strict() {
        let own = owner_record() + &browser_line(4242);
        let o = parse_owner(&own).expect("parses");
        // SAFETY: getpid has no preconditions.
        assert_eq!(o.controller, unsafe { libc::getpid() });
        assert_eq!(Some(o.start), start_time(o.controller));
        assert_eq!(o.browser.map(|(pid, _)| pid), Some(4242));
        assert!(parse_owner(&(owner_record() + "browser 4242\n")).is_none(), "start time missing");
        assert!(parse_owner("schlub-root 2\ncontroller 1 2\nboot b\npidns 3\n").is_none());
        assert!(parse_owner("schlub-root 1\ncontroller 1 2\nboot b\n").is_none(), "pidns missing");
        assert!(parse_owner("schlub-root 1\ncontroller 1 2\nboot b\npidns 3\nextra line\n").is_none());
        assert!(parse_owner("schlub-root 1\ncontroller 0 2\nboot b\npidns 3\n").is_none());
    }

    #[test]
    fn only_root_names_are_considered() {
        assert!(is_root_name("schlub-a1B2c3"));
        assert!(!is_root_name("schlub-a1B2c"));
        assert!(!is_root_name("schlub-a1B2c3d"));
        assert!(!is_root_name("schlub-../xx"));
        assert!(!is_root_name("other-a1B2c3"));
    }

    #[test]
    fn scan_proves_leftovers_and_leaves_the_rest() {
        let base = std::env::temp_dir().join(format!("schlub-cleanup-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        let mk = |name: &str, owner: Option<String>| {
            let p = base.join(name);
            std::fs::create_dir(&p).unwrap();
            if let Some(o) = owner {
                std::fs::write(p.join(OWNER_FILE), o).unwrap();
            }
            p
        };
        // Ours, running: this test process.
        let live = mk("schlub-live01", Some(owner_record()));
        // A dead controller: same boot and namespace, a start time no process has.
        let dead_record = {
            let mut l: Vec<String> = owner_record().lines().map(str::to_string).collect();
            // SAFETY: getpid has no preconditions.
            l[1] = format!("controller {} 1", unsafe { libc::getpid() });
            l.join("\n") + "\n"
        };
        let dead = mk("schlub-dead01", Some(dead_record));
        let bare = mk("schlub-bare01", None);
        let other_boot = mk("schlub-boot01", Some(owner_record().replace("boot ", "boot x")));
        let not_ours = mk("other-name01", Some(owner_record()));
        std::os::unix::fs::symlink(&dead, base.join("schlub-link01")).unwrap();

        let s = scan(&base).unwrap();
        assert_eq!(s.live, vec![live.clone()]);
        assert_eq!(s.leftovers.iter().map(|(p, _)| p.clone()).collect::<Vec<_>>(), vec![dead.clone()]);
        let unproven: Vec<PathBuf> = s.unproven.iter().map(|(p, _)| p.clone()).collect();
        assert_eq!(unproven, vec![bare.clone(), other_boot.clone()]);

        let r = remove(&dead);
        assert!(r.removed && !dead.exists(), "{r:?}");
        // Nothing else was touched; removing a live root is refused.
        let r = remove(&live);
        assert!(!r.removed && live.exists());
        assert!(bare.exists() && other_boot.exists() && not_ours.exists());
        std::fs::remove_dir_all(&base).unwrap();
    }

    /// The process-stopping path, made deterministic. With a real browser,
    /// its helpers usually exit on their own before cleanup runs, so the
    /// lifetime tests and the MCP client checks see `stopped 0`. Here two
    /// stand-ins outlive their "controller": one leads its own session and
    /// is recorded as the browser, the other names the root's profile on its
    /// command line (as Chrome's helpers do). An unrelated process must
    /// survive.
    #[test]
    fn cleanup_stops_a_leftover_browser_tree_and_nothing_else() {
        use std::os::unix::process::CommandExt;
        let base = std::env::temp_dir().join(format!("schlub-cleanup-procs-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        let root = base.join("schlub-tree01");
        std::fs::create_dir(&root).unwrap();
        let profile_arg = format!("--user-data-dir={}", root.join("profile").display());

        // The "browser": a session leader, as Chrome is after `setsid`.
        let mut browser = std::process::Command::new("sleep");
        browser.arg("30");
        // SAFETY: setsid is async-signal-safe and has no preconditions.
        unsafe {
            browser.pre_exec(|| {
                libc::setsid();
                Ok(())
            });
        }
        let mut browser = browser.spawn().unwrap();
        // A helper outside that session that names the profile (argv[0]).
        let mut helper = std::process::Command::new("sleep").arg0(&profile_arg).arg("30").spawn().unwrap();
        // Same user, neither in the session nor naming the profile.
        let mut bystander = std::process::Command::new("sleep").arg("30").spawn().unwrap();

        let gone_controller = || {
            let mut l: Vec<String> = owner_record().lines().map(str::to_string).collect();
            // A start time no process has: the controller is gone.
            // SAFETY: getpid has no preconditions.
            l[1] = format!("controller {} 1", unsafe { libc::getpid() });
            l.join("\n") + "\n"
        };
        // The browser must have called setsid before the scan reads its session.
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while session_of(browser.id() as i32) != Some(browser.id() as i32) {
            assert!(std::time::Instant::now() < deadline, "the stand-in browser never led its session");
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        // And the helper must have its command line: `spawn` returns when the
        // child has let go of this process's memory, and the kernel fills in
        // `/proc/PID/cmdline` up to some milliseconds later.
        let names_profile = || {
            let line = std::fs::read(format!("/proc/{}/cmdline", helper.id())).unwrap_or_default();
            line.split(|b| *b == 0).any(|a| a == profile_arg.as_bytes())
        };
        while !names_profile() {
            assert!(std::time::Instant::now() < deadline, "the stand-in helper never got its command line");
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        // A recorded browser whose number now belongs to a process that
        // started at another time (a reused pid): its session is left alone,
        // and only the helper naming the profile is the root's.
        std::fs::write(root.join(OWNER_FILE), gone_controller() + &format!("browser {} 1\n", browser.id())).unwrap();
        let s = scan(&base).unwrap();
        let (_, procs) = s.leftovers.iter().find(|(p, _)| *p == root).expect("proven leftover");
        assert_eq!(*procs, vec![helper.id() as i32], "a reused number's session is not the browser's");

        std::fs::write(root.join(OWNER_FILE), gone_controller() + &browser_line(browser.id() as i32)).unwrap();

        let s = scan(&base).unwrap();
        let (_, procs) = s.leftovers.iter().find(|(p, _)| *p == root).expect("proven leftover");
        let mut expected = vec![browser.id() as i32, helper.id() as i32];
        expected.sort_unstable();
        assert_eq!(*procs, expected);

        let r = remove(&root);
        assert_eq!(r.stopped, 2, "{r:?}");
        assert!(r.removed && !root.exists(), "{r:?}");
        use std::os::unix::process::ExitStatusExt;
        assert_eq!(browser.wait().unwrap().signal(), Some(libc::SIGKILL));
        assert_eq!(helper.wait().unwrap().signal(), Some(libc::SIGKILL));
        assert!(bystander.try_wait().unwrap().is_none(), "an unrelated process was stopped");
        bystander.kill().unwrap();
        bystander.wait().unwrap();
        std::fs::remove_dir_all(&base).unwrap();
    }
}

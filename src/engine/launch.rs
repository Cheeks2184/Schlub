//! Engine discovery and launch.
//!
//! Launch rules (docs/architecture.md, docs/security.md):
//!
//! * Only a trusted engine path is executed: an explicit operator `--engine`, or a
//!   known system install (`compat::detect`). No `$PATH` search, no download, no
//!   wrapper scripts.
//! * The child inherits exactly stdin=/dev/null, stdout=/dev/null, stderr=private
//!   pipe, fd 3 (commands) and fd 4 (replies). Every other descriptor is closed.
//! * The environment is replaced, not inherited: no session bus, display, proxy,
//!   credentials or `LD_*` variables reach the browser. `HOME`, XDG and `TMPDIR`
//!   point inside the job's private data root.
//! * One deliberate exception to "nothing outlives the job": the fontconfig cache
//!   (see [`font_cache_dir`]). It describes the host's installed fonts only.
//! * The browser starts in its own session and process group with a parent-death
//!   signal, so a killed controller cannot leave it running.
//! * The sandbox is never disabled. There is deliberately no flag for it.
//! * Browser flags are fixed here; jobs cannot add any.
//! * In local mode every connection goes through Schlub's relay
//!   (`crate::relay`), which admits only granted destinations; under a host
//!   boundary its firewall does that instead.

use std::ffi::{CString, OsString};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd};
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::policy::OriginPolicy;

/// A private, uniquely named directory holding the browser profile and every
/// file the browser writes. Created with mode 0700 by `mkdtemp`. Only this exact
/// path is ever removed, never a path derived from request input.
#[derive(Debug)]
pub struct DataRoot {
    path: PathBuf,
    removed: bool,
}

/// Longest path a Unix domain socket can bind (`sun_path` is 108 bytes with NUL).
const SUN_PATH_MAX: usize = 107;

/// The deepest socket the browser creates under our data root: Chrome's process
/// singleton lives at `$TMPDIR/com.google.Chrome.XXXXXX/SingletonSocket`, and we
/// point `TMPDIR` at `<root>/tmp`.
const DEEPEST_SOCKET_SUFFIX: &str = "/tmp/com.google.Chrome.XXXXXX/SingletonSocket";

/// Whether a data root created from `template` leaves room for the browser's local
/// sockets. Chrome aborts at startup if a socket path is too long, which would
/// otherwise surface only as an unexplained launch failure.
fn socket_paths_fit(template: &Path) -> bool {
    template.as_os_str().len() + DEEPEST_SOCKET_SUFFIX.len() <= SUN_PATH_MAX
}

impl DataRoot {
    pub fn create() -> std::io::Result<DataRoot> {
        let template = std::env::temp_dir().join("schlub-XXXXXX");
        // Fail before spawning anything, with an actionable message. The path itself
        // is not echoed: results never carry host paths.
        if !socket_paths_fit(&template) {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                format!(
                    "the temporary directory path is too long for the browser's local sockets; set TMPDIR to a directory whose path is at most {} bytes",
                    SUN_PATH_MAX - DEEPEST_SOCKET_SUFFIX.len() - "/schlub-XXXXXX".len()
                ),
            ));
        }
        let mut buf = CString::new(template.as_os_str().as_bytes())
            .map_err(|_| std::io::Error::other("temporary directory path contains NUL"))?
            .into_bytes_with_nul();
        // SAFETY: `buf` is a writable NUL-terminated template ending in XXXXXX.
        let p = unsafe { libc::mkdtemp(buf.as_mut_ptr().cast()) };
        if p.is_null() {
            return Err(std::io::Error::last_os_error());
        }
        buf.pop();
        let path = PathBuf::from(OsString::from_vec(buf));
        let root = DataRoot { path, removed: false };
        // The owner record comes first, so a root whose controller dies at any
        // later point can be proven a leftover (`crate::cleanup`).
        root.write_owner(&crate::cleanup::owner_record(), true)?;
        for sub in ["profile", "home", "tmp", "config", "cache", "data"] {
            std::fs::create_dir(root.path.join(sub))?;
        }
        Ok(root)
    }

    /// Write (or append to) the owner record, private to this user.
    fn write_owner(&self, text: &str, create: bool) -> std::io::Result<()> {
        use std::io::Write;
        use std::os::unix::fs::OpenOptionsExt;
        let mut o = std::fs::OpenOptions::new();
        if create {
            o.write(true).create_new(true);
        } else {
            o.append(true);
        }
        let mut f = o.mode(0o600).custom_flags(libc::O_NOFOLLOW).open(self.path.join(crate::cleanup::OWNER_FILE))?;
        f.write_all(text.as_bytes())
    }

    /// Record the browser's pid (its session id) in the owner record, so
    /// cleanup can find the browser's helpers after an abrupt end.
    pub fn record_browser(&self, pid: i32) -> std::io::Result<()> {
        self.write_owner(&crate::cleanup::browser_line(pid), false)
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Remove the whole tree. Idempotent; returns whether it is gone.
    pub fn remove(&mut self) -> bool {
        if self.removed {
            return true;
        }
        for _ in 0..3 {
            match std::fs::remove_dir_all(&self.path) {
                Ok(()) => {
                    self.removed = true;
                    return true;
                }
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                    self.removed = true;
                    return true;
                }
                // A dying helper may still be writing; retry briefly.
                Err(_) => std::thread::sleep(std::time::Duration::from_millis(30)),
            }
        }
        false
    }
}

impl Drop for DataRoot {
    fn drop(&mut self) {
        self.remove();
    }
}

/// A freshly spawned browser and the parent ends of its pipes.
#[derive(Debug)]
pub struct Spawned {
    pub pid: i32,
    /// We write commands here (browser fd 3).
    pub commands: OwnedFd,
    /// We read replies here (browser fd 4).
    pub replies: OwnedFd,
    /// Browser stderr, kept only for internal failure classification.
    pub stderr: OwnedFd,
}

/// Create a pipe with both ends close-on-exec.
fn cloexec_pipe() -> std::io::Result<(OwnedFd, OwnedFd)> {
    let mut fds = [0 as RawFd; 2];
    // SAFETY: `fds` has room for the two descriptors pipe2 writes.
    if unsafe { libc::pipe2(fds.as_mut_ptr(), libc::O_CLOEXEC) } != 0 {
        return Err(std::io::Error::last_os_error());
    }
    // SAFETY: pipe2 succeeded, so both descriptors are open and owned by us alone.
    Ok(unsafe { (OwnedFd::from_raw_fd(fds[0]), OwnedFd::from_raw_fd(fds[1])) })
}

/// Duplicate `fd` to a close-on-exec descriptor numbered at least 10, so the child
/// side can be `dup2`'d onto 3 and 4 without colliding with its own source fds.
fn high_fd(fd: OwnedFd) -> std::io::Result<OwnedFd> {
    // SAFETY: F_DUPFD_CLOEXEC on a valid descriptor; the result is a new owned fd.
    let r = unsafe { libc::fcntl(fd.as_raw_fd(), libc::F_DUPFD_CLOEXEC, 10) };
    if r < 0 {
        return Err(std::io::Error::last_os_error());
    }
    // SAFETY: fcntl returned a fresh descriptor that nothing else owns.
    Ok(unsafe { OwnedFd::from_raw_fd(r) })
}

/// Fixed browser arguments. Each disables a background service that could reach the
/// network or write outside the data root, or pins behaviour the controller relies on.
pub fn browser_args(root: &Path, policy: &OriginPolicy, relay: Option<std::net::SocketAddr>) -> Vec<OsString> {
    let profile = root.join("profile");
    let mut args: Vec<OsString> = vec![
        "--headless".into(),
        "--remote-debugging-pipe".into(),
        {
            let mut a = OsString::from("--user-data-dir=");
            a.push(profile.as_os_str());
            a
        },
        "--no-first-run".into(),
        "--no-default-browser-check".into(),
        "--disable-background-networking".into(),
        "--disable-component-update".into(),
        "--disable-domain-reliability".into(),
        "--disable-client-side-phishing-detection".into(),
        "--disable-sync".into(),
        "--disable-extensions".into(),
        "--disable-default-apps".into(),
        "--disable-breakpad".into(),
        "--no-pings".into(),
        "--password-store=basic".into(),
        "--use-mock-keychain".into(),
        "--deny-permission-prompts".into(),
        "--mute-audio".into(),
        // HTTP over TCP only: no QUIC (UDP), which a host boundary blocks and
        // which would only add failed attempts (S5).
        "--disable-quic".into(),
        // Bounds the HTTP cache only (the largest grower in a long session;
        // Chrome would otherwise size it from free disk space). Other profile
        // stores (service-worker caches, IndexedDB) are not capped (S5 limit).
        format!("--disk-cache-size={}", crate::limits::BROWSER_DISK_CACHE_BYTES).into(),
        "--window-size=1280,720".into(),
        "--disable-features=Translate,OptimizationHints,MediaRouter,DialMediaRouteProvider,AutofillServerCommunication,InterestFeedContentSuggestions,CertificateTransparencyComponentUpdater".into(),
    ];
    let mut rules = policy.host_resolver_rules();
    if let Some(r) = relay {
        // The resolver's `MAP * ~NOTFOUND` covers IP literals too, the
        // relay's own address included: without this exception the browser
        // cannot reach its proxy and every load fails.
        rules.push_str(&format!(" , EXCLUDE {}", r.ip()));
    }
    args.push(format!("--host-resolver-rules={rules}").into());
    if let Some(r) = relay {
        // Every connection through the relay (local mode, `crate::relay`).
        // `<-loopback>` removes Chromium's implicit bypass of loopback hosts,
        // which are the only ones local mode grants; without it, loopback
        // connections would go direct and the relay would check nothing.
        args.push(format!("--proxy-server=socks5://{r}").into());
        args.push("--proxy-bypass-list=<-loopback>".into());
    }
    args.push("about:blank".into());
    args
}

/// Profile preferences written before the browser starts (S4c). PDFs open as
/// downloads rather than in the built-in viewer: the viewer is a privileged
/// extension frame that exposes no page text to the protocol (measured on
/// Chrome 159; docs/s4c.md#pdf-coverage), and a download is quarantined under
/// a grant or refused, never shown in a frame the agent could act in.
///
/// Network prediction is off (`net.network_prediction_options` = 2, "never";
/// S5). Otherwise Chrome preconnects to a frame's origin before the request
/// reaches the request policy: a page framing a denied loopback port opened a
/// TCP connection to it in 10 of 10 runs on Chrome 159, and 0 of 10 with this
/// setting (`tests/s5_policy.rs`). Names never resolve for ungranted hosts
/// (`--host-resolver-rules`), but IP literals need no lookup. The host
/// boundary (docs/s5.md#host-boundary) is still what stops connections.
///
/// WebRTC may use only proxied connections (`webrtc.ip_handling_policy` =
/// `disable_non_proxied_udp`, S5). WebRTC's UDP never passes the relay or the
/// request policy: a page's STUN request reached a denied loopback UDP port
/// on Chrome 159 without this, and did not with it. The command-line switch
/// of the same name had no effect there. With it WebRTC can only use TCP
/// through the proxy, which the relay refuses unless the destination is
/// granted. Under a host boundary the firewall drops UDP anyway.
fn write_profile_preferences(root: &Path) -> std::io::Result<()> {
    use std::os::unix::fs::DirBuilderExt;
    let dir = root.join("profile").join("Default");
    std::fs::DirBuilder::new().recursive(true).mode(0o700).create(&dir)?;
    std::fs::write(
        dir.join("Preferences"),
        br#"{"plugins":{"always_open_pdf_externally":true},"net":{"network_prediction_options":2},"webrtc":{"ip_handling_policy":"disable_non_proxied_udp"}}"#,
    )
}

/// Spawn the browser. The caller owns cleanup of the returned process.
/// Persistent fontconfig cache shared by all jobs of this user.
///
/// Chrome bundles its own fontconfig, whose cache format is newer than most
/// distributions' system caches. With an empty `XDG_CACHE_HOME` every fresh data
/// root rebuilt the whole font cache before the browser answered its first
/// command: about 230 ms and 1.5 MB of writes per launch on the reference host
/// (docs/decisions/D1-backend.md). The cache holds font file metadata derived from
/// the host's installed fonts, nothing from pages or jobs: web fonts never pass
/// through fontconfig, and only the browser process (not a sandboxed renderer)
/// writes it. Every other cache stays inside the disposable data root.
///
/// Location: `$XDG_CACHE_HOME/schlub/fontconfig`, else `$HOME/.cache/schlub/fontconfig`,
/// created with mode 0700. If neither variable gives an absolute path, or the
/// directory is not a real directory owned by us and closed to other users, no
/// shared cache is used and launches are simply slower.
pub fn font_cache_dir() -> Option<PathBuf> {
    font_cache_dir_from(std::env::var_os("XDG_CACHE_HOME"), std::env::var_os("HOME"))
}

fn font_cache_dir_from(xdg_cache: Option<OsString>, home: Option<OsString>) -> Option<PathBuf> {
    use std::os::unix::fs::{DirBuilderExt, MetadataExt};
    let base = match (xdg_cache.map(PathBuf::from), home.map(PathBuf::from)) {
        (Some(x), _) if x.is_absolute() => x,
        (_, Some(h)) if h.is_absolute() => h.join(".cache"),
        _ => return None,
    };
    let dir = base.join("schlub").join("fontconfig");
    std::fs::DirBuilder::new().recursive(true).mode(0o700).create(&dir).ok()?;
    let meta = std::fs::symlink_metadata(&dir).ok()?;
    // SAFETY: geteuid has no preconditions.
    let me = unsafe { libc::geteuid() };
    (meta.is_dir() && meta.uid() == me && meta.mode() & 0o022 == 0).then_some(dir)
}

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;").replace('\'', "&apos;")
}

/// A fontconfig file that puts the shared cache first (fontconfig writes to the
/// first writable `cachedir`) and otherwise loads the system configuration
/// unchanged. `None` if the path is not UTF-8.
fn font_config_xml(cache: &Path) -> Option<String> {
    let cache = xml_escape(cache.to_str()?);
    Some(format!(
        "<?xml version=\"1.0\"?>\n<!DOCTYPE fontconfig SYSTEM \"urn:fontconfig:fonts.dtd\">\n<!-- Written by Schlub for one browser job. -->\n<fontconfig>\n  <cachedir>{cache}</cachedir>\n  <include ignore_missing=\"yes\">/etc/fonts/fonts.conf</include>\n</fontconfig>\n"
    ))
}

pub fn spawn(engine: &Path, root: &DataRoot, policy: &OriginPolicy, relay: Option<std::net::SocketAddr>) -> std::io::Result<Spawned> {
    // Parent writes commands -> child reads on fd 3.
    let (cmd_child_read, cmd_parent_write) = cloexec_pipe()?;
    // Child writes replies on fd 4 -> parent reads.
    let (reply_parent_read, reply_child_write) = cloexec_pipe()?;
    let (err_parent_read, err_child_write) = cloexec_pipe()?;
    let cmd_child_read = high_fd(cmd_child_read)?;
    let reply_child_write = high_fd(reply_child_write)?;
    let child_in = cmd_child_read.as_raw_fd();
    let child_out = reply_child_write.as_raw_fd();
    // SAFETY: getpid has no preconditions.
    let parent_pid = unsafe { libc::getpid() };

    let r = root.path();
    let mut cmd = Command::new(engine);
    cmd.args(browser_args(r, policy, relay))
        .env_clear()
        .env("HOME", r.join("home"))
        .env("TMPDIR", r.join("tmp"))
        .env("XDG_CONFIG_HOME", r.join("config"))
        .env("XDG_CACHE_HOME", r.join("cache"))
        .env("XDG_DATA_HOME", r.join("data"))
        .env("PATH", "/usr/bin:/bin")
        .env("LANG", "C.UTF-8")
        .current_dir(r)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::from(err_child_write));

    // SAFETY: the closure runs in the forked child before exec and only calls
    // async-signal-safe functions (dup2, setsid, prctl, getppid, syscall, _exit).
    // It captures plain integers only.
    unsafe {
        cmd.pre_exec(move || {
            // Own session and process group: cleanup can signal the whole group.
            if libc::setsid() < 0 {
                return Err(std::io::Error::last_os_error());
            }
            // Die with the controller, even if it is SIGKILLed.
            if libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL, 0, 0, 0) != 0 {
                return Err(std::io::Error::last_os_error());
            }
            // The parent may have died before prctl took effect.
            if libc::getppid() != parent_pid {
                libc::_exit(1);
            }
            // dup2 onto 3/4 clears close-on-exec on the new descriptors only.
            if libc::dup2(child_in, 3) < 0 || libc::dup2(child_out, 4) < 0 {
                return Err(std::io::Error::last_os_error());
            }
            // Mark every other descriptor close-on-exec in case a library leaked one
            // without the flag. CLOSE_RANGE_CLOEXEC (not a plain close) keeps the
            // standard library's exec-error pipe working until exec succeeds. Failure
            // (old kernels) is harmless: every descriptor we create is already CLOEXEC.
            const CLOSE_RANGE_CLOEXEC: u32 = 1 << 2;
            libc::syscall(libc::SYS_close_range, 5u32, u32::MAX, CLOSE_RANGE_CLOEXEC);
            Ok(())
        });
    }
    write_profile_preferences(r)?;
    if let Some(xml) = font_cache_dir().as_deref().and_then(font_config_xml) {
        let conf = r.join("config").join("fonts.conf");
        std::fs::write(&conf, xml)?;
        cmd.env("FONTCONFIG_FILE", conf);
    }
    let child = cmd.spawn()?;
    // Drop our copies of the child's ends so EOF is observed when the browser exits.
    drop(cmd_child_read);
    drop(reply_child_write);
    drop(cmd);
    Ok(Spawned { pid: child.id() as i32, commands: cmd_parent_write, replies: reply_parent_read, stderr: err_parent_read })
    // `child` (std::process::Child) is dropped without waiting; reaping is done by
    // the process supervisor via pidfd/waitpid so the PID stays reserved until then.
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn font_cache_is_private_and_config_is_escaped() {
        use std::os::unix::fs::PermissionsExt;
        let base = DataRoot::create().unwrap();
        let home = base.path().join("home");
        let dir = font_cache_dir_from(None, Some(home.clone().into())).expect("cache dir");
        assert_eq!(dir, home.join(".cache/schlub/fontconfig"));
        assert_eq!(std::fs::metadata(&dir).unwrap().permissions().mode() & 0o777, 0o700);
        // XDG_CACHE_HOME wins when absolute; relative values are ignored.
        let x = base.path().join("cache");
        assert_eq!(font_cache_dir_from(Some(x.clone().into()), None), Some(x.join("schlub/fontconfig")));
        assert_eq!(font_cache_dir_from(Some("rel".into()), Some(home.clone().into())), Some(dir.clone()));
        assert_eq!(font_cache_dir_from(None, None), None);
        // A directory others can write is refused.
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o777)).unwrap();
        assert_eq!(font_cache_dir_from(None, Some(home.into())), None);
        let xml = font_config_xml(Path::new("/a&b/<c>")).unwrap();
        assert!(xml.contains("<cachedir>/a&amp;b/&lt;c&gt;</cachedir>"));
        assert!(xml.find("<cachedir>").unwrap() < xml.find("<include").unwrap(), "shared cache must come first");
    }

    #[test]
    fn long_temp_dirs_are_refused_before_launch() {
        assert!(socket_paths_fit(Path::new("/tmp/schlub-XXXXXX")));
        let long = format!("/{}/schlub-XXXXXX", "d".repeat(60));
        assert!(!socket_paths_fit(Path::new(&long)));
        // The documented limit is exactly the boundary.
        let max = SUN_PATH_MAX - DEEPEST_SOCKET_SUFFIX.len() - "/schlub-XXXXXX".len();
        let fits = format!("/{}/schlub-XXXXXX", "d".repeat(max - 1));
        assert!(socket_paths_fit(Path::new(&fits)));
        let over = format!("/{}/schlub-XXXXXX", "d".repeat(max));
        assert!(!socket_paths_fit(Path::new(&over)));
    }

    #[test]
    fn data_root_is_private_and_removed() {
        use std::os::unix::fs::PermissionsExt;
        let mut root = DataRoot::create().unwrap();
        let p = root.path().to_path_buf();
        let mode = std::fs::metadata(&p).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o700);
        std::fs::write(p.join("profile/x"), b"1").unwrap();
        assert!(root.remove());
        assert!(!p.exists());
        assert!(root.remove());
    }

    #[test]
    fn args_never_disable_the_sandbox_or_open_a_port() {
        let policy = OriginPolicy::new(vec![OriginPolicy::parse_grant("http://127.0.0.1:1").unwrap()]);
        let relay = std::net::SocketAddr::new(crate::relay::RELAY_IP.into(), 4321);
        let args = browser_args(Path::new("/x"), &policy, Some(relay));
        assert!(args.iter().any(|a| *a == *format!("--proxy-server=socks5://{relay}")), "connections go through the relay");
        assert!(args.iter().any(|a| a == "--proxy-bypass-list=<-loopback>"), "loopback is relayed too");
        let rules = args.iter().map(|a| a.to_string_lossy()).find(|a| a.starts_with("--host-resolver-rules=")).unwrap().into_owned();
        assert!(rules.ends_with(&format!("EXCLUDE {}", relay.ip())), "the relay's address resolves: {rules}");
        for a in &args {
            let s = a.to_string_lossy();
            assert!(!s.contains("no-sandbox"), "{s}");
            assert!(!s.contains("disable-setuid-sandbox"), "{s}");
            assert!(!s.contains("remote-debugging-port"), "{s}");
            assert!(!s.contains("remote-allow-origins"), "{s}");
        }
        assert!(args.iter().any(|a| a == "--remote-debugging-pipe"));
        let cache = format!("--disk-cache-size={}", crate::limits::BROWSER_DISK_CACHE_BYTES);
        assert!(args.iter().any(|a| *a == *cache), "the disk cache is bounded");
    }
}

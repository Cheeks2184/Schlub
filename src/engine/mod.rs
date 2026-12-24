//! One disposable browser: launch, verify, close. Owns the process tree, the private
//! pipe connection and the data root, and guarantees teardown on every path.

pub mod launch;
pub mod process;
pub mod sandbox;

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use serde_json::json;
use tokio::io::AsyncReadExt;
use tokio::net::unix::pipe;
use tokio::sync::mpsc;
use tokio::time::Instant;

use crate::cdp::{CdpError, Connection, Event};
use crate::compat::detect::{Choice, Selected};
use crate::compat::{self, Assessment, Manifest, RunPolicy};
use crate::limits;
use crate::policy::OriginPolicy;
use crate::protocol::outcome::Cleanup;
use launch::DataRoot;
use process::BrowserProcess;

#[derive(Debug, Clone)]
pub enum EngineError {
    Missing(String),
    /// The build is refused. The assessment carries the structured diagnosis and
    /// remedy for `error.detail.compatibility`.
    Incompatible(Box<Assessment>),
    SandboxUnavailable(String),
    LaunchFailed(String),
    Deadline,
}

/// A running, verified browser.
#[derive(Debug)]
pub struct Engine {
    pub conn: Connection,
    events: Option<mpsc::Receiver<Event>>,
    process: BrowserProcess,
    root: DataRoot,
    stderr_tail: Arc<Mutex<VecDeque<u8>>>,
    /// Engine product string, e.g. "Chrome/159.0.8154.112".
    pub product: String,
    /// Which installation was launched.
    pub selected: Selected,
    /// Compatibility judgement from the manifest; capability checks may refine it
    /// after attach (see `runtime::open`).
    pub assessment: Assessment,
    pub sandbox: sandbox::SandboxEvidence,
    cleanup: Option<Cleanup>,
    /// Local mode's connection check (`crate::relay`); `None` under a host
    /// boundary. Kept for the browser's lifetime and dropped with it.
    #[expect(dead_code, reason = "held, never read: dropping it stops the relay")]
    relay: Option<crate::relay::Relay>,
}

fn spawn_stderr_ring(fd: std::os::fd::OwnedFd) -> Arc<Mutex<VecDeque<u8>>> {
    let ring = Arc::new(Mutex::new(VecDeque::with_capacity(limits::STDERR_RING_BYTES)));
    if let Ok(mut rx) = pipe::Receiver::from_owned_fd(fd) {
        let r = ring.clone();
        tokio::spawn(async move {
            let mut buf = [0u8; 4096];
            // Keep only the most recent bytes; this never reaches agents or logs.
            while let Ok(n) = rx.read(&mut buf).await {
                if n == 0 {
                    break;
                }
                let mut q = r.lock().expect("stderr ring poisoned");
                q.extend(&buf[..n]);
                let excess = q.len().saturating_sub(limits::STDERR_RING_BYTES);
                q.drain(..excess);
            }
        });
    }
    ring
}

/// Survey compatible alternatives (one `--version` per installed browser) on
/// a blocking thread, so a refusal never stalls other requests on the executor.
async fn alternatives_off_executor(current: std::path::PathBuf) -> Vec<serde_json::Value> {
    tokio::task::spawn_blocking(move || compat::detect::alternatives(&current, Manifest::embedded())).await.unwrap_or_default()
}

impl Engine {
    /// Launch and verify a fresh browser. On any failure after spawning, everything
    /// is torn down before returning, and the cleanup record is returned with the error.
    pub async fn launch(choice: &Choice, policy: &Arc<OriginPolicy>, deadline: Instant) -> Result<Engine, (EngineError, Option<Cleanup>)> {
        let selected = compat::detect::select(choice).map_err(|m| (EngineError::Missing(m), None))?;
        let path = selected.path.clone();
        // Local mode: the relay starts first, so the browser never runs
        // without it (no fallback to direct connections).
        let relay = if policy.under_boundary() {
            None
        } else {
            Some(crate::relay::Relay::start(policy.clone()).await.map_err(|e| {
                (
                    EngineError::LaunchFailed(format!(
                        "Could not start the connection check on {}: {e}. Schlub will not run the browser without it.",
                        crate::relay::RELAY_IP
                    )),
                    None,
                )
            })?)
        };
        let root = DataRoot::create()
            .map_err(|e| (EngineError::LaunchFailed(format!("Could not create a private data directory: {e}.")), None))?;
        let spawned = launch::spawn(&path, &root, policy, relay.as_ref().map(crate::relay::Relay::addr))
            .map_err(|e| (EngineError::LaunchFailed(format!("Could not start the browser at {}: {e}", path.display())), None))?;
        // Best effort: without it, cleanup after an abrupt end still finds the
        // browser's processes by their profile folder.
        let _ = root.record_browser(spawned.pid);
        let process = match BrowserProcess::adopt(spawned.pid) {
            Ok(p) => p,
            Err(e) => {
                // Without a pidfd we cannot supervise safely; kill the group directly
                // (the leader is our unreaped child) and give up.
                // SAFETY: plain killpg on our own unreaped child's group.
                unsafe { libc::killpg(spawned.pid, libc::SIGKILL) };
                return Err((EngineError::LaunchFailed(format!("Could not supervise the browser: {e}")), None));
            }
        };
        let stderr_tail = spawn_stderr_ring(spawned.stderr);
        let reader = pipe::Receiver::from_owned_fd(spawned.replies);
        let writer = pipe::Sender::from_owned_fd(spawned.commands);
        let (reader, writer) = match (reader, writer) {
            (Ok(r), Ok(w)) => (r, w),
            _ => {
                let mut eng = Engine::partial(process, root, stderr_tail, selected);
                let c = eng.teardown().await;
                return Err((EngineError::LaunchFailed("Could not open the browser pipe.".into()), Some(c)));
            }
        };
        let (conn, events) = Connection::start(reader, writer);
        let manifest = Manifest::embedded();
        let mut eng = Engine {
            conn,
            events: Some(events),
            process,
            root,
            stderr_tail,
            product: String::new(),
            selected,
            assessment: compat::classify("", None, manifest),
            sandbox: Default::default(),
            cleanup: None,
            relay,
        };
        let launch_deadline = deadline.min(Instant::now() + limits::LAUNCH_BUDGET);
        match eng.conn.call("Browser.getVersion", json!({}), None, launch_deadline).await {
            Ok(v) => {
                eng.product = v.get("product").and_then(|p| p.as_str()).unwrap_or_default().to_string();
                let protocol = v.get("protocolVersion").and_then(|p| p.as_str());
                eng.assessment = compat::classify(&eng.product, protocol, manifest);
            }
            Err(e) => {
                let err = eng.classify_launch_failure(&e, deadline).await;
                let c = eng.close().await;
                return Err((err, Some(c)));
            }
        }
        // Version gate first: a build the manifest refuses is never used, whatever
        // its capabilities. Alternatives are surveyed only on this (rare) path.
        if eng.assessment.policy == RunPolicy::Refuse {
            let mut a = eng.assessment.clone();
            let c = eng.close().await;
            a.suggest(alternatives_off_executor(path.clone()).await);
            return Err((EngineError::Incompatible(Box::new(a)), Some(c)));
        }
        match sandbox::verify(eng.process.pid(), launch_deadline).await {
            Ok(ev) => eng.sandbox = ev,
            Err(_) if Instant::now() >= deadline => {
                let c = eng.close().await;
                return Err((EngineError::Deadline, Some(c)));
            }
            Err(ev) => {
                let msg = format!(
                    "The browser started without an active sandbox ({} helper processes inspected). Schlub will not run it unsandboxed.",
                    ev.inspected
                );
                let c = eng.close().await;
                return Err((EngineError::SandboxUnavailable(msg), Some(c)));
            }
        }
        Ok(eng)
    }

    fn partial(process: BrowserProcess, root: DataRoot, stderr_tail: Arc<Mutex<VecDeque<u8>>>, selected: Selected) -> Engine {
        let (closed_conn, _) = Connection::start(tokio::io::empty(), tokio::io::sink());
        Engine {
            conn: closed_conn,
            events: None,
            process,
            root,
            stderr_tail,
            product: String::new(),
            selected,
            assessment: compat::classify("", None, Manifest::embedded()),
            sandbox: Default::default(),
            cleanup: None,
            relay: None,
        }
    }

    async fn classify_launch_failure(&self, e: &CdpError, deadline: Instant) -> EngineError {
        // Let a dying browser finish writing its last stderr lines.
        let _ = self.process.wait_exit(Instant::now() + std::time::Duration::from_millis(300)).await;
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        let tail: Vec<u8> = self.stderr_tail.lock().expect("stderr ring poisoned").iter().copied().collect();
        let tail = String::from_utf8_lossy(&tail);
        if tail.contains("No usable sandbox") || tail.contains("sandbox") && tail.contains("FATAL") {
            return EngineError::SandboxUnavailable(
                "The browser could not start its sandbox on this system. Schlub will not run it unsandboxed. Run `schlub doctor` for the cause and remedy."
                    .into(),
            );
        }
        if matches!(e, CdpError::Timeout) && Instant::now() >= deadline {
            return EngineError::Deadline;
        }
        // A browser too old (or too foreign) to start with Schlub's flags never
        // answers over CDP, so its version is unknown here. Ask the binary itself
        // (about 20 ms, failure path only) so the operator gets "update the
        // browser" rather than a bare startup failure.
        let path = self.selected.path.clone();
        let line =
            tokio::task::spawn_blocking(move || compat::detect::version_of(&path, std::time::Duration::from_secs(2))).await.ok().flatten();
        if let Some(line) = line {
            let manifest = Manifest::embedded();
            let mut a = compat::classify(&line, None, manifest);
            if a.policy == RunPolicy::Refuse {
                a.suggest(alternatives_off_executor(self.selected.path.clone()).await);
                return EngineError::Incompatible(Box::new(a));
            }
        }
        EngineError::LaunchFailed("The browser exited during startup.".into())
    }

    /// Take the event stream (once) for the session's event pump.
    pub fn take_events(&mut self) -> Option<mpsc::Receiver<Event>> {
        self.events.take()
    }

    pub fn pid(&self) -> i32 {
        self.process.pid()
    }

    /// The session's private data root (S4c keeps transfers in it).
    pub fn data_path(&self) -> &std::path::Path {
        self.root.path()
    }

    pub fn browser_exited(&self) -> bool {
        self.process.has_exited()
    }

    /// Close politely, then make sure. Idempotent: a second call returns the first
    /// call's record without doing anything.
    pub async fn close(&mut self) -> Cleanup {
        if let Some(c) = &self.cleanup {
            return c.clone();
        }
        let started = Instant::now();
        let mut graceful = false;
        if !self.conn.is_closed() && !self.process.has_exited() {
            let d = started + limits::GRACEFUL_CLOSE;
            let _ = self.conn.call("Browser.close", json!({}), None, d).await;
            graceful = self.process.wait_exit(d).await;
        }
        let mut c = self.teardown().await;
        // `graceful` means exactly "exited in response to our close request". A
        // browser that crashed or was killed before close is never graceful, even
        // if all its helpers then exited by themselves.
        c.graceful = graceful;
        self.cleanup = Some(c.clone());
        c
    }

    async fn teardown(&mut self) -> Cleanup {
        self.conn.shutdown();
        let t = self.process.teardown(limits::CLEANUP_GRACE.saturating_sub(limits::GRACEFUL_CLOSE)).await;
        let data_removed = self.root.remove();
        // No close request was answered here; `close` sets `graceful` when one was.
        let c = Cleanup { graceful: false, killed: t.killed, remaining: t.remaining, data_removed };
        self.cleanup = Some(c.clone());
        c
    }
}

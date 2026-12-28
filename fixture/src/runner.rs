//! Black-box runner: spawns the real `schlub` executable on one job and observes it
//! from outside (process tree, memory, listening sockets, temporary files).
//!
//! Used by the integration tests and by the S1 and S2 gate runners so all grade
//! exactly the same way. A [`Transport`] selects the interface: the one-shot CLI,
//! or one complete lifetime of a persistent adapter (`stdio`, `mcp`, or the Rust
//! client example) carrying the same single request.

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::CString;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::{Duration, Instant};

use serde::Serialize;
use serde_json::Value;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::process::Command;

use crate::procs::{self, TreeWatch};
use crate::server::Fixture;

/// What to do to the run while it is in flight.
#[derive(Debug, Clone, Copy, Default)]
pub enum Disturbance {
    #[default]
    None,
    /// SIGKILL the browser main process as soon as the fixture commits a `crash` write.
    KillBrowserOnCommit,
    /// Send a signal to the controller `after` the allowed origin first serves
    /// a request whose path starts with `path` during this run ("cancelled
    /// before dispatch": the page is loaded and a later step is waiting). Tied
    /// to the page, not to a time from spawn: a CI runner once took over 2 s to
    /// launch, and a 2 s signal arrived before the navigation had finished, so
    /// the waiting step had not started.
    SignalControllerAfterServe { path: &'static str, after: Duration, signal: i32 },
    /// Send a signal to the controller `after` the fixture commits a write
    /// (`stall` and `crash` variants). For "cancelled after dispatch": the
    /// signal follows the server-side effect itself, however slow the host,
    /// instead of a fixed time from spawn that a slow launch can outrun (a CI
    /// runner once took 1.2 s to launch and was still filling the form when a
    /// 2.5 s signal arrived).
    SignalControllerAfterCommit { after: Duration, signal: i32 },
}

/// How the request reaches the controller.
#[derive(Debug, Clone, Default)]
pub enum Transport {
    /// `schlub run --json`, request on stdin, one result line on stdout.
    #[default]
    Cli,
    /// `schlub stdio`: one `schlub.call`, then stdin closes (end of lifetime).
    Stdio,
    /// `schlub mcp`: one modern-era `tools/call`, then stdin closes.
    Mcp,
    /// The Rust client: this example binary (`examples/client_run.rs`) reads the
    /// request on stdin, sends it through `schlub::client::Client` (which runs
    /// `schlub stdio`) and prints the outcome line.
    Client(PathBuf),
}

impl Transport {
    pub fn name(&self) -> &'static str {
        match self {
            Transport::Cli => "cli",
            Transport::Stdio => "stdio",
            Transport::Mcp => "mcp",
            Transport::Client(_) => "client",
        }
    }

    fn persistent(&self) -> bool {
        matches!(self, Transport::Stdio | Transport::Mcp)
    }
}

/// Frame the request for a persistent adapter. The MCP form maps `op` to the
/// `schlub_<op>` tool, with the op's args plus `id` and `timeoutMs`.
fn frame(transport: &Transport, job: &Value) -> Vec<u8> {
    let msg = match transport {
        Transport::Mcp => {
            let mut args = job.get("args").and_then(Value::as_object).cloned().unwrap_or_default();
            for k in ["id", "timeoutMs"] {
                if let Some(v) = job.get(k) {
                    args.insert(k.into(), v.clone());
                }
            }
            let name = format!("schlub_{}", job.get("op").and_then(Value::as_str).unwrap_or(""));
            serde_json::json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {
                "_meta": {"io.modelcontextprotocol/protocolVersion": "2026-07-28"},
                "name": name, "arguments": args}})
        }
        _ => serde_json::json!({"jsonrpc": "2.0", "id": 1, "method": "schlub.call", "params": job}),
    };
    let mut b = serde_json::to_vec(&msg).expect("serialize frame");
    b.push(b'\n');
    b
}

/// Extract the outcome from a persistent adapter's single response line; `None`
/// if it is not exactly the expected response.
fn unframe(transport: &Transport, line: &Value) -> Option<Value> {
    if line.get("jsonrpc")? != "2.0" || line.get("id")? != 1 {
        return None;
    }
    let result = line.get("result")?;
    match transport {
        // The text content is the result every MCP client reads. Since S13,
        // Schlub sends it once by default (`single-copy`); with
        // `--experiment no-single-copy` it also sends `structuredContent`,
        // which must then be the same object. The outcome is graded the same
        // way in both forms.
        Transport::Mcp => {
            let text: Value = serde_json::from_str(result.get("content")?.get(0)?.get("text")?.as_str()?).ok()?;
            match result.get("structuredContent") {
                None => Some(text),
                Some(structured) => (*structured == text).then_some(text),
            }
        }
        _ => Some(result.clone()),
    }
}

#[derive(Debug, Clone)]
pub struct RunSpec {
    pub exe: PathBuf,
    pub transport: Transport,
    /// Origins granted with `--allow-origin` (operator grant, not part of the job).
    pub allow: Vec<String>,
    /// Explicit `--engine` path, if any.
    pub engine: Option<PathBuf>,
    /// The job written to stdin. `Raw` lets tests send malformed input.
    pub job: JobInput,
    pub disturbance: Disturbance,
    /// Sample PSS memory while the run is in flight (adds a little overhead).
    pub sample_memory: bool,
    /// Hard ceiling for the whole run, after which the test kills everything and fails.
    pub hard_timeout: Duration,
}

#[derive(Debug, Clone)]
pub enum JobInput {
    Json(Value),
    Raw(Vec<u8>),
}

#[derive(Debug, Clone, Serialize)]
pub struct RunOutcome {
    /// Parsed stdout, or `Value::Null` if stdout was not exactly one JSON document.
    pub result: Value,
    pub stdout_clean: bool,
    pub exit_code: Option<i32>,
    /// Wall time from spawn to controller exit, measured by the runner.
    pub wall_ms: f64,
    pub hard_timeout_hit: bool,
    pub processes_seen: usize,
    pub surviving_processes: usize,
    pub leftover_temp_entries: usize,
    pub unexpected_listeners: usize,
    /// Whether the controller held its connection relay's listener (0 or 1).
    pub relay_listeners: usize,
    /// When the runner signalled the controller (a `SignalController*`
    /// disturbance), in ms from spawn.
    pub signalled_ms: Option<f64>,
    pub peak_tree_pss_kib: u64,
    pub peak_controller_pss_kib: u64,
    pub controller_peak_rss_kib: u64,
    pub stderr_bytes: usize,
}

/// Create a private empty directory (mode 0700) for the controller's TMPDIR.
fn make_temp_dir() -> PathBuf {
    let template = std::env::temp_dir().join("schlub-test-XXXXXX");
    let c = CString::new(template.as_os_str().as_bytes()).expect("temp path has no NUL");
    let mut buf = c.into_bytes_with_nul();
    // SAFETY: `buf` is a writable, NUL-terminated template as mkdtemp requires.
    let p = unsafe { libc::mkdtemp(buf.as_mut_ptr().cast()) };
    assert!(!p.is_null(), "mkdtemp failed: {}", std::io::Error::last_os_error());
    buf.pop();
    PathBuf::from(<std::ffi::OsString as std::os::unix::ffi::OsStringExt>::from_vec(buf))
}

fn count_entries(dir: &Path) -> usize {
    std::fs::read_dir(dir).map(|d| d.count()).unwrap_or(0)
}

/// Socket inodes in LISTEN state in this network namespace, with their local
/// address as `/proc/net/tcp*` prints it.
fn listening_inodes() -> BTreeMap<u64, String> {
    let mut out = BTreeMap::new();
    for file in ["/proc/net/tcp", "/proc/net/tcp6"] {
        let Ok(raw) = std::fs::read_to_string(file) else { continue };
        for line in raw.lines().skip(1) {
            let cols: Vec<&str> = line.split_whitespace().collect();
            if cols.len() > 9
                && cols[3] == "0A"
                && let Ok(inode) = cols[9].parse()
            {
                out.insert(inode, cols[1].to_string());
            }
        }
    }
    out
}

/// Schlub's local-mode connection relay listens on this loopback address
/// (`schlub::relay::RELAY_IP`, 127.83.0.1), written as `/proc/net/tcp` stores
/// it: the address bytes read as a little-endian integer on the hosts the gate
/// supports.
const RELAY_ADDR_HEX: &str = "0100537F";

/// Listening sockets held by the controller's process tree.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
struct Listeners {
    /// Any listener except the one below.
    unexpected: usize,
    /// One listener on the relay address held by the controller under test:
    /// the root process, or (for the Rust client transport, whose root is the
    /// client and whose child is `schlub stdio`) a process running the
    /// controller's own executable. The relay is the local-mode connection
    /// check (docs/decisions/D4), not a debug or control port: it serves only
    /// Schlub's own user and admits only granted destinations. A second one,
    /// or one held by any other process (a browser process, say), counts as
    /// unexpected.
    relay: usize,
}

/// Whether `pid` runs the controller executable `exe` (compared after
/// resolving links, as `/proc/PID/exe` is).
fn runs_exe(pid: i32, exe: Option<&Path>) -> bool {
    let Some(exe) = exe else { return false };
    let (Ok(a), Ok(b)) = (std::fs::read_link(format!("/proc/{pid}/exe")), std::fs::canonicalize(exe)) else { return false };
    a == b
}

fn tree_listeners(root: i32, controller_exe: Option<&Path>) -> Listeners {
    let listening = listening_inodes();
    let mut found = Listeners::default();
    if listening.is_empty() {
        return found;
    }
    let mut pids: Vec<i32> = procs::descendants(root).into_iter().map(|p| p.pid).collect();
    pids.push(root);
    let mut owned = BTreeSet::new();
    for pid in pids {
        let Ok(fds) = std::fs::read_dir(format!("/proc/{pid}/fd")) else { continue };
        for fd in fds.flatten() {
            if let Ok(target) = std::fs::read_link(fd.path()) {
                let t = target.to_string_lossy();
                if let Some(inode) = t.strip_prefix("socket:[").and_then(|s| s.strip_suffix(']'))
                    && let Ok(i) = inode.parse::<u64>()
                    && let Some(addr) = listening.get(&i)
                    && owned.insert(i)
                {
                    let relay = (pid == root || runs_exe(pid, controller_exe)) && addr.split(':').next() == Some(RELAY_ADDR_HEX);
                    if relay && found.relay == 0 {
                        found.relay = 1;
                    } else {
                        found.unexpected += 1;
                    }
                }
            }
        }
    }
    found
}

/// The browser main process: the controller's direct child.
fn browser_main(controller: i32) -> Option<i32> {
    procs::descendants(controller)
        .into_iter()
        .find(|p| {
            std::fs::read_to_string(format!("/proc/{}/stat", p.pid))
                .ok()
                .and_then(|s| s.rsplit_once(')').map(|(_, r)| r.split_whitespace().nth(1).map(str::to_string)))
                .flatten()
                .and_then(|pp| pp.parse::<i32>().ok())
                == Some(controller)
        })
        .map(|p| p.pid)
}

pub async fn run(fixture: &Fixture, spec: RunSpec) -> RunOutcome {
    // Paths served before this run (a fixture can be shared by several runs)
    // never arm the signal. Taken before the controller starts, so a page it
    // loads quickly is never mistaken for an earlier one (PR #13 review).
    let mut served_from = match spec.disturbance {
        Disturbance::SignalControllerAfterServe { .. } => Some(fixture.snapshot().allowed_paths.len()),
        _ => None,
    };
    let tmp = make_temp_dir();
    let mut cmd = match &spec.transport {
        Transport::Cli => {
            let mut c = Command::new(&spec.exe);
            c.arg("run").arg("--json");
            c
        }
        Transport::Stdio | Transport::Mcp => {
            let mut c = Command::new(&spec.exe);
            c.arg(spec.transport.name());
            c
        }
        Transport::Client(example) => {
            let mut c = Command::new(example);
            c.arg("--schlub").arg(&spec.exe);
            c
        }
    };
    for o in &spec.allow {
        cmd.arg("--allow-origin").arg(o);
    }
    if let Some(e) = &spec.engine {
        cmd.arg("--engine").arg(e);
    }
    // HOME is passed through as an operator's shell would: the controller keeps its
    // shared font cache under it (src/engine/launch.rs `font_cache_dir`).
    cmd.env_clear();
    if let Some(home) = std::env::var_os("HOME") {
        cmd.env("HOME", home);
    }
    cmd.env("TMPDIR", &tmp)
        .env("PATH", std::env::var_os("PATH").unwrap_or_default())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    let started = Instant::now();
    let mut child = cmd.spawn().expect("spawn schlub");
    let pid = child.id().expect("child pid") as i32;
    let bytes = match (&spec.job, spec.transport.persistent()) {
        (JobInput::Json(v), true) => frame(&spec.transport, v),
        (JobInput::Json(v), false) => serde_json::to_vec(v).expect("serialize job"),
        (JobInput::Raw(b), _) => b.clone(),
    };
    let mut stdin = child.stdin.take().expect("stdin");
    // The controller stops reading at its request limit and exits, so an oversized
    // job can legitimately end in a broken pipe. Anything else is a harness failure.
    match stdin.write_all(&bytes).await {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::BrokenPipe => {}
        Err(e) => panic!("write job: {e}"),
    }
    // A persistent adapter's lifetime ends when its input does, which cancels
    // work in flight, so its stdin stays open until the response line arrives.
    let mut held_stdin = if spec.transport.persistent() {
        Some(stdin)
    } else {
        drop(stdin);
        None
    };
    let (first_line_tx, mut first_line) = tokio::sync::oneshot::channel::<()>();
    let mut stdout = child.stdout.take().expect("stdout");
    let mut stderr = child.stderr.take().expect("stderr");
    let out_task = tokio::spawn(async move {
        let mut b = Vec::new();
        let mut tx = Some(first_line_tx);
        let mut chunk = [0u8; 16 * 1024];
        while let Ok(n) = stdout.read(&mut chunk).await {
            if n == 0 {
                break;
            }
            b.extend_from_slice(&chunk[..n]);
            if b.contains(&b'\n')
                && let Some(tx) = tx.take()
            {
                let _ = tx.send(());
            }
        }
        b
    });
    let err_task = tokio::spawn(async move {
        let mut b = Vec::new();
        let _ = stderr.read_to_end(&mut b).await;
        b
    });

    // The commit receiver is lent for this run and handed back at the end,
    // so later runs on the same fixture can use it too.
    let mut commits = match spec.disturbance {
        Disturbance::KillBrowserOnCommit | Disturbance::SignalControllerAfterCommit { .. } => fixture.take_commit_notifications(),
        _ => None,
    };
    let mut armed = commits.is_some();
    let mut signal_at = None;
    let mut signalled = false;
    let mut signalled_ms = None;

    let mut watch = TreeWatch::default();
    let mut peak_tree = 0u64;
    let mut peak_ctrl = 0u64;
    let mut ctrl_hwm = 0u64;
    let mut listeners = 0usize;
    let mut relay_listeners = 0usize;
    let interval = if spec.sample_memory { Duration::from_millis(40) } else { Duration::from_millis(20) };
    let deadline = started + spec.hard_timeout;
    let mut hard_timeout_hit = false;

    let status = loop {
        watch.observe(pid);
        let l = tree_listeners(pid, Some(&spec.exe));
        listeners = listeners.max(l.unexpected);
        relay_listeners = relay_listeners.max(l.relay);
        if spec.sample_memory {
            peak_tree = peak_tree.max(procs::tree_pss_kib(pid));
            peak_ctrl = peak_ctrl.max(procs::pss_kib(pid));
        }
        ctrl_hwm = ctrl_hwm.max(procs::peak_rss_kib(pid));
        if let (Some(from), Disturbance::SignalControllerAfterServe { path, after, signal }) = (served_from, &spec.disturbance)
            && fixture.snapshot().allowed_paths.iter().skip(from).any(|p| p.starts_with(path))
        {
            served_from = None;
            signal_at = Some((Instant::now() + *after, *signal));
        }
        if let Some((at, sig)) = signal_at
            && !signalled
            && Instant::now() >= at
        {
            // SAFETY: plain syscall on our own unreaped child.
            unsafe { libc::kill(pid, sig) };
            signalled = true;
            signalled_ms = Some(started.elapsed().as_secs_f64() * 1000.0);
        }
        tokio::select! {
            st = child.wait() => break st.ok(),
            Ok(()) = &mut first_line, if held_stdin.is_some() => {
                // Response received: end the lifetime.
                held_stdin = None;
            }
            Some(_) = async { match commits.as_mut() { Some(rx) if armed => rx.recv().await, _ => std::future::pending().await } } => {
                armed = false;
                match spec.disturbance {
                    // The write is committed server-side. Kill the browser before the
                    // confirmation can render: the controller must report an unknown effect.
                    Disturbance::KillBrowserOnCommit => {
                        if let Some(b) = browser_main(pid) {
                            // SAFETY: plain syscall; `b` is a live child of our live child.
                            unsafe { libc::kill(b, libc::SIGKILL) };
                        }
                    }
                    Disturbance::SignalControllerAfterCommit { after, signal } => signal_at = Some((Instant::now() + after, signal)),
                    _ => {}
                }
            }
            _ = tokio::time::sleep(interval) => {}
        }
        if Instant::now() > deadline {
            hard_timeout_hit = true;
            let _ = child.start_kill();
            break child.wait().await.ok();
        }
    };
    let wall_ms = started.elapsed().as_secs_f64() * 1000.0;
    if let Some(rx) = commits {
        fixture.return_commit_notifications(rx);
    }
    let out = out_task.await.unwrap_or_default();
    let err = err_task.await.unwrap_or_default();

    // Give the kernel a moment to finish tearing down sandboxed namespaces before
    // judging survivors; anything still alive after this is a real leak.
    tokio::time::sleep(Duration::from_millis(50)).await;
    let survivors = watch.survivors();
    if !survivors.is_empty() {
        watch.kill_survivors();
    }
    let leftover = count_entries(&tmp);
    let _ = std::fs::remove_dir_all(&tmp);

    drop(held_stdin);
    let text = String::from_utf8_lossy(&out);
    let trimmed = text.trim_end_matches('\n');
    let (mut result, stdout_clean) = match serde_json::from_str::<Value>(trimmed) {
        Ok(v) => (v, !trimmed.contains('\n') && text.ends_with('\n')),
        Err(_) => (Value::Null, false),
    };
    // Persistent adapters: stdout must be exactly the one response, carrying
    // the outcome in the transport's documented place.
    let mut stdout_clean = stdout_clean;
    if spec.transport.persistent() {
        match unframe(&spec.transport, &result) {
            Some(o) => result = o,
            None => {
                result = Value::Null;
                stdout_clean = false;
            }
        }
    }
    RunOutcome {
        result,
        stdout_clean,
        exit_code: status.and_then(|s| s.code()),
        wall_ms,
        hard_timeout_hit,
        processes_seen: watch.seen(),
        surviving_processes: survivors.len(),
        leftover_temp_entries: leftover,
        unexpected_listeners: listeners,
        relay_listeners,
        signalled_ms,
        peak_tree_pss_kib: peak_tree,
        peak_controller_pss_kib: peak_ctrl,
        controller_peak_rss_kib: ctrl_hwm,
        stderr_bytes: err.len(),
    }
}

/// The canonical S1 job from docs/interface.md, pointed at a fixture URL.
pub fn fixture_job(id: &str, form_url: &str, city: &str) -> Value {
    serde_json::json!({
        "v": 1, "id": id, "op": "batch",
        "args": {
            "return": "last",
            "steps": [
                {"op": "navigate", "args": {"kind": "go", "url": form_url}},
                {"op": "act", "args": {"kind": "fill", "target": {"label": "City"}, "text": city}},
                {"op": "act", "args": {"kind": "click", "target": {"role": "button", "name": "Save"},
                    "expect": {"kind": "visible", "target": {"role": "heading", "name": "Saved"}}}},
                {"op": "observe", "args": {"view": "text", "maxBytes": 1024}}
            ]
        }
    })
}

#[cfg(test)]
mod oracle_tests {
    //! Negative controls for the grader's own observations: each must detect the
    //! failure it exists to catch, or a passing S1 result would mean nothing.
    use super::*;

    /// The MCP grader reads the text copy, with or without `structuredContent`
    /// (S13 `single-copy` default), and refuses two copies that disagree or a
    /// response that is not the expected one.
    #[test]
    fn mcp_outcomes_are_read_from_either_form_and_copies_must_agree() {
        let outcome = serde_json::json!({"v": 1, "id": "a", "ok": true, "effect": "verified"});
        let text = outcome.to_string();
        let one = serde_json::json!({"jsonrpc": "2.0", "id": 1, "result": {"content": [{"type": "text", "text": text}], "isError": false}});
        assert_eq!(unframe(&Transport::Mcp, &one), Some(outcome.clone()), "text only");
        let both = serde_json::json!({"jsonrpc": "2.0", "id": 1, "result": {"content": [{"type": "text", "text": text}], "structuredContent": outcome, "isError": false}});
        assert_eq!(unframe(&Transport::Mcp, &both), Some(outcome.clone()), "both copies");
        let differ = serde_json::json!({"jsonrpc": "2.0", "id": 1, "result": {"content": [{"type": "text", "text": text}], "structuredContent": {"ok": false}}});
        assert_eq!(unframe(&Transport::Mcp, &differ), None, "copies that disagree");
        let other_id = serde_json::json!({"jsonrpc": "2.0", "id": 2, "result": {"content": [{"type": "text", "text": text}]}});
        assert_eq!(unframe(&Transport::Mcp, &other_id), None);
        let no_text = serde_json::json!({"jsonrpc": "2.0", "id": 1, "result": {"structuredContent": outcome}});
        assert_eq!(unframe(&Transport::Mcp, &no_text), None, "the text copy is required");
    }

    #[test]
    fn detects_a_listening_socket_in_the_tree() {
        let mut child = std::process::Command::new("python3")
            .args([
                "-I",
                "-c",
                "import socket,time; s=socket.socket(); s.bind(('127.0.0.1',0)); s.listen(); print('up', flush=True); time.sleep(30)",
            ])
            .stdout(Stdio::piped())
            .spawn()
            .expect("python3");
        let mut line = String::new();
        std::io::BufRead::read_line(&mut std::io::BufReader::new(child.stdout.as_mut().unwrap()), &mut line).unwrap();
        let n = tree_listeners(child.id() as i32, None);
        let _ = child.kill();
        let _ = child.wait();
        assert_eq!(n, Listeners { unexpected: 1, relay: 0 }, "listener held by the root process must be counted");
    }

    /// Spawn `python3` listening on `addrs` (in this process or in a child)
    /// and return what the tree check sees.
    fn listeners_of(script: &str) -> Listeners {
        listeners_with(script, None)
    }

    fn listeners_with(script: &str, controller_exe: Option<&Path>) -> Listeners {
        let mut child = std::process::Command::new("python3").args(["-I", "-c", script]).stdout(Stdio::piped()).spawn().expect("python3");
        let mut line = String::new();
        std::io::BufRead::read_line(&mut std::io::BufReader::new(child.stdout.as_mut().unwrap()), &mut line).unwrap();
        let n = tree_listeners(child.id() as i32, controller_exe);
        let _ = child.kill();
        let _ = child.wait();
        n
    }

    #[test]
    fn only_the_controllers_own_relay_listener_is_accepted() {
        let listen = |addrs: &str| {
            format!(
                "import socket,time\nfor a in {addrs}:\n  s=socket.socket(); s.bind((a,0)); s.listen(); globals().setdefault('k',[]).append(s)\nprint('up', flush=True); time.sleep(30)"
            )
        };
        assert_eq!(listeners_of(&listen("['127.83.0.1']")), Listeners { unexpected: 0, relay: 1 });
        // A second relay-address listener, or one beside it elsewhere: unexpected.
        assert_eq!(listeners_of(&listen("['127.83.0.1','127.83.0.1']")), Listeners { unexpected: 1, relay: 1 });
        assert_eq!(listeners_of(&listen("['127.83.0.1','127.0.0.1']")), Listeners { unexpected: 1, relay: 1 });
        // Held by a child of the controller (a browser process, say): unexpected.
        let child = "import subprocess,sys,time\nsubprocess.Popen([sys.executable,'-I','-c',\"import socket,time; s=socket.socket(); s.bind(('127.83.0.1',0)); s.listen(); time.sleep(2)\"])\ntime.sleep(0.5); print('up', flush=True); time.sleep(30)";
        assert_eq!(listeners_of(child), Listeners { unexpected: 1, relay: 0 });
        // ... unless that child runs the controller executable (the Rust
        // client transport spawns `schlub stdio`): here python stands in.
        let py = which_python();
        assert_eq!(listeners_with(child, Some(&py)), Listeners { unexpected: 0, relay: 1 }, "{py:?}");
    }

    fn which_python() -> PathBuf {
        let out = std::process::Command::new("python3")
            .args(["-I", "-c", "import sys,os; print(os.path.realpath(sys.executable))"])
            .output()
            .unwrap();
        PathBuf::from(String::from_utf8(out.stdout).unwrap().trim())
    }

    #[test]
    fn detects_a_surviving_orphan() {
        // The shell exits at once, leaving `sleep` behind: a classic leaked helper.
        let mut sh = std::process::Command::new("sh").args(["-c", "sleep 30 & sleep 0.3"]).spawn().expect("sh");
        let mut watch = TreeWatch::default();
        std::thread::sleep(std::time::Duration::from_millis(100));
        watch.observe(sh.id() as i32);
        let _ = sh.wait();
        let survivors = watch.survivors();
        watch.kill_survivors();
        assert_eq!(survivors.len(), 1, "the orphaned sleep must be reported");
    }

    #[test]
    fn counts_temp_leftovers() {
        let d = make_temp_dir();
        std::fs::write(d.join("leak"), b"x").unwrap();
        assert_eq!(count_entries(&d), 1);
        std::fs::remove_dir_all(&d).unwrap();
    }
}

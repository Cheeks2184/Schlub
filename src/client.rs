//! Async Rust client over the persistent subprocess protocol (`schlub stdio`).
//!
//! ```no_run
//! # async fn demo() -> Result<(), schlub::client::ClientError> {
//! use schlub::client::{Call, Client, Target};
//! let client = Client::builder("/usr/local/bin/schlub").allow_origin("http://127.0.0.1:8400").spawn().await?;
//! client.call(Call::navigate("http://127.0.0.1:8400/form")).await?;
//! client.call(Call::fill(Target::label("City"), "Leeds")).await?;
//! let saved = client
//!     .call(Call::click(Target::role("button", "Save")).expect_visible(Target::role("heading", "Saved")))
//!     .await?;
//! assert!(saved.ok);
//! client.close().await?;
//! # Ok(()) }
//! ```
//!
//! The client runs the controller as a child process rather than in-process: the
//! controller supervises browser process trees (child subreaper, signal handling),
//! which must not leak into the caller's process. One client is one lifetime with
//! one disposable browser session and one request ledger.
//!
//! Semantics. [`Client::call`] returns the typed [`Outcome`] for every request
//! the controller answered, including failed operations. `Err` means the
//! transport failed; after a request was written that is **indeterminate** (it may
//! have run). Dropping a `call` future before it completes asks the controller to
//! cancel that request; cancellation cannot undo effects already dispatched. The
//! request's receipt stays available through [`Call::status`].

use std::collections::HashMap;
use std::path::PathBuf;
use std::process::Stdio;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{Value, json};
use tokio::io::AsyncWriteExt;
use tokio::process::{Child, Command};
use tokio::sync::{mpsc, oneshot};

use crate::adapter::{Frame, LineReader, RpcId};
use crate::limits;
pub use crate::protocol::outcome::{Effect, ErrorCode, Outcome};

/// Transport failures. Operation failures are `Ok(Outcome { ok: false, .. })`.
#[derive(Debug)]
pub enum ClientError {
    /// The controller could not be started.
    Spawn(std::io::Error),
    /// The connection is closed (controller exited or was closed). If a request
    /// was in flight its effect is unknown.
    Closed,
    /// The controller answered with a protocol error (a client bug).
    Protocol(Value),
}

impl std::fmt::Display for ClientError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ClientError::Spawn(e) => write!(f, "could not start schlub: {e}"),
            ClientError::Closed => write!(f, "the schlub connection is closed; any in-flight request has an unknown effect"),
            ClientError::Protocol(v) => write!(f, "protocol error from schlub: {v}"),
        }
    }
}

impl std::error::Error for ClientError {}

/// A strict target. Exactly one form, as in the wire contract.
#[derive(Debug, Clone, PartialEq)]
pub struct Target(Value);

impl Target {
    pub fn label(label: &str) -> Target {
        Target(json!({"label": label}))
    }
    pub fn role(role: &str, name: &str) -> Target {
        Target(json!({"role": role, "name": name}))
    }
    pub fn role_any(role: &str) -> Target {
        Target(json!({"role": role}))
    }
    pub fn reference(r: &str) -> Target {
        Target(json!({"ref": r}))
    }
    pub fn to_value(&self) -> Value {
        self.0.clone()
    }
}

/// One request. Build with the constructors, adjust with the `with_*` methods.
#[derive(Debug, Clone, PartialEq)]
pub struct Call {
    /// Operation ID. Generated when `None`.
    pub id: Option<String>,
    pub op: String,
    pub args: Value,
    pub timeout_ms: Option<u64>,
    /// Tab handle (`t<n>`, S4b) for the envelope's `tab` field. `None` means
    /// "the only tab"; with several tabs the controller asks for one.
    pub tab: Option<String>,
}

impl Call {
    pub fn new(op: &str, args: Value) -> Call {
        Call { id: None, op: op.to_string(), args, timeout_ms: None, tab: None }
    }
    pub fn navigate(url: &str) -> Call {
        Call::new("navigate", json!({"kind": "go", "url": url}))
    }
    pub fn observe_semantic() -> Call {
        Call::new("observe", json!({"view": "semantic"}))
    }
    pub fn observe_text(max_bytes: usize) -> Call {
        Call::new("observe", json!({"view": "text", "maxBytes": max_bytes}))
    }
    pub fn click(target: Target) -> Call {
        Call::new("act", json!({"kind": "click", "target": target.0}))
    }
    pub fn fill(target: Target, text: &str) -> Call {
        Call::new("act", json!({"kind": "fill", "target": target.0, "text": text}))
    }
    pub fn wait_visible(target: Target) -> Call {
        Call::new("wait", json!({"until": {"kind": "visible", "target": target.0}}))
    }
    /// A batch of `(op, args)` steps.
    pub fn batch(steps: Vec<(&str, Value)>) -> Call {
        let steps: Vec<Value> = steps.into_iter().map(|(op, args)| json!({"op": op, "args": args})).collect();
        Call::new("batch", json!({"steps": steps}))
    }
    pub fn describe() -> Call {
        Call::new("describe", json!({}))
    }
    pub fn session(kind: &str) -> Call {
        Call::new("session", json!({"kind": kind}))
    }
    pub fn status(request_id: &str) -> Call {
        Call::new("request", json!({"kind": "status", "requestId": request_id}))
    }
    pub fn recent(limit: usize) -> Call {
        Call::new("request", json!({"kind": "recent", "limit": limit}))
    }
    /// For `act`: require this element to become visible as evidence.
    pub fn expect_visible(mut self, target: Target) -> Call {
        self.args["expect"] = json!({"kind": "visible", "target": target.0});
        self
    }
    pub fn with_id(mut self, id: &str) -> Call {
        self.id = Some(id.to_string());
        self
    }
    pub fn with_timeout(mut self, d: Duration) -> Call {
        self.timeout_ms = Some(d.as_millis() as u64);
        self
    }
    /// Address one tab (S4b).
    pub fn with_tab(mut self, tab: &str) -> Call {
        self.tab = Some(tab.to_string());
        self
    }
}

/// Configuration for [`Client::spawn`].
#[derive(Debug, Clone)]
pub struct ClientBuilder {
    exe: PathBuf,
    allow: Vec<String>,
    engine: Option<String>,
    experiments: Vec<String>,
    /// Further operator launch flags (S4c file grants, S5 origin grants),
    /// passed in the order given.
    grant_args: Vec<(&'static str, std::ffi::OsString)>,
}

impl ClientBuilder {
    /// Grant an exact origin (operator decision; requests cannot widen it).
    pub fn allow_origin(mut self, origin: &str) -> Self {
        self.allow.push(origin.to_string());
        self
    }
    /// Let pages show `origin` in a frame, never as a tab (S5, `--allow-frame-origin`).
    pub fn allow_frame_origin(mut self, origin: &str) -> Self {
        self.grant_args.push(("--allow-frame-origin", origin.into()));
        self
    }
    /// Let pages load resources from `origin` only (S5, `--allow-resource-origin`).
    pub fn allow_resource_origin(mut self, origin: &str) -> Self {
        self.grant_args.push(("--allow-resource-origin", origin.into()));
        self
    }
    /// Read grants from an operator policy file (S5, `--policy`).
    pub fn policy_file(mut self, path: impl AsRef<std::path::Path>) -> Self {
        self.grant_args.push(("--policy", path.as_ref().as_os_str().to_owned()));
        self
    }
    /// Write the blocked origins to `path` for review when the run ends (S5, `--blocked-report`).
    pub fn blocked_report(mut self, path: impl AsRef<std::path::Path>) -> Self {
        self.grant_args.push(("--blocked-report", path.as_ref().as_os_str().to_owned()));
        self
    }
    /// Run under the host boundary `name` (S5, `--boundary`, docs/s5.md#host-boundary).
    /// Required for any origin that is not on this machine's loopback; the
    /// controller checks the boundary before launching anything, and refuses
    /// to start without it.
    pub fn boundary(mut self, name: &str) -> Self {
        self.grant_args.push(("--boundary", name.into()));
        self
    }
    /// A site that may take part in file transfers (S5, `--transfer-origin`).
    pub fn transfer_origin(mut self, origin: &str) -> Self {
        self.grant_args.push(("--transfer-origin", origin.into()));
        self
    }
    /// Select a browser: an installation ID (`chrome`, `chrome-beta`, …) or a path.
    pub fn engine(mut self, engine: &str) -> Self {
        self.engine = Some(engine.to_string());
        self
    }
    /// Turn on an operator-only S4a measurement switch (`--experiment`), for
    /// benchmarks and their tests. Off by default.
    pub fn experiment(mut self, name: &str) -> Self {
        self.experiments.push(name.to_string());
        self
    }
    /// Grant one file for upload under `name` (operator decision, `--upload`).
    pub fn upload(mut self, name: &str, path: impl AsRef<std::path::Path>) -> Self {
        let mut v = std::ffi::OsString::from(format!("{name}="));
        v.push(path.as_ref().as_os_str());
        self.grant_args.push(("--upload", v));
        self
    }
    /// Keep downloads in quarantine and allow `collect` into `dir` (`--download-dir`).
    pub fn download_dir(mut self, dir: impl AsRef<std::path::Path>) -> Self {
        self.grant_args.push(("--download-dir", dir.as_ref().as_os_str().to_owned()));
        self
    }
    /// Largest file in either direction (`--transfer-max-bytes`).
    pub fn transfer_max_bytes(mut self, n: u64) -> Self {
        self.grant_args.push(("--transfer-max-bytes", n.to_string().into()));
        self
    }
    /// End every file grant this many seconds after start (`--grant-ttl`).
    pub fn grant_ttl(mut self, secs: u64) -> Self {
        self.grant_args.push(("--grant-ttl", secs.to_string().into()));
        self
    }
    pub async fn spawn(self) -> Result<Client, ClientError> {
        Client::spawn(self).await
    }
}

/// Calls awaiting a reply, plus whether the transport has closed. Both live under
/// one lock so that a call can never register after the reader or writer has
/// drained the map: it either registers first (and is failed by the drain) or
/// sees `closed` and fails at once.
#[derive(Debug, Default)]
struct PendingState {
    closed: bool,
    map: HashMap<u64, oneshot::Sender<Result<Outcome, ClientError>>>,
}

impl PendingState {
    /// Mark the transport closed and fail every waiting call.
    fn close(&mut self) {
        self.closed = true;
        for (_, tx) in self.map.drain() {
            let _ = tx.send(Err(ClientError::Closed));
        }
    }
}

type Pending = Arc<Mutex<PendingState>>;

#[derive(Debug)]
struct Inner {
    /// Outgoing messages with the JSON-RPC id whose reply they await (0: none).
    tx: mpsc::Sender<(u64, Vec<u8>)>,
    pending: Pending,
    next_rpc: AtomicU64,
    next_op: AtomicU64,
    child: tokio::sync::Mutex<Option<Child>>,
}

impl Drop for Inner {
    /// The last handle went away without [`Client::close`] (a dropped client,
    /// a panic): stdin closes with the writer, and SIGTERM asks the controller
    /// to cancel at the next safe point, close the browser and remove its data
    /// root. Never SIGKILL, which would leave the root behind (S5: dropped
    /// clients left one root each, about 2.7 MB, in `$TMPDIR`). The child is
    /// not waited for here; tokio reaps it in the background.
    fn drop(&mut self) {
        if let Some(child) = self.child.get_mut().take()
            && let Some(pid) = child.id()
        {
            // SAFETY: plain kill(2) on our own child, not yet reaped (we hold it).
            unsafe { libc::kill(pid as i32, libc::SIGTERM) };
        }
    }
}

/// A connection to one `schlub stdio` lifetime. Cheap to clone.
#[derive(Debug, Clone)]
pub struct Client {
    inner: Arc<Inner>,
}

/// Sends `request cancel` for an operation if its call future is dropped early.
struct CancelOnDrop {
    inner: Arc<Inner>,
    rpc: u64,
    op_id: String,
    armed: bool,
}

impl Drop for CancelOnDrop {
    fn drop(&mut self) {
        if !self.armed {
            return;
        }
        self.inner.pending.lock().expect("pending poisoned").map.remove(&self.rpc);
        let rpc = self.inner.next_rpc.fetch_add(1, Ordering::Relaxed);
        // The cancellation's own ID is derived from the transport counter, not from
        // the operation ID: a 58–64 character operation ID plus a suffix would
        // exceed the 64-character limit and be refused.
        let msg = json!({"jsonrpc": "2.0", "id": rpc, "method": "schlub.call",
            "params": {"v": 1, "id": format!("_cancel.{rpc}"), "op": "request", "args": {"kind": "cancel", "requestId": self.op_id}}});
        // Best effort and non-blocking: the reply is discarded by the reader.
        let _ = self.inner.tx.try_send((0, serde_json::to_vec(&msg).expect("serializes")));
    }
}

impl Client {
    pub fn builder(exe: impl Into<PathBuf>) -> ClientBuilder {
        ClientBuilder { exe: exe.into(), allow: Vec::new(), engine: None, experiments: Vec::new(), grant_args: Vec::new() }
    }

    /// The controller's arguments for `b`: `stdio` and every launch option.
    fn args(b: &ClientBuilder) -> Vec<std::ffi::OsString> {
        let mut a: Vec<std::ffi::OsString> = vec!["stdio".into()];
        for o in &b.allow {
            a.extend(["--allow-origin".into(), o.into()]);
        }
        if let Some(e) = &b.engine {
            a.extend(["--engine".into(), e.into()]);
        }
        for x in &b.experiments {
            a.extend(["--experiment".into(), x.into()]);
        }
        for (flag, v) in &b.grant_args {
            a.extend([(*flag).into(), v.clone()]);
        }
        a
    }

    async fn spawn(b: ClientBuilder) -> Result<Client, ClientError> {
        let mut cmd = Command::new(&b.exe);
        cmd.args(Self::args(&b));
        // Not `kill_on_drop`: SIGKILL leaves the controller no chance to remove
        // its data root. Dropping the last handle ends it cleanly instead
        // (`Drop for Inner`).
        cmd.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::inherit());
        let mut child = cmd.spawn().map_err(ClientError::Spawn)?;
        let mut stdin = child.stdin.take().expect("piped stdin");
        let stdout = child.stdout.take().expect("piped stdout");
        let (tx, mut rx) = mpsc::channel::<(u64, Vec<u8>)>(64);
        let pending: Pending = Arc::default();

        // Writer: one line per message; closing the channel closes stdin, which
        // ends the controller's lifetime. If a write fails the controller can no
        // longer receive anything: the call being written and every message still
        // queued fail as closed (they were never delivered), and later calls see
        // `closed`. Calls already written keep waiting for the reader, which fails
        // them at end of output if no reply comes.
        let wp = pending.clone();
        tokio::spawn(async move {
            while let Some((rpc, mut line)) = rx.recv().await {
                line.push(b'\n');
                if stdin.write_all(&line).await.is_err() || stdin.flush().await.is_err() {
                    let mut p = wp.lock().expect("pending poisoned");
                    p.closed = true;
                    rx.close();
                    let mut undelivered = vec![rpc];
                    while let Ok((r, _)) = rx.try_recv() {
                        undelivered.push(r);
                    }
                    for r in undelivered {
                        if let Some(tx) = p.map.remove(&r) {
                            let _ = tx.send(Err(ClientError::Closed));
                        }
                    }
                    break;
                }
            }
        });
        // Reader: route responses by JSON-RPC id; fail everything on EOF.
        let p = pending.clone();
        tokio::spawn(async move {
            let mut reader = LineReader::new(stdout, limits::MAX_RESULT_BYTES * 2);
            while let Ok(Some(frame)) = reader.next().await {
                let Frame::Line(line) = frame else { continue };
                let Ok(msg) = serde_json::from_slice::<Value>(&line) else { continue };
                let Some(RpcId::Num(id)) = msg.get("id").and_then(|i| serde_json::from_value::<RpcId>(i.clone()).ok()) else { continue };
                let Some(tx) = p.lock().expect("pending poisoned").map.remove(&(id as u64)) else { continue };
                let reply = match (msg.get("result"), msg.get("error")) {
                    (Some(r), _) => serde_json::from_value::<Outcome>(r.clone()).map_err(|_| ClientError::Protocol(r.clone())),
                    (_, Some(e)) => Err(ClientError::Protocol(e.clone())),
                    _ => Err(ClientError::Protocol(msg.clone())),
                };
                let _ = tx.send(reply);
            }
            p.lock().expect("pending poisoned").close();
        });
        Ok(Client {
            inner: Arc::new(Inner {
                tx,
                pending,
                next_rpc: AtomicU64::new(1),
                next_op: AtomicU64::new(1),
                child: tokio::sync::Mutex::new(Some(child)),
            }),
        })
    }

    /// Send one request and wait for its result. See the module docs for
    /// cancellation and transport-error semantics.
    pub async fn call(&self, call: Call) -> Result<Outcome, ClientError> {
        let op_id = call.id.clone().unwrap_or_else(|| format!("rs-{}", self.inner.next_op.fetch_add(1, Ordering::Relaxed)));
        let mut req = json!({"v": 1, "id": op_id, "op": call.op, "args": call.args});
        if let Some(t) = call.timeout_ms {
            req["timeoutMs"] = json!(t);
        }
        if let Some(tab) = &call.tab {
            req["tab"] = json!(tab);
        }
        let rpc = self.inner.next_rpc.fetch_add(1, Ordering::Relaxed);
        let msg = json!({"jsonrpc": "2.0", "id": rpc, "method": "schlub.call", "params": req});
        let (tx, rx) = oneshot::channel();
        {
            let mut p = self.inner.pending.lock().expect("pending poisoned");
            if p.closed {
                return Err(ClientError::Closed);
            }
            p.map.insert(rpc, tx);
        }
        let mut guard = CancelOnDrop { inner: self.inner.clone(), rpc, op_id, armed: false };
        if self.inner.tx.send((rpc, serde_json::to_vec(&msg).expect("serializes"))).await.is_err() {
            self.inner.pending.lock().expect("pending poisoned").map.remove(&rpc);
            return Err(ClientError::Closed);
        }
        guard.armed = true;
        let r = rx.await.unwrap_or(Err(ClientError::Closed));
        guard.armed = false;
        r
    }

    /// The controller's process ID while it runs (tests use it to find the
    /// browser processes it supervises).
    pub async fn pid(&self) -> Option<u32> {
        self.inner.child.lock().await.as_ref().and_then(Child::id)
    }

    /// End the lifetime: close stdin, let the controller finish or cancel what
    /// is in flight and close the browser, and wait (bounded) for it to exit.
    ///
    /// Escalation, each step bounded by the cleanup grace: end of input (calls
    /// still running from other clones may finish), then SIGTERM (cancel at the
    /// next safe point, still clean up), then SIGKILL (the browser dies with the
    /// controller, but its data directory may remain; `schlub cleanup` removes
    /// it).
    pub async fn close(self) -> Result<(), ClientError> {
        let Some(mut child) = self.inner.child.lock().await.take() else { return Ok(()) };
        // Dropping our sender ends the writer task, which closes stdin. Other
        // clones of this client lose their connection.
        drop(self);
        let grace = limits::CLEANUP_GRACE + Duration::from_secs(2);
        if tokio::time::timeout(grace, child.wait()).await.is_ok() {
            return Ok(());
        }
        if let Some(pid) = child.id() {
            // SAFETY: plain kill(2) on our own child, which has not been reaped
            // (we hold it and have not observed its exit).
            unsafe { libc::kill(pid as i32, libc::SIGTERM) };
            if tokio::time::timeout(grace, child.wait()).await.is_ok() {
                return Ok(());
            }
        }
        let _ = child.start_kill();
        let _ = child.wait().await;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every S5 launch option reaches the controller, including the host
    /// boundary, without which no non-loopback grant can launch.
    #[test]
    fn builder_options_reach_the_controller() {
        let b = Client::builder("schlub")
            .allow_origin("https://example.test")
            .boundary("shop")
            .policy_file("/p/policy.txt")
            .transfer_origin("https://example.test");
        let args: Vec<String> = Client::args(&b).iter().map(|a| a.to_string_lossy().into_owned()).collect();
        assert_eq!(
            args,
            [
                "stdio",
                "--allow-origin",
                "https://example.test",
                "--boundary",
                "shop",
                "--policy",
                "/p/policy.txt",
                "--transfer-origin",
                "https://example.test"
            ]
        );
    }
}

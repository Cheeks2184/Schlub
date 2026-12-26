//! S2 adapter contract tests.
//!
//! The same requests are replayed through every interface — one-shot CLI
//! (`schlub run --json`), the persistent subprocess (`schlub stdio`), the MCP
//! server (`schlub mcp`) and the Rust client — and each normalized outcome must
//! equal the golden file in `tests/golden/s2/`. Normalization removes only what
//! legitimately varies between runs: durations (`elapsedMs`, `timings`), process
//! cleanup counters (`cleanup`), the per-session sequence number (`seq`) and the
//! fixture's random port. Everything else — `ok`, `effect`, error codes, phases,
//! messages, step records, targets, evidence, warnings and observed text — must
//! match exactly.
//!
//! After an intended contract change, regenerate with `SCHLUB_BLESS=1` and review
//! the diff like code.
//!
//! The second half covers framing and protocol negotiation: malformed lines,
//! duplicate keys, oversized frames, notifications, JSON-RPC batches, MCP
//! version handling and stdout/stderr cleanliness.
//!
//! Requires a supported Chromium, like the S1 tests; set SCHLUB_TEST_ENGINE to
//! select one. Never silently skipped.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::{Duration, Instant};

use schlub::client::{Call, Client};
use schlub_fixture::{Fixture, Variant};
use serde_json::{Map, Value, json};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader, Lines};
use tokio::process::{Child, ChildStdin, ChildStdout, Command};

const MODERN: &str = "2026-07-28";
/// Fixed delay before cancelling a cancellable `wait` in the one-shot CLI,
/// which has no status channel to observe admission through. Persistent peers wait for the request to be
/// admitted instead (see the `*_wait_admitted` helpers), so a slow cold launch
/// cannot make a cancel land before the request exists.
const CANCEL_AFTER: Duration = Duration::from_millis(1500);
/// Longest a status poll waits for a request to be admitted. Generous for a cold
/// browser launch on a slow host; reaching it is a real fault, not timing.
const ADMIT_DEADLINE: Duration = Duration::from_secs(20);

fn exe() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_schlub"))
}

fn engine() -> Option<String> {
    std::env::var("SCHLUB_TEST_ENGINE").ok().filter(|v| !v.is_empty())
}

fn golden_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden/s2")
}

// ---------------------------------------------------------------------------
// The replayed cases. Every request carries an explicit ID so outcomes are
// comparable across adapters (MCP would otherwise generate `mcp-N`).

fn success(form: &str) -> Value {
    json!({"v": 1, "id": "g-success", "op": "batch", "args": {"return": "last", "steps": [
        {"op": "navigate", "args": {"kind": "go", "url": form}},
        {"op": "act", "args": {"kind": "fill", "target": {"label": "City"}, "text": "Lisbon"}},
        {"op": "act", "args": {"kind": "click", "target": {"role": "button", "name": "Save"},
            "expect": {"kind": "visible", "target": {"role": "heading", "name": "Saved"}}}},
        {"op": "observe", "args": {"view": "text", "maxBytes": 1024}}
    ]}})
}

fn invalid() -> Value {
    // `fill` without the text to type.
    json!({"v": 1, "id": "g-invalid", "op": "act", "args": {"kind": "fill", "target": {"label": "City"}}})
}

fn unsupported() -> Value {
    // A recognized, well-formed form that is not available: operation groups.
    // It was `navigate stop` until S4b made that available; a planned
    // operation would not do, since MCP lists only available tools.
    json!({"v": 1, "id": "g-unsupported", "op": "describe", "args": {"group": "page"}})
}

fn never(id: &str, timeout_ms: u64) -> Value {
    json!({"v": 1, "id": id, "op": "wait", "timeoutMs": timeout_ms,
        "args": {"until": {"kind": "visible", "target": {"role": "heading", "name": "Never"}}}})
}

fn timeout() -> Value {
    never("g-timeout", 1500)
}

fn cancellable() -> Value {
    never("g-cancel", 30_000)
}

/// Same ID as the success case, different request.
fn conflicting() -> Value {
    json!({"v": 1, "id": "g-success", "op": "observe", "args": {"view": "text"}})
}

// ---------------------------------------------------------------------------
// Normalization and golden comparison.

fn strip(v: &mut Value) {
    match v {
        Value::Object(m) => {
            // Timing values vary run to run; `waitedMs` (S4a condition detail) is one.
            for k in ["elapsedMs", "waitedMs", "timings", "cleanup", "seq"] {
                m.remove(k);
            }
            m.values_mut().for_each(strip);
        }
        Value::Array(a) => a.iter_mut().for_each(strip),
        _ => {}
    }
}

fn normalize(mut v: Value, origin: &str) -> Value {
    strip(&mut v);
    // `engine_unverified` depends on which browser build runs the suite (a beta
    // or canary build carries it on the first result of each session), not on
    // the adapter. Every other warning is compared.
    if let Some(Value::Array(w)) = v.get_mut("warnings") {
        w.retain(|w| w["code"] != "engine_unverified");
        if w.is_empty() {
            v.as_object_mut().unwrap().remove("warnings");
        }
    }
    // A persistent lifetime remembers IDs, and a refusal that keeps one says
    // the corrected request needs a new ID (S13). The one-shot CLI remembers
    // none, so the note depends on the lifetime, not the adapter; it is checked
    // on its own in `mcp_refusals_name_a_new_id_when_the_caller_chose_one`.
    if let Some(Value::String(m)) = v.pointer_mut("/error/message")
        && let Some(cut) = m.find(" The ID \"")
        && m[cut..].ends_with("now belongs to this answer: send a corrected request with a new ID.")
    {
        m.truncate(cut);
    }
    let text = serde_json::to_string(&v).unwrap().replace(origin, "http://allowed.test");
    serde_json::from_str(&text).unwrap()
}

/// Compare each case with its golden file (or write it under SCHLUB_BLESS=1).
fn check_golden(adapter: &str, outcomes: &BTreeMap<&'static str, Value>) {
    let bless = std::env::var_os("SCHLUB_BLESS").is_some();
    let dir = golden_dir();
    let mut failures = Vec::new();
    for (case, got) in outcomes {
        let path = dir.join(format!("{case}.json"));
        let pretty = serde_json::to_string_pretty(got).unwrap() + "\n";
        if bless {
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(&path, &pretty).unwrap();
            continue;
        }
        let want: Value = match std::fs::read(&path) {
            Ok(b) => serde_json::from_slice(&b).unwrap(),
            Err(e) => panic!("missing golden file {} ({e}); run with SCHLUB_BLESS=1 and review", path.display()),
        };
        if *got != want {
            failures.push(format!(
                "--- {adapter} / {case}\nwant: {}\ngot:  {}",
                serde_json::to_string(&want).unwrap(),
                serde_json::to_string(got).unwrap()
            ));
        }
    }
    assert!(failures.is_empty(), "golden mismatches:\n{}", failures.join("\n"));
}

async fn fixture() -> Fixture {
    Fixture::start().await.expect("fixture")
}

fn assert_saved_once(fx: &Fixture) {
    assert_eq!(fx.snapshot().writes, vec!["Lisbon".to_string()], "the fixture must record exactly one save");
    assert_eq!(fx.snapshot().denied_arrivals, 0);
}

// ---------------------------------------------------------------------------
// One-shot CLI.

async fn cli_spawn(origin: &str, request: &Value) -> Child {
    let mut cmd = Command::new(exe());
    cmd.args(["run", "--json", "--allow-origin", origin]);
    if let Some(e) = engine() {
        cmd.args(["--engine", &e]);
    }
    let mut child = cmd.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).kill_on_drop(true).spawn().unwrap();
    let mut stdin = child.stdin.take().unwrap();
    stdin.write_all(&serde_json::to_vec(request).unwrap()).await.unwrap();
    drop(stdin);
    child
}

async fn cli_finish(child: Child) -> Value {
    let out = tokio::time::timeout(Duration::from_secs(90), child.wait_with_output()).await.expect("cli hung").unwrap();
    let text = String::from_utf8(out.stdout).unwrap();
    assert_eq!(text.matches('\n').count(), 1, "stdout must be exactly one line: {text:?}");
    assert!(out.stderr.is_empty(), "stderr must be empty: {}", String::from_utf8_lossy(&out.stderr));
    serde_json::from_str(&text).unwrap()
}

async fn cli(origin: &str, request: &Value) -> Value {
    cli_finish(cli_spawn(origin, request).await).await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn golden_cli() {
    let fx = fixture().await;
    let origin = fx.allowed_origin();
    let mut got = BTreeMap::new();
    got.insert("success", normalize(cli(&origin, &success(&fx.form_url(Variant::Default))).await, &origin));
    assert_saved_once(&fx);
    got.insert("invalid", normalize(cli(&origin, &invalid()).await, &origin));
    got.insert("unsupported", normalize(cli(&origin, &unsupported()).await, &origin));
    got.insert("timeout", normalize(cli(&origin, &timeout()).await, &origin));
    // Cancellation from the CLI is a termination signal.
    let child = cli_spawn(&origin, &cancellable()).await;
    tokio::time::sleep(CANCEL_AFTER).await;
    // SAFETY: plain kill(2) on our own live child.
    unsafe { libc::kill(child.id().unwrap() as i32, libc::SIGTERM) };
    let started = Instant::now();
    got.insert("cancel", normalize(cli_finish(child).await, &origin));
    assert!(started.elapsed() < Duration::from_secs(8), "cancellation must be prompt");
    check_golden("cli", &got);
}

// ---------------------------------------------------------------------------
// Persistent JSON-RPC peers (`stdio` and `mcp`).

struct Peer {
    child: Child,
    stdin: Option<ChildStdin>,
    lines: Lines<BufReader<ChildStdout>>,
    stderr: tokio::task::JoinHandle<Vec<u8>>,
    next: i64,
}

impl Peer {
    async fn spawn(mode: &str, origin: &str) -> Peer {
        Peer::spawn_with(mode, origin, &[]).await
    }

    /// With extra operator flags (S13 experiments).
    async fn spawn_with(mode: &str, origin: &str, extra: &[&str]) -> Peer {
        let mut cmd = Command::new(exe());
        cmd.args([mode, "--allow-origin", origin]);
        cmd.args(extra);
        if let Some(e) = engine() {
            cmd.args(["--engine", &e]);
        }
        let mut child = cmd.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).kill_on_drop(true).spawn().unwrap();
        let stdin = child.stdin.take().unwrap();
        let lines = BufReader::new(child.stdout.take().unwrap()).lines();
        let mut err = child.stderr.take().unwrap();
        let stderr = tokio::spawn(async move {
            let mut buf = Vec::new();
            let _ = err.read_to_end(&mut buf).await;
            buf
        });
        Peer { child, stdin: Some(stdin), lines, stderr, next: 1 }
    }

    fn id(&mut self) -> i64 {
        self.next += 1;
        self.next
    }

    async fn send_raw(&mut self, bytes: &[u8]) {
        let stdin = self.stdin.as_mut().expect("input already closed");
        stdin.write_all(bytes).await.unwrap();
        stdin.write_all(b"\n").await.unwrap();
        stdin.flush().await.unwrap();
    }

    /// Close stdin: the end of this client's input.
    fn close_input(&mut self) {
        drop(self.stdin.take());
    }

    async fn send(&mut self, msg: &Value) {
        self.send_raw(&serde_json::to_vec(msg).unwrap()).await;
    }

    /// Next stdout line. Every line must be one JSON-RPC 2.0 message (or a
    /// batch of them): stdout carries nothing else.
    async fn recv(&mut self) -> Value {
        let line = tokio::time::timeout(Duration::from_secs(90), self.lines.next_line())
            .await
            .expect("no response within 90 s")
            .unwrap()
            .expect("unexpected end of output");
        let v: Value = serde_json::from_str(&line).unwrap_or_else(|e| panic!("stdout line is not JSON ({e}): {line:?}"));
        let msgs = v.as_array().cloned().unwrap_or_else(|| vec![v.clone()]);
        for m in &msgs {
            assert_eq!(m["jsonrpc"], "2.0", "not JSON-RPC 2.0: {line}");
            assert!(m.get("result").is_some() != m.get("error").is_some(), "exactly one of result/error: {line}");
        }
        v
    }

    /// Send a request and return its response, which must be the next line.
    async fn request(&mut self, method: &str, params: Value) -> Value {
        let id = self.id();
        self.send(&json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params})).await;
        let r = self.recv().await;
        assert_eq!(r["id"], id, "responses must not interleave here: {r}");
        r
    }

    /// Close stdin; the peer must exit 0 promptly with nothing on stderr and
    /// nothing more on stdout.
    async fn close(mut self) {
        self.close_input();
        let status = tokio::time::timeout(Duration::from_secs(15), self.child.wait()).await.expect("peer did not exit").unwrap();
        assert!(status.success(), "exit status {status}");
        let rest = self.lines.next_line().await.unwrap();
        assert_eq!(rest, None, "unexpected trailing output");
        let err = self.stderr.await.unwrap();
        assert!(err.is_empty(), "stderr must be empty: {}", String::from_utf8_lossy(&err));
    }
}

async fn stdio_call(p: &mut Peer, req: &Value) -> Value {
    let r = p.request("schlub.call", req.clone()).await;
    r.get("result").cloned().unwrap_or_else(|| panic!("schlub.call failed at the protocol level: {r}"))
}

/// Wait until the controller has admitted `request_id` on this stdio peer: its
/// status is `pending`, so a cancel sent now reaches the running request. The
/// polled call is the only one in flight, so any other response means the
/// request finished before it could be cancelled.
async fn stdio_wait_admitted(p: &mut Peer, request_id: &str) {
    let started = Instant::now();
    loop {
        let id = p.id();
        let status = json!({"v": 1, "id": format!("admit-{id}"), "op": "request", "args": {"kind": "status", "requestId": request_id}});
        p.send(&json!({"jsonrpc": "2.0", "id": id, "method": "schlub.call", "params": status})).await;
        let r = p.recv().await;
        assert_eq!(r["id"], id, "{request_id} finished before it could be cancelled: {r}");
        let o = &r["result"];
        assert_eq!(o["ok"], true, "{o}");
        match o["data"]["state"].as_str() {
            Some("pending") => return,
            Some("unknown") => {}
            other => panic!("{request_id} is {other:?} before it could be cancelled: {o}"),
        }
        assert!(started.elapsed() < ADMIT_DEADLINE, "{request_id} was not admitted within {ADMIT_DEADLINE:?}: {o}");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

/// Start `req` and cancel it from a second request; returns (cancelled
/// outcome, cancel request's outcome).
async fn stdio_cancel(p: &mut Peer, req: &Value) -> (Value, Value) {
    let first = p.id();
    p.send(&json!({"jsonrpc": "2.0", "id": first, "method": "schlub.call", "params": req})).await;
    // Cancel only once the call is admitted and running.
    stdio_wait_admitted(p, req["id"].as_str().unwrap()).await;
    let second = p.id();
    let cancel = json!({"v": 1, "id": "g-cancel-req", "op": "request", "args": {"kind": "cancel", "requestId": req["id"]}});
    p.send(&json!({"jsonrpc": "2.0", "id": second, "method": "schlub.call", "params": cancel})).await;
    let started = Instant::now();
    let (mut a, mut b) = (None, None);
    while a.is_none() || b.is_none() {
        let r = p.recv().await;
        if r["id"] == first {
            a = Some(r["result"].clone());
        } else if r["id"] == second {
            b = Some(r["result"].clone());
        } else {
            panic!("unexpected response {r}");
        }
    }
    assert!(started.elapsed() < Duration::from_secs(8), "cancellation must be prompt");
    (a.unwrap(), b.unwrap())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn golden_stdio() {
    let fx = fixture().await;
    let origin = fx.allowed_origin();
    let mut p = Peer::spawn("stdio", &origin).await;
    let mut got = BTreeMap::new();
    let ok = success(&fx.form_url(Variant::Default));
    got.insert("success", normalize(stdio_call(&mut p, &ok).await, &origin));
    // An identical repeat is answered from the ledger, not run again.
    got.insert("replay", normalize(stdio_call(&mut p, &ok).await, &origin));
    assert_saved_once(&fx);
    got.insert("id_conflict", normalize(stdio_call(&mut p, &conflicting()).await, &origin));
    got.insert("invalid", normalize(stdio_call(&mut p, &invalid()).await, &origin));
    got.insert("unsupported", normalize(stdio_call(&mut p, &unsupported()).await, &origin));
    got.insert("timeout", normalize(stdio_call(&mut p, &timeout()).await, &origin));
    let (cancelled, cancel) = stdio_cancel(&mut p, &cancellable()).await;
    assert_eq!(cancel["ok"], true, "{cancel}");
    got.insert("cancel", normalize(cancelled, &origin));
    p.close().await;
    check_golden("stdio", &got);
}

// ---------------------------------------------------------------------------
// MCP (modern era).

fn meta() -> Value {
    json!({"io.modelcontextprotocol/protocolVersion": MODERN})
}

/// Map a request onto its MCP tool call: `schlub_<op>` with the op's args plus
/// `id` and `timeoutMs`.
fn tool_call(req: &Value) -> Value {
    let mut args: Map<String, Value> = req["args"].as_object().cloned().unwrap_or_default();
    args.insert("id".into(), req["id"].clone());
    if let Some(t) = req.get("timeoutMs") {
        args.insert("timeoutMs".into(), t.clone());
    }
    json!({"_meta": meta(), "name": format!("schlub_{}", req["op"].as_str().unwrap()), "arguments": args})
}

/// Check the tool-result envelope and return the outcome it carries.
fn tool_outcome(r: &Value) -> Value {
    let res = r.get("result").unwrap_or_else(|| panic!("tools/call failed at the protocol level: {r}"));
    assert_eq!(res["resultType"], "complete", "{res}");
    // The text copy is the one every host reads. Since the S13 adoption of
    // `single-copy` it is the only one by default; with `no-single-copy` the
    // structured copy must carry the same outcome.
    let text: Value = serde_json::from_str(res["content"][0]["text"].as_str().expect("text content")).unwrap();
    if let Some(structured) = res.get("structuredContent") {
        assert_eq!(&text, structured, "text and structured content must carry the same outcome");
    }
    assert_eq!(res["isError"], json!(text["ok"] != json!(true)), "isError must equal !ok");
    text
}

async fn mcp_call(p: &mut Peer, req: &Value) -> Value {
    tool_outcome(&p.request("tools/call", tool_call(req)).await)
}

async fn mcp_status(p: &mut Peer, request_id: &str) -> Value {
    let o = mcp_call(
        p,
        &json!({"v": 1, "id": format!("status-{}", p.next), "op": "request", "args": {"kind": "status", "requestId": request_id}}),
    )
    .await;
    assert_eq!(o["ok"], true, "{o}");
    o["data"].clone()
}

/// Wait until the server has admitted `request_id` (status `pending`), so a
/// `notifications/cancelled` sent now reaches the running call.
async fn mcp_wait_admitted(p: &mut Peer, request_id: &str) {
    let started = Instant::now();
    loop {
        let s = mcp_status(p, request_id).await;
        match s["state"].as_str() {
            Some("pending") => return,
            Some("unknown") => {}
            other => panic!("{request_id} is {other:?} before it could be cancelled: {s}"),
        }
        assert!(started.elapsed() < ADMIT_DEADLINE, "{request_id} was not admitted within {ADMIT_DEADLINE:?}: {s}");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

/// S13: a refusal that keeps a caller-chosen ID says the corrected request
/// needs a new ID (in the final runs, resending under the same ID made 21 of
/// Luna's 33 recovery loops). The ID contract is unchanged: the same ID with
/// a corrected request is still `id_conflict`. Without a caller ID, and for a
/// refusal at validation (not recorded), there is no note.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn mcp_refusals_name_a_new_id_when_the_caller_chose_one() {
    let fx = fixture().await;
    let origin = fx.allowed_origin();
    let mut p = Peer::spawn("mcp", &origin).await;
    let go = json!({"v": 1, "id": "n-go", "op": "navigate", "args": {"kind": "go", "url": fx.form_url(Variant::Default)}});
    assert_eq!(mcp_call(&mut p, &go).await["ok"], true);
    let missing = |id: Option<&str>, name: &str| {
        let mut r = json!({"v": 1, "op": "act", "timeoutMs": 800, "args": {"kind": "click", "target": {"role": "button", "name": name}}});
        if let Some(id) = id {
            r["id"] = json!(id);
        }
        r
    };
    let o = mcp_call(&mut p, &missing(Some("n-1"), "Nowhere")).await;
    assert_eq!((o["ok"].clone(), o["effect"].clone()), (json!(false), json!("none")), "{o}");
    assert!(
        o["error"]["message"].as_str().unwrap().contains("\"n-1\" now belongs to this answer: send a corrected request with a new ID"),
        "{o}"
    );
    let o = mcp_call(&mut p, &missing(Some("n-1"), "Save")).await;
    assert_eq!(o["error"]["code"], "id_conflict", "the contract is unchanged: {o}");
    assert!(fx.snapshot().writes.is_empty(), "nothing was sent under the reused ID");
    // A generated ID: no note.
    let mut call = tool_call(&missing(Some("unused"), "Nowhere"));
    call["arguments"].as_object_mut().unwrap().remove("id");
    let o = tool_outcome(&p.request("tools/call", call).await);
    assert_eq!(o["error"]["code"], "not_found", "{o}");
    assert!(!o["error"]["message"].as_str().unwrap().contains("new ID"), "{o}");
    // Refused at validation: not recorded, so the same ID may be reused.
    let bad = json!({"v": 1, "id": "n-2", "op": "act", "args": {"kind": "fill", "target": {"label": "City"}}});
    let o = mcp_call(&mut p, &bad).await;
    assert_eq!(o["error"]["code"], "invalid_request", "{o}");
    assert!(!o["error"]["message"].as_str().unwrap().contains("new ID"), "{o}");
    p.close().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn golden_mcp() {
    let fx = fixture().await;
    let origin = fx.allowed_origin();
    let mut p = Peer::spawn("mcp", &origin).await;
    let mut got = BTreeMap::new();
    let ok = success(&fx.form_url(Variant::Default));
    got.insert("success", normalize(mcp_call(&mut p, &ok).await, &origin));
    got.insert("replay", normalize(mcp_call(&mut p, &ok).await, &origin));
    assert_saved_once(&fx);
    got.insert("id_conflict", normalize(mcp_call(&mut p, &conflicting()).await, &origin));
    got.insert("invalid", normalize(mcp_call(&mut p, &invalid()).await, &origin));
    got.insert("unsupported", normalize(mcp_call(&mut p, &unsupported()).await, &origin));
    got.insert("timeout", normalize(mcp_call(&mut p, &timeout()).await, &origin));

    // MCP cancellation: notifications/cancelled, after which the server must
    // send no response for that call. The outcome is read back from the ledger.
    let call_id = p.id();
    p.send(&json!({"jsonrpc": "2.0", "id": call_id, "method": "tools/call", "params": tool_call(&cancellable())})).await;
    // Cancel only once the call is admitted and running.
    mcp_wait_admitted(&mut p, "g-cancel").await;
    p.send(&json!({"jsonrpc": "2.0", "method": "notifications/cancelled", "params": {"requestId": call_id, "reason": "test"}})).await;
    let started = Instant::now();
    let status = loop {
        let s = mcp_status(&mut p, "g-cancel").await;
        if s["state"] == "done" || started.elapsed() > Duration::from_secs(8) {
            break s;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    };
    assert_eq!(status["state"], "done", "{status}");
    assert_eq!(status["receipt"]["error"], "cancelled", "{status}");
    assert_eq!(status["receipt"]["effect"], "none", "{status}");

    // A call and its cancellation in the same write: the reader sees the
    // notification before the call's task runs, and must still apply it.
    let fast_id = p.id();
    let call = json!({"jsonrpc": "2.0", "id": fast_id, "method": "tools/call", "params": tool_call(&never("g-cancel-fast", 30_000))});
    let note = json!({"jsonrpc": "2.0", "method": "notifications/cancelled", "params": {"requestId": fast_id, "reason": "test"}});
    let mut both = serde_json::to_vec(&call).unwrap();
    both.push(b'\n');
    both.extend(serde_json::to_vec(&note).unwrap());
    p.send_raw(&both).await;
    let started = Instant::now();
    let status = loop {
        let s = mcp_status(&mut p, "g-cancel-fast").await;
        if s["state"] == "done" || started.elapsed() > Duration::from_secs(8) {
            break s;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    };
    assert_eq!(status["state"], "done", "{status}");
    assert_eq!(status["receipt"]["error"], "cancelled", "{status}");
    assert_eq!(status["receipt"]["effect"], "none", "{status}");
    // `request` (above) asserts each response matches its own call, so a late
    // response for the cancelled call would have failed it; one more round trip
    // makes sure nothing is still queued behind.
    mcp_call(&mut p, &json!({"v": 1, "id": "g-describe", "op": "describe", "args": {}})).await;
    p.close().await;
    check_golden("mcp", &got);
}

// ---------------------------------------------------------------------------
// Rust client.

fn as_call(req: &Value) -> Call {
    let mut c = Call::new(req["op"].as_str().unwrap(), req["args"].clone()).with_id(req["id"].as_str().unwrap());
    if let Some(t) = req["timeoutMs"].as_u64() {
        c = c.with_timeout(Duration::from_millis(t));
    }
    c
}

async fn client_call(c: &Client, req: &Value) -> Value {
    serde_json::to_value(c.call(as_call(req)).await.expect("transport")).unwrap()
}

/// Client counterpart of `stdio_wait_admitted`: wait until `request_id` is `pending`.
async fn client_wait_admitted(c: &Client, request_id: &str) {
    let started = Instant::now();
    loop {
        let s = c.call(Call::status(request_id)).await.expect("transport");
        let d = s.data.clone().unwrap_or_default();
        match d["state"].as_str() {
            Some("pending") => return,
            Some("unknown") => {}
            other => panic!("{request_id} is {other:?} before it could be cancelled: {d}"),
        }
        assert!(started.elapsed() < ADMIT_DEADLINE, "{request_id} was not admitted within {ADMIT_DEADLINE:?}: {d}");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn golden_client() {
    let fx = fixture().await;
    let origin = fx.allowed_origin();
    let mut b = Client::builder(exe()).allow_origin(&origin);
    if let Some(e) = engine() {
        b = b.engine(&e);
    }
    let c = b.spawn().await.expect("spawn");
    let mut got = BTreeMap::new();
    let ok = success(&fx.form_url(Variant::Default));
    got.insert("success", normalize(client_call(&c, &ok).await, &origin));
    got.insert("replay", normalize(client_call(&c, &ok).await, &origin));
    assert_saved_once(&fx);
    got.insert("id_conflict", normalize(client_call(&c, &conflicting()).await, &origin));
    got.insert("invalid", normalize(client_call(&c, &invalid()).await, &origin));
    got.insert("unsupported", normalize(client_call(&c, &unsupported()).await, &origin));
    got.insert("timeout", normalize(client_call(&c, &timeout()).await, &origin));
    let to_cancel = cancellable();
    let (cancelled, cancel) = tokio::join!(client_call(&c, &to_cancel), async {
        // Cancel only once the wait is admitted and running.
        client_wait_admitted(&c, "g-cancel").await;
        client_call(&c, &json!({"v": 1, "id": "g-cancel-req", "op": "request", "args": {"kind": "cancel", "requestId": "g-cancel"}})).await
    });
    assert_eq!(cancel["ok"], true, "{cancel}");
    got.insert("cancel", normalize(cancelled, &origin));

    // Dropping a call future cancels the request; its receipt says so. The ID has
    // the maximum length, so the cancellation cannot be built by extending it.
    let long_id = format!("g-dropped-{}", "x".repeat(54));
    assert_eq!(long_id.len(), 64);
    {
        // Drop the call only once it is admitted and running: a drop before
        // admission sends a cancel for an unknown request, which is lost.
        let call = c.call(as_call(&never(&long_id, 30_000)));
        tokio::pin!(call);
        tokio::select! {
            r = &mut call => panic!("the wait must still be running when dropped (finished, ok: {})", r.is_ok()),
            () = client_wait_admitted(&c, &long_id) => {}
        }
    } // the call future is dropped here
    let started = Instant::now();
    loop {
        let s = c.call(Call::status(&long_id)).await.expect("transport");
        let d = s.data.clone().unwrap_or_default();
        if d["state"] == "done" {
            assert_eq!(d["receipt"]["error"], "cancelled", "{d}");
            break;
        }
        assert!(started.elapsed() < Duration::from_secs(8), "drop did not cancel: {d}");
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    c.close().await.expect("close");
    check_golden("client", &got);
}

/// A controller that has already exited: every call fails as closed, promptly,
/// instead of waiting for a reply that cannot come.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn client_calls_fail_once_the_controller_is_gone() {
    // `true` ignores its arguments and exits at once, closing both pipes.
    let c = Client::builder("true").spawn().await.expect("spawn");
    tokio::time::sleep(Duration::from_millis(300)).await;
    for i in 0..3 {
        let r = tokio::time::timeout(Duration::from_secs(5), c.call(Call::describe().with_id(&format!("gone{i}")))).await;
        let r = r.expect("a call to a closed controller must not hang");
        assert!(matches!(r, Err(schlub::client::ClientError::Closed)), "{r:?}");
    }
}

// ---------------------------------------------------------------------------
// Framing and negotiation. No browser is started by these requests except
// where noted, so they also show that protocol handling never needs one.

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn stdio_framing_is_strict() {
    let mut p = Peer::spawn("stdio", "http://127.0.0.1:9").await;
    let code = |r: &Value| r["error"]["code"].as_i64().unwrap_or_else(|| panic!("expected an error: {r}"));

    p.send_raw(b"{not json").await;
    let r = p.recv().await;
    assert_eq!((code(&r), r["id"].clone()), (-32700, Value::Null));

    p.send_raw(br#"{"jsonrpc":"2.0","id":5,"id":6,"method":"schlub.call","params":{}}"#).await;
    assert_eq!(code(&p.recv().await), -32600, "duplicate envelope keys");

    p.send_raw(br#"{"jsonrpc":"2.0","id":null,"method":"schlub.call","params":{}}"#).await;
    assert_eq!(code(&p.recv().await), -32600, "null id");

    p.send_raw(br#"[{"jsonrpc":"2.0","id":1,"method":"schlub.call","params":{}}]"#).await;
    assert_eq!(code(&p.recv().await), -32600, "batches are not part of the stdio protocol");

    p.send_raw(br#"{"jsonrpc":"2.0","id":7,"method":"schlub.call","params":{},"extra":true}"#).await;
    let r = p.recv().await;
    assert_eq!((code(&r), r["id"].clone()), (-32600, json!(7)), "unknown members are rejected, the id is echoed");

    let r = p.request("schlub.run", json!({})).await;
    assert_eq!(code(&r), -32601);

    let r = p.request("schlub.call", json!([1, 2])).await;
    assert_eq!(code(&r), -32602, "params must be the request object");

    // Duplicate keys inside the request are a request-level failure.
    p.send_raw(br#"{"jsonrpc":"2.0","id":8,"method":"schlub.call","params":{"v":1,"id":"a","id":"b","op":"describe","args":{}}}"#).await;
    let r = p.recv().await;
    assert_eq!(r["result"]["error"]["code"], "invalid_request", "{r}");

    // Notifications get no response; the next response belongs to the next call.
    p.send(&json!({"jsonrpc": "2.0", "method": "schlub.call", "params": {"v": 1, "id": "n", "op": "describe", "args": {}}})).await;

    // An oversized frame is refused without being parsed, and the stream recovers.
    let mut big = br#"{"jsonrpc":"2.0","id":9,"method":"schlub.call","params":{"pad":""#.to_vec();
    big.extend(std::iter::repeat_n(b'x', schlub::limits::MAX_FRAME_BYTES));
    big.extend_from_slice(br#""}}"#);
    p.send_raw(&big).await;
    let r = p.recv().await;
    assert_eq!((code(&r), r["id"].clone()), (-32600, Value::Null), "{r}");

    let r = p.request("schlub.call", json!({"v": 1, "id": "d", "op": "describe", "args": {}})).await;
    assert_eq!(r["result"]["ok"], true, "{r}");
    assert!(r["result"]["data"]["operations"].is_array(), "{r}");
    p.close().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn mcp_negotiates_both_eras() {
    let code = |r: &Value| r["error"]["code"].as_i64().unwrap_or_else(|| panic!("expected an error: {r}"));

    // Modern era: discovery, caching hints, version errors, no ping.
    let mut p = Peer::spawn("mcp", "http://127.0.0.1:9").await;
    let d = p.request("server/discover", json!({"_meta": meta()})).await;
    assert_eq!(d["result"]["resultType"], "complete", "{d}");
    assert!(d["result"]["supportedVersions"].as_array().unwrap().contains(&json!(MODERN)));
    assert_eq!(code(&p.request("server/discover", json!({})).await), -32602);
    let bad = p.request("tools/list", json!({"_meta": {"io.modelcontextprotocol/protocolVersion": "1999-01-01"}})).await;
    assert_eq!(code(&bad), -32022);
    assert_eq!(bad["error"]["data"]["requested"], "1999-01-01");
    assert!(bad["error"]["data"]["supported"].as_array().unwrap().contains(&json!("2025-06-18")));
    let tools = p.request("tools/list", json!({"_meta": meta()})).await;
    let list = tools["result"]["tools"].as_array().unwrap();
    assert_eq!(list.len(), 12, "one tool per available operation with MCP hints");
    assert!(tools["result"]["ttlMs"].is_u64());
    for t in list {
        assert_eq!(t["inputSchema"]["type"], "object", "{t}");
        assert_eq!(t["inputSchema"]["additionalProperties"], false, "{t}");
    }
    assert_eq!(code(&p.request("ping", json!({"_meta": meta()})).await), -32601, "ping is not part of the modern era");
    assert_eq!(code(&p.request("tools/call", json!({"_meta": meta(), "name": "schlub_capture", "arguments": {}})).await), -32602);
    let r = p.request("tools/call", json!({"_meta": meta(), "name": "schlub_describe", "arguments": {"op": "act"}})).await;
    assert_eq!(tool_outcome(&r)["ok"], true);
    p.close().await;

    // Legacy era via initialize. By default a result carries its JSON once,
    // as text (`single-copy`, adopted in S13); `no-single-copy` restores the
    // structured copy for the eras that define it.
    for (asked, chosen, structured, extra) in [
        ("2025-06-18", "2025-06-18", false, &[][..]),
        ("2025-06-18", "2025-06-18", true, &["--experiment", "no-single-copy"][..]),
        ("2024-11-05", "2024-11-05", false, &["--experiment", "no-single-copy"][..]),
        ("2023-01-01", "2025-11-25", true, &["--experiment", "no-single-copy"][..]),
    ] {
        let mut p = Peer::spawn_with("mcp", "http://127.0.0.1:9", extra).await;
        let init = p
            .request("initialize", json!({"protocolVersion": asked, "capabilities": {}, "clientInfo": {"name": "t", "version": "0"}}))
            .await;
        assert_eq!(init["result"]["protocolVersion"], chosen, "{init}");
        assert!(init["result"].get("resultType").is_none(), "legacy results carry no resultType");
        p.send(&json!({"jsonrpc": "2.0", "method": "notifications/initialized"})).await;
        assert_eq!(p.request("ping", json!({})).await["result"], json!({}));
        let r = p.request("tools/call", json!({"name": "schlub_describe", "arguments": {}})).await;
        assert_eq!(r["result"].get("structuredContent").is_some(), structured, "{asked}: {r}");
        assert!(r["result"].get("resultType").is_none());
        p.close().await;
    }

    // S13 defaults: the instructions and navigate description name the first
    // view; an operator who turns orientation or outcome evidence off gets the
    // pre-S13 guidance, which does not promise what those switches remove.
    for (extra, first_view, nav_view) in [
        (&[][..], true, true),
        (&["--experiment", "no-orient"][..], false, false),
        (&["--experiment", "no-outcome-evidence"][..], false, true),
    ] {
        let mut p = Peer::spawn_with("mcp", "http://127.0.0.1:9", extra).await;
        let init = p
            .request(
                "initialize",
                json!({"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "t", "version": "0"}}),
            )
            .await;
        let text = init["result"]["instructions"].as_str().unwrap();
        assert_eq!(text.contains("first view"), first_view, "{extra:?}: {text}");
        assert_eq!(text.contains("Loop: schlub_navigate, schlub_observe"), !first_view, "{extra:?}: {text}");
        p.send(&json!({"jsonrpc": "2.0", "method": "notifications/initialized"})).await;
        let tools = p.request("tools/list", json!({})).await;
        let nav = tools["result"]["tools"].as_array().unwrap().iter().find(|t| t["name"] == "schlub_navigate").unwrap().clone();
        assert_eq!(nav["description"].as_str().unwrap().contains("first view"), nav_view, "{extra:?}: {nav}");
        p.close().await;
    }

    // S13 experiment, operator-only: the compact preset lists seven tools
    // over the same operations, with instructions that name them, and an
    // unlisted tool is unknown. A result's JSON comes once (the default).
    let mut p = Peer::spawn_with("mcp", "http://127.0.0.1:9", &["--experiment", "compact-tools"]).await;
    let init = p
        .request("initialize", json!({"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "t", "version": "0"}}))
        .await;
    assert!(init["result"]["instructions"].as_str().unwrap().contains("schlub_session (kind status)"), "{init}");
    p.send(&json!({"jsonrpc": "2.0", "method": "notifications/initialized"})).await;
    let tools = p.request("tools/list", json!({})).await;
    let names: Vec<&str> = tools["result"]["tools"].as_array().unwrap().iter().map(|t| t["name"].as_str().unwrap()).collect();
    assert_eq!(
        names,
        ["schlub_navigate", "schlub_observe", "schlub_act", "schlub_extract", "schlub_tab", "schlub_dialog", "schlub_session"]
    );
    let r = p.request("tools/call", json!({"name": "schlub_session", "arguments": {"kind": "describe", "op": "wait"}})).await;
    let text: Value = serde_json::from_str(r["result"]["content"][0]["text"].as_str().unwrap()).unwrap();
    assert_eq!(text["ok"], true, "{r}");
    assert!(r["result"].get("structuredContent").is_none(), "one copy: {r}");
    assert_eq!(code(&p.request("tools/call", json!({"name": "schlub_wait", "arguments": {}})).await), -32602);
    p.close().await;

    // 2025-03-26 allows JSON-RPC batches.
    let mut p = Peer::spawn("mcp", "http://127.0.0.1:9").await;
    p.request("initialize", json!({"protocolVersion": "2025-03-26", "capabilities": {}, "clientInfo": {"name": "t", "version": "0"}}))
        .await;
    p.send(&json!([
        {"jsonrpc": "2.0", "id": 100, "method": "ping"},
        {"jsonrpc": "2.0", "method": "notifications/initialized"},
        {"jsonrpc": "2.0", "id": 101, "method": "tools/list"}
    ]))
    .await;
    let batch = p.recv().await;
    let ids: Vec<_> = batch.as_array().expect("batch response").iter().map(|m| m["id"].clone()).collect();
    assert_eq!(ids.len(), 2, "one response per request, none for the notification: {batch}");
    assert!(ids.contains(&json!(100)) && ids.contains(&json!(101)));
    p.close().await;
}

// ---------------------------------------------------------------------------
// Lifetime end: end of input drains, a signal cancels.

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn end_of_input_lets_admitted_requests_finish() {
    let fx = fixture().await;
    let origin = fx.allowed_origin();
    for mode in ["stdio", "mcp"] {
        fx.reset();
        let mut p = Peer::spawn(mode, &origin).await;
        let req = success(&fx.form_url(Variant::Default));
        let msg = if mode == "mcp" {
            json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": tool_call(&req)})
        } else {
            json!({"jsonrpc": "2.0", "id": 1, "method": "schlub.call", "params": req})
        };
        // Write the request and close stdin at once, like `printf … | schlub stdio`.
        p.send(&msg).await;
        p.close_input();
        let r = p.recv().await;
        let outcome = if mode == "mcp" { tool_outcome(&r) } else { r["result"].clone() };
        assert_eq!(outcome["ok"], true, "{mode}: {outcome}");
        assert_eq!(outcome["effect"], "verified", "{mode}");
        assert_saved_once(&fx);
        let status = tokio::time::timeout(Duration::from_secs(15), p.child.wait()).await.expect("exit after drain").unwrap();
        assert!(status.success());
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_signal_cancels_persistent_work_promptly() {
    let fx = fixture().await;
    let mut p = Peer::spawn("stdio", &fx.allowed_origin()).await;
    p.send(&json!({"jsonrpc": "2.0", "id": 1, "method": "schlub.call", "params": never("sig", 30_000)})).await;
    // Signal only once the wait is admitted and running.
    stdio_wait_admitted(&mut p, "sig").await;
    // SAFETY: plain kill(2) on our own live child.
    unsafe { libc::kill(p.child.id().unwrap() as i32, libc::SIGTERM) };
    let started = Instant::now();
    let r = p.recv().await;
    assert_eq!(r["result"]["error"]["code"], "cancelled", "{r}");
    assert_eq!(r["result"]["effect"], "none");
    let status = tokio::time::timeout(Duration::from_secs(10), p.child.wait()).await.expect("exit").unwrap();
    assert!(status.success());
    assert!(started.elapsed() < Duration::from_secs(8), "cancellation must be prompt");
    let err = p.stderr.await.unwrap();
    assert!(err.is_empty(), "{}", String::from_utf8_lossy(&err));
}

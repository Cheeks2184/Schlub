//! S5 lifetime: teardown on every ordinary exit, cleanup after an abrupt death,
//! the queue bound and the request-ID budget, all against a real browser.
//!
//! | Requirement | Test |
//! | --- | --- |
//! | End of input, SIGTERM, SIGINT and a lost reader each close the browser, remove the data root and exit | `eof_signal_and_lost_reader_each_leave_nothing` |
//! | An idle host that closes the server's input gets a clean exit without a signal | `an_idle_host_shutdown_is_clean` |
//! | After SIGKILL the browser main process dies; `schlub cleanup` removes only the dead controller's root and processes, never a live one | `abrupt_death_is_cleaned_up_by_cleanup` |
//! | At most 16 operations wait for a session; the rest get `busy` in the queue phase; the session recovers | `overload_is_refused_and_recovers` |
//! | 4,096 request IDs per lifetime; the next new ID is refused; a repeated ID replays; a new process has no receipts | `the_id_budget_is_enforced_and_a_new_process_starts_clean` |
//!
//! Data roots are created under the controller's `TMPDIR`. Every test that
//! inspects roots gives its controller a private `TMPDIR` (a `TempDir` of this
//! file), so nothing outside these folders is read, signalled or removed. The
//! two `Client`-based tests use the default `TMPDIR`, as every client does; they
//! never read or remove other roots.
//!
//! Process checks read `/proc` for the browser's session (the browser calls
//! `setsid`, so its session id is its pid) and for its profile folder on the
//! command line. A zombie (state `Z`) holds no resources; it is counted as gone
//! and reported separately where it matters.

use std::os::unix::process::ExitStatusExt;
use std::path::{Path, PathBuf};
use std::process::{ExitStatus, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use schlub::client::{Call, Client, ClientBuilder};
use schlub::limits;
use schlub_fixture::Fixture;
use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader, Lines};
use tokio::process::{Child, ChildStdin, ChildStdout, Command};

fn exe() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_schlub"))
}

fn engine() -> Option<String> {
    std::env::var("SCHLUB_TEST_ENGINE").ok().filter(|e| !e.is_empty())
}

fn builder(origin: &str) -> ClientBuilder {
    let b = Client::builder(exe()).allow_origin(origin);
    match engine() {
        Some(e) => b.engine(&e),
        None => b,
    }
}

/// A private folder under the test's temp dir, removed on drop.
struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> TempDir {
        static N: AtomicU64 = AtomicU64::new(0);
        let p = std::env::temp_dir().join(format!("schlub-s5-life-{}-{tag}-{}", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        TempDir(p)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A `schlub stdio` controller driven one line at a time, so a test can close
/// its input, drop its output or send signals independently of each other. Its
/// data roots are created under `tmp`.
struct Raw {
    child: Child,
    stdin: Option<ChildStdin>,
    lines: Option<Lines<BufReader<ChildStdout>>>,
    sent: u64,
}

impl Raw {
    fn spawn(tmp: &Path, origin: &str) -> Raw {
        let mut cmd = Command::new(exe());
        cmd.arg("stdio").arg("--allow-origin").arg(origin);
        if let Some(e) = engine() {
            cmd.arg("--engine").arg(e);
        }
        // Not kill_on_drop: a SIGKILL would leave the root behind. `Drop` below
        // sends SIGTERM instead.
        cmd.env("TMPDIR", tmp).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::inherit());
        let mut child = cmd.spawn().expect("controller starts");
        let stdin = child.stdin.take().expect("piped stdin");
        let lines = BufReader::new(child.stdout.take().expect("piped stdout")).lines();
        Raw { child, stdin: Some(stdin), lines: Some(lines), sent: 0 }
    }

    fn pid(&self) -> i32 {
        self.child.id().expect("controller still running") as i32
    }

    /// Write one request line without waiting for its reply.
    async fn send(&mut self, op: &str, args: Value) {
        self.sent += 1;
        let msg = json!({"jsonrpc": "2.0", "id": self.sent, "method": "schlub.call",
            "params": {"v": 1, "id": format!("raw-{}", self.sent), "op": op, "args": args}});
        let mut line = serde_json::to_vec(&msg).unwrap();
        line.push(b'\n');
        let w = self.stdin.as_mut().expect("input still open");
        w.write_all(&line).await.expect("request written");
        w.flush().await.expect("request flushed");
    }

    /// Send a request and return its Outcome (the reply's `result`).
    async fn call(&mut self, op: &str, args: Value) -> Value {
        self.send(op, args).await;
        let r = self.lines.as_mut().expect("output still open");
        let line = tokio::time::timeout(Duration::from_secs(60), r.next_line())
            .await
            .expect("a reply within 60 s")
            .expect("output readable")
            .expect("controller answered before ending");
        let v: Value = serde_json::from_str(&line).expect("JSON reply");
        assert!(v.get("error").is_none(), "protocol error: {v}");
        v["result"].clone()
    }

    /// End of input: close our end of the controller's stdin.
    fn end_input(&mut self) {
        self.stdin.take();
    }

    /// A lost reader: close our end of the controller's stdout.
    fn lose_reader(&mut self) {
        self.lines.take();
    }

    fn signal(&self, sig: libc::c_int) {
        // SAFETY: plain kill(2) on a child this test spawned and has not reaped.
        unsafe { libc::kill(self.pid(), sig) };
    }

    async fn exit_within(&mut self, within: Duration) -> Option<ExitStatus> {
        tokio::time::timeout(within, self.child.wait()).await.ok().and_then(Result::ok)
    }
}

impl Drop for Raw {
    /// A test that fails part way still ends its controller with SIGTERM, which
    /// closes the browser and removes the root.
    fn drop(&mut self) {
        if let Some(pid) = self.child.id() {
            // SAFETY: plain kill(2) on our own child; `id` is None once it was reaped.
            unsafe { libc::kill(pid as i32, libc::SIGTERM) };
        }
    }
}

/// Run one request on a `Client`, returning the Outcome as JSON.
async fn run(c: &Client, call: Call) -> Value {
    serde_json::to_value(c.call(call).await.expect("transport works")).unwrap()
}

/// Wait until `hold_id` occupies the session's one slot, so operations sent
/// afterwards queue behind it instead of racing it for the slot. Two events are
/// awaited: the request is admitted (`request status` is `pending`), and then
/// `describe` reports the session busy, which only a running operation causes.
/// Fails if the session changes state, or after 20 s.
async fn wait_slot_held(c: &Client, hold_id: &str) {
    let end = Instant::now() + Duration::from_secs(20);
    loop {
        let s = run(c, Call::status(hold_id)).await;
        match s["data"]["state"].as_str() {
            Some("pending") => break,
            Some("unknown") => {}
            other => panic!("{hold_id} is {other:?} before it held the slot: {s}"),
        }
        assert!(Instant::now() < end, "{hold_id} was not admitted within 20 s: {s}");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    loop {
        let d = run(c, Call::describe()).await;
        match d["data"]["session"]["state"].as_str() {
            Some("busy") => return,
            Some("open") => {}
            other => panic!("the session is {other:?} while {hold_id} waits: {d}"),
        }
        assert!(Instant::now() < end, "{hold_id} did not take the session's slot within 20 s: {d}");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

/// Run `schlub cleanup` with `TMPDIR` set to `tmp`: (exit code, stdout, stderr).
async fn cleanup(tmp: &Path, extra: &[&str]) -> (i32, String, String) {
    let out = Command::new(exe()).arg("cleanup").args(extra).env("TMPDIR", tmp).stdin(Stdio::null()).output().await.expect("cleanup runs");
    (out.status.code().unwrap_or(-1), String::from_utf8_lossy(&out.stdout).into_owned(), String::from_utf8_lossy(&out.stderr).into_owned())
}

/// Poll `ok` every 50 ms for up to `d`; true if it held in time.
async fn eventually(d: Duration, mut ok: impl FnMut() -> bool) -> bool {
    let end = Instant::now() + d;
    loop {
        if ok() {
            return true;
        }
        if Instant::now() >= end {
            return false;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

/// The state letter and session id of `pid`, from `/proc/PID/stat`.
fn stat_of(pid: i32) -> Option<(char, i32)> {
    let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    // The command name (field 2) is in parentheses and may contain spaces.
    let rest = &stat[stat.rfind(')')? + 2..];
    let mut f = rest.split(' ');
    let state = f.next()?.chars().next()?;
    // Field 4 (parent) and field 5 (process group) are skipped; field 6 is the session.
    let _parent = f.next()?;
    let _group = f.next()?;
    let session = f.next()?.parse().ok()?;
    Some((state, session))
}

/// Whether `pid` exists and is not a zombie.
fn alive(pid: i32) -> bool {
    stat_of(pid).is_some_and(|(state, _)| state != 'Z')
}

/// The processes of one browser: those in its session (`browser`) or with its
/// profile folder on the command line. Each as (pid, state letter), zombies included.
fn tree(browser: i32, profile: &str) -> Vec<(i32, char)> {
    let mut out = Vec::new();
    for e in std::fs::read_dir("/proc").expect("/proc is readable").flatten() {
        let Some(pid) = e.file_name().to_str().and_then(|s| s.parse::<i32>().ok()) else { continue };
        let Some((state, session)) = stat_of(pid) else { continue };
        let names_profile =
            std::fs::read(e.path().join("cmdline")).is_ok_and(|c| c.split(|b| *b == 0).any(|arg| arg == profile.as_bytes()));
        if session == browser || names_profile {
            out.push((pid, state));
        }
    }
    out.sort_unstable();
    out
}

/// The pids in `browser`'s tree that are not zombies.
fn running(browser: i32, profile: &str) -> Vec<i32> {
    tree(browser, profile).into_iter().filter(|(_, state)| *state != 'Z').map(|(pid, _)| pid).collect()
}

/// The `--user-data-dir` argument the browser of `root` was launched with.
fn profile_arg(root: &Path) -> String {
    format!("--user-data-dir={}", root.join("profile").display())
}

/// The data roots (`schlub-*`) directly in `tmp`.
fn roots_in(tmp: &Path) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = std::fs::read_dir(tmp)
        .expect("private folder is readable")
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with("schlub-")))
        .collect();
    out.sort();
    out
}

/// The fields this file reads from a root's owner record.
struct Owner {
    controller: i32,
    browser: Option<i32>,
}

fn owner_of(root: &Path) -> Option<Owner> {
    let text = std::fs::read_to_string(root.join("owner")).ok()?;
    let mut controller = None;
    let mut browser = None;
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("controller ") {
            controller = rest.split(' ').next()?.parse().ok();
        }
        // `browser <pid> <start time>`: the pid is the browser's session id.
        if let Some(rest) = line.strip_prefix("browser ") {
            browser = rest.split(' ').next()?.parse().ok();
        }
    }
    Some(Owner { controller: controller?, browser })
}

/// The root of `controller` and its browser's pid, once the browser is recorded.
async fn owned_root(tmp: &Path, controller: i32) -> (PathBuf, i32) {
    let find = || {
        roots_in(tmp).into_iter().find_map(|r| {
            let o = owner_of(&r)?;
            if o.controller != controller {
                return None;
            }
            Some((r, o.browser?))
        })
    };
    let mut hit = None;
    let found = eventually(Duration::from_secs(10), || {
        hit = find();
        hit.is_some()
    })
    .await;
    assert!(found, "no root with a recorded browser for controller {controller}; roots: {:?}", roots_in(tmp));
    hit.expect("found above")
}

#[derive(Clone, Copy, Debug)]
enum Exit {
    EndOfInput,
    Sigterm,
    Sigint,
    LostReader,
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn eof_signal_and_lost_reader_each_leave_nothing() {
    let fx = Fixture::start().await.unwrap();
    for how in [Exit::EndOfInput, Exit::Sigterm, Exit::Sigint, Exit::LostReader] {
        let tmp = TempDir::new("exit");
        let mut c = Raw::spawn(tmp.path(), &fx.allowed_origin());
        let nav = c.call("navigate", json!({"kind": "go", "url": fx.s5_url("landing")})).await;
        assert_eq!(nav["ok"], true, "{how:?}: navigate failed: {nav}");
        let (root, browser) = owned_root(tmp.path(), c.pid()).await;
        let profile = profile_arg(&root);
        assert!(
            running(browser, &profile).contains(&browser),
            "{how:?}: the browser is not its own session leader: {:?}",
            tree(browser, &profile)
        );

        let start = Instant::now();
        match how {
            Exit::EndOfInput => c.end_input(),
            Exit::Sigterm => c.signal(libc::SIGTERM),
            Exit::Sigint => c.signal(libc::SIGINT),
            Exit::LostReader => {
                // Our read end is gone, so the reply to this request cannot be
                // written. The controller must notice and stop on its own.
                c.lose_reader();
                c.send("describe", json!({})).await;
            }
        }
        let status =
            c.exit_within(Duration::from_secs(15)).await.unwrap_or_else(|| panic!("{how:?}: the controller did not exit within 15 s"));
        let exited = start.elapsed();
        assert!(status.success(), "{how:?}: exit status {status}");
        assert!(!root.exists(), "{how:?}: the data root remains: {}", root.display());
        assert!(roots_in(tmp.path()).is_empty(), "{how:?}: roots remain: {:?}", roots_in(tmp.path()));
        let clear = eventually(Duration::from_secs(5), || running(browser, &profile).is_empty()).await;
        assert!(clear, "{how:?}: processes remain 5 s after exit: {:?}", tree(browser, &profile));
        eprintln!("{how:?}: exited in {exited:?}; root removed; browser tree empty after {:?}", start.elapsed());
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_idle_host_shutdown_is_clean() {
    let fx = Fixture::start().await.unwrap();
    let tmp = TempDir::new("idle");
    let mut c = Raw::spawn(tmp.path(), &fx.allowed_origin());
    let nav = c.call("navigate", json!({"kind": "go", "url": fx.s5_url("landing")})).await;
    assert_eq!(nav["ok"], true, "navigate failed: {nav}");
    let (root, browser) = owned_root(tmp.path(), c.pid()).await;
    let profile = profile_arg(&root);

    tokio::time::sleep(Duration::from_secs(3)).await;
    assert!(!running(browser, &profile).is_empty(), "the session's browser closed while idle");

    // What an MCP host does when it shuts down an idle server: close the input,
    // wait, and signal only if the server is still there.
    let start = Instant::now();
    c.end_input();
    let on_eof = c.exit_within(Duration::from_secs(10)).await;
    if on_eof.is_none() {
        c.signal(libc::SIGTERM);
        let _ = c.exit_within(Duration::from_secs(15)).await;
    }
    let status = on_eof.unwrap_or_else(|| panic!("the controller did not exit on end of input within 10 s; it needed a signal"));
    assert!(status.success(), "exit status {status}");
    let exited = start.elapsed();
    assert!(!root.exists(), "the data root remains: {}", root.display());
    let clear = eventually(Duration::from_secs(5), || running(browser, &profile).is_empty()).await;
    assert!(clear, "processes remain 5 s after exit: {:?}", tree(browser, &profile));
    eprintln!("idle shutdown: exited {exited:?} after end of input, with no signal");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn abrupt_death_is_cleaned_up_by_cleanup() {
    let fx = Fixture::start().await.unwrap();
    let origin = fx.allowed_origin();
    let tmp = TempDir::new("abrupt");
    let mut a = Raw::spawn(tmp.path(), &origin);
    let mut b = Raw::spawn(tmp.path(), &origin);
    for c in [&mut a, &mut b] {
        let nav = c.call("navigate", json!({"kind": "go", "url": fx.s5_url("landing")})).await;
        assert_eq!(nav["ok"], true, "navigate failed: {nav}");
    }
    let (root_a, browser_a) = owned_root(tmp.path(), a.pid()).await;
    let (root_b, browser_b) = owned_root(tmp.path(), b.pid()).await;
    assert_eq!(roots_in(tmp.path()).len(), 2, "two roots expected: {:?}", roots_in(tmp.path()));
    let (profile_a, profile_b) = (profile_arg(&root_a), profile_arg(&root_b));
    assert!(alive(browser_a) && alive(browser_b), "both browsers should be open before the kill");
    let owner_b_before = std::fs::read_to_string(root_b.join("owner")).unwrap();
    eprintln!("before SIGKILL: A's browser tree {:?}", tree(browser_a, &profile_a));

    // Abrupt death: the controller gets no chance to clean up.
    a.signal(libc::SIGKILL);
    let a_status = a.exit_within(Duration::from_secs(5)).await.expect("A exits after SIGKILL");
    assert_eq!(a_status.signal(), Some(libc::SIGKILL), "A did not die by SIGKILL: {a_status}");
    let killed = Instant::now();
    let main_gone = eventually(Duration::from_secs(5), || !alive(browser_a)).await;
    assert!(main_gone, "A's browser main process is still running 5 s after SIGKILL: {:?}", tree(browser_a, &profile_a));
    let main_state = stat_of(browser_a).map(|(state, _)| state);
    let leftovers = tree(browser_a, &profile_a);
    eprintln!(
        "A's browser main gone after {:?} (state now {main_state:?}); leftover tree {leftovers:?}; A's root remains: {}",
        killed.elapsed(),
        root_a.exists()
    );
    assert!(root_a.exists(), "A's root should remain after SIGKILL: cleanup is what removes it");

    // Dry run: reports, changes nothing.
    let (code, out, err) = cleanup(tmp.path(), &["--dry-run"]).await;
    assert_eq!(code, 0, "dry run failed.\nstdout:\n{out}\nstderr:\n{err}");
    let line_for = |root: &Path| out.lines().find(|l| l.contains(&root.display().to_string())).unwrap_or("").to_string();
    let line_a = line_for(&root_a);
    let line_b = line_for(&root_b);
    assert!(line_a.starts_with("would remove") && line_a.contains("stop"), "A's root not listed as would remove:\n{out}");
    assert!(line_b.starts_with("in use"), "B's root not listed as in use:\n{out}");
    assert!(out.lines().all(|l| !l.starts_with("removed")), "the dry run removed something:\n{out}");
    assert!(root_a.exists() && root_b.exists(), "the dry run removed a root");
    assert_eq!(std::fs::read_to_string(root_b.join("owner")).unwrap(), owner_b_before, "the dry run changed B's owner record");
    assert!(alive(browser_b), "the dry run affected B's browser");
    eprintln!("dry run:\n{out}");

    // Real cleanup: A's root and its processes go; B is untouched.
    let (code, out, err) = cleanup(tmp.path(), &[]).await;
    assert_eq!(code, 0, "cleanup failed.\nstdout:\n{out}\nstderr:\n{err}");
    assert!(
        out.lines().any(|l| l.starts_with("removed") && l.contains(&root_a.display().to_string())),
        "A's root not reported removed:\n{out}"
    );
    assert!(out.lines().any(|l| l.starts_with("in use") && l.contains(&root_b.display().to_string())), "B not reported in use:\n{out}");
    assert!(!root_a.exists(), "A's root remains after cleanup");
    let a_clear = eventually(Duration::from_secs(5), || running(browser_a, &profile_a).is_empty()).await;
    assert!(a_clear, "A's processes remain after cleanup: {:?}", tree(browser_a, &profile_a));
    eprintln!("cleanup:\n{out}");
    assert!(root_b.exists() && alive(browser_b), "cleanup touched B");
    assert_eq!(std::fs::read_to_string(root_b.join("owner")).unwrap(), owner_b_before, "cleanup changed B's owner record");
    let still = b.call("observe", json!({"view": "text", "maxBytes": 512})).await;
    assert_eq!(still["ok"], true, "B no longer answers after cleanup: {still}");

    // Close B: its root and processes go too.
    b.end_input();
    let status = b.exit_within(Duration::from_secs(15)).await.expect("B exits on end of input");
    assert!(status.success(), "B exit status {status}");
    assert!(!root_b.exists(), "B's root remains after close");
    let b_clear = eventually(Duration::from_secs(5), || running(browser_b, &profile_b).is_empty()).await;
    assert!(b_clear, "B's processes remain after close: {:?}", tree(browser_b, &profile_b));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn overload_is_refused_and_recovers() {
    let fx = Fixture::start().await.unwrap();
    let c = builder(&fx.allowed_origin()).spawn().await.expect("controller starts");
    let nav = run(&c, Call::navigate(&fx.s5_url("landing")).with_id("ov-nav")).await;
    assert_eq!(nav["ok"], true, "{nav}");
    assert_eq!(limits::MAX_QUEUED_OPS, 16, "the documented queue bound");

    // A wait that cannot succeed holds the session's one slot for about 3 s.
    let holder = c.clone();
    let hold = tokio::spawn(async move {
        run(
            &holder,
            Call::new("wait", json!({"until": {"kind": "visible", "target": {"text": "never appears"}}}))
                .with_id("ov-hold")
                .with_timeout(Duration::from_millis(3000)),
        )
        .await
    });
    // Send the overload only once the holder has the slot (see `wait_slot_held`).
    wait_slot_held(&c, "ov-hold").await;
    assert!(!hold.is_finished(), "the holding wait finished early; the overload would not be measured");

    // Nineteen quick operations arrive while the slot is held.
    let mut ops = Vec::new();
    for i in 0..19 {
        let q = c.clone();
        ops.push(tokio::spawn(async move {
            run(&q, Call::new("observe", json!({"view": "text", "maxBytes": 512})).with_id(&format!("ov-{i}"))).await
        }));
    }
    let mut results = Vec::new();
    for op in ops {
        results.push(op.await.expect("operation task finishes"));
    }
    let refused: Vec<&Value> = results.iter().filter(|r| r["ok"] == false).collect();
    let succeeded = results.iter().filter(|r| r["ok"] == true).count();
    for r in &refused {
        assert_eq!(
            (r["error"]["code"].clone(), r["error"]["phase"].clone(), r["effect"].clone()),
            (json!("busy"), json!("queue"), json!("none")),
            "a refused operation must say busy, in the queue, with no effect: {r}"
        );
    }
    assert_eq!((refused.len(), succeeded), (3, 16), "expected 3 refused and 16 run; results: {results:?}");

    let held = hold.await.expect("holder finishes");
    assert_eq!(held["ok"], false, "a wait for text that never appears must fail: {held}");
    assert_ne!(held["error"]["code"], "busy", "the holder was itself refused: {held}");

    // The session recovers: a fresh operation runs normally afterwards.
    let fresh = run(&c, Call::new("observe", json!({"view": "text", "maxBytes": 512})).with_id("ov-fresh")).await;
    assert_eq!(fresh["ok"], true, "the session did not recover: {fresh}");
    eprintln!("overload: 19 sent while the slot was held; 3 busy (queue, none), 16 ran; holder: {}", held["error"]["code"]);
    c.close().await.expect("closes");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn the_id_budget_is_enforced_and_a_new_process_starts_clean() {
    let fx = Fixture::start().await.unwrap();
    let origin = fx.allowed_origin();
    assert_eq!(limits::MAX_LEDGER_IDS, 4096, "the documented ID budget");
    let c = builder(&origin).spawn().await.expect("controller starts");
    let nav_args = json!({"kind": "go", "url": fx.s5_url("landing")});
    let first = run(&c, Call::new("navigate", nav_args.clone()).with_id("id-0")).await;
    assert_eq!(first["ok"], true, "{first}");

    // Every other operation goes through the ledger, so each new ID takes one
    // of the 4,096. Eight at a time: the session runs one operation and the
    // queue holds 16, so nothing here is refused for queueing.
    let observe = json!({"view": "text", "maxBytes": 256});
    let started = Instant::now();
    let mut next = 1usize;
    while next < limits::MAX_LEDGER_IDS {
        let end = (next + 8).min(limits::MAX_LEDGER_IDS);
        let mut batch = Vec::new();
        for i in next..end {
            let q = c.clone();
            let args = observe.clone();
            batch.push(tokio::spawn(async move { run(&q, Call::new("observe", args).with_id(&format!("id-{i}"))).await }));
        }
        for (i, h) in (next..end).zip(batch) {
            let o = h.await.expect("operation task finishes");
            assert_eq!(o["ok"], true, "id-{i} failed before the budget was spent: {o}");
        }
        next = end;
    }
    eprintln!("{} new IDs (after the navigate) took {:?}", limits::MAX_LEDGER_IDS - 1, started.elapsed());

    // The 4,097th distinct ID is refused before anything runs.
    let over = run(&c, Call::new("observe", observe.clone()).with_id(&format!("id-{}", limits::MAX_LEDGER_IDS))).await;
    assert_eq!(
        (over["ok"].clone(), over["error"]["code"].clone(), over["error"]["phase"].clone(), over["effect"].clone()),
        (json!(false), json!("budget_exceeded"), json!("admit"), json!("none")),
        "{over}"
    );

    // A repeated ID with identical params still replays. The navigate's ID is
    // old enough that only its receipt is kept; the last observe's full result is kept.
    let replay_old = run(&c, Call::new("navigate", nav_args.clone()).with_id("id-0")).await;
    let warned = |v: &Value| v["warnings"].as_array().is_some_and(|ws| ws.iter().any(|w| w["code"] == "replayed"));
    assert!(warned(&replay_old), "the old navigate did not replay: {replay_old}");
    assert_eq!(replay_old["ok"], first["ok"], "{replay_old}");
    assert_eq!(replay_old["seq"], first["seq"], "a replay must carry the original sequence number");
    let last = format!("id-{}", limits::MAX_LEDGER_IDS - 1);
    let replay_recent = run(&c, Call::new("observe", observe.clone()).with_id(&last)).await;
    assert!(warned(&replay_recent), "the recent observe did not replay: {replay_recent}");
    eprintln!("replay of id-0 (receipt only): {replay_old}");
    c.close().await.expect("closes");

    // A new client is a new process with no receipts: old IDs are unknown there,
    // not completed.
    let c2 = builder(&origin).spawn().await.expect("a new controller starts");
    for id in ["id-0", last.as_str()] {
        let s = run(&c2, Call::status(id)).await;
        assert_eq!(s["data"]["state"], "unknown", "an ID from a previous process must not look finished: {s}");
        assert_eq!(s["data"]["requestId"], id, "{s}");
        assert!(s["data"].get("receipt").is_none(), "{s}");
        eprintln!("request status {id} in a new process: {s}");
    }
    c2.close().await.expect("closes");
}

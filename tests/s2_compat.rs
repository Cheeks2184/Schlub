//! Browser selection and compatibility refusals, through every interface.
//!
//! Fake "browsers" are tiny shell scripts that answer `--version` and then fail
//! to start, which is all the refusal paths need: a build below the supported
//! floor, a far-future build, a program that is not Chromium, and a missing
//! path. The real-browser paths (tested, unverified-but-capable) are covered by
//! the other suites and by the compatibility lab (docs/compatibility.md).
//!
//! What must hold everywhere: the refusal is `engine_incompatible` (or
//! `engine_missing`) with effect `none`, the same structured
//! `error.detail.compatibility` reaches CLI, stdio and MCP callers, and nothing
//! is ever silently swapped for another browser.

use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde_json::{Value, json};

fn exe() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_schlub"))
}

/// A private directory with fake browsers; removed on drop.
struct Fakes(PathBuf);

impl Fakes {
    fn new(tag: &str) -> Fakes {
        let dir = std::env::temp_dir().join(format!("schlub-compat-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Fakes(dir)
    }

    /// A script that prints `version_line` for `--version` and fails otherwise.
    fn browser(&self, name: &str, version_line: &str) -> PathBuf {
        let p = self.0.join(name);
        std::fs::write(&p, format!("#!/bin/sh\nif [ \"$1\" = \"--version\" ]; then echo \"{version_line}\"; exit 0; fi\nexit 1\n"))
            .unwrap();
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
        p
    }
}

impl Drop for Fakes {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn navigate() -> Value {
    json!({"v": 1, "id": "c1", "op": "navigate", "args": {"kind": "go", "url": "http://127.0.0.1:9/"}})
}

/// Run `schlub <args>` with `stdin`; returns (exit code, stdout, stderr).
///
/// Input is written on its own thread while the output is collected, so a
/// large input cannot deadlock against a full output pipe. A child may exit
/// without reading its input at all (a usage error is reported before any
/// input is read), and then the write fails with a broken pipe, sooner or
/// later depending on timing: that is accepted, since the exit code and
/// output are what the tests check. Any other write error fails the test.
fn run(args: &[&str], env: &[(&str, &str)], stdin: &str) -> (i32, String, String) {
    let mut cmd = Command::new(exe());
    cmd.args(args).env_remove("SCHLUB_ENGINE").stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
    for (k, v) in env {
        cmd.env(k, v);
    }
    let mut child = cmd.spawn().unwrap();
    let mut input = child.stdin.take().unwrap();
    let bytes = stdin.as_bytes().to_vec();
    // Dropping `input` at the end of the thread closes the child's stdin.
    let writer = std::thread::spawn(move || input.write_all(&bytes));
    let out = child.wait_with_output().unwrap();
    match writer.join().expect("stdin writer thread") {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::BrokenPipe => {}
        Err(e) => panic!("writing the child's stdin failed: {e}"),
    }
    (out.status.code().unwrap_or(-1), String::from_utf8(out.stdout).unwrap(), String::from_utf8(out.stderr).unwrap())
}

fn cli(engine: &Path) -> (i32, Value) {
    let (code, out, err) = run(&["run", "--json", "--engine", engine.to_str().unwrap()], &[], &navigate().to_string());
    assert!(err.is_empty(), "stderr: {err}");
    (code, serde_json::from_str(&out).unwrap())
}

fn compat(o: &Value) -> &Value {
    &o["error"]["detail"]["compatibility"]
}

#[test]
fn too_old_is_refused_with_an_update_remedy() {
    let f = Fakes::new("old");
    let old = f.browser("chrome", "Google Chrome 120.0.6099.109");
    let (code, o) = cli(&old);
    assert_eq!(code, 4, "{o}");
    assert_eq!(
        (o["ok"].clone(), o["effect"].clone(), o["error"]["code"].clone()),
        (json!(false), json!("none"), json!("engine_incompatible"))
    );
    let c = compat(&o);
    assert_eq!(c["status"], "too_old", "{c}");
    assert_eq!(c["version"], "120.0.6099.109");
    // Always update_browser; installed alternatives are listed, never substituted.
    assert_eq!(c["remedy"]["action"], "update_browser", "{c}");
    assert!(o["error"]["message"].as_str().unwrap().contains("Update the browser"), "{o}");
    // Never a silent switch: the refusal stands even if alternatives exist.
    assert!(c["alternatives"].as_array().is_none_or(|a| a.iter().all(|x| x["engine"].is_string())));
}

#[test]
fn a_program_that_is_not_chromium_is_refused() {
    let f = Fakes::new("other");
    let other = f.browser("firefox", "Mozilla Firefox 140.0");
    let (code, o) = cli(&other);
    assert_eq!(code, 4);
    let c = compat(&o);
    assert_eq!((c["status"].clone(), c["remedy"]["action"].clone()), (json!("incompatible"), json!("select_browser")), "{o}");
}

#[test]
fn doctor_reports_versions_without_launching() {
    let f = Fakes::new("doctor");
    let future = f.browser("chrome-future", "Chromium 175.0.9000.1");
    let (code, out, _) = run(&["doctor", "--json", "--no-launch", "--engine", future.to_str().unwrap()], &[], "");
    let d: Value = serde_json::from_str(&out).unwrap();
    // Far newer than this Schlub knows: unverified, runs only after checks, and
    // the remedy is to update Schlub, not the browser.
    assert_eq!(code, 0, "{d}");
    assert_eq!(d["status"], "warn");
    let c = &d["compatibility"];
    assert_eq!(
        (c["status"].clone(), c["schlubOutdated"].clone(), c["remedy"]["action"].clone()),
        (json!("unverified"), json!(true), json!("update_schlub")),
        "{c}"
    );
    assert!(d["manifest"]["revision"].as_u64().is_some());

    let old = f.browser("chrome-old", "Chromium 100.0.1.1");
    let (code, out, _) = run(&["doctor", "--json", "--no-launch", "--engine", old.to_str().unwrap()], &[], "");
    let d: Value = serde_json::from_str(&out).unwrap();
    assert_eq!((code, d["status"].clone(), d["compatibility"]["status"].clone()), (4, json!("fail"), json!("too_old")));

    // Human-readable form says the same thing.
    let (code, text, _) = run(&["doctor", "--no-launch", "--engine", old.to_str().unwrap()], &[], "");
    assert_eq!(code, 4);
    assert!(text.contains("older than the oldest supported version"), "{text}");
}

#[test]
fn selection_errors_are_explicit() {
    // Unknown ID: a usage error before anything runs.
    let (code, out, err) = run(&["run", "--json", "--engine", "netscape"], &[], &navigate().to_string());
    assert_eq!((code, out.as_str()), (2, ""));
    assert!(err.contains("unknown browser"), "{err}");
    // The refusal does not depend on reading the input: with more input than a
    // pipe holds, the child still exits before reading any of it (and the
    // harness must not mistake the closed pipe for a failure).
    let (code, out, err) = run(&["run", "--json", "--engine", "netscape"], &[], &" ".repeat(1 << 20));
    assert_eq!((code, out.as_str()), (2, ""));
    assert!(err.contains("unknown browser"), "{err}");
    // Missing path: engine_missing, never a fallback to an installed browser.
    let (code, out, _) = run(&["run", "--json", "--engine", "/nonexistent/chrome"], &[], &navigate().to_string());
    let o: Value = serde_json::from_str(&out).unwrap();
    assert_eq!((code, o["error"]["code"].clone()), (4, json!("engine_missing")), "{o}");
    // SCHLUB_ENGINE is honoured, and the flag wins over it.
    let f = Fakes::new("env");
    let old = f.browser("chrome", "Google Chrome 120.0.6099.109");
    let (_, out, _) = run(&["run", "--json"], &[("SCHLUB_ENGINE", old.to_str().unwrap())], &navigate().to_string());
    let o: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(o["error"]["detail"]["compatibility"]["status"], "too_old", "{o}");
    let (_, out, _) =
        run(&["run", "--json", "--engine", "/nonexistent/chrome"], &[("SCHLUB_ENGINE", old.to_str().unwrap())], &navigate().to_string());
    let o: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(o["error"]["code"], "engine_missing", "{o}");
}

/// The same refusal, with the same structured detail, through stdio and MCP.
#[test]
fn refusals_carry_the_same_detail_through_persistent_adapters() {
    let f = Fakes::new("adapters");
    let old = f.browser("chrome", "Google Chrome 120.0.6099.109");
    let engine = old.to_str().unwrap();
    let (_, cli_o) = cli(&old);

    let call = json!({"jsonrpc": "2.0", "id": 1, "method": "schlub.call", "params": navigate()});
    let (code, out, err) = run(&["stdio", "--engine", engine], &[], &format!("{call}\n"));
    assert_eq!((code, err.as_str()), (0, ""));
    let stdio_o = serde_json::from_str::<Value>(out.lines().next().unwrap()).unwrap()["result"].clone();

    let tool = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {
        "_meta": {"io.modelcontextprotocol/protocolVersion": "2026-07-28"},
        "name": "schlub_navigate", "arguments": {"kind": "go", "url": "http://127.0.0.1:9/", "id": "c1"}}});
    let (code, out, err) = run(&["mcp", "--engine", engine], &[], &format!("{tool}\n"));
    assert_eq!((code, err.as_str()), (0, ""));
    let r: Value = serde_json::from_str(out.lines().next().unwrap()).unwrap();
    assert_eq!(r["result"]["isError"], true);
    let mcp_o: Value = serde_json::from_str(r["result"]["content"][0]["text"].as_str().unwrap()).unwrap();

    for (name, o) in [("stdio", &stdio_o), ("mcp", &mcp_o)] {
        assert_eq!(o["error"]["code"], "engine_incompatible", "{name}: {o}");
        assert_eq!(o["effect"], "none", "{name}");
        assert_eq!(compat(o), compat(&cli_o), "{name}: compatibility detail must match the CLI's");
    }
}

/// The real browser the suites use: `SCHLUB_TEST_ENGINE` (path or ID), else
/// packaged Google Chrome.
fn real_browser() -> PathBuf {
    let v = std::env::var("SCHLUB_TEST_ENGINE").unwrap_or_else(|_| "chrome".into());
    if v.contains('/') {
        return PathBuf::from(v);
    }
    PathBuf::from(match v.as_str() {
        "chrome-beta" => "/opt/google/chrome-beta/chrome",
        "chrome-dev" => "/opt/google/chrome-unstable/chrome",
        "chrome-canary" => "/opt/google/chrome-canary/chrome",
        "chromium" => "/usr/lib/chromium/chromium",
        _ => "/opt/google/chrome/chrome",
    })
}

/// Negative control for the sandbox verifier (src/engine/sandbox.rs): a real
/// browser that runs without its sandbox must be refused before any page work,
/// whichever evidence path the verifier would otherwise use. The wrapper adds
/// `--no-sandbox` itself; Schlub has no way to ask for it.
#[test]
fn a_browser_running_without_its_sandbox_is_refused() {
    let real = real_browser();
    assert!(real.is_file(), "a real browser is required at {} (set SCHLUB_TEST_ENGINE)", real.display());
    let fakes = Fakes::new("nosandbox");
    let wrapper = fakes.0.join("chrome");
    std::fs::write(&wrapper, format!("#!/bin/sh\nexec '{}' --no-sandbox \"$@\"\n", real.display())).unwrap();
    std::fs::set_permissions(&wrapper, std::fs::Permissions::from_mode(0o755)).unwrap();
    let (code, o) = cli(&wrapper);
    assert_eq!(o["error"]["code"], "sandbox_unavailable", "{o}");
    assert_eq!(o["effect"], "none");
    assert_eq!(code, 4);
}

/// A tool call without an `id` gets one made up by the server, and that ID
/// never collides with one the caller already chose (usability pass: agents
/// copied the generated `mcp-N` pattern, and the server's next made-up ID
/// then collided with theirs and was refused). A clash a caller causes is
/// refused with nothing sent, naming the earlier request.
///
/// The fake browser fails the compatibility check, so every call is admitted
/// to the request ledger and answered without a real browser.
#[test]
fn made_up_ids_never_collide_with_chosen_ones() {
    use std::io::{BufRead, BufReader};
    let f = Fakes::new("ids");
    let old = f.browser("chrome", "Google Chrome 120.0.6099.109");
    let mut child = Command::new(exe())
        .args(["mcp", "--engine", old.to_str().unwrap()])
        .env_remove("SCHLUB_ENGINE")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = child.stdin.take().unwrap();
    let mut output = BufReader::new(child.stdout.take().unwrap());
    // One call at a time: each answer is read before the next call is sent,
    // so admission order is the order below.
    let mut call = |n: u64, args: Value| -> Value {
        let tool = json!({"jsonrpc": "2.0", "id": n, "method": "tools/call", "params": {
            "_meta": {"io.modelcontextprotocol/protocolVersion": "2026-07-28"},
            "name": "schlub_navigate", "arguments": args}});
        writeln!(input, "{tool}").unwrap();
        let mut line = String::new();
        output.read_line(&mut line).unwrap();
        let r = serde_json::from_str::<Value>(&line).unwrap();
        serde_json::from_str::<Value>(r["result"]["content"][0]["text"].as_str().unwrap()).unwrap()
    };
    let go = json!({"kind": "go", "url": "http://127.0.0.1:9/"});
    let mut chosen = go.clone();
    chosen["id"] = json!("mcp-1");
    let first = call(1, chosen);
    assert_eq!(first["id"], "mcp-1", "{first}");
    assert_eq!(first["error"]["code"], "engine_incompatible", "{first}");
    // No ID: the made-up one skips `mcp-1`, which the caller already used.
    let second = call(2, go.clone());
    assert_eq!(second["error"]["code"], "engine_incompatible", "{second}");
    assert_ne!(second["id"], "mcp-1", "{second}");
    // A caller that reuses an ID for a different request is refused with
    // nothing sent, and told what the ID was used for.
    let mut clash = json!({"kind": "go", "url": "http://127.0.0.1:9/other"});
    clash["id"] = json!("mcp-1");
    let third = call(3, clash);
    assert_eq!(third["error"]["code"], "id_conflict", "{third}");
    assert_eq!(third["effect"], "none", "{third}");
    let msg = third["error"]["message"].as_str().unwrap();
    assert!(msg.contains("earlier navigate request") && msg.contains("Nothing was sent"), "{msg}");
    drop(input);
    assert!(child.wait().unwrap().success());
}

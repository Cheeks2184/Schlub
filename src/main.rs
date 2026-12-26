//! `schlub` command-line entry point.
//!
//! ```text
//! schlub run --json [OPTIONS] < request.json     one request, fresh browser, one JSON result
//! schlub stdio [OPTIONS]                         persistent JSON-RPC subprocess (schlub.call)
//! schlub mcp [OPTIONS]                           MCP server over stdio
//! schlub doctor [--json] [--no-launch] [--engine BROWSER]
//! schlub cleanup [--dry-run]
//! schlub schema [request | result | mcp-tools | OPERATION]
//! schlub --version | --help
//! ```
//!
//! Machine output only ever goes to stdout; usage errors and diagnostics go to
//! stderr. `run --json` exit codes follow docs/interface.md: 0 success,
//! 2 invalid input, 3 policy or person required, 4 browser/session failure,
//! 5 timeout, cancellation or uncertain effect, 1 anything else. Trust the
//! result's `effect` field, not the exit code, for recovery decisions.
//!
//! Argument parsing is hand-written: the CLI has five commands and a handful of
//! options, and clap would add 14 crates and about 0.34 MB to the binary
//! (docs/decisions/D10-contract-and-adapters.md).

use std::io::{Read, Write};
use std::sync::Arc;

use schlub::compat::detect::Choice;
use schlub::controller::{Controller, Mode};
use schlub::policy::{Access, OriginPolicy, parse_policy_file};
use schlub::protocol::outcome::{ErrorBody, ErrorCode, Outcome};
use schlub::protocol::registry;
use schlub::runtime::{Experiments, RunConfig};
use schlub::transfer::{GrantFlags, Grants};
use schlub::{doctor, limits};

const USAGE: &str = "\
Usage:
  schlub run --json [OPTIONS] < request.json   Run one request in a fresh browser; print one JSON result.
  schlub stdio [OPTIONS]                       Serve requests over stdin/stdout (JSON-RPC, method schlub.call).
  schlub mcp [OPTIONS]                         Serve the browser tools over stdin/stdout (MCP).
  schlub doctor [--json] [--no-launch] [--engine BROWSER]
                                               Check this computer and the browser, and say how to fix problems.
  schlub cleanup [--dry-run]                   Remove what a Schlub process that was killed left behind in $TMPDIR
                                               (its browser processes and private folder). Nothing else is touched.
  schlub schema [request|result|mcp-tools|OPERATION]
                                               Print a JSON Schema, the MCP tool list, or one operation's details.
  schlub --version | --help

Options:
  --allow-origin ORIGIN  Let tabs open this exact origin, e.g. http://127.0.0.1:8400 (it may
                         also be framed and loaded from). Repeat for more. All else is blocked.
  --allow-frame-origin ORIGIN
                         Let pages show this origin in a frame (readable, never a tab).
  --allow-resource-origin ORIGIN
                         Let pages load scripts, styles, images and data from this origin;
                         it is never opened or framed.
  --policy FILE          Read grants from FILE, one per line: page, frame or resource, then
                         the origin. # starts a comment.
  --blocked-report FILE  When the run ends, write the blocked origins to FILE as a policy
                         file with every line commented out, for review (docs/s5.md).
  --boundary NAME        Run under the host boundary NAME (set up by root with
                         scripts/boundary.sh). Required for any origin that is not on this
                         machine's loopback; Schlub checks it before launching anything.
  --engine BROWSER       Browser to use: an installed ID (chrome, chrome-beta, chrome-dev,
                         chrome-canary, chromium, chromium-browser) or a path to the binary.
                         Defaults to $SCHLUB_ENGINE, then the first installed stable browser.
                         `schlub doctor` lists what is installed and compatible.
  --experiment NAME      Operator-only measurement switch: write-delta, network-hints,
                         scoped-reads (docs/s4a.md#experiments), strict-expect or compact-tools
                         turn an experiment on; no-outcome-evidence, no-quiet-stop, no-orient or
                         no-single-copy turn off a default adopted in S13
                         (docs/s13.md#increments-3-to-5-as-built). Repeatable.

File grants (S4c; off by default, docs/file-grants.md):
  --upload NAME=PATH     Let the agent upload this one file, named NAME (a-z, 0-9, . _ -).
                         Checked and fingerprinted now; refused later if it changes. Repeatable.
  --download-dir DIR     Keep downloads in quarantine and let the agent copy finished ones,
                         and printed PDFs, into this folder. Never replaces a file.
  --transfer-max-bytes N Largest file in either direction (default 67108864, 64 MiB).
  --grant-ttl SECS       End every file grant this long after start.
  --transfer-origin ORIGIN
                         A site that may receive uploads, start kept downloads or be
                         printed. Needed when more than one page or frame origin is allowed.

Use only with sites and data you control. Docs: docs/guide.md, docs/interface.md.";

#[derive(Debug, Default)]
struct Common {
    allow: Vec<String>,
    allow_frame: Vec<String>,
    allow_resource: Vec<String>,
    policy_file: Option<String>,
    blocked_report: Option<String>,
    /// `--boundary NAME`: the host boundary to verify (S5).
    boundary: Option<String>,
    engine: Option<String>,
    experiments: Vec<String>,
    grants: GrantFlags,
}

#[derive(Debug)]
enum Command {
    Run(Common),
    Stdio(Common),
    Mcp(Common),
    Doctor { json: bool, launch: bool, engine: Option<String> },
    Cleanup { dry_run: bool },
    Schema(Option<String>),
    Help,
    Version,
}

/// Options shared by `run`, `stdio` and `mcp`. `--json` is accepted only by `run`.
fn parse_common(args: &[String], allow_json: bool) -> Result<(Common, bool), String> {
    let mut json = false;
    let mut c = Common::default();
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--json" if allow_json => json = true,
            "--allow-origin" => c.allow.push(it.next().ok_or("--allow-origin needs a value")?.clone()),
            "--allow-frame-origin" => c.allow_frame.push(it.next().ok_or("--allow-frame-origin needs a value")?.clone()),
            "--allow-resource-origin" => c.allow_resource.push(it.next().ok_or("--allow-resource-origin needs a value")?.clone()),
            "--policy" => once(&mut c.policy_file, it.next(), "--policy")?,
            "--blocked-report" => once(&mut c.blocked_report, it.next(), "--blocked-report")?,
            "--boundary" => once(&mut c.boundary, it.next(), "--boundary")?,
            "--transfer-origin" => c.grants.sites.push(it.next().ok_or("--transfer-origin needs a value")?.clone()),
            "--experiment" => c.experiments.push(it.next().ok_or("--experiment needs a value")?.clone()),
            "--upload" => c.grants.uploads.push(it.next().ok_or("--upload needs NAME=PATH")?.clone()),
            "--download-dir" => once(&mut c.grants.download_dir, it.next(), "--download-dir")?,
            "--transfer-max-bytes" => once(&mut c.grants.max_bytes, it.next(), "--transfer-max-bytes")?,
            "--grant-ttl" => once(&mut c.grants.ttl, it.next(), "--grant-ttl")?,
            "--engine" => {
                if c.engine.is_some() {
                    return Err("--engine given twice".into());
                }
                c.engine = Some(it.next().ok_or("--engine needs a value")?.clone());
            }
            other => return Err(format!("unknown option {other:?}")),
        }
    }
    Ok((c, json))
}

/// A flag that may be given once, with a value.
fn once(slot: &mut Option<String>, v: Option<&String>, flag: &str) -> Result<(), String> {
    if slot.is_some() {
        return Err(format!("{flag} given twice"));
    }
    *slot = Some(v.ok_or_else(|| format!("{flag} needs a value"))?.clone());
    Ok(())
}

fn parse_args(args: &[String]) -> Result<Command, String> {
    let rest = args.get(1..).unwrap_or(&[]);
    match args.first().map(String::as_str) {
        None => Err("missing command".into()),
        Some("--help" | "-h" | "help") => Ok(Command::Help),
        Some("--version" | "-V" | "version") => Ok(Command::Version),
        Some("run") => {
            let (c, json) = parse_common(rest, true)?;
            if !json {
                return Err("`run` needs --json (the only output format)".into());
            }
            if !c.grants.is_empty() {
                return Err("file grants need a session: use them with `stdio` or `mcp`".into());
            }
            Ok(Command::Run(c))
        }
        Some("stdio") => Ok(Command::Stdio(parse_common(rest, false)?.0)),
        Some("mcp") => Ok(Command::Mcp(parse_common(rest, false)?.0)),
        Some("doctor") => {
            let (mut json, mut launch, mut engine) = (false, true, None);
            let mut it = rest.iter();
            while let Some(a) = it.next() {
                match a.as_str() {
                    "--json" => json = true,
                    "--no-launch" => launch = false,
                    "--engine" => engine = Some(it.next().ok_or("--engine needs a value")?.clone()),
                    other => return Err(format!("unknown option {other:?}")),
                }
            }
            Ok(Command::Doctor { json, launch, engine })
        }
        Some("cleanup") => match rest {
            [] => Ok(Command::Cleanup { dry_run: false }),
            [d] if d == "--dry-run" => Ok(Command::Cleanup { dry_run: true }),
            _ => Err("`cleanup` takes only --dry-run".into()),
        },
        Some("schema") => match rest {
            [] => Ok(Command::Schema(None)),
            [one] => Ok(Command::Schema(Some(one.clone()))),
            _ => Err("`schema` takes at most one argument".into()),
        },
        Some(other) => Err(format!("unknown command {other:?}")),
    }
}

/// Browser selection: the flag wins, then `SCHLUB_ENGINE`, then the default
/// search order. An invalid value is a usage error, never a silent default.
fn engine_choice(flag: Option<&str>) -> Result<Choice, String> {
    let env = std::env::var("SCHLUB_ENGINE").ok().filter(|v| !v.is_empty());
    match flag.or(env.as_deref()) {
        Some(v) => Choice::parse(v),
        None => Ok(Choice::Default),
    }
}

/// `schlub cleanup`: report every data root in `$TMPDIR` and remove the
/// proven leftovers of controllers that are gone (`schlub::cleanup`). Exit 0
/// when nothing proven is left behind, 1 when something could not be removed.
fn cleanup(dry_run: bool) -> i32 {
    let dir = std::env::temp_dir();
    let scan = match schlub::cleanup::scan(&dir) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("schlub: cannot read {}: {e}", dir.display());
            return 1;
        }
    };
    let mut failed = 0;
    for p in &scan.live {
        println!("in use     {} (its Schlub process is running)", p.display());
    }
    for (p, why) in &scan.unproven {
        println!("left alone {} ({why})", p.display());
    }
    for (p, procs) in &scan.leftovers {
        if dry_run {
            println!("would remove {} and stop {} process(es)", p.display(), procs.len());
            continue;
        }
        let r = schlub::cleanup::remove(p);
        if r.removed {
            println!("removed    {} (stopped {} process(es))", p.display(), r.stopped);
        } else {
            failed += 1;
            println!("not removed {} (stopped {} process(es); try again, or remove it by hand)", p.display(), r.stopped);
        }
    }
    if scan.leftovers.is_empty() {
        println!("Nothing to clean up in {}.", dir.display());
    }
    i32::from(failed > 0)
}

/// The origin policy from the flags and the optional policy file (S5). An
/// origin named more than once keeps its highest access.
fn origin_policy(c: &Common) -> Result<OriginPolicy, String> {
    let mut grants = Vec::new();
    for (flag, list, access) in [
        ("--allow-origin", &c.allow, Access::Page),
        ("--allow-frame-origin", &c.allow_frame, Access::Frame),
        ("--allow-resource-origin", &c.allow_resource, Access::Resource),
    ] {
        for o in list {
            grants.push((OriginPolicy::parse_grant(o).map_err(|e| format!("{flag} {e}"))?, access));
        }
    }
    if let Some(path) = &c.policy_file {
        let text = read_small(path).map_err(|e| format!("--policy {path}: {e}"))?;
        grants.extend(parse_policy_file(&text).map_err(|e| format!("--policy {path}: {e}"))?);
    }
    Ok(OriginPolicy::with_access(grants))
}

/// Read an operator file of at most 64 KiB.
fn read_small(path: &str) -> std::io::Result<String> {
    let mut s = String::new();
    std::fs::File::open(path)?.take(64 * 1024 + 1).read_to_string(&mut s)?;
    if s.len() > 64 * 1024 {
        return Err(std::io::Error::other("larger than 64 KiB"));
    }
    Ok(s)
}

fn config(c: &Common) -> Result<RunConfig, String> {
    let mut policy = origin_policy(c)?;
    // Sites beyond loopback need a verified host boundary (D4); under one,
    // granted names resolve only to the boundary's recorded addresses.
    if let Some(b) = schlub::boundary::require(&policy, c.boundary.as_deref())? {
        let pins = schlub::boundary::pins(&b, &policy);
        policy.pin(pins);
    }
    let mut experiments = Experiments::default();
    for e in &c.experiments {
        experiments.enable(e).map_err(|m| format!("--experiment: {m}"))?;
    }
    let mut grants = Grants::from_flags(&c.grants)?;
    grants.bind_sites(&policy, &c.grants.sites)?;
    Ok(RunConfig {
        engine: engine_choice(c.engine.as_deref())?,
        policy: Arc::new(policy),
        always_check: false,
        experiments,
        grants: Arc::new(grants),
    })
}

/// At the end of a run: give the operator the origins that were blocked, as
/// a policy file to review (`--blocked-report`, or a short note on stderr).
/// Origins only, never paths or queries; nothing in it is granted.
fn report_blocked(c: &Common, policy: &OriginPolicy) {
    let report = policy.blocked_report(false);
    if let Some(path) = &c.blocked_report {
        let text = policy.blocked_report(true).unwrap_or_else(|| "# Schlub: nothing was blocked in this run.\n".to_string());
        if let Err(e) = write_private(path, &text) {
            eprintln!("schlub: could not write the blocked-origin report to {path}: {e}");
        }
    }
    if let Some(r) = report {
        let n = r.lines().filter(|l| l.starts_with("# page ") || l.starts_with("# frame ") || l.starts_with("# resource ")).count();
        let conns = policy.connections_to_addresses_refused();
        match &c.blocked_report {
            Some(path) if conns > 0 => {
                eprintln!("schlub: {n} origin(s) and {conns} direct connection destination(s) were blocked; review them in {path}")
            }
            Some(path) => eprintln!("schlub: {n} origin(s) were blocked; review them in {path}"),
            None => eprint!("{r}"),
        }
    }
}

/// Replace `path` with `text`, readable by this user only.
/// Write an operator's report file: never through a symbolic link (the
/// last component), and private (0600) even when the file already existed.
fn write_private(path: &str, text: &str) -> std::io::Result<()> {
    use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
    let mut f =
        std::fs::OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).custom_flags(libc::O_NOFOLLOW).open(path)?;
    f.set_permissions(std::fs::Permissions::from_mode(0o600))?;
    f.write_all(text.as_bytes())
}

fn usage_error(e: &str) -> ! {
    eprintln!("schlub: {e}\n\n{USAGE}");
    std::process::exit(2);
}

/// A launch refused for its configuration (a policy file, a file grant, a
/// missing host boundary): the reason alone, which names its remedy, without
/// the whole option list burying it. Exit 2, like a usage error.
fn setup_error(e: &str) -> ! {
    eprintln!("schlub: {e}\n(`schlub --help` lists the options.)");
    std::process::exit(2);
}

fn runtime() -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_current_thread().enable_all().build().expect("tokio runtime")
}

fn print_json(v: &serde_json::Value) {
    let mut out = std::io::stdout().lock();
    let _ = serde_json::to_writer_pretty(&mut out, v).map(|_| out.write_all(b"\n"));
}

/// Orphaned browser helpers must be re-parented to this process, not to init,
/// so cleanup can find and reap them (engine::process).
fn supervise_or_exit() {
    if let Err(e) = schlub::engine::process::become_subreaper() {
        eprintln!("schlub: process supervision is unavailable: {e}");
        std::process::exit(4);
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let cmd = parse_args(&args).unwrap_or_else(|e| usage_error(&e));
    match cmd {
        Command::Help => println!("{USAGE}"),
        Command::Version => println!("schlub {}", env!("CARGO_PKG_VERSION")),
        Command::Schema(what) => std::process::exit(schema(what.as_deref())),
        Command::Cleanup { dry_run } => std::process::exit(cleanup(dry_run)),
        Command::Doctor { json, launch, engine } => {
            let choice = engine_choice(engine.as_deref()).unwrap_or_else(|e| usage_error(&e));
            if launch {
                supervise_or_exit();
            }
            let rt = runtime();
            let report = rt.block_on(doctor::run(&choice, launch));
            rt.shutdown_background();
            if json {
                print_json(&serde_json::to_value(&report).expect("report serializes"));
            } else {
                print!("{}", doctor::render(&report));
            }
            std::process::exit(report.exit_code());
        }
        Command::Run(c) => std::process::exit(run_once(&c)),
        Command::Stdio(c) => serve(&c, false),
        Command::Mcp(c) => serve(&c, true),
    }
}

/// `stdio` and `mcp`: one persistent controller (one disposable session at a
/// time) for the lifetime of this process. The adapters return on end of input
/// or a termination signal, after the session has been cleaned up.
fn serve(c: &Common, mcp: bool) {
    let cfg = config(c).unwrap_or_else(|e| setup_error(&e));
    let policy = cfg.policy.clone();
    supervise_or_exit();
    let controller = Arc::new(Controller::new(cfg, Mode::Persistent, if mcp { "mcp" } else { "stdio" }));
    let rt = runtime();
    rt.block_on(async move {
        let (input, output) = (tokio::io::stdin(), tokio::io::stdout());
        if mcp {
            schlub::adapter::mcp::serve(controller, input, output).await;
        } else {
            schlub::adapter::stdio::serve(controller, input, output).await;
        }
    });
    // tokio's stdin reader is a blocking thread that cannot be interrupted;
    // don't wait for it.
    rt.shutdown_background();
    report_blocked(c, &policy);
}

fn schema(what: Option<&str>) -> i32 {
    let v = match what {
        None | Some("request") => registry::request_schema(),
        Some("result") => registry::outcome_schema(),
        Some("mcp-tools") => serde_json::Value::Array(schlub::adapter::mcp::tools()),
        Some(op) => match registry::focused(op) {
            Some(v) => v,
            None => {
                eprintln!("schlub: unknown schema or operation {op:?}; try `schlub schema` or an operation such as `act`");
                return 2;
            }
        },
    };
    print_json(&v);
    0
}

/// `run --json`: one request, one result line on stdout.
fn run_once(c: &Common) -> i32 {
    let cfg = config(c).unwrap_or_else(|e| setup_error(&e));
    let policy = cfg.policy.clone();
    // Bounded stdin: read one byte past the cap so an oversized request is detected.
    let mut input = Vec::new();
    if let Err(e) = std::io::stdin().take(limits::MAX_REQUEST_BYTES as u64 + 1).read_to_end(&mut input) {
        eprintln!("schlub: could not read the request from stdin: {e}");
        return 2;
    }
    let rt = runtime();
    let code = rt.block_on(async move {
        if let Err(e) = schlub::engine::process::become_subreaper() {
            let body = ErrorBody::new(ErrorCode::Internal, format!("Process supervision is unavailable: {e}")).phase("launch");
            return emit(&Outcome::failure(None, body, 0));
        }
        let (cancel_tx, cancel_rx) = tokio::sync::watch::channel(false);
        // SIGINT/SIGTERM/SIGHUP request cancellation; the request then stops at the
        // next safe point, reports what was applied and still cleans up.
        tokio::spawn(async move {
            schlub::adapter::termination_signal().await;
            let _ = cancel_tx.send(true);
        });
        let controller = Controller::new(cfg, Mode::OneShot, "cli");
        let outcome = controller.call(&input, Some(cancel_rx)).await;
        emit(&outcome)
    });
    // Leave the runtime without waiting on background tasks (the signal listener).
    rt.shutdown_background();
    report_blocked(c, &policy);
    code
}

fn emit(outcome: &Outcome) -> i32 {
    let mut line = serde_json::to_vec(outcome).expect("outcome serializes");
    line.push(b'\n');
    let mut out = std::io::stdout().lock();
    // A closed stdout (EPIPE) is not something we can report anywhere else.
    let _ = out.write_all(&line).and_then(|_| out.flush());
    outcome.exit_code()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(s: &[&str]) -> Vec<String> {
        s.iter().map(|a| a.to_string()).collect()
    }

    #[test]
    fn parses_commands() {
        let Ok(Command::Run(c)) = parse_args(&args(&["run", "--json", "--allow-origin", "http://a:1", "--engine", "/x"])) else {
            panic!("run should parse")
        };
        assert_eq!(c.allow, vec!["http://a:1"]);
        assert_eq!(c.engine.as_deref(), Some("/x"));
        assert!(matches!(parse_args(&args(&["stdio", "--allow-origin", "http://a:1"])), Ok(Command::Stdio(_))));
        assert!(matches!(parse_args(&args(&["mcp", "--engine", "chrome-beta"])), Ok(Command::Mcp(_))));
        assert!(matches!(parse_args(&args(&["doctor", "--json", "--no-launch"])), Ok(Command::Doctor { json: true, launch: false, .. })));
        assert!(matches!(parse_args(&args(&["schema", "act"])), Ok(Command::Schema(Some(_)))));
        assert!(matches!(parse_args(&args(&["cleanup", "--dry-run"])), Ok(Command::Cleanup { dry_run: true })));
        assert!(parse_args(&args(&["cleanup", "--all"])).is_err());
    }

    #[test]
    fn rejects_unknown_and_incomplete() {
        assert!(parse_args(&args(&["run"])).is_err());
        assert!(parse_args(&args(&["run", "--json", "--no-sandbox"])).is_err());
        assert!(parse_args(&args(&["run", "--json", "--allow-origin"])).is_err());
        assert!(parse_args(&args(&["run", "--json", "--engine", "a", "--engine", "b"])).is_err());
        assert!(parse_args(&args(&["stdio", "--json"])).is_err());
        assert!(parse_args(&args(&["serve"])).is_err());
        assert!(parse_args(&args(&["schema", "a", "b"])).is_err());
        assert!(parse_args(&args(&[])).is_err());
    }

    #[test]
    fn engine_choice_prefers_the_flag() {
        assert_eq!(engine_choice(Some("chrome-beta")), Ok(Choice::Id("chrome-beta".into())));
        assert!(engine_choice(Some("firefox")).is_err());
    }
}

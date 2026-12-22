//! `schlub` command-line entry point (S1).
//!
//! ```text
//! schlub run --json --allow-origin ORIGIN [--allow-origin ORIGIN ...] [--engine PATH] < job.json
//! schlub --version
//! schlub --help
//! ```
//!
//! stdout carries exactly one JSON outcome line for `run --json`; human-readable
//! usage errors go to stderr. Exit codes follow docs/interface.md: 0 success,
//! 2 invalid input, 3 policy or person required, 4 browser/session failure,
//! 5 timeout or uncertain effect, 1 anything else. Trust the outcome's `effect`
//! field, not the exit code, for recovery decisions.
//!
//! Argument parsing is hand-written because S1 has three flags; a full CLI
//! framework is planned for S2 when the surface grows (docs/decisions/D1-backend.md).

use std::io::{Read, Write};
use std::path::PathBuf;
use std::sync::Arc;

use schlub::job::{RunConfig, run_job};
use schlub::limits;
use schlub::policy::OriginPolicy;
use schlub::protocol::outcome::{ErrorBody, Outcome, Warning};
use schlub::protocol::request::parse_job;

const USAGE: &str = "\
Usage:
  schlub run --json --allow-origin ORIGIN [--allow-origin ORIGIN ...] [--engine PATH] < job.json
  schlub --version
  schlub --help

Runs one browser job in a fresh, sandboxed, disposable browser and prints one JSON result.

Options:
  --json                 Machine-readable mode (required in this version).
  --allow-origin ORIGIN  Let the job open pages and load resources from exactly this
                         origin, e.g. http://127.0.0.1:8400. Repeat for more. Everything
                         else is blocked.
  --engine PATH          Use this Chrome or Chromium binary instead of a system install.

Use only with sites and data you control. See docs/guide.md.";

struct Cli {
    allow: Vec<String>,
    engine: Option<PathBuf>,
}

enum Command {
    Run(Cli),
    Help,
    Version,
}

fn parse_args(args: &[String]) -> Result<Command, String> {
    match args.first().map(String::as_str) {
        None => Err("missing command".into()),
        Some("--help" | "-h" | "help") => Ok(Command::Help),
        Some("--version" | "-V" | "version") => Ok(Command::Version),
        Some("run") => {
            let mut json = false;
            let mut cli = Cli { allow: Vec::new(), engine: None };
            let mut it = args[1..].iter();
            while let Some(a) = it.next() {
                match a.as_str() {
                    "--json" => json = true,
                    "--allow-origin" => cli.allow.push(it.next().ok_or("--allow-origin needs a value")?.clone()),
                    "--engine" => {
                        if cli.engine.is_some() {
                            return Err("--engine given twice".into());
                        }
                        cli.engine = Some(PathBuf::from(it.next().ok_or("--engine needs a value")?));
                    }
                    other => return Err(format!("unknown option {other:?}")),
                }
            }
            if !json {
                return Err("only `run --json` is available in this version".into());
            }
            Ok(Command::Run(cli))
        }
        Some(other) => Err(format!("unknown command {other:?}")),
    }
}

fn emit(outcome: &Outcome) -> i32 {
    let mut line = serde_json::to_vec(outcome).expect("outcome serializes");
    if line.len() > limits::MAX_RESULT_BYTES {
        // Observations are bounded well below the cap; this is a last guard so the
        // caller never receives an oversized document.
        let mut o = outcome.clone();
        if let Some(d) = o.data.as_mut()
            && let Some(m) = d.as_object_mut()
        {
            m.remove("last");
        }
        o.warnings.push(Warning {
            code: "result_truncated",
            message: "The final observation was too large to include.".into(),
            detail: None,
        });
        line = serde_json::to_vec(&o).expect("outcome serializes");
    }
    line.push(b'\n');
    let mut out = std::io::stdout().lock();
    // A closed stdout (EPIPE) is not something we can report anywhere else.
    let _ = out.write_all(&line).and_then(|_| out.flush());
    outcome.exit_code()
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let cli = match parse_args(&args) {
        Ok(Command::Help) => {
            println!("{USAGE}");
            return;
        }
        Ok(Command::Version) => {
            println!("schlub {}", env!("CARGO_PKG_VERSION"));
            return;
        }
        Ok(Command::Run(cli)) => cli,
        Err(e) => {
            eprintln!("schlub: {e}\n\n{USAGE}");
            std::process::exit(2);
        }
    };
    let started = tokio::time::Instant::now();

    let mut origins = Vec::new();
    for o in &cli.allow {
        match OriginPolicy::parse_grant(o) {
            Ok(origin) => origins.push(origin),
            Err(e) => {
                eprintln!("schlub: --allow-origin {e}");
                std::process::exit(2);
            }
        }
    }

    // Bounded stdin: read one byte past the cap so an oversized job is detected.
    let mut input = Vec::new();
    if let Err(e) = std::io::stdin().take(limits::MAX_REQUEST_BYTES as u64 + 1).read_to_end(&mut input) {
        eprintln!("schlub: could not read the job from stdin: {e}");
        std::process::exit(2);
    }

    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().expect("tokio runtime");
    let code = runtime.block_on(async move {
        let job = match parse_job(&input) {
            Ok(j) => j,
            Err(e) => {
                let mut body = ErrorBody::new(e.code, e.message).phase("validate");
                body.step = e.step;
                return emit(&Outcome::failure(e.id, body, started.elapsed().as_millis() as u64));
            }
        };
        // Orphaned browser helpers must be re-parented to us, not to init, so that
        // cleanup can find and reap them (engine::process).
        if let Err(e) = schlub::engine::process::become_subreaper() {
            let body = ErrorBody::new(schlub::protocol::outcome::ErrorCode::Internal, format!("Process supervision is unavailable: {e}"))
                .phase("launch");
            return emit(&Outcome::failure(Some(job.id), body, started.elapsed().as_millis() as u64));
        }
        let (cancel_tx, cancel_rx) = tokio::sync::watch::channel(false);
        // SIGINT/SIGTERM/SIGHUP request cancellation; the job then stops at the next
        // safe point, reports what was applied and still cleans up.
        let mut signals = Vec::new();
        for kind in [
            tokio::signal::unix::SignalKind::interrupt(),
            tokio::signal::unix::SignalKind::terminate(),
            tokio::signal::unix::SignalKind::hangup(),
        ] {
            if let Ok(s) = tokio::signal::unix::signal(kind) {
                signals.push(s);
            }
        }
        let tx = cancel_tx.clone();
        tokio::spawn(async move {
            let waits = signals.iter_mut().map(|s| Box::pin(s.recv()));
            let _ = futures_select_any(waits.collect()).await;
            let _ = tx.send(true);
        });
        let cfg = RunConfig { engine: cli.engine, policy: Arc::new(OriginPolicy::new(origins)) };
        let outcome = run_job(job, &cfg, cancel_rx, started).await;
        drop(cancel_tx);
        emit(&outcome)
    });
    // Leave the runtime without waiting on background tasks (the signal listener).
    runtime.shutdown_background();
    std::process::exit(code);
}

/// Resolve when the first of several futures resolves (avoids a futures dependency).
async fn futures_select_any<F: std::future::Future + Unpin>(mut futs: Vec<F>) {
    if futs.is_empty() {
        return std::future::pending().await;
    }
    std::future::poll_fn(|cx| {
        for f in futs.iter_mut() {
            if std::pin::Pin::new(&mut *f).poll(cx).is_ready() {
                return std::task::Poll::Ready(());
            }
        }
        std::task::Poll::Pending
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(s: &[&str]) -> Vec<String> {
        s.iter().map(|a| a.to_string()).collect()
    }

    #[test]
    fn parses_run() {
        let Ok(Command::Run(c)) = parse_args(&args(&["run", "--json", "--allow-origin", "http://a:1", "--engine", "/x"])) else { panic!() };
        assert_eq!(c.allow, vec!["http://a:1"]);
        assert_eq!(c.engine, Some(PathBuf::from("/x")));
    }

    #[test]
    fn rejects_unknown_and_incomplete() {
        assert!(parse_args(&args(&["run"])).is_err());
        assert!(parse_args(&args(&["run", "--json", "--no-sandbox"])).is_err());
        assert!(parse_args(&args(&["run", "--json", "--allow-origin"])).is_err());
        assert!(parse_args(&args(&["serve"])).is_err());
        assert!(parse_args(&args(&[])).is_err());
    }
}

//! A live browser session: one engine process tree plus its attached page.
//!
//! [`open`] is the only way to obtain one. It launches the selected browser,
//! applies the compatibility verdict (running capability checks when the manifest
//! cannot vouch for the build), attaches the page with request policy installed
//! and returns everything a caller needs to report honestly: launch time, cleanup
//! record on failure, and any compatibility warning.

use std::sync::Arc;

use serde_json::json;
use tokio::sync::watch;
use tokio::time::Instant;

use crate::browser::tabs::Tabs;
use crate::compat::detect::Choice;
use crate::compat::{self, Manifest, RunPolicy};
use crate::engine::{Engine, EngineError};
use crate::exec::{cancelled, ms};
use crate::policy::OriginPolicy;
use crate::protocol::outcome::{Cleanup, ErrorBody, ErrorCode, Warning};

/// Operator configuration for a lifetime. Nothing here comes from a request.
#[derive(Debug, Clone)]
pub struct RunConfig {
    pub engine: Choice,
    pub policy: Arc<OriginPolicy>,
    /// Run every capability check even for builds the manifest vouches for
    /// (`doctor`). Otherwise checks run only for unverified builds.
    pub always_check: bool,
    /// Measurement switches chosen by the operator (`--experiment`). Never
    /// settable through a request.
    pub experiments: Experiments,
    /// The operator's file grants (S4c, `--upload`, `--download-dir`). Empty
    /// by default: uploads and downloads are then refused.
    pub grants: Arc<crate::transfer::Grants>,
}

/// Operator switches (docs/s4a.md#experiments, docs/s13.md#correctness-changes).
/// Each departs from the default only when the operator starts Schlub with
/// `--experiment NAME`, so a benchmark can compare it with the default on
/// identical tasks. `session info` reports every switch that departs from the
/// default, so results are never mistaken for it.
///
/// One switch changes what an agent is offered: `page-view` (S13b) adds a view
/// and makes it the default one, so the tool list, the instructions and
/// `describe` differ while it is on. With every other switch they are the same.
///
/// Four turn a measured experiment on. The two `no-…` switches turn off a
/// default taken from S13: `no-single-copy` is also the compatibility option
/// for a client that reads only `structuredContent`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Experiments {
    /// #9: an action that can write and names no `return` answers with a delta
    /// of the newest view instead of a summary.
    pub write_delta: bool,
    /// #6: actions report same-origin requests the page started after the input
    /// (method, coarse route class and type only) as `evidence.network`.
    pub network_hints: bool,
    /// Scale: a `scope` or `within` that can be counted over the whole document
    /// is read on its own (its subtree) even when the whole page would fit.
    pub scoped_reads: bool,
    /// On by default: an action whose target is not on the page stops waiting
    /// for it once the page has been quiet for a while, instead of at the
    /// deadline. Nothing has been sent by then. Tracks the tab's requests
    /// (`Network.enable`) to know. It never shortens the wait for an `expect`.
    pub quiet_stop: bool,
    /// On by default: an MCP result carries its JSON once, as text, without
    /// the `structuredContent` copy. Other adapters are unaffected.
    pub single_copy: bool,
    /// S13b: `observe` offers the page view (`view: "page"`, `browser::page`)
    /// and uses it when no view is named, and the record views say how many
    /// texts they leave out (docs/s13b.md).
    pub page_view: bool,
}

impl Default for Experiments {
    fn default() -> Self {
        Experiments { write_delta: false, network_hints: false, scoped_reads: false, quiet_stop: true, single_copy: true, page_view: false }
    }
}

impl Experiments {
    /// Every switch an operator can name, in report order.
    pub const NAMES: &'static [&'static str] =
        &["write-delta", "network-hints", "scoped-reads", "no-quiet-stop", "no-single-copy", "page-view"];

    /// Apply one switch by name. Unknown names are refused, never ignored.
    pub fn enable(&mut self, name: &str) -> Result<(), String> {
        match name {
            "write-delta" => self.write_delta = true,
            "network-hints" => self.network_hints = true,
            "scoped-reads" => self.scoped_reads = true,
            "no-quiet-stop" => self.quiet_stop = false,
            "no-single-copy" => self.single_copy = false,
            "page-view" => self.page_view = true,
            other => return Err(format!("unknown experiment {other:?} (known: {})", Self::NAMES.join(", "))),
        }
        Ok(())
    }

    /// The names of the switches that depart from the default.
    pub fn enabled(&self) -> Vec<&'static str> {
        // Sized by NAMES: a switch added to one and not the other fails to compile.
        let on: [bool; Self::NAMES.len()] =
            [self.write_delta, self.network_hints, self.scoped_reads, !self.quiet_stop, !self.single_copy, self.page_view];
        Self::NAMES.iter().zip(on).filter(|(_, b)| *b).map(|(n, _)| *n).collect()
    }
}

/// An open session.
#[derive(Debug)]
pub struct Live {
    pub engine: Engine,
    /// The session's tabs. Shared so `events` can read a tab's event ring
    /// without the slot lock.
    pub tabs: Arc<Tabs>,
    pub launch_ms: u64,
    /// Compatibility warning to deliver with the result that opened the session.
    pub warning: Option<Warning>,
}

/// Why a session could not be opened, with whatever cleanup already happened.
#[derive(Debug)]
pub struct OpenFailure {
    pub error: ErrorBody,
    pub cleanup: Option<Cleanup>,
    pub launch_ms: u64,
}

/// Map an engine failure to an agent-safe error body.
pub fn engine_error_body(e: EngineError) -> ErrorBody {
    match e {
        EngineError::Missing(m) => ErrorBody::new(ErrorCode::EngineMissing, m),
        EngineError::Incompatible(a) => incompatible_body(&a),
        EngineError::SandboxUnavailable(m) => ErrorBody::new(ErrorCode::SandboxUnavailable, m),
        EngineError::LaunchFailed(m) => ErrorBody::new(ErrorCode::Internal, m),
        EngineError::Deadline => ErrorBody::new(ErrorCode::Deadline, "The browser did not start before the deadline."),
    }
    .phase("launch")
}

/// `engine_incompatible` with the structured diagnosis under `detail.compatibility`.
pub fn incompatible_body(a: &compat::Assessment) -> ErrorBody {
    ErrorBody::new(ErrorCode::EngineIncompatible, format!("{} {}", a.reason, a.remedy.message))
        .detail(json!({"compatibility": a.to_value()}))
}

/// Launch, verify and attach a fresh disposable browser.
pub async fn open(cfg: &RunConfig, deadline: Instant, cancel: &mut watch::Receiver<bool>) -> Result<Live, OpenFailure> {
    let started = Instant::now();
    let launched = tokio::select! {
        r = Engine::launch(&cfg.engine, &cfg.policy, deadline) => Some(r),
        // Dropping the launch future runs BrowserProcess/DataRoot drop cleanup.
        _ = cancelled(cancel) => None,
    };
    let mut engine = match launched {
        None => {
            return Err(OpenFailure {
                error: ErrorBody::new(ErrorCode::Cancelled, "The request was cancelled while the browser was starting.").phase("launch"),
                cleanup: Some(Cleanup {
                    remaining: crate::engine::process::own_children().len(),
                    data_removed: true,
                    ..Default::default()
                }),
                launch_ms: ms(started.elapsed()),
            });
        }
        Some(Err((e, cleanup))) => return Err(OpenFailure { error: engine_error_body(e), cleanup, launch_ms: ms(started.elapsed()) }),
        Some(Ok(e)) => e,
    };
    let events = engine.take_events().expect("fresh engine has its event stream");
    let attach_deadline = deadline.min(Instant::now() + crate::limits::LAUNCH_BUDGET);
    let transfers = match crate::browser::files::Transfers::new(cfg.grants.clone(), engine.data_path(), engine.conn.clone()) {
        Ok(t) => t,
        Err(e) => {
            let cleanup = engine.close().await;
            return Err(OpenFailure {
                error: ErrorBody::new(ErrorCode::Internal, format!("The session's transfer folder could not be made: {e}."))
                    .phase("launch"),
                cleanup: Some(cleanup),
                launch_ms: ms(started.elapsed()),
            });
        }
    };
    let tabs = match Tabs::start(engine.conn.clone(), events, cfg.policy.clone(), cfg.experiments, transfers, attach_deadline).await {
        Ok(t) => t,
        Err(e) => {
            let mut body = e.phase("launch").into_body();
            if body.code == ErrorCode::EngineIncompatible {
                body.detail = Some(json!({"compatibility": engine.assessment.to_value()}));
            }
            let cleanup = engine.close().await;
            return Err(OpenFailure { error: body, cleanup: Some(cleanup), launch_ms: ms(started.elapsed()) });
        }
    };
    // Builds the manifest cannot vouch for must prove every capability first.
    if cfg.always_check || engine.assessment.policy == RunPolicy::AllowAfterChecks {
        let page = tabs.first_page().expect("a started session has its first tab");
        let checks = compat::probe::run(&page, attach_deadline).await;
        engine.assessment.apply_checks(checks, Manifest::embedded());
        if engine.assessment.policy == RunPolicy::Refuse {
            let body = incompatible_body(&engine.assessment).phase("launch");
            drop(page);
            drop(tabs);
            let cleanup = engine.close().await;
            return Err(OpenFailure { error: body, cleanup: Some(cleanup), launch_ms: ms(started.elapsed()) });
        }
    }
    let warning = engine
        .assessment
        .warning_message()
        .map(|m| Warning::new("engine_unverified", m).detail(json!({"compatibility": engine.assessment.to_value()})));
    Ok(Live { engine, tabs, launch_ms: ms(started.elapsed()), warning })
}

impl Live {
    /// Whether the browser has gone away underneath us. A tab that closes or
    /// crashes does not end the session (S4b): the others keep working and
    /// `tab new` can open more.
    pub fn is_lost(&self) -> bool {
        self.engine.browser_exited() || self.engine.conn.is_closed()
    }

    /// Close politely, then make sure. Consumes the session.
    pub async fn close(mut self) -> Cleanup {
        drop(self.tabs);
        self.engine.close().await
    }
}

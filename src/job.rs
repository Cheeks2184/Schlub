//! One-shot job execution: launch a fresh browser, run a straight-line batch,
//! always tear down, and produce exactly one typed outcome.
//!
//! Deadlines: every step runs under `min(step budget, job deadline)`, and the job
//! deadline includes launch. Cancellation (SIGINT/SIGTERM) is observed between and
//! during steps without losing the record of steps already applied. Teardown is
//! bounded by `limits::CLEANUP_GRACE`, so any failure returns within its deadline
//! plus that grace.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use serde_json::{Value, json};
use tokio::sync::watch;
use tokio::time::Instant;

use crate::browser::session::Session;
use crate::browser::{BrowserError, DispatchMark};
use crate::engine::{Engine, EngineError};
use crate::policy::OriginPolicy;
use crate::protocol::outcome::{Cleanup, Effect, ErrorBody, ErrorCode, Outcome, StepRecord, Timings, Warning, combine};
use crate::protocol::request::{Job, ReturnMode, Step, StepKind, View};

/// Operator configuration for one run. Nothing here comes from the job document.
#[derive(Debug, Clone)]
pub struct RunConfig {
    pub engine: Option<PathBuf>,
    pub policy: Arc<OriginPolicy>,
}

/// Extra time past a step deadline before the executor abandons the step future.
/// Internal waits honour the deadline themselves; this only catches a stuck call.
const STEP_SLACK: Duration = Duration::from_millis(250);

fn ms(d: Duration) -> u64 {
    d.as_millis().min(u128::from(u64::MAX)) as u64
}

struct StepOk {
    effect: Effect,
    data: Option<Value>,
    /// The element an `act` step acted on (its ref, role and name).
    target: Option<Value>,
    /// What proved the effect. Kept separate from `target`: for a click with an
    /// expectation the evidence is about the expected element, not the button.
    evidence: Option<Value>,
    warnings: Vec<Warning>,
}

async fn run_step(session: &Session, step: &Step, mark: &DispatchMark, deadline: Instant) -> Result<StepOk, BrowserError> {
    match &step.kind {
        StepKind::Navigate(a) => {
            let n = session.navigate(a, mark, deadline).await?;
            Ok(StepOk {
                effect: Effect::Verified,
                data: Some(n.data),
                target: None,
                evidence: Some(json!({"kind": "documentReady"})),
                warnings: Vec::new(),
            })
        }
        StepKind::Observe(a) => {
            let data = match a.view {
                View::Text => session.observe_text(a.max_bytes, deadline).await,
                View::Semantic => session.observe_semantic(a.max_bytes, a.max_nodes, a.include_text, deadline).await,
            }
            .map_err(|e| e.phase("observe"))?;
            Ok(StepOk { effect: Effect::None, data: Some(data), target: None, evidence: None, warnings: Vec::new() })
        }
        StepKind::Act(a) => {
            let r = session.act(a, mark, deadline).await?;
            Ok(StepOk {
                effect: if r.verified { Effect::Verified } else { Effect::Dispatched },
                data: Some(json!({"target": r.target})),
                target: Some(r.target),
                evidence: Some(r.evidence),
                warnings: r.warnings,
            })
        }
        StepKind::Wait(a) => {
            session.wait_predicate(&a.until, deadline).await.map_err(|e| e.phase("wait"))?;
            Ok(StepOk {
                effect: Effect::None,
                data: None,
                target: None,
                evidence: Some(json!({"kind": "condition", "met": true})),
                warnings: Vec::new(),
            })
        }
    }
}

/// Effect of a failed step, from what crossed the dispatch boundary.
fn failed_effect(step: &Step, err: &BrowserError, dispatched: bool) -> Effect {
    if !dispatched {
        return Effect::None;
    }
    match (&step.kind, err.code) {
        // The navigation request was sent and its fate is known (blocked or failed).
        (StepKind::Navigate(_), ErrorCode::Denied | ErrorCode::NavigationFailed) => Effect::Dispatched,
        _ => Effect::Unknown,
    }
}

fn engine_error_body(e: EngineError) -> ErrorBody {
    let (code, msg) = match e {
        EngineError::Missing(m) => (ErrorCode::EngineMissing, m),
        EngineError::Incompatible(m) => (ErrorCode::EngineIncompatible, m),
        EngineError::SandboxUnavailable(m) => (ErrorCode::SandboxUnavailable, m),
        EngineError::LaunchFailed(m) => (ErrorCode::Internal, m),
        EngineError::Deadline => (ErrorCode::Deadline, "The browser did not start before the job's deadline.".to_string()),
    };
    ErrorBody::new(code, msg).phase("launch")
}

/// Resolves only on an actual cancellation request. If the sender is gone, nobody
/// can cancel any more, so this never resolves (rather than cancelling spuriously).
async fn cancelled(cancel: &mut watch::Receiver<bool>) {
    if cancel.wait_for(|c| *c).await.is_err() {
        std::future::pending::<()>().await;
    }
}

pub async fn run_job(job: Job, cfg: &RunConfig, mut cancel: watch::Receiver<bool>, started: Instant) -> Outcome {
    let job_deadline = started + job.timeout;
    let id = Some(job.id.clone());
    let mut timings = Timings::default();

    // ---- launch -----------------------------------------------------------------
    let launch_started = Instant::now();
    let launched = tokio::select! {
        r = Engine::launch(cfg.engine.as_deref(), &cfg.policy, job_deadline) => Some(r),
        // Dropping the launch future runs BrowserProcess/DataRoot drop cleanup.
        _ = cancelled(&mut cancel) => None,
    };
    timings.launch_ms = ms(launch_started.elapsed());
    let mut engine = match launched {
        None => {
            let mut o = Outcome::failure(
                id,
                ErrorBody::new(ErrorCode::Cancelled, "The job was cancelled while the browser was starting.").phase("launch"),
                ms(started.elapsed()),
            );
            o.timings = Some(timings);
            o.cleanup = Some(Cleanup { remaining: crate::engine::process::own_children().len(), data_removed: true, ..Default::default() });
            return o;
        }
        Some(Err((e, cleanup))) => {
            let mut o = Outcome::failure(id, engine_error_body(e), ms(started.elapsed()));
            o.timings = Some(timings);
            o.cleanup = cleanup;
            return o;
        }
        Some(Ok(e)) => e,
    };

    let events = engine.take_events().expect("fresh engine has its event stream");
    let session = match Session::attach(
        engine.conn.clone(),
        events,
        cfg.policy.clone(),
        job_deadline.min(Instant::now() + crate::limits::LAUNCH_BUDGET),
    )
    .await
    {
        Ok(s) => s,
        Err(e) => {
            let close_started = Instant::now();
            let cleanup = engine.close().await;
            timings.close_ms = ms(close_started.elapsed());
            let mut o = Outcome::failure(id, e.phase("launch").into_body(), ms(started.elapsed()));
            o.timings = Some(timings);
            o.cleanup = Some(cleanup);
            return o;
        }
    };
    timings.launch_ms = ms(launch_started.elapsed());

    // ---- steps ------------------------------------------------------------------
    let steps_started = Instant::now();
    let mut records = Vec::with_capacity(job.steps.len());
    let mut effects = Vec::with_capacity(job.steps.len());
    let mut warnings = Vec::new();
    let mut failure: Option<ErrorBody> = None;
    let mut last_data: Option<Value> = None;
    for (index, step) in job.steps.iter().enumerate() {
        let step_started = Instant::now();
        let deadline = (step_started + step.timeout.unwrap_or_else(|| step.default_timeout())).min(job_deadline);
        let mark = DispatchMark::default();
        let outcome = tokio::select! {
            r = tokio::time::timeout_at(deadline + STEP_SLACK, run_step(&session, step, &mark, deadline)) => match r {
                Ok(r) => r,
                Err(_) => Err(BrowserError::deadline("The step did not finish in time.").phase("step")),
            },
            _ = cancelled(&mut cancel) => Err(BrowserError::new(ErrorCode::Cancelled, "The job was cancelled.").phase("step")),
        };
        session.release_objects(Instant::now() + Duration::from_millis(200)).await;
        let elapsed_ms = ms(step_started.elapsed());
        match outcome {
            Ok(ok) => {
                effects.push(ok.effect);
                warnings.extend(ok.warnings);
                last_data = ok.data;
                records.push(StepRecord {
                    index,
                    op: step.op_name(),
                    ok: true,
                    effect: ok.effect,
                    elapsed_ms,
                    target: ok.target,
                    evidence: ok.evidence,
                    error: None,
                });
            }
            Err(mut e) => {
                let effect = failed_effect(step, &e, mark.dispatched());
                // A deadline after something was sent is an uncertain outcome, not a
                // plain timeout: say so explicitly.
                if effect == Effect::Unknown && e.code == ErrorCode::Deadline {
                    e = BrowserError::new(
                        ErrorCode::OutcomeUnknown,
                        "The action was sent but did not finish before the deadline. Check the site before trying again.",
                    )
                    .phase(e.phase.unwrap_or("verify"));
                }
                let mut body = e.into_body();
                body.step = Some(index);
                effects.push(effect);
                records.push(StepRecord {
                    index,
                    op: step.op_name(),
                    ok: false,
                    effect,
                    elapsed_ms,
                    target: None,
                    evidence: None,
                    error: Some(body.clone()),
                });
                failure = Some(body);
                break;
            }
        }
    }
    timings.steps_ms = ms(steps_started.elapsed());

    // Requests the page made to sites outside the grant were refused before they
    // left the browser. Report them once for the whole job, after the last step, so
    // a late subresource is never missed. Origins only; no paths or queries.
    let denials = session.denials();
    if denials.count > 0 {
        warnings.push(Warning {
            code: "blocked_requests",
            message: format!("{} request(s) to sites outside the allowed list were blocked.", denials.count),
            detail: Some(json!({"count": denials.count, "origins": denials.origins, "source": "untrusted_page"})),
        });
    }

    // ---- teardown (always) --------------------------------------------------------
    drop(session);
    let close_started = Instant::now();
    let cleanup = engine.close().await;
    timings.close_ms = ms(close_started.elapsed());
    if cleanup.remaining > 0 || !cleanup.data_removed {
        warnings.push(Warning {
            code: "cleanup_incomplete",
            message: "Some browser processes or temporary files could not be removed.".into(),
            detail: Some(json!({"remaining": cleanup.remaining, "dataRemoved": cleanup.data_removed})),
        });
    }

    let ok = failure.is_none();
    let effect = combine(&effects, !ok);
    let mut data = json!({"steps": records});
    if ok
        && job.return_mode == ReturnMode::Last
        && let Some(d) = last_data
    {
        data["last"] = d;
    }
    Outcome {
        v: 1,
        id,
        ok,
        effect,
        elapsed_ms: ms(started.elapsed()),
        data: Some(data),
        error: failure,
        warnings,
        timings: Some(timings),
        cleanup: Some(cleanup),
    }
}

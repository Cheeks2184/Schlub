//! Step execution on an attached page: single operations and straight-line
//! batches. Shared by every lifetime (one-shot and persistent) so the action
//! semantics, deadlines and effect accounting are identical across adapters.
//!
//! Deadlines: every step runs under `min(step budget, request deadline)`.
//! Cancellation is observed between and during steps without losing the record of
//! steps already applied. A step interrupted after its dispatch boundary reports an
//! uncertain effect, never "nothing happened".

use std::time::Duration;

use serde_json::{Value, json};
use tokio::sync::watch;
use tokio::time::Instant;

use crate::browser::session::Session;
use crate::browser::{BrowserError, DispatchMark};
use crate::protocol::outcome::{Effect, ErrorBody, ErrorCode, StepRecord, Warning, combine};
use crate::protocol::request::{ReturnMode, Step, StepKind, View};

/// Extra time past a step deadline before the executor abandons the step future.
/// Internal waits honour the deadline themselves; this only catches a stuck call.
const STEP_SLACK: Duration = Duration::from_millis(250);

pub fn ms(d: Duration) -> u64 {
    d.as_millis().min(u128::from(u64::MAX)) as u64
}

/// A successful step.
#[derive(Debug, Clone)]
pub struct StepOk {
    pub effect: Effect,
    pub data: Option<Value>,
    /// The element an `act` step acted on (its ref, role and name).
    pub target: Option<Value>,
    /// What proved the effect. Kept separate from `target`: for a click with an
    /// expectation the evidence is about the expected element, not the button.
    pub evidence: Option<Value>,
    pub warnings: Vec<Warning>,
}

/// A failed step with its honest effect.
#[derive(Debug, Clone)]
pub struct StepFail {
    pub effect: Effect,
    pub error: ErrorBody,
}

async fn run_kind(session: &Session, kind: &StepKind, mark: &DispatchMark, deadline: Instant) -> Result<StepOk, BrowserError> {
    match kind {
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
fn failed_effect(kind: &StepKind, err: &BrowserError, dispatched: bool) -> Effect {
    if !dispatched {
        return Effect::None;
    }
    match (kind, err.code) {
        // The navigation request was sent and its fate is known (blocked or failed).
        (StepKind::Navigate(_), ErrorCode::Denied | ErrorCode::NavigationFailed) => Effect::Dispatched,
        _ => Effect::Unknown,
    }
}

/// Resolves only on an actual cancellation request. If the sender is gone, nobody
/// can cancel any more, so this never resolves (rather than cancelling spuriously).
pub async fn cancelled(cancel: &mut watch::Receiver<bool>) {
    if cancel.wait_for(|c| *c).await.is_err() {
        std::future::pending::<()>().await;
    }
}

/// Run one step to completion, deadline or cancellation.
pub async fn run_step(
    session: &Session,
    kind: &StepKind,
    budget: Duration,
    request_deadline: Instant,
    cancel: &mut watch::Receiver<bool>,
) -> Result<StepOk, StepFail> {
    let deadline = (Instant::now() + budget).min(request_deadline);
    let mark = DispatchMark::default();
    let result = tokio::select! {
        r = tokio::time::timeout_at(deadline + STEP_SLACK, run_kind(session, kind, &mark, deadline)) => match r {
            Ok(r) => r,
            Err(_) => Err(BrowserError::deadline("The step did not finish in time.").phase("step")),
        },
        _ = cancelled(cancel) => Err(BrowserError::new(ErrorCode::Cancelled, "The request was cancelled.").phase("step")),
    };
    session.release_objects(Instant::now() + Duration::from_millis(200)).await;
    result.map_err(|mut e| {
        let effect = failed_effect(kind, &e, mark.dispatched());
        // A deadline after something was sent is an uncertain outcome, not a plain
        // timeout: say so explicitly.
        if effect == Effect::Unknown && e.code == ErrorCode::Deadline {
            e = BrowserError::new(
                ErrorCode::OutcomeUnknown,
                "The action was sent but did not finish before the deadline. Check the site before trying again.",
            )
            .phase(e.phase.unwrap_or("verify"));
        }
        StepFail { effect, error: e.into_body() }
    })
}

/// Result of a batch on one session.
#[derive(Debug, Clone)]
pub struct BatchRun {
    pub ok: bool,
    pub effect: Effect,
    pub data: Value,
    pub error: Option<ErrorBody>,
    pub warnings: Vec<Warning>,
    pub steps_ms: u64,
}

/// Run a straight-line batch. Stops at the first failure; never re-runs a step.
pub async fn run_batch(
    session: &Session,
    steps: &[Step],
    return_mode: ReturnMode,
    deadline: Instant,
    cancel: &mut watch::Receiver<bool>,
) -> BatchRun {
    let started = Instant::now();
    let mut records = Vec::with_capacity(steps.len());
    let mut effects = Vec::with_capacity(steps.len());
    let mut warnings = Vec::new();
    let mut failure: Option<ErrorBody> = None;
    let mut last_data: Option<Value> = None;
    for (index, step) in steps.iter().enumerate() {
        let step_started = Instant::now();
        let budget = step.timeout.unwrap_or_else(|| step.default_timeout());
        let r = run_step(session, &step.kind, budget, deadline, cancel).await;
        let elapsed_ms = ms(step_started.elapsed());
        match r {
            Ok(ok) => {
                effects.push(ok.effect);
                warnings.extend(ok.warnings);
                last_data = ok.data;
                records.push(StepRecord {
                    index,
                    op: step.op_name().into(),
                    ok: true,
                    effect: ok.effect,
                    elapsed_ms,
                    target: ok.target,
                    evidence: ok.evidence,
                    error: None,
                });
            }
            Err(f) => {
                let mut body = f.error;
                body.step = Some(index);
                effects.push(f.effect);
                records.push(StepRecord {
                    index,
                    op: step.op_name().into(),
                    ok: false,
                    effect: f.effect,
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
    let ok = failure.is_none();
    let mut data = json!({"steps": records});
    if ok
        && return_mode == ReturnMode::Last
        && let Some(d) = last_data
    {
        data["last"] = d;
    }
    BatchRun { ok, effect: combine(&effects, !ok), data, error: failure, warnings, steps_ms: ms(started.elapsed()) }
}

/// Warning for requests the page made to origins outside the grant. Origins only;
/// no paths or queries. Reported per request so late subresources are not missed.
pub fn blocked_warning(count: u64, origins: &[String]) -> Option<Warning> {
    (count > 0).then(|| {
        Warning::new("blocked_requests", format!("{count} request(s) to sites outside the allowed list were blocked."))
            .detail(json!({"count": count, "origins": origins, "source": "untrusted_page"}))
    })
}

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

use crate::browser::predicate::Tri;
use crate::browser::session::Session;
use crate::browser::{BrowserError, DispatchMark};
use crate::protocol::outcome::{Effect, ErrorBody, ErrorCode, StepRecord, Warning, combine};
use crate::protocol::request::{Predicate, ReturnMode, Step, StepKind};

/// Extra time past a step deadline before the executor abandons the step future.
/// Internal waits honour the deadline themselves; this only catches a stuck call.
pub(crate) const STEP_SLACK: Duration = Duration::from_millis(250);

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
    let plain = |data: Value| StepOk { effect: Effect::None, data: Some(data), target: None, evidence: None, warnings: Vec::new() };
    // Every step reads or acts on the page, so input an earlier answer did not
    // wait for is settled first (free when the page has been quiet since).
    session.settle_owed(deadline).await;
    match kind {
        StepKind::Navigate(a) => {
            let n = session.navigate(a, mark, deadline).await?;
            // A load is verified by its document becoming ready; `stop` only
            // asks the browser to stop, and there is nothing to verify.
            // A response that became a download (S4c) loaded no document.
            let stop = a.kind == crate::protocol::request::NavKind::Stop || n.download;
            Ok(StepOk {
                effect: if stop { Effect::Dispatched } else { Effect::Verified },
                data: Some(n.data),
                target: None,
                evidence: if n.download { Some(json!({"kind": "download"})) } else { (!stop).then(|| json!({"kind": "documentReady"})) },
                warnings: Vec::new(),
            })
        }
        StepKind::Observe(a) => Ok(plain(session.observe(a, deadline).await.map_err(|e| e.phase("observe"))?)),
        StepKind::Act(a) => {
            let r = session.act(a, mark, deadline).await?;
            let effect = match (r.dispatched, r.verified) {
                // Already in the requested state: nothing was sent.
                (false, _) => Effect::None,
                (true, true) => Effect::Verified,
                (true, false) => Effect::Dispatched,
            };
            Ok(StepOk { effect, data: Some(r.data), target: r.target, evidence: Some(r.evidence), warnings: r.warnings })
        }
        StepKind::Wait(a) => {
            let met = session.wait_for(&a.until, a.stable, deadline).await.map_err(|e| e.phase("wait"))?;
            let mut evidence = json!({"kind": "condition", "met": true});
            if let Some(obj) = met.as_object() {
                for (k, v) in obj {
                    evidence[k] = v.clone();
                }
            }
            Ok(StepOk { effect: Effect::None, data: None, target: None, evidence: Some(evidence), warnings: Vec::new() })
        }
        StepKind::Extract(a) => Ok(plain(session.extract(a, deadline).await.map_err(|e| e.phase("extract"))?)),
        StepKind::Events(a) => Ok(plain(session.events(a, deadline).await.map_err(|e| e.phase("events"))?)),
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
        // The navigation was sent and the page's leave-page dialog holds it:
        // accepting lets it go ahead, dismissing cancels it.
        (StepKind::Navigate(_), ErrorCode::DialogPending) => Effect::Dispatched,
        // Input was sent and its page opened a dialog: sent, not verified.
        (StepKind::Act(_), ErrorCode::DialogPending) => Effect::Dispatched,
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
        // A dialog that interrupted the step is named, so it can be answered
        // in one call (the interruption itself only knows that one opened).
        if e.code == ErrorCode::DialogPending
            && e.detail.is_none()
            && let Some(d) = session.state.with(|s| s.dialog.clone())
        {
            let phase = e.phase;
            e = d.pending_error();
            e.phase = phase;
        }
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
        let record = |ok: bool, effect: Effect| StepRecord {
            index,
            op: step.op_name().into(),
            ok,
            effect,
            elapsed_ms: 0,
            target: None,
            evidence: None,
            error: None,
            skipped: false,
            data: None,
        };
        // `when`: evaluated at the step boundary, against the page as it is now.
        // False skips the step; unknown stops the batch (it would be a guess).
        if let Some(cond) = &step.when {
            match decide(session, cond, deadline, cancel).await {
                Ok(true) => {}
                Ok(false) => {
                    let mut rec = record(true, Effect::None);
                    rec.skipped = true;
                    rec.evidence = Some(json!({"kind": "when", "condition": cond.kind_name(), "result": false}));
                    rec.elapsed_ms = ms(step_started.elapsed());
                    effects.push(Effect::None);
                    records.push(rec);
                    continue;
                }
                Err(mut body) => {
                    body.step = Some(index);
                    in_a_batch(&mut body, &steps[..index], &effects);
                    let mut rec = record(false, Effect::None);
                    rec.error = Some(body.clone());
                    rec.elapsed_ms = ms(step_started.elapsed());
                    effects.push(Effect::None);
                    records.push(rec);
                    failure = Some(body);
                    break;
                }
            }
        }
        let budget = step.timeout.unwrap_or_else(|| step.default_timeout());
        let r = run_step(session, &step.kind, budget, deadline, cancel).await;
        let elapsed_ms = ms(step_started.elapsed());
        match r {
            Ok(ok) => {
                effects.push(ok.effect);
                warnings.extend(ok.warnings);
                let mut rec = record(true, ok.effect);
                rec.elapsed_ms = elapsed_ms;
                rec.target = ok.target;
                rec.evidence = ok.evidence;
                if return_mode == ReturnMode::All {
                    rec.data = ok.data.clone();
                }
                last_data = ok.data;
                records.push(rec);
            }
            Err(f) => {
                let mut body = f.error;
                body.step = Some(index);
                in_a_batch(&mut body, &steps[..index], &effects);
                effects.push(f.effect);
                let mut rec = record(false, f.effect);
                rec.elapsed_ms = elapsed_ms;
                rec.error = Some(body.clone());
                records.push(rec);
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

/// A failed step's message, as the message of its batch. "Nothing was sent" is
/// true of the step only: when an earlier step sent input, a caller that read
/// it as the whole batch's and sent the batch again would repeat that input
/// (PR review). `before` and `effects` are the earlier steps and their effects.
/// An earlier navigation alone is safe to repeat and is not mentioned.
fn in_a_batch(body: &mut ErrorBody, before: &[Step], effects: &[Effect]) {
    body.message = body.message.replace("Nothing was sent", "This step sent nothing");
    if before.iter().zip(effects).any(|(s, e)| matches!(s.kind, StepKind::Act(_)) && *e != Effect::None) {
        body.message = format!("Earlier steps of this batch already acted on the page: do not send them again. {}", body.message);
    }
}

/// Decide a step's `when` condition: true, false, or a failure body (unknown,
/// cancelled, or the page could not be read).
async fn decide(session: &Session, cond: &Predicate, deadline: Instant, cancel: &mut watch::Receiver<bool>) -> Result<bool, ErrorBody> {
    let check_deadline = (Instant::now() + crate::limits::DEFAULT_STEP_TIMEOUT).min(deadline);
    let r = tokio::select! {
        // An earlier step's unsettled input is settled first: `when` decides
        // against the page after its reactions, not halfway through them.
        r = async { session.settle_owed(check_deadline).await; session.eval(cond, check_deadline).await } => r,
        _ = cancelled(cancel) => return Err(BrowserError::new(ErrorCode::Cancelled, "The request was cancelled.").phase("when").into_body()),
    };
    match r {
        Ok(Tri::True) => Ok(true),
        Ok(Tri::False) => Ok(false),
        Ok(Tri::Unknown(why) | Tri::Never(_, why)) => Err(BrowserError::new(
            ErrorCode::NotActionable,
            format!("The step's `when` condition could not be decided, so the batch stopped here: {why}"),
        )
        .phase("when")
        .into_body()),
        // The condition was read, not the step: the refusal of that read ("this
        // page is too large to read whole") says nothing about the step, so
        // the message does (the same misreading as for an `expect`, `act.rs`).
        Err(mut e) => {
            e.message = format!("This step did not run: its `when` condition could not be checked. {}", e.message);
            let mut detail = e.detail.take().filter(Value::is_object).unwrap_or_else(|| json!({}));
            detail["in"] = json!("when");
            e.detail = Some(detail);
            Err(e.phase("when").into_body())
        }
    }
}

/// Warning for requests the page made to origins outside the grant. Origins only;
/// no paths or queries. Reported per request so late subresources are not missed.
pub fn blocked_warning(count: u64, origins: &[String]) -> Option<Warning> {
    (count > 0).then(|| {
        Warning::new("blocked_requests", format!("{count} request(s) to sites outside the allowed list were blocked."))
            .detail(json!({"count": count, "origins": origins, "source": "untrusted_page"}))
    })
}

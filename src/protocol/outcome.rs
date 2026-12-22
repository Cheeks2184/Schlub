//! Result types: one typed outcome per job, even when an action failed.
//!
//! `effect` is the controller's honest account of side effects:
//!
//! * `none`       – nothing that could change page or server state was sent;
//! * `dispatched` – input or a request was sent, but no requested evidence proves its outcome;
//! * `verified`   – dispatched, and the requested evidence was observed afterwards;
//! * `partial`    – a batch applied some effects before failing on a step that sent nothing;
//! * `unknown`    – something was sent and the outcome cannot be known (lost
//!   browser, deadline or cancellation after dispatch). Never retry blindly.

use serde::Serialize;
use serde_json::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Effect {
    None,
    Dispatched,
    Verified,
    Partial,
    Unknown,
}

/// Closed error taxonomy (docs/interface.md, plus the S1 additions
/// `not_actionable` and `navigation_failed`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ErrorCode {
    InvalidRequest,
    Unsupported,
    BudgetExceeded,
    StaleRef,
    Ambiguous,
    NotFound,
    Occluded,
    NotActionable,
    Deadline,
    Cancelled,
    DialogPending,
    HumanRequired,
    Denied,
    NavigationFailed,
    SessionLost,
    OutcomeUnknown,
    EngineMissing,
    SandboxUnavailable,
    EngineIncompatible,
    Internal,
}

impl ErrorCode {
    /// Suggested next step for the caller (`error.next`).
    pub fn next(self) -> &'static str {
        match self {
            ErrorCode::InvalidRequest | ErrorCode::Unsupported => "read_schema",
            ErrorCode::BudgetExceeded => "narrow_request",
            ErrorCode::StaleRef | ErrorCode::Ambiguous | ErrorCode::NotFound | ErrorCode::Occluded | ErrorCode::NotActionable => "observe",
            ErrorCode::Deadline | ErrorCode::Cancelled => "check_state",
            ErrorCode::DialogPending | ErrorCode::HumanRequired | ErrorCode::Denied => "stop",
            ErrorCode::NavigationFailed => "check_site",
            ErrorCode::SessionLost | ErrorCode::OutcomeUnknown => "inspect_receipt",
            ErrorCode::EngineMissing | ErrorCode::SandboxUnavailable | ErrorCode::EngineIncompatible => "fix_environment",
            ErrorCode::Internal => "report",
        }
    }

    /// Whether repeating the same request could reasonably succeed *without* risk of
    /// a duplicate effect. Uncertain effects are never retryable.
    pub fn retryable(self) -> bool {
        matches!(self, ErrorCode::NavigationFailed)
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ErrorBody {
    pub code: ErrorCode,
    /// Where it failed: validate, launch, navigate, resolve, actionability, dispatch, verify, observe, close.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub phase: Option<&'static str>,
    pub retryable: bool,
    pub next: &'static str,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub step: Option<usize>,
    /// Bounded list of competing matches for `ambiguous`.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub candidates: Vec<Value>,
}

impl ErrorBody {
    pub fn new(code: ErrorCode, message: impl Into<String>) -> Self {
        ErrorBody {
            code,
            phase: None,
            retryable: code.retryable(),
            next: code.next(),
            message: message.into(),
            step: None,
            candidates: Vec::new(),
        }
    }

    pub fn phase(mut self, phase: &'static str) -> Self {
        self.phase = Some(phase);
        self
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Warning {
    pub code: &'static str,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail: Option<Value>,
}

/// Per-step record inside a batch result.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StepRecord {
    pub index: usize,
    pub op: &'static str,
    pub ok: bool,
    pub effect: Effect,
    pub elapsed_ms: u64,
    /// For `act`: the element acted on (`ref`, `role`, `name`; page-derived).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub evidence: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<ErrorBody>,
}

/// Phase timings for one disposable job, in milliseconds (monotonic clock).
#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Timings {
    /// Process spawn to an attached, sandbox-verified blank page.
    pub launch_ms: u64,
    /// All steps.
    pub steps_ms: u64,
    /// Browser close, process reaping and data removal.
    pub close_ms: u64,
}

/// What cleanup did and observed. Present whenever a browser was started.
#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Cleanup {
    /// The browser left on its own after a close request.
    pub graceful: bool,
    /// Processes that had to be killed.
    pub killed: usize,
    /// Owned processes still present after cleanup (must be 0).
    pub remaining: usize,
    pub data_removed: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Outcome {
    pub v: u32,
    /// Echo of the request ID, or null if it could not be recovered.
    pub id: Option<String>,
    pub ok: bool,
    pub effect: Effect,
    pub elapsed_ms: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<ErrorBody>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub warnings: Vec<Warning>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub timings: Option<Timings>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cleanup: Option<Cleanup>,
}

impl Outcome {
    pub fn failure(id: Option<String>, error: ErrorBody, elapsed_ms: u64) -> Self {
        Outcome {
            v: 1,
            id,
            ok: false,
            effect: Effect::None,
            elapsed_ms,
            data: None,
            error: Some(error),
            warnings: Vec::new(),
            timings: None,
            cleanup: None,
        }
    }

    /// CLI exit status (docs/interface.md, adapter conformance). An uncertain effect
    /// always wins, because it is the one the caller must not get wrong.
    pub fn exit_code(&self) -> i32 {
        if self.ok {
            return 0;
        }
        if self.effect == Effect::Unknown {
            return 5;
        }
        match self.error.as_ref().map(|e| e.code) {
            Some(ErrorCode::InvalidRequest | ErrorCode::Unsupported | ErrorCode::BudgetExceeded) => 2,
            Some(ErrorCode::Denied | ErrorCode::HumanRequired | ErrorCode::DialogPending) => 3,
            Some(
                ErrorCode::SessionLost
                | ErrorCode::EngineMissing
                | ErrorCode::SandboxUnavailable
                | ErrorCode::EngineIncompatible
                | ErrorCode::NavigationFailed,
            ) => 4,
            Some(ErrorCode::Deadline | ErrorCode::Cancelled | ErrorCode::OutcomeUnknown) => 5,
            _ => 1,
        }
    }
}

/// Combine step effects into the batch effect.
///
/// * success: `verified` if every effectful step verified, `dispatched` if any only
///   dispatched, `none` if nothing was sent;
/// * failure: `unknown` if the failing step's effect is unknown, otherwise `partial`
///   when earlier steps (or the failing one) sent something, else `none`.
pub fn combine(effects: &[Effect], failed: bool) -> Effect {
    let sent: Vec<Effect> = effects.iter().copied().filter(|e| *e != Effect::None).collect();
    if failed {
        if effects.last() == Some(&Effect::Unknown) || sent.contains(&Effect::Unknown) {
            return Effect::Unknown;
        }
        return if sent.is_empty() { Effect::None } else { Effect::Partial };
    }
    if sent.is_empty() {
        Effect::None
    } else if sent.iter().all(|e| *e == Effect::Verified) {
        Effect::Verified
    } else {
        Effect::Dispatched
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn combine_effects() {
        use Effect::*;
        assert_eq!(combine(&[Verified, Verified, None], false), Verified);
        assert_eq!(combine(&[Verified, Dispatched], false), Dispatched);
        assert_eq!(combine(&[None, None], false), None);
        assert_eq!(combine(&[None], true), None);
        assert_eq!(combine(&[Verified, None], true), Partial);
        assert_eq!(combine(&[Verified, Unknown], true), Unknown);
        assert_eq!(combine(&[Verified, Dispatched], true), Partial);
    }

    #[test]
    fn exit_codes_prioritize_uncertainty() {
        let mut o = Outcome::failure(None, ErrorBody::new(ErrorCode::SessionLost, "x"), 1);
        assert_eq!(o.exit_code(), 4);
        o.effect = Effect::Unknown;
        assert_eq!(o.exit_code(), 5);
        let o = Outcome::failure(None, ErrorBody::new(ErrorCode::InvalidRequest, "x"), 1);
        assert_eq!(o.exit_code(), 2);
        let o = Outcome::failure(None, ErrorBody::new(ErrorCode::Denied, "x"), 1);
        assert_eq!(o.exit_code(), 3);
        let o = Outcome::failure(None, ErrorBody::new(ErrorCode::Ambiguous, "x"), 1);
        assert_eq!(o.exit_code(), 1);
    }

    #[test]
    fn serializes_with_interface_field_names() {
        let o = Outcome::failure(Some("a".into()), ErrorBody::new(ErrorCode::OutcomeUnknown, "m").phase("verify"), 7);
        let v = serde_json::to_value(&o).unwrap();
        assert_eq!(v["elapsedMs"], 7);
        assert_eq!(v["error"]["code"], "outcome_unknown");
        assert_eq!(v["error"]["next"], "inspect_receipt");
        assert_eq!(v["effect"], "none");
        assert!(v.get("warnings").is_none());
    }
}

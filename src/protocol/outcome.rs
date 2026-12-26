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

//!
//! The same types serialize results on the server side and deserialize them in
//! the Rust client. Deserialization is deliberately tolerant in one direction only:
//! an effect this build does not recognize is read as `unknown` (the safe reading),
//! and an unrecognized error code as `unrecognized`, so an older client never
//! mistakes a newer server's result for a clean one.

use std::borrow::Cow;

use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::Value;

/// Shared text that is usually static on the server and owned in the client.
pub type Text = Cow<'static, str>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Effect {
    None,
    Dispatched,
    Verified,
    Partial,
    Unknown,
}

impl Effect {
    pub const ALL: &[Effect] = &[Effect::None, Effect::Dispatched, Effect::Verified, Effect::Partial, Effect::Unknown];

    pub fn as_str(self) -> &'static str {
        match self {
            Effect::None => "none",
            Effect::Dispatched => "dispatched",
            Effect::Verified => "verified",
            Effect::Partial => "partial",
            Effect::Unknown => "unknown",
        }
    }
}

impl Serialize for Effect {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(self.as_str())
    }
}

impl<'de> Deserialize<'de> for Effect {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let s = Cow::<str>::deserialize(d)?;
        // An effect from a newer server that this client does not know is treated
        // as unknown: never assume nothing happened.
        Ok(Effect::ALL.iter().copied().find(|e| e.as_str() == s).unwrap_or(Effect::Unknown))
    }
}

macro_rules! error_codes {
    ($($variant:ident => $name:literal),* $(,)?) => {
        /// Closed error taxonomy (docs/interface.md, plus the S1 additions
        /// `not_actionable` and `navigation_failed`).
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub enum ErrorCode {
            $($variant,)*
            /// Client side only: a code this build does not know.
            Unrecognized,
        }

        impl ErrorCode {
            /// Every code this build can produce, in documentation order.
            pub const ALL: &[ErrorCode] = &[$(ErrorCode::$variant,)*];

            pub fn as_str(self) -> &'static str {
                match self {
                    $(ErrorCode::$variant => $name,)*
                    ErrorCode::Unrecognized => "unrecognized",
                }
            }
        }
    };
}

error_codes! {
    InvalidRequest => "invalid_request",
    Unsupported => "unsupported",
    BudgetExceeded => "budget_exceeded",
    IdConflict => "id_conflict",
    StaleRef => "stale_ref",
    StaleView => "stale_view",
    Ambiguous => "ambiguous",
    NotFound => "not_found",
    Occluded => "occluded",
    NotActionable => "not_actionable",
    Deadline => "deadline",
    Busy => "busy",
    Cancelled => "cancelled",
    DialogPending => "dialog_pending",
    TabClosed => "tab_closed",
    ForegroundRequired => "foreground_required",
    HumanRequired => "human_required",
    TransferFailed => "transfer_failed",
    Denied => "denied",
    NavigationFailed => "navigation_failed",
    SessionLost => "session_lost",
    OutcomeUnknown => "outcome_unknown",
    EngineMissing => "engine_missing",
    SandboxUnavailable => "sandbox_unavailable",
    EngineIncompatible => "engine_incompatible",
    Internal => "internal",
}

impl Serialize for ErrorCode {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(self.as_str())
    }
}

impl<'de> Deserialize<'de> for ErrorCode {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let s = Cow::<str>::deserialize(d)?;
        Ok(ErrorCode::ALL.iter().copied().find(|c| c.as_str() == s).unwrap_or(ErrorCode::Unrecognized))
    }
}

impl ErrorCode {
    /// Suggested next step for the caller (`error.next`).
    pub fn next(self) -> &'static str {
        match self {
            ErrorCode::InvalidRequest | ErrorCode::Unsupported => "read_schema",
            ErrorCode::BudgetExceeded => "narrow_request",
            ErrorCode::IdConflict => "inspect_receipt",
            ErrorCode::Busy => "check_state",
            ErrorCode::StaleRef
            | ErrorCode::StaleView
            | ErrorCode::Ambiguous
            | ErrorCode::NotFound
            | ErrorCode::Occluded
            | ErrorCode::NotActionable => "observe",
            ErrorCode::Deadline | ErrorCode::Cancelled => "check_state",
            ErrorCode::DialogPending => "resolve_dialog",
            ErrorCode::TabClosed => "list_tabs",
            ErrorCode::ForegroundRequired => "focus_tab",
            ErrorCode::TransferFailed => "list_downloads",
            ErrorCode::HumanRequired | ErrorCode::Denied => "stop",
            ErrorCode::NavigationFailed => "check_site",
            ErrorCode::SessionLost | ErrorCode::OutcomeUnknown => "inspect_receipt",
            ErrorCode::EngineMissing | ErrorCode::SandboxUnavailable | ErrorCode::EngineIncompatible => "fix_environment",
            ErrorCode::Internal | ErrorCode::Unrecognized => "report",
        }
    }

    /// Every distinct `next` value an error can carry, in the order of
    /// [`ErrorCode::ALL`] (then `Unrecognized`). The result schema's enum is
    /// built from this, so the two cannot drift (S13 increment 1: the schema
    /// once omitted four values the code returned).
    pub fn next_values() -> Vec<&'static str> {
        let mut out: Vec<&'static str> = Vec::new();
        for c in ErrorCode::ALL.iter().copied().chain([ErrorCode::Unrecognized]) {
            if !out.contains(&c.next()) {
                out.push(c.next());
            }
        }
        out
    }

    /// Whether repeating the same request could reasonably succeed *without* risk of
    /// a duplicate effect. Uncertain effects are never retryable.
    pub fn retryable(self) -> bool {
        matches!(self, ErrorCode::NavigationFailed)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ErrorBody {
    pub code: ErrorCode,
    /// Where it failed: validate, queue, launch, navigate, resolve, actionability, dispatch, verify, observe, close.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub phase: Option<Text>,
    pub retryable: bool,
    pub next: Text,
    pub message: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub step: Option<usize>,
    /// Bounded list of competing matches for `ambiguous`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub candidates: Vec<Value>,
    /// Structured diagnostics, e.g. `{"compatibility": {...}}` for engine problems.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<Value>,
}

impl ErrorBody {
    pub fn new(code: ErrorCode, message: impl Into<String>) -> Self {
        ErrorBody {
            code,
            phase: None,
            retryable: code.retryable(),
            next: Cow::Borrowed(code.next()),
            message: message.into(),
            step: None,
            candidates: Vec::new(),
            detail: None,
        }
    }

    pub fn phase(mut self, phase: &'static str) -> Self {
        self.phase = Some(Cow::Borrowed(phase));
        self
    }

    pub fn detail(mut self, detail: Value) -> Self {
        self.detail = Some(detail);
        self
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Warning {
    pub code: Text,
    pub message: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<Value>,
}

impl Warning {
    pub fn new(code: &'static str, message: impl Into<String>) -> Self {
        Warning { code: Cow::Borrowed(code), message: message.into(), detail: None }
    }

    pub fn detail(mut self, detail: Value) -> Self {
        self.detail = Some(detail);
        self
    }
}

/// Per-step record inside a batch result.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StepRecord {
    pub index: usize,
    pub op: Text,
    pub ok: bool,
    pub effect: Effect,
    pub elapsed_ms: u64,
    /// For `act`: the element acted on (`ref`, `role`, `name`; page-derived).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub evidence: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<ErrorBody>,
    /// The step's `when` condition was false, so it did not run.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub skipped: bool,
    /// The step's data, with `return: "all"`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data: Option<Value>,
}

/// Phase timings for one disposable job, in milliseconds (monotonic clock).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Timings {
    /// Process spawn to an attached, sandbox-verified blank page (0 when this call
    /// reused an open session).
    pub launch_ms: u64,
    /// All steps.
    pub steps_ms: u64,
    /// Browser close, process reaping and data removal.
    pub close_ms: u64,
}

/// What cleanup did and observed. Present whenever a browser was started.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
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

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Outcome {
    pub v: u32,
    /// Echo of the request ID, or null if it could not be recovered.
    pub id: Option<String>,
    pub ok: bool,
    /// Session and tab the operation ran in, when it used the browser.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tab: Option<String>,
    /// Position of this operation in the session's order of execution.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seq: Option<u64>,
    pub effect: Effect,
    /// For single `act` operations: the element acted on (page-derived).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<Value>,
    /// What proved the effect, for single operations.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub evidence: Option<Value>,
    pub elapsed_ms: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<ErrorBody>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub warnings: Vec<Warning>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timings: Option<Timings>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cleanup: Option<Cleanup>,
}

impl Outcome {
    pub fn failure(id: Option<String>, error: ErrorBody, elapsed_ms: u64) -> Self {
        Outcome { error: Some(error), ..Outcome::success(id, Effect::None, None, elapsed_ms) }.failed()
    }

    pub fn success(id: Option<String>, effect: Effect, data: Option<Value>, elapsed_ms: u64) -> Self {
        Outcome {
            v: 1,
            id,
            ok: true,
            session: None,
            tab: None,
            seq: None,
            effect,
            target: None,
            evidence: None,
            elapsed_ms,
            data,
            error: None,
            warnings: Vec::new(),
            timings: None,
            cleanup: None,
        }
    }

    fn failed(mut self) -> Self {
        self.ok = false;
        self
    }

    /// Enforce the inline result cap. Observations are bounded well below it, so
    /// this is a last guard: drop the bulky parts (`data.last`, then `data`) with a
    /// `result_truncated` warning rather than emit an oversized document.
    pub fn bounded(mut self, max: usize) -> Self {
        let size = |o: &Outcome| serde_json::to_vec(o).map(|v| v.len()).unwrap_or(usize::MAX);
        if size(&self) <= max {
            return self;
        }
        // Shed bulk in order of usefulness: per-step data (oldest first), then the
        // final step's data, then everything. Step records themselves (ok, effect,
        // error) are kept as long as possible: they are what recovery needs.
        self.warnings.push(Warning::new("result_truncated", "The result was too large to include in full."));
        let mut k = 0;
        loop {
            let removed = match self.data.as_mut().and_then(|d| d.get_mut("steps")).and_then(Value::as_array_mut) {
                Some(steps) if k < steps.len() => {
                    if let Some(r) = steps[k].as_object_mut() {
                        r.remove("data");
                    }
                    true
                }
                _ => false,
            };
            if !removed {
                break;
            }
            k += 1;
            if size(&self) <= max {
                return self;
            }
        }
        if let Some(m) = self.data.as_mut().and_then(Value::as_object_mut) {
            m.remove("last");
        }
        if size(&self) > max {
            self.data = None;
        }
        self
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
            Some(ErrorCode::InvalidRequest | ErrorCode::Unsupported | ErrorCode::BudgetExceeded | ErrorCode::IdConflict) => 2,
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
    fn results_never_exceed_the_cap() {
        let make = |last: usize, steps: usize| -> Outcome {
            serde_json::from_value(serde_json::json!({
                "v": 1, "id": "a", "ok": true, "effect": "verified", "elapsedMs": 1,
                "data": {
                    "steps": (0..steps).map(|i| serde_json::json!({"index": i, "op": "observe", "ok": true, "effect": "none", "elapsedMs": 0, "evidence": {"kind": "x".repeat(100)}})).collect::<Vec<_>>(),
                    "last": {"view": "text", "text": "x".repeat(last)}
                }
            }))
            .unwrap()
        };
        let cap = 4096;
        let size = |o: &Outcome| serde_json::to_vec(o).unwrap().len();
        // Within the cap: untouched.
        let small = make(100, 2).bounded(cap);
        assert!(small.warnings.is_empty() && small.data.as_ref().unwrap().get("last").is_some());
        // An oversized final observation is dropped first; the step records stay.
        let big_last = make(10_000, 2).bounded(cap);
        assert!(size(&big_last) <= cap);
        assert_eq!(big_last.warnings[0].code, "result_truncated");
        let d = big_last.data.as_ref().unwrap();
        assert!(d.get("last").is_none() && d["steps"].as_array().unwrap().len() == 2);
        // If that is not enough, all data goes; ok and effect are never changed.
        let huge = make(10_000, 100).bounded(cap);
        assert!(size(&huge) <= cap);
        assert!(huge.data.is_none() && huge.ok && huge.effect == Effect::Verified);
    }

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

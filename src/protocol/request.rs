//! Request parsing and validation for the S1 job surface.
//!
//! Parsing is two-phase so that every object is closed and duplicate keys are
//! rejected: each level is deserialized into a `#[derive(Deserialize)]` struct with
//! `deny_unknown_fields` (serde's derive rejects duplicate fields), and nested
//! payloads are kept as raw JSON until their discriminator is known.
//!
//! Inputs that name a capability from the planned interface (docs/interface.md) but
//! not implemented in S1 fail with `unsupported`, never `invalid_request`, so a
//! caller can tell "not yet" from "malformed".

use std::time::Duration;

use serde::Deserialize;
use serde::de::IgnoredAny;
use serde_json::value::RawValue;

use super::outcome::ErrorCode;
use crate::limits;

/// Supported request major versions.
pub const SUPPORTED_VERSIONS: &[u32] = &[1];

/// A validated one-shot job: a straight-line batch on an implicit fresh session.
#[derive(Debug, Clone)]
pub struct Job {
    pub id: String,
    /// Whole-job budget, including browser launch and every step.
    pub timeout: Duration,
    pub return_mode: ReturnMode,
    pub steps: Vec<Step>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReturnMode {
    /// Include the final step's data in full (default).
    Last,
    /// Per-step status only.
    Summary,
}

#[derive(Debug, Clone)]
pub struct Step {
    pub kind: StepKind,
    /// Explicit per-step budget; defaults depend on the operation.
    pub timeout: Option<Duration>,
}

impl Step {
    pub fn op_name(&self) -> &'static str {
        match self.kind {
            StepKind::Navigate(_) => "navigate",
            StepKind::Observe(_) => "observe",
            StepKind::Act(_) => "act",
            StepKind::Wait(_) => "wait",
        }
    }

    pub fn default_timeout(&self) -> Duration {
        match self.kind {
            StepKind::Navigate(_) => limits::DEFAULT_NAVIGATE_TIMEOUT,
            _ => limits::DEFAULT_STEP_TIMEOUT,
        }
    }
}

#[derive(Debug, Clone)]
pub enum StepKind {
    Navigate(NavigateArgs),
    Observe(ObserveArgs),
    Act(ActArgs),
    Wait(WaitArgs),
}

#[derive(Debug, Clone)]
pub struct NavigateArgs {
    pub url: String,
    pub until: Readiness,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Readiness {
    DomContentLoaded,
    Load,
}

impl Readiness {
    /// The Chromium lifecycle event name that satisfies this readiness level.
    pub fn lifecycle_event(self) -> &'static str {
        match self {
            Readiness::DomContentLoaded => "DOMContentLoaded",
            Readiness::Load => "load",
        }
    }
}

#[derive(Debug, Clone)]
pub struct ObserveArgs {
    pub view: View,
    /// For the semantic view: include non-interactive text records too.
    pub include_text: bool,
    pub max_bytes: usize,
    pub max_nodes: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum View {
    Semantic,
    Text,
}

#[derive(Debug, Clone)]
pub struct ActArgs {
    pub action: Action,
    pub target: Selector,
    pub expect: Option<Predicate>,
}

#[derive(Debug, Clone)]
pub enum Action {
    Click,
    Fill { text: String },
}

/// A strict top-frame target. Exactly one form is allowed per selector.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Selector {
    /// A ref issued by an earlier observation in this session (`e<digits>`).
    Ref(String),
    /// Accessibility role, with an optional exact (whitespace-normalized) name.
    Role { role: String, name: Option<String> },
    /// Exact (whitespace-normalized) label text from `<label>`, `aria-labelledby` or `aria-label`.
    Label(String),
}

#[derive(Debug, Clone)]
pub struct Predicate {
    pub kind: PredicateKind,
    pub target: Selector,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PredicateKind {
    Visible,
    Hidden,
}

#[derive(Debug, Clone)]
pub struct WaitArgs {
    pub until: Predicate,
}

/// A request that could not be accepted. `id` is echoed when it was recoverable.
#[derive(Debug, Clone)]
pub struct RequestError {
    pub code: ErrorCode,
    pub message: String,
    pub id: Option<String>,
    pub step: Option<usize>,
}

impl RequestError {
    fn invalid(message: impl Into<String>) -> Self {
        RequestError { code: ErrorCode::InvalidRequest, message: message.into(), id: None, step: None }
    }

    fn unsupported(message: impl Into<String>) -> Self {
        RequestError { code: ErrorCode::Unsupported, message: message.into(), id: None, step: None }
    }

    fn at_step(mut self, step: usize) -> Self {
        self.step = Some(step);
        self
    }
}

// ---------------------------------------------------------------------------
// Wire shapes. Every struct is closed; optional fields that belong to future
// stages are captured as `IgnoredAny` only so they can be reported as unsupported.
// ---------------------------------------------------------------------------

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct WireEnvelope<'a> {
    v: u32,
    id: String,
    op: String,
    #[serde(default)]
    timeout_ms: Option<u64>,
    #[serde(default)]
    session: Option<IgnoredAny>,
    #[serde(default)]
    tab: Option<IgnoredAny>,
    #[serde(default)]
    if_revision: Option<IgnoredAny>,
    #[serde(borrow)]
    args: &'a RawValue,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WireBatch<'a> {
    #[serde(default, rename = "return")]
    return_mode: Option<String>,
    #[serde(borrow)]
    steps: Vec<WireStep<'a>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct WireStep<'a> {
    op: String,
    #[serde(borrow)]
    args: &'a RawValue,
    #[serde(default)]
    timeout_ms: Option<u64>,
    #[serde(default)]
    when: Option<IgnoredAny>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WireNavigate {
    kind: String,
    #[serde(default)]
    url: Option<String>,
    #[serde(default)]
    until: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct WireObserve {
    view: String,
    #[serde(default)]
    interactive: Option<bool>,
    #[serde(default)]
    max_bytes: Option<u64>,
    #[serde(default)]
    max_nodes: Option<u64>,
    #[serde(default)]
    scope: Option<IgnoredAny>,
    #[serde(default)]
    depth: Option<IgnoredAny>,
    #[serde(default)]
    since: Option<IgnoredAny>,
    #[serde(default)]
    cursor: Option<IgnoredAny>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WireAct {
    kind: String,
    #[serde(default)]
    target: Option<WireSelector>,
    #[serde(default)]
    text: Option<String>,
    #[serde(default)]
    expect: Option<WirePredicate>,
    #[serde(default, rename = "return")]
    return_mode: Option<String>,
    #[serde(default)]
    since: Option<IgnoredAny>,
    #[serde(default)]
    button: Option<IgnoredAny>,
    #[serde(default)]
    modifiers: Option<IgnoredAny>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WireSelector {
    #[serde(default, rename = "ref")]
    reference: Option<String>,
    #[serde(default)]
    role: Option<String>,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    label: Option<String>,
    #[serde(default)]
    text: Option<IgnoredAny>,
    #[serde(default)]
    css: Option<IgnoredAny>,
    #[serde(default)]
    frame: Option<IgnoredAny>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WirePredicate {
    kind: String,
    #[serde(default)]
    target: Option<WireSelector>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct WireWait {
    until: WirePredicate,
    #[serde(default)]
    stable_ms: Option<IgnoredAny>,
}

/// Operations from the planned registry that S1 does not offer as a one-shot job.
const PLANNED_OPS: &[&str] = &[
    "describe", "session", "tab", "navigate", "observe", "act", "wait", "extract", "events", "dialog", "file", "capture", "inspect",
    "record", "artifact", "human", "request",
];
const PLANNED_STEP_OPS: &[&str] = &["extract"];
const PLANNED_NAV_KINDS: &[&str] = &["back", "forward", "reload", "stop"];
const PLANNED_VIEWS: &[&str] = &["structure", "delta"];
const PLANNED_ACT_KINDS: &[&str] =
    &["doubleClick", "hover", "focus", "tap", "type", "clear", "check", "select", "key", "pointer", "scroll", "drag"];
const PLANNED_PREDICATES: &[&str] = &[
    "enabled",
    "checked",
    "textEquals",
    "count",
    "urlMatches",
    "documentReady",
    "newTab",
    "dialog",
    "downloadComplete",
    "changedSince",
    "all",
    "any",
];

/// Collapse runs of Unicode whitespace to one space and trim the ends.
pub fn normalize_ws(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn valid_id(id: &str) -> bool {
    (1..=64).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
}

/// Best-effort recovery of a well-formed `id` for echoing in an error result.
fn recover_id(input: &[u8]) -> Option<String> {
    #[derive(Deserialize)]
    struct OnlyId {
        id: String,
    }
    serde_json::from_slice::<OnlyId>(input).ok().map(|o| o.id).filter(|id| valid_id(id))
}

fn serde_message(e: &serde_json::Error) -> String {
    // serde's messages are about the caller's own input; they never contain page data.
    format!("The request is not valid JSON for this operation: {e}")
}

/// Parse and validate a complete job document.
pub fn parse_job(input: &[u8]) -> Result<Job, RequestError> {
    if input.len() > limits::MAX_REQUEST_BYTES {
        return Err(RequestError {
            code: ErrorCode::BudgetExceeded,
            message: format!("The request is larger than {} bytes.", limits::MAX_REQUEST_BYTES),
            id: None,
            step: None,
        });
    }
    let with_id = |mut e: RequestError| {
        e.id = recover_id(input);
        e
    };
    let env: WireEnvelope<'_> = serde_json::from_slice(input).map_err(|e| with_id(RequestError::invalid(serde_message(&e))))?;
    if !valid_id(&env.id) {
        return Err(RequestError::invalid("`id` must be 1-64 characters from letters, digits, '.', '_' and '-'."));
    }
    let id = env.id.clone();
    let tag = |mut e: RequestError| {
        e.id = Some(id.clone());
        e
    };
    if !SUPPORTED_VERSIONS.contains(&env.v) {
        return Err(tag(RequestError::unsupported(format!(
            "Request version {} is not supported. Supported versions: {:?}.",
            env.v, SUPPORTED_VERSIONS
        ))));
    }
    if env.session.is_some() || env.tab.is_some() || env.if_revision.is_some() {
        return Err(tag(RequestError::unsupported(
            "One-shot jobs run on a fresh implicit session; `session`, `tab` and `ifRevision` are not available yet.",
        )));
    }
    if env.op != "batch" {
        return Err(tag(if PLANNED_OPS.contains(&env.op.as_str()) {
            RequestError::unsupported(format!("`{}` is not available as a one-shot job yet. Use `batch`.", env.op))
        } else {
            RequestError::invalid(format!("Unknown operation `{}`.", env.op))
        }));
    }
    let timeout = match env.timeout_ms {
        None => limits::MAX_JOB_TIMEOUT,
        Some(ms) if (1..=limits::MAX_JOB_TIMEOUT.as_millis() as u64).contains(&ms) => Duration::from_millis(ms),
        Some(_) => {
            return Err(tag(RequestError::invalid(format!("`timeoutMs` must be between 1 and {}.", limits::MAX_JOB_TIMEOUT.as_millis()))));
        }
    };
    let batch: WireBatch<'_> = serde_json::from_str(env.args.get()).map_err(|e| tag(RequestError::invalid(serde_message(&e))))?;
    let return_mode = match batch.return_mode.as_deref() {
        None | Some("last") => ReturnMode::Last,
        Some("summary") => ReturnMode::Summary,
        Some(other) => {
            return Err(tag(RequestError::invalid(format!("`return` must be \"last\" or \"summary\", not {other:?}."))));
        }
    };
    if batch.steps.is_empty() || batch.steps.len() > limits::MAX_BATCH_STEPS {
        return Err(tag(RequestError::invalid(format!("A batch needs between 1 and {} steps.", limits::MAX_BATCH_STEPS))));
    }
    let mut steps = Vec::with_capacity(batch.steps.len());
    for (i, ws) in batch.steps.iter().enumerate() {
        let step = parse_step(ws, timeout).map_err(|e| tag(e.at_step(i)))?;
        steps.push(step);
    }
    Ok(Job { id: env.id, timeout, return_mode, steps })
}

fn parse_args<'a, T: Deserialize<'a>>(raw: &'a RawValue) -> Result<T, RequestError> {
    serde_json::from_str(raw.get()).map_err(|e| RequestError::invalid(serde_message(&e)))
}

fn parse_step(ws: &WireStep<'_>, job_timeout: Duration) -> Result<Step, RequestError> {
    if ws.when.is_some() {
        return Err(RequestError::unsupported("Conditional steps (`when`) are not available yet."));
    }
    let timeout = match ws.timeout_ms {
        None => None,
        Some(ms) if ms >= 1 && u128::from(ms) <= job_timeout.as_millis() => Some(Duration::from_millis(ms)),
        Some(_) => {
            return Err(RequestError::invalid("A step's `timeoutMs` must be at least 1 and no more than the job's timeout."));
        }
    };
    let kind = match ws.op.as_str() {
        "navigate" => StepKind::Navigate(parse_navigate(parse_args(ws.args)?)?),
        "observe" => StepKind::Observe(parse_observe(parse_args(ws.args)?)?),
        "act" => StepKind::Act(parse_act(parse_args(ws.args)?)?),
        "wait" => StepKind::Wait(parse_wait(parse_args(ws.args)?)?),
        other if PLANNED_STEP_OPS.contains(&other) => {
            return Err(RequestError::unsupported(format!("`{other}` steps are not available yet.")));
        }
        other => {
            return Err(RequestError::invalid(format!("Steps may use navigate, observe, act or wait, not `{other}`.")));
        }
    };
    Ok(Step { kind, timeout })
}

fn parse_navigate(w: WireNavigate) -> Result<NavigateArgs, RequestError> {
    match w.kind.as_str() {
        "go" => {}
        k if PLANNED_NAV_KINDS.contains(&k) => {
            return Err(RequestError::unsupported(format!("Navigation `{k}` is not available yet.")));
        }
        k => return Err(RequestError::invalid(format!("Unknown navigation kind `{k}`."))),
    }
    let url = w.url.ok_or_else(|| RequestError::invalid("Navigation `go` needs a `url`."))?;
    if url.len() > limits::MAX_URL_BYTES {
        return Err(RequestError::invalid("The URL is too long."));
    }
    let until = match w.until.as_deref() {
        None | Some("domContentLoaded") => Readiness::DomContentLoaded,
        Some("load") => Readiness::Load,
        Some(other) => {
            return Err(RequestError::invalid(format!("`until` must be \"domContentLoaded\" or \"load\", not {other:?}.")));
        }
    };
    Ok(NavigateArgs { url, until })
}

fn parse_observe(w: WireObserve) -> Result<ObserveArgs, RequestError> {
    if w.scope.is_some() || w.depth.is_some() || w.since.is_some() || w.cursor.is_some() {
        return Err(RequestError::unsupported("Scoped, incremental and paged observations are not available yet."));
    }
    let view = match w.view.as_str() {
        "semantic" => View::Semantic,
        "text" => View::Text,
        v if PLANNED_VIEWS.contains(&v) => {
            return Err(RequestError::unsupported(format!("The `{v}` view is not available yet.")));
        }
        v => return Err(RequestError::invalid(format!("Unknown view `{v}`."))),
    };
    let max_bytes = bounded(w.max_bytes, limits::DEFAULT_OBSERVE_BYTES, limits::MIN_OBSERVE_BYTES, limits::MAX_OBSERVE_BYTES, "maxBytes")?;
    let max_nodes = bounded(w.max_nodes, limits::DEFAULT_OBSERVE_NODES, 1, limits::MAX_OBSERVE_NODES, "maxNodes")?;
    if view == View::Text && (w.max_nodes.is_some() || w.interactive.is_some()) {
        return Err(RequestError::invalid("`maxNodes` and `interactive` apply only to the semantic view."));
    }
    Ok(ObserveArgs { view, include_text: w.interactive == Some(false), max_bytes, max_nodes })
}

fn bounded(v: Option<u64>, default: usize, min: usize, max: usize, field: &str) -> Result<usize, RequestError> {
    match v {
        None => Ok(default),
        Some(n) if n >= min as u64 && n <= max as u64 => Ok(n as usize),
        Some(_) => Err(RequestError::invalid(format!("`{field}` must be between {min} and {max}."))),
    }
}

fn parse_act(w: WireAct) -> Result<ActArgs, RequestError> {
    if w.since.is_some() || w.button.is_some() || w.modifiers.is_some() {
        return Err(RequestError::unsupported("Pointer options and deltas are not available yet."));
    }
    match w.return_mode.as_deref() {
        None | Some("summary") | Some("none") => {}
        Some("delta") => return Err(RequestError::unsupported("Delta results are not available yet.")),
        Some(other) => return Err(RequestError::invalid(format!("Unknown `return` mode {other:?}."))),
    }
    let action = match w.kind.as_str() {
        "click" => {
            if w.text.is_some() {
                return Err(RequestError::invalid("`text` is only allowed for fill."));
            }
            Action::Click
        }
        "fill" => {
            let text = w.text.ok_or_else(|| RequestError::invalid("`fill` needs `text`."))?;
            if text.len() > limits::MAX_FILL_BYTES {
                return Err(RequestError::invalid(format!("`text` may be at most {} bytes.", limits::MAX_FILL_BYTES)));
            }
            Action::Fill { text }
        }
        k if PLANNED_ACT_KINDS.contains(&k) => {
            return Err(RequestError::unsupported(format!("`{k}` is not available yet.")));
        }
        k => return Err(RequestError::invalid(format!("Unknown action `{k}`."))),
    };
    let target = parse_selector(w.target.ok_or_else(|| RequestError::invalid("An action needs a `target`."))?)?;
    let expect = w.expect.map(parse_predicate).transpose()?;
    Ok(ActArgs { action, target, expect })
}

fn parse_selector(w: WireSelector) -> Result<Selector, RequestError> {
    if w.frame.is_some() {
        return Err(RequestError::unsupported("Frame-scoped targets are not available yet; targets resolve in the top frame."));
    }
    if w.text.is_some() || w.css.is_some() {
        return Err(RequestError::unsupported("Text and CSS targets are not available yet."));
    }
    let forms = usize::from(w.reference.is_some()) + usize::from(w.role.is_some()) + usize::from(w.label.is_some());
    if forms != 1 {
        return Err(RequestError::invalid("A target needs exactly one of `ref`, `role` or `label`."));
    }
    if w.name.is_some() && w.role.is_none() {
        return Err(RequestError::invalid("`name` is only allowed together with `role`."));
    }
    if let Some(r) = w.reference {
        let ok = r.len() >= 2 && r.len() <= 21 && r.starts_with('e') && r[1..].bytes().all(|b| b.is_ascii_digit());
        if !ok {
            return Err(RequestError::invalid("A `ref` looks like \"e12\"."));
        }
        return Ok(Selector::Ref(r));
    }
    if let Some(role) = w.role {
        let ok = (1..=40).contains(&role.len()) && role.bytes().all(|b| b.is_ascii_alphabetic());
        if !ok {
            return Err(RequestError::invalid("`role` must be an accessibility role name such as \"button\"."));
        }
        let name = w.name.map(|n| checked_text(&n, "name")).transpose()?;
        return Ok(Selector::Role { role, name });
    }
    let label = checked_text(&w.label.unwrap_or_default(), "label")?;
    Ok(Selector::Label(label))
}

fn checked_text(s: &str, field: &str) -> Result<String, RequestError> {
    let n = normalize_ws(s);
    if n.is_empty() || n.len() > limits::MAX_NAME_BYTES {
        return Err(RequestError::invalid(format!("`{field}` must be non-empty and at most {} bytes.", limits::MAX_NAME_BYTES)));
    }
    Ok(n)
}

fn parse_predicate(w: WirePredicate) -> Result<Predicate, RequestError> {
    let kind = match w.kind.as_str() {
        "visible" => PredicateKind::Visible,
        "hidden" => PredicateKind::Hidden,
        k if PLANNED_PREDICATES.contains(&k) => {
            return Err(RequestError::unsupported(format!("The `{k}` condition is not available yet.")));
        }
        k => return Err(RequestError::invalid(format!("Unknown condition `{k}`."))),
    };
    let target = parse_selector(w.target.ok_or_else(|| RequestError::invalid("This condition needs a `target`."))?)?;
    Ok(Predicate { kind, target })
}

fn parse_wait(w: WireWait) -> Result<WaitArgs, RequestError> {
    if w.stable_ms.is_some() {
        return Err(RequestError::unsupported("`stableMs` is not available yet."));
    }
    Ok(WaitArgs { until: parse_predicate(w.until)? })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn job(steps: &str) -> String {
        format!(r#"{{"v":1,"id":"j1","op":"batch","args":{{"steps":[{steps}]}}}}"#)
    }

    const NAV: &str = r#"{"op":"navigate","args":{"kind":"go","url":"http://127.0.0.1:8400/form"}}"#;

    fn err(input: &str) -> RequestError {
        parse_job(input.as_bytes()).expect_err("should fail")
    }

    #[test]
    fn accepts_the_interface_fixture_request() {
        let input = r#"{
          "v": 1, "id": "fixture1", "op": "batch",
          "args": {
            "return": "last",
            "steps": [
              {"op": "navigate", "args": {"kind": "go", "url": "http://127.0.0.1:8400/form"}},
              {"op": "act", "args": {"kind": "fill", "target": {"label": "City"}, "text": "Leeds"}},
              {"op": "act", "args": {"kind": "click", "target": {"role": "button", "name": "Save"}, "expect": {"kind": "visible", "target": {"role": "heading", "name": "Saved"}}}},
              {"op": "observe", "args": {"view": "text", "maxBytes": 1024}}
            ]
          }
        }"#;
        let j = parse_job(input.as_bytes()).expect("valid");
        assert_eq!(j.id, "fixture1");
        assert_eq!(j.steps.len(), 4);
        assert_eq!(j.return_mode, ReturnMode::Last);
        let StepKind::Act(a) = &j.steps[2].kind else { panic!() };
        assert_eq!(a.target, Selector::Role { role: "button".into(), name: Some("Save".into()) });
    }

    #[test]
    fn rejects_duplicate_keys_at_every_level() {
        assert_eq!(err(r#"{"v":1,"v":1,"id":"a","op":"batch","args":{"steps":[]}}"#).code, ErrorCode::InvalidRequest);
        let e = err(&job(r#"{"op":"act","args":{"kind":"click","target":{"label":"A","label":"B"}}}"#));
        assert_eq!(e.code, ErrorCode::InvalidRequest);
        assert_eq!(e.step, Some(0));
        let e = err(&job(r#"{"op":"navigate","op":"navigate","args":{"kind":"go","url":"http://a/"}}"#));
        assert_eq!(e.code, ErrorCode::InvalidRequest);
    }

    #[test]
    fn rejects_unknown_fields() {
        assert_eq!(err(r#"{"v":1,"id":"a","op":"batch","args":{"steps":[]},"extra":1}"#).code, ErrorCode::InvalidRequest);
        let e = err(&job(r#"{"op":"observe","args":{"view":"text","colour":"red"}}"#));
        assert_eq!(e.code, ErrorCode::InvalidRequest);
    }

    #[test]
    fn distinguishes_unsupported_from_invalid() {
        assert_eq!(err(r#"{"v":2,"id":"a","op":"batch","args":{}}"#).code, ErrorCode::Unsupported);
        assert_eq!(err(r#"{"v":1,"id":"a","op":"capture","args":{}}"#).code, ErrorCode::Unsupported);
        assert_eq!(err(r#"{"v":1,"id":"a","op":"explode","args":{}}"#).code, ErrorCode::InvalidRequest);
        assert_eq!(err(&job(r#"{"op":"observe","args":{"view":"delta"}}"#)).code, ErrorCode::Unsupported);
        assert_eq!(err(&job(r#"{"op":"act","args":{"kind":"drag","target":{"ref":"e1"}}}"#)).code, ErrorCode::Unsupported);
        assert_eq!(err(&job(r##"{"op":"act","args":{"kind":"click","target":{"css":"#a"}}}"##)).code, ErrorCode::Unsupported);
        assert_eq!(err(&job(&format!(r#"{NAV},{{"op":"extract","args":{{}}}}"#))).code, ErrorCode::Unsupported);
        let e = err(&job(r#"{"op":"navigate","args":{"kind":"go","url":"http://a/"},"when":{"kind":"visible"}}"#));
        assert_eq!(e.code, ErrorCode::Unsupported);
    }

    #[test]
    fn selectors_need_exactly_one_form() {
        let e = err(&job(r#"{"op":"act","args":{"kind":"click","target":{"label":"City","role":"button"}}}"#));
        assert_eq!(e.code, ErrorCode::InvalidRequest);
        let e = err(&job(r#"{"op":"act","args":{"kind":"click","target":{"name":"Save"}}}"#));
        assert_eq!(e.code, ErrorCode::InvalidRequest);
        let e = err(&job(r#"{"op":"act","args":{"kind":"click","target":{}}}"#));
        assert_eq!(e.code, ErrorCode::InvalidRequest);
        let e = err(&job(r#"{"op":"act","args":{"kind":"click","target":{"ref":"x1"}}}"#));
        assert_eq!(e.code, ErrorCode::InvalidRequest);
    }

    #[test]
    fn validates_ids_and_echoes_recoverable_ones() {
        assert_eq!(err(r#"{"v":1,"id":"","op":"batch","args":{"steps":[]}}"#).code, ErrorCode::InvalidRequest);
        assert_eq!(err(r#"{"v":1,"id":"has space","op":"batch","args":{"steps":[]}}"#).code, ErrorCode::InvalidRequest);
        let e = err(r#"{"v":1,"id":"ok.1","op":"batch","args":{"steps":[{"op":"nope","args":{}}]}}"#);
        assert_eq!(e.id.as_deref(), Some("ok.1"));
        let e = err(r#"{"v":1,"id":"ok.2","op":"batch","args":{"steps":[]},"bogus":true}"#);
        assert_eq!(e.id.as_deref(), Some("ok.2"));
    }

    #[test]
    fn enforces_budgets() {
        assert_eq!(err(r#"{"v":1,"id":"a","op":"batch","timeoutMs":0,"args":{"steps":[]}}"#).code, ErrorCode::InvalidRequest);
        assert_eq!(err(r#"{"v":1,"id":"a","op":"batch","timeoutMs":600000,"args":{"steps":[]}}"#).code, ErrorCode::InvalidRequest);
        let many = vec![NAV; limits::MAX_BATCH_STEPS + 1].join(",");
        assert_eq!(err(&job(&many)).code, ErrorCode::InvalidRequest);
        assert_eq!(err(&job("")).code, ErrorCode::InvalidRequest);
        let big = vec![b' '; limits::MAX_REQUEST_BYTES + 1];
        assert_eq!(parse_job(&big).unwrap_err().code, ErrorCode::BudgetExceeded);
        let e = err(&job(r#"{"op":"observe","args":{"view":"text","maxBytes":99999999}}"#));
        assert_eq!(e.code, ErrorCode::InvalidRequest);
        let e = err(
            r#"{"v":1,"id":"a","op":"batch","timeoutMs":1000,"args":{"steps":[{"op":"observe","args":{"view":"text"},"timeoutMs":2000}]}}"#,
        );
        assert_eq!(e.code, ErrorCode::InvalidRequest);
    }

    #[test]
    fn normalizes_names() {
        assert_eq!(normalize_ws("  Save \n draft\t"), "Save draft");
        let j = parse_job(job(r#"{"op":"act","args":{"kind":"fill","target":{"label":"  City "},"text":"x"}}"#).as_bytes()).unwrap();
        let StepKind::Act(a) = &j.steps[0].kind else { panic!() };
        assert_eq!(a.target, Selector::Label("City".into()));
    }

    #[test]
    fn malformed_json_is_invalid() {
        assert_eq!(err("{").code, ErrorCode::InvalidRequest);
        assert_eq!(err("[]").code, ErrorCode::InvalidRequest);
        assert_eq!(err("\u{0}").code, ErrorCode::InvalidRequest);
    }
}

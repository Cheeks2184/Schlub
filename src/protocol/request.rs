//! Request parsing and validation: the single wire contract for every adapter.
//!
//! The CLI (`run --json`), the persistent subprocess (`stdio`), MCP and the Rust
//! client all hand the same request object to [`parse_request`]. Parsing is
//! two-phase so that every object is closed and duplicate keys are rejected: each
//! level is deserialized into a `#[derive(Deserialize)]` struct with
//! `deny_unknown_fields` (serde's derive rejects duplicate fields), and nested
//! payloads are kept as raw JSON until their discriminator is known.
//!
//! Inputs that name a capability from the planned interface (docs/interface.md) but
//! not implemented yet fail with `unsupported`, never `invalid_request`, so a caller
//! can tell "not yet" from "malformed". The operation registry
//! (`protocol::registry`) describes the same surface for discovery and schemas;
//! tests keep the two in step.

use std::time::Duration;

use serde::Deserialize;
use serde::de::IgnoredAny;
use serde_json::Value;
use serde_json::value::RawValue;

use super::outcome::ErrorCode;
use crate::limits;

/// Supported request major versions.
pub const SUPPORTED_VERSIONS: &[u32] = &[1];

/// One validated request.
#[derive(Debug, Clone)]
pub struct Request {
    pub v: u32,
    pub id: String,
    /// Explicit `timeoutMs`, if given. [`Request::budget`] applies the default.
    pub timeout: Option<Duration>,
    /// Optional session and tab handles. When given they must name the current
    /// session and tab (checked by the controller); omitted means "the only one".
    pub session: Option<String>,
    pub tab: Option<String>,
    pub op: Op,
}

/// The operation and its validated arguments.
#[derive(Debug, Clone)]
pub enum Op {
    Describe(DescribeArgs),
    Session(SessionKind),
    Request(RequestQuery),
    /// A straight-line batch of page steps.
    Batch(BatchArgs),
    /// One page operation (navigate, observe, act or wait) on the session.
    Page(StepKind),
}

impl Request {
    pub fn op_name(&self) -> &'static str {
        match &self.op {
            Op::Describe(_) => "describe",
            Op::Session(_) => "session",
            Op::Request(_) => "request",
            Op::Batch(_) => "batch",
            Op::Page(k) => k.op_name(),
        }
    }

    /// Whether the operation needs the browser session.
    pub fn needs_session(&self) -> bool {
        matches!(self.op, Op::Batch(_) | Op::Page(_) | Op::Session(SessionKind::Open))
    }

    /// Whole-request budget: the explicit `timeoutMs`, or the operation default.
    pub fn budget(&self) -> Duration {
        self.timeout.unwrap_or(match &self.op {
            Op::Batch(_) => limits::MAX_JOB_TIMEOUT,
            Op::Page(k) => k.default_timeout(),
            Op::Session(_) => limits::LAUNCH_BUDGET + limits::CLEANUP_GRACE,
            Op::Describe(_) | Op::Request(_) => limits::DEFAULT_STEP_TIMEOUT,
        })
    }
}

#[derive(Debug, Clone, Default)]
pub struct DescribeArgs {
    /// Return the focused schema of one operation.
    pub op: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionKind {
    Open,
    Info,
    Close,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RequestQuery {
    Status(String),
    Cancel(String),
    /// The most recent requests of this client lifetime, newest first.
    Recent(usize),
}

#[derive(Debug, Clone)]
pub struct BatchArgs {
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
        self.kind.op_name()
    }

    pub fn default_timeout(&self) -> Duration {
        self.kind.default_timeout()
    }
}

#[derive(Debug, Clone)]
pub enum StepKind {
    Navigate(NavigateArgs),
    Observe(ObserveArgs),
    Act(ActArgs),
    Wait(WaitArgs),
}

impl StepKind {
    pub fn op_name(&self) -> &'static str {
        match self {
            StepKind::Navigate(_) => "navigate",
            StepKind::Observe(_) => "observe",
            StepKind::Act(_) => "act",
            StepKind::Wait(_) => "wait",
        }
    }

    pub fn default_timeout(&self) -> Duration {
        match self {
            StepKind::Navigate(_) => limits::DEFAULT_NAVIGATE_TIMEOUT,
            _ => limits::DEFAULT_STEP_TIMEOUT,
        }
    }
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
    session: Option<String>,
    #[serde(default)]
    tab: Option<String>,
    #[serde(default)]
    if_revision: Option<IgnoredAny>,
    #[serde(borrow)]
    args: &'a RawValue,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WireDescribe {
    #[serde(default)]
    op: Option<String>,
    #[serde(default)]
    group: Option<IgnoredAny>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct WireSession {
    kind: String,
    #[serde(default)]
    profile: Option<IgnoredAny>,
    #[serde(default)]
    viewport: Option<IgnoredAny>,
    #[serde(default)]
    ttl_ms: Option<IgnoredAny>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct WireRequestQuery {
    kind: String,
    #[serde(default)]
    request_id: Option<String>,
    #[serde(default)]
    limit: Option<u64>,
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

/// Operations from the planned registry that are not available yet.
pub const PLANNED_OPS: &[&str] = &["tab", "extract", "events", "dialog", "file", "capture", "inspect", "record", "artifact", "human"];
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

pub fn valid_id(id: &str) -> bool {
    (1..=64).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
}

/// Path of the first array anywhere except directly as the value of `steps`
/// (whose items must themselves be objects).
fn list_outside_steps(v: &Value, path: &str) -> Option<String> {
    match v {
        Value::Array(_) => Some(path.to_string()),
        Value::Object(m) => m.iter().find_map(|(k, child)| {
            let here = if path == "request" { k.clone() } else { format!("{path}.{k}") };
            match (k.as_str(), child) {
                ("steps", Value::Array(items)) => {
                    items.iter().enumerate().find_map(|(i, item)| list_outside_steps(item, &format!("{here}[{i}]")))
                }
                _ => list_outside_steps(child, &here),
            }
        }),
        _ => None,
    }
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
    // A position helps only for malformed JSON text. For a well-formed request with
    // a wrong field, it depends on how the adapter serialized the request (MCP and
    // the client re-encode arguments), so it is dropped: the same mistake gets the
    // same message through every interface.
    let text = e.to_string();
    let text = match e.classify() {
        serde_json::error::Category::Data if e.line() > 0 => {
            text.strip_suffix(&format!(" at line {} column {}", e.line(), e.column())).unwrap_or(&text).to_string()
        }
        _ => text,
    };
    format!("The request is not valid JSON for this operation: {text}")
}

/// Session and tab handles look like `s1` and `t1`.
fn valid_handle(h: &str, prefix: char) -> bool {
    h.len() >= 2 && h.len() <= 21 && h.starts_with(prefix) && h[1..].bytes().all(|b| b.is_ascii_digit())
}

/// Parse and validate one request document.
pub fn parse_request(input: &[u8]) -> Result<Request, RequestError> {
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
    // serde lets a JSON array stand in for a struct (fields by position), which
    // would quietly open the closed contract: `[1, "a", "describe", {}]` would
    // parse. Lists are legal only as `steps`, so check the shape first.
    let shape: Value = serde_json::from_slice(input).map_err(|e| with_id(RequestError::invalid(serde_message(&e))))?;
    if let Some(path) = list_outside_steps(&shape, "request") {
        return Err(with_id(RequestError::invalid(format!("Expected an object, not a list, at `{path}`. Only `steps` takes a list."))));
    }
    drop(shape);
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
    if env.if_revision.is_some() {
        return Err(tag(RequestError::unsupported("`ifRevision` is not available yet.")));
    }
    if env.session.as_deref().is_some_and(|h| !valid_handle(h, 's')) {
        return Err(tag(RequestError::invalid("`session` must be a session handle such as \"s1\".")));
    }
    if env.tab.as_deref().is_some_and(|h| !valid_handle(h, 't')) {
        return Err(tag(RequestError::invalid("`tab` must be a tab handle such as \"t1\".")));
    }
    let timeout = match env.timeout_ms {
        None => None,
        Some(ms) if (1..=limits::MAX_JOB_TIMEOUT.as_millis() as u64).contains(&ms) => Some(Duration::from_millis(ms)),
        Some(_) => {
            return Err(tag(RequestError::invalid(format!("`timeoutMs` must be between 1 and {}.", limits::MAX_JOB_TIMEOUT.as_millis()))));
        }
    };
    let op = parse_op(&env.op, env.args, timeout).map_err(tag)?;
    if matches!(op, Op::Describe(_) | Op::Request(_)) && (env.session.is_some() || env.tab.is_some()) {
        return Err(tag(RequestError::invalid(format!("`{}` does not take `session` or `tab`.", env.op))));
    }
    if matches!(op, Op::Session(_)) && env.tab.is_some() {
        return Err(tag(RequestError::invalid("`session` does not take `tab`.")));
    }
    Ok(Request { v: env.v, id: env.id, timeout, session: env.session, tab: env.tab, op })
}

fn parse_op(op: &str, args: &RawValue, timeout: Option<Duration>) -> Result<Op, RequestError> {
    Ok(match op {
        "batch" => Op::Batch(parse_batch(parse_args(args)?, timeout.unwrap_or(limits::MAX_JOB_TIMEOUT))?),
        "navigate" => Op::Page(StepKind::Navigate(parse_navigate(parse_args(args)?)?)),
        "observe" => Op::Page(StepKind::Observe(parse_observe(parse_args(args)?)?)),
        "act" => Op::Page(StepKind::Act(parse_act(parse_args(args)?)?)),
        "wait" => Op::Page(StepKind::Wait(parse_wait(parse_args(args)?)?)),
        "describe" => {
            let w: WireDescribe = parse_args(args)?;
            if w.group.is_some() {
                return Err(RequestError::unsupported("Operation groups are not available yet; every operation is listed."));
            }
            if let Some(name) = &w.op
                && (name.is_empty() || name.len() > 32)
            {
                return Err(RequestError::invalid("`op` must name an operation."));
            }
            Op::Describe(DescribeArgs { op: w.op })
        }
        "session" => {
            let w: WireSession = parse_args(args)?;
            if w.profile.is_some() || w.viewport.is_some() || w.ttl_ms.is_some() {
                return Err(RequestError::unsupported("Named profiles, viewports and session lifetimes are not available yet."));
            }
            Op::Session(match w.kind.as_str() {
                "open" => SessionKind::Open,
                "info" => SessionKind::Info,
                "close" => SessionKind::Close,
                "list" => return Err(RequestError::unsupported("There is one session per client; use `info`.")),
                k => return Err(RequestError::invalid(format!("Unknown session kind `{k}`."))),
            })
        }
        "request" => {
            let w: WireRequestQuery = parse_args(args)?;
            let rid = |w: &WireRequestQuery| -> Result<String, RequestError> {
                if w.limit.is_some() {
                    return Err(RequestError::invalid("`limit` applies only to `recent`."));
                }
                match &w.request_id {
                    Some(r) if valid_id(r) => Ok(r.clone()),
                    Some(_) => Err(RequestError::invalid("`requestId` must be a request ID.")),
                    None => Err(RequestError::invalid(format!("`{}` needs `requestId`.", w.kind))),
                }
            };
            Op::Request(match w.kind.as_str() {
                "status" => RequestQuery::Status(rid(&w)?),
                "cancel" => RequestQuery::Cancel(rid(&w)?),
                "recent" => {
                    if w.request_id.is_some() {
                        return Err(RequestError::invalid("`recent` does not take `requestId`."));
                    }
                    RequestQuery::Recent(bounded(w.limit, limits::DEFAULT_RECENT, 1, limits::MAX_RECENT, "limit")?)
                }
                k => return Err(RequestError::invalid(format!("Unknown request kind `{k}`."))),
            })
        }
        other if PLANNED_OPS.contains(&other) => {
            return Err(RequestError::unsupported(format!("`{other}` is not available yet.")));
        }
        other => return Err(RequestError::invalid(format!("Unknown operation `{other}`."))),
    })
}

fn parse_batch(batch: WireBatch<'_>, budget: Duration) -> Result<BatchArgs, RequestError> {
    let return_mode = match batch.return_mode.as_deref() {
        None | Some("last") => ReturnMode::Last,
        Some("summary") => ReturnMode::Summary,
        Some(other) => {
            return Err(RequestError::invalid(format!("`return` must be \"last\" or \"summary\", not {other:?}.")));
        }
    };
    if batch.steps.is_empty() || batch.steps.len() > limits::MAX_BATCH_STEPS {
        return Err(RequestError::invalid(format!("A batch needs between 1 and {} steps.", limits::MAX_BATCH_STEPS)));
    }
    let mut steps = Vec::with_capacity(batch.steps.len());
    for (i, ws) in batch.steps.iter().enumerate() {
        steps.push(parse_step(ws, budget).map_err(|e| e.at_step(i))?);
    }
    Ok(BatchArgs { return_mode, steps })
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
        parse_request(input.as_bytes()).expect_err("should fail")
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
        let r = parse_request(input.as_bytes()).expect("valid");
        assert_eq!(r.id, "fixture1");
        assert_eq!(r.budget(), limits::MAX_JOB_TIMEOUT);
        let Op::Batch(j) = &r.op else { panic!() };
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
        assert_eq!(err(r#"{"v":1,"id":"a","op":"session","args":{"kind":"open","profile":"work"}}"#).code, ErrorCode::Unsupported);
        assert_eq!(err(r#"{"v":1,"id":"a","op":"describe","args":{"group":"files"}}"#).code, ErrorCode::Unsupported);
        assert_eq!(err(r#"{"v":1,"id":"a","op":"batch","ifRevision":"r1","args":{"steps":[]}}"#).code, ErrorCode::Unsupported);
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
        assert_eq!(parse_request(&big).unwrap_err().code, ErrorCode::BudgetExceeded);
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
        let r = parse_request(job(r#"{"op":"act","args":{"kind":"fill","target":{"label":"  City "},"text":"x"}}"#).as_bytes()).unwrap();
        let Op::Batch(j) = &r.op else { panic!() };
        let StepKind::Act(a) = &j.steps[0].kind else { panic!() };
        assert_eq!(a.target, Selector::Label("City".into()));
    }

    #[test]
    fn malformed_json_is_invalid() {
        assert_eq!(err("{").code, ErrorCode::InvalidRequest);
        assert_eq!(err("[]").code, ErrorCode::InvalidRequest);
        assert_eq!(err("\u{0}").code, ErrorCode::InvalidRequest);
    }

    #[test]
    fn parses_single_operations_and_controls() {
        let r = parse_request(br#"{"v":1,"id":"n1","op":"navigate","session":"s1","tab":"t1","args":{"kind":"go","url":"http://a/"}}"#)
            .unwrap();
        assert!(matches!(r.op, Op::Page(StepKind::Navigate(_))));
        assert_eq!(r.budget(), limits::DEFAULT_NAVIGATE_TIMEOUT);
        assert!(r.needs_session());
        let r = parse_request(br#"{"v":1,"id":"o1","op":"observe","timeoutMs":500,"args":{"view":"semantic"}}"#).unwrap();
        assert_eq!(r.budget(), Duration::from_millis(500));
        let r = parse_request(br#"{"v":1,"id":"d1","op":"describe","args":{"op":"act"}}"#).unwrap();
        assert!(matches!(&r.op, Op::Describe(d) if d.op.as_deref() == Some("act")));
        assert!(!r.needs_session());
        let r = parse_request(br#"{"v":1,"id":"q1","op":"request","args":{"kind":"cancel","requestId":"save.3"}}"#).unwrap();
        assert!(matches!(&r.op, Op::Request(RequestQuery::Cancel(id)) if id == "save.3"));
        let r = parse_request(br#"{"v":1,"id":"q2","op":"request","args":{"kind":"recent"}}"#).unwrap();
        assert!(matches!(&r.op, Op::Request(RequestQuery::Recent(n)) if *n == limits::DEFAULT_RECENT));
        let r = parse_request(br#"{"v":1,"id":"s","op":"session","session":"s2","args":{"kind":"close"}}"#).unwrap();
        assert!(matches!(r.op, Op::Session(SessionKind::Close)));
    }

    #[test]
    fn lists_are_accepted_only_as_steps() {
        // serde would otherwise map these onto struct fields by position.
        let e = err(r#"[1,"a","describe",{}]"#);
        assert_eq!(e.code, ErrorCode::InvalidRequest);
        assert!(e.message.contains("at `request`"), "{}", e.message);
        let e = err(r#"{"v":1,"id":"a","op":"navigate","args":["go","http://a.test/"]}"#);
        assert!(e.message.contains("at `args`"), "{}", e.message);
        let e = err(r#"{"v":1,"id":"a","op":"act","args":{"kind":"click","target":["button","Save"]}}"#);
        assert!(e.message.contains("at `args.target`"), "{}", e.message);
        let e = err(r#"{"v":1,"id":"a","op":"batch","args":{"steps":[["observe",{"view":"text"}]]}}"#);
        assert!(e.message.contains("at `args.steps[0]`"), "{}", e.message);
        assert!(parse_request(br#"{"v":1,"id":"a","op":"batch","args":{"steps":[{"op":"observe","args":{"view":"text"}}]}}"#).is_ok());
    }

    #[test]
    fn validates_handles_and_control_arguments() {
        assert_eq!(err(r#"{"v":1,"id":"a","op":"observe","session":"x","args":{"view":"text"}}"#).code, ErrorCode::InvalidRequest);
        assert_eq!(err(r#"{"v":1,"id":"a","op":"observe","tab":"s1","args":{"view":"text"}}"#).code, ErrorCode::InvalidRequest);
        assert_eq!(err(r#"{"v":1,"id":"a","op":"describe","session":"s1","args":{}}"#).code, ErrorCode::InvalidRequest);
        assert_eq!(err(r#"{"v":1,"id":"a","op":"session","tab":"t1","args":{"kind":"info"}}"#).code, ErrorCode::InvalidRequest);
        assert_eq!(err(r#"{"v":1,"id":"a","op":"request","args":{"kind":"status"}}"#).code, ErrorCode::InvalidRequest);
        assert_eq!(err(r#"{"v":1,"id":"a","op":"request","args":{"kind":"status","requestId":"bad id"}}"#).code, ErrorCode::InvalidRequest);
        assert_eq!(err(r#"{"v":1,"id":"a","op":"request","args":{"kind":"recent","limit":99}}"#).code, ErrorCode::InvalidRequest);
        assert_eq!(err(r#"{"v":1,"id":"a","op":"session","args":{"kind":"list"}}"#).code, ErrorCode::Unsupported);
        assert_eq!(err(r#"{"v":1,"id":"a","op":"describe"}"#).code, ErrorCode::InvalidRequest);
    }
}

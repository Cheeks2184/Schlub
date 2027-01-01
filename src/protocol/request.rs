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
    /// One page operation on the session (boxed: it is much larger than the rest).
    Page(Box<StepKind>),
    /// Tabs and windows (S4b): list, open, bring to the front, close.
    Tab(TabArgs),
    /// A tab's open JavaScript dialog (S4b): read, accept or dismiss.
    Dialog(DialogArgs),
    /// Transfers (S4c) under the operator's launch grants.
    File(FileArgs),
}

/// One `file` request (S4c). What it may touch is fixed by the operator at
/// launch (`--upload`, `--download-dir`); a request only names granted files
/// by their grant name and transfers by opaque handles, never host paths.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FileArgs {
    /// Put granted files into a file input: the target itself when it is
    /// one, otherwise the input whose chooser the target opens when clicked.
    Upload { target: Selector, files: Vec<String> },
    /// This session's downloads and printed PDFs.
    Downloads,
    /// Stop a download in progress.
    Cancel { handle: String },
    /// Copy a finished download or printed PDF into the operator's folder.
    Collect { handle: String, name: Option<String> },
    /// Print the tab's page to a PDF kept in quarantine.
    PrintPdf { pages: Option<String>, paper: Paper, landscape: bool, background: bool },
    /// Read a PDF's pages. Refused: the engine supplies no page text
    /// (docs/s4c.md#pdf-coverage).
    ReadPdf { handle: String, pages: Option<String> },
}

impl FileArgs {
    pub fn kind_name(&self) -> &'static str {
        match self {
            FileArgs::Upload { .. } => "upload",
            FileArgs::Downloads => "downloads",
            FileArgs::Cancel { .. } => "cancel",
            FileArgs::Collect { .. } => "collect",
            FileArgs::PrintPdf { .. } => "printPdf",
            FileArgs::ReadPdf { .. } => "readPdf",
        }
    }

    /// Whether the request acts on one tab's page (and so names a tab when
    /// several are open).
    pub fn uses_tab(&self) -> bool {
        matches!(self, FileArgs::Upload { .. } | FileArgs::PrintPdf { .. })
    }
}

/// Paper for `printPdf`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Paper {
    Letter,
    A4,
}

impl Paper {
    /// Width and height in inches.
    pub fn inches(self) -> (f64, f64) {
        match self {
            Paper::Letter => (8.5, 11.0),
            Paper::A4 => (8.27, 11.69),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TabArgs {
    List,
    /// A blank tab, in a new window when asked, brought to the front unless
    /// `focus` is false; `url` is then loaded as by `navigate`.
    New {
        focus: bool,
        new_window: bool,
        url: Option<String>,
        until: Readiness,
    },
    Focus,
    Close,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DialogArgs {
    Info,
    /// `dialog` is the handle (`g<n>`) the caller saw: it must still name the
    /// open dialog, so a different one is never answered by mistake.
    Accept {
        dialog: String,
        text: Option<String>,
    },
    Dismiss {
        dialog: String,
    },
}

impl Request {
    pub fn op_name(&self) -> &'static str {
        match &self.op {
            Op::Describe(_) => "describe",
            Op::Session(_) => "session",
            Op::Request(_) => "request",
            Op::Batch(_) => "batch",
            Op::Page(k) => k.op_name(),
            Op::Tab(_) => "tab",
            Op::Dialog(_) => "dialog",
            Op::File(_) => "file",
        }
    }

    /// Whether the operation needs the browser session.
    pub fn needs_session(&self) -> bool {
        matches!(self.op, Op::Batch(_) | Op::Page(_) | Op::Tab(_) | Op::Dialog(_) | Op::File(_) | Op::Session(SessionKind::Open))
    }

    /// Whole-request budget: the explicit `timeoutMs`, or the operation default.
    pub fn budget(&self) -> Duration {
        self.timeout.unwrap_or(match &self.op {
            Op::Batch(_) => limits::MAX_JOB_TIMEOUT,
            Op::Page(k) => k.default_timeout(),
            Op::Session(_) => limits::LAUNCH_BUDGET + limits::CLEANUP_GRACE,
            Op::Tab(TabArgs::New { url: Some(_), .. }) => limits::DEFAULT_NAVIGATE_TIMEOUT,
            // Printing renders the whole page; collecting copies up to the transfer limit.
            Op::File(FileArgs::PrintPdf { .. } | FileArgs::Collect { .. }) => limits::DEFAULT_NAVIGATE_TIMEOUT,
            Op::Describe(_) | Op::Request(_) | Op::Tab(_) | Op::Dialog(_) | Op::File(_) => limits::DEFAULT_STEP_TIMEOUT,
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
    /// Every step's data in its record (bounded by the result cap).
    All,
}

#[derive(Debug, Clone)]
pub struct Step {
    pub kind: StepKind,
    /// Explicit per-step budget; defaults depend on the operation.
    pub timeout: Option<Duration>,
    /// Run the step only if this condition holds at the step boundary. False skips
    /// the step; unknown stops the batch.
    pub when: Option<Predicate>,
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
    /// Boxed: an action holds several targets, each now with an optional
    /// frame, which made it far larger than the other steps.
    Act(Box<ActArgs>),
    Wait(WaitArgs),
    Extract(ExtractArgs),
    /// `events` (persistent lifetimes only; never a batch step).
    Events(EventsArgs),
}

impl StepKind {
    pub fn op_name(&self) -> &'static str {
        match self {
            StepKind::Navigate(_) => "navigate",
            StepKind::Observe(_) => "observe",
            StepKind::Act(_) => "act",
            StepKind::Wait(_) => "wait",
            StepKind::Extract(_) => "extract",
            StepKind::Events(_) => "events",
        }
    }

    pub fn default_timeout(&self) -> Duration {
        match self {
            StepKind::Navigate(_) => limits::DEFAULT_NAVIGATE_TIMEOUT,
            // A long poll may use its whole wait plus a margin.
            StepKind::Events(e) => e.wait + Duration::from_secs(2),
            _ => limits::DEFAULT_STEP_TIMEOUT,
        }
    }
}

#[derive(Debug, Clone)]
pub struct NavigateArgs {
    pub kind: NavKind,
    pub until: Readiness,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NavKind {
    Go(String),
    Back,
    Forward,
    Reload,
    /// Stop the tab's loading (S4b), as the browser's stop button does.
    Stop,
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
    /// For record views: include non-interactive text records too.
    pub include_text: bool,
    pub max_bytes: usize,
    pub max_nodes: usize,
    /// The caller named `maxNodes`. The page view counts bytes only, unless
    /// asked for a number of lines.
    pub nodes_given: bool,
    /// Limit the view to one element's subtree.
    pub scope: Option<Selector>,
    /// Structure view: deepest nesting level included (0 = top level).
    pub depth: Option<u32>,
    /// Delta view: the base revision.
    pub since: Option<u64>,
    /// Continue a stored revision: `(revision, offset)`.
    pub cursor: Option<(u64, usize)>,
    /// Find view: the text to search for (whitespace and case ignored).
    pub find: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum View {
    Semantic,
    Structure,
    Text,
    Delta,
    /// The whole page as lines of text with handles (S13b, `browser::page`).
    /// Parsed only where [`Offered::page_view`] says so.
    Page,
    /// The places on the page that hold a text, each with its row or item
    /// and refs (pre-S6). Works at any page size.
    Find,
}

#[derive(Debug, Clone)]
pub struct ActArgs {
    pub action: Action,
    /// Required except for `key` (focused element) and `scroll` (the page).
    pub target: Option<Selector>,
    pub expect: Option<Predicate>,
    pub return_mode: ActReturn,
    /// The caller named `return` (so no experiment may change it).
    pub return_given: bool,
    /// Base revision for `return: delta`; default the newest revision of the page.
    pub since: Option<u64>,
}

impl ActArgs {
    /// The selector, for actions that require one (validated at parse time).
    pub fn target(&self) -> &Selector {
        self.target.as_ref().expect("validated: this action has a target")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActReturn {
    None,
    Summary,
    Delta,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MouseButton {
    Left,
    Right,
    Middle,
}

impl MouseButton {
    pub fn as_str(self) -> &'static str {
        match self {
            MouseButton::Left => "left",
            MouseButton::Right => "right",
            MouseButton::Middle => "middle",
        }
    }
}

/// Modifier keys held during pointer or key input (CDP bit mask order).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Modifiers {
    pub alt: bool,
    pub control: bool,
    pub meta: bool,
    pub shift: bool,
}

impl Modifiers {
    /// CDP `modifiers` bit field: Alt=1, Ctrl=2, Meta=4, Shift=8.
    pub fn bits(self) -> u8 {
        u8::from(self.alt) | (u8::from(self.control) << 1) | (u8::from(self.meta) << 2) | (u8::from(self.shift) << 3)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    Click {
        button: MouseButton,
        modifiers: Modifiers,
    },
    DoubleClick {
        modifiers: Modifiers,
    },
    Hover,
    Focus,
    Tap,
    Fill {
        text: String,
    },
    Type {
        text: String,
    },
    Clear,
    Check {
        checked: bool,
    },
    Select {
        values: Vec<String>,
    },
    /// A key or chord such as `Enter` or `Control+A`, already parsed.
    Key {
        chord: String,
    },
    Pointer {
        steps: Vec<PointerStep>,
    },
    /// Scroll the target container (or the page) by a delta, or until `to` is found.
    Scroll {
        dx: i64,
        dy: i64,
        to: Option<Selector>,
    },
    Drag {
        to: Selector,
    },
}

impl Action {
    /// Whether the action can change what the page or its server holds (input
    /// a page reacts to), as opposed to only moving the pointer, focus or
    /// viewport. Used by the `write-delta` experiment.
    pub fn can_write(&self) -> bool {
        !matches!(self, Action::Hover | Action::Focus | Action::Scroll { .. })
    }

    pub fn kind_name(&self) -> &'static str {
        match self {
            Action::Click { .. } => "click",
            Action::DoubleClick { .. } => "doubleClick",
            Action::Hover => "hover",
            Action::Focus => "focus",
            Action::Tap => "tap",
            Action::Fill { .. } => "fill",
            Action::Type { .. } => "type",
            Action::Clear => "clear",
            Action::Check { .. } => "check",
            Action::Select { .. } => "select",
            Action::Key { .. } => "key",
            Action::Pointer { .. } => "pointer",
            Action::Scroll { .. } => "scroll",
            Action::Drag { .. } => "drag",
        }
    }
}

/// One step of a pointer sequence, at a point given as fractions (0..=1) of the
/// target's box, so no screen coordinates are ever needed.
#[derive(Debug, Clone, PartialEq)]
pub struct PointerStep {
    pub kind: PointerKind,
    pub x: f64,
    pub y: f64,
    pub button: MouseButton,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PointerKind {
    Down,
    Move,
    Up,
}

/// A strict target in one document: exactly one form, optionally limited to
/// the inside of another element (`within`, one level). A semantic form
/// searches the top document, or the frame `frame` names (`f<n>`, S4b); its
/// `within` is in the same document. A ref carries its own document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Selector {
    pub kind: SelectorKind,
    pub within: Option<Box<Selector>>,
    pub frame: Option<String>,
}

impl Selector {
    pub fn new(kind: SelectorKind) -> Selector {
        Selector { kind, within: None, frame: None }
    }

    pub fn is_ref(&self) -> bool {
        matches!(self.kind, SelectorKind::Ref(_))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SelectorKind {
    /// A ref issued by an earlier observation in this session (`e<digits>`).
    Ref(String),
    /// Accessibility role, with an optional exact name and an optional text the
    /// element's visible text must contain (`hasText`).
    Role { role: String, name: Option<String>, has_text: Option<String> },
    /// Exact label text from `<label>`, `aria-labelledby` or `aria-label`.
    Label(String),
    /// The smallest element whose visible text equals this exactly.
    Text(String),
    /// A CSS selector, evaluated by the browser's DOM (not page scripts).
    Css(String),
}

/// A condition. Leaves read the page; `all`/`any` combine up to two levels and
/// eight leaves. Evaluation is three-valued: true, false or unknown (a target
/// that is ambiguous or stale proves nothing either way).
#[derive(Debug, Clone, PartialEq)]
pub enum Predicate {
    Visible(Selector),
    Hidden(Selector),
    Enabled(Selector, bool),
    Checked(Selector, bool),
    TextEquals(Selector, String),
    Count {
        target: Selector,
        min: Option<u64>,
        max: Option<u64>,
    },
    UrlMatches {
        origin: Option<String>,
        path_prefix: Option<String>,
    },
    DocumentReady(Readiness),
    Dialog,
    ChangedSince(u64),
    /// S4c: the named download (or, without one, any download that began
    /// after the request started) has finished and passed its checks.
    DownloadComplete(Option<String>),
    All(Vec<Predicate>),
    Any(Vec<Predicate>),
}

impl Predicate {
    pub fn kind_name(&self) -> &'static str {
        match self {
            Predicate::Visible(_) => "visible",
            Predicate::Hidden(_) => "hidden",
            Predicate::Enabled(..) => "enabled",
            Predicate::Checked(..) => "checked",
            Predicate::TextEquals(..) => "textEquals",
            Predicate::Count { .. } => "count",
            Predicate::UrlMatches { .. } => "urlMatches",
            Predicate::DocumentReady(_) => "documentReady",
            Predicate::Dialog => "dialog",
            Predicate::ChangedSince(_) => "changedSince",
            Predicate::DownloadComplete(_) => "downloadComplete",
            Predicate::All(_) => "all",
            Predicate::Any(_) => "any",
        }
    }
}

#[derive(Debug, Clone)]
pub struct WaitArgs {
    pub until: Predicate,
    /// The condition must hold continuously this long.
    pub stable: Option<Duration>,
}

#[derive(Debug, Clone)]
pub struct ExtractArgs {
    /// Rows: every element this selector matches (more than one is expected).
    /// Absent only with `cursor`, which continues a stored extraction.
    pub rows: Option<Selector>,
    pub fields: Vec<Field>,
    pub limit: usize,
    /// Continue a stored extraction: `(extraction number, offset)`.
    pub cursor: Option<(u64, usize)>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Field {
    pub key: String,
    /// Narrow the row to its cell under the table column with this exact header
    /// name, before `selector` applies.
    pub column: Option<String>,
    /// Relative to the row (or column cell); the row itself when absent.
    pub selector: Option<Selector>,
    /// Take the n-th (0-based, document order) of several selector matches
    /// instead of reporting the field as ambiguous.
    pub nth: Option<usize>,
    pub read: FieldRead,
    pub ty: FieldType,
    pub required: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FieldRead {
    Text,
    Href,
    Checked,
    Selected,
    AccessibleName,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FieldType {
    String,
    Url,
    Integer,
    Boolean,
}

#[derive(Debug, Clone)]
pub struct EventsArgs {
    pub after: u64,
    pub types: Vec<String>,
    pub limit: usize,
    pub wait: Duration,
}

/// Event types the session records.
pub const EVENT_TYPES: &[&str] = &["navigation", "document", "changed", "focus", "dialog", "target", "frame", "download", "lost", "gap"];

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

    /// A batch is validated whole before its first step runs, so a refusal
    /// at one step means no step ran. Said in the message: in S13's third
    /// matched run Luna read `"step": 3` as "only step 3 failed", sent that
    /// step alone, and saved a form whose fills had never been made.
    fn at_step(mut self, step: usize) -> Self {
        self.step = Some(step);
        self.message.push_str(&format!(
            " No step ran: the batch was refused whole because of step {step} (counted from 0). Send all its steps again once that one is fixed."
        ));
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
struct WireFile {
    kind: String,
    #[serde(default)]
    target: Option<WireSelector>,
    #[serde(default)]
    files: Option<Vec<String>>,
    #[serde(default)]
    handle: Option<String>,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    pages: Option<String>,
    #[serde(default)]
    paper: Option<String>,
    #[serde(default)]
    landscape: Option<bool>,
    #[serde(default)]
    background: Option<bool>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct WireTab {
    kind: String,
    #[serde(default)]
    focus: Option<bool>,
    #[serde(default)]
    new_window: Option<bool>,
    #[serde(default)]
    url: Option<String>,
    #[serde(default)]
    until: Option<String>,
    #[serde(default)]
    window: Option<IgnoredAny>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct WireDialog {
    kind: String,
    #[serde(default)]
    dialog: Option<String>,
    #[serde(default)]
    text: Option<String>,
}

/// Longest text accepted for a `prompt` dialog.
pub const MAX_PROMPT_BYTES: usize = 4096;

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
    when: Option<WirePredicate>,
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
    /// Optional only with `cursor` (which continues a stored view).
    #[serde(default)]
    view: Option<String>,
    #[serde(default)]
    interactive: Option<bool>,
    #[serde(default)]
    max_bytes: Option<u64>,
    #[serde(default)]
    max_nodes: Option<u64>,
    #[serde(default)]
    scope: Option<WireSelector>,
    #[serde(default)]
    depth: Option<u64>,
    #[serde(default)]
    since: Option<String>,
    #[serde(default)]
    cursor: Option<String>,
    #[serde(default)]
    find: Option<String>,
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
    since: Option<String>,
    #[serde(default)]
    button: Option<String>,
    #[serde(default)]
    modifiers: Option<Vec<String>>,
    #[serde(default)]
    checked: Option<bool>,
    #[serde(default)]
    values: Option<Vec<String>>,
    #[serde(default)]
    key: Option<String>,
    #[serde(default)]
    steps: Option<Vec<WirePointerStep>>,
    #[serde(default)]
    dx: Option<i64>,
    #[serde(default)]
    dy: Option<i64>,
    #[serde(default)]
    to: Option<WireSelector>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WirePointerStep {
    kind: String,
    #[serde(default)]
    x: Option<f64>,
    #[serde(default)]
    y: Option<f64>,
    #[serde(default)]
    button: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct WireSelector {
    #[serde(default, rename = "ref")]
    reference: Option<String>,
    #[serde(default)]
    role: Option<String>,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    has_text: Option<String>,
    #[serde(default)]
    label: Option<String>,
    #[serde(default)]
    text: Option<String>,
    #[serde(default)]
    css: Option<String>,
    #[serde(default)]
    within: Option<Box<WireSelector>>,
    #[serde(default)]
    frame: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct WirePredicate {
    kind: String,
    #[serde(default)]
    target: Option<WireSelector>,
    #[serde(default)]
    value: Option<bool>,
    #[serde(default)]
    text: Option<String>,
    #[serde(default)]
    equals: Option<u64>,
    #[serde(default)]
    min: Option<u64>,
    #[serde(default)]
    max: Option<u64>,
    #[serde(default)]
    origin: Option<String>,
    #[serde(default)]
    path_prefix: Option<String>,
    #[serde(default)]
    state: Option<String>,
    #[serde(default)]
    revision: Option<String>,
    #[serde(default)]
    download: Option<String>,
    #[serde(default)]
    of: Option<Vec<WirePredicate>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct WireWait {
    until: WirePredicate,
    #[serde(default)]
    stable_ms: Option<u64>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WireExtract {
    #[serde(default)]
    rows: Option<WireSelector>,
    #[serde(default)]
    fields: Option<Vec<WireField>>,
    #[serde(default)]
    limit: Option<u64>,
    #[serde(default)]
    cursor: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WireField {
    key: String,
    #[serde(default)]
    column: Option<String>,
    #[serde(default)]
    selector: Option<WireSelector>,
    #[serde(default)]
    nth: Option<u64>,
    /// Defaults to `text`, the common case, so a field can be just a key and
    /// where to find it.
    #[serde(default)]
    read: Option<String>,
    #[serde(default, rename = "type")]
    ty: Option<String>,
    #[serde(default)]
    required: Option<bool>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct WireEvents {
    after: u64,
    #[serde(default)]
    types: Option<Vec<String>>,
    #[serde(default)]
    limit: Option<u64>,
    #[serde(default)]
    wait_ms: Option<u64>,
}

/// Operations from the planned registry that are not available yet.
pub const PLANNED_OPS: &[&str] = &["capture", "inspect", "record", "artifact", "human"];
const PLANNED_PREDICATES: &[&str] = &["newTab"];
/// Keys whose value is a list. Anything else given as a list is refused (serde
/// would otherwise read a list as a struct, field by position).
const LIST_KEYS: &[&str] = &["steps", "of", "fields", "values", "modifiers", "types", "files"];

/// Collapse runs of Unicode whitespace to one space and trim the ends.
pub fn normalize_ws(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub fn valid_id(id: &str) -> bool {
    (1..=64).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
}

/// Path of the first list anywhere except as the value of a list-taking key
/// ([`LIST_KEYS`]). Items of those lists are checked the same way, so a list can
/// never stand in for an object at any depth.
fn misplaced_list(v: &Value, path: &str) -> Option<String> {
    match v {
        Value::Array(_) => Some(path.to_string()),
        Value::Object(m) => m.iter().find_map(|(k, child)| {
            let here = if path == "request" { k.clone() } else { format!("{path}.{k}") };
            match child {
                Value::Array(items) if LIST_KEYS.contains(&k.as_str()) => {
                    items.iter().enumerate().find_map(|(i, item)| misplaced_list(item, &format!("{here}[{i}]")))
                }
                _ => misplaced_list(child, &here),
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
    // S13 baseline: Luna put `id` inside batch steps six times; the field
    // list alone did not say where an ID goes.
    let hint = if text.starts_with("unknown field `id`") {
        " An `id` goes only on the request itself (one per call), never inside its arguments or a batch step."
    } else {
        ""
    };
    format!("The request is not valid JSON for this operation: {text}.{hint}")
}

/// Session and tab handles look like `s1` and `t1`.
fn valid_handle(h: &str, prefix: char) -> bool {
    h.len() >= 2 && h.len() <= 21 && h.starts_with(prefix) && h[1..].bytes().all(|b| b.is_ascii_digit())
}

/// Which parts of the request language this lifetime offers beyond the
/// default, chosen by the operator's switches (`runtime::Experiments`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Offered {
    /// `observe` takes `view: "page"`, which is also the view when none is
    /// named. Otherwise the word is refused like any unknown view.
    pub page_view: bool,
}

/// Parse and validate one request document, as every lifetime without
/// experiments reads it.
pub fn parse_request(input: &[u8]) -> Result<Request, RequestError> {
    parse_request_as(input, Offered::default())
}

/// [`parse_request`] for a lifetime that offers more.
pub fn parse_request_as(input: &[u8], offered: Offered) -> Result<Request, RequestError> {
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
    // parse. Lists are legal only under list-taking keys, so check the shape first.
    let shape: Value = serde_json::from_slice(input).map_err(|e| with_id(RequestError::invalid(serde_message(&e))))?;
    if let Some(path) = misplaced_list(&shape, "request") {
        return Err(with_id(RequestError::invalid(format!(
            "Expected an object, not a list, at `{path}`. Only {} take lists.",
            LIST_KEYS.iter().map(|k| format!("`{k}`")).collect::<Vec<_>>().join(", ")
        ))));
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
    let op = parse_op(&env.op, env.args, timeout, offered).map_err(tag)?;
    if matches!(op, Op::Describe(_) | Op::Request(_)) && (env.session.is_some() || env.tab.is_some()) {
        return Err(tag(RequestError::invalid(format!("`{}` does not take `session` or `tab`.", env.op))));
    }
    if matches!(op, Op::Session(_)) && env.tab.is_some() {
        return Err(tag(RequestError::invalid("`session` does not take `tab`.")));
    }
    Ok(Request { v: env.v, id: env.id, timeout, session: env.session, tab: env.tab, op })
}

fn parse_op(op: &str, args: &RawValue, timeout: Option<Duration>, offered: Offered) -> Result<Op, RequestError> {
    Ok(match op {
        "batch" => Op::Batch(parse_batch(parse_args(args)?, timeout.unwrap_or(limits::MAX_JOB_TIMEOUT), offered)?),
        "navigate" => Op::Page(Box::new(StepKind::Navigate(parse_navigate(parse_args(args)?)?))),
        "observe" => Op::Page(Box::new(StepKind::Observe(parse_observe(parse_args(args)?, offered)?))),
        "act" => Op::Page(Box::new(StepKind::Act(Box::new(parse_act(parse_args(args)?)?)))),
        "wait" => Op::Page(Box::new(StepKind::Wait(parse_wait(parse_args(args)?)?))),
        "extract" => Op::Page(Box::new(StepKind::Extract(parse_extract(parse_args(args)?)?))),
        "events" => Op::Page(Box::new(StepKind::Events(parse_events(parse_args(args)?)?))),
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
        "tab" => Op::Tab(parse_tab(parse_args(args)?)?),
        "dialog" => Op::Dialog(parse_dialog(parse_args(args)?)?),
        "file" => Op::File(parse_file(parse_args(args)?)?),
        other if PLANNED_OPS.contains(&other) => {
            return Err(RequestError::unsupported(format!("`{other}` is not available yet.")));
        }
        other => return Err(RequestError::invalid(format!("Unknown operation `{other}`."))),
    })
}

/// Grant names: what the operator called a file with `--upload NAME=PATH`.
pub fn valid_grant_name(n: &str) -> bool {
    let b = n.as_bytes();
    !b.is_empty()
        && b.len() <= 64
        && (b[0].is_ascii_lowercase() || b[0].is_ascii_digit())
        && b.iter().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, b'_' | b'.' | b'-'))
}

/// Transfer handles: downloads `d1`, printed PDFs `p1`.
fn valid_transfer_handle(h: &str) -> bool {
    valid_handle(h, 'd') || valid_handle(h, 'p')
}

/// A page range in Chrome's print syntax, kept small: `1-3,5`. Pages count
/// from 1, each range ascends, at most eight parts.
pub fn valid_page_ranges(s: &str) -> bool {
    if s.is_empty() || s.len() > 64 {
        return false;
    }
    let num = |p: &str| p.len() <= 5 && !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()) && p.parse::<u32>().is_ok_and(|n| n >= 1);
    let parts: Vec<&str> = s.split(',').collect();
    parts.len() <= 8
        && parts.iter().all(|p| match p.split_once('-') {
            None => num(p),
            Some((a, b)) => num(a) && num(b) && a.parse::<u32>().unwrap_or(0) <= b.parse::<u32>().unwrap_or(0),
        })
}

fn parse_file(w: WireFile) -> Result<FileArgs, RequestError> {
    // Fields each kind may use; others are errors, so a request never
    // silently drops part of what the caller meant.
    let allowed: &[&str] = match w.kind.as_str() {
        "upload" => &["target", "files"],
        "downloads" => &[],
        "cancel" => &["handle"],
        "collect" => &["handle", "name"],
        "printPdf" => &["pages", "paper", "landscape", "background"],
        "readPdf" => &["handle", "pages"],
        k => return Err(RequestError::invalid(format!("Unknown file kind `{k}`."))),
    };
    let given = [
        ("target", w.target.is_some()),
        ("files", w.files.is_some()),
        ("handle", w.handle.is_some()),
        ("name", w.name.is_some()),
        ("pages", w.pages.is_some()),
        ("paper", w.paper.is_some()),
        ("landscape", w.landscape.is_some()),
        ("background", w.background.is_some()),
    ];
    if let Some((f, _)) = given.iter().find(|(f, g)| *g && !allowed.contains(f)) {
        return Err(RequestError::invalid(format!("`{f}` does not apply to `{}`.", w.kind)));
    }
    let handle = |h: Option<String>, what: &str| -> Result<String, RequestError> {
        match h {
            Some(h) if valid_transfer_handle(&h) => Ok(h),
            Some(_) => Err(RequestError::invalid("`handle` must be a download (d1) or printed PDF (p1) handle.")),
            None => Err(RequestError::invalid(format!("`{}` needs `handle`: {what}.", w.kind))),
        }
    };
    let pages = |p: Option<String>| -> Result<Option<String>, RequestError> {
        match p {
            Some(p) if valid_page_ranges(&p) => Ok(Some(p)),
            Some(_) => Err(RequestError::invalid("`pages` must look like \"1-3,5\": page numbers from 1, at most eight parts.")),
            None => Ok(None),
        }
    };
    Ok(match w.kind.as_str() {
        "upload" => {
            let target = parse_selector(
                w.target.ok_or_else(|| {
                    RequestError::invalid("`upload` needs `target`: the file input, or the control that opens a file chooser.")
                })?,
                true,
            )?;
            let files = w
                .files
                .ok_or_else(|| RequestError::invalid("`upload` needs `files`: the names the operator granted (`describe` lists them)."))?;
            if files.is_empty() || files.len() > limits::MAX_UPLOAD_FILES {
                return Err(RequestError::invalid(format!("`files` must name 1 to {} granted files.", limits::MAX_UPLOAD_FILES)));
            }
            if let Some(bad) = files.iter().find(|f| !valid_grant_name(f)) {
                return Err(RequestError::invalid(format!(
                    "`{}` is not a grant name; `describe` lists the granted files.",
                    truncate_for_message(bad)
                )));
            }
            let mut seen = files.clone();
            seen.sort();
            seen.dedup();
            if seen.len() != files.len() {
                return Err(RequestError::invalid("`files` names the same file twice."));
            }
            FileArgs::Upload { target, files }
        }
        "downloads" => FileArgs::Downloads,
        "cancel" => {
            let h = handle(w.handle, "the download to stop")?;
            if !h.starts_with('d') {
                return Err(RequestError::invalid("Only a download (d1) can be cancelled."));
            }
            FileArgs::Cancel { handle: h }
        }
        "collect" => {
            let name = match w.name {
                Some(n) if n.is_empty() || n.len() > 200 => return Err(RequestError::invalid("`name` must be 1 to 200 bytes.")),
                n => n,
            };
            FileArgs::Collect { handle: handle(w.handle, "the download or printed PDF to keep")?, name }
        }
        "printPdf" => FileArgs::PrintPdf {
            pages: pages(w.pages)?,
            paper: match w.paper.as_deref() {
                None | Some("letter") => Paper::Letter,
                Some("a4") => Paper::A4,
                Some(_) => return Err(RequestError::invalid("`paper` is `letter` or `a4`.")),
            },
            landscape: w.landscape.unwrap_or(false),
            background: w.background.unwrap_or(true),
        },
        "readPdf" => FileArgs::ReadPdf { handle: handle(w.handle, "the PDF to read")?, pages: pages(w.pages)? },
        _ => unreachable!("kinds checked above"),
    })
}

fn truncate_for_message(s: &str) -> String {
    let mut end = s.len().min(40);
    while !s.is_char_boundary(end) {
        end -= 1;
    }
    s[..end].to_string()
}

fn parse_tab(w: WireTab) -> Result<TabArgs, RequestError> {
    if w.window.is_some() {
        return Err(RequestError::unsupported("Choosing a window is not available; use `newWindow` with `new`."));
    }
    let only_new = w.focus.is_some() || w.new_window.is_some() || w.url.is_some() || w.until.is_some();
    let args = match w.kind.as_str() {
        "list" => TabArgs::List,
        "focus" => TabArgs::Focus,
        "close" => TabArgs::Close,
        "new" => {
            if w.until.is_some() && w.url.is_none() {
                return Err(RequestError::invalid("`until` applies only with a `url`."));
            }
            if let Some(u) = &w.url
                && u.len() > limits::MAX_URL_BYTES
            {
                return Err(RequestError::invalid("The URL is too long."));
            }
            return Ok(TabArgs::New {
                focus: w.focus.unwrap_or(true),
                new_window: w.new_window.unwrap_or(false),
                url: w.url,
                until: parse_readiness(w.until.as_deref(), "until")?,
            });
        }
        "frames" | "windows" => {
            return Err(RequestError::unsupported(format!(
                "`{}` is not a separate kind: `list` shows windows; `observe` shows frames.",
                w.kind
            )));
        }
        k => return Err(RequestError::invalid(format!("Unknown tab kind `{k}`."))),
    };
    if only_new {
        return Err(RequestError::invalid("`focus`, `newWindow`, `url` and `until` apply only to `new`."));
    }
    Ok(args)
}

/// Dialog handles look like `g1`.
fn parse_dialog(w: WireDialog) -> Result<DialogArgs, RequestError> {
    let handle = |w: &WireDialog| -> Result<String, RequestError> {
        match &w.dialog {
            Some(h) if valid_handle(h, 'g') => Ok(h.clone()),
            Some(_) => Err(RequestError::invalid("`dialog` must be a dialog handle such as \"g1\".")),
            None => Err(RequestError::invalid(format!(
                "`{}` needs `dialog`: the handle `dialog_pending` or `info` gave, so a different dialog is never answered by mistake.",
                w.kind
            ))),
        }
    };
    match w.kind.as_str() {
        "info" => {
            if w.dialog.is_some() || w.text.is_some() {
                return Err(RequestError::invalid("`info` takes no other fields."));
            }
            Ok(DialogArgs::Info)
        }
        "accept" => {
            if let Some(t) = &w.text
                && t.len() > MAX_PROMPT_BYTES
            {
                return Err(RequestError::invalid(format!("`text` is longer than {MAX_PROMPT_BYTES} bytes.")));
            }
            Ok(DialogArgs::Accept { dialog: handle(&w)?, text: w.text })
        }
        "dismiss" => {
            if w.text.is_some() {
                return Err(RequestError::invalid("`text` applies only to `accept`."));
            }
            Ok(DialogArgs::Dismiss { dialog: handle(&w)? })
        }
        k => Err(RequestError::invalid(format!("Unknown dialog kind `{k}`."))),
    }
}

fn parse_batch(batch: WireBatch<'_>, budget: Duration, offered: Offered) -> Result<BatchArgs, RequestError> {
    let return_mode = match batch.return_mode.as_deref() {
        None | Some("last") => ReturnMode::Last,
        Some("summary") => ReturnMode::Summary,
        Some("all") => ReturnMode::All,
        Some(other) => {
            return Err(RequestError::invalid(format!("`return` must be \"last\", \"summary\" or \"all\", not {other:?}.")));
        }
    };
    if batch.steps.is_empty() || batch.steps.len() > limits::MAX_BATCH_STEPS {
        return Err(RequestError::invalid(format!("A batch needs between 1 and {} steps.", limits::MAX_BATCH_STEPS)));
    }
    let mut steps = Vec::with_capacity(batch.steps.len());
    for (i, ws) in batch.steps.into_iter().enumerate() {
        steps.push(parse_step(ws, budget, offered).map_err(|e| e.at_step(i))?);
    }
    Ok(BatchArgs { return_mode, steps })
}

fn parse_args<'a, T: Deserialize<'a>>(raw: &'a RawValue) -> Result<T, RequestError> {
    serde_json::from_str(raw.get()).map_err(|e| RequestError::invalid(serde_message(&e)))
}

fn parse_step(ws: WireStep<'_>, job_timeout: Duration, offered: Offered) -> Result<Step, RequestError> {
    let timeout = match ws.timeout_ms {
        None => None,
        Some(ms) if ms >= 1 && u128::from(ms) <= job_timeout.as_millis() => Some(Duration::from_millis(ms)),
        Some(_) => {
            return Err(RequestError::invalid("A step's `timeoutMs` must be at least 1 and no more than the job's timeout."));
        }
    };
    let kind = match ws.op.as_str() {
        "navigate" => StepKind::Navigate(parse_navigate(parse_args(ws.args)?)?),
        "observe" => StepKind::Observe(parse_observe(parse_args(ws.args)?, offered)?),
        "act" => StepKind::Act(Box::new(parse_act(parse_args(ws.args)?)?)),
        "wait" => StepKind::Wait(parse_wait(parse_args(ws.args)?)?),
        "extract" => StepKind::Extract(parse_extract(parse_args(ws.args)?)?),
        other => {
            return Err(RequestError::invalid(format!("Steps may use navigate, observe, act, wait or extract, not `{other}`.")));
        }
    };
    let when = ws.when.map(parse_predicate).transpose()?;
    Ok(Step { kind, timeout, when })
}

fn parse_navigate(w: WireNavigate) -> Result<NavigateArgs, RequestError> {
    let kind = match w.kind.as_str() {
        "go" => {
            let url = w.url.ok_or_else(|| RequestError::invalid("Navigation `go` needs a `url`."))?;
            if url.len() > limits::MAX_URL_BYTES {
                return Err(RequestError::invalid("The URL is too long."));
            }
            NavKind::Go(url)
        }
        k @ ("back" | "forward" | "reload" | "stop") => {
            if w.url.is_some() {
                return Err(RequestError::invalid(format!("Navigation `{k}` does not take a `url`.")));
            }
            if k == "stop" && w.until.is_some() {
                return Err(RequestError::invalid("Navigation `stop` does not take `until`: it waits for nothing to load."));
            }
            match k {
                "back" => NavKind::Back,
                "forward" => NavKind::Forward,
                "reload" => NavKind::Reload,
                _ => NavKind::Stop,
            }
        }
        k => return Err(RequestError::invalid(format!("Unknown navigation kind `{k}`."))),
    };
    let until = parse_readiness(w.until.as_deref(), "until")?;
    Ok(NavigateArgs { kind, until })
}

fn parse_readiness(v: Option<&str>, field: &str) -> Result<Readiness, RequestError> {
    match v {
        None | Some("domContentLoaded") => Ok(Readiness::DomContentLoaded),
        Some("load") => Ok(Readiness::Load),
        Some(other) => Err(RequestError::invalid(format!("`{field}` must be \"domContentLoaded\" or \"load\", not {other:?}."))),
    }
}

/// `r<digits>`.
fn parse_revision(s: &str, field: &str) -> Result<u64, RequestError> {
    s.strip_prefix('r')
        .filter(|d| (1..=20).contains(&d.len()) && d.bytes().all(|b| b.is_ascii_digit()))
        .and_then(|d| d.parse().ok())
        .ok_or_else(|| {
            RequestError::invalid(format!(
                "`{field}` must be a revision such as \"r12\": copy the `revision` of an earlier observe answer."
            ))
        })
}

/// `<letter><digits>+<digits>`, e.g. `r12+100` (views) or `x3+50` (extractions).
fn parse_cursor(s: &str, prefix: char) -> Result<(u64, usize), RequestError> {
    let bad = || RequestError::invalid("`cursor` must be the cursor returned by an earlier page.");
    let (head, off) = s.split_once('+').ok_or_else(bad)?;
    let n = head.strip_prefix(prefix).filter(|d| (1..=20).contains(&d.len())).and_then(|d| d.parse().ok()).ok_or_else(bad)?;
    let off = (1..=9).contains(&off.len()).then(|| off.parse().ok()).flatten().ok_or_else(bad)?;
    Ok((n, off))
}

fn parse_observe(w: WireObserve, offered: Offered) -> Result<ObserveArgs, RequestError> {
    // `find` names its own view, so `view` may be left out or be "find".
    // "semantic" is accepted too: a find answers in semantic records, and
    // agents often send both (benchmark: 17 of 178 finds), so refusing it
    // only cost a turn. Other views contradict `find` and are refused.
    if w.find.is_some() && w.view.as_deref().is_some_and(|v| v != "find" && v != "semantic") {
        return Err(RequestError::invalid("`find` is its own view: leave out `view` or set it to \"find\"."));
    }
    let view = match (w.view.as_deref(), &w.cursor) {
        (_, _) if w.find.is_some() => View::Find,
        (Some("find"), _) => return Err(RequestError::invalid("The find view needs `find`: the text to look for.")),
        (Some("semantic"), _) => View::Semantic,
        (Some("structure"), _) => View::Structure,
        (Some("text"), _) => View::Text,
        (Some("delta"), _) => View::Delta,
        (Some("page"), _) if offered.page_view => View::Page,
        (Some(v), _) => return Err(RequestError::invalid(format!("Unknown view `{v}`."))),
        // The stored revision decides what kind of records come back.
        (None, Some(_)) => View::Semantic,
        (None, None) if offered.page_view => View::Page,
        // S13 baseline: Opus left out `view` 19 times; name the usual choice.
        // S13 targeted runs: 26 of 27 such refusals had a `scope` alone.
        (None, None) if w.scope.is_some() => {
            return Err(RequestError::invalid(
                "A `scope` says which part to read; also give a `view` for it: \"semantic\" (controls, field values and status text, with refs) or \"text\".",
            ));
        }
        (None, None) => {
            return Err(RequestError::invalid(
                "`observe` needs a `view` (usually \"semantic\": controls, field values and status text, with refs; or \"text\"), a `find` text, or a `cursor` from an earlier answer.",
            ));
        }
    };
    // A budget above the maximum is reduced to it rather than refused: the
    // answer still says what it left out (`truncated`, `cursor`), and the S4
    // benchmark saw models lose a turn to this refusal (pre-S6).
    let max_bytes = clamped(w.max_bytes, limits::DEFAULT_OBSERVE_BYTES, limits::MIN_OBSERVE_BYTES, limits::MAX_OBSERVE_BYTES, "maxBytes")?;
    let max_nodes = clamped(w.max_nodes, limits::DEFAULT_OBSERVE_NODES, 1, limits::MAX_OBSERVE_NODES, "maxNodes")?;
    let find = match w.find {
        None => None,
        Some(f) => {
            let f = normalize_ws(&f);
            if f.is_empty() {
                return Err(RequestError::invalid("`find` needs some text to look for."));
            }
            if f.len() > limits::MAX_NAME_BYTES {
                return Err(RequestError::invalid(format!("`find` is at most {} bytes.", limits::MAX_NAME_BYTES)));
            }
            Some(f)
        }
    };
    let since = w.since.as_deref().map(|s| parse_revision(s, "since")).transpose()?;
    let cursor = w.cursor.as_deref().map(|c| parse_cursor(c, 'r')).transpose()?;
    let depth = match w.depth {
        None => None,
        Some(d) if d <= 64 => Some(d as u32),
        Some(_) => return Err(RequestError::invalid("`depth` must be between 0 and 64.")),
    };
    match view {
        View::Find if w.interactive.is_some() || w.depth.is_some() || w.since.is_some() || cursor.is_some() => {
            return Err(RequestError::invalid("The find view takes only `find`, `scope` and budgets."));
        }
        View::Text if w.max_nodes.is_some() || w.interactive.is_some() || w.depth.is_some() => {
            return Err(RequestError::invalid("`maxNodes`, `interactive` and `depth` apply only to record views."));
        }
        View::Page if w.interactive.is_some() || w.depth.is_some() => {
            return Err(RequestError::invalid("The page view shows everything: leave out `interactive` and `depth`."));
        }
        View::Text | View::Semantic | View::Structure | View::Page if since.is_some() => {
            // S13 targeted runs: 8 refusals asked a semantic view `since` a revision.
            return Err(RequestError::invalid(
                "`since` applies only to the delta view: {\"view\": \"delta\", \"since\": \"r…\"} lists what changed since that revision. For a full read, leave out `since`.",
            ));
        }
        View::Text if cursor.is_some() => {
            return Err(RequestError::invalid("`cursor` applies only to record views."));
        }
        View::Semantic if w.depth.is_some() => {
            return Err(RequestError::invalid("`depth` applies only to the structure view."));
        }
        View::Delta if since.is_none() => {
            return Err(RequestError::invalid("The delta view needs `since`: the revision to compare with."));
        }
        View::Delta if w.scope.is_some() || w.interactive.is_some() || w.depth.is_some() || cursor.is_some() => {
            return Err(RequestError::invalid("A delta uses its base revision's scope and filters; give only `since` and budgets."));
        }
        _ => {}
    }
    // A cursor continues a stored view; the view's own filters come from it.
    if cursor.is_some() && (w.scope.is_some() || w.interactive.is_some() || w.depth.is_some()) {
        return Err(RequestError::invalid("A `cursor` continues its stored view; do not repeat `scope`, `interactive` or `depth`."));
    }
    let scope = w.scope.map(|s| parse_selector(s, true)).transpose()?;
    Ok(ObserveArgs {
        view,
        include_text: w.interactive == Some(false),
        max_bytes,
        max_nodes,
        nodes_given: w.max_nodes.is_some(),
        scope,
        depth,
        since,
        cursor,
        find,
    })
}

/// Like [`bounded`], but a value above `max` is reduced to `max` (budgets,
/// where asking for more than allowed is harmless).
fn clamped(v: Option<u64>, default: usize, min: usize, max: usize, field: &str) -> Result<usize, RequestError> {
    bounded(v.map(|n| n.min(max as u64)), default, min, max, field)
}

fn bounded(v: Option<u64>, default: usize, min: usize, max: usize, field: &str) -> Result<usize, RequestError> {
    match v {
        None => Ok(default),
        Some(n) if n >= min as u64 && n <= max as u64 => Ok(n as usize),
        Some(_) => Err(RequestError::invalid(format!("`{field}` must be between {min} and {max}."))),
    }
}

fn parse_button(b: Option<&str>) -> Result<MouseButton, RequestError> {
    match b {
        None | Some("left") => Ok(MouseButton::Left),
        Some("right") => Ok(MouseButton::Right),
        Some("middle") => Ok(MouseButton::Middle),
        Some(o) => Err(RequestError::invalid(format!("`button` must be left, right or middle, not {o:?}."))),
    }
}

fn parse_modifiers(m: Option<Vec<String>>) -> Result<Modifiers, RequestError> {
    let mut out = Modifiers::default();
    for k in m.unwrap_or_default() {
        let slot = match k.as_str() {
            "Alt" => &mut out.alt,
            "Control" => &mut out.control,
            "Meta" => &mut out.meta,
            "Shift" => &mut out.shift,
            o => return Err(RequestError::invalid(format!("Unknown modifier {o:?}; use Alt, Control, Meta or Shift."))),
        };
        if *slot {
            return Err(RequestError::invalid(format!("Modifier {k} is listed twice.")));
        }
        *slot = true;
    }
    Ok(out)
}

fn parse_act(w: WireAct) -> Result<ActArgs, RequestError> {
    let return_given = w.return_mode.is_some();
    let return_mode = match w.return_mode.as_deref() {
        None | Some("summary") => ActReturn::Summary,
        Some("none") => ActReturn::None,
        Some("delta") => ActReturn::Delta,
        Some(other) => return Err(RequestError::invalid(format!("Unknown `return` mode {other:?}."))),
    };
    let since = w.since.as_deref().map(|s| parse_revision(s, "since")).transpose()?;
    if since.is_some() && return_mode != ActReturn::Delta {
        return Err(RequestError::invalid("`since` applies only with `return: \"delta\"`."));
    }
    let kind = w.kind.as_str();
    // Which optional fields each action accepts. Anything else is an error, so a
    // misplaced field never silently does nothing.
    let allowed: &[&str] = match kind {
        "click" => &["button", "modifiers"],
        "doubleClick" => &["modifiers"],
        "fill" | "type" => &["text"],
        "check" => &["checked"],
        "select" => &["values"],
        "key" => &["key"],
        "pointer" => &["steps"],
        "scroll" => &["dx", "dy", "to"],
        "drag" => &["to"],
        "hover" | "focus" | "tap" | "clear" => &[],
        k => return Err(RequestError::invalid(format!("Unknown action `{k}`."))),
    };
    let given: [(&str, bool); 9] = [
        ("text", w.text.is_some()),
        ("button", w.button.is_some()),
        ("modifiers", w.modifiers.is_some()),
        ("checked", w.checked.is_some()),
        ("values", w.values.is_some()),
        ("key", w.key.is_some()),
        ("steps", w.steps.is_some()),
        ("dx", w.dx.is_some() || w.dy.is_some()),
        ("to", w.to.is_some()),
    ];
    for (field, present) in given {
        let field_ok = allowed.contains(&field) || (field == "dx" && allowed.contains(&"dy"));
        if present && !field_ok {
            let shown = if field == "dx" { "dx/dy" } else { field };
            return Err(RequestError::invalid(format!("`{shown}` is not used by `{kind}`.")));
        }
    }
    let action = match kind {
        "click" => Action::Click { button: parse_button(w.button.as_deref())?, modifiers: parse_modifiers(w.modifiers)? },
        "doubleClick" => Action::DoubleClick { modifiers: parse_modifiers(w.modifiers)? },
        "hover" => Action::Hover,
        "focus" => Action::Focus,
        "tap" => Action::Tap,
        "clear" => Action::Clear,
        "fill" => {
            let text = w.text.ok_or_else(|| RequestError::invalid("`fill` needs `text`."))?;
            if text.len() > limits::MAX_FILL_BYTES {
                return Err(RequestError::invalid(format!("`text` may be at most {} bytes.", limits::MAX_FILL_BYTES)));
            }
            Action::Fill { text }
        }
        "type" => {
            let text = w.text.ok_or_else(|| RequestError::invalid("`type` needs `text`."))?;
            if text.is_empty() || text.len() > limits::MAX_TYPE_BYTES {
                return Err(RequestError::invalid(format!("`text` must be 1 to {} bytes.", limits::MAX_TYPE_BYTES)));
            }
            Action::Type { text }
        }
        "check" => Action::Check { checked: w.checked.unwrap_or(true) },
        "select" => {
            let values = w.values.ok_or_else(|| RequestError::invalid("`select` needs `values`: the exact option values or labels."))?;
            if values.is_empty() || values.len() > limits::MAX_SELECT_VALUES {
                return Err(RequestError::invalid(format!("`values` needs 1 to {} entries.", limits::MAX_SELECT_VALUES)));
            }
            if values.iter().any(|v| v.len() > limits::MAX_NAME_BYTES) {
                return Err(RequestError::invalid("An option value is too long."));
            }
            Action::Select { values }
        }
        "key" => {
            let key = w.key.ok_or_else(|| RequestError::invalid("`key` needs `key`, such as \"Enter\" or \"Control+A\"."))?;
            crate::browser::keys::parse_chord(&key).map_err(RequestError::invalid)?;
            Action::Key { chord: key }
        }
        "pointer" => {
            let steps = w.steps.ok_or_else(|| RequestError::invalid("`pointer` needs `steps`."))?;
            if steps.is_empty() || steps.len() > limits::MAX_POINTER_STEPS {
                return Err(RequestError::invalid(format!("`steps` needs 1 to {} entries.", limits::MAX_POINTER_STEPS)));
            }
            let mut out = Vec::with_capacity(steps.len());
            for s in steps {
                let kind = match s.kind.as_str() {
                    "down" => PointerKind::Down,
                    "move" => PointerKind::Move,
                    "up" => PointerKind::Up,
                    o => return Err(RequestError::invalid(format!("Pointer step kind must be down, move or up, not {o:?}."))),
                };
                let frac = |v: Option<f64>, f: &str| -> Result<f64, RequestError> {
                    match v {
                        None => Ok(0.5),
                        Some(x) if x.is_finite() && (0.0..=1.0).contains(&x) => Ok(x),
                        Some(_) => Err(RequestError::invalid(format!("Pointer `{f}` is a fraction of the target's box, from 0 to 1."))),
                    }
                };
                out.push(PointerStep { kind, x: frac(s.x, "x")?, y: frac(s.y, "y")?, button: parse_button(s.button.as_deref())? });
            }
            Action::Pointer { steps: out }
        }
        "scroll" => {
            let (dx, dy) = (w.dx.unwrap_or(0), w.dy.unwrap_or(0));
            if dx.abs() > limits::MAX_SCROLL_DELTA || dy.abs() > limits::MAX_SCROLL_DELTA {
                return Err(RequestError::invalid(format!("`dx` and `dy` must be within ±{}.", limits::MAX_SCROLL_DELTA)));
            }
            let to = w.to.map(|t| parse_selector(t, true)).transpose()?;
            match (to.is_some(), dx != 0 || dy != 0) {
                // S13 baseline: Haiku sent both six times; say which to drop.
                (true, true) => {
                    return Err(RequestError::invalid(
                        "`scroll` takes `to` or `dx`/`dy`, not both. With `to`, leave out `dx` and `dy`: Schlub scrolls until the element exists.",
                    ));
                }
                // S13 targeted runs: Haiku sent a target with `dy: 0` 12 times,
                // to bring the element into view before acting on it.
                (false, false) => {
                    return Err(RequestError::invalid(
                        "`scroll` needs `to` (scroll until found) or a non-zero `dx`/`dy`. Other actions bring their target into view themselves, so a click or fill needs no scroll first.",
                    ));
                }
                _ => {}
            }
            Action::Scroll { dx, dy, to }
        }
        "drag" => Action::Drag { to: parse_selector(w.to.ok_or_else(|| RequestError::invalid("`drag` needs `to`."))?, true)? },
        _ => unreachable!("kind checked above"),
    };
    let target = w.target.map(|t| parse_selector(t, true)).transpose()?;
    if target.is_none() && !matches!(action, Action::Key { .. } | Action::Scroll { .. }) {
        return Err(RequestError::invalid("An action needs a `target`."));
    }
    let expect = w.expect.map(parse_predicate).transpose()?;
    Ok(ActArgs { action, target, expect, return_mode, return_given, since })
}

/// Parse a selector. `allow_within` is false for the inside of a `within`.
fn parse_selector(w: WireSelector, allow_within: bool) -> Result<Selector, RequestError> {
    let frame = match w.frame {
        None => None,
        Some(_) if !allow_within => {
            return Err(RequestError::invalid("`frame` belongs on the outer target; its `within` is in the same frame."));
        }
        Some(_) if w.reference.is_some() => return Err(RequestError::invalid("A `ref` already names its frame; `frame` does not apply.")),
        Some(f) => {
            let ok = f.len() >= 2 && f.len() <= 21 && f.starts_with('f') && f[1..].bytes().all(|b| b.is_ascii_digit());
            if !ok {
                return Err(RequestError::invalid("A `frame` looks like \"f2\", as observations show it."));
            }
            Some(f)
        }
    };
    let forms = usize::from(w.reference.is_some())
        + usize::from(w.role.is_some())
        + usize::from(w.label.is_some())
        + usize::from(w.text.is_some())
        + usize::from(w.css.is_some());
    if forms != 1 {
        return Err(RequestError::invalid("A target needs exactly one of `ref`, `role`, `label`, `text` or `css`."));
    }
    if (w.name.is_some() || w.has_text.is_some()) && w.role.is_none() {
        return Err(RequestError::invalid("`name` and `hasText` are only allowed together with `role`."));
    }
    let within = match w.within {
        None => None,
        Some(_) if !allow_within => return Err(RequestError::invalid("`within` cannot be nested.")),
        Some(inner) => Some(Box::new(parse_selector(*inner, false)?)),
    };
    let kind = if let Some(r) = w.reference {
        let ok = r.len() >= 2 && r.len() <= 21 && r.starts_with('e') && r[1..].bytes().all(|b| b.is_ascii_digit());
        if !ok {
            return Err(RequestError::invalid("A `ref` looks like \"e12\"."));
        }
        if within.is_some() {
            return Err(RequestError::invalid("A `ref` already names one element; `within` does not apply."));
        }
        SelectorKind::Ref(r)
    } else if let Some(role) = w.role {
        let ok = (1..=40).contains(&role.len()) && role.bytes().all(|b| b.is_ascii_alphabetic());
        if !ok {
            return Err(RequestError::invalid("`role` must be an accessibility role name such as \"button\"."));
        }
        let name = w.name.map(|n| checked_text(&n, "name")).transpose()?;
        let has_text = w.has_text.map(|n| checked_text(&n, "hasText")).transpose()?;
        SelectorKind::Role { role, name, has_text }
    } else if let Some(l) = w.label {
        SelectorKind::Label(checked_text(&l, "label")?)
    } else if let Some(t) = w.text {
        SelectorKind::Text(checked_text(&t, "text")?)
    } else {
        let css = w.css.unwrap_or_default();
        if css.trim().is_empty() || css.len() > limits::MAX_CSS_BYTES {
            return Err(RequestError::invalid(format!("`css` must be non-empty and at most {} bytes.", limits::MAX_CSS_BYTES)));
        }
        SelectorKind::Css(css)
    };
    Ok(Selector { kind, within, frame })
}

fn checked_text(s: &str, field: &str) -> Result<String, RequestError> {
    let n = normalize_ws(s);
    if n.is_empty() || n.len() > limits::MAX_NAME_BYTES {
        return Err(RequestError::invalid(format!("`{field}` must be non-empty and at most {} bytes.", limits::MAX_NAME_BYTES)));
    }
    Ok(n)
}

fn parse_predicate(w: WirePredicate) -> Result<Predicate, RequestError> {
    let p = parse_predicate_at(w, 0)?;
    let leaves = count_leaves(&p);
    if leaves > limits::MAX_PREDICATE_LEAVES {
        return Err(RequestError::invalid(format!("A condition may have at most {} leaves.", limits::MAX_PREDICATE_LEAVES)));
    }
    Ok(p)
}

fn count_leaves(p: &Predicate) -> usize {
    match p {
        Predicate::All(v) | Predicate::Any(v) => v.iter().map(count_leaves).sum(),
        _ => 1,
    }
}

fn parse_predicate_at(w: WirePredicate, depth: usize) -> Result<Predicate, RequestError> {
    let kind = w.kind.clone();
    // Fields each kind may use; others are errors.
    let allowed: &[&str] = match kind.as_str() {
        "visible" | "hidden" => &["target"],
        "enabled" | "checked" => &["target", "value"],
        "textEquals" => &["target", "text"],
        "count" => &["target", "equals", "min", "max"],
        "urlMatches" => &["origin", "pathPrefix"],
        "documentReady" => &["state"],
        "dialog" => &[],
        "changedSince" => &["revision"],
        "downloadComplete" => &["download"],
        "all" | "any" => &["of"],
        k if PLANNED_PREDICATES.contains(&k) => {
            return Err(RequestError::unsupported(format!("The `{k}` condition is not available yet.")));
        }
        k => return Err(RequestError::invalid(format!("Unknown condition `{k}`."))),
    };
    let given = [
        ("target", w.target.is_some()),
        ("value", w.value.is_some()),
        ("text", w.text.is_some()),
        ("equals", w.equals.is_some()),
        ("min", w.min.is_some()),
        ("max", w.max.is_some()),
        ("origin", w.origin.is_some()),
        ("pathPrefix", w.path_prefix.is_some()),
        ("state", w.state.is_some()),
        ("revision", w.revision.is_some()),
        ("download", w.download.is_some()),
        ("of", w.of.is_some()),
    ];
    for (field, present) in given {
        if present && !allowed.contains(&field) {
            return Err(RequestError::invalid(format!("`{field}` is not used by the `{kind}` condition.")));
        }
    }
    let target = |t: Option<WireSelector>| -> Result<Selector, RequestError> {
        parse_selector(t.ok_or_else(|| RequestError::invalid(format!("The `{kind}` condition needs a `target`.")))?, true)
    };
    Ok(match kind.as_str() {
        "visible" => Predicate::Visible(target(w.target)?),
        "hidden" => Predicate::Hidden(target(w.target)?),
        "enabled" => Predicate::Enabled(target(w.target)?, w.value.unwrap_or(true)),
        "checked" => Predicate::Checked(target(w.target)?, w.value.unwrap_or(true)),
        "textEquals" => {
            let text = w.text.ok_or_else(|| RequestError::invalid("`textEquals` needs `text`."))?;
            if text.len() > limits::MAX_NAME_BYTES {
                return Err(RequestError::invalid("`text` is too long."));
            }
            Predicate::TextEquals(target(w.target)?, normalize_ws(&text))
        }
        "count" => {
            let (min, max) = match (w.equals, w.min, w.max) {
                (Some(e), None, None) => (Some(e), Some(e)),
                (None, None, None) => return Err(RequestError::invalid("`count` needs `equals`, `min` or `max`.")),
                (None, min, max) => (min, max),
                _ => return Err(RequestError::invalid("`count` takes `equals`, or `min` and/or `max`, not both.")),
            };
            if let (Some(a), Some(b)) = (min, max)
                && a > b
            {
                return Err(RequestError::invalid("`min` is larger than `max`."));
            }
            Predicate::Count { target: target(w.target)?, min, max }
        }
        "downloadComplete" => match w.download {
            None => Predicate::DownloadComplete(None),
            Some(d) if valid_handle(&d, 'd') => Predicate::DownloadComplete(Some(d)),
            Some(_) => return Err(RequestError::invalid("`download` must be a download handle such as \"d1\".")),
        },
        "urlMatches" => {
            if w.origin.is_none() && w.path_prefix.is_none() {
                return Err(RequestError::invalid("`urlMatches` needs `origin` and/or `pathPrefix`."));
            }
            let origin = match w.origin {
                None => None,
                Some(o) => Some(
                    crate::policy::exact_origin(&o)
                        .ok_or_else(|| RequestError::invalid("`origin` must be an exact origin such as \"https://example.test\"."))?,
                ),
            };
            let path_prefix = match w.path_prefix {
                None => None,
                Some(p) if p.starts_with('/') && p.len() <= limits::MAX_URL_BYTES => Some(p),
                Some(_) => return Err(RequestError::invalid("`pathPrefix` must start with \"/\".")),
            };
            Predicate::UrlMatches { origin, path_prefix }
        }
        "documentReady" => Predicate::DocumentReady(parse_readiness(w.state.as_deref(), "state")?),
        "dialog" => Predicate::Dialog,
        "changedSince" => Predicate::ChangedSince(parse_revision(
            &w.revision.ok_or_else(|| RequestError::invalid("`changedSince` needs `revision`."))?,
            "revision",
        )?),
        _ => {
            // all / any
            if depth + 1 > limits::MAX_PREDICATE_DEPTH {
                return Err(RequestError::invalid(format!("`all` and `any` may nest at most {} levels.", limits::MAX_PREDICATE_DEPTH)));
            }
            let of = w.of.ok_or_else(|| RequestError::invalid(format!("`{kind}` needs `of`: a list of conditions.")))?;
            if of.is_empty() {
                return Err(RequestError::invalid(format!("`{kind}` needs at least one condition.")));
            }
            let parts = of.into_iter().map(|c| parse_predicate_at(c, depth + 1)).collect::<Result<Vec<_>, _>>()?;
            if kind == "all" { Predicate::All(parts) } else { Predicate::Any(parts) }
        }
    })
}

fn parse_wait(w: WireWait) -> Result<WaitArgs, RequestError> {
    let stable = match w.stable_ms {
        None => None,
        Some(ms) if ms >= 1 && u128::from(ms) <= limits::MAX_STABLE.as_millis() => Some(Duration::from_millis(ms)),
        Some(_) => return Err(RequestError::invalid(format!("`stableMs` must be between 1 and {}.", limits::MAX_STABLE.as_millis()))),
    };
    Ok(WaitArgs { until: parse_predicate(w.until)?, stable })
}

fn parse_extract(w: WireExtract) -> Result<ExtractArgs, RequestError> {
    let cursor = w.cursor.as_deref().map(|c| parse_cursor(c, 'x')).transpose()?;
    let limit = bounded(w.limit, limits::DEFAULT_EXTRACT_ROWS, 1, limits::MAX_EXTRACT_ROWS, "limit")?;
    // A cursor continues a frozen extraction: its rows and fields come from it.
    let (rows, wire_fields) = match (cursor, w.rows, w.fields) {
        (Some(c), None, None) => return Ok(ExtractArgs { rows: None, fields: Vec::new(), limit, cursor: Some(c) }),
        (Some(_), _, _) => {
            return Err(RequestError::invalid("A `cursor` continues its stored extraction; do not repeat `rows` or `fields`."));
        }
        (None, Some(r), Some(f)) => (r, f),
        (None, _, _) => {
            return Err(RequestError::invalid("`extract` needs `rows` and `fields`, or a `cursor` from an earlier extraction."));
        }
    };
    if wire_fields.is_empty() || wire_fields.len() > limits::MAX_EXTRACT_FIELDS {
        return Err(RequestError::invalid(format!("`fields` needs 1 to {} entries.", limits::MAX_EXTRACT_FIELDS)));
    }
    let rows = parse_selector(rows, true)?;
    if rows.is_ref() {
        return Err(RequestError::invalid("`rows` must match a set of elements (role, text or css), not one ref."));
    }
    let mut fields = Vec::with_capacity(wire_fields.len());
    let mut keys = std::collections::HashSet::new();
    for f in wire_fields {
        let key_ok = (1..=64).contains(&f.key.len()) && f.key.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_');
        if !key_ok {
            return Err(RequestError::invalid("A field `key` must be 1-64 letters, digits or underscores."));
        }
        if !keys.insert(f.key.clone()) {
            return Err(RequestError::invalid(format!("Field key `{}` is used twice.", f.key)));
        }
        let read = match f.read.as_deref().unwrap_or("text") {
            "text" => FieldRead::Text,
            "href" => FieldRead::Href,
            "checked" => FieldRead::Checked,
            "selected" => FieldRead::Selected,
            "accessibleName" => FieldRead::AccessibleName,
            o => return Err(RequestError::invalid(format!("`read` must be text, href, checked, selected or accessibleName, not {o:?}."))),
        };
        let ty = match f.ty.as_deref() {
            None => match read {
                FieldRead::Href => FieldType::Url,
                FieldRead::Checked | FieldRead::Selected => FieldType::Boolean,
                _ => FieldType::String,
            },
            Some("string") => FieldType::String,
            Some("url") => FieldType::Url,
            Some("integer") => FieldType::Integer,
            Some("boolean") => FieldType::Boolean,
            Some(o) => return Err(RequestError::invalid(format!("`type` must be string, url, integer or boolean, not {o:?}."))),
        };
        let compatible = match read {
            FieldRead::Checked | FieldRead::Selected => ty == FieldType::Boolean,
            FieldRead::Href => matches!(ty, FieldType::Url | FieldType::String),
            FieldRead::Text | FieldRead::AccessibleName => ty != FieldType::Url || read == FieldRead::Text,
        };
        if !compatible {
            return Err(RequestError::invalid(format!("Field `{}`: this `read` cannot produce that `type`.", f.key)));
        }
        let selector = f.selector.map(|s| parse_selector(s, false)).transpose()?;
        if selector.as_ref().is_some_and(Selector::is_ref) {
            return Err(RequestError::invalid("A field selector is relative to its row; a `ref` cannot be."));
        }
        if let Some(c) = &f.column
            && (c.trim().is_empty() || c.len() > limits::MAX_NAME_BYTES)
        {
            return Err(RequestError::invalid(format!(
                "Field `{}`: `column` must be a header name of 1 to {} bytes.",
                f.key,
                limits::MAX_NAME_BYTES
            )));
        }
        let nth = match f.nth {
            None => None,
            Some(_) if selector.is_none() => {
                return Err(RequestError::invalid(format!(
                    "Field `{}`: `nth` picks among `selector` matches, so it needs a `selector`.",
                    f.key
                )));
            }
            Some(n) if n > limits::MAX_FIELD_NTH as u64 => {
                return Err(RequestError::invalid(format!("Field `{}`: `nth` must be at most {}.", f.key, limits::MAX_FIELD_NTH)));
            }
            Some(n) => Some(n as usize),
        };
        let column = f.column.map(|c| normalize_ws(&c));
        fields.push(Field { key: f.key, column, selector, nth, read, ty, required: f.required.unwrap_or(false) });
    }
    Ok(ExtractArgs { rows: Some(rows), fields, limit, cursor })
}

fn parse_events(w: WireEvents) -> Result<EventsArgs, RequestError> {
    let types = w.types.unwrap_or_default();
    for t in &types {
        if !EVENT_TYPES.contains(&t.as_str()) {
            return Err(RequestError::invalid(format!("Unknown event type {t:?}. Types: {}.", EVENT_TYPES.join(", "))));
        }
    }
    let limit = bounded(w.limit, limits::DEFAULT_EVENTS_LIMIT, 1, limits::MAX_EVENTS_LIMIT, "limit")?;
    let wait = match w.wait_ms {
        None => Duration::ZERO,
        Some(ms) if u128::from(ms) <= limits::MAX_EVENTS_WAIT.as_millis() => Duration::from_millis(ms),
        Some(_) => return Err(RequestError::invalid(format!("`waitMs` must be at most {}.", limits::MAX_EVENTS_WAIT.as_millis()))),
    };
    Ok(EventsArgs { after: w.after, types, limit, wait })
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

    /// The request mistakes the S13 baseline and targeted runs saw most often
    /// are still refused (no typed request changed), with a message that
    /// names the fix.
    #[test]
    fn frequent_request_mistakes_name_their_fix() {
        let one = |op: &str, args: &str| err(&format!(r#"{{"v":1,"id":"a","op":"{op}","args":{args}}}"#)).message;
        let m = one("observe", r#"{"scope":{"role":"region","name":"Billing"}}"#);
        assert!(m.contains("also give a `view`") && m.contains("semantic"), "{m}");
        let m = one("observe", "{}");
        assert!(m.contains("needs a `view`"), "{m}");
        let m = one("observe", r#"{"view":"semantic","since":"r2"}"#);
        assert!(m.contains(r#""view": "delta""#) && m.contains("leave out `since`"), "{m}");
        let m = one("act", r#"{"kind":"scroll","target":{"ref":"e1"},"dy":0}"#);
        assert!(m.contains("no scroll first"), "{m}");
        let m = one("act", r#"{"kind":"scroll","to":{"text":"x"},"dy":300}"#);
        assert!(m.contains("not both"), "{m}");
        let m = err(&job(r#"{"op":"act","args":{"id":"x","kind":"click","target":{"ref":"e1"}}}"#)).message;
        assert!(m.contains("An `id` goes only on the request itself"), "{m}");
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
        assert_eq!(a.target, Some(Selector::new(SelectorKind::Role { role: "button".into(), name: Some("Save".into()), has_text: None })));
    }

    /// S4b: `tab`, `dialog` and `navigate stop`, with their refusals.
    #[test]
    fn parses_tabs_dialogs_and_stop() {
        let p = |s: &str| parse_request(s.as_bytes()).map(|r| r.op);
        assert!(matches!(p(r#"{"v":1,"id":"a","op":"tab","args":{"kind":"list"}}"#), Ok(Op::Tab(TabArgs::List))));
        match p(r#"{"v":1,"id":"a","op":"tab","args":{"kind":"new","url":"http://a/","newWindow":true}}"#) {
            Ok(Op::Tab(TabArgs::New { focus: true, new_window: true, url: Some(u), .. })) => assert_eq!(u, "http://a/"),
            other => panic!("{other:?}"),
        }
        assert!(matches!(p(r#"{"v":1,"id":"a","op":"tab","tab":"t2","args":{"kind":"focus"}}"#), Ok(Op::Tab(TabArgs::Focus))));
        // Options of `new` elsewhere, `until` without a URL, window choice.
        assert_eq!(err(r#"{"v":1,"id":"a","op":"tab","args":{"kind":"focus","focus":true}}"#).code, ErrorCode::InvalidRequest);
        assert_eq!(err(r#"{"v":1,"id":"a","op":"tab","args":{"kind":"new","until":"load"}}"#).code, ErrorCode::InvalidRequest);
        assert_eq!(err(r#"{"v":1,"id":"a","op":"tab","args":{"kind":"list","window":"w1"}}"#).code, ErrorCode::Unsupported);
        assert_eq!(err(r#"{"v":1,"id":"a","op":"tab","args":{"kind":"switch"}}"#).code, ErrorCode::InvalidRequest);
        // Dialogs: answering needs the handle; text only when accepting.
        assert!(matches!(p(r#"{"v":1,"id":"a","op":"dialog","args":{"kind":"info"}}"#), Ok(Op::Dialog(DialogArgs::Info))));
        assert!(matches!(
            p(r#"{"v":1,"id":"a","op":"dialog","args":{"kind":"accept","dialog":"g3","text":"x"}}"#),
            Ok(Op::Dialog(DialogArgs::Accept { .. }))
        ));
        assert_eq!(err(r#"{"v":1,"id":"a","op":"dialog","args":{"kind":"accept"}}"#).code, ErrorCode::InvalidRequest);
        assert_eq!(err(r#"{"v":1,"id":"a","op":"dialog","args":{"kind":"dismiss","dialog":"e3"}}"#).code, ErrorCode::InvalidRequest);
        assert_eq!(
            err(r#"{"v":1,"id":"a","op":"dialog","args":{"kind":"dismiss","dialog":"g1","text":"x"}}"#).code,
            ErrorCode::InvalidRequest
        );
        assert_eq!(err(r#"{"v":1,"id":"a","op":"dialog","args":{"kind":"info","dialog":"g1"}}"#).code, ErrorCode::InvalidRequest);
        let long = "x".repeat(MAX_PROMPT_BYTES + 1);
        assert_eq!(
            err(&format!(r#"{{"v":1,"id":"a","op":"dialog","args":{{"kind":"accept","dialog":"g1","text":"{long}"}}}}"#)).code,
            ErrorCode::InvalidRequest
        );
        // Stop: a navigation kind of its own, without url or until.
        assert!(parse_request(job(r#"{"op":"navigate","args":{"kind":"stop"}}"#).as_bytes()).is_ok());
        assert_eq!(err(&job(r#"{"op":"navigate","args":{"kind":"stop","until":"load"}}"#)).code, ErrorCode::InvalidRequest);
        // Neither is a batch step.
        assert_eq!(err(&job(r#"{"op":"tab","args":{"kind":"list"}}"#)).code, ErrorCode::InvalidRequest);
    }

    /// A refusal at one step says that no step ran (S13: Luna read
    /// `"step": 3` as "only step 3 failed" and sent it alone).
    #[test]
    fn a_refused_step_says_the_whole_batch_did_not_run() {
        let fill = r#"{"op":"act","args":{"kind":"fill","target":{"label":"A"},"text":"x"}}"#;
        let bad = r#"{"op":"act","args":{"kind":"click","target":{"label":"Save"},"id":"save"}}"#;
        let e = err(&job(&format!("{fill},{fill},{bad}")));
        assert_eq!((e.code, e.step), (ErrorCode::InvalidRequest, Some(2)));
        assert!(
            e.message.contains("unknown field `id`") && e.message.contains("never inside its arguments or a batch step"),
            "{}",
            e.message
        );
        assert!(
            e.message.contains("No step ran") && e.message.contains("step 2") && e.message.contains("all its steps again"),
            "{}",
            e.message
        );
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
        // Planned forms are unsupported (not invalid), so callers can tell
        // "not yet" from "wrong".
        assert_eq!(err(&job(r#"{"op":"wait","args":{"until":{"kind":"newTab"}}}"#)).code, ErrorCode::Unsupported);
        // Frame-scoped targets (S4b): a frame handle on the outer target only.
        assert!(parse_request(job(r#"{"op":"act","args":{"kind":"click","target":{"role":"button","frame":"f1"}}}"#).as_bytes()).is_ok());
        assert_eq!(err(&job(r#"{"op":"act","args":{"kind":"click","target":{"ref":"e1","frame":"f1"}}}"#)).code, ErrorCode::InvalidRequest);
        assert_eq!(
            err(&job(r#"{"op":"act","args":{"kind":"click","target":{"role":"button","frame":"x"}}}"#)).code,
            ErrorCode::InvalidRequest
        );
        assert_eq!(
            err(&job(r#"{"op":"act","args":{"kind":"click","target":{"role":"button","within":{"role":"form","frame":"f1"}}}}"#)).code,
            ErrorCode::InvalidRequest
        );
        // S4c: `file` is available; a malformed one is invalid, `readPdf` parses
        // (and is refused by the controller as unsupported, see docs/s4c.md).
        assert_eq!(err(r#"{"v":1,"id":"a","op":"file","args":{}}"#).code, ErrorCode::InvalidRequest);
        assert_eq!(err(r#"{"v":1,"id":"a","op":"file","args":{"kind":"upload","files":["a"]}}"#).code, ErrorCode::InvalidRequest);
        assert_eq!(
            err(r#"{"v":1,"id":"a","op":"file","args":{"kind":"upload","target":{"label":"F"},"files":["../x"]}}"#).code,
            ErrorCode::InvalidRequest
        );
        assert_eq!(
            err(r#"{"v":1,"id":"a","op":"file","args":{"kind":"upload","target":{"label":"F"},"files":["a","a"]}}"#).code,
            ErrorCode::InvalidRequest
        );
        assert_eq!(err(r#"{"v":1,"id":"a","op":"file","args":{"kind":"collect","handle":"x1"}}"#).code, ErrorCode::InvalidRequest);
        assert_eq!(err(r#"{"v":1,"id":"a","op":"file","args":{"kind":"cancel","handle":"p1"}}"#).code, ErrorCode::InvalidRequest);
        assert_eq!(err(r#"{"v":1,"id":"a","op":"file","args":{"kind":"printPdf","pages":"3-1"}}"#).code, ErrorCode::InvalidRequest);
        assert_eq!(err(r#"{"v":1,"id":"a","op":"file","args":{"kind":"printPdf","pages":"0"}}"#).code, ErrorCode::InvalidRequest);
        assert_eq!(err(r#"{"v":1,"id":"a","op":"file","args":{"kind":"downloads","handle":"d1"}}"#).code, ErrorCode::InvalidRequest);
        assert!(parse_request(br#"{"v":1,"id":"a","op":"file","args":{"kind":"printPdf","pages":"1-2,4","paper":"a4"}}"#).is_ok());
        assert!(parse_request(br#"{"v":1,"id":"a","op":"file","args":{"kind":"readPdf","handle":"d2"}}"#).is_ok());
        assert!(parse_request(job(r#"{"op":"wait","args":{"until":{"kind":"downloadComplete","download":"d1"}}}"#).as_bytes()).is_ok());
        assert_eq!(
            err(&job(r#"{"op":"wait","args":{"until":{"kind":"downloadComplete","download":"p1"}}}"#)).code,
            ErrorCode::InvalidRequest
        );
        // S3 forms that used to be planned are now accepted.
        assert!(parse_request(job(r#"{"op":"observe","args":{"view":"delta","since":"r1"}}"#).as_bytes()).is_ok());
        assert!(parse_request(job(r#"{"op":"act","args":{"kind":"drag","target":{"ref":"e1"},"to":{"ref":"e2"}}}"#).as_bytes()).is_ok());
        assert!(parse_request(job(r##"{"op":"act","args":{"kind":"click","target":{"css":"#a"}}}"##).as_bytes()).is_ok());
        let nav_when = r#"{"op":"navigate","args":{"kind":"go","url":"http://a/"},"when":{"kind":"visible","target":{"text":"Go"}}}"#;
        assert!(parse_request(job(nav_when).as_bytes()).is_ok());
        // Events are a single operation, never a batch step.
        assert_eq!(err(&job(r#"{"op":"events","args":{"after":0}}"#)).code, ErrorCode::InvalidRequest);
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
        // A budget above the maximum is reduced to it (pre-S6); below the
        // minimum it is still refused.
        let r = parse_request(job(r#"{"op":"observe","args":{"view":"text","maxBytes":99999999,"maxNodes":0}}"#).as_bytes());
        assert_eq!(r.unwrap_err().code, ErrorCode::InvalidRequest, "maxNodes 0 is refused");
        let r = parse_request(job(r#"{"op":"observe","args":{"view":"semantic","maxBytes":99999999,"maxNodes":99999}}"#).as_bytes())
            .expect("clamped");
        let Op::Batch(b) = r.op else { panic!("a batch") };
        let StepKind::Observe(o) = &b.steps[0].kind else { panic!("an observe") };
        assert_eq!((o.max_bytes, o.max_nodes), (limits::MAX_OBSERVE_BYTES, limits::MAX_OBSERVE_NODES));
        let e = err(&job(r#"{"op":"observe","args":{"view":"text","maxBytes":10}}"#));
        assert_eq!(e.code, ErrorCode::InvalidRequest);
        // `find`: its own view, never empty, never with record-view filters.
        let r = parse_request(job(r#"{"op":"observe","args":{"find":"  Order   #7 "}}"#).as_bytes()).expect("a find");
        let Op::Batch(b) = r.op else { panic!("a batch") };
        let StepKind::Observe(o) = &b.steps[0].kind else { panic!("an observe") };
        assert_eq!((o.view, o.find.as_deref()), (View::Find, Some("Order #7")));
        // A find answers in semantic records, so `view: "semantic"` is accepted.
        let r = parse_request(job(r#"{"op":"observe","args":{"view":"semantic","find":"x"}}"#).as_bytes()).expect("semantic find");
        let Op::Batch(b) = r.op else { panic!("a batch") };
        let StepKind::Observe(o) = &b.steps[0].kind else { panic!("an observe") };
        assert_eq!(o.view, View::Find);
        for bad in [
            r#"{"find":" "}"#,
            r#"{"view":"find"}"#,
            r#"{"view":"text","find":"x"}"#,
            r#"{"find":"x","depth":2}"#,
            r#"{"find":"x","since":"r1"}"#,
        ] {
            let e = err(&job(&format!(r#"{{"op":"observe","args":{bad}}}"#)));
            assert_eq!(e.code, ErrorCode::InvalidRequest, "{bad}");
        }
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
        assert_eq!(a.target, Some(Selector::new(SelectorKind::Label("City".into()))));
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
        assert!(matches!(&r.op, Op::Page(k) if matches!(**k, StepKind::Navigate(_))));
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

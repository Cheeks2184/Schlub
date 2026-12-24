//! Built-in ceilings. Requests may only narrow these, never raise them.
//! Values follow the proposed defaults in docs/interface.md and docs/architecture.md.

use std::time::Duration;

/// Largest accepted request document (stdin).
pub const MAX_REQUEST_BYTES: usize = 256 * 1024;
/// Largest inline result written to stdout. Observations are bounded well below this.
pub const MAX_RESULT_BYTES: usize = 64 * 1024;
/// Whole-job ceiling and default, including browser launch.
pub const MAX_JOB_TIMEOUT: Duration = Duration::from_secs(60);
pub const DEFAULT_STEP_TIMEOUT: Duration = Duration::from_secs(10);
pub const DEFAULT_NAVIGATE_TIMEOUT: Duration = Duration::from_secs(30);
pub const MAX_BATCH_STEPS: usize = 16;

/// Per-lifetime request ledger (persistent modes). Every ID is remembered for the
/// whole client lifetime so a reused ID can never dispatch twice; past this many
/// IDs the client must start a new lifetime.
pub const MAX_LEDGER_IDS: usize = 4096;
/// Full results kept for exact replay of a repeated request; older ones keep a
/// compact receipt only.
pub const LEDGER_FULL_RESULTS: usize = 32;
/// Page operations waiting behind the running one, per session.
pub const MAX_QUEUED_OPS: usize = 16;
/// `request recent` page size.
pub const DEFAULT_RECENT: usize = 8;
pub const MAX_RECENT: usize = 32;

/// Persistent subprocess framing: one JSON-RPC message per line, checked before
/// parsing. Leaves room for the envelope around a maximum-size request.
pub const MAX_FRAME_BYTES: usize = MAX_REQUEST_BYTES + 4 * 1024;

pub const DEFAULT_OBSERVE_BYTES: usize = 8 * 1024;
pub const MIN_OBSERVE_BYTES: usize = 64;
pub const MAX_OBSERVE_BYTES: usize = 32 * 1024;
pub const DEFAULT_OBSERVE_NODES: usize = 100;
pub const MAX_OBSERVE_NODES: usize = 500;

pub const MAX_URL_BYTES: usize = 8 * 1024;
pub const MAX_NAME_BYTES: usize = 512;
pub const MAX_FILL_BYTES: usize = 16 * 1024;
/// Candidates listed when a target is ambiguous.
pub const MAX_CANDIDATES: usize = 5;

/// Largest single CDP message accepted from the browser before the connection is
/// treated as corrupt. Checked before parsing.
pub const MAX_CDP_MESSAGE: usize = 16 * 1024 * 1024;
/// Bounded queues on the private pipe. A full event queue invalidates the session
/// rather than silently dropping a lifecycle or policy event.
pub const CDP_EVENT_QUEUE: usize = 1024;
pub const CDP_WRITE_QUEUE: usize = 64;
pub const CDP_MAX_PENDING: usize = 256;

/// Time allowed for the engine to start and expose a sandboxed blank page.
pub const LAUNCH_BUDGET: Duration = Duration::from_secs(15);
/// Grace for a polite `Browser.close` before the process group is killed.
pub const GRACEFUL_CLOSE: Duration = Duration::from_millis(1500);
/// Upper bound on the whole cleanup path after a deadline (docs/roadmap.md S1 gate: <= 5 s).
pub const CLEANUP_GRACE: Duration = Duration::from_secs(4);
/// Ceiling for the browser's HTTP disk cache in a session's data root (S5).
/// Chrome otherwise sizes it from free disk space; a long session on real
/// sites could fill that. The S5 soak saw the whole data root level off near
/// 18 MB on the fixture.
pub const BROWSER_DISK_CACHE_BYTES: u64 = 64 * 1024 * 1024;
/// Browser stderr is kept only in a small internal ring for failure classification.
pub const STDERR_RING_BYTES: usize = 16 * 1024;

// ---- S3: observation, targeting, conditions and workflows -------------------

/// Longest restricted CSS selector accepted.
pub const MAX_CSS_BYTES: usize = 512;
/// Leaves in one condition tree, and its deepest nesting (`all`/`any`).
pub const MAX_PREDICATE_LEAVES: usize = 8;
pub const MAX_PREDICATE_DEPTH: usize = 2;
/// Rows returned by one `extract` page, by default and at most.
pub const DEFAULT_EXTRACT_ROWS: usize = 50;
pub const MAX_EXTRACT_ROWS: usize = 200;
/// Rows matched and stored per extraction (later pages continue from the store).
pub const MAX_EXTRACT_MATCHES: usize = 2000;
/// Fields per extraction.
pub const MAX_EXTRACT_FIELDS: usize = 16;
/// Largest `nth` an extraction field may ask for (picks among a row's matches).
pub const MAX_FIELD_NTH: usize = 99;
/// Options named by one `select`.
pub const MAX_SELECT_VALUES: usize = 32;
/// Steps of one `pointer` sequence.
pub const MAX_POINTER_STEPS: usize = 32;
/// Longest key chord (`Control+Shift+K`) and typed text.
pub const MAX_KEY_BYTES: usize = 64;
pub const MAX_TYPE_BYTES: usize = 2048;
/// `events`: default and largest page, longest wait, ring capacity.
pub const DEFAULT_EVENTS_LIMIT: usize = 50;
pub const MAX_EVENTS_LIMIT: usize = 200;
pub const MAX_EVENTS_WAIT: Duration = Duration::from_secs(30);
pub const EVENT_RING: usize = 1024;
/// `wait stableMs` ceiling.
pub const MAX_STABLE: Duration = Duration::from_secs(10);
/// Scroll steps one `scroll to` may take while searching, and largest delta.
pub const MAX_SCROLL_STEPS: usize = 100;
pub const MAX_SCROLL_DELTA: i64 = 100_000;
/// After input, how long the page must be free of DOM changes to count as
/// settled, and the most time settling may take.
pub const SETTLE_QUIET: Duration = Duration::from_millis(100);
pub const SETTLE_MAX: Duration = Duration::from_millis(1500);

// ---- Transfers (S4c) ----------------------------------------------------------------
/// Files the operator may grant for upload (`--upload NAME=PATH`).
pub const MAX_UPLOAD_GRANTS: usize = 16;
/// Files one `upload` may put into an input.
pub const MAX_UPLOAD_FILES: usize = 8;
/// Default and largest per-file transfer size (`--transfer-max-bytes`). A
/// download that grows past it is cancelled and its partial file deleted.
pub const DEFAULT_TRANSFER_BYTES: u64 = 64 * 1024 * 1024;
pub const MAX_TRANSFER_BYTES: u64 = 1024 * 1024 * 1024;
/// Everything one session may hold in quarantine at once (downloads in
/// progress and finished, and printed PDFs). New transfers past it are cancelled.
pub const MAX_QUARANTINE_BYTES: u64 = 256 * 1024 * 1024;
/// Downloads and printed PDFs one session records; later ones are refused.
pub const MAX_TRANSFERS: usize = 32;
/// Copies `collect` may make under one name before refusing (`name (1).pdf` ...).
pub const MAX_NAME_SUFFIX: u32 = 99;

/// Largest printed PDF whose pages Schlub counts (it reads the finished file
/// back to do so). Larger prints are kept and fingerprinted but report no
/// `pages`, rather than holding a big file in memory.
pub const MAX_PDF_COUNT_BYTES: u64 = 32 * 1024 * 1024;

/// Copies `collect` may write into the operator's folder per session, and
/// their total bytes, so an agent cannot fill the operator's disk by
/// collecting one download again and again under new names.
pub const MAX_COLLECTS: u64 = 128;
pub const MAX_COLLECTED_BYTES: u64 = 2 * 1024 * 1024 * 1024;

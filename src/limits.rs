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
/// Browser stderr is kept only in a small internal ring for failure classification.
pub const STDERR_RING_BYTES: usize = 16 * 1024;

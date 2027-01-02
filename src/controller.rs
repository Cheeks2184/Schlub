//! The controller: one request in, one typed result out, for every adapter.
//!
//! A controller owns one client lifetime:
//!
//! * **One-shot** (`schlub run --json`): a single request. Page operations launch a
//!   fresh browser, run, and always tear it down; the result carries `timings` and
//!   `cleanup`. Session and request operations need a persistent lifetime and are
//!   refused as `unsupported`.
//! * **Persistent** (`schlub stdio`, `schlub mcp`, the Rust client): many requests
//!   over one lifetime, at most one disposable browser session at a time. The first
//!   page operation opens it; it lives until `session close`, browser loss or the
//!   end of the lifetime. Every executed request is recorded in the
//!   [ledger](crate::ledger) so a reused ID never dispatches twice.
//!
//! Ordering and concurrency. Page operations on the session run one at a time in
//! arrival order behind a fair async mutex, with at most `MAX_QUEUED_OPS` waiting;
//! queue time counts against each request's deadline. `describe` and `request`
//! never queue, so a running operation can always be inspected or cancelled.
//! `events` never queues either: it only reads the session's event ring (no page
//! access), so a long poll runs beside the operation whose effects it reports.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use serde_json::{Value, json};
use tokio::sync::watch;
use tokio::time::Instant;

use crate::browser::session::Session;
use crate::browser::tabs::Tabs;
use crate::compat::{self, Manifest};
use crate::exec::{self, cancelled, ms};
use crate::ledger::{Admit, Digester, Ledger, canonical};
use crate::limits;
use crate::policy::redact_url;
use crate::protocol::outcome::{Cleanup, Effect, ErrorBody, ErrorCode, Outcome, Timings, Warning};
use crate::protocol::registry;
use crate::protocol::request::{
    DialogArgs, EventsArgs, FileArgs, Op, Request, RequestError, RequestQuery, SessionKind, StepKind, TabArgs, parse_request_as,
};
use crate::runtime::{self, Live, RunConfig};

/// Which lifetime this controller serves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    OneShot,
    Persistent,
}

#[derive(Debug)]
enum SlotState {
    /// No session has been opened yet (or the last open attempt failed).
    Empty,
    Open(Box<Live>),
    /// The session was closed or lost. Page operations fail with `session_lost`
    /// until `session open` starts a new one: work never silently moves to a new
    /// browser.
    Ended {
        reason: &'static str,
    },
}

#[derive(Debug)]
struct Slot {
    /// Generation of the current or last session; handles are `s<generation>`.
    generation: u64,
    state: SlotState,
    /// Operations executed in the current session (the result's `seq`).
    seq: u64,
}

/// One client lifetime.
#[derive(Debug)]
pub struct Controller {
    cfg: RunConfig,
    mode: Mode,
    /// Adapter name reported by `describe` ("cli", "stdio", "mcp").
    adapter: &'static str,
    ledger: Mutex<Ledger>,
    digester: Digester,
    slot: tokio::sync::Mutex<Slot>,
    /// Page operations running or waiting for the slot.
    queued: AtomicUsize,
    /// Pre-launch browser assessment for `describe`, computed once.
    browser_hint: OnceLock<Value>,
    /// The open session's tabs and generation, for `events` (read without the
    /// slot lock). Set when a session opens; cleared when it closes.
    events_page: Mutex<Option<(u64, Arc<Tabs>)>>,
}

/// The tab a one-shot request runs in (its browser has exactly one).
const TAB: &str = "t1";

fn session_handle(generation: u64) -> String {
    format!("s{generation}")
}

/// A refusal that ran (a target not found, a stale view, a deadline) keeps
/// its ID, so that an identical repeat is answered from the record. A caller
/// that resends a corrected request under the same ID gets `id_conflict`: in
/// the S13 final runs that was 21 of Luna's 33 recovery loops. The answer says
/// so up front. Requests refused at validation are not recorded and get no
/// note. The note is part of the recorded answer, so a replay carries it too.
fn name_a_new_id(mut o: Outcome, id: &str) -> Outcome {
    if !o.ok
        && o.effect == Effect::None
        && let Some(e) = o.error.as_mut()
    {
        e.message.push_str(&format!(" The ID {id:?} now belongs to this answer: send a corrected request with a new ID."));
    }
    o
}

/// Request-level failure helpers. All carry `effect: none` unless stated.
fn fail(id: &str, body: ErrorBody, started: Instant) -> Outcome {
    Outcome::failure(Some(id.to_string()), body, ms(started.elapsed()))
}

pub fn validation_failure(e: RequestError, started: Instant) -> Outcome {
    let mut body = ErrorBody::new(e.code, e.message).phase("validate");
    body.step = e.step;
    Outcome::failure(e.id, body, ms(started.elapsed()))
}

impl Controller {
    /// Whether the operator granted any file or download folder (S4c): MCP
    /// then lists the file tool.
    pub fn files_granted(&self) -> bool {
        self.cfg.grants.any()
    }

    /// What this lifetime's requests may ask for beyond the default.
    pub fn offered(&self) -> crate::protocol::request::Offered {
        crate::protocol::request::Offered { page_view: self.cfg.experiments.page_view }
    }

    /// The operator's switches (`--experiment`): the MCP adapter reads
    /// `no-single-copy` from them.
    pub fn experiments(&self) -> runtime::Experiments {
        self.cfg.experiments
    }

    pub fn new(cfg: RunConfig, mode: Mode, adapter: &'static str) -> Controller {
        Controller {
            cfg,
            mode,
            adapter,
            ledger: Mutex::new(Ledger::default()),
            digester: Digester::default(),
            slot: tokio::sync::Mutex::new(Slot { generation: 0, state: SlotState::Empty, seq: 0 }),
            queued: AtomicUsize::new(0),
            browser_hint: OnceLock::new(),
            events_page: Mutex::new(None),
        }
    }

    pub fn mode(&self) -> Mode {
        self.mode
    }

    /// Handle one request document. Never panics on input; always one result.
    /// `cancel` is an external cancellation signal (one-shot: signals; MCP:
    /// `notifications/cancelled`). Persistent mode also cancels through the ledger
    /// (`request cancel`, end of lifetime); an external signal is forwarded to the
    /// ledger, including one that fired before the request was admitted.
    pub async fn call(&self, input: &[u8], cancel: Option<watch::Receiver<bool>>) -> Outcome {
        self.call_as(input, cancel, true).await
    }

    /// [`Controller::call`], saying whether the caller chose the request's
    /// ID. Only the MCP adapter makes IDs up (`mcp-N`); a caller that never
    /// names an ID is not told how to pick one.
    pub async fn call_as(&self, input: &[u8], cancel: Option<watch::Receiver<bool>>, caller_id: bool) -> Outcome {
        let started = Instant::now();
        let req = match parse_request_as(input, self.offered()) {
            Ok(r) => r,
            Err(e) => return validation_failure(e, started),
        };
        let outcome = match self.mode {
            Mode::OneShot => {
                let cancel = cancel.unwrap_or_else(never_cancelled);
                self.execute(req, cancel, started).await
            }
            Mode::Persistent if matches!(req.op, Op::Describe(_) | Op::Request(_)) => {
                self.execute(req, cancel.unwrap_or_else(never_cancelled), started).await
            }
            Mode::Persistent => {
                let canonical = canonical(input).unwrap_or_else(|| input.to_vec());
                let digest = self.digester.digest(&canonical);
                let id = req.id.clone();
                let admit = self.ledger.lock().expect("ledger poisoned").admit(&id, digest, req.op_name());
                match admit {
                    Admit::Run(rx) => {
                        // `cancelled` resolves at once if the signal already fired, so
                        // a cancellation that raced ahead of admission is not lost.
                        let forward = async {
                            if let Some(mut ext) = cancel {
                                crate::exec::cancelled(&mut ext).await;
                                self.cancel(&id);
                            }
                            std::future::pending::<()>().await
                        };
                        let o = tokio::select! {
                            o = self.execute(req, rx, started) => o,
                            () = forward => unreachable!("forwarding never completes"),
                        };
                        // The note goes in before the size bound is applied.
                        let o = if caller_id { name_a_new_id(o, &id) } else { o };
                        let o = o.bounded(limits::MAX_RESULT_BYTES);
                        self.ledger.lock().expect("ledger poisoned").finish(&id, &o);
                        return o;
                    }
                    Admit::Pending => fail(
                        &id,
                        ErrorBody::new(ErrorCode::Busy, "A request with this ID is still running. Check it with `request status`.")
                            .phase("admit"),
                        started,
                    ),
                    // Nothing of this request ran. The message names what the
                    // ID was used for, so a caller that reused an ID by
                    // accident (the usability pass found agents copying the
                    // generated `mcp-N` pattern) sees at once that this is a
                    // naming clash, not a problem with the page, and that
                    // sending it again under a new ID is safe.
                    Admit::Conflict { op, done } => fail(
                        &id,
                        ErrorBody::new(
                            ErrorCode::IdConflict,
                            if done {
                                format!(
                                    "The ID {id:?} was already used for an earlier {op} request in this session. Nothing was sent for this one. Send it again with a new ID."
                                )
                            } else {
                                format!(
                                    "The ID {id:?} belongs to an earlier {op} request that is still running. Nothing was sent for this one. Send it again with a new ID, and check the earlier one with `request status`."
                                )
                            },
                        )
                        .phase("admit"),
                        started,
                    ),
                    Admit::Full => fail(
                        &id,
                        ErrorBody::new(
                            ErrorCode::BudgetExceeded,
                            format!("This client has used {} request IDs. Start a new client to continue.", limits::MAX_LEDGER_IDS),
                        )
                        .phase("admit"),
                        started,
                    ),
                    Admit::Replay { full, receipt } => {
                        let mut o = match full {
                            Some(o) => (*o).clone(),
                            None => {
                                // Only the compact receipt survives for old IDs.
                                let mut o = Outcome::success(Some(id.clone()), receipt.effect, None, receipt.elapsed_ms);
                                o.ok = receipt.ok;
                                o.seq = receipt.seq;
                                if let Some(code) = receipt.error {
                                    o.error = Some(ErrorBody::new(code, "The original request failed; only its receipt is retained."));
                                }
                                o
                            }
                        };
                        o.warnings.push(Warning::new(
                            "replayed",
                            "This ID already ran. This is its recorded result; nothing was sent to the page again.",
                        ));
                        o
                    }
                }
            }
        };
        outcome.bounded(limits::MAX_RESULT_BYTES)
    }

    /// Whether a request with this ID was admitted in this lifetime (persistent
    /// mode). Adapters that make up IDs use it to never pick one a caller
    /// already chose.
    pub fn id_used(&self, id: &str) -> bool {
        self.ledger.lock().expect("ledger poisoned").contains(id)
    }

    /// Ask a running request to stop (persistent mode). Returns false if unknown.
    pub fn cancel(&self, id: &str) -> bool {
        self.ledger.lock().expect("ledger poisoned").cancel(id).is_some()
    }

    /// End of lifetime: cancel everything and close the session. Idempotent.
    pub async fn shutdown(&self) -> Option<Cleanup> {
        self.ledger.lock().expect("ledger poisoned").cancel_all();
        self.events_page.lock().expect("events page poisoned").take();
        let mut slot = self.slot.lock().await;
        match std::mem::replace(&mut slot.state, SlotState::Ended { reason: "closed" }) {
            SlotState::Open(live) => Some(live.close().await),
            other => {
                slot.state = other;
                None
            }
        }
    }

    async fn execute(&self, req: Request, cancel: watch::Receiver<bool>, started: Instant) -> Outcome {
        match &req.op {
            Op::Describe(d) => self.describe(&req.id, d.op.as_deref(), started).await,
            Op::Request(q) => self.request_query(&req.id, q, started),
            Op::Page(kind) if matches!(**kind, StepKind::Events(_)) => {
                let StepKind::Events(a) = &**kind else { unreachable!("matched above") };
                if self.mode == Mode::OneShot {
                    return fail(
                        &req.id,
                        ErrorBody::new(
                            ErrorCode::Unsupported,
                            "`events` reports changes over a session's life; use `schlub stdio`, `schlub mcp` or the Rust client.",
                        )
                        .phase("validate"),
                        started,
                    );
                }
                let a = a.clone();
                self.events_op(&req, &a, cancel, started).await
            }
            Op::Tab(_) | Op::Dialog(_) | Op::File(_) if self.mode == Mode::OneShot => fail(
                &req.id,
                ErrorBody::new(
                    ErrorCode::Unsupported,
                    format!("`{}` works across a session's life; use `schlub stdio`, `schlub mcp` or the Rust client.", req.op_name()),
                )
                .phase("validate"),
                started,
            ),
            Op::Session(_) | Op::Batch(_) | Op::Page(_) if self.mode == Mode::OneShot => {
                if let Op::Session(_) = req.op {
                    return fail(
                        &req.id,
                        ErrorBody::new(
                            ErrorCode::Unsupported,
                            "Sessions span several requests; use `schlub stdio`, `schlub mcp` or the Rust client. `run` always uses a fresh session.",
                        )
                        .phase("validate"),
                        started,
                    );
                }
                self.one_shot(req, cancel, started).await
            }
            Op::Session(kind) => {
                let kind = *kind;
                let mut cancel = cancel;
                match self.admit_to_slot(&req, &mut cancel, started).await {
                    Ok(mut slot) => self.session_op(kind, &mut slot, req, cancel, started).await,
                    Err(o) => o,
                }
            }
            Op::Batch(_) | Op::Page(_) | Op::Tab(_) | Op::Dialog(_) | Op::File(_) => {
                let mut cancel = cancel;
                match self.admit_to_slot(&req, &mut cancel, started).await {
                    Ok(mut slot) => self.page_op(&mut slot, req, cancel, started).await,
                    Err(o) => o,
                }
            }
        }
    }

    // ---- one-shot ---------------------------------------------------------------

    async fn one_shot(&self, req: Request, mut cancel: watch::Receiver<bool>, started: Instant) -> Outcome {
        let deadline = started + req.budget();
        let mut timings = Timings::default();
        let live = match runtime::open(&self.cfg, deadline, &mut cancel).await {
            Ok(l) => l,
            Err(f) => {
                let mut o = fail(&req.id, f.error, started);
                timings.launch_ms = f.launch_ms;
                o.timings = Some(timings);
                o.cleanup = f.cleanup;
                return o;
            }
        };
        timings.launch_ms = live.launch_ms;
        let mut o = match live.tabs.resolve(None) {
            Ok((_, page)) => run_on(&page, &req, deadline, &mut cancel, started).await,
            Err(e) => fail(&req.id, e.into_body(), started),
        };
        o.session = Some(session_handle(1));
        o.tab = Some(TAB.into());
        o.seq = Some(1);
        timings.steps_ms = o.timings.as_ref().map_or(0, |t| t.steps_ms);
        if let Some(w) = &live.warning {
            o.warnings.insert(0, w.clone());
        }
        let close_started = Instant::now();
        let cleanup = live.close().await;
        timings.close_ms = ms(close_started.elapsed());
        if cleanup.remaining > 0 || !cleanup.data_removed {
            o.warnings.push(cleanup_warning(&cleanup));
        }
        o.timings = Some(timings);
        o.cleanup = Some(cleanup);
        o.elapsed_ms = ms(started.elapsed());
        o
    }

    // ---- persistent ---------------------------------------------------------------

    /// Admit a session-bound request to the ordered slot. Queue time counts against
    /// the request's deadline; cancellation while queued means nothing was sent.
    async fn admit_to_slot(
        &self,
        req: &Request,
        cancel: &mut watch::Receiver<bool>,
        started: Instant,
    ) -> Result<tokio::sync::MutexGuard<'_, Slot>, Outcome> {
        let deadline = started + req.budget();
        // `queued` counts requests waiting for the slot (the holder has already
        // left it), so the previous value is how many wait ahead of this one:
        // with MAX_QUEUED_OPS already waiting, this request is refused (S5; it
        // was `>` before, which admitted one more than the documented bound).
        // The count is given back on every path, including this future being
        // dropped while it waits (a guard, so the bound never drifts).
        struct Waiting<'a>(&'a AtomicUsize);
        impl Drop for Waiting<'_> {
            fn drop(&mut self) {
                self.0.fetch_sub(1, Ordering::SeqCst);
            }
        }
        let ahead = self.queued.fetch_add(1, Ordering::SeqCst);
        let waiting = Waiting(&self.queued);
        if ahead >= limits::MAX_QUEUED_OPS {
            return Err(fail(
                &req.id,
                ErrorBody::new(ErrorCode::Busy, format!("{} operations are already waiting for this session.", limits::MAX_QUEUED_OPS))
                    .phase("queue"),
                started,
            ));
        }
        let guard = tokio::select! {
            g = tokio::time::timeout_at(deadline, self.slot.lock()) => g.ok(),
            _ = cancelled(cancel) => {
                return Err(fail(&req.id, ErrorBody::new(ErrorCode::Cancelled, "The request was cancelled before it started.").phase("queue"), started));
            }
        };
        drop(waiting);
        guard.ok_or_else(|| {
            fail(
                &req.id,
                ErrorBody::new(ErrorCode::Deadline, "The request's deadline passed while earlier operations were still running.")
                    .phase("queue"),
                started,
            )
        })
    }

    /// Check optional `session` / `tab` handles against the slot.
    fn check_handles(slot: &Slot, req: &Request, started: Instant) -> Result<(), Box<Outcome>> {
        if let Some(h) = &req.session {
            let open = matches!(slot.state, SlotState::Open(_));
            let current = session_handle(slot.generation);
            let next = session_handle(slot.generation + 1);
            let ok = (open && *h == current) || (!open && *h == next && !matches!(req.op, Op::Session(SessionKind::Close)));
            if !ok {
                let generation: u64 = h[1..].parse().unwrap_or(u64::MAX);
                let body = if generation <= slot.generation {
                    ErrorBody::new(ErrorCode::SessionLost, format!("Session {h} has ended."))
                } else {
                    ErrorBody::new(ErrorCode::InvalidRequest, format!("There is no session {h}."))
                };
                return Err(Box::new(fail(&req.id, body.phase("validate"), started)));
            }
        }
        // `tab` is resolved against the tab registry when the operation runs
        // (`Tabs::resolve`): it may name a tab that opened since admission.
        Ok(())
    }

    /// Open a new session generation in the slot.
    async fn open_into(&self, slot: &mut Slot, deadline: Instant, cancel: &mut watch::Receiver<bool>) -> Result<(), runtime::OpenFailure> {
        let live = runtime::open(&self.cfg, deadline, cancel).await?;
        slot.generation += 1;
        slot.seq = 0;
        *self.events_page.lock().expect("events page poisoned") = Some((slot.generation, live.tabs.clone()));
        slot.state = SlotState::Open(Box::new(live));
        Ok(())
    }

    /// `events`: read the open session's event ring without taking the slot.
    /// A page lost meanwhile still answers (its last event is `lost`).
    async fn events_op(&self, req: &Request, a: &EventsArgs, mut cancel: watch::Receiver<bool>, started: Instant) -> Outcome {
        let current = self.events_page.lock().expect("events page poisoned").clone();
        let Some((generation, tabs)) = current else {
            return fail(
                &req.id,
                ErrorBody::new(ErrorCode::NotFound, "No session is open, so there are no events. Navigate or observe first.")
                    .phase("validate"),
                started,
            );
        };
        if let Some(h) = &req.session
            && *h != session_handle(generation)
        {
            return fail(
                &req.id,
                ErrorBody::new(ErrorCode::SessionLost, format!("Session {h} is not the open session.")).phase("validate"),
                started,
            );
        }
        // A closed tab's ring stays readable (its last event says why it
        // went), so a reader learns what happened instead of getting an error.
        let (handle, page) = match tabs.resolve_events(req.tab.as_deref()) {
            Ok(p) => p,
            Err(e) => {
                let mut o = fail(&req.id, e.phase("validate").into_body(), started);
                o.session = Some(session_handle(generation));
                return o;
            }
        };
        let deadline = started + req.budget();
        let r = tokio::select! {
            r = page.events(a, deadline) => r,
            _ = cancelled(&mut cancel) => {
                return fail(&req.id, ErrorBody::new(ErrorCode::Cancelled, "The request was cancelled.").phase("events"), started);
            }
        };
        let mut o = match r {
            Ok(data) => Outcome::success(Some(req.id.clone()), Effect::None, Some(data), 0),
            Err(e) => fail(&req.id, e.phase("events").into_body(), started),
        };
        o.session = Some(session_handle(generation));
        o.tab = Some(handle);
        o.elapsed_ms = ms(started.elapsed());
        o
    }

    /// If the open session's browser is gone, close it and mark the slot ended.
    async fn reap_if_lost(slot: &mut Slot) -> Option<Cleanup> {
        let lost = matches!(&slot.state, SlotState::Open(l) if l.is_lost());
        if !lost {
            return None;
        }
        match std::mem::replace(&mut slot.state, SlotState::Ended { reason: "lost" }) {
            SlotState::Open(live) => Some(live.close().await),
            _ => None,
        }
    }

    async fn page_op(&self, slot: &mut Slot, req: Request, mut cancel: watch::Receiver<bool>, started: Instant) -> Outcome {
        if let Err(o) = Self::check_handles(slot, &req, started) {
            return *o;
        }
        let deadline = started + req.budget();
        let mut opened = None;
        if let Some(cleanup) = Self::reap_if_lost(slot).await {
            let mut o = fail(&req.id, lost_body(), started);
            o.cleanup = Some(cleanup);
            return o;
        }
        match &slot.state {
            SlotState::Ended { reason } => {
                return fail(
                    &req.id,
                    ErrorBody::new(
                        ErrorCode::SessionLost,
                        format!(
                            "The browser session was {reason}. Nothing was sent. Start a new one with `session open`; refs from the old session no longer apply."
                        ),
                    )
                    .phase("validate"),
                    started,
                );
            }
            SlotState::Empty => {
                if let Err(f) = self.open_into(slot, deadline, &mut cancel).await {
                    let mut o = fail(&req.id, f.error, started);
                    o.timings = Some(Timings { launch_ms: f.launch_ms, ..Default::default() });
                    o.cleanup = f.cleanup;
                    return o;
                }
                if let SlotState::Open(l) = &slot.state {
                    opened = Some((l.launch_ms, l.warning.clone()));
                }
            }
            SlotState::Open(_) => {}
        }
        let SlotState::Open(live) = &slot.state else { unreachable!("slot was just opened") };
        let (mut o, tab) = match &req.op {
            Op::Tab(a) => tab_op(live, &req, a, deadline, &mut cancel, started).await,
            Op::Dialog(a) => dialog_op(live, &req, a, deadline, started).await,
            Op::File(a) => file_op(live, &req, a, deadline, &mut cancel, started).await,
            _ => match live.tabs.resolve(req.tab.as_deref()) {
                Ok((handle, page)) => (run_on(&page, &req, deadline, &mut cancel, started).await, Some(handle)),
                Err(e) => (fail(&req.id, e.phase("validate").into_body(), started), None),
            },
        };
        slot.seq += 1;
        o.session = Some(session_handle(slot.generation));
        o.tab = tab;
        o.seq = Some(slot.seq);
        match opened {
            Some((launch_ms, warning)) => {
                // This call paid for the launch: say so, and deliver the
                // compatibility warning once.
                let steps_ms = o.timings.as_ref().map_or(0, |t| t.steps_ms);
                o.timings = Some(Timings { launch_ms, steps_ms, close_ms: 0 });
                if let Some(w) = warning {
                    o.warnings.insert(0, w);
                }
            }
            None => o.timings = None,
        }
        if let Some(e) = &mut o.error
            && e.code == ErrorCode::EngineIncompatible
            && e.detail.is_none()
        {
            e.detail = Some(json!({"compatibility": live.engine.assessment.to_value()}));
        }
        if let Some(cleanup) = Self::reap_if_lost(slot).await {
            o.cleanup = Some(cleanup);
        }
        o.elapsed_ms = ms(started.elapsed());
        o
    }

    async fn session_op(
        &self,
        kind: SessionKind,
        slot: &mut Slot,
        req: Request,
        mut cancel: watch::Receiver<bool>,
        started: Instant,
    ) -> Outcome {
        if let Err(o) = Self::check_handles(slot, &req, started) {
            return *o;
        }
        let reaped = Self::reap_if_lost(slot).await;
        let mut o = match kind {
            SessionKind::Open => {
                if let SlotState::Open(_) = slot.state {
                    return fail(
                        &req.id,
                        ErrorBody::new(
                            ErrorCode::Unsupported,
                            format!(
                                "Session {} is already open. One session per client is available; close it first.",
                                session_handle(slot.generation)
                            ),
                        )
                        .phase("validate"),
                        started,
                    );
                }
                let deadline = started + req.budget();
                if let Err(f) = self.open_into(slot, deadline, &mut cancel).await {
                    let mut o = fail(&req.id, f.error, started);
                    o.timings = Some(Timings { launch_ms: f.launch_ms, ..Default::default() });
                    o.cleanup = f.cleanup;
                    return o;
                }
                let SlotState::Open(live) = &slot.state else { unreachable!() };
                let mut o = Outcome::success(Some(req.id.clone()), Effect::None, Some(session_info(slot)), 0);
                o.timings = Some(Timings { launch_ms: live.launch_ms, ..Default::default() });
                if let Some(w) = &live.warning {
                    o.warnings.push(w.clone());
                }
                o
            }
            SessionKind::Info => Outcome::success(Some(req.id.clone()), Effect::None, Some(session_info(slot)), 0),
            SessionKind::Close => match std::mem::replace(&mut slot.state, SlotState::Ended { reason: "closed" }) {
                SlotState::Open(live) => {
                    self.events_page.lock().expect("events page poisoned").take();
                    let t = Instant::now();
                    let cleanup = live.close().await;
                    let mut o = Outcome::success(Some(req.id.clone()), Effect::None, Some(session_info(slot)), 0);
                    o.timings = Some(Timings { close_ms: ms(t.elapsed()), ..Default::default() });
                    if cleanup.remaining > 0 || !cleanup.data_removed {
                        o.warnings.push(cleanup_warning(&cleanup));
                    }
                    o.cleanup = Some(cleanup);
                    o
                }
                other => {
                    slot.state = other;
                    Outcome::success(Some(req.id.clone()), Effect::None, Some(session_info(slot)), 0)
                }
            },
        };
        if let SlotState::Open(_) = slot.state {
            o.session = Some(session_handle(slot.generation));
        }
        if reaped.is_some() && o.cleanup.is_none() {
            o.cleanup = reaped;
        }
        o.elapsed_ms = ms(started.elapsed());
        o
    }

    // ---- controls -----------------------------------------------------------------

    fn request_query(&self, id: &str, q: &RequestQuery, started: Instant) -> Outcome {
        if self.mode == Mode::OneShot {
            return fail(
                id,
                ErrorBody::new(
                    ErrorCode::Unsupported,
                    "Request history spans several requests; use `schlub stdio`, `schlub mcp` or the Rust client.",
                )
                .phase("validate"),
                started,
            );
        }
        let mut ledger = self.ledger.lock().expect("ledger poisoned");
        let data = match q {
            RequestQuery::Status(rid) => match ledger.status(rid) {
                Some(v) => json!(v),
                None => json!({"requestId": rid, "state": "unknown"}),
            },
            RequestQuery::Cancel(rid) => match ledger.cancel(rid) {
                Some(v) => json!(v),
                None => json!({"requestId": rid, "state": "unknown"}),
            },
            RequestQuery::Recent(n) => json!({"requests": ledger.recent(*n), "total": ledger.len()}),
        };
        Outcome::success(Some(id.to_string()), Effect::None, Some(data), ms(started.elapsed()))
    }

    async fn describe(&self, id: &str, op: Option<&str>, started: Instant) -> Outcome {
        if let Some(name) = op {
            return match registry::focused_as(name, self.offered()) {
                Some(v) => Outcome::success(Some(id.to_string()), Effect::None, Some(v), ms(started.elapsed())),
                None => fail(
                    id,
                    ErrorBody::new(ErrorCode::InvalidRequest, format!("There is no operation `{name}`.")).phase("validate"),
                    started,
                ),
            };
        }
        // Report the live session's verdict when there is one; never wait for a
        // busy session to answer `describe`.
        let (session, browser) = match self.slot.try_lock() {
            Ok(slot) => {
                let browser = match &slot.state {
                    SlotState::Open(l) => Some(browser_live(l)),
                    _ => None,
                };
                (session_info(&slot), browser)
            }
            Err(_) => (json!({"state": "busy"}), None),
        };
        let browser = match browser {
            Some(b) => b,
            // `--version` is a blocking child process (normally ~20 ms, bounded at
            // 5 s): run it off the executor so a slow binary cannot stall other
            // requests or their cancellation. Computed once per lifetime.
            None => match self.browser_hint.get() {
                Some(v) => v.clone(),
                None => {
                    let cfg = self.cfg.clone();
                    let v =
                        tokio::task::spawn_blocking(move || browser_prelaunch(&cfg)).await.unwrap_or_else(|_| json!({"status": "unknown"}));
                    self.browser_hint.get_or_init(|| v).clone()
                }
            },
        };
        // `origins` keeps its S1 meaning (sites a tab may open); frame-only
        // and resource-only origins are listed only when granted (S5).
        let origins = self.cfg.policy.origins_at(crate::policy::Access::Page);
        let mut grants = json!({"origins": origins, "files": self.cfg.grants.to_json()});
        for (key, access) in [("frameOrigins", crate::policy::Access::Frame), ("resourceOrigins", crate::policy::Access::Resource)] {
            let list = self.cfg.policy.origins_at(access);
            if !list.is_empty() {
                grants[key] = json!(list);
            }
        }
        let data = json!({
            "schlub": env!("CARGO_PKG_VERSION"),
            "contract": {"versions": crate::protocol::request::SUPPORTED_VERSIONS, "revision": registry::SCHEMA_REVISION},
            "adapter": self.adapter,
            "lifetime": match self.mode { Mode::OneShot => "one_shot", Mode::Persistent => "persistent" },
            "operations": registry::catalog_as(self.offered()),
            "grants": grants,
            "limits": {
                "requestBytes": limits::MAX_REQUEST_BYTES,
                "resultBytes": limits::MAX_RESULT_BYTES,
                "maxTimeoutMs": limits::MAX_JOB_TIMEOUT.as_millis() as u64,
                "batchSteps": limits::MAX_BATCH_STEPS,
                "observeBytes": limits::MAX_OBSERVE_BYTES,
                "observeNodes": limits::MAX_OBSERVE_NODES,
                "queuedOperations": limits::MAX_QUEUED_OPS,
                "requestIds": limits::MAX_LEDGER_IDS,
            },
            "browser": browser,
            "session": session,
        });
        Outcome::success(Some(id.to_string()), Effect::None, Some(data), ms(started.elapsed()))
    }
}

fn never_cancelled() -> watch::Receiver<bool> {
    // The sender is dropped immediately; `exec::cancelled` treats that as "never".
    watch::channel(false).1
}

fn lost_body() -> ErrorBody {
    ErrorBody::new(
        ErrorCode::SessionLost,
        "The browser session was lost (the browser exited or crashed). Nothing was sent. Start a new one with `session open`.",
    )
    .phase("validate")
}

fn cleanup_warning(c: &Cleanup) -> Warning {
    Warning::new("cleanup_incomplete", "Some browser processes or temporary files could not be removed.")
        .detail(json!({"remaining": c.remaining, "dataRemoved": c.data_removed}))
}

/// Run a batch or a single page operation on one tab and shape the result.
async fn run_on(page: &Session, req: &Request, deadline: Instant, cancel: &mut watch::Receiver<bool>, started: Instant) -> Outcome {
    let before = page.denials();
    let mut o = match &req.op {
        Op::Batch(b) => {
            let r = exec::run_batch(page, &b.steps, b.return_mode, deadline, cancel).await;
            let mut o = Outcome::success(Some(req.id.clone()), r.effect, Some(r.data), 0);
            o.ok = r.ok;
            o.error = r.error;
            o.warnings = r.warnings;
            o.timings = Some(Timings { steps_ms: r.steps_ms, ..Default::default() });
            o
        }
        Op::Page(kind) => {
            let t = Instant::now();
            let r = exec::run_step(page, kind, req.budget(), deadline, cancel).await;
            let mut o = match r {
                Ok(ok) => {
                    let mut o = Outcome::success(Some(req.id.clone()), ok.effect, ok.data, 0);
                    o.target = ok.target;
                    o.evidence = ok.evidence;
                    o.warnings = ok.warnings;
                    o
                }
                Err(f) => {
                    let mut o = Outcome::failure(Some(req.id.clone()), f.error, 0);
                    o.effect = f.effect;
                    o
                }
            };
            o.timings = Some(Timings { steps_ms: ms(t.elapsed()), ..Default::default() });
            o
        }
        _ => unreachable!("only page operations run on a session"),
    };
    // Requests refused by origin policy during this request (subresources can be
    // refused at any time, so this is read after the work, not during navigation).
    let after = page.denials();
    let new_origins: Vec<String> = after.origins.iter().filter(|o| !before.origins.contains(o)).cloned().collect();
    if let Some(w) = exec::blocked_warning(after.count - before.count, &new_origins) {
        o.warnings.push(w);
    }
    o.elapsed_ms = ms(started.elapsed());
    o
}

/// `tab`: list, open, bring to the front or close tabs. Returns the result and
/// the tab it concerned.
async fn tab_op(
    live: &Live,
    req: &Request,
    a: &TabArgs,
    deadline: Instant,
    cancel: &mut watch::Receiver<bool>,
    started: Instant,
) -> (Outcome, Option<String>) {
    let tabs = &live.tabs;
    let invalid = |m: &str| (fail(&req.id, ErrorBody::new(ErrorCode::InvalidRequest, m).phase("validate"), started), None);
    match a {
        TabArgs::List => {
            if req.tab.is_some() {
                return invalid("`tab list` does not take `tab`.");
            }
            (Outcome::success(Some(req.id.clone()), Effect::None, Some(tabs.list()), ms(started.elapsed())), None)
        }
        TabArgs::New { focus, new_window, url, until } => {
            if req.tab.is_some() {
                return invalid("`tab new` does not take `tab`; the result names the new tab.");
            }
            // Policy before anything is created: a refused URL opens no tab.
            if let Some(u) = url
                && let Err(e) = crate::browser::navigate::check_url(live.tabs.policy(), u)
            {
                return (fail(&req.id, e.into_body(), started), None);
            }
            let created = tokio::select! {
                r = tabs.new_tab(*focus, *new_window, deadline) => r,
                _ = cancelled(cancel) => {
                    // The tab may still open; `tab list` shows it.
                    let mut o = fail(&req.id, ErrorBody::new(ErrorCode::Cancelled, "The request was cancelled while the tab was opening; `tab list` shows whether it opened.").phase("tab"), started);
                    o.effect = Effect::Unknown;
                    return (o, None);
                }
            };
            let mut data = match created {
                Ok(d) => d,
                Err(e) => {
                    // Refused before anything was created, or uncertain.
                    let refused = e.phase == Some("validate");
                    let mut o = fail(&req.id, e.phase("tab").into_body(), started);
                    o.effect = if refused { Effect::None } else { Effect::Unknown };
                    return (o, None);
                }
            };
            let handle = data["tab"]["tab"].as_str().unwrap_or_default().to_string();
            if let Some(u) = url {
                let nav = crate::protocol::request::NavigateArgs { kind: crate::protocol::request::NavKind::Go(u.clone()), until: *until };
                let step = StepKind::Navigate(nav);
                match tabs.resolve(Some(&handle)) {
                    Ok((_, page)) => match exec::run_step(&page, &step, req.budget(), deadline, cancel).await {
                        Ok(ok) => data["navigation"] = ok.data.unwrap_or(Value::Null),
                        Err(f) => {
                            // The tab exists either way: say which, so it can be used or closed.
                            let mut body = f.error;
                            body.detail = Some(json!({"tab": handle}));
                            let mut o = fail(&req.id, body, started);
                            o.effect = Effect::Dispatched;
                            return (o, Some(handle));
                        }
                    },
                    Err(e) => return (fail(&req.id, e.into_body(), started), Some(handle)),
                }
                data["tab"] = tabs.summary_of(&handle).unwrap_or(Value::Null);
            }
            (Outcome::success(Some(req.id.clone()), Effect::Dispatched, Some(data), ms(started.elapsed())), Some(handle))
        }
        TabArgs::Focus | TabArgs::Close => {
            let handle = match tabs.subject(req.tab.as_deref()) {
                Ok(h) => h,
                Err(e) => return (fail(&req.id, e.phase("validate").into_body(), started), None),
            };
            let r = if *a == TabArgs::Focus { tabs.focus(&handle, deadline).await } else { tabs.close(&handle, deadline).await };
            match r {
                Ok(d) => {
                    let effect = if d["changed"] == false { Effect::None } else { Effect::Dispatched };
                    (Outcome::success(Some(req.id.clone()), effect, Some(d), ms(started.elapsed())), Some(handle))
                }
                Err(e) => {
                    // Anything past validation reached the browser. A deadline
                    // leaves its result open (the tab may still close or come
                    // to the front); a pending leave-page dialog holds it.
                    let sent = e.phase != Some("validate");
                    let uncertain = e.code == ErrorCode::Deadline;
                    let mut o = fail(&req.id, e.phase("tab").into_body(), started);
                    if sent {
                        o.effect = if uncertain { Effect::Unknown } else { Effect::Dispatched };
                    }
                    (o, Some(handle))
                }
            }
        }
    }
}

/// `dialog`: read, accept or dismiss a tab's open JavaScript dialog.
async fn dialog_op(live: &Live, req: &Request, a: &DialogArgs, deadline: Instant, started: Instant) -> (Outcome, Option<String>) {
    let (handle, page) = match live.tabs.resolve(req.tab.as_deref()) {
        Ok(p) => p,
        Err(e) => return (fail(&req.id, e.phase("validate").into_body(), started), None),
    };
    let mark = crate::browser::DispatchMark::default();
    let r = match a {
        DialogArgs::Info => page.dialog_info().map(|d| (d, Effect::None)),
        DialogArgs::Accept { dialog, text } => {
            page.answer_dialog(dialog, true, text.as_deref(), &mark, deadline).await.map(|d| (d, Effect::Dispatched))
        }
        DialogArgs::Dismiss { dialog } => page.answer_dialog(dialog, false, None, &mark, deadline).await.map(|d| (d, Effect::Dispatched)),
    };
    let o = match r {
        Ok((d, effect)) => Outcome::success(Some(req.id.clone()), effect, Some(d), ms(started.elapsed())),
        Err(e) => {
            let mut o = fail(&req.id, e.phase("dialog").into_body(), started);
            if mark.dispatched() {
                o.effect = Effect::Unknown;
            }
            o
        }
    };
    (o, Some(handle))
}

/// `file` (S4c). Transfers belong to the session; uploads and printing act
/// on one tab. What may be touched on the host is fixed by the operator's
/// grants (`crate::transfer`); a request only names grants and handles.
///
/// Every kind observes the request's deadline and
/// cancellation, like page steps: an upload cancelled before
/// `DOM.setFileInputFiles` sends nothing, and one interrupted after it is
/// `unknown`. Collection is not simply abandoned: its copy runs on a blocking
/// thread, so it is told to stop and awaited, and it checks before
/// publishing, so no file appears in the operator's folder after the request
/// has been answered.
async fn file_op(
    live: &Live,
    req: &Request,
    a: &FileArgs,
    deadline: Instant,
    cancel: &mut watch::Receiver<bool>,
    started: Instant,
) -> (Outcome, Option<String>) {
    let transfers = live.tabs.transfers();
    if !transfers.grants().any() {
        let body =
            ErrorBody::new(ErrorCode::Denied, "The operator granted no files or download folder, so transfers are off. Nothing was sent.")
                .detail(json!({"reason": "not_granted"}))
                .phase("validate");
        return (fail(&req.id, body, started), None);
    }
    // Transfers belong to the session: a tab on a kind that does not use
    // one is refused rather than ignored.
    if !a.uses_tab() && req.tab.is_some() {
        let body = ErrorBody::new(
            ErrorCode::InvalidRequest,
            format!("`tab` does not apply to file {}: downloads belong to the whole session. Nothing was done.", a.kind_name()),
        )
        .phase("validate");
        return (fail(&req.id, body, started), None);
    }
    let page = if a.uses_tab() {
        match live.tabs.resolve(req.tab.as_deref()) {
            Ok(p) => Some(p),
            Err(e) => return (fail(&req.id, e.phase("validate").into_body(), started), None),
        }
    } else {
        None
    };
    let mark = crate::browser::DispatchMark::default();
    let work = async {
        match a {
            FileArgs::Downloads => Ok((transfers.list(), Effect::None)),
            // Verified only when the browser confirmed the stop; a download that
            // had already ended is left alone (no effect).
            FileArgs::Cancel { handle } => transfers.cancel(handle, &mark, deadline).await.map(|(d, sent)| {
                let effect = match (sent, d["state"].as_str()) {
                    (false, _) => Effect::None,
                    (true, Some("cancelled")) => Effect::Verified,
                    (true, _) => Effect::Dispatched,
                };
                (d, effect)
            }),
            FileArgs::Collect { .. } => unreachable!("collection is handled below"),
            FileArgs::ReadPdf { .. } => Err(crate::browser::BrowserError::new(
                ErrorCode::Unsupported,
                "Reading PDF text is not available: this browser does not provide a PDF's page text, and Schlub does not parse PDFs itself. Collect the file for the operator instead.",
            )
            .detail(json!({"coverage": "docs/s4c.md#pdf-coverage"}))),
            FileArgs::PrintPdf { pages, paper, landscape, background } => {
                let (_, p) = page.as_ref().expect("resolved above");
                let o = crate::browser::files::PrintOptions { pages: pages.clone(), paper: *paper, landscape: *landscape, background: *background };
                p.print_pdf(&o, deadline).await.map(|d| (d, Effect::None))
            }
            FileArgs::Upload { target, files } => {
                let (_, p) = page.as_ref().expect("resolved above");
                p.upload(target, files, &mark, deadline)
                    .await
                    .map(|(d, verified)| (d, if verified { Effect::Verified } else { Effect::Dispatched }))
            }
        }
    };
    let r: Result<(Value, Effect), crate::browser::BrowserError> = if let FileArgs::Collect { handle, name } = a {
        drop(work); // never polled: collection manages its own stop (above)
        transfers.collect(handle, name.as_deref(), deadline, cancel).await.map(|d| (d, Effect::Verified))
    } else {
        // Dropping the work on cancellation or at the deadline is safe: a
        // print in progress gives back its quarantine reservation and removes
        // its partial file (`PrintReservation`), and an upload not yet sent
        // never will be.
        tokio::select! {
            r = tokio::time::timeout_at(deadline + exec::STEP_SLACK, work) => r.unwrap_or_else(|_| {
                Err(crate::browser::BrowserError::deadline("The file operation did not finish in time."))
            }),
            _ = cancelled(cancel) => Err(crate::browser::BrowserError::new(ErrorCode::Cancelled, "The request was cancelled.")),
        }
    };
    let o = match r {
        Ok((d, effect)) => Outcome::success(Some(req.id.clone()), effect, Some(d), ms(started.elapsed())),
        Err(mut e) => {
            // Interrupted after something was sent: an uncertain outcome, never
            // a plain timeout or cancellation (nothing is retried).
            if mark.dispatched() && matches!(e.code, ErrorCode::Deadline | ErrorCode::Cancelled) {
                e = crate::browser::BrowserError::new(
                    ErrorCode::OutcomeUnknown,
                    "The file operation was sent but was interrupted before it was confirmed. Check the site before trying again.",
                );
            }
            let mut o = fail(&req.id, e.phase("file").into_body(), started);
            if mark.dispatched() {
                o.effect = Effect::Unknown;
            }
            o
        }
    };
    (o, page.map(|(h, _)| h))
}

fn session_info(slot: &Slot) -> Value {
    match &slot.state {
        SlotState::Empty => json!({"state": "none", "next": session_handle(slot.generation + 1)}),
        SlotState::Ended { reason } => json!({"state": reason, "session": session_handle(slot.generation)}),
        SlotState::Open(l) => {
            let tabs = l.tabs.list();
            let mut v = json!({
                "state": "open",
                "session": session_handle(slot.generation),
                "operations": slot.seq,
                "tabs": tabs["tabs"].as_array().map_or(0, |t| t.iter().filter(|t| t["state"] == "open").count()),
                "foreground": tabs["foreground"],
                "browser": {"engine": l.engine.product, "status": l.engine.assessment.status},
            });
            // The only tab's handle and URL, as before tabs existed.
            if let Ok((h, p)) = l.tabs.resolve(None) {
                v["tab"] = json!(h);
                v["url"] = json!(redact_url(&p.state.with(|s| s.url.clone())));
            }
            // Present only when the operator turned measurement switches on,
            // so an experimental run is never mistaken for the default.
            let on = l.tabs.experiments().enabled();
            if !on.is_empty() {
                v["experiments"] = json!(on);
            }
            v
        }
    }
}

/// Browser facts for `describe` from the live session. No host paths.
fn browser_live(l: &Live) -> Value {
    json!({
        "selected": l.engine.selected.id,
        "channel": l.engine.selected.channel,
        "checked": if l.engine.assessment.checks.is_empty() { "launch" } else { "capabilities" },
        "compatibility": l.engine.assessment.to_value(),
    })
}

/// Browser facts before any launch: the selection and its version-based verdict.
fn browser_prelaunch(cfg: &RunConfig) -> Value {
    let m = Manifest::embedded();
    match compat::detect::select(&cfg.engine) {
        Err(message) => json!({"status": "missing", "message": message}),
        Ok(sel) => {
            let line = compat::detect::version_of(&sel.path, std::time::Duration::from_secs(5));
            let a = compat::classify(line.as_deref().unwrap_or(""), None, m);
            json!({
                "selected": sel.id,
                "channel": sel.channel,
                "checked": "version",
                "compatibility": a.to_value(),
            })
        }
    }
}

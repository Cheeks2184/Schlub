//! The page session: attachment, event pump, request policy and page state.
//!
//! The event pump is the single consumer of browser events. It never waits on the
//! agent or on page work; it only updates [`PageState`] and answers paused network
//! requests from the policy. Waiters watch a version counter, so an event that
//! arrives *before* the reply to the command that caused it is never missed.

use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::{Arc, Mutex};

use serde_json::{Value, json};
use tokio::sync::watch;
use tokio::time::Instant;

use crate::cdp::{CdpError, Connection, Event};
use crate::limits;
use crate::policy::{Access, OriginPolicy, origin_of, redact_url};
use crate::protocol::outcome::ErrorCode;

use super::refs::RefTable;
use super::view::ViewCache;
use super::{BrowserError, Res};

/// Name of the binding our isolated world uses to report DOM activity. It exists
/// only in contexts named `schlub` (ours); page scripts cannot see or call it.
pub const NOTIFY_BINDING: &str = "__schlubNotify";
/// Name of our isolated world.
pub const WORLD_NAME: &str = "schlub";
/// Minimum spacing of recorded `changed` events; activity in between is merged
/// into the next one, so a busy page cannot flood the event ring.
const CHANGED_EVENT_SPACING_MS: u64 = 250;

/// Maximum number of distinct denied origins remembered for reporting.
const MAX_DENIAL_ORIGINS: usize = 8;

/// One network request refused by policy.
#[derive(Debug, Clone, Default)]
pub struct Denials {
    pub count: u64,
    pub navigations: u64,
    /// Distinct origins (no paths or queries), bounded.
    pub origins: Vec<String>,
}

#[derive(Debug, Default)]
pub struct PageState {
    pub main_frame: String,
    /// Loader ID of the current main-frame document: our "document generation".
    pub loader: Option<String>,
    /// Lifecycle events seen for `loader`.
    pub lifecycle: HashSet<String>,
    /// Committed main-frame URL.
    pub url: String,
    /// Main-frame commits so far.
    pub commits: u64,
    /// The open JavaScript dialog, if any (`alert`, `confirm`, `prompt`,
    /// `beforeunload`). The page's scripts are paused until it is answered.
    pub dialog: Option<super::dialog::OpenDialog>,
    /// Dialogs opened so far in this tab, for `g<n>` handles.
    pub dialogs: u64,
    /// `tab close` asked this tab to close and its leave-page dialog holds
    /// the close: accepting that dialog closes the tab (`answer_dialog` waits
    /// for it), dismissing it cancels the close.
    pub closing: bool,
    /// Renderer crash or target detach: the page is gone.
    pub lost: bool,
    /// Why the tab is gone (`closed`, `crashed`, `detached`), once `lost`.
    pub lost_reason: Option<&'static str>,
    /// `Page.windowOpen` events: the page asked for a new tab or window. An
    /// action compares the count before and after its input to know how many
    /// new tabs to wait for (`Tabs::opened_since`).
    pub window_opens: u64,
    /// File choosers the page opened. Each is intercepted, so no system
    /// dialog appears (`Page.fileChooserOpened`); an action reports one its
    /// input opened as refused. `file upload` (S4c) clicks with
    /// `upload_pending` set and answers the chooser it opened from `chooser`.
    pub file_choosers: u64,
    /// The most recent chooser: the session it was reported on, the file
    /// input's node in that session, and whether it takes several files.
    pub chooser: Option<Chooser>,
    /// A `file upload` is clicking to open a chooser it will answer.
    pub upload_pending: bool,
    pub denials: Denials,
    /// Isolated world for the current document: (loader, execution context id).
    pub world: Option<(String, i64)>,
    /// DOM changes, input and focus activity reported by the current document's
    /// instrumentation (monotonic over the session).
    pub changes: u64,
    /// When the last activity report arrived.
    pub last_change: Option<Instant>,
    /// A main-frame navigation was requested and has not reached its document's
    /// DOMContentLoaded (or been abandoned) yet.
    pub nav_pending: bool,
    /// Same-document URL changes (pushState, hash, history between them).
    pub same_doc_navs: u64,
    /// Data of an HTML drag the browser intercepted (`Input.dragIntercepted`),
    /// waiting to be dropped by a `drag` action.
    pub drag: Option<Value>,
    /// Input was sent at this instant and its answer did not wait for the page
    /// to settle (the outcome was verified and nothing returned needed it). The
    /// next operation settles first (`Session::settle_owed`).
    pub owed_settle: Option<Instant>,
    /// Set by an action that settled the page itself after its last input
    /// (`act::settle_input`): the instant that settle was measured from.
    pub input_settled_from: Option<Instant>,
    /// Document (top loader, and the target's node key, which names its frame
    /// document) whose dispatch guard was armed and has not been read back:
    /// set before arming, cleared by the read. One that stays (the page was
    /// busy past the deadline, or the action was cancelled) is removed before
    /// the next action sends anything (`act::disarm_unread_guard`).
    pub guard_unread: Option<(String, i64)>,
    /// Document (loader) whose accessibility tree was too large to read whole
    /// (S4a scale), with its element count at the time. Later whole-page reads
    /// of it are refused at once instead of making the browser serialize it
    /// again, until the page has shrunk to under three quarters of that count
    /// (`locate::fresh_index`); scoped reads still work. A new document has
    /// another loader, so it is never refused by this.
    pub too_large: Option<(String, u64)>,
    /// The last scope resolved over the whole of a too-large document:
    /// (loader, anchor, DOM activity total at the time, element, when). Reused
    /// only while the document and its activity total are unchanged, and for at
    /// most [`crate::browser::locate::SCOPE_CACHE_TTL`]: the activity counter
    /// misses some changes (shadow roots attached later, closed shadow roots),
    /// so the count is always repeated between calls (`locate::one_in_document`).
    pub scope_cache: Option<(String, String, u64, i64, Instant)>,
    /// `--experiment network-hints` only: recent requests the page made
    /// (bounded, coarse; see [`RequestNote`]). Empty and unrecorded otherwise.
    pub record_requests: bool,
    pub requests: std::collections::VecDeque<RequestNote>,
    /// Quiet stop: the tab's own requests that have started and not finished
    /// (`Network.*`), each with the frame that made it, and when one last
    /// started or ended. `net_untracked` is set when more were in flight than
    /// are kept: the tab is then never treated as quiet.
    pub net_inflight: std::collections::HashMap<String, String>,
    pub net_last: Option<Instant>,
    pub net_untracked: bool,
    pub events: EventRing,
    /// The tab's frame documents and out-of-process frame sessions (S4b,
    /// `frames`).
    pub frames: super::frames::Frames,
    /// Loader ID → document number, for `d<n>` handles.
    docs: HashMap<String, u64>,
    last_doc: u64,
}

impl PageState {
    /// Stop counting a frame's requests: it was removed, or moved to another
    /// process, and their ends are not reported on this session (quiet stop).
    pub fn forget_requests_of(&mut self, frame_id: &str) {
        self.net_inflight.retain(|_, f| f != frame_id);
    }

    /// Short, session-stable handle of a document (`d1`, `d2`, ...).
    pub fn document_handle(&mut self, loader: &str) -> String {
        if let Some(n) = self.docs.get(loader) {
            return format!("d{n}");
        }
        if self.docs.len() >= 256 {
            // Old documents are never revisited by handle; keep the map bounded.
            let cutoff = self.last_doc.saturating_sub(128);
            self.docs.retain(|_, n| *n > cutoff);
        }
        self.last_doc += 1;
        self.docs.insert(loader.to_string(), self.last_doc);
        format!("d{}", self.last_doc)
    }

    /// Handle of the current document, if any.
    pub fn current_document(&mut self) -> Option<String> {
        let l = self.loader.clone()?;
        Some(self.document_handle(&l))
    }
}

/// One recorded page event.
#[derive(Debug, Clone, serde::Serialize)]
pub struct PageEvent {
    pub seq: u64,
    #[serde(rename = "type")]
    pub kind: &'static str,
    /// Milliseconds since the session attached.
    #[serde(rename = "atMs")]
    pub at_ms: u64,
    #[serde(flatten)]
    pub detail: serde_json::Map<String, Value>,
}

/// Bounded, ordered ring of page events with session-wide sequence numbers.
/// When it is full the oldest event is dropped; a reader asking for events older
/// than the ring holds gets an explicit gap and must refresh its view.
#[derive(Debug)]
pub struct EventRing {
    buf: VecDeque<PageEvent>,
    next: u64,
    started: Instant,
    /// Activity not yet recorded as a `changed` event (see the spacing rule).
    pending_changes: u64,
    last_changed_at: Option<u64>,
}

impl Default for EventRing {
    fn default() -> Self {
        EventRing { buf: VecDeque::new(), next: 1, started: Instant::now(), pending_changes: 0, last_changed_at: None }
    }
}

impl EventRing {
    fn now_ms(&self) -> u64 {
        self.started.elapsed().as_millis() as u64
    }

    pub fn push(&mut self, kind: &'static str, detail: Value) {
        // Anything else first flushes merged activity, so order is preserved.
        if kind != "changed" {
            self.flush();
        }
        if self.buf.len() >= limits::EVENT_RING {
            self.buf.pop_front();
        }
        let detail = match detail {
            Value::Object(m) => m,
            _ => serde_json::Map::new(),
        };
        self.buf.push_back(PageEvent { seq: self.next, kind, at_ms: self.now_ms(), detail });
        self.next += 1;
    }

    /// Record DOM activity, merging reports closer than the spacing rule.
    pub fn activity(&mut self, count: u64) {
        self.pending_changes += count;
        let now = self.now_ms();
        if self.last_changed_at.is_none_or(|t| now.saturating_sub(t) >= CHANGED_EVENT_SPACING_MS) {
            self.flush();
        }
    }

    /// Record merged activity now (before a read or another event).
    pub fn flush(&mut self) {
        if self.pending_changes > 0 {
            let n = std::mem::take(&mut self.pending_changes);
            self.last_changed_at = Some(self.now_ms());
            self.push("changed", json!({"count": n}));
        }
    }

    /// Sequence number of the newest event (0 when none yet).
    pub fn last_seq(&self) -> u64 {
        self.next - 1
    }

    /// Events after `after`, filtered, at most `limit`. `gap` is true when events
    /// after `after` were already dropped from the ring.
    pub fn read(&self, after: u64, types: &[String], limit: usize) -> (Vec<PageEvent>, bool) {
        let oldest = self.buf.front().map_or(self.next, |e| e.seq);
        let gap = after + 1 < oldest;
        let out = self
            .buf
            .iter()
            .filter(|e| e.seq > after && (types.is_empty() || types.iter().any(|t| t == e.kind)))
            .take(limit)
            .cloned()
            .collect();
        (out, gap)
    }
}

/// Shared page state plus a change counter.
#[derive(Debug, Clone)]
pub struct StateHandle {
    state: Arc<Mutex<PageState>>,
    version: Arc<watch::Sender<u64>>,
}

impl StateHandle {
    pub(crate) fn new(main_frame: String, loader: Option<String>, url: String) -> Self {
        let st = PageState { main_frame, loader, url, ..Default::default() };
        let (tx, _) = watch::channel(0);
        StateHandle { state: Arc::new(Mutex::new(st)), version: Arc::new(tx) }
    }

    pub fn with<R>(&self, f: impl FnOnce(&PageState) -> R) -> R {
        f(&self.state.lock().expect("page state poisoned"))
    }

    pub(super) fn update(&self, f: impl FnOnce(&mut PageState)) {
        f(&mut self.state.lock().expect("page state poisoned"));
        self.version.send_modify(|v| *v += 1);
    }

    /// Record an event in this tab's ring (tab lifecycle events from the registry).
    pub(crate) fn push_event(&self, kind: &'static str, detail: Value) {
        self.update(|s| s.events.push(kind, detail));
    }

    /// The tab is gone: fail waiters and refuse further work on it.
    pub(crate) fn mark_lost(&self, reason: &'static str) {
        self.update(|s| {
            if !s.lost {
                s.events.push("lost", json!({"reason": reason}));
            }
            s.lost = true;
            s.lost_reason.get_or_insert(reason);
        });
    }

    /// Mutate bookkeeping that no waiter depends on (no version bump).
    pub fn quietly<R>(&self, f: impl FnOnce(&mut PageState) -> R) -> R {
        f(&mut self.state.lock().expect("page state poisoned"))
    }

    pub fn subscribe(&self) -> watch::Receiver<u64> {
        self.version.subscribe()
    }
}

/// One tab: an attached page target plus everything the actions need.
/// The browser-level half (other tabs, the foreground) is [`super::tabs::Tabs`].
#[derive(Debug)]
pub struct Session {
    pub conn: Connection,
    /// Flattened CDP session for the page target.
    pub sid: String,
    /// Tab handle (`t1`, ...) and target ID.
    pub handle: String,
    pub target_id: String,
    /// The session's tab registry, for the foreground check before input and
    /// for the tabs an input opens. Weak: the registry owns this page.
    pub tabs: std::sync::Weak<super::tabs::Tabs>,
    pub state: StateHandle,
    pub policy: Arc<OriginPolicy>,
    pub refs: Mutex<RefTable>,
    /// Stored revisions of observed views (`r<n>`).
    pub views: Mutex<ViewCache>,
    /// Stored extractions (`x<n>`), for cursors.
    pub extracts: Mutex<super::extract::ExtractCache>,
    /// Operator-chosen S4a experiments (all off by default).
    pub experiments: crate::runtime::Experiments,
    /// Serializes creation of the isolated world, so two concurrent callers
    /// (an operation and an `events` long poll) never instrument a document twice.
    world_lock: tokio::sync::Mutex<()>,
}

/// A page whose setup commands were sent ([`Session::begin_setup`]) and
/// whose replies are still to come.
#[allow(missing_debug_implementations)]
pub struct PendingSetup {
    queued: Vec<crate::cdp::Queued>,
    conn: Connection,
    sid: String,
    target_id: String,
    handle: String,
    state: StateHandle,
    policy: Arc<OriginPolicy>,
    experiments: crate::runtime::Experiments,
    tabs: std::sync::Weak<super::tabs::Tabs>,
}

impl PendingSetup {
    /// Wait for every setup reply (a failure in any one fails the setup),
    /// then record the main frame and build the session.
    pub async fn finish(self, deadline: Instant) -> Res<Session> {
        let PendingSetup { queued, conn, sid, target_id, handle, state, policy, experiments, tabs } = self;
        let mut tree = Value::Null;
        for q in queued {
            tree = q.reply(deadline).await?;
        }
        // The last reply is `Page.getFrameTree`'s.
        let frame = &tree["frameTree"]["frame"];
        let main = frame["id"].as_str().ok_or_else(|| BrowserError::internal("no main frame"))?.to_string();
        let loader = frame["loaderId"].as_str().map(str::to_string);
        let url = frame["url"].as_str().unwrap_or_default().to_string();
        state.update(|s| {
            s.main_frame = main;
            if s.loader.is_none() {
                s.loader = loader;
            }
            if s.url.is_empty() {
                s.url = url;
            }
        });
        // Requests are noted only under `--experiment network-hints`.
        state.quietly(|s| s.record_requests = experiments.network_hints);
        Ok(Session {
            conn,
            sid,
            handle,
            target_id,
            tabs,
            state,
            policy,
            refs: Mutex::new(RefTable::default()),
            views: Mutex::default(),
            extracts: Mutex::default(),
            experiments,
            world_lock: tokio::sync::Mutex::new(()),
        })
    }
}

// The foreground (D14: `Page.bringToFront` plus focus emulation, and their
// reverse for background tabs) is decided across tabs by the registry:
// `super::tabs::Tabs::switch_to`.

impl Session {
    /// Requests refused by origin policy so far in this tab (page loads, redirects
    /// and subresources). Read at the end of the job for the `blocked_requests`
    /// warning: a subresource can be refused at any time, not only during navigation.
    pub fn denials(&self) -> Denials {
        self.state.with(|s| s.denials.clone())
    }

    /// Start setting up a newly attached page target, possibly paused before
    /// its first script (`Tabs::set_up`): page and lifecycle events, our
    /// world's binding and the dispatch guard for every new document. Request
    /// policy is browser-wide and already in force; the foreground is decided
    /// by the registry. `state` already receives this target's events.
    ///
    /// The commands are only *sent* here, in order; [`PendingSetup::finish`]
    /// waits for their replies. A paused tab must be resumed in between: a tab
    /// opened without an opener answers `Page.enable` only once it runs
    /// (Chrome 159), and the session's order still applies every command
    /// before the page's first script.
    #[allow(clippy::too_many_arguments)]
    pub async fn begin_setup(
        conn: Connection,
        sid: String,
        target_id: String,
        handle: String,
        state: StateHandle,
        policy: Arc<OriginPolicy>,
        experiments: crate::runtime::Experiments,
        tabs: std::sync::Weak<super::tabs::Tabs>,
        deadline: Instant,
    ) -> Res<PendingSetup> {
        let s = Some(sid.as_str());
        let mut queued = Vec::with_capacity(7);
        queued.push(conn.enqueue("Page.enable", json!({}), s, deadline).await?);
        queued.push(conn.enqueue("Page.setLifecycleEventsEnabled", json!({"enabled": true}), s, deadline).await?);
        // Activity reports from our isolated world. Scoped to contexts named like
        // ours, so the page's own world never has the function. Runtime.enable is
        // not needed for `Runtime.bindingCalled` (checked against Chrome 159).
        // This call alone does not reach worlds created later, though: Chrome
        // exposes a name-scoped binding only to the matching contexts that exist
        // when it is added, so every world Schlub creates adds it again
        // (`Session::expose_notify`, pre-S6).
        queued.push(
            conn.enqueue("Runtime.addBinding", json!({"name": NOTIFY_BINDING, "executionContextName": WORLD_NAME}), s, deadline).await?,
        );
        // The dispatch guard's listeners, installed in our world in every new
        // document before page scripts run (see `act::GUARD_PRE`). Documents
        // that existed before this call (the first blank page) fall back to
        // listeners added when a guard is armed.
        queued.push(
            conn.enqueue(
                "Page.addScriptToEvaluateOnNewDocument",
                json!({"source": super::act::GUARD_PRE, "worldName": WORLD_NAME}),
                s,
                deadline,
            )
            .await?,
        );
        // File choosers open no browser window: the page's request is
        // reported instead (`Page.fileChooserOpened`) and gets no file.
        queued.push(conn.enqueue("Page.setInterceptFileChooserDialog", json!({"enabled": true}), s, deadline).await?);
        // Out-of-process frames, attached paused like tabs (`frames`).
        // Workers are in the filter too: with `waitForDebuggerOnStart`, Chrome
        // holds every new child paused, including ones the filter leaves
        // unattached, so a worker outside the filter would never run (measured
        // on Chrome 159, S5). Attached workers are released at once
        // (`Tabs::on_child_attached`); their requests are under the
        // browser-wide policy.
        queued.push(
            conn.enqueue(
                "Target.setAutoAttach",
                json!({"autoAttach": true, "waitForDebuggerOnStart": true, "flatten": true, "filter": [{"type": "iframe"}, {"type": "worker"}]}),
                s,
                deadline,
            )
            .await?,
        );
        // Quiet stop: request start and end events, to know when nothing is in
        // flight. Bodies are not needed: the buffers are small. Before the
        // frame tree, whose reply must come last (`finish`).
        if experiments.quiet_stop {
            queued.push(
                conn.enqueue(
                    "Network.enable",
                    // No request bodies in the events either: an upload would
                    // arrive whole in one. Chrome reads 0 as "no limit", so
                    // the limit is one byte. It ignores it for a form that
                    // navigates; the reader's own limit bounds that event.
                    json!({"maxTotalBufferSize": 1 << 20, "maxResourceBufferSize": 1 << 16, "maxPostDataSize": 1}),
                    s,
                    deadline,
                )
                .await?,
            );
        }
        queued.push(conn.enqueue("Page.getFrameTree", json!({}), s, deadline).await?);
        Ok(PendingSetup { queued, conn, sid, target_id, handle, state, policy, experiments, tabs })
    }

    /// Call a method on the page session.
    ///
    /// A dialog the page opens while this waits ends the wait with
    /// [`CdpError::DialogOpened`]: the dialog pauses the page's scripts, so
    /// the reply (an evaluation, or the release of a click whose handler
    /// opened the dialog) would only come once it is answered. Answering the
    /// dialog itself goes through the connection directly (`answer_dialog`).
    pub async fn page(&self, method: &str, params: Value, deadline: Instant) -> Result<Value, CdpError> {
        self.page_in(&self.sid, method, params, deadline).await
    }

    /// [`Session::page`] on session `sid`: the tab's own, or one of its
    /// out-of-process frames (`frames`). A dialog any frame opens is the
    /// tab's (it arrives on the tab's session), so it ends the wait the same way.
    pub async fn page_in(&self, sid: &str, method: &str, params: Value, deadline: Instant) -> Result<Value, CdpError> {
        let r = self.page_in_raw(sid, method, params, deadline).await;
        // A frame's own session detaching (the frame navigated to another
        // process, or was removed) fails its pending calls with `Detached`.
        // Only the tab's own session detaching means the tab closed: for a
        // frame session it is the frame's document going away, answered like
        // any node the browser no longer knows (the caller sees a stale ref),
        // unless the tab itself is going.
        match r {
            Err(CdpError::Detached) if sid != self.sid && !self.conn.is_closed() && !self.state.with(|s| s.lost) => {
                Err(CdpError::Protocol { code: -32000, message: "The frame document is gone.".into() })
            }
            r => r,
        }
    }

    /// [`Session::page_in`] with a frame session's detach reported as such
    /// (`CdpError::Detached`), for callers that tell the two apart.
    pub(crate) async fn page_in_raw(&self, sid: &str, method: &str, params: Value, deadline: Instant) -> Result<Value, CdpError> {
        self.page_sent(sid, method, params, deadline, || ()).await
    }

    /// [`Session::page_in_raw`], calling `sent` at the moment the command is on
    /// its way: from then on the browser will run it, whatever becomes of this
    /// call. Dropped or failed before that, the command was never sent.
    pub(crate) async fn page_sent(
        &self,
        sid: &str,
        method: &str,
        params: Value,
        deadline: Instant,
        sent: impl FnOnce(),
    ) -> Result<Value, CdpError> {
        let opened_before = self.state.with(|s| s.dialogs);
        let mut rx = self.state.subscribe();
        let queued = self.conn.enqueue(method, params, Some(sid), deadline).await?;
        sent();
        let reply = queued.reply(deadline);
        tokio::pin!(reply);
        loop {
            rx.borrow_and_update();
            if self.state.with(|s| s.dialog.is_some() && s.dialogs > opened_before) {
                return Err(CdpError::DialogOpened);
            }
            tokio::select! {
                r = &mut reply => return r,
                changed = rx.changed() => {
                    if changed.is_err() {
                        return reply.await;
                    }
                }
            }
        }
    }

    /// [`wait_state`] on this tab: a tab that closes answers `tab_closed`
    /// with its handle, a browser that went away `session_lost`.
    pub async fn wait_page(&self, deadline: Instant, cond: impl Fn(&PageState) -> bool) -> Res<()> {
        wait_state(&self.state, deadline, cond).await.map_err(|e| {
            if self.conn.is_closed() {
                BrowserError::session_lost()
            } else if e.code == ErrorCode::TabClosed {
                let why = self.state.with(|s| s.lost_reason.unwrap_or("closed"));
                BrowserError::tab_closed(format!("Tab {} was {why}.", self.handle)).detail(json!({"tab": self.handle, "reason": why}))
            } else {
                e
            }
        })
    }

    /// Fail fast if the page or connection is gone, or a dialog is blocking it.
    pub fn check_alive(&self) -> Res<()> {
        if self.conn.is_closed() {
            return Err(BrowserError::session_lost());
        }
        if let Some(why) = self.state.with(|s| s.lost.then(|| s.lost_reason.unwrap_or("closed"))) {
            return Err(
                BrowserError::tab_closed(format!("Tab {} was {why}.", self.handle)).detail(json!({"tab": self.handle, "reason": why}))
            );
        }
        if let Some(e) = self.state.with(|s| s.dialog.as_ref().map(super::dialog::OpenDialog::pending_error)) {
            return Err(e);
        }
        Ok(())
    }

    /// Input may be sent to this tab only while it is the stable foreground
    /// tab (D14, S4b). Checked when an action starts and immediately before
    /// dispatch, so a switch that began in between stops the input.
    pub fn check_input(&self) -> Res<()> {
        match self.tabs.upgrade() {
            Some(t) => t.check_input(&self.handle),
            None => Err(BrowserError::session_lost()),
        }
    }

    pub fn current_loader(&self) -> Option<String> {
        self.state.with(|s| s.loader.clone())
    }

    /// Session-stable short handle (`d<n>`) of a document generation.
    pub fn document_handle(&self, loader: &str) -> String {
        self.state.quietly(|s| s.document_handle(loader))
    }

    /// Execution context of our isolated world in the current main-frame document.
    /// Page scripts cannot see or tamper with objects in this world.
    /// The first call for a document also installs the activity instrumentation
    /// (`WATCH_SCRIPT`).
    pub async fn world(&self, deadline: Instant) -> Res<i64> {
        let cached = || {
            self.state.with(|s| match (&s.loader, &s.world) {
                (Some(l), Some((wl, ctx))) if l == wl => Some(*ctx),
                _ => None,
            })
        };
        if let Some(ctx) = cached() {
            return Ok(ctx);
        }
        let _guard = self.world_lock.lock().await;
        if let Some(ctx) = cached() {
            return Ok(ctx);
        }
        let (loader, frame) = self.state.with(|s| (s.loader.clone(), s.main_frame.clone()));
        let r = self
            .page("Page.createIsolatedWorld", json!({"frameId": frame, "worldName": WORLD_NAME, "grantUniveralAccess": false}), deadline)
            .await?;
        let ctx = r["executionContextId"].as_i64().ok_or_else(|| BrowserError::internal("no isolated world"))?;
        // Best effort: a page whose world cannot be instrumented still works; it
        // only loses activity reports (settling then relies on its time bound).
        self.expose_notify(&self.sid, deadline).await;
        let _ = self.page("Runtime.evaluate", json!({"expression": WATCH_SCRIPT, "contextId": ctx, "returnByValue": true}), deadline).await;
        if let Some(l) = loader {
            self.state.update(|s| s.world = Some((l, ctx)));
        }
        Ok(ctx)
    }

    /// Expose the activity-report binding to the isolated worlds that exist now
    /// on CDP session `sid`, for a world just created. Chrome exposes a binding
    /// scoped by `executionContextName` only to the matching contexts present
    /// when `Runtime.addBinding` runs, not to worlds created afterwards (checked
    /// on Chrome 159: `typeof __schlubNotify` was "undefined" in every world
    /// until it was added again). Before the pre-S6 branch it was added only at
    /// tab setup, so no activity report ever arrived: an unverified action
    /// answered `changed: false` after any change, `events` never listed page
    /// activity, and settling waited only its quiet period from the input
    /// (benchmark run 3, L4: agents read `changed: false` after a click that
    /// replaced 6,000 rows, and clicked again). Adding it again is idempotent,
    /// and the name still keeps it out of the page's own world. Best effort: a
    /// failure leaves the world working without reports, as before.
    pub(super) async fn expose_notify(&self, sid: &str, deadline: Instant) {
        let _ =
            self.page_in(sid, "Runtime.addBinding", json!({"name": NOTIFY_BINDING, "executionContextName": WORLD_NAME}), deadline).await;
    }

    /// Total DOM activity seen by the page-side counter, read directly (not from
    /// the throttled reports). Two equal readings bracket a window in which the
    /// observed DOM did not change. `None` if the counter is unavailable.
    pub async fn activity_total(&self, deadline: Instant) -> Res<Option<u64>> {
        let ctx = self.world(deadline).await?;
        let r = self
            .page("Runtime.evaluate", json!({"expression": "globalThis.__schlubWatch ? globalThis.__schlubWatch.total : -1", "contextId": ctx, "returnByValue": true}), deadline)
            .await?;
        Ok(r["result"]["value"].as_i64().filter(|v| *v >= 0).map(|v| v as u64))
    }

    /// Wait until the page has settled after input: any navigation it started has
    /// reached DOMContentLoaded, and no DOM activity was reported for
    /// [`limits::SETTLE_QUIET`]. Bounded by [`limits::SETTLE_MAX`] and `deadline`.
    /// Returns whether it settled (false means the bound was reached first: the
    /// page is still busy, e.g. animating or long polling).
    pub async fn settle(&self, deadline: Instant) -> bool {
        self.settle_since(Instant::now(), deadline).await
    }

    /// [`Session::settle`] measured from `start`, the moment the last input was
    /// sent: quiet counts from the later of `start` and the last activity
    /// report, and the [`limits::SETTLE_MAX`] bound runs from `start` too. A
    /// page that has stayed quiet since then is settled at once, so a settle
    /// that an action already waited for, or one owed by an earlier answer
    /// (`settle_owed`), costs nothing once the page is quiet.
    pub async fn settle_since(&self, start: Instant, deadline: Instant) -> bool {
        settled(&self.state, start, deadline).await
    }

    /// Record that the input sent at `at` was answered without settling.
    pub fn owe_settle(&self, at: Instant) {
        self.state.quietly(|s| s.owed_settle = Some(at));
    }

    /// Settle the page for input an earlier answer did not wait for, before an
    /// operation reads or acts on it: so a condition, a view or the next
    /// action's before-check never sees the page halfway through reacting.
    /// Returns at once when nothing is owed or the page has been quiet since
    /// that input. Settling is a precondition here, not a promise: a page that
    /// stays busy past the bound is read as it is.
    ///
    /// It takes at most half the operation's remaining time, so a short
    /// timeout after an unconfirmed action on a busy page still leaves time
    /// for the operation itself (review of the pre-S6 branch: with activity
    /// reports working, an owed settle could use a 500 ms observe's budget).
    pub async fn settle_owed(&self, deadline: Instant) {
        if let Some(at) = self.state.quietly(|s| s.owed_settle.take()) {
            let now = Instant::now();
            let cap = now + deadline.saturating_duration_since(now) / 2;
            self.settle_since(at, deadline.min(cap)).await;
        }
    }

    /// Release remote objects created during a step.
    pub async fn release_objects(&self, deadline: Instant) {
        let _ = self.page("Runtime.releaseObjectGroup", json!({"objectGroup": "schlub"}), deadline).await;
    }
}

/// [`Session::settle_since`]. It reads nothing but the page's state and the
/// clock, so its timing is tested without a browser (`settle_tests`).
async fn settled(state: &StateHandle, start: Instant, deadline: Instant) -> bool {
    let limit = (start + limits::SETTLE_MAX).min(deadline);
    let mut rx = state.subscribe();
    loop {
        rx.borrow_and_update();
        let now = Instant::now();
        let (pending, last, lost, dialog) = state.with(|s| (s.nav_pending, s.last_change, s.lost, s.dialog.is_some()));
        // A dialog blocks the page: nothing more will happen until it closes.
        if lost || dialog {
            return false;
        }
        // Quiet is measured from the later of the start and the last report:
        // reports caused by the input can arrive a few milliseconds after it,
        // so a page is never declared settled sooner than the quiet period.
        let since = last.map_or(start, |t| t.max(start));
        if !pending && now.saturating_duration_since(since) >= limits::SETTLE_QUIET {
            return true;
        }
        if now >= limit {
            return false;
        }
        let wake = if pending { now + std::time::Duration::from_millis(50) } else { since + limits::SETTLE_QUIET }
            .max(now + std::time::Duration::from_millis(5))
            .min(limit);
        let _ = tokio::time::timeout_at(wake, rx.changed()).await;
    }
}

/// Page-side activity counter, installed once per document in our isolated world.
/// It observes the document and every open shadow root it can find (closed roots
/// are invisible to it; the accessibility tree still covers them), and counts
/// input and focus events. Reports are throttled to one per 25 ms through the
/// binding; `total` can also be read directly. Nothing here is visible to page
/// scripts, which run in a different world.
pub(super) const WATCH_SCRIPT: &str = r#"(() => {
  if (globalThis.__schlubWatch) return 'ok';
  const st = { total: 0, m: 0, f: false, timer: 0 };
  globalThis.__schlubWatch = st;
  const flush = () => {
    st.timer = 0;
    const m = st.m, f = st.f;
    st.m = 0; st.f = false;
    try { __schlubNotify(JSON.stringify({ m, f })); } catch (e) {}
  };
  const bump = (n, focus) => {
    st.total += n; st.m += n;
    if (focus) st.f = true;
    if (!st.timer) st.timer = setTimeout(flush, 25);
  };
  const opts = { subtree: true, childList: true, attributes: true, characterData: true };
  const seen = new WeakSet();
  const mo = new MutationObserver((recs) => {
    bump(recs.length, false);
    for (const r of recs) for (const a of r.addedNodes) scan(a);
  });
  const observe = (root) => { if (!seen.has(root)) { seen.add(root); mo.observe(root, opts); scan(root); } };
  const scan = (node) => {
    if (!node || (node.nodeType !== 1 && node.nodeType !== 11)) return;
    const walker = document.createTreeWalker(node, NodeFilter.SHOW_ELEMENT);
    let n = walker.currentNode, k = 0;
    while (n && k++ < 20000) {
      if (n.shadowRoot) observe(n.shadowRoot);
      n = walker.nextNode();
    }
  };
  observe(document);
  for (const t of ['input', 'change', 'focusin', 'focusout']) {
    document.addEventListener(t, () => bump(1, t === 'focusin' || t === 'focusout'), { capture: true, passive: true });
  }
  return 'ok';
})()"#;

/// One request the page made, as the `network-hints` experiment keeps it:
/// never the URL, query, headers or body. `route` keeps a path segment only if
/// it is a short lowercase word ([`route_class`]).
#[derive(Debug, Clone)]
pub struct RequestNote {
    pub at: Instant,
    pub method: String,
    pub route: String,
    pub kind: String,
    pub same_origin: bool,
}

/// Requests kept for the `network-hints` experiment.
const MAX_REQUEST_NOTES: usize = 64;

/// A coarse, privacy-reducing class of a URL path: up to four segments, each
/// kept only when it looks like an ordinary word ([`plain_word`]), otherwise
/// `:x`; deeper paths end in `/…`. Query and fragment are
/// dropped. A kept word can still be personal (a user name in a path), which
/// is one reason the experiment is off by default (docs/s4a.md#experiments).
pub fn route_class(url: &str) -> String {
    let path = url::Url::parse(url).map(|u| u.path().to_string()).unwrap_or_default();
    let segs: Vec<&str> = path.split('/').filter(|s| !s.is_empty()).collect();
    let shown: Vec<&str> = segs.iter().take(4).map(|s| if plain_word(s) { *s } else { ":x" }).collect();
    format!("/{}{}", shown.join("/"), if segs.len() > 4 { "/…" } else { "" })
}

/// Whether a path segment looks like an ordinary word, safe to show in a route
/// class: at most 16 characters of lowercase letters, `-` and `_`, and every
/// part between separators pronounceable (it has a vowel, no run of five
/// consonants) and not hexadecimal-looking (six or more of `a`–`f` only).
/// Letter-only tokens such as invitation codes mostly fail one of these; the
/// rule over-masks real words rather than show a token.
fn plain_word(s: &str) -> bool {
    if s.is_empty() || s.len() > 16 || !s.chars().all(|c| c.is_ascii_lowercase() || c == '-' || c == '_') {
        return false;
    }
    s.split(['-', '_']).filter(|p| !p.is_empty()).all(|p| {
        let vowel = |c: char| "aeiouy".contains(c);
        let hexish = p.len() >= 6 && p.chars().all(|c| ('a'..='f').contains(&c));
        let mut run = 0;
        let mut longest = 0;
        for c in p.chars() {
            run = if vowel(c) { 0 } else { run + 1 };
            longest = longest.max(run);
        }
        p.chars().any(vowel) && longest < 5 && !hexish
    })
}

/// Answer one paused request from the exact-origin policy (browser-wide
/// interception). `need` is what the request is for (a tab's page, a frame's
/// document or a resource load, S5). `state` is the tab whose frame made the
/// request, for the `blocked_requests` warning and the `network-hints`
/// experiment; `None` when no tab is known yet (the decision is the same).
/// Detached sends keep the router from ever blocking.
pub(crate) fn policy_decision(ev: &Event, conn: &Connection, policy: &OriginPolicy, state: Option<&StateHandle>, need: Access) {
    let request_id = ev.params["requestId"].as_str().unwrap_or_default().to_string();
    let url = ev.params["request"]["url"].as_str().unwrap_or_default();
    if policy.allows_as(url, need) {
        conn.send_detached("Fetch.continueRequest", json!({"requestId": request_id}), ev.session_id.as_deref());
        let kind = ev.params["resourceType"].as_str().unwrap_or_default();
        if let Some(state) = state
            && matches!(kind, "XHR" | "Fetch" | "Document")
        {
            let method = ev.params["request"]["method"].as_str().unwrap_or_default().to_string();
            state.quietly(|s| {
                if !s.record_requests {
                    return;
                }
                let same_origin = origin_of(url) == origin_of(&s.url);
                if s.requests.len() >= MAX_REQUEST_NOTES {
                    s.requests.pop_front();
                }
                s.requests.push_back(RequestNote {
                    at: Instant::now(),
                    method,
                    route: route_class(url),
                    kind: kind.to_string(),
                    same_origin,
                });
            });
        }
    } else {
        conn.send_detached(
            "Fetch.failRequest",
            json!({"requestId": request_id, "errorReason": "BlockedByClient"}),
            ev.session_id.as_deref(),
        );
        policy.record_blocked(url, need);
        let origin = origin_of(url);
        let is_nav = ev.params["resourceType"] == "Document";
        let frame = ev.params["frameId"].as_str().unwrap_or_default();
        if let Some(state) = state {
            state.update(|s| {
                s.denials.count += 1;
                if is_nav {
                    s.denials.navigations += 1;
                    // A child frame's document: views report it blocked until
                    // the browser's error page (or anything else) commits there.
                    if !frame.is_empty() && frame != s.main_frame {
                        s.frames.nav_refused(frame);
                    }
                }
                if !s.denials.origins.contains(&origin) && s.denials.origins.len() < MAX_DENIAL_ORIGINS {
                    s.denials.origins.push(origin);
                }
            });
        }
    }
}

/// A file chooser the page opened (S4c), from either the tab's own session or
/// one of its frame sessions.
#[derive(Debug, Clone)]
pub struct Chooser {
    pub sid: String,
    pub backend: i64,
    pub multiple: bool,
    /// The frame whose input the chooser fills (`frameId` of the event):
    /// the document that receives the files, which may differ from the one
    /// whose control was clicked. Its site is checked before files are set.
    pub frame: String,
}

/// Record a chooser. Without a pending upload it is refused (no file is
/// chosen); with one, the upload answers it and the event says so.
pub(crate) fn note_chooser(state: &StateHandle, sid: &str, params: &Value) {
    let chooser = params["backendNodeId"].as_i64().map(|backend| Chooser {
        sid: sid.to_string(),
        backend,
        multiple: params["mode"].as_str() == Some("selectMultiple"),
        frame: params["frameId"].as_str().unwrap_or_default().to_string(),
    });
    state.update(|s| {
        s.file_choosers += 1;
        let answered = s.upload_pending && chooser.is_some();
        s.chooser = chooser;
        if answered {
            s.events.push("dialog", json!({"dialogType": "fileChooser", "open": false, "answeredBy": "upload"}));
        } else {
            s.events.push("dialog", json!({"dialogType": "fileChooser", "open": false, "refused": true}));
        }
    });
}

/// Requests in flight kept for the quiet stop; past this the tab is never
/// treated as quiet.
const MAX_INFLIGHT: usize = 256;

/// One event of this tab's own CDP session (routed by `tabs::route`).
pub(crate) fn handle_event(ev: &Event, state: &StateHandle) {
    super::frames::note_top_frame_event(ev, state);
    match ev.method.as_str() {
        "Page.windowOpen" => state.update(|s| s.window_opens += 1),
        // Quiet stop (Network is enabled only for it). Long-lived streams
        // (EventSource, WebSocket) never finish, so they are not counted: a
        // page that adds a control when one of them speaks looks quiet until
        // then. Anything else keeps the page from counting as quiet.
        "Network.requestWillBeSent" => {
            let id = ev.params["requestId"].as_str().unwrap_or_default().to_string();
            let long_lived = matches!(ev.params["type"].as_str(), Some("EventSource" | "WebSocket"));
            let frame = ev.params["frameId"].as_str().unwrap_or_default().to_string();
            if !id.is_empty() && !long_lived {
                state.quietly(|s| {
                    s.net_last = Some(Instant::now());
                    if s.net_inflight.len() >= MAX_INFLIGHT {
                        s.net_untracked = true;
                    } else {
                        s.net_inflight.insert(id, frame);
                    }
                });
            }
        }
        "Network.loadingFinished" | "Network.loadingFailed" => {
            let id = ev.params["requestId"].as_str().unwrap_or_default();
            state.quietly(|s| {
                if s.net_inflight.remove(id).is_some() {
                    s.net_last = Some(Instant::now());
                }
            });
        }
        "Page.fileChooserOpened" => note_chooser(state, ev.session_id.as_deref().unwrap_or_default(), &ev.params),
        "Page.lifecycleEvent" => {
            let frame = ev.params["frameId"].as_str().unwrap_or_default();
            let loader = ev.params["loaderId"].as_str().unwrap_or_default().to_string();
            let name = ev.params["name"].as_str().unwrap_or_default().to_string();
            state.update(|s| {
                if !s.main_frame.is_empty() && frame != s.main_frame {
                    return;
                }
                if name == "init" {
                    // A new document is starting; earlier lifecycle no longer applies.
                    s.loader = Some(loader);
                    s.lifecycle.clear();
                    // Nor do the old document's requests (quiet stop): Chrome
                    // need not report the end of one it left open (a beacon, a
                    // long poll), and one never reported would keep the tab
                    // from ever counting as quiet; a past overflow likewise.
                    // The new document's requests start after this event; its
                    // own request (whose ID is its loader's) started before
                    // it, and may still be streaming.
                    let own = s.loader.clone().unwrap_or_default();
                    s.net_inflight.retain(|id, _| *id == own);
                    s.net_untracked = false;
                } else if s.loader.as_deref() == Some(loader.as_str()) {
                    let first = s.lifecycle.insert(name.clone());
                    if first && (name == "DOMContentLoaded" || name == "load") {
                        if name == "DOMContentLoaded" {
                            s.nav_pending = false;
                        }
                        // The tab's initial empty document (nothing has
                        // committed yet) is not a page anyone loaded: Chrome
                        // reports its readiness early or late depending on
                        // startup timing, so it gets no handle and no event.
                        if s.commits > 0 {
                            let doc = s.document_handle(&loader);
                            let state = if name == "load" { "load" } else { "domContentLoaded" };
                            s.events.push("document", json!({"document": doc, "state": state}));
                        }
                    }
                }
            });
        }
        "Page.frameRequestedNavigation" | "Page.frameStartedNavigating" => {
            let frame = ev.params["frameId"].as_str().unwrap_or_default();
            // Same-document navigations do not load a new document.
            // `sameDocument` and `historySameDocument` (a back/forward between
            // pushState entries) load nothing.
            let same_doc = ev.params["navigationType"].as_str().is_some_and(|t| t == "sameDocument" || t == "historySameDocument");
            // A request that opens a new tab or window or becomes a download
            // (`disposition`, requested navigations only) never replaces this
            // document, and no lifecycle event would end the wait for it.
            let elsewhere = ev.params["disposition"].as_str().is_some_and(|d| d != "currentTab");
            state.update(|s| {
                if (s.main_frame.is_empty() || frame == s.main_frame) && !same_doc && !elsewhere {
                    s.nav_pending = true;
                }
            });
        }
        "Page.frameStoppedLoading" | "Page.frameClearedScheduledNavigation" => {
            let frame = ev.params["frameId"].as_str().unwrap_or_default();
            state.update(|s| {
                if s.main_frame.is_empty() || frame == s.main_frame {
                    s.nav_pending = false;
                }
            });
        }
        "Page.frameNavigated" => {
            let frame = &ev.params["frame"];
            if frame.get("parentId").is_some_and(|p| !p.is_null()) {
                return;
            }
            let loader = frame["loaderId"].as_str().unwrap_or_default().to_string();
            let url = frame["url"].as_str().unwrap_or_default().to_string();
            let id = frame["id"].as_str().unwrap_or_default().to_string();
            // A page restored from the back/forward cache is already loaded: no
            // lifecycle events follow, so record its readiness here.
            let restored = ev.params["type"] == "BackForwardCacheRestore";
            state.update(|s| {
                if s.main_frame.is_empty() {
                    s.main_frame = id;
                }
                if s.loader.as_deref() != Some(loader.as_str()) {
                    s.lifecycle.clear();
                }
                if restored {
                    s.lifecycle.insert("DOMContentLoaded".into());
                    s.lifecycle.insert("load".into());
                    s.nav_pending = false;
                }
                let doc = s.document_handle(&loader);
                s.events.push("navigation", json!({"url": redact_url(&url), "document": doc, "sameDocument": false}));
                // A new top document: every frame document went with the old one.
                if s.loader.as_deref() != Some(loader.as_str()) {
                    s.frames.top_replaced();
                }
                s.loader = Some(loader);
                s.url = url;
                s.commits += 1;
                s.world = None;
            });
        }
        "Page.navigatedWithinDocument" => {
            let frame = ev.params["frameId"].as_str().unwrap_or_default();
            let url = ev.params["url"].as_str().unwrap_or_default().to_string();
            state.update(|s| {
                // Child frames route on their own; only the top document's URL is ours.
                if !s.main_frame.is_empty() && frame != s.main_frame {
                    return;
                }
                let doc = s.current_document();
                s.events.push("navigation", json!({"url": redact_url(&url), "document": doc, "sameDocument": true}));
                s.url = url;
                s.nav_pending = false;
                s.same_doc_navs += 1;
            });
        }
        "Runtime.bindingCalled" => note_activity(state, &ev.params),
        "Input.dragIntercepted" => {
            let data = ev.params["data"].clone();
            state.update(|s| s.drag = Some(data));
        }
        "Page.javascriptDialogOpening" => state.update(|s| {
            s.dialogs += 1;
            let d = super::dialog::OpenDialog::from_event(&ev.params, s.dialogs);
            s.events.push("dialog", json!({"open": true, "dialog": d.handle, "dialogType": d.kind}));
            s.dialog = Some(d);
        }),
        "Page.javascriptDialogClosed" => state.update(|s| {
            let handle = s.dialog.take().map(|d| d.handle);
            s.events.push("dialog", json!({"open": false, "dialog": handle, "accepted": ev.params["result"] == true}));
        }),
        "Inspector.targetCrashed" => state.mark_lost("crashed"),
        // Chrome names why: the tab closed, its renderer died, or another
        // client took it over.
        "Inspector.detached" => state.mark_lost(match ev.params["reason"].as_str() {
            Some("target_closed") => "closed",
            Some("render_process_gone") => "crashed",
            _ => "detached",
        }),
        _ => {}
    }
}

/// Wait until `cond` holds, the page is lost, or `deadline` passes. Re-evaluates on
/// every state change, so it cannot miss an update that raced with the caller.
///
/// A lost page is this tab closing or crashing (`tab_closed`, S4b): the
/// session and its other tabs go on. Callers with a connection use
/// [`Session::wait_page`], which reports a browser that went away as the
/// session being lost instead.
pub async fn wait_state(state: &StateHandle, deadline: Instant, cond: impl Fn(&PageState) -> bool) -> Res<()> {
    let mut rx = state.subscribe();
    loop {
        rx.borrow_and_update();
        let (ok, lost) = state.with(|s| (cond(s), s.lost.then(|| s.lost_reason.unwrap_or("closed"))));
        if ok {
            return Ok(());
        }
        if let Some(why) = lost {
            return Err(BrowserError::tab_closed(format!("The tab was {why}.")).detail(json!({"reason": why})));
        }
        match tokio::time::timeout_at(deadline, rx.changed()).await {
            Ok(Ok(())) => {}
            Ok(Err(_)) => return Err(BrowserError::session_lost()),
            Err(_) => return Err(BrowserError::deadline("The page did not reach the requested state in time.")),
        }
    }
}

/// A report from the activity counter in one of Schlub's isolated worlds
/// (`WATCH_SCRIPT`), from the tab's own session or one of its out-of-process
/// frames: both feed the tab's change count, settling and event log. The
/// binding is name-scoped to Schlub's world, so page scripts cannot call it.
/// Bounded parse of a tiny report; anything malformed counts as one change.
pub(crate) fn note_activity(state: &StateHandle, params: &Value) {
    if params["name"] != NOTIFY_BINDING {
        return;
    }
    let payload = params["payload"].as_str().unwrap_or_default();
    let (m, focus) = if payload.len() <= 256 {
        serde_json::from_str::<Value>(payload).map(|v| (v["m"].as_u64().unwrap_or(1), v["f"] == true)).unwrap_or((1, false))
    } else {
        (1, false)
    };
    state.update(|s| {
        s.changes += m.max(1);
        s.last_change = Some(Instant::now());
        s.events.activity(m.max(1));
        if focus {
            s.events.push("focus", json!({}));
        }
    });
}

#[cfg(test)]
mod ring_tests {
    use super::*;

    #[test]
    fn reads_in_order_and_reports_a_gap_after_wrapping() {
        let mut r = EventRing::default();
        r.push("navigation", json!({"url": "a"}));
        r.push("focus", json!({}));
        let (ev, gap) = r.read(0, &[], 10);
        assert_eq!(ev.iter().map(|e| e.seq).collect::<Vec<_>>(), [1, 2]);
        assert!(!gap);
        // Filtering keeps order and sequence numbers.
        let (ev, _) = r.read(0, &["focus".to_string()], 10);
        assert_eq!(ev.iter().map(|e| (e.seq, e.kind)).collect::<Vec<_>>(), [(2, "focus")]);
        // Wrap the ring: the first events are dropped, and a reader that had not
        // seen them is told so instead of silently missing them.
        for _ in 0..limits::EVENT_RING {
            r.push("focus", json!({}));
        }
        let (ev, gap) = r.read(0, &[], 5);
        assert!(gap, "reader behind the ring must see a gap");
        assert_eq!(ev.first().map(|e| e.seq), Some(3), "oldest retained event comes first");
        let (_, gap) = r.read(2, &[], 5);
        assert!(!gap, "a reader exactly at the oldest retained event lost nothing");
        let (_, gap) = r.read(r.last_seq(), &[], 5);
        assert!(!gap);
    }

    #[test]
    fn activity_is_merged_and_flushed_before_other_events() {
        let mut r = EventRing::default();
        r.activity(3);
        r.activity(4);
        // Another event first records the merged activity, so order holds.
        r.push("focus", json!({}));
        let (ev, _) = r.read(0, &[], 10);
        let kinds: Vec<&str> = ev.iter().map(|e| e.kind).collect();
        assert_eq!(kinds.last(), Some(&"focus"));
        let total: u64 = ev.iter().filter(|e| e.kind == "changed").map(|e| e.detail["count"].as_u64().unwrap()).sum();
        assert_eq!(total, 7, "every reported change is counted once");
    }
}

#[cfg(test)]
mod route_tests {
    use super::route_class;

    /// The `network-hints` experiment never reports a query, an identifier or
    /// a long segment: only short lowercase words survive.
    #[test]
    fn route_classes_drop_identifiers_and_queries() {
        assert_eq!(route_class("http://a.test/s3/ledger"), "/:x/ledger");
        assert_eq!(route_class("http://a.test/api/orders/1234/cancel?token=abc#f"), "/api/orders/:x/cancel");
        assert_eq!(route_class("http://a.test/users/Alice/settings"), "/users/:x/settings");
        assert_eq!(route_class("http://a.test/one/two/three/four/five"), "/one/two/three/four/…");
        assert_eq!(route_class("http://a.test/averyveryverylongsegmentname"), "/:x");
        assert_eq!(route_class("not a url"), "/");
        // Letter-only tokens are masked too (S4a review).
        assert_eq!(route_class("http://a.test/invite/kqzwjxhgfvbmtnrl"), "/invite/:x");
        assert_eq!(route_class("http://a.test/s/deadbeefcafe"), "/:x/:x");
        assert_eq!(route_class("http://a.test/api/order-items/zxcvb"), "/api/order-items/:x");
        assert_eq!(route_class("http://a.test/checkout/payment"), "/checkout/payment");
    }
}

/// Settling against a clock that only moves when everything waits, so a page's
/// changes arrive exactly when the test says, however loaded the machine is
/// (issue #29). That changes really are reported from a page is shown by
/// `a_busy_page_bounds_every_settle` in `tests/large_pages.rs`.
#[cfg(test)]
mod settle_tests {
    use super::*;
    use std::time::Duration;

    fn page() -> StateHandle {
        StateHandle::new("main".into(), Some("doc".into()), "http://a.test/".into())
    }

    /// Settle while the page reports a change every `every` for `during`.
    /// Answers whether it settled, and after how long.
    async fn settle_while_changing(every: Duration, during: Duration, deadline: Duration) -> (bool, Duration) {
        let st = page();
        let start = Instant::now();
        let changes = async {
            while start.elapsed() + every <= during {
                tokio::time::sleep(every).await;
                note_activity(&st, &json!({"name": NOTIFY_BINDING, "payload": "{\"m\":1}"}));
            }
            std::future::pending::<()>().await;
        };
        tokio::select! {
            r = settled(&st, start, start + deadline) => (r, start.elapsed()),
            () = changes => unreachable!("it never ends"),
        }
    }

    const MIN: Duration = Duration::from_secs(60);

    #[tokio::test(start_paused = true)]
    async fn a_page_that_keeps_changing_is_waited_for_up_to_the_bound() {
        // 99 ms apart: just too close together to be quiet.
        for every in [5, 30, 99] {
            let (ok, took) = settle_while_changing(Duration::from_millis(every), MIN, MIN).await;
            assert!(!ok, "a change every {every} ms is not quiet");
            assert!(took >= limits::SETTLE_MAX && took < limits::SETTLE_MAX + Duration::from_millis(10), "every {every} ms: {took:?}");
        }
    }

    #[tokio::test(start_paused = true)]
    async fn a_page_that_stops_changing_settles_after_the_quiet_time() {
        let (ok, took) = settle_while_changing(Duration::from_millis(30), Duration::from_millis(600), MIN).await;
        let quiet = Duration::from_millis(600) + limits::SETTLE_QUIET;
        assert!(ok && took >= quiet && took < quiet + Duration::from_millis(10), "{ok} {took:?}");
        // Never sooner than the quiet time, even if nothing changes at all.
        let (ok, took) = settle_while_changing(MIN, Duration::ZERO, MIN).await;
        assert!(ok && took >= limits::SETTLE_QUIET && took < limits::SETTLE_QUIET + Duration::from_millis(10), "{ok} {took:?}");
    }

    #[tokio::test(start_paused = true)]
    async fn a_navigation_under_way_and_the_deadline_bound_it_too() {
        let st = page();
        st.update(|s| s.nav_pending = true);
        let start = Instant::now();
        assert!(!settled(&st, start, start + MIN).await, "quiet, but a page is loading");
        assert!(start.elapsed() >= limits::SETTLE_MAX, "{:?}", start.elapsed());
        let (ok, took) = settle_while_changing(Duration::from_millis(30), MIN, Duration::from_millis(400)).await;
        assert!(!ok && took >= Duration::from_millis(400) && took < Duration::from_millis(410), "{ok} {took:?}");
    }
}

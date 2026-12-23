//! The page session: attachment, event pump, request policy and page state.
//!
//! The event pump is the single consumer of browser events. It never waits on the
//! agent or on page work; it only updates [`PageState`] and answers paused network
//! requests from the policy. Waiters watch a version counter, so an event that
//! arrives *before* the reply to the command that caused it is never missed.

use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::{Arc, Mutex};

use serde_json::{Value, json};
use tokio::sync::{mpsc, watch};
use tokio::time::Instant;

use crate::cdp::{CdpError, Connection, Event};
use crate::limits;
use crate::policy::{OriginPolicy, origin_of, redact_url};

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
    pub dialog: Option<String>,
    /// Renderer crash or target detach: the page is gone.
    pub lost: bool,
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
    /// Document (loader) whose dispatch guard could not be read back after
    /// input: it is removed before the next action (`act::disarm_unread_guard`).
    pub guard_unread: Option<String>,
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
    pub events: EventRing,
    /// Loader ID → document number, for `d<n>` handles.
    docs: HashMap<String, u64>,
    last_doc: u64,
}

impl PageState {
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
    fn new(main_frame: String, loader: Option<String>, url: String) -> Self {
        let st = PageState { main_frame, loader, url, ..Default::default() };
        let (tx, _) = watch::channel(0);
        StateHandle { state: Arc::new(Mutex::new(st)), version: Arc::new(tx) }
    }

    pub fn with<R>(&self, f: impl FnOnce(&PageState) -> R) -> R {
        f(&self.state.lock().expect("page state poisoned"))
    }

    fn update(&self, f: impl FnOnce(&mut PageState)) {
        f(&mut self.state.lock().expect("page state poisoned"));
        self.version.send_modify(|v| *v += 1);
    }

    /// Mutate bookkeeping that no waiter depends on (no version bump).
    pub fn quietly<R>(&self, f: impl FnOnce(&mut PageState) -> R) -> R {
        f(&mut self.state.lock().expect("page state poisoned"))
    }

    pub fn subscribe(&self) -> watch::Receiver<u64> {
        self.version.subscribe()
    }
}

/// An attached page plus everything the actions need.
#[derive(Debug)]
pub struct Session {
    pub conn: Connection,
    /// Flattened CDP session for the page target.
    pub sid: String,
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

/// Present a tab to its pages as a person's foreground tab in a focused window
/// (docs/decisions/D14-foreground-focus.md).
///
/// Headless Chrome has no focused window until the first real input reaches it.
/// Until then `document.hasFocus()` is false and focus is deferred: `focus()`,
/// `autofocus` and `DOM.focus` move the active element without firing `focus`,
/// `blur`, `focusin` or `focusout`, and the first mouse press releases them all
/// at once together with a `window` `focus` event. A page's focus handlers then
/// run later than in a person's browser (found at S3 review: a list whose focus
/// handler re-orders its options ran that handler after Schlub's choice instead
/// of before it).
///
/// Two commands give the faithful behaviour, measured against a visible Chrome
/// window on Chrome 159 (D14):
/// * `Page.bringToFront` makes this the browser's active tab, the state a
///   person's visible tab is in;
/// * focus emulation makes the page focused regardless of operating-system
///   window focus, which a headless browser cannot hold. It persists for the
///   target across navigations, including cross-site ones that swap the
///   renderer process.
///
/// Both are required: without them Schlub would silently differ from a real
/// browser, so a browser that lacks either is refused as incompatible
/// (`foreground_focus` capability). When Schlub manages several tabs, the
/// active one is presented this way and the others are put in the background
/// by turning focus emulation off for them, which gives the unfocused state a
/// real background tab has (`document.hasFocus()` false, `blur` on its active
/// element).
async fn foreground(conn: &Connection, sid: &str, deadline: Instant) -> Result<(), CdpError> {
    conn.call("Page.bringToFront", json!({}), Some(sid), deadline).await?;
    conn.call("Emulation.setFocusEmulationEnabled", json!({"enabled": true}), Some(sid), deadline).await?;
    Ok(())
}

impl Session {
    /// Requests refused by origin policy so far in this session (page loads, redirects
    /// and subresources). Read at the end of the job for the `blocked_requests`
    /// warning: a subresource can be refused at any time, not only during navigation.
    pub fn denials(&self) -> Denials {
        self.state.with(|s| s.denials.clone())
    }

    /// Attach to the initial blank page and install browser-wide request policy
    /// before anything can load.
    pub async fn attach(
        conn: Connection,
        mut events: mpsc::Receiver<Event>,
        policy: Arc<OriginPolicy>,
        experiments: crate::runtime::Experiments,
        deadline: Instant,
    ) -> Res<Session> {
        // Policy first: browser-level Fetch interception pauses every request from
        // every target (pages, frames, redirect hops, subresources) at request stage.
        conn.call("Fetch.enable", json!({"patterns": [{"urlPattern": "*", "requestStage": "Request"}]}), None, deadline).await?;
        conn.call("Browser.setDownloadBehavior", json!({"behavior": "deny"}), None, deadline).await?;

        // The initial blank page is created asynchronously at startup; on a busy
        // host it can appear after the browser already answers protocol calls
        // (seen once in 33 lab runs with Chrome for Testing 150). Look again until
        // the attach deadline rather than failing on the first look. Target
        // discovery is not enabled, so nothing queues on the event channel meanwhile.
        let target_id = loop {
            let targets = conn.call("Target.getTargets", json!({}), None, deadline).await?;
            let page = targets["targetInfos"]
                .as_array()
                .and_then(|a| a.iter().find(|t| t["type"] == "page"))
                .and_then(|t| t["targetId"].as_str())
                .map(str::to_string);
            if let Some(id) = page {
                break id;
            }
            if Instant::now() + std::time::Duration::from_millis(20) >= deadline {
                return Err(BrowserError::internal("the browser did not open its initial page before the startup deadline"));
            }
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        };
        let attached = conn.call("Target.attachToTarget", json!({"targetId": target_id, "flatten": true}), None, deadline).await?;
        let sid = attached["sessionId"].as_str().ok_or_else(|| BrowserError::internal("attach returned no session"))?.to_string();

        // Start the pump before enabling page events so none queue up unconsumed.
        // Until the frame tree is known, main-frame events are matched by "no parent".
        let tree_placeholder = StateHandle::new(String::new(), None, String::new());
        let state = tree_placeholder.clone();
        let pump_conn = conn.clone();
        let pump_policy = policy.clone();
        let pump_sid = sid.clone();
        tokio::spawn(async move {
            while let Some(ev) = events.recv().await {
                handle_event(&ev, &pump_conn, &pump_policy, &pump_sid, &state);
            }
            // The event stream only ends when the connection does: the page is gone.
            state.update(|s| {
                if !s.lost {
                    s.events.push("lost", json!({}));
                }
                s.lost = true;
            });
        });

        conn.call("Page.enable", json!({}), Some(&sid), deadline).await?;
        conn.call("Page.setLifecycleEventsEnabled", json!({"enabled": true}), Some(&sid), deadline).await?;
        // Before any page loads, so the first document already sees a person's
        // foreground tab (see `foreground`).
        foreground(&conn, &sid, deadline).await?;
        // Activity reports from our isolated world. Scoped to contexts named like
        // ours, so the page's own world never has the function. Runtime.enable is
        // not needed for `Runtime.bindingCalled` (checked against Chrome 159).
        conn.call("Runtime.addBinding", json!({"name": NOTIFY_BINDING, "executionContextName": WORLD_NAME}), Some(&sid), deadline).await?;
        // The dispatch guard's listeners, installed in our world in every new
        // document before page scripts run (see `act::GUARD_PRE`). Documents
        // that existed before this call (the first blank page) fall back to
        // listeners added when a guard is armed.
        conn.call(
            "Page.addScriptToEvaluateOnNewDocument",
            json!({"source": super::act::GUARD_PRE, "worldName": WORLD_NAME}),
            Some(&sid),
            deadline,
        )
        .await?;
        let tree = conn.call("Page.getFrameTree", json!({}), Some(&sid), deadline).await?;
        let frame = &tree["frameTree"]["frame"];
        let main = frame["id"].as_str().ok_or_else(|| BrowserError::internal("no main frame"))?.to_string();
        let loader = frame["loaderId"].as_str().map(str::to_string);
        let url = frame["url"].as_str().unwrap_or_default().to_string();
        tree_placeholder.update(|s| {
            s.main_frame = main;
            if s.loader.is_none() {
                s.loader = loader;
            }
            if s.url.is_empty() {
                s.url = url;
            }
        });
        // Requests are noted only under `--experiment network-hints`.
        tree_placeholder.quietly(|s| s.record_requests = experiments.network_hints);
        Ok(Session {
            conn,
            sid,
            state: tree_placeholder,
            policy,
            refs: Mutex::new(RefTable::default()),
            views: Mutex::default(),
            extracts: Mutex::default(),
            experiments,
            world_lock: tokio::sync::Mutex::new(()),
        })
    }

    /// Call a method on the page session.
    pub async fn page(&self, method: &str, params: Value, deadline: Instant) -> Result<Value, CdpError> {
        self.conn.call(method, params, Some(&self.sid), deadline).await
    }

    /// Fail fast if the page or connection is gone, or a dialog is blocking it.
    pub fn check_alive(&self) -> Res<()> {
        if self.conn.is_closed() || self.state.with(|s| s.lost) {
            return Err(BrowserError::session_lost());
        }
        if self.state.with(|s| s.dialog.is_some()) {
            return Err(BrowserError::dialog());
        }
        Ok(())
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
        let _ = self.page("Runtime.evaluate", json!({"expression": WATCH_SCRIPT, "contextId": ctx, "returnByValue": true}), deadline).await;
        if let Some(l) = loader {
            self.state.update(|s| s.world = Some((l, ctx)));
        }
        Ok(ctx)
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
        let limit = (start + limits::SETTLE_MAX).min(deadline);
        let mut rx = self.state.subscribe();
        loop {
            rx.borrow_and_update();
            let now = Instant::now();
            let (pending, last, lost, dialog) = self.state.with(|s| (s.nav_pending, s.last_change, s.lost, s.dialog.is_some()));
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
    pub async fn settle_owed(&self, deadline: Instant) {
        if let Some(at) = self.state.quietly(|s| s.owed_settle.take()) {
            self.settle_since(at, deadline).await;
        }
    }

    /// Release remote objects created during a step.
    pub async fn release_objects(&self, deadline: Instant) {
        let _ = self.page("Runtime.releaseObjectGroup", json!({"objectGroup": "schlub"}), deadline).await;
    }
}

/// Page-side activity counter, installed once per document in our isolated world.
/// It observes the document and every open shadow root it can find (closed roots
/// are invisible to it; the accessibility tree still covers them), and counts
/// input and focus events. Reports are throttled to one per 25 ms through the
/// binding; `total` can also be read directly. Nothing here is visible to page
/// scripts, which run in a different world.
const WATCH_SCRIPT: &str = r#"(() => {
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

fn handle_event(ev: &Event, conn: &Connection, policy: &OriginPolicy, sid: &str, state: &StateHandle) {
    match ev.method.as_str() {
        // Browser-wide interception: decide every request against the exact-origin
        // policy. Detached sends keep the pump from ever blocking.
        "Fetch.requestPaused" => {
            let request_id = ev.params["requestId"].as_str().unwrap_or_default().to_string();
            let url = ev.params["request"]["url"].as_str().unwrap_or_default();
            if policy.allows(url) {
                conn.send_detached("Fetch.continueRequest", json!({"requestId": request_id}), ev.session_id.as_deref());
                let kind = ev.params["resourceType"].as_str().unwrap_or_default();
                if matches!(kind, "XHR" | "Fetch" | "Document") {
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
                let origin = origin_of(url);
                let is_nav = ev.params["resourceType"] == "Document";
                state.update(|s| {
                    s.denials.count += 1;
                    if is_nav {
                        s.denials.navigations += 1;
                    }
                    if !s.denials.origins.contains(&origin) && s.denials.origins.len() < MAX_DENIAL_ORIGINS {
                        s.denials.origins.push(origin);
                    }
                });
            }
        }
        _ if ev.session_id.as_deref() != Some(sid)
            // Events from the browser target or other sessions.
            && ev.method == "Target.detachedFromTarget" && ev.params["sessionId"].as_str() == Some(sid) =>
        {
            state.update(|s| s.lost = true);
        }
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
                } else if s.loader.as_deref() == Some(loader.as_str()) {
                    let first = s.lifecycle.insert(name.clone());
                    if first && (name == "DOMContentLoaded" || name == "load") {
                        if name == "DOMContentLoaded" {
                            s.nav_pending = false;
                        }
                        let doc = s.document_handle(&loader);
                        let state = if name == "load" { "load" } else { "domContentLoaded" };
                        s.events.push("document", json!({"document": doc, "state": state}));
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
        "Runtime.bindingCalled" => {
            if ev.params["name"] != NOTIFY_BINDING {
                return;
            }
            // Bounded parse of a tiny report; anything malformed counts as one change.
            let payload = ev.params["payload"].as_str().unwrap_or_default();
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
        "Input.dragIntercepted" => {
            let data = ev.params["data"].clone();
            state.update(|s| s.drag = Some(data));
        }
        "Page.javascriptDialogOpening" => {
            let kind = ev.params["type"].as_str().unwrap_or("dialog").to_string();
            state.update(|s| {
                s.events.push("dialog", json!({"open": true, "dialogType": kind}));
                s.dialog = Some(kind);
            });
        }
        "Page.javascriptDialogClosed" => state.update(|s| {
            s.events.push("dialog", json!({"open": false}));
            s.dialog = None;
        }),
        "Inspector.targetCrashed" | "Inspector.detached" => state.update(|s| {
            s.events.push("lost", json!({}));
            s.lost = true;
        }),
        _ => {}
    }
}

/// Wait until `cond` holds, the page is lost, or `deadline` passes. Re-evaluates on
/// every state change, so it cannot miss an update that raced with the caller.
pub async fn wait_state(state: &StateHandle, deadline: Instant, cond: impl Fn(&PageState) -> bool) -> Res<()> {
    let mut rx = state.subscribe();
    loop {
        rx.borrow_and_update();
        let (ok, lost) = state.with(|s| (cond(s), s.lost));
        if ok {
            return Ok(());
        }
        if lost {
            return Err(BrowserError::session_lost());
        }
        match tokio::time::timeout_at(deadline, rx.changed()).await {
            Ok(Ok(())) => {}
            Ok(Err(_)) => return Err(BrowserError::session_lost()),
            Err(_) => return Err(BrowserError::deadline("The page did not reach the requested state in time.")),
        }
    }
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

//! Tabs, windows and the foreground: the browser-level half of a session (S4b).
//!
//! One [`Tabs`] registry per browser session owns every page target: the first
//! blank tab, tabs the agent opens (`tab new`) and tabs or windows a page
//! opens (popups, `target=_blank`). It is also the single consumer of browser
//! events (the *router*): it answers paused requests from the origin policy,
//! follows the target lifecycle and hands each tab's own events to that tab's
//! [`PageState`](super::session::PageState).
//!
//! **Attachment.** Browser-level auto-attach (`Target.setAutoAttach` with
//! `waitForDebuggerOnStart`) attaches every new page target before its first
//! script runs. Schlub sets the tab up (page events, our isolated world's
//! binding and guard script) and decides whether it takes the foreground
//! while it is paused, then lets it run. A popup therefore already sees the
//! focus state a person's browser gives it in its first script, and the click
//! that opened it can report it (`act` → `data.newTabs`).
//!
//! **Foreground.** D14 extended: exactly one tab is presented as a person's
//! foreground tab (brought to front, focus emulation on); every other tab is in
//! the background (emulation off). Switches are serialized and use the order
//! measured against a headed reference (experiments/tabs-probe): the old tab
//! first (emulation off; its window minimized when the new tab is in another
//! window), then the new tab (window restored, brought to front, emulation on).
//! That reproduces the headed event order exactly: the old tab's `blur` and
//! `visibilitychange` come before the new tab's `focus`, so no page ever sees
//! two focused tabs. The result is then confirmed by reading
//! `document.hasFocus()` in both tabs. Until it is, input to any tab is refused
//! (`foreground_required`); a switch that cannot be confirmed leaves the
//! foreground *uncertain* and input stays refused until the agent focuses a tab
//! again. Headless Chrome keeps each window's own focus, so a background
//! window is minimized to blur it (its pages then see `hidden`, like a
//! minimized window on a desktop; docs/s4b.md#background-visibility).
//!
//! **Routing.** Work is never moved to another tab implicitly: every page
//! operation names its tab, or there is exactly one open tab. A tab that
//! closes, crashes or detaches stays closed (`tab_closed`); its handle is
//! never reused and no other target ever answers for it.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, Weak};
use std::time::Duration;

use serde_json::{Value, json};
use tokio::sync::{mpsc, watch};
use tokio::time::Instant;

use crate::cdp::{CdpError, Connection, Event};
use crate::policy::{Access, OriginPolicy, origin_of, redact_url};
use crate::protocol::outcome::ErrorCode;

use super::dialog::OpenDialog;
use super::frames::{Child, MAX_CHILD_SESSIONS, handle_child_event, set_up_child};
use super::session::{Session, StateHandle, handle_event, policy_decision};
use super::{BrowserError, Res};

/// Open tabs a session may hold. A page that opens more has the extra tab
/// closed at once (reported as a `target` event with `change: "refused"`).
pub const MAX_TABS: usize = 16;

/// Top-level targets remembered for classifying document requests.
const MAX_RECENT_TOPS: usize = 256;
/// Closed tabs remembered so their handles answer `tab_closed`, not "unknown".
const MAX_CLOSED_RECORDS: usize = 32;
/// Setting up one new tab (page events, world, guard) while it is paused.
const SETUP_BUDGET: Duration = Duration::from_secs(5);
/// One foreground switch, including its confirmation.
const SWITCH_BUDGET: Duration = Duration::from_secs(3);
/// One focus read while confirming a switch. A page that does not answer in
/// this time is checked for a dialog elsewhere that pauses it (`confirm`).
const PROBE_STEP: Duration = Duration::from_millis(400);
/// How long an action waits for the tabs it opened to be attached and placed.
pub const POPUP_WAIT: Duration = Duration::from_secs(2);
/// How long a page-created tab waits to learn whether the agent created it
/// (the reply to `Target.createTarget` can arrive after the attach event).
const CLASSIFY_WAIT: Duration = Duration::from_secs(1);

/// Lifecycle of one tab. See docs/s4b.md#transition-table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    /// Attached and paused (or just attached) while Schlub sets it up.
    Starting,
    Open,
    /// The renderer crashed. The target may still exist; Schlub never reuses it.
    Crashed,
    /// Closed by the page, the agent or the browser, or detached.
    Closed(&'static str),
}

impl Status {
    fn name(self) -> &'static str {
        match self {
            Status::Starting => "starting",
            Status::Open => "open",
            Status::Crashed => "crashed",
            Status::Closed(_) => "closed",
        }
    }
}

/// Who opened a tab.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpenedBy {
    /// The browser's first tab.
    Start,
    /// `tab new`.
    Agent,
    /// A page: `window.open`, a link or form with a target, ...
    Page,
}

#[derive(Debug)]
struct Tab {
    handle: String,
    target_id: String,
    sid: String,
    state: StateHandle,
    page: Option<Arc<Session>>,
    status: Status,
    by: OpenedBy,
    /// Target that opened this one, and whether this page can still reach it
    /// (`window.opener`): `rel=noopener` or a cross-origin isolation policy
    /// sever it while the browser still records who opened the tab.
    opener_target: Option<String>,
    opener_access: bool,
    window: Option<i64>,
    /// Creation order; `act` uses it to find the tabs an input opened.
    seq: u64,
    /// When this tab last became the foreground (switch counter), for choosing
    /// the tab that comes back to the front when the foreground closes.
    fg_at: u64,
    url: String,
}

/// Permissions a page can ask a person for. Schlub has no one to ask, so
/// every request is refused at once, browser-wide, the same way on every
/// build (not left to whatever a headless browser does without a prompt).
/// The page sees an ordinary refusal (`PERMISSION_DENIED`, `"denied"`).
const DENIED_PERMISSIONS: &[&str] = &[
    "geolocation",
    "notifications",
    "camera",
    "microphone",
    "midi",
    "clipboard-read",
    "idle-detection",
    "window-management",
    "local-fonts",
];

async fn deny_permissions(conn: &Connection, deadline: Instant) -> Res<()> {
    for name in DENIED_PERMISSIONS {
        let mut perm = json!({"name": name});
        if *name == "midi" {
            perm["sysex"] = json!(true);
        }
        match conn.call("Browser.setPermission", json!({"permission": perm, "setting": "denied"}), None, deadline).await {
            // A permission this build does not know cannot be requested on it either.
            Ok(_) | Err(CdpError::Protocol { .. }) => {}
            Err(e) => return Err(e.into()),
        }
    }
    Ok(())
}

/// What `begin_switch` decided: the new tab's session and the tab that was
/// in front before (with its page, to confirm it lost focus).
struct SwitchPlan {
    new_sid: String,
    old: Option<(String, Option<Arc<Session>>)>,
    /// The new tab's window, minimized now and to be restored once the new
    /// tab is in front (`present`).
    restore: Option<i64>,
}

/// What an input opened (`Tabs::opened_since`).
#[derive(Debug)]
pub struct Opened {
    /// Summaries of the tabs, as in `tab list`.
    pub tabs: Vec<Value>,
    /// Tabs refused because the session was at its tab limit.
    pub refused: u64,
    /// Every requested tab arrived (or was refused) and was placed in time.
    pub complete: bool,
}

/// Which tab is in front.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Foreground {
    /// No open tab is in front (all closed, or the last switch target closed).
    None,
    Stable(String),
    /// A switch is in progress; input waits for it.
    Switching {
        to: String,
    },
    /// A switch could not be confirmed, or a page moved focus on its own.
    /// Input is refused until a `tab focus` succeeds.
    Uncertain(String),
}

#[derive(Debug, Default)]
struct Registry {
    tabs: Vec<Tab>,
    next_handle: u64,
    /// Window IDs in the order first seen, for `w<n>` handles.
    windows: Vec<i64>,
    minimized: Vec<i64>,
    fg: Option<Foreground>,
    /// The tab an uncertain foreground was being switched to, so that its
    /// close or crash, reported after the switch already failed, still
    /// brings the opener back (`on_gone`).
    uncertain_to: Option<String>,
    switches: u64,
    seq: u64,
    /// `tab new` calls in flight, and targets they created: a tab attached
    /// while one is in flight waits to learn whether it is the agent's.
    agent_creating: usize,
    agent_targets: Vec<String>,
    /// The most recent top-level page targets attached, whatever became of
    /// them (tabs, refused popups past [`MAX_TABS`], targets let go): a
    /// document request in one of them is a page, never a frame (S5). Every
    /// page target attaches paused before it navigates, so its ID is here
    /// before its first request. Bounded by [`MAX_RECENT_TOPS`]; an open tab
    /// past it is still found among `tabs`.
    recent_tops: std::collections::VecDeque<String>,
    /// Frame → owning tab, for attributing refused requests (frame IDs are
    /// unique across the browser; a page's main frame has the target's ID).
    frames: HashMap<String, String>,
    /// Out-of-process frame session → owning tab (`frames`). Bounded per tab
    /// by [`super::frames::MAX_CHILD_SESSIONS`]; trimmed with closed tabs.
    children: HashMap<String, String>,
    /// Session-level record of tabs a page tried to open past [`MAX_TABS`].
    refused: u64,
    /// The latest refusals as (creation counter, opener target), so the input
    /// that asked for a refused tab can say so (`opened_since`). Bounded.
    refused_log: std::collections::VecDeque<(u64, Option<String>)>,
}

impl Registry {
    fn by_handle(&self, h: &str) -> Option<&Tab> {
        self.tabs.iter().find(|t| t.handle == h)
    }
    fn by_handle_mut(&mut self, h: &str) -> Option<&mut Tab> {
        self.tabs.iter_mut().find(|t| t.handle == h)
    }
    /// The newest record for a target: a target that detached and attached
    /// again has an older, closed record too.
    fn by_target(&self, id: &str) -> Option<&Tab> {
        self.tabs.iter().rev().find(|t| t.target_id == id)
    }
    fn by_target_mut(&mut self, id: &str) -> Option<&mut Tab> {
        self.tabs.iter_mut().rev().find(|t| t.target_id == id)
    }
    fn open_count(&self) -> usize {
        self.tabs.iter().filter(|t| matches!(t.status, Status::Starting | Status::Open)).count()
    }
    fn window_handle(&self, id: Option<i64>) -> Option<String> {
        let id = id?;
        self.windows.iter().position(|w| *w == id).map(|i| format!("w{}", i + 1))
    }
    fn fg(&self) -> Foreground {
        self.fg.clone().unwrap_or(Foreground::None)
    }
    fn fg_handle(&self) -> Option<&str> {
        match &self.fg {
            Some(Foreground::Stable(h)) => Some(h),
            _ => None,
        }
    }
    /// Drop the oldest closed records beyond the bound.
    fn trim_closed(&mut self) {
        let closed = self.tabs.iter().filter(|t| matches!(t.status, Status::Closed(_))).count();
        if closed > MAX_CLOSED_RECORDS
            && let Some(i) = self.tabs.iter().position(|t| matches!(t.status, Status::Closed(_)))
        {
            let t = self.tabs.remove(i);
            self.frames.retain(|_, h| *h != t.handle);
            self.children.retain(|_, h| *h != t.handle);
        }
    }
}

/// The tab registry of one browser session.
#[derive(Debug)]
pub struct Tabs {
    conn: Connection,
    policy: Arc<OriginPolicy>,
    experiments: crate::runtime::Experiments,
    reg: Mutex<Registry>,
    /// Bumped on every registry change; waiters re-check on it.
    version: watch::Sender<u64>,
    /// Serializes foreground switches (one at a time, across all tabs).
    switch_lock: tokio::sync::Mutex<()>,
    /// Downloads, uploads and printed PDFs of this browser session (S4c).
    transfers: Arc<super::files::Transfers>,
    me: Weak<Tabs>,
}

/// Page `document.hasFocus()` and visibility, read in our isolated world.
/// How long a switch waits for the old page to see its blur.
const BLUR_WAIT: Duration = Duration::from_millis(1000);

/// `[hasFocus, visibilityState, visibility events seen, window blurs seen]`,
/// read in our world. A count is `-1` in a document without our early script
/// (the first blank page): see `act::GUARD_PRE`.
const FOCUS_PROBE: &str = "JSON.stringify([document.hasFocus(), document.visibilityState, typeof globalThis.__schlubVis === 'number' ? globalThis.__schlubVis : -1, typeof globalThis.__schlubBlur === 'number' ? globalThis.__schlubBlur : -1])";

/// Wait for a reply that a tab's own process gives, or for a page dialog open
/// in that tab, whichever comes first (`Some(dialog)`): the dialog pauses the
/// process, so the reply would only come once it is answered.
async fn reply_or_dialog(q: crate::cdp::Queued, state: &StateHandle, deadline: Instant) -> Result<Option<OpenDialog>, CdpError> {
    let mut rx = state.subscribe();
    let reply = q.reply(deadline);
    tokio::pin!(reply);
    loop {
        rx.borrow_and_update();
        if let Some(d) = state.with(|s| s.dialog.clone()) {
            return Ok(Some(d));
        }
        tokio::select! {
            r = &mut reply => return r.map(|_| None),
            changed = rx.changed() => {
                if changed.is_err() {
                    return reply.await.map(|_| None);
                }
            }
        }
    }
}

/// A parsed [`FOCUS_PROBE`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Probe {
    focused: bool,
    visible: bool,
    /// Visibility events seen; `None` where that is not counted.
    vis_events: Option<u64>,
    /// Window blur events seen; `None` where that is not counted.
    blur_events: Option<u64>,
}

fn parse_probe(v: &str) -> Option<Probe> {
    let a: Value = serde_json::from_str(v).ok()?;
    let count = |v: &Value| v.as_i64().and_then(|n| u64::try_from(n).ok());
    Some(Probe { focused: a[0] == true, visible: a[1] == "visible", vis_events: count(&a[2]), blur_events: count(&a[3]) })
}

impl Tabs {
    /// Install browser-wide request policy, start the router and attach the
    /// browser's first tab, presented as the foreground tab (D14).
    pub async fn start(
        conn: Connection,
        events: mpsc::Receiver<Event>,
        policy: Arc<OriginPolicy>,
        experiments: crate::runtime::Experiments,
        transfers: Arc<super::files::Transfers>,
        deadline: Instant,
    ) -> Res<Arc<Tabs>> {
        // Policy first: browser-level Fetch interception pauses every request from
        // every target (pages, frames, popups, redirect hops, subresources).
        conn.call("Fetch.enable", json!({"patterns": [{"urlPattern": "*", "requestStage": "Request"}]}), None, deadline).await?;
        // Downloads go to quarantine under a grant, and are denied otherwise;
        // both are reported to the router (S4c, `files`).
        transfers.install(deadline).await?;
        deny_permissions(&conn, deadline).await?;
        let (version, _) = watch::channel(0);
        let tabs = Arc::new_cyclic(|me| Tabs {
            conn: conn.clone(),
            policy,
            experiments,
            reg: Mutex::new(Registry::default()),
            version,
            switch_lock: tokio::sync::Mutex::new(()),
            transfers,
            me: me.clone(),
        });
        // The router holds the registry only weakly, so dropping the session
        // drops every page even while the connection is still closing.
        let weak = Arc::downgrade(&tabs);
        tokio::spawn(route(weak, events));
        // Lifecycle events (destroyed, crashed, info changed) for every target.
        conn.call("Target.setDiscoverTargets", json!({"discover": true}), None, deadline).await?;
        // Attach every page target, existing and future, paused before its
        // first script. Only pages: frames and workers belong to their page.
        conn.call(
            "Target.setAutoAttach",
            json!({"autoAttach": true, "waitForDebuggerOnStart": true, "flatten": true, "filter": [{"type": "page"}]}),
            None,
            deadline,
        )
        .await?;
        // The browser's first blank tab is attached already, or is attached as
        // soon as the browser creates it (on a busy host it can appear after
        // the browser already answers protocol calls; seen once in 33 runs).
        tabs.wait(deadline, |r| {
            r.tabs.iter().any(|t| t.status == Status::Open) || r.tabs.iter().any(|t| matches!(t.status, Status::Closed(_)))
        })
        .await;
        let first = tabs.with(|r| r.tabs.iter().find(|t| t.status == Status::Open).map(|t| t.handle.clone()));
        let Some(first) = first else {
            let failed = tabs.with(|r| r.tabs.iter().any(|t| matches!(t.status, Status::Closed(_))));
            return Err(if failed {
                BrowserError::internal("the browser's first tab could not be set up")
            } else {
                BrowserError::internal("the browser did not open its initial page before the startup deadline")
            });
        };
        // Before any page loads, so the first document already sees a person's
        // foreground tab (D14). Its failure is an incompatible browser.
        tabs.switch_to(&first, "start", deadline).await.map_err(|e| {
            if e.code == ErrorCode::EngineIncompatible {
                e
            } else {
                BrowserError::internal("the first tab could not be brought to the front")
            }
        })?;
        Ok(tabs)
    }

    /// This session's transfer store (S4c).
    pub fn transfers(&self) -> Arc<super::files::Transfers> {
        self.transfers.clone()
    }

    /// The tab a frame belongs to, for a download it started.
    fn tab_of_frame(&self, frame: &str) -> Option<(String, StateHandle)> {
        self.with(|r| {
            // A tab's main frame has its target's ID, even before it navigated.
            let t = match r.frames.get(frame) {
                Some(h) => r.by_handle(h),
                None => r.tabs.iter().find(|t| t.target_id == frame),
            }?;
            Some((t.handle.clone(), t.state.clone()))
        })
    }

    fn with<R>(&self, f: impl FnOnce(&Registry) -> R) -> R {
        f(&self.reg.lock().expect("tab registry poisoned"))
    }

    fn update<R>(&self, f: impl FnOnce(&mut Registry) -> R) -> R {
        let r = f(&mut self.reg.lock().expect("tab registry poisoned"));
        self.version.send_modify(|v| *v += 1);
        r
    }

    /// Wait until `cond` holds or `deadline` passes. Returns whether it held.
    async fn wait(&self, deadline: Instant, cond: impl Fn(&Registry) -> bool) -> bool {
        let mut rx = self.version.subscribe();
        loop {
            rx.borrow_and_update();
            if self.with(&cond) {
                return true;
            }
            if self.conn.is_closed() || tokio::time::timeout_at(deadline, rx.changed()).await.is_err() {
                return self.with(&cond);
            }
        }
    }

    // ---------------------------------------------------------------------
    // Queries used by the controller and the page layer.
    // ---------------------------------------------------------------------

    /// The open tab a request is for: the named one, or the only open tab.
    /// Never another one: a closed tab is `tab_closed`, an unknown handle is
    /// `invalid_request`, and several open tabs without a name is `ambiguous`.
    pub fn resolve(&self, requested: Option<&str>) -> Res<(String, Arc<Session>)> {
        self.with(|r| match requested {
            Some(h) => match r.by_handle(h) {
                None => Err(BrowserError::new(
                    ErrorCode::InvalidRequest,
                    format!("There is no tab {h} in this session; `tab list` shows the open tabs."),
                )),
                Some(t) => match (t.status, &t.page) {
                    (Status::Open, Some(p)) => Ok((t.handle.clone(), p.clone())),
                    (Status::Starting, _) | (Status::Open, None) => {
                        Err(BrowserError::new(ErrorCode::Busy, format!("Tab {h} is still opening; try again in a moment.")))
                    }
                    (Status::Crashed, _) => {
                        Err(BrowserError::tab_closed(format!("Tab {h} crashed. Close it with `tab close` and open another."))
                            .detail(json!({"tab": h, "reason": "crashed"})))
                    }
                    (Status::Closed(why), _) => {
                        Err(BrowserError::tab_closed(format!("Tab {h} was {why}.")).detail(json!({"tab": h, "reason": why})))
                    }
                },
            },
            None => {
                let open: Vec<&Tab> = r.tabs.iter().filter(|t| matches!(t.status, Status::Open | Status::Starting)).collect();
                match open.as_slice() {
                    [t] => match &t.page {
                        Some(p) if t.status == Status::Open => Ok((t.handle.clone(), p.clone())),
                        _ => Err(BrowserError::new(ErrorCode::Busy, format!("Tab {} is still opening; try again in a moment.", t.handle))),
                    },
                    [] => Err(BrowserError::tab_closed("No tab is open in this session. Open one with `tab new`.")),
                    many => {
                        let mut e = BrowserError::new(
                            ErrorCode::Ambiguous,
                            format!(
                                "This session has {} open tabs; name one with `tab` (for example \"tab\": \"{}\").",
                                many.len(),
                                many[0].handle
                            ),
                        );
                        e.candidates = many.iter().map(|t| summary(r, t)).collect();
                        Err(e)
                    }
                }
            }
        })
    }

    /// Like [`Tabs::resolve`], but a closed or crashed tab's page is returned
    /// too: `events` can still read its ring (the last event says why it went).
    pub fn resolve_events(&self, requested: Option<&str>) -> Res<(String, Arc<Session>)> {
        if let Some(h) = requested
            && let Some(found) = self.with(|r| r.by_handle(h).and_then(|t| t.page.clone().map(|p| (t.handle.clone(), p))))
        {
            return Ok(found);
        }
        self.resolve(requested)
    }

    /// The tab `tab focus` or `tab close` is about: the named one (which
    /// must exist; its state is checked by the operation), or the only open tab.
    pub fn subject(&self, requested: Option<&str>) -> Res<String> {
        match requested {
            Some(h) => match self.with(|r| r.by_handle(h).map(|t| t.handle.clone())) {
                Some(h) => Ok(h),
                None => Err(BrowserError::new(
                    ErrorCode::InvalidRequest,
                    format!("There is no tab {h} in this session; `tab list` shows the open tabs."),
                )),
            },
            None => self.resolve(None).map(|(h, _)| h),
        }
    }

    /// One tab's summary, as `tab list` shows it.
    pub fn summary_of(&self, handle: &str) -> Option<Value> {
        self.with(|r| r.by_handle(handle).map(|t| summary(r, t)))
    }

    pub fn policy(&self) -> &OriginPolicy {
        &self.policy
    }

    pub fn experiments(&self) -> crate::runtime::Experiments {
        self.experiments
    }

    /// Any open tab's page (the first), for checks that need one page.
    pub fn first_page(&self) -> Option<Arc<Session>> {
        self.with(|r| r.tabs.iter().find(|t| t.status == Status::Open).and_then(|t| t.page.clone()))
    }

    /// The pages of every tab ever attached and still remembered (for loss checks).
    pub fn any_open(&self) -> bool {
        self.with(|r| r.open_count() > 0)
    }

    pub fn foreground(&self) -> Foreground {
        self.with(Registry::fg)
    }

    /// Input may go to `handle` only while it is the stable foreground tab.
    /// Checked when an action starts and again immediately before dispatch.
    pub fn check_input(&self, handle: &str) -> Res<()> {
        let fg = self.foreground();
        match &fg {
            Foreground::Stable(h) if h == handle => Ok(()),
            Foreground::Stable(h) => Err(BrowserError::new(
                ErrorCode::ForegroundRequired,
                format!("Tab {handle} is in the background; tab {h} is in front. Bring it to the front with `tab focus` first."),
            )
            .detail(json!({"tab": handle, "foreground": h}))),
            Foreground::Switching { to } => Err(BrowserError::new(
                ErrorCode::ForegroundRequired,
                format!("The browser is bringing tab {to} to the front; nothing was sent. Try again once it is in front."),
            )
            .detail(json!({"tab": handle, "switching": to}))),
            Foreground::Uncertain(why) => Err(BrowserError::new(
                ErrorCode::ForegroundRequired,
                format!(
                    "Schlub cannot confirm which tab is in front ({why}); nothing was sent. Bring a tab to the front with `tab focus`."
                ),
            )
            .detail(json!({"tab": handle, "uncertain": true}))),
            Foreground::None => Err(BrowserError::new(
                ErrorCode::ForegroundRequired,
                "No tab is in front; nothing was sent. Bring a tab to the front with `tab focus`.",
            )
            .detail(json!({"tab": handle}))),
        }
    }

    /// Creation counter, read before an input so its new tabs can be found.
    pub fn mark(&self) -> u64 {
        self.with(|r| r.seq)
    }

    /// Tabs created after `mark` that `opener` opened (or that a page opened
    /// without recording an opener), once each is attached and placed. Waits
    /// up to `POPUP_WAIT` for `expected` such tabs (the page's
    /// `Page.windowOpen` count), counting tabs refused at the tab limit, and
    /// for any switch they caused.
    pub async fn opened_since(&self, opener: &str, mark: u64, expected: u64, deadline: Instant) -> Opened {
        let until = deadline.min(Instant::now() + POPUP_WAIT);
        let opener_target = self.with(|r| r.by_handle(opener).map(|t| t.target_id.clone())).unwrap_or_default();
        let ours = |o: Option<&str>| o.is_none_or(|o| o == opener_target);
        let mine = |r: &Registry| -> Vec<usize> {
            r.tabs
                .iter()
                .enumerate()
                .filter(|(_, t)| t.seq > mark && t.by == OpenedBy::Page && ours(t.opener_target.as_deref()))
                .map(|(i, _)| i)
                .collect()
        };
        let refused = |r: &Registry| r.refused_log.iter().filter(|(seq, o)| *seq > mark && ours(o.as_deref())).count() as u64;
        let settled = |r: &Registry| {
            let m = mine(r);
            (m.len() as u64) + refused(r) >= expected
                && m.iter().all(|&i| r.tabs[i].status != Status::Starting)
                && !matches!(r.fg, Some(Foreground::Switching { .. }))
        };
        let complete = if expected > 0 || self.with(|r| !mine(r).is_empty()) { self.wait(until, settled).await } else { true };
        // A switch still running (the lock is held) also counts as unplaced.
        let complete = complete && self.switch_lock.try_lock().is_ok();
        self.with(|r| Opened { tabs: mine(r).into_iter().map(|i| summary(r, &r.tabs[i])).collect(), refused: refused(r), complete })
    }

    /// `tab list`: every open, crashed and recently closed tab, the windows
    /// and the foreground.
    pub fn list(&self) -> Value {
        self.with(|r| {
            let tabs: Vec<Value> = r.tabs.iter().map(|t| summary(r, t)).collect();
            let windows: Vec<Value> = r
                .windows
                .iter()
                .enumerate()
                .filter(|(_, id)| r.tabs.iter().any(|t| t.window == Some(**id) && matches!(t.status, Status::Open | Status::Starting)))
                .map(|(i, id)| json!({"window": format!("w{}", i + 1), "minimized": r.minimized.contains(id)}))
                .collect();
            let mut v = json!({"source": "untrusted_page", "tabs": tabs, "windows": windows});
            fg_json(&r.fg(), &mut v);
            if r.refused > 0 {
                v["refusedTabs"] = json!(r.refused);
            }
            v
        })
    }

    // ---------------------------------------------------------------------
    // Agent operations: tab new / focus / close.
    // ---------------------------------------------------------------------

    /// `tab new`: open a blank tab (in a new window when asked), bring it to
    /// the front unless `focus` is false, and return its summary. A URL is
    /// loaded by the caller with an ordinary `navigate` on the new tab.
    pub async fn new_tab(&self, focus: bool, new_window: bool, deadline: Instant) -> Res<Value> {
        if self.with(|r| r.open_count()) >= MAX_TABS {
            return Err(BrowserError::new(
                ErrorCode::BudgetExceeded,
                format!("This session already has {MAX_TABS} open tabs; close one with `tab close` first."),
            )
            .phase("validate"));
        }
        // With no window left (the last tab closed) a tab needs a new window.
        let new_window = new_window || self.with(|r| r.open_count() == 0);
        self.update(|r| r.agent_creating += 1);
        let created = self
            .conn
            .call("Target.createTarget", json!({"url": "about:blank", "background": true, "newWindow": new_window}), None, deadline)
            .await;
        let target = match created.as_ref().ok().and_then(|v| v["targetId"].as_str()) {
            Some(id) => {
                let id = id.to_string();
                self.update(|r| {
                    r.agent_creating -= 1;
                    r.agent_targets.push(id.clone());
                });
                id
            }
            None => {
                self.update(|r| r.agent_creating -= 1);
                return Err(created.err().map(BrowserError::from).unwrap_or_else(|| BrowserError::internal("no new tab")));
            }
        };
        let ready = self.wait(deadline, |r| r.tabs.iter().any(|t| t.target_id == target && t.status != Status::Starting)).await;
        let handle = self.with(|r| r.tabs.iter().find(|t| t.target_id == target && t.status == Status::Open).map(|t| t.handle.clone()));
        let Some(handle) = handle else {
            return Err(if ready {
                BrowserError::internal("the new tab could not be set up")
            } else {
                BrowserError::deadline("The new tab did not finish opening in time.")
            });
        };
        if focus {
            self.switch_to(&handle, "agent", deadline).await?;
        } else if new_window {
            self.background_window(&handle, deadline).await?;
        }
        Ok(self.with(|r| {
            let mut v = json!({"tab": r.by_handle(&handle).map(|t| summary(r, t))});
            fg_json(&r.fg(), &mut v);
            v
        }))
    }

    /// A new window opened in the background (`tab new` with `newWindow` and
    /// without `focus`). Headless Chrome keeps each window's own focus, so the
    /// active tab of a new window sees itself focused and visible next to the
    /// real foreground tab. It is minimized, like every background window,
    /// and confirmed blurred before it is reported (D14: one focused tab).
    /// Serialized with switches, which also minimize and restore windows.
    async fn background_window(&self, handle: &str, deadline: Instant) -> Res<()> {
        let _g = tokio::time::timeout_at(deadline, self.switch_lock.lock())
            .await
            .map_err(|_| BrowserError::deadline("Another tab switch did not finish in time."))?;
        let (window, page) = self.with(|r| r.by_handle(handle).map(|t| (t.window, t.page.clone()))).unwrap_or((None, None));
        if let Some(w) = window
            && !self.with(|r| r.minimized.contains(&w))
        {
            self.set_window(w, true, deadline).await?;
        }
        if let Some(p) = page {
            self.confirm(&p, false, deadline).await.map_err(|e| e.phase("focus"))?;
        }
        Ok(())
    }

    /// `tab focus`: bring a tab to the front (serialized, confirmed). Also the
    /// way out of an uncertain foreground.
    pub async fn focus(&self, handle: &str, deadline: Instant) -> Res<Value> {
        let (h, _) = self.resolve(Some(handle))?;
        let already = matches!(self.foreground(), Foreground::Stable(ref f) if *f == h);
        if !already {
            self.switch_to(&h, "agent", deadline).await?;
        }
        Ok(self.with(|r| {
            let mut v = json!({"tab": r.by_handle(&h).map(|t| summary(r, t)), "changed": !already});
            fg_json(&r.fg(), &mut v);
            v
        }))
    }

    /// `tab close`: ask the page to close, running its `beforeunload` handler.
    /// A handler that asks the user leaves a `beforeunload` dialog open on the
    /// tab: the result is `dialog_pending` and the tab closes once the dialog
    /// is accepted. When the closed tab was in front, its opener (or the tab
    /// most recently in front) comes back to the front and is reported.
    pub async fn close(&self, handle: &str, deadline: Instant) -> Res<Value> {
        let (target, status, sid, state) = self
            .with(|r| r.by_handle(handle).map(|t| (t.target_id.clone(), t.status, t.sid.clone(), t.state.clone())))
            .ok_or_else(|| BrowserError::new(ErrorCode::InvalidRequest, format!("There is no tab {handle} in this session.")))?;
        match status {
            Status::Closed(why) => return Err(BrowserError::tab_closed(format!("Tab {handle} was already {why}."))),
            Status::Starting => {
                return Err(BrowserError::new(ErrorCode::Busy, format!("Tab {handle} is still opening; try again in a moment.")));
            }
            Status::Crashed => {
                // Nothing runs in a crashed tab: close the target directly.
                let _ = self.conn.call("Target.closeTarget", json!({"targetId": target}), None, deadline).await;
            }
            Status::Open => {
                if let Some(d) = state.with(|s| s.dialog.clone()) {
                    return Err(d.pending_error().phase("validate"));
                }
                state.quietly(|s| s.closing = true);
                // `Page.close` runs `beforeunload`; a detach before the reply
                // just means it closed at once.
                match self.conn.call("Page.close", json!({}), Some(&sid), deadline).await {
                    Ok(_) | Err(CdpError::Detached) | Err(CdpError::Protocol { .. }) => {}
                    Err(e) => {
                        state.quietly(|s| s.closing = false);
                        return Err(BrowserError::from(e).phase("dispatch"));
                    }
                }
            }
        }
        // Closed, or held open by a `beforeunload` dialog. Both receivers are
        // subscribed before the first check, so no change is missed.
        let gone = |r: &Registry| r.by_handle(handle).is_none_or(|t| matches!(t.status, Status::Closed(_)));
        let mut rx = state.subscribe();
        let mut reg = self.version.subscribe();
        loop {
            rx.borrow_and_update();
            reg.borrow_and_update();
            if self.with(gone) {
                break;
            }
            if let Some(d) = state.with(|s| s.dialog.clone()) {
                // Named, so it can be answered in one call.
                let mut e = d.pending_error().phase("dispatch");
                e.message = format!(
                    "Tab {handle} asked to confirm leaving the page. Accept the dialog to close it, or dismiss it to keep it open."
                );
                return Err(e);
            }
            tokio::select! {
                _ = rx.changed() => {}
                _ = reg.changed() => {}
                _ = tokio::time::sleep_until(deadline) => {
                    state.quietly(|s| s.closing = false);
                    return Err(BrowserError::deadline(format!("Tab {handle} did not close in time; it may still close.")));
                }
            }
        }
        self.settle_foreground(deadline).await;
        Ok(self.with(|r| {
            let mut v = json!({"tab": r.by_handle(handle).map(|t| summary(r, t))});
            fg_json(&r.fg(), &mut v);
            v
        }))
    }

    /// Wait (bounded) until no switch is running, e.g. the restore after the
    /// tab in front closed, so an answer can name the tab now in front.
    pub async fn settle_foreground(&self, deadline: Instant) {
        self.wait(deadline, |r| !matches!(r.fg, Some(Foreground::Switching { .. }))).await;
        let _ = tokio::time::timeout_at(deadline, self.switch_lock.lock()).await;
    }

    /// The foreground as an answer's fields (`foreground`, and `switching`
    /// or `foregroundUncertain` when it is not stable).
    pub fn foreground_json(&self, into: &mut Value) {
        self.with(|r| fg_json(&r.fg(), into));
    }

    // ---------------------------------------------------------------------
    // The foreground switch.
    // ---------------------------------------------------------------------

    /// Make `to` the foreground tab. Serialized; input is refused until the
    /// result is confirmed. See the module comment for the order.
    async fn switch_to(&self, to: &str, reason: &'static str, deadline: Instant) -> Res<()> {
        let deadline = deadline.min(Instant::now() + SWITCH_BUDGET);
        let _g = tokio::time::timeout_at(deadline, self.switch_lock.lock())
            .await
            .map_err(|_| BrowserError::deadline("Another tab switch did not finish in time."))?;
        // Refused before anything changes: the foreground stays as it was.
        if let Some(e) = self.dialog_blocks(to) {
            return Err(e);
        }
        let r = self.switch_locked(to, reason, deadline).await;
        if let Err(e) = &r {
            self.switch_failed(to, e);
        }
        r
    }

    /// A tab with a page dialog open cannot be brought to the front: the
    /// dialog pauses its scripts, so the focus it would see cannot be
    /// confirmed (every read waits for the dialog), and input to it is
    /// refused anyway until the dialog is answered (`dialog` works on a
    /// background tab). The refusal names the dialog.
    fn dialog_blocks(&self, to: &str) -> Option<BrowserError> {
        let d = self.with(|r| r.by_handle(to).and_then(|t| t.page.clone()))?.state.with(|s| s.dialog.clone())?;
        let mut e = d.pending_error().phase("validate");
        e.message = format!(
            "Tab {to} has a page dialog ({}) open, so it was not brought to the front; nothing changed. Answer it with `dialog` on tab {to} (dialog {}), then bring the tab to the front.",
            d.kind, d.handle
        );
        Some(e)
    }

    /// A page dialog open in a tab related to `handle` by an opener (either
    /// way), as the reason `handle` cannot be confirmed in front (`want`) or
    /// in the background. Only such tabs can share its process and event
    /// loop; a dialog anywhere else does not explain a slow answer.
    fn dialog_elsewhere(&self, handle: &str, want: bool) -> Option<BrowserError> {
        let pages: Vec<(String, Arc<Session>)> = self.with(|r| {
            let me = r.by_handle(handle)?;
            let related = |t: &Tab| {
                me.opener_target.as_deref() == Some(t.target_id.as_str()) || t.opener_target.as_deref() == Some(me.target_id.as_str())
            };
            Some(
                r.tabs
                    .iter()
                    .filter(|t| t.handle != handle && related(t))
                    .filter_map(|t| Some((t.handle.clone(), t.page.clone()?)))
                    .collect(),
            )
        })?;
        let (h, d) = pages.into_iter().find_map(|(h, p)| Some((h, p.state.with(|s| s.dialog.clone())?)))?;
        let mut detail = d.to_json();
        detail["tab"] = json!(h);
        Some(
            BrowserError::new(
                ErrorCode::DialogPending,
                format!(
                    "Tab {handle} could not be confirmed {} because a page dialog ({}) is open in tab {h} and pauses the pages that share its process. Answer it with `dialog` on tab {h} (dialog {}), then use `tab focus`.",
                    if want { "in front" } else { "in the background" },
                    d.kind,
                    d.handle
                ),
            )
            .detail(detail),
        )
    }

    /// After a failed switch: if the target closed mid-switch no tab is in
    /// front (a restore may follow). Anything else leaves the foreground
    /// uncertain, and input is refused until a later switch succeeds.
    fn switch_failed(&self, to: &str, e: &BrowserError) {
        // The tab's own close event can arrive after the command that failed
        // because of it: a failure that says the tab closed counts as closed.
        let closed = e.code == ErrorCode::TabClosed
            || self.with(|r| r.by_handle(to).is_none_or(|t| matches!(t.status, Status::Closed(_) | Status::Crashed)));
        self.update(|r| {
            r.fg = Some(if closed { Foreground::None } else { Foreground::Uncertain(e.message.clone()) });
            r.uncertain_to = (!closed).then(|| to.to_string());
        });
        if closed {
            self.spawn_restore(to.to_string());
        }
    }

    async fn switch_locked(&self, to: &str, reason: &'static str, deadline: Instant) -> Res<()> {
        let page = self.with(|r| r.by_handle(to).and_then(|t| t.page.clone()));
        // Read before anything changes, so `present` can tell when the page
        // has seen its own visibility change.
        let before = match &page {
            Some(p) => self.probe(p, deadline).await.ok(),
            None => None,
        };
        // The tab in front now, read before it is sent back, so the switch
        // can wait for it to have seen its blur.
        let old_page = self.with(|r| match r.fg() {
            Foreground::Stable(h) | Foreground::Switching { to: h } if h != to => {
                r.by_handle(&h).filter(|t| t.status == Status::Open).and_then(|t| t.page.clone())
            }
            _ => None,
        });
        // A page with a dialog open cannot answer until it is answered (see
        // `confirm`): it is not waited for, here or for its blur.
        let old_before = match old_page.as_ref().filter(|p| p.state.with(|s| s.dialog.is_none())) {
            Some(p) => self.probe(p, deadline.min(Instant::now() + BLUR_WAIT)).await.ok().filter(|b| b.focused),
            None => None,
        };
        let plan = self.begin_switch(to, true, deadline).await?;
        if let (Some(op), Some(b)) = (&old_page, old_before) {
            self.await_blur(op, b, deadline).await;
        }
        let presented = self.present(&plan.new_sid, page.as_deref().map(|p| (p, before)), plan.restore, deadline).await?;
        self.finish_switch(to, reason, plan, presented, page, deadline).await
    }

    /// Switch, part 1: mark the switch (input is refused from here) and send
    /// the old tab to the background first, so its blur comes before the new
    /// tab's focus (headed reference order). The new tab may still be
    /// starting (paused, see `set_up`).
    ///
    /// Turning off focus emulation does not take focus from the tab in front
    /// (docs/s4b.md#transition-order); only minimizing its window does. With
    /// `blur_old`, the old tab's window is minimized even when the new tab
    /// shares it, so the old page loses focus by itself, before the new tab
    /// is brought forward. Otherwise one bring-to-front would cause both
    /// changes, delivered to the two renderers separately, and under load the
    /// new tab's focus could arrive first. The new tab's window is left
    /// minimized when it was (`SwitchPlan::restore`): restoring it before the
    /// new tab is in front would show the tab that was there.
    async fn begin_switch(&self, to: &str, blur_old: bool, deadline: Instant) -> Res<SwitchPlan> {
        let plan = self.update(|r| {
            let new = r.by_handle(to).filter(|t| matches!(t.status, Status::Open | Status::Starting)).map(|t| (t.sid.clone(), t.window))?;
            // The tab presented in front before this switch, if still open.
            let old = match r.fg() {
                Foreground::Stable(h) | Foreground::Switching { to: h } if h != to => r
                    .by_handle(&h)
                    .filter(|t| t.status == Status::Open)
                    .map(|t| (t.handle.clone(), t.sid.clone(), t.state.clone(), t.window, t.page.clone())),
                _ => None,
            };
            // After an uncertain switch (or none) it is not known which tab
            // the browser presents focused: every other tab is backgrounded.
            let unknown = matches!(r.fg(), Foreground::Uncertain(_) | Foreground::None);
            let others: Vec<(String, String, StateHandle, Option<i64>)> = if unknown {
                r.tabs
                    .iter()
                    .filter(|t| t.status == Status::Open && t.handle != to)
                    .map(|t| (t.handle.clone(), t.sid.clone(), t.state.clone(), t.window))
                    .collect()
            } else {
                Vec::new()
            };
            r.fg = Some(Foreground::Switching { to: to.to_string() });
            Some((new, old, others))
        });
        let Some(((new_sid, new_win), old, others)) = plan else {
            return Err(BrowserError::tab_closed(format!("Tab {to} closed before it could be brought to the front.")));
        };
        for (h, sid, state, win) in &others {
            self.unfocus(h, sid, state, deadline).await?;
            if let Some(w) = win
                && *win != new_win
                && !self.with(|r| r.minimized.contains(w))
            {
                self.set_window(*w, true, deadline).await?;
            }
        }
        if let Some((h, old_sid, state, old_win, _)) = &old {
            self.unfocus(h, old_sid, state, deadline).await?;
            // Headless keeps each window's own focus: blur another window by
            // minimizing it, and the shared window too with `blur_old`.
            if let (Some(ow), true) = (old_win, blur_old || *old_win != new_win)
                && !self.with(|r| r.minimized.contains(ow))
            {
                self.set_window(*ow, true, deadline).await?;
            }
        }
        let restore = new_win.filter(|w| self.with(|r| r.minimized.contains(w)));
        Ok(SwitchPlan { new_sid, old: old.map(|(h, _, _, _, p)| (h, p)), restore })
    }

    /// Turn focus emulation off in a tab that is sent to the background.
    ///
    /// The page's own process answers this command, and a page dialog (an
    /// `alert` from a timer, say) pauses that process: with one open, or one
    /// that opens while this waits, the reply comes only once the dialog is
    /// answered. Waiting for it made every switch away from such a tab fail
    /// at the switch budget and left the foreground uncertain (issue #23).
    /// So the command is then only *sent*. It keeps its place in the tab's
    /// queue: the paused page runs nothing before the dialog is answered, and
    /// it sees its blur right after, as in a person's browser. `confirm` and
    /// `await_blur` treat a tab with a dialog the same way. A dialog in a
    /// related tab can pause this one too; it is noticed after `PROBE_STEP`,
    /// and `confirm` then names it.
    async fn unfocus(&self, handle: &str, sid: &str, state: &StateHandle, deadline: Instant) -> Res<()> {
        let q = self.conn.enqueue("Emulation.setFocusEmulationEnabled", json!({"enabled": false}), Some(sid), deadline).await?;
        let answered = reply_or_dialog(q, state, deadline);
        tokio::pin!(answered);
        loop {
            match tokio::time::timeout(PROBE_STEP, &mut answered).await {
                Ok(Ok(_)) | Ok(Err(CdpError::Detached)) => return Ok(()),
                Ok(Err(e)) => return Err(BrowserError::from(e)),
                Err(_) if self.dialog_elsewhere(handle, false).is_some() => return Ok(()),
                Err(_) => {}
            }
        }
    }

    /// Switch, part 2: bring the new tab to the front and present it focused.
    ///
    /// A running tab (`page`, with what it reported before the switch) is
    /// shown first and presented focused only once its page has *seen* that
    /// it became visible: Chrome updates `visibilityState` before it
    /// dispatches `visibilitychange`, and the focus emulation reaches the
    /// renderer by another route, so without the wait a page could see
    /// `focus` before `visibilitychange` (headed order: visible first). Our
    /// world counts the events (`act::GUARD_PRE`); where it cannot (the first
    /// blank page), the state is waited for. A paused tab (`None`, see
    /// `set_up`) has both commands only sent, in order; its replies come once
    /// it runs, and its first script sees only the final state.
    ///
    /// The new tab's window (`restore`) is restored once the tab is in
    /// front, so the page shown is the new tab.
    async fn present(
        &self,
        sid: &str,
        page: Option<(&Session, Option<Probe>)>,
        restore: Option<i64>,
        deadline: Instant,
    ) -> Res<Vec<crate::cdp::Queued>> {
        let front = self.conn.enqueue("Page.bringToFront", json!({}), Some(sid), deadline).await?;
        let Some((page, before)) = page else {
            // A paused tab's commands are only queued: its window is shown
            // now, and its first script sees only the final state.
            if let Some(w) = restore {
                self.set_window(w, false, deadline).await?;
            }
            let focus = self.conn.enqueue("Emulation.setFocusEmulationEnabled", json!({"enabled": true}), Some(sid), deadline).await?;
            return Ok(vec![front, focus]);
        };
        front.reply(deadline).await?;
        if let Some(w) = restore {
            self.set_window(w, false, deadline).await?;
        }
        let was_visible = before.is_some_and(|b| b.visible);
        let seen_before = before.and_then(|b| b.vis_events);
        // Bounded: a tab that never reports visible is judged by `confirm`.
        let shown = deadline.min(Instant::now() + Duration::from_millis(500));
        while !was_visible && Instant::now() < shown {
            match self.probe(page, shown).await {
                Ok(p) if p.visible && (seen_before.is_none() || p.vis_events.is_none() || p.vis_events > seen_before) => break,
                Err(e) if e.code == ErrorCode::TabClosed => return Err(e),
                _ => tokio::time::sleep(Duration::from_millis(5)).await,
            }
        }
        let focus = self.conn.enqueue("Emulation.setFocusEmulationEnabled", json!({"enabled": true}), Some(sid), deadline).await?;
        Ok(vec![focus])
    }

    /// Wait until the old tab's page has seen its blur (`before` is what it
    /// reported while still focused). Blink changes a page's focus and
    /// dispatches its `focusout`/`blur` in one task, and each probe is a task
    /// of its own, so a read that finds `hasFocus()` false comes after that
    /// dispatch. The window blur count (`act::GUARD_PRE`) is the direct
    /// evidence; it cannot rise where the top window had already blurred
    /// (focus inside a frame) or is not counted, so there two reads in a row
    /// that find the page unfocused suffice. Bounded (`BLUR_WAIT`): a page
    /// that cannot answer (a busy script) does not hold the switch, and
    /// `finish_switch` still confirms that it lost focus.
    async fn await_blur(&self, page: &Session, before: Probe, deadline: Instant) {
        let until = deadline.min(Instant::now() + BLUR_WAIT);
        let mut unfocused = 0;
        while Instant::now() < until && page.state.with(|s| s.dialog.is_none()) {
            match self.probe(page, until).await {
                Ok(p) if !p.focused => {
                    let counted = matches!((before.blur_events, p.blur_events), (Some(b), Some(n)) if n > b);
                    unfocused += 1;
                    if counted || unfocused >= 2 {
                        return;
                    }
                }
                Ok(_) => unfocused = 0,
                Err(e) if e.code == ErrorCode::TabClosed => return,
                Err(_) => {}
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    }

    /// Read [`FOCUS_PROBE`] in our world.
    async fn probe(&self, page: &Session, deadline: Instant) -> Res<Probe> {
        let ctx = page.world(deadline).await?;
        let r =
            page.page("Runtime.evaluate", json!({"expression": FOCUS_PROBE, "contextId": ctx, "returnByValue": true}), deadline).await?;
        parse_probe(r["result"]["value"].as_str().unwrap_or_default()).ok_or_else(|| BrowserError::internal("unreadable focus probe"))
    }

    /// Switch, part 3: wait for the new tab's replies, confirm that it reports
    /// focus and the old one does not (a page between documents is asked
    /// again), then record the stable foreground and tell both tabs.
    async fn finish_switch(
        &self,
        to: &str,
        reason: &'static str,
        plan: SwitchPlan,
        presented: Vec<crate::cdp::Queued>,
        new_page: Option<Arc<Session>>,
        deadline: Instant,
    ) -> Res<()> {
        for q in presented {
            match &new_page {
                // A dialog the new tab opens meanwhile holds this reply too.
                // The tab cannot be confirmed in front with it open
                // (`confirm`): say so now, naming the dialog.
                Some(p) => {
                    if let Some(d) = reply_or_dialog(q, &p.state, deadline).await? {
                        return Err(d.pending_error().phase("focus"));
                    }
                }
                None => {
                    q.reply(deadline).await?;
                }
            }
        }
        if let Some(p) = &new_page {
            self.confirm(p, true, deadline).await.map_err(|e| e.phase("focus"))?;
        }
        if let Some((_, Some(op))) = &plan.old
            && op.state.with(|s| !s.lost)
        {
            self.confirm(op, false, deadline).await.map_err(|e| e.phase("focus"))?;
        }
        let old_handle = plan.old.map(|o| o.0);
        self.update(|r| {
            r.switches += 1;
            let n = r.switches;
            if let Some(t) = r.by_handle_mut(to) {
                t.fg_at = n;
            }
            r.fg = Some(Foreground::Stable(to.to_string()));
        });
        // Each side records the change in its own event ring.
        if let Some(h) = &old_handle {
            self.push_event(h, json!({"change": "background", "foreground": to}));
        }
        let mut detail = json!({"change": "foreground", "reason": reason});
        if let Some(h) = &old_handle {
            detail["from"] = json!(h);
        }
        self.push_event(to, detail);
        Ok(())
    }

    async fn set_window(&self, window: i64, minimized: bool, deadline: Instant) -> Res<()> {
        let state = if minimized { "minimized" } else { "normal" };
        self.conn.call("Browser.setWindowBounds", json!({"windowId": window, "bounds": {"windowState": state}}), None, deadline).await?;
        self.update(|r| {
            r.minimized.retain(|w| *w != window);
            if minimized {
                r.minimized.push(window);
            }
        });
        Ok(())
    }

    /// Read `document.hasFocus()` in our world until it is `want`, retrying
    /// across a document change, until `deadline`.
    async fn confirm(&self, page: &Session, want: bool, deadline: Instant) -> Res<()> {
        let mut last;
        loop {
            if page.state.with(|s| s.lost) || page.conn.is_closed() {
                return if want {
                    Err(BrowserError::tab_closed("The tab closed while it was being brought to the front."))
                } else {
                    Ok(())
                };
            }
            // A page dialog pauses the page's scripts, and every read waits for
            // it. A tab sent to the background with one open (a page that
            // opened a popup and then an alert) cannot see the change until the
            // dialog is answered, and its focus emulation is already off, so it
            // then finds itself in the background: nothing to wait for. A tab
            // being brought to the front with one open cannot be confirmed.
            if let Some(d) = page.state.with(|s| s.dialog.clone()) {
                return if want { Err(d.pending_error()) } else { Ok(()) };
            }
            // Each read is bounded, so a page that cannot answer is noticed.
            let step = deadline.min(Instant::now() + PROBE_STEP);
            match self.probe(page, step).await {
                Ok(p) => {
                    let focused = p.focused;
                    if focused == want {
                        return Ok(());
                    }
                    last = format!("focus {focused}");
                }
                Err(e) if e.code == ErrorCode::TabClosed => {
                    return if want { Err(e) } else { Ok(()) };
                }
                Err(e) => {
                    // A dialog open in another tab pauses every page that shares
                    // its process (a popup and the page that opened it): this
                    // page cannot answer until it is closed. Say so now rather
                    // than at the end of the switch budget.
                    if let Some(blocked) = self.dialog_elsewhere(&page.handle, want) {
                        return Err(blocked);
                    }
                    last = e.message;
                }
            }
            if Instant::now() + Duration::from_millis(30) >= deadline {
                return Err(BrowserError::new(
                    ErrorCode::Deadline,
                    format!(
                        "The browser did not confirm that tab {} is {} ({last}).",
                        page.handle,
                        if want { "in front" } else { "in the background" }
                    ),
                ));
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
    }

    /// After the foreground tab closed or crashed: bring its opener, or the
    /// open tab most recently in front, back to the front. Reported as a
    /// `target` event (`reason: "restored"`) and in `tab list`.
    fn spawn_restore(&self, closed: String) {
        let Some(me) = self.me.upgrade() else { return };
        // Chosen and marked now, not in the task: anyone waiting for the
        // foreground to settle (`settle_foreground`) sees the switch coming.
        let next = self.update(|r| {
            let opener = r.by_handle(&closed).and_then(|t| t.opener_target.clone());
            let by_opener = opener.and_then(|o| r.tabs.iter().find(|t| t.target_id == o && t.status == Status::Open));
            let next = by_opener
                .or_else(|| r.tabs.iter().filter(|t| t.status == Status::Open).max_by_key(|t| (t.fg_at, t.seq)))
                .map(|t| t.handle.clone());
            r.fg = Some(match &next {
                Some(h) => Foreground::Switching { to: h.clone() },
                None => Foreground::None,
            });
            next
        });
        if let Some(h) = next {
            tokio::spawn(async move { me.restore(&h).await });
        }
    }

    /// The restore switch itself, serialized with every other switch. While
    /// it waited for the lock, another switch (an agent's `tab new` or `tab
    /// focus`) may have placed a tab in front: then there is nothing left to
    /// restore, and switching again would only refuse that tab's input for
    /// the length of a switch. (Seen when both tabs crashed: the restore to
    /// the second failed late and chose the tab the agent had just opened.)
    async fn restore(&self, to: &str) {
        let deadline = Instant::now() + SWITCH_BUDGET;
        let Ok(_g) = tokio::time::timeout_at(deadline, self.switch_lock.lock()).await else { return };
        if matches!(self.foreground(), Foreground::Stable(_)) {
            return;
        }
        // The tab to restore has a dialog open: no tab is put in front. Input
        // stays refused (`foreground_required`) until the agent answers the
        // dialog and brings a tab to the front.
        if self.dialog_blocks(to).is_some() {
            self.update(|r| r.fg = Some(Foreground::None));
            return;
        }
        if let Err(e) = self.switch_locked(to, "restored", deadline).await {
            self.switch_failed(to, &e);
        }
    }

    fn push_event(&self, handle: &str, detail: Value) {
        if let Some(st) = self.with(|r| r.by_handle(handle).map(|t| t.state.clone())) {
            st.push_event("target", detail);
        }
    }

    // ---------------------------------------------------------------------
    // Router callbacks.
    // ---------------------------------------------------------------------

    fn on_attached(&self, ev: &Event) {
        let info = &ev.params["targetInfo"];
        let sid = ev.params["sessionId"].as_str().unwrap_or_default().to_string();
        let waiting = ev.params["waitingForDebugger"] == true;
        let target = info["targetId"].as_str().unwrap_or_default().to_string();
        if info["type"] == "page" && !target.is_empty() {
            self.update(|r| {
                if r.recent_tops.len() >= MAX_RECENT_TOPS {
                    r.recent_tops.pop_front();
                }
                r.recent_tops.push_back(target.clone());
            });
        }
        if info["type"] != "page" || sid.is_empty() {
            // Not ours (the filter asks only for pages): let it run, let go.
            if waiting {
                self.conn.send_detached("Runtime.runIfWaitingForDebugger", json!({}), Some(&sid));
            }
            self.conn.send_detached("Target.detachFromTarget", json!({"sessionId": sid}), None);
            return;
        }
        let opener = info["openerId"].as_str().filter(|s| !s.is_empty()).map(str::to_string);
        let opener_access = info["canAccessOpener"] == true;
        let over = self.with(|r| r.open_count() >= MAX_TABS);
        if over {
            // Bound the process tree: a page cannot open unbounded tabs. The
            // close is sent first; resuming afterwards lets the paused tab
            // finish closing (a close held by the pause would also hold the
            // opener's `window.open`, and with it the input that called it).
            self.conn.send_detached("Target.closeTarget", json!({"targetId": target}), None);
            if waiting {
                self.conn.send_detached("Runtime.runIfWaitingForDebugger", json!({}), Some(&sid));
            }
            let opener_handle = self.update(|r| {
                r.refused += 1;
                r.seq += 1;
                if r.refused_log.len() >= MAX_CLOSED_RECORDS {
                    r.refused_log.pop_front();
                }
                r.refused_log.push_back((r.seq, opener.clone()));
                opener.as_deref().and_then(|o| r.by_target(o)).map(|t| t.handle.clone())
            });
            if let Some(h) = opener_handle {
                self.push_event(&h, json!({"change": "refused", "reason": "tab_limit"}));
            }
            return;
        }
        let state = StateHandle::new(target.clone(), None, info["url"].as_str().unwrap_or_default().to_string());
        let handle = self.update(|r| {
            r.next_handle += 1;
            r.seq += 1;
            let handle = format!("t{}", r.next_handle);
            let first = r.tabs.is_empty();
            let by = if first {
                OpenedBy::Start
            } else if r.agent_targets.contains(&target) {
                OpenedBy::Agent
            } else {
                OpenedBy::Page
            };
            r.frames.insert(target.clone(), handle.clone());
            r.tabs.push(Tab {
                handle: handle.clone(),
                target_id: target.clone(),
                sid: sid.clone(),
                state: state.clone(),
                page: None,
                status: Status::Starting,
                by,
                opener_target: opener.clone(),
                opener_access,
                window: None,
                seq: r.seq,
                fg_at: 0,
                url: info["url"].as_str().unwrap_or_default().to_string(),
            });
            handle
        });
        let Some(me) = self.me.upgrade() else { return };
        tokio::spawn(async move { me.set_up(handle, target, sid, state, waiting).await });
    }

    /// Set a new tab up while it is paused, decide its place, then let it run.
    ///
    /// Everything is *sent* before the tab is resumed and awaited after:
    /// setup (`Session::begin_setup`) and, for a tab a page opened, the new
    /// tab's half of the foreground switch. A tab a page opened takes the
    /// foreground, as in the headed reference, so its first script already
    /// sees the focus a person's browser gives it. The old tab is sent to the
    /// background before anything is presented on the new one.
    async fn set_up(self: Arc<Self>, handle: String, target: String, sid: String, state: StateHandle, waiting: bool) {
        let deadline = Instant::now() + SETUP_BUDGET;
        let fail = |me: &Self| {
            // Never leave a page running that Schlub could not instrument.
            me.conn.send_detached("Target.closeTarget", json!({"targetId": target}), None);
            me.update(|r| {
                if let Some(t) = r.by_handle_mut(&handle) {
                    t.status = Status::Closed("not_set_up");
                }
            });
            me.version.send_modify(|v| *v += 1);
        };
        let pending = Session::begin_setup(
            self.conn.clone(),
            sid.clone(),
            target.clone(),
            handle.clone(),
            state.clone(),
            self.policy.clone(),
            self.experiments,
            self.me.clone(),
            deadline,
        )
        .await;
        let Ok(pending) = pending else { return fail(&self) };
        // Browser-side: answered while the tab is paused.
        let window = self
            .conn
            .call("Browser.getWindowForTarget", json!({"targetId": target}), None, deadline)
            .await
            .ok()
            .and_then(|v| v["windowId"].as_i64());
        // A tab attached while `tab new` is in flight may be the agent's: its
        // ID is known once that call returns.
        let classify = Instant::now() + CLASSIFY_WAIT;
        self.wait(classify.min(deadline), |r| r.agent_targets.contains(&target) || r.agent_creating == 0).await;
        let (by, opener_handle) = self.update(|r| {
            if let Some(w) = window
                && !r.windows.contains(&w)
            {
                r.windows.push(w);
            }
            let agent = r.agent_targets.contains(&target);
            // Classified: the tab record answers from here (bounds the list).
            r.agent_targets.retain(|t| *t != target);
            let opener_handle = r
                .by_handle(&handle)
                .and_then(|t| t.opener_target.clone())
                .and_then(|o| r.tabs.iter().find(|t| t.target_id == o).map(|t| t.handle.clone()));
            let t = r.by_handle_mut(&handle).expect("tab registered at attach");
            if agent && t.by == OpenedBy::Page {
                t.by = OpenedBy::Agent;
            }
            t.window = window;
            (t.by, opener_handle)
        });
        // The switch, when there is one, holds the switch lock from before
        // the old tab is backgrounded until the new tab is confirmed.
        let mut switch = None;
        if by == OpenedBy::Page {
            let sdl = deadline.min(Instant::now() + SWITCH_BUDGET);
            match tokio::time::timeout_at(sdl, self.switch_lock.lock()).await {
                Ok(guard) => {
                    let begun = async {
                        let plan = self.begin_switch(&handle, false, sdl).await?;
                        let presented = self.present(&sid, None, plan.restore, sdl).await?;
                        Ok::<_, BrowserError>((plan, presented))
                    }
                    .await;
                    match begun {
                        Ok(b) => switch = Some((guard, b, sdl)),
                        Err(e) => self.switch_failed(&handle, &e),
                    }
                }
                Err(_) => self.switch_failed(&handle, &BrowserError::deadline("Another tab switch did not finish in time.")),
            }
        }
        if waiting {
            self.conn.send_detached("Runtime.runIfWaitingForDebugger", json!({}), Some(&sid));
        }
        let page = match pending.finish(deadline).await {
            Ok(p) => Arc::new(p),
            Err(e) => {
                fail(&self);
                if switch.is_some() {
                    self.switch_failed(&handle, &e);
                }
                return;
            }
        };
        self.update(|r| {
            let t = r.by_handle_mut(&handle).expect("tab registered at attach");
            t.page = Some(page.clone());
            if t.status == Status::Starting {
                t.status = Status::Open;
            }
        });
        if let Some(h) = &opener_handle {
            self.push_event(h, json!({"change": "opened", "tab": handle}));
        }
        if let Some((_guard, (plan, presented), sdl)) = switch
            && let Err(e) = self.finish_switch(&handle, "opened", plan, presented, Some(page), sdl).await
        {
            self.switch_failed(&handle, &e);
        }
        self.version.send_modify(|v| *v += 1);
    }

    /// A tab's target is gone (destroyed, detached) or crashed.
    fn on_gone(&self, target: &str, status: Status) {
        let change = self.update(|r| {
            // Only a stable foreground is restored here; a switch whose target
            // goes away fails and restores on its own (`switch_to`).
            let is = |h: &str| r.by_handle(h).is_some_and(|t| t.target_id == target);
            // Also when a switch to this tab already failed as uncertain
            // because it was going away (a popup that closes itself while it
            // is brought to the front): no other tab is in front either.
            let was_fg = r.fg_handle().is_some_and(is)
                || (matches!(r.fg, Some(Foreground::Uncertain(_))) && r.uncertain_to.as_deref().is_some_and(is));
            let t = r.by_target_mut(target)?;
            if matches!(t.status, Status::Closed(_)) || (t.status == Status::Crashed && status == Status::Crashed) {
                return None;
            }
            t.status = status;
            let handle = t.handle.clone();
            let opener = t.opener_target.clone();
            let st = t.state.clone();
            if was_fg {
                r.fg = Some(Foreground::None);
            }
            let opener_handle = opener.and_then(|o| r.tabs.iter().find(|t| t.target_id == o).map(|t| t.handle.clone()));
            r.trim_closed();
            Some((handle, st, was_fg, opener_handle))
        });
        let Some((handle, st, was_fg, opener_handle)) = change else { return };
        let what = match status {
            Status::Crashed => "crashed",
            Status::Closed(why) => why,
            _ => "closed",
        };
        st.mark_lost(what);
        if let Some(o) = opener_handle {
            self.push_event(&o, json!({"change": "closed", "tab": handle, "reason": what}));
        }
        if was_fg {
            self.spawn_restore(handle);
        }
    }

    fn on_info_changed(&self, info: &Value) {
        let target = info["targetId"].as_str().unwrap_or_default();
        self.update(|r| {
            if let Some(t) = r.by_target_mut(target) {
                t.url = info["url"].as_str().unwrap_or_default().to_string();
                t.opener_target = info["openerId"].as_str().filter(|s| !s.is_empty()).map(str::to_string);
                t.opener_access = info["canAccessOpener"] == true;
            }
        });
    }

    fn state_for(&self, sid: &str) -> Option<(String, StateHandle)> {
        self.with(|r| {
            r.tabs.iter().find(|t| t.sid == sid && !matches!(t.status, Status::Closed(_))).map(|t| (t.handle.clone(), t.state.clone()))
        })
    }

    /// The tab of an out-of-process frame session.
    fn state_for_child(&self, sid: &str) -> Option<StateHandle> {
        self.with(|r| {
            let h = r.children.get(sid)?;
            r.by_handle(h).filter(|t| !matches!(t.status, Status::Closed(_))).map(|t| t.state.clone())
        })
    }

    /// A tab or frame session attached an out-of-process frame, paused before
    /// its first script (`frames` module comment). Anything other than a
    /// frame (a worker) is let run and released: workers belong to their page
    /// and their requests are under the browser-wide policy.
    fn on_child_attached(&self, ev: &Event) {
        let parent = ev.session_id.clone().unwrap_or_default();
        let info = &ev.params["targetInfo"];
        let sid = ev.params["sessionId"].as_str().unwrap_or_default().to_string();
        let waiting = ev.params["waitingForDebugger"] == true;
        let release = || {
            if waiting {
                self.conn.send_detached("Runtime.runIfWaitingForDebugger", json!({}), Some(&sid));
            }
            self.conn.send_detached("Target.detachFromTarget", json!({"sessionId": sid}), Some(&parent));
        };
        // The tab: the parent is the tab's session or one of its frames'.
        let owner = self.with(|r| {
            r.tabs
                .iter()
                .find(|t| t.sid == parent && !matches!(t.status, Status::Closed(_)))
                .map(|t| t.handle.clone())
                .or_else(|| r.children.get(&parent).cloned())
                .and_then(|h| r.by_handle(&h).map(|t| (h, t.state.clone())))
        });
        let Some((handle, state)) = owner else {
            release();
            return;
        };
        if info["type"] != "iframe" || sid.is_empty() {
            release();
            return;
        }
        let frame_id = info["targetId"].as_str().unwrap_or_default().to_string();
        // Bound the sessions (and with them the documents an index reads). A
        // frame past the bound runs unobserved, and every later index of the
        // tab is marked as missing frames (`with_frames`).
        let over = state.with(|s| s.frames.children.len() >= MAX_CHILD_SESSIONS);
        if over {
            state.update(|s| s.frames.refused += 1);
            release();
            return;
        }
        state.update(|s| {
            s.frames.children.push(Child { sid: sid.clone(), frame_id: frame_id.clone(), parent_sid: parent.clone(), ready: false });
            // Its document's request started on the tab's session and may end
            // on the frame's own, which is not listened to (quiet stop). A
            // precaution: Chrome 159 reported the end on the tab's session.
            s.forget_requests_of(&frame_id);
            s.frames.changes += 1;
        });
        self.update(|r| {
            r.children.insert(sid.clone(), handle.clone());
            if r.frames.len() < 4096 {
                r.frames.insert(frame_id, handle);
            }
        });
        tokio::spawn(set_up_child(self.conn.clone(), state, sid, waiting, Instant::now() + SETUP_BUDGET));
    }

    /// An out-of-process frame session ended (its frame was removed, moved to
    /// another process or navigated back into its parent's).
    fn on_child_detached(&self, ev: &Event) {
        let sid = ev.params["sessionId"].as_str().unwrap_or_default();
        if let Some(state) = self.state_for_child(sid) {
            state.update(|s| s.frames.child_gone(sid));
            let live: Vec<String> = state.with(|s| s.frames.children.iter().map(|c| c.sid.clone()).collect());
            self.update(|r| {
                let h = r.children.get(sid).cloned();
                r.children.retain(|k, v| h.as_deref() != Some(v.as_str()) || live.contains(k));
            });
        }
    }

    /// The tab whose frame made a request, or the foreground tab when the
    /// frame is not known (a new frame's first request can precede its
    /// attach event).
    /// What a paused request needs from the policy (S5, `policy::Access`): a
    /// document in a tab's main frame is a page (a tab's main frame has the
    /// page target's ID, and every page target is attached, paused, before it
    /// navigates, including popups refused past the tab limit and targets
    /// Schlub lets go); any other document is a frame; everything else is a
    /// resource load.
    fn access_needed(&self, ev: &Event, frame: &str) -> Access {
        if ev.params["resourceType"] != "Document" {
            return Access::Resource;
        }
        let top = !frame.is_empty()
            && self.with(|r| {
                r.tabs.iter().any(|t| t.target_id == frame)
                    || r.agent_targets.iter().any(|t| t == frame)
                    || r.recent_tops.iter().any(|t| t == frame)
            });
        if top { Access::Page } else { Access::Frame }
    }

    fn state_for_frame(&self, frame: &str) -> Option<StateHandle> {
        self.with(|r| {
            let h = r.frames.get(frame).cloned().or_else(|| r.fg_handle().map(str::to_string))?;
            r.by_handle(&h).map(|t| t.state.clone())
        })
    }

    fn note_frame(&self, handle: &str, ev: &Event) {
        let frame = match ev.method.as_str() {
            "Page.frameAttached" => ev.params["frameId"].as_str(),
            "Page.frameNavigated" => ev.params["frame"]["id"].as_str(),
            _ => None,
        };
        if let Some(f) = frame
            && self.with(|r| r.frames.get(f).is_none_or(|h| h != handle))
        {
            self.update(|r| {
                // Bounded with the tabs: a frame record goes when its tab's
                // record does (`trim_closed`); a busy page's frames are capped.
                if r.frames.len() < 4096 {
                    r.frames.insert(f.to_string(), handle.to_string());
                }
            });
        }
    }

    /// The connection ended: every tab is gone.
    fn on_disconnect(&self) {
        let states: Vec<StateHandle> = self.with(|r| r.tabs.iter().map(|t| t.state.clone()).collect());
        for st in states {
            st.mark_lost("closed");
        }
        self.update(|r| {
            for t in &mut r.tabs {
                if !matches!(t.status, Status::Closed(_)) {
                    t.status = Status::Closed("closed");
                }
            }
            r.fg = Some(Foreground::None);
        });
    }
}

/// The router: the single consumer of browser events.
async fn route(tabs: Weak<Tabs>, mut events: mpsc::Receiver<Event>) {
    while let Some(ev) = events.recv().await {
        let Some(t) = tabs.upgrade() else { return };
        match ev.method.as_str() {
            "Fetch.requestPaused" => {
                let frame = ev.params["frameId"].as_str().unwrap_or_default();
                let state = t.state_for_frame(frame);
                policy_decision(&ev, &t.conn, &t.policy, state.as_ref(), t.access_needed(&ev, frame));
            }
            "Target.attachedToTarget" if ev.session_id.is_none() => t.on_attached(&ev),
            // A tab or frame session attached one of its out-of-process frames.
            "Target.attachedToTarget" => t.on_child_attached(&ev),
            "Target.detachedFromTarget" if ev.session_id.is_some() => t.on_child_detached(&ev),
            "Target.detachedFromTarget" if ev.session_id.is_none() => {
                let sid = ev.params["sessionId"].as_str().unwrap_or_default();
                let target = t.with(|r| r.tabs.iter().find(|x| x.sid == sid).map(|x| x.target_id.clone()));
                // The session detaches when its tab closes, just before the
                // target is destroyed; either event records the close.
                if let Some(target) = target {
                    t.on_gone(&target, Status::Closed("closed"));
                }
            }
            "Target.targetDestroyed" => {
                let target = ev.params["targetId"].as_str().unwrap_or_default().to_string();
                t.on_gone(&target, Status::Closed("closed"));
            }
            "Target.targetCrashed" => {
                let target = ev.params["targetId"].as_str().unwrap_or_default().to_string();
                t.on_gone(&target, Status::Crashed);
            }
            "Target.targetInfoChanged" => t.on_info_changed(&ev.params["targetInfo"]),
            "Browser.downloadWillBegin" | "Browser.downloadProgress" if ev.session_id.is_none() => {
                t.transfers.on_event(&ev, |f| t.tab_of_frame(f));
            }
            _ => {
                if let Some(sid) = ev.session_id.as_deref()
                    && let Some(state) = t.state_for_child(sid)
                {
                    handle_child_event(&ev, &state, sid);
                } else if let Some(sid) = ev.session_id.as_deref()
                    && let Some((handle, state)) = t.state_for(sid)
                {
                    t.note_frame(&handle, &ev);
                    handle_event(&ev, &state);
                    if matches!(ev.method.as_str(), "Inspector.targetCrashed") {
                        let target = t.with(|r| r.tabs.iter().find(|x| x.sid == sid).map(|x| x.target_id.clone()));
                        if let Some(target) = target {
                            t.on_gone(&target, Status::Crashed);
                        }
                    }
                }
            }
        }
    }
    if let Some(t) = tabs.upgrade() {
        t.on_disconnect();
    }
}

/// One tab, as `tab list`, `act` (`newTabs`) and errors show it.
fn summary(r: &Registry, t: &Tab) -> Value {
    let mut v = json!({
        "tab": t.handle,
        "state": t.status.name(),
        "url": redact_url(&t.url),
        "origin": origin_of(&t.url),
        "openedBy": match t.by { OpenedBy::Start => "start", OpenedBy::Agent => "agent", OpenedBy::Page => "page" },
        "foreground": r.fg_handle() == Some(t.handle.as_str()),
    });
    if let Some(w) = r.window_handle(t.window) {
        v["window"] = json!(w);
    }
    if let Some(o) = &t.opener_target {
        match r.tabs.iter().find(|x| &x.target_id == o) {
            Some(x) => v["opener"] = json!(x.handle),
            None => v["opener"] = json!("unknown"),
        }
        v["openerAccess"] = json!(t.opener_access);
    }
    if let Status::Closed(why) = t.status {
        v["reason"] = json!(why);
    }
    if t.state.with(|s| s.dialog.is_some()) {
        v["dialog"] = json!(true);
    }
    v
}

fn fg_json(fg: &Foreground, v: &mut Value) {
    match fg {
        Foreground::Stable(h) => v["foreground"] = json!(h),
        Foreground::None => v["foreground"] = Value::Null,
        Foreground::Switching { to } => {
            v["foreground"] = Value::Null;
            v["switching"] = json!(to);
        }
        Foreground::Uncertain(_) => {
            v["foreground"] = Value::Null;
            v["foregroundUncertain"] = json!(true);
        }
    }
}

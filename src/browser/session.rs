//! The page session: attachment, event pump, request policy and page state.
//!
//! The event pump is the single consumer of browser events. It never waits on the
//! agent or on page work; it only updates [`PageState`] and answers paused network
//! requests from the policy. Waiters watch a version counter, so an event that
//! arrives *before* the reply to the command that caused it is never missed.

use std::collections::HashSet;
use std::sync::{Arc, Mutex};

use serde_json::{Value, json};
use tokio::sync::{mpsc, watch};
use tokio::time::Instant;

use crate::cdp::{CdpError, Connection, Event};
use crate::policy::{OriginPolicy, origin_of};

use super::refs::RefTable;
use super::{BrowserError, Res};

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
    pub async fn attach(conn: Connection, mut events: mpsc::Receiver<Event>, policy: Arc<OriginPolicy>, deadline: Instant) -> Res<Session> {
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
            state.update(|s| s.lost = true);
        });

        conn.call("Page.enable", json!({}), Some(&sid), deadline).await?;
        conn.call("Page.setLifecycleEventsEnabled", json!({"enabled": true}), Some(&sid), deadline).await?;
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
        Ok(Session { conn, sid, state: tree_placeholder, policy, refs: Mutex::new(RefTable::default()) })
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

    /// Execution context of our isolated world in the current main-frame document.
    /// Page scripts cannot see or tamper with objects in this world.
    pub async fn world(&self, deadline: Instant) -> Res<i64> {
        let (loader, cached) = self.state.with(|s| (s.loader.clone(), s.world.clone()));
        if let (Some(l), Some((wl, ctx))) = (&loader, cached)
            && *l == wl
        {
            return Ok(ctx);
        }
        let frame = self.state.with(|s| s.main_frame.clone());
        let r = self
            .page("Page.createIsolatedWorld", json!({"frameId": frame, "worldName": "schlub", "grantUniveralAccess": false}), deadline)
            .await?;
        let ctx = r["executionContextId"].as_i64().ok_or_else(|| BrowserError::internal("no isolated world"))?;
        if let Some(l) = loader {
            self.state.update(|s| s.world = Some((l, ctx)));
        }
        Ok(ctx)
    }

    /// Release remote objects created during a step.
    pub async fn release_objects(&self, deadline: Instant) {
        let _ = self.page("Runtime.releaseObjectGroup", json!({"objectGroup": "schlub"}), deadline).await;
    }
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
                    s.lifecycle.insert(name);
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
            state.update(|s| {
                if s.main_frame.is_empty() {
                    s.main_frame = id;
                }
                if s.loader.as_deref() != Some(loader.as_str()) {
                    s.lifecycle.clear();
                }
                s.loader = Some(loader);
                s.url = url;
                s.commits += 1;
                s.world = None;
            });
        }
        "Page.navigatedWithinDocument" => {
            let url = ev.params["url"].as_str().unwrap_or_default().to_string();
            state.update(|s| s.url = url);
        }
        "Page.javascriptDialogOpening" => {
            let kind = ev.params["type"].as_str().unwrap_or("dialog").to_string();
            state.update(|s| s.dialog = Some(kind));
        }
        "Page.javascriptDialogClosed" => state.update(|s| s.dialog = None),
        "Inspector.targetCrashed" | "Inspector.detached" => state.update(|s| s.lost = true),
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

//! Transfers in the browser (S4c): downloads, uploads, print-to-PDF.
//!
//! One [`Transfers`] store belongs to each browser session. It lives in the
//! session's private data root (`transfers/`, mode 0700) and disappears with
//! it, so nothing a page sends reaches the host until the agent asks for it
//! with `collect`, and only into the operator's granted folder
//! (`crate::transfer`).
//!
//! **Downloads.** With a download folder granted, the browser saves every
//! download into quarantine under its protocol GUID (`Browser.setDownloadBehavior`
//! `allowAndName`); without one, downloads are denied, and both are reported
//! (`eventsEnabled`). Each download gets an opaque handle (`d1`, ...). The
//! router feeds `Browser.downloadWillBegin` and `Browser.downloadProgress` here.
//! A download is `completed` only after Schlub itself read the finished file,
//! checked its size and computed its SHA-256; before that it is `inProgress`
//! or `checking`. One that grows past the per-file limit, or would push the
//! quarantine past its total, is cancelled and its partial file deleted
//! (`tooLarge`). After the per-session record limit, later downloads are
//! cancelled and counted. A download that stops without the agent's `cancel`
//! is `interrupted`.
//!
//! **PDF navigation.** The profile opens PDFs as downloads instead of in the
//! browser's built-in viewer (`engine::launch`), because the viewer is a
//! privileged extension frame that exposes no page text (docs/s4c.md#pdf-coverage).
//!
//! **Uploads** never pass a host path through a request: the agent names a
//! grant, Schlub copies the approved file into the session (checking it is
//! still the file approved at launch) and gives the browser that copy.
//!
//! **Printing** streams `Page.printToPDF` into quarantine with the byte limit
//! enforced while reading, and counts pages from the PDF's own structure.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use serde_json::{Value, json};
use tokio::sync::watch;
use tokio::time::Instant;

use super::session::{Session, StateHandle};
use super::{BrowserError, DispatchMark, Res};
use crate::cdp::{Connection, Event};
use crate::limits;
use crate::policy::{origin_of, redact_url};
use crate::protocol::outcome::ErrorCode;
use crate::protocol::request::{ActArgs, ActReturn, Action, Modifiers, MouseButton, Paper, Selector};
use crate::transfer::{CollectError, Grants, StageError, digest_file, name_conflict, safe_name, sniff};

/// Where a transfer stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    InProgress,
    /// Finished in the browser; Schlub is reading and hashing the file.
    Checking,
    Completed,
    /// Stopped by the agent's `cancel`.
    Cancelled,
    /// Stopped by the page, the server or the network.
    Interrupted,
    /// No download folder was granted, or the grants expired.
    Refused,
    /// Over the per-file limit or the quarantine total; partial file deleted.
    TooLarge,
    /// The finished file could not be checked.
    Failed,
}

impl State {
    pub fn name(self) -> &'static str {
        match self {
            State::InProgress => "inProgress",
            State::Checking => "checking",
            State::Completed => "completed",
            State::Cancelled => "cancelled",
            State::Interrupted => "interrupted",
            State::Refused => "refused",
            State::TooLarge => "tooLarge",
            State::Failed => "failed",
        }
    }

    /// Finished one way or another: it can never complete from here.
    pub fn terminal(self) -> bool {
        !matches!(self, State::InProgress | State::Checking)
    }
}

/// One download or printed PDF.
#[derive(Debug)]
struct Item {
    handle: String,
    guid: Option<String>,
    /// File name it would get: the page's suggestion made safe, or `page-p1.pdf`.
    name: String,
    url: Option<String>,
    tab: Option<String>,
    tab_state: Option<StateHandle>,
    state: State,
    received: u64,
    total: Option<u64>,
    bytes: Option<u64>,
    sha256: Option<String>,
    content: Option<&'static str>,
    pages: Option<u64>,
    reason: Option<String>,
    /// Order of creation across the session (for "began after" questions).
    seq: u64,
    path: PathBuf,
    cancel_asked: bool,
    collected: Vec<String>,
}

impl Item {
    fn to_json(&self) -> Value {
        let mut v = json!({
            "handle": self.handle,
            "type": if self.handle.starts_with('p') { "printedPdf" } else { "download" },
            "state": self.state.name(),
            "name": self.name,
        });
        if let Some(u) = &self.url {
            v["url"] = json!(redact_url(u));
            v["origin"] = json!(origin_of(u));
        }
        // A download's name and address come from the page.
        if self.guid.is_some() {
            v["source"] = json!("untrusted_page");
        }
        if let Some(t) = &self.tab {
            v["tab"] = json!(t);
        }
        if !self.state.terminal() {
            v["receivedBytes"] = json!(self.received);
            if let Some(t) = self.total.filter(|t| *t > 0) {
                v["totalBytes"] = json!(t);
            }
        }
        if let Some(b) = self.bytes {
            v["bytes"] = json!(b);
        }
        if let Some(h) = &self.sha256 {
            v["sha256"] = json!(h);
        }
        if let Some(c) = self.content {
            v["content"] = json!(c);
        }
        if let Some(p) = self.pages {
            v["pages"] = json!(p);
        }
        if let Some(r) = &self.reason {
            v["reason"] = json!(r);
        }
        if !self.collected.is_empty() {
            v["collected"] = json!(self.collected);
        }
        v
    }
}

#[derive(Debug, Default)]
struct Store {
    seq: u64,
    next_download: u64,
    next_print: u64,
    items: Vec<Item>,
    /// Downloads cancelled because the record limit was reached.
    over_limit: u64,
    /// Grant name -> staged copy in this session.
    staged: HashMap<String, PathBuf>,
    /// Staging attempts so far: each gets its own folder, so a refused
    /// attempt never blocks the next one.
    stage_attempts: u64,
    /// Copies written into the operator's folder, and their bytes.
    collected_count: u64,
    collected_bytes: u64,
    /// Bytes set aside for the print in progress, if any. A print holds a
    /// record slot and this allowance from the moment it starts, so
    /// downloads admitted meanwhile cannot take quarantine past its limits.
    print_reserved: Option<u64>,
}

/// The session's transfer store (module comment).
#[derive(Debug)]
pub struct Transfers {
    grants: Arc<Grants>,
    dir: PathBuf,
    conn: Connection,
    store: Mutex<Store>,
    version: watch::Sender<u64>,
    /// Set once the record limit was reached and the browser told to refuse
    /// further downloads, so a page starting thousands costs nothing more.
    refusing: std::sync::atomic::AtomicBool,
    /// Cancel requests in flight (bounded by [`MAX_STOPS`]).
    stops: std::sync::atomic::AtomicUsize,
}

/// Cancel requests for unwanted downloads in flight at once; past this the
/// browser's own refusal (after the record limit) and the session's cleanup
/// cover the rest.
const MAX_STOPS: usize = 8;

/// `Page.printToPDF` options.
#[derive(Debug, Clone)]
pub struct PrintOptions {
    pub pages: Option<String>,
    pub paper: Paper,
    pub landscape: bool,
    pub background: bool,
}

impl Transfers {
    /// Make the store's folders inside the session's data root.
    pub fn new(grants: Arc<Grants>, data_root: &Path, conn: Connection) -> std::io::Result<Arc<Transfers>> {
        use std::os::unix::fs::DirBuilderExt;
        let dir = data_root.join("transfers");
        for sub in ["", "q", "up", "pdf"] {
            std::fs::DirBuilder::new().mode(0o700).create(dir.join(sub))?;
        }
        let (version, _) = watch::channel(0);
        Ok(Arc::new(Transfers {
            grants,
            dir,
            conn,
            store: Mutex::new(Store::default()),
            version,
            refusing: Default::default(),
            stops: Default::default(),
        }))
    }

    pub fn grants(&self) -> &Grants {
        &self.grants
    }

    fn with<R>(&self, f: impl FnOnce(&mut Store) -> R) -> R {
        let r = f(&mut self.store.lock().expect("transfer store poisoned"));
        self.version.send_modify(|v| *v += 1);
        r
    }

    fn read<R>(&self, f: impl FnOnce(&Store) -> R) -> R {
        f(&self.store.lock().expect("transfer store poisoned"))
    }

    /// Tell the browser where downloads go, or that they are denied. Either
    /// way the browser reports each one, so a refused download is visible.
    pub async fn install(&self, deadline: Instant) -> Res<()> {
        let params = if self.grants.downloads() {
            json!({"behavior": "allowAndName", "downloadPath": self.dir.join("q").to_string_lossy(), "eventsEnabled": true})
        } else {
            json!({"behavior": "deny", "eventsEnabled": true})
        };
        self.conn.call("Browser.setDownloadBehavior", params, None, deadline).await?;
        Ok(())
    }

    /// A mark: transfers created after it have a larger `seq`.
    pub fn mark(&self) -> u64 {
        self.read(|s| s.seq)
    }

    /// Downloads a tab began after `mark`, for an action's `data.downloads`.
    pub fn began_since(&self, mark: u64, tab: &str) -> Vec<Value> {
        self.read(|s| {
            s.items
                .iter()
                .filter(|i| i.seq > mark && i.guid.is_some() && i.tab.as_deref() == Some(tab))
                .map(|i| json!({"handle": i.handle, "name": i.name, "state": i.state.name(), "source": "untrusted_page"}))
                .collect()
        })
    }

    /// `downloadComplete`: `Some(true)` completed, `Some(false)` not yet,
    /// `Err` when it never can (unknown handle or a terminal state).
    pub fn complete(&self, handle: &str) -> Result<bool, (ErrorCode, String)> {
        self.read(|s| match s.items.iter().find(|i| i.handle == handle) {
            None => Err((ErrorCode::InvalidRequest, format!("There is no download {handle} in this session."))),
            Some(i) => match i.state {
                State::Completed => Ok(true),
                st if st.terminal() => Err((ErrorCode::TransferFailed, ended_message(i))),
                _ => Ok(false),
            },
        })
    }

    /// `downloadComplete` without a handle (docs/interface.md): after an
    /// action, a download this tab began after `mark` completed; otherwise the
    /// tab's newest download completed. `None` while there is none to judge.
    pub fn complete_for_tab(&self, tab: &str, mark: Option<u64>) -> Option<Result<bool, (ErrorCode, String)>> {
        self.read(|s| {
            let mine = s.items.iter().filter(|i| i.guid.is_some() && i.tab.as_deref() == Some(tab));
            let pick: Vec<&Item> = match mark {
                Some(m) => mine.filter(|i| i.seq > m).collect(),
                None => mine.max_by_key(|i| i.seq).into_iter().collect(),
            };
            if pick.is_empty() {
                return None;
            }
            if pick.iter().any(|i| i.state == State::Completed) {
                return Some(Ok(true));
            }
            if pick.iter().all(|i| i.state.terminal()) {
                return Some(Err((ErrorCode::TransferFailed, ended_message(pick[pick.len() - 1]))));
            }
            Some(Ok(false))
        })
    }

    /// `file downloads`.
    pub fn list(&self) -> Value {
        self.read(|s| {
            let held: u64 = s.items.iter().map(held_bytes).sum();
            let mut v = json!({
                "transfers": s.items.iter().map(Item::to_json).collect::<Vec<_>>(),
                "quarantineBytes": held,
                "grants": self.grants.to_json(),
            });
            if s.over_limit > 0 {
                v["refusedOverLimit"] = json!(s.over_limit);
            }
            v
        })
    }

    // ---- downloads (router) ---------------------------------------------------------

    /// `Browser.downloadWillBegin` / `Browser.downloadProgress`. `tab_of`
    /// names the tab (and its state) a frame belongs to.
    pub fn on_event(self: &Arc<Self>, ev: &Event, tab_of: impl Fn(&str) -> Option<(String, StateHandle)>) {
        match ev.method.as_str() {
            "Browser.downloadWillBegin" => self.on_begin(&ev.params, tab_of),
            "Browser.downloadProgress" => self.on_progress(&ev.params),
            _ => {}
        }
    }

    fn on_begin(self: &Arc<Self>, p: &Value, tab_of: impl Fn(&str) -> Option<(String, StateHandle)>) {
        let guid = p["guid"].as_str().unwrap_or_default().to_string();
        if guid.is_empty() {
            return;
        }
        let url = p["url"].as_str().unwrap_or_default().to_string();
        let frame = p["frameId"].as_str().unwrap_or_default();
        let (tab, tab_state) = match tab_of(frame) {
            Some((h, s)) => (Some(h), Some(s)),
            None => (None, None),
        };
        let name = safe_name(p["suggestedFilename"].as_str().unwrap_or_default()).unwrap_or_else(|| "download".into());
        // The site that started it (S5): the document of the frame that
        // started it — the tab's page for its main frame, else the frame's
        // last committed site — so a frame from a site without file grants
        // cannot save through a granted page. A download without a known tab
        // or frame (one a service worker started, or a frame past the record
        // bound) has no site to check, so it is refused too.
        let starter = tab_state.as_ref().and_then(|st| {
            st.with(|s| {
                if s.main_frame.is_empty() || s.main_frame == frame {
                    Some(s.url.clone())
                } else {
                    s.frames.url_of(frame).map(str::to_string)
                }
            })
        });
        let site_ok = starter.as_deref().is_some_and(|u| self.grants.site_allowed(u));
        let refused = if self.grants.destination.is_none() {
            Some("No download folder was granted, so the browser did not save it.")
        } else if self.grants.expired() {
            Some("The operator's file grants have expired.")
        } else if !site_ok {
            Some("The site that started it may not save files: the operator granted file transfers to other sites only.")
        } else {
            None
        };
        let over = self.with(|s| {
            // A print in progress already holds one record slot.
            if s.items.len() + usize::from(s.print_reserved.is_some()) >= limits::MAX_TRANSFERS {
                s.over_limit += 1;
                return true;
            }
            s.seq += 1;
            s.next_download += 1;
            let handle = format!("d{}", s.next_download);
            s.items.push(Item {
                handle,
                guid: Some(guid.clone()),
                name,
                url: Some(url),
                tab,
                tab_state,
                state: if refused.is_some() { State::Refused } else { State::InProgress },
                received: 0,
                total: None,
                bytes: None,
                sha256: None,
                content: None,
                pages: None,
                reason: refused.map(str::to_string),
                seq: s.seq,
                path: self.dir.join("q").join(&guid),
                cancel_asked: false,
                collected: Vec::new(),
            });
            false
        });
        if over && !self.refusing.swap(true, std::sync::atomic::Ordering::SeqCst) {
            // From now on the browser itself refuses downloads (and still
            // reports them), so a page cannot make Schlub do more work.
            let me = self.clone();
            tokio::spawn(async move {
                let deadline = Instant::now() + std::time::Duration::from_secs(5);
                let _ =
                    me.conn.call("Browser.setDownloadBehavior", json!({"behavior": "deny", "eventsEnabled": true}), None, deadline).await;
            });
        }
        if over || (refused.is_some() && self.grants.destination.is_some()) {
            // Over the record limit, or allowed by the browser but the grants
            // expired: stop it and delete whatever was written.
            self.stop(&guid);
        }
        self.announce(&guid);
    }

    fn on_progress(self: &Arc<Self>, p: &Value) {
        let guid = p["guid"].as_str().unwrap_or_default().to_string();
        let received = p["receivedBytes"].as_u64().unwrap_or(0);
        let total = p["totalBytes"].as_u64();
        let state = p["state"].as_str().unwrap_or_default();
        let max = self.grants.max_bytes;
        enum Next {
            Nothing,
            Stop,
            Check(PathBuf),
            Clean(PathBuf),
        }
        let next = self.with(|s| {
            // Includes what a print in progress has set aside.
            let held_by_others: u64 = s.items.iter().filter(|i| i.guid.as_deref() != Some(guid.as_str())).map(held_bytes).sum::<u64>()
                + s.print_reserved.unwrap_or(0);
            let Some(i) = s.items.iter_mut().find(|i| i.guid.as_deref() == Some(guid.as_str())) else { return Next::Nothing };
            i.received = received;
            i.total = total.filter(|t| *t > 0);
            match (i.state, state) {
                (State::InProgress, "inProgress") => {
                    let promised = i.total.unwrap_or(0).max(received);
                    if self.grants.expired() {
                        i.state = State::Refused;
                        i.reason = Some("The operator's file grants expired while it was downloading.".into());
                        Next::Stop
                    } else if promised > max {
                        i.state = State::TooLarge;
                        i.reason = Some(format!("It is larger than the transfer limit of {max} bytes."));
                        Next::Stop
                    } else if held_by_others + promised > limits::MAX_QUARANTINE_BYTES {
                        i.state = State::TooLarge;
                        i.reason = Some(format!(
                            "This session's downloads may hold at most {} bytes in all, and that is reached; it is cleared when the session ends.",
                            limits::MAX_QUARANTINE_BYTES
                        ));
                        Next::Stop
                    } else {
                        Next::Nothing
                    }
                }
                (State::InProgress, "completed") => {
                    i.state = State::Checking;
                    Next::Check(i.path.clone())
                }
                (State::InProgress, "canceled") => {
                    i.state = if i.cancel_asked { State::Cancelled } else { State::Interrupted };
                    if i.state == State::Interrupted {
                        i.reason = Some("The download stopped before it finished.".into());
                    }
                    Next::Clean(i.path.clone())
                }
                // Already decided (refused, too large): make sure nothing stays.
                (st, "canceled" | "completed") if st.terminal() && st != State::Completed => Next::Clean(i.path.clone()),
                _ => Next::Nothing,
            }
        });
        match next {
            Next::Nothing => return,
            Next::Stop => self.stop(&guid),
            Next::Clean(path) => {
                let _ = std::fs::remove_file(path);
            }
            Next::Check(path) => {
                let me = self.clone();
                let guid2 = guid.clone();
                tokio::spawn(async move {
                    let checked = tokio::task::spawn_blocking(move || check_file(&path, max)).await;
                    me.with(|s| {
                        let Some(i) = s.items.iter_mut().find(|i| i.guid.as_deref() == Some(guid2.as_str())) else { return };
                        match checked {
                            Ok(Ok((bytes, sha, kind))) => {
                                i.state = State::Completed;
                                i.bytes = Some(bytes);
                                i.sha256 = Some(sha);
                                i.content = Some(kind);
                            }
                            Ok(Err(why)) => {
                                i.state = State::Failed;
                                i.reason = Some(why);
                                let _ = std::fs::remove_file(&i.path);
                            }
                            Err(_) => {
                                i.state = State::Failed;
                                i.reason = Some("The finished file could not be checked.".into());
                                let _ = std::fs::remove_file(&i.path);
                            }
                        }
                    });
                    me.announce(&guid2);
                });
                return;
            }
        }
        self.announce(&guid);
    }

    /// Ask the browser to cancel a download and delete its partial file.
    /// At most [`MAX_STOPS`] at once; anything past that is left to the
    /// browser's refusal and to the session's cleanup of quarantine.
    fn stop(self: &Arc<Self>, guid: &str) {
        use std::sync::atomic::Ordering;
        if self.stops.fetch_add(1, Ordering::SeqCst) >= MAX_STOPS {
            self.stops.fetch_sub(1, Ordering::SeqCst);
            let _ = std::fs::remove_file(self.dir.join("q").join(guid));
            return;
        }
        let me = self.clone();
        let guid = guid.to_string();
        tokio::spawn(async move {
            let deadline = Instant::now() + std::time::Duration::from_secs(5);
            let _ = me.conn.call("Browser.cancelDownload", json!({"guid": guid}), None, deadline).await;
            let _ = std::fs::remove_file(me.dir.join("q").join(&guid));
            me.stops.fetch_sub(1, Ordering::SeqCst);
        });
    }

    /// A `download` event on the tab that started it, on every state change
    /// that matters (began, finished, stopped).
    fn announce(&self, guid: &str) {
        let (state, detail) = self.read(|s| match s.items.iter().find(|i| i.guid.as_deref() == Some(guid)) {
            Some(i) => {
                (i.tab_state.clone(), json!({"download": i.handle, "state": i.state.name(), "name": i.name, "source": "untrusted_page"}))
            }
            None => (None, Value::Null),
        });
        if let Some(st) = state {
            st.push_event("download", detail);
        }
    }

    // ---- requests ---------------------------------------------------------------------

    /// `file cancel`. Returns the transfer and whether a cancel was sent (a
    /// finished or already stopped download is left as it is).
    pub async fn cancel(self: &Arc<Self>, handle: &str, mark: &DispatchMark, deadline: Instant) -> Res<(Value, bool)> {
        let guid = self.with(|s| match s.items.iter_mut().find(|i| i.handle == handle) {
            None => Err(BrowserError::new(ErrorCode::InvalidRequest, format!("There is no download {handle} in this session."))),
            Some(i) if i.state.terminal() || i.state == State::Checking => Ok(None),
            Some(i) => {
                i.cancel_asked = true;
                Ok(i.guid.clone())
            }
        })?;
        let sent = guid.is_some();
        if let Some(g) = guid {
            // From here a lost reply leaves the stop uncertain (effect unknown).
            mark.mark();
            self.conn.call("Browser.cancelDownload", json!({"guid": g}), None, deadline).await?;
            // The browser confirms with a `canceled` progress event.
            let _ = self.wait_terminal(handle, deadline).await;
        }
        Ok((self.item_json(handle), sent))
    }

    async fn wait_terminal(&self, handle: &str, deadline: Instant) -> bool {
        let mut rx = self.version.subscribe();
        loop {
            rx.borrow_and_update();
            if self.read(|s| s.items.iter().any(|i| i.handle == handle && i.state.terminal())) {
                return true;
            }
            if tokio::time::timeout_at(deadline, rx.changed()).await.is_err() {
                return false;
            }
        }
    }

    fn item_json(&self, handle: &str) -> Value {
        self.read(|s| s.items.iter().find(|i| i.handle == handle).map_or(Value::Null, Item::to_json))
    }

    /// `file collect`: copy a completed transfer into the operator's folder.
    ///
    /// The copy runs on a blocking thread that cannot be aborted, so the
    /// request's deadline and cancellation reach it through a stop flag that
    /// the copy checks between chunks and immediately before the file takes a
    /// name. On cancellation the flag is set and the copy is still awaited, so
    /// the answer always says truthfully whether a file was written; nothing
    /// appears in the folder after a refusal has been returned.
    pub async fn collect(
        self: &Arc<Self>,
        handle: &str,
        name: Option<&str>,
        deadline: Instant,
        cancel: &mut watch::Receiver<bool>,
    ) -> Res<Value> {
        if self.grants.destination.is_none() {
            return Err(BrowserError::new(ErrorCode::Denied, "No download folder was granted, so nothing can be kept.")
                .detail(json!({"reason": "not_granted"})));
        }
        if self.grants.expired() {
            return Err(expired());
        }
        let (path, bytes, sha, kind, default_name) = self.read(|s| match s.items.iter().find(|i| i.handle == handle) {
            None => Err(BrowserError::new(ErrorCode::InvalidRequest, format!("There is no transfer {handle} in this session."))),
            Some(i) if i.state != State::Completed => Err(BrowserError::new(
                ErrorCode::TransferFailed,
                match i.state {
                    State::InProgress | State::Checking => format!("{handle} has not finished yet; wait for `downloadComplete`."),
                    _ => ended_message(i),
                },
            )
            .detail(i.to_json())),
            Some(i) => Ok((
                i.path.clone(),
                i.bytes.unwrap_or(0),
                i.sha256.clone().unwrap_or_default(),
                i.content.unwrap_or("unknown"),
                i.name.clone(),
            )),
        })?;
        let over = self
            .read(|s| s.collected_count >= limits::MAX_COLLECTS || s.collected_bytes.saturating_add(bytes) > limits::MAX_COLLECTED_BYTES);
        if over {
            return Err(BrowserError::new(
                ErrorCode::BudgetExceeded,
                format!(
                    "This session has copied as much into the operator's folder as it may ({} files or {} bytes). Nothing was written.",
                    limits::MAX_COLLECTS,
                    limits::MAX_COLLECTED_BYTES
                ),
            ));
        }
        let wanted = match name {
            Some(n) => safe_name(n)
                .ok_or_else(|| BrowserError::new(ErrorCode::InvalidRequest, "That name has nothing usable left once made safe."))?,
            None => default_name,
        };
        if let Some(why) = name_conflict(&wanted, kind) {
            let (code, msg) = if name.is_some() {
                (ErrorCode::InvalidRequest, format!("`{wanted}` would misrepresent the file: {why}. Choose a name that matches it."))
            } else {
                (
                    ErrorCode::Denied,
                    format!("The page named the file `{wanted}`, but {why}. Give a `name` that matches the content to keep it."),
                )
            };
            return Err(BrowserError::new(code, msg).detail(json!({"content": kind, "name": wanted})));
        }
        if *cancel.borrow() {
            return Err(BrowserError::new(ErrorCode::Cancelled, "The request was cancelled. Nothing was written."));
        }
        let grants = self.grants.clone();
        let w = wanted.clone();
        let sha2 = sha.clone();
        let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let stop2 = stop.clone();
        let until = deadline.into_std();
        let mut job = tokio::task::spawn_blocking(move || {
            let stopped = || stop2.load(std::sync::atomic::Ordering::SeqCst) || std::time::Instant::now() >= until;
            grants.destination.as_ref().expect("checked above").collect(&path, bytes, &sha2, &w, &stopped)
        });
        let mut was_cancelled = false;
        let joined = tokio::select! {
            r = &mut job => r,
            () = crate::exec::cancelled(cancel) => {
                was_cancelled = true;
                stop.store(true, std::sync::atomic::Ordering::SeqCst);
                job.await
            }
        };
        let r = joined.map_err(|_| BrowserError::internal("the copy did not finish"))?;
        match r {
            Ok(final_name) => {
                self.with(|s| {
                    s.collected_count += 1;
                    s.collected_bytes += bytes;
                    if let Some(i) = s.items.iter_mut().find(|i| i.handle == handle) {
                        i.collected.push(final_name.clone());
                    }
                });
                let mut v = json!({"handle": handle, "collected": final_name, "bytes": bytes, "sha256": sha});
                if final_name != wanted {
                    v["renamedFrom"] = json!(wanted);
                }
                Ok(v)
            }
            Err(CollectError::Changed) => Err(BrowserError::new(
                ErrorCode::TransferFailed,
                format!("{handle} no longer matches what was checked, so nothing was written."),
            )),
            Err(CollectError::NameTaken) => Err(BrowserError::new(
                ErrorCode::TransferFailed,
                format!("`{wanted}` and its numbered variants already exist in the folder; nothing was written. Choose another `name`."),
            )),
            Err(CollectError::Stopped) if was_cancelled => {
                Err(BrowserError::new(ErrorCode::Cancelled, "The request was cancelled. Nothing was written."))
            }
            Err(CollectError::Stopped) => Err(BrowserError::deadline("The copy did not finish in time. Nothing was written.")),
            Err(CollectError::Io(e)) => Err(BrowserError::new(ErrorCode::TransferFailed, format!("Nothing was kept: {e}."))),
        }
    }

    /// Copy a granted file into this session (once) and return the copy's
    /// path, which only the browser sees.
    pub async fn stage(self: &Arc<Self>, name: &str) -> Res<PathBuf> {
        if self.grants.expired() {
            return Err(expired());
        }
        if let Some(p) = self.read(|s| s.staged.get(name).cloned()) {
            return Ok(p);
        }
        let grants = self.grants.clone();
        let Some(g) = grants.upload(name) else {
            let names: Vec<&str> = self.grants.uploads.iter().map(|u| u.name.as_str()).collect();
            return Err(BrowserError::new(
                ErrorCode::Denied,
                if names.is_empty() {
                    "No files were granted for upload.".to_string()
                } else {
                    format!("`{name}` is not a granted file. Granted: {}.", names.join(", "))
                },
            )
            .detail(json!({"reason": "not_granted", "granted": names})));
        };
        let k = self.with(|s| {
            s.stage_attempts += 1;
            s.stage_attempts
        });
        let folder = self.dir.join("up").join(k.to_string());
        let cleanup = folder.clone();
        let to = folder.join(&g.file_name);
        let name2 = name.to_string();
        let r = tokio::task::spawn_blocking(move || {
            use std::os::unix::fs::DirBuilderExt;
            std::fs::DirBuilder::new().mode(0o700).create(&folder).map_err(|e| StageError::Io(e.to_string()))?;
            grants.upload(&name2).expect("checked above").stage(&to).map(|()| to)
        })
        .await
        .map_err(|_| BrowserError::internal("staging did not finish"))?;
        match r {
            Ok(p) => {
                self.with(|s| s.staged.insert(name.to_string(), p.clone()));
                Ok(p)
            }
            Err(e) => {
                let _ = std::fs::remove_dir_all(&cleanup);
                Err(match e {
                    StageError::Changed(why) => BrowserError::new(
                        ErrorCode::Denied,
                        format!("`{name}` is no longer the file the operator approved ({why}), so it was not sent."),
                    )
                    .detail(json!({"reason": "changed"})),
                    StageError::Io(e) => BrowserError::internal(&format!("the granted file could not be prepared: {e}")),
                })
            }
        }
    }

    /// Record a finished print (already written to the reservation's path).
    /// The reservation is released in the same step that adds the record, so
    /// there is no moment where neither holds the space.
    fn add_print(&self, mut res: PrintReservation, bytes: u64, sha256: String, pages: Option<u64>, tab: &str) -> Value {
        res.committed = true;
        let path = res.path.clone();
        self.with(|s| {
            s.print_reserved = None;
            s.seq += 1;
            s.next_print += 1;
            let handle = format!("p{}", s.next_print);
            let item = Item {
                name: format!("page-{handle}.pdf"),
                handle,
                guid: None,
                url: None,
                tab: Some(tab.to_string()),
                tab_state: None,
                state: State::Completed,
                received: bytes,
                total: Some(bytes),
                bytes: Some(bytes),
                sha256: Some(sha256),
                content: Some("pdf"),
                pages,
                reason: None,
                seq: s.seq,
                path,
                cancel_asked: false,
                collected: Vec::new(),
            };
            let v = item.to_json();
            s.items.push(item);
            v
        })
    }

    /// Set aside a record slot and quarantine space for a print, before
    /// anything is printed. The allowance is the per-file limit, capped by
    /// what quarantine has left; downloads that start while the print runs
    /// see it as held. One print at a time per session.
    fn reserve_print(self: &Arc<Self>) -> Res<PrintReservation> {
        let (path, bytes) = self.with(|s| {
            if s.print_reserved.is_some() {
                return Err(BrowserError::new(
                    ErrorCode::Busy,
                    "Another print in this session is still in progress; wait for it to finish.",
                ));
            }
            let held: u64 = s.items.iter().map(held_bytes).sum();
            if s.items.len() >= limits::MAX_TRANSFERS {
                return Err(BrowserError::new(
                    ErrorCode::BudgetExceeded,
                    "This session holds the most transfers it can; close it to start fresh.",
                ));
            }
            if held >= limits::MAX_QUARANTINE_BYTES {
                return Err(BrowserError::new(ErrorCode::BudgetExceeded, "Quarantine is full; close the session to start fresh."));
            }
            let bytes = self.grants.max_bytes.min(limits::MAX_QUARANTINE_BYTES - held);
            s.print_reserved = Some(bytes);
            Ok((self.dir.join("pdf").join(format!("{}.pdf", s.next_print + 1)), bytes))
        })?;
        Ok(PrintReservation { transfers: self.clone(), path, bytes, committed: false })
    }
}

/// A print's hold on quarantine (see [`Transfers::reserve_print`]). If the
/// print fails, misses its deadline or is cancelled (its future dropped),
/// dropping this removes the partial file and gives the space back.
pub(crate) struct PrintReservation {
    transfers: Arc<Transfers>,
    path: PathBuf,
    bytes: u64,
    committed: bool,
}

impl Drop for PrintReservation {
    fn drop(&mut self) {
        if self.committed {
            return;
        }
        let _ = std::fs::remove_file(&self.path);
        // Never panic in drop: a poisoned store is left as it is.
        if let Ok(mut s) = self.transfers.store.lock() {
            s.print_reserved = None;
        }
        self.transfers.version.send_modify(|v| *v += 1);
    }
}

fn held_bytes(i: &Item) -> u64 {
    match i.state {
        State::Completed => i.bytes.unwrap_or(0),
        State::InProgress | State::Checking => i.received.max(i.total.unwrap_or(0)),
        _ => 0,
    }
}

fn ended_message(i: &Item) -> String {
    let why = i.reason.as_deref().map(|r| format!(" {r}")).unwrap_or_default();
    format!("{} ended without completing ({}).{why}", i.handle, i.state.name())
}

fn expired() -> BrowserError {
    BrowserError::new(ErrorCode::Denied, "The operator's file grants have expired.").detail(json!({"reason": "expired"}))
}

/// Read a finished download Schlub did not write: regular file, within the
/// limit, its digest and what its first bytes say it is.
fn check_file(path: &Path, max: u64) -> Result<(u64, String, &'static str), String> {
    use std::io::Read;
    let (bytes, sha) = digest_file(path, max).map_err(|e| format!("The finished file could not be checked: {e}."))?;
    let mut head = [0u8; 16];
    let n = std::fs::File::open(path).and_then(|mut f| f.read(&mut head)).unwrap_or(0);
    Ok((bytes, sha, sniff(&head[..n])))
}

// ---- page side ------------------------------------------------------------------------

/// Whether the element is a file input, read in Schlub's world.
const FILE_INPUT_FN: &str = "function() { if (!(this instanceof HTMLInputElement) || this.type !== 'file') return {file: false}; return {file: true, multiple: this.multiple, disabled: this.disabled}; }";
/// The files an input holds now: names and sizes only.
const FILES_FN: &str = "function() { return Array.from(this.files || []).map((f) => [f.name, f.size]); }";

/// Whether any protected field (the shared `sensitive_js` rule) in this
/// document holds a value. Read in a fresh isolated world, so page scripts
/// cannot answer for it.
const PROTECTED_FILLED_JS: &str = concat!(
    "(() => { const S = ",
    sensitive_js!(),
    "; for (const el of document.querySelectorAll('input, textarea, [contenteditable]')) { if (!S(el)) continue; const v = el.isContentEditable ? el.textContent : el.value; if (v && v.length) return true; } return false; })()"
);

/// How long a print check waits for frames still attaching, and between tries.
const PRINT_CHECK_WAIT: std::time::Duration = std::time::Duration::from_millis(3000);
const PRINT_CHECK_RETRY: std::time::Duration = std::time::Duration::from_millis(200);

/// Frames a print check reads at most (the frame limits make more impossible).
const MAX_PRINT_CHECK_FRAMES: usize = 64;

/// How long an upload waits for the chooser its click opens.
const CHOOSER_WAIT: std::time::Duration = std::time::Duration::from_millis(2000);

impl Session {
    fn transfers(&self) -> Res<Arc<Transfers>> {
        self.tabs
            .upgrade()
            .map(|t| t.transfers())
            .ok_or_else(|| BrowserError::new(ErrorCode::SessionLost, "The browser session has ended."))
    }

    /// `file upload` (module comment). Returns the result data and whether
    /// the files were read back from the input (verified).
    /// The address of the document holding `backend`: its frame's document,
    /// or the page itself. A frame document without its own address
    /// (`about:srcdoc`, `about:blank`) inherits the site of whichever document
    /// wrote it, which may be another frame; it is not resolved further and
    /// is refused (an empty address matches no site).
    fn document_url(&self, backend: i64) -> String {
        let slot = super::frames::slot_of(backend);
        if slot == 0 {
            return self.state.with(|s| s.url.clone());
        }
        self.state.with(|s| s.frames.doc(slot).map(|d| d.url.clone())).unwrap_or_default()
    }

    pub async fn upload(&self, target: &Selector, names: &[String], mark: &DispatchMark, deadline: Instant) -> Res<(Value, bool)> {
        let transfers = self.transfers()?;
        self.check_input()?;
        let (t, _) = self.resolve(target, deadline).await?;
        // The document that would receive the file must be a granted site
        // (S5); checked before anything is clicked, and again just before the
        // files are set.
        let transfers_for_site = transfers.clone();
        let site_check = |doc: String| -> Res<()> {
            if transfers_for_site.grants().site_allowed(&doc) {
                Ok(())
            } else {
                Err(BrowserError::new(
                    ErrorCode::Denied,
                    "This site may not receive files: the operator granted file transfers to other sites only. No file was sent.",
                )
                .detail(json!({"reason": "site_not_granted", "site": crate::policy::origin_of(&doc)})))
            }
        };
        site_check(self.document_url(t.backend))?;
        // Copies of the granted files, checked against their fingerprints.
        let mut paths = Vec::with_capacity(names.len());
        for n in names {
            paths.push(transfers.stage(n).await?);
        }
        let files: Vec<String> = paths.iter().map(|p| p.to_string_lossy().into_owned()).collect();
        let expected: Vec<(String, u64)> = names
            .iter()
            .map(|n| {
                let g = transfers.grants().upload(n).expect("staged above");
                (g.file_name.clone(), g.bytes)
            })
            .collect();
        let probe = self.call_on(t.backend, FILE_INPUT_FN, vec![], deadline).await?.unwrap_or(Value::Null);
        // `receiver`: the address of the document whose input gets the files.
        let (sid, backend, multiple, via, receiver) = if probe["file"] == true {
            if probe["disabled"] == true {
                return Err(BrowserError::new(ErrorCode::NotActionable, "The file input is disabled. Nothing was sent."));
            }
            let route = self.route(t.backend).ok_or_else(|| BrowserError::new(ErrorCode::StaleRef, "The file input is gone."))?;
            (route.sid, route.raw, probe["multiple"] == true, "input", self.document_url(t.backend))
        } else {
            // Not an input: click it and answer the chooser it opens.
            let before = self.state.with(|s| s.file_choosers);
            self.state.update(|s| s.upload_pending = true);
            let click = ActArgs {
                action: Action::Click { button: MouseButton::Left, modifiers: Modifiers::default() },
                target: Some(target.clone()),
                expect: None,
                return_mode: ActReturn::None,
                return_given: true,
                since: None,
            };
            let clicked = self.act(&click, mark, deadline).await;
            let wait = deadline.min(Instant::now() + CHOOSER_WAIT);
            let opened = self.wait_page(wait, |s| s.file_choosers > before).await;
            self.state.update(|s| s.upload_pending = false);
            clicked?;
            if opened.is_err() || self.state.with(|s| s.file_choosers) == before {
                return Err(BrowserError::new(
                    ErrorCode::NotActionable,
                    "The click was sent but no file chooser opened, so no file was chosen. Target the file input itself, or the control that opens the chooser.",
                ));
            }
            let c = self
                .state
                .with(|s| s.chooser.clone())
                .ok_or_else(|| BrowserError::new(ErrorCode::NotActionable, "The page opened a file chooser without an input to fill."))?;
            // The chooser fills an input in its own frame, which need not be
            // the clicked control's (a page can open another frame's input).
            // That document receives the files, so its site is the one
            // checked. An unknown frame has no address and is refused.
            let receiver = self.state.with(|s| {
                if c.frame.is_empty() || c.frame == s.main_frame {
                    s.url.clone()
                } else {
                    s.frames.url_of(&c.frame).unwrap_or_default().to_string()
                }
            });
            (c.sid, c.backend, c.multiple, "chooser", receiver)
        };
        if names.len() > 1 && !multiple {
            return Err(BrowserError::new(
                ErrorCode::InvalidRequest,
                if via == "chooser" {
                    format!("The click opened a chooser for one file; {} were named. No file was chosen.", names.len())
                } else {
                    format!("The input takes one file; {} were named. Nothing was sent.", names.len())
                },
            ));
        }
        // Immediately before the files are set: the receiving document now.
        site_check(receiver)?;
        mark.mark();
        self.page_in(&sid, "DOM.setFileInputFiles", json!({"files": files, "backendNodeId": backend}), deadline).await?;
        // Read back what the input holds now (names and sizes only).
        let held = self
            .page_in(&sid, "DOM.resolveNode", json!({"backendNodeId": backend, "objectGroup": "schlub-upload"}), deadline)
            .await
            .ok()
            .and_then(|r| r["object"]["objectId"].as_str().map(str::to_string));
        let mut verified = false;
        let mut seen = Value::Null;
        if let Some(obj) = held {
            if let Ok(r) = self
                .page_in(
                    &sid,
                    "Runtime.callFunctionOn",
                    json!({"objectId": obj, "functionDeclaration": FILES_FN, "returnByValue": true}),
                    deadline,
                )
                .await
            {
                seen = r["result"]["value"].clone();
                let got: Vec<(String, u64)> = seen
                    .as_array()
                    .map(|a| a.iter().map(|x| (x[0].as_str().unwrap_or_default().to_string(), x[1].as_u64().unwrap_or(u64::MAX))).collect())
                    .unwrap_or_default();
                verified = got == expected;
            }
            let _ = self.page_in(&sid, "Runtime.releaseObjectGroup", json!({"objectGroup": "schlub-upload"}), deadline).await;
        }
        let data = json!({
            "uploaded": names.iter().zip(&expected).map(|(n, (f, b))| json!({"file": n, "fileName": f, "bytes": b})).collect::<Vec<_>>(),
            "via": via,
            "inputHolds": seen.as_array().map_or(0, Vec::len),
        });
        Ok((data, verified))
    }

    /// Refuse when a protected field anywhere on the page (top document,
    /// same-process and out-of-process frames) holds a value, or when some
    /// frame could not be checked: a printed page would carry a value that
    /// every view withholds. Shadow roots are not searched (a documented
    /// limit, as for views). The same walk refuses a frame from a site
    /// without file grants (S5), from a fresh frame tree.
    async fn check_no_protected_values(&self, deadline: Instant) -> Res<()> {
        // A frame still attaching (just after a load) is waited for, and an
        // incomplete check is tried again, within a short bound; only then is
        // the page refused as unchecked.
        let until = deadline.min(Instant::now() + PRINT_CHECK_WAIT);
        loop {
            let _ = self.wait_page(until, |s| s.frames.children.iter().all(|c| c.ready)).await;
            match self.protected_values_once(deadline).await {
                Err(e)
                    if e.detail.as_ref().is_some_and(|d| d["reason"] == "protected_unchecked")
                        && Instant::now() + PRINT_CHECK_RETRY < until =>
                {
                    tokio::time::sleep(PRINT_CHECK_RETRY).await;
                }
                r => return r,
            }
        }
    }

    /// One pass of [`Self::check_no_protected_values`].
    async fn protected_values_once(&self, deadline: Instant) -> Res<()> {
        let transfers = self.transfers()?;
        let grants = transfers.grants();
        let (children, refused) = self.state.with(|s| (s.frames.children.clone(), s.frames.refused));
        let unchecked = || {
            BrowserError::new(
                ErrorCode::Denied,
                "A frame on the page could not be checked for protected values (passwords, card numbers, codes), so nothing was printed. Try again once the page has finished loading.",
            )
            .detail(json!({"reason": "protected_unchecked"}))
        };
        if refused > 0 || children.iter().any(|c| !c.ready) {
            return Err(unchecked());
        }
        // Each session reports its own frames; a frame held by a child
        // session is checked there, not in its parent.
        let remote: std::collections::HashSet<&str> = children.iter().map(|c| c.frame_id.as_str()).collect();
        let sessions: Vec<(String, Option<&str>)> =
            std::iter::once((self.sid.clone(), None)).chain(children.iter().map(|c| (c.sid.clone(), Some(c.frame_id.as_str())))).collect();
        let mut checked = 0usize;
        for (sid, own) in sessions {
            let tree = self.page_in(&sid, "Page.getFrameTree", json!({}), deadline).await.map_err(|_| unchecked())?;
            let mut frames = Vec::new();
            let mut stack = vec![&tree["frameTree"]];
            while let Some(node) = stack.pop() {
                if let Some(id) = node["frame"]["id"].as_str()
                    && (Some(id) == own || !remote.contains(id))
                {
                    // A frame from a site without file grants would be
                    // copied into the PDF with its page (S5): refused like
                    // a download it started. A frame with an opaque origin
                    // (sandboxed, `data:`) belongs to no site and is printed.
                    let site = super::frames::site_url(&node["frame"]);
                    if (site.starts_with("http://") || site.starts_with("https://")) && !grants.site_allowed(&site) {
                        return Err(BrowserError::new(
                            ErrorCode::Denied,
                            "A frame on this page is from a site that may not be printed: the operator granted file transfers to other sites only. Nothing was printed.",
                        )
                        .detail(json!({"reason": "site_not_granted", "site": crate::policy::origin_of(&site)})));
                    }
                    frames.push(id.to_string());
                }
                if let Some(kids) = node["childFrames"].as_array() {
                    stack.extend(kids.iter());
                }
            }
            for frame in frames {
                checked += 1;
                if checked > MAX_PRINT_CHECK_FRAMES {
                    return Err(unchecked());
                }
                let world = self
                    .page_in(
                        &sid,
                        "Page.createIsolatedWorld",
                        json!({"frameId": frame, "worldName": "schlub-print-check", "grantUniveralAccess": false}),
                        deadline,
                    )
                    .await
                    .map_err(|_| unchecked())?;
                let ctx = world["executionContextId"].as_i64().ok_or_else(unchecked)?;
                let r = self
                    .page_in(
                        &sid,
                        "Runtime.evaluate",
                        json!({"expression": PROTECTED_FILLED_JS, "contextId": ctx, "returnByValue": true}),
                        deadline,
                    )
                    .await
                    .map_err(|_| unchecked())?;
                match r["result"]["value"].as_bool() {
                    Some(false) => {}
                    Some(true) => {
                        return Err(BrowserError::new(
                            ErrorCode::Denied,
                            "A protected field on the page (a password, card number or code) holds a value, and printing would copy it into the PDF. Nothing was printed. Clear the field first, or leave this to the operator.",
                        )
                        .detail(json!({"reason": "protected_values"})));
                    }
                    None => return Err(unchecked()),
                }
            }
        }
        Ok(())
    }

    /// `file printPdf`: print this tab to a PDF in quarantine.
    pub async fn print_pdf(&self, o: &PrintOptions, deadline: Instant) -> Res<Value> {
        let transfers = self.transfers()?;
        if !transfers.grants().downloads() {
            return Err(if transfers.grants().expired() {
                expired()
            } else {
                BrowserError::new(ErrorCode::Denied, "Printing keeps a PDF for collecting, and no download folder was granted.")
                    .detail(json!({"reason": "not_granted"}))
            });
        }
        self.check_alive()?;
        // Only a granted site's page may be printed into the operator's reach
        // (S5). Frames inside it are printed with it: the protected-value
        // check below also refuses a frame from a site without grants.
        let page = self.state.with(|s| s.url.clone());
        if !transfers.grants().site_allowed(&page) {
            return Err(BrowserError::new(
                ErrorCode::Denied,
                "This site may not be printed: the operator granted file transfers to other sites only. Nothing was printed.",
            )
            .detail(json!({"reason": "site_not_granted", "site": crate::policy::origin_of(&page)})));
        }
        // Refuse before printing when the page shows a protected value: the
        // PDF would carry what views never show (docs/security.md).
        self.check_no_protected_values(deadline).await?;
        let res = transfers.reserve_print()?;
        let (w, h) = o.paper.inches();
        let mut params = json!({
            "transferMode": "ReturnAsStream",
            "paperWidth": w,
            "paperHeight": h,
            "landscape": o.landscape,
            "printBackground": o.background,
        });
        if let Some(p) = &o.pages {
            params["pageRanges"] = json!(p);
        }
        let r = self.page("Page.printToPDF", params, deadline).await.map_err(|e| {
            // Chrome answers an out-of-range request with a protocol error; the
            // range was validated for form, so this is the page count.
            if matches!(&e, crate::cdp::CdpError::Protocol { message, .. } if message.to_ascii_lowercase().contains("page range")) {
                BrowserError::new(ErrorCode::InvalidRequest, "The page range is outside the printed document. Nothing was printed.")
            } else {
                BrowserError::from(e)
            }
        })?;
        let stream = r["stream"].as_str().ok_or_else(|| BrowserError::internal("the browser returned no print stream"))?.to_string();
        // The per-file limit, and never past the quarantine total (both are
        // already in the reservation). On any failure below, dropping `res`
        // removes the partial file and releases the space.
        let read = self.read_stream(&stream, &res.path, res.bytes, deadline).await;
        let _ = self.page("IO.close", json!({"handle": stream}), deadline).await;
        let (bytes, sha, pages) = read?;
        Ok(transfers.add_print(res, bytes, sha, pages, &self.handle))
    }

    /// Read a protocol stream into a new file, at most `max` bytes. Returns
    /// size, digest and the page count read from the PDF's structure.
    async fn read_stream(&self, stream: &str, path: &Path, max: u64, deadline: Instant) -> Res<(u64, String, Option<u64>)> {
        use std::io::Write;
        use std::os::unix::fs::OpenOptionsExt;
        let mut f = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .custom_flags(libc::O_NOFOLLOW | libc::O_CLOEXEC)
            .open(path)
            .map_err(|e| BrowserError::internal(&format!("cannot write the PDF: {e}")))?;
        // Write and hash as the chunks arrive; the limit is checked before
        // each write, so at most `max` bytes ever reach the disk.
        let mut hasher = crate::transfer::Hasher::default();
        let mut n: u64 = 0;
        loop {
            let r = self.page("IO.read", json!({"handle": stream, "size": 1 << 20}), deadline).await?;
            let chunk = r["data"].as_str().unwrap_or_default();
            let bytes = if r["base64Encoded"] == true {
                base64_decode(chunk).ok_or_else(|| BrowserError::internal("the browser sent a damaged print stream"))?
            } else {
                chunk.as_bytes().to_vec()
            };
            if n + bytes.len() as u64 > max {
                return Err(BrowserError::new(
                    ErrorCode::TransferFailed,
                    format!(
                        "The PDF is larger than the {max} bytes allowed (the transfer limit, or what is left of this session's quarantine); nothing was kept. Print fewer `pages`."
                    ),
                ));
            }
            f.write_all(&bytes).map_err(|e| BrowserError::internal(&format!("cannot write the PDF: {e}")))?;
            hasher.update(&bytes);
            n += bytes.len() as u64;
            if r["eof"] == true {
                break;
            }
        }
        f.sync_all().map_err(|e| BrowserError::internal(&format!("cannot write the PDF: {e}")))?;
        drop(f);
        // Count pages from the file Schlub just wrote (bounded; see the limit).
        let pages = if n <= limits::MAX_PDF_COUNT_BYTES {
            let p = path.to_path_buf();
            tokio::task::spawn_blocking(move || std::fs::read(p).ok().and_then(|b| pdf_page_count(&b))).await.ok().flatten()
        } else {
            None
        };
        Ok((n, hasher.finish(), pages))
    }
}

// ---- small decoders -------------------------------------------------------------------

/// Standard base64 (with padding), as the protocol sends binary data.
fn base64_decode(s: &str) -> Option<Vec<u8>> {
    fn val(c: u8) -> Option<u32> {
        Some(match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        } as u32)
    }
    let b = s.as_bytes();
    if !b.len().is_multiple_of(4) {
        return None;
    }
    let mut out = Vec::with_capacity(b.len() / 4 * 3);
    for (i, q) in b.chunks(4).enumerate() {
        let last = i == b.len() / 4 - 1;
        let pad = q.iter().rev().take_while(|&&c| c == b'=').count();
        if pad > 2 || (pad > 0 && !last) {
            return None;
        }
        let mut n: u32 = 0;
        for &c in &q[..4 - pad] {
            n = (n << 6) | val(c)?;
        }
        n <<= 6 * pad as u32;
        let bytes = [(n >> 16) as u8, (n >> 8) as u8, n as u8];
        out.extend_from_slice(&bytes[..3 - pad]);
    }
    Some(out)
}

/// The page count of a PDF Chrome printed, read from its structure: the
/// trailer's `/Root` catalog, its `/Pages` object and that object's `/Count`,
/// each located through the cross-reference table. Page content can put any
/// text into a PDF (titles, link targets), so the count is never searched for
/// as text. `None` for anything this reader does not handle (cross-reference
/// streams, compressed objects, damage): the count is then reported unknown.
pub fn pdf_page_count(pdf: &[u8]) -> Option<u64> {
    let tail_start = pdf.len().saturating_sub(1024);
    let tail = &pdf[tail_start..];
    let sx = find_last(tail, b"startxref")?;
    let mut lx = Lexer { b: pdf, i: tail_start + sx + b"startxref".len() };
    let xref_at = lx.int()? as usize;
    let mut lx = Lexer { b: pdf, i: xref_at };
    if !lx.keyword(b"xref") {
        return None;
    }
    // Subsections: "start count" then count 20-byte entries.
    let mut offsets: HashMap<u64, usize> = HashMap::new();
    loop {
        lx.skip_ws();
        if lx.peek_keyword(b"trailer") {
            lx.keyword(b"trailer");
            break;
        }
        let start = lx.int()?;
        let count = lx.int()?;
        if count > 1_000_000 {
            return None;
        }
        for k in 0..count {
            lx.skip_ws();
            let e = pdf.get(lx.i..lx.i + 18)?;
            let off: usize = std::str::from_utf8(&e[..10]).ok()?.parse().ok()?;
            if e[17] == b'n' {
                offsets.insert(u64::try_from(start + k).ok()?, off);
            }
            lx.i += 18;
        }
    }
    let trailer = lx.dict()?;
    let root = trailer.get("Root").and_then(Obj::reference)?;
    let catalog = object_dict(pdf, *offsets.get(&root)?, root)?;
    let pages = catalog.get("Pages").and_then(Obj::reference)?;
    let node = object_dict(pdf, *offsets.get(&pages)?, pages)?;
    match node.get("Count")? {
        Obj::Int(n) if *n >= 0 => Some(*n as u64),
        _ => None,
    }
}

fn find_last(h: &[u8], n: &[u8]) -> Option<usize> {
    h.windows(n.len()).rposition(|w| w == n)
}

fn object_dict(pdf: &[u8], at: usize, num: u64) -> Option<HashMap<String, Obj>> {
    let mut lx = Lexer { b: pdf, i: at };
    if lx.int()? as u64 != num {
        return None;
    }
    lx.int()?;
    if !lx.keyword(b"obj") {
        return None;
    }
    lx.dict()
}

#[derive(Debug)]
enum Obj {
    Int(i64),
    Ref(u64),
    Other,
}

impl Obj {
    fn reference(&self) -> Option<u64> {
        match self {
            Obj::Ref(n) => Some(*n),
            _ => None,
        }
    }
}

/// Just enough PDF syntax to read top-level dictionary entries: it skips
/// strings, names, arrays and nested dictionaries correctly, so text inside
/// them is never mistaken for structure.
struct Lexer<'a> {
    b: &'a [u8],
    i: usize,
}

impl Lexer<'_> {
    fn skip_ws(&mut self) {
        while let Some(&c) = self.b.get(self.i) {
            if c == b'%' {
                while let Some(&c) = self.b.get(self.i) {
                    if c == b'\n' || c == b'\r' {
                        break;
                    }
                    self.i += 1;
                }
            } else if c.is_ascii_whitespace() || c == 0 {
                self.i += 1;
            } else {
                break;
            }
        }
    }

    fn peek_keyword(&mut self, k: &[u8]) -> bool {
        self.skip_ws();
        self.b.get(self.i..self.i + k.len()) == Some(k)
    }

    fn keyword(&mut self, k: &[u8]) -> bool {
        if self.peek_keyword(k) {
            self.i += k.len();
            true
        } else {
            false
        }
    }

    fn int(&mut self) -> Option<i64> {
        self.skip_ws();
        let s = self.i;
        if matches!(self.b.get(self.i), Some(b'-' | b'+')) {
            self.i += 1;
        }
        while self.b.get(self.i).is_some_and(u8::is_ascii_digit) {
            self.i += 1;
        }
        std::str::from_utf8(&self.b[s..self.i]).ok()?.parse().ok()
    }

    fn name(&mut self) -> Option<String> {
        self.skip_ws();
        if self.b.get(self.i) != Some(&b'/') {
            return None;
        }
        self.i += 1;
        let s = self.i;
        while let Some(&c) = self.b.get(self.i) {
            if c.is_ascii_whitespace() || b"/<>[]()%{}".contains(&c) {
                break;
            }
            self.i += 1;
        }
        Some(String::from_utf8_lossy(&self.b[s..self.i]).into_owned())
    }

    /// A dictionary `<< /Key value ... >>`, keeping integers and references.
    fn dict(&mut self) -> Option<HashMap<String, Obj>> {
        if !self.keyword(b"<<") {
            return None;
        }
        let mut m = HashMap::new();
        for _ in 0..4096 {
            if self.keyword(b">>") {
                return Some(m);
            }
            let k = self.name()?;
            let v = self.value(0)?;
            // A repeated key means the structure is not what Chrome writes.
            if m.insert(k, v).is_some() {
                return None;
            }
        }
        None
    }

    fn value(&mut self, depth: usize) -> Option<Obj> {
        if depth > 32 {
            return None;
        }
        self.skip_ws();
        match self.b.get(self.i)? {
            b'/' => {
                self.name()?;
                Some(Obj::Other)
            }
            b'(' => {
                self.literal_string()?;
                Some(Obj::Other)
            }
            b'<' if self.b.get(self.i + 1) == Some(&b'<') => {
                // Nested dictionary: skip it entry by entry.
                self.i += 2;
                for _ in 0..4096 {
                    if self.keyword(b">>") {
                        return Some(Obj::Other);
                    }
                    self.name()?;
                    self.value(depth + 1)?;
                }
                None
            }
            b'<' => {
                let end = self.b[self.i..].iter().position(|&c| c == b'>')?;
                self.i += end + 1;
                Some(Obj::Other)
            }
            b'[' => {
                self.i += 1;
                for _ in 0..1_000_000 {
                    self.skip_ws();
                    if self.b.get(self.i) == Some(&b']') {
                        self.i += 1;
                        return Some(Obj::Other);
                    }
                    self.value(depth + 1)?;
                }
                None
            }
            c if c.is_ascii_digit() || *c == b'-' || *c == b'+' || *c == b'.' => {
                let save = self.i;
                let n = self.int();
                if self.b.get(self.i) == Some(&b'.') {
                    // A real number.
                    self.i += 1;
                    while self.b.get(self.i).is_some_and(u8::is_ascii_digit) {
                        self.i += 1;
                    }
                    return Some(Obj::Other);
                }
                let n = n?;
                // `n g R` is a reference.
                let after = self.i;
                if let Some(_g) = self.int()
                    && self.keyword(b"R")
                {
                    return Some(Obj::Ref(u64::try_from(n).ok()?));
                }
                self.i = after;
                let _ = save;
                Some(Obj::Int(n))
            }
            _ => {
                // true, false, null or another bare keyword.
                while let Some(&c) = self.b.get(self.i) {
                    if c.is_ascii_whitespace() || b"/<>[]()%".contains(&c) {
                        break;
                    }
                    self.i += 1;
                }
                Some(Obj::Other)
            }
        }
    }

    fn literal_string(&mut self) -> Option<()> {
        // At '(' : balanced parentheses, backslash escapes.
        let mut depth = 0usize;
        while let Some(&c) = self.b.get(self.i) {
            self.i += 1;
            match c {
                b'\\' => self.i += 1,
                b'(' => depth += 1,
                b')' => {
                    depth -= 1;
                    if depth == 0 {
                        return Some(());
                    }
                }
                _ => {}
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_round_trips() {
        assert_eq!(base64_decode("").unwrap(), b"");
        assert_eq!(base64_decode("TWFu").unwrap(), b"Man");
        assert_eq!(base64_decode("TWE=").unwrap(), b"Ma");
        assert_eq!(base64_decode("TQ==").unwrap(), b"M");
        assert!(base64_decode("TQ=").is_none());
        assert!(base64_decode("T===").is_none());
        assert!(base64_decode("TQ==TWFu").is_none());
    }

    /// A minimal PDF laid out like Chrome's: the catalog and page tree are
    /// found through the cross-reference table, and text that looks like
    /// structure inside strings does not count.
    fn pdf(count: u64, title: &str) -> Vec<u8> {
        let objs = [
            format!("<< /Type /Catalog /Pages 2 0 R /Lang ({title}) >>"),
            format!("<< /Type /Pages /Kids [3 0 R] /Count {count} >>"),
            format!("<< /Type /Page /Parent 2 0 R /Annots [<< /A << /URI ({title}) >> >>] >>"),
            format!("<< /Title ({title}) /Producer (Skia/PDF m159) >>"),
        ];
        let mut out = b"%PDF-1.4\n%\xe2\xe3\xcf\xd3\n".to_vec();
        let mut offs = Vec::new();
        for (i, o) in objs.iter().enumerate() {
            offs.push(out.len());
            out.extend_from_slice(format!("{} 0 obj\n{o}\nendobj\n", i + 1).as_bytes());
        }
        let xref = out.len();
        out.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f \n", objs.len() + 1).as_bytes());
        for o in offs {
            out.extend_from_slice(format!("{o:010} 00000 n \n").as_bytes());
        }
        out.extend_from_slice(
            format!("trailer\n<< /Size {} /Root 1 0 R /Info 4 0 R >>\nstartxref\n{xref}\n%%EOF", objs.len() + 1).as_bytes(),
        );
        out
    }

    #[test]
    fn page_count_comes_from_structure_not_text() {
        assert_eq!(pdf_page_count(&pdf(3, "plain")), Some(3));
        // Text that looks like structure inside an (escaped) string is skipped.
        assert_eq!(pdf_page_count(&pdf(2, "/Type /Pages /Count 99 \\) >> 2 0 obj")), Some(2));
        // An unescaped string that injects keys makes the catalog repeat a
        // key, which is refused (unknown), never a wrong count.
        assert_eq!(pdf_page_count(&pdf(2, "x) /Pages 4 0 R /Q (")), None);
        assert_eq!(pdf_page_count(b"%PDF-1.4\nno structure here"), None);
        let mut damaged = pdf(3, "x");
        let n = damaged.len();
        damaged[n - 12] = b'9';
        assert_eq!(pdf_page_count(&damaged), None);
    }

    // ---- print reservations (PR #11 review) ----

    /// A store with a download folder, over a connection that is already
    /// closed (calls fail at once), in a fresh folder under the temp dir.
    fn store(tag: &str) -> (Arc<Transfers>, PathBuf) {
        let d = std::env::temp_dir().join(format!("schlub-files-test-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("out")).unwrap();
        let mut g = Grants::from_flags(&crate::transfer::GrantFlags {
            download_dir: Some(d.join("out").display().to_string()),
            ..Default::default()
        })
        .unwrap();
        // File grants are per site (S5): the test downloads start on this one.
        g.sites = vec![crate::policy::origin_of("https://example.test/")];
        let (conn, _) = Connection::start(tokio::io::empty(), tokio::io::sink());
        (Transfers::new(Arc::new(g), &d, conn).unwrap(), d)
    }

    fn held(t: &Transfers, bytes: u64) {
        t.with(|s| {
            s.seq += 1;
            s.items.push(Item {
                handle: format!("x{}", s.seq),
                guid: None,
                name: "x.bin".into(),
                url: None,
                tab: None,
                tab_state: None,
                state: State::Completed,
                received: bytes,
                total: Some(bytes),
                bytes: Some(bytes),
                sha256: Some(String::new()),
                content: Some("binary"),
                pages: None,
                reason: None,
                seq: s.seq,
                path: PathBuf::new(),
                cancel_asked: false,
                collected: Vec::new(),
            })
        });
    }

    fn begin(t: &Arc<Transfers>, guid: &str, total: u64) -> Option<State> {
        // Started by the main frame of a tab on the granted site.
        let tab = StateHandle::new("F".into(), None, "https://example.test/page".into());
        t.on_begin(&json!({"guid": guid, "url": "https://example.test/f", "suggestedFilename": "f.bin", "frameId": "F"}), |_| {
            Some(("t1".to_string(), tab.clone()))
        });
        t.on_progress(&json!({"guid": guid, "receivedBytes": 0, "totalBytes": total, "state": "inProgress"}));
        t.read(|s| s.items.iter().find(|i| i.guid.as_deref() == Some(guid)).map(|i| i.state))
    }

    #[tokio::test]
    async fn a_print_in_progress_holds_its_record_slot() {
        let (t, d) = store("slot");
        for _ in 0..limits::MAX_TRANSFERS - 1 {
            held(&t, 0);
        }
        let res = t.reserve_print().unwrap();
        // The last slot belongs to the print: a download starting now is refused.
        assert_eq!(begin(&t, "g1", 1), None);
        assert!(matches!(t.reserve_print(), Err(e) if e.code == ErrorCode::Busy));
        drop(res);
        assert_eq!(begin(&t, "g2", 1), Some(State::InProgress));
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[tokio::test]
    async fn a_print_in_progress_holds_its_space_and_gives_it_back() {
        const MIB: u64 = 1024 * 1024;
        let (t, d) = store("space");
        held(&t, 200 * MIB);
        let res = t.reserve_print().unwrap();
        // The per-file limit (64 MiB) capped by what quarantine has left.
        assert_eq!(res.bytes, limits::MAX_QUARANTINE_BYTES - 200 * MIB);
        std::fs::write(&res.path, b"partial").unwrap();
        let path = res.path.clone();
        // 200 MiB held + 56 MiB set aside leaves no room for 10 MiB more.
        assert_eq!(begin(&t, "g1", 10 * MIB), Some(State::TooLarge));
        // A failed, timed-out or cancelled print drops its reservation:
        // the partial file goes and the space returns.
        drop(res);
        assert!(!path.exists());
        assert_eq!(t.read(|s| s.print_reserved), None);
        assert_eq!(begin(&t, "g2", 10 * MIB), Some(State::InProgress));
        // A committed print hands its space to its record in one step.
        let res = t.reserve_print().unwrap();
        let path = res.path.clone();
        std::fs::write(&path, b"%PDF").unwrap();
        let v = t.add_print(res, 4, String::new(), Some(1), "t1");
        assert_eq!(v["state"], "completed");
        assert!(path.exists());
        assert_eq!(t.read(|s| s.print_reserved), None);
        std::fs::remove_dir_all(&d).unwrap();
    }
}

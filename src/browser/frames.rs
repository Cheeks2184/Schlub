//! Frames: the documents inside a tab (S4b).
//!
//! An `<iframe>` holds a document of its own. Chrome 159 keeps a same-site
//! frame in the page's renderer process, where the page's protocol session
//! reaches it, and puts a cross-site or sandboxed frame in another process
//! with a session of its own (an *out-of-process frame*; measured in
//! `experiments/frames-probe`). A tab reads every frame into one page index,
//! so an observation shows frame content where it appears and a ref works in
//! any frame, while each command still goes to the session that owns its node.
//!
//! **Node keys.** DOM backend node IDs are unique only within one renderer
//! process, so a node is named by a *key*: the document slot (below) in the
//! upper 32 bits and the browser's backend ID in the lower 32. Slot 0 is the
//! top document, whose keys are the plain backend IDs, so a page without
//! frames reads exactly as before.
//!
//! **Document slots.** A slot names one frame document: frame ID, owning
//! session and loader (document generation). A frame that navigates, swaps
//! process (same frame ID, new session) or goes away gets a new slot or none,
//! so a ref issued in the old document can never resolve in the new one: it
//! answers `stale_ref`, like a ref of a replaced top document. Slots are never
//! reused. The top document replacing itself retires every frame slot.
//!
//! **Out-of-process frames.** Each tab session (and each frame session, for
//! frames nested across processes) auto-attaches its out-of-process frames,
//! paused before their first script, and sets each up like a tab: page
//! events, the dispatch guard's listeners in Schlub's isolated world and file
//! chooser interception ([`set_up_child`]). Request policy is browser-wide
//! (`Fetch` on the browser session) and covers every frame's requests.
//! JavaScript dialogs from any frame are reported and answered on the tab's
//! own session (probed), so dialogs need nothing here.
//!
//! **Coordinates.** Input is always sent to the tab's session, in top
//! viewport coordinates; Chrome routes it into the frame under the point.
//! Content quads from the page session already include same-process frame
//! offsets. A frame session's quads are relative to that frame's viewport and
//! are mapped through each owner `<iframe>`'s content box ([`Session::quads`]).
//! A rotated or skewed frame cannot be mapped and is refused.
//!
//! **Locators.** A semantic target searches exactly one document: the top
//! document by default, or the frame named by `frame` (`f<n>`, stable for a
//! frame across its navigations). A ref already carries its document. Nothing
//! resolves into a frame implicitly: a target found only inside frames is
//! reported with its frames, so an agent never acts in an embedded document
//! it did not choose (docs/s4b.md#frames).

use std::collections::HashMap;

use serde_json::{Value, json};
use tokio::time::Instant;

use super::session::{Session, StateHandle, WORLD_NAME};
use super::{BrowserError, Res};
use crate::cdp::{CdpError, Connection, Event};
use crate::policy::origin_of;
use crate::protocol::outcome::ErrorCode;

/// Frame documents read into one page index. A page with more is read
/// without the extra frames and the index is marked as missing frames.
pub const MAX_FRAMES: usize = 32;
/// Deepest frame nesting read.
pub const MAX_FRAME_DEPTH: usize = 8;
/// Out-of-process frame sessions kept per tab; more are let run unobserved.
pub const MAX_CHILD_SESSIONS: usize = 32;
/// Live document slots per tab (each is a frame document some index read).
const MAX_DOCS: usize = 256;
/// Frame handles remembered per tab.
const MAX_FRAME_HANDLES: usize = 512;

/// A node key: document slot and backend node ID.
pub fn key(slot: u32, raw: i64) -> i64 {
    (i64::from(slot) << 32) | (raw & 0xffff_ffff)
}

/// Document slot of a node key.
pub fn slot_of(k: i64) -> u32 {
    (k >> 32) as u32
}

/// Browser backend node ID of a node key.
pub fn raw_of(k: i64) -> i64 {
    k & 0xffff_ffff
}

/// One frame document some index read.
#[derive(Debug, Clone)]
pub struct FrameDoc {
    pub slot: u32,
    pub frame_id: String,
    /// Out-of-process frame session holding the document; `None` for the tab's
    /// own session.
    pub sid: Option<String>,
    pub loader: String,
    pub url: String,
    /// Schlub's isolated world in this document (created on first use).
    pub world: Option<i64>,
    /// Whether the document has an opaque origin (sandboxed), once known.
    /// Fixed for a document's lifetime, so it is read once per slot.
    pub opaque: Option<bool>,
}

/// Is this a value of `scrolling` with which a frame does not scroll?
pub fn never_scrolls(scrolling: &str) -> bool {
    ["no", "off", "noscroll"].iter().any(|v| scrolling.eq_ignore_ascii_case(v))
}

/// An out-of-process frame session of this tab.
#[derive(Debug, Clone)]
pub struct Child {
    pub sid: String,
    /// The frame (its target ID is its frame ID).
    pub frame_id: String,
    /// Session that attached it: the one holding the frame's `<iframe>`.
    pub parent_sid: String,
    /// Set up and running.
    pub ready: bool,
}

/// A tab's frames (part of [`super::session::PageState`]).
#[derive(Debug, Default)]
pub struct Frames {
    docs: Vec<FrameDoc>,
    last_slot: u32,
    handles: HashMap<String, u64>,
    last_handle: u64,
    pub children: Vec<Child>,
    /// Frame navigations, attachments and detachments so far: an index read
    /// that saw this change is read again.
    pub changes: u64,
    /// Out-of-process frames left unobserved over [`MAX_CHILD_SESSIONS`].
    pub refused: u64,
    /// Committed URL of each child frame, by frame ID (S5): a download a
    /// frame starts is checked against the frame's own site, not the tab's.
    /// Kept from navigation events, so it covers frames no read has seen.
    /// Bounded by [`MAX_FRAME_HANDLES`]; a frame past it is unknown, and a
    /// download from an unknown frame is refused.
    urls: HashMap<String, String>,
    /// Child frames whose latest document request the origin policy refused,
    /// until the frame commits a document. Chrome commits its error page a
    /// moment after the refusal; a read in between finds the frame's initial
    /// empty document, which is reported `blocked` from this, not as an
    /// empty frame of some origin. Bounded by [`MAX_FRAME_HANDLES`].
    refused_navs: std::collections::HashSet<String>,
}

impl Frames {
    /// The slot for a document, issuing one for a document not seen before.
    pub fn slot_for(&mut self, frame_id: &str, sid: Option<&str>, loader: &str, url: &str) -> u32 {
        if let Some(d) = self.docs.iter().find(|d| d.frame_id == frame_id && d.sid.as_deref() == sid && d.loader == loader) {
            return d.slot;
        }
        // The frame's earlier document (another loader or process) is gone.
        self.docs.retain(|d| d.frame_id != frame_id);
        if self.docs.len() >= MAX_DOCS {
            self.docs.remove(0);
        }
        self.last_slot += 1;
        self.docs.push(FrameDoc {
            slot: self.last_slot,
            frame_id: frame_id.to_string(),
            sid: sid.map(str::to_string),
            loader: loader.to_string(),
            url: url.to_string(),
            world: None,
            opaque: None,
        });
        self.last_slot
    }

    pub fn doc(&self, slot: u32) -> Option<&FrameDoc> {
        self.docs.iter().find(|d| d.slot == slot)
    }

    fn doc_mut(&mut self, slot: u32) -> Option<&mut FrameDoc> {
        self.docs.iter_mut().find(|d| d.slot == slot)
    }

    /// Stable handle of a frame (`f1`, ...), never reused in this tab.
    pub fn handle(&mut self, frame_id: &str) -> String {
        if let Some(n) = self.handles.get(frame_id) {
            return format!("f{n}");
        }
        if self.handles.len() >= MAX_FRAME_HANDLES {
            // Forget the oldest half; a forgotten frame gets a new number.
            let cutoff = self.last_handle.saturating_sub(MAX_FRAME_HANDLES as u64 / 2);
            self.handles.retain(|_, n| *n > cutoff);
        }
        self.last_handle += 1;
        self.handles.insert(frame_id.to_string(), self.last_handle);
        format!("f{}", self.last_handle)
    }

    /// The frame a handle names, if it was issued in this tab.
    pub fn frame_of_handle(&self, handle: &str) -> Option<&str> {
        let n: u64 = handle.strip_prefix('f')?.parse().ok()?;
        self.handles.iter().find(|(_, v)| **v == n).map(|(k, _)| k.as_str())
    }

    /// May the frame a handle names run in another process? Its requests and
    /// their ends are then not seen (quiet stop). An unknown handle may.
    pub fn may_be_out_of_process(&self, handle: &str) -> bool {
        let Some(id) = self.frame_of_handle(handle) else { return true };
        self.children.iter().any(|c| c.frame_id == id) || self.docs.iter().any(|d| d.frame_id == id && d.sid.is_some())
    }

    /// A frame committed a document: its earlier documents are gone.
    pub fn navigated(&mut self, frame_id: &str, loader: &str, url: &str) {
        self.docs.retain(|d| d.frame_id != frame_id || d.loader == loader);
        self.refused_navs.remove(frame_id);
        if self.urls.len() < MAX_FRAME_HANDLES || self.urls.contains_key(frame_id) {
            self.urls.insert(frame_id.to_string(), url.to_string());
        }
        self.changes += 1;
    }

    /// The origin policy refused a child frame's document request (S5).
    pub fn nav_refused(&mut self, frame_id: &str) {
        if self.refused_navs.len() < MAX_FRAME_HANDLES {
            self.refused_navs.insert(frame_id.to_string());
        }
        self.changes += 1;
    }

    /// Whether a frame's latest document request was refused and it has not
    /// committed a document since.
    pub fn refused_pending(&self, frame_id: &str) -> bool {
        self.refused_navs.contains(frame_id)
    }

    /// The committed URL of a child frame, if it is known.
    pub fn url_of(&self, frame_id: &str) -> Option<&str> {
        self.urls.get(frame_id).map(String::as_str)
    }

    /// A frame was removed or moved to another process.
    pub fn detached(&mut self, frame_id: &str) {
        self.docs.retain(|d| d.frame_id != frame_id);
        // A frame moving to another process commits there again; until it
        // does, a download it starts is from an unknown site.
        self.urls.remove(frame_id);
        self.refused_navs.remove(frame_id);
        self.changes += 1;
    }

    /// The top document was replaced: every frame document went with it.
    pub fn top_replaced(&mut self) {
        self.docs.clear();
        self.urls.clear();
        self.refused_navs.clear();
        self.changes += 1;
    }

    /// A frame session ended: its documents (and frames nested in it) are gone.
    pub fn child_gone(&mut self, sid: &str) {
        let mut gone = vec![sid.to_string()];
        // Sessions attached by a gone session go too (nested frames).
        while let Some(s) = gone.pop() {
            self.docs.retain(|d| d.sid.as_deref() != Some(s.as_str()));
            if let Some(c) = self.children.iter().find(|c| c.sid == s) {
                self.urls.remove(&c.frame_id);
                self.refused_navs.remove(&c.frame_id);
            }
            let nested: Vec<String> = self.children.iter().filter(|c| c.parent_sid == s).map(|c| c.sid.clone()).collect();
            self.children.retain(|c| c.sid != s);
            gone.extend(nested);
        }
        self.changes += 1;
    }
}

/// Where a node's commands go.
#[derive(Debug, Clone)]
pub struct Route {
    /// Session owning the node.
    pub sid: String,
    /// Backend node ID in that session.
    pub raw: i64,
    pub slot: u32,
    /// Out-of-process frame session (needs coordinate mapping).
    pub remote: bool,
}

/// An error for a node whose frame document is gone; callers treat it like
/// any node the browser no longer knows.
fn gone() -> CdpError {
    CdpError::Protocol { code: -32000, message: "The frame document is gone.".into() }
}

impl Session {
    /// Where commands for node key `k` go, or `None` when its frame document
    /// is gone.
    pub fn route(&self, k: i64) -> Option<Route> {
        let slot = slot_of(k);
        if slot == 0 {
            return Some(Route { sid: self.sid.clone(), raw: k, slot, remote: false });
        }
        self.state.with(|s| {
            let d = s.frames.doc(slot)?;
            Some(Route { sid: d.sid.clone().unwrap_or_else(|| self.sid.clone()), raw: raw_of(k), slot, remote: d.sid.is_some() })
        })
    }

    /// Call `method` about node key `k` on the session that owns it, with
    /// `backendNodeId` filled in.
    pub async fn node_call(&self, method: &str, mut params: Value, k: i64, deadline: Instant) -> Result<Value, CdpError> {
        let r = self.route(k).ok_or_else(gone)?;
        params["backendNodeId"] = json!(r.raw);
        self.page_in(&r.sid, method, params, deadline).await
    }

    /// Schlub's isolated world in the document of slot `slot`.
    pub async fn world_in(&self, slot: u32, deadline: Instant) -> Res<i64> {
        if slot == 0 {
            return self.world(deadline).await;
        }
        let cached = || self.state.with(|s| s.frames.doc(slot).map(|d| (d.world, d.frame_id.clone(), d.sid.clone())));
        let Some((world, frame, sid)) = cached() else { return Err(gone().into()) };
        if let Some(w) = world {
            return Ok(w);
        }
        let sid = sid.unwrap_or_else(|| self.sid.clone());
        let r = self
            .page_in(
                &sid,
                "Page.createIsolatedWorld",
                json!({"frameId": frame, "worldName": WORLD_NAME, "grantUniveralAccess": false}),
                deadline,
            )
            .await?;
        let ctx = r["executionContextId"].as_i64().ok_or_else(|| BrowserError::internal("no isolated world"))?;
        // Activity instrumentation, as in the top document (best effort): the
        // report binding first, since it never reaches a world created after
        // it was added (`Session::expose_notify`).
        self.expose_notify(&sid, deadline).await;
        let _ = self
            .page_in(
                &sid,
                "Runtime.evaluate",
                json!({"expression": super::session::WATCH_SCRIPT, "contextId": ctx, "returnByValue": true}),
                deadline,
            )
            .await;
        self.state.quietly(|s| {
            if let Some(d) = s.frames.doc_mut(slot) {
                d.world = Some(ctx);
            }
        });
        Ok(ctx)
    }

    /// Whether the document in `slot` has an opaque origin (a sandbox
    /// without `allow-same-origin`, or a CSP sandbox).
    ///
    /// The browser's frame tree does not say so consistently: Chrome 159
    /// reports such a frame's `securityOrigin` as `"://"`, Chrome 158 as the
    /// site it came from. The document itself knows: `self.origin` is
    /// `"null"` for an opaque origin, read in Schlub's isolated world so the
    /// page cannot change the answer. Cached per document slot. When the
    /// document cannot be read (an error page, a frame going away) only the
    /// browser's report is used.
    ///
    /// Chrome 158 also reports `"://"` for a frame without a document of its own
    /// (`srcdoc`, `about:blank`) that has the origin of its page. The page view
    /// asks such a document too; the other views still take the report (#49).
    async fn opaque_in(&self, slot: u32, url: &str, reported: &str, deadline: Instant) -> bool {
        if let Some(known) = self.state.with(|s| s.frames.doc(slot).and_then(|d| d.opaque)) {
            return known;
        }
        // An empty origin (a frame read before its document committed) says
        // nothing either way: the document is asked, and an answer that
        // could not be read is not cached.
        let by_report = matches!(reported, "://" | "null");
        let ask = self.experiments.page_view && url.starts_with("about:");
        let opaque = if by_report && !ask {
            true
        } else {
            let Ok(ctx) = self.world_in(slot, deadline).await else { return by_report };
            let sid = self.state.with(|s| s.frames.doc(slot).and_then(|d| d.sid.clone())).unwrap_or_else(|| self.sid.clone());
            match self
                .page_in(&sid, "Runtime.evaluate", json!({"expression": "self.origin", "contextId": ctx, "returnByValue": true}), deadline)
                .await
            {
                Ok(r) => r["result"]["value"] == "null",
                Err(_) => return by_report,
            }
        };
        self.state.quietly(|s| {
            if let Some(d) = s.frames.doc_mut(slot) {
                d.opaque = Some(opaque);
            }
        });
        opaque
    }

    /// The frame sessions from the top down to `sid` (empty for the tab's
    /// own session); `None` when one of them is gone.
    pub fn session_chain(&self, sid: &str) -> Option<Vec<Child>> {
        let mut chain = Vec::new();
        let mut cur = sid.to_string();
        for _ in 0..=MAX_FRAME_DEPTH + 1 {
            if cur == self.sid {
                chain.reverse();
                return Some(chain);
            }
            let child = self.state.with(|s| s.frames.children.iter().find(|c| c.sid == cur).cloned())?;
            cur = child.parent_sid.clone();
            chain.push(child);
        }
        None
    }

    /// Offset and scale mapping the viewport of frame session `child` into
    /// its parent session's viewport (`parent = offset + local * scale`),
    /// from the owner `<iframe>`'s content box. A rotated or skewed frame is
    /// refused: its position cannot be mapped.
    pub async fn frame_step(&self, child: &Child, deadline: Instant) -> Res<((f64, f64), f64)> {
        let c = self.owner_box(&child.parent_sid, &child.frame_id, deadline).await?;
        let (bw, bh) = (c[2] - c[0], c[3] - c[1]);
        // A scaled frame (a CSS transform or zoom on its `<iframe>`): its box
        // against its own viewport. The viewport must include the frame's
        // scrollbars, which its box does: `innerWidth`, read in Schlub's world
        // in the frame's document so the page cannot change it.
        // `cssLayoutViewport` leaves scrollbars out, so a frame with a classic
        // scrollbar would seem scaled up by the scrollbar's width. When the
        // document cannot be read, the smaller of the two axis ratios is used
        // (a vertical scrollbar narrows only the width, a horizontal one only
        // the height).
        let k = match self.inner_size(child, deadline).await {
            Some((w, _)) if w > 0.0 => bw / w,
            _ => {
                let m = self.page_in(&child.sid, "Page.getLayoutMetrics", json!({}), deadline).await?;
                let l = &m["cssLayoutViewport"];
                let (w, h) = (l["clientWidth"].as_f64().unwrap_or(0.0), l["clientHeight"].as_f64().unwrap_or(0.0));
                match (w > 0.0, h > 0.0) {
                    (true, true) => (bw / w).min(bh / h),
                    (true, false) => bw / w,
                    (false, true) => bh / h,
                    _ => 1.0,
                }
            }
        };
        Ok(((c[0], c[1]), k))
    }

    /// `innerWidth` and `innerHeight` of a frame session's own document, read
    /// in Schlub's isolated world there, when that document has a slot.
    async fn inner_size(&self, child: &Child, deadline: Instant) -> Option<(f64, f64)> {
        let slot = self.state.with(|s| {
            s.frames.docs.iter().find(|d| d.sid.as_deref() == Some(child.sid.as_str()) && d.frame_id == child.frame_id).map(|d| d.slot)
        })?;
        let ctx = self.world_in(slot, deadline).await.ok()?;
        let r = self
            .page_in(
                &child.sid,
                "Runtime.evaluate",
                json!({"expression": "[innerWidth, innerHeight]", "contextId": ctx, "returnByValue": true}),
                deadline,
            )
            .await
            .ok()?;
        let v = r["result"]["value"].as_array()?;
        Some((v.first()?.as_f64()?, v.get(1)?.as_f64()?))
    }

    /// Content box of the `<iframe>` holding frame `frame_id`, in the
    /// viewport of session `host` (which holds the `<iframe>`), as
    /// `[left, top, right, bottom]`.
    pub async fn owner_box(&self, host: &str, frame_id: &str, deadline: Instant) -> Res<[f64; 4]> {
        let hidden =
            || BrowserError::new(ErrorCode::NotActionable, "The frame holding the element is not rendered.").phase("actionability");
        let owner = match self.page_in(host, "DOM.getFrameOwner", json!({"frameId": frame_id}), deadline).await {
            Ok(o) => o["backendNodeId"].as_i64().ok_or_else(|| BrowserError::from(gone()))?,
            Err(CdpError::Protocol { .. }) => return Err(gone().into()),
            Err(e) => return Err(e.into()),
        };
        let model = match self.page_in(host, "DOM.getBoxModel", json!({"backendNodeId": owner}), deadline).await {
            Ok(m) => m,
            Err(CdpError::Protocol { .. }) => return Err(hidden()),
            Err(e) => return Err(e.into()),
        };
        let c: Vec<f64> = model["model"]["content"].as_array().map(|a| a.iter().filter_map(Value::as_f64).collect()).unwrap_or_default();
        if c.len() != 8 {
            return Err(hidden());
        }
        // An axis-aligned rectangle: top edge horizontal, left edge vertical.
        if (c[1] - c[3]).abs() > 0.5 || (c[0] - c[6]).abs() > 0.5 {
            return Err(BrowserError::new(
                ErrorCode::NotActionable,
                "The frame holding the element is rotated or skewed, so its position cannot be mapped for input.",
            )
            .phase("actionability"));
        }
        Ok([c[0], c[1], c[4], c[5]])
    }

    /// Offset and scale mapping the viewport of frame session `sid` into the
    /// top viewport (`top = offset + local * scale`).
    pub async fn frame_transform(&self, sid: &str, deadline: Instant) -> Res<((f64, f64), f64)> {
        let chain = self.session_chain(sid).ok_or_else(|| BrowserError::from(gone()))?;
        let (mut offset, mut scale) = ((0.0, 0.0), 1.0);
        for c in &chain {
            let ((ox, oy), k) = self.frame_step(c, deadline).await?;
            // top = offset + scale * (o + k * local)
            offset = (offset.0 + scale * ox, offset.1 + scale * oy);
            scale *= k;
        }
        Ok((offset, scale))
    }

    /// The session holding the `<iframe>` of the document in `slot`, and its frame ID:
    /// the parent of a frame session's root document, or the document's own session.
    fn host_of(&self, slot: u32) -> Option<(String, String)> {
        self.state.with(|s| {
            let doc = s.frames.doc(slot)?;
            let host = doc.sid.as_ref().map(|sid| {
                let root = s.frames.children.iter().find(|c| &c.sid == sid && c.frame_id == doc.frame_id);
                root.map_or(sid, |c| &c.parent_sid).clone()
            });
            Some((host.unwrap_or_else(|| self.sid.clone()), doc.frame_id.clone()))
        })
    }

    /// Does the page around the document in `slot` keep it from being scrolled
    /// (`<iframe scrolling="no">`)? The document itself does not know.
    pub async fn kept_still(&self, slot: u32, deadline: Instant) -> Res<bool> {
        let (host, frame) = self.host_of(slot).ok_or_else(|| BrowserError::from(gone()))?;
        let owner = match self.page_in(&host, "DOM.getFrameOwner", json!({"frameId": frame}), deadline).await {
            Ok(o) => o["backendNodeId"].clone(),
            Err(CdpError::Protocol { .. }) => return Err(gone().into()),
            Err(e) => return Err(e.into()),
        };
        let node = match self.page_in(&host, "DOM.describeNode", json!({"backendNodeId": owner}), deadline).await {
            Ok(n) => n,
            Err(CdpError::Protocol { .. }) => return Err(gone().into()),
            Err(e) => return Err(e.into()),
        };
        let attrs = node["node"]["attributes"].as_array().map(Vec::as_slice).unwrap_or_default();
        Ok(attrs.chunks_exact(2).any(|kv| kv[0] == "scrolling" && kv[1].as_str().is_some_and(never_scrolls)))
    }

    /// The visible area of the frame holding node key `k`, in top viewport
    /// coordinates (`[left, top, right, bottom]`): its `<iframe>`'s content
    /// box. `None` for the top document. A point outside it is not on the
    /// frame's content even when the element's own box says so (a frame
    /// clips its document).
    pub async fn frame_clip(&self, k: i64, deadline: Instant) -> Res<Option<[f64; 4]>> {
        let slot = slot_of(k);
        if slot == 0 {
            return Ok(None);
        }
        let (host, frame) = self.host_of(slot).ok_or_else(|| BrowserError::from(gone()))?;
        let b = self.owner_box(&host, &frame, deadline).await?;
        if host == self.sid {
            return Ok(Some(b));
        }
        let ((ox, oy), sc) = self.frame_transform(&host, deadline).await?;
        Ok(Some([ox + b[0] * sc, oy + b[1] * sc, ox + b[2] * sc, oy + b[3] * sc]))
    }

    /// Hit test at viewport point `vp` of session `sid` (whose document is
    /// scrolled by `scroll`): the backend node and frame there, if any.
    /// Same-process frames are searched through; an out-of-process frame
    /// answers with its `<iframe>`.
    pub async fn hit_at(&self, sid: &str, vp: (f64, f64), scroll: (f64, f64), deadline: Instant) -> Res<Option<(i64, String)>> {
        // `DOM.getNodeForLocation` takes document coordinates (probed on Chrome
        // 159: viewport coordinates on a scrolled page miss), while quads and
        // input events use viewport coordinates.
        let (x, y) = ((vp.0 + scroll.0).round() as i64, (vp.1 + scroll.1).round() as i64);
        let hit = match self
            .page_in(
                sid,
                "DOM.getNodeForLocation",
                // Elements with `pointer-events: none` do not receive input, so they
                // do not count as covering the target. The browser's own shadow
                // parts are included, so a date field's month part or a media
                // control's button can be the hit itself; any other target still
                // contains a hit on its parts (`CONTAINS_FN` crosses to the host).
                json!({"x": x, "y": y, "includeUserAgentShadowDOM": true, "ignorePointerEventsNone": true}),
                deadline,
            )
            .await
        {
            Ok(v) => v,
            Err(CdpError::Protocol { .. }) => return Ok(None),
            Err(e) => return Err(e.into()),
        };
        Ok(hit["backendNodeId"].as_i64().map(|b| (b, hit["frameId"].as_str().unwrap_or_default().to_string())))
    }

    /// The scroll offset of a frame session's document.
    pub async fn scroll_of(&self, sid: &str, deadline: Instant) -> Res<(f64, f64)> {
        let m = self.page_in(sid, "Page.getLayoutMetrics", json!({}), deadline).await?;
        let l = &m["cssLayoutViewport"];
        Ok((l["pageX"].as_f64().unwrap_or(0.0), l["pageY"].as_f64().unwrap_or(0.0)))
    }

    /// The node key of a node a hit test found in session `sid` and frame
    /// `frame`, when its document was read into an index.
    pub fn key_at(&self, sid: &str, frame: &str, raw: i64) -> Option<i64> {
        self.state.with(|s| {
            if sid == self.sid && frame == s.main_frame {
                return Some(raw);
            }
            let own = (sid != self.sid).then_some(sid);
            s.frames.docs.iter().find(|d| d.frame_id == frame && d.sid.as_deref() == own).map(|d| key(d.slot, raw))
        })
    }

    /// Frame ID of the document of slot `slot`.
    pub fn frame_of_slot(&self, slot: u32) -> Option<String> {
        if slot == 0 {
            return Some(self.state.with(|s| s.main_frame.clone()));
        }
        self.state.with(|s| s.frames.doc(slot).map(|d| d.frame_id.clone()))
    }

    /// The frame handle a selector names, resolved to its frame ID.
    pub fn frame_id_of(&self, handle: &str) -> Res<String> {
        self.state.with(|s| s.frames.frame_of_handle(handle).map(str::to_string)).ok_or_else(|| {
            BrowserError::new(ErrorCode::NotFound, format!("Frame {handle} is not in this tab. Observe again to see its frames."))
        })
    }

    /// Every frame document of the tab, as the browser's frame trees list
    /// them now: same-process frames from the tab's own tree, then each ready
    /// out-of-process frame with its own same-process children. The flag is
    /// false when some were left out (limits, refused frame sessions).
    async fn frame_docs(&self, deadline: Instant) -> Res<(Vec<Pending>, bool)> {
        let mut docs: Vec<Pending> = Vec::new();
        let mut complete = true;
        let tree = self.page_in(&self.sid, "Page.getFrameTree", json!({}), deadline).await?;
        collect(&tree["frameTree"], None, 0, &self.sid, &mut docs, &mut complete);
        let children: Vec<Child> = self.state.with(|s| s.frames.children.iter().filter(|c| c.ready).cloned().collect());
        for c in &children {
            if docs.len() >= MAX_FRAMES {
                complete = false;
                break;
            }
            let t = match self.page_in(&c.sid, "Page.getFrameTree", json!({}), deadline).await {
                Ok(t) => t,
                // The frame went away meanwhile.
                Err(CdpError::Protocol { .. } | CdpError::Detached) => continue,
                Err(e) => return Err(e.into()),
            };
            collect(&t["frameTree"], Some(c), 0, &self.sid, &mut docs, &mut complete);
        }
        if self.state.with(|s| s.frames.refused) > 0 {
            complete = false;
        }
        Ok((docs, complete))
    }

    /// Add every frame document of the page to the top document's raw
    /// accessibility nodes (`top`, as `Accessibility.getFullAXTree` returned
    /// them), spliced under their `<iframe>` nodes. Returns the combined nodes
    /// and the frames read, in document order of discovery, and whether every
    /// frame was read.
    ///
    /// Frames can change while they are read (a frame navigating, attaching or
    /// detaching, a frame session finishing its setup). A document read across
    /// such a change could be filed under the wrong document slot, so a ref
    /// issued for it could act in a later document. `Ok(None)` asks the caller
    /// to read again. On the caller's last attempt (`last`) the read is kept
    /// instead, with only the documents that are still the same document
    /// (same frame, session and loader) in a fresh look at the frame trees;
    /// the index is then marked as missing frames. So a page with a frame that
    /// never stops changing (a rotating ad, a widget reloading itself) can
    /// still be read and used outside that frame.
    pub async fn with_frames(&self, top: Vec<Value>, last: bool, deadline: Instant) -> Res<Option<(Vec<Value>, Vec<FrameInfo>, bool)>> {
        if !top.iter().any(|n| n["role"]["value"] == "Iframe") {
            return Ok(Some((top, Vec::new(), true)));
        }
        let changes_before = self.state.with(|s| s.frames.changes);
        // Kept only on the last attempt, to fall back to.
        let top_only = last.then(|| top.clone());
        let (docs, mut complete) = self.frame_docs(deadline).await?;
        // Each document's owner element and tree.
        let mut out = top;
        let mut pos: HashMap<i64, usize> = HashMap::new();
        for (i, n) in out.iter().enumerate() {
            if let Some(b) = n["backendDOMNodeId"].as_i64() {
                pos.insert(b, i);
            }
        }
        let mut infos = Vec::new();
        // On the last attempt, each document spliced in, kept so the read can
        // be rebuilt without documents that changed: (frame, session, loader),
        // the key of its `<iframe>` node, its slot, nodes and frame record.
        let mut kept: Vec<Kept> = Vec::new();
        // Parents are read before children in `docs` for same-process frames;
        // out-of-process documents may come before the frame holding their
        // `<iframe>`, so documents are placed in rounds until none is left.
        let mut slots: HashMap<(String, Option<String>), u32> = HashMap::new();
        slots.insert((self.state.with(|s| s.main_frame.clone()), None), 0);
        let mut left: Vec<Pending> = docs;
        for _ in 0..=MAX_FRAME_DEPTH {
            if left.is_empty() {
                break;
            }
            let mut rest = Vec::new();
            for d in left {
                // The slot of the document holding this frame's `<iframe>`.
                let parent_slot = match &d.parent {
                    Some(p) => slots.get(&(p.clone(), d.parent_sid.clone())).copied(),
                    None => None,
                };
                let Some(parent_slot) = parent_slot else {
                    rest.push(d);
                    continue;
                };
                let host = d.parent_sid.clone().unwrap_or_else(|| self.sid.clone());
                let owner = match self.page_in(&host, "DOM.getFrameOwner", json!({"frameId": d.frame_id}), deadline).await {
                    Ok(o) => o["backendNodeId"].as_i64(),
                    Err(CdpError::Protocol { .. } | CdpError::Detached) => None,
                    Err(e) => return Err(e.into()),
                };
                let sid = d.sid.clone();
                let slot = self.state.quietly(|s| s.frames.slot_for(&d.frame_id, sid.as_deref(), &d.loader, &d.url));
                slots.insert((d.frame_id.clone(), sid.clone()), slot);
                // An unrendered `<iframe>` is not in the tree: nothing to show.
                let Some(at_key) = owner.map(|o| key(parent_slot, o)) else { continue };
                let Some(&at) = pos.get(&at_key) else { continue };
                let on = sid.clone().unwrap_or_else(|| self.sid.clone());
                // A frame session's own document is its root; same-process
                // frames are named.
                let params = if d.root { json!({}) } else { json!({"frameId": d.frame_id}) };
                let nodes = match self.page_in(&on, "Accessibility.getFullAXTree", params, deadline).await {
                    Ok(r) => r["nodes"].as_array().cloned().unwrap_or_default(),
                    Err(CdpError::Protocol { .. } | CdpError::Detached) => continue,
                    Err(CdpError::TooLarge) => {
                        complete = false;
                        continue;
                    }
                    Err(e) => return Err(e.into()),
                };
                let docno = infos.len() + 1;
                let info = FrameInfo {
                    frame_id: d.frame_id.clone(),
                    slot,
                    url: d.url.clone(),
                    opaque: self.opaque_in(slot, &d.url, &d.origin, deadline).await,
                };
                if last {
                    kept.push(Kept {
                        ident: (d.frame_id.clone(), sid.clone(), d.loader.clone()),
                        at_key,
                        nodes: nodes.clone(),
                        info: info.clone(),
                    });
                }
                infos.push(info);
                splice(&mut out, &mut pos, at, nodes, slot, docno);
            }
            left = rest;
        }
        if !left.is_empty() {
            complete = false;
        }
        if self.state.with(|s| s.frames.changes) == changes_before {
            return Ok(Some((out, infos, complete)));
        }
        let Some(top) = top_only else { return Ok(None) };
        // Last attempt: keep the documents that are still the same document
        // in a fresh look at the frame trees; rebuild without the others (and
        // without frames inside them, whose `<iframe>` went with them).
        let (now, _) = self.frame_docs(deadline).await?;
        let unchanged =
            |(f, sid, l): &(String, Option<String>, String)| now.iter().any(|d| d.frame_id == *f && d.sid == *sid && d.loader == *l);
        if kept.iter().all(|k| unchanged(&k.ident)) {
            return Ok(Some((out, infos, false)));
        }
        let mut out = top;
        let mut pos: HashMap<i64, usize> = HashMap::new();
        for (i, n) in out.iter().enumerate() {
            if let Some(b) = n["backendDOMNodeId"].as_i64() {
                pos.insert(b, i);
            }
        }
        let mut infos = Vec::new();
        for k in kept {
            if !unchanged(&k.ident) {
                continue;
            }
            let Some(&at) = pos.get(&k.at_key) else { continue };
            let docno = infos.len() + 1;
            let slot = k.info.slot;
            infos.push(k.info);
            splice(&mut out, &mut pos, at, k.nodes, slot, docno);
        }
        Ok(Some((out, infos, false)))
    }
}

/// One frame document read on a last attempt (see `with_frames`).
struct Kept {
    ident: (String, Option<String>, String),
    at_key: i64,
    nodes: Vec<Value>,
    info: FrameInfo,
}

/// A frame of the page, as read into an index.
#[derive(Debug, Clone)]
pub struct FrameInfo {
    /// The browser's frame ID; its handle is issued in document order by
    /// `PageIndex::set_frames`, so numbering does not depend on the order
    /// in which out-of-process frames happened to attach.
    pub frame_id: String,
    pub slot: u32,
    pub url: String,
    /// Sandboxed into an opaque origin.
    pub opaque: bool,
}

impl FrameInfo {
    /// The frame's agent-facing origin (no path or query).
    pub fn origin(&self) -> String {
        origin_of(&self.url)
    }
}

/// A frame document found in a frame tree.
#[derive(Debug, Clone)]
struct Pending {
    frame_id: String,
    loader: String,
    url: String,
    origin: String,
    /// Frame holding its `<iframe>`.
    parent: Option<String>,
    /// Session of that parent frame (`None`: the tab's session).
    parent_sid: Option<String>,
    /// Session of this document (`None`: the tab's session).
    sid: Option<String>,
    /// The root document of a frame session.
    root: bool,
}

/// Collect the frame documents of one session's frame tree. `child` is the
/// frame session (`None` for the tab's own tree, whose root is the top
/// document and is skipped); `tab_sid` is the tab's session.
fn collect(t: &Value, child: Option<&Child>, depth: usize, tab_sid: &str, out: &mut Vec<Pending>, complete: &mut bool) {
    let f = &t["frame"];
    let sid = child.map(|c| c.sid.clone());
    let root = depth == 0;
    if !(root && child.is_none()) {
        if out.len() >= MAX_FRAMES || depth > MAX_FRAME_DEPTH {
            *complete = false;
            return;
        }
        // Where the frame's `<iframe>` is: a frame session's root sits in the
        // session that attached it; any other frame in its own session.
        let parent_sid = match child {
            Some(c) if root => Some(c.parent_sid.clone()).filter(|p| p != tab_sid),
            _ => sid.clone(),
        };
        out.push(Pending {
            frame_id: f["id"].as_str().unwrap_or_default().to_string(),
            loader: f["loaderId"].as_str().unwrap_or_default().to_string(),
            url: f["url"].as_str().unwrap_or_default().to_string(),
            origin: f["securityOrigin"].as_str().unwrap_or_default().to_string(),
            parent: f["parentId"].as_str().map(str::to_string),
            parent_sid,
            sid: sid.clone(),
            root: root && child.is_some(),
        });
    }
    if let Some(kids) = t["childFrames"].as_array() {
        for k in kids {
            collect(k, child, depth + 1, tab_sid, out, complete);
        }
    }
}

/// Add one frame document's nodes under its `<iframe>` node at `at`: node IDs
/// are prefixed with the slot (they repeat across documents), backend IDs
/// become node keys, and the document number is recorded for the index.
fn splice(out: &mut Vec<Value>, pos: &mut HashMap<i64, usize>, at: usize, mut nodes: Vec<Value>, slot: u32, docno: usize) {
    let p = |id: &str| format!("{slot}:{id}");
    let mut root_id = None;
    for n in &mut nodes {
        let Some(id) = n["nodeId"].as_str().map(str::to_string) else { continue };
        n["nodeId"] = json!(p(&id));
        if n.get("parentId").is_none_or(Value::is_null) {
            if root_id.is_none() {
                root_id = Some(p(&id));
                n["parentId"] = out[at]["nodeId"].clone();
            }
        } else if let Some(pid) = n["parentId"].as_str().map(str::to_string) {
            n["parentId"] = json!(p(&pid));
        }
        if let Some(kids) = n["childIds"].as_array().cloned() {
            n["childIds"] = json!(kids.iter().filter_map(Value::as_str).map(p).collect::<Vec<_>>());
        }
        if let Some(b) = n["backendDOMNodeId"].as_i64() {
            n["backendDOMNodeId"] = json!(key(slot, b));
        }
        n["schlubDoc"] = json!(docno);
    }
    let Some(root) = root_id else { return };
    // The `<iframe>` node's children become exactly the frame's document.
    let mut kids: Vec<Value> = out[at]["childIds"].as_array().cloned().unwrap_or_default();
    kids.push(json!(root));
    out[at]["childIds"] = json!(kids);
    for n in nodes {
        if let Some(b) = n["backendDOMNodeId"].as_i64() {
            pos.insert(b, out.len());
        }
        out.push(n);
    }
}

/// Set up an out-of-process frame session attached paused (`Target.attachedToTarget`
/// on a tab or frame session): page events, the dispatch guard's listeners
/// and file chooser interception, and auto-attach for frames nested in it,
/// all before its first script; then let it run. The tab's state learns of it
/// once set up ([`Child::ready`]).
pub async fn set_up_child(conn: Connection, state: StateHandle, sid: String, waiting: bool, deadline: Instant) {
    let s = Some(sid.as_str());
    let mut queued = Vec::with_capacity(4);
    let cmds: [(&str, Value); 4] = [
        ("Page.enable", json!({})),
        ("Page.addScriptToEvaluateOnNewDocument", json!({"source": super::act::GUARD_PRE, "worldName": WORLD_NAME})),
        ("Page.setInterceptFileChooserDialog", json!({"enabled": true})),
        // Workers too, so they are released rather than held (see the tab's
        // auto-attach in `session`).
        (
            "Target.setAutoAttach",
            json!({"autoAttach": true, "waitForDebuggerOnStart": true, "flatten": true, "filter": [{"type": "iframe"}, {"type": "worker"}]}),
        ),
    ];
    for (m, p) in cmds {
        match conn.enqueue(m, p, s, deadline).await {
            Ok(q) => queued.push(q),
            Err(_) => break,
        }
    }
    if waiting {
        conn.send_detached("Runtime.runIfWaitingForDebugger", json!({}), s);
    }
    let mut ok = queued.len() == 4;
    for q in queued {
        if q.reply(deadline).await.is_err() {
            ok = false;
        }
    }
    state.update(|st| {
        if let Some(c) = st.frames.children.iter_mut().find(|c| c.sid == sid) {
            c.ready = ok;
        }
        st.frames.changes += 1;
    });
}

/// The URL a frame's site is judged by: its own for a web document, else
/// the origin it inherited (`about:blank` and `about:srcdoc` frames run as
/// their creator). An opaque origin stays non-web and matches no site.
pub(crate) fn site_url(frame: &Value) -> String {
    let url = frame["url"].as_str().unwrap_or_default();
    if url.starts_with("http://") || url.starts_with("https://") {
        return url.to_string();
    }
    match frame["securityOrigin"].as_str() {
        Some(o) if o.starts_with("http://") || o.starts_with("https://") => o.to_string(),
        _ => url.to_string(),
    }
}

/// One event of an out-of-process frame session `sid` of the tab whose state
/// is `state`. Only frame bookkeeping, file choosers and activity reports
/// from Schlub's world in the frame (they count toward the tab's settling and
/// `changed`, as same-process frames do): the frame's dialogs arrive on the
/// tab's session, and its lifecycle is not the tab's.
pub(crate) fn handle_child_event(ev: &Event, state: &StateHandle, sid: &str) {
    match ev.method.as_str() {
        "Page.frameNavigated" => {
            let f = &ev.params["frame"];
            let id = f["id"].as_str().unwrap_or_default().to_string();
            let loader = f["loaderId"].as_str().unwrap_or_default().to_string();
            let url = site_url(f);
            state.update(|s| {
                s.frames.navigated(&id, &loader, &url);
                s.events.push("frame", json!({"change": "navigated"}));
            });
        }
        "Page.frameDetached" => {
            let id = ev.params["frameId"].as_str().unwrap_or_default().to_string();
            state.update(|s| s.frames.detached(&id));
        }
        "Page.fileChooserOpened" => super::session::note_chooser(state, sid, &ev.params),
        "Runtime.bindingCalled" => super::session::note_activity(state, &ev.params),
        "Inspector.detached" | "Inspector.targetCrashed" => state.update(|s| s.frames.child_gone(sid)),
        _ => {}
    }
}

/// Frame bookkeeping for an event of the tab's own session: its same-process
/// frames navigate and detach there.
pub(crate) fn note_top_frame_event(ev: &Event, state: &StateHandle) {
    match ev.method.as_str() {
        "Page.frameNavigated" => {
            let f = &ev.params["frame"];
            if f.get("parentId").is_none_or(Value::is_null) {
                return;
            }
            let id = f["id"].as_str().unwrap_or_default().to_string();
            let loader = f["loaderId"].as_str().unwrap_or_default().to_string();
            let url = site_url(f);
            state.update(|s| {
                s.frames.navigated(&id, &loader, &url);
                s.events.push("frame", json!({"change": "navigated"}));
            });
        }
        "Page.frameDetached" => {
            let id = ev.params["frameId"].as_str().unwrap_or_default().to_string();
            state.update(|s| {
                s.frames.detached(&id);
                s.forget_requests_of(&id);
            });
        }
        "Page.frameAttached" => state.quietly(|s| s.frames.changes += 1),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_round_trip_and_slot_zero_is_plain() {
        assert_eq!(key(0, 1234), 1234);
        let k = key(7, 99);
        assert_eq!((slot_of(k), raw_of(k)), (7, 99));
        assert_eq!(slot_of(1234), 0);
    }

    #[test]
    fn slots_follow_documents_and_are_never_reused() {
        let mut f = Frames::default();
        let a = f.slot_for("F1", None, "L1", "http://a/");
        assert_eq!(f.slot_for("F1", None, "L1", "http://a/"), a);
        // Navigation: new loader, new slot; the old one is gone.
        let b = f.slot_for("F1", None, "L2", "http://a/2");
        assert_ne!(a, b);
        assert!(f.doc(a).is_none());
        // Process swap: same frame and loader, other session.
        let c = f.slot_for("F1", Some("S9"), "L2", "http://a/2");
        assert!(c > b && f.doc(b).is_none());
        f.child_gone("S9");
        assert!(f.doc(c).is_none());
        assert_eq!(f.handle("F1"), "f1");
        assert_eq!(f.handle("F2"), "f2");
        assert_eq!(f.handle("F1"), "f1");
        assert_eq!(f.frame_of_handle("f2"), Some("F2"));
    }

    #[test]
    fn a_refused_frame_navigation_lasts_until_the_frame_commits() {
        let mut f = Frames::default();
        f.nav_refused("F1");
        f.nav_refused("F2");
        assert!(f.refused_pending("F1") && f.refused_pending("F2"));
        // The error page (or any later document) commits.
        f.navigated("F1", "L1", "chrome-error://chromewebdata/");
        assert!(!f.refused_pending("F1"));
        f.detached("F2");
        assert!(!f.refused_pending("F2"));
        f.nav_refused("F3");
        f.top_replaced();
        assert!(!f.refused_pending("F3"));
    }
}

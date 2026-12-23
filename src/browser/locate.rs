//! Strict target resolution in the top document.
//!
//! Every selector form is answered from one [`PageIndex`] (the browser-computed
//! accessibility tree), except `css`, which asks the browser's DOM. A selector
//! must match exactly one element: zero is `not_found`, more than one is
//! `ambiguous` with a bounded list of candidates and their context. There is no
//! fuzzy matching and no retargeting.
//!
//! Refs are checked against their fingerprint (role, name and identity context)
//! in a fresh index every time they are used. A ref whose node changed meaning,
//! moved to another document or was recycled for other data is retired and
//! reported as `stale_ref`.

use serde_json::{Value, json};
use tokio::time::Instant;

use super::index::PageIndex;
use super::refs::{Lookup, Retirement};
use super::session::Session;
use super::{BrowserError, Res};
use crate::cdp::CdpError;
use crate::limits::MAX_CANDIDATES;
use crate::protocol::outcome::ErrorCode;
use crate::protocol::request::{Selector, SelectorKind};

/// A uniquely resolved element.
#[derive(Debug, Clone)]
pub struct Target {
    /// DOM node to act on (for a text match, its element).
    pub backend: i64,
    /// Index position, when the element is in the accessibility tree.
    pub node: Option<usize>,
    pub role: String,
    pub name: String,
    /// Identity context digest of the element.
    pub ctx: u64,
    /// Document generation the element was resolved in.
    pub loader: String,
    /// Ref the agent can use for this element, when it has one.
    pub r#ref: Option<String>,
}

impl Target {
    /// Agent-facing description (page-derived, so tagged untrusted).
    pub fn to_json(&self) -> Value {
        let mut v = json!({"role": self.role, "name": truncate(&self.name, 80), "source": "untrusted_page"});
        if let Some(r) = &self.r#ref {
            v["ref"] = json!(r);
        }
        v
    }
}

/// A fresh index of the current document, with its loader. If the document was
/// replaced while the tree was read, read once more; a second race is reported.
pub async fn fresh_index(session: &Session, deadline: Instant) -> Res<(PageIndex, String)> {
    for _ in 0..2 {
        session.check_alive()?;
        let before = session.current_loader().ok_or_else(|| BrowserError::new(ErrorCode::NotFound, "No page is loaded yet."))?;
        let r = session.page("Accessibility.getFullAXTree", json!({}), deadline).await?;
        let after = session.current_loader();
        if after.as_deref() != Some(before.as_str()) {
            continue;
        }
        let nodes = r["nodes"].as_array().map(Vec::as_slice).unwrap_or(&[]);
        let idx = PageIndex::from_ax(nodes).ok_or_else(|| BrowserError::internal("empty accessibility tree"))?;
        return Ok((idx, before));
    }
    Err(BrowserError::new(
        ErrorCode::NotActionable,
        "The page kept loading new documents while it was being read. Try again when it has settled.",
    ))
}

/// What a ref points at now (see [`Session::ref_state`]).
#[derive(Debug, Clone)]
pub enum RefState {
    Live(Target),
    /// Its element was removed or its document replaced.
    Gone,
    /// The node now has another role, name or identity context (re-rendered or
    /// recycled for other data).
    Changed,
    /// Retired earlier because it changed meaning or was evicted (a ref
    /// retired because its element left the page reads as `Gone` instead).
    Retired,
    /// Never issued in this session.
    Unknown,
}

/// How a selector matched in an index.
#[derive(Debug, Clone, Copy)]
pub enum Hit {
    /// In the accessibility tree at this index position.
    Node(usize),
    /// A DOM node outside the tree (e.g. not rendered), by backend ID.
    Dom(i64),
}

impl Session {
    pub(super) fn describe(sel: &Selector) -> String {
        let base = match &sel.kind {
            SelectorKind::Ref(r) => format!("ref {r}"),
            SelectorKind::Role { role, name: Some(n), .. } => format!("{role} named {n:?}"),
            SelectorKind::Role { role, name: None, .. } => role.to_string(),
            SelectorKind::Label(l) => format!("element labeled {l:?}"),
            SelectorKind::Text(t) => format!("element with text {t:?}"),
            SelectorKind::Css(c) => format!("element matching css {c:?}"),
        };
        let base = match &sel.kind {
            SelectorKind::Role { has_text: Some(h), .. } => format!("{base} containing {h:?}"),
            _ => base,
        };
        match &sel.within {
            Some(w) => format!("{base} inside the {}", Self::describe(w)),
            None => base,
        }
    }

    /// Every element a non-ref selector matches in `idx`, in document order.
    /// `within` is applied (and must itself match exactly one element).
    pub async fn matches(&self, idx: &PageIndex, loader: &str, sel: &Selector, deadline: Instant) -> Res<Vec<Hit>> {
        let scope = match &sel.within {
            None => None,
            Some(w) => match self.resolve_in(idx, loader, w, deadline).await? {
                t if t.node.is_some() => t.node,
                _ => {
                    return Err(BrowserError::new(
                        ErrorCode::NotFound,
                        format!("The {} is not rendered, so nothing can be found inside it.", Self::describe(w)),
                    ));
                }
            },
        };
        self.matches_in(idx, sel, scope, deadline).await
    }

    /// Matches of a selector's own form inside the subtree of index node `scope`
    /// (the whole document when `None`), ignoring the selector's `within`.
    pub async fn matches_in(&self, idx: &PageIndex, sel: &Selector, scope: Option<usize>, deadline: Instant) -> Res<Vec<Hit>> {
        let inside = |i: usize| scope.is_none_or(|s| idx.within(i, s) && i != s);
        let nodes = &idx.nodes;
        let hits: Vec<Hit> = match &sel.kind {
            SelectorKind::Ref(_) => unreachable!("refs are resolved by resolve_in"),
            SelectorKind::Role { role, name, has_text } => (0..idx.len())
                .filter(|&i| {
                    let n = &nodes[i];
                    !n.ignored
                        && n.backend.is_some()
                        && n.role == *role
                        && name.as_ref().is_none_or(|w| n.name == *w)
                        && has_text.as_ref().is_none_or(|h| n.text.contains(h.as_str()))
                        && inside(i)
                })
                .map(Hit::Node)
                .collect(),
            SelectorKind::Label(l) => (0..idx.len())
                .filter(|&i| {
                    let n = &nodes[i];
                    !n.ignored && n.backend.is_some() && n.label_named && n.name == *l && inside(i)
                })
                .map(Hit::Node)
                .collect(),
            SelectorKind::Text(t) => {
                // The deepest nodes whose text equals `t`, mapped to their element.
                let all: Vec<usize> = (0..idx.len()).filter(|&i| !nodes[i].ignored && nodes[i].text == *t && inside(i)).collect();
                let mut out: Vec<usize> = Vec::new();
                for (k, &i) in all.iter().enumerate() {
                    let has_deeper = all[k + 1..].iter().any(|&j| idx.within(j, i));
                    if !has_deeper {
                        let e = idx.element_for(i);
                        if !out.contains(&e) && nodes[e].backend.is_some() {
                            out.push(e);
                        }
                    }
                }
                out.into_iter().map(Hit::Node).collect()
            }
            SelectorKind::Css(css) => self.css_matches(idx, css, scope, deadline).await?,
        };
        Ok(hits)
    }

    /// CSS matches via the browser's DOM (`DOM.querySelectorAll`), which page
    /// scripts cannot redefine. Does not pierce shadow roots.
    async fn css_matches(&self, idx: &PageIndex, css: &str, scope: Option<usize>, deadline: Instant) -> Res<Vec<Hit>> {
        let doc = self.page("DOM.getDocument", json!({"depth": 0}), deadline).await?;
        let mut root = doc["root"]["nodeId"].as_i64().ok_or_else(|| BrowserError::internal("no document node"))?;
        if let Some(s) = scope {
            let b = idx.nodes[s].backend.ok_or_else(|| BrowserError::internal("scope without a DOM node"))?;
            let pushed = self.page("DOM.pushNodesByBackendIdsToFrontend", json!({"backendNodeIds": [b]}), deadline).await?;
            root = pushed["nodeIds"][0].as_i64().filter(|n| *n > 0).ok_or_else(|| BrowserError::internal("scope node unavailable"))?;
        }
        let found = match self.page("DOM.querySelectorAll", json!({"nodeId": root, "selector": css}), deadline).await {
            Ok(v) => v,
            Err(CdpError::Protocol { .. }) => {
                return Err(BrowserError::new(ErrorCode::InvalidRequest, "The `css` selector is not valid CSS.").phase("resolve"));
            }
            Err(e) => return Err(e.into()),
        };
        let ids: Vec<i64> = found["nodeIds"].as_array().map(|a| a.iter().filter_map(Value::as_i64).collect()).unwrap_or_default();
        let mut hits = Vec::new();
        // One past the cap, so callers can tell a capped result from one that
        // fits exactly (`extract_fresh` reports `capped`); they keep at most
        // the cap.
        for id in ids.into_iter().take(crate::limits::MAX_EXTRACT_MATCHES + 1) {
            let d = self.page("DOM.describeNode", json!({"nodeId": id}), deadline).await?;
            let Some(b) = d["node"]["backendNodeId"].as_i64() else { continue };
            hits.push(match idx.by_backend(b) {
                Some(i) => Hit::Node(i),
                None => Hit::Dom(b),
            });
        }
        Ok(hits)
    }

    /// Resolve a selector to exactly one element, reading a fresh index.
    pub async fn resolve(&self, sel: &Selector, deadline: Instant) -> Res<(Target, PageIndex)> {
        let (idx, loader) = fresh_index(self, deadline).await?;
        let t = self.resolve_in(&idx, &loader, sel, deadline).await?;
        Ok((t, idx))
    }

    /// Resolve a selector to exactly one element in a given index.
    pub async fn resolve_in(&self, idx: &PageIndex, loader: &str, sel: &Selector, deadline: Instant) -> Res<Target> {
        if let SelectorKind::Ref(r) = &sel.kind {
            return self.resolve_ref(idx, loader, r, deadline).await;
        }
        let hits = Box::pin(self.matches(idx, loader, sel, deadline)).await?;
        match hits.len() {
            0 => Err(BrowserError::new(ErrorCode::NotFound, format!("No {} was found on the page.", Self::describe(sel)))),
            1 => Ok(self.target_for(idx, loader, hits[0])),
            n => {
                let candidates = hits.iter().take(MAX_CANDIDATES).map(|h| self.candidate(idx, loader, *h)).collect();
                let mut e = BrowserError::new(
                    ErrorCode::Ambiguous,
                    format!(
                        "{n} elements match {}. Choose one by ref, or narrow the target with `within` or `hasText`.",
                        Self::describe(sel)
                    ),
                );
                e.candidates = candidates;
                Err(e)
            }
        }
    }

    /// A target for a hit, issuing or reusing its ref.
    pub fn target_for(&self, idx: &PageIndex, loader: &str, hit: Hit) -> Target {
        match hit {
            Hit::Node(i) => {
                let n = &idx.nodes[i];
                let own = n.backend.expect("matches only yield nodes with a DOM node");
                let ctx = idx.context(i);
                let r = self.refs.lock().expect("refs poisoned").alias(loader, own, &n.role, &n.name, ctx);
                Target {
                    backend: dom_backend(idx, i).unwrap_or(own),
                    node: Some(i),
                    role: n.role.clone(),
                    name: n.name.clone(),
                    ctx,
                    loader: loader.to_string(),
                    r#ref: Some(r),
                }
            }
            // Not in the accessibility tree (not rendered): no fingerprint, no ref.
            Hit::Dom(b) => {
                Target { backend: b, node: None, role: String::new(), name: String::new(), ctx: 0, loader: loader.to_string(), r#ref: None }
            }
        }
    }

    pub(super) fn candidate(&self, idx: &PageIndex, loader: &str, hit: Hit) -> Value {
        let t = self.target_for(idx, loader, hit);
        let mut v = t.to_json();
        if let Some(i) = t.node
            && let Some(c) = idx.place(i, 80)
        {
            v["context"] = json!(c);
        }
        v
    }

    async fn resolve_ref(&self, idx: &PageIndex, loader: &str, r: &str, deadline: Instant) -> Res<Target> {
        match self.ref_state(idx, loader, r, deadline).await? {
            RefState::Live(t) => Ok(t),
            RefState::Unknown => Err(BrowserError::new(ErrorCode::NotFound, format!("Ref {r} was never issued in this session."))),
            RefState::Gone | RefState::Changed | RefState::Retired => Err(stale(r)),
        }
    }

    /// What a ref points at now. Retires the ref when its element is gone or
    /// changed meaning; a retired ref never comes back.
    pub async fn ref_state(&self, idx: &PageIndex, loader: &str, r: &str, deadline: Instant) -> Res<RefState> {
        let entry = match self.refs.lock().expect("refs poisoned").lookup(r) {
            Lookup::Live(e) => e.clone(),
            // A ref retired because its element left the page stays gone, so a
            // condition on it keeps reading "absent" on every later check
            // instead of turning undecidable after the first one.
            Lookup::Retired(Retirement::Gone) => return Ok(RefState::Gone),
            Lookup::Retired(Retirement::Other) => return Ok(RefState::Retired),
            Lookup::Unknown => return Ok(RefState::Unknown),
        };
        let retire = |state: RefState| {
            let why = if matches!(state, RefState::Gone) { Retirement::Gone } else { Retirement::Other };
            self.refs.lock().expect("refs poisoned").retire(r, why);
            Ok(state)
        };
        if entry.loader != loader {
            // Its document was replaced: the element no longer exists.
            return retire(RefState::Gone);
        }
        let live = |node: Option<usize>| {
            RefState::Live(Target {
                backend: node.and_then(|i| dom_backend(idx, i)).unwrap_or(entry.backend),
                node,
                role: entry.role.clone(),
                name: entry.name.clone(),
                ctx: entry.ctx,
                loader: loader.to_string(),
                r#ref: Some(r.to_string()),
            })
        };
        match idx.by_backend(entry.backend) {
            Some(i) => {
                let n = &idx.nodes[i];
                if n.role != entry.role || n.name != entry.name || idx.context(i) != entry.ctx {
                    return retire(RefState::Changed);
                }
                Ok(live((!n.ignored).then_some(i)))
            }
            // Not in the tree: either detached (gone) or attached but not rendered
            // (hidden). Only the DOM can tell which.
            None if self.in_top_document(entry.backend, deadline).await? => Ok(live(None)),
            None => retire(RefState::Gone),
        }
    }

    /// Evaluate `function` with `this` bound to the element, in our isolated world.
    /// Returns `Ok(None)` when the node can no longer be resolved (removed or GC'd).
    pub async fn call_on(&self, backend: i64, function: &str, args: Vec<Value>, deadline: Instant) -> Res<Option<Value>> {
        let ctx = self.world(deadline).await?;
        let obj = match self
            .page("DOM.resolveNode", json!({"backendNodeId": backend, "executionContextId": ctx, "objectGroup": "schlub"}), deadline)
            .await
        {
            Ok(v) => v,
            Err(CdpError::Protocol { .. }) => return Ok(None),
            Err(e) => return Err(e.into()),
        };
        let Some(object_id) = obj["object"]["objectId"].as_str() else { return Ok(None) };
        let r = self
            .page(
                "Runtime.callFunctionOn",
                json!({"functionDeclaration": function, "objectId": object_id, "arguments": args, "returnByValue": true, "awaitPromise": true}),
                deadline,
            )
            .await;
        match r {
            Ok(v) if v.get("exceptionDetails").is_some() => Err(BrowserError::internal("an internal page helper failed")),
            Ok(v) => Ok(Some(v["result"]["value"].clone())),
            Err(CdpError::Protocol { .. }) => Ok(None),
            Err(e) => Err(e.into()),
        }
    }

    /// Is this node attached to the current top-level document (including inside
    /// open or closed shadow trees)?
    pub async fn in_top_document(&self, backend: i64, deadline: Instant) -> Res<bool> {
        let v = self
            .call_on(
                backend,
                "function() { if (!this.isConnected) return false; let r = this.getRootNode(); while (r && r.host) r = r.host.getRootNode(); return r === document; }",
                vec![],
                deadline,
            )
            .await?;
        Ok(v == Some(Value::Bool(true)))
    }

    /// Content quads of an element in viewport CSS pixels; empty if not rendered.
    pub async fn quads(&self, backend: i64, deadline: Instant) -> Res<Vec<[f64; 8]>> {
        match self.page("DOM.getContentQuads", json!({"backendNodeId": backend}), deadline).await {
            Ok(v) => Ok(v["quads"]
                .as_array()
                .map(|qs| {
                    qs.iter()
                        .filter_map(|q| {
                            let a: Vec<f64> = q.as_array()?.iter().filter_map(Value::as_f64).collect();
                            <[f64; 8]>::try_from(a).ok()
                        })
                        .collect()
                })
                .unwrap_or_default()),
            // "Could not compute content quads": not rendered (display:none etc.).
            Err(CdpError::Protocol { .. }) => Ok(Vec::new()),
            Err(e) => Err(e.into()),
        }
    }

    /// Does the element have a rendered box with area?
    pub async fn is_visible(&self, backend: i64, deadline: Instant) -> Res<bool> {
        Ok(self.quads(backend, deadline).await?.iter().any(|q| quad_area(q) > 0.0))
    }
}

fn stale(r: &str) -> BrowserError {
    BrowserError::new(
        ErrorCode::StaleRef,
        format!("Ref {r} no longer points at the element it was issued for (the page changed). Observe again."),
    )
}

/// The DOM node to act on for index node `i`. A text record's identity is its
/// text node, but input, geometry and page helpers need an element: its
/// nearest element ancestor (the element the text renders in).
fn dom_backend(idx: &PageIndex, i: usize) -> Option<i64> {
    idx.nodes[idx.element_for(i)].backend
}

pub fn truncate(s: &str, max: usize) -> String {
    if s.len() <= max {
        return s.to_string();
    }
    let mut end = max;
    while !s.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}…", &s[..end])
}

/// Area of a quad (shoelace formula), in CSS px².
pub fn quad_area(q: &[f64; 8]) -> f64 {
    let mut a = 0.0;
    for i in 0..4 {
        let (x1, y1) = (q[2 * i], q[2 * i + 1]);
        let (x2, y2) = (q[(2 * i + 2) % 8], q[(2 * i + 3) % 8]);
        a += x1 * y2 - x2 * y1;
    }
    (a / 2.0).abs()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quad_area_and_truncation() {
        assert_eq!(quad_area(&[0.0, 0.0, 10.0, 0.0, 10.0, 5.0, 0.0, 5.0]), 50.0);
        assert_eq!(quad_area(&[1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0]), 0.0);
        assert_eq!(truncate("héllo", 2), "h…");
        assert_eq!(truncate("abc", 5), "abc");
    }
}

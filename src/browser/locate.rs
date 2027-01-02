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

use std::time::Duration;

use serde_json::{Value, json};
use tokio::time::Instant;

use super::index::{Held, PageIndex, Subtree};
use super::refs::{ANY_PLACE, Lookup, Retirement};
use super::session::Session;
use super::{BrowserError, Res};
use crate::cdp::CdpError;
use crate::limits::MAX_CANDIDATES;
use crate::protocol::outcome::ErrorCode;
use crate::protocol::request::{Selector, SelectorKind};

/// A ref whose part was lost between the lookup and the read.
const STALE_PART_REF: &str = "This ref no longer points at the element it was issued for (the page changed). Observe again.";

/// A uniquely resolved element.
#[derive(Debug, Clone)]
pub struct Target {
    /// DOM node to act on (for a text match, its element).
    pub backend: i64,
    /// Index position, when the element is in the accessibility tree.
    pub node: Option<usize>,
    pub role: String,
    pub name: String,
    /// The name to write, where `name` holds a withheld value
    /// ([`super::refs::RefEntry::said`]).
    pub said: Option<String>,
    /// Identity context digest of the element.
    pub ctx: u64,
    /// Document generation the element was resolved in.
    pub loader: String,
    /// Ref the agent can use for this element, when it has one.
    pub r#ref: Option<String>,
    /// Frame handle when the element is inside a frame (S4b).
    pub frame: Option<String>,
    /// Ref of the part of the page the element was found in, when only that
    /// part was read (a page too large to read whole) and the part is larger
    /// than the element: the scope to observe to check an action's result
    /// there (pre-S6, `Session::check_read`).
    pub part: Option<String>,
}

impl Target {
    /// Agent-facing description (page-derived, so tagged untrusted).
    pub fn to_json(&self) -> Value {
        let mut v =
            json!({"role": self.role, "name": truncate(self.said.as_deref().unwrap_or(&self.name), 80), "source": "untrusted_page"});
        if let Some(r) = &self.r#ref {
            v["ref"] = json!(r);
        }
        if let Some(f) = &self.frame {
            v["frame"] = json!(f);
        }
        v
    }
}

/// Reads [`fresh_index`] makes before reporting a page that keeps replacing
/// its document. Frames that keep changing never fail the read: the last
/// attempt keeps what it can (`frames::Session::with_frames`).
const FRESH_ATTEMPTS: u32 = 3;

/// A fresh index of the current document, with its loader. If the document was
/// replaced while the tree was read, read again (up to [`FRESH_ATTEMPTS`]
/// reads); a page that keeps replacing it is reported.
///
/// A document whose tree is too large for one protocol message (about 5,000
/// table rows on the S4a `huge` fixture; see `evidence/s4a`), or larger than
/// [`super::index::MAX_INDEX_NODES`] nodes (an index cut there could hide a
/// second match), is refused with `budget_exceeded` and advice to read part
/// of it ([`Session::page_too_large`]). The refusal is remembered for that
/// document, so later whole-page reads fail at once instead of making the
/// browser serialize tens of megabytes again, until the page has shrunk to
/// under three quarters of its element count at the refusal.
/// Operations that can be confined to one part of the page use
/// [`Session::index_for`] or [`Session::scope_index`] instead.
pub async fn fresh_index(session: &Session, deadline: Instant) -> Res<(PageIndex, String)> {
    for attempt in 0..FRESH_ATTEMPTS {
        // Frames that changed during a read are usually still loading: give
        // them a moment before reading again (bounded by the deadline).
        if attempt > 0 {
            let pause = Duration::from_millis(40 * u64::from(attempt));
            tokio::time::sleep_until((Instant::now() + pause).min(deadline)).await;
        }
        let last = attempt + 1 == FRESH_ATTEMPTS;
        session.check_alive()?;
        let before = session.current_loader().ok_or_else(|| BrowserError::new(ErrorCode::NotFound, "No page is loaded yet."))?;
        let refused_at = session.state.with(|s| match &s.too_large {
            Some((l, n)) if *l == before => Some(*n),
            _ => None,
        });
        if let Some(n) = refused_at {
            // One cheap count decides whether the page could fit again. When
            // it cannot be read, the refusal stands (it only ever refuses).
            match session.element_count(deadline).await {
                Some(now) if now.saturating_mul(4) < n.saturating_mul(3) => session.state.quietly(|s| s.too_large = None),
                _ => return Err(session.page_too_large(deadline).await),
            }
        }
        let mut r = match session.page("Accessibility.getFullAXTree", json!({}), deadline).await {
            Ok(r) => r,
            Err(CdpError::TooLarge) => {
                if session.current_loader().as_deref() != Some(before.as_str()) {
                    continue;
                }
                return Err(session.refuse_whole(before, deadline).await);
            }
            Err(e) => return Err(e.into()),
        };
        let after = session.current_loader();
        if after.as_deref() != Some(before.as_str()) {
            continue;
        }
        let nodes = match r["nodes"].take() {
            Value::Array(a) => a,
            _ => Vec::new(),
        };
        // Frame documents, spliced in under their `<iframe>` nodes (S4b). A
        // frame that changed while it was read means reading again.
        let Some((nodes, frames, complete)) = session.with_frames(nodes, last, deadline).await? else { continue };
        if session.current_loader().as_deref() != Some(before.as_str()) {
            continue;
        }
        let mut idx = PageIndex::from_ax(&nodes).ok_or_else(|| BrowserError::internal("empty accessibility tree"))?;
        idx.set_frames(
            &frames,
            complete,
            |id| session.state.quietly(|s| s.frames.handle(id)),
            |id| session.state.with(|s| s.frames.refused_pending(id)),
        );
        // An index cut at MAX_INDEX_NODES could resolve a target as unique when
        // a second match lies past the cut: treat it as too large to read whole.
        if idx.incomplete {
            return Err(session.refuse_whole(before, deadline).await);
        }
        return Ok((idx, before));
    }
    Err(BrowserError::new(
        ErrorCode::NotActionable,
        "The page kept loading new documents while it was being read. Try again when it has settled.",
    ))
}

/// The whole-page refusal's general advice; a caller that knows which part of
/// a request needed the whole page replaces it with something more specific
/// (`act.rs`, an expectation's target).
pub const TOO_LARGE_ADVICE: &str = "This page is too large to read whole. To find something on it, observe with `find` and a text it holds: you get each \
     place with refs. To read one part, observe with a `scope` (a role and name, css, a ref, or a role with `hasText`), \
     then act on the refs it returns, or give a target `within` that part.";

/// Whether an error is the whole-page refusal of [`fresh_index`].
pub fn is_page_too_large(e: &BrowserError) -> bool {
    e.code == ErrorCode::BudgetExceeded && e.detail.as_ref().is_some_and(|d| d["reason"] == "page_too_large")
}

/// Canonical form of a selector that chose a partial read, so a later
/// resolution can tell that its `within` is exactly the part that was read.
pub fn anchor_key(sel: &Selector) -> String {
    format!("{sel:?}")
}

/// Explicitly labelled landmarks and containers, offered as scopes when a page
/// is too large to read whole. Only elements named by `aria-label` (or a
/// heading-free `aria-labelledby`) are listed, because only those names are
/// known to match the accessible name a `scope` is resolved by. Runs in the
/// isolated world; page text, so the caller tags it untrusted.
const SCOPES_FN: &str = r#"(max) => {
  const implicit = { MAIN: 'main', NAV: 'navigation', ASIDE: 'complementary', FORM: 'form', SECTION: 'region', TABLE: 'table', UL: 'list', OL: 'list', DIALOG: 'dialog' };
  const sel = 'main,nav,aside,form,section,table,ul,ol,dialog,[role]';
  const out = [];
  for (const el of document.querySelectorAll(sel)) {
    let name = el.getAttribute('aria-label');
    if (!name && el.hasAttribute('aria-labelledby')) {
      name = el.getAttribute('aria-labelledby').split(/\s+/).map((id) => document.getElementById(id)?.textContent ?? '').join(' ');
    }
    name = (name ?? '').replace(/\s+/g, ' ').trim();
    const role = el.getAttribute('role') || implicit[el.tagName];
    if (!name || !role) continue;
    out.push({ role, name: name.length > 80 ? name.slice(0, 80) : name });
    if (out.length >= max) break;
  }
  return out;
}"#;

/// Most scopes suggested in a page-too-large refusal.
const MAX_SUGGESTED_SCOPES: usize = 8;

/// How long a whole-document count of a scope is reused (see
/// `PageState::scope_cache`). Long enough to cover the repeated resolutions
/// within one call (actionability samples, the pre-dispatch check,
/// verification), short enough that every new call counts again.
pub const SCOPE_CACHE_TTL: std::time::Duration = std::time::Duration::from_secs(2);

impl Session {
    /// Remember that document `loader` is too large to read whole, with its
    /// element count (0 when unreadable: then the refusal lasts for the
    /// document), and build the refusal.
    async fn refuse_whole(&self, loader: String, deadline: Instant) -> BrowserError {
        let n = self.element_count(deadline).await.unwrap_or(0);
        self.state.quietly(|s| s.too_large = Some((loader, n)));
        self.page_too_large(deadline).await
    }

    /// Number of elements in the document (light DOM), or `None` when it
    /// cannot be read. Used only to tell whether a too-large page has shrunk.
    async fn element_count(&self, deadline: Instant) -> Option<u64> {
        let ctx = self.world(deadline).await.ok()?;
        let r = self
            .page(
                "Runtime.evaluate",
                json!({"expression": "document.getElementsByTagName('*').length", "contextId": ctx, "returnByValue": true}),
                deadline,
            )
            .await
            .ok()?;
        r["result"]["value"].as_u64()
    }

    /// The refusal for a whole-page read of a page too large to read at once:
    /// `budget_exceeded` (next `narrow_request`) with `detail.reason:
    /// page_too_large` and up to eight labelled parts of the page to scope to.
    pub async fn page_too_large(&self, deadline: Instant) -> BrowserError {
        let mut scopes = Vec::new();
        if let Ok(ctx) = self.world(deadline).await {
            let expr = format!("({SCOPES_FN})({MAX_SUGGESTED_SCOPES})");
            if let Ok(r) =
                self.page("Runtime.evaluate", json!({"expression": expr, "contextId": ctx, "returnByValue": true}), deadline).await
                && let Some(list) = r["result"]["value"].as_array()
            {
                for s in list.iter().take(MAX_SUGGESTED_SCOPES) {
                    if let (Some(role), Some(name)) = (s["role"].as_str(), s["name"].as_str()) {
                        scopes.push(json!({"role": truncate(role, 40), "name": truncate(name, 80), "source": "untrusted_page"}));
                    }
                }
            }
        }
        BrowserError::new(ErrorCode::BudgetExceeded, TOO_LARGE_ADVICE)
            .detail(json!({"reason": "page_too_large", "limitBytes": crate::limits::MAX_CDP_MESSAGE, "scopes": scopes}))
    }

    /// An index in which `sel` can be resolved. Normally the whole page. On a
    /// page too large to read whole: the subtree a ref was issued in, or the
    /// subtree of the target's `within`, which must be exactly one element
    /// counted over the whole document, or (pre-S6) the target's own subtree
    /// when the target itself can be counted that way (a role and exact name,
    /// css, `hasText` or `text`, see [`Session::countable`]). Any other
    /// semantic target with no `within` is refused there: being the only match
    /// in part of a page says nothing about the rest.
    pub async fn index_for(&self, sel: &Selector, deadline: Instant) -> Res<(PageIndex, String)> {
        // A ref issued in a part (`find`, a scoped observe or candidates on a
        // page read in parts) is always resolved in that part, at any page
        // size: its identity (the context digest) was taken there, and a
        // whole-page read gives the same element another context (headings
        // and item text outside the part), so it read as changed (benchmark
        // T1, d446b1c: stale_ref on refs from `find` on a small page).
        if let SelectorKind::Ref(r) = &sel.kind
            && self.ref_root(r).is_some()
        {
            return self.ref_subtree(r, BrowserError::new(ErrorCode::StaleRef, STALE_PART_REF), deadline).await;
        }
        if let Some(w) = &sel.within
            && self.rooted_ref(w)
        {
            return self.scope_index_partial(w, deadline).await;
        }
        // `--experiment scoped-reads`: read the part directly even when the
        // whole page would fit (docs/s4a.md#experiments).
        if self.experiments.scoped_reads {
            if let SelectorKind::Ref(r) = &sel.kind
                && self.ref_root(r).is_some()
            {
                let e = self.page_too_large(deadline).await;
                return self.ref_subtree(r, e, deadline).await;
            }
            if let Some(w) = &sel.within
                && self.countable(w)
            {
                return self.scope_index_partial(w, deadline).await;
            }
        }
        match fresh_index(self, deadline).await {
            Err(e) if is_page_too_large(&e) => {
                if let SelectorKind::Ref(r) = &sel.kind {
                    return self.ref_subtree(r, e, deadline).await;
                }
                match &sel.within {
                    Some(w) => self.scope_index_partial(w, deadline).await,
                    // The target itself counted over the whole document, then
                    // read on its own: the only way a unique answer is proven
                    // without the whole tree.
                    None if self.countable(sel) => self.scope_index_partial(sel, deadline).await,
                    None => Err(e),
                }
            }
            other => other,
        }
    }

    /// An index for an observation scope: the whole page, or on a page too
    /// large to read whole, the scope's own subtree.
    pub async fn scope_index(&self, sel: &Selector, deadline: Instant) -> Res<(PageIndex, String)> {
        // A ref issued in a part is read in that part (see `index_for`).
        if (self.experiments.scoped_reads && self.countable(sel)) || self.rooted_ref(sel) {
            return self.scope_index_partial(sel, deadline).await;
        }
        // Likewise a scope inside such a ref (`{hasText, within: {ref}}`):
        // resolving that ref in a whole-page read gives it another identity
        // context and retires it (S13: the found view of a scroll-to on T1's
        // list, whose container ref came from `find`, retired the container
        // and answered stale_ref on every seed). `index_for` has the same rule.
        if let Some(w) = &sel.within
            && self.rooted_ref(w)
        {
            return self.scope_index_partial(w, deadline).await;
        }
        match fresh_index(self, deadline).await {
            Err(e) if is_page_too_large(&e) => match &sel.within {
                // As in `index_for`: the container is the part to read.
                Some(w) if !matches!(sel.kind, SelectorKind::Ref(_)) => self.scope_index_partial(w, deadline).await,
                _ => self.scope_index_partial(sel, deadline).await,
            },
            other => other,
        }
    }

    async fn scope_index_partial(&self, sel: &Selector, deadline: Instant) -> Res<(PageIndex, String)> {
        if let SelectorKind::Ref(r) = &sel.kind {
            let e = self.page_too_large(deadline).await;
            return self.ref_subtree(r, e, deadline).await;
        }
        let root = self.one_in_document(sel, deadline).await?;
        self.subtree_index(root, anchor_key(sel), deadline).await
    }

    /// Whether a scope can be read on its own: a role with an exact name,
    /// css, a role with `hasText`, or `text` (all counted over the whole top
    /// document, the last two by the text search in `find.rs`), or a ref that
    /// came from such a read. Anything else needs the whole page to resolve.
    pub fn countable(&self, sel: &Selector) -> bool {
        match (&sel.kind, &sel.within) {
            (SelectorKind::Ref(r), _) => self.ref_root(r).is_some(),
            (_, Some(_)) => false,
            _ if sel.frame.is_some() => false,
            (SelectorKind::Role { name: Some(_), .. } | SelectorKind::Css(_), None) => true,
            (SelectorKind::Role { has_text: Some(_), .. } | SelectorKind::Text(_), None) => true,
            _ => false,
        }
    }

    /// A ref issued in a part of the page (it has a root).
    pub fn rooted_ref(&self, sel: &Selector) -> bool {
        matches!(&sel.kind, SelectorKind::Ref(r) if self.ref_root(r).is_some())
    }

    /// The part a live ref was issued in, if it came from a partial read.
    pub fn ref_root(&self, r: &str) -> Option<i64> {
        match self.refs.lock().expect("refs poisoned").lookup(r) {
            Lookup::Live(e) => e.root,
            _ => None,
        }
    }

    /// The subtree a ref was issued in. A ref from a whole-page read has no
    /// part to return to, so the page-too-large refusal stands.
    async fn ref_subtree(&self, r: &str, refusal: BrowserError, deadline: Instant) -> Res<(PageIndex, String)> {
        let root = match self.refs.lock().expect("refs poisoned").lookup(r) {
            Lookup::Live(e) => e.root,
            _ => None,
        };
        match root {
            Some(b) => self.subtree_index(b, "ref".into(), deadline).await,
            None => Err(refusal),
        }
    }

    /// The one element a scope selector names, counted over the whole document
    /// without reading its tree: `Accessibility.queryAXTree` for a role and
    /// name, `DOM.querySelectorAll` for css. Other forms need the whole tree.
    async fn one_in_document(&self, sel: &Selector, deadline: Instant) -> Res<i64> {
        // Counting over the whole document costs about 30 ms per 1,000 rows on
        // the huge fixture, and one call can resolve the same scope many times
        // (actionability samples, the pre-dispatch check, verification). Reuse
        // the answer only while the document and its DOM activity total are
        // unchanged and for at most SCOPE_CACHE_TTL: the activity counter
        // cannot see every change (a shadow root attached after the watcher's
        // scan, a closed shadow root), so each new call counts again.
        let loader = self.current_loader().unwrap_or_default();
        let key = anchor_key(sel);
        let total = self.activity_total(deadline).await?;
        if let Some(t) = total
            && let Some(b) = self.state.with(|s| match &s.scope_cache {
                Some((l, k, at, b, when)) if *l == loader && *k == key && *at == t && when.elapsed() < SCOPE_CACHE_TTL => Some(*b),
                _ => None,
            })
        {
            return Ok(b);
        }
        let (found, cut) = self.count_in_document(sel, MAX_CANDIDATES + 1, deadline).await?;
        // A text search cut short with fewer than two confirmed matches
        // proves nothing about uniqueness.
        if cut && found.len() < 2 {
            let needle = match &sel.kind {
                SelectorKind::Role { has_text: Some(h), .. } | SelectorKind::Text(h) => h.as_str(),
                _ => "",
            };
            return Err(BrowserError::new(
                ErrorCode::BudgetExceeded,
                format!(
                    "Too many places on this page contain {needle:?} to tell whether the {} is unique. Use a longer text, or give the target `within` a part.",
                    Self::describe(sel)
                ),
            )
            .detail(json!({"reason": "text_too_common"})));
        }
        match found.len() {
            0 => Err(BrowserError::new(ErrorCode::NotFound, format!("No {} was found on the page.", Self::describe(sel)))),
            1 => {
                if let Some(t) = total {
                    self.state.quietly(|s| s.scope_cache = Some((loader, key, t, found[0], Instant::now())));
                }
                Ok(found[0])
            }
            n => {
                // Css and text forms stop counting past the candidate list.
                let count = if n > MAX_CANDIDATES && !matches!(sel.kind, SelectorKind::Role { has_text: None, .. }) {
                    format!("More than {MAX_CANDIDATES}")
                } else {
                    n.to_string()
                };
                let mut e = BrowserError::new(
                    ErrorCode::Ambiguous,
                    format!(
                        "{count} elements match {}. Choose one by ref from the candidates, or narrow it with `hasText` or `within` a part.",
                        Self::describe(sel)
                    ),
                );
                // Each candidate read on its own, in its row or list item, so
                // its ref works on this page and says where it is (pre-S6).
                e.candidates = self.document_candidates(&found[..n.min(MAX_CANDIDATES)], deadline).await;
                Err(e)
            }
        }
    }

    /// [`Session::one_in_document`] for other modules (the find view's scope).
    pub(super) async fn one_in_document_pub(&self, sel: &Selector, deadline: Instant) -> Res<i64> {
        self.one_in_document(sel, deadline).await
    }

    /// The elements of the whole document that `sel` names (a countable form
    /// with no `within`), at most `limit`, and whether more may exist.
    pub(super) async fn document_matches(&self, sel: &Selector, limit: usize, deadline: Instant) -> Res<(Vec<i64>, bool)> {
        self.count_in_document(sel, limit, deadline).await
    }

    /// How many elements `sel` (a countable form with no `within`) names in
    /// the whole document, at most `limit`, and whether the count stopped
    /// there. A css count needs no per-node lookups: `querySelectorAll`
    /// already gives every match, so it is exact.
    pub(super) async fn document_count(&self, sel: &Selector, limit: usize, deadline: Instant) -> Res<(u64, bool)> {
        if let (SelectorKind::Css(css), None) = (&sel.kind, &sel.within) {
            let doc = self.page("DOM.getDocument", json!({"depth": 0}), deadline).await?;
            let root = doc["root"]["nodeId"].as_i64().ok_or_else(|| BrowserError::internal("no document node"))?;
            let r = match self.page("DOM.querySelectorAll", json!({"nodeId": root, "selector": css}), deadline).await {
                Ok(v) => v,
                Err(CdpError::Protocol { .. }) => {
                    return Err(BrowserError::new(ErrorCode::InvalidRequest, "The `css` selector is not valid CSS.").phase("resolve"));
                }
                Err(e) => return Err(e.into()),
            };
            return Ok((r["nodeIds"].as_array().map_or(0, Vec::len) as u64, false));
        }
        let (found, cut) = self.count_in_document(sel, limit, deadline).await?;
        Ok((found.len() as u64, cut))
    }

    /// Every element `sel` names in the whole document, at most `limit`, and
    /// whether the list was cut there (or, for a text search, may be
    /// incomplete).
    async fn count_in_document(&self, sel: &Selector, limit: usize, deadline: Instant) -> Res<(Vec<i64>, bool)> {
        let doc = self.page("DOM.getDocument", json!({"depth": 0}), deadline).await?;
        let doc_backend = doc["root"]["backendNodeId"].as_i64().ok_or_else(|| BrowserError::internal("no document node"))?;
        let found: Vec<i64> = match (&sel.kind, &sel.within) {
            // Text forms (pre-S6): found by the whole-document text search and
            // confirmed part by part with the index's own rules (`find.rs`).
            // Two confirmed matches settle ambiguity; fewer than two from a
            // search that was cut short settle nothing.
            (SelectorKind::Role { has_text: Some(_), .. }, None) | (SelectorKind::Text(_), None) => {
                return self.text_selector_matches(sel, limit, deadline).await;
            }
            (SelectorKind::Role { role, name: Some(name), has_text: None }, None) => {
                // Query by role alone and compare names here, normalized exactly
                // as a whole-page index normalizes them (`index_name`). Chrome's
                // own `accessibleName` filter is exact on the raw name, which can
                // keep a leading or trailing space or an NBSP, so it could miss a
                // duplicate that a whole-page read would see (S4a review F5).
                // When even the role's elements are too many to list, refuse.
                // Chrome may name the role differently (a `<summary>` is its
                // `DisclosureTriangle`, which Schlub reports as a button), so
                // each of its names is asked for. The matches of a second name
                // follow those of the first: the count, which decides
                // uniqueness, is exact; only candidate order is per name.
                let wanted = super::index::index_name(name);
                let mut found = Vec::new();
                for chrome in super::index::chrome_roles(role) {
                    let r = self
                        .page("Accessibility.queryAXTree", json!({"backendNodeId": doc_backend, "role": chrome}), deadline)
                        .await
                        .map_err(|e| match e {
                            CdpError::TooLarge => BrowserError::new(
                                ErrorCode::BudgetExceeded,
                                format!(
                                    "There are too many elements with role {role} on this page to tell whether {} is unique. Name a part with another role (a region, form, table or list) or by css.",
                                    Self::describe(sel)
                                ),
                            )
                            .detail(json!({"reason": "page_too_large"})),
                            e => e.into(),
                        })?;
                    let nodes = r["nodes"].as_array().cloned().unwrap_or_default();
                    found.extend(
                        nodes
                            .iter()
                            .filter(|n| n["ignored"] != true)
                            .filter(|n| super::index::index_name(n["name"]["value"].as_str().unwrap_or_default()) == wanted)
                            .filter_map(|n| n["backendDOMNodeId"].as_i64()),
                    );
                }
                found
            }
            (SelectorKind::Css(css), None) => {
                let root = doc["root"]["nodeId"].as_i64().ok_or_else(|| BrowserError::internal("no document node"))?;
                let r = match self.page("DOM.querySelectorAll", json!({"nodeId": root, "selector": css}), deadline).await {
                    Ok(v) => v,
                    Err(CdpError::Protocol { .. }) => {
                        return Err(BrowserError::new(ErrorCode::InvalidRequest, "The `css` selector is not valid CSS.").phase("resolve"));
                    }
                    Err(e) => return Err(e.into()),
                };
                let ids: Vec<i64> = r["nodeIds"].as_array().map(|a| a.iter().filter_map(Value::as_i64).collect()).unwrap_or_default();
                let mut out = Vec::new();
                let cut = ids.len() > limit;
                for id in ids.into_iter().take(limit) {
                    let d = self.page("DOM.describeNode", json!({"nodeId": id}), deadline).await?;
                    out.extend(d["node"]["backendNodeId"].as_i64());
                }
                return Ok((out, cut));
            }
            _ => {
                return Err(BrowserError::new(
                    ErrorCode::BudgetExceeded,
                    "This page is too large to read whole, so a part of it must be named by a role and exact name, a role with `hasText`, \
                     a `text`, css, or a ref from a scoped observe or a find.",
                )
                .detail(json!({"reason": "page_too_large"})));
            }
        };
        // A role and name: the whole list is already known, so it is never cut
        // (and an ambiguity reports the exact count).
        Ok((found, false))
    }

    /// A partial index: the subtree of DOM node `root` (`Accessibility.queryAXTree`
    /// with no filter returns every node under it) plus its chain of ancestors
    /// (`Accessibility.getPartialAXTree` with relatives), so roles, names and
    /// the identity context of everything inside read the same on every call.
    /// Siblings of the ancestors are left out; the index records which part it
    /// covers ([`PageIndex::subtree`]).
    pub async fn subtree_index(&self, root: i64, anchor: String, deadline: Instant) -> Res<(PageIndex, String)> {
        for _ in 0..2 {
            self.check_alive()?;
            let before = self.current_loader().ok_or_else(|| BrowserError::new(ErrorCode::NotFound, "No page is loaded yet."))?;
            let sub = match self.page("Accessibility.queryAXTree", json!({"backendNodeId": root}), deadline).await {
                Ok(v) => v,
                Err(CdpError::TooLarge) => {
                    return Err(BrowserError::new(
                        ErrorCode::BudgetExceeded,
                        "The part of the page you chose is itself too large to read. Choose a smaller part (a section, a form, one row).",
                    )
                    .detail(json!({"reason": "scope_too_large"})));
                }
                Err(CdpError::Protocol { .. }) => {
                    return Err(BrowserError::new(ErrorCode::NotFound, "The chosen part of the page is no longer there. Observe again."));
                }
                Err(e) => return Err(e.into()),
            };
            let rel = match self
                .page("Accessibility.getPartialAXTree", json!({"backendNodeId": root, "fetchRelatives": true}), deadline)
                .await
            {
                Ok(v) => v,
                Err(CdpError::Protocol { .. }) => {
                    return Err(BrowserError::new(ErrorCode::NotFound, "The chosen part of the page is no longer there. Observe again."));
                }
                Err(e) => return Err(e.into()),
            };
            if self.current_loader().as_deref() != Some(before.as_str()) {
                continue;
            }
            let mut nodes: Vec<Value> = sub["nodes"].as_array().cloned().unwrap_or_default();
            let Some(top) = nodes.iter().find(|n| n["backendDOMNodeId"].as_i64() == Some(root)).cloned() else {
                return Err(BrowserError::new(
                    ErrorCode::NotFound,
                    "The chosen part of the page is not rendered, so there is nothing to read in it.",
                ));
            };
            // The ancestor chain, from the root's parent up to the document.
            let related: Vec<Value> = rel["nodes"].as_array().cloned().unwrap_or_default();
            let by_id: std::collections::HashMap<&str, &Value> = related.iter().filter_map(|n| Some((n["nodeId"].as_str()?, n))).collect();
            let mut parent = top["parentId"].as_str().map(str::to_string);
            let mut chain = Vec::new();
            while let Some(p) = parent.take() {
                let Some(n) = by_id.get(p.as_str()) else { break };
                chain.push((*n).clone());
                parent = n["parentId"].as_str().map(str::to_string);
                if chain.len() > 256 {
                    break;
                }
            }
            nodes.extend(chain);
            let mut idx = PageIndex::from_ax(&nodes).ok_or_else(|| BrowserError::internal("empty accessibility tree"))?;
            // A part cut at MAX_INDEX_NODES could hide a second match inside it.
            if idx.incomplete {
                return Err(BrowserError::new(
                    ErrorCode::BudgetExceeded,
                    "The part of the page you chose is itself too large to read. Choose a smaller part (a section, a form, one row).",
                )
                .detail(json!({"reason": "scope_too_large"})));
            }
            let Some(pos) = idx.by_backend(root) else {
                return Err(BrowserError::new(ErrorCode::NotFound, "The chosen part of the page is not in its accessibility tree."));
            };
            idx.subtree = Some(Subtree { root: pos, backend: root, anchor });
            return Ok((idx, before));
        }
        Err(BrowserError::new(
            ErrorCode::NotActionable,
            "The page kept loading new documents while it was being read. Try again when it has settled.",
        ))
    }
}

/// The refusal for a search outside the part of a too-large page that was read.
fn not_in_part(sel: &Selector) -> BrowserError {
    BrowserError::new(
        ErrorCode::BudgetExceeded,
        format!(
            "This page is too large to read whole, so the {} can only be looked for inside one part of it. Give the target `within` a part (a role and name, css or a ref), or use a ref from a scoped observe.",
            Session::describe(sel)
        ),
    )
    .detail(json!({"reason": "page_too_large"}))
}

/// Elements a missing target may have meant ([`Session::near_matches`]).
#[derive(Debug, Clone, Default)]
pub(super) struct Similar {
    /// They are for the target's `within`, which itself matched nothing.
    pub container: bool,
    pub found: Vec<Value>,
}

/// A `not_found` refusal with similar elements as its candidates (none leaves
/// it as it is). `detail.similar` tells them from the candidates of an
/// ambiguous target, every one of which did match.
pub(super) fn with_similar(mut e: BrowserError, Similar { container, found: similar }: Similar) -> BrowserError {
    if similar.is_empty() {
        return e;
    }
    e.message = format!(
        "{} Names match exactly; `candidates` lists {} None was used: take one's ref only if it is the element you mean.",
        e.message,
        match (container, similar.len()) {
            // The `within` is what matched nothing: these are places to look
            // in, not things to act on.
            (true, 1) => "1 place its `within` may have meant.".to_string(),
            (true, n) => format!("{n} places its `within` may have meant."),
            (false, 1) => "1 similar element, which differs in name, kind or text.".to_string(),
            (false, n) => format!("{n} similar elements, which differ in name, kind or text."),
        },
    );
    let mut detail = e.detail.take().filter(Value::is_object).unwrap_or_else(|| json!({}));
    detail["similar"] = json!(true);
    if container {
        detail["in"] = json!("within");
    }
    e.detail = Some(detail);
    e.candidates = similar;
    e
}

/// Are these candidates from the section below a `within` heading
/// (`Session::under_heading`)?
pub(super) fn is_under_heading(e: &BrowserError) -> bool {
    e.detail.as_ref().is_some_and(|d| d["under"] == "heading")
}

/// Text as compared for similarity: one space between words, lower case.
fn fold(s: &str) -> String {
    crate::protocol::request::normalize_ws(s).to_lowercase()
}

/// Does folded `hay` hold folded `needle` as whole words?
fn holds_words(hay: &str, needle: &str) -> bool {
    let word = |c: Option<char>| c.is_some_and(char::is_alphanumeric);
    !needle.is_empty()
        && hay.match_indices(needle).any(|(at, m)| !word(hay[..at].chars().next_back()) && !word(hay[at + m.len()..].chars().next()))
}

/// The index positions [`Session::near_matches`] offers, best first and in
/// document order within a rank.
fn near_hits(idx: &PageIndex, kind: &SelectorKind, scope: Option<usize>) -> Vec<usize> {
    let doc = scope.map_or(0, |s| idx.nodes[s].doc);
    let inside = |i: usize| {
        let n = &idx.nodes[i];
        !n.ignored && n.backend.is_some() && n.doc == doc && scope.is_none_or(|s| idx.within(i, s) && i != s)
    };
    let operable = |i: usize| super::view::INTERACTIVE.contains(&idx.nodes[i].role.as_str());
    // Rank by name: 0 the same words, 2 as part of one another.
    let by_name = |i: usize, wanted: &str| {
        let name = fold(&idx.nodes[i].name);
        if name == wanted {
            Some(0)
        } else if holds_words(&name, wanted) || holds_words(wanted, &name) {
            Some(2)
        } else {
            None
        }
    };
    let rank: Box<dyn Fn(usize) -> Option<u8> + '_> = match kind {
        SelectorKind::Role { role, name: Some(name), .. } => {
            let wanted = fold(name);
            let role = role.to_string();
            Box::new(move |i| match by_name(i, &wanted) {
                r if idx.nodes[i].role == role => r,
                Some(0) if operable(i) => Some(1),
                _ => None,
            })
        }
        SelectorKind::Role { role, name: None, has_text: Some(text), .. } => {
            let (wanted, role) = (fold(text), role.to_string());
            Box::new(move |i| (idx.nodes[i].role == role && fold(&idx.nodes[i].text).contains(&wanted)).then_some(0))
        }
        SelectorKind::Label(name) => {
            let wanted = fold(name);
            Box::new(move |i| if operable(i) || idx.nodes[i].label_named { by_name(i, &wanted) } else { None })
        }
        SelectorKind::Text(text) => {
            let wanted = fold(text);
            Box::new(move |i| {
                let t = fold(&idx.nodes[i].text);
                if t == wanted { Some(0) } else { holds_words(&t, &wanted).then_some(2) }
            })
        }
        SelectorKind::Role { name: None, has_text: None, .. } | SelectorKind::Ref(_) | SelectorKind::Css(_) => return Vec::new(),
    };
    let mut hits: Vec<(u8, usize)> = (0..idx.len()).filter(|&i| inside(i)).filter_map(|i| Some((rank(i)?, i))).collect();
    if matches!(kind, SelectorKind::Text(_)) {
        // Every ancestor holds its descendants' text: keep the deepest. In
        // document order an ancestor's next hit is inside it.
        let deepest: Vec<(u8, usize)> = (0..hits.len())
            .filter(|&k| hits.get(k + 1).is_none_or(|&(_, next)| !idx.within(next, hits[k].1)))
            .map(|k| (hits[k].0, idx.element_for(hits[k].1)))
            .filter(|&(_, i)| idx.nodes[i].backend.is_some())
            .collect();
        hits = deepest;
    }
    hits.sort_by_key(|&(r, _)| r);
    let mut out: Vec<usize> = Vec::new();
    for (_, i) in hits {
        if !out.contains(&i) {
            out.push(i);
        }
        if out.len() == MAX_CANDIDATES {
            break;
        }
    }
    out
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

    /// Could matches of non-ref `sel` be missing from `idx` because a modal
    /// dialog covers the page ([`PageIndex::covered`])? Not when the search
    /// is scoped (`within`) to a container inside an open modal dialog: Chrome
    /// leaves out only what lies outside the dialog, so that scope is read in
    /// full and a count or an absence there decides as usual (PR #17 review:
    /// "both buttons in the dialog" could otherwise never be confirmed while
    /// the dialog is open). Without a `within`, or with one that does not
    /// resolve inside a modal dialog, the answer stays yes while covered.
    ///
    /// A `css` target is matched in the DOM (`css_matches`), which a modal
    /// dialog hides nothing from: its matches are complete wherever its scope
    /// resolves (PR #17 review: `{"css": "dialog[open] button"}` with `max`
    /// could otherwise never be confirmed). Only its `within`, resolved in the
    /// accessibility tree, can be missing behind the dialog.
    ///
    /// Only the target's own document counts: a modal dialog in a frame
    /// hides nothing in the top document (PR #17 review).
    pub async fn behind_modal(&self, idx: &PageIndex, loader: &str, sel: &Selector, deadline: Instant) -> bool {
        if !idx.covers_frame(sel.frame.as_deref()) {
            return false;
        }
        let css = matches!(sel.kind, SelectorKind::Css(_));
        let Some(w) = sel.within.as_deref() else { return !css };
        // The scope `matches` would search: the part read for this `within`,
        // or the `within` resolved in the target's document.
        let scope = match &idx.subtree {
            Some(sub) if anchor_key(w) == sub.anchor => Some(sub.root),
            _ => {
                let mut w = w.clone();
                w.frame = sel.frame.clone();
                Box::pin(self.resolve_in(idx, loader, &w, deadline)).await.ok().and_then(|t| t.node)
            }
        };
        match scope {
            // A scope that cannot be resolved may be behind the dialog.
            None => true,
            Some(_) if css => false,
            Some(s) => !idx.modal_roots.iter().any(|&r| idx.within(s, r)),
        }
    }

    /// Every element a non-ref selector matches in `idx`, in document order.
    /// `within` is applied (and must itself match exactly one element).
    pub async fn matches(&self, idx: &PageIndex, loader: &str, sel: &Selector, deadline: Instant) -> Res<Vec<Hit>> {
        // A partial index (a page too large to read whole) may only be searched
        // inside the part that was read: the `within` that chose it. Anything
        // else would infer uniqueness from partial data.
        if let Some(sub) = &idx.subtree {
            return match &sel.within {
                Some(w) if anchor_key(w) == sub.anchor => self.matches_in(idx, sel, Some(sub.root), deadline).await,
                Some(w) if w.is_ref() => {
                    let t = Box::pin(self.resolve_in(idx, loader, w, deadline)).await?;
                    match t.node {
                        Some(i) if idx.within(i, sub.root) => self.matches_in(idx, sel, Some(i), deadline).await,
                        _ => Err(not_in_part(w)),
                    }
                }
                Some(w) => Err(not_in_part(w)),
                // The part was read for this very target, after it was counted
                // over the whole document (`index_for`): its root is the match.
                None if anchor_key(sel) == sub.anchor => {
                    let root = sub.root;
                    let hits = self.matches_in(idx, sel, None, deadline).await?;
                    Ok(hits.into_iter().filter(|h| matches!(h, Hit::Node(i) if idx.within(*i, root))).collect())
                }
                None => Err(not_in_part(sel)),
            };
        }
        // The one document a semantic target searches: the frame it names,
        // or the top document. Its `within` is in the same document.
        let frame_root = match &sel.frame {
            None => None,
            Some(h) => Some(self.frame_root(idx, h)?),
        };
        let within = sel.within.as_deref().map(|w| {
            let mut w = w.clone();
            w.frame = sel.frame.clone();
            w
        });
        let scope = match &within {
            None => frame_root,
            Some(w) => match Box::pin(self.resolve_in(idx, loader, w, deadline)).await? {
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

    /// Index position of the root of the frame with handle `h`.
    fn frame_root(&self, idx: &PageIndex, h: &str) -> Res<usize> {
        // A handle this tab never issued is a different mistake from a frame
        // that is not on the page now.
        self.frame_id_of(h)?;
        match idx.frames.iter().find(|f| f.handle == h) {
            Some(f) => Ok(f.root),
            None if idx.missing_frames => Err(BrowserError::new(
                ErrorCode::NotActionable,
                format!(
                    "Frame {h} could not be read (the page has more frames than can be read at once, or the frame kept loading new documents). Observe again."
                ),
            )
            .phase("resolve")),
            None => {
                Err(BrowserError::new(ErrorCode::NotFound, format!("Frame {h} is not shown on the page now. Observe again."))
                    .phase("resolve"))
            }
        }
    }

    /// Matches of a selector's own form inside the subtree of index node `scope`
    /// (the whole top document when `None`), ignoring the selector's `within`.
    /// Only the document `scope` is in is searched: never the inside of a
    /// frame below it (S4b, `frames`).
    pub async fn matches_in(&self, idx: &PageIndex, sel: &Selector, scope: Option<usize>, deadline: Instant) -> Res<Vec<Hit>> {
        let doc = scope.map_or(0, |s| idx.nodes[s].doc);
        let inside = |i: usize| idx.nodes[i].doc == doc && scope.is_none_or(|s| idx.within(i, s) && i != s);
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
        if scope.is_some_and(|s| idx.nodes[s].doc != 0) {
            return Err(BrowserError::new(
                ErrorCode::Unsupported,
                "A `css` target searches the top document only. Inside a frame use a role, label, text or ref.",
            )
            .phase("resolve"));
        }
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
        // The whole page, or the part the selector is confined to (`index_for`):
        // a ref from a part, and on a huge page any countable selector, so
        // check, select and scroll resolve like click and fill (pre-S6).
        let (idx, loader) = self.index_for(sel, deadline).await?;
        let t = match self.resolve_in(&idx, &loader, sel, deadline).await {
            Err(e) if e.code == ErrorCode::NotFound && e.candidates.is_empty() && !sel.is_ref() => {
                let similar = self.near_matches(&idx, &loader, sel, deadline).await;
                return Err(with_similar(e, similar));
            }
            other => other?,
        };
        Ok((t, idx))
    }

    /// Resolve a selector to exactly one element in a given index.
    pub async fn resolve_in(&self, idx: &PageIndex, loader: &str, sel: &Selector, deadline: Instant) -> Res<Target> {
        if let SelectorKind::Ref(r) = &sel.kind {
            return self.resolve_ref(idx, loader, r, deadline).await;
        }
        let hits = Box::pin(self.matches(idx, loader, sel, deadline)).await?;
        match hits.len() {
            0 => Err(self.not_found(idx, loader, sel, deadline).await),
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

    /// The answer for a target with no match. A top-document target that
    /// matches only inside frames is not resolved there (nothing resolves
    /// into a frame implicitly), but the matches are offered with their
    /// frames, so the agent can choose one by ref or name its frame.
    async fn not_found(&self, idx: &PageIndex, loader: &str, sel: &Selector, deadline: Instant) -> BrowserError {
        let plain = BrowserError::new(ErrorCode::NotFound, format!("No {} was found on the page.", Self::describe(sel)));
        if let Some(e) = self.under_heading(idx, loader, sel, deadline).await {
            return e;
        }
        if sel.frame.is_some() || sel.within.is_some() || idx.frames.is_empty() || idx.subtree.is_some() {
            return plain;
        }
        let mut found = Vec::new();
        let mut frames: Vec<String> = Vec::new();
        for f in &idx.frames {
            let Ok(hits) = self.matches_in(idx, sel, Some(f.root), deadline).await else { continue };
            if !hits.is_empty() && !frames.contains(&f.handle) {
                frames.push(f.handle.clone());
            }
            found.extend(hits);
        }
        if found.is_empty() {
            return plain;
        }
        let mut e = BrowserError::new(
            ErrorCode::NotFound,
            format!(
                "No {} is in the page itself; {} {} inside frames ({}). Choose one by ref, or name its frame with `frame`.",
                Self::describe(sel),
                found.len(),
                if found.len() == 1 { "is" } else { "are" },
                frames.join(", ")
            ),
        );
        e.candidates = found.iter().take(MAX_CANDIDATES).map(|h| self.candidate(idx, loader, *h)).collect();
        e
    }

    /// A target sought `within` a heading, which holds only its own text, is
    /// answered with the matches in the section that heading names, as
    /// candidates with refs. Views place controls by their section heading
    /// (`in: "Gamma"`), and agents read that as containment: the S13 runs saw
    /// 71 `not_found` answers for a button inside a heading, most followed by
    /// a give-up or another guess. The refusal is unchanged (`not_found`,
    /// nothing sent) and nothing is resolved for the caller: it chooses a ref.
    /// `detail.under` marks them ([`is_under_heading`]): an action waits for
    /// the heading's own match as for any missing target.
    async fn under_heading(&self, idx: &PageIndex, loader: &str, sel: &Selector, deadline: Instant) -> Option<BrowserError> {
        let w = sel.within.as_deref()?;
        // A heading narrowed by `hasText` names one of several: not handled here.
        let SelectorKind::Role { role, name: Some(heading), has_text: None, .. } = &w.kind else { return None };
        if role != "heading" || w.within.is_some() || sel.frame.is_some() || idx.subtree.is_some() {
            return None;
        }
        let bare = Selector { kind: sel.kind.clone(), within: None, frame: None };
        let hits = self.matches_in(idx, &bare, None, deadline).await.ok()?;
        let wanted = crate::protocol::request::normalize_ws(heading);
        let under: Vec<Hit> = hits
            .into_iter()
            .filter(|h| matches!(h, Hit::Node(i) if idx.section(*i).is_some_and(|s| idx.nodes[s].role == "heading" && idx.nodes[s].name == wanted)))
            .collect();
        if under.is_empty() {
            return None;
        }
        let what = Self::describe(&bare);
        let mut e = BrowserError::new(
            ErrorCode::NotFound,
            format!(
                "No {} was found: a heading does not contain the section below it. {} {what} {} in the section under the heading named {heading:?}. Choose one by its ref from `candidates`, or give `within` the row, card or region around it.",
                Self::describe(sel),
                under.len(),
                if under.len() == 1 { "is" } else { "are" },
            ),
        );
        e.candidates = under.iter().take(MAX_CANDIDATES).map(|h| self.candidate(idx, loader, *h)).collect();
        e.detail = Some(json!({"under": "heading"}));
        Some(e)
    }

    /// Elements a missing target may have meant, at most [`MAX_CANDIDATES`],
    /// each with its ref. Names match exactly (docs/interface.md), so "Save"
    /// does not find "Save supplier", and before this the refusal did not
    /// mention it (architecture review of S13, near misses). Nothing is
    /// resolved for the caller: these are offered, never used.
    ///
    /// In order: the same words in another letter case or spacing; the same
    /// name on a control of another role (a link that looks like a button);
    /// a name that holds the one asked for, or is held by it, as whole words.
    /// Nothing looser: a near spelling could offer "order 2" for "order 3".
    /// Searched where the target was sought (its `within` and frame, or the
    /// part that was read). When the `within` itself matches nothing, the
    /// similar elements are for that.
    pub(super) async fn near_matches(&self, idx: &PageIndex, loader: &str, sel: &Selector, deadline: Instant) -> Similar {
        let mut sel = sel;
        let mut container = false;
        let mut scope = None;
        if let Some(w) = sel.within.as_deref() {
            let mut in_frame = w.clone();
            in_frame.frame = sel.frame.clone();
            match &idx.subtree {
                Some(sub) if anchor_key(w) == sub.anchor => scope = Some(sub.root),
                // A part that was read says nothing about a container outside it.
                Some(_) => return Similar::default(),
                None => match Box::pin(self.resolve_in(idx, loader, &in_frame, deadline)).await {
                    Ok(t) if t.node.is_some() => scope = t.node,
                    Err(e) if e.code == ErrorCode::NotFound && !w.is_ref() && w.within.is_none() => {
                        sel = w;
                        container = true;
                    }
                    _ => return Similar::default(),
                },
            }
        } else if idx.subtree.is_some() {
            return Similar::default();
        }
        if scope.is_none()
            && let Some(f) = &sel.frame
        {
            match self.frame_root(idx, f) {
                Ok(r) => scope = Some(r),
                Err(_) => return Similar::default(),
            }
        }
        let hits = near_hits(idx, &sel.kind, scope);
        Similar { container, found: hits.into_iter().map(|i| self.candidate(idx, loader, Hit::Node(i))).collect() }
    }

    /// A target for a hit, issuing or reusing its ref.
    pub fn target_for(&self, idx: &PageIndex, loader: &str, hit: Hit) -> Target {
        match hit {
            Hit::Node(i) => {
                let n = &idx.nodes[i];
                let own = n.backend.expect("matches only yield nodes with a DOM node");
                let ctx = idx.context(i);
                let root = idx.subtree.as_ref().map(|s| s.backend);
                let mut refs = self.refs.lock().expect("refs poisoned");
                let r = refs.alias(loader, own, &n.role, &n.name, ctx, root);
                // A page view may have found a withheld value in its name.
                let said = if let Lookup::Live(e) = refs.lookup(&r) { e.said.clone() } else { None };
                // A part that is the target itself (a button read on its own,
                // with no row or item around it) cannot show an action's result,
                // so it is no `check` (benchmark: L4 s10 re-clicked after
                // reading only the button it had clicked).
                let part = idx.subtree.as_ref().filter(|s| s.root != i).and_then(|s| {
                    let p = &idx.nodes[s.root];
                    p.backend.map(|b| refs.alias(loader, b, &p.role, &p.name, idx.context(s.root), Some(s.backend)))
                });
                drop(refs);
                Target {
                    part,
                    backend: dom_backend(idx, i).unwrap_or(own),
                    node: Some(i),
                    role: n.role.clone(),
                    name: n.name.clone(),
                    said,
                    ctx,
                    loader: loader.to_string(),
                    r#ref: Some(r),
                    frame: idx.frame_of(i).map(|f| f.handle.clone()),
                }
            }
            // Not in the accessibility tree (not rendered): no fingerprint, no ref.
            Hit::Dom(b) => Target {
                part: None,
                backend: b,
                node: None,
                role: String::new(),
                name: String::new(),
                said: None,
                ctx: 0,
                loader: loader.to_string(),
                r#ref: None,
                frame: None,
            },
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
        // Told by more than its name: does its line still say the same?
        let reworded = async || match entry.text {
            Some(then) if !then.named => self.still_says(idx, entry.backend, then, deadline).await.map(|same| !same),
            _ => Ok(false),
        };
        if entry.loader != loader {
            // Its document was replaced: the element no longer exists.
            return retire(RefState::Gone);
        }
        let live = |node: Option<usize>| {
            RefState::Live(Target {
                part: idx.subtree.as_ref().filter(|s| node != Some(s.root)).and_then(|s| {
                    let p = &idx.nodes[s.root];
                    let b = p.backend?;
                    Some(self.refs.lock().expect("refs poisoned").alias(loader, b, &p.role, &p.name, idx.context(s.root), Some(s.backend)))
                }),
                backend: node.and_then(|i| dom_backend(idx, i)).unwrap_or(entry.backend),
                node,
                role: entry.role.clone(),
                name: entry.name.clone(),
                said: entry.said.clone(),
                ctx: entry.ctx,
                loader: loader.to_string(),
                r#ref: Some(r.to_string()),
                frame: node.and_then(|i| idx.frame_of(i)).map(|f| f.handle.clone()),
            })
        };
        match idx.by_backend(entry.backend) {
            Some(i) => {
                let n = &idx.nodes[i];
                // Behind a modal dialog Chrome blanks the element's role and
                // name. It is still the same element on the page, so the ref
                // stays live (unresolved in the tree, like a hidden element)
                // instead of being retired as changed: it works again once
                // the dialog closes (held-out evaluation, H17).
                if n.ignored && n.held != Held::No && idx.covers(n.doc) {
                    return Ok(live(None));
                }
                if n.role != entry.role
                    || n.name != entry.name
                    || (entry.ctx != ANY_PLACE && idx.context(i) != entry.ctx)
                    || entry.to.is_some_and(|to| super::page::leads_to(n) != Some(to))
                    || reworded().await?
                {
                    return retire(RefState::Changed);
                }
                Ok(live((!n.ignored).then_some(i)))
            }
            // Not in the tree: either detached (gone) or attached but not rendered
            // (hidden). Only the DOM can tell which.
            None if self.in_top_document(entry.backend, deadline).await? => {
                if reworded().await? {
                    retire(RefState::Changed)
                } else {
                    Ok(live(None))
                }
            }
            None => retire(RefState::Gone),
        }
    }

    /// Evaluate `function` with `this` bound to the element, in our isolated
    /// world of the element's document (the top document or its frame's).
    /// Returns `Ok(None)` when the node can no longer be resolved (removed or
    /// GC'd, or its frame document is gone).
    pub async fn call_on(&self, backend: i64, function: &str, args: Vec<Value>, deadline: Instant) -> Res<Option<Value>> {
        let Some(route) = self.route(backend) else { return Ok(None) };
        let ctx = match self.world_in(route.slot, deadline).await {
            Ok(c) => c,
            Err(_) if self.route(backend).is_none() => return Ok(None),
            Err(e) => return Err(e),
        };
        let obj = match self
            .page_in(
                &route.sid,
                "DOM.resolveNode",
                json!({"backendNodeId": route.raw, "executionContextId": ctx, "objectGroup": "schlub"}),
                deadline,
            )
            .await
        {
            Ok(v) => v,
            Err(CdpError::Protocol { .. }) => return Ok(None),
            Err(e) => return Err(e.into()),
        };
        let Some(object_id) = obj["object"]["objectId"].as_str() else { return Ok(None) };
        let r = self
            .page_in(
                &route.sid,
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

    /// Is this node attached to its document (including inside open or closed
    /// shadow trees)? For a node in a frame, that is the frame's current
    /// document, and the frame document must still be the one the node was
    /// found in (its slot is live, `frames`).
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

    /// Content quads of an element in top viewport CSS pixels; empty if not
    /// rendered (or its frame document is gone). The tab's session already
    /// places same-process frame content; an out-of-process frame's quads are
    /// mapped through its `<iframe>` boxes (`frames`).
    pub async fn quads(&self, backend: i64, deadline: Instant) -> Res<Vec<[f64; 8]>> {
        let Some(route) = self.route(backend) else { return Ok(Vec::new()) };
        let quads: Vec<[f64; 8]> =
            match self.page_in(&route.sid, "DOM.getContentQuads", json!({"backendNodeId": route.raw}), deadline).await {
                Ok(v) => v["quads"]
                    .as_array()
                    .map(|qs| {
                        qs.iter()
                            .filter_map(|q| {
                                let a: Vec<f64> = q.as_array()?.iter().filter_map(Value::as_f64).collect();
                                <[f64; 8]>::try_from(a).ok()
                            })
                            .collect()
                    })
                    .unwrap_or_default(),
                // "Could not compute content quads": not rendered (display:none etc.).
                Err(CdpError::Protocol { .. }) => return Ok(Vec::new()),
                Err(e) => return Err(e.into()),
            };
        if !route.remote || quads.is_empty() {
            return Ok(quads);
        }
        let ((ox, oy), k) = self.frame_transform(&route.sid, deadline).await?;
        Ok(quads
            .into_iter()
            .map(|q| {
                let mut m = q;
                for p in 0..4 {
                    m[2 * p] = ox + q[2 * p] * k;
                    m[2 * p + 1] = oy + q[2 * p + 1] * k;
                }
                m
            })
            .collect())
    }

    /// Does the element have a rendered box with area?
    pub async fn is_visible(&self, backend: i64, deadline: Instant) -> Res<bool> {
        Ok(self.quads(backend, deadline).await?.iter().any(|q| quad_area(q) > 0.0))
    }
}

pub(super) fn stale(r: &str) -> BrowserError {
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

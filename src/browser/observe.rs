//! Bounded observations of the top-level document.
//!
//! * `semantic`: actionable controls plus the context that explains them
//!   (headings, messages, dialogs, named images) in document order, each with a
//!   ref. Input *values* are never included (they may be sensitive); states are.
//! * `structure`: the same plus landmarks, lists, tables and other containers,
//!   each with its nesting `depth`, so an agent can see which row a button is in.
//! * `text`: visible rendered text (`innerText`) of the page or of one element.
//! * `delta`: only what changed since an earlier revision of a record view.
//! * `page` (S13b, `--experiment page-view`): the whole page as lines of text in
//!   reading order, with a ref on everything that can be operated (`page.rs`).
//! * `find` (pre-S6): the places that hold a text, each as its row or item
//!   with refs, found by a whole-document text search (`find.rs`), so it works
//!   on pages too large to read whole.
//!
//! Every record view is stored as a revision (`r<n>`, see `view.rs`). A view too
//! large for one answer returns its first page plus a `cursor`; later pages come
//! from the same frozen revision. A delta is exact: applying it to its base
//! reproduces the new revision. Bases that cannot give an exact delta (unknown,
//! evicted, from a replaced document, too large to store, or whose scope element
//! is gone) are refused with `stale_view`, never approximated.
//!
//! Everything returned is page-derived and tagged `source: "untrusted_page"`.

use serde_json::{Map, Value, json};
use tokio::time::Instant;

use super::find::{MAX_COUNTED, MAX_FIND_PANELS, MAX_FIND_SHOWN, search_key};
use super::frames::slot_of;
use super::index::PageIndex;
use super::locate::{Hit, RefState, Target, anchor_key, fresh_index, is_page_too_large, truncate};
use super::session::Session;
use super::told::Told;
use super::view::{self, PageMarks, Scrollers, Snapshot, StoredPage, Unusable, ViewKind, ViewSpec};
use super::{BrowserError, Res, drawn, page};
use crate::cdp::CdpError;
use crate::policy::redact_url;
use crate::protocol::outcome::ErrorCode;
use crate::protocol::request::{ObserveArgs, Selector, SelectorKind, View};

/// Longest title included.
const MAX_TITLE: usize = 200;
/// Records shown per find match (its controls and context).
const MAX_FIND_RECORDS: usize = 8;
/// Longest text shown per find match (bytes).
const MAX_SNIPPET: usize = 200;

/// At most `max` bytes of `text` around the first place it holds `key` (a
/// [`search_key`]), on character boundaries, marked with "…" where cut.
fn snippet(text: &str, key: &str, max: usize) -> String {
    if text.len() <= max {
        return text.to_string();
    }
    // Byte offset in `text` of the first character of the match: walk the
    // characters, comparing their folded, whitespace-free form with the key.
    let chars: Vec<(usize, char)> = text.char_indices().collect();
    let mut at = 0;
    'outer: for s in 0..chars.len() {
        if chars[s].1.is_whitespace() {
            continue;
        }
        let mut k = String::new();
        for &(_, c) in &chars[s..] {
            if c.is_whitespace() {
                continue;
            }
            k.extend(c.to_lowercase());
            if k.len() >= key.len() {
                if k.starts_with(key) {
                    at = chars[s].0;
                    break 'outer;
                }
                break;
            }
            if !key.starts_with(&k) {
                break;
            }
        }
    }
    let mut start = at.saturating_sub(max / 3);
    while !text.is_char_boundary(start) {
        start -= 1;
    }
    let body = cut_utf8(&text[start..], max);
    let mut out = String::new();
    if start > 0 {
        out.push('…');
    }
    out.push_str(body);
    if start + body.len() < text.len() {
        out.push('…');
    }
    out
}

impl Session {
    pub async fn observe(&self, a: &ObserveArgs, deadline: Instant) -> Res<Value> {
        self.observe_as(a, false, deadline).await
    }

    /// An observe Schlub makes on its own, for an answer (`data.found` of a
    /// scroll-to-find). Its revision is stored as implicit
    /// ([`super::view::Snapshot::implicit`]): usable as a base when named,
    /// never the default one.
    pub(super) async fn observe_implicit(&self, a: &ObserveArgs, deadline: Instant) -> Res<Value> {
        self.observe_as(a, true, deadline).await
    }

    async fn observe_as(&self, a: &ObserveArgs, implicit: bool, deadline: Instant) -> Res<Value> {
        self.check_alive()?;
        match (a.view, a.cursor) {
            (View::Find, _) => {
                let needle = a.find.as_deref().expect("validated: find has text");
                self.observe_find(needle, a.scope.as_ref(), a.max_bytes, a.max_nodes, deadline).await
            }
            (View::Text, _) => self.observe_text(a.scope.as_ref(), a.max_bytes, deadline).await,
            (View::Delta, _) => {
                let since = a.since.expect("validated: delta has since");
                self.observe_delta(since, a.max_bytes, a.max_nodes, deadline).await
            }
            (_, Some((rev, offset))) => self.observe_page(rev, offset, a, a.max_nodes),
            (View::Page, None) => self.observe_whole(a, deadline).await,
            (View::Semantic | View::Structure, None) => {
                let kind = if a.view == View::Structure { ViewKind::Structure } else { ViewKind::Semantic };
                // With a scope, a page too large to read whole is read only in
                // that part (S4a scale); without one it is refused with advice.
                let (idx, loader) = match &a.scope {
                    Some(sel) => self.scope_index(sel, deadline).await?,
                    None => fresh_index(self, deadline).await?,
                };
                let (scope_ref, scope) = match &a.scope {
                    None => (None, None),
                    Some(sel) => {
                        let (r, i) = self.scope_node(&idx, &loader, sel, deadline).await?;
                        (Some(r), Some(i))
                    }
                };
                let spec = ViewSpec { kind, include_text: a.include_text, scope: scope_ref, depth: a.depth };
                let marks = self.page_marks(deadline).await?;
                let mut snap = self.store_view(&idx, &loader, &spec, scope, &marks, implicit);
                if self.experiments.page_view && !implicit {
                    // Say what this view leaves out by design (S13b, R2).
                    let what = self.left_out(&idx, &spec, scope, &marks, deadline).await?;
                    self.views.lock().expect("views poisoned").note_left_out(snap.rev, what.clone());
                    snap.left_out = what;
                }
                let mut out = self.record_page(&snap, 0, a.max_bytes, a.max_nodes)?;
                out.insert("title".into(), json!(truncate(idx.title(), MAX_TITLE)));
                Ok(Value::Object(out))
            }
        }
    }

    /// Resolve an observation scope: exactly one rendered element. Returns its
    /// ref (stored in the view spec) and index position.
    async fn scope_node(&self, idx: &PageIndex, loader: &str, sel: &Selector, deadline: Instant) -> Res<(String, usize)> {
        // A partial read chosen by this very scope: its root is the scope.
        if let Some(sub) = &idx.subtree
            && sub.anchor == anchor_key(sel)
        {
            let t = self.target_for(idx, loader, Hit::Node(sub.root));
            if let Some(r) = t.r#ref {
                return Ok((r, sub.root));
            }
        }
        let t = self.resolve_in(idx, loader, sel, deadline).await?;
        match (t.node, t.r#ref) {
            (Some(i), Some(r)) => Ok((r, i)),
            _ => Err(BrowserError::new(ErrorCode::NotFound, "The scope element is not rendered, so there is nothing to show inside it.")),
        }
    }

    /// Build the records of `spec`, store them as a revision and return it.
    fn store_view(
        &self,
        idx: &PageIndex,
        loader: &str,
        spec: &ViewSpec,
        scope: Option<usize>,
        marks: &PageMarks,
        implicit: bool,
    ) -> Snapshot {
        let (records, complete) = {
            let mut refs = self.refs.lock().expect("refs poisoned");
            view::build(idx, spec, scope, loader, marks, &mut refs)
        };
        let mut views = self.views.lock().expect("views poisoned");
        let rev =
            if implicit { views.store_implicit(loader, spec, records, complete) } else { views.store(loader, spec, records, complete) };
        views.get(rev).expect("just stored").clone()
    }

    /// Common header of page-derived answers.
    fn header(&self, view: &str, loader: &str) -> Map<String, Value> {
        let url = self.state.with(|s| s.url.clone());
        let mut m = Map::new();
        m.insert("source".into(), json!("untrusted_page"));
        m.insert("view".into(), json!(view));
        m.insert("url".into(), json!(redact_url(&url)));
        m.insert("document".into(), json!(self.document_handle(loader)));
        m
    }

    /// One page of a stored revision.
    fn record_page(&self, snap: &Snapshot, offset: usize, max_bytes: usize, max_nodes: usize) -> Res<Map<String, Value>> {
        let (nodes, next) = view::page(&snap.records, offset, max_bytes, max_nodes).map_err(|()| {
            BrowserError::new(ErrorCode::BudgetExceeded, "Not even one record fits in maxBytes. Ask for a larger maxBytes.")
        })?;
        let mut out = self.header(snap.spec.kind.as_str(), &snap.loader);
        out.insert("revision".into(), json!(format!("r{}", snap.rev)));
        if let Some(scope) = &snap.spec.scope {
            out.insert("scope".into(), json!(scope));
        }
        let shown = nodes.len();
        out.insert("nodes".into(), Value::Array(nodes));
        // `truncated`/`omitted` keep their S2 meaning: records of this view that
        // are not in this answer. `cursor` fetches the next page of the same revision.
        let omitted = snap.records.len() - offset - shown;
        out.insert("truncated".into(), json!(next.is_some()));
        out.insert("omitted".into(), json!(omitted));
        if let Some(n) = next {
            out.insert("cursor".into(), json!(format!("r{}+{n}", snap.rev)));
        }
        if !snap.complete {
            // The view itself was cut at the stored limit: more exists on the page
            // than any cursor can reach. Narrow it with `scope`.
            out.insert("complete".into(), json!(false));
        }
        if let Some(what) = snap.left_out.as_ref().filter(|_| offset == 0) {
            out.insert("leftOut".into(), what.clone());
        }
        Ok(out)
    }

    /// The page view: the whole page, or one element, as lines with handles
    /// (`page.rs`). On a page whose accessibility tree is too large to read
    /// whole, the lines come without handles and the answer says so.
    async fn observe_whole(&self, a: &ObserveArgs, deadline: Instant) -> Res<Value> {
        const ATTEMPTS: usize = 3;
        for attempt in 1..=ATTEMPTS {
            self.check_alive()?;
            // First the accessibility tree, then what is drawn, then the
            // protected fields. In this order a handle is never newer than
            // the text beside it, and a field is never searched for secrets
            // before its value was read.
            let (idx, loader) = match &a.scope {
                Some(sel) => self.scope_index(sel, deadline).await.map(|(i, l)| (Some(i), l))?,
                None => match fresh_index(self, deadline).await {
                    Ok((i, l)) => (Some(i), l),
                    Err(e) if is_page_too_large(&e) => match self.current_loader() {
                        Some(l) => (None, l),
                        None => return Err(e),
                    },
                    Err(e) => return Err(e),
                },
            };
            let (scope_ref, scope) = match (&a.scope, &idx) {
                (Some(sel), Some(idx)) => {
                    let (r, i) = self.scope_node(idx, &loader, sel, deadline).await?;
                    (Some(r), idx.nodes[i].backend)
                }
                _ => (None, None),
            };
            let (snaps, marks) = self.laid_out(idx.as_ref(), deadline).await?;
            if self.current_loader().as_deref() != Some(loader.as_str()) {
                continue;
            }
            let docs = self.documents(&snaps, idx.as_ref());
            let page = page::build(&page::Sources { docs: &docs, idx: idx.as_ref(), marks: &marks, scope });
            // The page changed between the two readings: read again, unless it
            // keeps changing. Its text is right either way; only handles of
            // elements that came in between are missing.
            if page.unmatched > 0 && attempt < ATTEMPTS {
                continue;
            }
            let unmatched = page.unmatched;
            let undrawn = page.undrawn;
            let title = match &idx {
                Some(i) if i.subtree.is_none() => i.title().to_string(),
                _ => docs.iter().find(|d| d.0 == Some(0)).map(|d| d.1.title.to_string()).unwrap_or_default(),
            };
            let stored = self.views.lock().expect("views poisoned").store_page(&loader, scope_ref, page);
            let mut out = self.page_part(&stored, 0, a, true)?;
            out.insert("title".into(), json!(truncate(&title, MAX_TITLE)));
            if undrawn > 0 {
                // Laid out but not to be seen: text for screen readers only,
                // content clipped away or transparent.
                out.insert("undrawn".into(), json!(undrawn));
            }
            if idx.is_none() {
                out.insert(
                    "note".into(),
                    json!("This page is too large for handles. To act on something, observe with `find` and a text it holds, or with a `scope`: both return handles."),
                );
            } else if unmatched > 0 {
                out.insert(
                    "note".into(),
                    json!("The page kept changing while it was read, so some controls have no handle. Observe again when it has settled."),
                );
            }
            return Ok(Value::Object(out));
        }
        Err(BrowserError::new(
            ErrorCode::NotActionable,
            "The page kept loading new documents while it was being read. Try again when it has settled.",
        ))
    }

    /// What the page view is written from beside the accessibility tree: what is
    /// drawn, with the parts far outside the window that the browser had not laid
    /// out, and after it the protected fields.
    async fn laid_out(&self, idx: Option<&PageIndex>, deadline: Instant) -> Res<(Vec<(String, Value)>, PageMarks)> {
        let mut snaps = self.drawn(idx, false, deadline).await?;
        if drawn::documents(&snaps[0].1).iter().any(|d| (0..d.len()).any(|i| d.unlaid(i))) {
            let ctx = self.world(deadline).await?;
            let expr = format!("({})({})", drawn::LAY_OUT_FN, drawn::MAX_LAID_OUT);
            self.page("Runtime.evaluate", json!({"expression": expr, "contextId": ctx, "returnByValue": true}), deadline).await?;
            snaps = self.drawn(idx, false, deadline).await?;
        }
        let snaps = self.with_scrolls(snaps, idx, deadline).await?;
        Ok((snaps, self.page_marks(deadline).await?))
    }

    /// These snapshots, taken again with how far each box was scrolled if what is
    /// drawn cannot be placed without it ([`drawn::Doc::scrolled_away`]).
    async fn with_scrolls(&self, mut snaps: Vec<(String, Value)>, idx: Option<&PageIndex>, deadline: Instant) -> Res<Vec<(String, Value)>> {
        if !snaps.iter().any(|(_, s)| drawn::documents(s).iter().any(drawn::Doc::scrolled_away)) {
            return Ok(snaps);
        }
        let again = self.drawn(idx, true, deadline).await;
        // It is larger this way, and may not be had though the first one was.
        snaps.iter_mut().for_each(|(_, s)| drawn::without_scrolls(s));
        let mut again = match again {
            Ok(a) => a,
            Err(e) if e.code == ErrorCode::BudgetExceeded => return Ok(snaps),
            Err(e) => return Err(e),
        };
        for (sid, snap) in snaps {
            if !again.iter().any(|(s, _)| *s == sid) {
                again.push((sid, snap));
            }
        }
        Ok(again)
    }

    /// Layout snapshots of the tab and of each out-of-process frame the index
    /// read, the tab's own first, with the session each came from. `scrolls` asks
    /// for how far each box was scrolled too, which takes twice as long.
    async fn drawn(&self, idx: Option<&PageIndex>, scrolls: bool, deadline: Instant) -> Res<Vec<(String, Value)>> {
        let params = || json!({"computedStyles": drawn::asked_for(scrolls), "includePaintOrder": false, "includeDOMRects": scrolls});
        let top = match self.page("DOMSnapshot.captureSnapshot", params(), deadline).await {
            Ok(v) => v,
            Err(CdpError::TooLarge) => return Err(self.page_too_large(deadline).await),
            Err(e) => return Err(e.into()),
        };
        let mut out = vec![(self.sid.clone(), top)];
        let slots: Vec<u32> =
            idx.map(|i| i.frames.iter().filter_map(|f| Some(slot_of(i.nodes[f.root].backend?))).collect()).unwrap_or_default();
        for slot in slots {
            let Some(sid) = self.state.with(|s| s.frames.doc(slot).and_then(|d| d.sid.clone())) else { continue };
            if out.iter().any(|(s, _)| *s == sid) {
                continue;
            }
            match self.page_in(&sid, "DOMSnapshot.captureSnapshot", params(), deadline).await {
                Ok(v) => out.push((sid, v)),
                // Gone, or too large on its own: its place says "not read".
                Err(CdpError::Protocol { .. } | CdpError::Detached | CdpError::TooLarge) => {}
                Err(e) => return Err(e.into()),
            }
        }
        Ok(out)
    }

    /// The documents of these snapshots, each with the slot of the frame
    /// document the index read, which its node keys carry. One the index did
    /// not read has none.
    fn documents<'a>(&self, snaps: &'a [(String, Value)], idx: Option<&PageIndex>) -> Vec<(Option<u32>, drawn::Doc<'a>)> {
        let main = self.state.with(|s| s.main_frame.clone());
        let slots: Vec<u32> =
            idx.map(|i| i.frames.iter().filter_map(|f| Some(slot_of(i.nodes[f.root].backend?))).collect()).unwrap_or_default();
        let mut docs = Vec::new();
        for (k, (_, snap)) in snaps.iter().enumerate() {
            let base = docs.len();
            for mut doc in drawn::documents(snap) {
                doc.base = base;
                let slot = if k == 0 && doc.frame_id == main {
                    Some(0)
                } else {
                    self.state.with(|s| slots.iter().copied().find(|n| s.frames.doc(*n).is_some_and(|d| d.frame_id == doc.frame_id)))
                };
                docs.push((slot, doc));
            }
        }
        docs
    }

    /// What a record view says of the texts it does not carry, or `None` when
    /// there are none.
    async fn left_out(
        &self,
        idx: &PageIndex,
        spec: &ViewSpec,
        scope: Option<usize>,
        marks: &PageMarks,
        deadline: Instant,
    ) -> Res<Option<Value>> {
        let snaps = self.drawn(Some(idx), false, deadline).await?;
        let snaps = self.with_scrolls(snaps, Some(idx), deadline).await?;
        let docs = self.documents(&snaps, Some(idx));
        let scope_key = scope.and_then(|i| idx.nodes[i].backend);
        let shown = view::shown(idx, spec, scope, marks);
        let (texts, more) = page::left_out(&page::Sources { docs: &docs, idx: Some(idx), marks, scope: scope_key }, &shown);
        let behind = idx.covers(0);
        Ok((texts > 0 || more || behind).then(|| {
            let mut what = json!({"texts": texts, "see": {"view": "page"}});
            if more {
                // A frame that was not read, or a part that is not laid out.
                what["orMore"] = json!(true);
            }
            if behind {
                what["behindDialog"] = json!(true);
            }
            what
        }))
    }

    /// Does the page view still say of element `backend` what it said when its
    /// handle was given out ([`page::still_says`])? Reads what is drawn again, so
    /// it is asked only for an element that a line told by more than its name.
    pub(super) async fn still_says(&self, idx: &PageIndex, backend: i64, then: Told, deadline: Instant) -> Res<bool> {
        let (snaps, marks) = self.laid_out(Some(idx), deadline).await?;
        let docs = self.documents(&snaps, Some(idx));
        Ok(page::still_says(&page::Sources { docs: &docs, idx: Some(idx), marks: &marks, scope: None }, backend, then))
    }

    /// Lines of a stored page from `offset` on.
    fn page_part(&self, p: &StoredPage, offset: usize, a: &ObserveArgs, fresh: bool) -> Res<Map<String, Value>> {
        if offset > p.page.lines.len() {
            return Err(BrowserError::new(ErrorCode::InvalidRequest, "The cursor is past the end of its view."));
        }
        let want = page::Want {
            offset,
            rev: p.rev,
            max_bytes: a.max_bytes,
            max_lines: if a.nodes_given { a.max_nodes } else { usize::MAX },
            loader: &p.loader,
            fresh,
        };
        let part = page::render(&p.page.lines, want, &mut self.refs.lock().expect("refs poisoned")).ok_or_else(|| {
            BrowserError::new(ErrorCode::BudgetExceeded, "Not even one line fits in maxBytes. Ask for a larger maxBytes.")
        })?;
        let mut out = self.header("page", &p.loader);
        out.insert("revision".into(), json!(format!("r{}", p.rev)));
        if let Some(scope) = &p.scope {
            out.insert("scope".into(), json!(scope));
        }
        out.insert("page".into(), json!(part.text));
        out.insert("truncated".into(), json!(part.next.is_some()));
        // Lines of this page after the ones here.
        out.insert("omitted".into(), json!(part.next.map_or(0, |n| p.page.lines.len() - n)));
        if let Some(n) = part.next {
            out.insert("cursor".into(), json!(format!("r{}+{n}", p.rev)));
        }
        Ok(out)
    }

    /// Continue a stored revision. Only revisions of the current document can be
    /// paged: refs in an old document's pages would all be stale.
    fn observe_page(&self, rev: u64, offset: usize, a: &ObserveArgs, max_nodes: usize) -> Res<Value> {
        let max_bytes = a.max_bytes;
        let loader = self.current_loader().ok_or_else(|| BrowserError::new(ErrorCode::NotFound, "No page is loaded yet."))?;
        let whole = self.views.lock().expect("views poisoned").page(rev).cloned();
        if let Some(p) = whole {
            if p.loader != loader {
                return Err(stale_view(rev, Unusable::OtherDocument, true));
            }
            return Ok(Value::Object(self.page_part(&p, offset, a, false)?));
        }
        let snap = {
            let views = self.views.lock().expect("views poisoned");
            match views.get(rev) {
                None => Err(stale_view(rev, Unusable::Unknown, views.issued(rev))),
                Some(s) if s.loader != loader => Err(stale_view(rev, Unusable::OtherDocument, true)),
                Some(s) => Ok(s.clone()),
            }
        }?;
        if offset > snap.records.len() {
            return Err(BrowserError::new(ErrorCode::InvalidRequest, "The cursor is past the end of its view."));
        }
        Ok(Value::Object(self.record_page(&snap, offset, max_bytes, max_nodes)?))
    }

    /// The changes since revision `since`, re-read with the same filters. Stores
    /// the new revision. An oversized delta is refused with `budget_exceeded`
    /// and the new revision's cursor, so nothing is lost.
    pub async fn observe_delta(&self, since: u64, max_bytes: usize, max_nodes: usize, deadline: Instant) -> Res<Value> {
        // A base scoped to a part read on its own (its scope ref came from a
        // partial read) is compared in that part again, so a delta works on a
        // page too large to read whole (pre-S6). Its records are built the
        // same way as the base's were.
        if self.views.lock().expect("views poisoned").page(since).is_some() {
            return Err(BrowserError::new(
                ErrorCode::StaleView,
                format!("r{since} is a page view, which changes cannot be computed from. Observe the page again to see it as it is now."),
            ));
        }
        let part = self.part_of_revision(since);
        let (idx, loader) = match &part {
            Some(sel) => self.index_for(sel, deadline).await?,
            None => fresh_index(self, deadline).await?,
        };
        let base = {
            let views = self.views.lock().expect("views poisoned");
            views.base(since, &loader).cloned().map_err(|u| stale_view(since, u, views.issued(since)))
        }?;
        let scope = match &base.spec.scope {
            None => None,
            Some(r) => match self.ref_state(&idx, &loader, r, deadline).await? {
                RefState::Live(Target { node: Some(i), .. }) => Some(i),
                _ => {
                    return Err(BrowserError::new(
                        ErrorCode::StaleView,
                        format!("The scope element of r{since} ({r}) is gone or changed, so no exact delta exists. Observe again."),
                    ));
                }
            },
        };
        let marks = self.page_marks(deadline).await?;
        let snap = self.store_view(&idx, &loader, &base.spec, scope, &marks, false);
        if !snap.complete {
            return Err(BrowserError::new(
                ErrorCode::StaleView,
                format!("The view is now larger than can be stored, so no exact delta from r{since} exists. Observe with a `scope`."),
            )
            .detail(json!({"revision": format!("r{}", snap.rev)})));
        }
        let d = view::diff(&base.records, &snap.records);
        let wire = d.to_json();
        let size = serde_json::to_string(&wire).map_or(usize::MAX, |s| s.len());
        if size > max_bytes || d.len() > max_nodes {
            return Err(BrowserError::new(
                ErrorCode::BudgetExceeded,
                format!(
                    "{} changes since r{since} do not fit the budget. Read the new view r{} page by page from its cursor, or raise maxBytes.",
                    d.len(),
                    snap.rev
                ),
            )
            .detail(json!({"base": format!("r{since}"), "revision": format!("r{}", snap.rev), "cursor": format!("r{}+0", snap.rev), "changes": d.len(), "bytes": size})));
        }
        let mut out = self.header("delta", &loader);
        out.insert("base".into(), json!(format!("r{since}")));
        out.insert("revision".into(), json!(format!("r{}", snap.rev)));
        // `unchanged` is about the records compared, and a page that answers a
        // click in a plain sentence changes none of them (architecture review
        // of S13): every delta says what it did not compare.
        out.insert("unchanged".into(), json!(d.is_empty()));
        out.insert("note".into(), json!(base.spec.not_compared()));
        if let Value::Object(m) = wire {
            out.extend(m);
        }
        Ok(Value::Object(out))
    }

    /// The selector of the part revision `rev` was read in, when its scope ref
    /// came from a partial read; `None` for whole-page views.
    pub fn part_of_revision(&self, rev: u64) -> Option<Selector> {
        let scope = self.views.lock().expect("views poisoned").get(rev).and_then(|s| s.spec.scope.clone())?;
        self.ref_root(&scope)?;
        Some(Selector::new(SelectorKind::Ref(scope)))
    }

    /// `observe {find}`: the places that hold `needle` (whitespace and case
    /// ignored), in document order, each read on its own as its row or item
    /// (see `find.rs`), with the named containers it sits in, its text and its
    /// controls with refs. Works at any page size. With a `scope`, only that
    /// part is searched. Answers at most [`MAX_FIND_SHOWN`] places within the
    /// budgets; `total` counts every text match (to [`MAX_COUNTED`]).
    pub async fn observe_find(
        &self,
        needle: &str,
        scope: Option<&Selector>,
        max_bytes: usize,
        max_nodes: usize,
        deadline: Instant,
    ) -> Res<Value> {
        let loader = self.current_loader().ok_or_else(|| BrowserError::new(ErrorCode::NotFound, "No page is loaded yet."))?;
        let root = match scope {
            None => None,
            Some(sel) => Some(self.scope_backend(sel, deadline).await?),
        };
        let (parts, found, more) = self.find_parts(needle, root, MAX_FIND_SHOWN, deadline).await?;
        let marks = self.page_marks(deadline).await?;
        let key = search_key(needle);
        let mut matches = Vec::new();
        let mut used = 0usize;
        let mut records_left = max_nodes;
        for p in &parts {
            let Some(pos) = p.index.subtree.as_ref().map(|s| s.root) else { continue };
            let unit = self.target_for(&p.index, &p.loader, Hit::Node(pos));
            let spec = ViewSpec { kind: ViewKind::Semantic, include_text: false, scope: unit.r#ref.clone(), depth: None };
            let (mut records, _) = {
                let mut refs = self.refs.lock().expect("refs poisoned");
                view::build(&p.index, &spec, Some(pos), &p.loader, &marks, &mut refs)
            };
            // The unit itself is the match's own entry, not one of its records.
            records.retain(|r| r["ref"] != json!(unit.r#ref));
            let omitted = records.len().saturating_sub(MAX_FIND_RECORDS.min(records_left));
            records.truncate(MAX_FIND_RECORDS.min(records_left));
            let mut m = json!({
                "ref": unit.r#ref,
                "role": unit.role,
                "name": truncate(&unit.name, 80),
                "text": snippet(&p.index.nodes[pos].text, &key, MAX_SNIPPET),
            });
            if !p.inside.is_empty() {
                m["in"] = Value::Array(p.inside.iter().map(|(r, n)| json!({"role": r, "name": n})).collect());
            }
            if !records.is_empty() {
                m["nodes"] = Value::Array(records.clone());
            }
            if omitted > 0 {
                m["omitted"] = json!(omitted);
            }
            let size_of = |m: &Value| serde_json::to_string(m).map_or(usize::MAX, |s| s.len() + 1);
            let mut size = size_of(&m);
            let mut kept = records.len();
            if used + size > max_bytes {
                if !matches.is_empty() {
                    break;
                }
                // The first match must fit too (PR #14 review: it was let
                // through whole, past `maxBytes`). Its records go first, as
                // `omitted`; a match that does not fit even then is refused,
                // as a read whose first record does not fit is.
                if let Some(obj) = m.as_object_mut() {
                    obj.remove("nodes");
                    obj.insert("omitted".into(), json!(omitted + records.len()));
                }
                kept = 0;
                size = size_of(&m);
                if size > max_bytes {
                    return Err(BrowserError::new(
                        ErrorCode::BudgetExceeded,
                        "Not even one match fits in maxBytes. Ask for a larger maxBytes.",
                    ));
                }
            }
            used += size;
            records_left = records_left.saturating_sub(kept);
            matches.push(m);
        }
        let mut out = self.header("find", &loader);
        out.insert("find".into(), json!(needle));
        out.insert("total".into(), json!(found.total));
        if found.total >= MAX_COUNTED {
            out.insert("totalAtLeast".into(), json!(true));
        }
        let shown = matches.len();
        out.insert("matches".into(), Value::Array(matches));
        // More places may hold the text than are shown: the search kept only
        // its first candidates, places were left unread at the cap, or the
        // budget ran out. Narrow with a longer text or a `scope`. (Several
        // matches in one row are one place.)
        out.insert("truncated".into(), json!(found.cut() || more || shown < parts.len()));
        // Nothing found, but panels hold more than they show: a list that
        // draws only the rows in view (virtualized) has not drawn the text
        // yet, so it cannot be searched. Name up to three such panels (only
        // the scope itself when one was given), with refs to scroll, so the
        // next step needs no other read (benchmark T1, d446b1c: agents
        // alternated find and a semantic read after every scroll).
        if found.total == 0 {
            let mut panels: Vec<(i64, &Vec<&'static str>)> =
                marks.scrollers.iter().filter(|(b, _)| root.is_none_or(|r| r == **b)).map(|(b, d)| (*b, d)).collect();
            panels.sort_by_key(|p| p.0);
            let mut listed = Vec::new();
            // A panel too large to read on its own is left out and the next
            // one tried, with at most twice the shown number of reads.
            for (b, dirs) in panels.into_iter().take(2 * MAX_FIND_PANELS) {
                if listed.len() >= MAX_FIND_PANELS {
                    break;
                }
                let Ok((idx, loader)) = self.subtree_index(b, "ref".into(), deadline).await else { continue };
                let Some(pos) = idx.subtree.as_ref().map(|s| s.root) else { continue };
                let t = self.target_for(&idx, &loader, Hit::Node(pos));
                let mut panel = json!({"ref": t.r#ref, "role": t.role, "name": truncate(&t.name, 80), "scroll": dirs});
                // A ready action that scrolls this panel until an item holding
                // the text is drawn (`scroll` with `to`, one step per screen,
                // bounded by its deadline and step cap). Run 2 of the pre-S6
                // benchmark (49ce804): with only the panel named, agents
                // scrolled it by guessed distances and read after each step,
                // 17.8 requests on T1 against 6.8 for a plain read. Offered
                // only where the container's role says what its items are
                // (ARIA required owned elements); `hasText` is the caller's
                // text as written, so a match that differs only in case or
                // spacing answers `not_found` rather than another item. The
                // item must be inside this panel (`within`), so an item with
                // the same text elsewhere, outside the find's scope, is never
                // the answer (review of the pre-S6 branch).
                if let Some(item) = item_role(&t.role) {
                    panel["scrollTo"] = json!({
                        "kind": "scroll",
                        "target": {"ref": t.r#ref},
                        "to": {"role": item, "hasText": needle, "within": {"ref": t.r#ref}},
                    });
                }
                listed.push(panel);
            }
            if !listed.is_empty() {
                // A top-level line, because agents in run 4 (279b16e) never
                // sent the nested `scrollTo` and kept scrolling by guessed
                // distances, a find after each step.
                if listed.iter().any(|p| p.get("scrollTo").is_some()) {
                    out.insert(
                        "next".into(),
                        json!("Not drawn yet. Send a panel's scrollTo as the act: it scrolls until an item with this text is drawn."),
                    );
                }
                out.insert("scrollable".into(), Value::Array(listed));
            }
        }
        Ok(Value::Object(out))
    }

    /// The DOM node of a search scope, without reading its tree when it can be
    /// counted over the document (a large table can be searched although it
    /// is too large to read).
    async fn scope_backend(&self, sel: &Selector, deadline: Instant) -> Res<i64> {
        // A ref is checked against the page in the part it came from (or the
        // whole page) before it is used.
        if sel.is_ref() {
            let (idx, loader) = self.index_for(sel, deadline).await?;
            return Ok(self.resolve_in(&idx, &loader, sel, deadline).await?.backend);
        }
        if sel.within.is_none() && self.countable(sel) {
            return self.one_in_document_pub(sel, deadline).await;
        }
        let (t, _) = self.resolve(sel, deadline).await?;
        Ok(t.backend)
    }

    /// Visible text of the page, or of one element.
    pub async fn observe_text(&self, scope: Option<&Selector>, max_bytes: usize, deadline: Instant) -> Res<Value> {
        let loader = self.current_loader().ok_or_else(|| BrowserError::new(ErrorCode::NotFound, "No page is loaded yet."))?;
        // Slice in the page so a huge document never crosses the pipe whole. One
        // UTF-16 unit is at least one UTF-8 byte, so max_bytes + 1 units suffice to
        // detect truncation.
        let v = match scope {
            None => {
                let ctx = self.world(deadline).await?;
                let expr = format!("({TEXT_FN}).call(document.body, {})", max_bytes + 1);
                let r =
                    self.page("Runtime.evaluate", json!({"expression": expr, "contextId": ctx, "returnByValue": true}), deadline).await?;
                r["result"]["value"].clone()
            }
            Some(sel) => {
                let (t, _) = self.resolve(sel, deadline).await?;
                self.call_on(t.backend, TEXT_FN, vec![json!({"value": max_bytes + 1})], deadline).await?.ok_or_else(|| {
                    BrowserError::new(ErrorCode::StaleRef, "The element was removed while it was being read. Observe again.")
                })?
            }
        };
        let full = v["text"].as_str().unwrap_or_default();
        let total_units = v["len"].as_u64().unwrap_or(0);
        let text = cut_utf8(full, max_bytes);
        let truncated = text.len() < full.len() || (total_units as usize) > full.encode_utf16().count();
        let mut out = self.header("text", &loader);
        out.insert("text".into(), json!(text));
        out.insert("truncated".into(), json!(truncated));
        Ok(Value::Object(out))
    }
}

/// The text view's reader, called on the element read (`this`; the body for
/// the whole page). It returns the element's `innerText`, sliced in the page so
/// a huge document never crosses the pipe whole (`max` UTF-16 units; `len` is
/// the full length).
///
/// `innerText` leaves a cell holding only a checkbox, radio button or switch
/// blank, so a table's "Paid" or "Done" column read as empty in every row
/// (S13: 570 of 570 rows in one task's transcripts). Rows of HTML tables that
/// hold such a control get its state written into the cell: `[x]` checked,
/// `[ ]` not checked (also a checkbox role with no state), `[-]` mixed, after
/// any text the cell has. The page is never changed: the marks go into the
/// text that was read. A mark must never land on the wrong line, so a row is
/// marked only when all of these hold, and is otherwise left as `innerText`
/// wrote it (no mark, never a wrong one):
///
/// * the row is rendered (a hidden row's `innerText` is its raw text, which
///   can equal a visible row's), laid out as a block table row (an inline
///   table's row shares its line with other text) and has at least two cells;
/// * its cells joined by tabs are exactly its own line;
/// * that line occurs exactly once, as a whole line, in the text read, so
///   an identical heading, row or line elsewhere can never take its mark,
///   and no other row claims the same line.
///
/// Only rendered controls are marked: a hidden checkbox in a visible cell
/// adds nothing, so a cell that looks empty reads as empty.
///
/// Bounded: at most 2000 rows holding a control are examined, rows whose
/// line starts past the returned slice are not, and the text is split into
/// lines once (no repeated searches).
const TEXT_FN: &str = r#"function(max) {
  const root = this;
  let t = (root && (typeof root.innerText === 'string' ? root.innerText : root.textContent)) || '';
  const controls = 'input[type=checkbox], input[type=radio], [role=checkbox], [role=radio], [role=switch]';
  const mark = (c) => {
    const st = c.matches('input') ? (c.indeterminate ? 'mixed' : String(c.checked)) : c.getAttribute('aria-checked');
    return st === 'true' ? '[x]' : st === 'mixed' ? '[-]' : '[ ]';
  };
  const shown = (c) => c.checkVisibility({ visibilityProperty: true });
  if (root && root.querySelectorAll && t.length) {
    const lines = t.split('\n');
    const count = new Map(), first = new Map();
    let at = 0;
    lines.forEach((l, k) => { count.set(l, (count.get(l) || 0) + 1); if (!first.has(l)) first.set(l, [k, at]); at += l.length + 1; });
    // Line index → the marked line, or null once two rows claim it.
    const claims = new Map();
    let seen = 0;
    // The element read may itself be the row.
    for (const tr of root.matches('tr') ? [root] : root.querySelectorAll('tr')) {
      if (seen >= 2000) break;
      if (!tr.cells || tr.cells.length < 2 || !tr.querySelector(controls)) continue;
      seen++;
      const table = tr.closest('table');
      if (!tr.getClientRects().length || !table || getComputedStyle(table).display !== 'table' || getComputedStyle(tr).display !== 'table-row') continue;
      const cells = [...tr.cells].map((c) => c.innerText);
      const line = tr.innerText;
      if (!line.trim() || cells.join('\t') !== line || count.get(line) !== 1) continue;
      const [k, off] = first.get(line);
      if (off > max) continue;
      const marked = [...tr.cells].map((c, i) => {
        // Only controls that are rendered: a `display:none` or hidden box
        // in a visible cell is not on screen, and its state is not the
        // cell's (PR #21 review). A box made transparent to show a styled
        // one in its place is still rendered and still marked.
        const ms = [...c.querySelectorAll(controls)].filter(shown).map(mark).join(' ');
        return ms ? (cells[i] ? cells[i] + ' ' + ms : ms) : cells[i];
      }).join('\t');
      claims.set(k, claims.has(k) ? null : marked);
    }
    for (const [k, m] of claims) if (m !== null) lines[k] = m;
    if (claims.size) t = lines.join('\n');
  }
  return {len: t.length, text: t.slice(0, max)};
}"#;

/// Most scroll containers reported per read (document order). Pages rarely
/// have more than a handful; a cap keeps one read bounded on pathological ones.
const MAX_SCROLLERS: usize = 16;

/// Finds visible elements that scroll (overflow auto/scroll/overlay) and have
/// content beyond their box, in document order, through open shadow roots.
/// The page itself (root and body) is not included: every page may scroll.
/// Returns `{els, dirs}`; `els` is read by reference to get backend node IDs.
/// One pass over the document (and open shadow roots) for what the
/// accessibility tree lacks: scroll containers that hide content, with their
/// directions, and protected fields (`sensitive_js!`) whose values views must
/// not show. Elements are returned by reference, directions by value.
const PAGE_MARKS_FN: &str = concat!(
    r#"(max) => {
  const sensitive = "#,
    sensitive_js!(),
    r#";
  const els = [], dirs = [], secret = [];
  const root = document.scrollingElement || document.documentElement;
  const scrolls = (v) => v === 'auto' || v === 'scroll' || v === 'overlay';
  // The walk covers the whole document whatever the scroll-container cap: a
  // protected field after the 16th scroll container must still be found, or
  // its value would be shown (PR #8 review). It stops early only when both
  // lists are full, because a full protected list already withholds every
  // value (protected_fields).
  const visit = (start) => {
    const w = document.createTreeWalker(start, NodeFilter.SHOW_ELEMENT);
    for (let e = w.currentNode; e; e = w.nextNode()) {
      if (els.length >= max && secret.length >= max) return;
      if (e.nodeType === 1 && secret.length < max && sensitive(e)) secret.push(e);
      if (els.length < max && e.nodeType === 1 && e !== root && e !== document.body && e !== document.documentElement) {
        const y = e.scrollHeight > e.clientHeight + 1, x = e.scrollWidth > e.clientWidth + 1;
        if ((y || x) && e.clientHeight > 0 && e.clientWidth > 0) {
          const cs = getComputedStyle(e);
          const d = [];
          if (y && scrolls(cs.overflowY)) {
            if (e.scrollTop > 0) d.push('up');
            if (e.scrollTop + e.clientHeight < e.scrollHeight - 1) d.push('down');
          }
          if (x && scrolls(cs.overflowX)) {
            if (Math.abs(e.scrollLeft) > 0) d.push('left');
            if (Math.abs(e.scrollLeft) + e.clientWidth < e.scrollWidth - 1) d.push('right');
          }
          if (d.length && cs.visibility !== 'hidden') { els.push(e); dirs.push(d); }
        }
      }
      if (e.shadowRoot) visit(e.shadowRoot);
    }
  };
  visit(document.documentElement);
  return {els, dirs, secret, n: secret.length};
}"#
);

impl Session {
    /// The page's scroll containers ([`Scrollers`]).
    pub async fn scrollers(&self, deadline: Instant) -> Res<Scrollers> {
        Ok(self.page_marks(deadline).await?.scrollers)
    }

    /// Read what views need beyond the accessibility tree ([`PageMarks`]).
    /// Costs one evaluation plus one lookup per scroll container and per
    /// protected field found (each at most [`MAX_SCROLLERS`]); used only where a
    /// record view is built, not on every action. A protected field beyond the
    /// cap would go unmarked, so then every value is withheld (fail closed).
    pub async fn page_marks(&self, deadline: Instant) -> Res<PageMarks> {
        let ctx = self.world(deadline).await?;
        let expr = format!("({PAGE_MARKS_FN})({MAX_SCROLLERS})");
        let r = self
            .page(
                "Runtime.evaluate",
                json!({"expression": expr, "contextId": ctx, "objectGroup": "schlub", "returnByValue": false}),
                deadline,
            )
            .await?;
        if r.get("exceptionDetails").is_some() {
            return Err(BrowserError::internal("the scroll container read failed"));
        }
        let Some(obj) = r["result"]["objectId"].as_str() else { return Ok(PageMarks::default()) };
        let (protected, withhold_values) = self.protected_fields(obj, deadline).await?;
        // Directions by value, elements by reference.
        let dirs = self
            .page(
                "Runtime.callFunctionOn",
                json!({"functionDeclaration": "function() { return this.dirs; }", "objectId": obj, "returnByValue": true}),
                deadline,
            )
            .await?;
        let dirs = dirs["result"]["value"].as_array().cloned().unwrap_or_default();
        let els = self
            .page(
                "Runtime.callFunctionOn",
                json!({"functionDeclaration": "function() { return this.els; }", "objectId": obj, "objectGroup": "schlub", "returnByValue": false}),
                deadline,
            )
            .await?;
        let mut out = Scrollers::new();
        let Some(arr) = els["result"]["objectId"].as_str() else { return Ok(PageMarks { scrollers: out, protected, withhold_values }) };
        let props = self.page("Runtime.getProperties", json!({"objectId": arr, "ownProperties": true}), deadline).await?;
        for p in props["result"].as_array().map(Vec::as_slice).unwrap_or(&[]) {
            let Some(k) = p["name"].as_str().and_then(|n| n.parse::<usize>().ok()) else { continue };
            let Some(id) = p["value"]["objectId"].as_str() else { continue };
            let d = self.page("DOM.describeNode", json!({"objectId": id}), deadline).await?;
            let Some(backend) = d["node"]["backendNodeId"].as_i64() else { continue };
            let names: Vec<&'static str> = dirs
                .get(k)
                .and_then(Value::as_array)
                .map(|v| {
                    v.iter()
                        .filter_map(|s| match s.as_str() {
                            Some("up") => Some("up"),
                            Some("down") => Some("down"),
                            Some("left") => Some("left"),
                            Some("right") => Some("right"),
                            _ => None,
                        })
                        .collect()
                })
                .unwrap_or_default();
            if !names.is_empty() {
                out.insert(backend, names);
            }
        }
        Ok(PageMarks { scrollers: out, protected, withhold_values })
    }

    /// Backend nodes of the protected fields found by `PAGE_MARKS_FN` (its
    /// result object `obj`), and whether every value must be withheld because
    /// they could not all be identified. Usually none, one small call.
    async fn protected_fields(&self, obj: &str, deadline: Instant) -> Res<(std::collections::HashSet<i64>, bool)> {
        let mut out = std::collections::HashSet::new();
        let n = self
            .page(
                "Runtime.callFunctionOn",
                json!({"functionDeclaration": "function() { return this.n; }", "objectId": obj, "returnByValue": true}),
                deadline,
            )
            .await?;
        let n = n["result"]["value"].as_u64().unwrap_or(0);
        if n == 0 {
            return Ok((out, false));
        }
        if n >= MAX_SCROLLERS as u64 {
            return Ok((out, true));
        }
        let list = self
            .page(
                "Runtime.callFunctionOn",
                json!({"functionDeclaration": "function() { return this.secret; }", "objectId": obj, "objectGroup": "schlub", "returnByValue": false}),
                deadline,
            )
            .await?;
        let Some(arr) = list["result"]["objectId"].as_str() else { return Ok((out, true)) };
        let props = self.page("Runtime.getProperties", json!({"objectId": arr, "ownProperties": true}), deadline).await?;
        for p in props["result"].as_array().map(Vec::as_slice).unwrap_or(&[]) {
            if p["name"].as_str().and_then(|n| n.parse::<usize>().ok()).is_none() {
                continue;
            }
            let Some(id) = p["value"]["objectId"].as_str() else { continue };
            let d = self.page("DOM.describeNode", json!({"objectId": id}), deadline).await?;
            match d["node"]["backendNodeId"].as_i64() {
                Some(b) => {
                    out.insert(b);
                }
                // A field that cannot be identified cannot be excluded: fail closed.
                None => return Ok((out, true)),
            }
        }
        Ok((out, false))
    }
}

/// `stale_view` for a base that cannot give an exact answer.
pub fn stale_view(rev: u64, why: Unusable, issued: bool) -> BrowserError {
    let msg = match why {
        Unusable::Unknown if issued => {
            format!("Revision r{rev} is too old: this tab keeps only its recent revisions. Observe again and use the new revision.")
        }
        // Made up (see `view::unknown_revision`): say where revisions come from.
        Unusable::Unknown => format!(
            "Revision r{rev} was never issued on this tab. Revisions and cursors come only from observe answers (semantic or structure view); find answers have none. Observe again."
        ),
        Unusable::OtherDocument => format!("Revision r{rev} belongs to a page that has since been replaced. Observe again."),
        Unusable::Incomplete => {
            format!("Revision r{rev} was too large to store completely, so changes cannot be computed from it. Observe with a `scope`.")
        }
    };
    BrowserError::new(ErrorCode::StaleView, msg)
}

/// Longest prefix of `s` that is at most `max` bytes and ends on a char boundary.
pub fn cut_utf8(s: &str, max: usize) -> &str {
    if s.len() <= max {
        return s;
    }
    let mut end = max;
    while !s.is_char_boundary(end) {
        end -= 1;
    }
    &s[..end]
}

/// The role of the items a scrolling container holds, for the ready
/// `scrollTo` of an empty find: the ARIA required owned elements of the
/// common item containers. Other panels (a region, a generic box) hold no
/// one item role, so they are named without a suggestion.
fn item_role(container: &str) -> Option<&'static str> {
    Some(match container {
        "list" => "listitem",
        "table" | "grid" | "treegrid" | "rowgroup" => "row",
        "listbox" => "option",
        "tree" => "treeitem",
        "feed" => "article",
        "menu" | "menubar" => "menuitem",
        "tablist" => "tab",
        "radiogroup" => "radio",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::{cut_utf8, snippet};

    #[test]
    fn snippets_center_on_the_match() {
        assert_eq!(snippet("short", "x", 200), "short");
        let long = format!("{} Order #4097 {}", "a".repeat(300), "b".repeat(300));
        let s = snippet(&long, "order#4097", 60);
        assert!(s.contains("Order #4097") && s.starts_with('…') && s.ends_with('…'), "{s}");
        // No match: the start of the text.
        let s = snippet(&long, "zzz", 60);
        assert!(s.starts_with("aaa") && s.ends_with('…'), "{s}");
    }

    #[test]
    fn cuts_on_char_boundaries() {
        assert_eq!(cut_utf8("abc", 10), "abc");
        assert_eq!(cut_utf8("aé", 2), "a");
        assert_eq!(cut_utf8("😀x", 3), "");
        assert_eq!(cut_utf8("😀x", 4), "😀");
    }
}

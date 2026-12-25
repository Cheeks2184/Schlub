//! Text search over the whole document, at any page size (pre-S6 pass).
//!
//! A page too large to read whole (`locate::fresh_index`) used to refuse every
//! selector that needs the whole tree: `hasText`, `text`, and a `find` did not
//! exist. The S4 large-page benchmark showed what that costs: 86 model turns
//! searched by text and 63 of them were refused, while Playwright's whole-page
//! text search found the row in one call (`docs/optimization.md`).
//!
//! The search runs in two steps, so its answers keep the meaning they have on a
//! page that reads whole:
//!
//! 1. **Candidates** (`FIND_FN`, in the isolated world): one walk of the DOM
//!    (and open shadow roots) that builds the readable text, then returns the
//!    *smallest* rendered elements, in document order, whose readable text
//!    holds the needle (for `text`, also those with a text node equal to it).
//!    Text is compared with all whitespace removed and case folded, which is
//!    looser than every selector form, so the candidates are a superset of the
//!    exact answer. Script, style, template, textarea, hidden and editable
//!    text is never searched. At most `max` are returned, with the total count
//!    (counting stops at [`MAX_COUNTED`]).
//! 2. **Confirmation** (Rust): each candidate's chain of accessibility
//!    ancestors (`Accessibility.getPartialAXTree`), then, for a selector, the
//!    subtree of every element the selector could name there, read on its own
//!    (`subtree_index`) and matched exactly as a whole-page index would match
//!    it. A candidate list that was cut short can never prove a match unique.
//!
//! Limits: the top document only (not frames, as for `css`); text drawn by
//! stylesheets (`::before` content) is not searched; candidates are bounded
//! by [`MAX_FIND_CANDIDATES`] and each confirmation reads one small part.

use std::collections::HashSet;

use serde_json::{Value, json};
use tokio::time::Instant;

use super::index::{PageIndex, is_boundary_role, is_item};
use super::locate::{Hit, anchor_key, truncate};
use super::session::Session;
use super::{BrowserError, Res};
use crate::cdp::CdpError;
use crate::protocol::outcome::ErrorCode;
use crate::protocol::request::{Selector, SelectorKind};

/// Most candidate elements one search returns.
pub const MAX_FIND_CANDIDATES: usize = 64;
/// Text matches counted per search; past it the count says "at least".
pub const MAX_COUNTED: usize = 10_000;

/// Candidate search, called on the root element (`this`). Returns
/// `{els, total}`: up to `max` smallest rendered elements whose readable text
/// contains `needle` (whitespace removed, case folded), and how many there are
/// (up to `countMax`). With `exact`, the elements whose readable text, rendered
/// text (`innerText`) or one of whose own text nodes equals it.
///
/// Readable text (as before, the text a person could read): text nodes through
/// open shadow roots, without script, style, template, noscript or textarea
/// content, without subtrees that do not render, without text whose element is
/// visibility:hidden (a child may be visible again), and without editable
/// content. Editable text is a field value: views show it only as a value, and
/// protected ones never, so matching it would let `find` count, and so reveal,
/// a protected value.
///
/// One walk builds the readable text of the whole search root and records
/// where each element's own readable text starts and ends in it, so an
/// element holds the needle when an occurrence lies inside its range. The
/// first version pruned the walk with `textContent`, which is not a superset
/// of readable text: hidden text between two visible fragments
/// (`Order <span hidden>x</span>#7`) hid a readable match, so `find` missed it
/// and a selector could prove a second occurrence unique (PR #14 review).
/// `exact` also accepts an element one of whose own text nodes equals the
/// needle, because the whole-page `text` matcher matches a text node and maps
/// it to its element (`<button>Hello <b>world</b></button>` is a match for
/// "Hello"); the Rust confirmation decides exactly. The walk uses an explicit
/// stack, so a deep document cannot exhaust it.
const FIND_FN: &str = r#"function(needle, max, countMax, exact) {
  const key = (s) => (s || '').replace(/\s+/g, '').toLowerCase();
  const want = key(needle);
  const els = [];
  if (!want || !this.isConnected || this.isContentEditable) return {els, total: 0};
  const skip = { SCRIPT: 1, STYLE: 1, TEMPLATE: 1, NOSCRIPT: 1, TEXTAREA: 1 };
  // Rendered at all (not display:none, `hidden`, or inside a closed
  // <details> or other content-visibility:hidden box). Children of such an
  // element cannot render either, so its subtree is left out.
  const renders = (e) => typeof e.checkVisibility !== 'function' || e.checkVisibility();
  const visible = (e) => getComputedStyle(e).visibility === 'visible';
  // Pre-order: each element gets a span {start, end} in the readable text,
  // its parent span, whether it is shown (rendered and visible), and whether
  // one of its own text nodes equals the needle. A number on the stack closes
  // the span it names. Text directly in a shadow root has no parent element,
  // so (as in the earlier per-candidate reading) its visibility is not tested.
  const parts = [];
  let len = 0;
  const spans = [];
  const stack = [[this, -1, true]];
  while (stack.length) {
    const top = stack.pop();
    if (typeof top === 'number') {
      spans[top].end = len;
      continue;
    }
    const [n, parent, parentVisible] = top;
    if (n.nodeType === 3) {
      if (!parentVisible) continue;
      const k = key(n.data);
      if (!k) continue;
      if (k === want && parent >= 0) spans[parent].direct = true;
      parts.push(k);
      len += k.length;
      continue;
    }
    if (n.nodeType !== 1) continue;
    const root = n === this;
    if (!root && (skip[n.tagName] || n.isContentEditable || !renders(n))) continue;
    const vis = visible(n);
    const i = spans.length;
    spans.push({ e: n, start: len, end: len, parent, shown: vis && (!root || renders(n)), direct: false, covered: false });
    stack.push(i);
    const kids = [];
    for (let c = n.firstChild; c; c = c.nextSibling) kids.push([c, i, vis]);
    if (n.shadowRoot) for (let c = n.shadowRoot.firstChild; c; c = c.nextSibling) kids.push([c, i, true]);
    for (let k = kids.length - 1; k >= 0; k--) stack.push(kids[k]);
  }
  const text = parts.join('');
  // Every occurrence (overlapping ones too), ascending.
  const at = [];
  for (let p = text.indexOf(want); p >= 0; p = text.indexOf(want, p + 1)) at.push(p);
  if (!at.length) return {els, total: 0};
  // Whether an occurrence lies wholly inside span `s` (binary search).
  const holds = (s) => {
    let lo = 0, hi = at.length;
    while (lo < hi) {
      const m = (lo + hi) >> 1;
      if (at[m] < s.start) lo = m + 1;
      else hi = m;
    }
    return lo < at.length && at[lo] + want.length <= s.end;
  };
  // Smallest first (reverse pre-order visits every element before its
  // ancestors): an element is a match when it is shown, holds the needle
  // (or, with `exact`, equals it) and no shown element inside it is a match.
  // A match covers its ancestors. A hidden element covers nothing, so a
  // shown ancestor is judged on its own. With `exact`, an element whose own
  // text node equals the needle is a match even when covered: the matcher
  // finds that text node as well as the deeper one.
  const found = [];
  for (let k = spans.length - 1; k >= 0; k--) {
    const s = spans[k];
    if (!s.shown) continue;
    let ok = false;
    if (exact) {
      if (s.direct) ok = true;
      else if (!s.covered && holds(s)) {
        // `innerText` follows rendering (generated text, text-transform), so
        // it is a second way to equal the needle; never for an element that
        // is or holds editable content, whose text is a field value. Read
        // only when the readable text is no longer than the needle, since
        // longer readable text cannot render as the needle alone.
        if (s.end - s.start === want.length) ok = true;
        else if (s.end - s.start <= want.length && !s.e.querySelector('[contenteditable]:not([contenteditable="false"])')) ok = key(s.e.innerText) === want;
      }
    } else ok = !s.covered && holds(s);
    if (!ok) continue;
    found.push(s.e);
    for (let p = s.parent; p >= 0 && !spans[p].covered; p = spans[p].parent) spans[p].covered = true;
    if (found.length >= countMax) break;
  }
  // Document order. Past `countMax`, the first ones in document order are
  // not known, so the last found are kept as the sample (`total` says so).
  found.reverse();
  for (const e of found) {
    if (els.length >= max) break;
    els.push(e);
  }
  return {els, total: found.length};
}"#;

/// The text matches of one search.
#[derive(Debug, Clone, Default)]
pub struct TextMatches {
    /// Smallest rendered elements holding the text, document order, at most
    /// the requested number.
    pub backends: Vec<i64>,
    /// How many there are (at most [`MAX_COUNTED`]).
    pub total: usize,
}

impl TextMatches {
    /// More matches exist than were returned.
    pub fn cut(&self) -> bool {
        self.total > self.backends.len()
    }
}

/// One accessibility ancestor (or the node itself) of a text match.
#[derive(Debug, Clone)]
pub struct AxLink {
    pub backend: Option<i64>,
    pub role: String,
    pub name: String,
    pub ignored: bool,
}

/// Whitespace removed and case folded, as candidates are compared.
pub fn search_key(s: &str) -> String {
    s.chars().filter(|c| !c.is_whitespace()).flat_map(char::to_lowercase).collect()
}

impl Session {
    /// The smallest rendered elements of the top document (or of the element
    /// `root`) whose text contains `needle`, at most `max` (candidate step of
    /// the module comment).
    pub async fn text_matches(&self, needle: &str, exact: bool, root: Option<i64>, max: usize, deadline: Instant) -> Res<TextMatches> {
        let ctx = self.world(deadline).await?;
        let object = match root {
            Some(b) => match self
                .page("DOM.resolveNode", json!({"backendNodeId": b, "executionContextId": ctx, "objectGroup": "schlub"}), deadline)
                .await
            {
                Ok(v) => v["object"]["objectId"].as_str().map(str::to_string),
                Err(CdpError::Protocol { .. }) => None,
                Err(e) => return Err(e.into()),
            }
            .ok_or_else(|| BrowserError::new(ErrorCode::NotFound, "The part of the page to search is no longer there. Observe again."))?,
            None => {
                let r = self
                    .page(
                        "Runtime.evaluate",
                        json!({"expression": "document.documentElement", "contextId": ctx, "objectGroup": "schlub"}),
                        deadline,
                    )
                    .await?;
                match r["result"]["objectId"].as_str() {
                    Some(o) => o.to_string(),
                    None => return Ok(TextMatches::default()),
                }
            }
        };
        let r = self
            .page(
                "Runtime.callFunctionOn",
                json!({
                    "functionDeclaration": FIND_FN,
                    "objectId": object,
                    "arguments": [{"value": needle}, {"value": max}, {"value": MAX_COUNTED}, {"value": exact}],
                    "objectGroup": "schlub",
                    "returnByValue": false,
                }),
                deadline,
            )
            .await?;
        if r.get("exceptionDetails").is_some() {
            return Err(BrowserError::internal("the text search failed"));
        }
        let Some(obj) = r["result"]["objectId"].as_str() else { return Ok(TextMatches::default()) };
        let total = self
            .page(
                "Runtime.callFunctionOn",
                json!({"functionDeclaration": "function() { return this.total; }", "objectId": obj, "returnByValue": true}),
                deadline,
            )
            .await?;
        let total = total["result"]["value"].as_u64().unwrap_or(0) as usize;
        let els = self
            .page(
                "Runtime.callFunctionOn",
                json!({"functionDeclaration": "function() { return this.els; }", "objectId": obj, "objectGroup": "schlub", "returnByValue": false}),
                deadline,
            )
            .await?;
        let mut out = TextMatches { backends: Vec::new(), total };
        let Some(arr) = els["result"]["objectId"].as_str() else { return Ok(out) };
        let props = self.page("Runtime.getProperties", json!({"objectId": arr, "ownProperties": true}), deadline).await?;
        let mut items: Vec<(usize, String)> = props["result"]
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or(&[])
            .iter()
            .filter_map(|p| Some((p["name"].as_str()?.parse::<usize>().ok()?, p["value"]["objectId"].as_str()?.to_string())))
            .collect();
        items.sort_by_key(|(k, _)| *k);
        for (_, id) in items.into_iter().take(max) {
            let d = self.page("DOM.describeNode", json!({"objectId": id}), deadline).await?;
            if let Some(b) = d["node"]["backendNodeId"].as_i64() {
                out.backends.push(b);
            }
        }
        Ok(out)
    }

    /// The accessibility node of DOM node `backend` and its ancestors, nearest
    /// first. Empty when the node is gone.
    pub async fn ax_chain(&self, backend: i64, deadline: Instant) -> Res<Vec<AxLink>> {
        let rel =
            match self.page("Accessibility.getPartialAXTree", json!({"backendNodeId": backend, "fetchRelatives": true}), deadline).await {
                Ok(v) => v,
                Err(CdpError::Protocol { .. }) => return Ok(Vec::new()),
                Err(e) => return Err(e.into()),
            };
        let nodes = rel["nodes"].as_array().cloned().unwrap_or_default();
        let by_id: std::collections::HashMap<&str, &Value> = nodes.iter().filter_map(|n| Some((n["nodeId"].as_str()?, n))).collect();
        // The inspected node is the one mapped to `backend`; a node with no
        // accessibility object of its own is represented by its nearest
        // ancestor that has one, which Chrome lists first.
        let Some(start) = nodes.iter().find(|n| n["backendDOMNodeId"].as_i64() == Some(backend)).or_else(|| nodes.first()) else {
            return Ok(Vec::new());
        };
        let mut out = Vec::new();
        let mut cur = Some(start);
        while let Some(n) = cur {
            out.push(AxLink {
                backend: n["backendDOMNodeId"].as_i64(),
                // The role Schlub reports, as in a whole-page read.
                role: super::index::ax_role(n["role"]["value"].as_str().unwrap_or_default()).to_string(),
                name: super::index::index_name(n["name"]["value"].as_str().unwrap_or_default()),
                ignored: n["ignored"] == true,
            });
            if out.len() > 256 {
                break;
            }
            cur = n["parentId"].as_str().and_then(|p| by_id.get(p).copied());
        }
        Ok(out)
    }

    /// Every element of the whole top document that selector `sel` (its own
    /// form, no `within`) names, found through the text search: `role` with
    /// `hasText`, or `text`. Exact: each is confirmed in its own subtree read
    /// with the index's matching rules. Returns the backends (document order,
    /// at most `want`) and whether the search was cut short, in which case
    /// more matches may exist than were confirmed.
    pub async fn text_selector_matches(&self, sel: &Selector, want: usize, deadline: Instant) -> Res<(Vec<i64>, bool)> {
        let (needle, exact) = match &sel.kind {
            SelectorKind::Role { has_text: Some(h), .. } => (h.as_str(), false),
            SelectorKind::Text(t) => (t.as_str(), true),
            _ => return Err(BrowserError::internal("not a text selector")),
        };
        let found = self.text_matches(needle, exact, None, MAX_FIND_CANDIDATES, deadline).await?;
        let mut cut = found.cut();
        let bare = Selector { kind: sel.kind.clone(), within: None, frame: sel.frame.clone() };
        let mut tried: HashSet<i64> = HashSet::new();
        let mut out: Vec<i64> = Vec::new();
        'candidates: for b in found.backends {
            // The elements the selector could name around this text: for a
            // role, every ancestor with that role (nested ones too, as on a
            // whole page); for `text`, the nearest element with an
            // accessibility node of its own. A plain `<span>` has none, and a
            // whole-page read maps its text to the element around it, so
            // reading the span itself found nothing and made every such
            // search look cut short (PR #14 review follow-up).
            let chain = self.ax_chain(b, deadline).await?;
            let roots: Vec<i64> = match &sel.kind {
                SelectorKind::Role { role, .. } => {
                    chain.iter().filter(|l| !l.ignored && l.role == *role).filter_map(|l| l.backend).collect()
                }
                _ => vec![chain.iter().find(|l| !l.ignored && l.role != "StaticText").and_then(|l| l.backend).unwrap_or(b)],
            };
            for root in roots {
                if !tried.insert(root) {
                    continue;
                }
                let (idx, _) = match self.subtree_index(root, anchor_key(&bare), deadline).await {
                    Ok(v) => v,
                    // A part too large to confirm on its own (a huge table that
                    // holds the text): it cannot be told apart, so the answer is
                    // incomplete rather than wrong.
                    Err(e) if e.code == ErrorCode::BudgetExceeded => {
                        cut = true;
                        continue;
                    }
                    // Vanished since the search (the page is changing): it
                    // cannot be counted, so uniqueness is not proven.
                    Err(e) if e.code == ErrorCode::NotFound => {
                        cut = true;
                        continue;
                    }
                    Err(e) => return Err(e),
                };
                let Some(top) = idx.subtree.as_ref().map(|s| s.root) else { continue };
                for hit in self.matches_in(&idx, &bare, None, deadline).await? {
                    let Hit::Node(i) = hit else { continue };
                    if !idx.within(i, top) {
                        continue;
                    }
                    if let Some(own) = idx.nodes[i].backend
                        && !out.contains(&own)
                    {
                        out.push(own);
                        if out.len() >= want {
                            // Stopped at `want`: more may exist (a count is
                            // then only a lower bound).
                            cut = true;
                            break 'candidates;
                        }
                    }
                }
            }
        }
        Ok((out, cut))
    }
}

/// One match of `observe {find}`: the item (row, list item, option) or
/// smallest element around the text, read on its own.
#[derive(Debug)]
pub struct FoundPart {
    pub backend: i64,
    pub index: PageIndex,
    pub loader: String,
    /// Named containers above it, nearest first (at most three).
    pub inside: Vec<(String, String)>,
}

/// Most matches one `find` answer shows.
pub const MAX_FIND_SHOWN: usize = 10;
/// Most scrollable panels a `find` that matched nothing names.
pub const MAX_FIND_PANELS: usize = 3;

impl Session {
    /// The parts holding the text `needle` (or inside element `root`), for
    /// `observe {find}`: up to `max`, document order, with the total count and
    /// whether candidates were left unread when `max` was reached.
    pub async fn find_parts(
        &self,
        needle: &str,
        root: Option<i64>,
        max: usize,
        deadline: Instant,
    ) -> Res<(Vec<FoundPart>, TextMatches, bool)> {
        let found = self.text_matches(needle, false, root, MAX_FIND_CANDIDATES, deadline).await?;
        let mut parts: Vec<FoundPart> = Vec::new();
        let mut seen: HashSet<i64> = HashSet::new();
        let mut more = false;
        for (k, &b) in found.backends.iter().enumerate() {
            if parts.len() >= max {
                more = k < found.backends.len();
                break;
            }
            let chain = self.ax_chain(b, deadline).await?;
            // The unit shown: the nearest item ([`unit_of`]), else the
            // smallest element itself.
            let unit = unit_of(&chain, root)
                .or_else(|| chain.iter().find(|l| !l.ignored && l.role != "StaticText").and_then(|l| l.backend))
                .unwrap_or(b);
            if !seen.insert(unit) {
                continue;
            }
            // An item too large to read on its own (rare: a list item that
            // holds a whole section) falls back to the smallest element.
            let read = match self.subtree_index(unit, "ref".into(), deadline).await {
                Err(e) if e.code == ErrorCode::BudgetExceeded && unit != b => self.subtree_index(b, "ref".into(), deadline).await,
                other => other,
            };
            let (index, loader) = match read {
                Ok(v) => v,
                // A place that vanished or cannot be read is left out, and
                // the answer says it is incomplete (`truncated`).
                Err(e) if matches!(e.code, ErrorCode::NotFound | ErrorCode::BudgetExceeded) => {
                    more = true;
                    continue;
                }
                Err(e) => return Err(e),
            };
            let unit = index.subtree.as_ref().map_or(unit, |s| s.backend);
            let inside = chain
                .iter()
                .skip(1)
                .filter(|l| !l.ignored && !l.name.is_empty() && is_named_container(&l.role))
                .take(3)
                .map(|l| (truncate(&l.role, 40), truncate(&l.name, 80)))
                .collect();
            parts.push(FoundPart { backend: unit, index, loader, inside });
        }
        Ok((parts, found, more))
    }
}

impl Session {
    /// Candidates for an ambiguous target on a page too large to read whole:
    /// each element read inside its own item (row, list item), so the ref
    /// issued for it re-reads that part when used, and its context names the
    /// item. Best effort: an element that cannot be read is left out.
    pub async fn document_candidates(&self, backends: &[i64], deadline: Instant) -> Vec<Value> {
        let mut out = Vec::new();
        for &b in backends {
            let Ok(chain) = self.ax_chain(b, deadline).await else { continue };
            let unit = unit_of(&chain, None).unwrap_or(b);
            let Ok((idx, loader)) = self.subtree_index(unit, "ref".into(), deadline).await else { continue };
            if let Some(i) = idx.by_backend(b) {
                out.push(self.candidate(&idx, &loader, Hit::Node(i)));
            }
        }
        out
    }
}

/// The nearest item (a row, list item, option or tree item, or a child of a
/// list or table) on an ancestor chain, below any page boundary: the unit a
/// match is shown in, so the controls next to the text come with it. With
/// `stop` (a find's scope), the item is never above that element, so a
/// scoped find shows nothing from outside its scope.
fn unit_of(chain: &[AxLink], stop: Option<i64>) -> Option<i64> {
    for (k, l) in chain.iter().enumerate() {
        if k > 0 && is_boundary_role(&l.role) {
            return None;
        }
        let parent = chain.get(k + 1).map(|p| p.role.as_str());
        if !l.ignored && l.role != "StaticText" && is_item(&l.role, parent) && l.backend.is_some() {
            return l.backend;
        }
        if stop.is_some() && l.backend == stop {
            return None;
        }
    }
    None
}

/// Containers worth naming as the place a match is in.
fn is_named_container(role: &str) -> bool {
    matches!(
        role,
        "table"
            | "grid"
            | "treegrid"
            | "list"
            | "listbox"
            | "tree"
            | "region"
            | "form"
            | "dialog"
            | "alertdialog"
            | "navigation"
            | "main"
            | "complementary"
            | "article"
            | "group"
            | "tabpanel"
            | "feed"
            | "menu"
    )
}

#[cfg(test)]
mod tests {
    use super::search_key;

    #[test]
    fn search_keys_ignore_whitespace_and_case() {
        assert_eq!(search_key("Order #4097"), "order#4097");
        assert_eq!(search_key(" Order\u{a0}#\n4097 "), "order#4097");
        assert_eq!(search_key("ÉCOLE"), "école");
    }
}

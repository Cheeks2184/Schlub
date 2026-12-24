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
//!    (and open shadow roots) that descends only into elements whose text
//!    contains the needle, and returns the *smallest* such elements, in
//!    document order, that are rendered. Text is compared with all whitespace
//!    removed and case folded, which is looser than every selector form, so the
//!    candidates are a superset of the exact answer. Script, style, template
//!    and textarea text is never searched. At most `max` are returned, with the
//!    total count (counting stops at [`MAX_COUNTED`]).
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
/// `{els, total}`: up to `max` smallest rendered elements whose text contains
/// `needle` (whitespace removed, case folded), and how many there are (up to
/// `countMax`). With `exact`, only those whose rendered text (`innerText`) or
/// whole text equals it. Candidates are judged on readable text (`ownKey`):
/// hidden content and editable content never match. Both walks use explicit
/// stacks, so a deep document cannot exhaust the stack.
const FIND_FN: &str = r#"function(needle, max, countMax, exact) {
  const key = (s) => (s || '').replace(/\s+/g, '').toLowerCase();
  const want = key(needle);
  const els = [];
  let total = 0;
  if (!want || !this.isConnected) return {els, total};
  const skip = { SCRIPT: 1, STYLE: 1, TEMPLATE: 1, NOSCRIPT: 1, TEXTAREA: 1 };
  // Shadow content is not part of a host's textContent, so every ancestor of
  // an open shadow root is descended whatever its own text holds.
  const hosts = new Set();
  const scan = (start) => {
    const w = document.createTreeWalker(start, NodeFilter.SHOW_ELEMENT);
    for (let e = w.currentNode; e; e = w.nextNode()) {
      if (e.nodeType === 1 && e.shadowRoot) {
        for (let a = e; a && !hosts.has(a); a = a.parentNode && a.parentNode.host ? a.parentNode.host : a.parentElement) hosts.add(a);
        scan(e.shadowRoot);
      }
    }
  };
  scan(this);
  const kids = (e) => {
    const out = Array.from(e.children);
    if (e.shadowRoot) out.push(...e.shadowRoot.children);
    return out;
  };
  const shown = (e) => typeof e.checkVisibility !== 'function' || e.checkVisibility({ visibilityProperty: true });
  // Rendered at all (not display:none, `hidden`, or inside a closed
  // <details> or other content-visibility:hidden box). Children of such an
  // element cannot render either, so its subtree is left out.
  const renders = (e) => typeof e.checkVisibility !== 'function' || e.checkVisibility();
  // The text a person could read in an element (review of the pre-S6
  // branch): its text nodes through open shadow roots, without script,
  // style, template, noscript or textarea content (which `textContent`
  // includes), without subtrees that do not render, without text whose
  // element is visibility:hidden (a child may be visible again), and without
  // editable content. Editable text is a field value: views show it only as
  // a value, and protected ones never, so matching it would let `find`
  // count, and so reveal, a protected value. Iterative (explicit stack), so a
  // deep subtree cannot exhaust the stack.
  const ownKey = (root) => {
    let t = '';
    if (root.isContentEditable) return t;
    const todo = [root];
    while (todo.length) {
      const n = todo.pop();
      const kids = [];
      for (let c = n.firstChild; c; c = c.nextSibling) kids.push(c);
      if (n.nodeType === 1 && n.shadowRoot) for (let c = n.shadowRoot.firstChild; c; c = c.nextSibling) kids.push(c);
      for (let k = kids.length - 1; k >= 0; k--) {
        const c = kids[k];
        if (c.nodeType === 3) {
          const el = c.parentElement;
          if (!el || getComputedStyle(el).visibility === 'visible') todo.push(c);
        } else if (c.nodeType === 1 && !skip[c.tagName] && !c.isContentEditable && renders(c)) {
          todo.push(c);
        }
      }
      if (n.nodeType === 3) t += n.data;
    }
    return key(t);
  };
  // Pre-order with an explicit stack: every element whose text holds the
  // needle (`textContent` is a quick, loose test), with its nearest such
  // ancestor. Elements that cannot hold it are not descended, except shadow
  // hosts and their ancestors.
  const stack = [[this, null]];
  const order = [];
  while (stack.length) {
    const [e, parent] = stack.pop();
    if (skip[e.tagName]) continue;
    const has = key(e.textContent).includes(want);
    if (!has && !hosts.has(e)) continue;
    const entry = { e, parent, covered: false };
    if (has) order.push(entry);
    const c = kids(e);
    for (let k = c.length - 1; k >= 0; k--) stack.push([c[k], has ? entry : parent]);
  }
  // Smallest first (reverse pre-order visits every element before its
  // ancestors): an element is a match when no rendered element inside it is
  // one, it is rendered, and its readable text holds the needle (or, with
  // `exact`, is the needle). A match covers its ancestors. A hidden element,
  // or one that only seemed to hold the needle through script text, covers
  // nothing, so a rendered ancestor is judged on its own.
  const found = [];
  for (let k = order.length - 1; k >= 0; k--) {
    const entry = order[k];
    if (entry.covered || !shown(entry.e)) continue;
    const own = ownKey(entry.e);
    // `innerText` follows rendering (generated text, text-transform), so it
    // is a second way to equal the needle exactly; never for an element that
    // is or holds editable content, whose text is a field value.
    const editable = entry.e.isContentEditable || !!entry.e.querySelector('[contenteditable]:not([contenteditable="false"])');
    const ok = exact ? (own === want || (!editable && key(entry.e.innerText) === want)) : own.includes(want);
    if (!ok) continue;
    found.push(entry.e);
    for (let p = entry.parent; p && !p.covered; p = p.parent) p.covered = true;
    if (found.length >= countMax) break;
  }
  // Document order. Past `countMax`, the first ones in document order are
  // not known, so the last found are kept as the sample (`total` says so).
  found.reverse();
  total = found.length;
  for (const e of found) {
    if (els.length >= max) break;
    els.push(e);
  }
  return {els, total};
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
                role: n["role"]["value"].as_str().unwrap_or_default().to_string(),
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
            // whole page); for `text`, the smallest element itself.
            let roots: Vec<i64> = match &sel.kind {
                SelectorKind::Role { role, .. } => {
                    let chain = self.ax_chain(b, deadline).await?;
                    chain.iter().filter(|l| !l.ignored && l.role == *role).filter_map(|l| l.backend).collect()
                }
                _ => vec![b],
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

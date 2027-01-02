//! The page index: one consistent reading of the top document's accessibility tree.
//!
//! Observation, strict targeting, predicates and extraction all answer from the
//! same structure, built from a single `Accessibility.getFullAXTree` reply. Using
//! one reading everywhere matters for correctness: a ref's fingerprint computed
//! during an observation and the fingerprint checked immediately before input
//! come from the same definition, so the two can only differ when the page did.
//!
//! The browser computes the tree, so page scripts cannot spoof roles or names by
//! redefining DOM APIs. Shadow content (open and closed) is part of the tree.
//! Child frames are not: their documents have their own trees (S4).
//!
//! Layout: nodes are stored in pre-order (document order), so every subtree is
//! the contiguous range `i..end`. Scopes, `within` filters and extraction rows are
//! range checks.

use std::collections::HashMap;

use super::view::INTERACTIVE;
use serde_json::Value;

use crate::protocol::request::normalize_ws;

/// Longest accessible name kept per node, in bytes. Longer names are cut on a
/// character boundary, the same way for every reader of the index.
pub const MAX_NAME: usize = 1024;
/// Longest subtree text kept per node, in bytes. Enough to tell rows and cards
/// apart; a change past this point does not affect identity.
pub const MAX_TEXT: usize = 512;
/// Upper bound on nodes read from one tree. Larger documents are indexed up to
/// this many nodes and flagged incomplete.
pub const MAX_INDEX_NODES: usize = 50_000;

/// Roles whose descendants hold a user-entered value rather than page text. Their
/// text is never part of subtree text (values may be sensitive and change as the
/// user types, which must not change identities).
const VALUE_ROLES: &[&str] = &["textbox", "searchbox", "combobox", "spinbutton", "slider"];

/// Why a table column could not be read for one row ([`PageIndex::cell_in_column`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ColumnMiss {
    /// The row is not in a table with a header row.
    NoTable,
    /// No header has the name; the table's header names, for the caller.
    Unknown(Vec<String>),
    /// The row's cells do not line up with the header's (spanning cells).
    NoCell,
}

/// Header names reported for an unknown column, and characters per name.
const MAX_HEADERS: usize = 32;
const MAX_HEADER_CHARS: usize = 80;

fn cut_chars(s: &str, max: usize) -> String {
    s.chars().take(max).collect()
}

/// Table structure roles used by column lookups.
const TABLE_ROLES: &[&str] = &["table", "grid", "treegrid"];
/// Controls whose state a textless table cell reads as ([`PageIndex::lone_toggle`]).
const TOGGLE_ROLES: &[&str] = &["checkbox", "radio", "switch"];
const ROW_ROLES: &[&str] = &["row"];
const CELL_ROLES: &[&str] = &["cell", "gridcell", "columnheader", "rowheader"];

/// Roles whose children are interchangeable items (identity context, see
/// [`PageIndex::context`]).
const COLLECTION_ROLES: &[&str] =
    &["list", "listbox", "grid", "treegrid", "table", "rowgroup", "tree", "menu", "menubar", "tablist", "feed", "radiogroup"];

/// Roles of the items of a collection, wherever they sit (identity context).
const ITEM_ROLES: &[&str] = &["listitem", "row", "treeitem", "option"];

/// Roles that end the identity context walk: page-level structure whose other
/// content is unrelated to a node deep inside it.
const BOUNDARY_ROLES: &[&str] = &[
    "RootWebArea",
    "WebArea",
    "document",
    "dialog",
    "alertdialog",
    "main",
    "form",
    "navigation",
    "region",
    "complementary",
    "banner",
    "contentinfo",
    "application",
];

/// Whether a node with `role`, under a parent with `parent`, is an item in the
/// sense of [`PageIndex::item_of`]: a list item, row, tree item or option, or
/// any child of a collection. Shared with the text search (`find`), which sees
/// only a chain of ancestors.
pub fn is_item(role: &str, parent: Option<&str>) -> bool {
    ITEM_ROLES.contains(&role) || parent.is_some_and(|p| COLLECTION_ROLES.contains(&p))
}

/// Whether `role` ends an identity-context walk ([`BOUNDARY_ROLES`]).
pub fn is_boundary_role(role: &str) -> bool {
    BOUNDARY_ROLES.contains(&role)
}

/// One accessibility node.
#[derive(Debug, Clone)]
pub struct AxNode {
    /// DOM backend node, when the AX node maps to one (text boxes do not).
    pub backend: Option<i64>,
    pub role: String,
    /// Whitespace-normalized accessible name, at most [`MAX_NAME`] bytes.
    pub name: String,
    pub ignored: bool,
    /// Why an ignored node is ignored, when the reason is one that keeps the
    /// element on the page (a modal dialog, `inert`, `aria-hidden`), as
    /// opposed to being uninteresting or presentational. Chrome blanks such a
    /// node's role and name, so its ref must not be read as having changed
    /// meaning while a dialog covers it (see [`PageIndex::covered`]).
    pub held: Held,
    pub parent: Option<usize>,
    /// Depth in the full tree (root is 0).
    pub depth: usize,
    /// End of this node's subtree: descendants are `index + 1 .. end`.
    pub end: usize,
    /// States and simple properties (`disabled`, `checked`, `level`, ...), raw.
    pub props: Vec<(String, Value)>,
    /// The accessible name comes from a label (`<label>`, `aria-labelledby`,
    /// `aria-label`), not from content, title or placeholder.
    pub label_named: bool,
    /// What the browser made the accessible name from.
    pub name_from: NameFrom,
    /// Normalized visible text of the subtree (non-ignored text nodes, excluding
    /// the inside of value-bearing controls), at most [`MAX_TEXT`] bytes.
    pub text: String,
    /// The subtree holds a collection (list, table, ...) or more than one
    /// control: page content rather than a label, so it is not part of a
    /// neighbour's identity context (see [`PageIndex::context`]).
    pub bulky: bool,
    /// The control's current value as the accessibility tree reports it (a
    /// text field's text, a list box's selected choice, a slider's number),
    /// whitespace-normalized and capped at [`MAX_VALUE`] bytes. Empty when
    /// there is none. Never part of identity: a field keeps its ref while its
    /// value changes. Views show it only for fields that are not protected
    /// (`view::record`).
    pub value: String,
    /// Document the node is in: 0 for the top document, `n` for the frame
    /// [`PageIndex::frames`]`[n - 1]` (S4b). Text, identity context and
    /// locators never cross from one document into another.
    pub doc: usize,
}

impl AxNode {
    pub fn prop(&self, name: &str) -> Option<&Value> {
        self.props.iter().find(|(n, _)| n == name).map(|(_, v)| v)
    }

    /// True when a boolean-like property is set (`true` or `"true"`).
    pub fn flag(&self, name: &str) -> bool {
        matches!(self.prop(name), Some(Value::Bool(true))) || matches!(self.prop(name), Some(Value::String(s)) if s == "true")
    }

    pub fn is_text(&self) -> bool {
        self.role == "StaticText"
    }
}

/// Ignore reasons that leave the element on the page ([`AxNode::held`]).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Held {
    #[default]
    No,
    /// Outside an open modal `<dialog>` (`activeModalDialog`).
    Modal,
    /// Under `aria-hidden="true"` or `inert`. Pages use both for content they
    /// keep off screen (carousels, closed menus), so this alone does not mean
    /// a dialog covers the page.
    Hidden,
}

/// An indexed tree.
#[derive(Debug, Clone, Default)]
pub struct PageIndex {
    pub nodes: Vec<AxNode>,
    /// A modal dialog covers the rest of the page (held-out evaluation,
    /// usability pass): Chrome then leaves everything outside the dialog out
    /// of the tree, so a target that matches nothing may still be on the page.
    /// Absence is then no evidence that something went away, and conditions
    /// that absence would decide stay undecided (`predicate::find`). Set when
    /// some node is held back by an open modal `<dialog>` (`showModal`), or
    /// when a modal dialog (`aria-modal`) is open while content is
    /// `aria-hidden` or `inert` (the way script dialog libraries hide the
    /// page behind them). True when any document is covered; which ones is
    /// [`PageIndex::covered_docs`].
    pub covered: bool,
    /// The documents a modal dialog covers, by document number (0 for the
    /// top document). A dialog hides only the rest of its own document: a
    /// modal opened inside a frame leaves the top document complete (PR #17
    /// review), so coverage is decided per document ([`PageIndex::covers`]).
    pub covered_docs: Vec<usize>,
    /// The open modal dialogs (`dialog` or `alertdialog` with Chrome's
    /// `modal` flag), by index position. A search scoped inside one of them
    /// sees all of its scope even while the dialog covers the rest of the page
    /// (`Session::behind_modal`).
    pub modal_roots: Vec<usize>,
    by_backend: HashMap<i64, usize>,
    /// The tree had more than [`MAX_INDEX_NODES`] nodes.
    pub incomplete: bool,
    /// Set when only part of the page was read: one element's subtree plus
    /// its chain of ancestors (S4a scale, `locate::subtree_index`). Nothing
    /// outside that element is known, so a search may only run inside it.
    pub subtree: Option<Subtree>,
    /// The frames read into this index, in the order their documents were
    /// read (`frames::Session::with_frames`).
    pub frames: Vec<IndexFrame>,
    /// Some frame could not be read (too many, too deep, or not set up): a
    /// search inside frames may miss matches there.
    pub missing_frames: bool,
}

/// A frame document within an index.
#[derive(Debug, Clone)]
pub struct IndexFrame {
    /// Stable frame handle (`f<n>`).
    pub handle: String,
    /// The frame's origin (scheme, host and port only).
    pub origin: String,
    /// Sandboxed into an opaque origin.
    pub opaque: bool,
    /// The browser refused to load the frame (request policy or a network
    /// error) and shows its own error page there instead.
    pub blocked: bool,
    /// Index position of the frame document's root.
    pub root: usize,
    /// Index position of the `<iframe>` holding it.
    pub owner: usize,
}

/// The part of a page a partial index covers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Subtree {
    /// Index position of the element whose subtree was read.
    pub root: usize,
    /// Its DOM node (refs issued inside remember it, so acting on them reads
    /// the same part again and their identity is computed the same way).
    pub backend: i64,
    /// What selected it: `ref` or the canonical form of the `scope`/`within`
    /// selector ([`super::locate::anchor_key`]).
    pub anchor: String,
}

impl PageIndex {
    /// Build from the `nodes` array of `Accessibility.getFullAXTree`.
    pub fn from_ax(raw: &[Value]) -> Option<PageIndex> {
        let by_id: HashMap<&str, &Value> = raw.iter().filter_map(|n| Some((n["nodeId"].as_str()?, n))).collect();
        let root = raw.iter().find(|n| n.get("parentId").is_none_or(Value::is_null))?;
        let mut idx = PageIndex::default();
        // Iterative pre-order walk. `visited` guards against malformed input with
        // repeated or cyclic child IDs; each AX node is placed at most once.
        let mut visited: std::collections::HashSet<&str> = std::collections::HashSet::new();
        // (node, parent index, depth); a `None` node closes the subtree of the
        // index it carries, which fixes its `end`.
        enum Item<'a> {
            Open(&'a Value, Option<usize>, usize),
            Close(usize),
        }
        let mut stack = vec![Item::Open(root, None, 0)];
        while let Some(item) = stack.pop() {
            match item {
                Item::Close(i) => idx.nodes[i].end = idx.nodes.len(),
                Item::Open(n, parent, depth) => {
                    let Some(id) = n["nodeId"].as_str() else { continue };
                    if !visited.insert(id) {
                        continue;
                    }
                    if idx.nodes.len() >= MAX_INDEX_NODES {
                        idx.incomplete = true;
                        continue;
                    }
                    let i = idx.nodes.len();
                    idx.nodes.push(node_from(n, parent, depth));
                    if let Some(b) = idx.nodes[i].backend {
                        idx.by_backend.entry(b).or_insert(i);
                    }
                    stack.push(Item::Close(i));
                    if let Some(children) = n["childIds"].as_array() {
                        for c in children.iter().rev() {
                            if let Some(child) = c.as_str().and_then(|cid| by_id.get(cid)) {
                                stack.push(Item::Open(child, Some(i), depth + 1));
                            }
                        }
                    }
                }
            }
        }
        idx.compute_text();
        idx.modal_roots = (0..idx.nodes.len())
            .filter(|&i| {
                let n = &idx.nodes[i];
                !n.ignored && matches!(n.role.as_str(), "dialog" | "alertdialog") && n.flag("modal")
            })
            .collect();
        // Per document: held back by a modal `<dialog>`, or hidden (aria-hidden,
        // inert) while an `aria-modal` dialog is open in that same document.
        let modal_docs: Vec<usize> = idx.modal_roots.iter().map(|&r| idx.nodes[r].doc).collect();
        let mut covered_docs: Vec<usize> = idx
            .nodes
            .iter()
            .filter(|n| n.held == Held::Modal || (n.held == Held::Hidden && modal_docs.contains(&n.doc)))
            .map(|n| n.doc)
            .collect();
        covered_docs.sort_unstable();
        covered_docs.dedup();
        idx.covered = !covered_docs.is_empty();
        idx.covered_docs = covered_docs;
        Some(idx)
    }

    /// Fill `text` bottom-up: each node's text is the concatenation of its
    /// children's texts (or its own name for a text node), normalized and capped.
    fn compute_text(&mut self) {
        // Reverse pre-order visits every child before its parent, and siblings
        // last-first; `parts[p]` collects the children's texts in that order.
        let mut parts: Vec<Vec<String>> = vec![Vec::new(); self.nodes.len()];
        // Controls in each subtree (counting stops at 2) and whether it holds a
        // collection, accumulated the same way, for `bulky`.
        let mut controls = vec![0u8; self.nodes.len()];
        let mut collection = vec![false; self.nodes.len()];
        for i in (0..self.nodes.len()).rev() {
            let n = &self.nodes[i];
            let role = n.role.as_str();
            if !n.ignored && INTERACTIVE.contains(&role) {
                controls[i] = (controls[i] + 1).min(2);
            }
            collection[i] |= COLLECTION_ROLES.contains(&role);
            // A frame's document is its own page: nothing in it counts toward
            // the `<iframe>` or anything around it in the embedding document.
            let parent = n.parent.filter(|&p| self.nodes[p].doc == n.doc);
            if let Some(p) = parent {
                controls[p] = (controls[p] + controls[i]).min(2);
                collection[p] |= collection[i];
            }
            self.nodes[i].bulky = controls[i] > 1 || collection[i];
            let n = &self.nodes[i];
            let own = if n.is_text() {
                if n.ignored { String::new() } else { n.name.clone() }
            } else {
                // Join in document order, stopping once past the cap.
                let mut s = String::new();
                for t in std::mem::take(&mut parts[i]).into_iter().rev() {
                    if !s.is_empty() {
                        s.push(' ');
                    }
                    s.push_str(&t);
                    if s.len() > MAX_TEXT {
                        break;
                    }
                }
                s
            };
            let own = cap(&normalize_ws(&own), MAX_TEXT);
            // A value-bearing control contributes nothing upward and has no text.
            let value_control = VALUE_ROLES.contains(&n.role.as_str());
            if let Some(p) = parent
                && !value_control
                && !own.is_empty()
            {
                parts[p].push(own.clone());
            }
            self.nodes[i].text = if value_control { String::new() } else { own };
        }
    }

    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    /// Record the frames read into this index (`infos` in document-number
    /// order) and whether any was left out. Frames are listed, and a frame
    /// seen for the first time gets its handle from `handle`, in document
    /// order. `refused` says whether the policy refused the frame's latest
    /// document request and it has not committed since (`Frames::refused_pending`).
    pub fn set_frames(
        &mut self,
        infos: &[super::frames::FrameInfo],
        complete: bool,
        mut handle: impl FnMut(&str) -> String,
        refused: impl Fn(&str) -> bool,
    ) {
        self.missing_frames = !complete;
        for i in 0..self.nodes.len() {
            let n = &self.nodes[i];
            let Some(p) = n.parent else { continue };
            if n.doc == 0 || self.nodes[p].doc == n.doc {
                continue;
            }
            let Some(info) = infos.get(n.doc - 1) else { continue };
            // The browser's error page, or (S5) a frame whose document request
            // was refused and that still holds its initial empty document: the
            // error page has not committed yet. A frame still showing an earlier
            // real document is reported as that document until it is replaced.
            let initial = info.url.is_empty() || info.url == "about:blank";
            let blocked = info.url.starts_with("chrome-error:") || (initial && refused(&info.frame_id));
            self.frames.push(IndexFrame {
                handle: handle(&info.frame_id),
                origin: info.origin(),
                opaque: info.opaque,
                blocked,
                root: i,
                owner: p,
            });
        }
    }

    /// The frame a node is in, if it is not in the top document.
    pub fn frame_of(&self, i: usize) -> Option<&IndexFrame> {
        let doc = self.nodes[i].doc;
        if doc == 0 {
            return None;
        }
        self.frames.iter().find(|f| self.nodes[f.root].doc == doc)
    }

    /// The frame whose `<iframe>` is node `i`, if one was read.
    pub fn frame_held_by(&self, i: usize) -> Option<&IndexFrame> {
        self.frames.iter().find(|f| f.owner == i)
    }

    /// Does a modal dialog cover document `doc` ([`PageIndex::covered_docs`])?
    pub fn covers(&self, doc: usize) -> bool {
        self.covered_docs.contains(&doc)
    }

    /// Could a search in the document a selector's `frame` names be missing
    /// matches behind a modal dialog? The top document without a `frame`; a
    /// frame this index does not hold could be any document, so then any
    /// covered document counts.
    pub fn covers_frame(&self, frame: Option<&str>) -> bool {
        match frame {
            None => self.covers(0),
            Some(h) => self.doc_of_frame(h).map_or(self.covered, |d| self.covers(d)),
        }
    }

    /// The document number of the frame with handle `h`.
    pub fn doc_of_frame(&self, h: &str) -> Option<usize> {
        self.frames.iter().find(|f| f.handle == h).map(|f| self.nodes[f.root].doc)
    }

    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    pub fn by_backend(&self, backend: i64) -> Option<usize> {
        self.by_backend.get(&backend).copied()
    }

    /// Document title (the root's name).
    pub fn title(&self) -> &str {
        self.nodes.first().map(|n| n.name.as_str()).unwrap_or("")
    }

    /// Is `i` inside the subtree of `ancestor` (or equal to it)?
    pub fn within(&self, i: usize, ancestor: usize) -> bool {
        i >= ancestor && i < self.nodes[ancestor].end
    }

    /// The cell of row `row` under the column whose header is named `column`,
    /// for table extraction. Columns are matched by position in the table's
    /// header rows ([`PageIndex::header_rows`]), and a row's cells are its
    /// outermost cell-like descendants in order. A header matches when its
    /// name is `column` exactly or, failing that, when exactly one column's
    /// header equals it ignoring letter case and surrounding spaces ("paid" for
    /// "Paid"); nothing looser ("Quantity" never matches "Qty"). Spanning cells
    /// (`colspan`) are not modelled: only a header row with as many cells as
    /// the row places a column, the lowest one first. A name that only another
    /// header row has is [`ColumnMiss::NoCell`] rather than a guess.
    pub fn cell_in_column(&self, row: usize, column: &str) -> Result<usize, ColumnMiss> {
        let heads: Vec<Vec<usize>> = self.header_rows(row).into_iter().map(|h| self.cells(h)).collect();
        if heads.is_empty() {
            return Err(ColumnMiss::NoTable);
        }
        let cells = self.cells(row);
        let name = |c: &usize| self.nodes[*c].name.as_str();
        let want = column.trim().to_lowercase();
        let close = |c: &usize| name(c).trim().to_lowercase() == want;
        let aligned: Vec<&Vec<usize>> = heads.iter().rev().filter(|h| h.len() == cells.len()).collect();
        if let Some(p) = aligned.iter().find_map(|h| h.iter().position(|c| name(c) == column)) {
            return Ok(cells[p]);
        }
        let mut at: Vec<usize> =
            aligned.iter().flat_map(|h| h.iter().enumerate().filter(|(_, c)| close(c)).map(|(p, _)| p).collect::<Vec<_>>()).collect();
        at.sort_unstable();
        at.dedup();
        if let [p] = at[..] {
            return Ok(cells[p]);
        }
        if at.is_empty() && heads.iter().flatten().any(close) {
            return Err(ColumnMiss::NoCell);
        }
        // The names that can be asked for; every header when none lines up.
        // Bounded: a header list is reported once per field, not per row.
        let list: Vec<&Vec<usize>> = if aligned.is_empty() { heads.iter().collect() } else { aligned };
        Err(ColumnMiss::Unknown(list.into_iter().flatten().map(name).take(MAX_HEADERS).map(|n| cut_chars(n, MAX_HEADER_CHARS)).collect()))
    }

    /// The one checkbox, radio or switch in a table cell that has no text of
    /// its own, if there is exactly one. Such a cell's text is empty, so a
    /// column read of it would answer `""` whatever its state: S13's orders
    /// table read that way gave GPT-6 Luna a blank Paid column, and it
    /// answered from guesses. Extraction reads the control's state instead.
    /// A cell with text, with no or several such controls, or with anything
    /// else in it that carries meaning without text (a field, a button, a
    /// named image) is left to its text.
    pub fn lone_toggle(&self, cell: usize) -> Option<usize> {
        if !self.nodes[cell].text.trim().is_empty() {
            return None;
        }
        // Same document only: a framed document spliced under an iframe in
        // the cell is not the cell's content (text and locators never cross
        // documents either).
        let doc = self.nodes[cell].doc;
        let mut found = (cell + 1..self.nodes[cell].end).filter(|&i| {
            let n = &self.nodes[i];
            let image = matches!(n.role.as_str(), "image" | "img") && !n.name.trim().is_empty();
            n.doc == doc && !n.ignored && (image || super::view::INTERACTIVE.contains(&n.role.as_str()))
        });
        let (only, None) = (found.next()?, found.next()) else { return None };
        let n = &self.nodes[only];
        (TOGGLE_ROLES.contains(&n.role.as_str()) && n.prop("checked").is_some()).then_some(only)
    }

    /// The rows that name the columns of the table holding `row`: its first
    /// row with a `columnheader` cell, and the rows of nothing but headers
    /// right below it (a two-level header). A row of `th` with fewer cells than
    /// the first is the title of a group of rows, which is data. Empty when the
    /// table has none, and when only part of the table was read: a row read on
    /// its own would otherwise be taken for its own header, and a total row of
    /// `th` cells dropped (PR review).
    fn header_rows(&self, row: usize) -> Vec<usize> {
        let Some(table) = self.table_of(row) else { return Vec::new() };
        if self.subtree.as_ref().is_some_and(|s| !self.within(table, s.root)) {
            return Vec::new();
        }
        let mut rows = (table + 1..self.nodes[table].end)
            .filter(|&i| ROW_ROLES.contains(&self.nodes[i].role.as_str()) && self.table_of(i) == Some(table))
            .skip_while(|&i| !self.cells(i).iter().any(|&c| self.nodes[c].role == "columnheader"));
        let Some(first) = rows.next() else { return Vec::new() };
        let width = self.cells(first).len();
        let mut out = vec![first];
        if self.all_headers(first) {
            out.extend(rows.take_while(|&i| self.all_headers(i) && self.cells(i).len() >= width));
        }
        out
    }

    /// Does row `r` hold nothing but column headers?
    fn all_headers(&self, r: usize) -> bool {
        let cells = self.cells(r);
        !cells.is_empty() && cells.iter().all(|&c| self.nodes[c].role == "columnheader")
    }

    /// Is `i` a row that names its table's columns and holds nothing else?
    /// Extraction does not count those as data rows. A later row of `th` cells
    /// (a subtotal, a total, which Chrome also exposes as column headers) is
    /// data.
    pub fn is_header_row(&self, i: usize) -> bool {
        ROW_ROLES.contains(&self.nodes[i].role.as_str()) && self.all_headers(i) && self.header_rows(i).contains(&i)
    }

    /// The table, grid or treegrid holding `i`.
    fn table_of(&self, i: usize) -> Option<usize> {
        let mut p = self.nodes[i].parent;
        while let Some(t) = p {
            if TABLE_ROLES.contains(&self.nodes[t].role.as_str()) {
                return Some(t);
            }
            p = self.nodes[t].parent;
        }
        None
    }

    /// Outermost cell-like descendants of a row, in document order.
    fn cells(&self, row: usize) -> Vec<usize> {
        let mut out = Vec::new();
        let mut i = row + 1;
        while i < self.nodes[row].end {
            if CELL_ROLES.contains(&self.nodes[i].role.as_str()) {
                out.push(i);
                i = self.nodes[i].end;
            } else {
                i += 1;
            }
        }
        out
    }

    /// Is `i` inside a value-bearing control (whose text is never shown)?
    pub fn inside_value(&self, i: usize) -> bool {
        let mut p = self.nodes[i].parent;
        while let Some(a) = p {
            if VALUE_ROLES.contains(&self.nodes[a].role.as_str()) {
                return true;
            }
            p = self.nodes[a].parent;
        }
        false
    }

    /// Identity context of a node, part of every ref's fingerprint (D11). It
    /// must change when the node starts to mean something else, and stay put
    /// when unrelated content near it changes.
    ///
    /// - **Inside an item** (a `listitem`, table `row`, `treeitem` or `option`,
    ///   or any child of a list, table, listbox, menu, ...): the item's text.
    ///   For a "Delete" button in a list row that is the row ("Order 17
    ///   Delete"); when a virtual list recycles the row for "Order 42", the
    ///   digest changes and the ref retires instead of deleting order 42. An
    ///   item itself is identified by its own text, since items rarely have
    ///   names.
    /// - **Otherwise**: the section the node is in ([`PageIndex::section`]):
    ///   the nearest heading before it, or the name of a labelled container
    ///   around it. Two "Edit" buttons in two cards differ by the cards'
    ///   headings; a detail pane that switches from "Order 17" to "Order 42"
    ///   retires the refs inside it; a clock or status message next to a
    ///   button does not.
    ///
    /// Zero when there is neither. The dispatch guard's DOM signature
    /// (`sig_js!` in act.rs) follows the same rules.
    pub fn context(&self, i: usize) -> u64 {
        self.context_in(i, |i| self.section(i))
    }

    /// [`PageIndex::context`] with the sections already known
    /// ([`PageIndex::sections`]).
    pub fn context_in(&self, i: usize, section: impl Fn(usize) -> Option<usize>) -> u64 {
        let digest_of = |t: &str| if t.is_empty() { 0 } else { digest(t) };
        match self.item_of(i) {
            Some(item) => digest_of(&self.nodes[item].text),
            None => section(i).map_or(0, |h| digest_of(&self.nodes[h].name)),
        }
    }

    /// The nearest item (see [`PageIndex::context`]) at or above `i`, below
    /// any page boundary.
    pub fn item_of(&self, i: usize) -> Option<usize> {
        let mut a = i;
        loop {
            let n = &self.nodes[a];
            let in_collection = n.parent.is_some_and(|p| COLLECTION_ROLES.contains(&self.nodes[p].role.as_str()));
            if !n.is_text() && (ITEM_ROLES.contains(&n.role.as_str()) || in_collection) {
                return Some(a);
            }
            match n.parent {
                Some(p) if !BOUNDARY_ROLES.contains(&self.nodes[p].role.as_str()) => a = p,
                _ => return None,
            }
        }
    }

    /// The node naming the section `i` is in: walking up, at each level the
    /// last heading before the path (a sibling heading, or the last heading
    /// inside a sibling that is not itself page content, see
    /// [`AxNode::bulky`]), else the ancestor itself when a label names it
    /// (`aria-label`, `aria-labelledby`). Stops after a page boundary.
    pub fn section(&self, i: usize) -> Option<usize> {
        let (mut c, mut p) = (i, self.nodes[i].parent);
        while let Some(a) = p {
            let mut found = None;
            let mut k = a + 1;
            while k < c {
                let n = &self.nodes[k];
                if n.role == "heading" && !n.name.is_empty() {
                    found = Some(k);
                } else if !n.bulky
                    && let Some(h) = (k + 1..n.end).rev().find(|&h| self.nodes[h].role == "heading" && !self.nodes[h].name.is_empty())
                {
                    found = Some(h);
                }
                k = n.end;
            }
            if found.is_some() {
                return found;
            }
            let an = &self.nodes[a];
            if an.parent.is_some() && an.label_named && !an.name.is_empty() {
                return Some(a);
            }
            if BOUNDARY_ROLES.contains(&an.role.as_str()) {
                return None;
            }
            (c, p) = (a, an.parent);
        }
        None
    }

    /// [`PageIndex::section`] of every node in one pass. Asking node by node
    /// walks the siblings before each: too slow for a page view, which needs
    /// it for every control, on a page with thousands side by side.
    pub fn sections(&self) -> Vec<Option<usize>> {
        let n = self.nodes.len();
        let named = |k: usize| self.nodes[k].role == "heading" && !self.nodes[k].name.is_empty();
        // Last named heading inside each node. Children follow their parents.
        let mut inside: Vec<Option<usize>> = vec![None; n];
        for k in (0..n).rev() {
            if let Some(p) = self.nodes[k].parent {
                let last = inside[k].or(named(k).then_some(k));
                inside[p] = inside[p].max(last);
            }
        }
        // The heading that stands before the next child of each node.
        let mut so_far: Vec<Option<usize>> = vec![None; n];
        let mut out: Vec<Option<usize>> = vec![None; n];
        for k in 0..n {
            let Some(p) = self.nodes[k].parent else { continue };
            let pn = &self.nodes[p];
            out[k] = if so_far[p].is_some() {
                so_far[p]
            } else if pn.parent.is_some() && pn.label_named && !pn.name.is_empty() {
                Some(p)
            } else if BOUNDARY_ROLES.contains(&pn.role.as_str()) {
                None
            } else {
                out[p]
            };
            if named(k) {
                so_far[p] = Some(k);
            } else if !self.nodes[k].bulky && inside[k].is_some() {
                so_far[p] = inside[k];
            }
        }
        out
    }

    /// Where a node is, in words, for telling identical controls apart: its
    /// item's text without the node's own, or its section's name. Capped at
    /// `max` bytes with an ellipsis.
    pub fn place(&self, i: usize, max: usize) -> Option<String> {
        let text = match self.item_of(i) {
            // The item's text without the text of its controls (its own and its
            // siblings'): "Item 0007", not "Item 0007 Delete Open".
            Some(item) if item != i => {
                let mut t = self.nodes[item].text.clone();
                for k in item + 1..self.nodes[item].end {
                    let n = &self.nodes[k];
                    if !n.text.is_empty() && INTERACTIVE.contains(&n.role.as_str()) {
                        t = t.replacen(n.text.as_str(), " ", 1);
                    }
                }
                let t = normalize_ws(&t);
                if t.is_empty() { self.nodes[item].text.clone() } else { t }
            }
            Some(item) => self.nodes[item].text.clone(),
            None => self.section(i).map(|h| self.nodes[h].name.clone()).unwrap_or_default(),
        };
        (!text.is_empty()).then(|| cap_ellipsis(&text, max))
    }

    /// Nearest non-text ancestor-or-self that has a DOM node: the element to act
    /// on when a selector resolved to a text node.
    pub fn element_for(&self, i: usize) -> usize {
        let mut cur = i;
        while self.nodes[cur].is_text() || self.nodes[cur].backend.is_none() {
            match self.nodes[cur].parent {
                Some(p) => cur = p,
                None => break,
            }
        }
        cur
    }
}

/// Longest value kept per node (bytes). Views cut shorter.
pub const MAX_VALUE: usize = 512;

/// The name an index keeps for a node's raw accessible name: whitespace
/// collapsed and trimmed (Chrome keeps one leading or trailing space, and other
/// Unicode spaces such as NBSP), then capped. Every comparison with a
/// selector's name goes through this, including whole-document counts made
/// without an index (`locate::count_in_document`).
pub fn index_name(raw: &str) -> String {
    cap(&normalize_ws(raw), MAX_NAME)
}

/// The role Schlub reports for a role Chrome names. Every reader of a raw
/// accessibility node goes through this (the whole-page index, a partial
/// read's ancestor chain in `find.rs`), so a selector means the same on a
/// page read whole and on one read in parts.
///
/// A `<summary>` (the label that opens and closes a `<details>` section) is
/// Chrome's internal `DisclosureTriangle`, which no view listed: collapsed
/// sections looked like plain headings with nothing under them (held-out
/// evaluation, H04: 4 of 5 sessions never opened one). It is a button that
/// toggles, and says so with `expanded`.
pub fn ax_role(raw: &str) -> &str {
    match raw {
        "DisclosureTriangle" => "button",
        r => r,
    }
}

/// The roles Chrome's `Accessibility.queryAXTree` must be asked for to find
/// every element Schlub reports as `role` (the inverse of [`ax_role`]).
pub fn chrome_roles(role: &str) -> Vec<&str> {
    match role {
        "button" => vec!["button", "DisclosureTriangle"],
        r => vec![r],
    }
}

fn node_from(n: &Value, parent: Option<usize>, depth: usize) -> AxNode {
    let role = ax_role(n["role"]["value"].as_str().unwrap_or_default()).to_string();
    let reasons = n["ignoredReasons"].as_array();
    let held_for = |names: &[&str]| reasons.is_some_and(|rs| rs.iter().any(|r| r["name"].as_str().is_some_and(|x| names.contains(&x))));
    let held = if n["ignored"] != true {
        Held::No
    } else if held_for(&["activeModalDialog"]) {
        Held::Modal
    } else if held_for(&["ariaHiddenElement", "ariaHiddenSubtree", "inertElement", "inertSubtree"]) {
        Held::Hidden
    } else {
        Held::No
    };
    let name = index_name(n["name"]["value"].as_str().unwrap_or_default());
    let props = n["properties"]
        .as_array()
        .map(|ps| ps.iter().filter_map(|p| Some((p["name"].as_str()?.to_string(), p["value"]["value"].clone()))).collect())
        .unwrap_or_default();
    AxNode {
        backend: n["backendDOMNodeId"].as_i64(),
        role,
        name,
        ignored: n["ignored"] == true,
        held,
        parent,
        depth,
        end: 0,
        props,
        label_named: named_by_label(n),
        name_from: name_from(n),
        text: String::new(),
        bulky: false,
        doc: n["schlubDoc"].as_u64().unwrap_or(0) as usize,
        value: match &n["value"]["value"] {
            Value::String(v) => cap(&normalize_ws(v), MAX_VALUE),
            Value::Number(v) => number_value(v),
            _ => String::new(),
        },
    }
}

/// A numeric value as a person reads it. Chrome keeps a range control's value
/// (`<input type=number>`, sliders) as a 32-bit float and reports it widened,
/// so a typed 51.86 arrived as 51.86000061035156 (held-out evaluation, H14:
/// agents doubted the amount they had typed). A value that is exactly a 32-bit
/// float is written at that precision, which is all Chrome kept; any other
/// number is written as reported.
fn number_value(v: &serde_json::Number) -> String {
    match v.as_f64() {
        Some(f) if f.is_finite() && f64::from(f as f32) == f => (f as f32).to_string(),
        _ => v.to_string(),
    }
}

/// The name source that actually produced the accessible name: the first source
/// with a value that is not superseded.
fn winning_source(node: &Value) -> Option<&Value> {
    node["name"]["sources"].as_array()?.iter().find(|s| s.get("value").is_some() && s["superseded"] != true)
}

/// What an accessible name is made from, as far as it matters whether the words
/// drawn on the page are in it (the page view, S13b).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum NameFrom {
    /// What the element contains.
    Content,
    /// Its `<label>` elements (or a caption or legend).
    Label,
    /// Its author's words, such as `aria-label` or `title`, or not known.
    #[default]
    Other,
}

fn name_from(node: &Value) -> NameFrom {
    match winning_source(node) {
        Some(s) if s["type"] == "contents" => NameFrom::Content,
        Some(s) if s["type"] == "relatedElement" && s["nativeSource"].is_string() => NameFrom::Label,
        _ => NameFrom::Other,
    }
}

/// True if the accessible name comes from a label: `<label>` (for= or wrapping),
/// `aria-labelledby` or `aria-label`. Text content, title and placeholder do not count.
pub fn named_by_label(node: &Value) -> bool {
    match winning_source(node) {
        Some(s) => match s["type"].as_str() {
            Some("relatedElement") => true,
            Some("attribute") => s["attribute"] == "aria-label",
            _ => false,
        },
        None => false,
    }
}

/// Longest prefix of at most `max` bytes, on a character boundary.
pub fn cap(s: &str, max: usize) -> String {
    if s.len() <= max {
        return s.to_string();
    }
    let mut end = max;
    while !s.is_char_boundary(end) {
        end -= 1;
    }
    s[..end].to_string()
}

fn cap_ellipsis(s: &str, max: usize) -> String {
    if s.len() <= max { s.to_string() } else { format!("{}…", cap(s, max)) }
}

/// FNV-1a, 64-bit. Not cryptographic: it only has to make accidental equality of
/// different row texts vanishingly unlikely, and it needs no dependency.
pub fn digest(s: &str) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in s.as_bytes() {
        h ^= u64::from(*b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    // Reserve 0 for "no context".
    h.max(1)
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use serde_json::json;

    /// Build a raw AX node for tests: (id, role, name, children, backend).
    pub fn ax(id: &str, role: &str, name: &str, children: &[&str], backend: Option<i64>) -> Value {
        let mut v = json!({"nodeId": id, "role": {"value": role}, "name": {"value": name}, "childIds": children, "ignored": false});
        if let Some(b) = backend {
            v["backendDOMNodeId"] = json!(b);
        }
        v
    }

    pub fn with_parent(mut v: Value, parent: &str) -> Value {
        v["parentId"] = json!(parent);
        v
    }

    /// The list from the S3 design notes: two rows, each with a Delete button.
    pub fn rows() -> Vec<Value> {
        vec![
            ax("1", "RootWebArea", "Orders", &["2"], Some(1)),
            with_parent(ax("2", "list", "", &["3", "6"], Some(2)), "1"),
            with_parent(ax("3", "listitem", "", &["4", "5"], Some(3)), "2"),
            with_parent(ax("4", "StaticText", "Order 17 ", &[], Some(4)), "3"),
            with_parent(ax("5", "button", "Delete", &["5t"], Some(5)), "3"),
            with_parent(ax("5t", "StaticText", "Delete", &[], Some(50)), "5"),
            with_parent(ax("6", "listitem", "", &["7", "8"], Some(6)), "2"),
            with_parent(ax("7", "StaticText", "Order 18", &[], Some(7)), "6"),
            with_parent(ax("8", "button", "Delete", &["8t"], Some(8)), "6"),
            with_parent(ax("8t", "StaticText", "Delete", &[], Some(80)), "8"),
        ]
    }

    #[test]
    fn a_refused_frame_is_blocked_until_its_error_page_commits() {
        // Top document with three <iframe>s, each holding a frame document.
        let doc = |v: Value, n: u64| {
            let mut v = v;
            v["schlubDoc"] = json!(n);
            v
        };
        let raw = vec![
            ax("1", "RootWebArea", "Top", &["i1", "i2", "i3"], Some(1)),
            with_parent(ax("i1", "Iframe", "", &["d1"], Some(2)), "1"),
            doc(with_parent(ax("d1", "RootWebArea", "", &[], Some(3)), "i1"), 1),
            with_parent(ax("i2", "Iframe", "", &["d2"], Some(4)), "1"),
            doc(with_parent(ax("d2", "RootWebArea", "", &[], Some(5)), "i2"), 2),
            with_parent(ax("i3", "Iframe", "", &["d3"], Some(6)), "1"),
            doc(with_parent(ax("d3", "RootWebArea", "Old", &[], Some(7)), "i3"), 3),
        ];
        let info = |id: &str, url: &str| super::super::frames::FrameInfo { frame_id: id.into(), slot: 1, url: url.into(), opaque: false };
        let infos = [
            // Refused, still on its initial empty document: blocked.
            info("F1", "about:blank"),
            // Its error page committed: blocked by its URL alone.
            info("F2", "chrome-error://chromewebdata/"),
            // Refused, but still showing an earlier real document: reported
            // as that document until the browser replaces it.
            info("F3", "http://a.test/old"),
        ];
        let mut idx = PageIndex::from_ax(&raw).unwrap();
        idx.set_frames(&infos, true, |id| id.to_lowercase(), |id| id == "F1" || id == "F3");
        let blocked: Vec<(String, bool)> = idx.frames.iter().map(|f| (f.handle.clone(), f.blocked)).collect();
        assert_eq!(blocked, [("f1".into(), true), ("f2".into(), true), ("f3".into(), false)]);
        // Not refused: an empty frame is an empty frame.
        let mut idx = PageIndex::from_ax(&raw).unwrap();
        idx.set_frames(&infos, true, |id| id.to_lowercase(), |_| false);
        assert!(!idx.frames[0].blocked);
    }

    #[test]
    fn column_lookup_matches_header_positions() {
        // table > [header row: Order | Qty], [row: #1 | 3 (inside a wrapper)], [short row: #2], [footer: Total | 3]
        let raw = vec![
            ax("1", "RootWebArea", "", &["t"], Some(1)),
            with_parent(ax("t", "table", "Orders", &["h", "r1", "r2", "f"], Some(2)), "1"),
            with_parent(ax("h", "row", "", &["h1", "h2"], Some(3)), "t"),
            with_parent(ax("h1", "columnheader", "Order", &[], Some(4)), "h"),
            with_parent(ax("h2", "columnheader", "Qty", &[], Some(5)), "h"),
            with_parent(ax("r1", "row", "", &["c1", "w"], Some(6)), "t"),
            with_parent(ax("c1", "cell", "#1", &[], Some(7)), "r1"),
            with_parent(ax("w", "generic", "", &["c2"], Some(8)), "r1"),
            with_parent(ax("c2", "cell", "3", &["c2b"], Some(9)), "w"),
            with_parent(ax("c2b", "cell", "nested", &[], Some(10)), "c2"),
            with_parent(ax("r2", "row", "", &["c3"], Some(11)), "t"),
            with_parent(ax("c3", "cell", "#2", &[], Some(12)), "r2"),
            // A footer row of `th` cells (Chrome makes them column headers too).
            with_parent(ax("f", "row", "", &["f1", "f2"], Some(13)), "t"),
            with_parent(ax("f1", "columnheader", "Total", &[], Some(14)), "f"),
            with_parent(ax("f2", "columnheader", "3", &[], Some(15)), "f"),
        ];
        let idx = PageIndex::from_ax(&raw).unwrap();
        let r1 = idx.by_backend(6).unwrap();
        let r2 = idx.by_backend(11).unwrap();
        let foot = idx.by_backend(13).unwrap();
        assert_eq!(idx.cell_in_column(r1, "Qty").ok(), idx.by_backend(9), "outermost cell, through wrappers");
        assert_eq!(idx.cell_in_column(r1, "Order").ok(), idx.by_backend(7));
        assert_eq!(idx.cell_in_column(r1, " qty ").ok(), idx.by_backend(9), "case and surrounding spaces are not significant");
        assert_eq!(
            idx.cell_in_column(r1, "Quantity"),
            Err(ColumnMiss::Unknown(vec!["Order".into(), "Qty".into()])),
            "an unknown header names the table's headers, and nothing looser matches"
        );
        assert_eq!(idx.cell_in_column(r2, "Order"), Err(ColumnMiss::NoCell), "a row that does not line up is not guessed");
        assert!(idx.is_header_row(idx.by_backend(3).unwrap()), "a row of column headers names the columns");
        assert!(!idx.is_header_row(r1) && !idx.is_header_row(r2));
        assert!(!idx.is_header_row(foot), "a total row of th cells is data, not the header");
        assert_eq!(idx.cell_in_column(foot, "Qty").ok(), idx.by_backend(15), "and it reads by column");

        // Only one row was read (a page too large to read whole): the table
        // above it is known, its header row is not. The row is never taken
        // for its own header, so a total is not dropped.
        let part = |row: &str, cells: &[usize]| {
            let mut kept = vec![raw[0].clone(), raw[1].clone()];
            kept[1]["childIds"] = json!([row]);
            kept.extend(cells.iter().map(|&i| raw[i].clone()));
            let mut idx = PageIndex::from_ax(&kept).unwrap();
            let backend = kept[2]["backendDOMNodeId"].as_i64().unwrap();
            let root = idx.by_backend(backend).unwrap();
            idx.subtree = Some(Subtree { root, backend, anchor: "ref".into() });
            (idx, root)
        };
        let (idx, foot) = part("f", &[12, 13, 14]);
        assert!(!idx.is_header_row(foot), "a total row read on its own is data");
        assert_eq!(idx.cell_in_column(foot, "Qty"), Err(ColumnMiss::NoTable), "its table's headers were not read");
        // A part that holds the table has its header row.
        let mut idx = PageIndex::from_ax(&raw).unwrap();
        idx.subtree = Some(Subtree { root: idx.by_backend(2).unwrap(), backend: 2, anchor: "ref".into() });
        assert!(idx.is_header_row(idx.by_backend(3).unwrap()));
    }

    /// Header rows of several levels, and the title of a group of rows.
    #[test]
    fn columns_of_a_two_level_header_are_found_where_they_line_up() {
        // [Name | Contact (spans 2)], [Who | Email | Phone], [Dee | d@ | 555]; then a
        // group title of one `th`, which is data.
        let raw = vec![
            ax("1", "RootWebArea", "", &["t"], Some(1)),
            with_parent(ax("t", "table", "Contacts", &["h", "g", "u", "r"], Some(2)), "1"),
            with_parent(ax("h", "row", "", &["h1", "h2"], Some(3)), "t"),
            with_parent(ax("h1", "columnheader", "Name", &[], Some(4)), "h"),
            with_parent(ax("h2", "columnheader", "Contact", &[], Some(5)), "h"),
            with_parent(ax("g", "row", "", &["g1", "g2", "g3"], Some(6)), "t"),
            with_parent(ax("g1", "columnheader", "Who", &[], Some(7)), "g"),
            with_parent(ax("g2", "columnheader", "Email", &[], Some(8)), "g"),
            with_parent(ax("g3", "columnheader", "Phone", &[], Some(9)), "g"),
            with_parent(ax("u", "row", "", &["u1"], Some(10)), "t"),
            with_parent(ax("u1", "columnheader", "North", &[], Some(11)), "u"),
            with_parent(ax("r", "row", "", &["r1", "r2", "r3"], Some(12)), "t"),
            with_parent(ax("r1", "cell", "Dee", &[], Some(13)), "r"),
            with_parent(ax("r2", "cell", "dee@example.test", &[], Some(14)), "r"),
            with_parent(ax("r3", "cell", "555", &[], Some(15)), "r"),
        ];
        let idx = PageIndex::from_ax(&raw).unwrap();
        let at = |b: i64| idx.by_backend(b).unwrap();
        assert!(idx.is_header_row(at(3)) && idx.is_header_row(at(6)));
        assert!(!idx.is_header_row(at(10)), "a group title is data");
        assert_eq!(idx.cell_in_column(at(12), "Email").ok(), idx.by_backend(14));
        assert_eq!(idx.cell_in_column(at(12), "phone").ok(), idx.by_backend(15));
        assert_eq!(idx.cell_in_column(at(12), "Contact"), Err(ColumnMiss::NoCell), "it spans two columns: not guessed");
        assert_eq!(
            idx.cell_in_column(at(12), "Fax"),
            Err(ColumnMiss::Unknown(vec!["Who".into(), "Email".into(), "Phone".into()])),
            "the names that can be asked for"
        );
    }

    /// A textless cell with one toggle reads as that toggle; a cell with
    /// text, two toggles or none is left to its text.
    #[test]
    fn a_textless_cell_names_its_lone_toggle() {
        let checked = |v: Value, on: &str| {
            let mut v = v;
            v["properties"] = json!([{"name": "checked", "value": {"type": "tristate", "value": on}}]);
            v
        };
        let framed = |v: Value| {
            let mut v = v;
            v["schlubDoc"] = json!(1);
            v
        };
        let raw = vec![
            ax("1", "RootWebArea", "", &["r"], Some(1)),
            with_parent(ax("r", "row", "", &["a", "b", "c", "d", "e", "g", "k"], Some(2)), "1"),
            // A checkbox beside a field, and beside a named image: the cell
            // says more than the box.
            with_parent(ax("g", "cell", "", &["g1", "g2"], Some(20)), "r"),
            with_parent(checked(ax("g1", "checkbox", "Order", &[], Some(21)), "true"), "g"),
            with_parent(ax("g2", "textbox", "Quantity", &[], Some(22)), "g"),
            with_parent(ax("k", "cell", "", &["k1", "k2"], Some(23)), "r"),
            with_parent(checked(ax("k1", "checkbox", "Order", &[], Some(24)), "true"), "k"),
            with_parent(ax("k2", "image", "Overdue", &[], Some(25)), "k"),
            with_parent(ax("a", "cell", "", &["a1"], Some(3)), "r"),
            with_parent(checked(ax("a1", "checkbox", "Paid #1", &[], Some(4)), "true"), "a"),
            with_parent(ax("b", "cell", "", &["b1", "b2"], Some(5)), "r"),
            with_parent(checked(ax("b1", "checkbox", "Yes", &[], Some(6)), "false"), "b"),
            with_parent(checked(ax("b2", "checkbox", "No", &[], Some(7)), "false"), "b"),
            with_parent(ax("c", "cell", "", &["c1", "c2"], Some(8)), "r"),
            with_parent(checked(ax("c1", "checkbox", "Paid", &[], Some(9)), "true"), "c"),
            with_parent(ax("c2", "StaticText", "paid in full", &[], Some(10)), "c"),
            with_parent(ax("d", "cell", "", &["d1"], Some(11)), "r"),
            with_parent(ax("d1", "button", "Open", &[], Some(12)), "d"),
            // A cell holding a frame whose document has one checkbox.
            with_parent(ax("e", "cell", "", &["e1"], Some(13)), "r"),
            with_parent(ax("e1", "Iframe", "", &["e2"], Some(14)), "e"),
            framed(with_parent(ax("e2", "RootWebArea", "", &["e3"], Some(15)), "e1")),
            framed(with_parent(checked(ax("e3", "checkbox", "Agree", &[], Some(16)), "true"), "e2")),
        ];
        let idx = PageIndex::from_ax(&raw).unwrap();
        let cell = |b| idx.by_backend(b).unwrap();
        assert_eq!(idx.lone_toggle(cell(3)), idx.by_backend(4));
        assert_eq!(idx.lone_toggle(cell(5)), None, "two toggles: which one is the cell's is a guess");
        assert_eq!(idx.lone_toggle(cell(8)), None, "a cell with text reads as text");
        assert_eq!(idx.lone_toggle(cell(20)), None, "a field's value is not text, but it is content");
        assert_eq!(idx.lone_toggle(cell(23)), None, "nor is a named image");
        assert_eq!(idx.lone_toggle(cell(11)), None, "a button has no state to read");
        assert_eq!(idx.lone_toggle(cell(13)), None, "a framed document's checkbox is not the cell's");
    }

    #[test]
    fn preorder_ranges_and_text() {
        let idx = PageIndex::from_ax(&rows()).unwrap();
        let roles: Vec<&str> = idx.nodes.iter().map(|n| n.role.as_str()).collect();
        assert_eq!(
            roles,
            ["RootWebArea", "list", "listitem", "StaticText", "button", "StaticText", "listitem", "StaticText", "button", "StaticText"]
        );
        assert_eq!(idx.nodes[2].end, 6);
        assert!(idx.within(4, 2) && !idx.within(8, 2));
        assert_eq!(idx.nodes[2].text, "Order 17 Delete");
        assert_eq!(idx.nodes[1].text, "Order 17 Delete Order 18 Delete");
        assert_eq!(idx.title(), "Orders");
    }

    #[test]
    fn context_tells_identical_buttons_apart_and_follows_recycling() {
        let idx = PageIndex::from_ax(&rows()).unwrap();
        let (a, b) = (idx.by_backend(5).unwrap(), idx.by_backend(8).unwrap());
        assert_ne!(idx.context(a), idx.context(b));
        assert_eq!(idx.place(a, 80).as_deref(), Some("Order 17"));
        // The first row's node is recycled for other data: same backend, same name.
        let mut raw = rows();
        raw[3]["name"]["value"] = json!("Order 42");
        let recycled = PageIndex::from_ax(&raw).unwrap();
        let a2 = recycled.by_backend(5).unwrap();
        assert_eq!(recycled.nodes[a2].name, "Delete");
        assert_ne!(recycled.context(a2), idx.context(a));
    }

    #[test]
    fn containers_keep_their_context_when_their_content_changes() {
        // root > [heading "Orders", list > rows]; adding a row or renaming one
        // must not change the list's identity, but must change the row's.
        let mut raw = rows();
        raw[0]["childIds"] = json!(["h", "2", "b"]);
        raw.push(with_parent(ax("h", "heading", "Orders", &["ht"], Some(90)), "1"));
        raw.push(with_parent(ax("ht", "StaticText", "Orders", &[], Some(91)), "h"));
        raw.push(with_parent(ax("b", "button", "Refresh", &["bt"], Some(92)), "1"));
        raw.push(with_parent(ax("bt", "StaticText", "Refresh", &[], Some(93)), "b"));
        let idx = PageIndex::from_ax(&raw).unwrap();
        let list = idx.by_backend(2).unwrap();
        let row = idx.by_backend(3).unwrap();
        assert_ne!(idx.context(list), 0);
        let mut changed = raw.clone();
        changed[3]["name"]["value"] = json!("Order 99");
        changed[1]["childIds"] = json!(["3"]);
        let idx2 = PageIndex::from_ax(&changed).unwrap();
        assert_eq!(idx2.context(idx2.by_backend(2).unwrap()), idx.context(list));
        // A control next to the list is identified by the heading and other
        // labels around it, never by the list's content.
        let refresh = idx.by_backend(92).unwrap();
        assert_ne!(idx.context(refresh), 0);
        assert_eq!(idx2.context(idx2.by_backend(92).unwrap()), idx.context(refresh));
        // The recycled row (no name of its own) is told apart by its content.
        assert_ne!(idx2.context(idx2.by_backend(3).unwrap()), idx.context(row));
        // All at once says the same as one by one.
        for idx in [&idx, &idx2] {
            let all = idx.sections();
            assert!((0..idx.len()).all(|i| all[i] == idx.section(i)), "{all:?}");
            assert!(all.iter().any(Option::is_some));
        }
        // The button's context is its row's other text, not the other rows.
        let del = idx.by_backend(8).unwrap();
        assert_eq!(idx2.by_backend(8), None);
        let mut renamed_other = raw.clone();
        renamed_other[3]["name"]["value"] = json!("Order 99");
        let idx3 = PageIndex::from_ax(&renamed_other).unwrap();
        assert_eq!(idx3.context(idx3.by_backend(8).unwrap()), idx.context(del));
    }

    #[test]
    fn clocks_do_not_move_identity_but_a_new_section_does() {
        // root > [heading "Order 17", clock "12:00:01", button "Delete"]
        let page = |heading: &str, clock: &str| {
            vec![
                ax("1", "RootWebArea", "Shop", &["h", "c", "b"], Some(1)),
                with_parent(ax("h", "heading", heading, &["ht"], Some(2)), "1"),
                with_parent(ax("ht", "StaticText", heading, &[], Some(3)), "h"),
                with_parent(ax("c", "paragraph", "", &["ct"], Some(4)), "1"),
                with_parent(ax("ct", "StaticText", clock, &[], Some(5)), "c"),
                with_parent(ax("b", "button", "Delete", &["bt"], Some(6)), "1"),
                with_parent(ax("bt", "StaticText", "Delete", &[], Some(7)), "b"),
            ]
        };
        let ctx = |raw: Vec<Value>| {
            let idx = PageIndex::from_ax(&raw).unwrap();
            idx.context(idx.by_backend(6).unwrap())
        };
        let base = ctx(page("Order 17", "12:00:01"));
        assert_ne!(base, 0);
        assert_eq!(ctx(page("Order 17", "12:00:02")), base, "a ticking clock is not part of identity");
        assert_ne!(ctx(page("Order 42", "12:00:01")), base, "the same button now acts on another order");
        let idx = PageIndex::from_ax(&page("Order 17", "x")).unwrap();
        assert_eq!(idx.place(idx.by_backend(6).unwrap(), 80).as_deref(), Some("Order 17"));
    }

    #[test]
    fn values_never_reach_subtree_text() {
        let raw = vec![
            ax("1", "RootWebArea", "", &["2"], Some(1)),
            with_parent(ax("2", "LabelText", "", &["3", "4"], Some(2)), "1"),
            with_parent(ax("3", "StaticText", "City", &[], Some(3)), "2"),
            with_parent(ax("4", "textbox", "City", &["5"], Some(4)), "2"),
            with_parent(ax("5", "generic", "", &["6"], Some(5)), "4"),
            with_parent(ax("6", "StaticText", "secret value", &[], Some(6)), "5"),
        ];
        let idx = PageIndex::from_ax(&raw).unwrap();
        assert_eq!(idx.nodes[0].text, "City");
        assert!(idx.inside_value(5));
        // Typing changes the value, never the field's identity context.
        let before = idx.context(idx.by_backend(4).unwrap());
        let mut typed = raw.clone();
        typed[5]["name"]["value"] = json!("another");
        let idx2 = PageIndex::from_ax(&typed).unwrap();
        assert_eq!(idx2.context(idx2.by_backend(4).unwrap()), before);
    }

    #[test]
    fn malformed_trees_are_bounded() {
        // A child listed twice and a cycle back to the root.
        let raw = vec![ax("1", "RootWebArea", "", &["2", "2", "1"], Some(1)), with_parent(ax("2", "button", "A", &["1"], Some(2)), "1")];
        let idx = PageIndex::from_ax(&raw).unwrap();
        assert_eq!(idx.len(), 2);
        assert!(PageIndex::from_ax(&[]).is_none());
    }

    #[test]
    fn text_nodes_resolve_to_their_element() {
        let idx = PageIndex::from_ax(&rows()).unwrap();
        let t = idx.by_backend(50).unwrap();
        assert_eq!(idx.element_for(t), idx.by_backend(5).unwrap());
        assert_eq!(digest(""), digest(""));
        assert_ne!(digest("a"), digest("b"));
    }
}

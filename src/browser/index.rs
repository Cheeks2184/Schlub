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

/// Table structure roles used by column lookups.
const TABLE_ROLES: &[&str] = &["table", "grid", "treegrid"];
const ROW_ROLES: &[&str] = &["row"];
const CELL_ROLES: &[&str] = &["cell", "gridcell", "columnheader", "rowheader"];

/// Roles whose children are interchangeable items (identity context, see
/// [`PageIndex::context`]).
const COLLECTION_ROLES: &[&str] =
    &["list", "listbox", "grid", "treegrid", "table", "rowgroup", "tree", "menu", "menubar", "tablist", "feed", "radiogroup"];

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

/// One accessibility node.
#[derive(Debug, Clone)]
pub struct AxNode {
    /// DOM backend node, when the AX node maps to one (text boxes do not).
    pub backend: Option<i64>,
    pub role: String,
    /// Whitespace-normalized accessible name, at most [`MAX_NAME`] bytes.
    pub name: String,
    pub ignored: bool,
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
    /// Normalized visible text of the subtree (non-ignored text nodes, excluding
    /// the inside of value-bearing controls), at most [`MAX_TEXT`] bytes.
    pub text: String,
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

/// An indexed tree.
#[derive(Debug, Clone, Default)]
pub struct PageIndex {
    pub nodes: Vec<AxNode>,
    by_backend: HashMap<i64, usize>,
    /// The tree had more than [`MAX_INDEX_NODES`] nodes.
    pub incomplete: bool,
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
        Some(idx)
    }

    /// Fill `text` bottom-up: each node's text is the concatenation of its
    /// children's texts (or its own name for a text node), normalized and capped.
    fn compute_text(&mut self) {
        // Reverse pre-order visits every child before its parent, and siblings
        // last-first; `parts[p]` collects the children's texts in that order.
        let mut parts: Vec<Vec<String>> = vec![Vec::new(); self.nodes.len()];
        for i in (0..self.nodes.len()).rev() {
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
            if let Some(p) = n.parent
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

    /// The cell of row `row` under the column whose header is named `column`
    /// (exactly), for table extraction. Columns are matched by position: the
    /// header row is the first row of the same table that has a `columnheader`,
    /// and a row's cells are its outermost cell-like descendants in order.
    /// Spanning cells (`colspan`) are not modelled; a row whose cell count
    /// differs from the header's answers `None` rather than guess.
    pub fn cell_in_column(&self, row: usize, column: &str) -> Option<usize> {
        let mut table = self.nodes[row].parent;
        while let Some(t) = table {
            if TABLE_ROLES.contains(&self.nodes[t].role.as_str()) {
                break;
            }
            table = self.nodes[t].parent;
        }
        let table = table?;
        let header = (table + 1..self.nodes[table].end).find(|&i| {
            ROW_ROLES.contains(&self.nodes[i].role.as_str()) && self.cells(i).iter().any(|&c| self.nodes[c].role == "columnheader")
        })?;
        let heads = self.cells(header);
        let pos = heads.iter().position(|&c| self.nodes[c].name == column)?;
        let cells = self.cells(row);
        (cells.len() == heads.len()).then(|| cells[pos])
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

    /// Identity context of a node, part of every ref's fingerprint (D11).
    ///
    /// The context is the text *around* the node, never the node's own content
    /// (that would retire a container's ref whenever anything inside it changes):
    ///
    /// - Walk up from the node. At each ancestor, take the text of its *other*
    ///   children (siblings of the path). Stop after two levels that add text,
    ///   or on reaching a collection (list, table, listbox, ...) or a boundary
    ///   (document, main, dialog, form, region, ...). A collection or boundary
    ///   contributes its other children only when nothing nearer did: the items
    ///   of a list are not the context of a button in one of them.
    /// - An unnamed item of a collection (a `listitem`, a table `row`) has no
    ///   name to tell recycled data apart, so its own text is its context.
    ///
    /// For a "Delete" button in a list row the context is the row's other text
    /// ("Order 17"); when a virtual list recycles the row's DOM node for other
    /// data, the digest changes and the button's ref retires. The list itself is
    /// identified by its surroundings (heading, toolbar), so adding a row keeps
    /// its ref. Zero when there is no surrounding text. The dispatch guard's DOM
    /// signature (`sig_js!` in act.rs) follows the same shape.
    pub fn context(&self, i: usize) -> u64 {
        let n = &self.nodes[i];
        if !n.is_text()
            && n.name.is_empty()
            && let Some(p) = n.parent
            && COLLECTION_ROLES.contains(&self.nodes[p].role.as_str())
        {
            return if n.text.is_empty() { 0 } else { digest(&n.text) };
        }
        let mut ctx = String::new();
        let mut levels = 0;
        let (mut c, mut p) = (i, n.parent);
        while let Some(a) = p {
            let role = self.nodes[a].role.as_str();
            let stop = COLLECTION_ROLES.contains(&role) || BOUNDARY_ROLES.contains(&role);
            if stop && !ctx.is_empty() {
                break;
            }
            let before = ctx.len();
            self.other_children_text(a, c, &mut ctx);
            if stop || ctx.len() > MAX_TEXT {
                break;
            }
            if ctx.len() > before {
                levels += 1;
                if levels >= 2 {
                    break;
                }
            }
            (c, p) = (a, self.nodes[a].parent);
        }
        if ctx.is_empty() { 0 } else { digest(&cap(&ctx, MAX_TEXT)) }
    }

    /// Append the texts of `parent`'s direct children other than `skip`.
    fn other_children_text(&self, parent: usize, skip: usize, out: &mut String) {
        let mut k = parent + 1;
        while k < self.nodes[parent].end {
            let t = &self.nodes[k].text;
            if k != skip && !t.is_empty() {
                if !out.is_empty() {
                    out.push(' ');
                }
                out.push_str(t);
                if out.len() > MAX_TEXT {
                    return;
                }
            }
            k = self.nodes[k].end;
        }
    }

    /// A short, human-readable hint of the same context, for ambiguity reports.
    pub fn context_hint(&self, i: usize, max: usize) -> Option<String> {
        let own = &self.nodes[i].text;
        let mut p = self.nodes[i].parent;
        while let Some(a) = p {
            let t = &self.nodes[a].text;
            if t != own && !t.is_empty() {
                return Some(cap_ellipsis(t, max));
            }
            p = self.nodes[a].parent;
        }
        None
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

fn node_from(n: &Value, parent: Option<usize>, depth: usize) -> AxNode {
    let role = n["role"]["value"].as_str().unwrap_or_default().to_string();
    let name = cap(&normalize_ws(n["name"]["value"].as_str().unwrap_or_default()), MAX_NAME);
    let props = n["properties"]
        .as_array()
        .map(|ps| ps.iter().filter_map(|p| Some((p["name"].as_str()?.to_string(), p["value"]["value"].clone()))).collect())
        .unwrap_or_default();
    AxNode {
        backend: n["backendDOMNodeId"].as_i64(),
        role,
        name,
        ignored: n["ignored"] == true,
        parent,
        depth,
        end: 0,
        props,
        label_named: named_by_label(n),
        text: String::new(),
    }
}

/// The name source that actually produced the accessible name: the first source
/// with a value that is not superseded.
fn winning_source(node: &Value) -> Option<&Value> {
    node["name"]["sources"].as_array()?.iter().find(|s| s.get("value").is_some() && s["superseded"] != true)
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
    fn column_lookup_matches_header_positions() {
        // table > [header row: Order | Qty], [row: #1 | 3 (inside a wrapper)], [short row: #2]
        let raw = vec![
            ax("1", "RootWebArea", "", &["t"], Some(1)),
            with_parent(ax("t", "table", "Orders", &["h", "r1", "r2"], Some(2)), "1"),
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
        ];
        let idx = PageIndex::from_ax(&raw).unwrap();
        let r1 = idx.by_backend(6).unwrap();
        let r2 = idx.by_backend(11).unwrap();
        assert_eq!(idx.cell_in_column(r1, "Qty"), idx.by_backend(9), "outermost cell, through wrappers");
        assert_eq!(idx.cell_in_column(r1, "Order"), idx.by_backend(7));
        assert_eq!(idx.cell_in_column(r1, "Price"), None, "unknown header");
        assert_eq!(idx.cell_in_column(r2, "Order"), None, "a row that does not line up is not guessed");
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
        assert_eq!(idx.context_hint(a, 80).as_deref(), Some("Order 17 Delete"));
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
        raw[0]["childIds"] = json!(["h", "2"]);
        raw.push(with_parent(ax("h", "heading", "Orders", &["ht"], Some(90)), "1"));
        raw.push(with_parent(ax("ht", "StaticText", "Orders", &[], Some(91)), "h"));
        let idx = PageIndex::from_ax(&raw).unwrap();
        let list = idx.by_backend(2).unwrap();
        let row = idx.by_backend(3).unwrap();
        assert_ne!(idx.context(list), 0);
        let mut changed = raw.clone();
        changed[3]["name"]["value"] = json!("Order 99");
        changed[1]["childIds"] = json!(["3"]);
        let idx2 = PageIndex::from_ax(&changed).unwrap();
        assert_eq!(idx2.context(idx2.by_backend(2).unwrap()), idx.context(list));
        // The recycled row (no name of its own) is told apart by its content.
        assert_ne!(idx2.context(idx2.by_backend(3).unwrap()), idx.context(row));
        // The button's context is its row's other text, not the other rows.
        let del = idx.by_backend(8).unwrap();
        assert_eq!(idx2.by_backend(8), None);
        let mut renamed_other = raw.clone();
        renamed_other[3]["name"]["value"] = json!("Order 99");
        let idx3 = PageIndex::from_ax(&renamed_other).unwrap();
        assert_eq!(idx3.context(idx3.by_backend(8).unwrap()), idx.context(del));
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

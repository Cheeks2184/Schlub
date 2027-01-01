//! Views, revisions and deltas.
//!
//! A *view* is the ordered list of records an observation returns, determined by a
//! [`ViewSpec`] (kind, text inclusion, scope and depth). Every observation that
//! reads the page stores the complete filtered list as a *revision* (`r<n>`) in a
//! small per-session cache. That cache makes three things exact and cheap:
//!
//! * **paging**: a `cursor` continues the same frozen revision, so pages never mix
//!   two states of the page;
//! * **deltas**: `observe view=delta since=r3` re-reads the page with r3's spec
//!   and returns only what changed. Applying the delta to r3 reproduces the new
//!   revision exactly (see [`apply`]); this is a tested property, not a hope;
//! * **staleness**: a revision from another document, an evicted revision or an
//!   incomplete base is refused explicitly (`stale_view`), never diffed.
//!
//! Records are JSON objects with a `ref`, unique within one view. Identity comes
//! from the ref table (`refs.rs`): a node keeps its ref while its role, name and
//! identity context hold, so a rename or a recycled row shows up as a removal and
//! an addition, never as a silent change of meaning.

use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::Arc;

use serde_json::{Map, Value, json};

use super::index::{PageIndex, cap};
use super::page::Page;
use super::refs::RefTable;

/// Scroll containers that hide content, by DOM backend node: the directions in
/// which more content is reachable by scrolling ("up", "down", "left", "right").
/// The accessibility tree carries no scroll state, so a virtual list that
/// renders 14 of 500 rows looks complete in it; views mark such containers so
/// an agent knows there is more and what to scroll (`scroll` in a record).
/// Read by [`Session::scrollers`](super::session::Session::scrollers).
pub type Scrollers = HashMap<i64, Vec<&'static str>>;

/// What a view needs from the page besides the accessibility tree, read in one
/// pass ([`Session::page_marks`](super::session::Session::page_marks)).
#[derive(Debug, Clone, Default)]
pub struct PageMarks {
    pub scrollers: Scrollers,
    /// Protected fields (passwords, codes, card numbers; `sensitive_js!`) by DOM
    /// backend node. Their values are never shown: records say `protected`.
    pub protected: HashSet<i64>,
    /// Protected fields could not all be identified (too many, or one could
    /// not be mapped to its node): no value is shown at all (fail closed).
    pub withhold_values: bool,
}

impl From<Scrollers> for PageMarks {
    fn from(scrollers: Scrollers) -> PageMarks {
        PageMarks { scrollers, ..PageMarks::default() }
    }
}

/// Records kept per revision. A larger view is stored up to this many records
/// and marked incomplete; deltas from or to it are refused.
pub const MAX_SNAPSHOT_RECORDS: usize = 2000;
/// Revisions kept per session for views the caller asked for.
pub const MAX_REVISIONS: usize = 16;
/// Extra slots for views Schlub stores on its own ([`Snapshot::implicit`]).
/// They may also fill slots the caller's views leave free, but never take one
/// a caller's view holds, so at most `MAX_REVISIONS + IMPLICIT_RESERVE`
/// revisions are kept (PR #17 review: with 16 explicit revisions stored, the
/// first implicit one evicted the oldest of them).
pub const IMPLICIT_RESERVE: usize = 2;
/// Longest name included per record (bytes; cut on a character boundary).
pub const MAX_RECORD_NAME: usize = 200;
/// Longest field value shown per record (bytes, cut with an ellipsis). Values
/// cost tokens on every observation, so they are shorter than names; an agent
/// that needs more reads the field with `extract` or a `textEquals` check.
pub const MAX_RECORD_VALUE: usize = 100;
/// Choices listed on a closed drop-down list's record.
pub const MAX_LISTED_OPTIONS: usize = 20;
/// Longest choice name listed (bytes, cut with an ellipsis).
const MAX_OPTION_NAME: usize = 60;
/// Roles whose current value a view shows (S4a #5): what a person sees in the
/// field, which the accessible name (its label) does not include.
pub const VALUE_ROLES: &[&str] = &["textbox", "searchbox", "combobox", "spinbutton", "slider"];

/// Controls that can be acted on.
pub const INTERACTIVE: &[&str] = &[
    "button",
    "link",
    "textbox",
    "searchbox",
    "checkbox",
    "radio",
    "combobox",
    "listbox",
    "option",
    "menuitem",
    "menuitemcheckbox",
    "menuitemradio",
    "tab",
    "switch",
    "slider",
    "spinbutton",
    "treeitem",
];
/// Context that explains the controls: headings, messages and dialogs.
pub const CONTEXT: &[&str] = &["heading", "alert", "status", "dialog", "alertdialog", "progressbar", "meter", "tooltip"];
/// Containers added by the structure view.
pub const STRUCTURE: &[&str] = &[
    "main",
    "navigation",
    "banner",
    "contentinfo",
    "complementary",
    "region",
    "form",
    "search",
    "list",
    "listitem",
    "table",
    "grid",
    "treegrid",
    "row",
    "cell",
    "gridcell",
    "columnheader",
    "rowheader",
    "tablist",
    "tabpanel",
    "menu",
    "menubar",
    "toolbar",
    "radiogroup",
    "tree",
    "group",
    "article",
    "figure",
];
/// States reported when set. `false` states are omitted.
pub const STATES: &[&str] =
    &["disabled", "checked", "selected", "expanded", "required", "readonly", "focused", "invalid", "pressed", "busy"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ViewKind {
    /// Flat records in document order.
    Semantic,
    /// Records plus their containers, each with a nesting `depth`.
    Structure,
}

impl ViewKind {
    pub fn as_str(self) -> &'static str {
        match self {
            ViewKind::Semantic => "semantic",
            ViewKind::Structure => "structure",
        }
    }
}

/// What a view contains. Two revisions are comparable only with equal specs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ViewSpec {
    pub kind: ViewKind,
    /// Include static text records too (`interactive: false`).
    pub include_text: bool,
    /// Ref of the scope element, or `None` for the whole document.
    pub scope: Option<String>,
    /// Deepest nesting included (structure view; 0 = top level only).
    pub depth: Option<u32>,
}

impl ViewSpec {
    /// What a comparison of two such views leaves out, said in every delta and
    /// every unmet `changedSince`. Without it "unchanged" reads as "the page
    /// shows nothing new", which these records cannot support: a refusal in a
    /// plain sentence changes no control, heading or status region.
    pub fn not_compared(&self) -> &'static str {
        if self.include_text {
            "Compares this view's records only. Some page text, such as plain table cells, is not among them: `observe` with view \"text\" shows all visible text."
        } else {
            "Compares controls, headings and status regions only, not plain text: `observe` with view \"text\" shows what the page says."
        }
    }
}

/// One stored revision.
#[derive(Debug, Clone)]
pub struct Snapshot {
    pub rev: u64,
    /// Loader ID of the document the records were read from.
    pub loader: String,
    pub spec: ViewSpec,
    pub records: Vec<Value>,
    /// False when the view was larger than [`MAX_SNAPSHOT_RECORDS`].
    pub complete: bool,
    /// Stored by Schlub on its own (the view of what a scroll-to-find found,
    /// usability pass), not asked for by the caller. Such a view never becomes
    /// the default base of a delta or the revision `events` reports
    /// ([`ViewCache::latest`]), and is evicted before the caller's own views,
    /// so an answer the caller did not ask for never changes what its later
    /// requests compare against.
    pub implicit: bool,
    /// What the view leaves out by design, when it says so (S13b, behind
    /// `page-view`): see `page::left_out`.
    pub left_out: Option<Value>,
}

/// A stored page view: the whole page as lines (S13b, `super::page`).
#[derive(Debug, Clone)]
pub struct StoredPage {
    pub rev: u64,
    pub loader: String,
    /// Ref of the element it was limited to.
    pub scope: Option<String>,
    pub page: Arc<Page>,
    /// Roughly what it holds in memory.
    bytes: usize,
}

/// Page views kept per session, and the most they may hold together. The
/// newest is always kept: [`super::page::MAX_PAGE_HELD`] bounds it.
const MAX_PAGES: usize = 4;
const MAX_PAGES_BYTES: usize = 24 * 1024 * 1024;

/// Decide whether node `i` is a record of `spec`, and with which role label.
fn wanted(idx: &PageIndex, i: usize, spec: &ViewSpec, marks: &PageMarks) -> Option<&'static str> {
    let n = &idx.nodes[i];
    let backend = n.backend?;
    // A container that hides content behind scrolling is always a record, in
    // every record view and even when the accessibility tree ignores it: it is
    // the only sign that more rows exist and the handle to scroll them.
    if marks.scrollers.contains_key(&backend) && !n.is_text() {
        return Some(INTERACTIVE.iter().chain(CONTEXT).chain(STRUCTURE).find(|r| **r == n.role).copied().unwrap_or("scrollable"));
    }
    if n.ignored {
        return None;
    }
    let role = n.role.as_str();
    // The options of a closed drop-down list cannot be clicked (S3 baseline T4:
    // two runs spent ten seconds each on one). Their names are listed on the
    // list's own record instead, and `select` chooses them (S4a #8).
    if role == "option" && closed_list(idx, i).is_some() {
        return None;
    }
    // An embedded document's boundary: its content follows it (S4b).
    if role == "Iframe" {
        return Some("frame");
    }
    if let Some(r) = INTERACTIVE.iter().chain(CONTEXT).find(|r| **r == role) {
        return Some(r);
    }
    if role == "img" && !n.name.is_empty() {
        return Some("img");
    }
    if spec.kind == ViewKind::Structure
        && let Some(r) = STRUCTURE.iter().find(|r| **r == role)
    {
        // Unnamed regions and groups are layout wrappers, not structure.
        if matches!(role, "region" | "group" | "form") && n.name.is_empty() {
            return None;
        }
        return Some(r);
    }
    if spec.include_text && n.is_text() && !n.name.is_empty() && !idx.inside_value(i) && !named_by_ancestor(idx, i) {
        return Some("text");
    }
    None
}

/// Roles whose accessible name is computed from their content (ARIA "name
/// from content"). Text inside them is already part of their name.
const NAME_FROM_CONTENT: &[&str] = &[
    "button",
    "link",
    "heading",
    "cell",
    "gridcell",
    "columnheader",
    "rowheader",
    "option",
    "tab",
    "menuitem",
    "menuitemcheckbox",
    "menuitemradio",
    "treeitem",
    "checkbox",
    "radio",
    "switch",
    "tooltip",
];

/// Is this text already carried by the name of its nearest named ancestor?
/// Text inside a button, link or heading repeats that record's name, so it is
/// left out of text views. For other named ancestors (a region labelled by an
/// attribute, say) only an exact repeat is dropped: a word that merely occurs
/// in a container's label is still real, separate content.
fn named_by_ancestor(idx: &PageIndex, i: usize) -> bool {
    let text = &idx.nodes[i].name;
    let mut p = idx.nodes[i].parent;
    while let Some(a) = p {
        let n = &idx.nodes[a];
        // A message record shows its text already (see `MESSAGE_ROLES`).
        if !n.ignored && n.name.is_empty() && MESSAGE_ROLES.contains(&n.role.as_str()) && !n.text.is_empty() {
            return n.text.contains(text.as_str());
        }
        if !n.ignored && !n.name.is_empty() && !n.is_text() {
            return n.name == *text || (NAME_FROM_CONTENT.contains(&n.role.as_str()) && n.name.contains(text.as_str()));
        }
        p = n.parent;
    }
    false
}

/// Build the records of `spec` from an index. `scope` is the index of the scope
/// node (already resolved). Refs are issued or reused through `refs`.
pub fn build(
    idx: &PageIndex,
    spec: &ViewSpec,
    scope: Option<usize>,
    loader: &str,
    marks: &PageMarks,
    refs: &mut RefTable,
) -> (Vec<Value>, bool) {
    let range = match scope {
        Some(s) => s..idx.nodes[s].end,
        None => 0..idx.len(),
    };
    let mut out = Vec::new();
    // Ends of the emitted records that enclose the current position, for depth.
    let mut open: Vec<usize> = Vec::new();
    // Index node of each record, for annotations made once the view is known.
    let mut nodes: Vec<usize> = Vec::new();
    let mut complete = !idx.incomplete;
    for i in range {
        let Some(role) = wanted(idx, i, spec, marks) else { continue };
        while open.last().is_some_and(|&end| i >= end) {
            open.pop();
        }
        let depth = open.len() as u32;
        if spec.depth.is_some_and(|d| depth > d) {
            continue;
        }
        if out.len() >= MAX_SNAPSHOT_RECORDS {
            complete = false;
            break;
        }
        let n = &idx.nodes[i];
        let backend = n.backend.expect("wanted() requires a backend");
        let r = refs.alias(loader, backend, &n.role, &n.name, idx.context(i), idx.subtree.as_ref().map(|s| s.backend));
        let mut rec = record(idx, i, role, &r, (spec.kind == ViewKind::Structure).then_some(depth));
        annotate_frame(idx, i, &mut rec);
        annotate_field(idx, i, role, backend, marks, &mut rec);
        if let Some(dirs) = marks.scrollers.get(&backend) {
            rec.as_object_mut().expect("records are objects").insert("scroll".into(), json!(dirs));
        }
        out.push(rec);
        nodes.push(i);
        if spec.kind == ViewKind::Structure {
            open.push(n.end);
        }
    }
    mark_duplicates(idx, &mut out, &nodes);
    (out, complete)
}

/// The records of a view, for telling what it leaves out (`page::left_out`).
#[derive(Debug, Default)]
pub struct Shown {
    pub nodes: HashSet<usize>,
}

impl Shown {
    /// Are these words in what a record shows, of `a` or of anything around it?
    /// For text a stylesheet writes, which has no node of its own.
    pub fn repeats(&self, idx: &PageIndex, a: usize, words: &str) -> bool {
        let mut at = Some(a);
        while let Some(a) = at {
            let n = &idx.nodes[a];
            let said = if n.name.is_empty() && MESSAGE_ROLES.contains(&n.role.as_str()) { &n.text } else { &n.name };
            if self.nodes.contains(&a) && cap(said, MAX_RECORD_NAME).contains(words) {
                return true;
            }
            at = n.parent;
        }
        false
    }

    /// Are these words in what record `a` shows as its name?
    pub fn named(&self, idx: &PageIndex, a: usize, words: &str) -> bool {
        self.nodes.contains(&a) && cap(&idx.nodes[a].name, MAX_RECORD_NAME).contains(words)
    }

    /// Does a record say text node `i`: as a record of its own, or in the words
    /// of a record around it, as far as a record shows them?
    pub fn says(&self, idx: &PageIndex, i: usize) -> bool {
        let n = &idx.nodes[i];
        if self.nodes.contains(&i) {
            return true;
        }
        let words = if n.is_text() { &n.name } else { &n.text };
        let mut p = n.parent;
        while let Some(a) = p {
            if self.nodes.contains(&a) {
                let r = &idx.nodes[a];
                let said = if r.name.is_empty() && MESSAGE_ROLES.contains(&r.role.as_str()) { &r.text } else { &r.name };
                if cap(said, MAX_RECORD_NAME).contains(words.as_str()) {
                    return true;
                }
            }
            p = idx.nodes[a].parent;
        }
        false
    }
}

/// A text with its spaces as names have them.
pub fn spaced(s: &str) -> String {
    crate::protocol::request::normalize_ws(s)
}

/// The records [`build`] would make: the same filter, depth and limit.
pub fn shown(idx: &PageIndex, spec: &ViewSpec, scope: Option<usize>, marks: &PageMarks) -> Shown {
    let range = match scope {
        Some(s) => s..idx.nodes[s].end,
        None => 0..idx.len(),
    };
    let mut out = Shown::default();
    let mut open: Vec<usize> = Vec::new();
    for i in range {
        if wanted(idx, i, spec, marks).is_some() {
            while open.last().is_some_and(|&end| i >= end) {
                open.pop();
            }
            if spec.depth.is_some_and(|d| open.len() as u32 > d) {
                continue;
            }
            if out.nodes.len() >= MAX_SNAPSHOT_RECORDS {
                break;
            }
            if spec.kind == ViewKind::Structure {
                open.push(idx.nodes[i].end);
            }
            out.nodes.insert(i);
        }
    }
    out
}

/// Longest `in` hint on a record (bytes, cut with an ellipsis).
const MAX_PLACE: usize = 60;

/// Controls that look the same in a flat list ("Edit", "Edit", "Edit") are
/// useless to an agent until it knows which is which, which otherwise costs a
/// structure read. Records whose role and name occur more than once in the
/// view get `in`: their row's other text or their section's heading
/// ([`PageIndex::place`]). Derived from the view alone, so a delta reproduces
/// it exactly.
fn mark_duplicates(idx: &PageIndex, out: &mut [Value], nodes: &[usize]) {
    let mut seen: HashMap<(&str, &str), u32> = HashMap::new();
    for rec in out.iter() {
        if let (Some(role), Some(name)) = (rec["role"].as_str(), rec["name"].as_str())
            && role != "text"
        {
            *seen.entry((role, name)).or_default() += 1;
        }
    }
    let dupes: Vec<bool> = out
        .iter()
        .map(|rec| matches!((rec["role"].as_str(), rec["name"].as_str()), (Some(r), Some(n)) if seen.get(&(r, n)).is_some_and(|c| *c > 1)))
        .collect();
    for ((rec, &i), dup) in out.iter_mut().zip(nodes).zip(dupes) {
        if dup && let Some(place) = idx.place(i, MAX_PLACE) {
            rec.as_object_mut().expect("records are objects").insert("in".into(), json!(place));
        }
    }
}

/// Message roles whose content is the point: a status line ("Saved"), an alert
/// or a tooltip is usually unnamed, and a record without its words would tell
/// an agent nothing and hide the change an action caused. Such records carry
/// their visible text as `text` (capped like names).
const MESSAGE_ROLES: &[&str] = &["status", "alert", "tooltip"];

fn record(idx: &PageIndex, i: usize, role: &str, r: &str, depth: Option<u32>) -> Value {
    let n = &idx.nodes[i];
    let mut rec = Map::new();
    rec.insert("ref".into(), json!(r));
    rec.insert("role".into(), json!(role));
    if !n.name.is_empty() {
        let name = cap(&n.name, MAX_RECORD_NAME);
        let name = if name.len() < n.name.len() { format!("{name}…") } else { name };
        rec.insert("name".into(), json!(name));
    } else if MESSAGE_ROLES.contains(&role) && !n.text.is_empty() {
        let text = cap(&n.text, MAX_RECORD_NAME);
        let text = if text.len() < n.text.len() { format!("{text}…") } else { text };
        rec.insert("text".into(), json!(text));
    }
    if let Some(d) = depth {
        rec.insert("depth".into(), json!(d));
    }
    let mut states = Map::new();
    for (pname, pval) in &n.props {
        if pname == "level" {
            rec.insert("level".into(), pval.clone());
        } else if STATES.contains(&pname.as_str()) && !(pval == &Value::Bool(false) || pval == "false") {
            states.insert(pname.clone(), pval.clone());
        } else if pname == "expanded" && role == "button" {
            // A button that opens a section or menu says when it is closed:
            // what it controls is not in the view until it is opened
            // (held-out evaluation, H04: a closed section read as an empty
            // heading). Chrome sets `expanded` only on controls that expand.
            // Other false states stay omitted to keep views short.
            states.insert(pname.clone(), json!(false));
        }
    }
    if !states.is_empty() {
        rec.insert("states".into(), Value::Object(states));
    }
    Value::Object(rec)
}

/// The closed drop-down list an option belongs to: its nearest `combobox`
/// ancestor (a native `<select>`, or an ARIA combobox that owns its options)
/// when that list is not expanded. A list box ancestor in between means the
/// options are shown (`<select multiple>`, an open popup).
pub fn closed_list(idx: &PageIndex, i: usize) -> Option<usize> {
    let mut cur = idx.nodes[i].parent;
    for _ in 0..4 {
        let p = cur?;
        match idx.nodes[p].role.as_str() {
            "combobox" => return (!idx.nodes[p].flag("expanded")).then_some(p),
            "listbox" | "dialog" | "grid" | "tree" | "menu" | "RootWebArea" => return None,
            _ => cur = idx.nodes[p].parent,
        }
    }
    None
}

/// Frame annotations (S4b): a record inside a frame names its frame
/// (`frame`), and a `frame` record (the `<iframe>`) names the frame it holds,
/// its origin and whether it is sandboxed into an opaque origin, or that the
/// browser refused to load it (`blocked`: the request policy refused its site,
/// or it failed to load). An `<iframe>` whose document could not be read has
/// no handle.
fn annotate_frame(idx: &PageIndex, i: usize, rec: &mut Value) {
    let m = rec.as_object_mut().expect("records are objects");
    if let Some(f) = idx.frame_of(i) {
        m.insert("frame".into(), json!(f.handle));
    }
    if idx.nodes[i].role == "Iframe" && idx.missing_frames && idx.frame_held_by(i).is_none() {
        // Left out of this read (frame limits, or a frame that kept loading
        // new documents while it was read): its content is not in the view.
        m.insert("unread".into(), json!(true));
    }
    if idx.nodes[i].role == "Iframe"
        && let Some(f) = idx.frame_held_by(i)
    {
        m.insert("holds".into(), json!(f.handle));
        if f.blocked {
            m.insert("blocked".into(), json!(true));
        } else {
            m.insert("origin".into(), json!(f.origin));
            if f.opaque {
                m.insert("sandboxed".into(), json!(true));
            }
        }
    }
}

/// What a view may say about a field's current value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FieldValue<'a> {
    Empty,
    Shown(&'a str),
    /// A protected field: its value is never shown.
    Protected,
    /// There is a value, and whether it is protected cannot be told.
    Withheld,
}

/// The one rule for showing a field's value, for every view.
///
/// Protected fields are found in the top document only (`page_marks`), so a
/// value inside a frame is withheld: an unmarked password field there must not
/// show its value (fail closed, S4b). So is every value when the protected
/// fields could not all be identified.
pub fn shown_value<'a>(idx: &'a PageIndex, i: usize, backend: i64, marks: &PageMarks) -> FieldValue<'a> {
    let n = &idx.nodes[i];
    // Chrome reports no value for a native drop-down list: its value is the
    // selected option's name.
    let value = match n.value.as_str() {
        "" if n.role == "combobox" => (i + 1..n.end)
            .find(|&k| idx.nodes[k].role == "option" && idx.nodes[k].flag("selected"))
            .map_or("", |k| idx.nodes[k].name.as_str()),
        v => v,
    };
    if marks.protected.contains(&backend) {
        FieldValue::Protected
    } else if value.is_empty() {
        FieldValue::Empty
    } else if marks.withhold_values || n.doc != 0 {
        FieldValue::Withheld
    } else {
        FieldValue::Shown(value)
    }
}

/// The choices of a closed drop-down list: up to [`MAX_LISTED_OPTIONS`] nodes
/// and how many more there are.
pub fn options_of(idx: &PageIndex, i: usize) -> (Vec<usize>, usize) {
    let (mut found, mut more) = (Vec::new(), 0usize);
    for k in i + 1..idx.nodes[i].end {
        let o = &idx.nodes[k];
        if o.role != "option" || o.ignored || closed_list(idx, k) != Some(i) {
            continue;
        }
        if found.len() < MAX_LISTED_OPTIONS {
            found.push(k);
        } else {
            more += 1;
        }
    }
    (found, more)
}

/// The name of a choice as a list of them has it.
pub fn option_name(name: &str) -> String {
    let short = cap(name, MAX_OPTION_NAME);
    if short.len() < name.len() { format!("{short}…") } else { short }
}

/// Field state the accessible name leaves out (S4a #5): the current `value`
/// of a text field or list, or `protected: true` instead for a protected field
/// (whose value is never read into a view); and for a closed drop-down list,
/// the `options` a `select` can choose from (their own records are withheld,
/// see `wanted`). Values are page content, capped at [`MAX_RECORD_VALUE`].
fn annotate_field(idx: &PageIndex, i: usize, role: &str, backend: i64, marks: &PageMarks, rec: &mut Value) {
    let n = &idx.nodes[i];
    let m = rec.as_object_mut().expect("records are objects");
    if VALUE_ROLES.contains(&role) {
        match shown_value(idx, i, backend, marks) {
            FieldValue::Protected => {
                m.insert("protected".into(), json!(true));
            }
            FieldValue::Shown(value) => {
                let v = cap(value, MAX_RECORD_VALUE);
                let v = if v.len() < value.len() { format!("{v}…") } else { v };
                m.insert("value".into(), json!(v));
            }
            // Records have never said that a value was left out here; the
            // page view does.
            FieldValue::Withheld | FieldValue::Empty => {}
        }
    }
    if role == "combobox" && !n.flag("expanded") {
        let (found, more) = options_of(idx, i);
        let names: Vec<String> = found.iter().map(|o| option_name(&idx.nodes[*o].name)).collect();
        if !names.is_empty() {
            m.insert("options".into(), json!(names));
            if more > 0 {
                m.insert("moreOptions".into(), json!(more));
            }
        }
    }
}

pub fn ref_of(rec: &Value) -> &str {
    rec["ref"].as_str().unwrap_or_default()
}

// ---------------------------------------------------------------------------
// Deltas
// ---------------------------------------------------------------------------

/// The difference between two complete views with the same spec.
///
/// Reconstruction ([`apply`]): drop `removed` and the `moved` refs from the base;
/// replace each `changed` record by ref; then insert `added` and `moved` entries
/// in ascending `at` order, each at index `at` of the new view. Records not
/// mentioned keep their relative order, which is what makes this exact.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Delta {
    pub removed: Vec<String>,
    /// Full new records (same ref, different content).
    pub changed: Vec<Value>,
    /// `(at, record)`, ascending.
    pub added: Vec<(usize, Value)>,
    /// `(at, ref)`, ascending.
    pub moved: Vec<(usize, String)>,
}

impl Delta {
    pub fn is_empty(&self) -> bool {
        self.removed.is_empty() && self.changed.is_empty() && self.added.is_empty() && self.moved.is_empty()
    }

    /// Wire form (without base/revision, which the caller adds). Empty lists are
    /// omitted to save tokens; [`Delta::from_json`] reads them as empty.
    pub fn to_json(&self) -> Value {
        let mut out = Map::new();
        if !self.removed.is_empty() {
            out.insert("removed".into(), json!(self.removed));
        }
        if !self.changed.is_empty() {
            out.insert("changed".into(), json!(self.changed));
        }
        if !self.added.is_empty() {
            let added: Vec<Value> = self
                .added
                .iter()
                .map(|(at, r)| {
                    let mut r = r.clone();
                    r["at"] = json!(at);
                    r
                })
                .collect();
            out.insert("added".into(), json!(added));
        }
        if !self.moved.is_empty() {
            out.insert("moved".into(), json!(self.moved.iter().map(|(at, r)| json!({"ref": r, "at": at})).collect::<Vec<_>>()));
        }
        Value::Object(out)
    }

    /// Number of entries (removed, changed, added and moved).
    pub fn len(&self) -> usize {
        self.removed.len() + self.changed.len() + self.added.len() + self.moved.len()
    }

    /// Parse the wire form produced by [`Delta::to_json`] (used by tests and the
    /// gate's independent reconstruction check).
    pub fn from_json(v: &Value) -> Option<Delta> {
        v.as_object()?;
        let empty = Vec::new();
        let list = |k: &str| -> Option<&Vec<Value>> {
            match v.get(k) {
                None => Some(&empty),
                Some(x) => x.as_array(),
            }
        };
        let removed = list("removed")?.iter().map(|x| x.as_str().map(str::to_string)).collect::<Option<Vec<_>>>()?;
        let changed = list("changed")?.clone();
        let mut added = Vec::new();
        for a in list("added")? {
            let at = a["at"].as_u64()? as usize;
            let mut r = a.clone();
            r.as_object_mut()?.remove("at");
            added.push((at, r));
        }
        let mut moved = Vec::new();
        for m in list("moved")? {
            moved.push((m["at"].as_u64()? as usize, m["ref"].as_str()?.to_string()));
        }
        Some(Delta { removed, changed, added, moved })
    }
}

/// Compute the delta from `base` to `new`. Both must have unique refs.
pub fn diff(base: &[Value], new: &[Value]) -> Delta {
    let base_pos: HashMap<&str, usize> = base.iter().enumerate().map(|(i, r)| (ref_of(r), i)).collect();
    let new_pos: HashMap<&str, usize> = new.iter().enumerate().map(|(i, r)| (ref_of(r), i)).collect();
    let removed: Vec<String> = base.iter().map(ref_of).filter(|r| !new_pos.contains_key(r)).map(str::to_string).collect();
    // Records in both, in base order, with their new positions. The records that
    // keep their relative order are a longest increasing subsequence of the new
    // positions; everything else in common has moved.
    let common: Vec<(usize, usize)> = base.iter().enumerate().filter_map(|(bi, r)| new_pos.get(ref_of(r)).map(|&ni| (bi, ni))).collect();
    let stable = lis(&common.iter().map(|&(_, ni)| ni).collect::<Vec<_>>());
    let mut is_stable = vec![false; new.len()];
    for k in stable {
        is_stable[common[k].1] = true;
    }
    let mut changed = Vec::new();
    let mut added = Vec::new();
    let mut moved = Vec::new();
    for (ni, rec) in new.iter().enumerate() {
        match base_pos.get(ref_of(rec)) {
            None => added.push((ni, rec.clone())),
            Some(&bi) => {
                if base[bi] != *rec {
                    changed.push(rec.clone());
                }
                if !is_stable[ni] {
                    moved.push((ni, ref_of(rec).to_string()));
                }
            }
        }
    }
    Delta { removed, changed, added, moved }
}

/// Indices (into `xs`) of one longest strictly increasing subsequence.
fn lis(xs: &[usize]) -> Vec<usize> {
    // Patience sorting with predecessor links, O(n log n).
    let mut tails: Vec<usize> = Vec::new(); // indices into xs
    let mut prev: Vec<Option<usize>> = vec![None; xs.len()];
    for i in 0..xs.len() {
        let pos = tails.partition_point(|&t| xs[t] < xs[i]);
        if pos > 0 {
            prev[i] = Some(tails[pos - 1]);
        }
        if pos == tails.len() {
            tails.push(i);
        } else {
            tails[pos] = i;
        }
    }
    let mut out = Vec::with_capacity(tails.len());
    let mut cur = tails.last().copied();
    while let Some(i) = cur {
        out.push(i);
        cur = prev[i];
    }
    out.reverse();
    out
}

/// Apply a delta to a base view. Returns `None` if the delta does not fit the
/// base (unknown refs, out-of-range positions): a reconstruction that cannot be
/// exact is refused rather than approximated.
pub fn apply(base: &[Value], d: &Delta) -> Option<Vec<Value>> {
    let gone: std::collections::HashSet<&str> =
        d.removed.iter().map(String::as_str).chain(d.moved.iter().map(|(_, r)| r.as_str())).collect();
    let mut by_ref: HashMap<&str, &Value> = base.iter().map(|r| (ref_of(r), r)).collect();
    for r in &d.removed {
        by_ref.remove(r.as_str())?;
    }
    let changed: HashMap<&str, &Value> = d.changed.iter().map(|r| (ref_of(r), r)).collect();
    let mut out: Vec<Value> = base
        .iter()
        .filter(|r| !gone.contains(ref_of(r)))
        .map(|r| changed.get(ref_of(r)).map(|c| (*c).clone()).unwrap_or_else(|| r.clone()))
        .collect();
    // Merge the two ascending insertion lists.
    let mut inserts: Vec<(usize, Value)> = d.added.clone();
    for (at, r) in &d.moved {
        let rec = changed.get(r.as_str()).copied().or_else(|| by_ref.get(r.as_str()).copied())?;
        inserts.push((*at, rec.clone()));
    }
    inserts.sort_by_key(|(at, _)| *at);
    for (at, rec) in inserts {
        if at > out.len() {
            return None;
        }
        out.insert(at, rec);
    }
    Some(out)
}

// ---------------------------------------------------------------------------
// Revision cache and paging
// ---------------------------------------------------------------------------

/// The `stale_view` message for a revision this tab does not hold.
///
/// The usability pass found most such refusals (112 of 119 in the pre-S6
/// benchmark) were revisions an agent made up, usually `r1`, after reading
/// the page only with `find`, which issues none. Saying where revisions come
/// from, and what to expect instead, removes the guess rather than inviting
/// another one; no revision number is suggested.
pub fn unknown_revision(rev: u64, issued: bool) -> String {
    if issued {
        format!("Revision r{rev} is too old to compare: this tab keeps only its recent revisions. Observe again and use the new revision.")
    } else {
        format!(
            "Revision r{rev} was never issued on this tab. Revisions come only from observe answers (semantic or structure view); find answers have none. \
             To check what an action did, expect what should change instead, such as textEquals, visible or hidden on a target."
        )
    }
}

/// Why a stored view cannot be used.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unusable {
    /// Never issued, or evicted from the cache.
    Unknown,
    /// From a document that has since been replaced.
    OtherDocument,
    /// The base was larger than the stored limit.
    Incomplete,
}

#[derive(Debug, Default)]
pub struct ViewCache {
    last_rev: u64,
    snaps: VecDeque<Snapshot>,
    pages: VecDeque<StoredPage>,
}

impl ViewCache {
    /// Store a view and return its revision number. An identical view of the same
    /// document and spec as the newest such revision reuses that revision, so an
    /// unchanged page keeps its revision.
    pub fn store(&mut self, loader: &str, spec: &ViewSpec, records: Vec<Value>, complete: bool) -> u64 {
        self.store_as(loader, spec, records, complete, false)
    }

    /// [`ViewCache::store`] for a view Schlub reads on its own (see
    /// [`Snapshot::implicit`]).
    pub fn store_implicit(&mut self, loader: &str, spec: &ViewSpec, records: Vec<Value>, complete: bool) -> u64 {
        self.store_as(loader, spec, records, complete, true)
    }

    fn store_as(&mut self, loader: &str, spec: &ViewSpec, records: Vec<Value>, complete: bool, implicit: bool) -> u64 {
        if let Some(s) = self.snaps.iter_mut().rev().find(|s| s.loader == loader && s.spec == *spec)
            && s.complete == complete
            && s.records == records
        {
            // The caller asking for a view Schlub already stored makes it
            // theirs; it then counts against the caller's revisions.
            let rev = s.rev;
            if s.implicit && !implicit {
                s.implicit = false;
                self.evict_explicit(Some(rev));
            }
            return rev;
        }
        self.last_rev += 1;
        if !implicit {
            self.evict_explicit(None);
        }
        // Over the total bound, the oldest view Schlub stored on its own goes:
        // the caller's views are at most `MAX_REVISIONS`, so one exists.
        if self.snaps.len() >= MAX_REVISIONS + IMPLICIT_RESERVE
            && let Some(i) = self.snaps.iter().position(|s| s.implicit)
        {
            self.snaps.remove(i);
        }
        self.snaps.push_back(Snapshot {
            rev: self.last_rev,
            loader: loader.to_string(),
            spec: spec.clone(),
            records,
            complete,
            implicit,
            left_out: None,
        });
        self.last_rev
    }

    /// Note on a stored view what it leaves out.
    /// (`None`: nothing). An unchanged view keeps its revision while the texts
    /// around its records come and go, so every reading says it anew.
    pub fn note_left_out(&mut self, rev: u64, what: Option<Value>) {
        if let Some(s) = self.snaps.iter_mut().find(|s| s.rev == rev) {
            s.left_out = what;
        }
    }

    /// Store a page view. Reading an unchanged page again keeps its revision,
    /// as for the record views.
    pub fn store_page(&mut self, loader: &str, scope: Option<String>, page: Page) -> StoredPage {
        if let Some(s) = self.pages.iter().rev().find(|s| s.loader == loader && s.scope == scope)
            && *s.page == page
        {
            return s.clone();
        }
        self.last_rev += 1;
        let bytes = page.size();
        let s = StoredPage { rev: self.last_rev, loader: loader.to_string(), scope, page: Arc::new(page), bytes };
        self.pages.push_back(s.clone());
        while self.pages.len() > 1 && (self.pages.len() > MAX_PAGES || self.pages.iter().map(|p| p.bytes).sum::<usize>() > MAX_PAGES_BYTES)
        {
            self.pages.pop_front();
        }
        s
    }

    pub fn page(&self, rev: u64) -> Option<&StoredPage> {
        self.pages.iter().find(|p| p.rev == rev)
    }

    /// Make room for one more of the caller's views: while `MAX_REVISIONS` or
    /// more are kept besides `keep` (a view just made the caller's, which
    /// itself takes the room), the oldest goes.
    fn evict_explicit(&mut self, keep: Option<u64>) {
        let theirs = |s: &Snapshot| !s.implicit && Some(s.rev) != keep;
        while self.snaps.iter().filter(|s| theirs(s)).count() >= MAX_REVISIONS {
            let Some(i) = self.snaps.iter().position(theirs) else { return };
            self.snaps.remove(i);
        }
    }

    /// Whether `rev` was ever issued on this tab (it may since have been
    /// evicted). Tells an invented revision from an old one.
    pub fn issued(&self, rev: u64) -> bool {
        rev >= 1 && rev <= self.last_rev
    }

    pub fn get(&self, rev: u64) -> Option<&Snapshot> {
        self.snaps.iter().find(|s| s.rev == rev)
    }

    /// A stored revision usable as a base in document `loader`.
    pub fn base(&self, rev: u64, loader: &str) -> Result<&Snapshot, Unusable> {
        let s = self.get(rev).ok_or(Unusable::Unknown)?;
        if s.loader != loader {
            return Err(Unusable::OtherDocument);
        }
        if !s.complete {
            return Err(Unusable::Incomplete);
        }
        Ok(s)
    }

    /// The newest revision of the current document (any spec), used as the
    /// default base of `act return=delta`.
    pub fn latest(&self, loader: &str) -> Option<&Snapshot> {
        self.snaps.iter().rev().find(|s| s.loader == loader && !s.implicit)
    }

    /// The newest complete whole-page revision of document `loader`.
    pub fn newest_whole(&self, loader: &str) -> Option<&Snapshot> {
        self.snaps.iter().rev().find(|s| s.loader == loader && s.spec.scope.is_none() && s.complete && !s.implicit)
    }
}

/// Parse `r<n>`.
pub fn parse_rev(s: &str) -> Option<u64> {
    s.strip_prefix('r')?.parse().ok()
}

/// Parse a cursor `r<n>+<offset>`.
pub fn parse_cursor(s: &str) -> Option<(u64, usize)> {
    let (r, o) = s.split_once('+')?;
    Some((parse_rev(r)?, o.parse().ok()?))
}

/// One page of records within byte and count budgets. Returns the page and the
/// offset of the first record not included (`None` when the view is exhausted).
/// `Err(())` when not even one record fits.
#[allow(clippy::result_unit_err)]
pub fn page(records: &[Value], offset: usize, max_bytes: usize, max_nodes: usize) -> Result<(Vec<Value>, Option<usize>), ()> {
    let mut used = 0usize;
    let mut out = Vec::new();
    for (k, rec) in records.iter().enumerate().skip(offset) {
        let size = serde_json::to_string(rec).map(|s| s.len() + 1).unwrap_or(usize::MAX);
        if out.len() >= max_nodes || used + size > max_bytes {
            if out.is_empty() {
                return Err(());
            }
            return Ok((out, Some(k)));
        }
        used += size;
        out.push(rec.clone());
    }
    Ok((out, None))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::browser::index::tests::rows;

    fn spec() -> ViewSpec {
        ViewSpec { kind: ViewKind::Semantic, include_text: false, scope: None, depth: None }
    }

    fn rec(r: &str, name: &str) -> Value {
        json!({"ref": r, "role": "button", "name": name})
    }

    /// Small deterministic PRNG for the property tests (xorshift64*).
    struct Rng(u64);
    impl Rng {
        fn next(&mut self) -> u64 {
            self.0 ^= self.0 >> 12;
            self.0 ^= self.0 << 25;
            self.0 ^= self.0 >> 27;
            self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
        }
        fn below(&mut self, n: usize) -> usize {
            (self.next() % n.max(1) as u64) as usize
        }
    }

    #[test]
    fn records_carry_refs_states_and_depth() {
        let idx = PageIndex::from_ax(&rows()).unwrap();
        let mut refs = RefTable::default();
        let (sem, complete) = build(&idx, &spec(), None, "L", &PageMarks::default(), &mut refs);
        assert!(complete);
        assert_eq!(sem.len(), 2);
        assert_ne!(sem[0]["ref"], sem[1]["ref"]);
        let st = ViewSpec { kind: ViewKind::Structure, ..spec() };
        let (tree, _) = build(&idx, &st, None, "L", &PageMarks::default(), &mut refs);
        let shape: Vec<(String, u64)> =
            tree.iter().map(|r| (r["role"].as_str().unwrap().to_string(), r["depth"].as_u64().unwrap())).collect();
        assert_eq!(shape, [("list", 0), ("listitem", 1), ("button", 2), ("listitem", 1), ("button", 2)].map(|(a, b)| (a.to_string(), b)));
        // Same node, same semantics: the same ref in both views.
        assert_eq!(tree[2]["ref"], sem[0]["ref"]);
        let shallow = ViewSpec { depth: Some(1), ..st };
        assert_eq!(build(&idx, &shallow, None, "L", &PageMarks::default(), &mut refs).0.len(), 3);
        // Scope: the second row only.
        let row2 = idx.by_backend(6).unwrap();
        let (scoped, _) = build(&idx, &spec(), Some(row2), "L", &PageMarks::default(), &mut refs);
        assert_eq!(scoped.len(), 1);
        assert_eq!(scoped[0]["ref"], sem[1]["ref"]);
    }

    #[test]
    fn scroll_containers_are_records_with_their_directions() {
        let idx = PageIndex::from_ax(&rows()).unwrap();
        let mut refs = RefTable::default();
        let scrollers: Scrollers = [(2, vec!["down"])].into_iter().collect();
        // Semantic views leave lists out, except one that hides content.
        let (sem, _) = build(&idx, &spec(), None, "L", &PageMarks::from(scrollers), &mut refs);
        assert_eq!(sem.len(), 3);
        assert_eq!((sem[0]["role"].as_str(), &sem[0]["scroll"]), (Some("list"), &json!(["down"])));
        // Scrolling changes only that field, so a delta reports one change.
        let up: Scrollers = [(2, vec!["up"])].into_iter().collect();
        let (after, _) = build(&idx, &spec(), None, "L", &PageMarks::from(up), &mut refs);
        let d = diff(&sem, &after);
        assert_eq!((d.changed.len(), d.added.len(), d.removed.len()), (1, 0, 0));
        assert_eq!(apply(&sem, &d).unwrap(), after);
        // Nothing hidden: no record, as before.
        assert_eq!(build(&idx, &spec(), None, "L", &PageMarks::default(), &mut refs).0.len(), 2);
    }

    #[test]
    fn message_records_carry_their_words() {
        use crate::browser::index::tests::{ax, with_parent};
        let raw = vec![
            ax("1", "RootWebArea", "", &["s", "b"], Some(1)),
            with_parent(ax("s", "status", "", &["t"], Some(2)), "1"),
            with_parent(ax("t", "StaticText", "Saved", &[], Some(3)), "s"),
            with_parent(ax("b", "button", "Save", &[], Some(4)), "1"),
        ];
        let idx = PageIndex::from_ax(&raw).unwrap();
        let mut refs = RefTable::default();
        let (sem, _) = build(&idx, &spec(), None, "L", &PageMarks::default(), &mut refs);
        assert_eq!(sem[0]["text"], "Saved", "{sem:?}");
        // With static text included, the words are not repeated as a text record.
        let with_text = ViewSpec { include_text: true, ..spec() };
        let (all, _) = build(&idx, &with_text, None, "L", &PageMarks::default(), &mut refs);
        assert_eq!(all.len(), 2, "{all:?}");
    }

    #[test]
    fn delta_examples() {
        let base = vec![rec("e1", "A"), rec("e2", "B"), rec("e3", "C"), rec("e4", "D")];
        let new = vec![rec("e3", "C"), rec("e1", "A"), rec("e5", "E"), rec("e4", "D2")];
        let d = diff(&base, &new);
        assert_eq!(d.removed, ["e2"]);
        assert_eq!(d.changed, [rec("e4", "D2")]);
        assert_eq!(d.added, [(2, rec("e5", "E"))]);
        assert_eq!(d.moved.len(), 1);
        assert_eq!(apply(&base, &d).unwrap(), new);
        let wire = d.to_json();
        assert_eq!(apply(&base, &Delta::from_json(&wire).unwrap()).unwrap(), new);
        assert!(diff(&new, &new).is_empty());
        // A delta that does not fit its base is refused, not approximated.
        let bogus = Delta { removed: vec!["e9".into()], ..Delta::default() };
        assert!(apply(&base, &bogus).is_none());
    }

    #[test]
    fn delta_reconstructs_exactly_over_random_edits() {
        let mut rng = Rng(0x5eed);
        let mut next_ref = 1000;
        for case in 0..3000 {
            let n = rng.below(40);
            let base: Vec<Value> = (0..n).map(|i| rec(&format!("e{i}"), &format!("n{}", rng.below(3)))).collect();
            let mut new = base.clone();
            for _ in 0..rng.below(12) {
                match rng.below(5) {
                    0 if !new.is_empty() => {
                        new.remove(rng.below(new.len()));
                    }
                    1 => {
                        next_ref += 1;
                        let at = rng.below(new.len() + 1);
                        new.insert(at, rec(&format!("e{next_ref}"), "new"));
                    }
                    2 if !new.is_empty() => {
                        let from = rng.below(new.len());
                        let r = new.remove(from);
                        let to = rng.below(new.len() + 1);
                        new.insert(to, r);
                    }
                    3 if !new.is_empty() => {
                        let k = rng.below(new.len());
                        new[k]["states"] = json!({"checked": rng.below(2) == 0});
                    }
                    _ => {}
                }
            }
            let d = diff(&base, &new);
            let rebuilt = apply(&base, &Delta::from_json(&d.to_json()).unwrap());
            assert_eq!(rebuilt.as_ref(), Some(&new), "case {case}: {d:?}");
            // Minimality: unmoved common records are never reported as moved.
            if base == new {
                assert!(d.is_empty());
            }
        }
    }

    #[test]
    fn cache_reuses_identical_revisions_and_refuses_bad_bases() {
        let mut c = ViewCache::default();
        let s = spec();
        let r1 = c.store("L1", &s, vec![rec("e1", "A")], true);
        assert_eq!(c.store("L1", &s, vec![rec("e1", "A")], true), r1);
        let r2 = c.store("L1", &s, vec![rec("e1", "B")], true);
        assert_ne!(r1, r2);
        assert_eq!(c.base(r1, "L2").unwrap_err(), Unusable::OtherDocument);
        assert_eq!(c.base(999, "L1").unwrap_err(), Unusable::Unknown);
        let r3 = c.store("L1", &s, vec![rec("e1", "C")], false);
        assert_eq!(c.base(r3, "L1").unwrap_err(), Unusable::Incomplete);
        for i in 0..MAX_REVISIONS {
            c.store("L1", &s, vec![rec("e1", &format!("x{i}"))], true);
        }
        assert_eq!(c.base(r1, "L1").unwrap_err(), Unusable::Unknown);
    }

    /// Views Schlub stores on its own (usability pass, `data.found`) are
    /// usable when named but never the default base, and never push out the
    /// caller's revisions.
    #[test]
    fn implicit_views_never_become_the_default_base() {
        let mut c = ViewCache::default();
        let s = spec();
        let mine = c.store("L1", &s, vec![rec("e1", "A")], true);
        let scoped = ViewSpec { scope: Some("e9".into()), ..spec() };
        let found = c.store_implicit("L1", &scoped, vec![rec("e2", "B")], true);
        assert!(c.base(found, "L1").is_ok(), "usable when named");
        assert_eq!(c.latest("L1").map(|v| v.rev), Some(mine), "the caller's view stays the default base");
        assert!(c.issued(found) && !c.issued(found + 1) && !c.issued(0));
        // Many implicit views evict each other, not the caller's revision.
        for i in 0..2 * MAX_REVISIONS {
            c.store_implicit("L1", &scoped, vec![rec("e2", &format!("x{i}"))], true);
        }
        assert!(c.base(mine, "L1").is_ok(), "the caller's revision is kept");
        assert_eq!(c.latest("L1").map(|v| v.rev), Some(mine));
        assert!(c.snaps.len() <= MAX_REVISIONS + IMPLICIT_RESERVE);
        // Asking for a view Schlub already stored makes it the caller's.
        let last = c.store_implicit("L1", &scoped, vec![rec("e2", "same")], true);
        assert_eq!(c.store("L1", &scoped, vec![rec("e2", "same")], true), last);
        assert_eq!(c.latest("L1").map(|v| v.rev), Some(last));
    }

    /// PR #17 review: with every slot held by the caller's revisions, the
    /// first view Schlub stores on its own must not evict one of them.
    #[test]
    fn implicit_views_never_evict_a_full_set_of_caller_revisions() {
        let mut c = ViewCache::default();
        let s = spec();
        let mine: Vec<u64> = (0..MAX_REVISIONS).map(|i| c.store("L1", &s, vec![rec("e1", &format!("v{i}"))], true)).collect();
        let scoped = ViewSpec { scope: Some("e9".into()), ..spec() };
        for i in 0..2 * IMPLICIT_RESERVE {
            let found = c.store_implicit("L1", &scoped, vec![rec("e2", &format!("f{i}"))], true);
            assert!(c.get(found).is_some(), "the newest implicit view is kept");
        }
        for r in &mine {
            assert!(c.get(*r).is_some(), "caller revision {r} kept");
        }
        assert_eq!(c.snaps.len(), MAX_REVISIONS + IMPLICIT_RESERVE);
        // Making an implicit view the caller's counts it against their limit:
        // their oldest revision then goes, and no more than the limit stay.
        let last = c.snaps.back().map(|v| v.rev).unwrap();
        let f = format!("f{}", 2 * IMPLICIT_RESERVE - 1);
        assert_eq!(c.store("L1", &scoped, vec![rec("e2", &f)], true), last);
        assert!(c.get(mine[0]).is_none() && c.get(mine[1]).is_some() && c.get(last).is_some());
        assert_eq!(c.snaps.iter().filter(|v| !v.implicit).count(), MAX_REVISIONS);
        // A new caller view evicts the caller's oldest, never more.
        let next = c.store("L1", &s, vec![rec("e1", "new")], true);
        assert!(c.get(next).is_some() && c.get(mine[1]).is_none() && c.get(mine[2]).is_some());
        assert_eq!(c.snaps.iter().filter(|v| !v.implicit).count(), MAX_REVISIONS);
    }

    #[test]
    fn paging_respects_budgets_and_cursors_parse() {
        let recs: Vec<Value> = (0..10).map(|i| rec(&format!("e{i}"), "x")).collect();
        let (p, next) = page(&recs, 0, 10_000, 4).unwrap();
        assert_eq!((p.len(), next), (4, Some(4)));
        let (p, next) = page(&recs, 8, 10_000, 4).unwrap();
        assert_eq!((p.len(), next), (2, None));
        assert!(page(&recs, 0, 5, 4).is_err());
        assert_eq!(parse_cursor("r12+40"), Some((12, 40)));
        assert_eq!(parse_cursor("r12"), None);
        assert_eq!(parse_rev("r7"), Some(7));
    }
}

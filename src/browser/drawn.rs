//! What the browser drew: Chrome's layout snapshot, read for the page view
//! (S13b, `page.rs`).
//!
//! The accessibility tree says what elements *mean*; it is not a record of
//! what a person sees. Chrome leaves out of it everything behind an open modal
//! dialog and everything marked `aria-hidden`, and it lists text that is
//! clipped away for sighted users. `DOMSnapshot.captureSnapshot` is the
//! browser's own account of the laid-out page: every text run as drawn
//! (generated text and list numbers included), its box, a few computed styles
//! and whether an element has a click listener. It runs no script in the page
//! and is about six times smaller than the accessibility tree
//! (`evidence/s13b/page-view`).
//!
//! Children follow the *flat* tree: slotted content stands where it is shown,
//! and shadow roots, open or closed, are ordinary children.
//!
//! **Field values.** The snapshot also carries what is typed into fields,
//! passwords included, in plain text. [`Doc::typed`] is the only reader, and
//! `page.rs` applies the withholding rules before it is called.

use std::borrow::Cow;
use std::collections::HashMap;

use serde_json::Value;

/// Computed styles requested, in the order [`Style`] reads them.
pub const STYLES: [&str; 14] = [
    "display",
    "visibility",
    "opacity",
    "cursor",
    "position",
    "overflow-x",
    "overflow-y",
    "clip-path",
    "content-visibility",
    "-webkit-user-modify",
    "-webkit-text-security",
    "direction",
    // Only asked for with the scroll offsets ([`asked_for`]).
    "flex-direction",
    "writing-mode",
];

/// The styles to ask for, in a snapshot with the scroll offsets or without.
pub fn asked_for(scrolls: bool) -> &'static [&'static str] {
    if scrolls { &STYLES } else { &STYLES[..12] }
}

/// Note in a snapshot that the scroll offsets were needed and are not to be had.
pub fn without_scrolls(snap: &mut Value) {
    snap["schlubNoScrolls"] = Value::Bool(true);
}

/// Most parts [`LAY_OUT_FN`] measures in one document.
pub const MAX_LAID_OUT: usize = 4096;

/// Runs in Schlub's own context of a document: measures the parts whose layout
/// the browser skipped (`content-visibility: auto`), which makes it lay them
/// out. Nothing scrolls, no style changes and no event is sent: it is what
/// reading `innerText` there does. Chrome still offers the controls of such a
/// part only after it was scrolled to. Run only on pages known to have one.
pub const LAY_OUT_FN: &str = r#"(max) => {
  let n = 0;
  const visit = (root) => {
    const w = document.createTreeWalker(root, NodeFilter.SHOW_ELEMENT);
    for (let e = w.nextNode(); e && n < max; e = w.nextNode()) {
      if (getComputedStyle(e).contentVisibility === 'auto') {
        const r = document.createRange();
        r.selectNodeContents(e);
        r.getBoundingClientRect();
        n++;
      }
      if (e.shadowRoot) visit(e.shadowRoot);
    }
  };
  visit(document);
  return n;
}"#;

/// A box in document coordinates.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl Rect {
    fn and(self, o: Rect) -> Rect {
        let (x, y) = (self.x.max(o.x), self.y.max(o.y));
        let (r, b) = ((self.x + self.w).min(o.x + o.w), (self.y + self.h).min(o.y + o.h));
        Rect { x, y, w: (r - x).max(0.0), h: (b - y).max(0.0) }
    }
}

/// Smallest visible extent, in pixels, of something a person can see. Pages
/// hide text "for screen readers only" in a 1 × 1 box.
const MIN_SEEN: f64 = 1.5;

/// The part of the document in which content of one kind of positioning can be
/// seen, possibly after scrolling.
#[derive(Debug, Clone, Copy)]
enum Window {
    /// Wherever it is.
    All,
    /// The whole document. Nothing leads left of it or above it.
    Page,
    Only(Rect),
}

/// Farther than anything on a page.
const FAR: f64 = 1e9;

/// What is farther than this from an element it belongs to was put out of sight, as
/// pages do with text for screen readers.
const ASIDE: f64 = 1000.0;

/// What is known of how far the boxes of a page were scrolled.
#[derive(Debug, Default)]
enum Scrolls<'a> {
    /// Nothing, and nothing was needed ([`Doc::scrolled_away`]).
    #[default]
    NotAsked,
    /// Nothing, though it was needed: that answer was too large.
    Unknown,
    /// For each row: how far it was scrolled and the size of all its content, its
    /// own place and size without the bars, and its whole size. All as the page
    /// measures them, before any zoom.
    Known([&'a [Value]; 3]),
}

impl Window {
    fn shows(self, r: Rect, page: Rect) -> bool {
        let seen = match self {
            Window::All => r,
            Window::Page => r.and(page),
            Window::Only(w) => r.and(w),
        };
        // A thin thing (a hairline rule, a one-pixel glyph) is seen when none
        // of it is cut away.
        seen.w > 0.0 && seen.h > 0.0 && (seen.w >= MIN_SEEN.min(r.w)) && (seen.h >= MIN_SEEN.min(r.h))
    }
}

/// Where descendants can be seen, by how they are positioned: an absolutely
/// positioned element escapes the clipping boxes between it and its containing
/// block, a fixed one escapes all of them.
#[derive(Debug, Clone, Copy)]
pub struct Clip {
    flow: Window,
    abs: Window,
    /// Product of the opacities down to here is zero.
    pub transparent: bool,
    /// The opacity of the element that stands in it does not count ([`Clip::LIT`]).
    lit: bool,
}

impl Clip {
    pub const OPEN: Clip = Clip { flow: Window::Page, abs: Window::Page, transparent: false, lit: false };
    /// As if the element that stands in it were in plain sight: nothing around it
    /// cuts it off, and nothing makes it transparent, itself included. What is
    /// inside it is seen or not as ever, a text put far beside it too ([`ASIDE`]).
    pub const LIT: Clip = Clip { flow: Window::All, abs: Window::All, transparent: false, lit: true };
}

/// Are two texts that follow each other kept apart by their places alone? Two
/// words in neighbouring elements often are, by a margin: "Price" and "12" must
/// not read as "Price12". The page view writes a space there.
pub fn apart(a: Option<Rect>, b: Option<Rect>) -> bool {
    a.zip(b).is_some_and(|(a, b)| b.x > a.x + a.w + 1.5 || b.y >= a.y + a.h - 1.0 || b.y + b.h <= a.y + 1.0 || b.x + b.w < a.x)
}

/// An element's styles that the page view uses.
#[derive(Debug, Clone, Copy)]
pub struct Style<'a> {
    pub display: &'a str,
    pub visible: bool,
    transparent: bool,
    pub pointer: bool,
    position: &'a str,
    overflow: [&'a str; 2],
    clip_path: &'a str,
    /// `content-visibility: auto`: Chrome skips the layout of what is far
    /// outside the window, though a person scrolling there sees it.
    pub lazy: bool,
    /// `content-visibility: hidden`: the contents are not shown, and may have
    /// boxes all the same once something measured them.
    pub skipped: bool,
    /// Its text is drawn as dots.
    pub masked: bool,
}

/// One document of the snapshot.
#[derive(Debug, Default)]
pub struct Doc<'a> {
    pub url: &'a str,
    pub frame_id: &'a str,
    pub title: &'a str,
    /// A document that begins at the right scrolls to the left, so content there
    /// can be reached and content to the right of its window cannot.
    rtl: bool,
    /// How wide all of the document is, as far as it can be scrolled.
    wide: f64,
    parent: Vec<Option<u32>>,
    /// Children of node `i`: `kids[first[i]..first[i + 1]]`, in order.
    first: Vec<u32>,
    kids: Vec<u32>,
    names: Vec<&'a str>,
    values: Vec<&'a str>,
    text_node: Vec<bool>,
    backend: Vec<i64>,
    attrs: Vec<&'a [Value]>,
    /// Row in the layout table.
    laid: Vec<Option<u32>>,
    styles: Vec<[i64; STYLES.len()]>,
    bounds: Vec<Rect>,
    scrolls: Scrolls<'a>,
    texts: Vec<&'a str>,
    strings: &'a [Value],
    clickable: Vec<bool>,
    checked: Vec<bool>,
    selected: Vec<bool>,
    pseudo: Vec<bool>,
    /// All the text of each generated element.
    parts: HashMap<u32, Vec<u32>>,
    closed_root: Vec<bool>,
    /// Nodes in a shadow tree, open or closed. Their roots are not in the
    /// snapshot: what stands in one is a child of its host.
    shadow: Vec<bool>,
    /// Where text can be typed that is not a form field: the outermost element
    /// of each editor.
    editor: Vec<bool>,
    typed: HashMap<u32, &'a str>,
    /// Documents embedded by this one's frames, by place in the same snapshot.
    framed: HashMap<u32, usize>,
    /// Where the documents of this snapshot begin in the caller's list.
    pub base: usize,
}

/// `{index: [...], value: [...]}` columns, which name only the nodes that have
/// the property.
fn rare(v: &Value) -> impl Iterator<Item = (usize, i64)> + '_ {
    let empty: &[Value] = &[];
    let at = v["index"].as_array().map_or(empty, Vec::as_slice);
    let val = v["value"].as_array().map_or(empty, Vec::as_slice);
    at.iter().enumerate().filter_map(move |(k, i)| Some((i.as_u64()? as usize, val.get(k).and_then(Value::as_i64).unwrap_or(-1))))
}

fn list(v: &Value) -> &[Value] {
    v.as_array().map_or(&[], Vec::as_slice)
}

/// The documents of one `DOMSnapshot.captureSnapshot` answer.
pub fn documents(snap: &Value) -> Vec<Doc<'_>> {
    let strings = list(&snap["strings"]);
    let mut docs: Vec<Doc<'_>> = list(&snap["documents"]).iter().map(|d| Doc::read(d, strings)).collect();
    if snap["schlubNoScrolls"] == true {
        docs.iter_mut().for_each(|d| d.scrolls = Scrolls::Unknown);
    }
    docs
}

fn rect(b: &Value) -> Rect {
    let at = |k: usize| b[k].as_f64().unwrap_or(0.0);
    Rect { x: at(0), y: at(1), w: at(2), h: at(3) }
}

fn string(strings: &[Value], i: i64) -> &str {
    usize::try_from(i).ok().and_then(|i| strings.get(i)).and_then(Value::as_str).unwrap_or("")
}

impl<'a> Doc<'a> {
    fn read(d: &'a Value, strings: &'a [Value]) -> Doc<'a> {
        let s = |i: i64| string(strings, i);
        let of = |v: &Value| s(v.as_i64().unwrap_or(-1));
        let n = &d["nodes"];
        let names: Vec<&str> = list(&n["nodeName"]).iter().map(of).collect();
        let len = names.len();
        // A child always follows its parent in the arrays; anything else is
        // dropped, so the tree has no cycles whatever the browser sent.
        let parent: Vec<Option<u32>> =
            (0..len).map(|i| n["parentIndex"][i].as_i64().and_then(|p| u32::try_from(p).ok()).filter(|p| (*p as usize) < i)).collect();
        let mut first = vec![0u32; len + 1];
        for p in parent.iter().flatten() {
            first[*p as usize + 1] += 1;
        }
        for i in 0..len {
            first[i + 1] += first[i];
        }
        let mut next = first.clone();
        let mut kids = vec![0u32; first[len] as usize];
        for (i, p) in parent.iter().enumerate() {
            if let Some(p) = p {
                kids[next[*p as usize] as usize] = i as u32;
                next[*p as usize] += 1;
            }
        }
        let flags = |v: &Value| {
            let mut out = vec![false; len];
            for (i, _) in rare(v) {
                if let Some(f) = out.get_mut(i) {
                    *f = true;
                }
            }
            out
        };
        let mut typed = HashMap::new();
        for (i, v) in rare(&n["inputValue"]).chain(rare(&n["textValue"])) {
            typed.insert(i as u32, s(v));
        }
        let shadow = flags(&n["shadowRootType"]);
        let mut closed_root = vec![false; len];
        for (i, v) in rare(&n["shadowRootType"]) {
            if let Some(c) = closed_root.get_mut(i) {
                *c = s(v) != "open";
            }
        }
        let l = &d["layout"];
        let texts: Vec<&str> = list(&l["text"]).iter().map(of).collect();
        let mut laid: Vec<Option<u32>> = vec![None; len];
        for (row, i) in list(&l["nodeIndex"]).iter().enumerate() {
            // A generated element has a row for its box and one for its text,
            // under the same node: keep the one with the text.
            if let Some(slot) = i.as_u64().and_then(|i| laid.get_mut(i as usize))
                && (slot.is_none() || texts.get(row).is_some_and(|t| !t.is_empty()))
            {
                *slot = Some(row as u32);
            }
        }
        // What a stylesheet writes may have a row for each part of it: "Step ",
        // the number and ": ". A text node has all its text in one. Only the
        // rows are noted: a stylesheet can give one long text to thousands of
        // elements, and the snapshot holds it once.
        let pseudo = flags(&n["pseudoType"]);
        let mut parts: HashMap<u32, Vec<u32>> = HashMap::new();
        for (row, i) in list(&l["nodeIndex"]).iter().enumerate() {
            if let Some(i) = i.as_u64().filter(|i| pseudo.get(*i as usize) == Some(&true))
                && texts.get(row).is_some_and(|t| !t.is_empty())
            {
                parts.entry(i as u32).or_default().push(row as u32);
            }
        }
        parts.retain(|_, rows| rows.len() > 1);
        // And it stands first in the element, whatever its place: only what comes
        // after the content is read after it.
        for p in 0..len {
            let own = &mut kids[first[p] as usize..first[p + 1] as usize];
            if own.iter().any(|k| pseudo[*k as usize]) {
                own.sort_by_key(|k| if !pseudo[*k as usize] { 1 } else { 2 * u8::from(names[*k as usize] == "::after") });
            }
        }
        let styles = list(&l["styles"]).iter().map(|r| std::array::from_fn(|k| r[k].as_i64().unwrap_or(-1))).collect();
        let bounds = list(&l["bounds"]).iter().map(rect).collect();
        let scrolls = match l["scrollRects"].as_array() {
            Some(s) => Scrolls::Known([s, list(&l["clientRects"]), list(&l["offsetRects"])]),
            None => Scrolls::NotAsked,
        };
        let mut doc = Doc {
            url: of(&d["documentURL"]),
            frame_id: of(&d["frameId"]),
            title: of(&d["title"]),
            rtl: false,
            wide: d["contentWidth"].as_f64().unwrap_or(0.0),
            values: list(&n["nodeValue"]).iter().map(of).collect(),
            text_node: list(&n["nodeType"]).iter().map(|t| t.as_i64() == Some(3)).collect(),
            backend: list(&n["backendNodeId"]).iter().map(|b| b.as_i64().unwrap_or(0)).collect(),
            attrs: list(&n["attributes"]).iter().map(list).collect(),
            clickable: flags(&n["isClickable"]),
            checked: flags(&n["inputChecked"]),
            selected: flags(&n["optionSelected"]),
            pseudo,
            parts,
            closed_root,
            shadow,
            editor: Vec::new(),
            typed,
            framed: rare(&n["contentDocumentIndex"]).filter_map(|(i, d)| Some((i as u32, usize::try_from(d).ok()?))).collect(),
            base: 0,
            texts,
            parent,
            first,
            kids,
            names,
            laid,
            styles,
            bounds,
            scrolls,
            strings,
        };
        // The window takes its direction from `<body>`, and from `<html>` without one.
        let roots = (0..len).filter(|i| matches!(doc.names[*i], "HTML" | "BODY")).take(2);
        doc.rtl = roots.last().is_some_and(|i| match doc.style_word(i, 13) {
            "" | "horizontal-tb" => doc.style_word(i, 11) == "rtl",
            // Lines that stand upright follow one another to the left, or to the right.
            mode => mode.ends_with("-rl"),
        });
        doc.editor = doc.editors();
        doc
    }

    /// The outermost element of every text editor of the page's own making.
    /// Chrome's computed style decides: it covers every spelling of
    /// `contenteditable`, its inheritance, and a document in `designMode`. An
    /// element without a box has no style there, so its attribute is read.
    fn editors(&self) -> Vec<bool> {
        let len = self.len();
        let (mut edits, mut field, mut roots) = (vec![false; len], vec![false; len], vec![false; len]);
        // Children come after their parents.
        for i in 0..len {
            let p = self.parent(i);
            // A form field is an editor inside, and a field by its own name.
            field[i] = matches!(self.names[i], "INPUT" | "TEXTAREA" | "SELECT") || p.is_some_and(|p| field[p]);
            if field[i] || self.is_text(i) || self.pseudo[i] {
                continue;
            }
            edits[i] = match self.laid[i].and_then(|r| self.styles.get(r as usize)) {
                Some(row) => string(self.strings, row[9]).starts_with("read-write"),
                None => match self.attr(i, "contenteditable") {
                    Some(v) if ["", "true", "plaintext-only"].iter().any(|t| v.eq_ignore_ascii_case(t)) => true,
                    Some(v) if v.eq_ignore_ascii_case("false") => false,
                    _ => p.is_some_and(|p| edits[p]),
                },
            };
            roots[i] = edits[i] && !p.is_some_and(|p| edits[p]);
        }
        roots
    }

    /// Is this the outermost element of a text editor?
    pub fn editor(&self, i: usize) -> bool {
        self.editor[i]
    }

    pub fn len(&self) -> usize {
        self.names.len()
    }

    pub fn is_empty(&self) -> bool {
        self.names.is_empty()
    }

    /// The element name as HTML writes it (`DIV`), or `#text`, `::before`.
    pub fn name(&self, i: usize) -> &'a str {
        self.names[i]
    }

    pub fn parent(&self, i: usize) -> Option<usize> {
        self.parent[i].map(|p| p as usize)
    }

    pub fn kids(&self, i: usize) -> impl DoubleEndedIterator<Item = usize> + '_ {
        self.kids[self.first[i] as usize..self.first[i + 1] as usize].iter().map(|k| *k as usize)
    }

    /// The browser's node ID within this document's process.
    pub fn backend(&self, i: usize) -> i64 {
        self.backend.get(i).copied().unwrap_or(0)
    }

    pub fn attr(&self, i: usize, name: &str) -> Option<&'a str> {
        let a = *self.attrs.get(i)?;
        a.chunks_exact(2)
            .find(|kv| string(self.strings, kv[0].as_i64().unwrap_or(-1)) == name)
            .map(|kv| string(self.strings, kv[1].as_i64().unwrap_or(-1)))
    }

    /// A text run or a generated element (`::before`, a list number): things
    /// with text of their own.
    pub fn is_text(&self, i: usize) -> bool {
        self.text_node.get(i).copied().unwrap_or(false)
    }

    pub fn is_pseudo(&self, i: usize) -> bool {
        self.pseudo[i]
    }

    /// Text as drawn, or `None` when the node has no box.
    pub fn text(&self, i: usize) -> Option<Cow<'a, str>> {
        if let Some(rows) = self.parts.get(&(i as u32)) {
            return Some(rows.iter().filter_map(|r| self.texts.get(*r as usize).copied()).collect::<String>().into());
        }
        self.laid[i].and_then(|r| self.texts.get(r as usize).copied()).map(Cow::from)
    }

    /// Does a marker have the browser's own shape, and not one of its author's?
    /// The triangle beside a `<summary>`, the dot before an item of a list.
    pub fn stock_marker(&self, i: usize, text: &str) -> bool {
        self.names[i] == "::marker" && matches!(text.trim(), "" | "▸" | "▾" | "◂" | "▴" | "•" | "◦" | "▪")
    }

    /// What its author calls an element that has no text and no name: the first
    /// of these attributes with words in it, or else with anything.
    pub fn label(&self, i: usize) -> Option<&'a str> {
        let all = || ["aria-label", "title", "value", "alt"].iter().filter_map(|a| self.attr(i, a));
        all().find(|v| v.chars().any(char::is_alphanumeric)).or_else(|| all().find(|v| !v.trim().is_empty()))
    }

    /// An element whose content the browser has not laid out because it is far
    /// outside the window, with words in it ([`LAY_OUT_FN`] changes that).
    pub fn unlaid(&self, i: usize) -> bool {
        if !self.style(i).is_some_and(|s| s.lazy) || self.kids(i).any(|k| self.has_box(k)) {
            return false;
        }
        let mut stack: Vec<usize> = self.kids(i).collect();
        while let Some(k) = stack.pop() {
            if self.is_text(k) && self.source_text(k).chars().any(char::is_alphanumeric) {
                return true;
            }
            stack.extend(self.kids(k));
        }
        false
    }

    /// Text as written in the document.
    pub fn source_text(&self, i: usize) -> &'a str {
        self.values.get(i).copied().unwrap_or("")
    }

    pub fn has_box(&self, i: usize) -> bool {
        self.laid[i].is_some()
    }

    pub fn rect(&self, i: usize) -> Option<Rect> {
        self.laid[i].and_then(|r| self.bounds.get(r as usize).copied())
    }

    /// Has a click or mouse button listener, or is clickable by nature.
    pub fn clickable(&self, i: usize) -> bool {
        self.clickable[i]
    }

    pub fn checked(&self, i: usize) -> bool {
        self.checked[i]
    }

    /// An `<option>` that is chosen.
    pub fn selected(&self, i: usize) -> bool {
        self.selected[i]
    }

    /// What is typed into a field. May be a secret: see the module's note.
    pub fn typed(&self, i: usize) -> &'a str {
        self.typed.get(&(i as u32)).copied().unwrap_or("")
    }

    /// The document frame element `i` shows, as a place in the caller's list.
    /// A frame in a process of its own has none: it is in another snapshot.
    pub fn framed(&self, i: usize) -> Option<usize> {
        self.framed.get(&(i as u32)).map(|d| self.base + d)
    }

    /// Is the node inside a closed shadow root? Schlub's search for protected
    /// fields cannot look there.
    pub fn in_closed_root(&self, i: usize) -> bool {
        let mut at = Some(i);
        while let Some(k) = at {
            if self.closed_root[k] {
                return true;
            }
            at = self.parent(k);
        }
        false
    }

    /// Is the node in a shadow tree?
    pub fn in_shadow(&self, i: usize) -> bool {
        self.shadow[i]
    }

    /// The tree each node is in, as a number (0 for the document). An `id` names
    /// an element within one tree only. Two trees of one kind, one in the other,
    /// cannot be told apart and have one number.
    pub fn trees(&self) -> Vec<u32> {
        let mut out = vec![0u32; self.len()];
        for i in 1..self.len() {
            let Some(p) = self.parent(i) else { continue };
            let enters = self.shadow[i] && (!self.shadow[p] || self.closed_root[i] != self.closed_root[p]);
            out[i] = if enters { p as u32 + 1 } else { out[p] };
        }
        out
    }

    pub fn style(&self, i: usize) -> Option<Style<'a>> {
        let row = self.styles.get(self.laid[i]? as usize)?;
        let s = |k: usize| string(self.strings, row[k]);
        Some(Style {
            display: s(0),
            visible: !matches!(s(1), "hidden" | "collapse"),
            transparent: s(2).parse::<f64>().is_ok_and(|o| o < 0.01),
            pointer: s(3) == "pointer",
            position: s(4),
            overflow: [s(5), s(6)],
            clip_path: s(7),
            lazy: s(8) == "auto",
            skipped: s(8) == "hidden",
            masked: !matches!(s(10), "" | "none"),
        })
    }

    /// One of the [`STYLES`] of element `i` as the browser says it.
    fn style_word(&self, i: usize, k: usize) -> &'a str {
        let row = self.laid[i].and_then(|r| self.styles.get(r as usize));
        row.map_or("", |r| string(self.strings, r[k]))
    }

    /// Where the children of element `i` can be seen, given where it can.
    pub fn clip(&self, i: usize, from: Clip) -> Clip {
        let (Some(st), Some(r)) = (self.style(i), self.rect(i)) else { return from };
        let mut own = self.own(st, from);
        if from.lit {
            own = Window::Only(Rect { x: r.x - ASIDE, y: r.y - ASIDE, w: r.w + 2.0 * ASIDE, h: r.h + 2.0 * ASIDE });
        }
        let mut flow = own;
        // The window's own scrolling is not a clipping box, and a page that
        // locks it while a dialog is open still shows what it showed.
        let root = matches!(self.names[i], "HTML" | "BODY");
        if (!root || self.scrolls(i)) && st.display != "inline" && st.display != "contents" {
            // A list reaches each of its choices by its keys, whatever a stylesheet
            // hides of it, such as its bar.
            let cuts = |o: &str| matches!(o, "hidden" | "clip") && self.names[i] != "SELECT";
            if self.scrolls(i) {
                // Everything inside can be scrolled to, if the box is seen.
                flow = if own.shows(r, self.page()) { self.content(i, r) } else { Window::Only(Rect { w: 0.0, h: 0.0, ..r }) };
            }
            if cuts(st.overflow[0]) || cuts(st.overflow[1]) {
                // Only the cut axis limits.
                let mut w = Rect { x: -FAR, y: -FAR, w: 2.0 * FAR, h: 2.0 * FAR };
                if cuts(st.overflow[0]) {
                    (w.x, w.w) = (r.x, r.w);
                }
                if cuts(st.overflow[1]) {
                    (w.y, w.h) = (r.y, r.h);
                }
                flow = Window::Only(match flow {
                    Window::All => w,
                    Window::Page => self.page().and(w),
                    Window::Only(o) => o.and(w),
                });
            }
        }
        // The usual ways to clip an element to nothing.
        if st.clip_path.starts_with("inset(50%") || st.clip_path.starts_with("inset(100%") || st.clip_path == "circle(0px at 50% 50%)" {
            flow = Window::Only(Rect { w: 0.0, h: 0.0, ..r });
        }
        Clip {
            flow,
            abs: if st.position != "static" {
                flow
            } else if from.lit {
                own
            } else {
                from.abs
            },
            transparent: from.transparent || (st.transparent && !from.lit),
            lit: false,
        }
    }

    /// Is the element a box of its own that scrolls what it has no room for? What
    /// `<html>` says of this is said of the window, and what `<body>` says too,
    /// unless `<html>` says something: many an app scrolls in `<body>` that way.
    fn scrolls(&self, i: usize) -> bool {
        let says = |i: usize, what: &[&str]| self.style(i).is_some_and(|s| s.overflow.iter().any(|o| what.contains(o)));
        let own = match self.names[i] {
            "HTML" => false,
            "BODY" => self.parent(i).is_some_and(|h| says(h, &["auto", "scroll", "overlay", "hidden", "clip"])),
            _ => true,
        };
        own && (self.names[i] == "SELECT" || says(i, &["auto", "scroll", "overlay"]))
    }

    /// The document, as far as it can be scrolled. One that is written from right
    /// to left scrolls to the left.
    fn page(&self) -> Rect {
        match self.rtl.then(|| self.rect(0)).flatten() {
            Some(window) => Rect { x: -FAR, y: 0.0, w: FAR + window.x + window.w, h: FAR },
            None => Rect { x: 0.0, y: 0.0, w: FAR, h: FAR },
        }
    }

    /// Where the content of scrolling box `i`, which stands at `r`, can be.
    ///
    /// What was scrolled past may lie above the document: a list of messages at the
    /// top of a page, read to its end. Text that a page puts out of sight by a
    /// place far to the left lies there too, and no scrolling leads to it. The
    /// size of the content tells them apart. If that was not to be had, all of it is
    /// shown: better one text too many than what is said depending on the offset,
    /// which in a list tells the chosen one.
    fn content(&self, i: usize, r: Rect) -> Window {
        let all = match &self.scrolls {
            Scrolls::NotAsked => return Window::Page,
            Scrolls::Unknown => return Window::All,
            Scrolls::Known(all) => all,
        };
        let Some(row) = self.laid[i].map(|r| r as usize) else { return Window::All };
        let [Some(s), Some(c), Some(o)] = all.map(|v| v.get(row).filter(|v| !list(v).is_empty()).map(rect)) else { return Window::All };
        // It may begin at the right or at the bottom, and is scrolled back from there.
        let (leftward, upward) = self.backward(i);
        // `drawn` and `whole` are the box's size on the page and as it measures
        // itself, which differ where something around it is zoomed or scaled.
        let span = |(at, drawn, whole): (f64, f64, f64), edge: f64, offset: f64, (all, seen): (f64, f64), back: bool| {
            let k = if whole > 0.0 { drawn / whole } else { 1.0 };
            let before = if back { (all - seen).max(0.0) } else { 0.0 };
            (at + (edge - offset - before) * k, all.max(seen) * k)
        };
        let (x, w) = span((r.x, r.w, o.w), c.x, s.x, (s.w, c.w), leftward);
        let (y, h) = span((r.y, r.h, o.h), c.y, s.y, (s.h, c.h), upward);
        Window::Only(Rect { x, y, w, h })
    }

    /// Does the content of a scrolling box go on to the left, and upwards, from where
    /// it begins? By its writing direction, and in a flexible box by the order of its
    /// items.
    fn backward(&self, i: usize) -> (bool, bool) {
        let [display, direction, order, mode] = [0, 11, 12, 13].map(|k| self.style_word(i, k));
        let (rtl, flex) = (direction == "rtl", matches!(display, "flex" | "inline-flex"));
        let (row, column) = (flex && order == "row-reverse", flex && order == "column-reverse");
        if mode.starts_with("vertical") || mode.starts_with("sideways") {
            (mode.ends_with("-rl") != column, rtl != row)
        } else {
            (rtl != row, column)
        }
    }

    /// Is there content in a scrolling box that begins above or left of the
    /// document? Then the places alone do not tell whether it can be scrolled to,
    /// and the snapshot is worth asking for how far each box was scrolled. That
    /// makes it a good deal slower, so it is not asked for otherwise.
    ///
    /// The same answer tells whether lines stand upright and follow one another to
    /// the left. So it is asked for too where a page is wider than its window and
    /// has content left of it that was not placed there by itself.
    pub fn scrolled_away(&self) -> bool {
        let sideways = !self.rtl && self.rect(0).is_some_and(|r| self.wide > r.w + 1.0);
        let mut inside = vec![false; self.len()];
        // Is it placed by itself, or is something around it?
        let mut placed = vec![false; self.len()];
        for i in 0..self.len() {
            let p = self.parent(i);
            inside[i] = p.is_some_and(|p| inside[p] || self.scrolls(p));
            if sideways && self.is_text(i) && !inside[i] && self.rect(i).is_some_and(|r| r.x < -1.0) && !p.is_some_and(|p| placed[p]) {
                return true;
            }
            if sideways {
                placed[i] = p.is_some_and(|p| placed[p]) || matches!(self.style_word(i, 4), "absolute" | "fixed");
            }
            let Some(st) = self.style(i).filter(|_| inside[i]) else { continue };
            if !self.is_text(i) && st.position == "fixed" {
                inside[i] = false;
            } else if self.rect(i).is_some_and(|r| r.x < -1.0 || r.y < -1.0) {
                return true;
            }
        }
        false
    }

    fn own(&self, st: Style, from: Clip) -> Window {
        match st.position {
            "fixed" => Window::Page,
            "absolute" => from.abs,
            _ => from.flow,
        }
    }

    /// The [`Doc::clip`] that node `i` stands in, from the top of the document.
    pub fn clip_around(&self, i: usize) -> Clip {
        let mut up = Vec::new();
        let mut at = self.parent(i);
        while let Some(k) = at {
            up.push(k);
            at = self.parent(k);
        }
        up.iter().rev().fold(Clip::OPEN, |c, k| self.clip(*k, c))
    }

    /// Can a person see node `i`, scrolling if need be? `within` is its
    /// parent's [`Doc::clip`]. Not modelled: being covered by something else,
    /// and text in the colour of its background (docs/interface.md).
    pub fn seen(&self, i: usize, within: Clip) -> bool {
        !self.transparent(i, within) && self.reachable(i, within)
    }

    fn transparent(&self, i: usize, within: Clip) -> bool {
        // A text run has its parent's opacity, which is already in `within`.
        within.transparent || (!within.lit && !self.is_text(i) && self.style(i).is_some_and(|s| s.transparent))
    }

    /// [`Doc::seen`] but for transparency: pages lay a transparent field over
    /// the box they draw for it, and a person's click lands in the field.
    pub fn reachable(&self, i: usize, within: Clip) -> bool {
        let (Some(st), Some(r)) = (self.style(i), self.rect(i)) else { return false };
        // A text run has its parent's styles in the snapshot; its parent's
        // position is already in `within`.
        let window = if self.is_text(i) { within.flow } else { self.own(st, within) };
        st.visible && r.w > 0.0 && r.h > 0.0 && window.shows(r, self.page())
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    /// A box at the top of a page with a text in it that begins at `y`.
    fn page(y: f64, rects: bool) -> Value {
        let row = |overflow: i64| json!([0, 1, 2, 3, 4, overflow, overflow, 3, 3, 3, 3, 6, 3, 3]);
        let mut layout = json!({
            "nodeIndex": [1, 2, 3, 4],
            "styles": [row(1), row(1), row(5), row(1)],
            "bounds": [[0, 0, 800, 600], [0, 0, 800, 600], [0, 0, 200, 100], [0, y, 200, 20]],
            "text": [-1, -1, -1, -1],
        });
        if rects {
            // Scrolled down by 300 of 1,000.
            layout["scrollRects"] = json!([[0, 0, 800, 600], [0, 0, 800, 600], [0, 300, 200, 1000], [0, 0, 200, 20]]);
            layout["clientRects"] = json!([[0, 0, 800, 600], [0, 0, 800, 600], [0, 0, 200, 100], [0, 0, 200, 20]]);
            layout["offsetRects"] = layout["clientRects"].clone();
        }
        let strings = ["block", "visible", "1", "", "static", "auto", "ltr", "#document", "HTML", "BODY", "DIV", "P"];
        let nodes = json!({"nodeName": [7, 8, 9, 10, 11], "parentIndex": [-1, 0, 1, 2, 3], "nodeType": [9, 1, 1, 1, 1]});
        json!({"strings": strings, "documents": [{"nodes": nodes, "layout": layout}]})
    }

    fn seen(snap: &Value) -> bool {
        let doc = &documents(snap)[0];
        doc.seen(4, doc.clip_around(4))
    }

    #[test]
    fn what_was_scrolled_past_is_told_from_what_was_put_aside() {
        // Without the offsets neither can be told, and they are asked for.
        for y in [-280.0, -9999.0] {
            assert!(documents(&page(y, false))[0].scrolled_away());
            assert!(!seen(&page(y, false)));
        }
        assert!(!documents(&page(40.0, false))[0].scrolled_away());
        assert!(seen(&page(-280.0, true)) && !seen(&page(-9999.0, true)));
        // If they were not to be had, nothing may depend on the offset.
        let mut snap = page(-280.0, false);
        without_scrolls(&mut snap);
        assert!(seen(&snap));
    }
}

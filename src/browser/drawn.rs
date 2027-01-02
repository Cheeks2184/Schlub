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
pub const STYLES: [&str; 26] = [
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
    // `auto` on what is drawn over the whole page ([`Doc::on_top`]).
    "overlay",
    "direction",
    "flex-direction",
    "writing-mode",
    "flex-wrap",
    // What holds content that is placed by itself ([`Doc::holds`]).
    "transform",
    "translate",
    "scale",
    "rotate",
    "filter",
    "backdrop-filter",
    "perspective",
    "contain",
    "will-change",
    "overflow-clip-margin",
];

/// Places in [`STYLES`] of those that are not in [`Style`].
const OVERLAY: usize = 11;
const TRANSFORM: usize = 16;
const TRANSLATE: usize = 17;
const SCALE: usize = 18;
const ROTATE: usize = 19;
const FILTER: usize = 20;
const BACKDROP: usize = 21;
const PERSPECTIVE: usize = 22;
const CONTAIN: usize = 23;
const WILL_CHANGE: usize = 24;
const CLIP_MARGIN: usize = 25;

/// How many of the [`STYLES`], from the first, a page that is nearly too large is
/// still asked for. The others only tell where scrolled and placed content can be
/// seen, which without the offsets is not told anyway.
pub const PLAIN: usize = 12;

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

    /// Larger by `n` on each side.
    fn grown(self, n: f64) -> Rect {
        Rect { x: self.x - n, y: self.y - n, w: self.w + 2.0 * n, h: self.h + 2.0 * n }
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
    /// The whole document, as far as it can be scrolled.
    Page,
    /// What the window shows at the moment. Scrolling moves nothing that is `fixed`.
    Glass,
    Only(Rect),
}

/// Farther than anything on a page.
const FAR: f64 = 1e9;
const EVERYWHERE: Rect = Rect { x: -FAR, y: -FAR, w: 2.0 * FAR, h: 2.0 * FAR };

/// What is farther than this from an element it belongs to was put out of sight, as
/// pages do with text for screen readers.
const ASIDE: f64 = 1000.0;

/// How far the boxes of a document were scrolled, by row: how far and the size of all
/// the content, the box's own place and size without the bars, and its whole size. All
/// as the page measures them, before any zoom.
type Scrolled<'a> = [&'a [Value]; 3];

/// Where descendants can be seen, by how they are positioned: an absolutely
/// positioned element escapes the clipping boxes between it and its containing
/// block, and a fixed one all of them but those that hold it ([`Doc::holds`]).
///
/// A text that a person can see must never be missing, and one that they cannot see
/// does little harm. So a window is only ever as narrow as is certain: where the page
/// turns or mirrors a part, or draws it over everything else, it is taken wider.
#[derive(Debug, Clone, Copy)]
pub struct Clip {
    flow: Window,
    abs: Window,
    fixed: Window,
    /// Product of the opacities down to here is zero.
    pub transparent: bool,
    /// The opacity of the element that stands in it does not count ([`Clip::LIT`]).
    lit: bool,
    /// Nor does anything around it.
    alone: bool,
    /// Something down to here is turned or mirrored ([`Doc::warps`]): the way a box
    /// scrolls is not the way its content moves on the page.
    warped: bool,
}

impl Clip {
    pub const OPEN: Clip =
        Clip { flow: Window::Page, abs: Window::Page, fixed: Window::Glass, transparent: false, lit: false, alone: false, warped: false };
    /// As if the element that stands in it were in plain sight: nothing around it
    /// cuts it off, and nothing makes it transparent, itself included. What is
    /// inside it is seen or not as ever, a text put far beside it too ([`ASIDE`]).
    pub const LIT: Clip =
        Clip { flow: Window::All, abs: Window::All, fixed: Window::All, transparent: false, lit: true, alone: true, warped: false };

    /// The same place, as if neither what is around it nor the element that stands in
    /// it were transparent.
    pub fn opaque(self) -> Clip {
        Clip { transparent: false, lit: true, ..self }
    }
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
#[derive(Debug)]
pub struct Doc<'a> {
    pub url: &'a str,
    pub frame_id: &'a str,
    pub title: &'a str,
    /// [`Window::Page`] and [`Window::Glass`].
    page: Rect,
    glass: Rect,
    /// The size of all that the window scrolls over.
    content: (f64, f64),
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
    styles: Vec<[i32; STYLES.len()]>,
    bounds: Vec<Rect>,
    /// `None` if that answer was too large.
    scrolled: Option<Scrolled<'a>>,
    texts: Vec<&'a str>,
    strings: &'a [Value],
    clickable: Vec<bool>,
    checked: Vec<bool>,
    selected: Vec<bool>,
    pseudo: Vec<bool>,
    /// All the text of each generated element.
    parts: HashMap<u32, Vec<u32>>,
    closed_root: Vec<bool>,
    /// Whether something in the element is moved or turned in space. Empty if nothing on
    /// the page has a `perspective`: then that does not show.
    deep: Vec<bool>,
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
    list(&snap["documents"]).iter().map(|d| Doc::read(d, strings)).collect()
}

fn rect(b: &Value) -> Rect {
    let at = |k: usize| b[k].as_f64().unwrap_or(0.0);
    Rect { x: at(0), y: at(1), w: at(2), h: at(3) }
}

/// Does a clip path leave nothing of an element of size `w` by `h`? In the usual ways:
/// cut from two opposite sides by the whole of it, a circle without a size, or corners
/// that are all on one line. What is cut off of it otherwise counts as seen: a panel
/// that is half uncovered has words in that half.
fn clipped_to_nothing(path: &str, w: f64, h: f64) -> bool {
    let Some((shape, rest)) = path.split_once('(') else { return false };
    // Something to calculate, such as `calc(100% - 60px)`, may leave something, and so may
    // a path that is not one of the element's border box: a word after it says so.
    if rest.contains('(') || !rest.ends_with(')') {
        return false;
    }
    let zero = |t: Option<&str>| matches!(t, Some("0px" | "0%"));
    let mut words = rest.split([' ', ')']);
    match shape {
        "circle" => zero(words.next()),
        "ellipse" => zero(words.next()) || zero(words.next()),
        "polygon" => {
            let corners: Vec<&str> = rest.trim_end_matches(')').split(", ").filter(|c| c.contains(' ')).collect();
            let on_a_line = |k: usize| {
                let at = |c: &&str| c.split(' ').nth(k).map(str::to_string);
                corners.first().is_some_and(|f| corners.iter().all(|c| at(c) == at(f)))
            };
            on_a_line(0) || on_a_line(1)
        }
        "inset" => {
            // As with a margin: top, right, bottom and left, or fewer that count twice.
            let sides: Vec<&str> = rest.split([')', 'r']).next().unwrap_or("").split_whitespace().collect();
            let of = |k: usize, size: f64| {
                let side = sides.get(k).or_else(|| sides.get(k.saturating_sub(2))).or_else(|| sides.first()).copied().unwrap_or("");
                let part = side.strip_suffix('%').and_then(|n| n.parse::<f64>().ok()).map(|n| n / 100.0 * size);
                part.or_else(|| side.strip_suffix("px")?.parse().ok()).unwrap_or(0.0)
            };
            of(0, h) + of(2, h) >= h - 0.01 || of(1, w) + of(3, w) >= w - 0.01
        }
        _ => false,
    }
}

/// Does a style value have one of these words?
fn has_word(value: &str, words: &[&str]) -> bool {
    value.split([' ', ',']).any(|w| words.contains(&w))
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
        let styles = list(&l["styles"])
            .iter()
            .map(|r| std::array::from_fn(|k| r[k].as_i64().and_then(|v| i32::try_from(v).ok()).unwrap_or(-1)))
            .collect();
        let bounds = list(&l["bounds"]).iter().map(rect).collect();
        let scrolled = l["scrollRects"].as_array().map(|s| [s.as_slice(), list(&l["clientRects"]), list(&l["offsetRects"])]);
        let mut doc = Doc {
            url: of(&d["documentURL"]),
            frame_id: of(&d["frameId"]),
            title: of(&d["title"]),
            page: EVERYWHERE,
            glass: EVERYWHERE,
            content: (d["contentWidth"].as_f64().unwrap_or(0.0), d["contentHeight"].as_f64().unwrap_or(0.0)),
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
            deep: Vec::new(),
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
            scrolled,
            strings,
        };
        // Without the offsets it is not known what the window can show: anything.
        if let Some(w) = doc.rect(0).filter(|_| doc.scrolled.is_some()) {
            let at = |k: &str| d[k].as_f64().unwrap_or(0.0);
            doc.glass = Rect { x: at("scrollOffsetX"), y: at("scrollOffsetY"), ..w };
            doc.page = doc.whole(w);
        }
        doc.editor = doc.editors();
        doc.deep = doc.depths();
        doc
    }

    fn depths(&self) -> Vec<bool> {
        let word = |row: &[i32; STYLES.len()], k: usize| string(self.strings, row[k].into());
        if !self.styles.iter().any(|row| !matches!(word(row, PERSPECTIVE), "" | "none")) {
            return Vec::new();
        }
        let mut deep = vec![false; self.len()];
        // Parents come before their children.
        for i in (0..self.len()).rev() {
            let Some(p) = self.parent(i) else { continue };
            // By a third length, or around an axis.
            deep[p] |= deep[i]
                || self.style_word(i, TRANSFORM).starts_with("matrix3d")
                || self.style_word(i, TRANSLATE).split(' ').count() > 2
                || self.style_word(i, ROTATE).contains(' ');
        }
        deep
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
                Some(row) => string(self.strings, row[9].into()).starts_with("read-write"),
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
        let s = |k: usize| string(self.strings, row[k].into());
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
        row.map_or("", |r| string(self.strings, r[k].into()))
    }

    /// Where the children of element `i` can be seen, given where it can.
    pub fn clip(&self, i: usize, from: Clip) -> Clip {
        let (Some(st), Some(r)) = (self.style(i), self.rect(i)) else { return from };
        let from = self.on_top(i, from);
        let warped = from.warped || self.warps(i);
        let mut own = self.own(st, from);
        if from.alone {
            own = Window::Only(r.grown(ASIDE));
        }
        let mut flow = own;
        if self.scrolls(i) {
            flow = self.content(i, r, own, warped);
        } else if let Some(edge) = self.cut(i, st, r, warped) {
            flow = Window::Only(self.part(own, edge));
        }
        // A clip path takes all that stands in the element, also what is placed elsewhere.
        if !from.alone && self.gone(i, st, r) {
            let none = Window::Only(Rect { w: 0.0, h: 0.0, ..r });
            return Clip { flow: none, abs: none, fixed: none, transparent: from.transparent, lit: false, alone: false, warped };
        }
        let all = self.holds(i, st);
        let past = |beyond: Window| if from.lit { own } else { beyond };
        Clip {
            flow,
            abs: if all || st.position != "static" { flow } else { past(from.abs) },
            fixed: if all { flow } else { past(from.fixed) },
            transparent: from.transparent || (st.transparent && !from.lit),
            lit: false,
            alone: false,
            warped,
        }
    }

    /// The place that element `i` stands in. An open popover, a modal dialog and what
    /// fills the screen are drawn over the page: nothing around them in the document
    /// cuts them off, moves them or makes them transparent.
    fn on_top(&self, i: usize, from: Clip) -> Clip {
        // A text run has its parent's styles, and is where its parent is.
        let over = !from.alone && !self.is_text(i) && self.style_word(i, OVERLAY) == "auto";
        if over { Clip { lit: from.lit, ..Clip::OPEN } } else { from }
    }

    /// Is nothing left of element `i`, which stands at `r`, by its clip path?
    fn gone(&self, i: usize, st: Style, r: Rect) -> bool {
        // A length in the path is in its own size, not in that on the page, which may be
        // zoomed.
        let own = self.scrolled.and_then(|[.., o]| o.get(self.laid[i]? as usize)).filter(|o| !list(o).is_empty()).map_or(r, rect);
        !matches!(st.clip_path, "" | "none") && clipped_to_nothing(st.clip_path, own.w, own.h)
    }

    /// Where element `i`, which does not scroll, cuts its content off, if it does.
    fn cut(&self, i: usize, st: Style, r: Rect, warped: bool) -> Option<Rect> {
        // A row, and a group of rows, does not cut a cell that goes on in the next ones.
        let rows = st.display.starts_with("table-") && !matches!(st.display, "table-cell" | "table-caption");
        if rows || matches!(st.display, "inline" | "contents") {
            return None;
        }
        // The window's own scrolling is not a clipping box, and a page that locks it
        // while a dialog is open still shows what it showed. But a `<body>` whose words
        // do not go to the window ([`Doc::scrolls`]) is a box like others.
        let root = matches!(self.names[i], "HTML" | "BODY");
        let boxed = self.names[i] == "BODY" && self.speaks_for_itself(i);
        let cuts = |o: &str| if root { boxed && o == "clip" } else { matches!(o, "hidden" | "clip") };
        let sealed = !root && has_word(self.style_word(i, CONTAIN), &["paint", "strict", "content"]);
        let [x, y] = st.overflow.map(|o| sealed || cuts(o));
        if !x && !y {
            return None;
        }
        // At the inside of the border, unless the page names another place. Then at the
        // farthest that it can mean.
        let mut edge = self.room(i, r).filter(|_| !warped).map_or(r, |(.., port, _)| port);
        let margin = self.style_word(i, CLIP_MARGIN);
        if !matches!(margin, "" | "0px" | "padding-box" | "padding-box 0px") {
            let px = margin.split(' ').find_map(|w| w.strip_suffix("px")?.parse::<f64>().ok()).unwrap_or(0.0);
            let larger = self.room(i, r).map_or(1.0, |(.., (kx, ky))| kx.max(ky).max(1.0));
            edge = r.grown(px * larger);
        }
        // Only the cut axis limits.
        if !x && !warped {
            (edge.x, edge.w) = (EVERYWHERE.x, EVERYWHERE.w);
        }
        if !y && !warped {
            (edge.y, edge.h) = (EVERYWHERE.y, EVERYWHERE.h);
        }
        (!warped || (x && y)).then_some(edge)
    }

    /// Does `<body>` keep what it says of its overflow for itself? It says it of the
    /// window unless `<html>` says something.
    fn speaks_for_itself(&self, body: usize) -> bool {
        self.parent(body).and_then(|h| self.style(h)).is_some_and(|s| s.overflow.iter().any(|o| !matches!(*o, "" | "visible")))
    }

    /// May element `i` scroll, whatever is in it at the moment? For `<html>`, the window,
    /// unless the page locks it.
    pub fn may_scroll(&self, i: usize) -> bool {
        if self.names[i] != "HTML" {
            return self.scrolls(i);
        }
        let says = self.roots().into_iter().filter_map(|r| self.style(r)).map(|s| s.overflow);
        let first = says.into_iter().find(|o| o.iter().any(|o| !matches!(*o, "" | "visible")));
        !first.is_some_and(|o| o.iter().all(|o| matches!(*o, "hidden" | "clip")))
    }

    /// Is the element a box of its own that scrolls what it has no room for? What
    /// `<html>` says of this is said of the window, and what `<body>` says too,
    /// unless `<html>` says something: many an app scrolls in `<body>` that way.
    fn scrolls(&self, i: usize) -> bool {
        let own = match self.names[i] {
            "HTML" => false,
            "BODY" => self.speaks_for_itself(i),
            _ => true,
        };
        own && self.style(i).is_some_and(|s| {
            !matches!(s.display, "inline" | "contents")
                && (self.names[i] == "SELECT" || s.overflow.iter().any(|o| matches!(*o, "auto" | "scroll" | "overlay")))
        })
    }

    /// Does content that is `fixed` belong to element `i`, and not to the window? Then
    /// content that is `absolute` does too, whatever the element's own position.
    fn holds(&self, i: usize, st: Style) -> bool {
        const MOVES: [&str; 8] = ["transform", "translate", "scale", "rotate", "filter", "backdrop-filter", "perspective", "contain"];
        if matches!(st.display, "inline" | "contents") {
            return false;
        }
        let set = |k: usize| !matches!(self.style_word(i, k), "" | "none");
        // A filter on `<html>` is one on the window.
        let root = self.names[i] == "HTML";
        [TRANSFORM, TRANSLATE, SCALE, ROTATE, PERSPECTIVE].into_iter().any(set)
            || (!root && (set(FILTER) || set(BACKDROP)))
            || has_word(self.style_word(i, CONTAIN), &["layout", "paint", "strict", "content"])
            || has_word(self.style_word(i, WILL_CHANGE), &MOVES)
            || (!root && (st.lazy || st.skipped))
    }

    /// Does element `i` turn, slant or mirror what is in it, and not only move it or
    /// draw it at another size?
    fn warps(&self, i: usize) -> bool {
        let set = |k: usize| !matches!(self.style_word(i, k), "" | "none");
        let numbers = |k: usize| -> Vec<f64> {
            let word = self.style_word(i, k);
            word[word.find('(').map_or(0, |p| p + 1)..].split([',', ' ', ')']).filter_map(|n| n.parse().ok()).collect()
        };
        // One in space has sixteen numbers. Those on the diagonal say how large, the last
        // four but one where to.
        let upright = |m: &[f64]| match *m {
            [a, b, c, d, _, _] => a > 0.0 && d > 0.0 && b.abs() + c.abs() < 1e-6,
            _ => m.len() == 16 && (0..16).all(|k| if k % 5 == 0 { m[k] > 0.0 } else { k > 11 || m[k].abs() < 1e-6 }),
        };
        // The angle comes last, after the axis. Pages leave it at zero between two moves.
        let turned = self.style_word(i, ROTATE).split(' ').next_back().and_then(|a| a.strip_suffix("deg")?.parse::<f64>().ok());
        // `perspective` alone does nothing. But what is nearer in it moves by more than the
        // box around it scrolls.
        (set(PERSPECTIVE) && self.deep.get(i) == Some(&true))
            || (set(ROTATE) && turned.is_none_or(|a| a % 360.0 != 0.0))
            || (set(SCALE) && !numbers(SCALE).iter().all(|n| *n > 0.0))
            || (set(TRANSFORM) && !upright(&numbers(TRANSFORM)))
    }

    /// The document, as far as it can be scrolled, for a window of size `w`. Where it is
    /// not certain, more.
    fn whole(&self, w: Rect) -> Rect {
        // The window takes its direction from `<body>`, and from `<html>` without one.
        let roots = self.roots();
        let (left, up) = roots.last().map_or((false, false), |i| self.goes_back(*i, false));
        // And what it does not scroll to from the first of them that says so. Pages
        // park menus beside the window that way. One that stops all scrolling does so
        // for a while, as long as a dialog is open, unless `<body>` scrolls instead. Then
        // it is no higher than the window, which was never scrolled itself: one that only
        // hides what is beside it is as high as the page.
        let hides = |o: &str| matches!(o, "hidden" | "clip");
        if let [html, body] = roots[..]
            && hides(self.style_word(html, 5))
            && hides(self.style_word(html, 6))
            && self.scrolls(body)
            && self.rect(body).is_some_and(|b| b.y + b.h <= w.y + w.h + 1.0)
            && self.glass == w
        {
            return w;
        }
        let beside = roots.iter().map(|i| (self.style_word(*i, 5), self.style_word(*i, 6))).find(|o| !matches!(o.0, "" | "visible"));
        let shut = beside.is_some_and(|(x, y)| hides(x) && !hides(y));
        // It may have been scrolled before it was shut: what is in sight is seen.
        let (from, to) = (self.glass.x.min(0.0), (self.glass.x + self.glass.w).max(w.x + w.w));
        let side = |back: bool, end: f64, shut: bool| match (back, shut) {
            (_, true) => (from, to - from),
            (true, _) => (-FAR, FAR + end),
            _ => (0.0, FAR),
        };
        let ((x, w), (y, h)) = (side(left, w.x + w.w, shut), side(up, w.y + w.h, false));
        Rect { x, y, w, h }
    }

    /// The part of `r` that can be seen in `window`.
    fn part(&self, window: Window, r: Rect) -> Rect {
        match window {
            Window::All => r,
            Window::Page => self.page.and(r),
            Window::Glass => self.glass.and(r),
            Window::Only(w) => w.and(r),
        }
    }

    fn shows(&self, window: Window, r: Rect) -> bool {
        let seen = self.part(window, r);
        // A thin thing (a hairline rule, a one-pixel glyph) is seen when none
        // of it is cut away.
        seen.w > 0.0 && seen.h > 0.0 && (seen.w >= MIN_SEEN.min(r.w)) && (seen.h >= MIN_SEEN.min(r.h))
    }

    /// Where the content of scrolling box `i`, which stands at `r`, can be seen: in
    /// the part of the box that can be seen itself, moved by as much as the box can
    /// still be scrolled to each side. So it is the same wherever the box was scrolled
    /// to. Text that a page puts out of sight by a place far to the left is outside,
    /// and so is what is cut off at a side that does not scroll.
    ///
    /// If the offsets were not to be had, all of it is shown: better one text too many
    /// than what is said depending on the offset, which in a list tells the chosen one.
    /// Turned or mirrored content may move any way on the page, and in space by any
    /// measure. So there all of it is shown too, if the box has anything to scroll.
    fn content(&self, i: usize, r: Rect, own: Window, warped: bool) -> Window {
        let none = Window::Only(Rect { w: 0.0, h: 0.0, ..r });
        if !self.shows(own, r) {
            return none;
        }
        let Some(([left, right], [up, down], port, scale)) = self.room(i, r) else { return Window::All };
        if warped {
            return if left + right + up + down > 0.0 { Window::All } else { Window::Only(self.part(own, r)) };
        }
        let port = self.part(own, port);
        // Through a strip that is thinner than anything one can see, nothing is seen either.
        if port.w < MIN_SEEN || port.h < MIN_SEEN {
            return none;
        }
        let (kx, ky) = scale;
        Window::Only(Rect { x: port.x - left * kx, y: port.y - up * ky, w: port.w + (left + right) * kx, h: port.h + (up + down) * ky })
    }

    /// How much farther scrolling box `i`, which stands at `r`, can be scrolled to the
    /// left and right, and up and down; then its place without borders and bars, and
    /// its size on the page for its size as it measures itself, which differ where
    /// something around it is zoomed or scaled.
    #[allow(clippy::type_complexity)]
    fn room(&self, i: usize, r: Rect) -> Option<([f64; 2], [f64; 2], Rect, (f64, f64))> {
        let row = self.laid[i]? as usize;
        let [s, c, o] = self.scrolled?.map(|v| v.get(row).filter(|v| !list(v).is_empty()).map(rect));
        let (s, c, o) = (s?, c?, o?);
        // A list reaches each of its choices by its keys, whatever a stylesheet hides
        // of it, such as its bar.
        let st = self.style(i)?;
        let moves = |k: usize| self.names[i] == "SELECT" || matches!(st.overflow[k], "auto" | "scroll" | "overlay");
        let (leftward, upward) = self.goes_back(i, matches!(st.display, "flex" | "inline-flex"));
        // The offset counts from zero, where the content begins, down to minus the
        // whole way if it goes on backwards.
        let sides = |way: f64, offset: f64, back: bool, moves: bool| {
            let way = if moves { way.max(0.0) } else { 0.0 };
            let before = if !moves {
                0.0
            } else if back {
                way + offset
            } else {
                offset
            };
            [before.clamp(0.0, way), (way - before).clamp(0.0, way)]
        };
        let scale = |drawn: f64, whole: f64| if whole > 0.0 { drawn / whole } else { 1.0 };
        let (kx, ky) = (scale(r.w, o.w), scale(r.h, o.h));
        let port = Rect { x: r.x + c.x * kx, y: r.y + c.y * ky, w: c.w * kx, h: c.h * ky };
        Some((sides(s.w - c.w, s.x, leftward, moves(0)), sides(s.h - c.h, s.y, upward, moves(1)), port, (kx, ky)))
    }

    /// How much farther the window can be scrolled to the left and right, and up and
    /// down. It hides what the first of `<html>` and `<body>` that says so hides.
    fn window_room(&self) -> ([f64; 2], [f64; 2]) {
        let roots = self.roots();
        let Some(size) = self.rect(0).filter(|_| !roots.is_empty()) else { return Default::default() };
        let says = roots.iter().map(|i| [5, 6].map(|k| self.style_word(*i, k))).find(|o| o.iter().any(|o| !matches!(*o, "" | "visible")));
        let shut = says.map_or([false; 2], |o| o.map(|o| matches!(o, "hidden" | "clip")));
        // Where the page begins is zero, also on one that goes on to the left.
        let side = |from: f64, seen: f64, whole: f64, back: bool, shut: bool| match whole - seen {
            way if shut || way <= 0.0 => [0.0, 0.0],
            way if back => [(way + from).clamp(0.0, way), (-from).clamp(0.0, way)],
            way => [from.clamp(0.0, way), (way - from).clamp(0.0, way)],
        };
        let (left, up) = self.goes_back(roots[roots.len() - 1], false);
        (side(self.glass.x, size.w, self.content.0, left, shut[0]), side(self.glass.y, size.h, self.content.1, up, shut[1]))
    }

    /// `<html>` and `<body>`.
    fn roots(&self) -> Vec<usize> {
        (0..self.len()).filter(|i| matches!(self.names[*i], "HTML" | "BODY")).take(2).collect()
    }

    /// To which sides element `i` (the window, if `i` is `<html>`) can still be scrolled, or `None` if that was not to
    /// be had.
    pub fn scrolls_to(&self, i: usize) -> Option<Vec<&'static str>> {
        self.scrolled?;
        let ([left, right], [up, down]) = if self.names[i] == "HTML" {
            self.window_room()
        } else if self.scrolls(i) {
            let (x, y, ..) = self.room(i, self.rect(i)?)?;
            (x, y)
        } else {
            return Some(Vec::new());
        };
        // The sizes are rounded, so a single pixel may not be there.
        Some([("up", up), ("down", down), ("left", left), ("right", right)].into_iter().filter(|(_, n)| *n > 1.0).map(|(d, _)| d).collect())
    }

    /// Does the content of element `i` go on to the left, and upwards, from where it
    /// begins? By its writing mode and direction, and in a flexible box by the order of
    /// its items and lines. Compared with Chrome's own for 840 combinations
    /// (evidence/s13b/page-view/README.md).
    fn goes_back(&self, i: usize, flex: bool) -> (bool, bool) {
        let [direction, order, mode, wrap] = [12, 13, 14, 15].map(|k| self.style_word(i, k));
        // Along a line, and from line to line.
        let (mut along, mut across) = (direction == "rtl", false);
        if flex {
            let (reverse, wrap) = (order.ends_with("reverse"), wrap == "wrap-reverse");
            let (main, cross) = if order.starts_with("column") { (&mut across, &mut along) } else { (&mut along, &mut across) };
            *main ^= reverse;
            *cross ^= wrap;
        }
        if mode.starts_with("vertical") || mode.starts_with("sideways") {
            (mode.ends_with("-rl") != across, along != (mode == "sideways-lr"))
        } else {
            (along, across)
        }
    }

    fn own(&self, st: Style, from: Clip) -> Window {
        match st.position {
            "fixed" => from.fixed,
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
        let within = self.on_top(i, within);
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
        let within = self.on_top(i, within);
        // A text run has its parent's styles in the snapshot; its parent's
        // position is already in `within`.
        let window = if self.is_text(i) { within.flow } else { self.own(st, within) };
        if !self.is_text(i) && !within.alone && self.gone(i, st, r) {
            return false;
        }
        st.visible && r.w > 0.0 && r.h > 0.0 && self.shows(window, r)
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    /// A box at the top of a page with a text in it that begins at `y`.
    fn page(y: f64, rects: bool) -> Value {
        let row = |overflow: i64| json!([0, 1, 2, 3, 4, overflow, overflow, 3, 3, 3, 3, 3, 6, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3]);
        let mut layout = json!({
            "nodeIndex": [0, 1, 2, 3, 4],
            "styles": [[], row(1), row(1), row(5), row(1)],
            "bounds": [[0, 0, 800, 600], [0, 0, 800, 600], [0, 0, 800, 600], [0, 0, 200, 100], [0, y, 200, 20]],
            "text": [-1, -1, -1, -1, -1],
        });
        if rects {
            // Scrolled down by 300 of 1,000.
            layout["scrollRects"] = json!([[], [0, 0, 800, 600], [0, 0, 800, 600], [0, 300, 200, 1000], [0, 0, 200, 20]]);
            layout["clientRects"] = json!([[], [0, 0, 800, 600], [0, 0, 800, 600], [0, 0, 200, 100], [0, 0, 200, 20]]);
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
        assert!(seen(&page(-280.0, true)) && !seen(&page(-9999.0, true)));
        // If the offsets were not to be had, nothing may depend on them.
        assert!(seen(&page(-280.0, false)) && seen(&page(-9999.0, false)));
    }

    #[test]
    fn only_a_clip_of_all_of_it_hides_an_element() {
        let hides = |p: &str| clipped_to_nothing(p, 200.0, 100.0);
        for p in [
            "inset(50%)",
            "inset(100%)",
            "inset(0% 100% 0% 0%)",
            "inset(0px 50%)",
            "inset(50% round 4px)",
            "inset(0px 0px 100px)",
            "inset(40% 0px 60px)",
            "circle(0px at 50% 50%)",
            "circle(0% at 0px 0px)",
            "ellipse(50% 0px at 50% 50%)",
            "polygon(0px 0px, 0px 0px, 0px 100%, 0px 100%)",
            "polygon(evenodd, 0px 100%, 100% 100%, 50% 100%)",
        ] {
            assert!(hides(p), "{p}");
        }
        for p in [
            "inset(calc(100% - 100px) 0px 0px)",
            "inset(0px 0px 100px) margin-box",
            "inset(0px calc(100% - 240px) 0px 0px)",
            "polygon(calc(100% - 200px) 0px, calc(100% - 10px) 0px, calc(100% - 10px) 100%)",
            "none",
            "",
            "inset(50% 0px 0px)",
            "inset(50% 0px 0px 0px)",
            "inset(0px 0px 50%)",
            "inset(0px 100px 0px 0px)",
            "inset(0px)",
            "inset(40%)",
            "circle(50%)",
            "circle(50% at 0px 0px)",
            "ellipse(50% 40% at 0px 0px)",
            "polygon(0px 0px, 100% 0px, 0px 100%)",
            "url(\"#mask\")",
        ] {
            assert!(!hides(p), "{p}");
        }
    }
}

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
pub const STYLES: [&str; 10] = [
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
];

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
    All,
    Only(Rect),
}

impl Window {
    fn shows(self, r: Rect) -> bool {
        let seen = match self {
            Window::All => r,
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
}

impl Clip {
    pub const OPEN: Clip = Clip { flow: Window::All, abs: Window::All, transparent: false };
}

/// What an element says, as digests (see [`Doc::words`]). A handle holds those
/// that matter for what its line said, and a fresh reading has all.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Told {
    /// Of the text drawn in it.
    pub text: Option<u64>,
    /// The same, but any text without a letter or digit counts as none: beside
    /// a name, a tick that comes and goes is a state and not another control.
    pub words: Option<u64>,
    /// Of its own `aria-label` and `title`: a line tells a symbol or an empty
    /// box by them. A tooltip that no line shows may change ("2 unread") and
    /// the element is still what its line said.
    pub label: Option<u64>,
}

impl Told {
    pub fn fits(self, o: Told) -> bool {
        let same = |a: Option<u64>, b: Option<u64>| a.zip(b).is_none_or(|(a, b)| a == b);
        same(self.text, o.text) && same(self.words, o.words) && same(self.label, o.label)
    }

    /// All that either knows.
    pub fn or(self, o: Told) -> Told {
        Told { text: self.text.or(o.text), words: self.words.or(o.words), label: self.label.or(o.label) }
    }
}

/// Are two texts that follow each other kept apart by their places alone? Two
/// words in neighbouring elements often are, by a margin: "Price" and "12" must
/// not read as "Price12". The page view writes a space there, and a handle
/// compares by the same rule, or it would know another text than its line says.
pub fn apart(a: Option<Rect>, b: Option<Rect>) -> bool {
    a.zip(b).is_some_and(|(a, b)| b.x > a.x + a.w + 1.5 || b.y >= a.y + a.h - 1.0 || b.y + b.h <= a.y + 1.0 || b.x + b.w < a.x)
}

/// A polynomial digest of a text that can be put together from the digests of
/// its parts. Not cryptographic, like `index::digest`. Spaces count as one
/// space between words, wherever they stand: `Invoice 1 23` is not
/// `Invoice 12 3`, and a text is the same one however it is split.
#[derive(Debug, Clone, Copy)]
struct Words {
    hash: u64,
    /// The base to the power of the number of characters.
    power: u64,
    count: u64,
    /// Is there a letter or a digit?
    worded: bool,
    /// A space before the first character, and after the last. Without any
    /// characters both say whether there was a space.
    lead: bool,
    trail: bool,
    /// Boxes of the first and the last text, to see a gap that is no space.
    first: Option<Rect>,
    last: Option<Rect>,
}

impl Words {
    const NONE: Words = Words { hash: 0, power: 1, count: 0, worded: false, lead: false, trail: false, first: None, last: None };
    /// Nothing but a space: the edge of a block, a picture, a field.
    const SPACE: Words = Words { lead: true, trail: true, ..Words::NONE };
    /// A prime, 2^61 - 1.
    const PRIME: u64 = (1 << 61) - 1;
    const BASE: u64 = 0x0f0f_3c3c_5a5a_9669;

    fn times(a: u64, b: u64) -> u64 {
        (u128::from(a) * u128::from(b) % u128::from(Words::PRIME)) as u64
    }

    fn push(&mut self, c: char) {
        self.hash = (Words::times(self.hash, Words::BASE) + u64::from(u32::from(c)) + 1) % Words::PRIME;
        self.power = Words::times(self.power, Words::BASE);
        self.count += 1;
        self.worded |= c.is_alphanumeric();
    }

    /// Characters that no line shows do not count (`page::dropped`).
    fn of(s: &str, at: Option<Rect>) -> Words {
        let mut w = Words::NONE;
        for c in s.chars().filter(|c| !super::page::dropped(*c)) {
            if c.is_whitespace() {
                w.lead |= w.count == 0;
                w.trail = true;
                continue;
            }
            if std::mem::take(&mut w.trail) && w.count > 0 {
                w.push(' ');
            }
            w.push(c);
        }
        w.at(at)
    }

    fn at(self, at: Option<Rect>) -> Words {
        let at = at.filter(|_| self.count > 0);
        Words { first: at, last: at, ..self }
    }

    fn then(self, o: Words) -> Words {
        if self.count == 0 {
            return Words { lead: o.lead || self.lead, trail: o.trail || (o.count == 0 && self.lead), ..o };
        }
        if o.count == 0 {
            return Words { trail: self.trail || o.lead, ..self };
        }
        let mut w = self;
        if self.trail || o.lead || apart(self.last, o.first) {
            w.push(' ');
        }
        Words {
            hash: (Words::times(w.hash, o.power) + o.hash) % Words::PRIME,
            power: Words::times(w.power, o.power),
            count: w.count + o.count,
            worded: w.worded || o.worded,
            lead: self.lead,
            trail: o.trail,
            first: self.first,
            last: o.last,
        }
    }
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
}

/// One document of the snapshot.
#[derive(Debug, Default)]
pub struct Doc<'a> {
    pub url: &'a str,
    pub frame_id: &'a str,
    pub title: &'a str,
    /// Right-to-left documents scroll to the left, so content there is
    /// reachable.
    rtl: bool,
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
    list(&snap["documents"]).iter().map(|d| Doc::read(d, strings)).collect()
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
        let bounds = list(&l["bounds"])
            .iter()
            .map(|b| {
                let at = |k: usize| b[k].as_f64().unwrap_or(0.0);
                Rect { x: at(0), y: at(1), w: at(2), h: at(3) }
            })
            .collect();
        let mut doc = Doc {
            url: of(&d["documentURL"]),
            frame_id: of(&d["frameId"]),
            title: of(&d["title"]),
            rtl: false,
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
            strings,
        };
        doc.rtl = (0..len.min(8)).any(|i| doc.names[i] == "HTML" && doc.attr(i, "dir").is_some_and(|v| v.eq_ignore_ascii_case("rtl")));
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

    /// Digest of the words a person sees in each element, in order, without
    /// what stands in fields and editors. It says whether an element still
    /// shows what a line of the page view said of it (`refs::RefEntry::text`),
    /// so it depends on the words and the spaces between them, not on how they
    /// are spread over elements. One pass: the digest of an element is put
    /// together from those of its children.
    pub fn words(&self) -> Vec<Option<Told>> {
        let len = self.len();
        let mut clips: Vec<Clip> = Vec::with_capacity(len);
        for i in 0..len {
            // Where this node's children can be seen.
            let from = self.parent(i).map_or(Clip::OPEN, |p| clips[p]);
            clips.push(if self.is_text(i) { from } else { self.clip(i, from) });
        }
        let mut sums = vec![Words::NONE; len];
        // A long text that a stylesheet repeats is digested once.
        let mut known: HashMap<(*const u8, usize), Words> = HashMap::new();
        // (One put together from parts is a copy, whose address says nothing.)
        let mut of = |t: &Cow<'a, str>, at: Option<Rect>| {
            let Cow::Borrowed(t) = t else { return Words::of(t, at) };
            if t.len() < 1024 {
                return Words::of(t, at);
            }
            known.entry((t.as_ptr(), t.len())).or_insert_with(|| Words::of(t, None)).at(at)
        };
        for i in (0..len).rev() {
            if matches!(self.names[i], "INPUT" | "TEXTAREA" | "SELECT") || self.editor[i] {
                // Its line has a mark there, if it is drawn.
                sums[i] = if self.style(i).is_some() { Words::SPACE } else { Words::NONE };
                continue;
            }
            let from = self.parent(i).map_or(Clip::OPEN, |p| clips[p]);
            let mut sum = match self.text(i) {
                // The triangle of a summary turns when its box is opened.
                Some(t) if self.names[i] == "::marker" && !t.chars().any(char::is_alphanumeric) => Words::NONE,
                // A space at the end of a line has no width, and is one still.
                Some(t) if self.seen(i, from) || t.trim().is_empty() => of(&t, self.rect(i)),
                _ => Words::NONE,
            };
            for k in self.kids(i) {
                sum = sum.then(sums[k]);
            }
            // Where `page::Build::walk` ends a line, leaves a gap or puts a mark.
            let mark = matches!(self.names[i], "IMG" | "CANVAS" | "VIDEO" | "AUDIO" | "IFRAME") && self.seen(i, from);
            if !self.flows(i) || mark {
                sum = Words::SPACE.then(sum).then(Words::SPACE);
            }
            sums[i] = sum;
        }
        let told = |i: usize| Told {
            text: Some(sums[i].hash),
            words: Some(if sums[i].worded { sums[i].hash } else { 0 }),
            label: Some(self.label(i).map_or(0, super::index::digest)),
        };
        (0..len).map(|i| (self.has_box(i) || sums[i].count > 0).then(|| told(i))).collect()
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

    /// Does the text around an element go on beside it, without a space?
    pub fn flows(&self, i: usize) -> bool {
        let inline = |s: Style<'_>| matches!(s.display, "inline" | "contents") || s.display.starts_with("ruby");
        self.is_text(i) || (self.names[i] != "BR" && self.style(i).is_none_or(inline))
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
        })
    }

    /// Where the children of element `i` can be seen, given where it can.
    pub fn clip(&self, i: usize, from: Clip) -> Clip {
        let (Some(st), Some(r)) = (self.style(i), self.rect(i)) else { return from };
        let own = self.own(st, from);
        let mut flow = own;
        // The window's own scrolling is not a clipping box, and a page that
        // locks it while a dialog is open still shows what it showed.
        let root = matches!(self.names[i], "HTML" | "BODY");
        if !root && st.display != "inline" && st.display != "contents" {
            let cuts = |o: &str| matches!(o, "hidden" | "clip");
            let scrolls = |o: &str| matches!(o, "auto" | "scroll" | "overlay");
            if scrolls(st.overflow[0]) || scrolls(st.overflow[1]) {
                // Everything inside can be scrolled to, if the box is seen.
                flow = if own.shows(r) { Window::All } else { Window::Only(Rect { w: 0.0, h: 0.0, ..r }) };
            } else if cuts(st.overflow[0]) || cuts(st.overflow[1]) {
                // Only the cut axis limits.
                let mut w = Rect { x: -1e9, y: -1e9, w: 2e9, h: 2e9 };
                if cuts(st.overflow[0]) {
                    (w.x, w.w) = (r.x, r.w);
                }
                if cuts(st.overflow[1]) {
                    (w.y, w.h) = (r.y, r.h);
                }
                flow = Window::Only(match own {
                    Window::All => w,
                    Window::Only(o) => o.and(w),
                });
            }
        }
        // The usual ways to clip an element to nothing.
        if st.clip_path.starts_with("inset(50%") || st.clip_path.starts_with("inset(100%") || st.clip_path == "circle(0px at 50% 50%)" {
            flow = Window::Only(Rect { w: 0.0, h: 0.0, ..r });
        }
        Clip { flow, abs: if st.position == "static" { from.abs } else { flow }, transparent: from.transparent || st.transparent }
    }

    fn own(&self, st: Style, from: Clip) -> Window {
        match st.position {
            "fixed" => Window::All,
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
        within.transparent || (!self.is_text(i) && self.style(i).is_some_and(|s| s.transparent))
    }

    /// [`Doc::seen`] but for transparency: pages lay a transparent field over
    /// the box they draw for it, and a person's click lands in the field.
    pub fn reachable(&self, i: usize, within: Clip) -> bool {
        let (Some(st), Some(r)) = (self.style(i), self.rect(i)) else { return false };
        // A text run has its parent's styles in the snapshot; its parent's
        // position is already in `within`.
        let window = if self.is_text(i) { within.flow } else { self.own(st, within) };
        st.visible
            && r.w > 0.0
            && r.h > 0.0
            // Left of or above the document, where no scrolling leads.
            && (r.x + r.w > 0.0 || self.rtl)
            && r.y + r.h > 0.0
            && window.shows(r)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_do_not_depend_on_how_they_are_split() {
        let of = |s: &str| Words::of(s, None);
        let whole = of("Order 17, 3 May");
        let parts = of("Or").then(of("der ")).then(Words::NONE).then(of(" 17, 3 M").then(of("ay")));
        assert_eq!((whole.hash, whole.count), (parts.hash, parts.count));
        for other in ["Order 71, 3 May", "Order 17, 3 Ma", "rOder 17, 3 May", "Order 1 7, 3 May", "Order17, 3 May", ""] {
            assert_ne!(whole.hash, of(other).hash, "{other:?}");
        }
        // A change far beyond any cap on names is a change.
        let long = "é".repeat(5_000);
        assert_ne!(of(&format!("{long}17")).hash, of(&format!("{long}42")).hash);
        // A space counts wherever it stands, once, and in any grouping.
        let (a, b, gap) = (of("1"), of("23"), Words::SPACE);
        for w in [
            a.then(gap).then(b),
            a.then(gap.then(b)),
            a.then(gap.then(gap)).then(of(" 23")),
            of("1\n\t 23"),
            gap.then(a).then(gap).then(b).then(gap),
        ] {
            assert_eq!(w.hash, of("1 23").hash);
        }
        assert_eq!(a.then(b).hash, of("12").then(of("3")).hash);
        // So does a margin between two texts, and a new line.
        let at = |x: f64, y: f64| Some(Rect { x, y, w: 10.0, h: 10.0 });
        let beside = |x, y| Words::of("1", at(0.0, 0.0)).then(Words::of("23", at(x, y))).hash;
        assert_eq!((beside(10.0, 0.0), beside(20.0, 0.0), beside(0.0, 12.0)), (of("123").hash, of("1 23").hash, of("1 23").hash));
    }
}

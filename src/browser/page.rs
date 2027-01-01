//! The page view (S13b, `--experiment page-view`): the page as a person would
//! read it, in plain lines, with a handle on everything that can be operated.
//!
//! ```text
//! # Order 17
//! Ordered on 3 May. Questions? See [e4 link "returns" /help/returns].
//! [e5 textbox "Note" = "Leave at the door"]
//! Item | Price
//! Lamp | 20 €
//! [e6 button "Cancel order"]
//! ```
//!
//! **Two sources.** What is drawn, and in what order, comes from the layout
//! snapshot (`drawn.rs`). What an element is, its name and states, and the
//! identity behind its handle come from the accessibility index, as in every
//! other view, so a handle from here means what a ref always means. The index
//! is read *first*: a handle can then only be older than the text beside it,
//! and acting on it is refused as stale when the element changed in between.
//!
//! **Nothing disappears silently** (R2). Text is left out for one of three
//! reasons, each said: the line that repeats it is shown (a button's text is
//! its name, a field's label is the field's name); it is laid out but cannot
//! be seen (counted, [`Page::undrawn`]); or a limit was reached (a mark at
//! that place).
//!
//! **Page text is data** (R8). Schlub's own words stand in square brackets
//! that begin with a handle (`[e5 …`), a frame (`[f1 …`), a count of what is
//! missing (`[+ …`) or one of [`MARK_WORDS`]. Page text that would read as
//! such a mark gets a backslash before its bracket, as do quotes inside
//! quoted page text, and it can never start a line of its own: line breaks
//! come from the page's layout only. See [`plain`] and [`quoted`].
//!
//! **Handles are issued late**, for the lines an answer returns
//! ([`render`]): a page with more controls than the ref table holds would
//! otherwise push out its own first handles.

use std::collections::{HashMap, HashSet};

use super::drawn::{Clip, Doc, Rect};
use super::frames::{key, slot_of};
use super::index::{MAX_NAME, MAX_VALUE, PageIndex};
use super::refs::{ANY_PLACE, RefEntry, RefTable, text_digest};
use super::view::{self, FieldValue, INTERACTIVE, PageMarks, STATES, VALUE_ROLES};
use crate::policy::{origin_of, redact_url};

/// Longest line, in bytes. Longer paragraphs continue on the next.
const MAX_LINE: usize = 2000;
/// Everything kept for one page view, in bytes of text. What lies beyond is
/// named at the end of the last line kept.
pub const MAX_PAGE_BYTES: usize = 4 * 1024 * 1024;
/// Nesting followed structurally. What lies deeper is shown as plain text.
const MAX_DEPTH: u16 = 200;
/// Longest text inside one of Schlub's marks (bytes), cut with an ellipsis. A
/// mark is never split over two lines, so it must fit the largest answer.
const MAX_QUOTED: usize = MAX_NAME;
/// Longest address and longest hint for an unnamed control (bytes).
const MAX_ADDRESS: usize = 200;
const MAX_HINT: usize = 60;
/// Lines one table row may have and still be written as one.
const MAX_ROW_LINES: usize = 30;

/// First words of Schlub's marks that carry no handle.
pub const MARK_WORDS: &[&str] = &[
    "alert",
    "audio",
    "button",
    "canvas",
    "checkbox",
    "clickable",
    "combobox",
    "date",
    "dialog",
    "editable",
    "end",
    "frame",
    "image",
    "link",
    "listbox",
    "meter",
    "option",
    "page",
    "part",
    "progressbar",
    "radio",
    "slider",
    "spinbutton",
    "status",
    "textbox",
    "time",
    "video",
];

/// Roles Chrome gives the native pickers, and what the view calls them.
const PICKERS: &[(&str, &str)] =
    &[("Date", "date field"), ("DateTime", "date and time field"), ("InputTime", "time field"), ("ColorWell", "color field")];

/// A control (or other element that can be acted on) in a line.
#[derive(Debug, Clone, PartialEq)]
pub struct Handle {
    key: i64,
    role: String,
    name: String,
    ctx: u64,
    root: Option<i64>,
    /// Digest of its text, for an element that the line tells by its text.
    text: Option<u64>,
    /// What is written after the handle.
    body: String,
}

#[derive(Debug, Clone, PartialEq)]
enum Seg {
    /// Page text, as read.
    Text(String),
    Handle(Box<Handle>),
    /// Schlub's words, page text in them already quoted.
    Mark(String),
    /// Between two cells of a row.
    Bar,
}

impl Seg {
    /// Roughly the bytes it is written with.
    fn len(&self) -> usize {
        match self {
            Seg::Text(t) | Seg::Mark(t) => t.len(),
            Seg::Handle(h) => 8 + h.body.len(),
            Seg::Bar => 1,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Plain,
    Heading(u8),
    /// A row of the table with this number.
    Row(u32),
}

/// One line of the page.
#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    kind: Kind,
    segs: Vec<Seg>,
    /// Continues the line before it, which was too long for one.
    more: bool,
}

impl Line {
    /// The line's own text without marks (for outlines and comparisons).
    fn text(&self) -> String {
        let mut out = String::new();
        for s in &self.segs {
            if let Seg::Text(t) = s {
                if !out.is_empty() {
                    out.push(' ');
                }
                out.push_str(t);
            }
        }
        out
    }

    fn has_handle(&self) -> bool {
        self.segs.iter().any(|s| matches!(s, Seg::Handle(_)))
    }

    /// Words of a heading, its handles' names included.
    fn title(&self) -> String {
        let t = self.text();
        if !t.is_empty() {
            return t;
        }
        self.segs.iter().find_map(|s| if let Seg::Handle(h) = s { Some(h.name.clone()) } else { None }).unwrap_or_default()
    }
}

/// A page read as lines.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Page {
    pub lines: Vec<Line>,
    /// Texts and controls that are laid out but cannot be seen.
    pub undrawn: usize,
    /// Controls for which no handle could be offered although the accessibility
    /// index was read: the page changed between the two reads.
    pub unmatched: usize,
}

impl Page {
    /// Roughly the memory the lines take.
    pub fn size(&self) -> usize {
        let seg = |s: &Seg| match s {
            Seg::Text(t) | Seg::Mark(t) => t.len(),
            Seg::Handle(h) => 128 + h.role.len() + h.name.len() + h.body.len(),
            Seg::Bar => 0,
        };
        self.lines.iter().map(|l| 32 + l.segs.iter().map(|s| 32 + seg(s)).sum::<usize>()).sum()
    }
}

// ---------------------------------------------------------------------------
// Words
// ---------------------------------------------------------------------------

/// Characters that are dropped from page text: control characters, direction
/// overrides and invisible characters (which can make text read as something
/// it is not), and the private-use characters of icon fonts.
fn dropped(c: char) -> bool {
    matches!(c,
        '\u{0}'..='\u{8}' | '\u{e}'..='\u{1f}' | '\u{7f}'..='\u{84}' | '\u{86}'..='\u{9f}' | '\u{ad}' | '\u{200b}' | '\u{200e}' | '\u{200f}'
        | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{2069}' | '\u{feff}' | '\u{fff9}'..='\u{fffb}' | '\u{e000}'..='\u{f8ff}'
        | '\u{e0000}'..='\u{e007f}' | '\u{f0000}'..='\u{10ffff}')
}

/// Page text with runs of white space reduced to one space and dropped
/// characters removed. Keeps a leading and trailing space.
fn squeeze(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        if c.is_whitespace() {
            if !out.ends_with(' ') {
                out.push(' ');
            }
        } else if !dropped(c) {
            out.push(c);
        }
    }
    out
}

/// Would `rest`, which follows an opening bracket, read as one of Schlub's
/// marks? Joiners and spaces a reader would not notice are skipped.
fn reads_as_mark(rest: &str) -> bool {
    let mut it = rest.chars().filter(|c| !c.is_whitespace() && !matches!(c, '\u{200c}' | '\u{200d}' | '\u{fe00}'..='\u{fe0f}')).peekable();
    let Some(first) = it.next() else { return false };
    if first == '+' || first == '…' {
        return true;
    }
    if matches!(first, 'e' | 'E' | 'f' | 'F' | 'е' | 'Е') && it.peek().is_some_and(|c| c.is_numeric()) {
        return true;
    }
    let word: String = std::iter::once(first).chain(it.take_while(|c| c.is_alphabetic())).take(16).collect::<String>().to_lowercase();
    MARK_WORDS.iter().any(|w| word.starts_with(w))
}

/// Opening brackets, and characters that look like one.
const BRACKETS: [char; 7] = ['[', '［', '【', '〔', '⟦', '❲', '⦋'];

/// Page text as written in a line: a bracket that would begin one of Schlub's
/// marks is written with a backslash. Everything else stays as it is, so
/// `[1]` and `[edit]` read as the page has them.
pub fn plain(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for (i, c) in s.char_indices() {
        if BRACKETS.contains(&c) && reads_as_mark(&s[i + c.len_utf8()..]) {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

/// Page text inside one of Schlub's marks: in quotes, which it cannot close.
pub fn quoted(s: &str) -> String {
    let s = plain(&head(squeeze(s).trim(), MAX_QUOTED));
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        // The backslash `plain` put before a bracket stays single.
        if c == '"' || (c == '\\' && !chars.peek().is_some_and(|n| BRACKETS.contains(n))) {
            out.push('\\');
        }
        out.push(c);
    }
    out.push('"');
    out
}

/// Text for comparing what two places say: no spaces, no letter case.
fn folded(s: &str) -> String {
    s.chars().filter(|c| !c.is_whitespace() && !dropped(*c)).flat_map(char::to_lowercase).collect()
}

fn has_words(s: &str) -> bool {
    s.chars().any(char::is_alphanumeric)
}

/// Is the element a text editor of the page's own making?
fn editable(doc: &Doc<'_>, i: usize) -> bool {
    doc.attr(i, "contenteditable").is_some_and(|v| !v.eq_ignore_ascii_case("false"))
}

/// The role of a field of the page's own making, as its author wrote it. Asked
/// only where the accessibility tree has nothing on the element (behind a
/// dialog, in a frame read by snapshot, on a page too large): what stands in
/// such a field is a value there too.
fn field_role<'a>(doc: &Doc<'a>, i: usize) -> Option<&'a str> {
    doc.attr(i, "role").and_then(|r| r.split_whitespace().next()).filter(|r| VALUE_ROLES.contains(r))
}

/// The first `max` bytes with an ellipsis, cut between words when possible.
fn head(s: &str, max: usize) -> String {
    if s.len() <= max {
        return s.to_string();
    }
    let mut end = max;
    while !s.is_char_boundary(end) {
        end -= 1;
    }
    let cut = s[..end].rfind(' ').filter(|c| *c > max / 2).unwrap_or(end);
    format!("{}…", &s[..cut])
}

/// A link's address as the output policy allows (`redact_url`), without the
/// origin when it is the document's own.
fn address(url: &str, doc_url: &str) -> Option<String> {
    let full = redact_url(url);
    // Not a place to go: a script or an address in an app.
    if !full.starts_with("http") {
        return (full != "javascript:").then(|| full.replace(']', "%5D"));
    }
    let own = origin_of(doc_url);
    let short = full.strip_prefix(&own).filter(|r| r.starts_with('/')).unwrap_or(&full);
    Some(head(short, MAX_ADDRESS).replace('[', "%5B").replace(']', "%5D"))
}

// ---------------------------------------------------------------------------
// Collecting lines
// ---------------------------------------------------------------------------

/// Lines being written. Inline content gathers in `segs` until something
/// breaks the line.
#[derive(Debug, Default)]
struct Sink {
    lines: Vec<Line>,
    segs: Vec<Seg>,
    /// Box of the last text, to see a gap that no space character shows.
    last: Option<Rect>,
    gap: bool,
}

impl Sink {
    fn text(&mut self, raw: &str, at: Option<Rect>) {
        let t = squeeze(raw);
        let word = t.trim();
        if word.is_empty() {
            self.gap |= !t.is_empty();
            return;
        }
        // Two words in neighbouring elements are often kept apart by a margin
        // alone: "Price" and "12" must not read as "Price12".
        let apart = match (self.last, at) {
            (Some(a), Some(b)) => b.x > a.x + a.w + 1.5 || b.y >= a.y + a.h - 1.0 || b.y + b.h <= a.y + 1.0 || b.x + b.w < a.x,
            _ => false,
        };
        let space = self.gap || apart || t.starts_with(' ');
        match self.segs.last_mut() {
            Some(Seg::Text(s)) => {
                if space {
                    s.push(' ');
                }
                s.push_str(word);
            }
            _ => self.segs.push(Seg::Text(word.to_string())),
        }
        self.gap = t.ends_with(' ');
        self.last = at;
    }

    fn put(&mut self, s: Seg) {
        self.segs.push(s);
        self.last = None;
        self.gap = true;
    }

    fn flush(&mut self) {
        self.flush_as(Kind::Plain);
    }

    fn flush_as(&mut self, kind: Kind) {
        self.last = None;
        self.gap = false;
        let segs = std::mem::take(&mut self.segs);
        if !segs.is_empty() {
            self.line(Line { kind, segs, more: false });
        }
    }

    /// Add a finished line, split where it is longer than [`MAX_LINE`]: a
    /// toolbar of a thousand buttons is one line on the page, and an answer
    /// can only be cut between lines.
    fn line(&mut self, l: Line) {
        if l.segs.iter().map(Seg::len).sum::<usize>() <= MAX_LINE {
            self.lines.push(l);
            return;
        }
        let (mut cur, mut used) = (Vec::new(), 0);
        let mut more = l.more;
        let mut close = |cur: &mut Vec<Seg>, used: &mut usize| {
            *used = 0;
            if !cur.is_empty() {
                // `take` leaves no spare room behind in the finished line.
                self.lines.push(Line { kind: l.kind, segs: std::mem::take(cur), more });
                more = true;
            }
        };
        for s in l.segs {
            let long = match s {
                Seg::Text(t) if t.len() > MAX_LINE => t,
                s => {
                    // Anything short enough moves to the next line whole.
                    if used + s.len() > MAX_LINE {
                        close(&mut cur, &mut used);
                    }
                    used += s.len();
                    cur.push(s);
                    continue;
                }
            };
            // Each piece is a copy of its own bytes. Cutting one string down
            // (`truncate`) would keep the room of the whole text in every
            // piece: 5 MB of text once took 6 GB that way.
            let mut rest = long.as_str();
            while used + rest.len() > MAX_LINE {
                let mut end = MAX_LINE - used;
                while !rest.is_char_boundary(end) {
                    end -= 1;
                }
                // Between words where there is a space; else on a new line.
                let end = rest[..end].rfind(' ').unwrap_or(if used == 0 { end } else { 0 });
                if end > 0 {
                    cur.push(Seg::Text(rest[..end].to_string()));
                }
                close(&mut cur, &mut used);
                rest = rest[end..].trim_start();
            }
            if !rest.is_empty() {
                used += rest.len();
                cur.push(Seg::Text(rest.to_string()));
            }
        }
        close(&mut cur, &mut used);
    }

    /// Everything as one line's content.
    fn joined(mut self) -> Vec<Seg> {
        self.flush();
        self.lines.into_iter().flat_map(|l| l.segs).collect()
    }

    fn append(&mut self, lines: Vec<Line>) {
        self.flush();
        self.lines.extend(lines);
    }
}

/// What a walk carries down.
#[derive(Debug, Clone, Copy)]
struct Cx {
    clip: Clip,
    depth: u16,
    /// Inside a link, button or the like: nothing in it is offered on the
    /// strength of a listener or a pointer alone.
    inside: bool,
    /// The text here is a field's label and shown as the field's name.
    mute: bool,
    /// A listener on the list or table around serves its items.
    items: bool,
    table: u32,
    /// In a table row: line breaks are spaces.
    row: bool,
    /// In a part whose controls the browser does not offer yet.
    lazy: bool,
}

/// What [`build`] reads from.
#[derive(Debug)]
pub struct Sources<'a> {
    /// Snapshot documents, each with the slot of its document in the index
    /// (`frames`; 0 for the top document). One without a slot is not shown.
    pub docs: &'a [(Option<u32>, Doc<'a>)],
    /// `None` on a page whose accessibility tree is too large to read whole:
    /// lines then come without handles.
    pub idx: Option<&'a PageIndex>,
    pub marks: &'a PageMarks,
    /// Node key of the element to show, or the whole page.
    pub scope: Option<i64>,
}

struct Build<'a> {
    src: &'a Sources<'a>,
    by_slot: HashMap<u32, usize>,
    /// Operable elements and table rows strictly inside each node, by document.
    ops: HashMap<usize, (Vec<u32>, Vec<u32>)>,
    /// `id` attributes, by document, for labels.
    ids: HashMap<usize, HashMap<&'a str, usize>>,
    /// Shown already: an open modal dialog comes first.
    moved: HashSet<(usize, usize)>,
    page: Page,
    tables: u32,
    bytes: usize,
    cut: bool,
    last_text: String,
    /// Section of each node of the index ([`PageIndex::sections`]).
    sections: Vec<Option<usize>>,
    /// The element the reading is limited to.
    scope: Option<(usize, usize)>,
}

/// Write the page as lines.
pub fn build(src: &Sources<'_>) -> Page {
    let by_slot = src.docs.iter().enumerate().filter_map(|(i, (s, _))| Some(((*s)?, i))).collect();
    let mut b = Build {
        src,
        by_slot,
        ops: HashMap::new(),
        ids: HashMap::new(),
        moved: HashSet::new(),
        page: Page::default(),
        tables: 0,
        bytes: 0,
        cut: false,
        last_text: String::new(),
        sections: src.idx.map(PageIndex::sections).unwrap_or_default(),
        scope: None,
    };
    b.scope = src.scope.and_then(|k| b.find(k));
    let mut out = Sink::default();
    let top = Cx { clip: Clip::OPEN, depth: 0, inside: false, mute: false, items: false, table: 0, row: false, lazy: false };
    match src.scope {
        Some(_) => {
            if let Some((d, i)) = b.scope {
                b.walk(d, i, top, &mut out);
            }
        }
        None => {
            let Some(&d) = b.by_slot.get(&0) else { return b.page };
            // An open modal dialog is what a person reads first, and all they
            // can operate. In the document it usually stands last, where a
            // long page would cut it off.
            let modals: Vec<(usize, usize)> = src
                .idx
                .map(|idx| {
                    idx.modal_roots.iter().filter(|r| idx.nodes[**r].doc == 0).filter_map(|r| b.find(idx.nodes[*r].backend?)).collect()
                })
                .unwrap_or_default();
            for (d, i) in modals {
                b.walk(d, i, top, &mut out);
                b.moved.insert((d, i));
                out.flush();
            }
            if !b.moved.is_empty() && !out.lines.is_empty() {
                out.put(Seg::Mark("page behind the dialog".into()));
                out.flush();
            }
            if !src.docs[d].1.is_empty() {
                b.walk(d, 0, top, &mut out);
            }
        }
    }
    out.flush();
    if b.cut {
        out.put(Seg::Mark("+ the rest of this page: it is longer than one reading keeps. Use `scope` or `find` for a part of it".into()));
        out.flush();
    }
    b.page.lines = out.lines;
    b.page
}

impl<'a> Build<'a> {
    fn doc(&self, d: usize) -> &'a Doc<'a> {
        &self.src.docs[d].1
    }

    fn key(&self, d: usize, i: usize) -> Option<i64> {
        let raw = self.doc(d).backend(i);
        (raw != 0).then_some(key(self.src.docs[d].0?, raw))
    }

    /// The accessibility node of an element, ignored ones included.
    fn ax(&self, d: usize, i: usize) -> Option<usize> {
        self.src.idx?.by_backend(self.key(d, i)?)
    }

    fn find(&self, k: i64) -> Option<(usize, usize)> {
        let d = *self.by_slot.get(&slot_of(k))?;
        let raw = super::frames::raw_of(k);
        let doc = self.doc(d);
        (0..doc.len()).find(|&i| doc.backend(i) == raw).map(|i| (d, i))
    }

    fn by_id(&mut self, d: usize, id: &str) -> Option<usize> {
        let doc = self.doc(d);
        self.ids
            .entry(d)
            .or_insert_with(|| {
                let mut m = HashMap::new();
                for i in 0..doc.len() {
                    if let Some(id) = doc.attr(i, "id") {
                        m.entry(id).or_insert(i);
                    }
                }
                m
            })
            .get(id)
            .copied()
    }

    /// Operable by what it is, without looking at listeners.
    fn native(&self, d: usize, i: usize) -> bool {
        let doc = self.doc(d);
        let by_tag = match doc.name(i) {
            "BUTTON" | "SELECT" | "TEXTAREA" | "SUMMARY" => true,
            "INPUT" => doc.has_box(i),
            "A" | "AREA" => doc.attr(i, "href").is_some(),
            _ => false,
        };
        by_tag
            || match self.ax(d, i).map(|a| &self.src.idx.expect("has a node").nodes[a]).filter(|n| !n.ignored) {
                Some(n) => INTERACTIVE.contains(&n.role.as_str()) || PICKERS.iter().any(|p| p.0 == n.role),
                None => field_role(doc, i).is_some(),
            }
    }

    fn is_row(&self, d: usize, i: usize) -> bool {
        let doc = self.doc(d);
        doc.style(i).is_some_and(|s| s.display == "table-row") || doc.attr(i, "role") == Some("row")
    }

    /// How many operable elements and rows are inside each node.
    fn counts(&mut self, d: usize) -> &(Vec<u32>, Vec<u32>) {
        if !self.ops.contains_key(&d) {
            let doc = self.doc(d);
            let (mut ops, mut rows) = (vec![0u32; doc.len()], vec![0u32; doc.len()]);
            // Children come after their parents.
            for i in (1..doc.len()).rev() {
                if let Some(p) = doc.parent(i) {
                    ops[p] += ops[i] + u32::from(self.native(d, i));
                    rows[p] += rows[i] + u32::from(self.is_row(d, i));
                }
            }
            self.ops.insert(d, (ops, rows));
        }
        &self.ops[&d]
    }

    fn walk_kids(&mut self, d: usize, i: usize, cx: Cx, out: &mut Sink) {
        for k in self.doc(d).kids(i) {
            self.walk(d, k, cx, out);
        }
    }

    fn sub(&mut self, d: usize, i: usize, cx: Cx) -> Sink {
        let mut s = Sink::default();
        self.walk_kids(d, i, cx, &mut s);
        s.flush();
        s
    }

    /// Count what one page view holds. Marks count too: a page can repeat one
    /// long name on a hundred thousand elements.
    fn spend(&mut self, bytes: usize) {
        self.bytes += bytes;
        self.cut |= self.bytes > MAX_PAGE_BYTES;
    }

    fn mark(&mut self, body: String) -> Seg {
        self.spend(64 + body.len());
        Seg::Mark(body)
    }

    fn ctx(&self, a: usize) -> u64 {
        self.src.idx.map_or(0, |idx| idx.context_in(a, |i| self.sections[i]))
    }

    fn text(&mut self, raw: &str, at: Option<Rect>, out: &mut Sink) {
        out.text(raw, at);
        self.spend(raw.len());
        if has_words(raw) {
            self.last_text = head(squeeze(raw).trim(), MAX_HINT);
        }
    }

    fn walk(&mut self, d: usize, i: usize, cx: Cx, out: &mut Sink) {
        if self.cut || self.moved.contains(&(d, i)) {
            return;
        }
        let doc = self.doc(d);
        if doc.is_text(i) || doc.is_pseudo(i) {
            return self.words(d, i, cx, out);
        }
        let name = doc.name(i);
        if name == "BR" {
            if cx.row {
                out.gap = true;
            } else {
                out.flush();
            }
            return;
        }
        if !doc.has_box(i) && matches!(name, "SCRIPT" | "STYLE" | "TEMPLATE" | "HEAD" | "NOSCRIPT") {
            return;
        }
        if cx.depth >= MAX_DEPTH {
            return self.deep(d, i, cx, out);
        }
        let style = doc.style(i);
        let display = match style {
            Some(s) => s.display,
            // Without a box of its own, its children stand where it is.
            None => "contents",
        };
        let block = !(display.starts_with("inline") || display.starts_with("ruby") || display == "contents");
        let mut inner = Cx { clip: doc.clip(i, cx.clip), depth: cx.depth + 1, ..cx };
        // Closed: what is inside is not shown, though it may have been measured.
        if style.is_some_and(|s| s.skipped) {
            return;
        }
        if style.is_some_and(|s| s.lazy) && !cx.lazy && !self.behind(d) {
            // Far outside the window. Its text was laid out for this reading
            // (`drawn::LAY_OUT_FN`), but the browser offers its controls only
            // once it has been scrolled to: then the part has the handle.
            let first = self.inside(d, i, |b, k| b.native(d, k));
            inner.lazy = first.is_some_and(|k| self.ax(d, k).is_none()) && self.src.idx.is_some();
            if doc.unlaid(i) || inner.lazy {
                out.flush();
                let why = if inner.lazy { "its controls" } else { "its text" };
                let mut h = self.seg(d, i, format!("part further down: scroll to it for {why}"), false);
                if let Seg::Handle(h) = &mut h {
                    h.ctx = ANY_PLACE;
                }
                out.put(h);
                out.flush();
            }
        }
        if matches!(display, "table" | "inline-table") || matches!(doc.attr(i, "role"), Some("grid" | "table" | "treegrid")) {
            self.tables += 1;
            inner.table = self.tables;
        }
        let ax = self.ax(d, i);
        let node = ax.map(|a| &self.src.idx.expect("has a node").nodes[a]).filter(|n| !n.ignored);
        let role = node.map_or("", |n| n.role.as_str());

        if block && !cx.row {
            out.flush();
        } else if block || display.starts_with("inline-") {
            out.gap = true;
        }
        if let Some(h) = self.scroller(d, i, role) {
            if !cx.row {
                out.flush();
            }
            out.put(h);
            if !cx.row {
                out.flush();
            }
        }
        match name {
            "IFRAME" | "FRAME" => self.frame(d, i, cx, out),
            "CANVAS" => {
                // Small ones are decoration.
                if doc.seen(i, cx.clip) && doc.rect(i).is_some_and(|r| r.w >= 40.0 && r.h >= 40.0) {
                    out.put(self.mark("canvas: a drawing, not text".into()));
                }
            }
            "VIDEO" | "AUDIO" => self.media(d, i, cx, out),
            "DETAILS" if doc.attr(i, "open").is_none() => {
                // Closed: only its summary shows.
                if let Some(s) = doc.kids(i).find(|k| doc.name(*k) == "SUMMARY") {
                    self.walk(d, s, inner, out);
                }
            }
            _ if self.native(d, i) => self.control(d, i, cx, inner, block, out),
            _ if self.roleless(d, i, cx, ax) => self.clickable(d, i, inner, block, out),
            _ if matches!(role, "dialog" | "alertdialog") => {
                let n = node.expect("has a role");
                out.flush();
                let title = if n.name.is_empty() { String::new() } else { format!(" {}", quoted(&n.name)) };
                let over = if n.flag("modal") { " over the page" } else { "" };
                let mut s = self.sub(d, i, inner);
                if !s.lines.is_empty() {
                    out.put(self.mark(format!("dialog{title}{over}")));
                    s.put(Seg::Mark("end of dialog".into()));
                    s.flush();
                    out.append(s.lines);
                }
            }
            "H1" | "H2" | "H3" | "H4" | "H5" | "H6" => self.heading(d, i, name.as_bytes()[1] - b'0', inner, out),
            _ if role == "heading" => {
                let level = node.and_then(|n| n.prop("level")).and_then(serde_json::Value::as_u64).unwrap_or(2);
                self.heading(d, i, level.clamp(1, 6) as u8, inner, out);
            }
            _ if self.is_row(d, i) && self.counts(d).1[i] == 0 => self.row(d, i, None, inner, out),
            "LABEL" => {
                inner.mute |= self.repeats_label(d, i, cx);
                self.walk_kids(d, i, inner, out);
            }
            _ if matches!(role, "alert" | "status") && !cx.row => {
                let mut s = self.sub(d, i, inner);
                if let Some(l) = s.lines.first_mut() {
                    l.segs.insert(0, Seg::Mark(role.to_string()));
                }
                if block {
                    out.append(s.lines);
                } else {
                    for seg in s.joined() {
                        out.put(seg);
                    }
                }
            }
            _ if matches!(role, "progressbar" | "meter") => {
                let n = node.expect("has a role");
                if doc.seen(i, cx.clip) {
                    let value = if n.value.is_empty() { String::new() } else { format!(" = {}", quoted(&n.value)) };
                    let name = if n.name.is_empty() { String::new() } else { format!(" {}", quoted(&n.name)) };
                    out.put(self.mark(format!("{role}{name}{value}")));
                }
                self.walk_kids(d, i, inner, out);
            }
            _ => {
                if matches!(role, "image" | "img")
                    && let Some(n) = node.filter(|n| !n.name.is_empty())
                    && !cx.mute
                    && doc.seen(i, cx.clip)
                {
                    out.put(self.mark(format!("image {}", quoted(&n.name))));
                }
                // A listener on a list or table serves its items.
                if doc.clickable(i) && !cx.inside && matches!(name, "UL" | "OL" | "MENU" | "TABLE" | "TBODY") {
                    inner.items = true;
                }
                self.walk_kids(d, i, inner, out);
            }
        }
        if block && !cx.row {
            out.flush();
        } else if block || display.starts_with("inline-") {
            out.gap = true;
        }
    }

    /// A text run, or an element the stylesheet generated.
    fn words(&mut self, d: usize, i: usize, cx: Cx, out: &mut Sink) {
        let doc = self.doc(d);
        let Some(t) = doc.text(i) else { return };
        if cx.mute || t.is_empty() {
            return;
        }
        // The browser's own triangle beside a <summary>.
        if doc.name(i) == "::marker" && doc.parent(i).is_some_and(|p| doc.name(p) == "SUMMARY") {
            return;
        }
        if !doc.seen(i, cx.clip) {
            if has_words(t) {
                self.page.undrawn += 1;
            }
            return;
        }
        let breaks = doc.is_pseudo(i) && !cx.row && doc.style(i).is_some_and(|s| !s.display.starts_with("inline"));
        if breaks {
            out.flush();
        }
        // Preformatted text keeps its lines.
        if t.contains('\n') && !t.trim().is_empty() && !cx.row {
            for (k, part) in t.split('\n').enumerate() {
                if k > 0 {
                    out.flush();
                }
                self.text(part, None, out);
            }
        } else {
            self.text(t, doc.rect(i), out);
        }
        if breaks {
            out.flush();
        }
    }

    /// Everything under a node nested too deeply to follow: its text, in
    /// order, and a mark saying that its controls are not listed.
    fn deep(&mut self, d: usize, i: usize, cx: Cx, out: &mut Sink) {
        let doc = self.doc(d);
        let mut stack = vec![(i, cx.clip)];
        let mut any = false;
        while let Some((k, clip)) = stack.pop() {
            if self.cut {
                break;
            }
            if let Some(t) = doc.text(k).filter(|t| !t.is_empty())
                && !cx.mute
            {
                any |= has_words(t);
                if doc.seen(k, clip) {
                    self.text(t, doc.rect(k), out);
                } else {
                    self.page.undrawn += usize::from(has_words(t));
                }
            }
            any |= self.native(d, k);
            // What is typed into a field is its value, and no value is shown
            // here, where nothing says whose it is.
            if matches!(doc.name(k), "INPUT" | "TEXTAREA" | "SELECT")
                || editable(doc, k)
                || field_role(doc, k).is_some()
                || doc.style(k).is_some_and(|s| s.skipped)
            {
                any = true;
                continue;
            }
            let inner = doc.clip(k, clip);
            stack.extend(doc.kids(k).rev().map(|c| (c, inner)));
        }
        if any {
            out.put(Seg::Mark("+ nested too deeply to list its controls: read it with `scope` or `find`".into()));
        }
    }

    fn heading(&mut self, d: usize, i: usize, level: u8, cx: Cx, out: &mut Sink) {
        let segs = self.sub(d, i, cx).joined();
        if segs.is_empty() {
            return;
        }
        if cx.row {
            for s in segs {
                out.put(s);
            }
            return;
        }
        out.flush();
        out.segs = segs;
        out.flush_as(Kind::Heading(level));
    }

    /// A table row: its cells on one line. Rows that hold other rows (tables
    /// used for page layout) are read like any block.
    fn row(&mut self, d: usize, i: usize, handle: Option<Seg>, cx: Cx, out: &mut Sink) {
        let doc = self.doc(d);
        let mut cells = Vec::new();
        let mut stack: Vec<usize> = doc.kids(i).rev().collect();
        while let Some(k) = stack.pop() {
            if doc.is_text(k) && doc.text(k).is_none_or(|t| t.trim().is_empty()) {
                continue;
            }
            // A wrapper without a box: its children are the cells.
            if !doc.has_box(k) && !doc.is_text(k) {
                stack.extend(doc.kids(k).rev());
                continue;
            }
            let mut s = Sink::default();
            self.walk(d, k, Cx { row: true, items: false, ..cx }, &mut s);
            s.flush();
            cells.push(s);
        }
        if cells.iter().all(|c| c.lines.is_empty()) {
            return;
        }
        if cells.iter().map(|c| c.lines.len()).sum::<usize>() > MAX_ROW_LINES {
            let mut lines: Vec<Line> = cells.into_iter().flat_map(|c| c.lines).collect();
            lines[0].segs.splice(0..0, handle);
            out.append(lines);
            return;
        }
        let mut segs: Vec<Seg> = handle.into_iter().collect();
        for (k, c) in cells.into_iter().enumerate() {
            if k > 0 {
                segs.push(Seg::Bar);
            }
            segs.extend(c.joined());
        }
        if cx.row {
            for s in segs {
                out.put(s);
            }
            return;
        }
        out.flush();
        out.segs = segs;
        out.flush_as(Kind::Row(cx.table));
    }

    /// The field a label names, if the label's words are the field's name, so
    /// that showing both would say the same twice.
    fn repeats_label(&mut self, d: usize, i: usize, cx: Cx) -> bool {
        let Some(c) = self.labelled(d, i) else { return false };
        if !self.will_show(d, c, (cx.depth + self.depth(d, c)).saturating_sub(self.depth(d, i))) {
            return false;
        }
        let Some(a) = self.ax(d, c) else { return false };
        let n = &self.src.idx.expect("has a node").nodes[a];
        if n.ignored || n.name.is_empty() || n.name.len() >= MAX_NAME {
            return false;
        }
        let doc = self.doc(d);
        let mut words = String::new();
        let mut stack = vec![i];
        while let Some(k) = stack.pop() {
            if k != i && self.native(d, k) {
                continue;
            }
            if let Some(t) = doc.text(k) {
                words.push_str(t);
            }
            stack.extend(doc.kids(k).rev());
        }
        folded(&n.name).contains(&folded(&words))
    }

    fn depth(&self, d: usize, i: usize) -> u16 {
        let mut n = 0u16;
        let mut at = self.doc(d).parent(i);
        while let Some(k) = at {
            n = n.saturating_add(1);
            at = self.doc(d).parent(k);
        }
        n
    }

    /// Will field `c` get a line of its own in this reading? Only then may its
    /// label's words be left to its name.
    fn will_show(&self, d: usize, c: usize, depth: u16) -> bool {
        let doc = self.doc(d);
        if depth >= MAX_DEPTH || !self.native(d, c) {
            return false;
        }
        let scope = self.scope.filter(|s| s.0 == d).map(|s| s.1);
        let mut in_scope = scope.is_none_or(|s| s == c);
        let mut at = doc.parent(c);
        while let Some(k) = at {
            if doc.style(k).is_some_and(|s| s.skipped) {
                return false;
            }
            in_scope |= scope == Some(k);
            at = doc.parent(k);
        }
        in_scope && (doc.seen(c, doc.clip_around(c)) || self.usable_unseen(d, c, doc.clip_around(c)))
    }

    /// A field that is not drawn and can be used all the same: pages draw
    /// their own box over a real one they hide, lay a transparent field over
    /// their own, and hide the real file chooser behind a button.
    fn usable_unseen(&self, d: usize, i: usize, clip: Clip) -> bool {
        let doc = self.doc(d);
        let known = self.ax(d, i).is_some_and(|a| !self.src.idx.expect("has a node").nodes[a].ignored);
        let kind = doc.attr(i, "type").unwrap_or("").to_ascii_lowercase();
        known
            && match doc.name(i) {
                "INPUT" => matches!(kind.as_str(), "checkbox" | "radio" | "file") || doc.reachable(i, clip),
                "SELECT" | "TEXTAREA" => doc.reachable(i, clip),
                _ => false,
            }
    }

    /// The field a `<label>` belongs to, when it is drawn.
    fn labelled(&mut self, d: usize, i: usize) -> Option<usize> {
        let doc = self.doc(d);
        let c = match doc.attr(i, "for") {
            Some(id) if !id.is_empty() => self.by_id(d, id)?,
            _ => self.inside(d, i, |b, k| matches!(b.doc(d).name(k), "INPUT" | "SELECT" | "TEXTAREA" | "BUTTON"))?,
        };
        doc.has_box(c).then_some(c)
    }

    /// The first descendant of `i` that `is` holds for.
    fn inside(&self, d: usize, i: usize, is: impl Fn(&Self, usize) -> bool) -> Option<usize> {
        let doc = self.doc(d);
        let mut stack: Vec<usize> = doc.kids(i).rev().collect();
        while let Some(k) = stack.pop() {
            if is(self, k) {
                return Some(k);
            }
            stack.extend(doc.kids(k).rev());
        }
        None
    }

    // ---- what can be operated ------------------------------------------------

    /// Is the element in a part far outside the window, whose controls the
    /// browser does not offer yet?
    fn lazy(&self, d: usize, i: usize) -> bool {
        let doc = self.doc(d);
        let mut at = doc.parent(i);
        while let Some(k) = at {
            if doc.style(k).is_some_and(|s| s.lazy) {
                return true;
            }
            at = doc.parent(k);
        }
        false
    }

    /// Is document `d` covered by an open modal dialog?
    fn behind(&self, d: usize) -> bool {
        let Some(idx) = self.src.idx else { return false };
        // Not in the index at all: see `frame_by_snapshot`.
        let Some(slot) = self.src.docs[d].0 else { return true };
        if slot == 0 {
            return idx.covers(0);
        }
        idx.frames.iter().any(|f| idx.nodes[f.root].backend.is_some_and(|b| slot_of(b) == slot) && idx.covers(idx.nodes[f.root].doc))
    }

    /// A handle for an element, or a plain mark when none can be offered.
    /// `by_text`: the line tells it by the text in it, which its role and name
    /// need not repeat, so the handle must not outlive that text.
    fn seg(&mut self, d: usize, i: usize, body: String, by_text: bool) -> Seg {
        self.spend(128 + body.len());
        let Some(idx) = self.src.idx else { return Seg::Mark(body) };
        // Behind a modal dialog nothing can be operated, and Chrome keeps the
        // element's role and name to itself or leaves it out.
        if self.behind(d) && self.ax(d, i).is_none_or(|a| idx.nodes[a].ignored) {
            return Seg::Mark(body);
        }
        let (Some(k), Some(a)) = (self.key(d, i), self.ax(d, i)) else {
            self.page.unmatched += usize::from(!self.lazy(d, i));
            return Seg::Mark(body);
        };
        let n = &idx.nodes[a];
        Seg::Handle(Box::new(Handle {
            key: k,
            role: n.role.clone(),
            name: n.name.clone(),
            ctx: self.ctx(a),
            root: idx.subtree.as_ref().map(|s| s.backend),
            text: by_text.then(|| text_digest(&n.text)),
            body,
        }))
    }

    /// A control: one mark with its name, value and states, or, when it holds
    /// several lines or other controls, a mark before its content.
    fn control(&mut self, d: usize, i: usize, cx: Cx, inner: Cx, block: bool, out: &mut Sink) {
        let doc = self.doc(d);
        let tag = doc.name(i);
        let idx = self.src.idx;
        let ax = self.ax(d, i);
        let node = ax.map(|a| &idx.expect("has a node").nodes[a]);
        let known = node.is_some_and(|n| !n.ignored);
        // The choices of a closed list are named on the list.
        if let (Some(idx), Some(a)) = (idx, ax)
            && idx.nodes[a].role == "option"
            && view::closed_list(idx, a).is_some()
        {
            return;
        }
        let kind = doc.attr(i, "type").unwrap_or("").to_ascii_lowercase();
        let role = match node.filter(|n| !n.ignored && n.role != "generic") {
            Some(n) => PICKERS.iter().find(|p| p.0 == n.role).map_or(n.role.as_str(), |p| p.1),
            None => match (tag, kind.as_str()) {
                ("A" | "AREA", _) => "link",
                ("SELECT", _) => "combobox",
                ("TEXTAREA", _) => "textbox",
                ("INPUT", "checkbox") => "checkbox",
                ("INPUT", "radio") => "radio",
                ("INPUT", "range") => "slider",
                ("INPUT", "button" | "submit" | "reset" | "image" | "file") | ("BUTTON" | "SUMMARY", _) => "button",
                ("INPUT", _) => "textbox",
                _ => field_role(doc, i).unwrap_or("clickable"),
            },
        };
        let field = (matches!(tag, "INPUT" | "TEXTAREA") && role != "button")
            || (tag == "SELECT" && role == "combobox")
            || matches!(role, "textbox" | "searchbox" | "combobox" | "spinbutton" | "slider");
        let native = matches!(tag, "INPUT" | "TEXTAREA") || (tag == "SELECT" && field);
        let mut sub = if native { Sink::default() } else { self.sub(d, i, Cx { inside: true, mute: cx.mute, row: false, ..inner }) };
        let drawn = doc.seen(i, cx.clip) || !sub.lines.is_empty();
        if !drawn && !self.usable_unseen(d, i, cx.clip) {
            self.page.undrawn += usize::from(known);
            return;
        }
        // Only as much as decides whether it is the name: controls may be
        // nested, each around the same long text.
        let mut text = String::new();
        for l in &sub.lines {
            if text.len() >= MAX_NAME {
                break;
            }
            text.push_str(&l.text());
            text.push(' ');
        }
        let text = text.trim();
        let ax_name = node.filter(|n| !n.ignored).map_or("", |n| n.name.as_str());
        // A field of the page's own making can hold more than its value: an
        // open list with its choices, a button that clears it, links in an
        // editor.
        let holds = sub.lines.len() > 1 || sub.lines.iter().any(Line::has_handle) || text.len() >= MAX_NAME;
        let area = holds || (!field && ax_name.len() >= MAX_NAME);

        let mut body = role.to_string();
        let (fname, ftext) = (folded(ax_name), folded(text));
        let mut named = true;
        let mut by_text = area && !field;
        if area && !field {
            // Its content follows; say the name only if that is something else.
            if !fname.is_empty() && ax_name.len() < MAX_NAME && !fname.contains(&ftext) && !ftext.contains(&fname) {
                body.push_str(&format!(" {}", quoted(ax_name)));
            }
        } else if field {
            let name = if ax_name.is_empty() { doc.attr(i, "aria-label").unwrap_or("") } else { ax_name };
            named = !name.is_empty();
            if named {
                body.push_str(&format!(" {}", quoted(name)));
            }
        } else if !fname.is_empty() {
            body.push_str(&format!(" {}", quoted(ax_name)));
            if !ftext.is_empty() && !fname.contains(&ftext) {
                body.push_str(&format!(" shows {}", quoted(text)));
                by_text = true;
            }
        } else if !ftext.is_empty() {
            body.push_str(&format!(" {}", quoted(text)));
        } else {
            let dom = ["aria-label", "title", "value", "alt"].iter().find_map(|a| doc.attr(i, a).filter(|v| !v.trim().is_empty()));
            match dom.or((kind == "submit").then_some("Submit")).filter(|_| !known) {
                Some(n) => body.push_str(&format!(" {}", quoted(n))),
                None => named = false,
            }
        }
        if !named && !area {
            body.push_str(" without a name");
            if !self.last_text.is_empty() {
                // A guess, and called one.
                body.push_str(&format!(", perhaps for {}", quoted(&self.last_text)));
            }
        }
        if field && !matches!(role, "checkbox" | "radio" | "button") {
            let may_show = self.value(d, i, text, holds, &mut body);
            if holds && !may_show {
                // The text in it is, or may be, its value. Its choices and
                // buttons are listed as in the other views; what stands in a
                // text field is all value.
                for l in &mut sub.lines {
                    l.segs.retain(|s| role == "combobox" && matches!(s, Seg::Handle(h) if INTERACTIVE.contains(&h.role.as_str())));
                }
                sub.lines.retain(|l| !l.segs.is_empty());
            }
        }
        if let Some(a) = ax.filter(|_| known) {
            self.states(a, role, &mut body);
            let n = &idx.expect("has a node").nodes[a];
            if role == "link"
                && let Some(u) = n.prop("url").and_then(|v| v.as_str())
                && let Some(at) = address(u, doc.url)
            {
                body.push_str(&format!(" {at}"));
            }
        } else if doc.checked(i) {
            body.push_str(" checked");
        }
        if !drawn {
            body.push_str(" not drawn");
        }
        let h = self.seg(d, i, body, by_text);
        self.place(h, sub, area, block, inner, out);
    }

    /// Put a mark before the content it covers.
    fn place(&mut self, h: Seg, mut sub: Sink, area: bool, block: bool, cx: Cx, out: &mut Sink) {
        if !area || sub.lines.is_empty() {
            out.put(h);
            return;
        }
        if cx.row || (sub.lines.len() == 1 && !block && sub.lines[0].kind == Kind::Plain) {
            out.put(h);
            for s in sub.joined() {
                out.put(s);
            }
            return;
        }
        sub.lines[0].segs.insert(0, h);
        out.append(sub.lines);
    }

    /// A field's value, choices and hint, under the one withholding rule
    /// ([`view::shown_value`]). `content` is the text drawn in the field, which
    /// follows on its own when the field `holds` more. Returns whether that
    /// text may be shown.
    fn value(&mut self, d: usize, i: usize, content: &str, holds: bool, body: &mut String) -> bool {
        let doc = self.doc(d);
        let marks = self.src.marks;
        let show = |body: &mut String, v: &str| {
            body.push_str(&format!(" = {}", quoted(v)));
        };
        let mut empty = false;
        let mut may_show;
        let known = self.ax(d, i).filter(|a| !self.src.idx.expect("has a node").nodes[*a].ignored);
        if let Some(a) = known {
            let idx = self.src.idx.expect("has a node");
            let k = self.key(d, i).expect("has a node");
            let value = match view::shown_value(idx, a, k, marks) {
                // The search for protected fields cannot look into a closed
                // shadow root, so nothing says that this one is not protected.
                FieldValue::Shown(_) if doc.in_closed_root(i) => FieldValue::Withheld,
                v => v,
            };
            may_show = !matches!(value, FieldValue::Protected | FieldValue::Withheld);
            match value {
                FieldValue::Protected => body.push_str(" protected"),
                FieldValue::Withheld => body.push_str(" value withheld"),
                // It is in the text that follows.
                FieldValue::Shown(v) if holds && folded(content).contains(&folded(v)) => {}
                FieldValue::Shown(v) => {
                    show(body, v);
                    if v.len() >= MAX_VALUE - 4 {
                        // The index keeps this much of a value.
                        body.push_str(" + more: read it with extract");
                    }
                }
                // A custom field that shows its choice as text.
                FieldValue::Empty if has_words(content) => match idx.nodes[a].doc != 0 || marks.withhold_values || doc.in_closed_root(i) {
                    true => {
                        may_show = false;
                        body.push_str(" value withheld");
                    }
                    false if holds => {}
                    false => show(body, content),
                },
                FieldValue::Empty => empty = true,
            }
            if idx.nodes[a].role == "combobox" && !idx.nodes[a].flag("expanded") {
                let (names, more) = view::listed_options(idx, a);
                if !names.is_empty() {
                    let list = names.iter().map(|n| quoted(n)).collect::<Vec<_>>().join(", ");
                    let more = if more > 0 { format!(", + {more} more") } else { String::new() };
                    body.push_str(&format!(" options ({list}{more})"));
                }
            }
        } else {
            // Without an accessibility node (behind a dialog, or a page too
            // large for the tree) the snapshot has the value, in plain text
            // even for a password. Shown only when it is certain that the
            // search for protected fields covered this field.
            let searched = self.key(d, i).is_some() && self.src.docs[d].0 == Some(0) && !marks.withhold_values && !doc.in_closed_root(i);
            let secret = self.key(d, i).is_some_and(|k| marks.protected.contains(&k))
                || doc.attr(i, "type").is_some_and(|t| t.eq_ignore_ascii_case("password"));
            let chosen = self.inside(d, i, |b, k| b.doc(d).name(k) == "OPTION" && b.doc(d).selected(k));
            let v = match chosen {
                Some(o) => doc.kids(o).next().map_or("", |t| doc.source_text(t)),
                // A field of the page's own making shows its value as text.
                None if doc.typed(i).is_empty() => content,
                None => doc.typed(i),
            };
            may_show = searched && !secret;
            if secret {
                body.push_str(" protected");
            } else if v.trim().is_empty() {
                empty = true;
            } else if searched && holds {
                // It is in the text that follows.
            } else if searched {
                show(body, &head(v, MAX_VALUE));
            } else {
                body.push_str(" value withheld");
            }
        }
        if empty
            && let Some(p) = doc.attr(i, "placeholder").filter(|p| has_words(p))
            && !folded(body).contains(&folded(&quoted(p)))
        {
            body.push_str(&format!(" placeholder {}", quoted(p)));
        }
        may_show
    }

    fn states(&self, a: usize, role: &str, body: &mut String) {
        let n = &self.src.idx.expect("has a node").nodes[a];
        let off = |v: &serde_json::Value| v == &serde_json::Value::Bool(false) || v == "false";
        let mut checked = None;
        for (p, v) in &n.props {
            if !STATES.contains(&p.as_str()) {
                continue;
            }
            let word = match p.as_str() {
                "checked" => {
                    checked = Some(());
                    if off(v) {
                        "unchecked"
                    } else if v == "mixed" {
                        "partly checked"
                    } else {
                        "checked"
                    }
                }
                "expanded" => {
                    if off(v) {
                        "collapsed"
                    } else {
                        "expanded"
                    }
                }
                _ if off(v) => continue,
                "readonly" => "read-only",
                other => other,
            };
            body.push(' ');
            body.push_str(word);
        }
        if checked.is_none() && matches!(role, "checkbox" | "radio" | "switch") {
            body.push_str(" unchecked");
        }
    }

    /// Does an element without a role respond to a click, as far as can be
    /// told? Measured on twenty patterns (`evidence/s13b/page-view`): neither a
    /// listener nor the pointer cursor is enough alone. A listener misses the
    /// children one listener on their parent serves; the cursor misses
    /// everything a page did not style.
    ///
    /// * The pointer cursor begins here (not inherited), and nothing in it is a
    ///   control, or there is a listener too: a card with a link inside.
    /// * A listener, and nothing in it is a control: with controls inside and no
    ///   pointer it is usually the page's own plumbing (a framework's root, a
    ///   dialog that stops clicks from leaving).
    /// * An item of a list or table that has the listener.
    /// * It can be focused on purpose (`tabindex`).
    fn roleless(&mut self, d: usize, i: usize, cx: Cx, ax: Option<usize>) -> bool {
        let doc = self.doc(d);
        let name = doc.name(i);
        if cx.mute || !doc.has_box(i) {
            return false;
        }
        // Before anything else, for what is typed there is a value: the body of
        // a frame that is a text editor, or an editor in something clickable.
        if editable(doc, i) {
            return true;
        }
        if cx.inside || matches!(name, "HTML" | "BODY" | "FORM" | "svg") {
            return false;
        }
        if let Some(a) = ax {
            let n = &self.src.idx.expect("has a node").nodes[a];
            if !n.ignored && matches!(n.role.as_str(), "dialog" | "alertdialog" | "tooltip") {
                return false;
            }
        }
        let ops = self.counts(d).0[i];
        if name == "LABEL" {
            // A label is its field's, unless the field is not there to be seen.
            return ops == 0 && self.labelled(d, i).is_none() && (doc.attr(i, "for").is_some() || doc.clickable(i));
        }
        if matches!(name, "UL" | "OL" | "MENU" | "TABLE" | "TBODY" | "THEAD" | "TFOOT") {
            return false;
        }
        if cx.items && matches!(name, "LI" | "TR") {
            return ops == 0 && self.inside(d, i, |b, k| b.doc(d).name(k) == "TH").is_none();
        }
        let pointer = doc.style(i).is_some_and(|s| s.pointer) && {
            let mut p = doc.parent(i);
            while let Some(k) = p.filter(|k| !doc.has_box(*k)) {
                p = doc.parent(k);
            }
            !p.and_then(|k| doc.style(k)).is_some_and(|s| s.pointer)
        };
        let listener = doc.clickable(i);
        let focusable = doc.attr(i, "tabindex").is_some_and(|t| t.trim().parse::<i32>().is_ok_and(|t| t >= 0));
        match (pointer, listener) {
            (true, true) => true,
            (true, false) | (false, true) => ops == 0,
            (false, false) => focusable && ops == 0,
        }
    }

    fn clickable(&mut self, d: usize, i: usize, inner: Cx, block: bool, out: &mut Sink) {
        let doc = self.doc(d);
        let ax = self.ax(d, i);
        let editable = editable(doc, i);
        let mut body = if editable { "editable" } else { "clickable" }.to_string();
        if editable {
            // What is typed here is a value like any other field's.
            let k = self.key(d, i);
            let withheld = k.is_none() || self.src.docs[d].0 != Some(0) || self.src.marks.withhold_values || doc.in_closed_root(i);
            if k.is_some_and(|k| self.src.marks.protected.contains(&k)) {
                body.push_str(" protected");
            } else if withheld {
                body.push_str(" value withheld");
            }
            if body.len() > "editable".len() {
                let h = self.seg(d, i, body, false);
                out.put(h);
                return;
            }
        }
        if self.is_row(d, i) && self.counts(d).1[i] == 0 {
            let h = self.seg(d, i, body, true);
            return self.row(d, i, Some(h), inner, out);
        }
        let mut sub = self.sub(d, i, Cx { items: false, row: false, inside: editable, ..inner });
        let name = ax.map(|a| &self.src.idx.expect("has a node").nodes[a]).filter(|n| !n.ignored).map_or("", |n| n.name.as_str());
        if sub.lines.is_empty() {
            let clip = inner.clip;
            if !doc.seen(i, clip) {
                return;
            }
            if !name.is_empty() {
                body.push_str(&format!(" {}", quoted(name)));
            } else if let Some(t) = ["aria-label", "title"].iter().find_map(|a| doc.attr(i, a).filter(|v| has_words(v))) {
                body.push_str(&format!(" {}", quoted(t)));
            } else {
                body.push_str(if editable { " empty" } else { " without a name" });
                if !self.last_text.is_empty() {
                    body.push_str(&format!(", perhaps for {}", quoted(&self.last_text)));
                }
            }
        }
        let single = sub.lines.len() == 1 && !sub.lines[0].has_handle() && !editable && matches!(sub.lines[0].kind, Kind::Plain);
        if single {
            let text = sub.lines[0].text();
            if !text.is_empty() {
                body.push_str(&format!(" {}", quoted(&text)));
                // A symbol alone ("⚙") says little; its tooltip says more.
                if !has_words(&text)
                    && let Some(t) = ["aria-label", "title"].iter().find_map(|a| doc.attr(i, a).filter(|v| has_words(v)))
                {
                    body.push_str(&format!(" titled {}", quoted(t)));
                }
                sub.lines.clear();
            }
        }
        if doc.name(i) == "LABEL" {
            // Its checkbox is not drawn; say what it is set to.
            let c = match doc.attr(i, "for") {
                Some(id) => self.by_id(d, id),
                None => self.inside(d, i, |b, k| b.doc(d).name(k) == "INPUT"),
            };
            if let Some(c) = c.filter(|c| matches!(doc.attr(*c, "type"), Some("checkbox" | "radio"))) {
                body.push_str(if doc.checked(c) { " checked" } else { " unchecked" });
            }
        }
        let h = self.seg(d, i, body, true);
        self.place(h, sub, true, block, inner, out);
    }

    /// A box that holds more than it shows: the handle to scroll it, and the
    /// only sign that a list which draws just the rows in view has more.
    fn scroller(&mut self, d: usize, i: usize, role: &str) -> Option<Seg> {
        let dirs = self.src.marks.scrollers.get(&self.key(d, i)?)?;
        let what = if role.is_empty() || matches!(role, "generic" | "none") { "area" } else { role };
        let name = self.ax(d, i).map(|a| self.src.idx.expect("has a node").nodes[a].name.clone()).filter(|n| !n.is_empty());
        let name = name.map_or(String::new(), |n| format!(" {}", quoted(&n)));
        let body = format!("{what}{name} scrolls {}", dirs.join(", "));
        match self.seg(d, i, body, false) {
            // Without a handle it is of no use.
            Seg::Mark(_) => None,
            h => Some(h),
        }
    }

    /// Players draw their own controls, which only the accessibility tree lists.
    fn media(&mut self, d: usize, i: usize, cx: Cx, out: &mut Sink) {
        let doc = self.doc(d);
        if !doc.seen(i, cx.clip) {
            return;
        }
        out.put(self.mark(doc.name(i).to_ascii_lowercase()));
        let (Some(idx), Some(a)) = (self.src.idx, self.ax(d, i)) else { return };
        for k in a + 1..idx.nodes[a].end {
            let n = &idx.nodes[k];
            let Some(b) = n.backend.filter(|_| !n.ignored && INTERACTIVE.contains(&n.role.as_str())) else { continue };
            let mut body = n.role.clone();
            if !n.name.is_empty() {
                body.push_str(&format!(" {}", quoted(&n.name)));
            }
            self.states(k, &n.role, &mut body);
            self.spend(128 + body.len());
            out.put(Seg::Handle(Box::new(Handle {
                key: b,
                role: n.role.clone(),
                name: n.name.clone(),
                ctx: self.ctx(k),
                root: idx.subtree.as_ref().map(|s| s.backend),
                text: None,
                body,
            })));
        }
    }

    /// An embedded document, between two marks that name it.
    fn frame(&mut self, d: usize, i: usize, cx: Cx, out: &mut Sink) {
        let doc = self.doc(d);
        // Measuring and advertising scripts use frames nobody can see.
        if !doc.seen(i, cx.clip) || doc.rect(i).is_some_and(|r| r.w < 3.0 || r.h < 3.0) {
            return;
        }
        out.flush();
        let held = self.src.idx.and_then(|idx| self.ax(d, i).and_then(|a| Some((idx, idx.frame_held_by(a)?))));
        let Some((idx, f)) = held else {
            return self.frame_by_snapshot(d, i, cx, out);
        };
        let handle = f.handle.clone();
        if f.blocked {
            out.put(Seg::Mark(format!("{handle} frame, blocked or failed to load")));
            out.flush();
            return;
        }
        let sandboxed = if f.opaque { " sandboxed" } else { "" };
        let origin = plain(&f.origin).replace(']', "%5D");
        let inside = idx.nodes[f.root].backend.and_then(|b| self.by_slot.get(&slot_of(b)).copied());
        let Some(at) = inside.filter(|at| !self.doc(*at).is_empty()) else {
            out.put(Seg::Mark(format!("{handle} frame {origin}{sandboxed}, not read")));
            out.flush();
            return;
        };
        out.put(Seg::Mark(format!("{handle} frame {origin}{sandboxed}")));
        out.flush();
        self.framed(at, cx, format!("end of frame {handle}"), out);
    }

    fn framed(&mut self, at: usize, cx: Cx, end: String, out: &mut Sink) {
        let before = out.lines.len();
        self.walk(at, 0, Cx { clip: Clip::OPEN, depth: cx.depth + 1, inside: false, mute: false, items: false, row: false, ..cx }, out);
        out.flush();
        if out.lines.len() > before {
            out.put(Seg::Mark(end));
            out.flush();
        }
    }

    /// A frame the accessibility index did not read: one behind a modal
    /// dialog, beyond the number of frames it reads, or on a page too large for
    /// it. Its text is in the snapshot all the same. Nothing in it gets a
    /// handle, and every value in it is withheld, as in any frame.
    fn frame_by_snapshot(&mut self, d: usize, i: usize, cx: Cx, out: &mut Sink) {
        let at = self.doc(d).framed(i).filter(|at| self.src.docs.get(*at).is_some_and(|(slot, doc)| slot.is_none() && !doc.is_empty()));
        let (mark, at) = match at {
            None => ("frame, not read".to_string(), None),
            // Chrome's own page in place of one that was refused or failed.
            Some(at) if self.doc(at).url.starts_with("chrome-error:") => ("frame, blocked or failed to load".to_string(), None),
            Some(at) => {
                let origin = plain(&origin_of(self.doc(at).url)).replace(']', "%5D");
                (format!("frame {origin}, its text only"), Some(at))
            }
        };
        out.put(Seg::Mark(mark));
        out.flush();
        if let Some(at) = at {
            self.framed(at, cx, "end of frame".into(), out);
        }
    }
}

// ---------------------------------------------------------------------------
// Writing an answer
// ---------------------------------------------------------------------------

/// Issue handles for a line and write it.
fn write(l: &Line, loader: &str, fresh: bool, refs: &mut RefTable) -> String {
    let mut out = String::new();
    if let (Kind::Heading(n), false) = (l.kind, l.more) {
        out.push_str(&"#".repeat(n as usize));
        out.push(' ');
    }
    for (k, s) in l.segs.iter().enumerate() {
        let part = match s {
            Seg::Text(t) => {
                let mut t = plain(t);
                if matches!(l.kind, Kind::Row(_)) {
                    t = t.replace('|', "\\|");
                }
                // A paragraph that begins like a heading of Schlub's.
                if k == 0 && l.kind == Kind::Plain && t.starts_with('#') && t.trim_start_matches('#').starts_with(' ') {
                    t.insert(0, '\\');
                }
                t
            }
            Seg::Handle(h) => {
                let e = RefEntry {
                    backend: h.key,
                    loader: loader.to_string(),
                    role: h.role.clone(),
                    name: h.name.clone(),
                    ctx: h.ctx,
                    root: h.root,
                    text: h.text,
                };
                let r = refs.alias_as(e, fresh);
                format!("[{r} {}]", h.body)
            }
            Seg::Mark(m) => format!("[{m}]"),
            Seg::Bar => "|".to_string(),
        };
        // A full stop after a link follows it directly.
        let tight = matches!(s, Seg::Text(_)) && part.starts_with(['.', ',', ';', ':', '!', '?', ')', '’']);
        if k > 0 && !tight {
            out.push(' ');
        }
        out.push_str(&part);
    }
    out
}

/// Bytes a line takes inside a JSON string, its line break included.
fn cost(s: &str) -> usize {
    serde_json::to_string(s).map_or(usize::MAX, |j| j.len())
}

/// Part of a page, written out.
#[derive(Debug)]
pub struct Part {
    pub text: String,
    /// First line not included.
    pub next: Option<usize>,
}

/// Smallest budget in which the later sections are listed too.
const OUTLINE_FROM: usize = 4096;
/// Largest share of an answer the list of later sections takes.
const OUTLINE_BYTES: usize = 900;
/// Bytes kept for the line that says what is left.
const REST_BYTES: usize = 160;

/// What [`render`] writes, and how much of it.
#[derive(Debug, Clone, Copy)]
pub struct Want<'a> {
    pub offset: usize,
    /// Revision the lines are stored as, for cursors.
    pub rev: u64,
    pub max_bytes: usize,
    pub max_lines: usize,
    /// Loader of the document the lines were read from.
    pub loader: &'a str,
    /// The lines were read just now. Later parts of a stored page are not: a
    /// handle there must not replace one from a newer reading.
    pub fresh: bool,
}

/// Write lines from `offset` on, as many as fit `max_bytes` and `max_lines`.
/// When something is left, the last lines say what and how to get it: how
/// many rows of a table that was cut, how many lines in all, and where each
/// later section begins. `None` when not even one line fits.
pub fn render(lines: &[Line], want: Want<'_>, refs: &mut RefTable) -> Option<Part> {
    let Want { offset, rev, max_bytes, max_lines, loader, fresh } = want;
    let total: usize = lines.len();
    let mut out: Vec<(String, usize)> = Vec::new();
    let mut used = 0;
    let mut next = offset;
    while next < total && out.len() < max_lines {
        let s = write(&lines[next], loader, fresh, refs);
        let c = cost(&s);
        if used + c > max_bytes {
            break;
        }
        used += c;
        out.push((s, c));
        next += 1;
    }
    if next >= total {
        return Some(Part { text: join(out), next: None });
    }
    // Make room for the closing lines.
    let tail_room = if max_bytes >= OUTLINE_FROM { OUTLINE_BYTES + REST_BYTES } else { REST_BYTES };
    while out.len() > 1 && used + tail_room > max_bytes {
        used -= out.pop().expect("more than one").1;
        next -= 1;
    }
    if out.is_empty() {
        return None;
    }
    let mut rest = String::from("[+ ");
    if let (Kind::Row(t), Some(Line { kind: Kind::Row(u), .. })) = (lines[next].kind, next.checked_sub(1).and_then(|p| lines.get(p)))
        && t == *u
    {
        // Rows, not lines: a long row takes several.
        let rows = lines[next..].iter().take_while(|l| l.kind == Kind::Row(t)).filter(|l| !l.more).count();
        let some = format!("{rows} more row{} of this table; ", if rows == 1 { "" } else { "s" });
        match (lines[next].more, rows) {
            (true, 0) => rest.push_str("the rest of this row; "),
            (true, _) => rest.push_str(&format!("the rest of this row and {some}")),
            _ => rest.push_str(&some),
        }
    }
    rest.push_str(&format!(
        "{} more line{} in all: observe with cursor r{rev}+{next}]",
        total - next,
        if total - next == 1 { "" } else { "s" }
    ));
    let c = cost(&rest);
    if used + c > max_bytes {
        return None;
    }
    used += c;
    out.push((rest, c));
    if max_bytes >= OUTLINE_FROM {
        let (mut list, mut left) = (Vec::new(), 0usize);
        let mut room = OUTLINE_BYTES.min(max_bytes.saturating_sub(used)).saturating_sub(80);
        for (k, l) in lines.iter().enumerate().skip(next).filter(|(_, l)| matches!(l.kind, Kind::Heading(_)) && !l.more) {
            let item = format!("{} r{rev}+{k}", quoted(&head(&l.title(), 60)));
            let c = cost(&item);
            if left == 0 && c <= room {
                room -= c;
                list.push(item);
            } else {
                left += 1;
            }
        }
        if !list.is_empty() {
            let more = if left > 0 { format!("; {left} more") } else { String::new() };
            let s = format!("[+ sections below, each with its cursor: {}{more}]", list.join("; "));
            let c = cost(&s);
            out.push((s, c));
        }
    }
    Some(Part { text: join(out), next: Some(next) })
}

fn join(parts: Vec<(String, usize)>) -> String {
    parts.into_iter().map(|p| p.0).collect::<Vec<_>>().join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(s: &str) -> Seg {
        Seg::Text(s.into())
    }

    fn button(key: i64, name: &str) -> Seg {
        Seg::Handle(Box::new(Handle {
            key,
            role: "button".into(),
            name: name.into(),
            ctx: 0,
            root: None,
            text: None,
            body: format!("button {}", quoted(name)),
        }))
    }

    fn lines(segs: Vec<Seg>) -> Vec<Line> {
        let mut s = Sink::default();
        s.line(Line { kind: Kind::Plain, segs, more: false });
        s.lines
    }

    fn show(l: &[Line], offset: usize, max_bytes: usize) -> Option<Part> {
        let want = Want { offset, rev: 3, max_bytes, max_lines: usize::MAX, loader: "L", fresh: true };
        render(l, want, &mut RefTable::default())
    }

    /// 5 MB in one paragraph once took 6 GB: each of its 2,500 lines kept the
    /// room of the whole text.
    #[test]
    fn a_long_text_takes_the_memory_of_its_length() {
        let words = "word ".repeat(200_000).trim_end().to_string();
        let out = lines(vec![text(&words)]);
        let room: usize = out.iter().flat_map(|l| &l.segs).map(|s| if let Seg::Text(t) = s { t.capacity() } else { 0 }).sum();
        assert!(room <= words.len(), "{room} bytes held for {}", words.len());
        assert!(out.iter().all(|l| l.segs.iter().map(Seg::len).sum::<usize>() <= MAX_LINE));
        assert!(out.iter().map(Line::text).collect::<Vec<_>>().join(" ") == words, "no word lost");
    }

    #[test]
    fn a_long_line_is_cut_between_words_and_between_controls() {
        let out = lines((0..500).map(|i| button(i, &format!("B{i}"))).collect());
        assert!(out.len() > 2 && out.iter().all(|l| l.segs.iter().map(Seg::len).sum::<usize>() <= MAX_LINE));
        assert_eq!(out.iter().map(|l| l.segs.len()).sum::<usize>(), 500);
        // No space to cut at, characters of several bytes, a control before it.
        let wide = "é".repeat(3 * MAX_LINE);
        let out = lines(vec![button(1, "B"), text(&wide), button(2, "C")]);
        assert_eq!(out.iter().map(Line::text).collect::<String>(), wide);
        assert_eq!(out.iter().filter(|l| l.has_handle()).count(), 2);
    }

    #[test]
    fn page_text_that_reads_as_a_mark_is_escaped() {
        for s in ["[e5 x]", "[ E5 x]", "[\u{200d}e5]", "［e5", "[+ 3", "[…", "[Button x]", "[end of frame f1]", "[f1 frame", "[page behind"]
        {
            assert!(plain(s).starts_with('\\'), "{s:?}");
        }
        for s in ["[1]", "[edit]", "a[0]", "[x]", "[", "[]", "[see notes]"] {
            assert_eq!(plain(s), s);
        }
        assert_eq!(quoted("say \"hi\" \\ [e1 x"), r#""say \"hi\" \\ \[e1 x""#);
        assert!(quoted(&"x ".repeat(20_000)).len() <= MAX_QUOTED + 8, "a mark always fits an answer");
        assert_eq!(quoted("a\n\u{202e}b\u{200b}"), "\"a b\"");
    }

    #[test]
    fn an_address_never_shows_a_query_or_closes_its_mark() {
        let own = "https://shop.example/orders/17";
        assert_eq!(address("https://shop.example/a?id=7#x", own).unwrap(), "/a?…#…");
        assert!(address("https://other.example/a]b", own).is_some_and(|a| a.starts_with("https://other.example/a") && !a.contains(']')));
        assert_eq!(address("javascript:void(0)", own), None);
    }

    /// A row of several lines is one row, whether it is cut before or within.
    #[test]
    fn a_long_row_counts_once() {
        let mut s = Sink::default();
        for t in ["short".to_string(), "long ".repeat(900), "last".into()] {
            s.line(Line { kind: Kind::Row(1), segs: vec![text(t.trim())], more: false });
        }
        assert_eq!(s.lines.len(), 5);
        let rest = |lines: usize| {
            let want = Want { offset: 0, rev: 3, max_bytes: 30_000, max_lines: lines, loader: "L", fresh: true };
            render(&s.lines, want, &mut RefTable::default()).unwrap().text.lines().last().unwrap().to_string()
        };
        assert_eq!(rest(1), "[+ 2 more rows of this table; 4 more lines in all: observe with cursor r3+1]");
        assert_eq!(rest(2), "[+ the rest of this row and 1 more row of this table; 3 more lines in all: observe with cursor r3+2]");
        assert_eq!(rest(4), "[+ 1 more row of this table; 1 more line in all: observe with cursor r3+4]");
    }

    #[test]
    fn a_cut_names_the_rest_and_fits_the_budget() {
        let mut l: Vec<Line> = (0..400)
            .map(|i| Line { kind: Kind::Row(1), segs: vec![text(&format!("row {i}")), Seg::Bar, button(i, "Edit")], more: false })
            .collect();
        l.push(Line { kind: Kind::Heading(2), segs: vec![text("Later")], more: false });
        for max in [200, 1000, 4096, 8192] {
            let p = show(&l, 0, max).unwrap();
            let next = p.next.unwrap();
            assert!(serde_json::to_string(&p.text).unwrap().len() <= max, "{max}");
            assert!(p.text.contains(&format!(
                "[+ {} more rows of this table; {} more lines in all: observe with cursor r3+{next}]",
                400 - next,
                401 - next
            )));
            assert_eq!(p.text.contains("\"Later\" r3+400"), max >= OUTLINE_FROM);
        }
        assert!(show(&l, 0, 64).is_none(), "nothing fits beside the line that says what is left");
        let end = show(&l, 400, 64).unwrap();
        assert_eq!((end.text.as_str(), end.next), ("## Later", None));
    }
}

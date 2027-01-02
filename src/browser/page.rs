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

use std::borrow::Cow;
use std::collections::{HashMap, HashSet};

use super::drawn::{Clip, Doc, Rect, apart};
use super::frames::{key, never_scrolls, slot_of};
use super::index::{AxNode, MAX_NAME, MAX_VALUE, NameFrom, PageIndex, cap, digest};
use super::refs::{ANY_PLACE, RefEntry, RefTable};
use super::told::{Told, Words};
use super::view::{self, FieldValue, INTERACTIVE, PageMarks, STATES, VALUE_ROLES};
use crate::policy::{origin_of, redact_url};

/// Longest line, in bytes. Longer paragraphs continue on the next.
const MAX_LINE: usize = 2000;
/// Everything kept for one page view, in bytes of text. What lies beyond is
/// named at the end of the last line kept. [`MAX_PAGE_HELD`] is the limit for
/// the lines around the text.
pub const MAX_PAGE_BYTES: usize = 4 * 1024 * 1024;
/// Nesting followed structurally. What lies deeper is shown as plain text.
const MAX_DEPTH: u16 = 200;
/// The same limit for what the lines take in memory ([`Page::size`]): a line of
/// one word takes thirty times its text.
pub const MAX_PAGE_HELD: usize = 20 * 1024 * 1024;
/// Longest text inside one of Schlub's marks (bytes), cut with an ellipsis. A
/// mark is never split over two lines, so it must fit the largest answer.
const MAX_QUOTED: usize = MAX_NAME;
/// Kinds of `<input>` that are pressed and not filled in.
const PRESSED: [&str; 5] = ["button", "submit", "reset", "image", "file"];
/// What `autocomplete` says of a secret, as in `sensitive_js!`.
const SECRET_TOKENS: [&str; 8] =
    ["current-password", "new-password", "one-time-code", "cc-number", "cc-csc", "cc-exp", "cc-exp-month", "cc-exp-year"];
/// Most bytes for the choices of one list. What is more is counted.
const MAX_CHOICES: usize = 2000;
/// Longest address and longest hint for an unnamed control (bytes).
const MAX_ADDRESS: usize = 200;
const MAX_HINT: usize = 60;
/// Most elements looked at for one `aria-labelledby` name.
const MAX_LABELS: usize = 32;
/// Most withheld texts, and bytes of them, that names are compared with.
const MAX_WITHHELD: usize = 300;
const MAX_WITHHELD_BYTES: usize = 64 * 1024;
/// Withheld texts with fewer characters are looked for as whole words.
const SHORT: usize = 4;
/// Lines the cells of a table row may have, beyond one each, and still be
/// written as one row.
const MAX_ROW_LINES: usize = 30;

/// First words of Schlub's marks that carry no handle and are not the kind of a
/// control. Those come from the lists that name the controls ([`is_mark_word`]),
/// so a role added there is covered here; [`write`] checks every mark it writes.
const MARK_WORDS: &[&str] = &[
    "alert",
    "audio",
    "canvas",
    "clickable",
    "dialog",
    "editable",
    "end",
    "frame",
    "image",
    "meter",
    "page",
    "part",
    "progressbar",
    "status",
    "video",
];

/// What stands for the edge of a table cell in a digest. Page text cannot have it
/// (see [`dropped`]), so a "|" in a cell is not one.
const BAR: Words = Words::sign('\u{1}');

/// Roles Chrome gives the native pickers, and what the view calls them.
const PICKERS: &[(&str, &str)] =
    &[("Date", "date field"), ("DateTime", "date and time field"), ("InputTime", "time field"), ("ColorWell", "color field")];

/// A control (or other element that can be acted on) in a line.
#[derive(Debug, Clone, PartialEq)]
pub struct Handle {
    key: i64,
    role: String,
    /// The browser's name for it: what it is recognised by, never written. A
    /// withheld value may be part of it.
    name: String,
    /// The name as it may be written, where that is another.
    said: Option<String>,
    ctx: u64,
    root: Option<i64>,
    /// Digest of what the line says of it, for one it tells by more than its name.
    text: Option<Told>,
    /// Where a link leads ([`leads_to`]).
    to: Option<u64>,
    /// Its line says that the element scrolls: an action that scrolls by this handle
    /// must move the element itself.
    scrolls: bool,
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
    /// A picture, by its name.
    Image(String),
    /// Between two cells of a row.
    Bar,
}

impl Seg {
    /// Roughly the bytes it is written with.
    fn len(&self) -> usize {
        match self {
            Seg::Text(t) | Seg::Mark(t) => t.len(),
            Seg::Image(t) => 10 + t.len(),
            Seg::Handle(h) => 8 + h.body.len(),
            Seg::Bar => 1,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Plain,
    Heading(u8),
}

/// Where a line stands in a table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Row {
    table: u32,
    /// The row begins with this line. A row takes several when it is longer
    /// than a line, or when a cell holds lines of its own.
    starts: bool,
}

/// One line of the page.
#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    kind: Kind,
    row: Option<Row>,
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

    /// Without the spare room that growing left: a list keeps room for four
    /// parts, and a page can hold 200,000 lines of one.
    fn fitted(mut self) -> Line {
        self.segs.shrink_to_fit();
        for s in &mut self.segs {
            if let Seg::Text(t) | Seg::Mark(t) | Seg::Image(t) = s {
                t.shrink_to_fit();
            }
        }
        self
    }

    /// Does a table row begin here?
    fn begins_row(&self) -> bool {
        self.row.is_some_and(|r| r.starts) && !self.more
    }

    #[cfg(test)]
    fn has_handle(&self) -> bool {
        self.segs.iter().any(|s| matches!(s, Seg::Handle(_)))
    }

    /// Does it hold anything that is neither text nor a picture?
    fn has_marks(&self) -> bool {
        self.segs.iter().any(|s| matches!(s, Seg::Mark(_) | Seg::Handle(_) | Seg::Bar))
    }

    fn has_picture(&self) -> bool {
        self.segs.iter().any(|s| matches!(s, Seg::Image(_)))
    }

    /// Its text and the names of its pictures. The browser puts both into the
    /// name of a control.
    fn words(&self) -> String {
        let words = self.segs.iter().filter_map(|s| if let Seg::Text(t) | Seg::Image(t) = s { Some(t.as_str()) } else { None });
        words.collect::<Vec<_>>().join(" ")
    }

    /// The digest of what it says, read off the finished line. `None` where a
    /// mark says something that is not part of it, such as a state.
    fn says(&self) -> Option<Words> {
        self.segs.iter().try_fold(Words::SPACE, |w, s| {
            let says = match s {
                Seg::Text(t) => Words::of(t),
                Seg::Image(t) => spoken(t),
                Seg::Bar => BAR,
                Seg::Mark(_) | Seg::Handle(_) => return None,
            };
            Some(w.then(says.apart()))
        })
    }

    /// Words of a heading, its handles' names included, as they may be written.
    fn title(&self) -> String {
        let t = self.text();
        if !t.is_empty() {
            return t;
        }
        self.segs
            .iter()
            .find_map(|s| if let Seg::Handle(h) = s { Some(h.said.as_ref().unwrap_or(&h.name).clone()) } else { None })
            .unwrap_or_default()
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
    /// The memory the lines take, spare room included.
    pub fn size(&self) -> usize {
        let of = |s: &Seg| match s {
            Seg::Text(t) | Seg::Mark(t) | Seg::Image(t) => HEAP + t.capacity(),
            Seg::Handle(h) => {
                let said = h.said.as_ref().map_or(0, |s| HEAP + s.capacity());
                size_of::<Handle>() + 4 * HEAP + h.role.capacity() + h.name.capacity() + h.body.capacity() + said
            }
            Seg::Bar => 0,
        };
        let line = |l: &Line| HEAP + l.segs.capacity() * size_of::<Seg>() + l.segs.iter().map(of).sum::<usize>();
        self.lines.capacity() * size_of::<Line>() + self.lines.iter().map(line).sum::<usize>()
    }
}

/// What an allocation takes beside its content, and by rounding.
const HEAP: usize = 24;

// ---------------------------------------------------------------------------
// Words
// ---------------------------------------------------------------------------

/// Characters that are dropped from page text: control characters, direction
/// overrides and invisible characters (which can make text read as something
/// it is not), and the private-use characters of icon fonts.
pub(super) fn dropped(c: char) -> bool {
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

/// Page text as a mark has it: without what is dropped, and not too long.
fn in_mark(s: &str) -> String {
    head(squeeze(s).trim(), MAX_QUOTED)
}

/// Digest of page text that stands in a mark: of as much as is seen there.
fn spoken(s: &str) -> Words {
    Words::of(&in_mark(s))
}

/// The digest of what lines say, or `None` if it cannot be read off them: see
/// [`Line::says`]. A line in several parts may have been cut within a word.
fn read_off(lines: &[Line]) -> Option<Words> {
    lines.iter().try_fold(Words::NONE, |w, l| Some(w.then(l.says().filter(|_| !l.more)?)))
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
    is_mark_word(&word)
}

/// Does one of Schlub's marks begin with this word (or the start of it)?
fn is_mark_word(word: &str) -> bool {
    let kinds = PICKERS.iter().map(|p| p.1.split(' ').next().unwrap_or(p.1));
    MARK_WORDS.iter().chain(INTERACTIVE).chain(VALUE_ROLES).copied().chain(kinds).any(|w| word.starts_with(w))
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
    let s = plain(&in_mark(s));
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

/// Text without its spaces but those between two numbers that stand apart.
fn unspaced(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut space = false;
    for c in s.chars().filter(|c| !dropped(*c)) {
        if c.is_whitespace() {
            space = true;
            continue;
        }
        if std::mem::take(&mut space) && c.is_numeric() && out.ends_with(char::is_numeric) {
            out.push(' ');
        }
        out.push(c);
    }
    out
}

/// Is a name just what is drawn? Only then the drawn words may be left to it. A
/// name that has them and more ("Switch between Monthly and Yearly") does not say
/// which of it is to be seen. One that the browser made of the same words may
/// have other spaces, but no other numbers: a price drawn as "1 99" is not the
/// "199" of its name. One that its author gave is the same to the space or
/// another: "Pay 12 3" is not "Pay 1 23". Capitals count in both, since "5 mW"
/// is not "5 MW": the browser makes its names of the letters as drawn, after
/// `text-transform`.
fn same_words(name: &str, drawn: &str, given: bool) -> bool {
    if given { squeeze(name).trim() == squeeze(drawn).trim() } else { unspaced(name) == unspaced(drawn) }
}

/// The kinds of `<input>` that do not draw their value as it was typed: what is
/// pressed, ticked, pulled or picked. A kind the browser does not know is text.
const NOT_TYPED: [&str; 10] = ["checkbox", "radio", "range", "color", "hidden", "date", "datetime-local", "month", "week", "time"];

/// Is a field's value just the text that follows its mark? Only then it may be left
/// to that: "1" is not said by "Maximum 1,250", nor which of several texts is chosen.
/// The index may have cut a long value.
fn value_follows(text: &str, value: &str) -> bool {
    let cut = value.len() >= MAX_VALUE - 4;
    let (text, value) = (unspaced(text), unspaced(value));
    text == value || (cut && text.starts_with(value.trim_end_matches('…')))
}

fn has_words(s: &str) -> bool {
    s.chars().any(char::is_alphanumeric)
}

/// Is anything to be seen in it? Not only words: `★★★☆☆` says something.
fn says(s: &str) -> bool {
    s.chars().any(|c| !c.is_whitespace() && !dropped(c))
}

/// The role of a field of the page's own making, as its author wrote it. Asked
/// only where the accessibility tree has nothing on the element (behind a
/// dialog, in a frame read by snapshot, on a page too large): what stands in
/// such a field is a value there too. An author may list several roles, of
/// which the browser takes the first it knows: any of them counts here.
fn field_role(doc: &Doc<'_>, i: usize) -> Option<&'static str> {
    let named = doc.attr(i, "role")?;
    named.split_ascii_whitespace().find_map(|r| VALUE_ROLES.iter().copied().find(|v| v.eq_ignore_ascii_case(r)))
}

/// What an `<input>` is, in small letters.
fn input_kind(doc: &Doc<'_>, i: usize) -> String {
    doc.attr(i, "type").unwrap_or("").to_ascii_lowercase()
}

/// An element that is a form field by its name.
fn form_field(name: &str) -> bool {
    matches!(name, "INPUT" | "TEXTAREA" | "SELECT")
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

/// Digest of where a link leads, as far as an address is ever shown: a new
/// token in its query is no other place, nor is the first one.
pub fn leads_to(n: &AxNode) -> Option<u64> {
    n.prop("url").filter(|_| n.role == "link").and_then(|v| v.as_str()).map(|u| {
        let shown = redact_url(u);
        digest(shown.split(['?', '#']).next().unwrap_or(""))
    })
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
    /// Digest of the words in all of it, for the handle around it. Made here, as
    /// the line is, so that the two cannot disagree. It has the words of marks
    /// (names, texts) and not what changes while an element stays what it is
    /// (states, values).
    says: Words,
}

/// In debug builds: is the digest the one of the lines? Both are made in the
/// same steps, and this says so for every control and box that is ever read.
fn debug_assert_reads(sub: &Sink) {
    if cfg!(debug_assertions)
        && sub.lines.len() <= 200
        && let Some(w) = read_off(&sub.lines)
    {
        assert_eq!(w.digest(), sub.says.digest(), "a handle and its line disagree: {:?}", sub.lines);
    }
}

impl Sink {
    /// A gap beside what stands here, without a line break.
    fn space(&mut self) {
        self.gap = true;
        self.says = self.says.then(Words::SPACE);
    }

    fn text(&mut self, raw: &str, at: Option<Rect>) {
        let t = squeeze(raw);
        let word = t.trim();
        if word.is_empty() {
            if !t.is_empty() {
                self.space();
            }
            return;
        }
        if apart(self.last, at) || t.starts_with(' ') {
            self.space();
        }
        self.says = self.says.then(Words::of(word));
        match self.segs.last_mut() {
            Some(Seg::Text(s)) => {
                if self.gap {
                    s.push(' ');
                }
                s.push_str(word);
            }
            _ => self.segs.push(Seg::Text(word.to_string())),
        }
        self.gap = false;
        if t.ends_with(' ') {
            self.space();
        }
        self.last = at;
    }

    fn put(&mut self, s: Seg) {
        self.mark(s, Words::NONE);
    }

    /// A mark that says these words.
    fn mark(&mut self, s: Seg, says: Words) {
        self.segs.push(s);
        self.last = None;
        self.gap = true;
        self.add(says);
    }

    /// Words of a part that was read on its own.
    fn add(&mut self, says: Words) {
        self.says = self.says.then(says.apart());
    }

    fn flush(&mut self) {
        self.flush_as(Kind::Plain, None);
    }

    fn flush_as(&mut self, kind: Kind, row: Option<Row>) {
        self.last = None;
        self.gap = false;
        self.add(Words::NONE);
        let segs = std::mem::take(&mut self.segs);
        if !segs.is_empty() {
            self.line(Line { kind, row, segs, more: false });
        }
    }

    /// Add a finished line, split where it is longer than [`MAX_LINE`]: a
    /// toolbar of a thousand buttons is one line on the page, and an answer
    /// can only be cut between lines.
    fn line(&mut self, l: Line) {
        if l.segs.iter().map(Seg::len).sum::<usize>() <= MAX_LINE {
            self.lines.push(l.fitted());
            return;
        }
        let (mut cur, mut used) = (Vec::new(), 0);
        let mut more = l.more;
        let mut close = |cur: &mut Vec<Seg>, used: &mut usize| {
            *used = 0;
            if !cur.is_empty() {
                self.lines.push(Line { kind: l.kind, row: l.row, segs: std::mem::take(cur), more }.fitted());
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
            if used >= MAX_LINE {
                close(&mut cur, &mut used);
            }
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
    fn joined(self) -> impl Iterator<Item = Seg> {
        self.lines.into_iter().flat_map(|l| l.segs).chain(self.segs)
    }

    /// Add the content of another as part of this line. One without content
    /// leaves no trace, not even a space: an empty message in the middle of a
    /// number does not part it.
    fn join(&mut self, sub: Sink) {
        if sub.lines.is_empty() && sub.segs.is_empty() {
            return;
        }
        self.add(sub.says);
        self.segs.extend(sub.joined());
        self.last = None;
        self.gap = true;
    }

    /// Add the lines of another, with `first` before the content of the first.
    /// They pass through [`Sink::line`] again: a mark before a full line makes
    /// it too long, and forty of them, one around the other, made a line no
    /// answer could hold.
    fn append(&mut self, mut sub: Sink, first: Option<(Seg, Words)>) {
        self.flush();
        sub.flush();
        if let (Some(l), Some((s, says))) = (sub.lines.first_mut(), first) {
            l.segs.insert(0, s);
            self.add(says);
        }
        self.add(sub.says);
        for l in sub.lines {
            self.line(l);
        }
    }
}

/// What may be written of what stands in a field whose value is withheld. It is
/// decided when the field is entered, before anything in it is read, so that no
/// name, hint or count is made from it on the way.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Hush {
    /// Not in such a field.
    No,
    /// In a field by its role, such as a list to choose from: its choices and
    /// buttons, as the other views list them, and no text.
    Words,
    /// Where text is typed: nothing but form fields, each under its own rule.
    All,
}

/// May the value of a field be shown?
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Privacy {
    Open,
    /// It is a protected field.
    Protected,
    /// It was not searched for protected fields, or not with certainty.
    Unsearched,
}

/// Counts of what is strictly inside each node of a document.
#[derive(Debug)]
struct Inside {
    /// Elements that can be operated.
    ops: Vec<u32>,
    /// Table rows.
    rows: Vec<u32>,
    /// Fields whose value is withheld.
    private: Vec<u32>,
}

/// What names must not repeat in one document: the texts and values in fields
/// whose value is withheld, without spaces and letter case.
#[derive(Debug, Default)]
struct Withheld {
    /// For each node, whether it stands in such a field and is not shown there.
    within: Vec<bool>,
    /// Whether the document draws such a field whose size can depend on its value, and
    /// with it the room that everything else has. Editors grow with it, and so do form
    /// fields, by a style or a script.
    grows: bool,
    texts: HashSet<String>,
    /// More than are compared: then no name of the browser's is used.
    many: bool,
}

impl Withheld {
    /// Is one of the texts in this name? It is looked for by what it says, so
    /// it does not matter by which way the browser came to it. Short ones count
    /// as whole words only: a field that holds "1" says nothing about "Item 12".
    fn in_name(&self, name: &str) -> bool {
        if self.many || (name.len() + 8 > MAX_NAME && !self.texts.is_empty()) {
            // A name cut at the limit may end within one.
            return true;
        }
        if self.texts.is_empty() {
            return false;
        }
        let all = folded(name);
        let words: HashSet<String> = name.split(|c: char| !c.is_alphanumeric()).map(folded).collect();
        self.texts.iter().any(|t| if t.chars().count() < SHORT { words.contains(t) || *t == all } else { all.contains(t.as_str()) })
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
    /// In something that has a handle. All text in it is written then, labels
    /// too: whether a label's words are left to its field depends on what else
    /// is read, and what a handle stands for must not.
    held: bool,
    /// A listener on the list or table around serves its items.
    items: bool,
    table: u32,
    /// In a table row: line breaks are spaces.
    row: bool,
    /// In a part whose controls the browser does not offer yet.
    lazy: bool,
    hush: Hush,
}

impl Cx {
    const TOP: Cx = Cx {
        clip: Clip::OPEN,
        depth: 0,
        inside: false,
        mute: false,
        held: false,
        items: false,
        table: 0,
        row: false,
        lazy: false,
        hush: Hush::No,
    };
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
    /// What is inside each node, by document.
    counts: HashMap<usize, Inside>,
    /// What names must not repeat, by document.
    withheld: HashMap<usize, Withheld>,
    /// The tree each node is in, by document ([`Doc::trees`]).
    trees: HashMap<usize, Vec<u32>>,
    /// `id` attributes by document, each in its tree, for labels.
    ids: HashMap<usize, HashMap<(u32, &'a str), Vec<usize>>>,
    /// `<label for>` elements by the field they name, by document and tree.
    labels: HashMap<usize, HashMap<(u32, &'a str), Vec<usize>>>,
    /// Shown already: an open modal dialog comes first.
    moved: HashSet<(usize, usize)>,
    page: Page,
    tables: u32,
    bytes: usize,
    /// Memory for the lines so far, as [`Page::size`] will count it.
    held: usize,
    cut: bool,
    last_text: String,
    /// Section of each node of the index ([`PageIndex::sections`]).
    sections: Vec<Option<usize>>,
    /// The element the reading is limited to.
    scope: Option<(usize, usize)>,
    /// A label is read to compare it with its field's name ([`Build::label_text`]).
    trial: Option<Trial>,
    /// What the line of this element says is asked for ([`still_says`]), and
    /// the answer.
    asked: Option<(usize, usize)>,
    told: Option<Told>,
    /// Something was nested too deeply to follow.
    deep: bool,
}

/// How a label is read for comparing: as text alone, fields left out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Trial {
    /// With the words of a link or button in it, as the browser makes a name.
    Whole,
    /// Without, as an author may.
    NoControls,
}

/// Write the page as lines.
pub fn build(src: &Sources<'_>) -> Page {
    let mut b = Build::new(src);
    b.sections = src.idx.map(PageIndex::sections).unwrap_or_default();
    b.scope = src.scope.and_then(|k| b.find(k));
    let mut out = Sink::default();
    let top = Cx::TOP;
    match src.scope {
        Some(_) => {
            if let Some((d, i)) = b.scope {
                let cx = b.around(d, i);
                b.walk(d, i, cx, &mut out);
                out.flush();
                if out.lines.is_empty() && cx.hush != Hush::No {
                    out.put(Seg::Mark("part of a field: value withheld".into()));
                }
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
    out.lines.shrink_to_fit();
    share_identity(&mut out.lines);
    b.page.lines = out.lines;
    b.page
}

/// An element may have two marks on a page: that it scrolls, and what it is. Only
/// the second says what the handle is told by. Both must carry the same one, also
/// after that changed: the first would be written with the handle that just ended.
fn share_identity(lines: &mut [Line]) {
    let mut handles: Vec<&mut Handle> = Vec::new();
    for s in lines.iter_mut().flat_map(|l| l.segs.iter_mut()) {
        if let Seg::Handle(h) = s {
            handles.push(h);
        }
    }
    let told: HashMap<(i64, u64), (Option<Told>, Option<u64>)> =
        handles.iter().filter(|h| h.text.is_some()).map(|h| ((h.key, h.ctx), (h.text, h.to))).collect();
    for h in handles.into_iter().filter(|h| h.text.is_none()) {
        if let Some((text, to)) = told.get(&(h.key, h.ctx)) {
            (h.text, h.to) = (*text, *to);
        }
    }
}

/// Does the page view still say of element `key` what it said when the handle
/// was given out? Answered by writing that element again, in its place on the
/// page, with the code that wrote the line. One that is not to be seen now, but
/// might still be clicked, is written as it would be if it were. One that is not
/// drawn at all says nothing else: whether it can be used is another question.
pub fn still_says(src: &Sources<'_>, key: i64, then: Told) -> bool {
    let mut b = Build::new(src);
    let Some((d, i)) = b.find(key) else { return true };
    // Behind a dialog the browser does not say what the element is or what it
    // is called, and nothing there can be operated.
    if let Some(idx) = src.idx
        && b.behind(d)
        && b.ax(d, i).is_none_or(|a| idx.nodes[a].ignored)
    {
        return true;
    }
    b.sections = src.idx.map(PageIndex::sections).unwrap_or_default();
    let mut cx = b.around(d, i);
    // The handle may come from a reading of the page or of a part: that matters
    // only where the page is nested too deeply to follow.
    for depth in [b.depth_read(d, i), 0] {
        let mut out = b.rewritten(d, i, Cx { depth, ..cx });
        // First as if it were only transparent, so that what its place hides of it
        // stays hidden.
        for clip in [cx.clip.opaque(), Clip::LIT] {
            if b.told.is_some() || !out.lines.is_empty() || b.doc(d).seen(i, cx.clip) {
                break;
            }
            cx.clip = clip;
            out = b.rewritten(d, i, Cx { depth, ..cx });
        }
        let now = match b.told {
            Some(t) => t,
            None if out.lines.is_empty() && !b.doc(d).seen(i, cx.clip) => return true,
            // No longer offered as something to operate: its words decide, with
            // its tooltip where a clickable box would be told by that.
            None => {
                let title = b.doc(d).label(i).filter(|t| has_words(t) && !out.says.worded());
                let says = title.map_or(out.says, |t| out.says.apart().then(spoken(t)));
                Told { text: says.digest(), named: false }
            }
        };
        if now.same(then) {
            return true;
        }
        if !b.deep {
            break;
        }
    }
    false
}

impl<'a> Build<'a> {
    /// The lines of element `i` alone, with what its handle is told by in `told`.
    fn rewritten(&mut self, d: usize, i: usize, cx: Cx) -> Sink {
        let mut out = Sink::default();
        (self.asked, self.told, self.deep) = (Some((d, i)), None, false);
        (self.cut, self.bytes, self.held) = (false, 0, 0);
        self.walk(d, i, Cx { held: true, ..cx }, &mut out);
        out.flush();
        out
    }

    fn new(src: &'a Sources<'a>) -> Build<'a> {
        Build {
            src,
            by_slot: src.docs.iter().enumerate().filter_map(|(i, (s, _))| Some(((*s)?, i))).collect(),
            counts: HashMap::new(),
            withheld: HashMap::new(),
            trees: HashMap::new(),
            ids: HashMap::new(),
            labels: HashMap::new(),
            moved: HashSet::new(),
            page: Page::default(),
            tables: 0,
            bytes: 0,
            held: 0,
            cut: false,
            last_text: String::new(),
            sections: Vec::new(),
            scope: None,
            trial: None,
            asked: None,
            told: None,
            deep: false,
        }
    }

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

    fn tree(&mut self, d: usize, i: usize) -> u32 {
        let doc = self.doc(d);
        self.trees.entry(d).or_insert_with(|| doc.trees())[i]
    }

    /// The element that `id` names for element `from`: the first in the same
    /// tree, as in a browser. In shadow trees that may be several, one in the
    /// other ([`Doc::trees`]), and then it is not known which.
    fn by_id(&mut self, d: usize, from: usize, id: &str) -> Option<usize> {
        let doc = self.doc(d);
        let tree = self.tree(d, from);
        let trees = &self.trees[&d];
        let ids = self.ids.entry(d).or_insert_with(|| {
            let mut m: HashMap<_, Vec<usize>> = HashMap::new();
            for (i, tree) in trees.iter().enumerate() {
                if let Some(id) = doc.attr(i, "id") {
                    m.entry((*tree, id)).or_default().push(i);
                }
            }
            m
        });
        let found = ids.get(&(tree, id))?;
        (found.len() == 1 || !doc.in_shadow(from)).then(|| found[0])
    }

    /// What the walk of the whole page would bring to node `i`: a part is read
    /// under the same rules. Without this, a paragraph in an editor would be
    /// plain text, and hidden text would be shown, once asked for alone.
    fn around(&mut self, d: usize, i: usize) -> Cx {
        let doc = self.doc(d);
        let mut cx = Cx::TOP;
        // A frame nobody can see shows nothing.
        let mut at = d;
        while let Some((od, o)) = self.embedded_by(at) {
            let owner = self.doc(od);
            cx.clip.transparent |= !owner.seen(o, owner.clip_around(o));
            at = od;
        }
        let mut path = vec![i];
        while let Some(p) = doc.parent(path[path.len() - 1]) {
            path.push(p);
        }
        for w in path.windows(2).rev() {
            let (child, k) = (w[0], w[1]);
            let name = doc.name(k);
            let ax = self.ax(d, k);
            let shut = name == "DETAILS" && doc.attr(k, "open").is_none() && doc.name(child) != "SUMMARY";
            let skipped = doc.style(k).is_some_and(|s| s.skipped);
            if let Some(h) = self.hush(d, k, cx) {
                cx.hush = h;
            }
            if self.native(d, k) {
                (cx.inside, cx.held) = (true, true);
            } else if self.roleless(d, k, cx, ax) {
                (cx.inside, cx.held) = (doc.editor(k), true);
                cx.items = false;
            } else if doc.clickable(k) && !cx.inside && matches!(name, "UL" | "OL" | "MENU" | "TABLE" | "TBODY") {
                cx.items = true;
            }
            cx.clip = doc.clip(k, cx.clip);
            cx.clip.transparent |= shut || skipped;
        }
        cx
    }

    /// The frame element that shows document `d`.
    fn embedded_by(&self, d: usize) -> Option<(usize, usize)> {
        let (idx, slot) = (self.src.idx?, self.src.docs[d].0?);
        let f = idx.frames.iter().find(|f| idx.nodes[f.root].backend.is_some_and(|b| slot_of(b) == slot))?;
        self.find(idx.nodes[f.owner].backend?).filter(|o| o.0 != d)
    }

    /// The accessibility node of an element that Chrome offers as one.
    fn known(&self, d: usize, i: usize) -> Option<&'a AxNode> {
        self.ax(d, i).map(|a| &self.src.idx.expect("has a node").nodes[a]).filter(|n| !n.ignored)
    }

    // ---- withheld values -------------------------------------------------------

    /// Does the element hold a value: a form field, a field of the page's own
    /// making, or an editor?
    fn field(&self, d: usize, i: usize) -> bool {
        let doc = self.doc(d);
        if self.secret_caption(d, i) {
            return true;
        }
        match doc.name(i) {
            "TEXTAREA" => true,
            // A list that stands open shows its choices, in every view. Which one
            // is chosen is a value all the same where values are withheld.
            "SELECT" => !self.open_list(d, i) || self.privacy(d, i) != Privacy::Open,
            "INPUT" => {
                let kind = input_kind(doc, i);
                !(PRESSED.contains(&kind.as_str()) || matches!(kind.as_str(), "checkbox" | "radio")) || self.value_role(d, i)
            }
            _ => doc.editor(i) || self.value_role(d, i),
        }
    }

    /// An `<input>` that is a button, with a caption that is a secret: a page may
    /// keep a code in one until it is pressed. It is masked, or its author says
    /// what it is. The words that make a text field protected (`sensitive_js!`) do
    /// not count: on a button they say what it does ("Reset password").
    fn secret_caption(&self, d: usize, i: usize) -> bool {
        let doc = self.doc(d);
        doc.name(i) == "INPUT"
            && PRESSED.contains(&input_kind(doc, i).as_str())
            && (doc.style(i).is_some_and(|s| s.masked)
                || doc
                    .attr(i, "autocomplete")
                    .is_some_and(|a| a.split_ascii_whitespace().any(|t| SECRET_TOKENS.iter().any(|s| s.eq_ignore_ascii_case(t)))))
    }

    /// A `<select>` that stands open on the page, and shows its choices. Told by what
    /// makes the browser draw it so. Its role may be its author's, and behind a
    /// dialog it has none. Its `size` decides, if it has one: a list of one line is
    /// closed also where several may be chosen.
    fn open_list(&self, d: usize, i: usize) -> bool {
        let doc = self.doc(d);
        // A number as HTML reads it: "3 rows" is 3.
        let size = doc.attr(i, "size").and_then(|n| {
            let n = n.trim_start_matches(|c: char| c.is_ascii_whitespace());
            let n = n.strip_prefix('+').unwrap_or(n);
            n[..n.find(|c: char| !c.is_ascii_digit()).unwrap_or(n.len())].parse::<u32>().ok().filter(|n| *n > 0)
        });
        doc.name(i) == "SELECT" && size.map_or(doc.attr(i, "multiple").is_some(), |n| n > 1)
    }

    /// The `<select>` that element `i` stands in. A page may put any element
    /// between a list and its choices.
    fn list_of(&self, d: usize, i: usize) -> Option<usize> {
        let doc = self.doc(d);
        let mut at = doc.parent(i);
        while let Some(k) = at.filter(|k| doc.name(*k) != "SELECT") {
            at = doc.parent(k);
        }
        at
    }

    /// A choice in a list that stands open.
    fn open_choice(&self, d: usize, i: usize) -> bool {
        self.doc(d).name(i) == "OPTION" && self.list_of(d, i).is_some_and(|l| self.open_list(d, l))
    }

    /// A field that draws what is typed in it, as it was typed. The browser's own
    /// account of its value may be another: it has the number 123456789 as
    /// 123456790, and "25 kg" in a field that its author calls a `spinbutton` as 25.
    fn draws_typed(&self, d: usize, i: usize) -> bool {
        match self.doc(d).name(i) {
            "TEXTAREA" => true,
            "INPUT" => {
                let kind = input_kind(self.doc(d), i);
                !PRESSED.contains(&kind.as_str()) && !NOT_TYPED.contains(&kind.as_str())
            }
            _ => false,
        }
    }

    /// What is withheld in element `i` if it is a field whose value is: see
    /// [`Hush`]. Form fields are not entered: what the browser draws in them is
    /// never read. A list that stands open is, for its choices.
    fn withholds(&self, d: usize, i: usize) -> Option<Hush> {
        if !self.field(d, i) || self.privacy(d, i) == Privacy::Open {
            return None;
        }
        let typed = self.doc(d).editor(i) || (form_field(self.doc(d).name(i)) && !self.open_list(d, i));
        Some(if typed { Hush::All } else { Hush::Words })
    }

    /// Is the element a field by its role?
    fn value_role(&self, d: usize, i: usize) -> bool {
        match self.known(d, i) {
            Some(n) => VALUE_ROLES.contains(&n.role.as_str()),
            None => field_role(self.doc(d), i).is_some(),
        }
    }

    /// The one withholding rule ([`view::shown_value`]) for an element of the
    /// snapshot. The search for protected fields covers the top document and
    /// cannot look into a closed shadow root; where it did not look, nothing
    /// says that a field is not protected.
    fn privacy(&self, d: usize, i: usize) -> Privacy {
        let doc = self.doc(d);
        let Some(k) = self.key(d, i) else { return Privacy::Unsearched };
        if self.src.marks.protected.contains(&k)
            || doc.attr(i, "type").is_some_and(|t| t.eq_ignore_ascii_case("password"))
            || self.secret_caption(d, i)
        {
            Privacy::Protected
        } else if self.src.docs[d].0 != Some(0) || self.src.marks.withhold_values || doc.in_closed_root(i) {
            Privacy::Unsearched
        } else {
            Privacy::Open
        }
    }

    /// What entering element `i` withholds from here on, if anything.
    fn hush(&self, d: usize, i: usize, cx: Cx) -> Option<Hush> {
        if cx.hush == Hush::All { None } else { self.withholds(d, i) }
    }

    /// Words drawn under node `root` without what stands in fields, for the name
    /// of element `but`.
    fn own_words(&mut self, d: usize, root: usize, but: usize) -> String {
        // All of it may be part of a field.
        if self.withheld(d).within[root] {
            return String::new();
        }
        self.gathered(d, root, MAX_NAME, |b, k| {
            let doc = b.doc(d);
            // Field `but` is the one that is named: its own text is no name either.
            if k == but && k != root || b.field(d, k) {
                return None;
            }
            // Pictures have words of their author's.
            Some(match doc.name(k) {
                "IMG" => doc.attr(k, "alt").map(Cow::from),
                "title" => doc.kids(k).next().map(|t| doc.source_text(t).into()),
                _ => doc.text(k),
            })
        })
    }

    /// The words under node `root`, as many as a name has, from at most `steps`
    /// nodes. `of` says what a node has itself, or `None` to leave it out with all
    /// that is in it.
    ///
    /// Pieces of one text stay together (`Order 1<!-- -->23` is "Order 123"), and
    /// a space stands around what is not in the line with it. In an `<option>`
    /// nothing is but text, whatever its author put there.
    fn gathered(&self, d: usize, root: usize, steps: usize, of: impl Fn(&Self, usize) -> Option<Option<Cow<'a, str>>>) -> String {
        let doc = self.doc(d);
        let (flat, laid) = (doc.name(root) == "OPTION", doc.has_box(root));
        // Each node, and whether it is left.
        let (mut out, mut stack, mut seen) = (String::new(), vec![(root, false)], 0);
        while let Some((k, left)) = stack.pop() {
            let apart = !flat && !self.in_line(d, k, laid);
            if left {
                out.push(' ');
                continue;
            }
            seen += 1;
            if out.len() > MAX_NAME || seen > steps {
                break;
            }
            let Some(own) = of(self, k) else {
                // Something stands there, if not for this text.
                out.extend((apart || self.field(d, k)).then_some(' '));
                continue;
            };
            if apart {
                out.push(' ');
                stack.push((k, true));
            }
            out.push_str(&head(&own.unwrap_or_default(), MAX_NAME));
            stack.extend(doc.kids(k).rev().map(|c| (c, false)));
        }
        squeeze(&out).trim().to_string()
    }

    /// Does node `k` stand in one line with the text around it, without a gap? In a
    /// part that is `laid` out, what has no box itself is not there. Elsewhere it
    /// goes by what the element is.
    fn in_line(&self, d: usize, k: usize, laid: bool) -> bool {
        const INLINE: [&str; 16] =
            ["SPAN", "B", "I", "U", "S", "EM", "STRONG", "SMALL", "MARK", "A", "FONT", "ABBR", "CODE", "LABEL", "SUB", "SUP"];
        let doc = self.doc(d);
        if doc.is_text(k) || doc.name(k).starts_with('#') {
            return true;
        }
        match doc.style(k) {
            Some(st) => matches!(st.display, "inline" | "contents") && !matches!(doc.name(k), "IMG" | "BR"),
            None => laid || INLINE.contains(&doc.name(k)),
        }
    }

    /// What names in document `d` must not repeat. Gathered from the page
    /// itself, whatever refers to it.
    fn withheld(&mut self, d: usize) -> &Withheld {
        if !self.withheld.contains_key(&d) {
            let doc = self.doc(d);
            let any = self.counts(d).private.first().is_some_and(|n| *n > 0);
            let mut w = Withheld { within: vec![false; doc.len()], ..Withheld::default() };
            if any {
                let mut hush = vec![Hush::No; doc.len()];
                // One at a time, and none beyond the limit: a stylesheet can write
                // one long text into thousands of elements.
                let mut bytes = 0;
                let (texts, many) = (&mut w.texts, &mut w.many);
                let mut keep = |t: &str| {
                    bytes += t.len();
                    *many |= bytes > MAX_WITHHELD_BYTES || texts.len() >= MAX_WITHHELD;
                    let t = if *many { String::new() } else { folded(t) };
                    if !t.is_empty() {
                        texts.insert(t);
                    }
                    !*many
                };
                let mut more = true;
                // Parents come before their children.
                for i in 0..doc.len() {
                    let around = doc.parent(i).map_or(Hush::No, |p| hush[p]);
                    let own = self.withholds(d, i);
                    hush[i] = if let Some(own) = own {
                        around.max(own)
                    } else if around == Hush::Words && self.native(d, i) {
                        // A button in a list to choose from is shown there.
                        Hush::No
                    } else {
                        around
                    };
                    w.within[i] = hush[i] != Hush::No;
                    w.grows |= own.is_some() && doc.style(i).is_some() && !self.open_list(d, i) && {
                        let kind = doc.attr(i, "type").unwrap_or("").to_ascii_lowercase();
                        doc.name(i) != "INPUT" || !matches!(kind.as_str(), "range" | "color")
                    };
                    if own.is_some() && more {
                        let said = ["value", "aria-valuetext", "aria-valuenow"].iter().filter_map(|a| doc.attr(i, a));
                        let known = self.known(d, i).map(|n| n.value.as_str());
                        more = std::iter::once(doc.typed(i)).chain(said).chain(known).all(&mut keep);
                    }
                    if w.within[i] && more && (doc.is_text(i) || doc.is_pseudo(i)) {
                        more = keep(doc.source_text(i)) && doc.text(i).is_none_or(|t| keep(&t));
                    }
                }
            }
            self.withheld.insert(d, w);
        }
        &self.withheld[&d]
    }

    /// The elements beside `i` itself that its name may have been made from, in
    /// the order in which they count (accname-1.2): those it refers to (and how
    /// many they are), then its labels or its caption. Also whether it refers to
    /// more than are looked at.
    fn named_by(&mut self, d: usize, i: usize) -> (Vec<usize>, usize, bool) {
        let doc = self.doc(d);
        // Chrome reads the misspelt attribute too.
        let ids = ["aria-labelledby", "aria-labeledby"].iter().filter_map(|a| doc.attr(i, a)).flat_map(str::split_ascii_whitespace);
        let ids: Vec<&str> = ids.take(MAX_LABELS + 1).collect();
        let mut from: Vec<usize> = ids.iter().take(MAX_LABELS).filter_map(|id| self.by_id(d, i, id)).collect();
        let named = from.len();
        from.extend(self.labels(d, i));
        if matches!(doc.name(i), "FIELDSET" | "TABLE" | "FIGURE") {
            from.extend(self.inside(d, i, |b, k| matches!(b.doc(d).name(k), "LEGEND" | "CAPTION" | "FIGCAPTION")));
        }
        (from, named, ids.len() > MAX_LABELS)
    }

    /// The accessible name of an element, as far as it may be written. Browsers
    /// make names from content, labels and elements referred to, and what stands
    /// in a field there becomes part of the name ("Send 250 to").
    ///
    /// The browser's name is used only if two tests pass: nothing it may have
    /// been made from holds a withheld value, and no withheld text of the
    /// document is in it. The first needs to know every way a name can be made,
    /// and has missed some. The second does not. Otherwise the name is made
    /// again from what the page shows.
    fn name(&mut self, d: usize, i: usize) -> String {
        let Some(n) = self.known(d, i).filter(|n| !n.name.is_empty()) else { return String::new() };
        let doc = self.doc(d);
        if self.counts(d).private[0] == 0 {
            return n.name.clone();
        }
        if n.role == "option" || doc.name(i) == "OPTION" {
            return self.choice(d, i, &n.name);
        }
        let (mut from, named, too_many) = self.named_by(d, i);
        let own = self.field(d, i) && self.privacy(d, i) != Privacy::Open;
        if !self.field(d, i) {
            from.push(i);
        }
        let tainted = too_many
            || from.iter().any(|&l| {
                // Field `i` itself may stand in its label.
                let but = u32::from(own && l != i && self.within(d, i, l));
                self.counts(d).private[l] > but || (l != i && self.withheld(d).within[l])
            })
            || self.withheld(d).in_name(&n.name);
        if !tainted {
            return n.name.clone();
        }
        let attr = |a: &str| doc.attr(i, a).unwrap_or("").trim().to_string();
        let title = attr("title");
        if !title.is_empty() && title == n.name {
            return title;
        }
        let words: Vec<String> = from[..named].iter().map(|l| self.own_words(d, *l, i)).collect();
        let mut name = words.join(" ").trim().to_string();
        if name.is_empty() {
            name = attr("aria-label");
        }
        for l in &from[named..] {
            if name.is_empty() {
                name = self.own_words(d, *l, i);
            }
        }
        if name.is_empty() { title } else { name }
    }

    /// The name as a mark has it: the index cuts a long one without a word.
    fn name_said(&mut self, d: usize, i: usize) -> String {
        let mut name = self.name(d, i);
        if name.len() + 4 > MAX_NAME {
            name.push('…');
        }
        name
    }

    /// Is node `i` strictly inside node `of`?
    fn within(&self, d: usize, i: usize, of: usize) -> bool {
        let mut at = self.doc(d).parent(i);
        while let Some(k) = at {
            if k == of {
                return true;
            }
            at = self.doc(d).parent(k);
        }
        false
    }

    /// The `<label>` elements of a field.
    fn labels(&mut self, d: usize, i: usize) -> Vec<usize> {
        let doc = self.doc(d);
        let tree = self.tree(d, i);
        let trees = &self.trees[&d];
        let mut out = Vec::new();
        let mut at = doc.parent(i);
        while let Some(k) = at {
            if doc.name(k) == "LABEL" {
                out.push(k);
            }
            at = doc.parent(k);
        }
        if let Some(id) = doc.attr(i, "id") {
            let by_field = self.labels.entry(d).or_insert_with(|| {
                let mut m: HashMap<(u32, &str), Vec<usize>> = HashMap::new();
                for k in (0..doc.len()).filter(|k| doc.name(*k) == "LABEL") {
                    if let Some(f) = doc.attr(k, "for") {
                        m.entry((trees[k], f)).or_default().push(k);
                    }
                }
                m
            });
            out.extend(by_field.get(&(tree, id)).into_iter().flatten());
        }
        out
    }

    /// Operable by what it is, without looking at listeners.
    fn native(&self, d: usize, i: usize) -> bool {
        let doc = self.doc(d);
        let by_tag = match doc.name(i) {
            "BUTTON" | "SELECT" | "TEXTAREA" | "SUMMARY" => true,
            "INPUT" => doc.has_box(i),
            "A" | "AREA" => doc.attr(i, "href").is_some(),
            "OPTION" => self.open_choice(d, i),
            _ => false,
        };
        by_tag
            || match self.known(d, i) {
                Some(n) => INTERACTIVE.contains(&n.role.as_str()) || PICKERS.iter().any(|p| p.0 == n.role),
                None => field_role(doc, i).is_some(),
            }
    }

    fn is_row(&self, d: usize, i: usize) -> bool {
        let doc = self.doc(d);
        doc.style(i).is_some_and(|s| s.display == "table-row") || doc.attr(i, "role") == Some("row")
    }

    /// What is inside each node of a document.
    fn counts(&mut self, d: usize) -> &Inside {
        if !self.counts.contains_key(&d) {
            let doc = self.doc(d);
            let none = || vec![0u32; doc.len()];
            let mut n = Inside { ops: none(), rows: none(), private: none() };
            // Children come after their parents.
            for i in (1..doc.len()).rev() {
                if let Some(p) = doc.parent(i) {
                    n.ops[p] += n.ops[i] + u32::from(self.native(d, i));
                    n.rows[p] += n.rows[i] + u32::from(self.is_row(d, i));
                    n.private[p] += n.private[i] + u32::from(self.field(d, i) && self.privacy(d, i) != Privacy::Open);
                }
            }
            self.counts.insert(d, n);
        }
        &self.counts[&d]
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
        // At worst a line of its own, in a list with as much room again.
        self.held += bytes + 2 * size_of::<Line>() + size_of::<Seg>() + 2 * HEAP;
        self.cut |= self.bytes > MAX_PAGE_BYTES || self.held > MAX_PAGE_HELD;
    }

    fn mark(&mut self, body: String) -> Seg {
        self.spend(64 + body.len());
        Seg::Mark(body)
    }

    fn ctx(&self, a: usize) -> u64 {
        self.src.idx.map_or(0, |idx| idx.context_in(a, |i| self.sections[i]))
    }

    /// Page text, as much of it as the page may still hold.
    fn text(&mut self, raw: &str, at: Option<Rect>, out: &mut Sink) {
        let mut end = raw.len().min(MAX_PAGE_BYTES.saturating_sub(self.bytes));
        self.cut |= end < raw.len();
        while !raw.is_char_boundary(end) {
            end -= 1;
        }
        let raw = &raw[..end];
        out.text(raw, at);
        if !raw.trim().is_empty() {
            self.spend(raw.len());
        }
        if has_words(raw) {
            self.last_text = head(squeeze(raw).trim(), MAX_HINT);
        }
    }

    fn walk(&mut self, d: usize, i: usize, cx: Cx, out: &mut Sink) {
        if self.trial.is_some() {
            // Labels may be nested, each around the same hundred thousand nodes.
            self.bytes += 1;
            self.cut |= self.bytes > MAX_PAGE_BYTES;
        }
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
                out.space();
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
                let mut h = self.seg(d, i, format!("part further down: scroll to it for {why}"), None);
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
        let node = self.known(d, i);
        let role = node.map_or("", |n| n.role.as_str());
        // Decided before anything in the element is read.
        let hush = self.hush(d, i, cx);
        if let Some(h) = hush {
            inner.hush = h;
        }

        if block && !cx.row {
            out.flush();
        } else if block || display.starts_with("inline-") {
            out.space();
        }
        if cx.hush != Hush::All
            && let Some(h) = self.scroller(d, i, role, cx)
        {
            if !cx.row {
                out.flush();
            }
            out.put(h);
            if !cx.row {
                out.flush();
            }
        }
        // Chrome draws a summary of its own ("Details") where there is none.
        if name == "DETAILS" && cx.hush != Hush::All && doc.seen(i, cx.clip) && !doc.kids(i).any(|k| doc.name(k) == "SUMMARY") {
            self.built_in(d, i, 1, out);
            out.flush();
        }
        let drop_down = INTERACTIVE.contains(&role) && cx.hush == Hush::Words;
        match name {
            // What is typed is no part of a label.
            _ if self.trial.is_some() && (self.field(d, i) || form_field(name)) => out.space(),
            _ if self.trial == Some(Trial::NoControls) && self.native(d, i) => out.space(),
            _ if self.trial.is_some() && self.native(d, i) => self.walk_kids(d, i, inner, out),
            // A form field in a field, a choice in a list.
            _ if cx.hush == Hush::All || (cx.hush == Hush::Words && hush.is_none()) => {
                if self.native(d, i) && (form_field(name) || drop_down || name == "OPTION") {
                    self.control(d, i, cx, inner, block, out);
                } else if name == "OPTGROUP" {
                    self.group(d, i, cx, inner, out);
                } else {
                    self.walk_kids(d, i, inner, out);
                }
            }
            // An editor by its content, whatever else it is: as a button or a
            // heading its text would be written as a name or as page text.
            _ if hush == Some(Hush::All) && doc.editor(i) && !self.value_role(d, i) => self.withheld_editor(d, i, cx, inner, out),
            "IFRAME" | "FRAME" => self.frame(d, i, cx, out),
            "CANVAS" => {
                // Small ones are decoration.
                if doc.seen(i, cx.clip) && doc.rect(i).is_some_and(|r| r.w >= 40.0 && r.h >= 40.0) {
                    out.put(self.mark("canvas: a drawing, not text".into()));
                }
            }
            "VIDEO" | "AUDIO" => self.media(d, i, cx, out),
            "OPTGROUP" => self.group(d, i, cx, inner, out),
            "DETAILS" if doc.attr(i, "open").is_none() => {
                // Closed: only its summary shows.
                if let Some(s) = doc.kids(i).find(|k| doc.name(*k) == "SUMMARY") {
                    self.walk(d, s, inner, out);
                }
            }
            _ if self.native(d, i) => self.control(d, i, cx, inner, block, out),
            _ if self.trial.is_none() && self.roleless(d, i, cx, ax) => self.clickable(d, i, inner, block, out),
            _ if matches!(role, "dialog" | "alertdialog") => {
                let n = node.expect("has a role");
                out.flush();
                let name = self.name_said(d, i);
                let title = if name.is_empty() { String::new() } else { format!(" {}", quoted(&name)) };
                let over = if n.flag("modal") { " over the page" } else { "" };
                let mut s = self.sub(d, i, inner);
                if !s.lines.is_empty() {
                    out.mark(self.mark(format!("dialog{title}{over}")), spoken(&name));
                    s.put(Seg::Mark("end of dialog".into()));
                }
                out.append(s, None);
            }
            "H1" | "H2" | "H3" | "H4" | "H5" | "H6" => self.heading(d, i, name.as_bytes()[1] - b'0', inner, out),
            _ if role == "heading" => {
                let level = node.and_then(|n| n.prop("level")).and_then(serde_json::Value::as_u64).unwrap_or(2);
                self.heading(d, i, level.clamp(1, 6) as u8, inner, out);
            }
            _ if self.is_row(d, i) && self.counts(d).rows[i] == 0 => self.row(d, i, None, inner, out),
            "LABEL" => {
                inner.mute = cx.mute || (!cx.held && self.trial.is_none() && self.repeats_label(d, i, cx, inner));
                self.walk_kids(d, i, inner, out);
            }
            _ if matches!(role, "alert" | "status") && !cx.row => {
                let s = self.sub(d, i, inner);
                let what = Seg::Mark(role.to_string());
                if block {
                    out.append(s, Some((what, Words::NONE)));
                } else {
                    if !s.lines.is_empty() {
                        out.put(what);
                    }
                    out.join(s);
                }
            }
            _ if matches!(role, "progressbar" | "meter") => {
                let n = node.expect("has a role");
                if doc.seen(i, cx.clip) {
                    let value = if n.value.is_empty() { String::new() } else { format!(" = {}", quoted(&n.value)) };
                    let says = self.name_said(d, i);
                    let name = if says.is_empty() { String::new() } else { format!(" {}", quoted(&says)) };
                    out.mark(self.mark(format!("{role}{name}{value}")), spoken(&says));
                }
                self.walk_kids(d, i, inner, out);
            }
            _ => {
                if matches!(role, "image" | "img") && doc.seen(i, cx.clip) {
                    let name = self.name_said(d, i);
                    if name.is_empty() || cx.mute {
                    } else if self.trial.is_some() {
                        out.space();
                        self.text(&name, None, out);
                        out.space();
                    } else {
                        let says = spoken(&name);
                        self.spend(74 + name.len());
                        out.mark(Seg::Image(name), says);
                    }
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
            out.space();
        }
    }

    /// Choices under a label of their own, which Chrome draws and the document's
    /// text does not have. The author's words, like the choices: said also where
    /// the chosen one is withheld.
    fn group(&mut self, d: usize, i: usize, cx: Cx, inner: Cx, out: &mut Sink) {
        let doc = self.doc(d);
        if doc.seen(i, cx.clip) && !self.closed_group(d, i) {
            self.text(doc.attr(i, "label").unwrap_or(""), None, out);
            out.flush();
        }
        self.walk_kids(d, i, inner, out);
    }

    /// A text run, or an element the stylesheet generated.
    fn words(&mut self, d: usize, i: usize, cx: Cx, out: &mut Sink) {
        let doc = self.doc(d);
        let Some(t) = doc.text(i) else { return };
        if t.is_empty() || cx.hush != Hush::No {
            return;
        }
        // The triangle beside a summary: its mark says "collapsed".
        if doc.stock_marker(i, &t) && doc.parent(i).is_some_and(|p| doc.name(p) == "SUMMARY") {
            return;
        }
        if !doc.seen(i, cx.clip) {
            self.page.undrawn += usize::from(!cx.mute && says(&t));
            return;
        }
        let breaks = doc.is_pseudo(i) && !cx.row && doc.style(i).is_some_and(|s| !s.display.starts_with("inline"));
        if cx.mute {
            return;
        }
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
            self.text(&t, doc.rect(i), out);
        }
        if breaks {
            out.flush();
        }
    }

    /// Everything under a node nested too deeply to follow: its text, in
    /// order, and a mark saying that its controls are not listed.
    fn deep(&mut self, d: usize, i: usize, cx: Cx, out: &mut Sink) {
        if cx.hush != Hush::No {
            return;
        }
        let doc = self.doc(d);
        self.deep = true;
        let mut stack = vec![(i, cx.clip)];
        let mut any = false;
        while let Some((k, clip)) = stack.pop() {
            if self.cut {
                break;
            }
            if let Some(t) = doc.text(k).filter(|t| !t.is_empty()) {
                any |= says(&t);
                if doc.seen(k, clip) {
                    if !cx.mute {
                        self.text(&t, doc.rect(k), out);
                    }
                } else if !cx.mute {
                    self.page.undrawn += usize::from(says(&t));
                }
            }
            any |= self.native(d, k);
            // What is typed into a field is its value, and no value is shown
            // here, where nothing says whose it is.
            if form_field(doc.name(k)) || self.field(d, k) || doc.style(k).is_some_and(|s| s.skipped) {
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
        let sub = self.sub(d, i, cx);
        if cx.row || sub.lines.is_empty() {
            return out.join(sub);
        }
        out.flush();
        out.join(sub);
        out.flush_as(Kind::Heading(level), None);
    }

    /// A table row: its cells on one line, after its own mark if it has one.
    /// Rows that hold other rows (tables used for page layout) are read like any
    /// block.
    fn row(&mut self, d: usize, i: usize, own: Option<String>, cx: Cx, out: &mut Sink) {
        let doc = self.doc(d);
        let mut cells = Vec::new();
        let mut stack: Vec<(usize, u16)> = doc.kids(i).rev().map(|k| (k, cx.depth)).collect();
        while let Some((k, depth)) = stack.pop() {
            if doc.is_text(k) && doc.text(k).is_none_or(|t| t.trim().is_empty()) {
                continue;
            }
            // A wrapper without a box: its children are the cells. Only one that
            // is nothing else: a field, a control or a frame has rules of its
            // own, which `walk` applies.
            if !doc.has_box(k) && !doc.is_text(k) && self.mere_wrapper(d, k) {
                stack.extend(doc.kids(k).rev().map(|k| (k, depth + 1)));
                continue;
            }
            let mut s = Sink::default();
            self.walk(d, k, Cx { row: true, items: false, depth, ..cx }, &mut s);
            s.flush();
            cells.push(s);
        }
        if cells.iter().all(|c| c.lines.is_empty()) {
            return;
        }
        // Lines beyond one for each cell.
        let long = cells.iter().map(|c| c.lines.len().saturating_sub(1)).sum::<usize>() > MAX_ROW_LINES;
        // Words do not move from one cell to the next unnoticed, where the line
        // shows the cells.
        let says = cells.iter().enumerate().fold(Words::NONE, |w, (k, c)| {
            let bar = if k > 0 && !long { BAR } else { Words::SPACE };
            w.then(bar.apart()).then(c.says)
        });
        let handle = own.map(|body| self.seg(d, i, body, Some(Told { text: says.digest(), named: false })));
        if long {
            let mut lines: Vec<Line> = cells.into_iter().flat_map(|c| c.lines).collect();
            for (k, l) in lines.iter_mut().enumerate() {
                l.row = Some(Row { table: cx.table, starts: k == 0 });
            }
            out.append(Sink { lines, says, ..Sink::default() }, handle.map(|h| (h, Words::NONE)));
            return;
        }
        let mut segs: Vec<Seg> = handle.into_iter().collect();
        for (k, c) in cells.into_iter().enumerate() {
            if k > 0 {
                segs.push(Seg::Bar);
            }
            segs.extend(c.joined());
        }
        let line = Sink { segs, says, ..Sink::default() };
        if cx.row {
            return out.join(line);
        }
        out.flush();
        out.join(line);
        out.flush_as(Kind::Plain, Some(Row { table: cx.table, starts: true }));
    }

    /// Does the element only hold others?
    fn mere_wrapper(&self, d: usize, i: usize) -> bool {
        let doc = self.doc(d);
        !self.field(d, i)
            && !self.native(d, i)
            && !doc.clickable(i)
            && self.known(d, i).is_none_or(|n| matches!(n.role.as_str(), "" | "generic" | "none" | "presentation"))
            && !matches!(doc.name(i), "LABEL" | "DETAILS" | "IFRAME" | "FRAME" | "SCRIPT" | "STYLE" | "TEMPLATE" | "NOSCRIPT")
    }

    /// The field a label names, if the label's words are the field's name, so
    /// that showing both would say the same twice.
    fn repeats_label(&mut self, d: usize, i: usize, cx: Cx, inner: Cx) -> bool {
        let Some(c) = self.labelled(d, i) else { return false };
        if !self.will_show(d, c, (cx.depth + self.depth(d, c)).saturating_sub(self.depth(d, i))) {
            return false;
        }
        let name = self.name(d, c);
        if name.is_empty() || name.len() >= MAX_NAME {
            return false;
        }
        // Several labels make one name. Each is left out only if all of them
        // together are that name.
        let given = self.known(d, c).is_none_or(|n| n.name_from != NameFrom::Label);
        let labels = if given { vec![i] } else { self.labels(d, c) };
        if labels.len() > MAX_LABELS {
            return false;
        }
        // The browser puts the words of a link or button in the label into the
        // name, an author may not.
        [Trial::Whole, Trial::NoControls].into_iter().any(|t| {
            let texts: Option<Vec<String>> = labels
                .iter()
                .map(|&l| {
                    let inner = if l == i { inner } else { self.entered(d, l) };
                    self.label_text(d, l, inner, t)
                })
                .collect();
            texts.is_some_and(|t| says(&t.join(" ")) && same_words(&name, &t.join(" "), given))
        })
    }

    /// What [`Build::walk`] carries into node `i`, wherever the reading began.
    fn entered(&mut self, d: usize, i: usize) -> Cx {
        let cx = self.around(d, i);
        Cx { clip: self.doc(d).clip(i, cx.clip), depth: self.depth_read(d, i).saturating_add(1), ..cx }
    }

    /// The words of a label as its line would have them, `None` when they are
    /// too many to be a name. Read by the code that writes the line, so that no
    /// space or sign is missed between what is compared and what is shown, and
    /// without a trace: everything a reading counts is put back.
    fn label_text(&mut self, d: usize, i: usize, inner: Cx, trial: Trial) -> Option<String> {
        let hint = std::mem::take(&mut self.last_text);
        let was = (self.bytes, self.held, self.tables, self.deep, self.page.undrawn, self.page.unmatched);
        self.trial = Some(trial);
        self.bytes = self.bytes.max(MAX_PAGE_BYTES - 4 * MAX_NAME);
        let sub = self.sub(d, i, Cx { mute: false, ..inner });
        let all = !std::mem::take(&mut self.cut);
        self.trial = None;
        self.last_text = hint;
        (self.bytes, self.held, self.tables, self.deep, self.page.undrawn, self.page.unmatched) = was;
        all.then(|| sub.lines.iter().map(Line::text).collect::<Vec<_>>().join(" "))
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

    /// The depth at which a reading of the whole page comes to node `i`.
    fn depth_read(&self, d: usize, i: usize) -> u16 {
        let (mut n, mut at) = (self.depth(d, i), d);
        while let Some((od, o)) = self.embedded_by(at) {
            n = n.saturating_add(self.depth(od, o)).saturating_add(1);
            at = od;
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
        let known = self.known(d, i).is_some();
        let kind = doc.attr(i, "type").unwrap_or("").to_ascii_lowercase();
        known
            && match doc.name(i) {
                "INPUT" => matches!(kind.as_str(), "checkbox" | "radio" | "file") || doc.reachable(i, clip),
                "SELECT" | "TEXTAREA" => doc.reachable(i, clip),
                // A part of a picture has no box of its own.
                "AREA" => true,
                _ => false,
            }
    }

    /// The field a `<label>` belongs to, when it is drawn.
    fn labelled(&mut self, d: usize, i: usize) -> Option<usize> {
        let doc = self.doc(d);
        let c = match doc.attr(i, "for") {
            Some(id) if !id.is_empty() => self.by_id(d, i, id)?,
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

    /// Does the page keep the element from screen readers? The browser leaves
    /// some of these out of its tree for good, so reading again finds no more.
    fn kept_out(&self, d: usize, i: usize) -> bool {
        let doc = self.doc(d);
        let mut at = Some(i);
        while let Some(k) = at {
            if doc.attr(k, "aria-hidden").is_some_and(|v| v.trim().eq_ignore_ascii_case("true")) || doc.attr(k, "inert").is_some() {
                return true;
            }
            at = doc.parent(k);
        }
        false
    }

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
    /// `told`: what the line tells it by beside its role and name, unless the
    /// line is not the element's own.
    fn seg(&mut self, d: usize, i: usize, body: String, told: Option<Told>) -> Seg {
        let partly = self.cut;
        self.spend(64 + body.len());
        if self.asked == Some((d, i)) && self.trial.is_none() {
            self.told = self.told.or(told);
        }
        let Some(idx) = self.src.idx else { return Seg::Mark(body) };
        // Behind a modal dialog nothing can be operated, and Chrome keeps the
        // element's role and name to itself or leaves it out.
        if self.behind(d) && self.ax(d, i).is_none_or(|a| idx.nodes[a].ignored) {
            return Seg::Mark(body);
        }
        let (Some(k), Some(a)) = (self.key(d, i), self.ax(d, i)) else {
            self.page.unmatched += usize::from(!self.lazy(d, i) && !self.kept_out(d, i));
            return Seg::Mark(body);
        };
        let n = &idx.nodes[a];
        // Only part of it was read: no handle could tell whether the rest is
        // still the same.
        if partly && told.is_some_and(|t| !t.named) {
            return Seg::Mark(body);
        }
        let said = Some(self.name(d, i)).filter(|s| *s != n.name);
        self.held += size_of::<Handle>() + 3 * HEAP + n.role.len() + n.name.len() + said.as_ref().map_or(0, String::len);
        Seg::Handle(Box::new(Handle {
            key: k,
            role: n.role.clone(),
            name: n.name.clone(),
            said,
            ctx: self.ctx(a),
            root: idx.subtree.as_ref().map(|s| s.backend),
            text: told,
            to: leads_to(n),
            scrolls: false,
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
        if tag == "OPTION" && self.closed_group(d, i) {
            return;
        }
        if let (Some(idx), Some(a)) = (idx, ax)
            && idx.nodes[a].role == "option"
            && !self.open_choice(d, i)
            && view::closed_list(idx, a).is_some()
        {
            return;
        }
        let kind = doc.attr(i, "type").unwrap_or("").to_ascii_lowercase();
        let role = match node.filter(|n| !n.ignored && n.role != "generic") {
            Some(n) => PICKERS.iter().find(|p| p.0 == n.role).map_or(n.role.as_str(), |p| p.1),
            None => match (tag, kind.as_str()) {
                ("A" | "AREA", _) => "link",
                ("SELECT", _) if self.open_list(d, i) => "listbox",
                ("SELECT", _) => "combobox",
                ("OPTION", _) => "option",
                ("TEXTAREA", _) => "textbox",
                ("INPUT", "checkbox") => "checkbox",
                ("INPUT", "radio") => "radio",
                ("INPUT", "range") => "slider",
                ("INPUT", "button" | "submit" | "reset" | "image" | "file") | ("BUTTON" | "SUMMARY", _) => "button",
                ("INPUT", _) => "textbox",
                _ => field_role(doc, i).unwrap_or("clickable"),
            },
        };
        // What can be filled in stays a field whatever role its author gave it: what
        // is typed in it is drawn. An `<input>` that is a button is none, and its
        // caption is what it says, unless its role is that of a field.
        let button = tag == "INPUT" && PRESSED.contains(&kind.as_str());
        let tick = tag == "INPUT" && matches!(kind.as_str(), "checkbox" | "radio");
        //
        // One with the role of a field is a field: a picker shows what is chosen in
        // it, as a closed list does, and stays the same picker when that changes.
        let field = match tag {
            "TEXTAREA" => true,
            "SELECT" => !self.open_list(d, i),
            _ => (tag == "INPUT" && !button) || matches!(role, "textbox" | "searchbox" | "combobox" | "spinbutton" | "slider"),
        };
        let native = matches!(tag, "INPUT" | "TEXTAREA") || (tag == "SELECT" && field);
        let private = self.field(d, i) && self.privacy(d, i) != Privacy::Open;
        // What stands before it, not in it.
        let hint = self.last_text.clone();
        let sub = if native { Sink::default() } else { self.sub(d, i, Cx { inside: true, mute: false, held: true, row: false, ..inner }) };
        debug_assert_reads(&sub);
        let drawn = doc.seen(i, cx.clip) || !sub.lines.is_empty() || (private && self.shows(d, i, inner.clip));
        if !drawn && !self.usable_unseen(d, i, cx.clip) {
            self.page.undrawn += usize::from(known);
            return;
        }
        // Only as much as decides whether it is the name: controls may be
        // nested, each around the same long text.
        let some = |of: fn(&Line) -> String| {
            let mut out = String::new();
            for l in &sub.lines {
                if out.len() >= MAX_NAME {
                    break;
                }
                out.push_str(&of(l));
                out.push(' ');
            }
            out
        };
        let mut text = some(Line::text);
        // What the browser writes into an element by itself.
        // Short enough for a mark: nothing follows that could have the rest.
        let most = MAX_NAME - 8;
        match (tag, kind.as_str()) {
            ("OPTION", _) if sub.lines.is_empty() => text = head(&self.option_text(d, i), most),
            ("INPUT", _) => text = head(&self.caption(d, i), most),
            _ => {}
        }
        let text = text.trim();
        let ax_name = self.name_said(d, i);
        let ax_name = ax_name.as_str();
        let given = node.is_none_or(|n| n.name_from != NameFrom::Content);
        let line = if let [l] = &sub.lines[..] { Some(l) } else { None };
        // A picture in it is drawn too, and its name is a part of the browser's.
        let all = some(Line::words);
        let all = if sub.lines.is_empty() { text } else { all.trim() };
        let same = same_words(ax_name, all, given);
        // A field of the page's own making can hold more than its value: an
        // open list with its choices, a button that clears it, links in an
        // editor.
        let holds = sub.lines.len() > 1
            || text.len() >= MAX_NAME
            || line.is_some_and(Line::has_marks)
            || (line.is_some_and(Line::has_picture) && !same);
        // A name that was cut may say less than the content, which then follows.
        // Only if there is some: a caption or the text of a choice is in the mark.
        let area = holds || (!field && ax_name.len() >= MAX_NAME && !sub.lines.is_empty());

        let mut body = role.to_string();
        // What the line says of it beside its name, in its mark and after it, and,
        // for the lines of what stands around it, all that its mark says.
        let (mut shown, mut own) = (Words::NONE, Words::NONE);
        let (fname, ftext) = (folded(ax_name), folded(text));
        let mut named = true;
        // A name that the browser made of the text says it. Any other may stay
        // when the text goes, or when a button that had none gets one.
        let from_text = same && !fname.is_empty() && !area && !given;
        if area && !field {
            // Its content follows, so nothing drawn is lost. Say the name only if
            // that is something else.
            let fall = folded(all);
            let said = !ftext.is_empty() && (same || (!given && (fall.contains(&fname) || fname.contains(&fall))));
            if !fname.is_empty() && (given || ax_name.len() < MAX_NAME) && !said {
                body.push_str(&format!(" {}", quoted(ax_name)));
                own = spoken(ax_name);
            }
            shown = sub.says;
        } else if field {
            let name = if ax_name.is_empty() { doc.attr(i, "aria-label").unwrap_or("") } else { ax_name };
            named = !name.is_empty();
            if named {
                body.push_str(&format!(" {}", quoted(name)));
                own = spoken(name);
            }
        } else if !fname.is_empty() {
            body.push_str(&format!(" {}", quoted(ax_name)));
            own = spoken(ax_name);
            if says(text) && !same {
                body.push_str(&format!(" shows {}", quoted(text)));
                shown = spoken(text);
                own = own.apart().then(shown);
            }
        } else if !ftext.is_empty() {
            // The browser has no name for it (its text may be `aria-hidden`).
            body.push_str(&format!(" {}", quoted(text)));
            shown = spoken(text);
            own = shown;
        } else {
            let dom = if private { doc.attr(i, "aria-label").or(doc.attr(i, "title")) } else { doc.label(i) };
            match dom.or((kind == "submit").then_some("Submit")).filter(|_| !known) {
                Some(n) => {
                    body.push_str(&format!(" {}", quoted(n)));
                    shown = spoken(n);
                    own = shown;
                }
                None => named = false,
            }
        }
        if !named && !area {
            body.push_str(" without a name");
            if !hint.is_empty() {
                // A guess, and called one.
                body.push_str(&format!(", perhaps for {}", quoted(&hint)));
            }
        }
        // The browser writes the name of a chosen file beside its button. The
        // snapshot has it with an invented folder before it.
        if kind == "file" && tag == "INPUT" {
            let chosen = doc.typed(i).rsplit(['\\', '/']).next().unwrap_or("");
            if says(chosen) && self.privacy(d, i) == Privacy::Open {
                body.push_str(&format!(" = {}", quoted(&head(chosen, MAX_VALUE))));
                if doc.attr(i, "multiple").is_some() {
                    // The page shows how many, which nothing here knows.
                    body.push_str(", the first file");
                }
            } else if says(chosen) {
                body.push_str(" value withheld");
            }
        }
        if field && !tick {
            self.value(d, i, text, holds, &mut body);
        } else if button && self.secret_caption(d, i) {
            body.push_str(" protected");
        }
        // Its choices follow, without saying which is chosen.
        if private && !field && (tag == "SELECT" || role == "listbox") && self.inside(d, i, |b, k| b.doc(d).selected(k)).is_some() {
            body.push_str(" value withheld");
        }
        if let Some(a) = ax.filter(|_| known) {
            // Which choice is chosen is the value of the list around it.
            self.states(a, role, cx.hush == Hush::No, &mut body);
            let n = &idx.expect("has a node").nodes[a];
            if role == "link"
                && let Some(u) = n.prop("url").and_then(|v| v.as_str())
                && let Some(at) = address(u, doc.url)
            {
                body.push_str(&format!(" {at}"));
                // A card with this link in it says so too. Without what follows the
                // path, as for the link itself ([`leads_to`]).
                own = own.apart().then(Words::of(redact_url(u).split(['?', '#']).next().unwrap_or("")));
            }
        } else if doc.checked(i) {
            body.push_str(" checked");
        } else if tag == "OPTION" && doc.selected(i) && cx.hush == Hush::No {
            body.push_str(" selected");
        }
        if !drawn && tag != "AREA" {
            body.push_str(" not drawn");
        }
        // Beside a name with words, a sign alone is a state: a tick that comes and
        // goes makes no other control. Of a field, its value is no part of what it is.
        let told = match spoken(ax_name) {
            _ if field => Words::NONE,
            name if name.worded() && !shown.worded() => name,
            name if !shown.worded() => name.apart().then(shown),
            _ => shown,
        };
        let h = self.seg(d, i, body, Some(Told { text: told.digest(), named: field || from_text }));
        let mut sub = sub;
        if field {
            // What is typed changes, and the element around stays what it is.
            sub.says = Words::NONE;
        }
        self.place((h, own), sub, area, block, inner, out);
    }

    /// Put a mark before the content it covers.
    fn place(&mut self, (h, own): (Seg, Words), sub: Sink, area: bool, block: bool, cx: Cx, out: &mut Sink) {
        if !area || sub.lines.is_empty() {
            out.mark(h, own);
        } else if cx.row || (sub.lines.len() == 1 && !block && sub.lines[0].kind == Kind::Plain) {
            out.mark(h, own);
            out.join(sub);
        } else {
            out.append(sub, Some((h, own)));
        }
    }

    /// Is anything drawn inside an element that has no box of its own?
    fn shows(&self, d: usize, i: usize, clip: Clip) -> bool {
        let doc = self.doc(d);
        let mut stack = vec![(i, clip)];
        while let Some((k, clip)) = stack.pop() {
            let inner = if k == i { clip } else { doc.clip(k, clip) };
            for c in doc.kids(k) {
                if doc.seen(c, inner) {
                    return true;
                }
                stack.push((c, inner));
            }
        }
        false
    }

    /// Is the group of choices in a list that is closed? They are named on it.
    fn closed_group(&self, d: usize, i: usize) -> bool {
        self.list_of(d, i).is_some_and(|l| !self.open_list(d, l))
    }

    /// Is there text in an element, drawn or not?
    fn has_text(&self, d: usize, i: usize) -> bool {
        self.inside(d, i, |b, k| b.doc(d).text(k).is_some_and(|t| !squeeze(&t).trim().is_empty())).is_some()
    }

    /// An editor whose value is withheld: a mark that says so, and the form
    /// fields that stand in it.
    fn withheld_editor(&mut self, d: usize, i: usize, cx: Cx, inner: Cx, out: &mut Sink) {
        let doc = self.doc(d);
        if doc.seen(i, cx.clip) || self.shows(d, i, inner.clip) {
            let what = match self.privacy(d, i) {
                Privacy::Protected => "editable protected",
                _ if self.has_text(d, i) => "editable value withheld",
                _ => "editable empty",
            };
            let h = self.seg(d, i, what.into(), None);
            out.put(h);
        } else {
            self.page.undrawn += 1;
        }
        self.walk_kids(d, i, inner, out);
    }

    /// Is the value, which the index may have cut, one that stands in the field?
    fn own_value(&self, v: &str, typed: &str, content: &str) -> bool {
        let v = folded(v.trim_end_matches('…'));
        folded(typed).contains(&v) || folded(content).contains(&v)
    }

    /// The name of the chosen one of the choices of list `i`, as it may be written.
    fn chosen(&mut self, d: usize, i: usize, a: usize) -> Option<String> {
        if self.doc(d).name(i) == "SELECT" {
            return self.chosen_in(d, i).first().map(|o| self.name(d, *o));
        }
        let idx = self.src.idx?;
        let o = (a + 1..idx.nodes[a].end).find(|&k| idx.nodes[k].role == "option" && idx.nodes[k].flag("selected"))?;
        self.choice_at(d, &HashMap::new(), o).map(|c| c.1)
    }

    /// The chosen ones of a native list's choices.
    fn chosen_in(&self, d: usize, i: usize) -> Vec<usize> {
        self.choices(d, i).into_iter().filter(|o| self.doc(d).selected(*o)).collect()
    }

    /// The `<option>`s in element `i`, in their order.
    fn choices(&self, d: usize, i: usize) -> Vec<usize> {
        let doc = self.doc(d);
        let (mut found, mut stack) = (Vec::new(), vec![i]);
        while let Some(k) = stack.pop() {
            if doc.name(k) == "OPTION" {
                found.push(k);
            } else {
                stack.extend(doc.kids(k).rev());
            }
        }
        found
    }

    /// A field's value, choices and hint, under the one withholding rule
    /// ([`Build::privacy`]). `content` is the text drawn in the field, which
    /// follows on its own when the field `holds` more; there is none when the
    /// value is withheld.
    fn value(&mut self, d: usize, i: usize, content: &str, holds: bool, body: &mut String) {
        let doc = self.doc(d);
        let show = |body: &mut String, v: &str| {
            body.push_str(&format!(" = {}", quoted(v)));
        };
        let mut empty = false;
        let known = self.ax(d, i).filter(|a| !self.src.idx.expect("has a node").nodes[*a].ignored);
        let all = if doc.name(i) == "SELECT" { self.chosen_in(d, i) } else { Vec::new() };
        let chosen = all.first().copied();
        // A drop-down list draws the text of its chosen option. For several it draws
        // how many there are ("2 selected"): they are named instead.
        let drawn = chosen.map(|_| all.iter().map(|o| self.option_text(d, *o)).collect::<Vec<_>>().join(", "));
        let typed = drawn.as_deref().unwrap_or(doc.typed(i));
        // Did its author name the chosen one?
        let given = chosen.map(|o| self.known(d, o).is_some_and(|n| n.name_from != NameFrom::Content));
        let content = if doc.name(i) == "SELECT" { typed } else { content };
        // A list around a field repeats what is typed there as its own value.
        let around = self.counts(d).private[i] > 0;
        match self.privacy(d, i) {
            Privacy::Protected => {
                body.push_str(" protected");
                // Its hint is drawn while nothing is typed, and a person sees that too.
                empty = matches!(doc.name(i), "INPUT" | "TEXTAREA") && doc.typed(i).is_empty();
            }
            Privacy::Open if !around => {
                if let Some(a) = known {
                    let idx = self.src.idx.expect("has a node");
                    match view::shown_value(idx, a, self.key(d, i).expect("has a node"), self.src.marks) {
                        FieldValue::Protected => body.push_str(" protected"),
                        FieldValue::Withheld => body.push_str(" value withheld"),
                        // What is typed is drawn, whatever the browser says of it.
                        _ if self.draws_typed(d, i) => {
                            if says(typed) {
                                show(body, &head(typed, MAX_VALUE));
                                if typed.len() > MAX_VALUE {
                                    body.push_str(" + more: read it with extract");
                                }
                            } else {
                                empty = true;
                            }
                        }
                        // Made of the name of a choice, which can have another field's
                        // value in it. What is typed or drawn here is its own.
                        FieldValue::Shown(v) if !self.own_value(v, typed, content) && self.withheld(d).in_name(v) => {
                            match self.chosen(d, i, a).filter(|n| !n.is_empty()) {
                                Some(n) => show(body, &n),
                                None => body.push_str(" value withheld"),
                            }
                        }
                        // It is in the text that follows.
                        FieldValue::Shown(v) if holds && value_follows(content, v) => {}
                        FieldValue::Shown(v) => {
                            show(body, v);
                            // "57" is drawn as "57 lb".
                            // The list may draw the words of a choice in capitals, and
                            // the browser has them so. Not if its author named it.
                            let same = same_words(v, content, given == Some(true))
                                || (given == Some(false) && unspaced(&v.to_lowercase()) == unspaced(&content.to_lowercase()));
                            if !holds && says(content) && !same {
                                body.push_str(&format!(" shows {}", quoted(content)));
                            }
                            if v.len() >= MAX_VALUE - 4 {
                                // The index keeps this much of a value.
                                body.push_str(" + more: read it with extract");
                            }
                        }
                        // A custom field that shows its choice as text.
                        FieldValue::Empty if says(content) => {
                            if !holds {
                                show(body, content);
                            }
                        }
                        // One that its author calls something without a value.
                        FieldValue::Empty if says(typed) => show(body, &head(typed, MAX_VALUE)),
                        FieldValue::Empty => empty = true,
                    }
                } else {
                    // Without an accessibility node (behind a dialog, or on a
                    // page too large for the tree) the snapshot has the value.
                    // A field of the page's own making shows it as text.
                    let v = if typed.is_empty() { content } else { typed };
                    if v.trim().is_empty() {
                        empty = true;
                    } else if !holds {
                        show(body, &head(v, MAX_VALUE));
                    }
                }
            }
            // Say that there is a value, and nothing else of it.
            _ => {
                let filled = around
                    || known.is_some_and(|a| !self.draws_typed(d, i) && !self.src.idx.expect("has a node").nodes[a].value.is_empty())
                    || says(typed)
                    || (!form_field(doc.name(i)) && self.has_text(d, i));
                if filled {
                    body.push_str(" value withheld");
                } else {
                    empty = true;
                }
            }
        }
        if let Some(a) = known {
            let idx = self.src.idx.expect("has a node");
            // Also a closed list that its author calls something else.
            if doc.name(i) == "SELECT" || (idx.nodes[a].role == "combobox" && !idx.nodes[a].flag("expanded")) {
                let (names, more) = self.options(d, i, a);
                if !names.is_empty() {
                    let list = names.join(", ");
                    let more = if more > 0 { format!(", + {more} more") } else { String::new() };
                    body.push_str(&format!(" options ({list}{more})"));
                }
            }
        }
        if empty
            && let Some(p) = doc.attr(i, "placeholder").filter(|p| says(p))
            && !body.contains(&quoted(p))
        {
            body.push_str(&format!(" placeholder {}", quoted(p)));
        }
    }

    /// The choices of a closed list, each by its name as it may be written. The
    /// browser may make that of another part of the page, like any name.
    ///
    /// Each is written in quotes, with what the list draws for it where that is
    /// not its name.
    fn options(&mut self, d: usize, i: usize, a: usize) -> (Vec<String>, usize) {
        let idx = self.src.idx.expect("has a node");
        let doc = self.doc(d);
        let native = doc.name(i) == "SELECT";
        // Where the choices stand in the snapshot.
        let (mut at, mut stack) = (HashMap::new(), vec![i]);
        while let Some(k) = stack.pop() {
            at.extend(self.key(d, k).map(|key| (key, k)));
            stack.extend(doc.kids(k));
        }
        let (found, more) = if native {
            // Whatever roles their author gave them.
            let choice = |n: &AxNode| n.backend.and_then(|b| at.get(&b)).is_some_and(|k| doc.name(*k) == "OPTION");
            let mut all: Vec<usize> = (a + 1..idx.nodes[a].end).filter(|k| !idx.nodes[*k].ignored && choice(&idx.nodes[*k])).collect();
            let more = all.len().saturating_sub(view::MAX_LISTED_OPTIONS);
            all.truncate(view::MAX_LISTED_OPTIONS);
            (all, more)
        } else {
            view::options_of(idx, a)
        };
        // As many as have room, and the number of the rest.
        let all = found.len();
        let fitted = |mut names: Vec<String>| {
            let mut room = MAX_CHOICES;
            let fit = names.iter().take_while(|n| {
                let fits = n.len() + 2 <= room;
                room = room.saturating_sub(n.len() + 2);
                fits
            });
            names.truncate(fit.count());
            let rest = more + all - names.len();
            (names, rest)
        };
        if self.counts(d).private[0] == 0 && !native {
            return fitted(found.iter().map(|o| quoted(&view::option_name(&idx.nodes[*o].name))).collect());
        }
        let written = |b: &mut Self, o: usize| {
            let (k, name) = b.choice_at(d, &at, o)?;
            let drawn = if native { b.option_text(d, k) } else { String::new() };
            let given = idx.nodes[o].name_from != NameFrom::Content;
            let shows = says(&drawn) && !same_words(&name, &drawn, given);
            let shows = if shows { format!(" shows {}", quoted(&view::option_name(&drawn))) } else { String::new() };
            Some(format!("{}{shows}", quoted(&view::option_name(&name))))
        };
        let names = found.iter().filter_map(|o| written(self, *o)).collect();
        fitted(names)
    }

    /// Choice `o` of the index and its name, if it is in document `d`. `at`: where
    /// some of its elements stand.
    fn choice_at(&mut self, d: usize, at: &HashMap<i64, usize>, o: usize) -> Option<(usize, String)> {
        let b = self.src.idx?.nodes[o].backend?;
        let k = at.get(&b).copied().or_else(|| self.find(b).filter(|f| f.0 == d).map(|f| f.1))?;
        Some((k, self.name(d, k)))
    }

    /// The text in an element as its author wrote it, drawn or not, without what
    /// stands in fields.
    fn written(&self, d: usize, i: usize) -> String {
        self.gathered(d, i, usize::MAX, |b, k| {
            let doc = b.doc(d);
            let out = (k != i && b.field(d, k)) || matches!(doc.name(k), "SCRIPT" | "STYLE" | "TEMPLATE" | "NOSCRIPT");
            (!out).then(|| doc.is_text(k).then(|| doc.source_text(k).into()))
        })
    }

    /// What the browser draws on an `<input>` that is a button. A secret one is not
    /// read at all.
    fn caption(&self, d: usize, i: usize) -> Cow<'a, str> {
        let doc = self.doc(d);
        let (kind, value) = (input_kind(doc, i), doc.attr(i, "value"));
        if self.field(d, i) && self.privacy(d, i) != Privacy::Open {
            return Cow::default();
        }
        match kind.as_str() {
            "button" => value.unwrap_or(""),
            // The browser has captions of its own for these, in English as Schlub
            // starts it.
            "submit" => value.unwrap_or("Submit"),
            "reset" => value.unwrap_or("Reset"),
            "image" => doc.attr(i, "alt").unwrap_or(""),
            _ => "",
        }
        .into()
    }

    /// What a `<select>` draws for an `<option>`. The snapshot does not have it.
    fn option_text(&self, d: usize, i: usize) -> String {
        match self.doc(d).attr(i, "label").filter(|l| !l.trim().is_empty()) {
            Some(l) => squeeze(l).trim().to_string(),
            None => self.written(d, i),
        }
    }

    /// The name of a choice in a document with withheld values. Only its
    /// author's words, whatever the browser made of them, and never by whether a
    /// withheld text is in it: the chosen one is such a text itself, and a choice
    /// written in another way than the rest would be the chosen one.
    fn choice(&mut self, d: usize, i: usize, name: &str) -> String {
        let doc = self.doc(d);
        let (from, named, _) = self.named_by(d, i);
        let by_ref: Vec<String> = from[..named].iter().map(|l| self.own_words(d, *l, i)).collect();
        let attr = |a: &str| doc.attr(i, a).unwrap_or("").trim().to_string();
        let own = self.written(d, i);
        let words = [by_ref.join(" ").trim().to_string(), attr("aria-label"), attr("label"), own, attr("title")];
        // The browser's spaces and capitals, if they are the same words.
        if words.iter().any(|w| !w.is_empty() && folded(w) == folded(name)) {
            return name.to_string();
        }
        words.into_iter().find(|w| !w.is_empty()).unwrap_or_default()
    }

    fn states(&self, a: usize, role: &str, chosen: bool, body: &mut String) {
        let n = &self.src.idx.expect("has a node").nodes[a];
        let off = |v: &serde_json::Value| v == &serde_json::Value::Bool(false) || v == "false";
        let mut checked = None;
        for (p, v) in &n.props {
            if !STATES.contains(&p.as_str()) || (!chosen && matches!(p.as_str(), "selected" | "checked" | "pressed")) {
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
        if checked.is_none() && chosen && matches!(role, "checkbox" | "radio" | "switch") {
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
        if !doc.has_box(i) {
            return false;
        }
        // An editor in something clickable is offered all the same.
        if doc.editor(i) {
            return true;
        }
        if cx.inside || matches!(name, "#document" | "HTML" | "BODY" | "FORM" | "svg") {
            return false;
        }
        if let Some(a) = ax {
            let n = &self.src.idx.expect("has a node").nodes[a];
            if !n.ignored && matches!(n.role.as_str(), "dialog" | "alertdialog" | "tooltip") {
                return false;
            }
        }
        let ops = self.counts(d).ops[i];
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
            // The pointer over the label of a field is the field's.
            (true, false) if cx.mute && !focusable => false,
            (true, true) => true,
            (true, false) | (false, true) => ops == 0,
            (false, false) => focusable && ops == 0,
        }
    }

    fn clickable(&mut self, d: usize, i: usize, inner: Cx, block: bool, out: &mut Sink) {
        let doc = self.doc(d);
        let editable = doc.editor(i);
        let mut body = if editable { "editable" } else { "clickable" }.to_string();
        let hint = self.last_text.clone();
        if !editable && self.is_row(d, i) && self.counts(d).rows[i] == 0 {
            return self.row(d, i, Some(body), Cx { held: true, ..inner }, out);
        }
        let mut sub = self.sub(d, i, Cx { items: false, mute: false, held: true, row: false, inside: editable, ..inner });
        debug_assert_reads(&sub);
        let name = self.name_said(d, i);
        let (mut own, mut says) = (Words::NONE, sub.says);
        if sub.lines.is_empty() {
            let clip = inner.clip;
            if !doc.seen(i, clip) {
                return;
            }
            if !name.is_empty() {
                body.push_str(&format!(" {}", quoted(&name)));
                own = spoken(&name);
            } else if let Some(t) = doc.label(i).filter(|v| has_words(v)) {
                body.push_str(&format!(" {}", quoted(t)));
                own = spoken(t);
            } else {
                body.push_str(if editable { " empty" } else { " without a name" });
                if !hint.is_empty() {
                    body.push_str(&format!(", perhaps for {}", quoted(&hint)));
                }
            }
            says = own;
        }
        // One line of nothing but text stands in the mark itself, if it fits.
        let text = match &sub.lines[..] {
            [l] if !editable && l.kind == Kind::Plain && l.segs.iter().all(|s| matches!(s, Seg::Text(_))) => l.text(),
            _ => String::new(),
        };
        if !text.is_empty() && text.len() < MAX_NAME {
            body.push_str(&format!(" {}", quoted(&text)));
            own = says;
            // A symbol alone ("⚙") says little; its tooltip says more.
            if !has_words(&text)
                && let Some(t) = doc.label(i).filter(|v| has_words(v))
            {
                body.push_str(&format!(" titled {}", quoted(t)));
                own = own.apart().then(spoken(t));
                says = own;
            }
            sub.lines.clear();
        }
        if doc.name(i) == "LABEL" {
            // Its checkbox is not drawn; say what it is set to.
            let c = match doc.attr(i, "for") {
                Some(id) => self.by_id(d, i, id),
                None => self.inside(d, i, |b, k| b.doc(d).name(k) == "INPUT"),
            };
            if let Some(c) = c.filter(|c| matches!(doc.attr(*c, "type"), Some("checkbox" | "radio"))) {
                body.push_str(if doc.checked(c) { " checked" } else { " unchecked" });
            }
        }
        if editable {
            // An editor stays the same one while it is typed in, and so does what
            // stands around it: see `control`.
            (own, says, sub.says) = (Words::NONE, Words::NONE, Words::NONE);
        }
        let h = self.seg(d, i, body, Some(Told { text: says.digest(), named: editable }));
        self.place((h, own), sub, true, block, inner, out);
    }

    /// A box that holds more than it shows: the handle to scroll it, and the
    /// only sign that a list which draws just the rows in view has more.
    /// The layout snapshot tells of them in every frame and shadow root.
    ///
    /// Whether there is more, and where, can tell something of a withheld value: how
    /// long it is, or which choice is in sight. The line of such a field has a handle
    /// anyway. A box in a document with one only says that it may scroll, which is the
    /// same for every value: a field that grows also takes room from what is beside it.
    fn scroller(&mut self, d: usize, i: usize, role: &str, cx: Cx) -> Option<Seg> {
        let doc = self.doc(d);
        // That the page itself scrolls goes without saying: an action without a target
        // scrolls it. But it scrolls neither a frame nor a `<body>` that is a box of its
        // own.
        let window = doc.name(i) == "HTML";
        if !doc.may_scroll(i)
            || (window && self.src.docs[d].0 == Some(0))
            || !doc.seen(i, cx.clip)
            || cx.hush == Hush::All
            || self.withholds(d, i).is_some()
            || (window && self.embedded_by(d).and_then(|(o, f)| self.doc(o).attr(f, "scrolling")).is_some_and(never_scrolls))
        {
            return None;
        }
        let how = if cx.hush == Hush::Words || self.withheld(d).grows {
            // The line of a field has a handle anyway, which scrolls it too.
            if form_field(self.doc(d).name(i)) {
                return None;
            }
            "may scroll".into()
        } else {
            let dirs = match doc.scrolls_to(i) {
                Some(to) => to,
                // The older views take every box to begin at its top left.
                None => self.src.marks.scrollers.get(&self.key(d, i)?)?.clone(),
            };
            if dirs.is_empty() {
                return None;
            }
            format!("scrolls {}", dirs.join(", "))
        };
        let page = window || doc.name(i) == "BODY";
        let what = if page || role.is_empty() || matches!(role, "generic" | "none") { "area" } else { role };
        let name = if page { String::new() } else { self.name_said(d, i) };
        let name = if name.is_empty() { name } else { format!(" {}", quoted(&name)) };
        match self.seg(d, i, format!("{what}{name} {how}"), None) {
            // Without a handle it is of no use.
            Seg::Handle(mut h) => {
                h.scrolls = true;
                Some(Seg::Handle(h))
            }
            _ => None,
        }
    }

    /// Players draw their own controls, which only the accessibility tree lists.
    fn media(&mut self, d: usize, i: usize, cx: Cx, out: &mut Sink) {
        let doc = self.doc(d);
        if !doc.seen(i, cx.clip) {
            return;
        }
        out.put(self.mark(doc.name(i).to_ascii_lowercase()));
        self.built_in(d, i, usize::MAX, out);
    }

    /// The first `most` controls that the browser itself puts into an element.
    /// The snapshot does not have them.
    fn built_in(&mut self, d: usize, i: usize, most: usize, out: &mut Sink) {
        let (Some(idx), Some(a)) = (self.src.idx, self.ax(d, i)) else { return };
        let mut left = most;
        for k in a + 1..idx.nodes[a].end {
            if left == 0 {
                return;
            }
            let n = &idx.nodes[k];
            let Some(b) = n.backend.filter(|_| !n.ignored && INTERACTIVE.contains(&n.role.as_str())) else { continue };
            // Something of the page's own: it has a line where it stands, under the
            // rules for names, and for a summary the browser added nothing.
            if self.find(b).is_some() {
                if most == 1 {
                    return;
                }
                continue;
            }
            left -= 1;
            let mut body = n.role.clone();
            if !n.name.is_empty() {
                body.push_str(&format!(" {}", quoted(&n.name)));
            }
            self.states(k, &n.role, true, &mut body);
            if self.doc(d).name(i) == "DETAILS" {
                body.push_str(if self.doc(d).attr(i, "open").is_some() { " expanded" } else { " collapsed" });
            }
            self.spend(128 + body.len());
            out.put(Seg::Handle(Box::new(Handle {
                key: b,
                role: n.role.clone(),
                name: n.name.clone(),
                said: None,
                ctx: self.ctx(k),
                root: idx.subtree.as_ref().map(|s| s.backend),
                text: None,
                to: None,
                scrolls: false,
                body,
            })));
        }
    }

    /// An embedded document, between two marks that name it.
    fn frame(&mut self, d: usize, i: usize, cx: Cx, out: &mut Sink) {
        let doc = self.doc(d);
        // Measuring and advertising scripts use frames nobody can see.
        let unseen = !doc.seen(i, cx.clip) || doc.rect(i).is_some_and(|r| r.w < 3.0 || r.h < 3.0);
        if !unseen {
            out.flush();
        }
        let held = self.src.idx.and_then(|idx| self.ax(d, i).and_then(|a| Some((idx, idx.frame_held_by(a)?))));
        if unseen {
            let root = held.and_then(|(idx, f)| idx.nodes[f.root].backend);
            let at = root.and_then(|b| self.by_slot.get(&slot_of(b)).copied()).or_else(|| doc.framed(i));
            let inside = at.and_then(|at| self.src.docs.get(at)).map(|d| &d.1);
            self.page.undrawn += usize::from(inside.is_some_and(|f| (0..f.len()).any(|k| f.text(k).is_some_and(|t| says(&t)))));
            return;
        }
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
        let (before, says) = (out.lines.len(), out.says);
        self.walk(at, 0, Cx { clip: Clip::OPEN, depth: cx.depth + 1, inside: false, mute: false, items: false, row: false, ..cx }, out);
        out.flush();
        if out.lines.len() > before {
            out.put(Seg::Mark(end));
            out.flush();
        }
        // A frame is a page of its own: a clock or an advertisement in it does
        // not make another element of what stands around it.
        out.says = says;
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

/// How many texts on the page (or in the scope) a record view does not carry:
/// neither as records of their own nor in the words of a record it `shown`.
/// The record views list controls, headings and messages by design, and saying
/// `omitted: 0` beside an unmentioned paragraph read as "that is all there is"
/// (the architecture review, finding 1).
///
/// Counted over what is drawn, like the page view: the accessibility tree
/// alone knows nothing of text a page keeps from it (`aria-hidden`). Returns
/// the count, and whether there may be more that was not read.
pub fn left_out(src: &Sources<'_>, shown: &view::Shown) -> (usize, bool) {
    let Some(idx) = src.idx else { return (0, true) };
    let mut b = Build::new(src);
    let (mut count, mut more) = (0, false);
    // The elements that name a record which is shown, such as its `<label>`:
    // their words are said by that record. Found by what refers to what, never
    // by comparing words, or another text that reads the same would be missed.
    let keys: HashMap<i64, usize> = shown
        .nodes
        .iter()
        .filter(|a| !idx.nodes[**a].name.is_empty() && !idx.nodes[**a].is_text())
        .filter_map(|a| Some((idx.nodes[*a].backend?, *a)))
        .collect();
    let mut names: HashMap<(usize, usize), usize> = HashMap::new();
    for d in 0..src.docs.len() {
        for i in 0..b.doc(d).len() {
            if let Some(a) = b.key(d, i).and_then(|k| keys.get(&k)) {
                names.extend(b.named_by(d, i).0.into_iter().map(|l| ((d, l), *a)));
            }
        }
    }
    let start = match src.scope {
        Some(k) => b.find(k).map(|(d, i)| (d, i, b.around(d, i))),
        None => b.by_slot.get(&0).filter(|d| !src.docs[**d].1.is_empty()).map(|d| (*d, 0, Cx::TOP)),
    };
    /// Whose words the texts in a part may be.
    #[derive(Clone, Copy, Default)]
    struct Of {
        /// The record it names.
        names: Option<usize>,
        /// The field it stands in, if that is shown with its value.
        field: Option<usize>,
    }
    let mut stack: Vec<(usize, usize, Clip, Of)> =
        start.filter(|s| s.2.hush == Hush::No).map(|(d, i, cx)| (d, i, cx.clip, Of::default())).into_iter().collect();
    while let Some((d, i, clip, mut of)) = stack.pop() {
        let doc = b.doc(d);
        of.names = names.get(&(d, i)).copied().or(of.names);
        if let Some(t) = doc.text(i).filter(|t| says(t))
            && doc.seen(i, clip)
        {
            // The dot before an item of a list is its layout, its number is not.
            if doc.stock_marker(i, &t) {
                continue;
            }
            let words = view::spaced(&t);
            let said = match b.ax(d, i).filter(|a| !idx.nodes[*a].ignored) {
                Some(a) => shown.says(idx, a),
                // Generated text is in the words of the element it belongs to.
                None => doc.is_pseudo(i) && doc.parent(i).and_then(|p| b.ax(d, p)).is_some_and(|a| shown.repeats(idx, a, &words)),
            } || of.names.is_some_and(|a| shown.named(idx, a, &words))
                || of.field.is_some_and(|a| {
                    let value = view::shown_value(idx, a, idx.nodes[a].backend.unwrap_or(0), src.marks);
                    matches!(value, FieldValue::Shown(v) if view::spaced(v).contains(&words))
                });
            count += usize::from(!said);
            continue;
        }
        if doc.style(i).is_some_and(|s| s.skipped) {
            continue;
        }
        // The record of a list says nothing of the labels in it.
        let unsaid_group = |b: &Build<'_>, k: usize, clip: Clip| {
            let (doc, says) = (b.doc(d), |k| says(b.doc(d).attr(k, "label").unwrap_or("")));
            let record = || b.ax(d, k).is_some_and(|a| shown.named(idx, a, &view::spaced(doc.attr(k, "label").unwrap_or(""))));
            doc.name(k) == "OPTGROUP" && says(k) && doc.seen(k, clip) && !b.closed_group(d, k) && !record()
        };
        count += usize::from(unsaid_group(&b, i, clip));
        // Nor does that of a button of the file chosen with it.
        let file = doc.name(i) == "INPUT" && doc.attr(i, "type").is_some_and(|t| t.eq_ignore_ascii_case("file"));
        count += usize::from(file && says(doc.typed(i)) && doc.seen(i, clip));
        // Nor what the browser draws of an attribute, of what is typed or for a
        // choice, if its record has other words: a button named "Confirm" that shows
        // "Pay $120". Only the records of some roles have a value.
        let unsaid = |b: &Build<'_>, k: usize, t: &str| {
            let of = b.ax(d, k).filter(|a| shown.nodes.contains(a));
            let named = |a: usize| same_words(&cap(&idx.nodes[a].name, view::MAX_RECORD_NAME), t, true);
            let valued = |a: usize| {
                let n = &idx.nodes[a];
                VALUE_ROLES.contains(&n.role.as_str())
                    && matches!(view::shown_value(idx, a, n.backend.unwrap_or(0), src.marks), FieldValue::Shown(v) if same_words(v, t, true))
            };
            says(t) && !of.is_some_and(|a| named(a) || valued(a))
        };
        if doc.seen(i, clip) && matches!(doc.name(i), "INPUT" | "TEXTAREA") {
            let hint = doc.attr(i, "placeholder").filter(|_| b.field(d, i) && doc.typed(i).is_empty());
            count += usize::from(unsaid(&b, i, &b.caption(d, i))) + usize::from(hint.is_some_and(|t| unsaid(&b, i, t)));
        }
        if b.open_list(d, i) {
            // Each choice by itself, and the labels of their groups.
            let inner = doc.clip(i, clip);
            let mut stack: Vec<(usize, Clip)> = doc.kids(i).map(|k| (k, inner)).collect();
            while let Some((k, clip)) = stack.pop() {
                let choice = doc.name(k) == "OPTION";
                count += usize::from((choice && doc.seen(k, clip) && unsaid(&b, k, &b.option_text(d, k))) || unsaid_group(&b, k, clip));
                if !choice {
                    let inner = doc.clip(k, clip);
                    stack.extend(doc.kids(k).map(|c| (c, inner)));
                }
            }
            continue;
        }
        if b.field(d, i) {
            let record = b.ax(d, i).filter(|a| shown.nodes.contains(a));
            if form_field(doc.name(i)) || b.privacy(d, i) != Privacy::Open {
                // Its record has the value, or says that it is withheld. Without
                // a record (an `aria-hidden` list) nothing would: one text.
                let choice = |b: &Build<'_>, k: usize| b.doc(d).name(k) == "OPTION";
                let holds = || !doc.typed(i).is_empty() || b.has_text(d, i) || b.inside(d, i, choice).is_some();
                let drawn = || doc.seen(i, clip) || b.shows(d, i, doc.clip(i, clip));
                count += usize::from(record.is_none() && holds() && drawn());
                if let Some(a) = record.filter(|_| b.privacy(d, i) == Privacy::Open && doc.seen(i, clip)) {
                    let valued = VALUE_ROLES.contains(&idx.nodes[a].role.as_str());
                    let tick = matches!(input_kind(doc, i).as_str(), "checkbox" | "radio");
                    count += match &b.chosen_in(d, i)[..] {
                        // What is typed is drawn, and the record may have it otherwise.
                        [] if b.draws_typed(d, i) => {
                            let value = view::shown_value(idx, a, idx.nodes[a].backend.unwrap_or(0), src.marks);
                            let said = valued && matches!(value, FieldValue::Shown(v) if value_follows(doc.typed(i), v));
                            usize::from(says(doc.typed(i)) && !said)
                        }
                        [] => usize::from(form_field(doc.name(i)) && !valued && !tick && says(doc.typed(i))),
                        // The chosen one of a closed list is drawn, and may have a record.
                        all => {
                            all.iter().filter(|o| unsaid(&b, i, &b.option_text(d, **o)) && unsaid(&b, **o, &b.option_text(d, **o))).count()
                        }
                    };
                }
                continue;
            }
            of.field = record;
        }
        more |= doc.unlaid(i);
        if matches!(doc.name(i), "IFRAME" | "FRAME") {
            let inside =
                b.ax(d, i).and_then(|a| idx.frame_held_by(a)).and_then(|f| b.by_slot.get(&slot_of(idx.nodes[f.root].backend?)).copied());
            match inside.or_else(|| doc.framed(i)).filter(|at| src.docs.get(*at).is_some_and(|d| !d.1.is_empty())) {
                Some(at) if doc.seen(i, clip) => stack.push((at, 0, Clip::OPEN, Of::default())),
                Some(_) => {}
                None => more |= doc.seen(i, clip),
            }
            continue;
        }
        let inner = doc.clip(i, clip);
        stack.extend(doc.kids(i).rev().map(|k| (d, k, inner, of)));
    }
    (count, more)
}

// ---------------------------------------------------------------------------
// Writing an answer
// ---------------------------------------------------------------------------

/// Issue handles for a line and write it.
///
/// Page text is made plain here, as it stands in the finished line, and not
/// before: `[` and `e5 button]` in two cells, or `#` before a link, are harmless
/// until they are written side by side.
fn write(l: &Line, loader: &str, fresh: bool, refs: &mut RefTable) -> String {
    // A full stop after a link follows it directly.
    let tight = |s: &str| s.starts_with(['.', ',', ';', ':', '!', '?', ')', '’']);
    let mut out = String::new();
    let mut segs = l.segs.iter().peekable();
    while let Some(s) = segs.next() {
        let (part, text) = match s {
            Seg::Text(t) => {
                // Texts next to each other are one text to a reader.
                let mut t = Cow::from(t);
                while let Some(Seg::Text(next)) = segs.peek() {
                    // Two lines of the page, put into one: always apart.
                    let t = t.to_mut();
                    t.push(' ');
                    t.push_str(next);
                    segs.next();
                }
                let mut t = plain(&t);
                if l.row.is_some() {
                    t = t.replace('|', "\\|");
                }
                (t, true)
            }
            Seg::Handle(h) => {
                let e = RefEntry {
                    backend: h.key,
                    loader: loader.to_string(),
                    role: h.role.clone(),
                    name: h.name.clone(),
                    scrolls: h.scrolls,
                    said: h.said.clone(),
                    ctx: h.ctx,
                    root: h.root,
                    text: h.text,
                    to: h.to,
                };
                let r = refs.alias_as(e, fresh);
                (format!("[{r} {}]", h.body), false)
            }
            Seg::Mark(m) => {
                debug_assert!(reads_as_mark(m), "page text could copy this mark unescaped: {m}");
                (format!("[{m}]"), false)
            }
            Seg::Image(name) => (format!("[image {}]", quoted(name)), false),
            Seg::Bar => ("|".to_string(), false),
        };
        let joined = text && tight(&part);
        if !out.is_empty() && !joined {
            out.push(' ');
        }
        out.push_str(&part);
    }
    match l.kind {
        Kind::Heading(n) if !l.more => format!("{} {out}", "#".repeat(n as usize)),
        // Only Schlub writes a heading.
        _ if out.starts_with('#') && out.trim_start_matches('#').chars().next().is_none_or(char::is_whitespace) => format!("\\{out}"),
        _ => out,
    }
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
    let table = |l: &Line| l.row.map(|r| r.table);
    if let Some(t) = table(&lines[next])
        && next.checked_sub(1).and_then(|p| table(&lines[p])) == Some(t)
    {
        // Rows, not lines: a long row takes several.
        let rows = lines[next..].iter().take_while(|l| table(l) == Some(t)).filter(|l| l.begins_row()).count();
        let some = format!("{rows} more row{} of this table; ", if rows == 1 { "" } else { "s" });
        match (!lines[next].begins_row(), rows) {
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

    const ROW: Option<Row> = Some(Row { table: 1, starts: true });

    fn text(s: &str) -> Seg {
        Seg::Text(s.into())
    }

    fn button(key: i64, name: &str) -> Seg {
        Seg::Handle(Box::new(Handle {
            key,
            role: "button".into(),
            name: name.into(),
            said: None,
            ctx: 0,
            root: None,
            text: None,
            to: None,
            scrolls: false,
            body: format!("button {}", quoted(name)),
        }))
    }

    fn lines(segs: Vec<Seg>) -> Vec<Line> {
        let mut s = Sink::default();
        s.line(Line { kind: Kind::Plain, row: None, segs, more: false });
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

    /// The limit on a page holds for its lines too, not only for their text: a
    /// list kept room for four parts in each line, and 220,000 lines of one word
    /// took five times what they were counted as.
    #[test]
    fn many_short_lines_stay_within_the_limit() {
        let src = Sources { docs: &[], idx: None, marks: &PageMarks::default(), scope: None };
        let (mut b, mut out) = (Build::new(&src), Sink::default());
        for _ in 0..1_000_000 {
            b.text("one", None, &mut out);
            out.flush();
            if b.cut {
                break;
            }
        }
        assert!(b.cut && out.lines.len() > 50_000, "{} lines", out.lines.len());
        assert!(out.lines.iter().all(|l| l.segs.capacity() == 1));
        let page = Page { lines: out.lines, ..Page::default() };
        // What the allocator is asked for, without the allowance for its own use.
        let asked = page.lines.capacity() * size_of::<Line>() + page.lines.len() * (size_of::<Seg>() + 3);
        assert!(asked <= page.size() && page.size() <= MAX_PAGE_HELD, "{asked} {}", page.size());
    }

    #[test]
    fn a_withheld_text_is_found_in_a_name_by_what_it_says() {
        let w = |t: &[&str]| Withheld { texts: t.iter().map(|t| folded(t)).collect(), ..Withheld::default() };
        assert!(w(&["4111 1111"]).in_name("Keep 41111111 on file"));
        assert!(w(&["Jane Doe"]).in_name("Write to JANE  DOE"));
        assert!(w(&["250"]).in_name("Send 250 to"));
        assert!(w(&["1"]).in_name("1") && !w(&["1"]).in_name("Item 12"));
        assert!(!w(&[]).in_name("Save") && !w(&["Jane"]).in_name("Save"));
        // A name cut at its limit may end within the text.
        assert!(w(&["Jane"]).in_name(&"x".repeat(MAX_NAME)));
        assert!(Withheld { many: true, ..Withheld::default() }.in_name("Save"));
    }

    /// One control's mark may be longer than a line. What follows starts a new
    /// one: taking its length from the limit once wrapped around and would have
    /// ended the controller.
    #[test]
    fn a_long_text_may_follow_a_mark_longer_than_a_line() {
        let long = "word ".repeat(1_000);
        let mark = || Seg::Mark("m".repeat(MAX_LINE + 500));
        let mut out = Sink::default();
        out.line(Line {
            kind: Kind::Plain,
            row: None,
            more: false,
            segs: vec![Seg::Text("before".into()), mark(), Seg::Text(long.clone()), mark()],
        });
        let all: String = out
            .lines
            .iter()
            .flat_map(|l| &l.segs)
            .filter_map(|s| if let Seg::Text(t) = s { Some(format!("{t} ")) } else { None })
            .collect();
        assert_eq!(all.split_whitespace().count(), 1_001);
        assert!(out.lines.iter().all(|l| l.segs.len() == 1 || l.segs.iter().map(Seg::len).sum::<usize>() <= MAX_LINE));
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
    fn a_name_says_a_text_only_if_nothing_is_lost() {
        // The browser's own name may have other spaces in it, and the capitals as drawn.
        assert!(same_words("Saveall", "Save all", false) && same_words("Price12", "Price 12", false));
        assert!(!same_words("Use 5 mW", "Use 5 MW", false));
        assert!(!same_words("Cost 199", "Cost 1 99", false) && !same_words("Item 12", "Item 1", false));
        // Its author's says what it says.
        assert!(same_words("Pay 1 23", " Pay 1  23", true));
        for (name, text) in [("Pay 12 3", "Pay 1 23"), ("Use 5 mW", "Use 5 MW"), ("Saved", "Save")] {
            assert!(!same_words(name, text, true), "{name}: {text}");
        }
        // Whoever made it: one that says more does not say what is drawn.
        for given in [false, true] {
            assert!(!same_words("From 17 to 42", "17", given) && !same_words("Monthly or yearly", "monthly", given));
        }
    }

    #[test]
    fn a_value_is_left_out_only_if_it_follows() {
        assert!(value_follows("Jane  Doe", "Jane Doe") && value_follows(&"a ".repeat(900), &format!("{}…", "a ".repeat(255))));
        for (text, value) in [("12 lb", "1"), ("12 lb", "12"), ("Maximum 1,250", "1"), ("5 mW", "5 MW"), ("Small Large", "Large")] {
            assert!(!value_follows(text, value), "{value}: {text}");
        }
    }

    /// The digest beside the lines is of the lines: of what is written, with the
    /// words of a mark, whatever way the parts were put together.
    #[test]
    fn the_digest_of_a_line_is_of_what_it_says() {
        let at = |x: f64| Some(Rect { x, y: 0.0, w: 10.0, h: 10.0 });
        let of = |f: &dyn Fn(&mut Sink)| {
            let mut s = Sink::default();
            f(&mut s);
            s.flush();
            assert_eq!(read_off(&s.lines).map_or(s.says.digest(), Words::digest), s.says.digest());
            s.says.digest()
        };
        let plain = |t: &'static str| of(&move |s| s.text(t, None));
        // Beside each other, apart by a margin, by a gap, by a line, by a mark.
        assert_eq!(of(&|s| (s.text("1", at(0.0)), s.text("23", at(10.0))).0), plain("123"));
        assert_eq!(of(&|s| (s.text("1", at(0.0)), s.text("23", at(30.0))).0), plain("1 23"));
        assert_eq!(of(&|s| (s.text("1", at(0.0)), s.space(), s.text("23", at(10.0))).0), plain("1 23"));
        assert_eq!(of(&|s| (s.text("1", at(0.0)), s.flush(), s.text("23", at(10.0))).0), plain("1 23"));
        assert_eq!(of(&|s| (s.text("1", None), s.mark(button(1, "b"), Words::of("23"))).0), plain("1 23"));
        // Read apart and then joined or appended; written or not.
        let part = || {
            let mut p = Sink::default();
            p.text("23", at(10.0));
            p
        };
        assert_eq!(of(&|s| (s.text("1", at(0.0)), s.join(part())).0), plain("1 23"));
        assert_eq!(of(&|s| (s.text("1", at(0.0)), s.append(part(), None)).0), plain("1 23"));
        // One without content leaves no trace, in the line or in the digest.
        let none = || {
            let mut p = Sink::default();
            p.flush();
            p
        };
        assert_eq!(of(&|s| (s.text("1", at(0.0)), s.join(none()), s.text("23", at(10.0))).0), plain("123"));
        // A bar that a page writes is no edge of a cell.
        assert_ne!(BAR.digest(), spoken("|").digest());
        assert_ne!(
            spoken("A | B").then(BAR.apart()).then(spoken("C")).digest(),
            spoken("A").then(BAR.apart()).then(spoken("B | C")).digest()
        );
    }

    #[test]
    fn page_text_that_reads_as_a_mark_is_escaped() {
        for s in ["[e5 x]", "[ E5 x]", "[\u{200d}e5]", "［e5", "[+ 3", "[…", "[Button x]", "[end of frame f1]", "[f1 frame", "[page behind"]
        {
            assert!(plain(s).starts_with('\\'), "{s:?}");
        }
        // Every kind of control, from the lists that name them.
        for w in INTERACTIVE.iter().chain(VALUE_ROLES).copied().chain(PICKERS.iter().map(|p| p.1)).chain(MARK_WORDS.iter().copied()) {
            assert!(plain(&format!("[{w} \"x\"]")).starts_with('\\'), "{w:?}");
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

    /// A mark put before a full line, again and again, leaves every line short
    /// enough for an answer.
    #[test]
    fn a_line_stays_short_when_marks_are_put_before_it() {
        let mut l = lines(vec![text("word ".repeat(399).trim())]);
        for i in 0..40 {
            let mut s = Sink::default();
            s.append(Sink { lines: l, ..Sink::default() }, Some((button(i, &"n".repeat(900)), Words::NONE)));
            l = s.lines;
        }
        assert!(l.iter().all(|l| l.segs.iter().map(Seg::len).sum::<usize>() <= MAX_LINE));
        assert_eq!(l.iter().filter(|l| l.has_handle()).map(|l| l.segs.len()).sum::<usize>(), 40);
    }

    /// Only Schlub writes a heading: no line of text begins like one.
    #[test]
    fn no_text_begins_like_a_heading() {
        let wrote = |l: &Line| write(l, "L", true, &mut RefTable::default());
        let l = |kind, row, more| Line { kind, row, segs: vec![text("## Fake")], more };
        assert_eq!(wrote(&l(Kind::Plain, None, false)), "\\## Fake");
        assert_eq!(wrote(&l(Kind::Plain, ROW, false)), "\\## Fake");
        assert_eq!(wrote(&l(Kind::Heading(1), None, true)), "\\## Fake");
        assert_eq!(wrote(&l(Kind::Heading(1), None, false)), "# ## Fake");
    }

    /// A row of several lines is one row, whether it is cut before or within.
    #[test]
    fn a_long_row_counts_once() {
        let mut s = Sink::default();
        for t in ["short".to_string(), "long ".repeat(900), "last".into()] {
            s.line(Line { kind: Kind::Plain, row: ROW, segs: vec![text(t.trim())], more: false });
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
            .map(|i| Line { kind: Kind::Plain, row: ROW, segs: vec![text(&format!("row {i}")), Seg::Bar, button(i, "Edit")], more: false })
            .collect();
        l.push(Line { kind: Kind::Heading(2), row: None, segs: vec![text("Later")], more: false });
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

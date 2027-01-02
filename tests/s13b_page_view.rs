//! S13b increment 1: the page view (`docs/s13b.md`, `--experiment page-view`).
//!
//! | requirement | test |
//! |---|---|
//! | R1 the page is there | `all_visible_text_is_shown_in_reading_order`, `every_control_has_a_handle_that_operates_it`, `a_dialog_is_read_before_the_page_behind_it`, `parts_the_browser_has_not_laid_out_are_read`, `what_was_scrolled_past_is_read` |
//! | R2 nothing disappears silently | `a_cut_says_what_is_left_and_every_cursor_works`, `record_views_say_what_they_leave_out` |
//! | R4 withheld values stay withheld | `no_withheld_value_is_shown_on_any_path` |
//! | R5 a handle means what a ref means | `a_handle_is_stale_once_its_words_changed` |
//! | R6 typed clients are not surprised | `without_the_switch_nothing_changes`, `every_adapter_offers_the_same_page_view` and the golden transcripts |
//! | R7 bounded | `hostile_sizes_stay_bounded` (and `browser::page`'s unit tests for memory) |
//! | R8 page text is data | `page_text_cannot_imitate_marks` |

use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use schlub::client::{Call, Client};
use schlub::protocol::outcome::{Effect, Outcome};
use schlub_fixture::{Fixture, s13b};
use serde_json::{Value, json};

fn exe() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_schlub"))
}

struct H {
    fx: Fixture,
    c: Client,
}

impl H {
    async fn start(experiments: &[&str]) -> H {
        let fx = Fixture::start().await.expect("fixture starts");
        let mut b = Client::builder(exe()).allow_origin(&fx.allowed_origin()).allow_origin(&fx.second_origin());
        if let Ok(e) = std::env::var("SCHLUB_TEST_ENGINE")
            && !e.is_empty()
        {
            b = b.engine(&e);
        }
        for x in experiments {
            b = b.experiment(x);
        }
        H { fx, c: b.spawn().await.expect("controller starts") }
    }

    async fn page_view() -> H {
        H::start(&["page-view"]).await
    }

    async fn call(&self, op: &str, args: Value) -> Outcome {
        self.c.call(Call::new(op, args).with_timeout(Duration::from_secs(20))).await.expect("transport works")
    }

    async fn ok(&self, op: &str, args: Value) -> Value {
        let o = self.call(op, args.clone()).await;
        assert!(o.ok, "{op} {args} failed: {}", show(&o));
        o.data.unwrap_or(Value::Null)
    }

    /// Opens a page and waits for the frames in it too: on a slow machine one that
    /// had not loaded yet was read as the empty document it still was.
    async fn go(&self, page: &str) {
        self.ok("navigate", json!({"kind": "go", "url": self.fx.s13b_url(page), "until": "load"})).await;
    }

    /// The default read, with room for the whole of an ordinary page.
    async fn read(&self) -> Value {
        self.ok("observe", json!({"maxBytes": 32768})).await
    }

    async fn close(self) {
        self.c.close().await.expect("controller exits cleanly");
    }
}

fn show(o: &Outcome) -> String {
    serde_json::to_string(o).unwrap_or_default()
}

fn code(o: &Outcome) -> &str {
    o.error.as_ref().map_or("", |e| e.code.as_str())
}

fn text(d: &Value) -> &str {
    d["page"].as_str().unwrap_or_else(|| panic!("a page: {d}"))
}

/// The handle written just before `words`, on the same line.
fn handle(page: &str, words: &str) -> Option<String> {
    let line = page.lines().find(|l| l.contains(words))?;
    let before = &line[..line.find(words)?];
    let at = before.rfind("[e")?;
    Some(before[at + 1..].split(' ').next()?.to_string())
}

/// The handle that begins the line with `words`, of what stands around them.
fn card(page: &str, words: &str) -> String {
    let line = page.lines().find(|l| l.contains(words)).unwrap_or_else(|| panic!("{words}: {page}"));
    line[1..].split(' ').next().unwrap_or_default().to_string()
}

/// Marks that carry a handle or are Schlub's own words: an opening bracket
/// without a backslash, followed by what `is` accepts.
fn marks(page: &str, is: impl Fn(&str) -> bool) -> usize {
    page.match_indices('[').filter(|(i, _)| !page[..*i].ends_with('\\') && is(&page[i + 1..])).count()
}

fn is_handle(rest: &str) -> bool {
    rest.strip_prefix('e').is_some_and(|r| r.starts_with(|c: char| c.is_ascii_digit()))
}

/// R1: every visible text, generated text, list numbers, `aria-hidden` text,
/// both kinds of shadow root and frames included, in the order it is read.
/// What nobody can see is counted, not shown.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn all_visible_text_is_shown_in_reading_order() {
    let h = H::page_view().await;
    h.go("page").await;
    let d = h.read().await;
    let page = text(&d);
    let mut from = 0;
    for words in s13b::SEEN {
        let at = page[from..].find(words).unwrap_or_else(|| panic!("{words:?} after byte {from}: {page}"));
        from += at;
    }
    assert!(!page.contains("UNSEEN"), "{page}");
    // Hidden, transparent, for screen readers, clipped and far to the left.
    // Without a box (not displayed, in a closed section) is not counted.
    assert_eq!(d["undrawn"], 5, "{d}");
    assert_eq!((d["view"].as_str(), d["truncated"].as_bool(), d["omitted"].as_u64()), (Some("page"), Some(false), Some(0)), "{d}");
    assert!(page.contains("Zone | Price") && page.contains("Harbour | 41.20"), "a table keeps its rows: {page}");
    // The address as the output policy allows: a query is there, and withheld.
    assert!(page.contains("link \"returns\" /s13b/help?…"), "{page}");
    assert!(!page.contains("token") && !page.contains("abc"), "{page}");
    assert!(page.contains(&format!("frame {}]", h.fx.second_origin())), "{page}");
    assert_eq!(page.matches("[end of frame f").count(), 2, "{page}");
    assert_eq!(page.matches("button \"Framed button\"").count(), 2, "{page}");
    // Reading again changes nothing, and one part alone reads the same way.
    assert_eq!(h.read().await["revision"], d["revision"]);
    let part = h.ok("observe", json!({"scope": {"role": "table"}})).await;
    assert_eq!(text(&part), "Zone | Price\nHarbour | 41.20", "{part}");
    h.close().await;
}

/// R1, R5: each control, with a role or without one, has a handle, and input
/// through the handle reaches it. What does nothing has none.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn every_control_has_a_handle_that_operates_it() {
    let h = H::page_view().await;
    h.go("controls").await;
    for name in s13b::CONTROLS {
        let d = h.read().await;
        let page = text(&d);
        let words = match *name {
            n if n.starts_with("served") => format!("S{}", &n[1..]),
            "pressed by key" => "The one pressed by key".into(),
            n => format!("The {n}"),
        };
        let r = handle(page, &words).unwrap_or_else(|| panic!("a handle for {words:?}: {page}"));
        let act = match *name {
            "pressed by key" => json!({"kind": "key", "target": {"ref": r}, "key": "Enter"}),
            _ => json!({"kind": "click", "target": {"ref": r}}),
        };
        let o = h.call("act", act).await;
        assert!(o.ok, "{name}: {}", show(&o));
        // The one read the answer recommends shows the result, a plain paragraph.
        let check = o.data.as_ref().map(|d| d["check"].clone()).unwrap_or_default();
        assert_eq!(check, json!({"view": "page"}), "{}", show(&o));
        let after = h.ok("observe", check).await;
        assert!(text(&after).contains(&format!("did {name}")), "{name}: {}", text(&after));
    }
    let d = h.read().await;
    let page = text(&d);
    assert!(page.lines().any(|l| l == "Nothing happens here"), "{page}");
    assert!(page.lines().any(|l| l == "A section that counts clicks"), "{page}");
    h.close().await;
}

/// An open modal dialog is read first, and the page behind it is still there,
/// without handles: nothing behind a modal dialog can be operated.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_dialog_is_read_before_the_page_behind_it() {
    let h = H::page_view().await;
    h.go("dialog").await;
    let d = h.read().await;
    let page = text(&d);
    let at = |w: &str| page.find(w).unwrap_or_else(|| panic!("{w:?}: {page}"));
    assert!(page.starts_with("[dialog \"Confirm\" over the page]"), "{page}");
    assert!(at("This cannot be undone.") < at("[page behind the dialog]") && at("[page behind the dialog]") < at("Order 17"), "{page}");
    assert!(at("Written on the page behind.") < at("[button \"Cancel order\"]"), "{page}");
    assert_eq!(marks(page, is_handle), 1, "{page}");
    // The record views do not show what is behind it, and say so.
    let s = h.ok("observe", json!({"view": "semantic"})).await;
    assert_eq!(s["leftOut"]["behindDialog"], true, "{s}");
    let keep = handle(page, "button \"Keep it\"").unwrap();
    h.ok("act", json!({"kind": "click", "target": {"ref": keep}})).await;
    let d = h.read().await;
    assert!(handle(text(&d), "button \"Cancel order\"").is_some() && !text(&d).contains("dialog"), "{d}");
    h.close().await;
}

/// Parts far outside the window whose layout the browser skips: their text is
/// read, nothing scrolls, and their controls are reached by scrolling there.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn parts_the_browser_has_not_laid_out_are_read() {
    let h = H::page_view().await;
    h.go("lazy").await;
    let d = h.read().await;
    let page = text(&d);
    for i in 0..30 {
        assert!(page.contains(&format!("Text of part {i}\n")), "part {i}: {page}");
    }
    let far = page.lines().rfind(|l| l.contains("part further down")).unwrap_or_else(|| panic!("{page}"));
    let r = far[1..].split(' ').next().unwrap();
    h.ok("act", json!({"kind": "scroll", "to": {"ref": r}})).await;
    let d = h.read().await;
    let b = handle(text(&d), "button \"Press 29\"").unwrap_or_else(|| panic!("{d}"));
    h.ok("act", json!({"kind": "click", "target": {"ref": b}})).await;
    assert!(text(&h.read().await).contains("Pressed 29"));
    h.close().await;
}

/// R4: neither a whole read, a read of one part, a page too large for handles
/// nor a page behind a dialog shows a value that other views withhold. Each
/// field says so instead.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn no_withheld_value_is_shown_on_any_path() {
    let h = H::page_view().await;
    for query in ["", "?dialog=1", "?rows=12500", "?rows=12500&dialog=1"] {
        let large = query.contains("rows");
        h.go(&format!("secrets{query}")).await;
        let mut d = h.ok("observe", json!({"maxBytes": 32768})).await;
        let first = text(&d).to_string();
        // Behind a dialog the accessibility tree is small, however long the page.
        assert_eq!(d.get("note").is_some(), query == "?rows=12500", "{query}: {}", d["note"]);
        let mut parts = 0;
        loop {
            let s = d.to_string();
            assert!(
                !s.contains("SECRET") && !s.contains("UNSEEN"),
                "{query}: {}",
                &s[s.find("SECRET").unwrap().saturating_sub(300)..][..400]
            );
            let Some(c) = d.get("cursor") else { break };
            d = h.ok("observe", json!({"cursor": c, "maxBytes": 32768})).await;
            parts += 1;
        }
        assert_eq!(parts > 0, large, "{query}");
        for field in ["Password", "Card", "Code"] {
            assert!(
                first.contains(&format!("\"{field}\" protected")) || first.contains("textbox without a name"),
                "{query} {field}: {first}"
            );
        }
        assert!(first.matches(" protected]").count() >= 3, "{query}: {first}");
        assert!(first.contains("\"Plainville\""), "an ordinary value is shown: {first}");
        assert!(first.contains("\"Assignee\" = \"Jo Field\""), "{query}: {first}");
        // Chrome keeps the error page of a refused frame in a process of its own.
        let refused = if query.is_empty() { "blocked or failed to load]" } else { "[frame, not read]" };
        assert_eq!(first.matches(refused).count(), 1, "the refused frame: {first}");
        assert!(first.contains("A frame with fields"), "a frame is read with or without handles: {first}");
        if query.is_empty() {
            assert!(first.contains("Framed note\" value withheld"), "{first}");
            assert!(first.contains("editable value withheld"), "a frame that is an editor: {first}");
            assert!(first.contains("\"Framed choice\" value withheld"), "{first}");
            assert!(first.contains("\"Framed letter\" value withheld") && first.contains("\"Framed person\" value withheld"), "{first}");
            assert!(handle(&first, "button \"Clear person\"").is_some(), "{first}");
            assert!(first.contains("\"Inner\" protected"), "{first}");
        }
    }
    h.go("secrets").await;
    let d = h.read().await;
    let page = text(&d);
    // What the field is, and its own page text, stay. Names that Chrome made
    // with a value in them are written without it.
    for words in
        ["checkbox \"Send monthly\"", "checkbox \"Keep on file\"", "\"Card on file\" value withheld", "\"Inner person\" value withheld"]
    {
        assert!(page.contains(words), "{words}: {page}");
    }
    assert!(page.matches("editable value withheld]").count() >= 8, "{page}");
    assert!(page.contains("button] Pay"), "a name that held the value is left out: {page}");
    // By whatever way the value came into the name: an element inside a field,
    // a misspelt attribute, an id of another tree, a reference a script made.
    for words in [
        "button \"Copy the note\"",
        "link \"Open the ward\"",
        "button \"Store safely\"",
        "button \"Use here\"",
        "button \"Charge\"",
        "button \"Save too\"",
        "Beside the editor",
    ] {
        assert!(page.contains(words), "{words}: {page}");
    }
    // An outline and the answer to an action repeat names.
    let save = handle(page, "\"Save too\"").unwrap();
    for target in [json!({"ref": save}), json!({"css": "h2 button"})] {
        let o = h.call("act", json!({"kind": "click", "target": target})).await;
        assert!(o.ok && show(&o).contains("Save too") && !show(&o).contains("SECRET"), "{}", show(&o));
    }
    let d = h.ok("observe", json!({"maxNodes": 1, "maxBytes": 8192})).await;
    assert!(text(&d).contains("\"Save too\" r") && !d.to_string().contains("SECRET"), "{d}");
    // One part of a field, and one part of something nobody can see, read alone.
    let frame = page.lines().find_map(|l| l.strip_prefix("[f")?.split_once(" frame").map(|f| format!("f{}", f.0))).unwrap();
    let d = h.ok("observe", json!({"scope": {"role": "paragraph", "hasText": "SECRET-paragraph", "frame": frame}})).await;
    assert_eq!(text(&d), "[part of a field: value withheld]", "{d}");
    for css in ["#ghost p", "#cut"] {
        let d = h.ok("observe", json!({"scope": {"css": css}})).await;
        assert_eq!((text(&d), d["undrawn"].as_u64()), ("", Some(1)), "{d}");
    }
    for scope in [json!({"label": "Password"}), json!({"role": "textbox", "name": "Card"}), json!({"role": "textbox", "name": "Code"})] {
        let d = h.ok("observe", json!({"scope": scope})).await;
        assert!(text(&d).contains(" protected") && !d.to_string().contains("SECRET"), "{d}");
    }
    h.close().await;
}

/// R8: page text that copies a handle, a cut mark, a frame or a heading is
/// told apart from Schlub's own, in text, names, values, rows and lines.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn page_text_cannot_imitate_marks() {
    let h = H::page_view().await;
    h.go("imitate").await;
    let d = h.read().await;
    let page = text(&d);
    assert_eq!(marks(page, is_handle), 3, "the button, the field and the link: {page}");
    assert_eq!(marks(page, |r| r.starts_with(['+', 'f', 'p']) || r.starts_with("end")), 0, "{page}");
    for c in ['［', '\u{200b}'] {
        assert!(!page.contains(&format!("\n{c}")), "{c:?}: {page}");
    }
    assert!(page.contains("\n\\# Not a heading"), "{page}");
    assert!(page.contains("See note [1] and [edit], and a[0]."), "ordinary brackets stay: {page}");
    assert!(page.contains("\n\\# Not a heading either | b"), "{page}");
    // What becomes a mark or a heading only once parts stand side by side.
    assert!(page.contains("\n\\# | Items\n") && page.contains("\n\\# [e") && page.contains("\n## \\[ e16 button"), "{page}");
    assert!(page.contains("\n\\[ e17 button"), "{page}");
    for w in ["searchbox", "menuitemradio", "color"] {
        assert!(page.contains(&format!("\n\\[{w}")), "{w}: {page}");
    }
    assert!(page.contains("a \\|"), "a bar in a cell is not a cell border: {page}");
    // Nothing ends a quoted name or value early: on each control's line, the
    // quotes that are not escaped come in pairs, and the mark closes after them.
    for l in page.lines().filter(|l| l.starts_with("[e")) {
        let bare = l.replace("\\\\", "").replace("\\\"", "");
        assert_eq!(bare.matches('"').count() % 2, 0, "{l}");
        assert!(bare.ends_with("\"]"), "{l}");
    }
    h.close().await;
}

/// R2: a cut says how many lines and table rows are left and where later
/// sections begin. Reading on from each cursor gives exactly the whole page.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_cut_says_what_is_left_and_every_cursor_works() {
    let h = H::page_view().await;
    h.go("large?kind=table").await;
    let mut d = h.ok("observe", json!({})).await;
    let first = text(&d).to_string();
    let shown = first.lines().filter(|l| l.contains(" | Name ")).count();
    assert!(first.contains(&format!("[+ {} more rows of this table; ", 1500 - shown)), "{first}");
    let after = first.split("\"After the table\" ").nth(1).and_then(|r| r.split([';', ']']).next()).unwrap_or_else(|| panic!("{first}"));
    let section = h.ok("observe", json!({"cursor": after})).await;
    assert!(text(&section).starts_with("## After the table\nAFTER"), "{section}");
    let mut lines: Vec<String> = Vec::new();
    loop {
        let t = text(&d);
        assert!(serde_json::to_string(t).unwrap().len() <= 8192 + 256, "within the default budget: {}", t.len());
        let own: Vec<&str> = t.lines().filter(|l| !l.starts_with("[+ ")).collect();
        lines.extend(own.iter().map(|l| l.to_string()));
        let Some(c) = d.get("cursor").cloned() else { break };
        assert_eq!(d["truncated"], true);
        assert!(t.contains(&format!("observe with cursor {}]", c.as_str().unwrap())), "{t}");
        d = h.ok("observe", json!({"cursor": c})).await;
        if let Some(c) = d.get("cursor") {
            let at: u64 = c.as_str().unwrap().split('+').nth(1).unwrap().parse().unwrap();
            assert_eq!(d["omitted"], 1506 - at, "{c}");
        }
    }
    assert_eq!(lines.len(), 1506, "heading, header, 1500 rows, two sections");
    assert!((0..1500).all(|i| lines[i + 2] == format!("{i} | Name {i}")), "no row twice, none missing");
    // A page view is not a base for changes, and a cursor ends with its page.
    let since = d["revision"].as_str().unwrap().to_string();
    assert_eq!(code(&h.call("observe", json!({"view": "delta", "since": since})).await), "stale_view");
    h.go("tile").await;
    assert_eq!(code(&h.call("observe", json!({"cursor": after})).await), "stale_view");
    h.close().await;
}

/// R2: the record views list controls, headings and messages by design. With
/// the switch they say how many texts that leaves out, and what shows them.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn record_views_say_what_they_leave_out() {
    let h = H::page_view().await;
    h.go("page").await;
    for view in ["semantic", "structure"] {
        let d = h.ok("observe", json!({"view": view, "maxBytes": 32768})).await;
        assert!(d["leftOut"]["texts"].as_u64().is_some_and(|n| n >= 8), "{d}");
        assert_eq!(d["leftOut"]["see"], json!({"view": "page"}), "{d}");
        h.ok("observe", d["leftOut"]["see"].clone()).await;
    }
    h.go("tile").await;
    let d = h.ok("observe", json!({"view": "semantic", "scope": {"role": "button"}})).await;
    assert!(d.get("leftOut").is_none(), "nothing is left out of a button: {d}");
    // The depth limit leaves texts out too, and the count follows the page
    // even when the records stay as they were.
    h.go("odd").await;
    let main = json!({"css": "main"});
    let d = h.ok("observe", json!({"view": "structure", "depth": 0, "scope": main})).await;
    assert_eq!(d["leftOut"]["texts"], 2, "the note and the button: {d}");
    let before = h.ok("observe", json!({"view": "semantic", "scope": main})).await;
    assert_eq!(before["leftOut"]["texts"], 1, "{before}");
    let gone = json!({"kind": "click", "target": {"role": "button", "name": "Remove the note"}});
    h.ok("act", gone.clone()).await;
    h.ok("act", gone).await;
    let after = h.ok("observe", json!({"view": "semantic", "scope": main})).await;
    assert!(after.get("leftOut").is_none(), "{after}");
    // A paragraph with a label's words is not the label, and text kept from
    // assistive software is drawn all the same.
    for view in ["semantic", "structure"] {
        let d = h.ok("observe", json!({"view": view, "scope": {"css": "section"}})).await;
        assert_eq!(d["leftOut"]["texts"], 2, "{d}");
    }
    // What a field of the page's own shows when its record has no value, stars,
    // a text that reads like the name of something else, and a list that is
    // kept from assistive software. An item's dot is not a text.
    let d = h.ok("observe", json!({"view": "semantic", "scope": {"css": "article"}})).await;
    assert_eq!(d["leftOut"]["texts"], 6, "California, the stars, 0, Zero, the item and the list: {d}");
    h.close().await;
}

/// A box without a role is known by its words: once they change, its handle is
/// refused before anything is sent.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_handle_is_stale_once_its_words_changed() {
    let h = H::page_view().await;
    h.go("tile").await;
    let d = h.read().await;
    let tile = handle(text(&d), "clickable \"Order 17\"").unwrap();
    h.ok("act", json!({"kind": "click", "target": {"name": "Swap", "role": "button"}})).await;
    let o = h.call("act", json!({"kind": "click", "target": {"ref": tile}})).await;
    assert_eq!((code(&o), o.effect), ("stale_ref", Effect::None), "{}", show(&o));
    let d = h.read().await;
    assert_eq!(d["title"], "S13b", "nothing was clicked: {d}");
    let tile = handle(text(&d), "clickable \"Order 42\"").unwrap();
    h.ok("act", json!({"kind": "click", "target": {"ref": tile}})).await;
    assert_eq!(h.read().await["title"], "opened Order 42");
    h.close().await;
}

/// Cases the review of this view found. Each line says what the element is, its
/// handle dies with what the line said, and nothing in a field is dropped.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn what_a_line_says_holds_for_its_handle_and_its_field() {
    let h = H::page_view().await;
    h.go("odd").await;
    let d = h.read().await;
    let page = text(&d);
    // An open list keeps its choices and its button, each with a handle.
    for words in ["button \"Clear\"", "option \"Jane\"", "option \"Joe\"", "Person"] {
        assert!(handle(page, words).is_some(), "{words}: {page}");
    }
    assert!(page.contains("Pick one") && page.contains("listbox \"People\"]"), "{page}");
    // A label stays when its field has no line, and is the field's name when it has.
    assert!(page.contains("Left label"), "{page}");
    assert!(page.contains("textbox \"Quantity requested\" not drawn]"), "{page}");
    assert_eq!(page.matches("Quantity requested").count(), 1, "{page}");
    let part = h.ok("observe", json!({"scope": {"css": "label[for=see]"}})).await;
    assert_eq!(text(&part), "Quantity requested", "the field is not in this part: {part}");
    // A hint of any length leaves the next line within reach.
    let mut c = h.ok("observe", json!({"maxBytes": 512})).await;
    let mut all = text(&c).to_string();
    while let Some(k) = c.get("cursor").cloned() {
        c = h.ok("observe", json!({"cursor": k, "maxBytes": 8192, "maxNodes": 1})).await;
        all.push_str(text(&c));
    }
    assert!(all.contains("hint hint") && all.contains("After the hint"), "{all}");
    // The words changed, though role and name did not.
    let (group, button) = (handle(page, "\"Order 17\"").unwrap(), handle(page, "shows \"Bin 17\"").unwrap());
    // Text the accessibility tree does not have, and text beyond what it keeps.
    let (half, end) = (handle(page, "\"Row Order 17\"").unwrap(), handle(page, "] word word").unwrap());
    // And a control that has no name but the text drawn in it.
    let tray = handle(page, "button \"Tray 17\"").unwrap();
    for swap in ["Swap", "Swap half", "Swap end", "Swap tray"] {
        h.ok("act", json!({"kind": "click", "target": {"role": "button", "name": swap}})).await;
    }
    for r in [group, button, half, end, tray] {
        let o = h.call("act", json!({"kind": "click", "target": {"ref": r}})).await;
        assert_eq!((code(&o), o.effect), ("stale_ref", Effect::None), "{}", show(&o));
    }
    let d = h.read().await;
    assert_eq!(d["title"], "S13b");
    // What the lines say now can be used, text of any length included.
    let r = handle(text(&d), "\"Row Order 42\"").unwrap();
    h.ok("act", json!({"kind": "click", "target": {"ref": r}})).await;
    assert_eq!(h.read().await["title"], "opened Row Order 42");
    // Lists one in the other, each with a long name: every line fits an answer.
    assert!(all.contains("button \"Innermost\"") && all.contains("After the nested lists"), "{all}");
    // A row with more cells than a line has room for is still one row.
    let wide = h.ok("observe", json!({"scope": {"css": "#wide"}, "maxBytes": 4096})).await;
    let shown = text(&wide).lines().filter(|l| l.contains(".39")).count();
    assert!(text(&wide).contains(&format!("[+ {} more rows of this table; ", 60 - shown)), "{wide}");
    assert!(text(&wide).lines().next().unwrap().contains("c0.0 | c0.1 | c0.2"), "{wide}");
    // And one whose cell holds lines of its own, here those of a frame.
    let tall = h.ok("observe", json!({"scope": {"css": "#tall"}, "maxNodes": 50})).await;
    assert!(text(&tall).starts_with("r0\n[f"), "{tall}");
    assert!(text(&tall).contains("[+ the rest of this row and 3 more rows of this table; "), "{tall}");
    h.close().await;
}

/// What is drawn without being in the document, and what a line says besides a
/// name. Found by the fourth review.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn what_the_browser_adds_is_read_and_an_address_binds_a_handle() {
    let h = H::page_view().await;
    h.go("drawn").await;
    let d = h.read().await;
    let page = text(&d);
    for line in ["Rate 12%", "$400 per year", "Step 7: Mix", "Step 8: Bake"] {
        assert!(page.lines().any(|l| l == line), "{line}: {page}");
    }
    assert!(page.contains("\"Rating\" = \"★★★☆☆\"") && page.contains("\"Weight\" = \"57\" shows \"57 lb\""), "{page}");
    // A chosen file, a part of a picture, a label in a list.
    for words in ["button \"Receipt\" = \"receipt.pdf\"]", "link \"North\" /north]", "listbox \"Open here\"] Mugs\n"] {
        assert!(page.contains(words), "{words}: {page}");
    }
    // An open list tells its choice, but not where values are withheld.
    assert!(page.contains("option \"Medium\" selected]") && page.contains("listbox \"Framed size\" value withheld]"), "{page}");
    assert_eq!(page.matches("option \"Medium\"").count() - 1, page.matches("option \"Medium\"]").count(), "{page}");
    // Generated text is not in the name of this button.
    let s = h.ok("observe", json!({"view": "semantic", "scope": {"css": "section"}})).await;
    assert_eq!(s["leftOut"]["texts"], 1, "{s}");
    // Chrome's own summary opens and closes.
    let r = handle(page, "button \"Details\" collapsed").unwrap();
    h.ok("act", json!({"kind": "click", "target": {"ref": r}})).await;
    let d = h.read().await;
    assert!(text(&d).contains(" expanded]\nRecipe\n"), "{d}");
    // A new token in an address is no other place. Another path is.
    let of = |w: &str| handle(text(&d), w).unwrap();
    let (order, link, gear) = (of("button \"Order 17\""), of("link \"Show\" /apple"), of("titled \"Delete 17\""));
    h.ok("act", json!({"kind": "click", "target": {"role": "button", "name": "New token"}})).await;
    h.ok("act", json!({"kind": "click", "target": {"ref": link}})).await;
    assert_eq!(h.read().await["title"], "went to /apple");
    h.ok("act", json!({"kind": "click", "target": {"role": "button", "name": "Swap"}})).await;
    for r in [order, link, gear] {
        let o = h.call("act", json!({"kind": "click", "target": {"ref": r}})).await;
        assert_eq!((code(&o), o.effect), ("stale_ref", Effect::None), "{}", show(&o));
    }
    h.close().await;
}

/// R5: a handle lasts as long as what its line said, and no shorter.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_handle_lasts_as_long_as_what_its_line_said() {
    let h = H::page_view().await;
    h.go("same").await;
    let d = h.read().await;
    let of = |w: &str| handle(text(&d), w).unwrap_or_else(|| panic!("{w}: {d}"));
    // A tooltip no line shows, a tick beside a name, a token in an address, a
    // box that opens, a word that is marked.
    let stay = [
        "button \"Inbox\"",
        "clickable \"Reports\"",
        "button \"Star this\"",
        "link \"Apple\"",
        "button \"Delivery\" shows \"Shipping\"",
        "button \"Find\"",
    ];
    let mut stay = stay.map(of).to_vec();
    // An element nobody sees between two digits, and the tooltip of a symbol
    // that the line tells by its label.
    stay.extend(["button \"Ticket\" shows \"Seat 12\"", "clickable \"⚙\" titled \"Alerts\""].map(of));
    // Words between other spaces, with and without a space character. A text
    // where there was none. Another symbol where there is no name.
    let go = ["button \"Pay\" shows \"Invoice 1 23 USD\"", "button \"Book\" shows \"1 23\"", "button \"Review\"", "clickable \"🗑\""];
    let mut go = go.map(of).to_vec();
    // No space where nobody sees what stands between. A number that a stylesheet counts.
    go.extend(["button \"Total\" shows \"Sum 123 USD\"", "button \"Open\" shows \"Order…17: Show the details"].map(of));
    h.ok("act", json!({"kind": "click", "target": {"role": "button", "name": "Small things"}})).await;
    for r in stay.iter().chain(&go) {
        h.ok("act", json!({"kind": "click", "target": {"ref": r}})).await;
    }
    h.ok("act", json!({"kind": "click", "target": {"role": "button", "name": "Other things"}})).await;
    for r in &stay {
        h.ok("act", json!({"kind": "click", "target": {"ref": r}})).await;
    }
    for r in &go {
        let o = h.call("act", json!({"kind": "click", "target": {"ref": r}})).await;
        assert_eq!((code(&o), o.effect), ("stale_ref", Effect::None), "{}", show(&o));
    }
    h.close().await;
}

/// R5: the line and its handle come from one reading of the element, so nothing
/// that only the drawn page has can come between them. Found by the last review
/// of this view, and what its fixes could have broken.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_handle_is_checked_by_writing_its_line_again() {
    let h = H::page_view().await;
    h.go("told").await;
    let d = h.read().await;
    let of = |w: &str| handle(text(&d), w).unwrap_or_else(|| panic!("{w}: {d}"));
    // The tooltip reads the same. A card stays what it is when a field in it is
    // typed in, a frame in it ticks, or a box beside its long text is ticked.
    let stay = [of("titled \"Delete 17\""), of("] Order 17"), of("] Upload"), card(text(&d), "checkbox \"Keep\"")];
    // A sign, a space, a cell: what the page shows is another text.
    let go = ["clickable \"€20\"", "\"Dot\" shows \"123\"", "\"Tiny\" shows \"123\"", "\"Before\" shows \"123 USD\"", "] Bay 1 | 2 mugs"]
        .map(of);
    // Read on its own, where the field of its label is not shown, a card is the
    // same one.
    let part = h.ok("observe", json!({"scope": {"css": "#card"}})).await;
    assert!(text(&part).contains(&format!("[{} clickable]", stay[1])) && text(&part).contains("Gift wrap"), "{part}");
    h.ok("act", json!({"kind": "check", "target": {"role": "checkbox", "name": "Keep"}})).await;
    h.ok("act", json!({"kind": "click", "target": {"role": "button", "name": "Small things"}})).await;
    for r in stay.iter().chain(&go) {
        h.ok("act", json!({"kind": "click", "target": {"ref": r}})).await;
    }
    h.ok("act", json!({"kind": "click", "target": {"role": "button", "name": "Other things"}})).await;
    for r in &go {
        let o = h.call("act", json!({"kind": "click", "target": {"ref": r}})).await;
        assert_eq!((code(&o), o.effect), ("stale_ref", Effect::None), "{}", show(&o));
    }
    h.close().await;
}

/// R1, R2, R4, R5: the places where a line and its handle, or the whole page and a
/// part of it, once said different things.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_line_its_handle_and_a_part_of_the_page_agree() {
    let h = H::page_view().await;
    h.go("edges").await;
    let d = h.read().await;
    let page = text(&d);
    for words in [
        // A message without content parts no number.
        "clickable \"Pay 123 USD\"]",
        "clickable \"Buy 123 USD\"]",
        "clickable] A \\| B | C",
        // Two labels are left out only if they are the name together, and "1 99"
        // is not its "199".
        "Pay 1 99 USD Was 1 99 USD [e",
        "checkbox \"Pay 199 USD Was 1 99 USD\"",
        // A choice that is named by a paragraph with a card number in it.
        "options (\"Blue\", \"Keep on file\" shows \"Red\")",
        // Its author names the button and not the price in it.
        "button \"Show\"] Buy [image \"Price 17\"]",
        // A name that says both does not say which is drawn.
        "button \"From 17 to 42\"] Now [image \"17\"]",
        "button \"Monthly or yearly\" shows \"Monthly\"]",
        // Whoever made the name, and whatever draws the words.
        "button \"Switch between Weekly and Daily\" shows \"Weekly\"]",
        "button \"Light or Dark\" shows \"Light\"]",
        "button \"Mute or unmute\" shows \"Mute\"]",
        "Post [e",
        "combobox \"Seat\" = \"Window seat\" shows \"12A\" options (\"Window seat\" shows \"12A\", \"Window seat\" shows \"15A\")",
        "option \"Aisle seat\" shows \"12C\"]",
        "option \"15C\"]",
        // What a list draws, or else the name of its choice.
        "combobox \"Paid by\" = \"Card\" options (\"Cash\", \"Keep on file\" shows \"Card\")",
        "combobox \"Method\" = \"Keep on file\" expanded]",
    ] {
        assert!(page.contains(words), "{words}: {page}");
    }
    assert!(!page.contains("SECRET"), "{page}");
    // And once only, if it is the name.
    assert_eq!((page.matches("First").count(), page.matches("second").count()), (1, 1), "{page}");
    // Which choice is chosen in a frame is withheld, and no choice reads
    // otherwise for being the chosen one.
    for l in ["Country\" value withheld options (\"Italy\", \"Poland\")", "Size\" value withheld options (\"Small\", \"Medium\")"] {
        assert_eq!(page.matches(l).count(), 2, "{l}: {page}");
    }
    // A card has the words of a label whether its field is read too or not, and
    // is the same card in both.
    let bag = card(page, "] Bag Wrap1 [");
    let part = h.ok("observe", json!({"scope": {"css": "#bag"}})).await;
    let line = page.lines().find(|l| l.contains("] Bag ")).expect("found above");
    assert_eq!(text(&part).lines().next(), Some(line), "{part}");
    let of = |w: &str| handle(page, w).unwrap_or_else(|| panic!("{w}: {page}"));
    let own = of("\"Order 17\"");
    // Only the part of a long tooltip that a line has counts.
    let long = of("clickable \"✎\" titled");
    let marks = ["\"Pay 123 USD\"", "\"Buy 123 USD\"", "] A \\| B | C", "clickable \"⚙\"", "button \"Show\"", "\"From 17", "\"Monthly or"];
    let go: Vec<String> = marks.map(of).into_iter().chain([card(page, "] Pickup [")]).collect();
    h.ok("act", json!({"kind": "click", "target": {"role": "button", "name": "Small things"}})).await;
    for r in go.iter().chain([&bag, &own, &long]) {
        h.ok("act", json!({"kind": "click", "target": {"ref": r}})).await;
    }
    // Who gave the name makes no difference to a line that reads the same.
    let again = h.read().await;
    assert_eq!(handle(text(&again), "\"Order 17\""), Some(own), "{again}");
    h.ok("act", json!({"kind": "click", "target": {"role": "button", "name": "Other things"}})).await;
    for r in &go {
        let o = h.call("act", json!({"kind": "click", "target": {"ref": r}})).await;
        assert_eq!((code(&o), o.effect), ("stale_ref", Effect::None), "{}", show(&o));
    }
    h.close().await;
}

/// R1, R2, R4, R5, R7: what a browser draws from an attribute, what is typed in a
/// field that its author calls a button, and names longer than a mark.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_caption_is_said_unless_it_is_a_secret() {
    let h = H::page_view().await;
    h.go("captions").await;
    let d = h.read().await;
    let page = text(&d);
    for words in [
        // A caption drawn as dots, or called a code by its author.
        "button \"Reveal code\" protected]",
        "button without a name, perhaps for \"Captions\" protected]",
        "button \"Copy code\" protected]",
        "button \"Framed code\" protected]",
        "button \"Next\" shows \"Onward\"]",
        // That a button has to do with a password is no secret.
        "button \"Reset password\"]",
        "link \"Open invoice\" shows \"Order 217\"]",
        "button \"Go\" shows \"Submit\"]",
        // A name that is too long is cut, and hides nothing.
        "…\" shows \"Pay $120\"]",
        "…\"] Agree",
        // Capitals count, but for those of a stylesheet.
        "combobox \"Power\" = \"5 mW\" shows \"5 MW\" options (\"5 mW\", \"5 mW\" shows \"5 MW\")",
        "combobox \"Size\" = \"SMALL MW\" options (",
        "textbox \"5 MW\" placeholder \"5 mW\"]",
        // Pieces of one text are one word, in a choice also those on two lines.
        "combobox \"Invoice\" = \"Order123\" shows \"Order 123\" options (\"Order123\" shows \"Order 123\", \"Bill\" shows \"Order 1 23\")",
        "button \"Ship 123\" shows \"Send\"]",
        "button \"Ship 1 23\" shows \"Send\"]",
        // What is typed or chosen is drawn, whatever its author calls the field.
        "button \"Notes\" = \"typed in an area\"]",
        "button \"Plain\" = \"typed in a line\"]",
        "button \"Pick\" = \"two\" options (\"one\", \"two\")]",
        "listbox \"Take\" = \"four\" options (\"three\", \"four\")]",
        // The value 1 is not said by "12".
        "spinbutton \"Count\" = \"1\"] 12 [",
    ] {
        assert!(page.contains(words), "{words}: {page}");
    }
    assert!(!page.contains("SECRET"), "{page}");
    // The choices that have no room are counted.
    let many = page.lines().find_map(|l| l.split("combobox \"Many\"").nth(1)).expect("the last list");
    assert!(many.len() < 2600, "{many}");
    let listed = many.split(" options (").nth(1).unwrap_or_else(|| panic!("no choices: {page}")).matches("\", \"").count() + 1;
    assert!(listed < 20 && many.contains(&format!(", + {} more)", 20 - listed)), "{listed}: {many}");
    // A handle does not outlive the caption.
    let of = |w: &str| handle(page, w).unwrap_or_else(|| panic!("{w}: {page}"));
    let go = ["\"Order 217\"", "\"Pay $120\"", "] Agree"].map(of);
    h.ok("act", json!({"kind": "click", "target": {"role": "button", "name": "Other things"}})).await;
    for r in &go {
        let o = h.call("act", json!({"kind": "click", "target": {"ref": r}})).await;
        assert_eq!((code(&o), o.effect), ("stale_ref", Effect::None), "{}", show(&o));
    }
    h.close().await;
}

/// R1, R2, R4, R5: an open list shows its choices whatever its author calls it, and
/// a record view counts what it does not say of captions, hints and choices.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_open_list_shows_its_choices() {
    let h = H::page_view().await;
    h.go("choices").await;
    let d = h.read().await;
    let page = text(&d);
    for words in [
        "option \"London\"]",
        "option \"Paris\" selected]",
        "option \"Tokyo\"]",
        "option \"Left\"]",
        "option \"Starboard\" shows \"Right\" selected]",
        // Not in the browser's tree, but on the page.
        "option \"Red\"",
        "option \"Blue\" selected]",
        "[textbox without a name",
        "= \"kept out\"]",
        // A closed one that its author calls a button.
        "button \"Every\" = \"Week\" options (\"Day\", \"Week\", \"Month\")]",
        // Which one is chosen in a frame is withheld.
        "menu value withheld]",
        "option \"Framed one\"]",
        "option \"Framed two\"]",
        "textbox \"Amount\" placeholder \"€\"]",
        "textbox \"Key\" protected placeholder \"••••\"]",
        "spinbutton \"Seats\" = \"1\"] Maximum 1,250 [",
        "Terms Terms…\"] Agree [",
    ] {
        assert!(page.contains(words), "{words}: {page}");
    }
    assert!(d.get("note").is_none(), "nothing on this page changes: {d}");
    // The captions of the long button and of "Confirm", the two hints, "5 MW",
    // "Maximum 1,250", the two choices that are named or drawn otherwise, and what the
    // browser's tree has not: red, blue and a field.
    for view in ["semantic", "structure"] {
        let left = h.ok("observe", json!({"view": view, "maxBytes": 60000})).await;
        assert_eq!(left["leftOut"]["texts"], 11, "{view}: {left}");
    }
    // What is chosen in a picker may change, as in a closed list. It is the same one.
    let pick = handle(page, "= \"Order 217\"").expect("the picker");
    h.ok("act", json!({"kind": "click", "target": {"role": "button", "name": "Change"}})).await;
    h.ok("act", json!({"kind": "click", "target": {"ref": pick}})).await;
    // Behind a dialog there are no handles, and the same words.
    h.ok("act", json!({"kind": "click", "target": {"role": "button", "name": "Cover"}})).await;
    let d = h.read().await;
    let covered = text(&d).split("[page behind the dialog]").nth(1).unwrap_or_else(|| panic!("{d}"));
    for words in ["[option \"London\"]", "[option \"Paris\" selected]", "[option \"Tokyo\"]", "[option \"Left\"]"] {
        assert!(covered.contains(words), "{words}: {covered}");
    }
    h.close().await;
}

/// R1, R2, R4, R5: what a box was scrolled past is on the page as much as the rest,
/// and where a list stands says nothing of what is chosen in it.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn what_was_scrolled_past_is_read() {
    let h = H::page_view().await;
    h.go("scrolled").await;
    let d = h.read().await;
    let page = text(&d);
    let mut from = 0;
    for words in [
        "Message one",
        "Message two",
        "Message three",
        "Message four",
        "From the right",
        "To the left",
        "Newest",
        "Older",
        "Oldest",
        "West end",
        "East end",
        "Row one",
        "Row nine",
        "# Scrolled",
    ] {
        from += page[from..].find(words).unwrap_or_else(|| panic!("{words:?} after byte {from}: {page}"));
    }
    // Scrolling leads to none of what a page puts far to the left.
    assert!(!page.contains("UNSEEN"), "{page}");
    assert_eq!(d["undrawn"], 3, "{d}");
    // The same lines, whichever is chosen and so scrolled to.
    let framed: Vec<String> = page
        .split("[end of frame")
        .take(3)
        .map(|part| {
            let list = &part[part.rfind("listbox").expect("a list")..];
            list.split(['[', '\n']).map(|m| m.split_once(" option").map_or(m, |x| x.1).trim()).collect::<Vec<_>>().join("\n")
        })
        .collect();
    assert!(framed[0].contains("Case A") && framed[0].contains("Case E"), "{page}");
    assert!(framed.iter().all(|f| *f == framed[0]), "{framed:?}");
    // The thirteen texts in the boxes, and three that are not the names of their controls.
    let left = h.ok("observe", json!({"view": "semantic", "maxBytes": 60000})).await;
    assert_eq!(left["leftOut"]["texts"], 16, "{left}");
    let of = |w: &str| handle(page, w).unwrap_or_else(|| panic!("{w}: {page}"));
    let (list, first, last) = (of("listbox \"Plan\"]"), of("option \"First\" shows \"Plan A\""), of("option \"Plan D\""));
    let gone = ["\"Delete\" shows \"Order 17\"", "\"Buy\" shows \"Mug\""].map(of);
    // The list stays the same list, scrolled or not.
    for choice in ["Plan D", "Plan B", "Plan D"] {
        h.ok("act", json!({"kind": "select", "target": {"ref": list}, "values": [choice]})).await;
    }
    // A choice that is out of sight now and has other words is another choice.
    h.ok("act", json!({"kind": "click", "target": {"role": "button", "name": "Change"}})).await;
    let o = h.call("act", json!({"kind": "click", "target": {"ref": first}})).await;
    assert_eq!((code(&o), o.effect), ("stale_ref", Effect::None), "{}", show(&o));
    h.ok("act", json!({"kind": "click", "target": {"ref": last}})).await;
    // The list that had this choice is another one too. Both of its marks say so.
    let d = h.read().await;
    let marks: Vec<&str> = text(&d).lines().filter(|l| l.contains("listbox \"Plan\"")).map(|l| l[1..].split(' ').next().unwrap()).collect();
    assert!(marks.len() == 2 && marks[0] == marks[1] && marks[0] != list, "{d}");
    h.ok("act", json!({"kind": "click", "target": {"ref": marks[0]}})).await;
    // So is a button that became transparent, or that a strip moved out of sight: as
    // long as it says the same. All of these keep their name.
    h.ok("act", json!({"kind": "click", "target": {"role": "button", "name": "Hide"}})).await;
    for r in &gone {
        h.ok("act", json!({"kind": "click", "target": {"ref": r}})).await;
    }
    assert!(text(&h.read().await).contains("did delete did buy"));
    h.ok("act", json!({"kind": "click", "target": {"role": "button", "name": "Hide"}})).await;
    h.ok("act", json!({"kind": "click", "target": {"role": "button", "name": "Swap"}})).await;
    for r in &gone {
        let o = h.call("act", json!({"kind": "click", "target": {"ref": r}})).await;
        assert_eq!((code(&o), o.effect), ("stale_ref", Effect::None), "{}", show(&o));
    }
    h.go("rows").await;
    let d = h.read().await;
    assert!(text(&d).ends_with("area scrolls up]\nRow one\nRow nine"), "{d}");
    // Content that goes on to the left, a box in a scrolled box, and what stays unseen.
    h.go("aside").await;
    let d = h.read().await;
    let lines: Vec<&str> = text(&d).lines().filter(|l| !l.contains(" scrolls ") && !l.contains("frame")).collect();
    let said = lines.iter().map(|l| l.split_once(' ').filter(|_| l.starts_with("[e")).map_or(*l, |x| x.1));
    let list = ["listbox \"Case\" value withheld] [", "option \"Case B\"]", "option \"Case C\"]", "option \"Case D\"]"];
    let buttons = ["button \"April\"]", "button \"May\"]", "button \"Latest\"]", "button \"Earlier\"]"];
    let texts = ["Oldest", "Older", "Newer", "Newest", "A long one", "A narrow one"];
    let want: Vec<&str> = buttons.into_iter().chain(texts).chain(list).chain(list).collect();
    assert!(said.clone().count() == want.len() && said.zip(&want).all(|(l, w)| l.starts_with(w)), "{d}");
    assert_eq!(d["undrawn"], 2, "{d}");
    // The window of a page that begins at the right scrolls to the left.
    for (page, want) in
        [("right", vec!["One".into(), "Two".into(), "Three".into()]), ("upright", (1..=60).map(|n| format!("Line {n}")).collect())]
    {
        h.go(page).await;
        let d = h.read().await;
        assert_eq!(text(&d).lines().collect::<Vec<_>>(), want, "{d}");
        assert_eq!(d["undrawn"], 1, "{d}");
    }
    // Where the page scrolls in its `<body>`, and where a box is drawn at twice its size.
    h.go("app").await;
    let d = h.read().await;
    let lines: Vec<&str> = text(&d).lines().filter(|l| !l.starts_with('[')).collect();
    assert_eq!(lines, ["# An app", "Its beginning", "Its middle", "Row one", "Row two", "Row three", "Row four", "Its end"], "{d}");
    h.close().await;
}

/// R1, R2, R4, R5: a page reads the same wherever its boxes are scrolled to, and its
/// handles stay. Only the sides that a box can still be scrolled to change.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_page_reads_the_same_wherever_it_is_scrolled() {
    let h = H::page_view().await;
    // The lines without their handles, and how the box scrolls before and after.
    let zones: Vec<String> = (0..40).map(|n| format!("option \"Zone {n}\"]")).collect();
    let zones: Vec<&str> = ["listbox \"Zone\" value withheld] [option \"Zone 0\"]"]
        .into_iter()
        .chain(zones[1..].iter().map(String::as_str))
        .chain(["button \"Move\"]"])
        .collect();
    let cases: [(&str, &[&str], [&str; 2], u64); 26] = [
        ("fromright", &["button \"Today\"]", "button \"Monday\"]", "button \"Move\"]"], ["left", "right"], 0),
        ("upward", &["Latest", "Later", "Early", "Earliest", "button \"Move\"]"], ["up", "down"], 0),
        ("wrapped", &["One", "Two", "Three", "Four", "Five", "button \"Move\"]"], ["up", "down"], 0),
        ("holder", &["button \"First\"]", "button \"Last\"]", "button \"Move\"]"], ["down", "up"], 0),
        ("cut", &["Here", "button \"Move\"]"], ["down", "up"], 3),
        ("apart", &["Start", "End", "button \"Move\"]", "button \"Review\" shows \"Current\"]"], ["down", "up"], 1),
        (
            "framed",
            &[
                "listbox \"Size\" value withheld] [option \"S\"]",
                "option \"M\"]",
                "option \"L\"]",
                "option \"XL\"]",
                "option \"XXL\"]",
                "Near",
                "button \"Move\"]",
            ],
            ["", ""],
            1,
        ),
        ("placed", &["button \"Move\"]", "button \"Next\"]"], ["", ""], 0),
        ("parked", &["In sight", "Far below", "button \"Move\"]"], ["", ""], 3),
        // Nothing that a person can see may be missing where a page is made in a way that
        // does not say plainly what they can see.
        ("both", &["Order", "Delivery Friday", "button \"Move\"]"], ["", ""], 0),
        ("boxed", &["Welcome", "button \"Move\"]"], ["", ""], 1),
        ("locked", &["In sight", "button \"Move\"]", "Far below"], ["", ""], 0),
        ("two", &["Inside", "Its end", "button \"Move\"]", "Far below"], ["down", "down"], 0),
        ("lockedwide", &["Data table", "Selected 3 [button \"Review\"]", "button \"Move\"]"], ["right", "right"], 0),
        ("lockedhigh", &["button \"Move\"]", "Order", "Its end"], ["", ""], 0),
        ("lockedlow", &["Inside", "In sight [button \"Move\"]"], ["", ""], 0),
        (
            "zero",
            &["Payment pending", "Sent", "Order", "Last step", "Cookies", "Paid", "button \"Move\"]"],
            ["downdowndownright", "downdowndownright"],
            11,
        ),
        ("depth", &["First", "Last", "button \"Move\"]"], ["down, right", "up, down, right"], 0),
        ("lockedaside", &["Order [button \"Move\"]"], ["", ""], 0),
        (
            "drafts",
            &[
                "area may scroll]",
                "area may scroll]",
                "textbox \"Long\" value withheld]",
                "area may scroll]",
                "textbox \"Short\" value withheld]",
                "combobox \"Decision\" value withheld]",
                "area may scroll]",
                "combobox \"Answer\" value withheld options (\"No\", \"Not approved at all\") collapsed]",
                "area may scroll]",
                "combobox \"Reply\" value withheld options (\"No\", \"Not approved at all\") collapsed]",
                "area may scroll]",
                "slider \"Volume\" value withheld] Loud enough",
                "button \"Move\"]",
            ],
            ["", ""],
            0,
        ),
        ("root", &["Article", "button \"Move\"]", "Privacy settings"], ["", ""], 0),
        (
            "over",
            &[
                "Payment due [button \"Confirm\"]",
                "button \"Move\"]",
                "Saved",
                "Menu",
                "dialog over the page]",
                "Sure? [button \"Yes\"]",
                "end of dialog]",
            ],
            ["", ""],
            2,
        ),
        ("turned", &["Today", "Yesterday", "Monday", "button \"Invoice\"]", "button \"Move\"]", "Far side"], ["downright", "upright"], 0),
        ("tilted", &zones, ["", ""], 0),
        ("margins", &["Free delivery", "Next to it", "button \"Both rows\"] | One", "Two", "button \"Move\"]"], ["", ""], 1),
        (
            "frames",
            &[
                "A page",
                "Its end",
                "area may scroll]",
                "area may scroll]",
                "A box",
                "Its end",
                "textbox \"Note\" value withheld]",
                "button \"Move\"]",
            ],
            ["down", "down"],
            0,
        ),
    ];
    for (kind, want, ways, undrawn) in cases {
        h.go(&format!("reach?kind={kind}")).await;
        let mut first: Vec<String> = Vec::new();
        for way in ways {
            let d = h.read().await;
            let (mut lines, mut scrolls) = (Vec::new(), String::new());
            for l in text(&d).replace(" focused]", "]").lines().filter(|l| !l.contains("frame")) {
                match l.split_once(" area scrolls ") {
                    Some((_, to)) => scrolls += to.trim_end_matches(']'),
                    None => lines.push(l.to_string()),
                }
            }
            let is_ref = |r: &str| r.strip_prefix('e').is_some_and(|n| n.parse::<u32>().is_ok());
            let bare = |l: &String| {
                let marks: Vec<&str> = l.split('[').map(|m| m.split_once(' ').filter(|(r, _)| is_ref(r)).map_or(m, |x| x.1)).collect();
                marks.join("[").trim_start_matches('[').to_string()
            };
            assert_eq!(lines.iter().map(bare).collect::<Vec<_>>(), want, "{kind}: {d}");
            assert_eq!((scrolls.as_str(), d["undrawn"].as_u64().unwrap_or(0)), (way, undrawn), "{kind}: {d}");
            if kind == "placed" {
                // No click works on a page that scrolls to the left (issue #45).
                break;
            }
            if kind == "over" {
                // Nor outside a popover as long as it is open (issue #46).
                let confirm = handle(text(&d), "button \"Confirm\"").expect("a button");
                h.ok("act", json!({"kind": "click", "target": {"ref": confirm}})).await;
                break;
            }
            // The same handles too, and each is good where it was not scrolled out of.
            if first.is_empty() {
                first = lines;
                let of = |w: &str| first.iter().find_map(|l| handle(l, w)).unwrap_or_else(|| panic!("{kind}: {d}"));
                h.ok("act", json!({"kind": "click", "target": {"ref": of("button \"Move\"")}})).await;
            } else {
                assert_eq!(lines, first, "{kind}");
                for r in first.iter().filter_map(|l| handle(l, " button ").or_else(|| handle(l, "button "))) {
                    h.ok("act", json!({"kind": "click", "target": {"ref": r}})).await;
                }
            }
        }
    }
    h.close().await;
}

/// R5: a handle that was offered as something that scrolls moves that and nothing else.
/// Other handles still move the nearest box around them.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_scroll_handle_moves_what_its_line_named() {
    let h = H::page_view().await;
    h.go("movers").await;
    // Another view may have given out a handle before, for what it is and not to scroll it.
    h.ok("observe", json!({"view": "structure"})).await;
    let d = h.read().await;
    let page = text(&d);
    let of = |w: &str| handle(page, w).unwrap_or_else(|| panic!("{w}: {page}"));
    let (change, inbox, body) = (of("button \"Change\""), of("log \"Inbox\" scrolls down"), of("area scrolls down"));
    let scroll = |r: &str| json!({"kind": "scroll", "target": {"ref": r}, "dy": 150});
    // A `<body>` that scrolls in a window that does not.
    h.ok("act", scroll(&body)).await;
    h.ok("act", scroll(&inbox)).await;
    let d = h.read().await;
    assert!(text(&d).contains("area scrolls up, down]\nOldest") && text(&d).contains("log \"Inbox\" scrolls up, down]"), "{d}");
    // The list has no more to scroll to: its handle does not move the page instead. It is
    // still the same list, and how much is in it could tell something of a withheld value.
    h.ok("act", json!({"kind": "click", "target": {"ref": change}})).await;
    h.ok("act", scroll(&inbox)).await;
    assert_eq!(h.read().await["title"], "S13b");
    h.ok("act", scroll(&change)).await;
    assert_eq!(h.read().await["title"], "at 150");
    h.close().await;
}

/// And what it is to bring into view is found in it alone, even if something of the
/// same name is in sight beside it.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_scroll_handle_finds_what_is_in_its_box() {
    let h = H::page_view().await;
    h.go("finders").await;
    let d = h.read().await;
    let page = text(&d);
    let of = |w: &str| handle(page, w).unwrap_or_else(|| panic!("{w}: {page}"));
    let (inbox, older, archive) = (of("log \"Inbox\" scrolls down]"), of("button \"Older\""), of("button \"Archive\""));
    let missing = json!({"role": "button", "name": "Missing"});
    let frame = page
        .split_once(" frame about:]")
        .and_then(|(_, in_it)| handle(in_it, "area scrolls down]"))
        .unwrap_or_else(|| panic!("the first frame: {page}"));
    let to = |r: &str, to: Value| json!({"kind": "scroll", "target": {"ref": r}, "to": to});
    for elsewhere in [&archive, &older] {
        let o = h.call("act", to(&inbox, json!({"ref": elsewhere}))).await;
        assert_eq!((code(&o), o.effect), ("not_found", Effect::None), "{}", show(&o));
    }
    // A search leaves a box where it is that is locked at the moment.
    let note = page.rsplit_once("area may scroll]\nNotes").and_then(|(before, _)| before.rsplit_once('[')).expect("a handle").1.trim();
    h.ok("act", json!({"kind": "click", "target": {"ref": of("button \"Hold\"")}})).await;
    let o = h.call("act", to(note, missing)).await;
    assert_eq!(code(&o), "not_found", "{}", show(&o));
    assert_eq!(h.read().await["title"], "S13b");
    // It stands in a box of its own there, which is moved too.
    let d = h.ok("act", to(&inbox, json!({"role": "button", "name": "Older"}))).await;
    assert!(d["found"].is_object() && d["found"]["nodes"][0]["ref"] != json!(older), "{d}");
    // With two of them in the box only those are named.
    let o = h.call("act", to(&inbox, json!({"role": "button", "name": "Twice"}))).await;
    assert_eq!((code(&o), o.error.as_ref().map(|e| e.candidates.len())), ("ambiguous", Some(2)), "{}", show(&o));
    // A box does not scroll to a side where it hides what it has, neither by a distance nor
    // because the browser would to reach something. No answer says how far one went.
    let o = h.call("act", json!({"kind": "scroll", "target": {"ref": inbox}, "dx": 100, "dy": -10})).await;
    assert_eq!(o.evidence, Some(json!({"kind": "scroll"})), "{}", show(&o));
    let o = h.call("act", to(&of("group \"Steps\" scrolls right]"), json!({"role": "button", "name": "Submit"}))).await;
    assert_eq!(code(&o), "not_found", "{}", show(&o));
    // What is made on the way is found to every side.
    h.ok("act", to(&of("log \"Chat\" scrolls up]"), json!({"role": "button", "name": "Earlier"}))).await;
    h.ok("act", to(&of("group \"Days\" scrolls right]"), json!({"role": "button", "name": "Monday"}))).await;
    // What stands in a slot of a closed root too, but not in another slot of that root.
    let o = h.call("act", to(&of("log \"Rows\" scrolls down]"), json!({"ref": of("button \"Toolbar\"")}))).await;
    assert_eq!((code(&o), o.effect), ("not_found", Effect::None), "{}", show(&o));
    h.ok("act", to(&of("log \"Rows\" scrolls down]"), json!({"ref": of("button \"Slotted\"")}))).await;
    // A list goes to all its choices, whatever its stylesheet hides.
    let o = h.call("act", json!({"kind": "scroll", "target": {"ref": of("listbox \"Sizes\" scrolls down")}, "dy": 20})).await;
    assert!(o.ok, "{}", show(&o));
    // A name is looked for in the document of the box.
    h.ok("act", to(&frame, json!({"role": "button", "name": "Newer"}))).await;
    // Nor does a frame that is locked.
    h.ok("act", json!({"kind": "click", "target": {"ref": of("button \"Lock\"")}})).await;
    let o = h.call("act", json!({"kind": "scroll", "target": {"ref": frame}, "dy": 100})).await;
    assert_eq!((code(&o), o.effect), ("stale_ref", Effect::None), "{}", show(&o));
    // Nor one that only said that it may.
    h.ok("act", json!({"kind": "click", "target": {"ref": of("button \"Fix\"")}})).await;
    let o = h.call("act", json!({"kind": "scroll", "target": {"ref": note}, "dy": 20})).await;
    assert_eq!((code(&o), o.effect), ("stale_ref", Effect::None), "{}", show(&o));
    let d = h.read().await;
    let after = text(&d);
    assert!(after.contains("log \"Inbox\" scrolls up, down]") || after.contains("log \"Inbox\" scrolls up]"), "{after}");
    assert!(after.contains("area scrolls up]\nThread") && after.contains("log \"Rows\" scrolls up"), "{after}");
    assert!(after.contains("listbox \"Sizes\" scrolls up") && !after.contains("Moved aside") && !after.contains("Submit"), "{after}");
    assert!(after.contains("button \"Earlier\"]") && after.contains("button \"Monday\"]"), "{after}");
    h.close().await;
}

/// What a person cannot scroll stays where it is, in the pages around a frame too. What
/// can only be seen by moving that is not found, and all else is brought into sight.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn nothing_moves_that_a_person_could_not_move() {
    let h = H::page_view().await;
    h.go("reveal").await;
    let d = h.read().await;
    let page = text(&d);
    let to = |list: &str, name: &str| {
        let list = handle(page, &format!("log \"{list}\" scrolls down]")).unwrap_or_else(|| panic!("{list}: {page}"));
        json!({"kind": "scroll", "target": {"ref": list}, "to": {"role": "button", "name": name}})
    };
    // The first is in sight already.
    for (list, name) in
        [("Near", "Here"), ("Near", "Below"), ("Mirrored", "Yesterday"), ("Edged", "Edge"), ("Placed", "Row"), ("Sunk", "Found")]
    {
        let o = h.call("act", to(list, name)).await;
        assert_eq!((code(&o), o.effect == Effect::None), ("", name == "Here"), "{name}: {}", show(&o));
    }
    for (list, name) in [("Deep", "Out"), ("Parts", "Locked")] {
        let o = h.call("act", to(list, name)).await;
        assert_eq!((code(&o), o.effect), ("not_found", Effect::Unknown), "{name}: {}", show(&o));
    }
    let d = h.read().await;
    assert_eq!(d["title"], "S13b", "{d}");
    for says in
        ["Near\" scrolls up]", "Mirrored\" scrolls up, down]", "Edged\" scrolls up, down]", "Placed\" scrolls up]", "Deep\" scrolls down]"]
    {
        assert!(text(&d).contains(says), "{says}: {d}");
    }
    h.close().await;
}

/// A frame does not scroll if the page around it says so, whatever its own page says. And
/// what can be reached is, where a box is cut off, stretched or stops only here and there.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_frame_stays_where_its_page_keeps_it() {
    let h = H::page_view().await;
    h.go("still").await;
    let d = h.read().await;
    let page = text(&d);
    let of = |w: &str| handle(page, w).unwrap_or_else(|| panic!("{w}: {page}"));
    assert_eq!(page.matches("area scrolls down]\n").count(), 2, "{page}");
    assert!(page.contains("area scrolls down]\nCalendar") && page.contains("frame about:]\nStep one"), "{page}");
    let to = |list: &str, name: &str| json!({"kind": "scroll", "target": {"ref": of(&format!("log \"{list}\" scrolls"))}, "to": {"role": "button", "name": name}});
    let o = h.call("act", to("Inner", "Deeper")).await;
    assert_eq!((code(&o), o.effect), ("not_found", Effect::Unknown), "{}", show(&o));
    for (list, name) in [("Cut", "Pay"), ("Deals", "Third"), ("Items", "Last")] {
        let o = h.call("act", to(list, name)).await;
        assert!(o.ok && o.effect == Effect::Dispatched, "{name}: {}", show(&o));
    }
    // One that is stopped only now takes its handle with it.
    let calendar =
        page.split_once("area scrolls down]\nCalendar").and_then(|(before, _)| before.rsplit_once('[')).expect("a handle").1.trim();
    h.ok("act", json!({"kind": "click", "target": {"ref": of("button \"Stop it\"")}})).await;
    let o = h.call("act", json!({"kind": "scroll", "target": {"ref": calendar}, "dy": 100})).await;
    assert_eq!((code(&o), o.effect), ("stale_ref", Effect::None), "{}", show(&o));
    let d = h.read().await;
    assert_eq!(d["title"], "S13b", "{d}");
    h.close().await;
}

/// R4: nothing that Schlub says of boxes, or of moving one, tells how long a withheld
/// value is.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn no_box_tells_of_a_withheld_value() {
    let h = H::page_view().await;
    let mut said = Vec::new();
    for value in ["1", "123456789012345678901234567890"] {
        h.go(&format!("grown?value={value}")).await;
        let d = h.read().await;
        let page = text(&d);
        let of = |w: &str| handle(page, w).unwrap_or_else(|| panic!("{w}: {page}"));
        // A field has its own line, and a frame that is locked cannot be scrolled.
        assert_eq!(page.matches("may scroll]").count(), 2, "{page}");
        let (details, review) = (of("region \"Details\" may scroll]"), of("region \"Review\" may scroll]"));
        // And a box that gets such a value only after its line was read.
        let later = of("region \"Later\" scrolls right]");
        h.ok("act", json!({"kind": "click", "target": {"ref": of("button \"Open it\"")}})).await;
        let mut all = vec![
            page.lines()
                .filter(|l| !l.starts_with("[end of frame"))
                .map(|l| l.split_once(' ').map_or(l, |x| x.1).to_string())
                .collect::<Vec<_>>()
                .join("\n"),
        ];
        for r in [details, review, later] {
            let o = h.call("act", json!({"kind": "scroll", "target": {"ref": r}, "dx": 120})).await;
            assert!(o.ok && o.effect == Effect::Dispatched, "{}", show(&o));
            all.push(o.evidence.as_ref().map(Value::to_string).unwrap_or_default());
            let o = h.call("act", json!({"kind": "scroll", "target": {"ref": r}, "to": {"role": "button", "name": "Missing"}})).await;
            assert_eq!(code(&o), "not_found", "{}", show(&o));
            // All but the sentence about the ID of the request.
            let e = o.error.as_ref().map(|e| (e.message.split(" The ID ").next().unwrap_or("").to_string(), e.detail.clone()));
            all.push(format!("{e:?} {:?}", o.effect));
        }
        // Nor does a search through the whole page say how many boxes there were to scroll.
        let o = h.call("act", json!({"kind": "scroll", "to": {"role": "button", "name": "Missing"}})).await;
        assert_eq!((code(&o), o.error.as_ref().and_then(|e| e.detail.clone())), ("not_found", None), "{}", show(&o));
        said.push(all);
    }
    assert_eq!(said[0], said[1]);
    h.close().await;
}

/// R1: a frame is called sandboxed when it is, whatever the browser reports of one that
/// has no address (Chrome 158 reports no origin for it, Chrome 159 that of its page).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_frame_without_an_address_is_called_what_it_is() {
    let h = H::page_view().await;
    h.go("inline").await;
    let d = h.read().await;
    let page = text(&d);
    let frames: Vec<&str> = page.lines().filter(|l| l.contains(" frame ") && !l.starts_with("[end")).collect();
    assert_eq!(frames, ["[f1 frame about:]", "[f2 frame about:]", "[f3 frame about: sandboxed]"], "{d}");
    assert!(page.contains("Written by its page"), "{d}");
    for w in ["button \"Note it\"]", "button \"See it\"]"] {
        let r = handle(page, w).unwrap_or_else(|| panic!("{w}: {page}"));
        h.ok("act", json!({"kind": "click", "target": {"ref": r}})).await;
    }
    let d = h.read().await;
    assert!(text(&d).contains("button \"Noted\"]") && text(&d).contains("button \"Seen\" focused]"), "{d}");
    h.close().await;
}

/// R1, R2: a field says what is typed in it and not what the browser makes of that,
/// and a list shows its choices as the page does, wherever they stand in it.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_field_says_what_is_typed_in_it() {
    let h = H::page_view().await;
    h.go("typed").await;
    let d = h.read().await;
    let page = text(&d);
    for words in [
        "spinbutton \"Quantity\" = \"123456789\"]",
        "spinbutton \"Weight\" = \"25 kg\"]",
        "spinbutton \"Price\" placeholder \"€\"]",
        "…\" + more: read it with extract]",
        "\"City\" = \"Bergen\" options (\"Oslo\", \"Bergen\")",
        "\"Cities\" = \"2 selected\" shows \"Lima, Quito\" options (\"Lima\", \"Quito\")",
        "option \"Nice\"]",
        "option \"Metz\"]",
        "option \"Red line\"]",
        "option \"Blue line\"]",
        "button \"Edit\" = \"Cut\" options (\"Cut\", \"Copy\")]",
        "option \"Deep one\"]",
        "option \"Deep two\"]",
    ] {
        assert!(page.contains(words), "{words}: {page}");
    }
    assert!(d.get("undrawn").is_none(), "{d}");
    h.ok("act", json!({"kind": "click", "target": {"role": "button", "name": "Cover"}})).await;
    let d = h.read().await;
    let covered = text(&d).split("[page behind the dialog]").nth(1).unwrap_or_else(|| panic!("{d}"));
    for words in ["[option \"Deep one\"]", "[option \"Deep two\"]", "= \"Lima, Quito\"", "[option \"Metz\"]"] {
        assert!(covered.contains(words), "{words}: {covered}");
    }
    h.close().await;
}

/// R1, R2: what a label shows is left to its field's name only if that says it.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_label_is_shown_unless_the_name_of_its_field_says_it() {
    let h = H::page_view().await;
    h.go("told").await;
    let d = h.read().await;
    let page = text(&d);
    for words in [
        "Pay 1 23 USD [e",
        "checkbox \"Use 5 MW\" unchecked] Use 5 mW",
        // The browser's own name of this one is "Cost 199".
        "unchecked] Cost 1 99",
        "checkbox \"I agree to the rules\" unchecked] [e",
        "clickable \"rules\"]",
        // A mark beside a text is not dropped for it.
        "clickable] Upload [progressbar \"Sent\" = \"40\"]",
    ] {
        assert!(page.contains(words), "{words}: {page}");
    }
    assert_eq!(page.matches("I agree").count(), 1, "{page}");
    h.close().await;
}

/// R1, R2, R4: texts that are easily said twice, or not at all.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_text_is_said_once_or_counted() {
    let h = H::page_view().await;
    h.go("same").await;
    let d = h.read().await;
    let page = text(&d);
    assert!(page.contains("checkbox \"I accept the terms.\" unchecked]") && page.contains("link \"terms\" /terms]"), "{page}");
    assert_eq!(page.matches("I accept").count(), 1, "{page}");
    assert!(page.contains("button \"Bake\" shows \"Step 1: Bake\" collapsed]"), "{page}");
    // A name of its own is not the sentence beside it, if only by a space.
    assert!(page.contains("checkbox \"Pay 12 3 USD today.\" unchecked] Pay 1 23 USD [e"), "{page}");
    assert!(page.contains("link \"Read\" shows \"to pay monthly\""), "{page}");
    assert!(page.contains("button \"Backup\" shows \"⚠ Backup\" collapsed]"), "{page}");
    let s = h.ok("observe", json!({"view": "structure", "scope": {"css": "nav"}})).await;
    assert_eq!(s["leftOut"]["texts"], 1, "a group named otherwise than it is labelled: {s}");
    // The groups of a list tell its choices apart, also where the chosen one is
    // withheld.
    let trip = page.split("listbox \"Trip\" value withheld]").nth(1).unwrap_or_else(|| panic!("{page}"));
    let words: Vec<&str> = ["Outbound", "option \"London\"]", "Return", "option \"London\"]"].to_vec();
    let mut rest = trip;
    for w in words {
        rest = rest.split_once(w).unwrap_or_else(|| panic!("{w}: {page}")).1;
    }
    // The records of the other views have neither groups nor a chosen file.
    for (scope, texts) in [("form", 2), ("#photo", 1)] {
        let s = h.ok("observe", json!({"view": "semantic", "scope": {"css": scope}})).await;
        assert_eq!(s["leftOut"]["texts"], texts, "{scope}: {s}");
    }
    h.close().await;
}

/// R7: sizes no ordinary page has are answered in time and within the budget,
/// and the answer says what is missing.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn hostile_sizes_stay_bounded() {
    let h = H::page_view().await;
    for (kind, says) in [
        ("rows", "observe with cursor"),
        ("row", "observe with cursor"),
        ("text", "observe with cursor"),
        ("deep", "nested too deeply"),
        ("frames", "frame 199\n"),
        ("busy", "[e"),
    ] {
        h.go(&format!("large?kind={kind}")).await;
        let t = Instant::now();
        let d = h.ok("observe", json!({})).await;
        assert!(t.elapsed() < Duration::from_secs(15), "{kind} took {:?}", t.elapsed());
        let page = text(&d);
        assert!(serde_json::to_string(page).unwrap().len() <= 8192 + 256, "{kind}: {} bytes", page.len());
        // 200 frames: the limit is far down the page.
        let mut all = page.to_string();
        if kind == "frames" {
            let mut c = d.get("cursor").cloned();
            while let Some(k) = c {
                let d = h.ok("observe", json!({"cursor": k, "maxBytes": 32768})).await;
                all.push_str(text(&d));
                c = d.get("cursor").cloned();
            }
        }
        assert!(all.contains(says), "{kind}: {all}");
        if kind == "text" {
            // 5 MB of text: the page keeps 4, and says so at the end.
            let left = d["omitted"].as_u64().unwrap();
            let (rev, at) = d["cursor"].as_str().unwrap().split_once('+').unwrap();
            let last = format!("{rev}+{}", at.parse::<u64>().unwrap() + left - 1);
            let d = h.ok("observe", json!({"cursor": last})).await;
            assert!(text(&d).starts_with("[+ the rest of this page: "), "{d}");
            assert!((2090..2110).contains(&left), "4 MiB in lines of 2,000 bytes: {left}");
        }
        assert!(all.starts_with("# Large"), "{kind}: {all}");
    }
    h.close().await;
}

/// R6: without the switch the view does not exist, nothing mentions it, and
/// the default read is the one it was.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn without_the_switch_nothing_changes() {
    let h = H::start(&[]).await;
    h.go("page").await;
    let o = h.call("observe", json!({"view": "page"})).await;
    assert_eq!(code(&o), "invalid_request", "{}", show(&o));
    assert!(!show(&o).contains("structure, page") && !show(&o).contains("\"page\","), "{}", show(&o));
    assert!(!show(&o).contains("page (default)"), "{}", show(&o));
    let o = h.call("observe", json!({})).await;
    assert_eq!(code(&o), "invalid_request", "a view is still asked for: {}", show(&o));
    let d = h.ok("observe", json!({"view": "semantic"})).await;
    assert!(d.get("leftOut").is_none(), "{d}");
    assert!(h.ok("session", json!({"kind": "info"})).await.get("experiments").is_none());
    assert!(!h.ok("describe", json!({"op": "observe"})).await.to_string().contains("\"page\""));
    h.close().await;
    let h = H::page_view().await;
    h.go("page").await;
    assert_eq!(h.ok("session", json!({"kind": "info"})).await["experiments"], json!(["page-view"]));
    assert!(h.ok("describe", json!({"op": "observe"})).await.to_string().contains("\"page\""));
    h.close().await;
}

/// The same page through the library's transport, MCP and the command line.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn every_adapter_offers_the_same_page_view() {
    let h = H::page_view().await;
    h.go("tile").await;
    let by_client = text(&h.read().await).to_string();
    let (origin, url) = (h.fx.allowed_origin(), h.fx.s13b_url("tile"));
    let engine: Vec<String> = match std::env::var("SCHLUB_TEST_ENGINE") {
        Ok(e) if !e.is_empty() => vec!["--engine".into(), e],
        _ => vec![],
    };
    let (by_mcp, tools) = tokio::task::spawn_blocking(move || {
        let mut p = Command::new(exe())
            .args(["mcp", "--allow-origin", &origin, "--experiment", "page-view"])
            .args(engine)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("runs");
        let mut to = p.stdin.take().unwrap();
        let mut from = BufReader::new(p.stdout.take().unwrap()).lines();
        let mut rpc = |id: u32, method: &str, params: Value| -> Value {
            writeln!(to, "{}", json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params})).unwrap();
            loop {
                let m: Value = serde_json::from_str(&from.next().expect("an answer").unwrap()).unwrap();
                if m["id"] == id {
                    return m["result"].clone();
                }
            }
        };
        let i =
            rpc(1, "initialize", json!({"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "t", "version": "0"}}));
        assert!(i["instructions"].as_str().unwrap().contains("the page as text"), "{i}");
        let tools = rpc(2, "tools/list", json!({}));
        rpc(3, "tools/call", json!({"name": "schlub_navigate", "arguments": {"kind": "go", "url": url}}));
        let r = rpc(4, "tools/call", json!({"name": "schlub_observe", "arguments": {}}));
        let o: Value = serde_json::from_str(r["content"][0]["text"].as_str().unwrap()).unwrap();
        drop(to);
        p.wait().unwrap();
        (o["data"]["page"].as_str().unwrap_or_else(|| panic!("{o}")).to_string(), tools.to_string())
    })
    .await
    .unwrap();
    assert!(tools.contains("\"page\",\"semantic\""), "{tools}");
    // Handles are numbered per process; the rest is the same.
    let plain = |s: &str| s.split('[').map(|p| p.split_once(' ').map_or(p, |(_, r)| r).to_string()).collect::<Vec<_>>();
    assert_eq!(plain(&by_mcp), plain(&by_client));
    h.close().await;
}

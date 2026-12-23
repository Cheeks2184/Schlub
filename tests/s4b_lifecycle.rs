//! S4b browser tests: tabs, popups, windows, dialogs, history and loading
//! (`docs/s4b.md`, roadmap S4b).
//!
//! Like the S3 and S4a suites, every test drives a real Chromium through the
//! Rust client against the loopback fixture and grades what happened by the
//! fixture's **server-side ledger** (`/s4/` pages post to the same ledger as
//! S3). What Schlub reports is checked separately from what the pages saw.
//!
//! | S4b requirement | tests |
//! |---|---|
//! | popups and `target=_blank` are reported with the action that opened them | `opened_tabs_are_reported_with_the_click` |
//! | input goes only to the tab in front; several tabs need a handle | `input_goes_only_to_the_tab_in_front` |
//! | focus, blur and visibility match a headed browser when switching | `switching_tabs_matches_the_headed_order` |
//! | a tab closing during or after work: honest errors and a restored front | `closed_tabs_answer_with_tab_closed`, `closing_during_a_switch_restores_a_front_tab` |
//! | agent-opened tabs and windows | `agent_tabs_and_windows` |
//! | bounded tab count | `tab_count_is_bounded` |
//! | JavaScript dialogs, one after another, from timers and on leaving | `dialogs_are_answered_by_handle`, `dialogs_from_timers_and_in_a_row`, `leave_page_dialogs` |
//! | stop, back/forward, the back/forward cache and same-document history | `stop_ends_a_slow_load`, `history_moves_and_restores` |
//! | pickers, permissions and media | `pickers_and_permissions_are_refused_honestly` |
//! | renderer crash in one tab | `a_crashed_tab_does_not_end_the_session` |
//!
//! Requires a supported Chromium (`SCHLUB_TEST_ENGINE` selects one). Never
//! silently skipped.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use schlub::client::{Call, Client};
use schlub::protocol::outcome::{Effect, Outcome};
use schlub_fixture::Fixture;
use schlub_fixture::s3::S3Entry;
use serde_json::{Value, json};

fn exe() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_schlub"))
}

/// A fixture plus a persistent controller allowed on the fixture's main site
/// (and, with [`H::with_second`], its second site too).
struct H {
    fx: Fixture,
    c: Client,
}

impl H {
    async fn start() -> H {
        let fx = Fixture::start().await.expect("fixture starts");
        let c = builder(&fx, false).spawn().await.expect("controller starts");
        H { fx, c }
    }

    /// A session that also grants the fixture's second site (cross-site frames).
    async fn with_second() -> H {
        let fx = Fixture::start().await.expect("fixture starts");
        let c = builder(&fx, true).spawn().await.expect("controller starts");
        H { fx, c }
    }

    /// Call an operation, on a tab when `tab` is given. A `timeoutMs` key in
    /// `args` is the request's own timeout, not an operation argument.
    async fn on(&self, tab: Option<&str>, op: &str, mut args: Value) -> Outcome {
        let timeout = args.as_object_mut().and_then(|m| m.remove("timeoutMs")).and_then(|v| v.as_u64());
        let mut call = Call::new(op, args);
        if let Some(ms) = timeout {
            call = call.with_timeout(Duration::from_millis(ms));
        }
        if let Some(t) = tab {
            call = call.with_tab(t);
        }
        self.c.call(call).await.expect("transport works")
    }

    async fn call(&self, op: &str, args: Value) -> Outcome {
        self.on(None, op, args).await
    }

    async fn ok_on(&self, tab: Option<&str>, op: &str, args: Value) -> Value {
        let o = self.on(tab, op, args.clone()).await;
        assert!(o.ok, "{op} {args} on {tab:?} failed: {}", show(&o));
        o.data.unwrap_or(Value::Null)
    }

    async fn ok(&self, op: &str, args: Value) -> Value {
        self.ok_on(None, op, args).await
    }

    async fn go(&self, tab: Option<&str>, page: &str) {
        self.ok_on(tab, "navigate", json!({"kind": "go", "url": self.fx.s4_url(page)})).await;
    }

    /// Click a button, or a link when the name is one of the fixture's links.
    async fn click(&self, tab: Option<&str>, name: &str) -> Outcome {
        let role = if matches!(name, "Open tab" | "Open without opener" | "Leave" | "Next") { "link" } else { "button" };
        self.on(tab, "act", json!({"kind": "click", "target": {"role": role, "name": name}})).await
    }

    async fn tabs(&self) -> Value {
        self.ok("tab", json!({"kind": "list"})).await
    }

    fn ledger(&self) -> Vec<S3Entry> {
        self.fx.snapshot().s3
    }

    /// Ledger entries for one page and action, waiting (bounded) for `n`.
    async fn entries(&self, page: &str, action: &str, n: usize) -> Vec<String> {
        let end = Instant::now() + Duration::from_secs(4);
        loop {
            let got: Vec<String> = self.ledger().into_iter().filter(|e| e.page == page && e.action == action).map(|e| e.item).collect();
            if got.len() >= n || Instant::now() > end {
                return got;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    }

    /// The tab pages' focus log since ledger index `from`, as `name event`.
    /// Each tab's own events keep their order (its sequence number); tabs are
    /// merged by page time. Each tab posts its own entries, so the server may
    /// receive them out of order. Waits until the log stops growing.
    async fn focus_log(&self, from: usize) -> Vec<String> {
        let mut last = usize::MAX;
        let end = Instant::now() + Duration::from_secs(3);
        loop {
            tokio::time::sleep(Duration::from_millis(150)).await;
            let n = self.ledger().len();
            if n == last || Instant::now() > end {
                break;
            }
            last = n;
        }
        let mut per_tab: std::collections::BTreeMap<String, Vec<(f64, u64, String)>> = Default::default();
        for e in self.ledger()[from..].iter().filter(|e| e.page == "tabs" && e.action == "focus") {
            let mut it = e.item.splitn(4, ' ');
            let (Some(t), Some(n), Some(name), Some(ev)) = (it.next(), it.next(), it.next(), it.next()) else { continue };
            per_tab.entry(name.to_string()).or_default().push((t.parse().unwrap_or(0.0), n.parse().unwrap_or(0), ev.to_string()));
        }
        let mut lists: Vec<(String, Entries)> = per_tab
            .into_iter()
            .map(|(name, mut v)| {
                v.sort_by_key(|x| x.1);
                (name, v.into())
            })
            .collect();
        let mut out = Vec::new();
        while let Some(i) =
            (0..lists.len()).filter(|&i| !lists[i].1.is_empty()).min_by(|&a, &b| lists[a].1[0].0.total_cmp(&lists[b].1[0].0))
        {
            let (_, _, ev) = lists[i].1.pop_front().unwrap();
            out.push(format!("{} {ev}", lists[i].0));
        }
        out
    }

    /// Wait (bounded) until `tab list` satisfies `cond`, returning the last list.
    async fn tabs_until(&self, cond: impl Fn(&Value) -> bool) -> Value {
        let end = Instant::now() + Duration::from_secs(5);
        loop {
            let l = self.tabs().await;
            if cond(&l) || Instant::now() > end {
                return l;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    }

    async fn close(self) {
        self.c.close().await.expect("controller exits cleanly");
    }
}

/// Consecutive duplicates removed: Chrome reports `window focus` once or
/// twice for one switch, headed and headless alike (experiments/tabs-probe).
fn dedup(mut v: Vec<String>) -> Vec<String> {
    v.dedup();
    v
}

/// The headed reference for switching from tab `old` to tab `new` in one
/// window (experiments/tabs-probe/results.txt, "headed front", step 3).
fn headed_switch(old: &str, new: &str) -> Vec<String> {
    [
        format!("{old} focusout note"),
        format!("{old} window blur"),
        format!("{old} visibility hidden"),
        format!("{new} visibility visible"),
        format!("{new} window focus"),
        format!("{new} focusin note"),
    ]
    .to_vec()
}

/// Check a switch's focus log against the headed reference:
/// - the old tab sees the reference's events in the reference's order;
/// - the new tab sees the reference's events, `focusin` last;
/// - everything the old tab loses in focus (focusout, blur) comes before
///   anything the new tab gains, so no moment has two focused tabs.
///
/// Not asserted, because no browser command orders them (docs/s4b.md,
/// "Transition order"): the old tab's `visibility hidden` against the new
/// tab's events (one bring-to-front causes both, in two renderer processes),
/// and the new tab's `visibility visible` against its `window focus` (the
/// same command causes both; headless Chrome 159 sometimes delivers the focus
/// first). Returns whether the whole sequence matched the reference exactly.
fn check_switch(log: &[String], old: &str, new: &str) -> bool {
    let reference = headed_switch(old, new);
    let of = |v: &[String], who: &str| v.iter().filter(|e| e.starts_with(&format!("{who} "))).cloned().collect::<Vec<_>>();
    assert_eq!(of(log, old), of(&reference, old), "old tab {old}: {log:?}");
    let (mut got, mut want) = (of(log, new), of(&reference, new));
    assert_eq!(got.last(), want.last(), "new tab {new} ends focused on its field: {log:?}");
    got.sort();
    want.sort();
    assert_eq!(got, want, "new tab {new}: {log:?}");
    let pos = |e: String| log.iter().position(|x| *x == e).unwrap();
    let lost = pos(format!("{old} window blur")).max(pos(format!("{old} focusout note")));
    let gained = pos(format!("{new} visibility visible")).min(pos(format!("{new} window focus")));
    assert!(lost < gained, "the old tab loses focus before the new one gains it: {log:?}");
    log == reference.as_slice()
}

/// Renderer processes of the browser the controller `pid` supervises.
fn renderers(pid: u32) -> Vec<u32> {
    let mut parent = std::collections::HashMap::new();
    for e in std::fs::read_dir("/proc").unwrap().flatten() {
        let Ok(p) = e.file_name().to_string_lossy().parse::<u32>() else { continue };
        let Ok(stat) = std::fs::read_to_string(format!("/proc/{p}/stat")) else { continue };
        // The parent is the second field after the parenthesised name.
        let Some(after) = stat.rsplit_once(") ").map(|x| x.1) else { continue };
        if let Some(pp) = after.split(' ').nth(1).and_then(|x| x.parse::<u32>().ok()) {
            parent.insert(p, pp);
        }
    }
    let descends = |mut p: u32| {
        while let Some(&pp) = parent.get(&p) {
            if pp == pid {
                return true;
            }
            p = pp;
        }
        false
    };
    parent
        .keys()
        .copied()
        .filter(|&p| descends(p))
        .filter(|p| std::fs::read(format!("/proc/{p}/cmdline")).is_ok_and(|c| String::from_utf8_lossy(&c).contains("--type=renderer")))
        .collect()
}

/// One tab's focus-log entries: page time, sequence, event.
type Entries = std::collections::VecDeque<(f64, u64, String)>;

fn builder(fx: &Fixture, second: bool) -> schlub::client::ClientBuilder {
    let mut b = Client::builder(exe()).allow_origin(&fx.allowed_origin());
    if second {
        b = b.allow_origin(&fx.second_origin());
    }
    if let Ok(e) = std::env::var("SCHLUB_TEST_ENGINE")
        && !e.is_empty()
    {
        b = b.engine(&e);
    }
    b
}

fn show(o: &Outcome) -> String {
    serde_json::to_string(o).unwrap_or_default()
}

fn code(o: &Outcome) -> &str {
    o.error.as_ref().map_or("", |e| e.code.as_str())
}

fn detail(o: &Outcome) -> Value {
    o.error.as_ref().and_then(|e| e.detail.clone()).unwrap_or(Value::Null)
}

fn handles(list: &Value, state: &str) -> Vec<String> {
    list["tabs"].as_array().unwrap().iter().filter(|t| t["state"] == state).map(|t| t["tab"].as_str().unwrap().to_string()).collect()
}

// ---------------------------------------------------------------------------
// Tabs and popups.

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn opened_tabs_are_reported_with_the_click() {
    let h = H::start().await;
    h.go(None, "tabs?name=a").await;

    // A popup window: attached, placed in front and listed before the answer.
    let o = h.click(None, "Open popup").await;
    assert!(o.ok, "{}", show(&o));
    let d = o.data.clone().unwrap();
    let new = d["newTabs"].as_array().unwrap_or_else(|| panic!("no newTabs: {}", show(&o)));
    assert_eq!(new.len(), 1, "{}", show(&o));
    let p = new[0]["tab"].as_str().unwrap().to_string();
    assert_eq!(new[0]["openedBy"], "page");
    assert_eq!(new[0]["opener"], "t1");
    assert_eq!(new[0]["state"], "open");
    assert_eq!(d["foreground"], json!(p), "a page-opened popup comes to the front: {}", show(&o));
    assert!(o.warnings.iter().all(|w| w.code != "new_tab_unconfirmed"), "{}", show(&o));
    assert_ne!(new[0]["window"], json!(null));

    // Its page loads on its own; read it by handle.
    h.ok_on(Some(&p), "wait", json!({"until": {"kind": "visible", "target": {"role": "heading", "name": "Tab a-p"}}})).await;

    // target=_blank opens a tab with an opener; rel=noopener one without.
    let o = h.on(Some("t1"), "tab", json!({"kind": "focus"})).await;
    assert!(o.ok, "{}", show(&o));
    let o = h.click(Some("t1"), "Open tab").await;
    let d = o.data.clone().unwrap();
    let t = d["newTabs"][0].clone();
    assert_eq!(t["opener"], "t1", "{}", show(&o));
    h.ok_on(Some("t1"), "tab", json!({"kind": "focus"})).await;
    let o = h.click(Some("t1"), "Open without opener").await;
    let d = o.data.clone().unwrap();
    let n = d["newTabs"][0].clone();
    assert_eq!(n["openedBy"], "page", "{}", show(&o));
    assert_eq!(n.get("openerAccess"), Some(&json!(false)), "noopener tab: {}", show(&o));

    let list = h.tabs().await;
    assert_eq!(handles(&list, "open").len(), 4, "{list}");
    h.close().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn input_goes_only_to_the_tab_in_front() {
    let h = H::start().await;
    h.go(None, "tabs?name=a").await;
    let o = h.click(None, "Open tab").await;
    let b = o.data.unwrap()["newTabs"][0]["tab"].as_str().unwrap().to_string();

    // Two tabs: a request without a handle is ambiguous, with candidates.
    let o = h.call("observe", json!({"view": "text"})).await;
    assert_eq!(code(&o), "ambiguous", "{}", show(&o));
    // Reading a background tab is fine; input to it is refused before dispatch.
    let r = h.ok_on(Some("t1"), "observe", json!({"view": "text"})).await;
    assert!(r.to_string().contains("Tab a"), "{r}");
    let o = h.on(Some("t1"), "act", json!({"kind": "fill", "target": {"role": "textbox", "name": "Note"}, "text": "wrong"})).await;
    assert_eq!(code(&o), "foreground_required", "{}", show(&o));
    assert_eq!(o.effect, Effect::None, "{}", show(&o));
    assert_eq!(detail(&o)["foreground"], json!(b));

    // Bring it to the front, then the same input works and is graded by the ledger.
    let f = h.ok_on(Some("t1"), "tab", json!({"kind": "focus"})).await;
    assert_eq!(f["foreground"], "t1", "{f}");
    h.ok_on(Some("t1"), "act", json!({"kind": "fill", "target": {"role": "textbox", "name": "Note"}, "text": "right"})).await;
    h.ok_on(Some("t1"), "act", json!({"kind": "click", "target": {"role": "button", "name": "Save"}})).await;
    assert_eq!(h.entries("tabs", "save", 1).await, vec!["a:right".to_string()]);
    h.close().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn switching_tabs_matches_the_headed_order() {
    let h = H::start().await;
    h.go(None, "tabs?name=a").await;
    let d = h.ok("tab", json!({"kind": "new", "focus": false, "url": h.fx.s4_url("tabs?name=b")})).await;
    let b = d["tab"]["tab"].as_str().unwrap_or_else(|| panic!("{d}")).to_string();
    assert_eq!(d["foreground"], "t1", "a background tab stays behind: {d}");
    // The background tab's first script saw it hidden and unfocused, as in
    // the headed reference (step 2).
    let start = h.focus_log(0).await;
    assert!(start.iter().any(|e| e.starts_with("b script hasFocus=false vis=hidden")), "{start:?}");

    // Ten switches back and forth. The exact-order count is printed for the
    // measured results in docs/s4b.md (`--nocapture`).
    let mut exact = 0;
    for i in 0..10 {
        let (old, new, to) = if i % 2 == 0 { ("a", "b", b.as_str()) } else { ("b", "a", "t1") };
        let from = h.ledger().len();
        let f = h.ok_on(Some(to), "tab", json!({"kind": "focus"})).await;
        assert_eq!(f["foreground"], json!(to), "{f}");
        let log = dedup(h.focus_log(from).await);
        exact += usize::from(check_switch(&log, old, new));
    }
    eprintln!("switch order: {exact}/10 exactly as the headed reference");
    // Each side recorded the change in its own event log.
    let ev = h.ok_on(Some("t1"), "events", json!({"after": 0, "types": ["target"]})).await;
    let s = ev.to_string();
    assert!(s.contains("\"background\"") && s.contains("\"foreground\""), "{ev}");
    h.close().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn closed_tabs_answer_with_tab_closed() {
    let h = H::start().await;
    h.go(None, "tabs?name=a").await;
    let o = h.click(None, "Open popup").await;
    let p = o.data.unwrap()["newTabs"][0]["tab"].as_str().unwrap().to_string();

    // The page closes its own tab in answer to the click.
    // The click is answered as stopped by the close, not as uncertain.
    let o = h.click(Some(&p), "Close this tab").await;
    assert!(o.ok, "{}", show(&o));
    assert_eq!(o.data.as_ref().unwrap()["tabClosed"], true, "{}", show(&o));
    assert!(o.warnings.iter().any(|w| w.code == "tab_closed"), "{}", show(&o));
    let list = h.tabs_until(|l| l["foreground"] == "t1").await;
    assert_eq!(list["foreground"], "t1", "the opener comes back to the front: {list}");
    let closed = list["tabs"].as_array().unwrap().iter().find(|t| t["tab"] == json!(p)).cloned().unwrap();
    assert_eq!(closed["state"], "closed", "{list}");

    // Its handle now answers with tab_closed, never with another tab.
    let o = h.on(Some(&p), "observe", json!({"view": "text"})).await;
    assert_eq!(code(&o), "tab_closed", "{}", show(&o));
    assert_eq!(o.error.as_ref().unwrap().next.as_ref(), "list_tabs");
    let o = h.on(Some(&p), "act", json!({"kind": "click", "target": {"role": "button", "name": "Save"}})).await;
    assert_eq!(code(&o), "tab_closed", "{}", show(&o));
    assert_eq!(o.effect, Effect::None);
    let o = h.on(Some("t9"), "observe", json!({"view": "text"})).await;
    assert_eq!(code(&o), "invalid_request", "an unknown handle: {}", show(&o));
    let ev = h.ok_on(Some("t1"), "events", json!({"after": 0, "types": ["target"]})).await;
    assert!(ev.to_string().contains("\"closed\""), "{ev}");

    // A popup that closes itself while it is being brought to the front.
    let o = h.click(Some("t1"), "Open closing popup").await;
    assert!(o.ok, "{}", show(&o));
    let list = h.tabs_until(|l| l["foreground"] == "t1" && handles(l, "open").len() == 1).await;
    assert_eq!(list["foreground"], "t1", "{list}");
    // Input goes where it should afterwards.
    h.ok_on(Some("t1"), "act", json!({"kind": "fill", "target": {"role": "textbox", "name": "Note"}, "text": "still"})).await;
    h.ok_on(Some("t1"), "act", json!({"kind": "click", "target": {"role": "button", "name": "Save"}})).await;
    assert_eq!(h.entries("tabs", "save", 1).await, vec!["a:still".to_string()]);
    h.close().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn agent_tabs_and_windows() {
    let h = H::start().await;
    h.go(None, "tabs?name=a").await;
    let from = h.ledger().len();
    let d = h.ok("tab", json!({"kind": "new", "newWindow": true, "url": h.fx.s4_url("tabs?name=w")})).await;
    let w = d["tab"]["tab"].as_str().unwrap().to_string();
    assert_eq!(d["foreground"], json!(w), "{d}");
    assert_eq!(d["tab"]["openedBy"], "agent");
    let list = h.tabs().await;
    assert_eq!(list["windows"].as_array().unwrap().len(), 2, "{list}");
    assert_eq!(list["windows"][0]["minimized"], true, "the other window is minimized to blur it: {list}");
    let log = h.focus_log(from).await;
    assert!(log.contains(&"a window blur".to_string()) && log.contains(&"a visibility hidden".to_string()), "{log:?}");

    let f = h.ok_on(Some("t1"), "tab", json!({"kind": "focus"})).await;
    assert_eq!(f["foreground"], "t1", "{f}");
    let list = h.tabs().await;
    assert_eq!(list["windows"][0]["minimized"], false, "{list}");
    assert_eq!(list["windows"][1]["minimized"], true, "{list}");
    // Focusing the tab already in front changes nothing.
    let o = h.on(Some("t1"), "tab", json!({"kind": "focus"})).await;
    assert!(o.ok && o.effect == Effect::None, "{}", show(&o));

    // Closing a background tab leaves the front alone.
    let c = h.ok_on(Some(&w), "tab", json!({"kind": "close"})).await;
    assert_eq!(c["foreground"], "t1", "{c}");
    let list = h.tabs().await;
    assert_eq!(list["windows"].as_array().unwrap().len(), 1, "{list}");
    // The last tab can be closed too; then nothing is in front.
    let c = h.ok_on(Some("t1"), "tab", json!({"kind": "close"})).await;
    assert_eq!(c["foreground"], Value::Null, "{c}");
    let o = h.call("observe", json!({"view": "text"})).await;
    assert_eq!(code(&o), "tab_closed", "{}", show(&o));
    let d = h.ok("tab", json!({"kind": "new", "url": h.fx.s4_url("tabs?name=c")})).await;
    let c = d["tab"]["tab"].as_str().unwrap().to_string();
    h.ok("act", json!({"kind": "fill", "target": {"role": "textbox", "name": "Note"}, "text": "new"})).await;
    h.ok_on(Some(&c), "act", json!({"kind": "click", "target": {"role": "button", "name": "Save"}})).await;
    assert_eq!(h.entries("tabs", "save", 1).await, vec!["c:new".to_string()]);
    h.close().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn tab_count_is_bounded() {
    let h = H::start().await;
    h.go(None, "tabs?name=a").await;
    for _ in 1..16 {
        h.ok("tab", json!({"kind": "new", "focus": false})).await;
    }
    let o = h.call("tab", json!({"kind": "new"})).await;
    assert_eq!(code(&o), "budget_exceeded", "{}", show(&o));
    assert_eq!(o.effect, Effect::None, "{}", show(&o));
    // A page cannot go past the bound either: the popup is refused and closed.
    let o = h.on(Some("t1"), "act", json!({"kind": "click", "target": {"role": "button", "name": "Open popup"}})).await;
    assert!(o.ok, "{}", show(&o));
    let d = o.data.clone().unwrap();
    assert_eq!(d["refusedTabs"], 1, "the click says its tab was refused: {}", show(&o));
    assert!(d.get("newTabs").is_none(), "{}", show(&o));
    assert!(o.warnings.iter().any(|w| w.code == "tab_limit"), "{}", show(&o));
    assert!(o.warnings.iter().all(|w| w.code != "new_tab_unconfirmed"), "{}", show(&o));
    assert!(o.elapsed_ms < 1500, "no wait for a tab that will never come: {}", show(&o));
    let list = h.tabs_until(|l| l["refusedTabs"] == 1).await;
    assert_eq!(list["refusedTabs"], 1, "{list}");
    assert_eq!(handles(&list, "open").len(), 16, "{list}");
    let ev = h.ok_on(Some("t1"), "events", json!({"after": 0, "types": ["target"]})).await;
    assert!(ev.to_string().contains("tab_limit"), "{ev}");
    h.close().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_crashed_tab_does_not_end_the_session() {
    let h = H::start().await;
    h.go(None, "tabs?name=a").await;
    h.ok("tab", json!({"kind": "new", "url": h.fx.s4_url("tabs?name=b")})).await;
    let pid = h.c.pid().await.expect("controller runs");
    let killed = renderers(pid);
    assert!(!killed.is_empty(), "the browser has renderer processes");
    for p in &killed {
        let _ = std::process::Command::new("kill").arg("-9").arg(p.to_string()).status();
    }
    let list = h.tabs_until(|l| handles(l, "crashed").len() == 2).await;
    assert_eq!(handles(&list, "crashed").len(), 2, "{list}");
    let o = h.on(Some("t1"), "observe", json!({"view": "text"})).await;
    assert_eq!(code(&o), "tab_closed", "{}", show(&o));
    assert_eq!(detail(&o)["reason"], "crashed", "{}", show(&o));
    // The session and browser carry on.
    let info = h.ok("session", json!({"kind": "info"})).await;
    assert_eq!(info["state"], "open", "{info}");
    let d = h.ok("tab", json!({"kind": "new", "url": h.fx.s4_url("tabs?name=c")})).await;
    let c = d["tab"]["tab"].as_str().unwrap().to_string();
    h.ok_on(Some(&c), "act", json!({"kind": "fill", "target": {"role": "textbox", "name": "Note"}, "text": "after"})).await;
    h.ok_on(Some(&c), "act", json!({"kind": "click", "target": {"role": "button", "name": "Save"}})).await;
    assert_eq!(h.entries("tabs", "save", 1).await, vec!["c:after".to_string()]);
    // Crashed tabs can be closed.
    h.ok_on(Some("t1"), "tab", json!({"kind": "close"})).await;
    h.close().await;
}

// ---------------------------------------------------------------------------
// Dialogs.

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn dialogs_are_answered_by_handle() {
    let h = H::start().await;
    h.go(None, "dialogs").await;

    // The click that opens an alert answers with the dialog itself.
    let o = h.click(None, "Notify").await;
    assert!(o.ok, "{}", show(&o));
    let d = o.data.clone().unwrap()["dialog"].clone();
    assert_eq!(d["dialogType"], "alert", "{}", show(&o));
    assert_eq!(d["message"], "Draft saved");
    assert_eq!(d["source"], "untrusted_page");
    let g = d["dialog"].as_str().unwrap().to_string();

    // The page is blocked until it is answered.
    let o = h.call("observe", json!({"view": "text"})).await;
    assert_eq!(code(&o), "dialog_pending", "{}", show(&o));
    assert_eq!(o.error.as_ref().unwrap().next.as_ref(), "resolve_dialog");
    let info = h.ok("dialog", json!({"kind": "info"})).await;
    assert_eq!(info["dialog"], json!(g), "{info}");
    let a = h.ok("dialog", json!({"kind": "accept", "dialog": g})).await;
    assert_eq!(a["closed"], true, "{a}");
    assert_eq!(h.entries("dialogs", "alert", 1).await, vec!["closed".to_string()]);

    // Confirm: dismissed. A stale handle is refused without effect.
    let o = h.click(None, "Delete draft").await;
    let g2 = o.data.unwrap()["dialog"]["dialog"].as_str().unwrap().to_string();
    let o = h.call("dialog", json!({"kind": "accept", "dialog": g})).await;
    assert_eq!(code(&o), "stale_ref", "{}", show(&o));
    assert_eq!(o.effect, Effect::None);
    h.ok("dialog", json!({"kind": "dismiss", "dialog": g2})).await;
    assert_eq!(h.entries("dialogs", "confirm", 1).await, vec!["no".to_string()]);

    // Prompt: accepted with text; text on a non-prompt is refused.
    let o = h.click(None, "Rename").await;
    let d = o.data.unwrap()["dialog"].clone();
    assert_eq!(d["defaultText"], "Draft", "{d}");
    let g3 = d["dialog"].as_str().unwrap().to_string();
    h.ok("dialog", json!({"kind": "accept", "dialog": g3, "text": "Final"})).await;
    assert_eq!(h.entries("dialogs", "prompt", 1).await, vec!["Final".to_string()]);
    let s = h.ok("observe", json!({"view": "text"})).await;
    assert!(s.to_string().contains("Renamed to Final"), "{s}");

    // With no dialog open.
    let o = h.call("dialog", json!({"kind": "dismiss", "dialog": g3})).await;
    assert_eq!(code(&o), "not_found", "{}", show(&o));
    h.close().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn dialogs_from_timers_and_in_a_row() {
    let h = H::start().await;
    h.go(None, "dialogs").await;

    // Two in a row: answering the first reports the second.
    let o = h.click(None, "Two questions").await;
    assert_eq!(o.effect, Effect::Dispatched, "{}", show(&o));
    let g = o.data.unwrap()["dialog"]["dialog"].as_str().unwrap().to_string();
    let a = h.ok("dialog", json!({"kind": "accept", "dialog": g})).await;
    assert_eq!(a["next"]["dialogType"], "confirm", "the second dialog is reported with the first answer: {a}");
    let g2 = a["next"]["dialog"].as_str().unwrap().to_string();
    let a = h.ok("dialog", json!({"kind": "accept", "dialog": g2})).await;
    assert!(a.get("next").is_none(), "{a}");
    assert_eq!(h.entries("dialogs", "twice", 1).await, vec!["yes".to_string()]);

    // A dialog a timer opens after the input was answered: found by the next
    // operation, and in the event log.
    let o = h.click(None, "Remind me").await;
    assert!(o.ok, "{}", show(&o));
    tokio::time::sleep(Duration::from_millis(600)).await;
    let o = h.call("observe", json!({"view": "text"})).await;
    assert_eq!(code(&o), "dialog_pending", "{}", show(&o));
    let g3 = detail(&o)["dialog"].as_str().unwrap_or_else(|| panic!("detail names the dialog: {}", show(&o))).to_string();
    let ev = h.ok("events", json!({"after": 0, "types": ["dialog"]})).await;
    assert!(ev.to_string().contains(&g3), "{ev}");
    h.ok("dialog", json!({"kind": "dismiss", "dialog": g3})).await;
    assert_eq!(h.entries("dialogs", "later", 1).await, vec!["closed".to_string()]);
    h.close().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn leave_page_dialogs() {
    let h = H::start().await;
    h.go(None, "dialogs").await;
    h.ok("act", json!({"kind": "check", "target": {"role": "checkbox", "name": "Unsaved changes"}})).await;

    // Leaving by navigation: the guard asks; dismissing stays on the page.
    let o = h.call("navigate", json!({"kind": "go", "url": h.fx.s4_url("tabs?name=away")})).await;
    assert_eq!(code(&o), "dialog_pending", "{}", show(&o));
    let g = detail(&o)["dialog"].as_str().unwrap().to_string();
    assert_eq!(detail(&o)["dialogType"], "beforeunload");
    h.ok("dialog", json!({"kind": "dismiss", "dialog": g})).await;
    let t = h.ok("observe", json!({"view": "text"})).await;
    assert!(t.to_string().contains("Dialogs"), "{t}");
    assert!(h.entries("dialogs", "left", 0).await.is_empty());

    // Accepting lets the navigation go ahead.
    let o = h.call("navigate", json!({"kind": "go", "url": h.fx.s4_url("tabs?name=away")})).await;
    let g = detail(&o)["dialog"].as_str().unwrap_or_else(|| panic!("{}", show(&o))).to_string();
    h.ok("dialog", json!({"kind": "accept", "dialog": g})).await;
    h.ok("wait", json!({"until": {"kind": "visible", "target": {"role": "heading", "name": "Tab away"}}})).await;
    assert_eq!(h.entries("dialogs", "left", 1).await, vec!["yes".to_string()]);

    // Leaving by closing the tab: the close waits for the answer.
    let o = h.ok("tab", json!({"kind": "new", "url": h.fx.s4_url("dialogs")})).await;
    let t2 = o["tab"]["tab"].as_str().unwrap_or_else(|| panic!("{o}")).to_string();
    h.ok_on(Some(&t2), "act", json!({"kind": "check", "target": {"role": "checkbox", "name": "Unsaved changes"}})).await;
    let o = h.on(Some(&t2), "tab", json!({"kind": "close"})).await;
    assert_eq!(code(&o), "dialog_pending", "{}", show(&o));
    let g = detail(&o)["dialog"].as_str().unwrap().to_string();
    h.ok_on(Some(&t2), "dialog", json!({"kind": "dismiss", "dialog": g})).await;
    let list = h.tabs().await;
    assert!(handles(&list, "open").contains(&t2), "dismissing keeps the tab: {list}");
    let o = h.on(Some(&t2), "tab", json!({"kind": "close"})).await;
    let g = detail(&o)["dialog"].as_str().unwrap_or_else(|| panic!("{}", show(&o))).to_string();
    let a = h.ok_on(Some(&t2), "dialog", json!({"kind": "accept", "dialog": g})).await;
    assert_eq!(a["tabClosed"], true, "{a}");
    let list = h.tabs().await;
    assert!(!handles(&list, "open").contains(&t2), "{list}");
    assert_eq!(list["foreground"], "t1", "the tab that was in front before comes back: {list}");
    h.close().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn history_moves_and_restores() {
    let h = H::start().await;
    h.go(None, "history?n=1").await;
    let heading = |n: u32| json!({"until": {"kind": "visible", "target": {"role": "heading", "name": format!("History {n}")}}});
    let status = |v: &Value| v["text"].as_str().unwrap_or_default().lines().last().unwrap_or_default().to_string();
    h.ok("act", json!({"kind": "click", "target": {"role": "link", "name": "Next"}})).await;
    h.ok("wait", heading(2)).await;
    h.ok("act", json!({"kind": "fill", "target": {"role": "textbox", "name": "Draft"}, "text": "kept"})).await;
    let d2 = h.ok("observe", json!({"view": "text"})).await["document"].clone();
    h.ok("act", json!({"kind": "click", "target": {"role": "link", "name": "Next"}})).await;
    h.ok("wait", heading(3)).await;

    // Back: page 2 again, the same document restored from the back/forward
    // cache with its draft (the page itself reports the restore).
    let b = h.ok("navigate", json!({"kind": "back"})).await;
    assert_eq!(b["document"], d2, "a restored page keeps its document handle: {b}");
    assert_eq!(h.entries("history", "show", 4).await, ["1 loaded", "2 loaded", "3 loaded", "2 restored"].map(String::from).to_vec());
    let v = h.ok("observe", json!({"view": "semantic"})).await;
    let draft = v["nodes"].as_array().unwrap().iter().find(|n| n["name"] == "Draft").cloned().unwrap();
    assert_eq!(draft["value"], "kept", "{v}");

    // Same-document steps (pushState) move without a new document.
    h.ok("act", json!({"kind": "click", "target": {"role": "button", "name": "Next step"}})).await;
    assert_eq!(status(&h.ok("observe", json!({"view": "text"})).await), "Step 1");
    let b = h.ok("navigate", json!({"kind": "back"})).await;
    assert_eq!(b["document"], d2, "{b}");
    assert_eq!(status(&h.ok("observe", json!({"view": "text"})).await), "Step 0");
    let f = h.ok("navigate", json!({"kind": "forward"})).await;
    assert_eq!(f["document"], d2, "{f}");
    assert_eq!(status(&h.ok("observe", json!({"view": "text"})).await), "Step 1");

    // Reload: a new document of the same page, the draft gone.
    let r = h.ok("navigate", json!({"kind": "reload"})).await;
    assert_ne!(r["document"], d2, "{r}");
    let v = h.ok("observe", json!({"view": "semantic"})).await;
    let draft = v["nodes"].as_array().unwrap().iter().find(|n| n["name"] == "Draft").cloned().unwrap();
    assert!(draft.get("value").is_none_or(|x| x == ""), "{v}");
    // Forward with nothing ahead is refused without effect.
    let f = h.call("navigate", json!({"kind": "forward"})).await;
    assert!(!f.ok && f.effect == Effect::None, "{}", show(&f));
    h.close().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn pickers_and_permissions_are_refused_honestly() {
    let h = H::start().await;
    h.go(None, "pickers").await;
    let node = |v: &Value, prefix: &str| -> String {
        v["nodes"]
            .as_array()
            .unwrap()
            .iter()
            .find(|n| n["name"].as_str().is_some_and(|x| x.starts_with(prefix)))
            .unwrap_or_else(|| panic!("no {prefix}: {v}"))["ref"]
            .as_str()
            .unwrap()
            .to_string()
    };
    let v = h.ok("observe", json!({"view": "semantic"})).await;

    // A file chooser: the click is sent, the chooser refused, no file chosen.
    let o = h.click(None, "Photo").await;
    assert_eq!(o.effect, Effect::Dispatched, "{}", show(&o));
    assert_eq!(o.data.as_ref().unwrap()["fileChooser"]["refused"], true, "{}", show(&o));
    assert!(o.warnings.iter().any(|w| w.code == "file_chooser_refused"), "{}", show(&o));

    // Browser-drawn colour and calendar pickers: refused before sending.
    let o = h.call("act", json!({"kind": "click", "target": {"label": "Colour"}})).await;
    assert_eq!((code(&o), o.effect), ("unsupported", Effect::None), "{}", show(&o));
    let o = h.call("act", json!({"kind": "key", "key": "Enter", "target": {"label": "Colour"}})).await;
    assert_eq!((code(&o), o.effect), ("unsupported", Effect::None), "{}", show(&o));
    let cal = node(&v, "Show date picker");
    let o = h.call("act", json!({"kind": "click", "target": {"ref": cal}})).await;
    assert_eq!((code(&o), o.effect), ("unsupported", Effect::None), "{}", show(&o));
    // The field itself takes typed digits.
    let month = node(&v, "Month");
    for k in ["1", "2"] {
        h.ok("act", json!({"kind": "key", "key": k, "target": {"ref": month}})).await;
    }
    let v2 = h.ok("observe", json!({"view": "semantic"})).await;
    let m = v2["nodes"].as_array().unwrap().iter().find(|n| n["ref"] == json!(month)).cloned().unwrap();
    assert_eq!(m["value"], "12", "{v2}");

    // Permission prompts: refused at once, as the page sees it.
    h.click(None, "Find me").await;
    h.click(None, "Allow notifications").await;
    assert_eq!(h.entries("pickers", "geo", 1).await, vec!["denied:1".to_string()]);
    assert_eq!(h.entries("pickers", "notify", 1).await, vec!["denied".to_string()]);

    // Native media controls are in the page's view and work.
    let play = node(&v, "play");
    h.ok("act", json!({"kind": "click", "target": {"ref": play}})).await;
    assert_eq!(h.entries("pickers", "media", 1).await, vec!["play".to_string()]);
    let v3 = h.ok("observe", json!({"view": "semantic"})).await;
    let pause = node(&v3, "pause");
    h.ok("act", json!({"kind": "click", "target": {"ref": pause}})).await;
    assert_eq!(h.entries("pickers", "media", 2).await, vec!["play".to_string(), "pause".to_string()]);
    assert!(h.ledger().iter().all(|e| !(e.page == "pickers" && e.action == "file")), "no file reached the page");
    h.close().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn stop_ends_a_slow_load() {
    let h = H::start().await;
    let o = h.call("navigate", json!({"kind": "go", "url": h.fx.s4_url("slow"), "until": "load", "timeoutMs": 1500})).await;
    assert!(!o.ok, "the slow page never loads: {}", show(&o));
    let s = h.ok("navigate", json!({"kind": "stop"})).await;
    assert_eq!(s["stopped"], true, "{s}");
    let t = h.ok("observe", json!({"view": "text"})).await;
    assert!(t.to_string().contains("Slow page"), "{t}");
    // Nothing loading: stop says so.
    let s = h.ok("navigate", json!({"kind": "stop"})).await;
    assert_eq!(s["stopped"], false, "{s}");
    h.close().await;
}

// ---- frames ------------------------------------------------------------------

/// Records of an observation that belong to frame `f` (or to the top
/// document when `None`), as `role name`.
fn in_frame(records: &[Value], f: Option<&str>) -> Vec<String> {
    records
        .iter()
        .filter(|r| r["frame"].as_str() == f)
        .map(|r| format!("{} {}", r["role"].as_str().unwrap_or(""), r["name"].as_str().unwrap_or("")))
        .collect()
}

/// The frames an observation shows, by `<iframe>` title: (handle, record).
fn frame_records(records: &[Value]) -> std::collections::HashMap<String, (String, Value)> {
    records
        .iter()
        .filter(|r| r["role"] == "frame")
        .filter_map(|r| Some((r["name"].as_str()?.to_string(), (r["holds"].as_str()?.to_string(), r.clone()))))
        .collect()
}

/// The ref of a record in frame `f` with this role and name.
fn ref_in(records: &[Value], f: &str, role: &str, name: &str) -> String {
    records
        .iter()
        .find(|r| r["frame"] == f && r["role"] == role && r["name"] == name)
        .and_then(|r| r["ref"].as_str())
        .unwrap_or_else(|| panic!("no {role} {name} in {f}: {records:?}"))
        .to_string()
}

/// Observe the first tab's structure; the records and the frames by title.
async fn frames_view(h: &H) -> (Vec<Value>, std::collections::HashMap<String, (String, Value)>) {
    let v = h.ok_on(Some("t1"), "observe", json!({"view": "structure"})).await;
    let recs = v["nodes"].as_array().cloned().unwrap_or_default();
    let frames = frame_records(&recs);
    (recs, frames)
}

#[tokio::test]
async fn frames_are_observed_and_never_entered_implicitly() {
    let h = H::with_second().await;
    h.go(None, "frames").await;
    let (recs, frames) = frames_view(&h).await;
    assert_eq!(frames.len(), 5, "{recs:?}");
    // Each frame's content follows its `<iframe>`, marked with its handle.
    for (title, name) in
        [("Billing", "billing"), ("Shipping", "shipping"), ("Sandboxed", "sandboxed"), ("Outer", "outer"), ("Inner", "inner")]
    {
        let f = &frames[title].0;
        assert_eq!(
            in_frame(&recs, Some(f)).into_iter().filter(|r| !r.starts_with("frame ")).collect::<Vec<_>>(),
            vec![format!("heading {name}"), "textbox Name".into(), "button Save".into(), "button Check".into(), "status ".into()],
            "{title}: {recs:?}"
        );
    }
    // Origins: the cross-site frame is on the second site; the sandboxed
    // frame is marked; the inner frame sits inside the outer one.
    assert_eq!(frames["Shipping"].1["origin"], json!(h.fx.second_origin()));
    assert_eq!(frames["Billing"].1["origin"], json!(h.fx.allowed_origin()));
    assert_eq!(frames["Sandboxed"].1["sandboxed"], true);
    assert!(frames["Billing"].1.get("sandboxed").is_none());
    assert_eq!(frames["Inner"].1["frame"], json!(frames["Outer"].0));
    assert_eq!(
        in_frame(&recs, None),
        vec![
            "heading Frames",
            "frame Billing",
            "frame Shipping",
            "frame Sandboxed",
            "frame Outer",
            "button Swap shipping",
            "button Cover frames",
            "status "
        ]
    );

    // Five frames hold a field labeled "Name". A target without `frame`
    // searches the page itself: nothing is entered, and the five are offered
    // with their frames.
    let o = h.call("act", json!({"kind": "fill", "target": {"label": "Name"}, "text": "x"})).await;
    assert_eq!(code(&o), "not_found", "{}", show(&o));
    assert_eq!(o.effect, Effect::None);
    let e = o.error.as_ref().unwrap();
    assert_eq!(e.candidates.len(), 5, "{}", show(&o));
    let mut offered: Vec<&str> = e.candidates.iter().filter_map(|c| c["frame"].as_str()).collect();
    offered.sort_unstable();
    let mut all: Vec<&str> = frames.values().map(|(f, _)| f.as_str()).collect();
    all.sort_unstable();
    assert_eq!(offered, all, "{}", show(&o));
    assert!(e.message.contains("inside frames"), "{}", e.message);
    // Named frames resolve; an unknown handle is its own error.
    let o = h.call("act", json!({"kind": "fill", "target": {"label": "Name", "frame": "f99"}, "text": "x"})).await;
    assert_eq!(code(&o), "not_found", "{}", show(&o));
    assert!(o.error.as_ref().unwrap().message.contains("f99"), "{}", show(&o));
    // A frame's own `within` stays in that frame; css is top-document only.
    let o = h.call("act", json!({"kind": "click", "target": {"css": "button", "frame": frames["Billing"].0}})).await;
    assert_eq!(code(&o), "unsupported", "{}", show(&o));
    assert!(h.ledger().iter().all(|e| e.page != "frames"), "nothing was entered");
}

#[tokio::test]
async fn actions_in_frames_reach_their_own_document() {
    let h = H::with_second().await;
    h.go(None, "frames").await;
    let (recs, frames) = frames_view(&h).await;
    // By frame handle: same-site, cross-site, sandboxed and nested frames.
    for (title, name) in [("Billing", "billing"), ("Shipping", "shipping"), ("Sandboxed", "sandboxed"), ("Inner", "inner")] {
        let f = &frames[title].0;
        h.ok("act", json!({"kind": "fill", "target": {"label": "Name", "frame": f}, "text": format!("{name} note")})).await;
        let o = h
            .call(
                "act",
                json!({"kind": "click", "target": {"role": "button", "name": "Save", "frame": f},
                       "expect": {"kind": "textEquals", "target": {"role": "status", "frame": f}, "text": format!("Saved {name}")}}),
            )
            .await;
        assert!(o.ok, "{title}: {}", show(&o));
        assert_eq!(o.data.as_ref().unwrap()["target"]["frame"], json!(f), "{}", show(&o));
    }
    // By ref, from the observation: the outer frame.
    let save = ref_in(&recs, &frames["Outer"].0, "button", "Save");
    let field = ref_in(&recs, &frames["Outer"].0, "textbox", "Name");
    h.ok("act", json!({"kind": "fill", "target": {"ref": field}, "text": "outer note"})).await;
    h.ok("act", json!({"kind": "click", "target": {"ref": save}})).await;
    let mut saved = h.entries("frames", "save", 5).await;
    saved.sort();
    assert_eq!(
        saved,
        vec!["billing:billing note", "inner:inner note", "outer:outer note", "sandboxed:sandboxed note", "shipping:shipping note"],
        "every input reached its own frame"
    );
    // Values typed into frames are not shown (fail closed: protected fields
    // are only recognised in the top document).
    let (recs, _) = frames_view(&h).await;
    assert!(recs.iter().all(|r| r.get("value").is_none()), "{recs:?}");
}

#[tokio::test]
async fn covered_frames_and_frame_dialogs() {
    let h = H::with_second().await;
    h.go(None, "frames").await;
    let (_, frames) = frames_view(&h).await;
    h.ok("act", json!({"kind": "click", "target": {"role": "button", "name": "Cover frames"}})).await;
    // A cover in the page over a frame blocks input to the frame's content,
    // same-process or not (ancestor occlusion), and names the cover.
    for title in ["Billing", "Shipping"] {
        let o = h
            .call(
                "act",
                json!({"kind": "click", "target": {"role": "button", "name": "Save", "frame": frames[title].0}, "timeoutMs": 2500}),
            )
            .await;
        assert!(!o.ok, "{title}: {}", show(&o));
        assert_eq!(o.effect, Effect::None, "{title}: {}", show(&o));
        assert!(show(&o).contains("Cover"), "{title}: {}", show(&o));
    }
    h.ok("act", json!({"kind": "click", "target": {"role": "button", "name": "Close cover"}})).await;
    assert!(h.ledger().iter().all(|e| e.action != "save"), "nothing was saved under the cover");

    // An alert from a cross-site frame is the tab's dialog.
    let o = h.call("act", json!({"kind": "click", "target": {"role": "button", "name": "Check", "frame": frames["Shipping"].0}})).await;
    assert!(o.ok, "{}", show(&o));
    let d = o.data.as_ref().unwrap()["dialog"].clone();
    assert_eq!(d["message"], "Checked shipping", "{}", show(&o));
    h.ok("dialog", json!({"kind": "accept", "dialog": d["dialog"]})).await;
    assert_eq!(h.entries("frames", "checked", 1).await, vec!["shipping".to_string()]);
}

#[tokio::test]
async fn swapped_frames_retire_their_refs() {
    let h = H::with_second().await;
    h.go(None, "frames").await;
    let (recs, frames) = frames_view(&h).await;
    let f = frames["Shipping"].0.clone();
    let old = ref_in(&recs, &f, "button", "Save");
    // The frame moves to the main site: same frame, new document, new process.
    h.ok(
        "act",
        json!({"kind": "click", "target": {"role": "button", "name": "Swap shipping"},
               "expect": {"kind": "textEquals", "target": {"role": "status"}, "text": "Shipping on the main site"}}),
    )
    .await;
    let o = h.call("act", json!({"kind": "click", "target": {"ref": old}})).await;
    assert_eq!(code(&o), "stale_ref", "{}", show(&o));
    assert_eq!(o.effect, Effect::None);
    // Observed again: the same frame handle, its new origin and new refs.
    let deadline = Instant::now() + Duration::from_secs(5);
    let (recs, frames) = loop {
        let (recs, frames) = frames_view(&h).await;
        if frames.get("Shipping").is_some_and(|(_, r)| r["origin"] == json!(h.fx.allowed_origin())) || Instant::now() > deadline {
            break (recs, frames);
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    };
    assert_eq!(frames["Shipping"].0, f, "the frame keeps its handle");
    assert_eq!(frames["Shipping"].1["origin"], json!(h.fx.allowed_origin()));
    let new = ref_in(&recs, &f, "button", "Save");
    assert_ne!(new, old);
    h.ok("act", json!({"kind": "click", "target": {"ref": new}})).await;
    assert_eq!(h.entries("frames", "save", 1).await, vec!["shipping:".to_string()]);
}

#[tokio::test]
async fn frames_from_ungranted_sites_stay_blocked() {
    let h = H::with_second().await;
    // The frame's request is refused by the browser-wide policy, and the
    // navigation that caused it says so.
    let o = h.call("navigate", json!({"kind": "go", "url": h.fx.s4_url("frames?blocked=1")})).await;
    assert!(o.ok, "{}", show(&o));
    assert!(o.warnings.iter().any(|w| w.code == "blocked_requests" && show(&o).contains("127.0.0.3")), "{}", show(&o));
    let o = h.call("observe", json!({"view": "structure"})).await;
    assert!(o.ok, "{}", show(&o));
    let recs = o.data.as_ref().unwrap()["nodes"].as_array().cloned().unwrap_or_default();
    let frames = frame_records(&recs);
    assert_eq!(frames["Elsewhere"].1["blocked"], true, "{recs:?}");
    assert!(frames["Elsewhere"].1.get("origin").is_none());
    // Whatever the browser shows in its place is never acted on.
    if let Some((f, _)) = frames.get("Elsewhere") {
        for r in recs.iter().filter(|r| r["frame"] == json!(f) && r["ref"].is_string()) {
            let o = h.call("act", json!({"kind": "click", "target": {"ref": r["ref"]}, "timeoutMs": 2000})).await;
            assert!(!o.ok, "{}", show(&o));
        }
    }
    assert!(h.ledger().iter().all(|e| !e.item.starts_with("elsewhere")));
}

/// S4b acceptance: target mutation and process-swap trials with zero
/// misroutes. Each trial changes the target graph (a frame moves between
/// processes, the foreground moves between tabs) and then sends input that
/// names its document; the ledger must show every input in exactly the
/// document it named, in order, and a ref from before a process swap must
/// answer `stale_ref` without effect. `SCHLUB_TRIALS` overrides the count.
#[tokio::test]
async fn target_mutation_trials_never_misroute() {
    let trials: usize = std::env::var("SCHLUB_TRIALS").ok().and_then(|v| v.parse().ok()).unwrap_or(100);
    let h = H::with_second().await;
    h.go(None, "frames").await;
    let opened = h.ok("tab", json!({"kind": "new", "focus": false, "url": h.fx.s4_url("tabs?name=b")})).await;
    let t2 = opened["tab"]["tab"].as_str().unwrap_or_else(|| panic!("{opened}")).to_string();
    let (recs, frames) = frames_view(&h).await;
    let f = |t: &str| frames[t].0.clone();
    let mut stale = Some(ref_in(&recs, &f("Shipping"), "button", "Save"));
    let mut expected: Vec<(String, String)> = Vec::new();
    let mut swaps = 0;
    let start = Instant::now();
    let save_in = |frame: String, note: String| {
        let h = &h;
        async move {
            h.ok_on(Some("t1"), "act", json!({"kind": "fill", "target": {"label": "Name", "frame": frame}, "text": note})).await;
            h.ok_on(Some("t1"), "act", json!({"kind": "click", "target": {"role": "button", "name": "Save", "frame": frame}})).await;
        }
    };
    for i in 0..trials {
        let note = format!("t{i}");
        match i % 5 {
            0 => {
                // Process swap, then input into the moved frame.
                swaps += 1;
                let site = if swaps % 2 == 1 { h.fx.allowed_origin() } else { h.fx.second_origin() };
                let status = if swaps % 2 == 1 { "Shipping on the main site" } else { "Shipping on the second site" };
                h.ok_on(
                    Some("t1"),
                    "act",
                    json!({"kind": "click", "target": {"role": "button", "name": "Swap shipping"},
                           "expect": {"kind": "textEquals", "target": {"role": "status"}, "text": status}}),
                )
                .await;
                // The frame has its new document (and process) before input.
                let end = Instant::now() + Duration::from_secs(5);
                loop {
                    let (_, now) = frames_view(&h).await;
                    if now["Shipping"].1["origin"] == json!(site) {
                        break;
                    }
                    assert!(Instant::now() < end, "trial {i}: the frame did not move to {site}: {:?}", now["Shipping"]);
                    tokio::time::sleep(Duration::from_millis(20)).await;
                }
                save_in(f("Shipping"), note.clone()).await;
                expected.push(("frames".into(), format!("shipping:{note}")));
            }
            1 => {
                save_in(f("Billing"), note.clone()).await;
                expected.push(("frames".into(), format!("billing:{note}")));
            }
            2 => {
                save_in(f("Inner"), note.clone()).await;
                expected.push(("frames".into(), format!("inner:{note}")));
            }
            3 => {
                // The foreground moves to the other tab and back.
                h.ok_on(Some(&t2), "tab", json!({"kind": "focus"})).await;
                h.ok_on(Some(&t2), "act", json!({"kind": "fill", "target": {"label": "Note"}, "text": note})).await;
                h.ok_on(Some(&t2), "act", json!({"kind": "click", "target": {"role": "button", "name": "Save"}})).await;
                expected.push(("tabs".into(), format!("b:{note}")));
                h.ok_on(Some("t1"), "tab", json!({"kind": "focus"})).await;
            }
            _ => {
                // A ref from before the last swap never reaches the new document.
                if let Some(r) = stale.take() {
                    let o = h.on(Some("t1"), "act", json!({"kind": "click", "target": {"ref": r}})).await;
                    assert_eq!(code(&o), "stale_ref", "trial {i}: {}", show(&o));
                    assert_eq!(o.effect, Effect::None, "trial {i}");
                }
                save_in(f("Sandboxed"), note.clone()).await;
                expected.push(("frames".into(), format!("sandboxed:{note}")));
                let (recs, _) = frames_view(&h).await;
                stale = Some(ref_in(&recs, &f("Shipping"), "button", "Save"));
            }
        }
        // After every trial: exactly the inputs so far, each where it was sent.
        let end = Instant::now() + Duration::from_secs(4);
        let got = loop {
            let got: Vec<(String, String)> = h.ledger().into_iter().filter(|e| e.action == "save").map(|e| (e.page, e.item)).collect();
            if got.len() >= expected.len() || Instant::now() > end {
                break got;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        };
        assert_eq!(got, expected, "trial {i}: misrouted or missing input");
    }
    println!("{trials} trials, {swaps} process swaps, zero misroutes, {:.1} s", start.elapsed().as_secs_f64());
}

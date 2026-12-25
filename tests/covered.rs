//! Usability pass, defects found by the held-out evaluation (`docs/usability.md`).
//! These were found after the held-out suite was run, so they are regression
//! tests on Schlub's own fixture, not held-out results. On the `covered` page:
//!
//! * a row that is only behind a modal confirmation dialog is never verified
//!   as hidden (H17: Chrome leaves everything outside an open modal dialog out
//!   of the accessibility tree), while a row that really goes away still is;
//! * refs issued before the dialog opened keep working after it closes;
//! * a closed `<details>` section is a button that says it is closed (H04);
//! * a number field shows the number typed, not its float widening (H14).
//!
//! Effects are judged by the fixture's server ledger. Requires a supported
//! Chromium (`SCHLUB_TEST_ENGINE` selects one). Never silently skipped.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use schlub::client::{Call, Client};
use schlub::protocol::outcome::{Effect, Outcome};
use schlub_fixture::Fixture;
use serde_json::{Value, json};

fn exe() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_schlub"))
}

struct H {
    fx: Fixture,
    c: Client,
}

impl H {
    async fn start() -> H {
        let fx = Fixture::start().await.expect("fixture starts");
        let mut b = Client::builder(exe()).allow_origin(&fx.allowed_origin());
        if let Ok(e) = std::env::var("SCHLUB_TEST_ENGINE")
            && !e.is_empty()
        {
            b = b.engine(&e);
        }
        let c = b.spawn().await.expect("controller starts");
        H { fx, c }
    }

    async fn call(&self, op: &str, args: Value) -> Outcome {
        self.c.call(Call::new(op, args).with_timeout(Duration::from_secs(30))).await.expect("transport works")
    }

    async fn call_within(&self, op: &str, args: Value, ms: u64) -> Outcome {
        self.c.call(Call::new(op, args).with_timeout(Duration::from_millis(ms))).await.expect("transport works")
    }

    async fn ok(&self, op: &str, args: Value) -> Value {
        let o = self.call(op, args.clone()).await;
        assert!(o.ok, "{op} {args} failed: {}", show(&o));
        o.data.unwrap_or(Value::Null)
    }

    async fn open(&self, query: &str) {
        self.ok("navigate", json!({"kind": "go", "url": self.fx.s3_url(&format!("covered?{query}"))})).await;
    }

    /// The ledger, waiting briefly for `n` entries.
    async fn ledger(&self, n: usize) -> Vec<String> {
        let deadline = Instant::now() + Duration::from_secs(3);
        while self.fx.snapshot().s3.len() < n && Instant::now() < deadline {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        self.fx.snapshot().s3.iter().map(|e| format!("{} {}", e.action, e.item)).collect()
    }

    async fn close(self) {
        self.c.close().await.expect("controller exits cleanly");
    }
}

fn show(o: &Outcome) -> String {
    serde_json::to_string(o).unwrap_or_default()
}

/// The ref of the first record with this role and name in a view.
fn ref_of(view: &Value, role: &str, name: &str) -> String {
    view["nodes"]
        .as_array()
        .and_then(|ns| ns.iter().find(|n| n["role"] == role && n["name"] == name))
        .and_then(|n| n["ref"].as_str())
        .unwrap_or_else(|| panic!("no {role} {name:?} in {view}"))
        .to_string()
}

fn row(name: &str) -> Value {
    json!({"role": "row", "hasText": name})
}

fn remove_in(name: &str) -> Value {
    json!({"role": "button", "name": "Remove", "within": row(name)})
}

/// Both ways of making a modal dialog: `<dialog>.showModal()`, and a script
/// dialog (`aria-modal`) with `aria-hidden` on the page behind it. `covers`:
/// Chrome leaves the page behind this dialog out of the tree, so the answer
/// must say why the row cannot be checked (Chrome 159 keeps `aria-hidden`
/// content findable, where the row simply reads as still visible).
async fn behind_a_dialog(query: &str, covers: bool) {
    let h = H::start().await;
    h.open(query).await;
    let before = h.ok("observe", json!({"view": "structure"})).await;
    let grace_row = before["nodes"]
        .as_array()
        .and_then(|ns| ns.iter().find(|n| n["role"] == "row" && n["name"].as_str().is_some_and(|s| s.starts_with("Grace Hopper"))))
        .and_then(|n| n["ref"].as_str())
        .map(str::to_string);
    let semantic = h.ok("observe", json!({"view": "semantic"})).await;
    let remove_refs: Vec<String> = semantic["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|n| n["role"] == "button" && n["name"] == "Remove")
        .map(|n| n["ref"].as_str().unwrap().to_string())
        .collect();
    assert_eq!(remove_refs.len(), 3, "{semantic}");

    // The click only opens the confirmation. The row is behind the dialog,
    // not gone: the expectation must not be verified (it was, before).
    let o = h
        .call_within(
            "act",
            json!({"kind": "click", "target": remove_in("Grace Hopper"), "expect": {"kind": "hidden", "target": row("Grace Hopper")}}),
            3000,
        )
        .await;
    assert!(o.effect != Effect::Verified, "a row behind a dialog was verified as hidden: {}", show(&o));
    let text = show(&o);
    if covers {
        assert!(text.contains("A dialog is open"), "the answer says a dialog covers the page: {text}");
    }

    // A wait cannot decide it either, by ref or by count, while the dialog is open.
    if let Some(r) = &grace_row {
        let w = h.call_within("wait", json!({"until": {"kind": "hidden", "target": {"ref": r}}}), 600).await;
        assert!(!w.ok, "a ref behind a dialog read as hidden: {}", show(&w));
    }
    let w = h.call_within("wait", json!({"until": {"kind": "count", "target": {"role": "row"}, "max": 3}}), 600).await;
    assert!(!w.ok, "a count with an upper bound was decided behind a dialog: {}", show(&w));
    // A lower bound can still be met: matches can only be missing.
    let w =
        h.call_within("wait", json!({"until": {"kind": "count", "target": {"role": "button", "name": "Cancel"}, "min": 1}}), 2000).await;
    assert!(w.ok, "{}", show(&w));
    // A count scoped inside the open dialog sees all of it (PR #17 review):
    // the dialog holds exactly two buttons, which an upper bound may decide.
    if covers {
        let w = h
            .call_within(
                "wait",
                json!({"until": {"kind": "count", "target": {"role": "button", "within": {"role": "dialog"}}, "min": 2, "max": 2}}),
                2000,
            )
            .await;
        assert!(w.ok, "a count inside the open dialog was not decided: {}", show(&w));
        // And an absence there decides too.
        let w = h
            .call_within(
                "wait",
                json!({"until": {"kind": "hidden", "target": {"role": "button", "name": "Delete", "within": {"role": "dialog"}}}}),
                2000,
            )
            .await;
        assert!(w.ok, "an absence inside the open dialog was not decided: {}", show(&w));
        // A css target is matched in the DOM, which the dialog hides nothing
        // from, so its count is complete without a scope (PR #17 review).
        let w = h
            .call_within("wait", json!({"until": {"kind": "count", "target": {"css": "dialog[open] button"}, "min": 2, "max": 2}}), 2000)
            .await;
        assert!(w.ok, "a css count was not decided behind the dialog: {}", show(&w));
        // A ref names one element, so its count is complete too.
        let open = h.ok("observe", json!({"view": "semantic"})).await;
        let cancel = ref_of(&open, "button", "Cancel");
        let w = h.call_within("wait", json!({"until": {"kind": "count", "target": {"ref": cancel}, "min": 1, "max": 1}}), 2000).await;
        assert!(w.ok, "a ref count was not decided behind the dialog: {}", show(&w));
    }
    assert!(h.ledger(0).await.is_empty(), "nothing was confirmed");

    // Cancel. The refs read before the dialog opened still name their buttons.
    h.ok("act", json!({"kind": "click", "target": {"role": "button", "name": "Cancel"}})).await;
    let o = h.call("act", json!({"kind": "click", "target": {"ref": remove_refs[0]}})).await;
    assert!(o.ok, "a ref from before the dialog was retired: {}", show(&o));

    // Confirming really removes the row. The row's state just before the
    // click cannot be read (the dialog covered it), so the click is not
    // verified by it and says so; once the dialog has closed, a wait decides
    // that the row is gone.
    let o = h.call("act", json!({"kind": "click", "target": {"role": "button", "name": "Remove", "within": {"role": "dialog"}}, "expect": {"kind": "hidden", "target": row("Ada Byron")}})).await;
    assert!(o.ok, "{}", show(&o));
    if covers {
        assert!(o.effect != Effect::Verified, "{}", show(&o));
        assert!(show(&o).contains("expectation_unchecked"), "{}", show(&o));
    }
    h.ok("wait", json!({"until": {"kind": "hidden", "target": row("Ada Byron")}})).await;
    assert_eq!(h.ledger(1).await, vec!["remove Ada Byron"]);
    h.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_row_behind_a_modal_dialog_is_never_verified_hidden() {
    behind_a_dialog("", true).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_row_behind_a_script_dialog_is_never_verified_hidden() {
    behind_a_dialog("kind=aria", false).await;
}

/// A modal dialog inside a frame hides only that frame's document (PR #17
/// review): on the page around the frame an exact count and an absence decide
/// as usual, while the same questions inside the frame stay undecided until
/// its dialog closes.
#[tokio::test(flavor = "multi_thread")]
async fn a_dialog_in_a_frame_leaves_the_page_around_it_decidable() {
    let h = H::start().await;
    h.open("frame=1").await;
    let v = h.ok("observe", json!({"view": "structure"})).await;
    let f = v["nodes"]
        .as_array()
        .and_then(|ns| ns.iter().find(|n| n["role"] == "frame" && n["name"] == "Help"))
        .and_then(|n| n["holds"].as_str())
        .unwrap_or_else(|| panic!("no Help frame in {v}"))
        .to_string();
    h.ok("wait", json!({"until": {"kind": "visible", "target": {"role": "button", "name": "Got it", "frame": f}}})).await;

    // The page around the frame: exactly three Remove buttons, and no Delete.
    let w = h
        .call_within("wait", json!({"until": {"kind": "count", "target": {"role": "button", "name": "Remove"}, "min": 3, "max": 3}}), 2000)
        .await;
    assert!(w.ok, "a count on the page around a covered frame was not decided: {}", show(&w));
    let w = h.call_within("wait", json!({"until": {"kind": "hidden", "target": {"role": "button", "name": "Delete"}}}), 2000).await;
    assert!(w.ok, "an absence on the page around a covered frame was not decided: {}", show(&w));

    // Inside the frame the Topics list is behind the dialog.
    let topics = json!({"role": "listitem", "frame": f});
    let w = h.call_within("wait", json!({"until": {"kind": "count", "target": topics, "max": 2}}), 600).await;
    assert!(!w.ok, "a count behind the frame's dialog was decided: {}", show(&w));
    let w = h.call_within("wait", json!({"until": {"kind": "hidden", "target": {"text": "Exporting", "frame": f}}}), 600).await;
    assert!(!w.ok, "text behind the frame's dialog read as hidden: {}", show(&w));

    // Once the dialog closes, the frame decides again.
    h.ok("act", json!({"kind": "click", "target": {"role": "button", "name": "Got it", "frame": f}})).await;
    h.ok("wait", json!({"until": {"kind": "count", "target": topics, "min": 2, "max": 2}})).await;
    h.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_closed_section_is_a_button_that_says_it_is_closed() {
    let h = H::start().await;
    h.open("").await;
    let v = h.ok("observe", json!({"view": "semantic"})).await;
    let nodes = v["nodes"].as_array().unwrap();
    let archive = nodes.iter().find(|n| n["name"] == "Archive").unwrap_or_else(|| panic!("no Archive in {v}"));
    assert_eq!(archive["role"], "button", "{archive}");
    assert_eq!(archive["states"]["expanded"], false, "{archive}");
    let backups = nodes.iter().find(|n| n["name"] == "Backups").unwrap_or_else(|| panic!("no Backups in {v}"));
    assert_eq!(backups["states"]["expanded"], true, "{backups}");
    assert!(!nodes.iter().any(|n| n["name"] == "Compress backups"), "a closed section's controls are not shown: {v}");

    let archive_ref = ref_of(&v, "button", "Archive");
    let o = h
        .call("act", json!({"kind": "click", "target": {"ref": archive_ref}, "expect": {"kind": "visible", "target": {"role": "checkbox", "name": "Compress backups"}}}))
        .await;
    assert!(o.ok && o.effect == Effect::Verified, "{}", show(&o));
    let v = h.ok("observe", json!({"view": "semantic"})).await;
    let archive = v["nodes"].as_array().unwrap().iter().find(|n| n["name"] == "Archive").unwrap();
    assert_eq!(archive["states"]["expanded"], true, "{archive}");
    h.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_number_field_shows_the_number_typed() {
    let h = H::start().await;
    h.open("").await;
    for typed in ["51.86", "0.1", "183.06", "1234567.5"] {
        h.ok("act", json!({"kind": "fill", "target": {"role": "spinbutton", "name": "Amount"}, "text": typed})).await;
        let v = h.ok("observe", json!({"view": "semantic"})).await;
        let amount = v["nodes"].as_array().unwrap().iter().find(|n| n["name"] == "Amount").unwrap_or_else(|| panic!("{v}"));
        // Chrome keeps the value as a 32-bit float: shown at that precision.
        let want = format!("{}", typed.parse::<f32>().unwrap());
        assert_eq!(amount["value"], want.as_str(), "typed {typed}: {amount}");
    }
    h.close().await;
}

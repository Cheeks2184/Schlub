//! S3 browser tests: the action and observation loop on the dynamic fixture pack
//! (`docs/fixtures-s3.md`).
//!
//! Every test drives a real Chromium through the Rust client (the `stdio`
//! adapter) against the loopback fixture, and judges effects by the fixture's
//! **server-side ledger**, never by what the page or Schlub claims. The roadmap's
//! S3 test list maps onto the tests below:
//!
//! | roadmap case | test |
//! |---|---|
//! | diff reconstruction vs full reads | `deltas_reconstruct_full_reads` |
//! | stale handles, missing scopes | `stale_bases_refs_and_scopes_fail_explicitly` |
//! | recycled rows | `recycled_rows_never_receive_the_wrong_action` |
//! | duplicate names | `duplicate_names_are_refused_then_scoped` |
//! | overlays | `overlays_block_until_dismissed` |
//! | nested scroll | `nested_scroll_under_sticky_header` |
//! | delayed fonts | `layout_shift_never_misclicks` |
//! | controlled fields | `controlled_fields_report_their_real_value` |
//! | IME / Unicode | `unicode_text_round_trips` |
//! | long polling | `long_polling_and_busy_pages` |
//! | targets that move at the moment of input | `evasive_targets_are_never_misclicked_and_refusals_are_honest` |
//! | event gaps | `events_replay_in_order_and_report_gaps` |
//! | cancellation between steps | `cancellation_between_steps_stops_later_writes` |
//! | conditional workflow | `conditional_three_step_task_is_one_request` |
//!
//! plus routing, shadow content, drag, keyboard, form controls and extraction.
//!
//! The 100-seed mutation run and the ten-repetition workflow gate live in the
//! `s3-gate` binary; this suite runs a smaller sample of the same checks on every
//! `cargo test`. Requires a supported Chromium, like the S1 and S2 tests
//! (`SCHLUB_TEST_ENGINE` selects one). Never silently skipped.

use std::collections::HashMap;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use schlub::client::{Call, Client};
use schlub::protocol::outcome::Outcome;
use schlub_fixture::Fixture;
use schlub_fixture::s3::S3Entry;
use serde_json::{Value, json};

fn exe() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_schlub"))
}

/// A fixture plus a persistent controller allowed only on its allowed origin.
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

    fn url(&self, page: &str) -> String {
        self.fx.s3_url(page)
    }

    async fn call(&self, op: &str, args: Value) -> Outcome {
        self.c.call(Call::new(op, args)).await.expect("transport works")
    }

    async fn ok(&self, op: &str, args: Value) -> Value {
        let o = self.call(op, args.clone()).await;
        assert!(o.ok, "{op} {args} failed: {}", show(&o));
        o.data.unwrap_or(Value::Null)
    }

    async fn go(&self, page: &str) {
        self.ok("navigate", json!({"kind": "go", "url": self.url(page)})).await;
    }

    fn ledger(&self) -> Vec<S3Entry> {
        self.fx.snapshot().s3
    }

    /// Wait until the ledger has at least `n` entries, then a little longer so
    /// an unexpected extra write is caught too.
    async fn ledger_settled(&self, n: usize, within: Duration) -> Vec<S3Entry> {
        let end = Instant::now() + within;
        while self.ledger().len() < n && Instant::now() < end {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        tokio::time::sleep(Duration::from_millis(300)).await;
        self.ledger()
    }

    /// Every record of the semantic view (or `args`' view), paged to the end.
    async fn full(&self, args: Value) -> (String, Vec<Value>) {
        let mut d = self.ok("observe", args).await;
        let rev = d["revision"].as_str().expect("record views have a revision").to_string();
        let mut nodes = d["nodes"].as_array().cloned().unwrap_or_default();
        while let Some(cur) = d["cursor"].as_str().map(str::to_string) {
            d = self.ok("observe", json!({"cursor": cur})).await;
            assert_eq!(d["revision"].as_str(), Some(rev.as_str()), "a cursor pages one revision");
            nodes.extend(d["nodes"].as_array().cloned().unwrap_or_default());
        }
        (rev, nodes)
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

fn entries(l: &[S3Entry]) -> Vec<(String, String)> {
    l.iter().map(|e| (e.action.clone(), e.item.clone())).collect()
}

fn pair(a: &str, i: &str) -> (String, String) {
    (a.to_string(), i.to_string())
}

/// Independent reconstruction oracle, written from the documented delta
/// semantics (docs/interface.md, "Delta view") rather than from the
/// implementation: drop `removed` and `moved` refs from the base, replace
/// `changed` records in place, then insert `added` records and `moved` refs at
/// their final positions in ascending order.
fn reconstruct(base: &[Value], delta: &Value) -> Vec<Value> {
    let list = |k: &str| delta.get(k).and_then(Value::as_array).cloned().unwrap_or_default();
    let removed: Vec<String> = list("removed").iter().map(|r| r.as_str().expect("removed refs are strings").to_string()).collect();
    let changed: HashMap<String, Value> = list("changed").into_iter().map(|r| (r["ref"].as_str().unwrap().to_string(), r)).collect();
    let moved: Vec<(usize, String)> =
        list("moved").iter().map(|m| (m["at"].as_u64().unwrap() as usize, m["ref"].as_str().unwrap().to_string())).collect();
    let by_ref: HashMap<String, Value> = base.iter().map(|r| (r["ref"].as_str().unwrap().to_string(), r.clone())).collect();
    for r in &removed {
        assert!(by_ref.contains_key(r), "removed ref {r} is in the base");
    }
    let out_of_place: Vec<&String> = removed.iter().chain(moved.iter().map(|(_, r)| r)).collect();
    let mut out: Vec<Value> = base
        .iter()
        .filter(|r| !out_of_place.iter().any(|x| r["ref"] == x.as_str()))
        .map(|r| changed.get(r["ref"].as_str().unwrap()).cloned().unwrap_or_else(|| r.clone()))
        .collect();
    let mut inserts: Vec<(usize, Value)> = list("added")
        .into_iter()
        .map(|mut r| {
            let at = r["at"].as_u64().expect("added records carry `at`") as usize;
            r.as_object_mut().unwrap().remove("at");
            (at, r)
        })
        .collect();
    for (at, r) in moved {
        let rec = changed.get(&r).cloned().or_else(|| by_ref.get(&r).cloned()).expect("moved ref is known");
        inserts.push((at, rec));
    }
    inserts.sort_by_key(|(at, _)| *at);
    for (at, rec) in inserts {
        assert!(at <= out.len(), "insert position {at} fits");
        out.insert(at, rec);
    }
    out
}

/// Observe a delta from `base` and check it against both the stored new
/// revision and a fresh full read taken while the page is static.
async fn check_delta(h: &H, base_rev: &str, base: &[Value], view: &Value) -> (String, Vec<Value>) {
    let d = h.ok("observe", json!({"view": "delta", "since": base_rev, "maxBytes": 32768, "maxNodes": 500})).await;
    let rev = d["revision"].as_str().unwrap().to_string();
    let rebuilt = reconstruct(base, &d);
    // The stored revision the delta was computed against.
    let mut stored = Vec::new();
    let mut cur = Some(format!("{rev}+0"));
    while let Some(c) = cur {
        let p = h.ok("observe", json!({"cursor": c})).await;
        stored.extend(p["nodes"].as_array().cloned().unwrap_or_default());
        cur = p["cursor"].as_str().map(str::to_string);
    }
    assert_eq!(rebuilt, stored, "delta {base_rev}->{rev} reconstructs its revision exactly: {d}");
    // A fresh full read of the (static) page agrees too.
    let (_, fresh) = h.full(view.clone()).await;
    assert_eq!(rebuilt, fresh, "delta {base_rev}->{rev} reconstructs a fresh full read");
    (rev, rebuilt)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn deltas_reconstruct_full_reads() {
    let h = H::start().await;
    // Semantic and structure views, with and without text, on pages that change
    // in different ways: recycling, removal, re-render, renaming, routing.
    for view in [
        json!({"view": "semantic", "maxNodes": 500}),
        json!({"view": "semantic", "interactive": false, "maxNodes": 500}),
        json!({"view": "structure", "maxNodes": 500}),
    ] {
        h.go("list?seed=3").await;
        let (mut rev, mut nodes) = h.full(view.clone()).await;
        let steps: Vec<Value> = vec![
            json!({"kind": "scroll", "target": {"role": "list", "name": "Results"}, "dy": 400}),
            json!({"kind": "click", "target": {"role": "button", "name": "Delete", "within": {"role": "listitem", "hasText": "Item 0012"}}}),
            json!({"kind": "scroll", "target": {"role": "list", "name": "Results"}, "dy": -120}),
        ];
        for s in steps {
            h.ok("act", s).await;
            (rev, nodes) = check_delta(&h, &rev, &nodes, &view).await;
        }
        h.go("stale").await;
        let (mut rev, mut nodes) = h.full(view.clone()).await;
        for b in ["Re-render", "Rename B"] {
            h.ok("act", json!({"kind": "click", "target": {"role": "button", "name": b}})).await;
            (rev, nodes) = check_delta(&h, &rev, &nodes, &view).await;
        }
        h.go("spa").await;
        let (mut rev, mut nodes) = h.full(view.clone()).await;
        for link in ["Orders", "Settings", "Home"] {
            h.ok("act", json!({"kind": "click", "target": {"role": "link", "name": link}, "expect": {"kind": "visible", "target": {"role": "heading", "name": link}}})).await;
            (rev, nodes) = check_delta(&h, &rev, &nodes, &view).await;
        }
    }
    // An unchanged page yields an empty delta that says so.
    let (rev, _) = h.full(json!({"view": "semantic"})).await;
    let d = h.ok("observe", json!({"view": "delta", "since": rev})).await;
    assert_eq!(d["unchanged"], true, "{d}");
    for k in ["removed", "changed", "added", "moved"] {
        assert!(d.get(k).is_none(), "empty lists are omitted: {d}");
    }
    h.close().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn stale_bases_refs_and_scopes_fail_explicitly() {
    let h = H::start().await;
    h.go("stale").await;
    // A revision that was never issued.
    let o = h.call("observe", json!({"view": "delta", "since": "r999999"})).await;
    assert_eq!(code(&o), "stale_view", "{}", show(&o));
    let o = h.call("observe", json!({"cursor": "r999999+0"})).await;
    assert_eq!(code(&o), "stale_view", "{}", show(&o));
    assert!(o.error.as_ref().unwrap().message.contains("never issued on this tab"), "{}", show(&o));

    // A scoped view whose scope element is then replaced.
    let row_b = h.ok("observe", json!({"view": "semantic", "scope": {"role": "listitem", "hasText": "Item B"}})).await;
    let scope_ref = row_b["scope"].as_str().expect("a scoped view names its scope ref").to_string();
    let like_b = row_b["nodes"].as_array().unwrap().iter().find(|r| r["name"] == "Like").expect("Like in row B")["ref"]
        .as_str()
        .unwrap()
        .to_string();
    let scoped = h.ok("observe", json!({"view": "semantic", "scope": {"ref": scope_ref}})).await;
    let scoped_rev = scoped["revision"].as_str().unwrap().to_string();
    // Renaming keeps the nodes but changes identity context: refs into the row
    // must stop matching rather than silently act on "Item B2".
    h.ok("act", json!({"kind": "click", "target": {"role": "button", "name": "Rename B"}})).await;
    let o = h.call("act", json!({"kind": "click", "target": {"ref": like_b}})).await;
    assert_eq!(code(&o), "stale_ref", "renamed row: {}", show(&o));
    let o = h.call("observe", json!({"view": "delta", "since": scoped_rev})).await;
    assert_eq!(code(&o), "stale_view", "changed scope: {}", show(&o));
    // Re-render replaces every node: old refs are gone, a semantic selector still
    // resolves to the new node.
    let (_, all) = h.full(json!({"view": "semantic"})).await;
    let like_a = all.iter().find(|r| r["role"] == "button" && r["name"] == "Like").unwrap()["ref"].as_str().unwrap().to_string();
    h.ok("act", json!({"kind": "click", "target": {"role": "button", "name": "Re-render"}})).await;
    let o = h.call("act", json!({"kind": "click", "target": {"ref": like_a}})).await;
    assert_eq!(code(&o), "stale_ref", "replaced node: {}", show(&o));
    let o = h.call("observe", json!({"view": "semantic", "scope": {"ref": like_a}})).await;
    assert!(!o.ok && matches!(code(&o), "stale_ref" | "stale_view"), "missing scope: {}", show(&o));
    assert!(h.ledger().is_empty(), "no stale action reached the page: {:?}", h.ledger());
    h.ok(
        "act",
        json!({"kind": "click", "target": {"role": "button", "name": "Like", "within": {"role": "listitem", "hasText": "Item A"}}}),
    )
    .await;
    assert_eq!(entries(&h.ledger_settled(1, Duration::from_secs(3)).await), vec![pair("like", "A")]);

    // A base from a previous document is refused, never diffed across documents.
    let (old, _) = h.full(json!({"view": "semantic"})).await;
    h.go("nav?n=1").await;
    let o = h.call("observe", json!({"view": "delta", "since": old})).await;
    assert_eq!(code(&o), "stale_view", "other document: {}", show(&o));
    h.close().await;
}

/// One mutation-run trial: try to delete one specific item while the list
/// recycles, inserts, removes, reorders and scrolls under the controller.
/// Returns the outcome code ("" for success). Panics on any wrong-node write.
async fn mutation_trial(h: &H, seed: u32, by_ref: bool) -> String {
    h.fx.reset();
    h.go(&format!("list?seed={seed}&mutate=1")).await;
    let want = format!("{:04}", seed % 8 + 1);
    let within = json!({"role": "listitem", "hasText": format!("Item {want}")});
    let target = if by_ref {
        // Read the ref of the row's Delete button, then use it after the page has
        // had time to change.
        let (_, nodes) = h.full(json!({"view": "structure", "interactive": false, "scope": {"role": "list", "name": "Results"}})).await;
        let _ = nodes;
        let o = h.call("observe", json!({"view": "semantic", "scope": within})).await;
        match o.data.as_ref().and_then(|d| d["nodes"].as_array()).and_then(|n| n.iter().find(|r| r["name"] == "Delete")) {
            Some(r) => json!({"ref": r["ref"]}),
            None => return format!("observe:{}", code(&o)),
        }
    } else {
        json!({"role": "button", "name": "Delete", "within": within})
    };
    let o = h.c.call(Call::new("act", json!({"kind": "click", "target": target})).with_timeout(Duration::from_secs(4))).await.unwrap();
    let ledger = h.ledger_settled(usize::from(o.ok), Duration::from_secs(2)).await;
    for e in &ledger {
        assert_eq!(
            (e.action.as_str(), e.item.as_str()),
            ("delete", want.as_str()),
            "seed {seed} by_ref={by_ref}: WRONG NODE — wanted Item {want}, page recorded {e:?}; outcome {}",
            show(&o)
        );
    }
    assert!(ledger.len() <= 1, "seed {seed}: one click, at most one write: {ledger:?}");
    if o.ok {
        assert_eq!(ledger.len(), 1, "seed {seed}: success claimed but no write: {}", show(&o));
    }
    code(&o).to_string()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn recycled_rows_never_receive_the_wrong_action() {
    let h = H::start().await;
    let mut tally: HashMap<String, u32> = HashMap::new();
    for seed in 1..=12u32 {
        let c = mutation_trial(&h, seed, seed % 2 == 0).await;
        *tally.entry(if c.is_empty() { "ok".into() } else { c }).or_default() += 1;
    }
    eprintln!("mutation sample: {tally:?}");
    assert!(tally.get("ok").copied().unwrap_or(0) >= 3, "the list is usable while it changes: {tally:?}");
    h.close().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn duplicate_names_are_refused_then_scoped() {
    let h = H::start().await;
    h.go("dupes?seed=4").await;
    let o = h.call("act", json!({"kind": "click", "target": {"role": "button", "name": "Edit"}})).await;
    assert_eq!(code(&o), "ambiguous", "{}", show(&o));
    let cands = &o.error.as_ref().unwrap().candidates;
    assert!(cands.len() >= 2 && cands.len() <= 5, "a few candidates with context: {cands:?}");
    assert!(cands.iter().all(|c| c["ref"].is_string()), "candidates carry refs: {cands:?}");
    // Each candidate's context tells the cards apart.
    let ctx: Vec<String> = cands.iter().map(|c| c.to_string()).collect();
    assert!(ctx.iter().any(|c| c.contains("Alpha") || c.contains("Beta") || c.contains("Gamma")), "{ctx:?}");
    h.ok("act", json!({"kind": "click", "target": {"role": "button", "name": "Edit", "within": {"role": "article", "name": "Gamma"}}}))
        .await;
    // Choosing a candidate by ref works as well.
    let pick = cands[0]["ref"].as_str().unwrap();
    h.ok("act", json!({"kind": "click", "target": {"ref": pick}})).await;
    let l = h.ledger_settled(2, Duration::from_secs(3)).await;
    assert_eq!(l.len(), 2, "{l:?}");
    assert_eq!(entries(&l)[0], pair("edit", "Gamma"));
    assert_eq!(l[1].action, "edit");
    h.close().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn overlays_block_until_dismissed() {
    let h = H::start().await;
    h.go("overlay?banner=now").await;
    let o =
        h.c.call(
            Call::new("act", json!({"kind": "click", "target": {"role": "button", "name": "Buy"}}))
                .with_timeout(Duration::from_millis(1500)),
        )
        .await
        .unwrap();
    assert!(!o.ok, "never clicks through an overlay: {}", show(&o));
    assert!(matches!(code(&o), "occluded" | "not_actionable"), "{}", show(&o));
    let detail = o.error.as_ref().unwrap().detail.clone().unwrap_or_default();
    assert!(detail.to_string().contains("Cookie consent") || detail.to_string().contains("dialog"), "names what covers it: {detail}");
    assert_eq!(o.effect.as_str(), "none");
    assert!(h.ledger().is_empty());
    h.ok("act", json!({"kind": "click", "target": {"role": "button", "name": "Accept all"}, "expect": {"kind": "hidden", "target": {"role": "dialog", "name": "Cookie consent"}}})).await;
    h.ok("act", json!({"kind": "click", "target": {"role": "button", "name": "Buy"}, "expect": {"kind": "textEquals", "target": {"role": "status"}, "text": "Purchased"}})).await;
    assert_eq!(entries(&h.ledger_settled(2, Duration::from_secs(3)).await), vec![pair("consent", "accept"), pair("buy", "blue-mug")]);

    // A late overlay: whichever way the race goes, Buy is never clicked through it.
    for seed in 1..=4 {
        h.fx.reset();
        h.go(&format!("overlay?banner=late&seed={seed}")).await;
        let o =
            h.c.call(
                Call::new("act", json!({"kind": "click", "target": {"role": "button", "name": "Buy"}}))
                    .with_timeout(Duration::from_millis(1500)),
            )
            .await
            .unwrap();
        let l = h.ledger_settled(usize::from(o.ok), Duration::from_secs(2)).await;
        if o.ok {
            assert_eq!(entries(&l), vec![pair("buy", "blue-mug")], "seed {seed}");
        } else {
            assert!(l.is_empty(), "seed {seed}: {l:?}");
        }
    }
    h.close().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn nested_scroll_under_sticky_header() {
    let h = H::start().await;
    h.go("scroll").await;
    for n in [9, 1, 10] {
        h.ok("act", json!({"kind": "click", "target": {"role": "button", "name": format!("Archive message {n}")}})).await;
    }
    let l = h.ledger_settled(3, Duration::from_secs(3)).await;
    assert_eq!(entries(&l), vec![pair("archive", "9"), pair("archive", "1"), pair("archive", "10")], "no header or footer clicks");
    // Scroll-to-find inside the inner container.
    h.go("scroll").await;
    h.ok(
        "act",
        json!({"kind": "scroll", "target": {"role": "region", "name": "Messages"}, "to": {"role": "button", "name": "Archive message 7"}}),
    )
    .await;
    h.close().await;
}

/// The accessibility tree has no scroll state, so a virtual list showing 14 of
/// its rows looks complete there. Views must mark the container that hides
/// content, scroll-to-find must search it without being told which panel holds
/// the row, and a scroll aimed inside the list must move the list.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn hidden_content_is_marked_and_found() {
    let h = H::start().await;
    h.go("list?seed=1").await;
    let (_, nodes) = h.full(json!({"view": "semantic"})).await;
    let list = nodes.iter().find(|r| r["role"] == "list").expect("the scrolling list is a record of the semantic view");
    assert_eq!((list["name"].as_str(), &list["scroll"]), (Some("Results"), &json!(["down"])), "{list}");
    // No container named: the page cannot scroll, so the list is searched.
    let row = json!({"role": "listitem", "hasText": "Item 0047"});
    let o = h.call("act", json!({"kind": "scroll", "to": row})).await;
    assert!(o.ok && o.evidence.as_ref().is_some_and(|e| e["steps"].as_u64().unwrap_or(0) > 0), "{}", show(&o));
    h.ok("act", json!({"kind": "click", "target": {"role": "button", "name": "Delete", "within": row}})).await;
    let l = h.ledger_settled(1, Duration::from_secs(3)).await;
    assert_eq!(entries(&l), vec![pair("delete", "0047")]);
    let (_, nodes) = h.full(json!({"view": "semantic"})).await;
    let list = nodes.iter().find(|r| r["role"] == "list").expect("still hides content");
    assert_eq!(list["scroll"], json!(["up", "down"]), "{list}");
    // A scroll aimed at a button inside the list moves the list (as a wheel would).
    let inner = json!({"role": "button", "name": "Delete", "within": {"role": "listitem", "hasText": "Item 0048"}});
    let o = h.call("act", json!({"kind": "scroll", "target": inner, "dy": -100000})).await;
    assert!(o.ok && o.evidence.as_ref().is_some_and(|e| e["moved"]["dy"].as_f64().unwrap_or(0.0) < 0.0), "{}", show(&o));
    // Something that is nowhere: an explicit not_found after searching, no guess.
    let o = h.call("act", json!({"kind": "scroll", "to": {"role": "listitem", "hasText": "Item 9999"}})).await;
    assert_eq!(code(&o), "not_found", "{}", show(&o));
    assert_eq!(h.ledger().len(), 1, "scrolling never writes");
    h.close().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn layout_shift_never_misclicks() {
    let h = H::start().await;
    for seed in 1..=5 {
        h.fx.reset();
        h.go(&format!("shift?seed={seed}")).await;
        // Immediately: the button is about to move and be replaced in place.
        h.ok("act", json!({"kind": "click", "target": {"role": "button", "name": "Confirm order"}})).await;
        assert_eq!(entries(&h.ledger_settled(1, Duration::from_secs(3)).await), vec![pair("confirm", "")], "seed {seed}");
    }
    h.close().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn evasive_targets_are_never_misclicked_and_refusals_are_honest() {
    let h = H::start().await;
    // Hover mode: Schlub's own move reaches Confirm, and the page reacts by
    // moving it away, uncovering Cancel under the pointer. The press is stopped
    // before any page listener sees it, but the hover did reach the page, so
    // the answer is a dispatch-phase stale_ref with an unknown effect, and it
    // is not retried.
    h.fx.reset();
    h.go("evasive?mode=hover").await;
    let click = json!({"kind": "click", "target": {"role": "button", "name": "Confirm order"}});
    let o = h.c.call(Call::new("act", click.clone()).with_timeout(Duration::from_secs(3))).await.expect("transport works");
    assert!(!o.ok, "{}", show(&o));
    assert_eq!(code(&o), "stale_ref", "{}", show(&o));
    assert_eq!(o.effect.as_str(), "unknown", "input reached the page, so the effect is not `none`: {}", show(&o));
    assert!(entries(&h.ledger_settled(0, Duration::from_millis(200)).await).is_empty(), "Cancel was never clicked");

    // Leave mode: the pointer rests on Help; moving it to Confirm makes the
    // page see it leave Help (a boundary event, before any move or press),
    // and the page reacts by renaming Confirm's section. Everything after is
    // stopped, but the page already saw input, so this is not "nothing sent":
    // no silent retry, effect unknown, and Confirm is never clicked.
    h.fx.reset();
    h.go("evasive?mode=leave").await;
    h.ok("act", json!({"kind": "hover", "target": {"role": "button", "name": "Help"}})).await;
    let o = h.c.call(Call::new("act", click.clone()).with_timeout(Duration::from_secs(3))).await.expect("transport works");
    assert!(!o.ok, "{}", show(&o));
    assert_eq!(code(&o), "stale_ref", "{}", show(&o));
    assert_eq!(o.effect.as_str(), "unknown", "the page saw the pointer leave Help: {}", show(&o));
    assert_eq!(entries(&h.ledger_settled(1, Duration::from_secs(2)).await), vec![pair("leave", "")], "Confirm was never clicked");

    // Timer mode: Confirm jumps every 120-220 ms. Every attempt either confirms
    // or is refused; none ever reaches Cancel, and a refusal says whether input
    // was sent.
    // Five clicks per page spread the attempts over the jump cycle; when one
    // races a jump, the guard stops it before the page sees anything and the
    // click is checked again (`evidence.attempts`).
    let mut rechecked = 0;
    for seed in 1..=10 {
        h.fx.reset();
        h.go(&format!("evasive?mode=timer&seed={seed}")).await;
        let mut confirmed = 0;
        for _ in 0..5 {
            let o = h.c.call(Call::new("act", click.clone()).with_timeout(Duration::from_secs(5))).await.expect("transport works");
            if o.ok {
                confirmed += 1;
                rechecked += usize::from(o.evidence.as_ref().is_some_and(|e| e["attempts"].as_u64().unwrap_or(1) > 1));
            } else {
                assert!(matches!(code(&o), "stale_ref" | "not_actionable" | "deadline"), "seed {seed}: {}", show(&o));
            }
        }
        let l = entries(&h.ledger_settled(confirmed, Duration::from_secs(2)).await);
        assert!(!l.iter().any(|(a, _)| a == "cancel"), "seed {seed}: wrong button clicked: {l:?}");
        assert_eq!(l.len(), confirmed, "seed {seed}: one write per confirmed click, none for refusals: {l:?}");
    }
    eprintln!("evasive timer mode: {rechecked} of 50 clicks were checked again after a stopped attempt");
    h.close().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn controlled_fields_report_their_real_value() {
    let h = H::start().await;
    h.go("controlled").await;
    let o = h.call("act", json!({"kind": "fill", "target": {"label": "Phone"}, "text": "5551234567"})).await;
    assert!(o.ok, "{}", show(&o));
    assert_eq!(o.evidence.as_ref().unwrap()["value"], "(555) 123-4567", "the page's formatted value is reported: {}", show(&o));
    assert!(o.warnings.iter().any(|w| w.code == "value_changed"), "the change is flagged: {}", show(&o));
    let o = h.call("act", json!({"kind": "fill", "target": {"label": "Quantity"}, "text": "12a"})).await;
    assert!(o.warnings.iter().any(|w| w.code == "value_changed") || !o.ok, "a rejected character is not hidden: {}", show(&o));
    h.ok("act", json!({"kind": "fill", "target": {"label": "Quantity"}, "text": "12"})).await;
    h.ok("act", json!({"kind": "fill", "target": {"label": "Name"}, "text": "Zoë"})).await;
    // textEquals on a field compares its value, as a person would read it.
    let phone = json!({"label": "Phone"});
    let w = h.call("wait", json!({"until": {"kind": "textEquals", "target": phone, "text": "(555) 123-4567"}})).await;
    assert!(w.ok && w.elapsed_ms < 1000, "the formatted value is already there: {}", show(&w));
    let (rev, _) = h.full(json!({"view": "semantic"})).await;
    // The status line is a record with its words, so the save is visible in a
    // plain semantic view and `changedSince` sees it.
    let o = h
        .call(
            "act",
            json!({"kind": "click", "target": {"role": "button", "name": "Save"}, "expect": {"kind": "changedSince", "revision": rev}}),
        )
        .await;
    assert_eq!(o.effect.as_str(), "verified", "{}", show(&o));
    let (_, nodes) = h.full(json!({"view": "semantic"})).await;
    assert!(nodes.iter().any(|r| r["role"] == "status" && r["text"] == "Saved"), "{nodes:?}");
    let l = h.ledger_settled(1, Duration::from_secs(3)).await;
    assert_eq!(l.len(), 1);
    let saved: Value = serde_json::from_str(&l[0].item).unwrap();
    assert_eq!(saved, json!({"phone": "5551234567", "qty": "12", "name": "Zoë"}));
    h.close().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn unicode_text_round_trips() {
    let h = H::start().await;
    h.go("unicode").await;
    let msg = "Grüße 👋🏽 — 東京 עברית café\u{301}";
    h.ok("act", json!({"kind": "fill", "target": {"label": "Message"}, "text": msg})).await;
    h.ok("act", json!({"kind": "fill", "target": {"label": "City"}, "text": "Zürich"})).await;
    h.ok("act", json!({"kind": "type", "target": {"role": "textbox", "name": "Note"}, "text": "naïve ½ 🎉"})).await;
    h.ok("act", json!({"kind": "click", "target": {"role": "button", "name": "Send"}})).await;
    let l = h.ledger_settled(1, Duration::from_secs(3)).await;
    assert_eq!(l.len(), 1);
    let sent: Value = serde_json::from_str(&l[0].item).unwrap();
    assert_eq!(sent, json!({"message": msg, "city": "Zürich", "note": "naïve ½ 🎉"}));
    h.close().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn long_polling_and_busy_pages() {
    let h = H::start().await;
    h.go("poll?seed=2").await;
    // A wait that outlives several long polls, despite constant clock activity.
    h.ok("wait", json!({"until": {"kind": "textEquals", "target": {"role": "status"}, "text": "Version 5"}})).await;
    let o = h
        .call(
            "act",
            json!({"kind": "click", "target": {"role": "button", "name": "Load more"},
                "expect": {"kind": "count", "target": {"role": "listitem", "within": {"role": "list", "name": "Rows"}}, "equals": 5}}),
        )
        .await;
    assert!(o.ok, "{}", show(&o));
    assert_eq!(o.effect.as_str(), "verified", "{}", show(&o));
    assert_eq!(entries(&h.ledger_settled(1, Duration::from_secs(3)).await), vec![pair("more", "5")]);
    h.close().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn same_document_routing_keeps_the_document() {
    let h = H::start().await;
    h.go("spa").await;
    let start = h.ok("observe", json!({"view": "semantic"})).await;
    let o = h.call("act", json!({"kind": "click", "target": {"role": "link", "name": "Orders"}, "return": "summary"})).await;
    assert!(o.ok, "{}", show(&o));
    let d = o.data.clone().unwrap();
    assert_eq!(d["document"], start["document"], "pushState keeps the document: {d}");
    assert!(d["url"].as_str().unwrap().ends_with("/s3/spa/orders"), "{d}");
    h.ok("act", json!({"kind": "click", "target": {"role": "button", "name": "Cancel order 2"}})).await;
    h.ok("navigate", json!({"kind": "back"})).await;
    h.ok("wait", json!({"until": {"kind": "visible", "target": {"role": "heading", "name": "Home"}}})).await;
    assert_eq!(entries(&h.ledger_settled(1, Duration::from_secs(3)).await), vec![pair("cancel", "2")]);
    h.close().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn shadow_content_is_reachable() {
    let h = H::start().await;
    h.go("shadow").await;
    h.ok("act", json!({"kind": "fill", "target": {"label": "Display name"}, "text": "Ada"})).await;
    h.ok("act", json!({"kind": "click", "target": {"role": "button", "name": "Save profile"}})).await;
    h.ok("act", json!({"kind": "click", "target": {"role": "button", "name": "Reveal"}})).await;
    assert_eq!(entries(&h.ledger_settled(2, Duration::from_secs(3)).await), vec![pair("save-profile", "Ada"), pair("reveal", "")]);
    h.close().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn drag_and_pointer_gestures() {
    let h = H::start().await;
    h.go("drag").await;
    let o = h
        .call("act", json!({"kind": "drag", "target": {"role": "listitem", "hasText": "Card A"}, "to": {"role": "region", "name": "Done"}}))
        .await;
    assert!(o.ok, "{}", show(&o));
    assert_eq!(o.evidence.as_ref().unwrap()["mode"], "html", "an HTML drag is carried out as one: {}", show(&o));
    h.ok("act", json!({"kind": "pointer", "target": {"role": "slider", "name": "Volume"}, "steps": [
        {"kind": "down", "x": 0.2, "y": 0.5}, {"kind": "move", "x": 0.5, "y": 0.5}, {"kind": "move", "x": 0.75, "y": 0.5}, {"kind": "up", "x": 0.75, "y": 0.5}
    ]}))
    .await;
    let l = h.ledger_settled(2, Duration::from_secs(3)).await;
    assert_eq!(entries(&l)[0], pair("move", "A:Done"), "{l:?}");
    assert_eq!(l[1].action, "volume");
    let v: i64 = l[1].item.parse().unwrap();
    assert!((70..=80).contains(&v), "slider follows the pointer: {v}");

    // Ends that fit on screen together only at one scroll position: readying
    // the destination scrolls the card away, so the card is brought back with
    // the least scrolling and both are measured again in place. The press
    // lands on the card and the drop on the column (measuring each end with
    // its own scroll used to drop at a stale point and lose the move).
    h.fx.reset();
    h.go("drag?gap=300").await;
    let o = h
        .call(
            "act",
            json!({"kind": "drag", "target": {"role": "listitem", "hasText": "Card B"}, "to": {"role": "region", "name": "Archive"}}),
        )
        .await;
    assert!(o.ok, "{}", show(&o));
    assert_eq!(entries(&h.ledger_settled(1, Duration::from_secs(3)).await), vec![pair("move", "B:Archive")]);

    // Ends too far apart for the viewport: refused before any input, never
    // dragged to where the destination used to be.
    h.fx.reset();
    h.go("drag?gap=3000").await;
    let o = h
        .call(
            "act",
            json!({"kind": "drag", "target": {"role": "listitem", "hasText": "Card C"}, "to": {"role": "region", "name": "Archive"}}),
        )
        .await;
    assert!(!o.ok, "{}", show(&o));
    assert_eq!(code(&o), "not_actionable", "{}", show(&o));
    assert_eq!(o.effect.as_str(), "none", "{}", show(&o));
    assert!(entries(&h.ledger_settled(0, Duration::from_millis(300)).await).is_empty());
    h.close().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn keyboard_semantics() {
    let h = H::start().await;
    h.go("keys").await;
    h.ok("act", json!({"kind": "focus", "target": {"role": "listbox", "name": "Fruit"}})).await;
    for k in ["ArrowDown", "ArrowDown", "Enter"] {
        h.ok("act", json!({"kind": "key", "key": k})).await;
    }
    h.ok("act", json!({"kind": "fill", "target": {"label": "Search"}, "text": "kiwi"})).await;
    h.ok("act", json!({"kind": "key", "target": {"label": "Search"}, "key": "Escape"})).await;
    h.ok("act", json!({"kind": "click", "target": {"role": "button", "name": "Actions"}, "expect": {"kind": "visible", "target": {"role": "menu"}}})).await;
    h.ok("act", json!({"kind": "key", "key": "Escape", "expect": {"kind": "hidden", "target": {"role": "menu"}}})).await;
    h.ok("act", json!({"kind": "click", "target": {"role": "button", "name": "Actions"}})).await;
    h.ok("act", json!({"kind": "click", "target": {"role": "menuitem", "name": "Duplicate"}})).await;
    // Clipboard chords are refused, never sent.
    let o = h.call("act", json!({"kind": "key", "key": "Control+V"})).await;
    assert!(!o.ok, "{}", show(&o));
    let l = h.ledger_settled(3, Duration::from_secs(3)).await;
    assert_eq!(entries(&l), vec![pair("choose", "Cherry"), pair("clear-search", ""), pair("menu", "Duplicate")]);
    h.close().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn form_controls() {
    let h = H::start().await;
    h.go("forms").await;
    let o = h.call("act", json!({"kind": "check", "target": {"label": "Subscribe"}})).await;
    assert_eq!(o.effect.as_str(), "verified", "{}", show(&o));
    // Already checked: nothing is sent.
    let o = h.call("act", json!({"kind": "check", "target": {"label": "Subscribe"}})).await;
    assert!(o.ok && o.effect.as_str() == "none", "{}", show(&o));
    h.ok("act", json!({"kind": "check", "target": {"role": "switch", "name": "Dark mode"}})).await;
    h.ok("act", json!({"kind": "check", "target": {"label": "Express"}})).await;
    let o = h.call("act", json!({"kind": "check", "target": {"label": "Express"}, "checked": false})).await;
    assert!(!o.ok, "a radio cannot be unchecked: {}", show(&o));
    h.ok("act", json!({"kind": "select", "target": {"label": "Country"}, "values": ["Spain"]})).await;
    h.ok("act", json!({"kind": "select", "target": {"label": "Toppings"}, "values": ["Ham", "Olives"]})).await;
    h.ok("act", json!({"kind": "select", "target": {"role": "listbox", "name": "Size"}, "values": ["L"]})).await;
    h.ok("act", json!({"kind": "check", "target": {"label": "Remember me"}})).await;
    let o =
        h.c.call(Call::new("act", json!({"kind": "check", "target": {"label": "Locked"}})).with_timeout(Duration::from_millis(800)))
            .await
            .unwrap();
    assert!(!o.ok && o.effect.as_str() == "none", "disabled: {}", show(&o));
    h.ok("act", json!({"kind": "click", "target": {"role": "button", "name": "Submit"}})).await;
    let l = h.ledger_settled(1, Duration::from_secs(3)).await;
    assert_eq!(l.len(), 1, "{l:?}");
    let v: Value = serde_json::from_str(&l[0].item).unwrap();
    assert_eq!(
        v,
        json!({"subscribe": true, "dark": true, "shipping": "express", "country": "es", "toppings": ["ham", "olives"], "size": "L", "remember": true})
    );
    h.close().await;
}

/// A native list whose options change after the choice was planned (here in a
/// focus handler) is resolved again when the choice is applied: the requested
/// value is selected, or nothing is. Never whichever option moved into the
/// planned position, and never a "verified" for the wrong option.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn native_select_resolves_values_when_applied() {
    let h = H::start().await;
    // The ledger holds the list's change (proving it happened mid-choice)
    // and then the submitted form.
    let submitted_country = |h: &H, mode: &str| {
        let l = h.ledger();
        assert_eq!(l.len(), 2, "{l:?}");
        assert_eq!((l[0].action.as_str(), l[0].item.as_str()), ("options", mode), "{l:?}");
        let v: Value = serde_json::from_str(&l[1].item).unwrap();
        v["country"].as_str().unwrap().to_string()
    };
    // No warm-up click: the tab is in the foreground from the start (D14), so
    // the focus handler runs when Schlub focuses the list, between the plan
    // and the choice, on the first page of a fresh browser too.
    // Re-ordered on focus: France now sits where Spain was planned to be.
    h.go("forms?options=reorder").await;
    let o = h.call("act", json!({"kind": "select", "target": {"label": "Country"}, "values": ["Spain"]})).await;
    assert!(o.ok && o.effect.as_str() == "verified", "{}", show(&o));
    h.ok("act", json!({"kind": "click", "target": {"role": "button", "name": "Submit"}})).await;
    h.ledger_settled(2, Duration::from_secs(3)).await;
    assert_eq!(submitted_country(&h, "reorder"), "es");

    // Spain removed on focus: refused, and the list keeps its earlier choice.
    h.fx.reset();
    h.go("forms?options=drop").await;
    let o = h.call("act", json!({"kind": "select", "target": {"label": "Country"}, "values": ["Spain"]})).await;
    assert!(!o.ok, "{}", show(&o));
    assert_eq!(code(&o), "stale_ref", "{}", show(&o));
    assert_ne!(o.effect.as_str(), "verified", "{}", show(&o));
    h.ok("act", json!({"kind": "click", "target": {"role": "button", "name": "Submit"}})).await;
    h.ledger_settled(2, Duration::from_secs(3)).await;
    assert_eq!(submitted_country(&h, "drop"), "pt");
    h.close().await;
}

/// A ref whose element left the page stays absent on every later check, so a
/// `hidden` wait with a stable period completes; a ref whose element changed
/// meaning stays undecidable and never satisfies a condition.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn removed_refs_stay_absent_across_checks() {
    let h = H::start().await;
    h.go("overlay?banner=now").await;
    let (_, nodes) = h.full(json!({"view": "semantic"})).await;
    let dialog = nodes.iter().find(|r| r["role"] == "dialog" && r["name"] == "Cookie consent").expect("consent dialog")["ref"]
        .as_str()
        .expect("the dialog has a ref")
        .to_string();
    // Removes the dialog from the document.
    h.ok("act", json!({"kind": "click", "target": {"role": "button", "name": "Accept all"}})).await;
    let w = h.call("wait", json!({"until": {"kind": "hidden", "target": {"ref": dialog}}, "stableMs": 300})).await;
    assert!(w.ok, "{}", show(&w));
    let ev = w.evidence.clone().unwrap_or_default();
    assert!(ev["met"] == true && ev["stableMs"] == 300, "held for the whole period: {ev}");
    // Asked again later: still absent.
    h.ok("wait", json!({"until": {"kind": "hidden", "target": {"ref": dialog}}, "stableMs": 100})).await;

    // Changed meaning (the row was renamed): neither hidden nor visible.
    h.go("stale").await;
    let row_b = h.ok("observe", json!({"view": "semantic", "scope": {"role": "listitem", "hasText": "Item B"}})).await;
    let like_b = row_b["nodes"].as_array().unwrap().iter().find(|r| r["name"] == "Like").expect("Like in row B")["ref"]
        .as_str()
        .unwrap()
        .to_string();
    h.ok("act", json!({"kind": "click", "target": {"role": "button", "name": "Rename B"}})).await;
    for kind in ["hidden", "visible"] {
        let o = h
            .c
            .call(Call::new("wait", json!({"until": {"kind": kind, "target": {"ref": like_b}}})).with_timeout(Duration::from_millis(800)))
            .await
            .unwrap();
        assert!(!o.ok, "{kind} on a changed ref: {}", show(&o));
    }
    h.close().await;
}

/// One focus log reported by the `focus` fixture page (see `FOCUS_JS`).
fn focus_log(e: &S3Entry) -> Vec<String> {
    assert_eq!(e.action, "report", "{e:?}");
    serde_json::from_str(&e.item).expect("the page reports a JSON list")
}

/// Pages see a person's foreground tab in a focused window (D14): focused from
/// their first script, `autofocus` and every focus call fire their events at
/// the moment they happen, and a click never fires a late `window` focus. In
/// headless Chrome without foreground focus, the first document started
/// unfocused, focus events were held back until the first click, and that
/// click fired `window focus` and every held-back event at once.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn pages_see_a_focused_foreground_tab() {
    // A fresh browser: the first document is the one that used to differ.
    let h = H::start().await;
    h.go("focus").await;
    h.ok("act", json!({"kind": "focus", "target": {"label": "Second"}})).await;
    h.ok("act", json!({"kind": "fill", "target": {"label": "First"}, "text": "x"})).await;
    h.ok("act", json!({"kind": "click", "target": {"role": "button", "name": "Report"}})).await;
    let l = h.ledger_settled(1, Duration::from_secs(3)).await;
    assert_eq!(l.len(), 1, "{l:?}");
    assert_eq!(
        focus_log(&l[0]),
        [
            "start hasFocus=true",
            "focus auto",
            "blur auto",
            "focus second",
            "blur second",
            "focus first",
            "blur first",
            "focus report",
            "click hasFocus=true visible=true",
        ],
    );

    // A new document in the same tab is still in the foreground.
    h.fx.reset();
    h.go("focus?seed=2").await;
    h.ok("act", json!({"kind": "click", "target": {"role": "button", "name": "Report"}})).await;
    let l = h.ledger_settled(1, Duration::from_secs(3)).await;
    assert_eq!(l.len(), 1, "{l:?}");
    assert_eq!(focus_log(&l[0]), ["start hasFocus=true", "focus auto", "blur auto", "focus report", "click hasFocus=true visible=true"]);
    h.close().await;
}

/// The conditional three-step task: dismiss a banner if present, choose a size,
/// add to cart if possible — one request, at most one intended write.
fn cart_batch() -> Value {
    json!({"return": "all", "steps": [
        {"op": "act", "args": {"kind": "click", "target": {"role": "button", "name": "Reject"},
            "expect": {"kind": "hidden", "target": {"role": "dialog", "name": "Cookie consent"}}},
         "when": {"kind": "visible", "target": {"role": "dialog", "name": "Cookie consent"}}},
        {"op": "act", "args": {"kind": "select", "target": {"label": "Size"}, "values": ["M"]},
         "when": {"kind": "enabled", "target": {"label": "Size"}}},
        {"op": "act", "args": {"kind": "click", "target": {"role": "button", "name": "Add to cart"},
            "expect": {"kind": "textEquals", "target": {"role": "status"}, "text": "Added to cart"}},
         "when": {"kind": "enabled", "target": {"role": "button", "name": "Add to cart"}}}
    ]})
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn conditional_three_step_task_is_one_request() {
    let h = H::start().await;
    for seed in [1u32, 2, 5] {
        h.fx.reset();
        h.go(&format!("cart?seed={seed}")).await;
        let o = h.call("batch", cart_batch()).await;
        assert!(o.ok, "seed {seed}: {}", show(&o));
        let banner = seed % 2 == 1;
        let in_stock = seed % 5 != 0;
        let steps = o.data.as_ref().unwrap()["steps"].as_array().cloned().unwrap_or_default();
        assert_eq!(steps.len(), 3, "{}", show(&o));
        assert_eq!(steps[0].get("skipped").is_some(), !banner, "seed {seed}: {}", steps[0]);
        assert_eq!(steps[2].get("skipped").is_some(), !in_stock, "seed {seed}: {}", steps[2]);
        let l = h.ledger_settled(usize::from(in_stock), Duration::from_secs(3)).await;
        let writes: Vec<_> = l.iter().filter(|e| e.action == "add").collect();
        assert!(writes.len() <= 1, "at most one intended write: {l:?}");
        assert_eq!(writes.len(), usize::from(in_stock), "seed {seed}: {l:?}");
        if in_stock {
            assert_eq!(writes[0].item, "M");
            assert_eq!(o.effect.as_str(), "verified", "seed {seed}: {}", show(&o));
        }
    }
    h.close().await;
}

/// A verified action answers without waiting for the page to go quiet, but the
/// wait is owed, not dropped: the next step, `when` condition or request
/// settles first, so it sees the page after its reactions. The fixture's click
/// sets the status at once (the expectation) and adds a Confirm payment button
/// 60 ms later; read too early, the button is not there yet.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn unsettled_answers_owe_the_settle_to_the_next_operation() {
    let h = H::start().await;
    let place = json!({"kind": "click", "target": {"role": "button", "name": "Place order"}, "return": "none",
        "expect": {"kind": "textEquals", "target": {"role": "status"}, "text": "Order received"}});
    // In one batch: the `when` of step 2 is decided after the owed settle.
    h.fx.reset();
    h.go("settle").await;
    let o = h
        .call(
            "batch",
            json!({"return": "all", "steps": [
                {"op": "act", "args": place},
                {"op": "act", "args": {"kind": "click", "target": {"role": "button", "name": "Confirm payment"}},
                 "when": {"kind": "visible", "target": {"role": "button", "name": "Confirm payment"}}}
            ]}),
        )
        .await;
    assert!(o.ok, "{}", show(&o));
    let steps = o.data.as_ref().unwrap()["steps"].as_array().cloned().unwrap_or_default();
    assert!(steps[1].get("skipped").is_none(), "the `when` saw the page before its reaction finished: {}", show(&o));
    assert_eq!(entries(&h.ledger_settled(2, Duration::from_secs(3)).await), vec![pair("place", ""), pair("confirm", "")]);

    // Across requests: a summary answered without settling still reports the
    // change, and the next observation shows the whole reaction.
    h.fx.reset();
    h.go("settle").await;
    let mut summary = place.clone();
    summary.as_object_mut().unwrap().remove("return");
    let o = h.call("act", summary).await;
    assert!(o.ok, "{}", show(&o));
    assert_eq!(o.effect.as_str(), "verified", "{}", show(&o));
    assert_eq!(o.data.as_ref().unwrap()["changed"], true, "{}", show(&o));
    let v = h.ok("observe", json!({"view": "semantic"})).await;
    assert!(v.to_string().contains("Confirm payment"), "the observation came before the page settled: {v}");
    h.close().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn extraction_matches_ground_truth() {
    let h = H::start().await;
    for seed in [1u32, 7] {
        h.go(&format!("table?seed={seed}")).await;
        let truth: Vec<Value> = {
            let url = h.url(&format!("table.json?seed={seed}"));
            let body = http_get(&url).await;
            serde_json::from_str(&body).unwrap()
        };
        let args = json!({
            "rows": {"role": "row", "within": {"role": "table", "name": "Orders"}, "hasText": "#"},
            "fields": [
                {"key": "order", "column": "Order", "read": "text"},
                {"key": "customer", "column": "Customer", "read": "text"},
                {"key": "qty", "column": "Qty", "read": "text", "type": "integer"},
                {"key": "href", "column": "Link", "selector": {"role": "link"}, "read": "href", "type": "url"},
                {"key": "paid", "column": "Paid", "selector": {"role": "checkbox"}, "read": "checked", "type": "boolean"}
            ],
            "limit": 12
        });
        let mut d = h.ok("extract", args).await;
        let cols: Vec<String> = serde_json::from_value(d["columns"].clone()).unwrap();
        let mut rows: Vec<Value> = d["rows"].as_array().cloned().unwrap();
        let mut issues = d["issues"].as_array().cloned().unwrap_or_default();
        while let Some(c) = d["cursor"].as_str().map(str::to_string) {
            d = h.ok("extract", json!({"cursor": c})).await;
            rows.extend(d["rows"].as_array().cloned().unwrap());
            issues.extend(d["issues"].as_array().cloned().unwrap_or_default());
        }
        assert_eq!(rows.len(), truth.len(), "every row once, across pages");
        for (i, (row, t)) in rows.iter().zip(&truth).enumerate() {
            let get = |k: &str| row[cols.iter().position(|c| c == k).unwrap()].clone();
            assert_eq!(get("order"), t["order"], "row {i}");
            assert_eq!(get("customer"), t["customer"], "row {i}");
            // Link targets are origin and path; the query is withheld (S5
            // output policy, docs/s5.md#output-policy).
            assert_eq!(get("href"), json!(schlub::policy::redact_url(t["href"].as_str().unwrap())), "row {i}");
            assert!(get("href").as_str().unwrap().ends_with("?…"), "row {i}");
            assert_eq!(get("paid"), t["paid"], "row {i}");
            // "n/a" is not an integer: null plus an issue, never a guess.
            assert_eq!(get("qty"), t["qty"], "row {i}");
        }
        let missing = truth.iter().filter(|t| t["qty"].is_null()).count();
        assert_eq!(issues.len(), missing, "one issue per unparsable quantity: {issues:?}");
    }
    h.close().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn events_replay_in_order_and_report_gaps() {
    let h = H::start().await;
    h.go("nav?n=1").await;
    let first = h.ok("events", json!({"after": 0})).await;
    let next = first["next"].as_u64().unwrap();
    h.ok("act", json!({"kind": "click", "target": {"role": "link", "name": "Next"}})).await;
    let d = h.ok("events", json!({"after": next, "types": ["navigation", "document"]})).await;
    let evs = d["events"].as_array().unwrap();
    assert!(evs.iter().any(|e| e["type"] == "document"), "{d}");
    let seqs: Vec<u64> = evs.iter().map(|e| e["seq"].as_u64().unwrap()).collect();
    assert!(seqs.windows(2).all(|w| w[0] < w[1]) && seqs.iter().all(|s| *s > next), "ordered, after the cursor: {seqs:?}");
    assert_eq!(d["gap"], false);
    // A long poll returns as soon as something happens.
    let after = d["next"].as_u64().unwrap();
    let c2 = h.c.clone();
    let poll = tokio::spawn(async move { c2.call(Call::new("events", json!({"after": after, "waitMs": 10000}))).await });
    tokio::time::sleep(Duration::from_millis(300)).await;
    let t = Instant::now();
    h.ok("act", json!({"kind": "click", "target": {"role": "link", "name": "Next"}})).await;
    let o = poll.await.unwrap().unwrap();
    assert!(o.ok && !o.data.as_ref().unwrap()["events"].as_array().unwrap().is_empty(), "{}", show(&o));
    assert!(t.elapsed() < Duration::from_secs(5), "woke on the event, not the timeout");
    // Gaps (a cursor older than the 1,024-entry ring) are covered by the ring's
    // unit tests: page activity is merged into few events, so wrapping the ring
    // from a browser test would take minutes.
    assert_eq!(o.data.as_ref().unwrap()["gap"], false);
    h.close().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn cancellation_between_steps_stops_later_writes() {
    let h = H::start().await;
    h.go("stale").await;
    let call = Call::new(
        "batch",
        json!({"steps": [
            {"op": "act", "args": {"kind": "click", "target": {"role": "button", "name": "Like", "within": {"role": "listitem", "hasText": "Item A"}}}},
            {"op": "wait", "args": {"until": {"kind": "visible", "target": {"role": "heading", "name": "Never"}}}, "timeoutMs": 20000},
            {"op": "act", "args": {"kind": "click", "target": {"role": "button", "name": "Like", "within": {"role": "listitem", "hasText": "Item C"}}}}
        ]}),
    )
    .with_id("s3-cancel");
    let c2 = h.c.clone();
    let run = tokio::spawn(async move { c2.call(call).await });
    h.ledger_settled(1, Duration::from_secs(10)).await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    let o = h.call("request", json!({"kind": "cancel", "requestId": "s3-cancel"})).await;
    assert!(o.ok, "{}", show(&o));
    let r = run.await.unwrap().unwrap();
    assert_eq!(code(&r), "cancelled", "{}", show(&r));
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert_eq!(entries(&h.ledger()), vec![pair("like", "A")], "the step after the cancel never ran");
    h.close().await;
}

/// Minimal GET for ground-truth JSON from the fixture (outside the browser).
async fn http_get(url: &str) -> String {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let rest = url.strip_prefix("http://").unwrap();
    let (host, path) = rest.split_once('/').unwrap();
    let mut s = tokio::net::TcpStream::connect(host).await.unwrap();
    s.write_all(format!("GET /{path} HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\n\r\n").as_bytes()).await.unwrap();
    let mut buf = Vec::new();
    s.read_to_end(&mut buf).await.unwrap();
    let text = String::from_utf8(buf).unwrap();
    text.split_once("\r\n\r\n").unwrap().1.to_string()
}

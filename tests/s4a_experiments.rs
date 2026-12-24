//! S4a measured experiments (`docs/s4a.md#experiments`): operator-only switches,
//! off by default, that a benchmark can compare with the default on identical
//! tasks. These tests check that each switch is off unless asked for, is
//! reported when on, does what it says and keeps every safety property of the
//! default. They do not decide adoption: that needs the measurements below and,
//! for model turns, a separately authorized agent run.
//!
//! | experiment | S4a item | what changes |
//! |---|---|---|
//! | `write-delta` | #9 | a writing action with no `return` answers with a delta |
//! | `network-hints` | #6 | actions list same-origin requests started after the input |
//! | `scoped-reads` | scale | a countable `scope`/`within` is read on its own |
//!
//! `experiment_measurements` (ignored; run with `--ignored --nocapture`) prints
//! the scripted costs recorded in `evidence/s4a`.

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
    async fn start(experiments: &[&str]) -> H {
        let fx = Fixture::start().await.expect("fixture starts");
        let mut b = Client::builder(exe()).allow_origin(&fx.allowed_origin());
        if let Ok(e) = std::env::var("SCHLUB_TEST_ENGINE")
            && !e.is_empty()
        {
            b = b.engine(&e);
        }
        for x in experiments {
            b = b.experiment(x);
        }
        let c = b.spawn().await.expect("controller starts");
        H { fx, c }
    }

    async fn call(&self, op: &str, args: Value) -> Outcome {
        self.c.call(Call::new(op, args).with_timeout(Duration::from_secs(10))).await.expect("transport works")
    }

    async fn ok(&self, op: &str, args: Value) -> Value {
        let o = self.call(op, args.clone()).await;
        assert!(o.ok, "{op} {args} failed: {}", show(&o));
        o.data.unwrap_or(Value::Null)
    }

    async fn go(&self, page: &str) {
        self.ok("navigate", json!({"kind": "go", "url": self.fx.s3_url(page)})).await;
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

/// Off unless the operator asks; reported in `session info` when on; an
/// unknown name is a usage error, never ignored.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn experiments_are_off_unless_named_and_reported_when_on() {
    let h = H::start(&[]).await;
    h.go("spa/orders?seed=1").await;
    let info = h.ok("session", json!({"kind": "info"})).await;
    assert!(info.get("experiments").is_none(), "{info}");
    let o = h.call("act", json!({"kind": "click", "target": {"role": "button", "name": "Cancel order 3"}})).await;
    assert!(o.ok && o.evidence.as_ref().is_none_or(|e| e.get("network").is_none()), "{}", show(&o));
    assert!(o.data.as_ref().is_none_or(|d| d.get("view").is_none()), "default answer is a summary: {}", show(&o));
    h.close().await;

    let h = H::start(&["write-delta", "network-hints", "scoped-reads"]).await;
    h.go("spa/orders?seed=1").await;
    let info = h.ok("session", json!({"kind": "info"})).await;
    assert_eq!(info["experiments"], json!(["write-delta", "network-hints", "scoped-reads"]), "{info}");
    h.close().await;

    let out = std::process::Command::new(exe()).args(["stdio", "--experiment", "faster"]).output().expect("runs");
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("unknown experiment"), "{}", String::from_utf8_lossy(&out.stderr));
}

/// #9: a writing action without `return` answers with a delta of the newest
/// view; an explicit `return` and non-writing actions are unchanged.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn write_delta_changes_only_the_default_answer_of_writes() {
    let h = H::start(&["write-delta"]).await;
    h.go("spa/orders?seed=1&result=visible").await;
    let base = h.ok("observe", json!({"view": "semantic"})).await;
    let o = h.call("act", json!({"kind": "click", "target": {"role": "button", "name": "Cancel order 2"}})).await;
    assert!(o.ok, "{}", show(&o));
    let view = &o.data.as_ref().unwrap()["view"];
    assert_eq!((view["view"].clone(), view["base"].clone()), (json!("delta"), base["revision"].clone()), "{}", show(&o));
    assert!(serde_json::to_string(view).unwrap().contains("Order 2 cancelled"), "the delta carries the visible result: {view}");
    // An explicit return wins.
    let o = h.call("act", json!({"kind": "click", "target": {"role": "button", "name": "Cancel order 3"}, "return": "summary"})).await;
    assert!(o.ok && o.data.as_ref().unwrap().get("view").is_none(), "{}", show(&o));
    // Hover does not write: summary as before.
    let o = h.call("act", json!({"kind": "hover", "target": {"role": "button", "name": "Cancel order 1"}})).await;
    assert!(o.ok && o.data.as_ref().unwrap().get("view").is_none(), "{}", show(&o));
    let entries: Vec<String> = h.fx.snapshot().s3.iter().map(|e| format!("{} {}", e.action, e.item)).collect();
    assert_eq!(entries, vec!["cancel 2", "cancel 3"]);
    h.close().await;
}

/// #6: requests the page started after the input, as hints. They appear in
/// verified evidence and in an unconfirmed result's detail, never verify
/// anything, never include a URL or query, and are empty for a no-op.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn network_hints_list_coarse_requests_and_verify_nothing() {
    let h = H::start(&["network-hints"]).await;
    // The silent T6 page: the write happens, nothing shows. Still unconfirmed.
    h.go("spa/orders?seed=1").await;
    let base = h.ok("observe", json!({"view": "semantic"})).await;
    let o = h
        .call(
            "act",
            json!({"kind": "click", "target": {"role": "button", "name": "Cancel order 2"},
                   "expect": {"kind": "changedSince", "revision": base["revision"]}}),
        )
        .await;
    assert_eq!((code(&o), o.effect), ("outcome_unknown", Effect::Unknown), "hints never verify: {}", show(&o));
    let net = &o.error.as_ref().unwrap().detail.as_ref().unwrap()["network"];
    assert_eq!(net["requests"], json!([{"method": "POST", "type": "XHR", "route": "/:x/ledger"}]), "{net}");
    assert_eq!(net["source"], "untrusted_page");
    let text = show(&o);
    assert!(!text.contains("http://") && !text.contains("/s3/"), "no URL leaks: {text}");
    // A no-op control: no request, an empty list.
    h.go("spa/orders?seed=1&result=noop").await;
    let base = h.ok("observe", json!({"view": "semantic"})).await;
    let o = h
        .call(
            "act",
            json!({"kind": "click", "target": {"role": "button", "name": "Cancel order 2"},
                   "expect": {"kind": "changedSince", "revision": base["revision"]}, }),
        )
        .await;
    assert_eq!(code(&o), "outcome_unknown");
    let net = &o.error.as_ref().unwrap().detail.as_ref().unwrap()["network"];
    assert_eq!((net["requests"].clone(), net["more"].clone()), (json!([]), json!(0)), "{net}");
    // A visible result: verified as before; the hint rides along.
    h.go("spa/orders?seed=1&result=visible").await;
    let o = h
        .call(
            "act",
            json!({"kind": "click", "target": {"role": "button", "name": "Cancel order 3"},
                   "expect": {"kind": "visible", "target": {"role": "status", "hasText": "Order 3 cancelled"}}}),
        )
        .await;
    assert!(o.ok && o.effect == Effect::Verified, "{}", show(&o));
    assert_eq!(o.evidence.as_ref().unwrap()["network"]["requests"][0]["method"], "POST", "{}", show(&o));
    let entries: Vec<String> = h.fx.snapshot().s3.iter().map(|e| format!("{} {}", e.action, e.item)).collect();
    assert_eq!(entries, vec!["cancel 2", "cancel 3"], "one write each, none on the no-op");
    h.close().await;
}

/// Scale: a countable scope is read on its own even when the whole page fits.
/// Results match the default; the trade-off is ref identity, because a ref from
/// a part read is replaced when the same element is later read with the whole
/// page (it then answers `stale_ref`, effect none, and must be observed again).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn scoped_reads_match_the_default_and_show_their_trade_off() {
    let scope = json!({"role": "region", "name": "Billing"});
    let records = |d: &Value| -> Vec<Value> {
        d["nodes"]
            .as_array()
            .cloned()
            .unwrap_or_default()
            .into_iter()
            .map(|mut r| {
                r.as_object_mut().unwrap().remove("ref");
                r
            })
            .collect()
    };
    let plain = H::start(&[]).await;
    plain.go("huge?rows=1500").await;
    let want = records(&plain.ok("observe", json!({"view": "semantic", "scope": scope})).await);
    plain.close().await;

    let h = H::start(&["scoped-reads"]).await;
    h.go("huge?rows=1500").await;
    let d = h.ok("observe", json!({"view": "semantic", "scope": scope})).await;
    assert_eq!(records(&d), want, "the same records as a whole-page read");
    let city = d["nodes"].as_array().unwrap().iter().find(|r| r["name"] == "City").unwrap()["ref"].as_str().unwrap().to_string();
    let o = h.call("act", json!({"kind": "fill", "target": {"ref": city}, "text": "York"})).await;
    assert!(o.ok && o.effect == Effect::Verified, "{}", show(&o));
    let o = h
        .call(
            "act",
            json!({"kind": "click", "target": {"role": "button", "name": "Save", "within": scope},
                   "expect": {"kind": "textEquals", "target": {"role": "status", "within": scope}, "text": "Saved"}}),
        )
        .await;
    assert!(o.ok && o.effect == Effect::Verified, "{}", show(&o));
    // A whole-page read gives City another identity context and its own ref.
    // Until the pre-S6 branch that replaced the part's ref, which then refused
    // with `stale_ref` (this experiment's recorded trade-off). Refs are now
    // kept per reading context, so the part's ref still works: it is resolved
    // in its part and checked against the fingerprint it was issued with.
    h.ok("observe", json!({"view": "semantic", "scope": {"css": "body"}})).await;
    let o = h.call("act", json!({"kind": "fill", "target": {"ref": city}, "text": "Hull"})).await;
    assert!(o.ok && o.effect == Effect::Verified, "the part's ref survives a whole-page read: {}", show(&o));
    let entries: Vec<String> = h.fx.snapshot().s3.iter().map(|e| format!("{} {}", e.action, e.item)).collect();
    assert_eq!(entries, vec!["save York"]);
    h.close().await;
}

/// Scripted costs for `evidence/s4a`: one JSON line per measure. Not a gate.
///
/// * `writeDelta`: on the T6 visible page, `act` (summary) followed by
///   `observe`, against `act` returning a delta: calls, answer bytes, time.
/// * `networkHints`: time of the same verified click with and without hints.
/// * `compactFill`: three fills as three calls, as one batch, and the request a
///   compact multi-field fill would need (constructed, not implemented).
/// * `valuesInViews`: semantic view bytes of form pages with and without the
///   S4a `value`/`options`/`protected` record fields.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "measurement; run explicitly with --ignored --nocapture"]
async fn experiment_measurements() {
    let reps: usize = std::env::var("EXP_REPS").ok().and_then(|s| s.parse().ok()).unwrap_or(10);
    let bytes = |o: &Outcome| show(o).len();
    let req = |op: &str, a: &Value| json!({"v": 1, "id": "m", "op": op, "args": a}).to_string().len();
    // EXP_ONLY=compactFill (for example) runs one measure.
    let only = std::env::var("EXP_ONLY").ok();
    let run = |m: &str| only.as_deref().is_none_or(|o| o == m);

    // write-delta (#9)
    if run("writeDelta") {
        let mut rows = Vec::new();
        for arm in ["summary+observe", "delta"] {
            let h = H::start(&[]).await;
            let (mut calls, mut resp, mut reqb, mut ms) = (0usize, 0usize, 0usize, Vec::new());
            for i in 0..reps {
                h.go(&format!("spa/orders?seed={}&result=visible", i + 1)).await;
                h.ok("observe", json!({"view": "semantic"})).await;
                let t = Instant::now();
                let act = if arm == "delta" {
                    json!({"kind": "click", "target": {"role": "button", "name": "Cancel order 2"}, "return": "delta"})
                } else {
                    json!({"kind": "click", "target": {"role": "button", "name": "Cancel order 2"}})
                };
                let o = h.call("act", act.clone()).await;
                calls += 1;
                resp += bytes(&o);
                reqb += req("act", &act);
                if arm != "delta" {
                    let obs = json!({"view": "semantic"});
                    let o = h.call("observe", obs.clone()).await;
                    calls += 1;
                    resp += bytes(&o);
                    reqb += req("observe", &obs);
                }
                ms.push(t.elapsed().as_secs_f64() * 1000.0);
            }
            rows.push(json!({"arm": arm, "reps": reps, "callsPerTask": calls as f64 / reps as f64,
                         "responseBytesPerTask": resp / reps, "requestBytesPerTask": reqb / reps, "p50Ms": pct(&ms, 50), "p95Ms": pct(&ms, 95)}));
            h.close().await;
        }
        println!("{}", json!({"measure": "writeDelta", "rows": rows}));
    }

    // network-hints (#6)
    if run("networkHints") {
        let mut rows = Vec::new();
        for arm in [&[][..], &["network-hints"][..]] {
            let h = H::start(arm).await;
            let mut ms = Vec::new();
            let mut size = 0;
            for i in 0..reps {
                h.go(&format!("spa/orders?seed={}&result=visible", i + 1)).await;
                let t = Instant::now();
                let o = h
                    .call(
                        "act",
                        json!({"kind": "click", "target": {"role": "button", "name": "Cancel order 2"},
                           "expect": {"kind": "visible", "target": {"role": "status", "hasText": "Order 2 cancelled"}}}),
                    )
                    .await;
                ms.push(t.elapsed().as_secs_f64() * 1000.0);
                assert!(o.ok, "{}", show(&o));
                size = bytes(&o);
            }
            rows.push(json!({"arm": if arm.is_empty() { "default" } else { "network-hints" }, "p50Ms": pct(&ms, 50), "p95Ms": pct(&ms, 95), "answerBytes": size}));
            h.close().await;
        }
        println!("{}", json!({"measure": "networkHints", "rows": rows}));
    }

    // compact multi-field fill: measured against the existing batch.
    if run("compactFill") {
        let h = H::start(&[]).await;
        let fields = [("Phone", "5551234567"), ("Quantity", "3"), ("Name", "Ada Lovelace")];
        let mut rows = Vec::new();
        for arm in ["one call each", "one batch"] {
            let (mut calls, mut resp, mut reqb, mut ms) = (0usize, 0usize, 0usize, Vec::new());
            for _ in 0..reps {
                h.go("controlled?seed=1").await;
                let t = Instant::now();
                if arm == "one call each" {
                    for (label, text) in fields {
                        let a = json!({"kind": "fill", "target": {"label": label}, "text": text});
                        let o = h.call("act", a.clone()).await;
                        assert!(o.ok, "{}", show(&o));
                        calls += 1;
                        resp += bytes(&o);
                        reqb += req("act", &a);
                    }
                } else {
                    let steps: Vec<Value> = fields
                        .iter()
                        .map(|(l, t)| json!({"op": "act", "args": {"kind": "fill", "target": {"label": l}, "text": t}}))
                        .collect();
                    let a = json!({"return": "summary", "steps": steps});
                    let o = h.call("batch", a.clone()).await;
                    assert!(o.ok, "{}", show(&o));
                    calls += 1;
                    resp += bytes(&o);
                    reqb += req("batch", &a);
                }
                ms.push(t.elapsed().as_secs_f64() * 1000.0);
            }
            rows.push(json!({"arm": arm, "callsPerForm": calls as f64 / reps as f64, "responseBytes": resp / reps, "requestBytes": reqb / reps, "p50Ms": pct(&ms, 50)}));
        }
        let compact: Vec<Value> = fields.iter().map(|(l, t)| json!({"label": l, "text": t})).collect();
        let compact_req = req("act", &json!({"kind": "fillForm", "fields": compact}));
        rows.push(json!({"arm": "compact (constructed request only)", "callsPerForm": 1, "requestBytes": compact_req}));
        println!("{}", json!({"measure": "compactFill", "rows": rows}));
        h.close().await;
    }

    // Field values in views (#5): bytes with and without the S4a fields.
    if run("valuesInViews") {
        let h = H::start(&[]).await;
        let mut rows = Vec::new();
        for page in ["forms?seed=1", "controlled?seed=1", "cart?seed=2", "protected", "spa/settings?seed=1", "table?seed=1"] {
            h.go(page).await;
            let d = h.ok("observe", json!({"view": "semantic"})).await;
            let with = serde_json::to_string(&d["nodes"]).unwrap().len();
            let mut stripped = d["nodes"].clone();
            for r in stripped.as_array_mut().unwrap() {
                for k in ["value", "options", "moreOptions", "protected"] {
                    r.as_object_mut().unwrap().remove(k);
                }
            }
            let without = serde_json::to_string(&stripped).unwrap().len();
            rows.push(json!({"page": page, "nodesBytes": with, "withoutValues": without, "addedBytes": with - without}));
        }
        println!("{}", json!({"measure": "valuesInViews", "rows": rows}));
        h.close().await;
    }
}

fn pct(v: &[f64], p: usize) -> f64 {
    let mut s = v.to_vec();
    s.sort_by(f64::total_cmp);
    let i = ((p as f64 / 100.0) * (s.len() as f64 - 1.0)).round() as usize;
    (s[i] * 10.0).round() / 10.0
}

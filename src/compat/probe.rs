//! Lightweight capability checks against a live browser on its blank start page.
//!
//! Every check uses an engine command that Schlub's actions depend on, in a way
//! that cannot change page or server state (the page is `about:blank`, no input
//! target exists, and inserted text is empty). Attach-time capabilities (request
//! interception, target attachment, lifecycle events, download policy) are already
//! exercised by `Session::attach`; a missing command there surfaces as
//! `engine_incompatible` through `CdpError::Unsupported`.
//!
//! The checks run when the manifest cannot vouch for a build (`unverified`) and
//! always in `schlub doctor`. They take a few milliseconds.

use serde_json::json;
use tokio::time::Instant;

use super::Check;
use crate::browser::session::Session;

/// Names of every capability Schlub requires. Stable identifiers: they appear in
/// diagnostics and the compatibility manifest documentation.
pub const REQUIRED: &[&str] = &[
    "protocol_version",
    "target_attach",
    "request_interception",
    "page_lifecycle",
    "download_policy",
    "renderer_sandbox",
    "dom_document",
    "accessibility_query",
    "accessibility_tree",
    "isolated_world",
    "dom_hit_testing",
    "input_dispatch",
    "text_insertion",
    "foreground_focus",
];

/// Capabilities that a successful launch and attach have already proven.
pub const PROVEN_BY_ATTACH: &[&str] =
    &["protocol_version", "target_attach", "request_interception", "page_lifecycle", "download_policy", "renderer_sandbox"];

/// Run the explicit checks. Each failure is recorded rather than returned early so
/// the report lists every missing capability at once.
pub async fn run(session: &Session, deadline: Instant) -> Vec<Check> {
    let mut checks: Vec<Check> = PROVEN_BY_ATTACH.iter().map(|name| Check { name, ok: true }).collect();

    let doc = session.page("DOM.getDocument", json!({"depth": 0}), deadline).await;
    let root = doc.as_ref().ok().and_then(|d| d["root"]["backendNodeId"].as_i64());
    checks.push(Check { name: "dom_document", ok: root.is_some() });

    let ax_query = match root {
        Some(backend) => session
            .page("Accessibility.queryAXTree", json!({"backendNodeId": backend, "role": "button"}), deadline)
            .await
            .is_ok_and(|r| r["nodes"].is_array()),
        None => false,
    };
    checks.push(Check { name: "accessibility_query", ok: ax_query });

    let ax_tree = session.page("Accessibility.getFullAXTree", json!({"depth": 2}), deadline).await.is_ok_and(|r| r["nodes"].is_array());
    checks.push(Check { name: "accessibility_tree", ok: ax_tree });

    let world = match session.world(deadline).await {
        Ok(ctx) => session
            .page("Runtime.evaluate", json!({"expression": "6 * 7", "contextId": ctx, "returnByValue": true}), deadline)
            .await
            .is_ok_and(|r| r["result"]["value"] == 42),
        Err(_) => false,
    };
    checks.push(Check { name: "isolated_world", ok: world });

    // The page must see a focused document from the start, as in a person's
    // foreground tab (`session::foreground`, D14). Without it, focus events are
    // deferred until the first click and page focus handlers run late.
    let focused = match session.world(deadline).await {
        Ok(ctx) => session
            .page("Runtime.evaluate", json!({"expression": "document.hasFocus()", "contextId": ctx, "returnByValue": true}), deadline)
            .await
            .is_ok_and(|r| r["result"]["value"] == true),
        Err(_) => false,
    };
    checks.push(Check { name: "foreground_focus", ok: focused });

    let hit = session.page("DOM.getNodeForLocation", json!({"x": 1, "y": 1, "ignorePointerEventsNone": true}), deadline).await;
    checks.push(Check { name: "dom_hit_testing", ok: hit.is_ok_and(|r| r["backendNodeId"].is_i64()) });

    let mouse = session.page("Input.dispatchMouseEvent", json!({"type": "mouseMoved", "x": 1, "y": 1}), deadline).await;
    checks.push(Check { name: "input_dispatch", ok: mouse.is_ok() });

    // Empty text with nothing focused on a blank page: a pure capability check.
    let text = session.page("Input.insertText", json!({"text": ""}), deadline).await;
    checks.push(Check { name: "text_insertion", ok: text.is_ok() });

    session.release_objects(deadline).await;
    debug_assert!(checks.iter().all(|c| REQUIRED.contains(&c.name)));
    checks
}

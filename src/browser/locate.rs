//! Strict target resolution in the top frame.
//!
//! Role and label selectors are answered by Chromium's accessibility tree
//! (`Accessibility.queryAXTree`), which is computed by the browser and cannot be
//! spoofed by page scripts redefining DOM APIs. A selector must match exactly one
//! node: zero is `not_found`, more than one is `ambiguous` with a bounded candidate
//! list. There is no fuzzy matching and no retargeting.

use serde_json::{Value, json};
use tokio::time::Instant;

use super::refs::Lookup;
use super::session::Session;
use super::{BrowserError, Res};
use crate::cdp::CdpError;
use crate::limits::MAX_CANDIDATES;
use crate::protocol::outcome::ErrorCode;
use crate::protocol::request::{Selector, normalize_ws};

/// A uniquely resolved element.
#[derive(Debug, Clone)]
pub struct Target {
    pub backend: i64,
    pub role: String,
    pub name: String,
    /// Document generation the element was resolved in.
    pub loader: String,
    /// Ref the agent can use for this element.
    pub r#ref: String,
}

/// One accessibility match before strictness is applied.
#[derive(Debug, Clone)]
struct AxMatch {
    backend: i64,
    role: String,
    name: String,
}

fn ax_role(node: &Value) -> String {
    node["role"]["value"].as_str().unwrap_or_default().to_string()
}

fn ax_name(node: &Value) -> String {
    normalize_ws(node["name"]["value"].as_str().unwrap_or_default())
}

/// The name source that actually produced the accessible name: the first source
/// with a value that is not superseded.
fn winning_source(node: &Value) -> Option<&Value> {
    node["name"]["sources"].as_array()?.iter().find(|s| s.get("value").is_some() && s["superseded"] != true)
}

/// True if the accessible name comes from a label: `<label>` (for= or wrapping),
/// `aria-labelledby` or `aria-label`. Text content, title and placeholder do not count.
fn named_by_label(node: &Value) -> bool {
    match winning_source(node) {
        Some(s) => match s["type"].as_str() {
            Some("relatedElement") => true,
            Some("attribute") => s["attribute"] == "aria-label",
            _ => false,
        },
        None => false,
    }
}

impl Session {
    async fn document_backend_id(&self, deadline: Instant) -> Res<i64> {
        let doc = self.page("DOM.getDocument", json!({"depth": 0}), deadline).await?;
        doc["root"]["backendNodeId"].as_i64().ok_or_else(|| BrowserError::internal("no document node"))
    }

    async fn has_child_frames(&self, deadline: Instant) -> Res<bool> {
        let tree = self.page("Page.getFrameTree", json!({}), deadline).await?;
        Ok(tree["frameTree"]["childFrames"].as_array().is_some_and(|a| !a.is_empty()))
    }

    /// Evaluate `function` with `this` bound to the element, in our isolated world.
    /// Returns `Ok(None)` when the node can no longer be resolved (removed or GC'd).
    pub async fn call_on(&self, backend: i64, function: &str, args: Vec<Value>, deadline: Instant) -> Res<Option<Value>> {
        let ctx = self.world(deadline).await?;
        let obj = match self
            .page("DOM.resolveNode", json!({"backendNodeId": backend, "executionContextId": ctx, "objectGroup": "schlub"}), deadline)
            .await
        {
            Ok(v) => v,
            Err(CdpError::Protocol { .. }) => return Ok(None),
            Err(e) => return Err(e.into()),
        };
        let Some(object_id) = obj["object"]["objectId"].as_str() else { return Ok(None) };
        let r = self
            .page(
                "Runtime.callFunctionOn",
                json!({"functionDeclaration": function, "objectId": object_id, "arguments": args, "returnByValue": true, "awaitPromise": true}),
                deadline,
            )
            .await;
        match r {
            Ok(v) if v.get("exceptionDetails").is_some() => Err(BrowserError::internal("an internal page helper failed")),
            Ok(v) => Ok(Some(v["result"]["value"].clone())),
            Err(CdpError::Protocol { .. }) => Ok(None),
            Err(e) => Err(e.into()),
        }
    }

    /// Is this node attached to the current top-level document?
    pub async fn in_top_document(&self, backend: i64, deadline: Instant) -> Res<bool> {
        let v =
            self.call_on(backend, "function() { return this.isConnected && this.ownerDocument === document; }", vec![], deadline).await?;
        Ok(v == Some(Value::Bool(true)))
    }

    async fn query_ax(&self, sel: &Selector, deadline: Instant) -> Res<Vec<AxMatch>> {
        let root = self.document_backend_id(deadline).await?;
        let (params, label) = match sel {
            Selector::Role { role, .. } => (json!({"backendNodeId": root, "role": role}), None),
            Selector::Label(l) => (json!({"backendNodeId": root, "accessibleName": l}), Some(l)),
            Selector::Ref(_) => unreachable!("refs are resolved separately"),
        };
        let r = self.page("Accessibility.queryAXTree", params, deadline).await?;
        let nodes = r["nodes"].as_array().cloned().unwrap_or_default();
        let mut out = Vec::new();
        for n in &nodes {
            if n["ignored"] == true {
                continue;
            }
            let Some(backend) = n["backendDOMNodeId"].as_i64() else { continue };
            let role = ax_role(n);
            let name = ax_name(n);
            let keep = match sel {
                Selector::Role { name: Some(want), .. } => name == *want,
                Selector::Role { name: None, .. } => true,
                Selector::Label(_) => label.is_some_and(|l| name == *l) && named_by_label(n),
                Selector::Ref(_) => false,
            };
            if keep {
                out.push(AxMatch { backend, role, name });
            }
        }
        // Strict top frame: drop matches that live in a child document. Skipped when
        // the page has no frames, which is the common case.
        if !out.is_empty() && self.has_child_frames(deadline).await? {
            let mut kept = Vec::new();
            for m in out {
                if self.in_top_document(m.backend, deadline).await? {
                    kept.push(m);
                }
            }
            out = kept;
        }
        Ok(out)
    }

    fn describe(sel: &Selector) -> String {
        match sel {
            Selector::Ref(r) => format!("ref {r}"),
            Selector::Role { role, name: Some(n) } => format!("{role} named {n:?}"),
            Selector::Role { role, name: None } => format!("any {role}"),
            Selector::Label(l) => format!("element labeled {l:?}"),
        }
    }

    /// Resolve a selector to exactly one element in the current document.
    pub async fn resolve(&self, sel: &Selector, deadline: Instant) -> Res<Target> {
        self.check_alive()?;
        let loader = self.current_loader().ok_or_else(|| BrowserError::new(ErrorCode::NotFound, "No page is loaded yet."))?;
        if let Selector::Ref(r) = sel {
            return self.resolve_ref(r, &loader, deadline).await;
        }
        let matches = self.query_ax(sel, deadline).await?;
        match matches.len() {
            0 => Err(BrowserError::new(ErrorCode::NotFound, format!("No {} was found on the page.", Self::describe(sel)))),
            1 => {
                let m = &matches[0];
                let r = self.refs.lock().expect("refs poisoned").alias(&loader, m.backend, &m.role, &m.name);
                Ok(Target { backend: m.backend, role: m.role.clone(), name: m.name.clone(), loader, r#ref: r })
            }
            n => {
                let mut refs = self.refs.lock().expect("refs poisoned");
                let candidates = matches
                    .iter()
                    .take(MAX_CANDIDATES)
                    .map(|m| {
                        let r = refs.alias(&loader, m.backend, &m.role, &m.name);
                        json!({"ref": r, "role": m.role, "name": truncate(&m.name, 80), "source": "untrusted_page"})
                    })
                    .collect();
                let mut e =
                    BrowserError::new(ErrorCode::Ambiguous, format!("{n} elements match {}. Choose one by ref.", Self::describe(sel)));
                e.candidates = candidates;
                Err(e)
            }
        }
    }

    async fn resolve_ref(&self, r: &str, loader: &str, deadline: Instant) -> Res<Target> {
        let entry = match self.refs.lock().expect("refs poisoned").lookup(r) {
            Lookup::Live(e) => e.clone(),
            Lookup::Retired => return Err(stale(r)),
            Lookup::Unknown => {
                return Err(BrowserError::new(ErrorCode::NotFound, format!("Ref {r} was never issued in this session.")));
            }
        };
        if entry.loader != loader {
            self.refs.lock().expect("refs poisoned").retire(r);
            return Err(stale(r));
        }
        if !self.in_top_document(entry.backend, deadline).await? {
            self.refs.lock().expect("refs poisoned").retire(r);
            return Err(stale(r));
        }
        // Same node, but has it become something else?
        let ax =
            self.page("Accessibility.getPartialAXTree", json!({"backendNodeId": entry.backend, "fetchRelatives": false}), deadline).await?;
        let node = ax["nodes"].as_array().and_then(|a| a.iter().find(|n| n["backendDOMNodeId"].as_i64() == Some(entry.backend)));
        let same = node.is_some_and(|n| n["ignored"] != true && ax_role(n) == entry.role && ax_name(n) == entry.name);
        if !same {
            self.refs.lock().expect("refs poisoned").retire(r);
            return Err(stale(r));
        }
        Ok(Target { backend: entry.backend, role: entry.role, name: entry.name, loader: loader.to_string(), r#ref: r.to_string() })
    }

    /// Resolve a condition's target: `Ok(Some)` for one match, `Ok(None)` when a role
    /// or label selector matches nothing, errors otherwise. A stale or unknown ref is an
    /// error, never "absent": losing track of an element proves nothing about the page.
    pub async fn resolve_optional(&self, sel: &Selector, deadline: Instant) -> Res<Option<Target>> {
        match self.resolve(sel, deadline).await {
            Ok(t) => Ok(Some(t)),
            Err(e) if e.code == ErrorCode::NotFound && !matches!(sel, Selector::Ref(_)) => Ok(None),
            Err(e) => Err(e),
        }
    }

    /// Content quads of an element in viewport CSS pixels; empty if not rendered.
    pub async fn quads(&self, backend: i64, deadline: Instant) -> Res<Vec<[f64; 8]>> {
        match self.page("DOM.getContentQuads", json!({"backendNodeId": backend}), deadline).await {
            Ok(v) => Ok(v["quads"]
                .as_array()
                .map(|qs| {
                    qs.iter()
                        .filter_map(|q| {
                            let a: Vec<f64> = q.as_array()?.iter().filter_map(Value::as_f64).collect();
                            <[f64; 8]>::try_from(a).ok()
                        })
                        .collect()
                })
                .unwrap_or_default()),
            // "Could not compute content quads": not rendered (display:none etc.).
            Err(CdpError::Protocol { .. }) => Ok(Vec::new()),
            Err(e) => Err(e.into()),
        }
    }
}

fn stale(r: &str) -> BrowserError {
    BrowserError::new(
        ErrorCode::StaleRef,
        format!("Ref {r} no longer points at the element it was issued for (the page changed). Observe again."),
    )
}

pub fn truncate(s: &str, max: usize) -> String {
    if s.len() <= max {
        return s.to_string();
    }
    let mut end = max;
    while !s.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}…", &s[..end])
}

/// Area of a quad (shoelace formula), in CSS px².
pub fn quad_area(q: &[f64; 8]) -> f64 {
    let mut a = 0.0;
    for i in 0..4 {
        let (x1, y1) = (q[2 * i], q[2 * i + 1]);
        let (x2, y2) = (q[(2 * i + 2) % 8], q[(2 * i + 3) % 8]);
        a += x1 * y2 - x2 * y1;
    }
    (a / 2.0).abs()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn label_sources_are_recognized() {
        let by_label_for = json!({"name": {"value": "City", "sources": [
            {"type": "relatedElement", "attribute": "aria-labelledby"},
            {"type": "attribute", "attribute": "aria-label"},
            {"type": "relatedElement", "nativeSource": "labelfor", "value": {"type": "computedString", "value": "City"}}
        ]}});
        assert!(named_by_label(&by_label_for));
        let by_aria_label = json!({"name": {"value": "City", "sources": [
            {"type": "relatedElement", "attribute": "aria-labelledby"},
            {"type": "attribute", "attribute": "aria-label", "value": {"type": "string", "value": "City"}}
        ]}});
        assert!(named_by_label(&by_aria_label));
        let by_contents = json!({"name": {"value": "City", "sources": [
            {"type": "relatedElement", "attribute": "aria-labelledby"},
            {"type": "contents", "value": {"type": "computedString", "value": "City"}}
        ]}});
        assert!(!named_by_label(&by_contents));
        let by_placeholder = json!({"name": {"value": "City", "sources": [
            {"type": "placeholder", "attribute": "placeholder", "value": {"type": "string", "value": "City"}}
        ]}});
        assert!(!named_by_label(&by_placeholder));
        let superseded = json!({"name": {"value": "City", "sources": [
            {"type": "attribute", "attribute": "aria-label", "value": {"type": "string", "value": "x"}, "superseded": true},
            {"type": "contents", "value": {"type": "computedString", "value": "City"}}
        ]}});
        assert!(!named_by_label(&superseded));
    }

    #[test]
    fn quad_area_and_truncation() {
        assert_eq!(quad_area(&[0.0, 0.0, 10.0, 0.0, 10.0, 5.0, 0.0, 5.0]), 50.0);
        assert_eq!(quad_area(&[1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0]), 0.0);
        assert_eq!(truncate("héllo", 2), "h…");
        assert_eq!(truncate("abc", 5), "abc");
    }
}

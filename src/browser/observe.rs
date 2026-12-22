//! Bounded observations of the top-level document.
//!
//! * `text`: visible rendered text (`innerText`), cut on a UTF-8 boundary.
//! * `semantic`: accessibility records in document order: actionable controls plus
//!   headings and live regions for context, each with a ref when it maps to a DOM
//!   node. Input *values* are never included (they may be sensitive); states are.
//!
//! Everything returned is page-derived and tagged `source: "untrusted_page"`.

use std::collections::HashMap;

use serde_json::{Value, json};
use tokio::time::Instant;

use super::locate::truncate;
use super::session::Session;
use super::{BrowserError, Res};
use crate::policy::redact_url;
use crate::protocol::request::normalize_ws;

const INTERACTIVE: &[&str] = &[
    "button",
    "link",
    "textbox",
    "searchbox",
    "checkbox",
    "radio",
    "combobox",
    "listbox",
    "option",
    "menuitem",
    "menuitemcheckbox",
    "menuitemradio",
    "tab",
    "switch",
    "slider",
    "spinbutton",
    "treeitem",
];
const CONTEXT: &[&str] = &["heading", "alert", "status", "dialog", "alertdialog"];
const STATES: &[&str] = &["disabled", "checked", "selected", "expanded", "required", "readonly", "focused", "invalid", "pressed"];
/// Longest name included per record.
const MAX_RECORD_NAME: usize = 200;

impl Session {
    pub async fn observe_text(&self, max_bytes: usize, deadline: Instant) -> Res<Value> {
        self.check_alive()?;
        let ctx = self.world(deadline).await?;
        // Slice in the page so a huge document never crosses the pipe whole. One
        // UTF-16 unit is at least one UTF-8 byte, so max_bytes + 1 units suffice to
        // detect truncation.
        let expr = format!(
            "(() => {{ const t = document.body ? document.body.innerText : ''; return {{len: t.length, text: t.slice(0, {})}}; }})()",
            max_bytes + 1
        );
        let r = self.page("Runtime.evaluate", json!({"expression": expr, "contextId": ctx, "returnByValue": true}), deadline).await?;
        let v = &r["result"]["value"];
        let full = v["text"].as_str().unwrap_or_default();
        let total_units = v["len"].as_u64().unwrap_or(0);
        let text = cut_utf8(full, max_bytes);
        let truncated = text.len() < full.len() || (total_units as usize) > full.encode_utf16().count();
        let url = self.state.with(|s| s.url.clone());
        Ok(json!({
            "source": "untrusted_page",
            "view": "text",
            "url": redact_url(&url),
            "text": text,
            "truncated": truncated,
        }))
    }

    pub async fn observe_semantic(&self, max_bytes: usize, max_nodes: usize, include_text: bool, deadline: Instant) -> Res<Value> {
        self.check_alive()?;
        let loader = self.current_loader().ok_or_else(|| BrowserError::internal("no document"))?;
        let r = self.page("Accessibility.getFullAXTree", json!({}), deadline).await?;
        let nodes = r["nodes"].as_array().cloned().unwrap_or_default();
        let by_id: HashMap<&str, &Value> = nodes.iter().filter_map(|n| Some((n["nodeId"].as_str()?, n))).collect();
        let Some(root) = nodes.iter().find(|n| n.get("parentId").is_none_or(Value::is_null)) else {
            return Err(BrowserError::internal("empty accessibility tree"));
        };
        let title = normalize_ws(root["name"]["value"].as_str().unwrap_or_default());

        // Pre-order walk; ignored nodes are skipped but their children are visited.
        let mut records: Vec<Value> = Vec::new();
        let mut used = 0usize;
        let mut omitted = 0usize;
        let mut stack = vec![root];
        let mut refs = self.refs.lock().expect("refs poisoned");
        while let Some(n) = stack.pop() {
            if let Some(children) = n["childIds"].as_array() {
                for c in children.iter().rev() {
                    if let Some(child) = c.as_str().and_then(|id| by_id.get(id)) {
                        stack.push(child);
                    }
                }
            }
            if n["ignored"] == true {
                continue;
            }
            let role = n["role"]["value"].as_str().unwrap_or_default();
            let name = normalize_ws(n["name"]["value"].as_str().unwrap_or_default());
            let (keep, refable) = if INTERACTIVE.contains(&role) || CONTEXT.contains(&role) {
                (true, true)
            } else if include_text && role == "StaticText" && !name.is_empty() {
                (true, false)
            } else {
                (false, false)
            };
            if !keep {
                continue;
            }
            let mut rec = serde_json::Map::new();
            if refable && let Some(b) = n["backendDOMNodeId"].as_i64() {
                rec.insert("ref".into(), json!(refs.alias(&loader, b, role, &name)));
            }
            rec.insert("role".into(), json!(if role == "StaticText" { "text" } else { role }));
            if !name.is_empty() {
                rec.insert("name".into(), json!(truncate(&name, MAX_RECORD_NAME)));
            }
            let mut states = serde_json::Map::new();
            for p in n["properties"].as_array().into_iter().flatten() {
                let pname = p["name"].as_str().unwrap_or_default();
                let pval = &p["value"]["value"];
                if pname == "level" {
                    rec.insert("level".into(), pval.clone());
                } else if STATES.contains(&pname) && !(pval == false || pval == "false") {
                    states.insert(pname.into(), pval.clone());
                }
            }
            if !states.is_empty() {
                rec.insert("states".into(), Value::Object(states));
            }
            let rec = Value::Object(rec);
            let size = serde_json::to_string(&rec).map(|s| s.len() + 1).unwrap_or(usize::MAX);
            if records.len() >= max_nodes || used + size > max_bytes {
                omitted += 1;
                continue;
            }
            used += size;
            records.push(rec);
        }
        drop(refs);
        if records.is_empty() && omitted > 0 {
            return Err(BrowserError::new(
                crate::protocol::outcome::ErrorCode::BudgetExceeded,
                "Not even one record fits in maxBytes. Ask for a larger maxBytes.",
            ));
        }
        let url = self.state.with(|s| s.url.clone());
        Ok(json!({
            "source": "untrusted_page",
            "view": "semantic",
            "url": redact_url(&url),
            "title": truncate(&title, MAX_RECORD_NAME),
            "nodes": records,
            "truncated": omitted > 0,
            "omitted": omitted,
        }))
    }
}

/// Longest prefix of `s` that is at most `max` bytes and ends on a char boundary.
pub fn cut_utf8(s: &str, max: usize) -> &str {
    if s.len() <= max {
        return s;
    }
    let mut end = max;
    while !s.is_char_boundary(end) {
        end -= 1;
    }
    &s[..end]
}

#[cfg(test)]
mod tests {
    use super::cut_utf8;

    #[test]
    fn cuts_on_char_boundaries() {
        assert_eq!(cut_utf8("abc", 10), "abc");
        assert_eq!(cut_utf8("aé", 2), "a");
        assert_eq!(cut_utf8("😀x", 3), "");
        assert_eq!(cut_utf8("😀x", 4), "😀");
    }
}

//! The operation registry: one description of the agent surface that drives
//! discovery (`describe`), published JSON Schemas (`schlub schema`), MCP tool
//! definitions and CLI help.
//!
//! Schema dialect. Argument schemas are deliberately plain: closed objects,
//! `enum`, numeric and length bounds, `pattern`, arrays. No `oneOf`, `$ref` or
//! conditionals inside tool input schemas, because several agent hosts reject or
//! mishandle them. Cross-field rules ("exactly one of ref, role or label") are
//! stated in descriptions and enforced by the parser (`protocol::request`), which
//! remains the single authority. Enumerations list only values that work today;
//! planned values are still recognized by the parser and refused as `unsupported`.
//!
//! Tests keep this file and the parser in step: every example parses, every
//! available operation is accepted, every planned one is refused as unsupported.

use serde_json::{Value, json};

use crate::limits;
use crate::protocol::outcome::{Effect, ErrorCode};

/// Contract revision. Changes whenever a schema, example or default changes.
pub const SCHEMA_REVISION: &str = "2026-12-22.s2";

/// MCP behavior hints for a tool.
#[derive(Debug, Clone, Copy)]
pub struct Hints {
    pub read_only: bool,
    pub destructive: bool,
    pub idempotent: bool,
    pub open_world: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct OpSpec {
    pub name: &'static str,
    pub available: bool,
    /// One line for catalogs and CLI help.
    pub summary: &'static str,
    /// Stage that plans an unavailable operation.
    pub planned_for: Option<&'static str>,
    /// Operations that need a persistent lifetime (`stdio`, `mcp`, Rust client).
    pub persistent_only: bool,
    /// Exposed as an MCP tool (`schlub_<name>`), with these hints.
    pub mcp: Option<Hints>,
}

const READ: Hints = Hints { read_only: true, destructive: false, idempotent: true, open_world: false };

/// Every operation of the v1 contract, available or planned, in catalog order.
pub const OPS: &[OpSpec] = &[
    OpSpec {
        name: "navigate",
        available: true,
        summary: "Open a URL on an allowed origin in the session's tab and wait until it is ready.",
        planned_for: None,
        persistent_only: false,
        mcp: Some(Hints { read_only: false, destructive: false, idempotent: false, open_world: true }),
    },
    OpSpec {
        name: "observe",
        available: true,
        summary: "Read the page: semantic records with refs for targeting, or visible text.",
        planned_for: None,
        persistent_only: false,
        mcp: Some(READ),
    },
    OpSpec {
        name: "act",
        available: true,
        summary: "Click or fill one strictly matched element, optionally verifying an expected result.",
        planned_for: None,
        persistent_only: false,
        mcp: Some(Hints { read_only: false, destructive: true, idempotent: false, open_world: true }),
    },
    OpSpec {
        name: "wait",
        available: true,
        summary: "Wait until an element is visible or hidden.",
        planned_for: None,
        persistent_only: false,
        mcp: Some(READ),
    },
    OpSpec {
        name: "batch",
        available: true,
        summary: "Run up to 16 navigate, observe, act and wait steps in order; stops at the first failure.",
        planned_for: None,
        persistent_only: false,
        mcp: Some(Hints { read_only: false, destructive: true, idempotent: false, open_world: true }),
    },
    OpSpec {
        name: "session",
        available: true,
        summary: "Open, inspect or close this client's disposable browser session.",
        planned_for: None,
        persistent_only: true,
        mcp: Some(Hints { read_only: false, destructive: false, idempotent: false, open_world: false }),
    },
    OpSpec {
        name: "request",
        available: true,
        summary: "Check or cancel an earlier request by its ID, or list recent requests and their effects.",
        planned_for: None,
        persistent_only: true,
        mcp: Some(Hints { read_only: false, destructive: false, idempotent: false, open_world: false }),
    },
    OpSpec {
        name: "describe",
        available: true,
        summary: "List operations, limits, grants and browser compatibility, or one operation's schema.",
        planned_for: None,
        persistent_only: false,
        mcp: Some(READ),
    },
    OpSpec {
        name: "tab",
        available: false,
        summary: "Tabs, popups and frames.",
        planned_for: Some("S4"),
        persistent_only: true,
        mcp: None,
    },
    OpSpec {
        name: "extract",
        available: false,
        summary: "Typed row extraction.",
        planned_for: Some("S3"),
        persistent_only: false,
        mcp: None,
    },
    OpSpec {
        name: "events",
        available: false,
        summary: "Ordered page change events.",
        planned_for: Some("S3"),
        persistent_only: true,
        mcp: None,
    },
    OpSpec {
        name: "dialog",
        available: false,
        summary: "Native dialog handling.",
        planned_for: Some("S4"),
        persistent_only: true,
        mcp: None,
    },
    OpSpec {
        name: "file",
        available: false,
        summary: "Uploads, downloads and PDF.",
        planned_for: Some("S4"),
        persistent_only: true,
        mcp: None,
    },
    OpSpec { name: "capture", available: false, summary: "Screenshots.", planned_for: Some("S6"), persistent_only: false, mcp: None },
    OpSpec {
        name: "inspect",
        available: false,
        summary: "Layout and visual inspection.",
        planned_for: Some("S7"),
        persistent_only: false,
        mcp: None,
    },
    OpSpec { name: "record", available: false, summary: "Recordings.", planned_for: Some("S7"), persistent_only: true, mcp: None },
    OpSpec { name: "artifact", available: false, summary: "Artifact access.", planned_for: Some("S6"), persistent_only: true, mcp: None },
    OpSpec {
        name: "human",
        available: false,
        summary: "Trusted human handoff.",
        planned_for: Some("S8"),
        persistent_only: true,
        mcp: None,
    },
];

pub fn spec(name: &str) -> Option<&'static OpSpec> {
    OPS.iter().find(|o| o.name == name)
}

// ---------------------------------------------------------------------------
// Argument schemas
// ---------------------------------------------------------------------------

fn selector() -> Value {
    json!({
        "type": "object",
        "description": "Exactly one of: ref; role (optionally with name); label. Matching is exact after collapsing whitespace, in the top document. A target matching nothing or several elements fails instead of guessing.",
        "properties": {
            "ref": {"type": "string", "pattern": "^e[0-9]{1,20}$", "description": "Ref from an earlier observe or act in this session, e.g. e7."},
            "role": {"type": "string", "pattern": "^[A-Za-z]{1,40}$", "description": "Accessibility role, e.g. button, link, textbox, heading."},
            "name": {"type": "string", "minLength": 1, "maxLength": limits::MAX_NAME_BYTES, "description": "Accessible name. Only with role."},
            "label": {"type": "string", "minLength": 1, "maxLength": limits::MAX_NAME_BYTES, "description": "Visible label of a form field."}
        },
        "additionalProperties": false
    })
}

fn predicate() -> Value {
    json!({
        "type": "object",
        "properties": {
            "kind": {"type": "string", "enum": ["visible", "hidden"]},
            "target": selector()
        },
        "required": ["kind", "target"],
        "additionalProperties": false
    })
}

fn closed(properties: Value, required: &[&str]) -> Value {
    json!({"type": "object", "properties": properties, "required": required, "additionalProperties": false})
}

/// The `args` schema of an available operation.
pub fn args_schema(op: &str) -> Option<Value> {
    Some(match op {
        "navigate" => closed(
            json!({
                "kind": {"type": "string", "enum": ["go"]},
                "url": {"type": "string", "minLength": 1, "maxLength": limits::MAX_URL_BYTES, "description": "Absolute http(s) URL on an origin the operator allowed."},
                "until": {"type": "string", "enum": ["domContentLoaded", "load"], "description": "Readiness to wait for. Default domContentLoaded."}
            }),
            &["kind", "url"],
        ),
        "observe" => closed(
            json!({
                "view": {"type": "string", "enum": ["semantic", "text"], "description": "semantic: interactive elements and context with refs. text: visible text."},
                "maxBytes": {"type": "integer", "minimum": limits::MIN_OBSERVE_BYTES, "maximum": limits::MAX_OBSERVE_BYTES, "description": "Output budget in UTF-8 bytes. Default 8192."},
                "maxNodes": {"type": "integer", "minimum": 1, "maximum": limits::MAX_OBSERVE_NODES, "description": "semantic only. Default 100."},
                "interactive": {"type": "boolean", "description": "semantic only. false also lists static text. Default true."}
            }),
            &["view"],
        ),
        "act" => closed(
            json!({
                "kind": {"type": "string", "enum": ["click", "fill"]},
                "target": selector(),
                "text": {"type": "string", "maxLength": limits::MAX_FILL_BYTES, "description": "fill only: replaces the field's value."},
                "expect": predicate(),
                "return": {"type": "string", "enum": ["summary", "none"]}
            }),
            &["kind", "target"],
        ),
        "wait" => closed(json!({"until": predicate()}), &["until"]),
        "batch" => closed(
            json!({
                "steps": {
                    "type": "array", "minItems": 1, "maxItems": limits::MAX_BATCH_STEPS,
                    "items": closed(json!({
                        "op": {"type": "string", "enum": ["navigate", "observe", "act", "wait"]},
                        "args": {"type": "object", "description": "Arguments of that operation, exactly as for the single operation."},
                        "timeoutMs": {"type": "integer", "minimum": 1, "maximum": limits::MAX_JOB_TIMEOUT.as_millis() as u64}
                    }), &["op", "args"])
                },
                "return": {"type": "string", "enum": ["last", "summary"], "description": "last (default) includes the final step's data."}
            }),
            &["steps"],
        ),
        "session" => closed(
            json!({"kind": {"type": "string", "enum": ["open", "info", "close"], "description": "Page operations open a session automatically the first time."}}),
            &["kind"],
        ),
        "request" => closed(
            json!({
                "kind": {"type": "string", "enum": ["status", "cancel", "recent"]},
                "requestId": {"type": "string", "pattern": "^[A-Za-z0-9._-]{1,64}$", "description": "status and cancel: the earlier request's id."},
                "limit": {"type": "integer", "minimum": 1, "maximum": limits::MAX_RECENT, "description": "recent only. Default 8."}
            }),
            &["kind"],
        ),
        "describe" => closed(json!({"op": {"type": "string", "description": "Return this operation's full schema and examples."}}), &[]),
        _ => return None,
    })
}

/// Example `args` per operation. Used in focused `describe`, docs and tests.
pub fn examples(op: &str) -> Vec<Value> {
    match op {
        "navigate" => vec![json!({"kind": "go", "url": "http://127.0.0.1:8400/form"})],
        "observe" => vec![json!({"view": "semantic", "maxNodes": 50}), json!({"view": "text", "maxBytes": 1024})],
        "act" => vec![
            json!({"kind": "fill", "target": {"label": "City"}, "text": "Leeds"}),
            json!({"kind": "click", "target": {"role": "button", "name": "Save"}, "expect": {"kind": "visible", "target": {"role": "heading", "name": "Saved"}}}),
        ],
        "wait" => vec![json!({"until": {"kind": "visible", "target": {"role": "heading", "name": "Saved"}}})],
        "batch" => vec![json!({"return": "last", "steps": [
            {"op": "navigate", "args": {"kind": "go", "url": "http://127.0.0.1:8400/form"}},
            {"op": "act", "args": {"kind": "fill", "target": {"label": "City"}, "text": "Leeds"}},
            {"op": "act", "args": {"kind": "click", "target": {"role": "button", "name": "Save"}, "expect": {"kind": "visible", "target": {"role": "heading", "name": "Saved"}}}},
            {"op": "observe", "args": {"view": "text", "maxBytes": 1024}}
        ]})],
        "session" => vec![json!({"kind": "info"})],
        "request" => vec![json!({"kind": "status", "requestId": "save.1"}), json!({"kind": "recent", "limit": 5})],
        "describe" => vec![json!({}), json!({"op": "act"})],
        _ => Vec::new(),
    }
}

/// Default timeout of an operation, in milliseconds, for documentation.
pub fn default_timeout_ms(op: &str) -> u64 {
    let d = match op {
        "navigate" => limits::DEFAULT_NAVIGATE_TIMEOUT,
        "batch" => limits::MAX_JOB_TIMEOUT,
        "session" => limits::LAUNCH_BUDGET + limits::CLEANUP_GRACE,
        _ => limits::DEFAULT_STEP_TIMEOUT,
    };
    d.as_millis() as u64
}

// ---------------------------------------------------------------------------
// Whole-request and result schemas (published by `schlub schema`)
// ---------------------------------------------------------------------------

/// JSON Schema (2020-12) of a request envelope, with per-operation `args`.
pub fn request_schema() -> Value {
    let ops: Vec<&str> = OPS.iter().filter(|o| o.available).map(|o| o.name).collect();
    let branches: Vec<Value> = ops
        .iter()
        .map(|op| json!({"if": {"properties": {"op": {"const": op}}}, "then": {"properties": {"args": args_schema(op)}}}))
        .collect();
    json!({
        "$schema": "https://json-schema.org/draft/2020-12/schema",
        "$id": "https://github.com/Cheeks2184/Schlub/schema/request-v1.json",
        "title": "Schlub request v1",
        "description": format!("Contract revision {SCHEMA_REVISION}. Unknown fields and duplicate keys are rejected."),
        "type": "object",
        "properties": {
            "v": {"const": 1},
            "id": {"type": "string", "pattern": "^[A-Za-z0-9._-]{1,64}$", "description": "Caller-chosen. Reusing an ID with different content is id_conflict; an identical repeat returns the recorded result without running again."},
            "op": {"type": "string", "enum": ops},
            "timeoutMs": {"type": "integer", "minimum": 1, "maximum": limits::MAX_JOB_TIMEOUT.as_millis() as u64},
            "session": {"type": "string", "pattern": "^s[0-9]{1,20}$", "description": "Optional. Must name the open session."},
            "tab": {"type": "string", "pattern": "^t[0-9]{1,20}$", "description": "Optional. Must name the session's tab."},
            "args": {"type": "object"}
        },
        "required": ["v", "id", "op", "args"],
        "additionalProperties": false,
        "allOf": branches
    })
}

/// JSON Schema of a result. Clients must tolerate additional optional fields.
pub fn outcome_schema() -> Value {
    let effects: Vec<&str> = Effect::ALL.iter().map(|e| e.as_str()).collect();
    let codes: Vec<&str> = ErrorCode::ALL.iter().map(|c| c.as_str()).collect();
    json!({
        "$schema": "https://json-schema.org/draft/2020-12/schema",
        "$id": "https://github.com/Cheeks2184/Schlub/schema/result-v1.json",
        "title": "Schlub result v1",
        "type": "object",
        "properties": {
            "v": {"const": 1},
            "id": {"type": ["string", "null"]},
            "ok": {"type": "boolean"},
            "session": {"type": "string"},
            "tab": {"type": "string"},
            "seq": {"type": "integer"},
            "effect": {"enum": effects, "description": "none: nothing sent. dispatched: sent, outcome not proven. verified: requested evidence observed. partial: a batch applied some steps. unknown: may have taken effect; never retry blindly."},
            "target": {"type": "object"},
            "evidence": {"type": "object"},
            "elapsedMs": {"type": "integer"},
            "data": {},
            "error": {
                "type": "object",
                "properties": {
                    "code": {"enum": codes},
                    "phase": {"type": "string"},
                    "retryable": {"type": "boolean"},
                    "next": {"enum": ["read_schema", "narrow_request", "observe", "check_state", "stop", "check_site", "inspect_receipt", "fix_environment", "report"]},
                    "message": {"type": "string"},
                    "step": {"type": "integer"},
                    "candidates": {"type": "array"},
                    "detail": {"type": "object"}
                },
                "required": ["code", "retryable", "next", "message"]
            },
            "warnings": {"type": "array", "items": {"type": "object", "properties": {"code": {"type": "string"}, "message": {"type": "string"}, "detail": {}}, "required": ["code", "message"]}},
            "timings": {"type": "object"},
            "cleanup": {"type": "object"}
        },
        "required": ["v", "id", "ok", "effect", "elapsedMs"]
    })
}

/// Compact catalog for `describe` without an operation.
pub fn catalog() -> Vec<Value> {
    OPS.iter()
        .map(|o| {
            let mut v = json!({"op": o.name, "available": o.available, "summary": o.summary});
            if let Some(s) = o.planned_for {
                v["plannedFor"] = json!(s);
            }
            if o.persistent_only {
                v["persistentOnly"] = json!(true);
            }
            v
        })
        .collect()
}

/// Focused description of one operation.
pub fn focused(op: &str) -> Option<Value> {
    let s = spec(op)?;
    let mut v = json!({
        "op": s.name,
        "available": s.available,
        "summary": s.summary,
    });
    if let Some(p) = s.planned_for {
        v["plannedFor"] = json!(p);
    }
    if s.available {
        v["args"] = args_schema(op).expect("available ops have schemas");
        v["examples"] = json!(examples(op));
        v["defaultTimeoutMs"] = json!(default_timeout_ms(op));
        v["persistentOnly"] = json!(s.persistent_only);
        if s.mcp.is_some() {
            v["mcpTool"] = json!(format!("schlub_{}", s.name));
        }
    }
    Some(v)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::outcome::ErrorCode;
    use crate::protocol::request::{PLANNED_OPS, parse_request};

    fn request(op: &str, args: &Value) -> Vec<u8> {
        serde_json::to_vec(&json!({"v": 1, "id": "t", "op": op, "args": args})).unwrap()
    }

    #[test]
    fn every_example_parses() {
        for o in OPS.iter().filter(|o| o.available) {
            let ex = examples(o.name);
            assert!(!ex.is_empty(), "{} has no example", o.name);
            for e in ex {
                parse_request(&request(o.name, &e)).unwrap_or_else(|err| panic!("{} example {e}: {}", o.name, err.message));
            }
        }
    }

    #[test]
    fn registry_matches_the_parser() {
        for o in OPS {
            let r = parse_request(&request(o.name, &json!({})));
            if o.available {
                assert!(args_schema(o.name).is_some());
                // Empty args may be invalid, but never "unknown operation" or unsupported.
                if let Err(e) = r {
                    assert_eq!(e.code, ErrorCode::InvalidRequest, "{}", o.name);
                    assert!(!e.message.contains("Unknown operation"), "{}", o.name);
                }
            } else {
                assert_eq!(r.unwrap_err().code, ErrorCode::Unsupported, "{}", o.name);
                assert!(PLANNED_OPS.contains(&o.name));
            }
        }
        for p in PLANNED_OPS {
            assert!(spec(p).is_some_and(|s| !s.available), "{p} missing from registry");
        }
    }

    #[test]
    fn tool_schemas_use_the_portable_dialect() {
        fn walk(v: &Value, path: &str) {
            if let Some(m) = v.as_object() {
                for bad in ["oneOf", "anyOf", "allOf", "$ref", "if", "then", "not"] {
                    assert!(!m.contains_key(bad), "{path} uses {bad}");
                }
                if m.get("type") == Some(&json!("object")) && m.contains_key("properties") {
                    assert_eq!(m.get("additionalProperties"), Some(&json!(false)), "{path} is open");
                }
                for (k, c) in m {
                    walk(c, &format!("{path}.{k}"));
                }
            } else if let Some(a) = v.as_array() {
                a.iter().for_each(|c| walk(c, path));
            }
        }
        for o in OPS.iter().filter(|o| o.available) {
            walk(&args_schema(o.name).unwrap(), o.name);
        }
    }

    #[test]
    fn focused_and_catalog_are_complete() {
        assert_eq!(catalog().len(), OPS.len());
        assert!(focused("act").unwrap()["args"]["properties"]["target"].is_object());
        assert!(focused("capture").unwrap().get("args").is_none());
        assert!(focused("nope").is_none());
        let rs = request_schema();
        assert_eq!(rs["allOf"].as_array().unwrap().len(), OPS.iter().filter(|o| o.available).count());
    }
}

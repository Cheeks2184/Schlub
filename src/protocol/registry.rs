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
use crate::protocol::request::Offered;

/// Contract revision. Changes whenever a schema, example or default changes.
/// 2026-12-28: no argument added. Answers changed: table extraction
/// (`unmatched`, header rows, toggle cells), similar elements for a missing
/// target, and a `note` on deltas.
pub const SCHEMA_REVISION: &str = "2026-12-28.s13-correctness";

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
        summary: "Open a URL on an allowed origin, or go back, forward or reload, and wait until the page is ready.",
        planned_for: None,
        persistent_only: false,
        mcp: Some(Hints { read_only: false, destructive: false, idempotent: false, open_world: true }),
    },
    OpSpec {
        name: "observe",
        available: true,
        summary: "Read the page as records with refs (semantic, structure), visible text, changes since a revision (delta), or find a text.",
        planned_for: None,
        persistent_only: false,
        mcp: Some(READ),
    },
    OpSpec {
        name: "act",
        available: true,
        summary: "Click, type, fill, check, select, press keys, scroll or drag on one strictly matched element; waits until it can be used, verifies an expected result and can return what changed.",
        planned_for: None,
        persistent_only: false,
        mcp: Some(Hints { read_only: false, destructive: true, idempotent: false, open_world: true }),
    },
    OpSpec {
        name: "wait",
        available: true,
        summary: "Wait until a condition holds (optionally for a stable period): element state, text, count, URL, readiness or change.",
        planned_for: None,
        persistent_only: false,
        mcp: Some(READ),
    },
    OpSpec {
        name: "batch",
        available: true,
        summary: "Run up to 16 navigate, observe, act, wait and extract steps in one request; steps can be conditional (`when`); stops at the first failure.",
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
        summary: "Check or cancel a request whose answer never arrived (timeout, lost connection), or list recent ones.",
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
        available: true,
        summary: "List, open, close or bring to the front tabs and popups. Input goes only to the tab in front.",
        planned_for: None,
        persistent_only: true,
        mcp: Some(Hints { read_only: false, destructive: true, idempotent: false, open_world: true }),
    },
    OpSpec {
        name: "extract",
        available: true,
        summary: "Read typed fields from every row a selector matches, with refs for each row; pages with a cursor.",
        planned_for: None,
        persistent_only: false,
        mcp: Some(READ),
    },
    OpSpec {
        name: "events",
        available: true,
        summary: "Ordered page events since a sequence number (navigation, readiness, changes, focus, dialogs), with optional long polling.",
        planned_for: None,
        persistent_only: true,
        mcp: Some(READ),
    },
    OpSpec {
        name: "dialog",
        available: true,
        summary: "Read, accept or dismiss a page's alert, confirm, prompt or leave-page dialog.",
        planned_for: None,
        persistent_only: true,
        mcp: Some(Hints { read_only: false, destructive: true, idempotent: false, open_world: true }),
    },
    // S4c. Offered to MCP hosts only when the operator granted files or a
    // download folder (the opt-in file group, docs/interface.md#adapters).
    OpSpec {
        name: "file",
        available: true,
        summary: "Upload files the operator granted, list, cancel and keep downloads, or print the page to PDF. Only granted files and the granted folder are ever used.",
        planned_for: None,
        persistent_only: true,
        mcp: Some(Hints { read_only: false, destructive: false, idempotent: false, open_world: true }),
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
    // D15: frame streams, timelines and video are deferred to an optional
    // extension and not scheduled for v1 (S7 keeps only bounded before/after
    // evidence under `inspect`). The name stays reserved so requests for it get
    // a typed `unsupported` answer, but no stage is promised.
    OpSpec {
        name: "record",
        available: false,
        summary: "Recordings. Not planned for v1.",
        planned_for: None,
        persistent_only: true,
        mcp: None,
    },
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

fn selector_at(nested: bool, d: Detail) -> Value {
    if d == Detail::Compact {
        return compact_selector(nested);
    }
    let mut props = json!({
        "ref": {"type": "string", "pattern": "^e[0-9]{1,20}$", "description": "Ref from an earlier observe, act or extract in this session, e.g. e7."},
        "role": {"type": "string", "pattern": "^[A-Za-z]{1,40}$", "description": "Accessibility role, e.g. button, link, textbox, heading, row."},
        "name": {"type": "string", "minLength": 1, "maxLength": limits::MAX_NAME_BYTES, "description": "Exact accessible name. Only with role."},
        "hasText": {"type": "string", "minLength": 1, "maxLength": limits::MAX_NAME_BYTES, "description": "Only with role: the element's text must contain this."},
        "label": {"type": "string", "minLength": 1, "maxLength": limits::MAX_NAME_BYTES, "description": "Exact label of a form field."},
        "text": {"type": "string", "minLength": 1, "maxLength": limits::MAX_NAME_BYTES, "description": "Exact visible text; matches the smallest element with exactly this text."},
        "css": {"type": "string", "minLength": 1, "maxLength": limits::MAX_CSS_BYTES, "description": "CSS selector (top document; does not enter shadow roots). Prefer role, label or text."}
    });
    if !nested {
        props["within"] = selector_at(true, d);
        props["frame"] = json!({"type": "string", "pattern": "^f[0-9]{1,20}$", "description": "Search inside this frame (a handle observations show, e.g. f2) instead of the top document. Not with ref."});
    }
    json!({
        "type": "object",
        "description": if nested {
            "The container: exactly one of ref, role (+name/hasText), label, text or css."
        } else {
            "Exactly one of: ref; role (optionally with name and/or hasText); label; text; css. Optionally `within` another element (not with ref). Names and text match exactly after collapsing whitespace, in the top document (or the `frame` named), including open shadow roots. A target matching nothing or several elements fails instead of guessing."
        },
        "properties": props,
        "additionalProperties": false
    })
}

fn selector(d: Detail) -> Value {
    selector_at(false, d)
}

/// How much a schema explains. MCP tool lists are sent to the model on every
/// turn, so they use the compact form: the same fields and closed objects, with
/// nested selectors and conditions described once in words instead of spelled
/// out at every use. `describe` with an `op` and `schlub schema` give the full form.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Detail {
    Full,
    Compact,
}

const SELECTOR_WORDS: &str = "Exactly one of ref (e.g. e7); role (+ name, hasText); label; text; css. Optional within: {container target}; frame (e.g. f2) to search a frame. Exact match after collapsing whitespace; zero or several matches fail.";
const PREDICATE_WORDS: &str = "Condition {kind, ...}: visible|hidden {target}; enabled|checked {target, value?}; textEquals {target, text}; count {target, equals|min|max}; urlMatches {origin?, pathPrefix?}; documentReady {state?}; dialog; changedSince {revision}; all|any {of:[conditions]}. Ambiguous targets make it unknown.";

fn compact_selector(nested: bool) -> Value {
    let s = json!({"type": "string"});
    let mut props = json!({
        "ref": {"type": "string", "pattern": "^e[0-9]{1,20}$"},
        "role": s, "name": s, "hasText": s, "label": s, "text": s, "css": s,
    });
    if !nested {
        props["within"] = json!({"type": "object"});
        props["frame"] = s.clone();
    }
    json!({"type": "object", "description": SELECTOR_WORDS, "properties": props, "additionalProperties": false})
}

fn compact_predicate() -> Value {
    let s = json!({"type": "string"});
    let n = json!({"type": "integer", "minimum": 0});
    json!({
        "type": "object",
        "description": PREDICATE_WORDS,
        "properties": {
            "kind": {"type": "string", "enum": PREDICATE_KINDS},
            "target": {"type": "object"},
            "value": {"type": "boolean"}, "text": s, "equals": n, "min": n, "max": n,
            "origin": s, "pathPrefix": s, "state": s,
            "revision": {"type": "string", "description": "From an observe answer; find has none."},
            "of": {"type": "array", "items": {"type": "object"}}
        },
        "required": ["kind"],
        "additionalProperties": false
    })
}

const PREDICATE_KINDS: &[&str] = &[
    "visible",
    "hidden",
    "enabled",
    "checked",
    "textEquals",
    "count",
    "urlMatches",
    "documentReady",
    "dialog",
    "changedSince",
    "all",
    "any",
];

/// A condition schema. `levels` bounds `all`/`any` nesting (the portable dialect
/// has no references, so nesting is spelled out).
fn predicate_at(levels: usize, d: Detail) -> Value {
    if d == Detail::Compact {
        return compact_predicate();
    }
    let kinds: Vec<&str> = if levels == 0 {
        PREDICATE_KINDS.iter().copied().filter(|k| !matches!(*k, "all" | "any")).collect()
    } else {
        PREDICATE_KINDS.to_vec()
    };
    let mut props = json!({
        "kind": {"type": "string", "enum": kinds, "description": "visible/hidden/enabled/checked/textEquals/count need target. Absent targets are not visible; ambiguous ones make the condition unknown."},
        "target": selector(d),
        "value": {"type": "boolean", "description": "enabled, checked: the wanted state. Default true."},
        "text": {"type": "string", "maxLength": limits::MAX_NAME_BYTES, "description": "textEquals: exact visible text after collapsing whitespace; a field's value."},
        "equals": {"type": "integer", "minimum": 0, "description": "count: exact number of matches."},
        "min": {"type": "integer", "minimum": 0, "description": "count: at least."},
        "max": {"type": "integer", "minimum": 0, "description": "count: at most."},
        "origin": {"type": "string", "description": "urlMatches: exact origin, e.g. https://example.test."},
        "pathPrefix": {"type": "string", "pattern": "^/", "description": "urlMatches: the path starts with this."},
        "state": {"type": "string", "enum": ["domContentLoaded", "load"], "description": "documentReady. Default domContentLoaded."},
        "revision": {"type": "string", "pattern": "^r[0-9]{1,20}$", "description": "changedSince: true when that view of the page has changed (focus moves alone do not count). Use a revision from an earlier observe answer; find answers have none."}
    });
    if levels > 0 {
        props["of"] = json!({"type": "array", "minItems": 1, "maxItems": limits::MAX_PREDICATE_LEAVES, "items": predicate_at(levels - 1, d), "description": "all, any: the conditions to combine."});
    }
    json!({"type": "object", "properties": props, "required": ["kind"], "additionalProperties": false})
}

fn predicate(d: Detail) -> Value {
    predicate_at(limits::MAX_PREDICATE_DEPTH, d)
}

fn closed(properties: Value, required: &[&str]) -> Value {
    json!({"type": "object", "properties": properties, "required": required, "additionalProperties": false})
}

/// The full `args` schema of an available operation.
pub fn args_schema(op: &str) -> Option<Value> {
    args_schema_with(op, Detail::Full)
}

/// The `args` schema of an available operation at the given detail.
pub fn args_schema_with(op: &str, d: Detail) -> Option<Value> {
    let mut v = args_schema_inner(op, d)?;
    if d == Detail::Compact {
        trim(&mut v, true);
    }
    Some(v)
}

/// Compact form: numeric and length bounds are left to the parser (which
/// enforces them and explains violations), and descriptions keep their first
/// sentence. Enumerations, required fields and closed objects stay.
fn trim(v: &mut Value, top: bool) {
    if let Some(m) = v.as_object_mut() {
        for k in ["minimum", "maximum", "minLength", "maxLength", "minItems", "maxItems"] {
            m.remove(k);
        }
        if !top
            && let Some(Value::String(d)) = m.get_mut("description")
            && let Some(end) = first_sentence_end(d)
        {
            d.truncate(end + 1);
        }
        for (_, child) in m.iter_mut() {
            trim(child, false);
        }
    } else if let Some(a) = v.as_array_mut() {
        for child in a {
            trim(child, false);
        }
    }
}

/// End of the first sentence (its period), not counting "e.g." and "i.e.".
fn first_sentence_end(d: &str) -> Option<usize> {
    let mut from = 0;
    while let Some(k) = d[from..].find(". ") {
        let at = from + k;
        if !(d[..at].ends_with("e.g") || d[..at].ends_with("i.e")) {
            return Some(at);
        }
        from = at + 2;
    }
    None
}

fn args_schema_inner(op: &str, d: Detail) -> Option<Value> {
    Some(match op {
        "navigate" => closed(
            json!({
                "kind": {"type": "string", "enum": ["go", "back", "forward", "reload", "stop"]},
                "url": {"type": "string", "minLength": 1, "maxLength": limits::MAX_URL_BYTES, "description": "go only: absolute http(s) URL on an origin the operator allowed."},
                "until": {"type": "string", "enum": ["domContentLoaded", "load"], "description": "Readiness to wait for. Default domContentLoaded."}
            }),
            &["kind"],
        ),
        "observe" => closed(
            json!({
                "view": {"type": "string", "enum": ["semantic", "structure", "text", "delta", "find"], "description": "semantic: controls and context with refs (`scroll`: a panel holds more that way). structure: plus landmarks, lists, tables, rows, depth. text: visible text. delta: changes since `since`. Omit with `cursor` or `find`; a `scope` still needs one."},
                "find": {"type": "string", "minLength": 1, "maxLength": limits::MAX_NAME_BYTES, "description": "Text to find (any page size; case, spacing ignored): each place as its row or item, with refs. None drawn yet: `scrollable` panels, with a `scrollTo` act to send."},
                "maxBytes": {"type": "integer", "minimum": limits::MIN_OBSERVE_BYTES, "maximum": limits::MAX_OBSERVE_BYTES, "description": "Output budget in UTF-8 bytes. Default 8192."},
                "maxNodes": {"type": "integer", "minimum": 1, "maximum": limits::MAX_OBSERVE_NODES, "description": "Record views: records per answer. Default 100."},
                "interactive": {"type": "boolean", "description": "semantic, structure: false also lists static text. Default true."},
                "scope": selector(d),
                "depth": {"type": "integer", "minimum": 0, "maximum": 64, "description": "structure only: deepest nesting level included."},
                "since": {"type": "string", "pattern": "^r[0-9]{1,20}$", "description": "delta only: the revision to compare with (from an earlier answer)."},
                "cursor": {"type": "string", "pattern": "^r[0-9]{1,20}[+][0-9]{1,9}$", "description": "Next page of a stored view, from the previous answer's `cursor`. Do not repeat the view's filters."}
            }),
            &[],
        ),
        "act" => closed(
            json!({
                "kind": {"type": "string", "enum": ["click", "doubleClick", "hover", "focus", "tap", "fill", "type", "clear", "check", "select", "key", "pointer", "scroll", "drag"]},
                "target": selector(d),
                "text": {"type": "string", "maxLength": limits::MAX_FILL_BYTES, "description": "fill: replaces the value. type: appended key by key."},
                "button": {"type": "string", "enum": ["left", "right", "middle"], "description": "click only. Default left."},
                "modifiers": {"type": "array", "maxItems": 4, "items": {"type": "string", "enum": ["Alt", "Control", "Meta", "Shift"]}, "description": "click, doubleClick: keys held."},
                "checked": {"type": "boolean", "description": "check: the wanted state. Default true. Nothing is sent if it already is."},
                "values": {"type": "array", "minItems": 1, "maxItems": limits::MAX_SELECT_VALUES, "items": {"type": "string"}, "description": "select: option values or exact labels."},
                "key": {"type": "string", "maxLength": limits::MAX_KEY_BYTES, "description": "key: a key or chord, e.g. Enter, Escape, ArrowDown, Shift+Tab, Control+A. Goes to the target (focused first) or to the focused element."},
                "steps": {"type": "array", "minItems": 1, "maxItems": limits::MAX_POINTER_STEPS, "items": closed(json!({
                    "kind": {"type": "string", "enum": ["down", "move", "up"]},
                    "x": {"type": "number", "minimum": 0, "maximum": 1, "description": "Fraction of the target's width. Default 0.5."},
                    "y": {"type": "number", "minimum": 0, "maximum": 1, "description": "Fraction of the target's height. Default 0.5."},
                    "button": {"type": "string", "enum": ["left", "right", "middle"]}
                }), &["kind"]), "description": "pointer: a press-move-release sequence within the target's box."},
                "dx": {"type": "integer", "minimum": -limits::MAX_SCROLL_DELTA, "maximum": limits::MAX_SCROLL_DELTA, "description": "scroll: pixels right."},
                "dy": {"type": "integer", "minimum": -limits::MAX_SCROLL_DELTA, "maximum": limits::MAX_SCROLL_DELTA, "description": "scroll: pixels down."},
                "to": if d == Detail::Compact { json!({"type": "object", "description": "drag: drop target. scroll: scroll until this target exists; without target, the page then its scrolling panels."}) } else { selector(d) },
                "expect": predicate(d),
                "return": {"type": "string", "enum": ["summary", "delta", "none"], "description": "summary (default): URL, document and whether the page changed. delta: changes since the newest view of this page (or `since`)."},
                "since": {"type": "string", "pattern": "^r[0-9]{1,20}$", "description": "With return delta: the base revision."}
            }),
            &["kind"],
        ),
        "wait" => closed(
            json!({
                "until": predicate(d),
                "stableMs": {"type": "integer", "minimum": 1, "maximum": limits::MAX_STABLE.as_millis() as u64, "description": "The condition must hold this long without interruption."}
            }),
            &["until"],
        ),
        "extract" => closed(
            json!({
                "rows": selector(d),
                "fields": {"type": "array", "minItems": 1, "maxItems": limits::MAX_EXTRACT_FIELDS, "items": closed(json!({
                    "key": {"type": "string", "pattern": "^[A-Za-z0-9_]{1,64}$"},
                    "column": {"type": "string", "minLength": 1, "maxLength": limits::MAX_NAME_BYTES, "description": "Table rows: the cell under the header with this name (letter case ignored). An unknown name is reported in `unmatched` with the table's headers. A cell holding only a checkbox, radio or switch reads as its checked state."},
                    "selector": selector_at(true, d),
                    "nth": {"type": "integer", "minimum": 0, "maximum": limits::MAX_FIELD_NTH, "description": "Take the n-th selector match (0-based) instead of reporting ambiguous."},
                    "read": {"type": "string", "enum": ["text", "href", "checked", "selected", "accessibleName"], "description": "Default text."},
                    "type": {"type": "string", "enum": ["string", "url", "integer", "boolean"], "description": "Strict conversion; failures are null with a reason. Default from read."},
                    "required": {"type": "boolean", "description": "A row missing it is listed as invalid."}
                }), &["key"]), "description": "Read relative to each row (the row itself without selector)."},
                "limit": {"type": "integer", "minimum": 1, "maximum": limits::MAX_EXTRACT_ROWS, "description": "Rows per answer. Default 50."},
                "cursor": {"type": "string", "pattern": "^x[0-9]{1,20}[+][0-9]{1,9}$", "description": "Next page of a stored extraction. Give it alone, without rows and fields."}
            }),
            &[],
        ),
        "events" => closed(
            json!({
                "after": {"type": "integer", "minimum": 0, "description": "Return events after this sequence number: 0, or the previous answer's `next`."},
                "types": {"type": "array", "maxItems": 8, "items": {"type": "string", "enum": crate::protocol::request::EVENT_TYPES}, "description": "Only these event types."},
                "limit": {"type": "integer", "minimum": 1, "maximum": limits::MAX_EVENTS_LIMIT, "description": "Default 50."},
                "waitMs": {"type": "integer", "minimum": 0, "maximum": limits::MAX_EVENTS_WAIT.as_millis() as u64, "description": "Wait up to this long for a first event. The default timeout is this plus 2000 ms."}
            }),
            &["after"],
        ),
        "batch" => closed(
            json!({
                "steps": {
                    "type": "array", "minItems": 1, "maxItems": limits::MAX_BATCH_STEPS,
                    "items": closed(json!({
                        "op": {"type": "string", "enum": ["navigate", "observe", "act", "wait", "extract"]},
                        "args": {"type": "object", "description": "Arguments of that operation, exactly as for the single operation. Steps take no `id`: it goes on the batch."},
                        // Compact (MCP) lists spell the condition out once, in `wait`
                        // and `act.expect`; a batch step points to that form instead of
                        // repeating it (S4c budget work, D10). The parser checks it fully.
                        "when": if d == Detail::Compact {
                            json!({"type": "object", "description": "Run the step only if this condition holds, in the form of wait's `until`; otherwise skip it."})
                        } else {
                            predicate(d)
                        },
                        "timeoutMs": {"type": "integer", "minimum": 1, "maximum": limits::MAX_JOB_TIMEOUT.as_millis() as u64}
                    }), &["op", "args"])
                },
                "return": {"type": "string", "enum": ["last", "summary", "all"], "description": "last (default): the final step's data. all: every step's data. summary: status only."}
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
        "tab" => closed(
            json!({
                "kind": {"type": "string", "enum": ["list", "new", "focus", "close"], "description": "focus, close: the request's tab."},
                "url": {"type": "string", "maxLength": limits::MAX_URL_BYTES, "description": "new: URL to load."},
                "until": {"type": "string", "enum": ["domContentLoaded", "load"]},
                "focus": {"type": "boolean", "description": "new: bring to front (default)."},
                "newWindow": {"type": "boolean"}
            }),
            &["kind"],
        ),
        "dialog" => closed(
            json!({
                "kind": {"type": "string", "enum": ["info", "accept", "dismiss"]},
                "dialog": {"type": "string", "description": "accept, dismiss: its handle (g1...)."},
                "text": {"type": "string", "maxLength": crate::protocol::request::MAX_PROMPT_BYTES, "description": "Prompt answer."}
            }),
            &["kind"],
        ),
        "file" => closed(
            json!({
                "kind": {"type": "string", "enum": ["upload", "downloads", "cancel", "collect", "printPdf"], "description": "upload: put granted files into a file input. downloads: list downloads and printed PDFs with state, size and SHA-256. cancel: stop a download. collect: copy a finished one into the operator's folder (never replaces a file). printPdf: print this tab to a PDF."},
                "target": if d == Detail::Compact {
                    json!({"type": "object", "description": "upload: the file input, or the button that opens a file chooser, in act's target form."})
                } else {
                    selector(d)
                },
                "files": {"type": "array", "minItems": 1, "maxItems": limits::MAX_UPLOAD_FILES, "items": {"type": "string", "pattern": "^[a-z0-9][a-z0-9_.-]{0,63}$"}, "description": "upload: grant names, as describe lists them."},
                "handle": {"type": "string", "pattern": "^[dp][0-9]{1,20}$", "description": "cancel, collect: a download (d1) or printed PDF (p1)."},
                "name": {"type": "string", "minLength": 1, "maxLength": 200, "description": "collect: file name to use. Default: the download's own name, made safe."},
                "pages": {"type": "string", "pattern": "^[0-9,-]{1,64}$", "description": "printPdf: pages such as 1-3,5. Default all."},
                "paper": {"type": "string", "enum": ["letter", "a4"]},
                "landscape": {"type": "boolean"},
                "background": {"type": "boolean", "description": "printPdf: print backgrounds. Default true."}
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
        "navigate" => vec![json!({"kind": "go", "url": "http://127.0.0.1:8400/form"}), json!({"kind": "back"})],
        "observe" => vec![
            json!({"view": "semantic", "maxNodes": 50}),
            json!({"view": "structure", "scope": {"role": "table", "name": "Orders"}}),
            json!({"view": "delta", "since": "r3"}),
            json!({"cursor": "r3+50"}),
            json!({"view": "text", "maxBytes": 1024}),
            json!({"find": "Order #4097"}),
        ],
        "act" => vec![
            json!({"kind": "fill", "target": {"label": "City"}, "text": "Leeds"}),
            json!({"kind": "click", "target": {"role": "button", "name": "Save"}, "expect": {"kind": "visible", "target": {"role": "heading", "name": "Saved"}}}),
            json!({"kind": "click", "target": {"role": "button", "name": "Delete", "within": {"role": "row", "hasText": "Order 17"}}, "return": "delta"}),
            json!({"kind": "check", "target": {"label": "Subscribe"}}),
            json!({"kind": "select", "target": {"label": "Country"}, "values": ["Portugal"]}),
            json!({"kind": "key", "key": "Enter"}),
            json!({"kind": "scroll", "target": {"role": "list", "name": "Results"}, "to": {"role": "link", "name": "Item 250"}}),
            json!({"kind": "drag", "target": {"text": "Card A"}, "to": {"role": "region", "name": "Done"}}),
        ],
        "wait" => vec![
            json!({"until": {"kind": "visible", "target": {"role": "heading", "name": "Saved"}}}),
            json!({"until": {"kind": "all", "of": [{"kind": "urlMatches", "pathPrefix": "/done"}, {"kind": "documentReady"}]}, "stableMs": 200}),
        ],
        "extract" => vec![json!({
            "rows": {"role": "row", "within": {"role": "table", "name": "Orders"}},
            "fields": [
                {"key": "order", "column": "Order"},
                {"key": "link", "selector": {"role": "link"}, "read": "href"},
                {"key": "qty", "column": "Qty", "read": "text", "type": "integer", "required": true}
            ],
            "limit": 20
        })],
        "events" => vec![json!({"after": 0}), json!({"after": 41, "types": ["navigation", "changed"], "waitMs": 5000})],
        "batch" => vec![
            json!({"return": "last", "steps": [
                {"op": "navigate", "args": {"kind": "go", "url": "http://127.0.0.1:8400/form"}},
                {"op": "act", "args": {"kind": "fill", "target": {"label": "City"}, "text": "Leeds"}},
                {"op": "act", "args": {"kind": "click", "target": {"role": "button", "name": "Save"}, "expect": {"kind": "visible", "target": {"role": "heading", "name": "Saved"}}}},
                {"op": "observe", "args": {"view": "text", "maxBytes": 1024}}
            ]}),
            json!({"return": "all", "steps": [
                {"op": "act", "args": {"kind": "click", "target": {"role": "button", "name": "Accept cookies"}}, "when": {"kind": "visible", "target": {"role": "button", "name": "Accept cookies"}}},
                {"op": "act", "args": {"kind": "click", "target": {"role": "button", "name": "Add to cart"}, "expect": {"kind": "textEquals", "target": {"role": "status"}, "text": "Added"}}, "when": {"kind": "enabled", "target": {"role": "button", "name": "Add to cart"}}},
                {"op": "extract", "args": {"rows": {"role": "listitem", "within": {"role": "list", "name": "Cart"}}, "fields": [{"key": "item"}]}}
            ]}),
        ],
        "session" => vec![json!({"kind": "info"})],
        "request" => vec![json!({"kind": "status", "requestId": "save.1"}), json!({"kind": "recent", "limit": 5})],
        "describe" => vec![json!({}), json!({"op": "act"})],
        "tab" => vec![json!({"kind": "list"}), json!({"kind": "new", "url": "http://127.0.0.1:8400/form"}), json!({"kind": "focus"})],
        "file" => vec![
            json!({"kind": "upload", "target": {"label": "Attachment"}, "files": ["invoice"]}),
            json!({"kind": "downloads"}),
            json!({"kind": "collect", "handle": "d1"}),
            json!({"kind": "printPdf", "pages": "1-2", "paper": "a4"}),
        ],
        "dialog" => vec![
            json!({"kind": "info"}),
            json!({"kind": "accept", "dialog": "g1"}),
            json!({"kind": "accept", "dialog": "g2", "text": "Blue"}),
        ],
        _ => Vec::new(),
    }
}

/// Default timeout of an operation, in milliseconds, for documentation.
pub fn default_timeout_ms(op: &str) -> u64 {
    let d = match op {
        "navigate" => limits::DEFAULT_NAVIGATE_TIMEOUT,
        "batch" => limits::MAX_JOB_TIMEOUT,
        "session" => limits::LAUNCH_BUDGET + limits::CLEANUP_GRACE,
        // Plus `waitMs` (see the events argument description).
        "events" => std::time::Duration::from_secs(2),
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
    // From the same source as each error's own `next` (`ErrorCode::next`).
    let next = ErrorCode::next_values();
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
                    "next": {"enum": next},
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

/// `observe`'s summary where the page view is offered (`--experiment page-view`).
const OBSERVE_SUMMARY_PAGE: &str = "Read the page as text with refs, as records, or find a text.";

/// An operation's one-line summary as this lifetime offers it.
pub fn summary_as(s: &OpSpec, offered: Offered) -> &'static str {
    if offered.page_view && s.name == "observe" { OBSERVE_SUMMARY_PAGE } else { s.summary }
}

/// Describe the page view in `observe`'s argument schema. The record views'
/// guidance is shortened in exchange: the page view replaces most uses of
/// them, and the tool list has a ceiling (docs/s13b.md).
fn offer_page_view(schema: &mut Value) {
    let p = &mut schema["properties"];
    p["view"] = json!({
        "type": "string",
        "enum": ["page", "semantic", "structure", "text", "delta", "find"],
        "description": "page (default): all visible text; [e5 button \"Save\"] has ref e5; [+ ...] says what is left out. semantic: controls as records. structure: plus containers. text: plain. delta: changes since `since`.",
    });
    if let Some(i) = p.get_mut("interactive") {
        i["description"] = json!("semantic, structure: false adds static text.");
    }
    if let Some(n) = p.get_mut("maxNodes") {
        n["description"] = json!("Most records or lines.");
    }
}

/// [`args_schema_with`] as this lifetime offers it.
pub fn args_schema_as(op: &str, d: Detail, offered: Offered) -> Option<Value> {
    let mut v = args_schema_with(op, d)?;
    if offered.page_view && op == "observe" {
        offer_page_view(&mut v);
    }
    Some(v)
}

/// [`catalog`] as this lifetime offers it.
pub fn catalog_as(offered: Offered) -> Vec<Value> {
    let mut out = catalog();
    for (v, s) in out.iter_mut().zip(OPS) {
        v["summary"] = json!(summary_as(s, offered));
    }
    out
}

/// [`focused`] as this lifetime offers it.
pub fn focused_as(op: &str, offered: Offered) -> Option<Value> {
    let mut v = focused(op)?;
    if offered.page_view && op == "observe" {
        v["summary"] = json!(OBSERVE_SUMMARY_PAGE);
        v["args"] = args_schema_as(op, Detail::Full, offered)?;
        v["examples"].as_array_mut()?.insert(0, json!({"view": "page"}));
    }
    Some(v)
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

    /// S13 increment 1: the result schema's `error.next` enum is exactly the
    /// set of values `ErrorCode::next` can return, both ways. It once omitted
    /// `resolve_dialog`, `list_tabs`, `focus_tab` and `list_downloads`, so a
    /// client validating results against the schema rejected correct errors.
    #[test]
    fn next_enum_matches_what_errors_return() {
        let schema = outcome_schema();
        let listed: std::collections::BTreeSet<String> = schema["properties"]["error"]["properties"]["next"]["enum"]
            .as_array()
            .expect("next is an enum")
            .iter()
            .map(|v| v.as_str().expect("string").to_string())
            .collect();
        let returned: std::collections::BTreeSet<String> =
            ErrorCode::ALL.iter().chain([&ErrorCode::Unrecognized]).map(|c| c.next().to_string()).collect();
        assert_eq!(listed, returned, "schema next enum vs ErrorCode::next");
        assert_eq!(schema["properties"]["error"]["properties"]["next"]["enum"].as_array().unwrap().len(), listed.len(), "no duplicates");
    }

    /// Discovery hints must name a live roadmap stage (D15 retired S10 and S11
    /// and split S4 into S4a–S4c), and only unavailable operations carry one.
    /// `record` has none: recordings are deferred beyond v1 (S4a reconciliation).
    #[test]
    fn planned_stages_match_the_roadmap() {
        let roadmap = include_str!("../../docs/roadmap.md");
        for o in OPS {
            if let Some(stage) = o.planned_for {
                assert!(!o.available, "{} is available but still planned for {stage}", o.name);
                assert!(!matches!(stage, "S4" | "S10" | "S11"), "{} names a split or retired stage {stage}", o.name);
                let heading = format!(" {stage} ");
                assert!(
                    roadmap.lines().any(|l| l.starts_with('#') && (l.contains(&heading) || l.contains(&format!("{stage} ·")))),
                    "{} is planned for {stage}, which the roadmap has no heading for",
                    o.name
                );
            }
        }
        assert_eq!(spec("record").unwrap().planned_for, None);
        let unsupported = parse_request(&request("record", &json!({}))).unwrap_err();
        assert_eq!(unsupported.code, ErrorCode::Unsupported, "a reserved name still gets a typed answer");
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

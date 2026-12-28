//! Typed extraction: one value per field for every row a selector matches.
//!
//! The rows and their values are read once, from one page index, and stored as
//! an extraction (`x<n>`); a `cursor` pages through that frozen result, so pages
//! never mix two states of the page. Values come from the browser's
//! accessibility tree (text, accessible name, checked and selected states, and
//! link URLs already resolved against the document base), so extraction makes
//! no per-row page calls except for `css` field selectors.
//!
//! Conversions are strict: an integer is an optional sign and digits, a URL is
//! an absolute http(s) URL, a boolean is a state or the text `true`/`false`.
//! Units, currencies and locale formats are never guessed. A value that cannot be
//! read or converted is `null` with an issue naming the reason; a missing
//! required field marks its row invalid. Rows keep document order and carry the
//! ref of their element (provenance), so an agent can act on a row it read.

use std::collections::VecDeque;

use serde_json::{Value, json};
use tokio::time::Instant;
use url::Url;

use super::index::{ColumnMiss, MAX_TEXT, PageIndex};
use super::locate::{Hit, fresh_index, is_page_too_large};
use super::session::Session;
use super::{BrowserError, Res};
use crate::limits;
use crate::protocol::outcome::ErrorCode;
use crate::protocol::request::{ExtractArgs, Field, FieldRead, FieldType, Selector};

/// The internal reason for a field whose column names no header; reported once
/// per field as `unmatched`, never as a per-row issue.
const UNKNOWN_COLUMN: &str = "unknown_column";

/// Extractions kept per session (for cursors).
const MAX_EXTRACTIONS: usize = 8;
/// Rows read one by one in an extraction on a page too large to read whole
/// (each is one small read; narrow the rows with `hasText` for more).
pub const MAX_PART_ROWS: usize = 50;

/// One stored extraction.
#[derive(Debug, Clone)]
pub struct Extraction {
    pub n: u64,
    pub loader: String,
    /// `ref` then the field keys.
    pub columns: Vec<String>,
    /// One array per row: the row's ref (or null) then the field values.
    pub rows: Vec<Value>,
    /// Per-row issues: `(row, field key, reason)`.
    pub issues: Vec<(usize, String, &'static str)>,
    /// Rows missing a required field.
    pub invalid: Vec<usize>,
    /// Fields whose `column` names no header of the table, for every row:
    /// `(field key, column asked for, the table's header names)`, once per
    /// field rather than one issue per row. Agents ignored a per-row `no_column` and read
    /// the nulls as data (S13 T5); the header list lets them fix the name in
    /// one call.
    pub unmatched: Vec<(String, String, Vec<String>)>,
    /// More rows matched than are kept.
    pub capped: bool,
}

#[derive(Debug, Default)]
pub struct ExtractCache {
    last: u64,
    items: VecDeque<Extraction>,
}

impl ExtractCache {
    fn store(&mut self, mut x: Extraction) -> Extraction {
        self.last += 1;
        x.n = self.last;
        if self.items.len() >= MAX_EXTRACTIONS {
            self.items.pop_front();
        }
        self.items.push_back(x.clone());
        x
    }

    fn get(&self, n: u64) -> Option<&Extraction> {
        self.items.iter().find(|x| x.n == n)
    }
}

impl Session {
    pub async fn extract(&self, a: &ExtractArgs, deadline: Instant) -> Res<Value> {
        self.check_alive()?;
        let (x, offset) = match a.cursor {
            Some((n, offset)) => {
                let loader = self.current_loader().unwrap_or_default();
                let x = self.extracts.lock().expect("extracts poisoned").get(n).cloned();
                match x {
                    Some(x) if x.loader == loader => (x, offset),
                    Some(_) => {
                        return Err(BrowserError::new(
                            ErrorCode::StaleView,
                            format!("Extraction x{n} belongs to a page that has since been replaced. Extract again."),
                        ));
                    }
                    None => {
                        return Err(BrowserError::new(
                            ErrorCode::StaleView,
                            format!("Extraction x{n} is not available (never made in this session, or too old). Extract again."),
                        ));
                    }
                }
            }
            None => (self.extract_fresh(a, deadline).await?, 0),
        };
        if offset > x.rows.len() {
            return Err(BrowserError::new(ErrorCode::InvalidRequest, "The cursor is past the end of its extraction."));
        }
        Ok(page(&x, offset, a.limit, &self.document_handle(&x.loader)))
    }

    async fn extract_fresh(&self, a: &ExtractArgs, deadline: Instant) -> Res<Extraction> {
        let sel = a.rows.as_ref().expect("validated: a fresh extraction has rows");
        // The indexes rows are read from, and each row as (index, hit): one
        // whole-page index normally; on a page too large to read whole, the
        // part the rows are confined to, or one small part per row (pre-S6).
        let (parts, hits, capped) = match fresh_index(self, deadline).await {
            Ok((idx, loader)) => {
                let hits = self.matches(&idx, &loader, sel, deadline).await?;
                let capped = hits.len() > limits::MAX_EXTRACT_MATCHES;
                let hits: Vec<(usize, Hit)> = hits.into_iter().take(limits::MAX_EXTRACT_MATCHES).map(|h| (0, h)).collect();
                (vec![(idx, loader)], hits, capped)
            }
            Err(e) if is_page_too_large(&e) => self.extract_parts(sel, e, deadline).await?,
            Err(e) => return Err(e),
        };
        // A table's header row names the columns; it is not a data row. A row
        // selector such as `{role: "row"}` matches it too, and agents then read
        // "Order" as the first order (S13 T5: 10 of 14 such calls). Header rows
        // are left out unless every row matched is one (the caller asked for
        // the headers themselves).
        let header = |(p, h): &(usize, Hit)| matches!(h, Hit::Node(i) if parts[*p].0.is_header_row(*i));
        let hits = if hits.iter().all(header) { hits } else { hits.into_iter().filter(|h| !header(h)).collect() };
        let loader = parts[0].1.clone();
        let mut columns = vec!["ref".to_string()];
        columns.extend(a.fields.iter().map(|f| f.key.clone()));
        let mut rows = Vec::new();
        let mut issues = Vec::new();
        let mut invalid = Vec::new();
        // Rows whose field named a column their table lacks, per field key,
        // with the first such table's headers. Reported once as `unmatched`
        // only when every row missed it (one table, a wrong name); when only
        // some did (rows from several tables), each keeps a `no_column` issue.
        let mut unknown: Vec<(String, String, Vec<String>, Vec<usize>)> = Vec::new();
        let total_rows = hits.len();
        for (r, (p, hit)) in hits.into_iter().enumerate() {
            let (idx, row_loader) = &parts[p];
            let mut row = Vec::with_capacity(columns.len());
            let row_node = match hit {
                Hit::Node(i) => {
                    let t = self.target_for(idx, row_loader, hit);
                    row.push(json!(t.r#ref));
                    Some(i)
                }
                Hit::Dom(_) => {
                    row.push(Value::Null);
                    None
                }
            };
            let mut bad = false;
            for f in &a.fields {
                let (v, why) = match row_node {
                    None => (Value::Null, Some("not_rendered")),
                    Some(i) => self.field(idx, i, f, deadline).await?,
                };
                match why {
                    Some(UNKNOWN_COLUMN) => match unknown.iter_mut().find(|(k, ..)| k == &f.key) {
                        Some(u) => u.3.push(r),
                        None => {
                            let heads = match (row_node, &f.column) {
                                (Some(i), Some(c)) => match idx.cell_in_column(i, c) {
                                    Err(ColumnMiss::Unknown(h)) => h,
                                    _ => Vec::new(),
                                },
                                _ => Vec::new(),
                            };
                            unknown.push((f.key.clone(), f.column.clone().unwrap_or_default(), heads, vec![r]));
                        }
                    },
                    Some(w) => issues.push((r, f.key.clone(), w)),
                    None => {}
                }
                if v.is_null() && f.required {
                    bad = true;
                }
                row.push(v);
            }
            if bad {
                invalid.push(r);
            }
            rows.push(Value::Array(row));
        }
        let mut unmatched = Vec::new();
        for (key, column, heads, missed) in unknown {
            if missed.len() == total_rows {
                unmatched.push((key, column, heads));
            } else {
                issues.extend(missed.into_iter().map(|r| (r, key.clone(), "no_column")));
            }
        }
        issues.sort_by_key(|(r, ..)| *r);
        let x = Extraction { n: 0, loader, columns, rows, issues, invalid, unmatched, capped };
        Ok(self.extracts.lock().expect("extracts poisoned").store(x))
    }

    /// Rows of an extraction on a page too large to read whole: inside the
    /// part the rows are confined to (`within`, read on its own), or, for rows
    /// that can be counted over the whole document (css, a role and name,
    /// `hasText`, `text`), each matching row read on its own, at most
    /// [`MAX_PART_ROWS`] of them (then `capped`). A column needs its table's
    /// header row, which a row read on its own does not have: such fields come
    /// back `no_column`. Any other rows selector keeps the refusal `refusal`.
    async fn extract_parts(
        &self,
        sel: &Selector,
        refusal: BrowserError,
        deadline: Instant,
    ) -> Res<(Vec<(PageIndex, String)>, Vec<(usize, Hit)>, bool)> {
        if sel.within.is_some() {
            let (idx, loader) = self.index_for(sel, deadline).await?;
            let hits = self.matches(&idx, &loader, sel, deadline).await?;
            let capped = hits.len() > limits::MAX_EXTRACT_MATCHES;
            let hits = hits.into_iter().take(limits::MAX_EXTRACT_MATCHES).map(|h| (0, h)).collect();
            return Ok((vec![(idx, loader)], hits, capped));
        }
        if !self.countable(sel) || sel.is_ref() {
            return Err(refusal);
        }
        let (backends, cut) = self.document_matches(sel, MAX_PART_ROWS + 1, deadline).await?;
        let capped = cut || backends.len() > MAX_PART_ROWS;
        let mut parts = Vec::new();
        let mut hits = Vec::new();
        for b in backends.into_iter().take(MAX_PART_ROWS) {
            let (idx, loader) = match self.subtree_index(b, "ref".into(), deadline).await {
                Ok(v) => v,
                Err(e) if e.code == ErrorCode::NotFound => continue,
                Err(e) => return Err(e),
            };
            let Some(root) = idx.subtree.as_ref().map(|s| s.root) else { continue };
            hits.push((parts.len(), Hit::Node(root)));
            parts.push((idx, loader));
        }
        if parts.is_empty() {
            // Nothing to read: an empty extraction of the current document.
            let loader = self.current_loader().unwrap_or_default();
            parts.push((PageIndex::default(), loader));
        }
        Ok((parts, hits, capped))
    }

    /// Read and convert one field of the row at index node `row`. Returns the
    /// value (or null) and an issue reason when there is one.
    async fn field(&self, idx: &PageIndex, row: usize, f: &Field, deadline: Instant) -> Res<(Value, Option<&'static str>)> {
        // A column narrows the row to one cell first; the selector, if any, then
        // applies inside that cell.
        let base = match &f.column {
            None => row,
            Some(c) => match idx.cell_in_column(row, c) {
                Ok(cell) => cell,
                Err(ColumnMiss::Unknown(_)) => return Ok((Value::Null, Some(UNKNOWN_COLUMN))),
                Err(ColumnMiss::NoTable | ColumnMiss::NoCell) => return Ok((Value::Null, Some("no_column"))),
            },
        };
        let node = match &f.selector {
            None => base,
            Some(sel) => match self.matches_in(idx, sel, Some(base), deadline).await {
                Ok(h) => {
                    let pick = match (f.nth, h.as_slice()) {
                        (_, []) => return Ok((Value::Null, Some("missing"))),
                        (Some(n), hits) => match hits.get(n) {
                            Some(hit) => *hit,
                            None => return Ok((Value::Null, Some("missing"))),
                        },
                        (None, [one]) => *one,
                        (None, _) => return Ok((Value::Null, Some("ambiguous"))),
                    };
                    match pick {
                        Hit::Node(i) => i,
                        Hit::Dom(_) => return Ok((Value::Null, Some("not_rendered"))),
                    }
                }
                Err(e) if e.code == ErrorCode::NotFound => return Ok((Value::Null, Some("missing"))),
                Err(e) if e.code == ErrorCode::Ambiguous => return Ok((Value::Null, Some("ambiguous"))),
                Err(e) => return Err(e),
            },
        };
        let n = &idx.nodes[node];
        // A column cell with no text but one checkbox, radio or switch reads
        // as that control's state (`true`/`false`, or `"true"`/`"false"` as a
        // string; `mixed` for a mixed box), as `read: "checked"` on it would:
        // its text is always empty, whatever its state. The text view marks
        // the same cells `[x]`/`[ ]`.
        // Only for boolean and string fields: an integer or URL of a toggle
        // has no meaning, and those keep the text path's `not_integer` or
        // `not_url` (the empty cell text) rather than a state as a string.
        if f.read == FieldRead::Text
            && matches!(f.ty, FieldType::Boolean | FieldType::String)
            && f.column.is_some()
            && f.selector.is_none()
            && let Some(t) = idx.lone_toggle(node)
        {
            return Ok(match idx.nodes[t].prop("checked").and_then(tristate) {
                Some(b) => convert(Raw::Bool(b), f.ty),
                None => (Value::Null, Some("mixed")),
            });
        }
        let raw = match f.read {
            FieldRead::Text => Raw::Text(n.text.clone(), n.text.len() >= MAX_TEXT),
            FieldRead::AccessibleName => Raw::Text(n.name.clone(), false),
            FieldRead::Href => match n.prop("url").and_then(Value::as_str) {
                Some(u) => return Ok(link_target(u, f.ty)),
                None => return Ok((Value::Null, Some("no_link"))),
            },
            FieldRead::Checked => match n.prop("checked") {
                Some(v) => match tristate(v) {
                    Some(b) => Raw::Bool(b),
                    None => return Ok((Value::Null, Some("mixed"))),
                },
                None => return Ok((Value::Null, Some("not_checkable"))),
            },
            FieldRead::Selected => match n.prop("selected") {
                Some(v) => Raw::Bool(tristate(v).unwrap_or(false)),
                None => Raw::Bool(false),
            },
        };
        Ok(convert(raw, f.ty))
    }
}

enum Raw {
    /// Text and whether it was cut at the text limit.
    Text(String, bool),
    Bool(bool),
}

fn tristate(v: &Value) -> Option<bool> {
    match v {
        Value::Bool(b) => Some(*b),
        Value::String(s) if s == "true" => Some(true),
        Value::String(s) if s == "false" => Some(false),
        _ => None,
    }
}

/// An extracted link target, under the same output rule as every address
/// Schlub reports (S5, docs/s5.md#output-policy): origin and path, with a
/// query or fragment withheld as `?…` or `#…` and never credentials. Links
/// carry tokens and personal data in exactly those parts. To follow a link
/// whose target was withheld, act on it through its row's ref (`within`).
/// `type` does not change this: a string is the same withheld address, and
/// an integer or boolean of a link is never one.
fn link_target(u: &str, ty: FieldType) -> (Value, Option<&'static str>) {
    match Url::parse(u.trim()) {
        Ok(p) if matches!(p.scheme(), "http" | "https") => match ty {
            FieldType::Url | FieldType::String => (json!(crate::policy::redact_url(p.as_str())), None),
            FieldType::Integer => (Value::Null, Some("not_integer")),
            FieldType::Boolean => (Value::Null, Some("not_boolean")),
        },
        Ok(_) => (Value::Null, Some("not_web_link")),
        Err(_) => (Value::Null, Some("not_url")),
    }
}

/// Strict typed conversion. Never guesses.
fn convert(raw: Raw, ty: FieldType) -> (Value, Option<&'static str>) {
    match (raw, ty) {
        (Raw::Bool(b), FieldType::Boolean) => (json!(b), None),
        (Raw::Bool(b), _) => (json!(b.to_string()), None),
        (Raw::Text(t, cut), FieldType::String) => (json!(t), cut.then_some("truncated")),
        (Raw::Text(t, _), FieldType::Integer) => {
            let s = t.trim();
            let digits = s.strip_prefix(['+', '-']).unwrap_or(s);
            if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
                return (Value::Null, Some("not_integer"));
            }
            match s.parse::<i64>() {
                Ok(n) => (json!(n), None),
                Err(_) => (Value::Null, Some("out_of_range")),
            }
        }
        (Raw::Text(t, _), FieldType::Boolean) => match t.trim() {
            "true" => (json!(true), None),
            "false" => (json!(false), None),
            _ => (Value::Null, Some("not_boolean")),
        },
        (Raw::Text(t, _), FieldType::Url) => match Url::parse(t.trim()) {
            Ok(mut u) if matches!(u.scheme(), "http" | "https") => {
                // Credentials in a link are never passed on.
                let _ = u.set_username("");
                let _ = u.set_password(None);
                (json!(u.as_str()), None)
            }
            Ok(_) => (Value::Null, Some("not_web_link")),
            Err(_) => (Value::Null, Some("not_url")),
        },
    }
}

/// One page of an extraction, bounded by `limit` rows and the observation byte
/// cap. Issues and invalid rows are reported for the rows in this page.
fn page(x: &Extraction, offset: usize, limit: usize, document: &str) -> Value {
    let mut rows = Vec::new();
    let mut used = 0usize;
    let mut next = None;
    for (k, row) in x.rows.iter().enumerate().skip(offset) {
        let size = serde_json::to_string(row).map_or(usize::MAX, |s| s.len() + 1);
        if rows.len() >= limit || (!rows.is_empty() && used + size > limits::MAX_OBSERVE_BYTES) {
            next = Some(k);
            break;
        }
        used += size;
        rows.push(row.clone());
    }
    let end = offset + rows.len();
    let in_page = |r: usize| r >= offset && r < end;
    let issues: Vec<Value> =
        x.issues.iter().filter(|(r, ..)| in_page(*r)).map(|(r, f, why)| json!({"row": r, "field": f, "reason": why})).collect();
    let invalid: Vec<usize> = x.invalid.iter().copied().filter(|r| in_page(*r)).collect();
    let mut out = json!({
        "source": "untrusted_page",
        "document": document,
        "extraction": format!("x{}", x.n),
        "columns": x.columns,
        "rows": rows,
        "offset": offset,
        "total": x.rows.len(),
    });
    if !issues.is_empty() {
        out["issues"] = json!(issues);
    }
    if !invalid.is_empty() {
        out["invalid"] = json!(invalid);
    }
    if !x.unmatched.is_empty() {
        // Every page of the extraction carries it: no row had the column.
        out["unmatched"] =
            x.unmatched.iter().map(|(field, column, headers)| json!({"field": field, "column": column, "headers": headers})).collect();
    }
    if let Some(n) = next {
        out["cursor"] = json!(format!("x{}+{n}", x.n));
    }
    if x.capped {
        // More rows matched than one extraction keeps: narrow the row selector.
        out["complete"] = json!(false);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn conversions_are_strict() {
        let t = |s: &str| Raw::Text(s.to_string(), false);
        assert_eq!(convert(t(" 42 "), FieldType::Integer), (json!(42), None));
        assert_eq!(convert(t("-7"), FieldType::Integer), (json!(-7), None));
        assert_eq!(convert(t("1,234"), FieldType::Integer).1, Some("not_integer"));
        assert_eq!(convert(t("$12"), FieldType::Integer).1, Some("not_integer"));
        assert_eq!(convert(t("99999999999999999999"), FieldType::Integer).1, Some("out_of_range"));
        assert_eq!(convert(t("true"), FieldType::Boolean), (json!(true), None));
        assert_eq!(convert(t("yes"), FieldType::Boolean).1, Some("not_boolean"));
        assert_eq!(convert(t("https://u:p@a.test/x?q=1"), FieldType::Url), (json!("https://a.test/x?q=1"), None));
        assert_eq!(convert(t("javascript:void 0"), FieldType::Url).1, Some("not_web_link"));
        assert_eq!(convert(t("/relative"), FieldType::Url).1, Some("not_url"));
        assert_eq!(convert(Raw::Bool(true), FieldType::Boolean), (json!(true), None));
        assert_eq!(convert(Raw::Text("x".into(), true), FieldType::String).1, Some("truncated"));
    }

    #[test]
    fn link_targets_withhold_queries_fragments_and_credentials() {
        let u = "https://u:p@a.test/orders/7?token=SECRET#frag";
        assert_eq!(link_target(u, FieldType::Url), (json!("https://a.test/orders/7?…#…"), None));
        assert_eq!(link_target(u, FieldType::String), (json!("https://a.test/orders/7?…#…"), None));
        assert_eq!(link_target("https://a.test/plain", FieldType::Url), (json!("https://a.test/plain"), None));
        assert_eq!(link_target(u, FieldType::Integer).1, Some("not_integer"));
        assert_eq!(link_target("javascript:alert(1)", FieldType::String).1, Some("not_web_link"));
        assert_eq!(link_target("mailto:a@b.test?subject=x", FieldType::Url).1, Some("not_web_link"));
        assert_eq!(link_target("not a url", FieldType::String).1, Some("not_url"));
    }

    #[test]
    fn pages_are_bounded_and_report_their_issues() {
        let x = Extraction {
            n: 3,
            loader: "L".into(),
            columns: vec!["ref".into(), "a".into()],
            rows: (0..5).map(|i| json!([format!("e{i}"), i])).collect(),
            issues: vec![(1, "a".into(), "missing"), (4, "a".into(), "missing")],
            invalid: vec![4],
            unmatched: vec![("q".into(), "Quantity".into(), vec!["Order".into(), "Qty".into()])],
            capped: false,
        };
        let p = page(&x, 0, 2, "d1");
        assert_eq!(p["unmatched"], json!([{"field": "q", "column": "Quantity", "headers": ["Order", "Qty"]}]));
        assert_eq!(p["rows"].as_array().unwrap().len(), 2);
        assert_eq!(p["cursor"], "x3+2");
        assert_eq!(p["issues"].as_array().unwrap().len(), 1);
        assert!(p.get("invalid").is_none());
        let p = page(&x, 4, 2, "d1");
        assert_eq!(p["invalid"], json!([4]));
        assert!(p.get("cursor").is_none());
        assert_eq!(p["total"], 5);
        assert!(p.get("unmatched").is_some(), "every page of the extraction carries it");
    }
}

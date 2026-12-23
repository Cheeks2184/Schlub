//! Session-local element refs (`e1`, `e2`, ...).
//!
//! A ref is a short alias for one DOM node *incarnation* in one document, plus a
//! fingerprint of its role, accessible name and identity context (a digest of
//! the text of its nearest ancestor that adds text, see `index::PageIndex::context`). Rules (docs/architecture.md,
//! "Identity and targeting"):
//!
//! * aliases are monotonic and never reused, so an old ref can never silently
//!   point at a new element. The counter is process-wide: a persistent client
//!   that closes and reopens its session gets a fresh table, but never a number
//!   it was already given, so a ref kept from the earlier browser reads as stale;
//! * the same node observed again with the same fingerprint keeps its ref;
//! * a ref from a previous document, a detached node, or a node whose role, name
//!   or context changed is stale. The context rule is what protects recycled rows:
//!   a virtual list that reuses a row's DOM node for other data keeps the node and
//!   the button's name ("Delete") but changes the row's text, so the old ref
//!   retires instead of silently pointing at another record. Possession of a ref
//!   grants nothing.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};

/// Last ref number issued in this process (shared by every table).
static LAST_REF: AtomicU64 = AtomicU64::new(0);

/// Upper bound on live aliases; the oldest document's refs are dropped first.
const MAX_LIVE_REFS: usize = 4096;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RefEntry {
    pub backend: i64,
    pub loader: String,
    pub role: String,
    pub name: String,
    /// Identity context digest (0 = none).
    pub ctx: u64,
}

#[derive(Debug, Default)]
pub struct RefTable {
    by_ref: HashMap<u64, RefEntry>,
    by_node: HashMap<(String, i64), u64>,
}

/// Result of looking up a ref string.
#[derive(Debug, PartialEq, Eq)]
pub enum Lookup<'a> {
    Live(&'a RefEntry),
    /// Issued earlier but retired.
    Retired,
    /// Never issued in this session.
    Unknown,
}

impl RefTable {
    /// Alias for a node, reusing an existing ref when the node and fingerprint match.
    pub fn alias(&mut self, loader: &str, backend: i64, role: &str, name: &str, ctx: u64) -> String {
        let key = (loader.to_string(), backend);
        if let Some(&n) = self.by_node.get(&key) {
            if let Some(e) = self.by_ref.get(&n)
                && e.role == role
                && e.name == name
                && e.ctx == ctx
            {
                return format!("e{n}");
            }
            // Same node, different semantics: retire the old alias.
            self.by_ref.remove(&n);
        }
        if self.by_ref.len() >= MAX_LIVE_REFS
            && let Some(&oldest) = self.by_ref.keys().min()
            && let Some(e) = self.by_ref.remove(&oldest)
        {
            self.by_node.remove(&(e.loader, e.backend));
        }
        let n = LAST_REF.fetch_add(1, Ordering::Relaxed) + 1;
        self.by_ref.insert(n, RefEntry { backend, loader: loader.to_string(), role: role.to_string(), name: name.to_string(), ctx });
        self.by_node.insert(key, n);
        format!("e{n}")
    }

    pub fn lookup(&self, r: &str) -> Lookup<'_> {
        let Some(n) = r.strip_prefix('e').and_then(|d| d.parse::<u64>().ok()) else {
            return Lookup::Unknown;
        };
        match self.by_ref.get(&n) {
            Some(e) => Lookup::Live(e),
            None if n >= 1 && n <= LAST_REF.load(Ordering::Relaxed) => Lookup::Retired,
            None => Lookup::Unknown,
        }
    }

    /// Retire one ref (its node was found detached or changed).
    pub fn retire(&mut self, r: &str) {
        if let Some(n) = r.strip_prefix('e').and_then(|d| d.parse::<u64>().ok())
            && let Some(e) = self.by_ref.remove(&n)
        {
            self.by_node.remove(&(e.loader, e.backend));
        }
    }

    /// Retire every ref that does not belong to `current` document.
    pub fn retire_other_documents(&mut self, current: &str) {
        self.by_ref.retain(|_, e| e.loader == current);
        self.by_node.retain(|(l, _), _| l == current);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_node_same_fingerprint_keeps_ref() {
        let mut t = RefTable::default();
        let a = t.alias("L1", 10, "button", "Save", 0);
        assert_eq!(t.alias("L1", 10, "button", "Save", 0), a);
        assert_ne!(t.alias("L1", 11, "button", "Save", 0), a);
    }

    #[test]
    fn changed_semantics_issue_a_new_ref_and_retire_the_old() {
        let mut t = RefTable::default();
        let a = t.alias("L1", 10, "button", "Save", 0);
        let b = t.alias("L1", 10, "button", "Saving", 0);
        assert_ne!(a, b);
        assert_eq!(t.lookup(&a), Lookup::Retired);
        assert!(matches!(t.lookup(&b), Lookup::Live(_)));
    }

    #[test]
    fn document_change_retires_and_never_reuses() {
        let mut t = RefTable::default();
        let a = t.alias("L1", 10, "button", "Save", 0);
        t.retire_other_documents("L2");
        assert_eq!(t.lookup(&a), Lookup::Retired);
        let b = t.alias("L2", 10, "button", "Save", 0);
        assert_ne!(a, b);
        assert_eq!(t.lookup("e99999999999"), Lookup::Unknown);
        assert_eq!(t.lookup("bogus"), Lookup::Unknown);
    }

    #[test]
    fn a_new_table_never_reissues_an_earlier_number() {
        // A persistent client that closes and reopens its session gets a new table.
        let mut first = RefTable::default();
        let old = first.alias("L1", 10, "button", "Delete", 0);
        let mut second = RefTable::default();
        let new = second.alias("L9", 10, "button", "Delete", 0);
        assert_ne!(old, new);
        assert_eq!(second.lookup(&old), Lookup::Retired);
    }

    #[test]
    fn live_refs_are_bounded() {
        let mut t = RefTable::default();
        let first = t.alias("L", -1, "button", "x", 0);
        for i in 0..(MAX_LIVE_REFS as i64 + 10) {
            t.alias("L", i, "button", "x", 0);
        }
        assert!(t.by_ref.len() <= MAX_LIVE_REFS);
        assert_eq!(t.lookup(&first), Lookup::Retired);
    }
}

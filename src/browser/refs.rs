//! Session-local element refs (`e1`, `e2`, ...).
//!
//! A ref is a short alias for one DOM node *incarnation* in one document, plus a
//! fingerprint of its role and accessible name. Rules (docs/architecture.md,
//! "Identity and targeting"):
//!
//! * aliases are monotonic and never reused, so an old ref can never silently
//!   point at a new element;
//! * the same node observed again with the same fingerprint keeps its ref;
//! * a ref from a previous document, a detached node, or a node whose role or name
//!   changed is stale. Possession of a ref grants nothing.

use std::collections::HashMap;

/// Upper bound on live aliases; the oldest document's refs are dropped first.
const MAX_LIVE_REFS: usize = 4096;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RefEntry {
    pub backend: i64,
    pub loader: String,
    pub role: String,
    pub name: String,
}

#[derive(Debug, Default)]
pub struct RefTable {
    next: u64,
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
    pub fn alias(&mut self, loader: &str, backend: i64, role: &str, name: &str) -> String {
        let key = (loader.to_string(), backend);
        if let Some(&n) = self.by_node.get(&key) {
            if let Some(e) = self.by_ref.get(&n)
                && e.role == role
                && e.name == name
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
        self.next += 1;
        let n = self.next;
        self.by_ref.insert(n, RefEntry { backend, loader: loader.to_string(), role: role.to_string(), name: name.to_string() });
        self.by_node.insert(key, n);
        format!("e{n}")
    }

    pub fn lookup(&self, r: &str) -> Lookup<'_> {
        let Some(n) = r.strip_prefix('e').and_then(|d| d.parse::<u64>().ok()) else {
            return Lookup::Unknown;
        };
        match self.by_ref.get(&n) {
            Some(e) => Lookup::Live(e),
            None if n >= 1 && n <= self.next => Lookup::Retired,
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
        let a = t.alias("L1", 10, "button", "Save");
        assert_eq!(t.alias("L1", 10, "button", "Save"), a);
        assert_ne!(t.alias("L1", 11, "button", "Save"), a);
    }

    #[test]
    fn changed_semantics_issue_a_new_ref_and_retire_the_old() {
        let mut t = RefTable::default();
        let a = t.alias("L1", 10, "button", "Save");
        let b = t.alias("L1", 10, "button", "Saving");
        assert_ne!(a, b);
        assert_eq!(t.lookup(&a), Lookup::Retired);
        assert!(matches!(t.lookup(&b), Lookup::Live(_)));
    }

    #[test]
    fn document_change_retires_and_never_reuses() {
        let mut t = RefTable::default();
        let a = t.alias("L1", 10, "button", "Save");
        t.retire_other_documents("L2");
        assert_eq!(t.lookup(&a), Lookup::Retired);
        let b = t.alias("L2", 10, "button", "Save");
        assert_ne!(a, b);
        assert_eq!(t.lookup("e999"), Lookup::Unknown);
        assert_eq!(t.lookup("bogus"), Lookup::Unknown);
    }

    #[test]
    fn live_refs_are_bounded() {
        let mut t = RefTable::default();
        for i in 0..(MAX_LIVE_REFS as i64 + 10) {
            t.alias("L", i, "button", "x");
        }
        assert!(t.by_ref.len() <= MAX_LIVE_REFS);
        assert_eq!(t.lookup("e1"), Lookup::Retired);
    }
}

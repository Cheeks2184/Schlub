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
//! * a node has at most one live ref per reading context: the whole page, or
//!   each part read on its own (`RefEntry::root`). A part's identity context
//!   differs from the whole page's, so the two cannot share one ref, and
//!   issuing one must not retire the other: before the pre-S6 run 3 fix, a
//!   `find` (which reads parts) retired the list ref an agent had just read
//!   in a whole-page view, and its scroll on that ref answered `stale_ref`;
//! * a ref from a previous document, a detached node, or a node whose role, name
//!   or context changed is stale. The context rule is what protects recycled rows:
//!   a virtual list that reuses a row's DOM node for other data keeps the node and
//!   the button's name ("Delete") but changes the row's text, so the old ref
//!   retires instead of silently pointing at another record. Possession of a ref
//!   grants nothing.

use std::collections::{BTreeSet, HashMap};
use std::sync::atomic::{AtomicU64, Ordering};

/// Last ref number issued in this process (shared by every table).
static LAST_REF: AtomicU64 = AtomicU64::new(0);

/// Upper bound on live aliases; the oldest document's refs are dropped first.
const MAX_LIVE_REFS: usize = 4096;

/// Upper bound on remembered "known gone" retirements (oldest forgotten first).
/// A forgotten reason degrades to "retired, reason unknown", which conditions
/// report as undecided: losing the memory costs certainty, never correctness.
const MAX_GONE_REFS: usize = 4096;

/// [`RefEntry::ctx`] of a part of the page whose surroundings the browser has
/// not laid out (`content-visibility: auto`, page view). The headings that
/// would place it appear one by one as the page is scrolled, which says nothing
/// about the part itself: it is known by its node alone, and its handle is
/// offered for scrolling there.
pub const ANY_PLACE: u64 = u64::MAX;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RefEntry {
    pub backend: i64,
    pub loader: String,
    pub role: String,
    pub name: String,
    /// Identity context digest (0 = none).
    pub ctx: u64,
    /// Issued from a partial read of a page too large to read whole: the DOM
    /// node whose subtree was read. Resolving the ref reads that subtree again,
    /// so its identity is checked the same way it was computed (S4a scale).
    pub root: Option<i64>,
    /// Digest of what a line of the page view says of the element beside its
    /// role and name (`told.rs`), for one it tells by that: a clickable box has neither
    /// a role nor a name that would change when a page reuses it for another
    /// record. The accessibility text would not do: it leaves out what a page
    /// hides from it, and the index keeps only its beginning. `None` when no
    /// such line was read.
    pub text: Option<super::told::Told>,
    /// Digest of the address of a link, as far as answers write addresses, for
    /// one that a line of the page view tells by it.
    pub to: Option<u64>,
    /// A line of the page view offered it as something that scrolls: then that is what
    /// it means for a scroll, and no other box is moved instead.
    pub scrolls: super::told::Scrolls,
    /// The name as answers may write it, where the browser made `name` with a
    /// withheld value in it. `name` is then for comparing only.
    pub said: Option<String>,
}

impl RefEntry {
    /// The name to write in an answer.
    pub fn shown_name(&self) -> &str {
        self.said.as_deref().unwrap_or(&self.name)
    }
}

#[derive(Debug, Default)]
pub struct RefTable {
    by_ref: HashMap<u64, RefEntry>,
    /// Live ref per (document, node, part root): see the module rules.
    by_node: HashMap<(String, i64, Option<i64>), u64>,
    /// Retired refs whose element is known to have left the page (detached, or
    /// its document replaced), as opposed to ones whose node changed meaning or
    /// were evicted. Conditions need the difference: a ref known to be gone
    /// stays absent on every later check, so `wait hidden <ref>` with a stable
    /// period can complete, while a changed ref stays undecidable.
    gone: BTreeSet<u64>,
}

/// Why a ref was retired, as far as the table remembers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Retirement {
    /// Its element left the page: detached, or its document was replaced.
    Gone,
    /// Its node changed meaning, it was evicted, or the reason was forgotten.
    Other,
}

/// Result of looking up a ref string.
#[derive(Debug, PartialEq, Eq)]
pub enum Lookup<'a> {
    Live(&'a RefEntry),
    /// Issued earlier but retired.
    Retired(Retirement),
    /// Never issued in this session.
    Unknown,
}

impl RefTable {
    /// Alias for a node, reusing an existing ref when the node and fingerprint match.
    pub fn alias(&mut self, loader: &str, backend: i64, role: &str, name: &str, ctx: u64, root: Option<i64>) -> String {
        let e = RefEntry {
            backend,
            loader: loader.to_string(),
            role: role.to_string(),
            name: name.to_string(),
            ctx,
            root,
            text: None,
            to: None,
            scrolls: Default::default(),
            said: None,
        };
        self.alias_as(e, true)
    }

    /// [`RefTable::alias`] for a full entry. With `fresh` false the entry comes
    /// from an earlier reading (a later part of a stored page): if the node
    /// has a ref with another meaning by now, that one is newer and stays, and
    /// the number given out here is a retired one, which answers `stale_ref`.
    pub fn alias_as(&mut self, new: RefEntry, fresh: bool) -> String {
        let key = (new.loader.clone(), new.backend, new.root);
        if let Some(&n) = self.by_node.get(&key) {
            if let Some(e) = self.by_ref.get_mut(&n)
                && e.role == new.role
                && e.name == new.name
                && e.ctx == new.ctx
                && e.text.zip(new.text).is_none_or(|(a, b)| a.same(b))
                && (e.to.is_none() || new.to.is_none() || e.to == new.to)
            {
                // Once an identity includes the text, it keeps it.
                e.text = new.text.or(e.text);
                e.to = e.to.or(new.to);
                // What its last line in the page view says. Other views say nothing of it.
                if new.scrolls != Default::default() && (fresh || e.scrolls == Default::default()) {
                    e.scrolls = new.scrolls;
                }
                // And what was withheld from its name once stays out of it.
                e.said = new.said.or(e.said.take());
                return format!("e{n}");
            }
            if !fresh {
                return format!("e{}", LAST_REF.fetch_add(1, Ordering::Relaxed) + 1);
            }
            // Same node, different semantics: retire the old alias.
            self.by_ref.remove(&n);
        }
        if self.by_ref.len() >= MAX_LIVE_REFS
            && let Some(&oldest) = self.by_ref.keys().min()
            && let Some(e) = self.by_ref.remove(&oldest)
        {
            self.by_node.remove(&(e.loader, e.backend, e.root));
        }
        let n = LAST_REF.fetch_add(1, Ordering::Relaxed) + 1;
        self.by_ref.insert(n, new);
        self.by_node.insert(key, n);
        format!("e{n}")
    }

    pub fn lookup(&self, r: &str) -> Lookup<'_> {
        let Some(n) = r.strip_prefix('e').and_then(|d| d.parse::<u64>().ok()) else {
            return Lookup::Unknown;
        };
        match self.by_ref.get(&n) {
            Some(e) => Lookup::Live(e),
            None if self.gone.contains(&n) => Lookup::Retired(Retirement::Gone),
            None if n >= 1 && n <= LAST_REF.load(Ordering::Relaxed) => Lookup::Retired(Retirement::Other),
            None => Lookup::Unknown,
        }
    }

    pub fn scrolls(&self, r: &str) -> super::told::Scrolls {
        if let Lookup::Live(e) = self.lookup(r) { e.scrolls } else { Default::default() }
    }

    /// Retire one ref (its node was found detached or changed), remembering
    /// whether its element is known to be gone.
    pub fn retire(&mut self, r: &str, why: Retirement) {
        if let Some(n) = r.strip_prefix('e').and_then(|d| d.parse::<u64>().ok())
            && let Some(e) = self.by_ref.remove(&n)
        {
            self.by_node.remove(&(e.loader, e.backend, e.root));
            if why == Retirement::Gone {
                self.remember_gone(n);
            }
        }
    }

    /// Retire every ref that does not belong to `current` document. Their
    /// elements went with the old document, so they are remembered as gone.
    pub fn retire_other_documents(&mut self, current: &str) {
        let old: Vec<u64> = self.by_ref.iter().filter(|(_, e)| e.loader != current).map(|(n, _)| *n).collect();
        self.by_ref.retain(|_, e| e.loader == current);
        self.by_node.retain(|(l, _, _), _| l == current);
        for n in old {
            self.remember_gone(n);
        }
    }

    /// Record `n` as known gone, forgetting the oldest record past the bound.
    fn remember_gone(&mut self, n: u64) {
        self.gone.insert(n);
        while self.gone.len() > MAX_GONE_REFS {
            self.gone.pop_first();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_node_same_fingerprint_keeps_ref() {
        let mut t = RefTable::default();
        let a = t.alias("L1", 10, "button", "Save", 0, None);
        assert_eq!(t.alias("L1", 10, "button", "Save", 0, None), a);
        assert_ne!(t.alias("L1", 11, "button", "Save", 0, None), a);
    }

    #[test]
    fn changed_semantics_issue_a_new_ref_and_retire_the_old() {
        let mut t = RefTable::default();
        let a = t.alias("L1", 10, "button", "Save", 0, None);
        let b = t.alias("L1", 10, "button", "Saving", 0, None);
        assert_ne!(a, b);
        assert_eq!(t.lookup(&a), Lookup::Retired(Retirement::Other));
        assert!(matches!(t.lookup(&b), Lookup::Live(_)));
    }

    #[test]
    fn a_box_known_by_its_text_is_stale_once_the_text_changes() {
        let mut t = RefTable::default();
        let tile = |words: &str| RefEntry {
            backend: 10,
            loader: "L1".into(),
            role: "generic".into(),
            name: String::new(),
            ctx: 0,
            root: None,
            text: Some(super::super::told::Told { text: super::super::index::digest(words), named: false }),
            to: None,
            scrolls: Default::default(),
            said: None,
        };
        let a = t.alias_as(tile("Order 17"), true);
        assert_eq!(t.alias_as(tile("Order 17"), true), a);
        // Another view of the same node does not know the text and keeps the ref.
        assert_eq!(t.alias("L1", 10, "generic", "", 0, None), a);
        let b = t.alias_as(tile("Order 42"), true);
        assert_ne!(a, b);
        assert_eq!(t.lookup(&a), Lookup::Retired(Retirement::Other));
        // An earlier reading never replaces a newer one: its number is dead.
        let old = t.alias_as(tile("Order 17"), false);
        assert_eq!(t.lookup(&old), Lookup::Retired(Retirement::Other));
        assert!(matches!(t.lookup(&b), Lookup::Live(_)));
    }

    #[test]
    fn a_handle_scrolls_as_its_last_line_says() {
        use super::super::told::Scrolls;
        let mut t = RefTable::default();
        let list = |scrolls| RefEntry {
            backend: 10,
            loader: "L1".into(),
            role: "log".into(),
            name: "Chat".into(),
            ctx: 0,
            root: None,
            text: None,
            to: None,
            scrolls,
            said: None,
        };
        let r = t.alias_as(list(Scrolls::Does), true);
        // A withheld value came into the page, then another view was read, and then a later
        // part of the earlier reading.
        for (scrolls, fresh) in [(Scrolls::May, true), (Scrolls::No, true), (Scrolls::Does, false)] {
            assert_eq!(t.alias_as(list(scrolls), fresh), r);
            assert_eq!(t.scrolls(&r), Scrolls::May);
        }
        t.alias_as(list(Scrolls::Does), true);
        assert_eq!(t.scrolls(&r), Scrolls::Does);
    }

    #[test]
    fn a_part_ref_and_a_whole_page_ref_live_side_by_side() {
        let mut t = RefTable::default();
        let page = t.alias("L1", 10, "list", "Results", 7, None);
        let part = t.alias("L1", 10, "list", "Results", 9, Some(10));
        assert_ne!(page, part);
        assert!(matches!(t.lookup(&page), Lookup::Live(_)), "the part read must not retire the page's ref");
        assert!(matches!(t.lookup(&part), Lookup::Live(_)));
        // Each context still keeps its own ref, and retires only its own.
        assert_eq!(t.alias("L1", 10, "list", "Results", 7, None), page);
        assert_eq!(t.alias("L1", 10, "list", "Results", 9, Some(10)), part);
        let changed = t.alias("L1", 10, "list", "Results", 8, None);
        assert_eq!(t.lookup(&page), Lookup::Retired(Retirement::Other));
        assert!(matches!(t.lookup(&changed), Lookup::Live(_)));
        assert!(matches!(t.lookup(&part), Lookup::Live(_)));
        t.retire(&part, Retirement::Gone);
        assert!(matches!(t.lookup(&changed), Lookup::Live(_)));
    }

    #[test]
    fn document_change_retires_and_never_reuses() {
        let mut t = RefTable::default();
        let a = t.alias("L1", 10, "button", "Save", 0, None);
        t.retire_other_documents("L2");
        assert_eq!(t.lookup(&a), Lookup::Retired(Retirement::Gone));
        let b = t.alias("L2", 10, "button", "Save", 0, None);
        assert_ne!(a, b);
        assert_eq!(t.lookup("e99999999999"), Lookup::Unknown);
        assert_eq!(t.lookup("bogus"), Lookup::Unknown);
    }

    #[test]
    fn a_new_table_never_reissues_an_earlier_number() {
        // A persistent client that closes and reopens its session gets a new table.
        let mut first = RefTable::default();
        let old = first.alias("L1", 10, "button", "Delete", 0, None);
        let mut second = RefTable::default();
        let new = second.alias("L9", 10, "button", "Delete", 0, None);
        assert_ne!(old, new);
        assert_eq!(second.lookup(&old), Lookup::Retired(Retirement::Other));
    }

    #[test]
    fn live_refs_are_bounded() {
        let mut t = RefTable::default();
        let first = t.alias("L", -1, "button", "x", 0, None);
        for i in 0..(MAX_LIVE_REFS as i64 + 10) {
            t.alias("L", i, "button", "x", 0, None);
        }
        assert!(t.by_ref.len() <= MAX_LIVE_REFS);
        assert_eq!(t.lookup(&first), Lookup::Retired(Retirement::Other));
    }

    #[test]
    fn retirement_remembers_whether_the_element_is_gone() {
        let mut t = RefTable::default();
        let gone = t.alias("L1", 10, "button", "Save", 0, None);
        let changed = t.alias("L1", 11, "button", "Edit", 0, None);
        t.retire(&gone, Retirement::Gone);
        t.retire(&changed, Retirement::Other);
        // Asked twice: the reason persists, it is not a one-shot answer.
        for _ in 0..2 {
            assert_eq!(t.lookup(&gone), Lookup::Retired(Retirement::Gone));
            assert_eq!(t.lookup(&changed), Lookup::Retired(Retirement::Other));
        }
        // Retiring an already retired ref changes nothing.
        t.retire(&gone, Retirement::Other);
        assert_eq!(t.lookup(&gone), Lookup::Retired(Retirement::Gone));
    }

    #[test]
    fn remembered_gone_refs_are_bounded_and_degrade_to_unknown_reason() {
        let mut t = RefTable::default();
        let first = t.alias("L", -1, "button", "x", 0, None);
        t.retire(&first, Retirement::Gone);
        for i in 0..(MAX_GONE_REFS as i64 + 10) {
            let r = t.alias("L", i, "button", "x", 0, None);
            t.retire(&r, Retirement::Gone);
        }
        assert!(t.gone.len() <= MAX_GONE_REFS);
        assert_eq!(t.lookup(&first), Lookup::Retired(Retirement::Other));
    }
}

//! What the page showed after an action: `--experiment outcome-evidence`
//! (S13, off by default; docs/s13.md#experiments).
//!
//! The S13 baseline found that most unconfirmed results were not silent pages
//! but pages that answered somewhere the agent did not look. On the large-page
//! task with a status line (L2-visible), the page said "Order #4291 deleted"
//! while the agent's expectation watched the row, which that page keeps; the
//! `check` read then showed the row, and Luna reported all ten of its
//! successful sessions as failures. So an action that can write records what
//! changed on the page from just before its input until its answer, and the
//! answer carries a short digest of it:
//!
//! * `message`: text that appeared or changed in a live region (role status,
//!   alert or log, `aria-live`, `<output>`), read when the answer is prepared;
//! * `invalid`: a field the page marked invalid (`aria-invalid`), with its
//!   error message when the page links one;
//! * `state`: a control whose expanded, checked, selected, pressed, disabled
//!   or open state changed;
//! * `added` / `removed`: dialogs, alerts, controls and items (rows, list
//!   items, options, articles) that appeared or went away, grouped by role and
//!   text with a count, so 6,000 new rows are one entry.
//!
//! The digest is evidence for the caller to weigh, never a verdict: it is page
//! content (`source: untrusted_page`), it does not change the effect state, and
//! a verified answer still needs the caller's own expectation. The page could
//! write anything into a status line; Schlub reports that it did, not that the
//! site acted.
//!
//! How it is recorded. A MutationObserver in Schlub's isolated world (page
//! scripts cannot see or alter it) is installed on the first action of a
//! document and armed just before each action's preparation, so changes the
//! action's own pointer movement causes count too (they are the page's
//! reaction to Schlub's input). It keeps references to at most 400 elements
//! in each of its lists (added, removed, state changes, live regions, invalid
//! fields) and reads at most 5,000 mutation records per action. It is
//! disarmed when read and stays attached, idle, for the document's life.
//! The content of form fields is never read (values, a text area's text, an
//! editable region's text, also inside an added or removed container), so a
//! typed or protected value cannot appear unless the page itself copies it
//! into ordinary text, which a view would show as well. When fewer than 250 ms
//! of the deadline remain at the input, the read may get no time and the
//! answer carries no `changes`. Names are the visible text (or
//! `aria-label`), not the accessibility tree's names: they say what changed,
//! and a target should still come from a view's refs.
//!
//! Limits: the document only (not shadow roots or frames); an action that
//! navigates gets no digest (the old document's record is gone, and
//! `data.navigated` already says what happened).

use serde_json::{Value, json};
use tokio::time::Instant;

use super::session::Session;

/// Items in one digest; the rest are counted in `more`.
pub const MAX_ITEMS: usize = 8;

/// Time kept back from an expectation's wait so the record can be read inside
/// the request's deadline when the expected result never appears.
pub const READ_RESERVE: std::time::Duration = std::time::Duration::from_millis(250);

/// Install the journal if needed, then arm it (clear and start recording).
const JOURNAL_ARM: &str = r#"(() => {
  if (!globalThis.__schlubJournal) {
    const LIVE_ROLES = new Set(['status', 'alert', 'log', 'alertdialog']);
    const ITEM_ROLES = new Set(['row', 'listitem', 'option', 'article', 'treeitem', 'gridcell']);
    const NOTE_ROLES = new Set(['dialog', 'alertdialog', 'alert', 'status', 'button', 'link', 'textbox', 'checkbox', 'radio',
      'combobox', 'menu', 'menuitem', 'tab', 'switch', 'listbox', 'row', 'listitem', 'option', 'article', 'treeitem']);
    const NOTE_SEL = 'dialog,[role],[aria-live],output,button,a[href],input,select,textarea,tr,li,option,article';
    const STATE_ATTRS = new Set(['aria-expanded', 'aria-checked', 'aria-selected', 'aria-pressed', 'aria-disabled', 'disabled', 'open']);
    const MAX_ELEMENTS = 400, MAX_RECORDS = 5000, TEXT = 120;
    const implicit = (e) => {
      switch (e.tagName) {
        case 'BUTTON': return 'button';
        case 'A': return e.hasAttribute('href') ? 'link' : '';
        case 'SELECT': return 'combobox';
        case 'TEXTAREA': return 'textbox';
        case 'DIALOG': return 'dialog';
        case 'TR': return 'row';
        case 'LI': return 'listitem';
        case 'OPTION': return 'option';
        case 'ARTICLE': return 'article';
        case 'OUTPUT': return 'status';
        case 'INPUT': {
          const t = (e.getAttribute('type') || 'text').toLowerCase();
          if (t === 'hidden') return '';
          if (t === 'checkbox' || t === 'radio') return t;
          if (t === 'button' || t === 'submit' || t === 'reset') return 'button';
          return 'textbox';
        }
        default: return '';
      }
    };
    const roleOf = (e) => ((e.getAttribute && e.getAttribute('role')) || '').trim().split(/\s+/)[0] || implicit(e);
    const clip = (s) => { s = (s || '').replace(/\s+/g, ' ').trim(); return s.length > TEXT ? s.slice(0, TEXT) + '…' : s; };
    // What a person typed never leaves the page: a field (input, text area,
    // select, editable region) is named by its label, placeholder or title,
    // never its content, and a container's text skips the fields inside it.
    // A text area's text is its initial value, and an editable region's text
    // is what was typed (S13 review), so neither is read even when the
    // protected-value rule (sensitive_js!) would let a view show it.
    const FIELD = 'input,textarea,select,[contenteditable]';
    const isField = (e) => e.isContentEditable || (e.matches && e.matches(FIELD));
    const contentOf = (e) => {
      if (isField(e)) return '';
      if (!(e.querySelector && e.querySelector('textarea,[contenteditable]'))) return e.isConnected ? e.innerText : e.textContent;
      const out = [];
      const w = document.createTreeWalker(e, NodeFilter.SHOW_ELEMENT | NodeFilter.SHOW_TEXT, { acceptNode: (n) =>
        n.nodeType !== 1 ? NodeFilter.FILTER_ACCEPT
          : (isField(n) || n.matches('script,style,template')) ? NodeFilter.FILTER_REJECT : NodeFilter.FILTER_SKIP });
      while (w.nextNode() && out.length < 64) out.push(w.currentNode.data);
      return out.join(' ');
    };
    // Visible text where layout exists, else the text content (a removed node).
    // A label is read the same way: it can hold an editable region (S13 review).
    const textOf = (e) => clip(e.getAttribute('aria-label') || (e.labels && e.labels[0] && contentOf(e.labels[0]))
      || contentOf(e) || e.getAttribute('placeholder') || e.getAttribute('title') || '');
    const isLive = (e) => {
      const live = e.getAttribute('aria-live');
      return LIVE_ROLES.has(e.getAttribute('role')) || (live && live !== 'off') || e.tagName === 'OUTPUT';
    };
    const liveOf = (n) => {
      for (let e = n && (n.nodeType === 1 ? n : n.parentElement); e && e.nodeType === 1; e = e.parentElement) if (isLive(e)) return e;
      return null;
    };
    const J = { on: false, records: 0, cut: false, live: new Set(), added: [], removed: [], state: new Map(), invalid: new Set() };
    // Sets of live regions and invalid fields share the element cap (S13 review).
    const addCapped = (set, e) => { if (set.has(e)) return; if (set.size < MAX_ELEMENTS) set.add(e); else J.cut = true; };
    const keep = (list, e) => { if (list.length < MAX_ELEMENTS) list.push(e); else J.cut = true; };
    // Live regions inside an added subtree: a page that inserts a ready-made
    // wrapper holding `<div aria-live>Saved</div>` changes only the wrapper's
    // parent, and the wrapper itself is not live, so the message would be
    // missed (PR #21 review). Bounded by the element cap like every set here.
    const LIVE_SEL = '[aria-live],[role],output';
    const liveWithin = (root) => {
      if (root.nodeType !== 1) return;
      const found = root.querySelectorAll(LIVE_SEL);
      for (let i = 0; i < found.length; i++) {
        if (!isLive(found[i])) continue;
        addCapped(J.live, found[i]);
        if (J.live.size >= MAX_ELEMENTS) { J.cut = true; return; }
      }
    };
    const notable = (root, list) => {
      if (root.nodeType !== 1) return;
      if (NOTE_ROLES.has(roleOf(root)) || root.hasAttribute('aria-live')) keep(list, root);
      if (list.length >= MAX_ELEMENTS) { J.cut = true; return; }
      const found = root.querySelectorAll(NOTE_SEL);
      for (let i = 0; i < found.length && list.length < MAX_ELEMENTS; i++) if (NOTE_ROLES.has(roleOf(found[i]))) keep(list, found[i]);
      if (found.length && list.length >= MAX_ELEMENTS) J.cut = true;
    };
    const mo = new MutationObserver((recs) => {
      if (!J.on) return;
      for (const r of recs) {
        if (++J.records > MAX_RECORDS) { J.cut = true; return; }
        const live = liveOf(r.target);
        if (live) addCapped(J.live, live);
        if (r.type === 'childList') {
          for (const n of r.addedNodes) {
            const l = n.nodeType === 1 && liveOf(n);
            if (l) addCapped(J.live, l);
            liveWithin(n);
            notable(n, J.added);
          }
          for (const n of r.removedNodes) notable(n, J.removed);
        } else if (r.type === 'attributes' && r.target.nodeType === 1) {
          const e = r.target, a = r.attributeName;
          if (a === 'aria-invalid') { if (e.getAttribute(a) === 'true') addCapped(J.invalid, e); }
          else if (STATE_ATTRS.has(a) && NOTE_ROLES.has(roleOf(e))) {
            // One entry per element, holding the value each watched attribute
            // had before its first change: a toggle that is briefly disabled
            // and then flips aria-pressed reports the press (PR #21 review).
            let attrs = J.state.get(e);
            if (!attrs) {
              if (J.state.size >= MAX_ELEMENTS) J.cut = true;
              else J.state.set(e, (attrs = new Map()));
            }
            if (attrs && !attrs.has(a)) attrs.set(a, r.oldValue);
          }
        }
      }
    });
    mo.observe(document, { subtree: true, childList: true, characterData: true, attributes: true, attributeOldValue: true });
    const visible = (e) => e.isConnected && e.getClientRects().length > 0;
    // Grouped by role and text. A role with more than three different texts
    // (rows of a table, items of a list) becomes one entry with a count and
    // two examples, so a re-rendered list is one line, not hundreds.
    const group = (list, kind, wantVisible) => {
      const m = new Map();
      for (const e of list) {
        if (wantVisible ? !visible(e) : e.isConnected) continue;
        const role = roleOf(e), text = textOf(e), k = role + '\u0000' + text;
        const g = m.get(k);
        if (g) g.count += 1; else m.set(k, { kind, role, text, count: 1 });
      }
      const byRole = new Map();
      for (const g of m.values()) { const r = byRole.get(g.role) || []; r.push(g); byRole.set(g.role, r); }
      const out = [];
      for (const [role, gs] of byRole) {
        if (gs.length <= 3) { out.push(...gs); continue; }
        out.push({ kind, role, count: gs.reduce((n, g) => n + g.count, 0), examples: gs.slice(0, 2).map((g) => g.text) });
      }
      return out;
    };
    J.arm = () => { J.on = true; J.records = 0; J.cut = false; J.live.clear(); J.added = []; J.removed = []; J.state.clear(); J.invalid.clear(); };
    J.read = () => {
      if (!J.on) return null;
      J.on = false;
      const items = [];
      // A live region inside another recorded one whose text already holds
      // its words is one message, not two (an added alert holding an output).
      // Only an exact containment is dropped, so no words are ever lost.
      const said = new Map();
      for (const e of J.live) if (visible(e)) { const text = textOf(e); if (text) said.set(e, text); }
      const within = (e, text) => {
        for (let a = e.parentElement; a; a = a.parentElement) { const t = said.get(a); if (t !== undefined && t.includes(text)) return true; }
        return false;
      };
      for (const [e, text] of said) if (!within(e, text)) items.push({ kind: 'message', role: roleOf(e) || 'status', text });
      for (const e of J.invalid) if (visible(e) && e.getAttribute('aria-invalid') === 'true') {
        const id = e.getAttribute('aria-errormessage') || (e.getAttribute('aria-describedby') || '').split(/\s+/)[0];
        const msg = id ? document.getElementById(id) : null;
        const label = e.labels && e.labels[0] ? textOf(e.labels[0]) : textOf(e);
        items.push({ kind: 'invalid', role: roleOf(e), text: label, ...(msg ? { message: textOf(msg) } : {}) });
      }
      for (const [e, attrs] of J.state) if (e.isConnected) for (const [attr, before] of attrs) {
        const now = e.getAttribute(attr);
        if (now !== before) items.push({ kind: 'state', role: roleOf(e), text: textOf(e), state: attr.replace(/^aria-/, ''), value: now === null ? 'absent' : now });
      }
      // Live regions were reported as messages; their own elements are not repeated.
      const isLive = (g) => g.role === 'status' || g.role === 'alert' || g.role === 'log';
      // An empty live region added for later messages says nothing yet.
      for (const g of group(J.added, 'added', true)) if (!(isLive(g) && (!g.text || items.some((i) => i.kind === 'message' && i.text === g.text)))) items.push(g);
      for (const g of group(J.removed, 'removed', false)) items.push(g);
      const out = { items, cut: J.cut };
      J.live.clear(); J.added = []; J.removed = []; J.state.clear(); J.invalid.clear();
      return JSON.stringify(out);
    };
    globalThis.__schlubJournal = J;
  }
  globalThis.__schlubJournal.arm();
  return true;
})()"#;

/// Read and disarm. Null when the journal is not armed in this world (a new
/// document since the action began, or the experiment is off).
const JOURNAL_READ: &str = "(() => { const J = globalThis.__schlubJournal; return J ? J.read() : null; })()";

impl Session {
    /// Arm the journal before an action that can write. Best effort: a page
    /// whose world cannot be reached answers without a digest.
    pub(super) async fn journal_arm(&self, deadline: Instant) {
        if !self.experiments.outcome_evidence {
            return;
        }
        self.state.quietly(|s| s.net_mark = s.net_started);
        let Ok(ctx) = self.world(deadline).await else { return };
        let _ = self.page("Runtime.evaluate", json!({"expression": JOURNAL_ARM, "contextId": ctx, "returnByValue": true}), deadline).await;
    }

    /// The digest of what changed since [`Session::journal_arm`], or None when
    /// there is none to give (experiment off, a new document, a failed read).
    /// An empty `items` list is an answer: nothing the digest watches changed.
    pub(super) async fn journal_read(&self, deadline: Instant) -> Option<Value> {
        if !self.experiments.outcome_evidence {
            return None;
        }
        let ctx = self.world(deadline).await.ok()?;
        let r = self
            .page("Runtime.evaluate", json!({"expression": JOURNAL_READ, "contextId": ctx, "returnByValue": true}), deadline)
            .await
            .ok()?;
        let raw: Value = serde_json::from_str(r["result"]["value"].as_str()?).ok()?;
        let mut d = digest(&raw);
        // Requests the page started since the journal was armed (page
        // activity, not proof of an effect; the URLs are not given).
        if let Some(n) = self.state.with(|s| s.net_tracked.then(|| s.net_started.saturating_sub(s.net_mark))) {
            d["requests"] = json!(n);
        }
        Some(d)
    }
}

/// Order and bound the page's record: messages first (the page's own words
/// about the result), then invalid fields, state changes, and what appeared
/// or went away.
pub fn digest(raw: &Value) -> Value {
    let rank = |k: &str| match k {
        "message" => 0,
        "invalid" => 1,
        "state" => 2,
        "added" => 3,
        "removed" => 4,
        _ => 5,
    };
    let mut items: Vec<Value> = raw["items"].as_array().cloned().unwrap_or_default();
    // Stable: within a kind, the page's own order.
    items.sort_by_key(|i| rank(i["kind"].as_str().unwrap_or_default()));
    let more = items.len().saturating_sub(MAX_ITEMS);
    items.truncate(MAX_ITEMS);
    let mut out = json!({"items": items, "source": "untrusted_page"});
    if more > 0 {
        out["more"] = json!(more);
    }
    if raw["cut"] == true {
        // The page changed more than the journal keeps: counts are lower
        // bounds. Named `truncated`, as on a cut view, not `partial`: Haiku
        // read `partial: true` after a "Load all" click as a partly done load
        // and clicked again (a repeated write), and `partial` is also an
        // effect state with its own meaning.
        out["truncated"] = json!(true);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn digest_orders_messages_first_and_bounds_the_list() {
        let mut items = vec![json!({"kind": "removed", "role": "row", "text": "Order #3 Delete", "count": 1})];
        for i in 0..10 {
            items.push(json!({"kind": "added", "role": "button", "text": format!("B{i}"), "count": 1}));
        }
        items.push(json!({"kind": "message", "role": "status", "text": "Order #3 deleted"}));
        let d = digest(&json!({"items": items, "cut": true}));
        let got = d["items"].as_array().unwrap();
        assert_eq!(got.len(), MAX_ITEMS);
        assert_eq!(got[0]["kind"], "message");
        assert_eq!(d["more"], 4);
        assert_eq!(d["truncated"], true);
        assert!(d.get("partial").is_none());
        assert_eq!(d["source"], "untrusted_page");
    }

    #[test]
    fn an_empty_record_is_an_answer() {
        let d = digest(&json!({"items": [], "cut": false}));
        assert_eq!(d["items"], json!([]));
        assert!(d.get("more").is_none() && d.get("truncated").is_none());
    }
}

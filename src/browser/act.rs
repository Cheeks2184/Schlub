//! Actions: pointer, touch, keyboard, form and scrolling input with automatic
//! actionability, a dispatch guard and outcome verification.
//!
//! The action algorithm (docs/architecture.md, "Action algorithm"):
//!
//! 1. (no page read yet: the expectation is sampled at step 4, see below);
//! 2. **actionability loop** (until the deadline): read a fresh page index and
//!    resolve the target strictly (a ref must still match its fingerprint; a
//!    semantic selector may re-resolve to a re-rendered node, but never to two),
//!    check the state the action needs (enabled, editable, ...), scroll it into
//!    view, wait until its box is stable across an animation frame, and hit-test
//!    the point (never forcing through an overlay; one retry with the target
//!    centred, for sticky headers). The page's activity counter is read before
//!    and after these checks: if anything changed meanwhile, the target is
//!    re-resolved and re-measured before going on;
//! 3. arm the **dispatch guard**: capture listeners in Schlub's isolated world
//!    that let the input through only if it reaches the target (or its label).
//!    If the page changes in the last instant and the input would reach another
//!    element, the guard stops it before page handlers run and the action fails
//!    with an uncertain effect, so a late re-render cannot turn into a silent
//!    wrong-element action;
//! 4. sample the expectation (if any), revalidate document and policy, mark
//!    the dispatch boundary, send real browser input events. The sample is
//!    taken here, after all of the action's preparation, so a change the
//!    action itself caused while getting ready (scrolling the target into
//!    view) is never mistaken for the page's response to the input (S4a #1,
//!    [`Gate`]);
//! 5. let the page settle, verify the expectation against that sample, and
//!    return a summary or a delta. A dispatched action is never repeated
//!    automatically. When the expectation is not met the answer stays
//!    `outcome_unknown`, but its detail separates input that provably reached
//!    its target (`delivered`) from input whose arrival is uncertain, says
//!    whether the condition was false or undecidable (`last`, `permanent`),
//!    and keeps what was observed (S4a #2, #3).

use std::time::Duration;

use serde_json::{Value, json};
use tokio::time::Instant;

use super::index::PageIndex;
use super::keys::{Chord, KeyDef, char_key, parse_chord};
use super::locate::{Target, quad_area, truncate};
use super::predicate::{MAX_OBSERVED_VALUE, Sample, Tri};
use super::session::Session;
use super::view::{INTERACTIVE, STRUCTURE};
use super::{BrowserError, DispatchMark, Res};
use crate::cdp::CdpError;
use crate::limits;
use crate::policy::redact_url;
use crate::protocol::outcome::{ErrorCode, Warning};
use crate::protocol::request::{ActArgs, ActReturn, Action, Modifiers, MouseButton, PointerKind, PointerStep, Predicate, Selector};

/// Re-sampling interval while waiting for actionability.
const SAMPLE: Duration = Duration::from_millis(40);
/// Boxes closer than this (CSS px) count as unmoved.
const STILL: f64 = 0.5;
/// How long a dialog may keep covering a target before the action reports it
/// (see `ready`).
const MODAL_PATIENCE: Duration = Duration::from_millis(1000);
/// How long a page must stay quiet (no DOM activity) while a semantic target
/// is found only inside frames before that answer is given (S4b): a page's
/// own element that is still rendering is waited for, a target that lives in
/// a frame is reported without using up the deadline.
const FRAME_ONLY_QUIET: Duration = Duration::from_millis(500);
/// How close to its deadline a wait for a missing target starts looking for
/// similar elements too, so the last answer before the deadline has them.
const NEAR_MARGIN: Duration = Duration::from_millis(500);
/// How long a dispatch whose guard could not be read waits for the tab's
/// close to be reported before calling the input's destination unknown. A
/// page that closes its own tab in answer to the input (`window.close()`)
/// fails the read before the browser reports the tab gone; on a loaded host
/// that report came after the read (an S2 gate run on the S5 branch). The
/// input was sent either way: the wait only decides between "sent, then the
/// tab closed" and "unknown", and never repeats anything.
const CLOSE_REPORT_WAIT: Duration = Duration::from_millis(500);
/// Shortest read of the dispatch guard, for input that ended at the deadline.
const LAST_GUARD_READ: Duration = Duration::from_millis(100);
/// How long a drag waits for the page to start an HTML drag-and-drop.
const DRAG_START_WAIT: Duration = Duration::from_millis(250);
/// Samples of an in-place actionability check (`ready_in_place`).
const IN_PLACE_SAMPLES: usize = 5;

/// DOM-side identity signature of an element, the counterpart of the page
/// index's context digest (`PageIndex::context`), following the same rules:
/// the element's own text, plus either the text of the item it is in (a list
/// item, table row or option, or any child of a list or table) or the label
/// of its section (the nearest heading before it, or an `aria-label`/
/// `aria-labelledby` container around it), up to a page boundary (body, main,
/// dialog, form, shadow root). Read at the actionability check, compared when
/// arming the guard and again inside the guard for every input event, so a
/// node recycled for other data between check and input is refused, while a
/// ticking clock beside the target is not part of it. It only has to agree
/// with itself, not with the index. Text is whitespace-normalized and capped
/// like the index's.
macro_rules! sig_js {
    () => {
        r#"((t) => {
    const norm = (s) => (s || '').replace(/\s+/g, ' ').trim().slice(0, 512);
    const role = (n) => (n.getAttribute && n.getAttribute('role')) || '';
    const COLL = /^(UL|OL|TABLE|TBODY|THEAD|TFOOT|SELECT|DATALIST|MENU)$/;
    const COLL_ROLE = /^(list|listbox|grid|treegrid|table|rowgroup|tree|menu|menubar|tablist|feed|radiogroup)$/;
    const ITEM = /^(LI|TR|OPTION)$/;
    const ITEM_ROLE = /^(listitem|row|treeitem|option)$/;
    const BOUND = /^(HTML|BODY|MAIN|FORM|DIALOG|NAV|ASIDE)$/;
    const BOUND_ROLE = /^(dialog|alertdialog|main|form|navigation|region|complementary|banner|contentinfo|application|document)$/;
    const HEADINGS = 'h1,h2,h3,h4,h5,h6,[role=heading]';
    const CONTROLS = 'a[href],button,input,select,textarea,[role=button],[role=link],[role=checkbox],[role=radio],'
      + '[role=tab],[role=menuitem],[role=option],[role=switch],[role=slider],[role=textbox],[role=combobox]';
    const COLLS = 'ul,ol,table,select,[role=list],[role=listbox],[role=grid],[role=table],[role=tree],[role=menu],[role=feed]';
    const el = (n) => !!n && n.nodeType === 1;
    const coll = (n) => el(n) && (COLL.test(n.tagName) || COLL_ROLE.test(role(n)));
    const item = (n) => el(n) && (ITEM.test(n.tagName) || ITEM_ROLE.test(role(n)) || coll(n.parentNode));
    const bound = (n) => !el(n) || BOUND.test(n.tagName) || BOUND_ROLE.test(role(n));
    const up = (n) => n.parentNode || n.host || null;
    const bulky = (k) => k.matches(COLLS) || k.querySelector(COLLS) !== null
      || (k.matches(CONTROLS) ? 1 : 0) + k.querySelectorAll(CONTROLS).length > 1;
    const label = (n) => {
      if (n.getAttribute('aria-label')) return n.getAttribute('aria-label');
      const ids = (n.getAttribute('aria-labelledby') || '').split(/\s+/).filter(Boolean);
      const root = n.getRootNode();
      return ids.map((id) => { const e = root.getElementById ? root.getElementById(id) : null; return e ? e.textContent : ''; }).join(' ');
    };
    const own = norm(t.textContent);
    for (let a = t; el(a); a = up(a)) {
      if (item(a)) return own + '\u0000i' + norm(a.textContent);
      if (bound(up(a))) break;
    }
    for (let c = t, p = up(t); p; c = p, p = up(p)) {
      for (let k = c.previousSibling; k; k = k.previousSibling) {
        if (!el(k)) continue;
        if (k.matches(HEADINGS)) return own + '\u0000h' + norm(k.textContent);
        if (!bulky(k)) { const hs = k.querySelectorAll(HEADINGS); if (hs.length) return own + '\u0000h' + norm(hs[hs.length - 1].textContent); }
      }
      if (el(p) && p.parentNode && norm(label(p))) return own + '\u0000l' + norm(label(p));
      if (bound(p)) break;
    }
    return own;
  })"#
    };
}

/// Everything about the target the actionability checks need, read in one call.
const STATE_FN: &str = concat!(
    r#"function() {
  if (!this.isConnected) return {attached: false};
  const t = this;
  const disabled = (typeof t.matches === 'function' && t.matches(':disabled'))
    || !!(t.closest && t.closest('[aria-disabled="true"]'));
  const inert = !!(t.closest && t.closest('[inert]'));
  let edit = null, why = null;
  if (t instanceof HTMLInputElement) {
    if (t.type === 'password') why = 'password';
    else if (!['text', 'search', 'email', 'url', 'tel', 'number'].includes(t.type)) why = 'type';
    else if (t.readOnly) why = 'readonly';
    else edit = 'value';
  } else if (t instanceof HTMLTextAreaElement) {
    if (t.readOnly) why = 'readonly'; else edit = 'value';
  } else if (t.isContentEditable) edit = 'content';
  else why = 'not_editable';
  return {attached: true, disabled, inert, edit, why, tag: (t.tagName || '').toLowerCase(), type: t.type || null, sig: ("#,
    sig_js!(),
    r#")(t)};
}"#
);

/// Is `hit` the target, inside it (across shadow roots), or a label for it?
const CONTAINS_FN: &str = r#"function(hit) {
  for (let n = hit; n; n = n.parentNode || n.host || null) {
    if (n === this) return true;
    if (n.tagName === 'LABEL' && n.control === this) return true;
  }
  return false;
}"#;

/// The dispatch guard (step 3 above). Installed on the target just before
/// input; removed right after. Lives in the isolated world, invisible to page
/// scripts. Only trusted (real input) events are judged.
const GUARD_FN: &str = concat!(
    r#"function(types, expect, pt, ms) {
  const target = this;
  const old = globalThis.__schlubGuard;
  if (old && old.off) old.off();
  const sig = "#,
    sig_js!(),
    r#";
  // Arm only if the target still reads as it did at the actionability check;
  // otherwise report the change so the check runs again (nothing was sent).
  if (expect !== null && sig(target) !== expect) return 'changed';
  const MOVES = ['pointermove', 'mousemove', 'pointerover', 'mouseover'];
  // Boundary events go to the elements the pointer leaves and enters (one
  // enter/leave per ancestor), not to the node under the pointer, so their
  // own path says nothing about where the input lands.
  const ENTRY = ['pointerout', 'pointerleave', 'mouseout', 'mouseleave', 'pointerenter', 'mouseenter'];
  // `first`: the listeners were installed when the document was created
  // (GUARD_PRE), before any page script, so a blocked event reached no page
  // listener at all. Otherwise listeners are added now, after the page's own.
  // `passed`: boundary events let through because the point was on the target.
  // `late`: events after the guard expired (`ms`, the action's remaining
  // time), let through unjudged; a guard that could not be read back must not
  // judge later, unguarded input.
  // Inside a frame (S4b) the point arrives as a position within the
  // target's first box (`frac`), because events there carry the frame's own
  // viewport coordinates: it is placed on the same box as this document
  // lays it out. `aimed`: a point was known, so moves and boundary events
  // were judged; without one they pass unjudged and the read says so.
  if (pt && pt.frac) {
    const box = Array.from(target.getClientRects()).find((r) => r.width > 0 && r.height > 0);
    pt = box ? [box.left + pt.frac[0] * box.width, box.top + pt.frac[1] * box.height] : null;
  }
  const st = {seen: 0, hits: 0, pressHits: 0, blocked: 0, changed: 0, passed: 0, late: 0, first: globalThis.__schlubPre === true, aimed: !!pt};
  const until = performance.now() + (ms > 0 ? ms : 0);
  const inside = (n) => {
    for (; n; n = n.parentNode || n.host || null) {
      if (n === target) return true;
      if (n.tagName === 'LABEL' && n.control === target) return true;
    }
    return false;
  };
  // An event from inside a closed shadow root reaches `window` retargeted to
  // the host of the outermost closed root around the target: that host is
  // the only first path entry it can have.
  // A root the browser itself attached (the parts of date fields and media
  // controls) behaves as closed. Pages can attach roots only to custom
  // elements and a fixed set of tags, so any other host means the browser's;
  // its `mode` is never read: Chrome 159 stops answering when it is.
  const PAGE_HOSTS = /^(article|aside|blockquote|body|div|footer|h[1-6]|header|main|nav|p|section|span)$/;
  const browsers = (r) => !(r.host.localName.includes('-') || PAGE_HOSTS.test(r.host.localName));
  let closedHost = null;
  for (let r = target.getRootNode(); r instanceof ShadowRoot; r = r.host.getRootNode()) {
    if (browsers(r) || r.mode === 'closed') closedHost = r.host;
  }
  // Moves are judged only when they are ours: at the point Schlub aims for
  // (`pt`, viewport CSS pixels) and before the press landed. Chrome also sends
  // hover-update moves of its own when the layout under a resting pointer
  // changes (a dialog closing after the click); those are left alone.
  // The deepest element under the point, through open shadow roots (a closed
  // root stops at its host, matched against `closedHost` like event paths).
  const under = (x, y) => {
    let h = document.elementFromPoint(x, y);
    while (h && h.shadowRoot) {
      const d = h.shadowRoot.elementFromPoint(x, y);
      if (!d || d === h) break;
      h = d;
    }
    return h;
  };
  const onTarget = (n) => !!n && (inside(n) || (closedHost !== null && n === closedHost)) && (expect === null || sig(target) === expect);
  let pressed = false;
  const judge = (e) => {
    if (!e.isTrusted || !types.includes(e.type)) return;
    if (performance.now() > until) { st.late++; return; }
    if (ENTRY.includes(e.type)) {
      // Once the press landed, later boundary events are the page's own
      // hover updates (a menu closing under the resting pointer): left alone.
      if (!pt || (pressed && st.pressHits > 0)) return;
      // Judged by what is under Schlub's point: entering or leaving because
      // the pointer arrives on the target is part of the intended input;
      // anything else is stopped like a misdirected move, before the page
      // sees it, so a fully stopped sequence still proves nothing arrived.
      if (onTarget(under(pt[0], pt[1]))) { st.passed++; return; }
      st.seen++;
      st.blocked++;
      e.stopImmediatePropagation();
      return;
    }
    if (MOVES.includes(e.type)
      && (pressed || !pt || Math.abs(e.clientX - pt[0]) > 1.5 || Math.abs(e.clientY - pt[1]) > 1.5)) return;
    if (!MOVES.includes(e.type)) pressed = true;
    st.seen++;
    const p = e.composedPath();
    // Same node *and* same context: a recycled row keeps its button node but
    // changes the text around it, which must not receive an input meant for
    // the item that was there before.
    if (p.length && (inside(p[0]) || (closedHost !== null && p[0] === closedHost))) {
      if (expect === null || sig(target) === expect) {
        st.hits++;
        if (!MOVES.includes(e.type)) st.pressHits++;
        return;
      }
      st.changed++;
    }
    st.blocked++;
    e.stopImmediatePropagation();
    e.preventDefault();
  };
  if (st.first) {
    st.handle = judge;
    st.off = () => {};
  } else {
    for (const t of types) window.addEventListener(t, judge, {capture: true});
    st.off = () => { for (const t of types) window.removeEventListener(t, judge, {capture: true}); };
  }
  globalThis.__schlubGuard = st;
  return true;
}"#
);

/// Installed in Schlub's isolated world when each document is created, before
/// any page script runs (`Page.addScriptToEvaluateOnNewDocument`): one capture
/// listener on `window` per guarded event type, idle until `GUARD_FN` arms a
/// guard. Listeners on the same target run in registration order, so these run
/// before every page listener, and an event they stop is seen by no page code.
/// That is what lets a fully blocked dispatch count as "nothing sent".
pub const GUARD_PRE: &str = r#"(() => {
  if (globalThis.__schlubPre) return;
  const types = ['pointerdown', 'mousedown', 'pointerup', 'mouseup', 'click', 'dblclick', 'auxclick', 'contextmenu',
    'touchstart', 'touchend', 'pointermove', 'mousemove', 'pointerover', 'mouseover', 'keydown', 'keypress', 'beforeinput',
    'pointerout', 'pointerleave', 'mouseout', 'mouseleave', 'pointerenter', 'mouseenter'];
  const h = (e) => { const g = globalThis.__schlubGuard; if (g && g.handle) g.handle(e); };
  for (const t of types) window.addEventListener(t, h, {capture: true});
  // Visibility changes seen (tab switches, S4b): registered before any page
  // script, so it runs in the same dispatch as the page's own listeners.
  globalThis.__schlubVis = 0;
  document.addEventListener('visibilitychange', () => { globalThis.__schlubVis += 1; }, {capture: true});
  // Window blurs seen, likewise: a switch waits until the old tab has seen
  // its blur before the new tab gains focus (no moment with two).
  globalThis.__schlubBlur = 0;
  window.addEventListener('blur', (e) => { if (e.target === window) globalThis.__schlubBlur += 1; }, {capture: true});
  globalThis.__schlubPre = true;
})()"#;

const GUARD_READ: &str = "(() => { const g = globalThis.__schlubGuard; if (!g) return null; g.off(); globalThis.__schlubGuard = null; return {seen: g.seen, hits: g.hits, pressHits: g.pressHits, blocked: g.blocked, changed: g.changed, passed: g.passed, late: g.late, first: g.first, aimed: g.aimed}; })()";

/// Pointer input that should land on the target, including the move that
/// brings the pointer there and the boundary events it causes (a hover on the
/// wrong element is stopped too). Every event a click sends is judged, so a
/// fully stopped click proves nothing reached the page.
const POINTER_EVENTS: &[&str] = &[
    "pointerout",
    "pointerleave",
    "mouseout",
    "mouseleave",
    "pointerenter",
    "mouseenter",
    "pointermove",
    "mousemove",
    "pointerover",
    "mouseover",
    "pointerdown",
    "mousedown",
    "pointerup",
    "mouseup",
    "click",
    "dblclick",
    "auxclick",
    "contextmenu",
];
/// Drag: only the press must land on the source; the moves go elsewhere.
/// The moves and the release are not judged, so a stopped press is never
/// proof that nothing reached the page (see `Proof`).
const PRESS_EVENTS: &[&str] = &["pointerdown", "mousedown"];
/// A tap: Chromium sends `pointerover`/`pointerenter` at the touch point
/// before the press, and the trailing `pointerout`/`pointerleave` after it;
/// compatibility mouse events follow only if the touch was not cancelled.
const TOUCH_EVENTS: &[&str] = &[
    "pointerover",
    "pointerenter",
    "pointerout",
    "pointerleave",
    "touchstart",
    "touchend",
    "pointerdown",
    "pointerup",
    "mousedown",
    "mouseup",
    "click",
];
const KEY_EVENTS: &[&str] = &["keydown", "keypress", "beforeinput"];

/// Extra lifetime of a dispatch guard beyond the action's deadline, for the
/// read that follows the input.
const GUARD_EXPIRY_MARGIN_MS: u64 = 600;

/// Lifetime of a dispatch guard in milliseconds: the action's remaining time
/// plus [`GUARD_EXPIRY_MARGIN_MS`]. A guard that could not be read back thus
/// never judges input sent by a later action (see `GUARD_FN`, `late`).
/// The point the dispatch guard judges pointer input against. In the top
/// document, the viewport point the input is sent to. Inside a frame, events
/// carry the frame's own viewport coordinates, so the point is given as its
/// position within the target's box (`frac`) and placed by the guard on the
/// box as the frame lays it out; the mapping into the top viewport is a
/// translation and a scale (rotated frames are refused), so the fraction is
/// the same on both sides.
fn guard_point(r: &Ready) -> Value {
    if super::frames::slot_of(r.t.backend) == 0 {
        return json!([r.pt.0, r.pt.1]);
    }
    let q = &r.quad;
    let (x0, x1) = (q[0].min(q[2]).min(q[4]).min(q[6]), q[0].max(q[2]).max(q[4]).max(q[6]));
    let (y0, y1) = (q[1].min(q[3]).min(q[5]).min(q[7]), q[1].max(q[3]).max(q[5]).max(q[7]));
    if x1 - x0 <= 0.0 || y1 - y0 <= 0.0 {
        return Value::Null;
    }
    json!({"frac": [(r.pt.0 - x0) / (x1 - x0), (r.pt.1 - y0) / (y1 - y0)]})
}

fn guard_ms(deadline: Instant) -> u64 {
    u64::try_from(deadline.saturating_duration_since(Instant::now()).as_millis()).unwrap_or(u64::MAX / 2) + GUARD_EXPIRY_MARGIN_MS
}

/// Result of reading the dispatch guard back after input.
enum GuardRead {
    /// The guard's counters.
    Read(Value),
    /// The document (and the guard with it) was replaced.
    Gone,
    /// The read failed while the document stayed: the verdict is unknown.
    Failed,
    /// The tab's session detached (the tab closed) before the guard answered.
    Closed,
}

/// What a guard that stopped every event it judged can prove (`guarded`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Proof {
    /// Every event the input sends is judged (`POINTER_EVENTS`,
    /// `TOUCH_EVENTS`): if all were stopped, nothing reached the page and the
    /// action may check again and retry.
    Complete,
    /// Only the press is judged (`PRESS_EVENTS`): moves and the release go to
    /// the page regardless, so a stopped press leaves the effect uncertain.
    PressOnly,
}

/// Which browser-drawn picker a press on this element would open, if any:
/// `color` for a colour field, `date` for the calendar button inside a
/// date or time field's own shadow tree. Clicking the field's text parts
/// only focuses them (digits can then be typed with `key`).
const PICKER_FN: &str = r#"function() {
  const kind = (n) => n instanceof HTMLInputElement ? n.type : '';
  if (kind(this) === 'color') return 'color';
  const root = this.getRootNode && this.getRootNode();
  const host = root && root.host;
  if (host && ['date', 'datetime-local', 'month', 'week', 'time'].includes(kind(host)) &&
      this.getAttribute && this.getAttribute('pseudo') === '-webkit-calendar-picker-indicator') return 'date';
  return null;
}"#;

const FOCUSED_FN: &str = r#"function() {
  let a = document.activeElement;
  while (a && a.shadowRoot && a.shadowRoot.activeElement) a = a.shadowRoot.activeElement;
  for (let n = a; n; n = n.parentNode || n.host || null) if (n === this) return true;
  // Inside a shadow tree a page cannot open (a date field's day, month and
  // year parts), focus is visible only from that tree's own root.
  const r = this.getRootNode && this.getRootNode();
  return !!(r && r !== document && r.host && r.activeElement === this);
}"#;

const SELECT_ALL_FN: &str = r#"function() {
  if (this instanceof HTMLInputElement || this instanceof HTMLTextAreaElement) {
    try { this.select(); return 'ok'; } catch (e) {}
    try { this.setSelectionRange(0, this.value.length); return 'ok'; } catch (e) { return 'keys'; }
  }
  const r = document.createRange();
  r.selectNodeContents(this);
  const s = getSelection();
  s.removeAllRanges();
  s.addRange(r);
  return 'ok';
}"#;

const CARET_END_FN: &str = r#"function() {
  if (this instanceof HTMLInputElement || this instanceof HTMLTextAreaElement) {
    try { const n = this.value.length; this.setSelectionRange(n, n); } catch (e) {}
    return true;
  }
  const r = document.createRange();
  r.selectNodeContents(this);
  r.collapse(false);
  const s = getSelection();
  s.removeAllRanges();
  s.addRange(r);
  return true;
}"#;

/// A field's value after input, or `{secret: true}` for a protected field
/// (`sensitive_js!`), whose value is never read back or reported.
const VALUE_FN: &str = concat!(
    r#"function() {
  const sensitive = "#,
    sensitive_js!(),
    r#";
  if (sensitive(this)) return {secret: true};
  return (this instanceof HTMLInputElement || this instanceof HTMLTextAreaElement) ? this.value : this.innerText;
}"#
);

/// Checked state for `check`: true/false, 'mixed', or the kind of control.
const CHECK_STATE_FN: &str = r#"function() {
  if (this instanceof HTMLInputElement && (this.type === 'checkbox' || this.type === 'radio')) {
    return {state: this.indeterminate ? 'mixed' : this.checked, radio: this.type === 'radio'};
  }
  const role = this.getAttribute && this.getAttribute('role');
  const a = this.getAttribute && (this.getAttribute('aria-checked') ?? this.getAttribute('aria-pressed'));
  if (a === 'true' || a === 'false' || a === 'mixed') {
    return {state: a === 'mixed' ? 'mixed' : a === 'true', radio: role === 'radio' || role === 'menuitemradio'};
  }
  return {state: null};
}"#;

/// Native `<select>`: match each wanted entry to exactly one option by value, or
/// else by its visible label, and report the plan without changing anything.
/// Resolve requested values to a native select's options *as they are now*:
/// each by exact value, else by its whitespace-normalized label; exactly one
/// match, and enabled. Shared by planning, applying and verifying, so a list
/// re-ordered or replaced in between can never turn a requested value into
/// whichever option now sits at an old position.
macro_rules! select_match_js {
    () => {
        r#"const resolve = (sel, wanted) => {
    const opts = Array.from(sel.options);
    const norm = (s) => (s || '').replace(/\s+/g, ' ').trim();
    const picks = [];
    for (const w of wanted) {
      let m = opts.filter(o => o.value === w);
      if (m.length === 0) m = opts.filter(o => norm(o.label || o.text) === w);
      if (m.length !== 1) return {error: m.length === 0 ? 'missing' : 'ambiguous', value: w};
      if (m[0].disabled) return {error: 'disabled', value: w};
      picks.push(m[0].index);
    }
    return {picks};
  };
  const current = (sel) => Array.from(sel.options).filter(o => o.selected).map(o => o.index);
  const same = (a, b) => a.length === b.length && a.every(i => b.includes(i));"#
    };
}

/// Plan a native selection: whether the target is a native select, whether
/// every value resolves, and whether it is already selected.
const SELECT_PLAN_FN: &str = concat!(
    "function(wanted) {\n  if (!(this instanceof HTMLSelectElement)) return {native: false};\n  ",
    select_match_js!(),
    r#"
  const r = resolve(this, wanted);
  if (r.error) return {native: true, error: r.error, value: r.value};
  return {native: true, multiple: this.multiple, same: same(current(this), r.picks)};
}"#
);

/// Apply a native selection, resolving the values again against the options
/// as they are at this moment (see `select_match_js`), and fire `input` and
/// `change` like a user choice would. Returns `{error, value}` without
/// selecting anything if a value no longer resolves.
const SELECT_APPLY_FN: &str = concat!(
    "function(wanted) {\n  ",
    select_match_js!(),
    r#"
  const r = resolve(this, wanted);
  if (r.error) return {error: r.error, value: r.value};
  for (const o of this.options) o.selected = r.picks.includes(o.index);
  this.dispatchEvent(new Event('input', {bubbles: true, composed: true}));
  this.dispatchEvent(new Event('change', {bubbles: true}));
  return {applied: true};
}"#
);

/// Whether exactly the requested values are selected now, resolved against
/// the current options (so a list re-ordered after the choice still checks
/// the right options).
const SELECTED_MATCH_FN: &str = concat!(
    "function(wanted) {\n  ",
    select_match_js!(),
    r#"
  const r = resolve(this, wanted);
  return {ok: !r.error && same(current(this), r.picks)};
}"#
);

const ARIA_SELECTED_FN: &str =
    "function() { return this.getAttribute('aria-selected') === 'true' || this.getAttribute('aria-checked') === 'true'; }";

/// Scroll the element into view with the least movement (`drag_ends`).
/// Is any part of the element on screen: inside the viewport and not clipped
/// away by a scrolling (or clipping) ancestor? A rendered element below the fold
/// or inside a panel scrolled elsewhere is not. Used by scroll-to, whose job is
/// to bring the element into view: a rendered element is not "in view" merely
/// because it has a box.
const IN_VIEW_FN: &str = r#"function() {
  if (!this.isConnected) return false;
  let r = this.getBoundingClientRect();
  if (r.width <= 0 && r.height <= 0) return false;
  let top = Math.max(r.top, 0), left = Math.max(r.left, 0);
  let bottom = Math.min(r.bottom, window.innerHeight), right = Math.min(r.right, window.innerWidth);
  for (let a = this.parentElement || (this.getRootNode() && this.getRootNode().host); a && a !== document.documentElement;
       a = a.parentElement || (a.getRootNode() && a.getRootNode().host) || null) {
    const st = getComputedStyle(a);
    if (st.overflowX === 'visible' && st.overflowY === 'visible') continue;
    const c = a.getBoundingClientRect();
    top = Math.max(top, c.top); left = Math.max(left, c.left);
    bottom = Math.min(bottom, c.bottom); right = Math.min(right, c.right);
  }
  return bottom - top > 0 && right - left > 0;
}"#;
const NEAREST_FN: &str = "function() { this.scrollIntoView({block: 'nearest', inline: 'nearest', behavior: 'instant'}); return true; }";
const CENTER_FN: &str = "function() { this.scrollIntoView({block: 'center', inline: 'center', behavior: 'instant'}); return true; }";

/// The element that actually scrolls for a scroll aimed at `this`: `this` if it
/// can scroll, else its nearest scrollable ancestor (through shadow hosts), else
/// the page. This is what a mouse wheel over the element would move, so a
/// scroll aimed at a row, a heading or a list's wrapper still moves the list.
/// With `own` it is `this` and nothing else (a handle that the page view offered
/// for scrolling, `RefEntry::scrolls`), and the window for `<html>`. `can` tells to
/// which sides a person can scroll such a one: a script can also move what is hidden.
macro_rules! scroll_box_js {
    () => {
        r#"const box = (t, own) => {
    const root = document.scrollingElement || document.documentElement;
    if (own) return t === document.documentElement ? root : t;
    const ok = (v) => v === 'auto' || v === 'scroll' || v === 'overlay';
    for (let e = t; e && e.nodeType === 1; e = e.parentElement || (e.getRootNode().host || null)) {
      if (e === document.documentElement || e === document.body) return root;
      const cs = getComputedStyle(e);
      if ((ok(cs.overflowY) && e.scrollHeight > e.clientHeight + 1) || (ok(cs.overflowX) && e.scrollWidth > e.clientWidth + 1)) return e;
    }
    return root;
  };
  const can = (t, side) => {
    const says = (e) => e ? [getComputedStyle(e).overflowX, getComputedStyle(e).overflowY] : ['visible', 'visible'];
    const html = document.documentElement, k = side === 'X' ? 0 : 1, quiet = (o) => o.every((v) => v === 'visible');
    // The window does as the first of `<html>` and `<body>` says that says something, if
    // the page around it lets it (`STILL_FN`).
    if (t === html) return !globalThis.schlubStill && !/hidden|clip/.test([says(html), says(document.body)].find((o) => !quiet(o))?.[k] || '');
    if (t === document.body && quiet(says(html))) return false;
    // A list goes to each of its choices by its keys, whatever a stylesheet hides of it.
    return t.localName === 'select' || /auto|scroll|overlay/.test(says(t)[k]);
  };"#
    };
}

/// Notes in Schlub's own world of a frame whether the page around it keeps it from being
/// scrolled ([`Session::kept_still`]), for `can` in `scroll_box_js`.
const STILL_FN: &str = "function(still) { globalThis.schlubStill = still; return true; }";

/// Scroll position and extent of the element that scrolls (see `scroll_box_js`).
const SCROLL_STATE_FN: &str = concat!(
    "function(own) {\n  ",
    scroll_box_js!(),
    r#"
  const e = box(this, own);
  // A strip that only scrolls sideways is searched that way.
  const moves = (side, far) => own && can(this, side) && far > 1;
  const across = !moves('Y', e.scrollHeight - e.clientHeight) && moves('X', e.scrollWidth - e.clientWidth);
  return {top: e.scrollTop, left: e.scrollLeft, height: e.scrollHeight, width: e.scrollWidth, ch: e.clientHeight, cw: e.clientWidth, across};
}"#
);

const SCROLL_BY_FN: &str = concat!(
    "function(dx, dy, own) {\n  ",
    scroll_box_js!(),
    r#"
  const e = box(this, own);
  const t0 = e.scrollTop, l0 = e.scrollLeft;
  if (own && !can(this, 'X')) dx = 0;
  if (own && !can(this, 'Y')) dy = 0;
  e.scrollBy({left: dx, top: dy, behavior: 'instant'});
  return {dx: e.scrollLeft - l0, dy: e.scrollTop - t0,
          atEnd: e.scrollTop + e.clientHeight >= e.scrollHeight - 1, atStart: e.scrollTop <= 0};
}"#
);

/// Can a person still scroll `this` itself? Not whether it has enough in it to scroll at
/// the moment: that could tell something of a withheld value that came into it since.
const SCROLLS_FN: &str = concat!("function() {\n  ", scroll_box_js!(), "\n  return can(this, 'X') || can(this, 'Y');\n}");

/// Back to where a search begins. With `own` that is the farthest end, also where the
/// content begins at the other one, as in a conversation that grows upwards.
const SCROLL_TOP_FN: &str = concat!(
    "function(own, across) {\n  ",
    scroll_box_js!(),
    r#"
  const e = box(this, own), first = own ? -1e9 : 0;
  if (own && !can(this, across ? 'X' : 'Y')) return true;
  e.scrollTo({top: across ? e.scrollTop : first, left: across ? first : e.scrollLeft, behavior: 'instant'});
  return true;
}"#
);

/// What `t` stands in, from the inside out, as the page is drawn. `this` is a box around
/// it: it knows the slots in it, also those of a closed root, which `t` does not tell.
macro_rules! around_js {
    () => {
        r#"const slots = [...this.querySelectorAll('slot')];
  const up = (e) => slots.find((s) => s.assignedNodes().includes(e)) || e.assignedSlot || e.parentElement || e.getRootNode().host;
  const around = [];
  for (let e = up(t); e; e = up(e)) around.push(e);"#
    };
}

/// Does `t` stand in `this`, a box that was offered for scrolling? `null` if it has left
/// the page.
const HELD_FN: &str =
    concat!("function(t) {\n  ", around_js!(), "\n  return t.isConnected ? t === this || around.includes(this) : null;\n}");

/// Brings `t`, or the point `spot` of the frame `t`, to the middle of every box around it,
/// as the browser does before a click. But the browser also moves what a page has locked,
/// in the pages around a frame too. This moves only what a person can scroll, and leaves
/// what does not take `t` along, such as the page under a fixed bar.
///
/// Answers where the middle of it is then in its window, and how large that is, for the
/// next one further out.
const BRING_FN: &str = concat!(
    "function(t, spot) {\n  ",
    scroll_box_js!(),
    "\n  t = t || this;\n  ",
    around_js!(),
    r#"
  const at = () => {
    const r = t.getBoundingClientRect();
    if (!spot) return [(r.left + r.right) / 2, (r.top + r.bottom) / 2];
    // The inside of a frame is as large as its window. It can be stretched to one side.
    const s = getComputedStyle(t), px = (v) => parseFloat(v) || 0;
    const along = (from, size, offset, edge, client, before, after, at, window) => {
      const k = size / offset || 1;
      return from + (edge + before + at * ((client - before - after) / window || 1)) * k;
    };
    return [
      along(r.left, r.width, t.offsetWidth, t.clientLeft, t.clientWidth, px(s.paddingLeft), px(s.paddingRight), spot.x, spot.w),
      along(r.top, r.height, t.offsetHeight, t.clientTop, t.clientHeight, px(s.paddingTop), px(s.paddingBottom), spot.y, spot.h),
    ];
  };
  // Where a box is, without what something around it cuts off that a person cannot scroll.
  const port = (a) => {
    let {left, top, right, bottom} = a.getBoundingClientRect();
    for (const o of around.slice(around.indexOf(a) + 1)) {
      const s = getComputedStyle(o), c = o.getBoundingClientRect();
      if (o === document.documentElement || o === document.body) continue;
      if (s.overflowX !== 'visible' && !can(o, 'X') && c.left < right && c.right > left) [left, right] = [Math.max(left, c.left), Math.min(right, c.right)];
      if (s.overflowY !== 'visible' && !can(o, 'Y') && c.top < bottom && c.bottom > top) [top, bottom] = [Math.max(top, c.top), Math.min(bottom, c.bottom)];
    }
    return {left, top, right, bottom};
  };
  for (const a of around) for (const side of ['X', 'Y']) {
    if (!can(a, side)) continue;
    const e = box(a, true), [pos, client, offset, edge] = side === 'X'
      ? ['scrollLeft', 'clientWidth', 'offsetWidth', 'clientLeft'] : ['scrollTop', 'clientHeight', 'offsetHeight', 'clientTop'];
    const was = e[pos], go = (to) => e.scrollTo({[side === 'X' ? 'left' : 'top']: to, behavior: 'instant'});
    // Where does `t` go when this scrolls a little? A box can be turned or mirrored, as a
    // conversation that begins at its end often is.
    const before = at();
    // By a page, to one side or the other. Where a strip only stops at some of its cards
    // that can be too little.
    for (const by of [e[client], -e[client], 1e9, -1e9]) if (e[pos] === was) go(was + by);
    const far = e[pos] - was;
    if (!far) continue;
    const way = at().map((v, i) => (v - before[i]) / far), length = way[0] ** 2 + way[1] ** 2;
    // How far `t` is from the middle, in what this has to scroll.
    const off = () => {
      const c = port(a), p = at(), html = a === document.documentElement;
      // Its middle is not that of its borders and scroll bars.
      const aside = html ? 0 : a[edge] + a[client] / 2 - a[offset] / 2;
      const mid = html ? [e.clientWidth / 2, e.clientHeight / 2] : [(c.left + c.right) / 2 - way[0] * aside, (c.top + c.bottom) / 2 - way[1] * aside];
      return (way[0] * (p[0] - mid[0]) + way[1] * (p[1] - mid[1])) / length;
    };
    if (length < 1e-4) { go(was); continue; }
    for (let i = 0; i < 2; i++) go(e[pos] - off());
  }
  const [x, y] = at();
  return {x: Math.min(Math.max(x, 0), innerWidth), y: Math.min(Math.max(y, 0), innerHeight), w: innerWidth, h: innerHeight};
}"#
);

/// Is the middle of `this` in sight? The browser knows all that cuts it off, in closed roots and
/// in the pages around a frame too. It says so with the next picture it draws. A frame
/// learns only after that how the page around it was scrolled: with `wait` a no counts
/// once it has stood for a moment. `null` if it has left the page.
const IN_SIGHT_FN: &str = r#"function(wait) {
  return new Promise((done) => {
    const end = (v) => { eye.disconnect(); done(this.isConnected ? v : null); };
    const eye = new IntersectionObserver((seen) => {
      const {boundingClientRect: all, intersectionRect: r} = seen[seen.length - 1];
      const has = (from, to, middle) => to > from && from <= middle && to >= middle;
      if (has(r.left, r.right, (all.left + all.right) / 2) && has(r.top, r.bottom, (all.top + all.bottom) / 2)) end(true);
      else if (!wait) end(false);
      else setTimeout(() => end(false), 250);
    });
    eye.observe(this);
    // A page that draws nothing, as in a window that is minimized, says nothing.
    setTimeout(() => end('quiet'), 2000);
  });
}"#;

/// Elements of one name that a search by a handle for scrolling looks at.
const MAX_HELD: usize = 200;
/// How often it reads the page again because one of them was replaced meanwhile.
const MAX_HELD_READS: usize = 5;

/// Time a scroll-to-find search keeps in hand before its deadline, so it can
/// answer `not_found` instead of being cut off mid-scroll.
const SCROLL_SEARCH_MARGIN: std::time::Duration = std::time::Duration::from_millis(750);

/// The `<iframe>`s around a node, from the inside out.
fn frames_around(idx: &PageIndex, mut of: i64) -> Vec<i64> {
    let slot = |i: usize| idx.nodes[i].backend.map(super::frames::slot_of);
    let mut out = Vec::new();
    while super::frames::slot_of(of) != 0 && out.len() <= super::frames::MAX_FRAME_DEPTH {
        let in_it = Some(super::frames::slot_of(of));
        let mut at = (0..idx.nodes.len()).find(|&i| slot(i) == in_it);
        while let Some(i) = at.filter(|&i| slot(i) == in_it || slot(i).is_none()) {
            at = idx.nodes[i].parent;
        }
        let Some(frame) = at.and_then(|i| idx.nodes[i].backend) else { break };
        out.push(frame);
        of = frame;
    }
    out
}

/// What an action needs from its target.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Need {
    /// Enabled, visible, stable and receiving the pointer at the chosen point.
    Pointer,
    /// Visible, stable and receiving the pointer (disabled elements can be hovered).
    Hover,
    /// Enabled, visible, and an editable text field (not a password).
    Edit,
    /// Enabled and visible; no hit test (keyboard focus, native select).
    Visible,
}

/// Why actionability is still pending, for the error if the deadline passes.
#[derive(Debug, Clone)]
enum Pending {
    /// Not there yet, with similar elements when they were looked for
    /// (`Session::near_matches`): kept apart from the error's own candidates,
    /// which end the wait sooner (`FRAME_ONLY_QUIET`).
    Missing(BrowserError, Option<super::locate::Similar>),
    Disabled,
    Readonly,
    Invisible,
    Moving,
    Occluded(Value),
    Changing,
}

/// A target that passed every check, with the point to press.
#[derive(Debug, Clone)]
struct Ready {
    t: Target,
    pt: (f64, f64),
    quad: [f64; 8],
    /// `STATE_FN` result.
    info: Value,
}

/// Result of one action.
#[derive(Debug, Clone)]
pub struct ActResult {
    /// Whether anything crossed the dispatch boundary (false when the page was
    /// already in the requested state, e.g. a box that was already checked).
    pub dispatched: bool,
    pub verified: bool,
    pub evidence: Value,
    pub target: Option<Value>,
    pub data: Value,
    pub warnings: Vec<Warning>,
}

/// The page as it was before an action, for its summary.
struct PageBefore {
    loader: Option<String>,
    /// Activity reports received so far (`PageState::changes`).
    changes: u64,
    /// The page's own activity count before the input, when the answer did not
    /// settle: `changed` then compares the count itself, which unlike the
    /// reports is never late.
    unsettled_total: Option<u64>,
}

/// What a dispatch did, before verification.
struct Done {
    target: Option<Target>,
    dispatched: bool,
    /// The input provably reached the target: the dispatch guard saw the press
    /// (or the keys) arrive there and stopped nothing, or the action read its
    /// own result back from the target (a focused element, a changed check
    /// box, a list showing the choice). False when it may have been sent but
    /// its arrival is not proven (a navigation took the guard with it, no
    /// guard covers the input). Reported as `detail.delivered` and chooses the
    /// recovery message when an expectation is not met (S4a #3).
    delivered: bool,
    /// The action verifies itself (fill reads the value back, check reads the
    /// state): Some(ok). None for input whose effect only an expectation shows.
    self_check: Option<bool>,
    evidence: Value,
    warnings: Vec<Warning>,
}

impl Done {
    fn sent(target: Option<Target>, evidence: Value, delivered: bool) -> Done {
        Done { target, dispatched: true, delivered, self_check: None, evidence, warnings: Vec::new() }
    }
}

/// The dispatch boundary of one action, and its expectation's pre-input sample.
///
/// Verification compares the page immediately before the input with the page
/// after it (S4a #1; the S3 baseline's T8 runs were wrongly verified because
/// Schlub's own scrolling counted as the page's response). Everything an action
/// does before its first input (resolving, waiting for actionability,
/// scrolling the target into view, attempts that ended before any input) is
/// preparation. So the expectation is sampled whenever the action is about to
/// cross from "nothing sent" to "sent": again on every attempt after a guard
/// proved that nothing arrived, so the sample always belongs to the input that
/// counts. Sampling reads the page; if that read fails, the action stops before
/// any input (effect `none`) rather than go on without a valid comparison.
pub(super) struct Gate<'a> {
    mark: &'a DispatchMark,
    expect: Option<&'a Predicate>,
    sample: std::sync::Mutex<Option<Sample>>,
    /// When input was first marked as sent (for `--experiment network-hints`,
    /// which reports requests the page started from then on).
    marked_at: std::sync::Mutex<Option<Instant>>,
}

impl<'a> Gate<'a> {
    fn new(mark: &'a DispatchMark, expect: Option<&'a Predicate>) -> Gate<'a> {
        Gate { mark, expect, sample: std::sync::Mutex::new(None), marked_at: std::sync::Mutex::new(None) }
    }

    fn marked_at(&self) -> Option<Instant> {
        *self.marked_at.lock().expect("marked_at poisoned")
    }

    fn dispatched(&self) -> bool {
        self.mark.dispatched()
    }

    /// Mark the boundary (after [`Gate::sample`]).
    fn mark(&self) {
        self.mark.mark();
        self.marked_at.lock().expect("marked_at poisoned").get_or_insert_with(Instant::now);
    }

    /// Undo the boundary: only for input the guard proved never arrived.
    /// Network hints then start again from the next attempt's input.
    fn clear(&self) {
        self.mark.clear();
        *self.marked_at.lock().expect("marked_at poisoned") = None;
    }

    /// Sample the expectation now, unless input was already sent.
    async fn sample(&self, s: &Session, deadline: Instant) -> Res<()> {
        if let Some(p) = self.expect
            && !self.mark.dispatched()
        {
            let taken = s.sample(p, deadline).await.map_err(|e| refused_by_expect(e).phase("actionability"))?;
            // An expectation that can never be decided (a revision never
            // issued or gone, a retired ref, a failed download) could only
            // turn the action into an unverifiable write: refuse it before any
            // input instead (pre-S6). Before this, the input was sent and the
            // answer was `outcome_unknown` with `permanent: true`.
            if let Tri::Never(code, why) = &taken.tri {
                return Err(BrowserError::new(*code, format!("The expectation can never be checked: {why} Nothing was sent."))
                    .phase("actionability")
                    .detail(json!({"condition": p.kind_name(), "permanent": true})));
            }
            *self.sample.lock().expect("sample poisoned") = Some(taken);
        }
        Ok(())
    }

    /// Sample, then mark the boundary: for input sent without a guard.
    async fn cross(&self, s: &Session, deadline: Instant) -> Res<()> {
        self.sample(s, deadline).await?;
        self.mark();
        Ok(())
    }

    fn take_sample(&self) -> Option<Sample> {
        self.sample.lock().expect("sample poisoned").take()
    }
}

/// A drag under way. While it lasts, a mouse button may be held down and the
/// browser hands HTML drags to Schlub instead of running them. Dropping this
/// ends both, on every way out of the drag: done, failed, past its deadline, or
/// cancelled while it waits for a busy page (review of the issue #28 fix; the
/// action's future is then dropped and cannot clean up after itself).
///
/// The commands are queued without waiting for their answers. The connection
/// keeps their order, so they run before anything a later action sends.
struct HeldDrag<'a> {
    session: &'a Session,
    release: Value,
    /// True from the moment the press is on its way until the release is: only
    /// then can a button be held. A release when nothing was pressed would
    /// itself be unrecorded input.
    pressed: std::sync::atomic::AtomicBool,
}

impl Drop for HeldDrag<'_> {
    fn drop(&mut self) {
        let s = self.session;
        if *self.pressed.get_mut() {
            s.conn.send_detached("Input.dispatchMouseEvent", self.release.take(), Some(&s.sid));
        }
        s.conn.send_detached("Input.setInterceptDrags", json!({"enabled": false}), Some(&s.sid));
        s.state.quietly(|s| s.drag = None);
    }
}

impl Session {
    /// Perform one action, verify it and shape its answer.
    pub async fn act(&self, args: &ActArgs, mark: &DispatchMark, deadline: Instant) -> Res<ActResult> {
        self.check_alive()?;
        // Input goes only to the tab in front (checked again before dispatch).
        self.check_input().map_err(|e| e.phase("validate"))?;
        // Tabs this input opens are found by creation order and the page's
        // own count of window requests (`Tabs::opened_since`).
        let tab_mark = self.tabs.upgrade().map(|t| (t.mark(), self.state.with(|s| s.window_opens)));
        let choosers_before = self.state.with(|s| s.file_choosers);
        // Downloads this input starts are listed in `data.downloads` (S4c).
        let downloads_mark = self.tabs.upgrade().map(|t| t.transfers().mark());
        // S4a experiment #9 (`--experiment write-delta`, off by default): an
        // action that can write and names no `return` answers with a delta.
        let with_delta;
        let args = if self.experiments.write_delta && !args.return_given && args.action.can_write() {
            with_delta = ActArgs { return_mode: ActReturn::Delta, ..args.clone() };
            &with_delta
        } else {
            args
        };
        self.disarm_unread_guard(deadline).await?;
        let pre_loader = self.current_loader();
        let pre_changes = self.state.with(|s| s.changes);
        // The page's own activity count, read directly, for a summary answered
        // without settling (see below): reports of activity reach Schlub up to
        // 25 ms late, the count itself does not.
        let pre_total = match args.return_mode {
            ActReturn::Summary => self.activity_total(deadline).await.ok().flatten(),
            _ => None,
        };
        self.state.quietly(|s| s.input_settled_from = None);
        // The expectation is sampled at the dispatch boundary, after the
        // action's own preparation, not here (`Gate`, module comment step 4).
        let gate = Gate::new(mark, args.expect.as_ref());
        // A target that changed between the actionability check and arming the
        // guard is checked again; this is safe only because nothing was sent.
        // Attempts that ended before any input reached the page (see
        // `guarded`); reported as evidence when there was more than one.
        let mut attempts = 0u32;
        let done = loop {
            attempts += 1;
            // A browser that goes away marks every tab as closed. That is not a
            // page closing its own tab in answer to the input: whether the
            // input arrived is unknown, and the answer must not say it was sent.
            let ended = self.dispatch_action(args, &gate, deadline).await.map_err(|e| {
                if e.code == ErrorCode::TabClosed && self.conn.is_closed() {
                    BrowserError::session_lost().phase(e.phase.unwrap_or("dispatch"))
                } else {
                    e
                }
            });
            match ended {
                Err(e) if e.retry && !gate.dispatched() && Instant::now() + SAMPLE < deadline => {
                    let mut rx = self.state.subscribe();
                    rx.borrow_and_update();
                    let _ = tokio::time::timeout(SAMPLE, rx.changed()).await;
                }
                // The input was sent and the page opened a dialog before the
                // browser answered it (a click whose handler calls `alert`):
                // the page is paused until the dialog is answered, so nothing
                // more can be sent, read or verified. That is an ordinary
                // answer, not a failure: the dialog is in `data.dialog`, ready
                // to be answered in one call.
                //
                // With an expectation the action cannot be judged, so the
                // answer is the dialog itself, as an error (effect
                // `dispatched`: the input was sent).
                Err(e) if e.code == ErrorCode::DialogPending && gate.dispatched() => {
                    if args.expect.is_some() {
                        let d = self.state.with(|s| s.dialog.clone());
                        return Err(d.map_or(e, |d| d.pending_error()).phase("verify"));
                    }
                    return Ok(self.stopped_by_dialog(tab_mark, deadline).await);
                }
                // The tab closed after the input was sent (its page closed
                // itself in answer, or it crashed): sent, nothing to verify.
                // An expectation cannot be checked any more, so it fails.
                Err(e) if e.code == ErrorCode::TabClosed && gate.dispatched() && args.expect.is_none() => {
                    return Ok(self.stopped_by_close(tab_mark, deadline).await);
                }
                Err(mut e) => {
                    e.retry = false;
                    return Err(if gate.dispatched() { e } else { say_nothing_was_sent(e) });
                }
                Ok(d) => break d,
            }
        };
        // When the last input was sent. An action that already let the page
        // settle after its input (check, select, scroll-to) leaves the instant
        // its settle was measured from, so a later settle is free.
        let input_at = self.state.with(|s| s.input_settled_from).unwrap_or_else(Instant::now);
        let mut warnings = done.warnings.clone();
        let mut evidence = done.evidence.clone();
        let mut verified = done.self_check.unwrap_or(false);
        if let Some(expect) = &args.expect {
            if !done.dispatched {
                // Nothing was sent (already in the requested state): the
                // expectation must simply hold now.
                match self.wait_for(expect, None, deadline).await {
                    Ok(_) => {}
                    Err(e) if e.code == ErrorCode::Deadline => {
                        let mut err =
                            BrowserError::new(ErrorCode::Deadline, "Nothing needed to be sent, but the expected result is not true.")
                                .phase("verify");
                        err.detail = e.detail;
                        return Err(err);
                    }
                    // Not `refused_by_expect`: there is nothing to send again.
                    Err(mut e) => {
                        e.message = format!(
                            "Nothing needed to be sent: the control was already in the requested state. Its `expect` could not be checked. {}",
                            e.message
                        );
                        let mut detail = e.detail.take().filter(Value::is_object).unwrap_or_else(|| json!({}));
                        detail["in"] = json!("expect");
                        e.detail = Some(detail);
                        return Err(e.phase("verify"));
                    }
                }
                evidence = json!({"kind": expect.kind_name(), "before": Value::Null, "after": true, "action": evidence});
                verified = done.self_check != Some(false);
            } else {
                let sample = gate.take_sample().expect("an action with an expectation samples it before dispatch");
                if let Err(e) = self.verify_after_input(expect, &sample, deadline).await {
                    // A new document still loading at the deadline means the
                    // site's answer is in flight (e.g. a form post the server
                    // has not answered): that stays an unknown outcome even
                    // when the input itself provably arrived.
                    let loading = self.state.with(|s| s.nav_pending);
                    let mut err = unmet(e, &done, expect, loading);
                    if let (Some(n), Some(d)) = (self.network_note(gate.marked_at()), err.detail.as_mut()) {
                        d["network"] = n;
                    }
                    if let Some(d) = err.detail.as_mut()
                        && err.code == ErrorCode::OutcomeUnknown
                    {
                        d["check"] = self.check_read(done.target.as_ref());
                    }
                    return Err(err);
                }
                let was = sample.tri;
                // Only a condition known to be false just before the input makes
                // its becoming true evidence of the input's effect.
                match &was {
                    Tri::True => warnings.push(Warning::new(
                        "expectation_already_met",
                        "The expected condition was already true just before the input, so it does not show that the action worked.",
                    )),
                    Tri::Unknown(why) | Tri::Never(_, why) => warnings.push(Warning::new(
                        "expectation_unchecked",
                        format!(
                            "The expected condition could not be checked just before the input ({why}), so it does not prove the action worked."
                        ),
                    )),
                    Tri::False => {}
                }
                let before_json = match was {
                    Tri::True => json!(true),
                    Tri::False => json!(false),
                    Tri::Unknown(_) | Tri::Never(..) => Value::Null,
                };
                let action_evidence = evidence;
                evidence = json!({"kind": expect.kind_name(), "before": before_json, "after": true});
                // Plain dispatch evidence adds nothing; reads (value, checked, ...) do.
                if action_evidence["kind"] != "dispatch" {
                    evidence["action"] = action_evidence;
                }
                verified = matches!(was, Tri::False) && done.self_check != Some(false);
            }
        }
        if attempts > 1 && evidence.is_object() {
            evidence["attempts"] = json!(attempts);
        }
        // Settling (docs/actionability.md#settling). The expectation above is
        // sampled on page activity from the moment of input, so it never waits
        // for the page to go quiet first. The answer itself waits only when
        // something in it depends on the page having settled:
        // - the outcome is not verified: the summary's `changed` and the
        //   `page_busy` warning are then the caller's only evidence;
        // - a delta was asked for: a view must show the page after its reactions;
        // - a navigation is still pending: the summary would name the old page;
        // - the page's activity count could not be read for the summary.
        // Otherwise the settle is owed, and the next operation on this page
        // settles first (`Session::settle_owed`): nothing ever reads the page
        // halfway through reacting to this input.
        let must_settle = done.dispatched
            && (!verified
                || args.return_mode == ActReturn::Delta
                || self.state.with(|s| s.nav_pending)
                || (args.return_mode == ActReturn::Summary && pre_total.is_none()));
        let settled = if must_settle {
            self.settle_since(input_at, deadline).await
        } else {
            if done.dispatched {
                self.owe_settle(input_at);
            }
            true
        };
        let fast_total = (done.dispatched && !must_settle).then_some(pre_total).flatten();
        if !settled && done.dispatched {
            warnings.push(Warning::new(
                "page_busy",
                "The page was still changing when the answer was prepared (animation, polling or a slow load).",
            ));
        }
        let mut target = done.target.as_ref().map(Target::to_json);
        let mut data = json!({});
        if let Some(t) = &target {
            data["target"] = t.clone();
        }
        let pre = PageBefore { loader: pre_loader, changes: pre_changes, unsettled_total: fast_total };
        self.after_payload(args, &pre, &mut data, &mut warnings, deadline).await;
        if let Some(d) = self.state.with(|s| s.dialog.as_ref().map(super::dialog::OpenDialog::to_json)) {
            // The handle and text, so the caller can answer it in one call.
            data["dialog"] = d;
        }
        if let (Some((mark_seq, opens)), Some(tabs)) = (tab_mark, self.tabs.upgrade())
            && done.dispatched
        {
            self.report_new_tabs(&tabs, mark_seq, opens, &mut data, &mut warnings, deadline).await;
        }
        if let (true, Some(m), Some(tabs)) = (done.dispatched, downloads_mark, self.tabs.upgrade()) {
            let began = tabs.transfers().began_since(m, &self.handle);
            if !began.is_empty() {
                data["downloads"] = json!(began);
            }
        }
        if done.dispatched && self.state.with(|s| s.file_choosers) > choosers_before && !self.state.with(|s| s.upload_pending) {
            data["fileChooser"] = json!({"refused": true});
            warnings.push(Warning::new(
                "file_chooser_refused",
                "The page asked to choose a file. Choosing files is not available, so it got none.",
            ));
        }
        if let Some(n) = self.network_note(gate.marked_at()) {
            evidence["network"] = n;
        }
        // Scroll-to-find: the element it found, as a scoped semantic view
        // with refs and a revision, so acting on what is inside it needs no
        // second find. The usability pass counted 5.6 finds per large-page
        // session on the branch: find, scrollTo, find again for the refs
        // inside the item, act. Bounded like a small observe; left out when
        // it cannot be read (the action itself already happened).
        if done.evidence["kind"] == "scrolledTo"
            && let Some(r) = done.target.as_ref().and_then(|t| t.r#ref.clone())
        {
            let found_args = |scope: Selector| crate::protocol::request::ObserveArgs {
                view: crate::protocol::request::View::Semantic,
                // The item's own text too: its controls alone ("Delete",
                // "Open") do not say which item was found.
                include_text: true,
                max_bytes: FOUND_VIEW_BYTES,
                max_nodes: FOUND_VIEW_NODES,
                nodes_given: true,
                scope: Some(scope),
                depth: None,
                since: None,
                cursor: None,
                find: None,
            };
            // Stored as implicit: it never becomes the default base of a
            // later delta (`return: "delta"`) or the page's reported revision.
            let mut found =
                self.observe_implicit(&found_args(Selector::new(crate::protocol::request::SelectorKind::Ref(r.clone()))), deadline).await;
            // A virtual list draws its rows again once the scroll stops, so
            // the item found at the end of the scroll is at once replaced by
            // an identical one and its ref is stale before the answer goes out
            // (S13 baseline: every scroll-to on T1's list answered a stale
            // target and no found view, and Luna's next read failed in 7 of
            // 10 sessions). Read the item again, once the page has settled, by
            // the description the caller gave, inside the scrolled container.
            // `not_found` is the same case for an item that was read on its own.
            if matches!(&found, Err(e) if matches!(e.code, ErrorCode::StaleRef | ErrorCode::NotFound))
                && let Action::Scroll { to: Some(to), .. } = &args.action
            {
                self.settle_since(input_at, deadline).await;
                let mut sel = to.clone();
                if sel.within.is_none() {
                    sel.within = args.target.clone().map(Box::new);
                }
                found = self.observe_implicit(&found_args(sel), deadline).await;
                // The answer's target names the item as it is now, with the
                // ref and the name read together. If it could not be read
                // again (two rows now match, or none), the old ref is known to
                // be dead and is left out rather than handed on.
                let fresh = found.as_ref().ok().and_then(|v| v["scope"].as_str()).map(str::to_string);
                let now = fresh.and_then(|r| {
                    let refs = self.refs.lock().expect("refs poisoned");
                    match refs.lookup(&r) {
                        super::refs::Lookup::Live(e) => Some((r, e.role.clone(), e.shown_name().to_string())),
                        _ => None,
                    }
                });
                for t in [target.as_mut(), data.get_mut("target")].into_iter().flatten() {
                    match &now {
                        Some((r, role, name)) => {
                            t["ref"] = json!(r);
                            t["role"] = json!(role);
                            t["name"] = json!(name);
                        }
                        None => {
                            t.as_object_mut().map(|o| o.remove("ref"));
                        }
                    }
                }
                if now.is_none() {
                    warnings.push(Warning::new(
                        "target_replaced",
                        "The item was reached, but the page then drew it again and it could not be read. Observe it before acting on it.",
                    ));
                }
            }
            if let Ok(v) = found {
                data["found"] = v;
            }
        }
        // Sent but not proven: the one read that would show the result. The S4
        // benchmark's unconfirmed writes were followed by reads that the page
        // refused (too large to read whole) in 8 of 135 cases, and request
        // status (a receipt, no new evidence) was never the answer (pre-S6).
        if done.dispatched && !verified {
            data["check"] = self.check_read(done.target.as_ref());
        }
        Ok(ActResult { dispatched: done.dispatched, verified, evidence, target, data, warnings })
    }

    /// An `observe` request that shows an action's result with the least
    /// reading: the part the target was found in, on a page read in parts;
    /// else the changes since this document's latest whole-page revision;
    /// else the semantic view of the page. Arguments only: Schlub never reads
    /// it on the caller's behalf.
    ///
    /// With the page view offered (S13b) it is that view: the other two do not
    /// carry a result that a page writes into a plain paragraph.
    pub fn check_read(&self, target: Option<&Target>) -> Value {
        if self.experiments.page_view {
            return match target.and_then(|t| t.part.clone()) {
                Some(p) => json!({"view": "page", "scope": {"ref": p}}),
                None => json!({"view": "page"}),
            };
        }
        if let Some(p) = target.and_then(|t| t.part.clone()) {
            return json!({"view": "semantic", "scope": {"ref": p}});
        }
        if let Some(loader) = self.current_loader() {
            let views = self.views.lock().expect("views poisoned");
            if let Some(s) = views.newest_whole(&loader) {
                return json!({"view": "delta", "since": format!("r{}", s.rev)});
            }
        }
        json!({"view": "semantic"})
    }

    /// Browser-drawn pickers (colour, calendar) have no page content to act
    /// on and no window Schlub can drive: a press that would open one is
    /// refused before anything is sent.
    async fn refuse_picker(&self, t: &Target, deadline: Instant) -> Res<()> {
        let kind = self.call_on(t.backend, PICKER_FN, vec![], deadline).await?;
        let msg = match kind.as_ref().and_then(Value::as_str) {
            Some("color") => "This opens the browser's colour picker, which is not available. Nothing was sent.",
            Some(_) => {
                "This opens the browser's calendar, which is not available. Nothing was sent. Click the day, month or year part of the field and type the digits with `key` instead."
            }
            None => return Ok(()),
        };
        Err(BrowserError::new(ErrorCode::Unsupported, msg).phase("actionability"))
    }

    /// The answer for input that a page dialog interrupted (see `act`):
    /// sent, not verified, with the dialog and any tabs the input opened.
    async fn stopped_by_dialog(&self, tab_mark: Option<(u64, u64)>, deadline: Instant) -> ActResult {
        let mut data = json!({});
        let url = self.state.with(|s| s.url.clone());
        data["url"] = json!(redact_url(&url));
        if let Some(d) = self.state.with(|s| s.dialog.as_ref().map(super::dialog::OpenDialog::to_json)) {
            data["dialog"] = d;
        }
        let mut warnings = vec![Warning::new(
            "dialog_opened",
            "The page opened a dialog while handling this input, so its result could not be checked. Answer the dialog with `dialog`, then observe.",
        )];
        if let (Some((mark_seq, opens)), Some(tabs)) = (tab_mark, self.tabs.upgrade()) {
            self.report_new_tabs(&tabs, mark_seq, opens, &mut data, &mut warnings, deadline).await;
        }
        ActResult {
            dispatched: true,
            verified: false,
            evidence: json!({"kind": "dispatch", "interrupted": "dialog"}),
            target: None,
            data,
            warnings,
        }
    }

    /// The answer for input after which the tab closed (see `act`).
    async fn stopped_by_close(&self, tab_mark: Option<(u64, u64)>, deadline: Instant) -> ActResult {
        let why = self.state.with(|s| s.lost_reason.unwrap_or("closed"));
        let mut data = json!({"tabClosed": true, "reason": why});
        let mut warnings = vec![Warning::new(
            "tab_closed",
            format!("Tab {} {why} after the input was sent, so its result could not be checked.", self.handle),
        )];
        if let Some(tabs) = self.tabs.upgrade() {
            if let Some((mark_seq, opens)) = tab_mark {
                self.report_new_tabs(&tabs, mark_seq, opens, &mut data, &mut warnings, deadline).await;
            }
            // The tab in front may have changed (this one was in front).
            tabs.settle_foreground(deadline).await;
            tabs.foreground_json(&mut data);
        }
        ActResult {
            dispatched: true,
            verified: false,
            evidence: json!({"kind": "dispatch", "interrupted": "tab_closed"}),
            target: None,
            data,
            warnings,
        }
    }

    /// Correlate the tabs and windows this input opened before answering
    /// (S4b): each is attached, placed and listed under `data.newTabs`, with
    /// the tab now in front under `data.foreground` when it moved. Work never
    /// moves to a new tab by itself; the caller names it in later requests.
    async fn report_new_tabs(
        &self,
        tabs: &super::tabs::Tabs,
        mark_seq: u64,
        opens_before: u64,
        data: &mut Value,
        warnings: &mut Vec<Warning>,
        deadline: Instant,
    ) {
        let requested = self.state.with(|s| s.window_opens).saturating_sub(opens_before);
        let opened = tabs.opened_since(&self.handle, mark_seq, requested, deadline).await;
        if opened.tabs.is_empty() && opened.refused == 0 && requested == 0 {
            return;
        }
        if !opened.tabs.is_empty() {
            data["newTabs"] = json!(opened.tabs);
        }
        match tabs.foreground() {
            super::tabs::Foreground::Stable(h) if h != self.handle => data["foreground"] = json!(h),
            super::tabs::Foreground::Stable(_) => {}
            _ => data["foreground"] = Value::Null,
        }
        if opened.refused > 0 {
            data["refusedTabs"] = json!(opened.refused);
            warnings.push(Warning::new(
                "tab_limit",
                format!(
                    "The page tried to open a tab, but this session already has {} open tabs, so it was closed at once. Close a tab with `tab close` first if it is needed.",
                    super::tabs::MAX_TABS
                ),
            ));
        }
        if !opened.complete || (opened.tabs.len() as u64) + opened.refused < requested {
            warnings.push(Warning::new(
                "new_tab_unconfirmed",
                "The page asked to open a tab or window that was not ready before this answer. Check `tab list` before relying on it.",
            ));
        }
    }

    /// The requested follow-up: a short summary (default), a delta against the
    /// newest (or given) revision of the same document, or nothing.
    async fn after_payload(&self, args: &ActArgs, pre: &PageBefore, data: &mut Value, warnings: &mut Vec<Warning>, deadline: Instant) {
        let (url, loader, changes) = self.state.with(|s| (s.url.clone(), s.loader.clone(), s.changes));
        let navigated = loader != pre.loader;
        match args.return_mode {
            ActReturn::None => {}
            ActReturn::Summary => {
                data["url"] = json!(redact_url(&url));
                if let Some(l) = &loader {
                    data["document"] = json!(self.document_handle(l));
                }
                data["navigated"] = json!(navigated);
                let counted = match pre.unsettled_total {
                    Some(before) if !navigated => self.activity_total(deadline).await.ok().flatten().is_none_or(|now| now != before),
                    _ => false,
                };
                data["changed"] = json!(navigated || changes != pre.changes || counted);
            }
            ActReturn::Delta => {
                let Some(loader) = loader else { return };
                // A dialog pauses the page's scripts, so no view can be read
                // until it is answered (`data.dialog` says so too).
                if self.state.with(|s| s.dialog.is_some()) {
                    warnings.push(Warning::new(
                        "view_unavailable",
                        "A page dialog is open, so the page cannot be read until it is answered. Answer it with `dialog`, then observe again.",
                    ));
                    return;
                }
                let base = match args.since {
                    Some(r) => Some(r),
                    None => self.views.lock().expect("views poisoned").latest(&loader).map(|s| s.rev),
                };
                let r = match base {
                    Some(rev) if !navigated || args.since.is_some() => {
                        self.observe_delta(rev, limits::DEFAULT_OBSERVE_BYTES, limits::DEFAULT_OBSERVE_NODES, deadline).await
                    }
                    // A new document (or no earlier view of this one): a delta has
                    // no base, so return a bounded fresh view instead.
                    _ => {
                        let a = crate::protocol::request::ObserveArgs {
                            view: crate::protocol::request::View::Semantic,
                            include_text: false,
                            max_bytes: limits::DEFAULT_OBSERVE_BYTES,
                            max_nodes: limits::DEFAULT_OBSERVE_NODES,
                            nodes_given: false,
                            scope: None,
                            depth: None,
                            since: None,
                            cursor: None,
                            find: None,
                        };
                        self.observe(&a, deadline).await
                    }
                };
                match r {
                    Ok(v) => data["view"] = v,
                    // The action already happened: a view that cannot be produced
                    // is a warning with its recovery detail, never a failed action.
                    Err(e) => {
                        let mut w = Warning::new("view_unavailable", e.message);
                        if let Some(d) = e.detail {
                            w = w.detail(d);
                        }
                        warnings.push(w);
                    }
                }
            }
        }
    }

    async fn dispatch_action(&self, args: &ActArgs, mark: &Gate<'_>, deadline: Instant) -> Res<Done> {
        match &args.action {
            Action::Click { button, modifiers } => {
                let r = self.ready(args.target(), Need::Pointer, deadline).await?;
                let delivered = self
                    .guarded(&r, POINTER_EVENTS, Proof::Complete, mark, deadline, |s| s.mouse_click(r.pt, *button, *modifiers, 1, deadline))
                    .await?;
                Ok(Done::sent(Some(r.t), json!({"kind": "dispatch", "input": "click"}), delivered))
            }
            Action::DoubleClick { modifiers } => {
                let r = self.ready(args.target(), Need::Pointer, deadline).await?;
                let delivered = self
                    .guarded(&r, POINTER_EVENTS, Proof::Complete, mark, deadline, |s| {
                        s.mouse_click(r.pt, MouseButton::Left, *modifiers, 2, deadline)
                    })
                    .await?;
                Ok(Done::sent(Some(r.t), json!({"kind": "dispatch", "input": "doubleClick"}), delivered))
            }
            Action::Hover => {
                let r = self.ready(args.target(), Need::Hover, deadline).await?;
                self.pointer_barrier(deadline).await;
                mark.sample(self, deadline).await?;
                self.revalidate(&r.t, deadline).await?;
                mark.mark();
                self.mouse(json!({"type": "mouseMoved", "x": r.pt.0, "y": r.pt.1}), deadline).await?;
                // No guard covers a hover: its arrival is not proven.
                Ok(Done::sent(Some(r.t), json!({"kind": "dispatch", "input": "hover"}), false))
            }
            Action::Tap => {
                let r = self.ready(args.target(), Need::Pointer, deadline).await?;
                let delivered = self.guarded(&r, TOUCH_EVENTS, Proof::Complete, mark, deadline, |s| s.tap(r.pt, deadline)).await?;
                Ok(Done::sent(Some(r.t), json!({"kind": "dispatch", "input": "tap"}), delivered))
            }
            Action::Focus => {
                let r = self.ready(args.target(), Need::Visible, deadline).await?;
                mark.sample(self, deadline).await?;
                self.revalidate(&r.t, deadline).await?;
                mark.mark();
                self.node_call("DOM.focus", json!({}), r.t.backend, deadline).await.map_err(|e| dispatch_err(e.into()))?;
                let focused = self.call_on(r.t.backend, FOCUSED_FN, vec![], deadline).await? == Some(Value::Bool(true));
                Ok(Done {
                    target: Some(r.t),
                    dispatched: true,
                    delivered: focused,
                    self_check: Some(focused),
                    evidence: json!({"kind": "focus", "focused": focused}),
                    warnings: Vec::new(),
                })
            }
            Action::Fill { text } => self.fill(args.target(), text, mark, deadline).await,
            Action::Clear => self.fill(args.target(), "", mark, deadline).await,
            Action::Type { text } => self.type_text(args.target(), text, mark, deadline).await,
            Action::Check { checked } => self.check(args.target(), *checked, mark, deadline).await,
            Action::Select { values } => self.select(args.target(), values, mark, deadline).await,
            Action::Key { chord } => self.key(args.target.as_ref(), chord, mark, deadline).await,
            Action::Pointer { steps } => {
                let r = self.ready(args.target(), Need::Pointer, deadline).await?;
                let delivered =
                    self.guarded(&r, PRESS_EVENTS, Proof::PressOnly, mark, deadline, |s| s.pointer_steps(&r.quad, steps, deadline)).await?;
                Ok(Done::sent(Some(r.t), json!({"kind": "dispatch", "input": "pointer", "steps": steps.len()}), delivered))
            }
            Action::Scroll { dx, dy, to } => self.scroll(args.target.as_ref(), *dx, *dy, to.as_ref(), mark, deadline).await,
            Action::Drag { to } => self.drag(args.target(), to, mark, deadline).await,
        }
    }

    // ---- actionability ------------------------------------------------------------

    /// Wait until the target satisfies `need` (see the module comment, step 2).
    async fn ready(&self, sel: &Selector, need: Need, deadline: Instant) -> Res<Ready> {
        let mut pending = Pending::Changing;
        let mut centered = false;
        // A dialog that keeps covering the target needs a decision (accept,
        // reject, close), not more waiting: after MODAL_PATIENCE of continuous
        // cover by the same dialog, report it instead of using up the deadline.
        // Transient covers (spinners, toasts, animations) are still waited out.
        let mut modal_since: Option<(Value, Instant)> = None;
        // A target not found in the page but present inside frames, and the
        // page's activity count when that was first seen: once the page has
        // stayed quiet for FRAME_ONLY_QUIET the answer (with the candidates)
        // is given instead of waiting out the deadline.
        let mut frames_only: Option<(Instant, Option<u64>)> = None;
        let started = Instant::now();
        // Similar elements are looked for only when the wait is about to end:
        // the search folds every name on the page.
        let mut look_near = false;
        loop {
            self.check_alive().map_err(|e| e.phase("actionability"))?;
            let near = look_near || Instant::now() + NEAR_MARGIN >= deadline;
            match self.ready_once(sel, need, false, near, &mut centered, deadline).await {
                Ok(Ok(r)) => return Ok(r),
                Ok(Err(p)) => {
                    match &p {
                        Pending::Occluded(by) if matches!(by["role"].as_str(), Some("dialog" | "alertdialog")) => match &modal_since {
                            Some((r, t)) if *r == by["ref"] => {
                                if t.elapsed() >= MODAL_PATIENCE {
                                    return Err(not_ready(p));
                                }
                            }
                            _ => modal_since = Some((by["ref"].clone(), Instant::now())),
                        },
                        _ => modal_since = None,
                    }
                    // Candidates under a `within` heading are a guess at what
                    // was meant, and the heading's own control may be on its
                    // way: they wait for the quiet stop like any other
                    // missing target (PR review), or for the deadline.
                    let missing = |p: &Pending| match p {
                        Pending::Missing(e, _) => Some((e.candidates.is_empty(), super::locate::is_under_heading(e))),
                        _ => None,
                    };
                    if missing(&p) == Some((false, false)) {
                        let now = self.activity_total(deadline).await.ok().flatten();
                        match frames_only {
                            Some((since, seen)) if seen == now => {
                                if since.elapsed() >= FRAME_ONLY_QUIET {
                                    return Err(not_ready(p));
                                }
                            }
                            _ => frames_only = Some((Instant::now(), now)),
                        }
                    } else {
                        frames_only = None;
                    }
                    // Quiet stop (S13, on by default; `no-quiet-stop`): a
                    // target that has not appeared while the page stayed quiet,
                    // with no request in flight, is reported then instead of at
                    // the deadline. Nothing has been sent, so stopping early is
                    // safe: a target that comes later costs one more request
                    // (S13 baseline: a target that was never coming waited the
                    // full 10 s twelve times). Only a missing target stops
                    // early. An action already sent always waits for its
                    // `expect` until the deadline.
                    if self.experiments.quiet_stop
                        && let Pending::Missing(e, similar) = &p
                        && (e.candidates.is_empty() || super::locate::is_under_heading(e))
                        && self.quiet_stop_due(started, sel.frame.as_deref()).is_some_and(|due| Instant::now() >= due)
                    {
                        if similar.is_none() && e.candidates.is_empty() {
                            // One more look, this time also for similar ones.
                            look_near = true;
                            continue;
                        }
                        return Err(stopped_quiet(p, started));
                    }
                    pending = p;
                }
                // A probe cut off by the deadline: report what was pending.
                Err(e) if e.code == ErrorCode::Deadline && Instant::now() >= deadline => return Err(not_ready(pending)),
                Err(e) => return Err(e),
            }
            if Instant::now() + SAMPLE >= deadline {
                return Err(not_ready(pending));
            }
            // Wake early on page activity: whatever blocked may have changed.
            let mut rx = self.state.subscribe();
            rx.borrow_and_update();
            let _ = tokio::time::timeout(SAMPLE, rx.changed()).await;
        }
    }

    /// One actionability attempt. `Ok(Err(pending))` means "not yet".
    /// `in_place`: measure without scrolling anything (`drag_ends`), so a
    /// target outside the viewport stays pending. `near`: when the target is
    /// not there, also look for similar elements (`Session::near_matches`).
    async fn ready_once(
        &self,
        sel: &Selector,
        need: Need,
        in_place: bool,
        near: bool,
        centered: &mut bool,
        deadline: Instant,
    ) -> Res<Result<Ready, Pending>> {
        let t0_top = self.activity_total(deadline).await?;
        // `index_for`: the whole page, or on a page too large to read whole the
        // part the target is confined to (S4a scale).
        let (idx, loader) = self.index_for(sel, deadline).await?;
        let t = match self.resolve_in(&idx, &loader, sel, deadline).await {
            Ok(t) => t,
            // A semantic target may not have appeared yet; keep waiting for it,
            // also when matches exist inside frames (`locate::not_found` names
            // them): the page's own may still be rendering. `ready` stops
            // waiting once the page has been quiet for FRAME_ONLY_QUIET.
            Err(e) if e.code == ErrorCode::NotFound && !sel.is_ref() => {
                let similar =
                    if near && e.candidates.is_empty() { Some(self.near_matches(&idx, &loader, sel, deadline).await) } else { None };
                return Ok(Err(Pending::Missing(e.phase("resolve"), similar)));
            }
            Err(e) => return Err(e.phase("resolve")),
        };
        // The bracket below compares the top document's activity counter. A
        // frame's document has its own, which could not be read before the
        // target was known: a target in a frame is always confirmed again
        // (one more page read) instead of trusting an unread counter (S4b).
        let t0 = if super::frames::slot_of(t.backend) == 0 { t0_top } else { None };
        // A press that would open a browser-drawn picker is refused before
        // any waiting: the calendar button lives in its field's own shadow
        // tree, where the hit test would report it covered until the deadline.
        if matches!(need, Need::Pointer) {
            self.refuse_picker(&t, deadline).await?;
        }
        // An option of a closed drop-down list has no box to click and never
        // will by waiting (S3 baseline T4: ten seconds each, twice). Say how to
        // choose it instead (S4a #8). Views list such choices on the list.
        if matches!(need, Need::Pointer | Need::Hover)
            && let Some(i) = t.node
            && idx.nodes[i].role == "option"
            && super::view::closed_list(&idx, i).is_some()
        {
            return Err(BrowserError::new(
                ErrorCode::NotActionable,
                "This choice belongs to a closed drop-down list, which cannot be clicked. Use `select` on the list with the choice's value or label.",
            )
            .phase("actionability"));
        }
        let Some(info) = self.call_on(t.backend, STATE_FN, vec![], deadline).await? else {
            return Ok(Err(Pending::Changing));
        };
        if info["attached"] != true {
            return Ok(Err(Pending::Changing));
        }
        if need != Need::Hover && (info["disabled"] == true || info["inert"] == true) {
            return Ok(Err(Pending::Disabled));
        }
        if need == Need::Edit {
            match info["why"].as_str() {
                None => {}
                Some("password") => {
                    return Err(BrowserError::new(
                        ErrorCode::HumanRequired,
                        "This is a password field. Passwords must be entered by a person, not sent by an agent.",
                    )
                    .phase("actionability"));
                }
                Some("readonly") => return Ok(Err(Pending::Readonly)),
                Some(_) => {
                    return Err(BrowserError::new(
                        ErrorCode::NotActionable,
                        "The target is not an editable text field. Use `select`, `check` or `key` for other controls.",
                    )
                    .phase("actionability"));
                }
            }
        }
        let (pt, quad, scroll) = match self.stable_point(t.backend, !in_place, deadline).await? {
            Ok(v) => v,
            Err(p) => return Ok(Err(p)),
        };
        if matches!(need, Need::Pointer | Need::Hover) {
            match self.hit_test(t.backend, pt, scroll, &idx, &loader, deadline).await? {
                None => {}
                // Nothing at the point (outside every box, e.g. clipped by a
                // scroll container): not reachable yet, rather than covered.
                Some(Value::Null) => return Ok(Err(Pending::Invisible)),
                Some(occluder) => {
                    // Sticky headers and footers often cover an element that was
                    // scrolled just into view: centre it once and look again.
                    if !*centered && !in_place {
                        *centered = true;
                        let _ = self.call_on(t.backend, CENTER_FN, vec![], deadline).await?;
                        return Ok(Err(Pending::Occluded(occluder)));
                    }
                    return Ok(Err(Pending::Occluded(occluder)));
                }
            }
        }
        // Bracket: if the page changed while we checked, confirm the same element
        // (same fingerprint) is still the target and has not moved.
        let t1 = self.activity_total(deadline).await?;
        if t0.is_none() || t0 != t1 {
            let (idx2, loader2) = self.index_for(sel, deadline).await?;
            let again = match self.resolve_in(&idx2, &loader2, sel, deadline).await {
                Ok(a) => a,
                Err(e) if e.code == ErrorCode::NotFound && !sel.is_ref() => return Ok(Err(Pending::Missing(e.phase("resolve"), None))),
                Err(e) => return Err(e.phase("resolve")),
            };
            if again.backend != t.backend || again.ctx != t.ctx || again.name != t.name || again.role != t.role {
                return Ok(Err(Pending::Changing));
            }
            let q = self.quads(t.backend, deadline).await?;
            if !q.iter().any(|q2| same_quad(q2, &quad)) {
                return Ok(Err(Pending::Moving));
            }
        }
        Ok(Ok(Ready { t, pt, quad, info }))
    }

    /// Scroll into view and sample the box twice across an animation frame.
    /// Returns the point to press: the centre of the box's visible part.
    /// Returns the point to press (viewport coordinates), the box, and the
    /// page's scroll offset at the time of measuring (for the hit test).
    async fn stable_point(
        &self,
        backend: i64,
        scroll: bool,
        deadline: Instant,
    ) -> Res<Result<((f64, f64), [f64; 8], (f64, f64)), Pending>> {
        if scroll {
            let _ = self.node_call("DOM.scrollIntoViewIfNeeded", json!({}), backend, deadline).await;
        }
        let Some(first) = self.quads(backend, deadline).await?.into_iter().find(|q| quad_area(q) > 0.0) else {
            return Ok(Err(Pending::Invisible));
        };
        self.animation_frame(deadline).await;
        let Some(second) = self.quads(backend, deadline).await?.into_iter().find(|q| quad_area(q) > 0.0) else {
            return Ok(Err(Pending::Invisible));
        };
        if !same_quad(&first, &second) {
            return Ok(Err(Pending::Moving));
        }
        let (vw, vh, scroll) = self.viewport(deadline).await?;
        // The visible area: the viewport, and inside a frame also the frame's
        // own box (a frame clips its document).
        let [cl, ct, cr, cb] = self.frame_clip(backend, deadline).await?.unwrap_or([0.0, 0.0, vw, vh]);
        let xs = [second[0], second[2], second[4], second[6]];
        let ys = [second[1], second[3], second[5], second[7]];
        let (x0, x1) =
            (xs.iter().copied().fold(f64::MAX, f64::min).max(0.0).max(cl), xs.iter().copied().fold(f64::MIN, f64::max).min(vw).min(cr));
        let (y0, y1) =
            (ys.iter().copied().fold(f64::MAX, f64::min).max(0.0).max(ct), ys.iter().copied().fold(f64::MIN, f64::max).min(vh).min(cb));
        if x1 - x0 < 1.0 || y1 - y0 < 1.0 {
            return Ok(Err(Pending::Invisible));
        }
        Ok(Ok((((x0 + x1) / 2.0, (y0 + y1) / 2.0), second, scroll)))
    }

    /// Visible viewport size and the layout viewport's scroll offset, in CSS
    /// pixels.
    async fn viewport(&self, deadline: Instant) -> Res<(f64, f64, (f64, f64))> {
        let m = self.page("Page.getLayoutMetrics", json!({}), deadline).await?;
        let v = &m["cssVisualViewport"];
        let l = &m["cssLayoutViewport"];
        Ok((
            v["clientWidth"].as_f64().unwrap_or(1280.0),
            v["clientHeight"].as_f64().unwrap_or(720.0),
            (l["pageX"].as_f64().unwrap_or(0.0), l["pageY"].as_f64().unwrap_or(0.0)),
        ))
    }

    /// Let the browser catch up with the page's layout before pointer input,
    /// when the tab has out-of-process frames (S4b).
    ///
    /// With such frames, Chrome decides in the browser process which document
    /// a pointer event goes to, from hit-test data each rendered frame brings.
    /// Right after a document with out-of-process frames loads, that data can
    /// lag behind the page: measured on the frames fixture under four
    /// parallel browsers, 39 of 192 clicks lost their press (the move and the
    /// release arrived, the press reached no document) or all their input,
    /// although every frame session was ready. Waiting two rendering frames
    /// (the second ends after a frame drawn with current layout) brought that
    /// to 0 of 384, at about 13 ms (p50); one frame left 3 of 192. A loss is
    /// still caught by the guard and answered as `outcome_unknown`, so this
    /// improves reliability, not honesty. Pages without such frames send all
    /// input to one document and lose none (0 of 48), so they skip the wait.
    async fn pointer_barrier(&self, deadline: Instant) {
        if self.state.with(|s| s.frames.children.is_empty() && s.frames.refused == 0) {
            return;
        }
        self.animation_frame(deadline).await;
        self.animation_frame(deadline).await;
    }

    /// Wait for one rendering frame; bounded, because throttled pages may not paint.
    async fn animation_frame(&self, deadline: Instant) {
        let Ok(ctx) = self.world(deadline).await else { return };
        let d = (Instant::now() + Duration::from_millis(100)).min(deadline);
        let _ = self
            .page(
                "Runtime.evaluate",
                json!({"expression": "new Promise(r => requestAnimationFrame(() => r(true)))", "contextId": ctx, "awaitPromise": true, "returnByValue": true}),
                d,
            )
            .await;
    }

    /// Hit test at `pt`. `None` when the target (or its descendant or label)
    /// receives the pointer; `Some(Null)` when no element is there; otherwise
    /// a description of what covers it.
    ///
    /// A target in an out-of-process frame is tested level by level (S4b):
    /// in each document above it the point must land on the `<iframe>` that
    /// leads to it, so something in the embedding page covering the frame
    /// (ancestor occlusion) is caught like a cover over the element; the
    /// point is then mapped into the frame and tested there. Same-process
    /// frames are searched through by the browser in one test.
    async fn hit_test(
        &self,
        backend: i64,
        pt: (f64, f64),
        scroll: (f64, f64),
        idx: &PageIndex,
        loader: &str,
        deadline: Instant,
    ) -> Res<Option<Value>> {
        let Some(route) = self.route(backend) else { return Ok(Some(Value::Null)) };
        let Some(chain) = self.session_chain(&route.sid) else { return Ok(Some(Value::Null)) };
        let (mut sid, mut vp, mut scroll) = (self.sid.clone(), pt, scroll);
        for c in &chain {
            let Some((raw, frame)) = self.hit_at(&sid, vp, scroll, deadline).await? else { return Ok(Some(Value::Null)) };
            let owner = self.page_in(&c.parent_sid, "DOM.getFrameOwner", json!({"frameId": c.frame_id}), deadline).await;
            let owner = match owner {
                Ok(o) => o["backendNodeId"].as_i64(),
                Err(CdpError::Protocol { .. }) => None,
                Err(e) => return Err(e.into()),
            };
            if owner != Some(raw) {
                return Ok(Some(self.describe_occluder(idx, loader, self.key_at(&sid, &frame, raw))));
            }
            let ((ox, oy), k) = self.frame_step(c, deadline).await?;
            vp = ((vp.0 - ox) / k, (vp.1 - oy) / k);
            scroll = self.scroll_of(&c.sid, deadline).await?;
            sid = c.sid.clone();
        }
        let Some((hit_raw, hit_frame)) = self.hit_at(&sid, vp, scroll, deadline).await? else { return Ok(Some(Value::Null)) };
        if hit_raw == route.raw {
            return Ok(None);
        }
        // Something of another document at the point (the embedding page over
        // a same-process frame, or a frame over the element): it covers it.
        if self.frame_of_slot(route.slot).as_deref() != Some(hit_frame.as_str()) {
            return Ok(Some(self.describe_occluder(idx, loader, self.key_at(&sid, &hit_frame, hit_raw))));
        }
        let ctx = self.world_in(route.slot, deadline).await?;
        let obj = match self
            .page_in(
                &sid,
                "DOM.resolveNode",
                json!({"backendNodeId": hit_raw, "executionContextId": ctx, "objectGroup": "schlub"}),
                deadline,
            )
            .await
        {
            Ok(v) => v,
            Err(CdpError::Protocol { .. }) => return Ok(Some(Value::Null)),
            Err(e) => return Err(e.into()),
        };
        let Some(hit_obj) = obj["object"]["objectId"].as_str() else { return Ok(Some(Value::Null)) };
        if self.call_on(backend, CONTAINS_FN, vec![json!({"objectId": hit_obj})], deadline).await? == Some(Value::Bool(true)) {
            return Ok(None);
        }
        Ok(Some(self.describe_occluder(idx, loader, self.key_at(&sid, &hit_frame, hit_raw))))
    }

    /// The nearest meaningful element around a covering node, with a ref when it
    /// has one, so the agent can dismiss it.
    fn describe_occluder(&self, idx: &PageIndex, loader: &str, hit: Option<i64>) -> Value {
        let Some(mut i) = hit.and_then(|h| idx.by_backend(h)) else { return json!({"source": "untrusted_page"}) };
        loop {
            let n = &idx.nodes[i];
            let meaningful = !n.ignored
                && n.backend.is_some()
                && (INTERACTIVE.contains(&n.role.as_str())
                    || matches!(n.role.as_str(), "dialog" | "alertdialog" | "banner" | "contentinfo" | "navigation" | "alert" | "status")
                    || (STRUCTURE.contains(&n.role.as_str()) && !n.name.is_empty()));
            if meaningful {
                let r = self.refs.lock().expect("refs poisoned").alias(
                    loader,
                    n.backend.expect("checked"),
                    &n.role,
                    &n.name,
                    idx.context(i),
                    idx.subtree.as_ref().map(|s| s.backend),
                );
                return json!({"ref": r, "role": n.role, "name": truncate(&n.name, 80), "source": "untrusted_page"});
            }
            match n.parent {
                Some(p) => i = p,
                None => return json!({"source": "untrusted_page"}),
            }
        }
    }

    /// Final checks immediately before input: same document, still attached, page
    /// still on a permitted origin, nothing blocking.
    async fn revalidate(&self, target: &Target, deadline: Instant) -> Res<()> {
        self.check_alive().map_err(|e| e.phase("dispatch"))?;
        // Still the tab in front, with no switch under way (D14, S4b).
        self.check_input().map_err(|e| e.phase("dispatch"))?;
        if self.current_loader().as_deref() != Some(target.loader.as_str()) || !self.in_top_document(target.backend, deadline).await? {
            return Err(BrowserError::new(ErrorCode::StaleRef, "The page changed just before the action. Observe again.").phase("dispatch"));
        }
        let url = self.state.with(|s| s.url.clone());
        if !self.policy.allows(&url) {
            return Err(BrowserError::new(ErrorCode::Denied, "The page is no longer on an allowed site.").phase("dispatch"));
        }
        // A target inside a frame: the frame's document must be on a site
        // allowed as a frame or page (S5: never a resource-only origin). A frame on another site can only have loaded through the
        // browser-wide request policy; a document without a network address
        // (`about:srcdoc`, `about:blank`) belongs to the page that wrote it;
        // anything else (`data:`, `blob:`) is refused.
        let slot = super::frames::slot_of(target.backend);
        if slot != 0 {
            let frame_url = self.state.with(|s| s.frames.doc(slot).map(|d| d.url.clone())).unwrap_or_default();
            let local = frame_url == "about:srcdoc" || frame_url == "about:blank";
            if !local && !self.policy.allows_as(&frame_url, crate::policy::Access::Frame) {
                return Err(
                    BrowserError::new(ErrorCode::Denied, "The frame holding the target is not on an allowed site.").phase("dispatch")
                );
            }
        }
        Ok(())
    }

    /// Run `send` with the dispatch guard armed on the target (module comment,
    /// step 3). Samples the expectation, then marks the dispatch boundary.
    /// Answers whether the input provably reached the target ([`Done::delivered`]):
    /// the guard judged the press there and stopped nothing.
    async fn guarded<'a, F, Fut>(
        &'a self,
        r: &Ready,
        types: &[&str],
        proof: Proof,
        mark: &Gate<'_>,
        deadline: Instant,
        send: F,
    ) -> Res<bool>
    where
        F: FnOnce(&'a Session) -> Fut,
        Fut: std::future::Future<Output = Res<()>>,
    {
        self.pointer_barrier(deadline).await;
        // The sample comes first and the target is revalidated after it, so the
        // identity checks still run immediately before the input.
        mark.sample(self, deadline).await?;
        self.revalidate(&r.t, deadline).await?;
        let expect = r.info.get("sig").cloned().unwrap_or(Value::Null);
        self.note_guard(&r.t);
        let armed = self
            .call_on(
                r.t.backend,
                GUARD_FN,
                vec![
                    json!({"value": types}),
                    json!({"value": expect}),
                    json!({"value": guard_point(r)}),
                    json!({"value": guard_ms(deadline)}),
                ],
                deadline,
            )
            .await?;
        if armed != Some(Value::Bool(true)) {
            // It answered without arming anything: no guard is left to read.
            self.state.quietly(|s| s.guard_unread = None);
        }
        if armed == Some(json!("changed")) {
            // The element now reads differently (e.g. a recycled row now shows
            // another item). Nothing was sent: check again from the start.
            let mut e =
                BrowserError::new(ErrorCode::NotActionable, "The target kept changing before it could be used.").phase("actionability");
            e.retry = true;
            return Err(e);
        }
        if armed != Some(Value::Bool(true)) {
            return Err(
                BrowserError::new(ErrorCode::StaleRef, "The target was removed just before the action. Observe again.").phase("dispatch")
            );
        }
        mark.mark();
        let sent = send(self).await;
        // The tab closed in answer to the input (a "Close" button): there is
        // no guard left to read. `act` answers that as sent, not verified.
        let closed = |me: &Self| {
            let why = me.state.with(|s| s.lost_reason.unwrap_or("closed"));
            BrowserError::tab_closed(format!("Tab {} {why} after the input was sent.", me.handle)).phase("dispatch")
        };
        if self.state.with(|s| s.lost) || matches!(&sent, Err(e) if e.code == ErrorCode::TabClosed) {
            return Err(closed(self));
        }
        let guard = self.read_guard(&r.t, deadline).await;
        sent?;
        let g = match guard {
            GuardRead::Read(g) => g,
            // The document was replaced (a link or form navigated): the guard
            // went with it, and nothing after the navigation was judged.
            GuardRead::Gone => return Ok(false),
            GuardRead::Closed => return Err(closed(self)),
            GuardRead::Failed => {
                let until = deadline.min(Instant::now() + CLOSE_REPORT_WAIT);
                let closing = super::session::wait_state(&self.state, until, |_| false).await;
                if matches!(&closing, Err(e) if e.code == ErrorCode::TabClosed) {
                    return Err(closed(self));
                }
                return Err(BrowserError::new(
                    ErrorCode::OutcomeUnknown,
                    "Schlub could not confirm where the input landed. Check the page before retrying.",
                )
                .phase("dispatch"));
            }
        };
        let n = |k: &str| g[k].as_u64().unwrap_or(0);
        if n("blocked") > 0 {
            // Proof that nothing reached the page: the guard's listeners ran
            // before every page listener (installed at document creation) and
            // stopped every event Schlub sent, including the move that brings
            // the pointer over the target and the boundary events it causes (a
            // hover the page reacted to is an effect), and judged every one of
            // them (`Proof::Complete`, none expired). Then the input was
            // effectively never sent, and checking again is as safe as before
            // the first attempt.
            if proof == Proof::Complete
                && g["first"] == true
                && g["aimed"] == true
                && n("seen") > 0
                && n("hits") == 0
                && n("passed") == 0
                && n("late") == 0
                && n("blocked") == n("seen")
            {
                mark.clear();
                let mut e = BrowserError::new(ErrorCode::NotActionable, "The target kept moving or changing at the moment of input.")
                    .phase("actionability")
                    .detail(json!({"guard": g}));
                e.retry = true;
                return Err(e);
            }
            return Err(BrowserError::new(
                ErrorCode::StaleRef,
                "The page changed at the last moment and the input would have reached a different element, so Schlub stopped it. Observe again before retrying.",
            )
            .phase("dispatch")
            .detail(json!({"guard": g})));
        }
        // Nothing stopped and the press itself was judged on the target: the
        // input arrived there (page listeners ran after the guard's).
        Ok(n("pressHits") > 0 && n("late") == 0)
    }

    /// The document holding node key `backend`: the session it is reached on
    /// and Schlub's isolated world there, if one was made. A target in a
    /// frame has its guard in the frame's own document (S4b), not the top one.
    fn guard_world(&self, backend: i64) -> Option<(String, i64)> {
        let route = self.route(backend)?;
        let ctx = if route.slot == 0 {
            self.state.with(|s| s.world.as_ref().map(|(_, c)| *c))
        } else {
            self.state.with(|s| s.frames.doc(route.slot).and_then(|d| d.world))
        }?;
        Some((route.sid, ctx))
    }

    /// Read and remove the dispatch guard armed for `t`, in the document
    /// that holds it.
    ///
    /// The read waits for as long as the action may still take. It used to
    /// give up after 500 ms, so input that made the page work for longer
    /// (laying out thousands of rows on a slow machine) was answered as
    /// unknown with most of the deadline left and the result already on the
    /// page (issue #28). A page that stays busy past the deadline still leaves
    /// the destination unknown, and nothing is sent again.
    async fn read_guard(&self, t: &Target, deadline: Instant) -> GuardRead {
        // Input that ended right at the deadline still gets one short read;
        // the guard outlives the deadline for it (`GUARD_EXPIRY_MARGIN_MS`).
        self.take_guard(&t.loader, t.backend, deadline.max(Instant::now() + LAST_GUARD_READ)).await
    }

    /// Read and remove the guard armed in the document `loader` that holds
    /// `backend`, waiting for a busy page until `deadline`. A verdict or proof
    /// that the guard is gone also clears `guard_unread`.
    ///
    /// Waiting ends early on anything after which no answer can come:
    /// - the tab closed or crashed;
    /// - the document was replaced, and its guard with it;
    /// - a dialog is open. It pauses the page, so the guard stays unread until
    ///   the dialog is answered. This includes one that was open before the
    ///   read began (a click whose handler calls `alert`).
    async fn take_guard(&self, loader: &str, backend: i64, deadline: Instant) -> GuardRead {
        let read = match self.guard_world(backend) {
            Some((sid, ctx)) => self.guard_reply(loader, backend, &sid, ctx, deadline).await,
            None => GuardRead::Gone,
        };
        if !matches!(read, GuardRead::Failed) {
            self.state.quietly(|s| s.guard_unread = None);
        }
        read
    }

    async fn guard_reply(&self, loader: &str, backend: i64, sid: &str, ctx: i64, deadline: Instant) -> GuardRead {
        let replaced = || {
            self.current_loader().as_deref() != Some(loader)
                || self.guard_world(backend).as_ref().map(|(s, c)| (s.as_str(), *c)) != Some((sid, ctx))
        };
        let mut rx = self.state.subscribe();
        let no_answer_will_come = async {
            loop {
                rx.borrow_and_update();
                let (lost, dialog) = self.state.with(|s| (s.lost, s.dialog.is_some()));
                if lost {
                    return GuardRead::Closed;
                }
                if replaced() {
                    return GuardRead::Gone;
                }
                // A closed state channel is the browser going away: the read
                // itself reports that.
                if dialog || rx.changed().await.is_err() {
                    return GuardRead::Failed;
                }
            }
        };
        let params = json!({"expression": GUARD_READ, "contextId": ctx, "returnByValue": true});
        let reply = tokio::select! {
            // The answer first: a verdict that arrived together with a
            // navigation or a dialog is still the verdict. So the connection is
            // asked directly; `page_in_raw` may prefer the dialog.
            biased;
            r = self.conn.call("Runtime.evaluate", params, Some(sid), deadline) => r,
            why = no_answer_will_come => return why,
        };
        match reply {
            Ok(r) => {
                let v = r["result"]["value"].clone();
                if v.is_null() { GuardRead::Gone } else { GuardRead::Read(v) }
            }
            // The browser fails calls on a session that detaches before the
            // registry has recorded the loss: for the tab's own session that
            // is the tab closing. A frame's session detaching is its document
            // going away (the frame navigated or was removed): like any
            // replaced document, the guard went with it.
            // The whole browser going away is told apart by `act`.
            Err(_) if self.conn.is_closed() => GuardRead::Closed,
            Err(CdpError::Detached) if sid == self.sid => GuardRead::Closed,
            Err(CdpError::Detached) => GuardRead::Gone,
            // A context that went away with its document is expected after a
            // navigating click; anything else leaves the guard's verdict, and
            // so the input's destination, unknown.
            Err(_) if replaced() => GuardRead::Gone,
            Err(_) => GuardRead::Failed,
        }
    }

    /// Record a guard as armed and unread, before the call that arms it: an
    /// action cancelled or abandoned from here on leaves the record behind,
    /// and the next action removes the guard before it sends anything.
    fn note_guard(&self, t: &Target) {
        self.state.quietly(|s| s.guard_unread = Some((t.loader.clone(), t.backend)));
    }

    /// A guard that was never read (the page stayed busy past the deadline, or
    /// the action was cancelled first) may still be armed in its document;
    /// remove it before any further input, which it would otherwise judge (or
    /// stop). Nothing has been sent yet, so a page that does not answer before
    /// the deadline is reported without an effect.
    async fn disarm_unread_guard(&self, deadline: Instant) -> Res<()> {
        let Some((loader, backend)) = self.state.with(|s| s.guard_unread.clone()) else { return Ok(()) };
        match self.take_guard(&loader, backend, deadline).await {
            // Gone with its document (top or frame): nothing left to remove.
            GuardRead::Read(_) | GuardRead::Gone => Ok(()),
            GuardRead::Closed | GuardRead::Failed => {
                // A tab that closed or a dialog that opened meanwhile says so
                // itself; neither is a page that does not respond.
                self.check_alive().map_err(|e| e.phase("actionability"))?;
                Err(BrowserError::new(
                    ErrorCode::NotActionable,
                    "The page is not responding, so no input was sent. Wait or reload the page.",
                )
                .phase("actionability"))
            }
        }
    }

    /// Let the page settle after input sent inside an action, and record the
    /// instant the settle was measured from (`input_settled_from`), so the
    /// answer's own settle is measured from it too: free when the page went
    /// quiet, and at once at its bound when it did not, instead of waiting a
    /// second full bound (review of the pre-S6 branch: a busy page paid 1.5 s
    /// twice after scroll-to).
    async fn settle_input(&self, deadline: Instant) -> bool {
        let start = Instant::now();
        let ok = self.settle_since(start, deadline).await;
        self.state.quietly(|s| s.input_settled_from = Some(start));
        ok
    }

    // ---- input primitives ---------------------------------------------------------

    async fn mouse(&self, params: Value, deadline: Instant) -> Res<()> {
        self.page("Input.dispatchMouseEvent", params, deadline).await.map(|_| ()).map_err(|e| dispatch_err(e.into()))
    }

    /// Press and release `count` times (2 = double click), never leaving a
    /// button held down if a release fails.
    async fn mouse_click(&self, (x, y): (f64, f64), button: MouseButton, mods: Modifiers, count: u32, deadline: Instant) -> Res<()> {
        let m = mods.bits();
        let bit = button_bit(button);
        self.mouse(json!({"type": "mouseMoved", "x": x, "y": y, "modifiers": m}), deadline).await?;
        for n in 1..=count {
            self.mouse(
                json!({"type": "mousePressed", "x": x, "y": y, "button": button.as_str(), "buttons": bit, "clickCount": n, "modifiers": m}),
                deadline,
            )
            .await?;
            let release =
                json!({"type": "mouseReleased", "x": x, "y": y, "button": button.as_str(), "buttons": 0, "clickCount": n, "modifiers": m});
            if let Err(e) = self.mouse(release.clone(), deadline).await {
                self.release_safely(release).await;
                return Err(e);
            }
        }
        Ok(())
    }

    async fn release_safely(&self, release: Value) {
        if !self.conn.is_closed() {
            let _ = self.page("Input.dispatchMouseEvent", release, Instant::now() + Duration::from_millis(500)).await;
        }
    }

    async fn tap(&self, (x, y): (f64, f64), deadline: Instant) -> Res<()> {
        self.page("Input.dispatchTouchEvent", json!({"type": "touchStart", "touchPoints": [{"x": x, "y": y}]}), deadline)
            .await
            .map_err(|e| dispatch_err(e.into()))?;
        self.page("Input.dispatchTouchEvent", json!({"type": "touchEnd", "touchPoints": []}), deadline)
            .await
            .map(|_| ())
            .map_err(|e| dispatch_err(e.into()))
    }

    /// A pointer sequence at fractions of the target's box (its bounding box at
    /// the actionability check).
    async fn pointer_steps(&self, quad: &[f64; 8], steps: &[PointerStep], deadline: Instant) -> Res<()> {
        let (x0, y0, x1, y1) = bbox(quad);
        let mut buttons = 0u32;
        let mut last = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
        for s in steps {
            let (x, y) = (x0 + (x1 - x0) * s.x, y0 + (y1 - y0) * s.y);
            last = (x, y);
            let p = match s.kind {
                // A move while a button is held names it, as real input does
                // (Chromium's drag detection relies on it).
                PointerKind::Move => {
                    let held =
                        [MouseButton::Left, MouseButton::Right, MouseButton::Middle].into_iter().find(|b| buttons & button_bit(*b) != 0);
                    json!({"type": "mouseMoved", "x": x, "y": y, "button": held.map_or("none", MouseButton::as_str), "buttons": buttons})
                }
                PointerKind::Down => {
                    buttons |= button_bit(s.button);
                    json!({"type": "mousePressed", "x": x, "y": y, "button": s.button.as_str(), "buttons": buttons, "clickCount": 1})
                }
                PointerKind::Up => {
                    buttons &= !button_bit(s.button);
                    json!({"type": "mouseReleased", "x": x, "y": y, "button": s.button.as_str(), "buttons": buttons, "clickCount": 1})
                }
            };
            if let Err(e) = self.mouse(p, deadline).await {
                if buttons != 0 {
                    self.release_safely(
                        json!({"type": "mouseReleased", "x": last.0, "y": last.1, "button": "left", "buttons": 0, "clickCount": 1}),
                    )
                    .await;
                }
                return Err(e);
            }
        }
        // Never leave a button held at the end of a sequence.
        if buttons != 0 {
            self.mouse(
                json!({"type": "mouseReleased", "x": last.0, "y": last.1, "button": "left", "buttons": 0, "clickCount": 1}),
                deadline,
            )
            .await?;
        }
        Ok(())
    }

    async fn key_event(&self, kind: &str, k: &KeyDef, mods: u8, text: bool, commands: &[&str], deadline: Instant) -> Res<()> {
        let mut p = json!({"type": kind, "key": k.key, "code": k.code, "windowsVirtualKeyCode": k.key_code, "modifiers": mods});
        if text && let Some(t) = &k.text {
            p["text"] = json!(t);
            p["unmodifiedText"] = json!(t);
        }
        if !commands.is_empty() {
            p["commands"] = json!(commands);
        }
        self.page("Input.dispatchKeyEvent", p, deadline).await.map(|_| ()).map_err(|e| dispatch_err(e.into()))
    }

    /// Press one chord: key down (with text when it types), key up.
    async fn press(&self, c: &Chord, deadline: Instant) -> Res<()> {
        let mods = c.bits();
        // Text is produced only without command modifiers (Control/Alt/Meta).
        let types = c.key.text.is_some() && !(c.control || c.alt || c.meta);
        let commands: Vec<&str> = c.command().into_iter().collect();
        self.key_event(if types { "keyDown" } else { "rawKeyDown" }, &c.key, mods, types, &commands, deadline).await?;
        self.key_event("keyUp", &c.key, mods, false, &[], deadline).await
    }

    // ---- text ---------------------------------------------------------------------

    /// Focus the target and confirm it (or something inside it) has focus.
    async fn focus_target(&self, t: &Target, deadline: Instant) -> Res<()> {
        self.node_call("DOM.focus", json!({}), t.backend, deadline).await.map_err(|e| dispatch_err(e.into()))?;
        if self.call_on(t.backend, FOCUSED_FN, vec![], deadline).await? != Some(Value::Bool(true)) {
            return Err(BrowserError::new(
                ErrorCode::OutcomeUnknown,
                "The field did not keep focus, so no text was typed. Check the page.",
            )
            .phase("dispatch"));
        }
        Ok(())
    }

    /// Arm the guard for keyboard input on an editable target.
    async fn arm_keys(&self, t: &Target, deadline: Instant) -> Res<()> {
        self.note_guard(t);
        let armed = self
            .call_on(
                t.backend,
                GUARD_FN,
                vec![json!({"value": KEY_EVENTS}), json!({"value": null}), json!({"value": null}), json!({"value": guard_ms(deadline)})],
                deadline,
            )
            .await?;
        if armed != Some(Value::Bool(true)) {
            // As in `guarded`: nothing was armed, so nothing is left to read.
            self.state.quietly(|s| s.guard_unread = None);
            return Err(
                BrowserError::new(ErrorCode::StaleRef, "The target was removed just before the action. Observe again.").phase("dispatch")
            );
        }
        Ok(())
    }

    /// Read the keyboard guard back. Answers whether the keys provably went to
    /// the target (the guard read back and stopped nothing).
    async fn check_guard(&self, t: &Target, deadline: Instant) -> Res<bool> {
        match self.read_guard(t, deadline).await {
            GuardRead::Read(g) if g["blocked"].as_u64().unwrap_or(0) > 0 => Err(BrowserError::new(
                ErrorCode::OutcomeUnknown,
                "Focus moved to another element while typing, so Schlub stopped the input there. Part of the text may have been entered. Check the field.",
            )
            .phase("dispatch")
            .detail(json!({"guard": g}))),
            GuardRead::Failed => Err(BrowserError::new(
                ErrorCode::OutcomeUnknown,
                "Schlub could not confirm where the keys landed. Check the field before retrying.",
            )
            .phase("dispatch")),
            GuardRead::Read(_) => Ok(true),
            GuardRead::Gone => Ok(false),
            GuardRead::Closed => Err(BrowserError::tab_closed(format!("Tab {} closed after the input was sent.", self.handle)).phase("dispatch")),
        }
    }

    /// Replace the field's content with `text` (empty clears it).
    async fn fill(&self, sel: &Selector, text: &str, mark: &Gate<'_>, deadline: Instant) -> Res<Done> {
        let r = self.ready(sel, Need::Edit, deadline).await?;
        let content = r.info["edit"] == "content";
        mark.sample(self, deadline).await?;
        self.revalidate(&r.t, deadline).await?;
        // Focus already changes page state (focus handlers can run).
        mark.mark();
        self.focus_target(&r.t, deadline).await?;
        self.arm_keys(&r.t, deadline).await?;
        let sent = async {
            if self.call_on(r.t.backend, SELECT_ALL_FN, vec![], deadline).await? != Some(Value::String("ok".into())) {
                let a = char_key('a').expect("letter").0;
                self.press(&Chord { alt: false, control: true, meta: false, shift: false, key: a }, deadline).await?;
            }
            if text.is_empty() {
                let del = parse_chord("Delete").expect("named key");
                self.press(&del, deadline).await
            } else {
                self.page("Input.insertText", json!({"text": text}), deadline).await.map(|_| ()).map_err(|e| dispatch_err(e.into()))
            }
        }
        .await;
        let keys_arrived = self.check_guard(&r.t, deadline).await?;
        sent?;
        let value = self.call_on(r.t.backend, VALUE_FN, vec![], deadline).await?;
        if is_secret(&value) {
            return Ok(protected_entry(r.t, keys_arrived));
        }
        let actual = value.as_ref().and_then(Value::as_str).unwrap_or_default();
        let matches = if content { actual.trim_end_matches('\n') == text } else { actual == text };
        let mut warnings = Vec::new();
        if !matches {
            warnings.push(Warning::new(
                "value_changed",
                "The field holds a different value than the text sent (the site may have reformatted or rejected it).",
            ));
        }
        Ok(Done {
            target: Some(r.t),
            dispatched: true,
            delivered: keys_arrived,
            self_check: Some(matches),
            evidence: value_evidence(matches, actual, text),
            warnings,
        })
    }

    /// Type text at the end of the field, key by key (characters no key produces,
    /// such as most non-Latin text and emoji, are inserted as composed text).
    async fn type_text(&self, sel: &Selector, text: &str, mark: &Gate<'_>, deadline: Instant) -> Res<Done> {
        let r = self.ready(sel, Need::Edit, deadline).await?;
        mark.sample(self, deadline).await?;
        self.revalidate(&r.t, deadline).await?;
        mark.mark();
        self.focus_target(&r.t, deadline).await?;
        let before_value = self.call_on(r.t.backend, VALUE_FN, vec![], deadline).await?;
        if is_secret(&before_value) {
            // A protected field is typed into but never read: no comparison.
            return self.type_protected(&r.t, text, deadline).await;
        }
        let before =
            self.call_on(r.t.backend, VALUE_FN, vec![], deadline).await?.and_then(|v| v.as_str().map(str::to_string)).unwrap_or_default();
        let _ = self.call_on(r.t.backend, CARET_END_FN, vec![], deadline).await?;
        self.arm_keys(&r.t, deadline).await?;
        let sent = async {
            for c in text.chars() {
                match char_key(c) {
                    Some((k, shift)) => {
                        let chord = Chord { alt: false, control: false, meta: false, shift, key: k };
                        self.press(&chord, deadline).await?;
                    }
                    None => {
                        self.page("Input.insertText", json!({"text": c.to_string()}), deadline)
                            .await
                            .map_err(|e| dispatch_err(e.into()))?;
                    }
                }
            }
            Ok::<(), BrowserError>(())
        }
        .await;
        let keys_arrived = self.check_guard(&r.t, deadline).await?;
        sent?;
        let after =
            self.call_on(r.t.backend, VALUE_FN, vec![], deadline).await?.and_then(|v| v.as_str().map(str::to_string)).unwrap_or_default();
        let content = r.info["edit"] == "content";
        let expected = format!("{before}{text}");
        let matches = if content { after.trim_end_matches('\n') == expected.trim_end_matches('\n') } else { after == expected };
        let mut warnings = Vec::new();
        if !matches {
            warnings.push(Warning::new(
                "value_changed",
                "The field does not end with exactly the typed text (the site may have reformatted, filtered or completed it).",
            ));
        }
        Ok(Done {
            target: Some(r.t),
            dispatched: true,
            delivered: keys_arrived,
            self_check: Some(matches),
            evidence: value_evidence(matches, &after, &expected),
            warnings,
        })
    }

    /// `type` into a protected field: the same keys, with the guard, but the
    /// field is never read, before or after.
    async fn type_protected(&self, t: &Target, text: &str, deadline: Instant) -> Res<Done> {
        let _ = self.call_on(t.backend, CARET_END_FN, vec![], deadline).await?;
        self.arm_keys(t, deadline).await?;
        let sent = async {
            for c in text.chars() {
                match char_key(c) {
                    Some((k, shift)) => self.press(&Chord { alt: false, control: false, meta: false, shift, key: k }, deadline).await?,
                    None => {
                        self.page("Input.insertText", json!({"text": c.to_string()}), deadline)
                            .await
                            .map_err(|e| dispatch_err(e.into()))?;
                    }
                }
            }
            Ok::<(), BrowserError>(())
        }
        .await;
        let keys_arrived = self.check_guard(t, deadline).await?;
        sent?;
        Ok(protected_entry(t.clone(), keys_arrived))
    }

    /// Press a key or chord, on the target (focused first) or on whatever has focus.
    async fn key(&self, sel: Option<&Selector>, chord: &str, mark: &Gate<'_>, deadline: Instant) -> Res<Done> {
        let c = parse_chord(chord).map_err(|m| BrowserError::new(ErrorCode::InvalidRequest, m).phase("validate"))?;
        let target = match sel {
            Some(sel) => {
                let r = self.ready(sel, Need::Visible, deadline).await?;
                // Enter and Space open a colour field's picker as a press does.
                if matches!(c.key.key.as_str(), "Enter" | " ") {
                    self.refuse_picker(&r.t, deadline).await?;
                }
                mark.sample(self, deadline).await?;
                self.revalidate(&r.t, deadline).await?;
                mark.mark();
                self.focus_target(&r.t, deadline).await?;
                self.arm_keys(&r.t, deadline).await?;
                Some(r.t)
            }
            None => {
                self.check_alive().map_err(|e| e.phase("dispatch"))?;
                self.check_input().map_err(|e| e.phase("dispatch"))?;
                mark.cross(self, deadline).await?;
                None
            }
        };
        let sent = self.press(&c, deadline).await;
        // Keys sent to whatever has focus are not guarded: arrival unproven.
        let delivered = match &target {
            Some(t) => self.check_guard(t, deadline).await?,
            None => false,
        };
        sent?;
        Ok(Done::sent(target, json!({"kind": "dispatch", "input": "key", "key": chord}), delivered))
    }

    // ---- form controls ------------------------------------------------------------

    /// Set a checkbox, radio button or switch to `want`. Does nothing (and sends
    /// nothing) when it is already in that state.
    async fn check(&self, sel: &Selector, want: bool, mark: &Gate<'_>, deadline: Instant) -> Res<Done> {
        let (t, _) = self.resolve(sel, deadline).await.map_err(|e| e.phase("resolve"))?;
        let st = self.call_on(t.backend, CHECK_STATE_FN, vec![], deadline).await?.unwrap_or(Value::Null);
        let state = &st["state"];
        if state.is_null() {
            return Err(
                BrowserError::new(ErrorCode::NotActionable, "The target is not a checkbox, radio button or switch.").phase("actionability")
            );
        }
        if *state == Value::Bool(want) {
            return Ok(Done {
                target: Some(t),
                dispatched: false,
                delivered: false,
                self_check: Some(true),
                evidence: json!({"kind": "checked", "checked": want, "already": true}),
                warnings: Vec::new(),
            });
        }
        if !want && st["radio"] == true {
            return Err(BrowserError::new(
                ErrorCode::NotActionable,
                "A radio button cannot be unchecked directly. Check another option in its group instead.",
            )
            .phase("actionability"));
        }
        let r = self.ready(sel, Need::Pointer, deadline).await?;
        self.guarded(&r, POINTER_EVENTS, Proof::Complete, mark, deadline, |s| {
            s.mouse_click(r.pt, MouseButton::Left, Modifiers::default(), 1, deadline)
        })
        .await?;
        self.settle_input(deadline).await;
        // The control's own state read back proves arrival (or the error below).
        let now = self.call_on(r.t.backend, CHECK_STATE_FN, vec![], deadline).await?.unwrap_or(Value::Null);
        if now["state"] != Value::Bool(want) {
            return Err(BrowserError::new(
                ErrorCode::OutcomeUnknown,
                format!(
                    "The click was sent, but the control is still {}. Check the page before trying again.",
                    if want { "unchecked" } else { "checked" }
                ),
            )
            .phase("verify"));
        }
        Ok(Done {
            target: Some(r.t),
            dispatched: true,
            delivered: true,
            self_check: Some(true),
            evidence: json!({"kind": "checked", "checked": want}),
            warnings: Vec::new(),
        })
    }

    /// Choose options: a native `<select>` by option value or label, or one
    /// option of an ARIA listbox by its exact name (clicked like a user would).
    async fn select(&self, sel: &Selector, values: &[String], mark: &Gate<'_>, deadline: Instant) -> Res<Done> {
        let (t, _) = self.resolve(sel, deadline).await.map_err(|e| e.phase("resolve"))?;
        let plan = self.call_on(t.backend, SELECT_PLAN_FN, vec![json!({"value": values})], deadline).await?.unwrap_or(Value::Null);
        if plan["native"] == true {
            if let Some(err) = plan["error"].as_str() {
                let v = plan["value"].as_str().unwrap_or_default();
                let msg = match err {
                    "missing" => format!("The list has no option with value or label {v:?}."),
                    "ambiguous" => format!("Several options match {v:?}. Use the option's value instead."),
                    _ => format!("The option {v:?} is disabled."),
                };
                return Err(BrowserError::new(ErrorCode::NotFound, msg).phase("resolve"));
            }
            if values.len() > 1 && plan["multiple"] != true {
                return Err(BrowserError::new(ErrorCode::NotActionable, "This list allows only one choice.").phase("actionability"));
            }
            if plan["same"] == true {
                return Ok(Done {
                    target: Some(t),
                    dispatched: false,
                    delivered: false,
                    self_check: Some(true),
                    evidence: json!({"kind": "selected", "values": values, "already": true}),
                    warnings: Vec::new(),
                });
            }
            let r = self.ready(sel, Need::Visible, deadline).await?;
            mark.sample(self, deadline).await?;
            self.revalidate(&r.t, deadline).await?;
            mark.mark();
            let _ = self.node_call("DOM.focus", json!({}), r.t.backend, deadline).await;
            // The options may have changed since the plan (while waiting for
            // actionability, or in a focus handler): the values are resolved
            // again at the moment of applying, never by the planned positions.
            let applied = self.call_on(r.t.backend, SELECT_APPLY_FN, vec![json!({"value": values})], deadline).await?;
            let applied = applied.unwrap_or(Value::Null);
            if let Some(err) = applied["error"].as_str() {
                let v = applied["value"].as_str().unwrap_or_default();
                return Err(BrowserError::new(
                    ErrorCode::StaleRef,
                    format!(
                        "The list's options changed just before the choice ({v:?} is now {err}), so nothing was selected. Observe the list again."
                    ),
                )
                .phase("dispatch"));
            }
            if applied["applied"] != true {
                return Err(
                    BrowserError::new(ErrorCode::StaleRef, "The list went away just before the choice. Observe again.").phase("dispatch")
                );
            }
            self.settle_input(deadline).await;
            let ok = self
                .call_on(r.t.backend, SELECTED_MATCH_FN, vec![json!({"value": values})], deadline)
                .await?
                .is_some_and(|v| v["ok"] == true);
            let mut warnings = Vec::new();
            if !ok {
                warnings.push(Warning::new(
                    "value_changed",
                    "The list shows a different choice than the one made (the site may have changed it).",
                ));
            }
            // The choice was applied to the list itself (`applied`).
            return Ok(Done {
                target: Some(r.t),
                dispatched: true,
                delivered: true,
                self_check: Some(ok),
                evidence: json!({"kind": "selected", "values": values, "matches": ok}),
                warnings,
            });
        }
        // ARIA listbox: click the one option with this exact name.
        if t.role != "listbox" {
            return Err(BrowserError::new(
                ErrorCode::NotActionable,
                "The target is not a list of options. For a custom dropdown, click it open, then click the option.",
            )
            .phase("actionability"));
        }
        if values.len() != 1 {
            return Err(
                BrowserError::new(ErrorCode::NotActionable, "Choose one option at a time in this kind of list.").phase("actionability")
            );
        }
        if t.node.is_none() {
            return Err(BrowserError::new(ErrorCode::NotActionable, "The list is not visible.").phase("actionability"));
        }
        let option = Selector {
            kind: crate::protocol::request::SelectorKind::Role { role: "option".into(), name: Some(values[0].clone()), has_text: None },
            within: t.r#ref.clone().map(|r| Box::new(Selector::new(crate::protocol::request::SelectorKind::Ref(r)))),
            // In the list's own document (its ref carries it).
            frame: None,
        };
        let r = self.ready(&option, Need::Pointer, deadline).await?;
        let delivered = self
            .guarded(&r, POINTER_EVENTS, Proof::Complete, mark, deadline, |s| {
                s.mouse_click(r.pt, MouseButton::Left, Modifiers::default(), 1, deadline)
            })
            .await?;
        self.settle_input(deadline).await;
        let ok = self.call_on(r.t.backend, ARIA_SELECTED_FN, vec![], deadline).await? == Some(Value::Bool(true));
        Ok(Done {
            target: Some(r.t),
            dispatched: true,
            delivered,
            self_check: Some(ok),
            evidence: json!({"kind": "selected", "values": values, "matches": ok}),
            warnings: Vec::new(),
        })
    }

    // ---- scrolling ----------------------------------------------------------------

    /// Scroll a container (or the page) by a distance, or until `to` is found.
    async fn scroll(
        &self,
        sel: Option<&Selector>,
        dx: i64,
        dy: i64,
        to: Option<&Selector>,
        mark: &Gate<'_>,
        deadline: Instant,
    ) -> Res<Done> {
        // The scroll container: the target, or the document.
        let container = match sel {
            Some(s) => Some(self.resolve(s, deadline).await.map_err(|e| e.phase("resolve"))?.0),
            None => None,
        };
        let on = |c: &Option<Target>| c.as_ref().map(|t| t.backend);
        // A handle that was given out as something that scrolls moves that and no other
        // box. If nobody can scroll that any more, it is not what its line said.
        let mut own = false;
        if let Some((t, r)) = container.as_ref().and_then(|t| Some((t, t.r#ref.as_deref()?))) {
            own = self.refs.lock().expect("refs poisoned").scrolls(r);
            if own {
                self.note_still(t.backend, deadline).await?;
            }
            if own && self.call_on(t.backend, SCROLLS_FN, vec![], deadline).await? != Some(Value::Bool(true)) {
                self.refs.lock().expect("refs poisoned").retire(r, super::refs::Retirement::Other);
                return Err(super::locate::stale(r).phase("resolve"));
            }
        }
        // How far a box moves tells how much is in it, and that can be a withheld value or
        // what one has pushed aside. With the page view no such answer measures a box: its
        // line says to which sides it still scrolls, wherever that tells nothing. Nor does a
        // search, which goes through the boxes of the page too. Only how far the page itself
        // was moved by a distance is said.
        let measured = !self.experiments.page_view || (container.is_none() && to.is_none());
        let Some(to) = to else {
            // Scrolling is this action's input, so the sample precedes it and the
            // scroll itself can be its verified effect.
            mark.cross(self, deadline).await?;
            let moved = self.scroll_by(on(&container), dx as f64, dy as f64, own, deadline).await?;
            let evidence = if measured {
                json!({"kind": "scroll", "moved": {"dx": moved["dx"], "dy": moved["dy"]}, "atEnd": moved["atEnd"]})
            } else {
                json!({"kind": "scroll"})
            };
            return Ok(Done::sent(container, evidence, true));
        };
        let unmeasured = || {
            let why = "The element did not appear while scrolling, to the end or to the step or time limit.";
            BrowserError::new(ErrorCode::NotFound, why).phase("resolve")
        };
        // What a handle for scrolling can bring into view stands in the document of its box.
        let slot = container.as_ref().filter(|_| own).and_then(|c| self.route(c.backend)).map_or(0, |r| r.slot);
        let there = self.frame_of_slot(slot).filter(|_| slot != 0).map(|id| self.state.quietly(|s| s.frames.handle(&id)));
        let in_it = (to.frame.is_none() && !to.is_ref() && there.is_some()).then(|| Selector { frame: there, ..to.clone() });
        let to = in_it.as_ref().unwrap_or(to);
        // Scroll-to-find: look, then scroll by most of a screen, until the element
        // exists, the end is reached twice (once from the top), or the deadline.
        // Without a container the page goes first; once it is exhausted, each of
        // the page's scroll containers that hides content is searched the same way
        // (a virtual list inside a fixed-height panel is the common case), so a
        // caller need not know which panel holds the element.
        let mut boxes: Vec<Option<i64>> = vec![on(&container)];
        let mut looked_for_panels = container.is_some();
        let mut current = 0usize;
        let mut steps = 0usize;
        let mut wrapped = false;
        loop {
            // By a handle for scrolling only what stands in its box is found: what is
            // elsewhere may have the same name, and another purpose.
            let of = container.as_ref().filter(|_| own).map(|c| c.backend);
            let found = match of {
                Some(of) => self.resolve_held(to, of, deadline).await,
                None => {
                    let (idx, loader) = self.index_for(to, deadline).await?;
                    self.resolve_in(&idx, &loader, to, deadline).await.map(|t| (t, Vec::new()))
                }
            };
            match found {
                Ok((t, frames)) => {
                    let in_view = match of {
                        Some(_) => self.in_sight(t.backend, false, deadline).await?,
                        None => Some(self.call_on(t.backend, IN_VIEW_FN, vec![], deadline).await? == Some(Value::Bool(true))),
                    };
                    // What a handle found on its way stays where it is, if it is in sight: a list
                    // that draws itself anew with every move would replace it again.
                    if (steps > 0 && of.is_none()) || in_view != Some(true) {
                        mark.cross(self, deadline).await?;
                        match of {
                            Some(of) => match self.bring_held(of, t.backend, &frames, deadline).await? {
                                Some(true) => {}
                                Some(false) => {
                                    let why = "The element is in this box, but no scrolling brings its middle into sight.";
                                    return Err(BrowserError::new(ErrorCode::NotFound, why).phase("verify"));
                                }
                                // Replaced in the meantime: look again.
                                None => {
                                    steps += 1;
                                    self.settle_input(deadline).await;
                                    if steps < limits::MAX_SCROLL_STEPS {
                                        continue;
                                    }
                                    return Err(unmeasured());
                                }
                            },
                            None => _ = self.call_on(t.backend, CENTER_FN, vec![], deadline).await?,
                        }
                        self.settle_input(deadline).await;
                    }
                    // Already in view without scrolling: nothing was sent.
                    let dispatched = mark.dispatched();
                    return Ok(Done {
                        target: Some(t),
                        dispatched,
                        delivered: dispatched,
                        self_check: None,
                        evidence: if measured { json!({"kind": "scrolledTo", "steps": steps}) } else { json!({"kind": "scrolledTo"}) },
                        warnings: Vec::new(),
                    });
                }
                Err(e) if e.code == ErrorCode::NotFound && !to.is_ref() => {}
                Err(e) => return Err(e.phase("resolve")),
            }
            // Stop with time to spare: running into the deadline mid-scroll would
            // turn a plain "not there" into an unknown outcome.
            if steps >= limits::MAX_SCROLL_STEPS || Instant::now() + SCROLL_SEARCH_MARGIN >= deadline {
                if !measured {
                    return Err(unmeasured());
                }
                return Err(BrowserError::new(
                    ErrorCode::NotFound,
                    "The element did not appear while scrolling, before the step or time limit. Give the action more time (timeoutMs) or a narrower container.",
                )
                .phase("resolve")
                .detail(json!({"steps": steps, "containers": boxes.len(), "searched": current + 1})));
            }
            let at = boxes[current];
            let st = self.scroll_state(at, own, deadline).await?;
            let across = st["across"] == true;
            let page = st[if across { "cw" } else { "ch" }].as_f64().unwrap_or(600.0).max(50.0);
            mark.cross(self, deadline).await?;
            let step = (page * 0.85).round();
            let moved = self.scroll_by(at, if across { step } else { 0.0 }, if across { 0.0 } else { step }, own, deadline).await?;
            steps += 1;
            if moved[if across { "dx" } else { "dy" }].as_f64().unwrap_or(0.0).abs() < 1.0 {
                if wrapped {
                    // This container is exhausted: move to the next one.
                    if !looked_for_panels {
                        looked_for_panels = true;
                        let mut panels: Vec<i64> = self.scrollers(deadline).await?.into_keys().collect();
                        panels.sort_unstable();
                        boxes.extend(panels.into_iter().map(Some));
                    }
                    current += 1;
                    wrapped = false;
                    if current >= boxes.len() {
                        if !measured {
                            return Err(unmeasured());
                        }
                        let msg = if boxes.len() > 1 {
                            "Scrolled through the page and each of its scrolling panels without finding the element."
                        } else {
                            "Scrolled through the whole list without finding the element."
                        };
                        return Err(BrowserError::new(ErrorCode::NotFound, msg)
                            .phase("resolve")
                            .detail(json!({"steps": steps, "containers": boxes.len()})));
                    }
                    continue;
                }
                wrapped = true;
                self.scroll_top(at, own, across, deadline).await?;
            }
            self.settle_input(deadline).await;
        }
    }

    async fn scroll_target(&self, backend: Option<i64>, f: &str, args: Vec<Value>, deadline: Instant) -> Res<Value> {
        match backend {
            Some(b) => self.call_on(b, f, args, deadline).await?.ok_or_else(|| {
                BrowserError::new(ErrorCode::StaleRef, "The scroll container was removed. Observe again.").phase("dispatch")
            }),
            None => {
                let ctx = self.world(deadline).await?;
                let call_args: Vec<String> = args.iter().map(|a| a["value"].to_string()).collect();
                let expr = format!("({f}).call(document, {})", call_args.join(", "));
                let r =
                    self.page("Runtime.evaluate", json!({"expression": expr, "contextId": ctx, "returnByValue": true}), deadline).await?;
                Ok(r["result"]["value"].clone())
            }
        }
    }

    async fn scroll_by(&self, backend: Option<i64>, dx: f64, dy: f64, own: bool, deadline: Instant) -> Res<Value> {
        self.scroll_target(backend, SCROLL_BY_FN, vec![json!({"value": dx}), json!({"value": dy}), json!({"value": own})], deadline).await
    }

    async fn scroll_state(&self, backend: Option<i64>, own: bool, deadline: Instant) -> Res<Value> {
        self.scroll_target(backend, SCROLL_STATE_FN, vec![json!({"value": own})], deadline).await
    }

    async fn scroll_top(&self, backend: Option<i64>, own: bool, across: bool, deadline: Instant) -> Res<Value> {
        self.scroll_target(backend, SCROLL_TOP_FN, vec![json!({"value": own}), json!({"value": across})], deadline).await
    }

    /// The one element that `to` names in the box `of`, which a handle for scrolling stands
    /// for, and the frames around them from the inside out.
    async fn resolve_held(&self, to: &Selector, of: i64, deadline: Instant) -> Res<(Target, Vec<i64>)> {
        let absent =
            |more: &str| BrowserError::new(ErrorCode::NotFound, format!("The element is not in the box that this handle scrolls.{more}"));
        let mut reads = 0;
        'read: loop {
            let (idx, loader) = self.index_for(to, deadline).await?;
            reads += 1;
            if to.is_ref() {
                let t = self.resolve_in(&idx, &loader, to, deadline).await?;
                return match self.held(of, t.backend, deadline).await? {
                    Some(true) => Ok((t, frames_around(&idx, of))),
                    _ => Err(absent(" Scroll with the element itself as the target.")),
                };
            }
            let all = self.matches(&idx, &loader, to, deadline).await?;
            let mut held = Vec::new();
            for hit in all.iter().take(MAX_HELD) {
                let t = self.target_for(&idx, &loader, *hit);
                match self.held(of, t.backend, deadline).await? {
                    // A list that draws its rows anew as it scrolls has replaced it since.
                    None if reads < MAX_HELD_READS => {
                        self.settle_input(deadline).await;
                        continue 'read;
                    }
                    Some(true) => held.push((t, *hit)),
                    _ => {}
                }
            }
            let what = match (held.len(), all.len() > MAX_HELD) {
                (0, false) => return Err(absent("")),
                (1, false) => return Ok((held.swap_remove(0).0, frames_around(&idx, of))),
                (n, false) => format!("{n} elements in this box match. Choose one by ref."),
                (_, true) => "Too many elements of the page match to tell which are in this box. Name it more exactly.".into(),
            };
            let mut e = BrowserError::new(ErrorCode::Ambiguous, what);
            e.candidates = held.iter().take(limits::MAX_CANDIDATES).map(|(_, h)| self.candidate(&idx, &loader, *h)).collect();
            return Err(e);
        }
    }

    /// Does element `t` stand in the box `of`? `None` if one is no longer in the page.
    /// Something in another document, such as that of a frame in the box, does not count as
    /// in it.
    async fn held(&self, of: i64, t: i64, deadline: Instant) -> Res<Option<bool>> {
        match (self.route(of), self.route(t)) {
            (Some(a), Some(b)) if a.slot != b.slot => Ok(Some(false)),
            (Some(_), Some(_)) => Ok(self.call_with(of, HELD_FN, t, vec![], deadline).await?.and_then(|v| v.as_bool())),
            _ => Ok(None),
        }
    }

    /// Is the middle of element `t` in sight? With `wait` after something was scrolled.
    async fn in_sight(&self, t: i64, wait: bool, deadline: Instant) -> Res<Option<bool>> {
        match self.call_on(t, IN_SIGHT_FN, vec![json!({"value": wait})], deadline).await? {
            Some(Value::String(_)) => {
                let why = "The page is not being drawn at the moment, so it is not known what of it is in sight.";
                Err(BrowserError::new(ErrorCode::NotActionable, why).phase("verify"))
            }
            said => Ok(said.and_then(|v| v.as_bool())),
        }
    }

    /// [`STILL_FN`] for the document of `in_it`, if it is that of a frame.
    async fn note_still(&self, in_it: i64, deadline: Instant) -> Res<()> {
        let slot = super::frames::slot_of(in_it);
        if slot != 0 {
            let still = self.kept_still(slot, deadline).await?;
            self.call_on(in_it, STILL_FN, vec![json!({"value": still})], deadline).await?;
        }
        Ok(())
    }

    /// Bring element `t` of the box `of` into sight, and the `frames` around them with it.
    /// Is it then? `None` if it is no longer in the page.
    async fn bring_held(&self, of: i64, t: i64, frames: &[i64], deadline: Instant) -> Res<Option<bool>> {
        for f in frames {
            self.note_still(*f, deadline).await?;
        }
        // What only gets its size when it is drawn can be somewhere else after that.
        for _ in 0..2 {
            let Some(mut spot) = self.call_with(of, BRING_FN, t, vec![Value::Null], deadline).await? else { return Ok(None) };
            for f in frames {
                let args = vec![json!({"value": null}), json!({"value": spot})];
                let Some(next) = self.call_on(*f, BRING_FN, args, deadline).await? else { return Ok(None) };
                spot = next;
            }
            match self.in_sight(t, !frames.is_empty(), deadline).await? {
                Some(false) => {}
                is => return Ok(is),
            }
        }
        Ok(Some(false))
    }

    /// [`Session::call_on`] with another element of the same document as first argument.
    async fn call_with(&self, on: i64, f: &str, other: i64, more: Vec<Value>, deadline: Instant) -> Res<Option<Value>> {
        let Some(at) = self.route(other) else { return Ok(None) };
        let ctx = self.world_in(at.slot, deadline).await?;
        let params = json!({"backendNodeId": at.raw, "executionContextId": ctx, "objectGroup": "schlub"});
        let obj = match self.page_in(&at.sid, "DOM.resolveNode", params, deadline).await {
            Ok(v) => v,
            Err(CdpError::Protocol { .. }) => return Ok(None),
            Err(e) => return Err(e.into()),
        };
        let Some(obj) = obj["object"]["objectId"].as_str() else { return Ok(None) };
        let args = std::iter::once(json!({"objectId": obj})).chain(more.into_iter().map(|v| json!({"value": v}))).collect();
        Ok(self.call_on(on, f, args, deadline).await?.filter(|v| !v.is_null()))
    }

    // ---- drag ---------------------------------------------------------------------

    /// Drag the target onto `to`. HTML drag and drop is completed through the
    /// browser's drag interception; pointer-driven drags get real mouse moves.
    async fn drag(&self, sel: &Selector, to: &Selector, mark: &Gate<'_>, deadline: Instant) -> Res<Done> {
        let (src, dest) = self.drag_ends(sel, to, deadline).await?;
        let (ax, ay) = src.pt;
        let (bx, by) = dest.pt;
        self.state.quietly(|s| s.drag = None);
        let release = json!({"type": "mouseReleased", "x": bx, "y": by, "button": "left", "buttons": 0, "clickCount": 1});
        // Undoes the press and the interception on every way out, this future
        // being dropped included.
        let held = HeldDrag { session: self, release: release.clone(), pressed: std::sync::atomic::AtomicBool::new(false) };
        // Waiting for the guard can take as long as the action may (issue #28),
        // and either end's page may leave meanwhile: what was picked up here
        // must not be dropped on whatever page came next. An end that left
        // while the other was being measured is refused before anything is sent.
        let Some(ends) = self.drag_documents(&src.t, &dest.t) else {
            return Err(BrowserError::new(
                ErrorCode::StaleRef,
                "The page changed just before the drag, so nothing was dragged. Observe again.",
            )
            .phase("actionability"));
        };
        self.page("Input.setInterceptDrags", json!({"enabled": true}), deadline).await.map_err(|e| dispatch_err(e.into()))?;
        let result = self
            .guarded(&src, PRESS_EVENTS, Proof::PressOnly, mark, deadline, |s| {
                let pressed = &held.pressed;
                async move {
                    s.mouse(json!({"type": "mouseMoved", "x": ax, "y": ay}), deadline).await?;
                    let press = json!({"type": "mousePressed", "x": ax, "y": ay, "button": "left", "buttons": 1, "clickCount": 1});
                    s.page_sent(&s.sid, "Input.dispatchMouseEvent", press, deadline, || {
                        pressed.store(true, std::sync::atomic::Ordering::SeqCst);
                    })
                    .await
                    .map_err(|e| dispatch_err(e.into()))?;
                    // Move in a few steps so drag thresholds and hover effects trigger.
                    for k in 1..=5 {
                        let f = f64::from(k) / 5.0;
                        // `button` must name the held button: Chromium starts an HTML
                        // drag only from moves that carry it (probed on Chrome 159).
                        s.mouse(
                            json!({"type": "mouseMoved", "x": ax + (bx - ax) * f, "y": ay + (by - ay) * f, "button": "left", "buttons": 1}),
                            deadline,
                        )
                        .await?;
                    }
                    Ok(())
                }
            })
            .await;
        // `Input.dragIntercepted` arrives as an event, possibly after the last
        // move returned. A page that starts no HTML drag never sends it, so the
        // wait is short and bounded; then it is a plain pointer drag.
        if result.is_ok() {
            let d = (Instant::now() + DRAG_START_WAIT).min(deadline);
            let _ = self.wait_page(d, |s| s.drag.is_some()).await;
        }
        let intercepted = self.state.with(|s| s.drag.clone());
        let mut mode = "pointer";
        let mut dropped: Res<()> = Ok(());
        if let (Ok(_), Some(data)) = (&result, &intercepted) {
            mode = "html";
            // A dialog that is already open pauses the page: a call to it would
            // wait for the deadline, because calls only notice dialogs that open
            // while they wait.
            let can_go_on = || {
                if self.state.with(|s| s.dialog.is_some()) {
                    return Err(dispatch_err(BrowserError::dialog()));
                }
                if self.drag_documents(&src.t, &dest.t).as_ref() != Some(&ends) {
                    return Err(replaced_during_drag());
                }
                Ok(())
            };
            dropped = can_go_on();
            if dropped.is_ok() {
                dropped = self.still_in(&ends, deadline).await;
            }
            for kind in ["dragEnter", "dragOver", "drop"] {
                dropped = dropped.and_then(|()| can_go_on());
                if dropped.is_err() {
                    break;
                }
                if let Err(e) = self.page("Input.dispatchDragEvent", json!({"type": kind, "x": bx, "y": by, "data": data}), deadline).await
                {
                    dropped = Err(dispatch_err(e.into()));
                    break;
                }
            }
        }
        // After an error `held` sends the release. Here it is sent once and its
        // answer awaited: the page's handlers for it belong to this action.
        let released = if result.is_ok() && dropped.is_ok() {
            self.page_sent(&self.sid, "Input.dispatchMouseEvent", release, deadline, || {
                held.pressed.store(false, std::sync::atomic::Ordering::SeqCst);
            })
            .await
            .map(|_| ())
            .map_err(|e| dispatch_err(e.into()))
        } else {
            Ok(())
        };
        drop(held);
        let delivered = result?;
        dropped?;
        released?;
        Ok(Done::sent(Some(src.t), json!({"kind": "dispatch", "input": "drag", "mode": mode, "to": dest.t.to_json()}), delivered))
    }

    /// The documents that hold the two ends of a drag, as Schlub knows them:
    /// `None` once either was replaced or removed.
    fn drag_documents(&self, src: &Target, dest: &Target) -> Option<[(String, i64); 2]> {
        let now = self.current_loader()?;
        if src.loader != now || dest.loader != now {
            return None;
        }
        Some([self.guard_world(src.backend)?, self.guard_world(dest.backend)?])
    }

    /// Ask both documents whether they are still there. What Schlub knows of
    /// them can be a moment old: a frame's calls fail as soon as it goes away,
    /// before the event saying so is handled.
    async fn still_in(&self, ends: &[(String, i64); 2], deadline: Instant) -> Res<()> {
        let [src, dest] = ends;
        let ask = |(sid, ctx): &(String, i64)| {
            let (sid, params) = (sid.clone(), json!({"expression": "1", "contextId": ctx, "returnByValue": true}));
            async move { self.page_in(&sid, "Runtime.evaluate", params, deadline).await.map(|_| ()) }
        };
        let asked = if src == dest { ask(src).await } else { tokio::try_join!(ask(src), ask(dest)).map(|_| ()) };
        asked.map_err(|e| match e {
            // The browser no longer knows the document.
            CdpError::Protocol { .. } => replaced_during_drag(),
            e => dispatch_err(e.into()),
        })
    }

    /// Ready both ends of a drag so that both are on screen at once. Making one
    /// end actionable may scroll the other away, so the other is then measured
    /// *in place* (no scrolling): both points hold for the same scroll
    /// position. If the source went out of view, it is brought back with the
    /// least scrolling (`block: 'nearest'`), which keeps the destination on
    /// screen whenever both fit, and both are measured in place again. Ends
    /// that cannot both be visible are refused rather than dragged blind.
    async fn drag_ends(&self, sel: &Selector, to: &Selector, deadline: Instant) -> Res<(Ready, Ready)> {
        let first = self.ready(sel, Need::Pointer, deadline).await?;
        let dest = self.ready(to, Need::Hover, deadline).await?;
        if let Some(src) = self.ready_in_place(sel, Need::Pointer, deadline).await? {
            return Ok((src, dest));
        }
        let _ = self.call_on(first.t.backend, NEAREST_FN, vec![], deadline).await?;
        if let Some(src) = self.ready_in_place(sel, Need::Pointer, deadline).await?
            && let Some(dest) = self.ready_in_place(to, Need::Hover, deadline).await?
        {
            return Ok((src, dest));
        }
        Err(BrowserError::new(
            ErrorCode::NotActionable,
            "The item and the place to drop it could not be brought on screen together, so nothing was dragged. Make the window larger or move them closer first.",
        )
        .phase("actionability"))
    }

    /// Actionability without scrolling: `None` if the target is not usable
    /// where it is now. Transient states (moving, changing) are sampled a few
    /// times; a target outside the viewport or covered is not waited for.
    async fn ready_in_place(&self, sel: &Selector, need: Need, deadline: Instant) -> Res<Option<Ready>> {
        let mut centered = true;
        for _ in 0..IN_PLACE_SAMPLES {
            match self.ready_once(sel, need, true, false, &mut centered, deadline).await? {
                Ok(r) => return Ok(Some(r)),
                Err(Pending::Moving | Pending::Changing) if Instant::now() + SAMPLE < deadline => tokio::time::sleep(SAMPLE).await,
                Err(_) => return Ok(None),
            }
        }
        Ok(None)
    }
}

fn button_bit(b: MouseButton) -> u32 {
    match b {
        MouseButton::Left => 1,
        MouseButton::Right => 2,
        MouseButton::Middle => 4,
    }
}

fn bbox(q: &[f64; 8]) -> (f64, f64, f64, f64) {
    let xs = [q[0], q[2], q[4], q[6]];
    let ys = [q[1], q[3], q[5], q[7]];
    (
        xs.iter().copied().fold(f64::MAX, f64::min),
        ys.iter().copied().fold(f64::MAX, f64::min),
        xs.iter().copied().fold(f64::MIN, f64::max),
        ys.iter().copied().fold(f64::MIN, f64::max),
    )
}

fn same_quad(a: &[f64; 8], b: &[f64; 8]) -> bool {
    a.iter().zip(b.iter()).all(|(x, y)| (x - y).abs() <= STILL)
}

fn replaced_during_drag() -> BrowserError {
    BrowserError::new(
        ErrorCode::OutcomeUnknown,
        "The page was replaced during the drag, so Schlub did not drop the item. Check the page before retrying.",
    )
    .phase("dispatch")
}

fn dispatch_err(e: BrowserError) -> BrowserError {
    e.phase("dispatch")
}

/// Longest field value reported back when it differs from what was sent.
const MAX_REPORTED_VALUE: usize = MAX_OBSERVED_VALUE;

/// Evidence of a text entry. When the field ended up different from what was
/// sent (a formatting or filtering field), the value it now holds is included,
/// cut to [`MAX_REPORTED_VALUE`] bytes: the agent needs it to decide whether
/// the result is acceptable. `reformatted` says when the field holds the same
/// letters and digits in another layout (`(555) 123-4567` for `5551234567`):
/// that explains the difference but proves nothing about what the site will
/// accept, so `matches` stays false. Only fields the agent itself just typed
/// into are read this way; protected fields are never read (`protected_entry`).
fn value_evidence(matches: bool, actual: &str, sent: &str) -> Value {
    if matches {
        return json!({"kind": "value", "matches": true});
    }
    let shown = truncate(actual, MAX_REPORTED_VALUE);
    let mut ev = json!({"kind": "value", "matches": false, "value": shown, "source": "untrusted_page"});
    if actual.len() > MAX_REPORTED_VALUE {
        ev["truncated"] = json!(true);
    }
    let core = |s: &str| s.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect::<String>();
    if actual.is_empty() && !sent.is_empty() {
        ev["empty"] = json!(true);
    } else if core(actual) == core(sent) {
        ev["reformatted"] = json!(true);
    }
    ev
}

/// Did a value read (`VALUE_FN`) refuse because the field is protected?
fn is_secret(v: &Option<Value>) -> bool {
    v.as_ref().is_some_and(|v| v.get("secret").is_some())
}

/// Result of typing into a protected field: delivered or not, never read.
/// Nothing proves what the field now holds, so the action verifies nothing by
/// itself (`self_check: None`).
fn protected_entry(t: Target, delivered: bool) -> Done {
    Done {
        target: Some(t),
        dispatched: true,
        delivered,
        self_check: None,
        evidence: json!({"kind": "value", "protected": true}),
        warnings: vec![Warning::new(
            "value_protected",
            "This looks like a protected field (password, code or card number), so its value is never read back or shown.",
        )],
    }
}

/// Size of the view of the element a scroll-to-find found (`data.found`):
/// an item and its controls, not a page.
const FOUND_VIEW_BYTES: usize = 4096;
const FOUND_VIEW_NODES: usize = 24;

/// Same-origin requests listed by the `network-hints` experiment.
const MAX_NETWORK_NOTES: usize = 4;

impl Session {
    /// `--experiment network-hints` (S4a #6, off by default): the requests the
    /// page started after the input, as hints only. A request, its timing or
    /// a success status never verifies an action (docs/s4a.md#experiments);
    /// the field exists so a benchmark can measure whether agents recover with
    /// fewer turns when they see it. Same-origin XHR, fetch and document
    /// requests are listed (method, type, coarse route); others only counted.
    fn network_note(&self, since: Option<Instant>) -> Option<Value> {
        if !self.experiments.network_hints {
            return None;
        }
        let since = since?;
        let notes: Vec<_> = self.state.with(|s| s.requests.iter().filter(|r| r.at >= since).cloned().collect());
        let (same, other): (Vec<_>, Vec<_>) = notes.into_iter().partition(|r| r.same_origin);
        let shown: Vec<Value> =
            same.iter().take(MAX_NETWORK_NOTES).map(|r| json!({"method": r.method, "type": r.kind, "route": r.route})).collect();
        Some(json!({
            "requests": shown,
            "more": same.len().saturating_sub(MAX_NETWORK_NOTES),
            "otherOrigins": other.len(),
            "source": "untrusted_page",
        }))
    }
}

/// The answer when an action's expectation was not met after its input
/// (S4a #2, #3). Waiting ended at the deadline, or the condition turned out to
/// be undecidable for good (`detail.permanent`); other failures (a lost
/// browser, a dialog, cancellation) pass through unchanged.
///
/// The code is always `outcome_unknown` with effect `unknown`: whatever the
/// page shows, the *site's* state is not known. A silent write (S3 T8) and a
/// request the server has not answered yet (the S1 stall gate, a `fetch` in
/// flight) look the same from the page, and the right move is the same: look,
/// do not resend. This was reviewed against D10 in S4a: a separate code was
/// prototyped and dropped, because it changed no correct recovery and would
/// have split one uncertain state across two codes on every adapter.
///
/// What S4a adds is in the detail and the message:
/// * `delivered` – the dispatch guard (or the action's own read-back) proved
///   the input reached its target, so a lost click is ruled out;
/// * `pageLoading` – a new document was still loading at the deadline;
/// * `last`, `reason`, `observed`, `waitedMs`, `permanent` – what the
///   condition last saw, from the predicate layer;
/// * `action` – the action's own read-back (such as the value a formatting
///   field now holds) and `target`.
///
/// Page text in it is capped and tagged as page content.
fn unmet(e: BrowserError, done: &Done, expect: &Predicate, loading: bool) -> BrowserError {
    let permanent = e.detail.as_ref().is_some_and(|d| d["permanent"] == true);
    // A read refused after the input (the action grew the page past what can
    // be read whole, or the expectation is not confined to a part that can
    // be) is no less an unknown outcome: report it as one, with the reason,
    // so it never reads as "ask for less and try again" after a write.
    let unreadable = e.code == ErrorCode::BudgetExceeded;
    if e.code != ErrorCode::Deadline && !permanent && !unreadable {
        return e.phase("verify");
    }
    let mut detail = match e.detail {
        Some(Value::Object(m)) => Value::Object(m),
        _ => json!({}),
    };
    if unreadable {
        detail["unreadable"] = json!(true);
        detail["reason"] = json!(e.message);
    }
    detail["condition"] = json!(expect.kind_name());
    detail["delivered"] = json!(done.delivered);
    if loading {
        detail["pageLoading"] = json!(true);
    }
    if done.evidence["kind"] != "dispatch" {
        detail["action"] = done.evidence.clone();
    }
    if let Some(t) = &done.target {
        detail["target"] = t.to_json();
    }
    let what = if unreadable {
        "could not be checked because the page is too large to read that way (see detail.reason)".to_string()
    } else if e.code == ErrorCode::TransferFailed {
        // `downloadComplete`: the download ended without completing.
        "will never appear: the download ended without completing (see detail.reason)".to_string()
    } else if permanent {
        "can never be checked (see detail.reason)".to_string()
    } else if detail["observed"].as_array().is_some_and(|o| o.iter().any(|n| n["changedAfterInput"] == false)) {
        // `changedSince` compares a stored view, and views leave text out: a
        // page that answers in a plain sentence has changed without this
        // seeing it (architecture review of S13, `silence.mjs`). So the
        // message says what was compared, never that the page did not change.
        format!(
            "was not seen within {} ms. `changedSince` compares one view, which does not hold all of the page's text, so the page may have changed without it: `observe` with view \"text\" shows its text",
            detail["waitedMs"].as_u64().unwrap_or(0)
        )
    } else {
        format!("did not appear within {} ms", detail["waitedMs"].as_u64().unwrap_or(0))
    };
    let message = if loading {
        format!(
            "The input was sent and the page started loading a response that had not finished, so the expected result {what}. Do not repeat the action: the site may already have acted on it. Check the page before anything else."
        )
    } else if done.delivered {
        format!(
            "The input reached its target, but the expected result {what}. Do not repeat the action: the site may already have acted on it. Read detail.observed and send the observe in detail.check. If nothing there shows the result, report the action as sent but unconfirmed, not as failed."
        )
    } else {
        format!(
            "The action was sent, but its arrival is not certain and the expected result {what}. Check the page before anything else; repeat the action only if the page shows it had no effect."
        )
    };
    BrowserError::new(ErrorCode::OutcomeUnknown, message).phase("verify").detail(detail)
}

/// A missing target reported before the deadline because the page went quiet
/// (`quiet_stop_due`). It says what Schlub saw, not what the page is doing: a
/// timer with no activity before it looks the same (docs/s13.md).
fn stopped_quiet(p: Pending, started: Instant) -> BrowserError {
    let quiet = super::predicate::QUIET_STOP.as_millis() as u64;
    let mut e = not_ready(p);
    e.message = format!(
        "{} Nothing was sent. Schlub stopped waiting after {} ms: for {quiet} ms it saw no page activity and none of the page's own requests in flight.",
        e.message,
        started.elapsed().as_millis()
    );
    let mut detail = e.detail.take().filter(Value::is_object).unwrap_or_else(|| json!({}));
    detail["quiet"] = json!({"quietMs": quiet});
    e.detail = Some(detail);
    e
}

/// Refusals that say nothing about whether the action ran. Read on its own,
/// "the part of the page you chose is too large to read" sounds like an answer
/// about a read made after the action: in S13's final matched run GPT-6 Luna
/// took it to mean its click had worked, and reported a false success
/// (evidence/s13/increments, L4-visible seed 8).
fn is_request_refusal(code: ErrorCode) -> bool {
    matches!(code, ErrorCode::BudgetExceeded | ErrorCode::InvalidRequest | ErrorCode::Unsupported)
}

/// An action whose `expect` could not be read before its input, so the input
/// was never sent. The message says that first, then which part of the request
/// to change; `detail.in` is `"expect"`. Same code and effect (`none`).
fn refused_by_expect(mut e: BrowserError) -> BrowserError {
    if !is_request_refusal(e.code) {
        return e;
    }
    let reason = e.detail.as_ref().and_then(|d| d["reason"].as_str()).unwrap_or_default();
    e.message = if e.message == super::locate::TOO_LARGE_ADVICE {
        // The general advice reads as if the action's own target were the
        // problem. In the S13 targeted runs every one of 29 such refusals had
        // a scoped target and an expectation naming a target with no `within`
        // (usually the page's status line), and agents retried the target.
        // A `within` given as a ref from a read of the whole page is no
        // narrower, so the message does not say there is no `within`.
        "Nothing was sent, so the action has not happened: the action's `expect` names a target that can only \
         be looked for on the whole page, and this page is too large for that. Give the expectation's target a \
         `within` naming the part where the result will show (often the same part as the action; `detail.scopes` \
         lists parts), or a ref from a read of that part."
            .into()
    } else if reason == "scope_too_large" {
        "Nothing was sent, so the action has not happened: the part of the page its `expect` names is itself too large to read. \
         Expect something smaller (a status message, one row, one button) and send the action again."
            .into()
    } else {
        format!("Nothing was sent, so the action has not happened: its `expect` could not be checked. {}", e.message)
    };
    let mut detail = e.detail.take().filter(Value::is_object).unwrap_or_else(|| json!({}));
    detail["in"] = json!("expect");
    e.detail = Some(detail);
    e
}

/// A page or part too large to read, met before the input: the refusal says
/// that nothing was sent (see [`is_request_refusal`]).
fn say_nothing_was_sent(mut e: BrowserError) -> BrowserError {
    if e.code == ErrorCode::BudgetExceeded && !e.message.contains("Nothing was sent") {
        e.message = format!("Nothing was sent, so the action has not happened. {}", e.message);
    }
    e
}

fn not_ready(p: Pending) -> BrowserError {
    match p {
        Pending::Missing(e, similar) => super::locate::with_similar(e, similar.unwrap_or_default()),
        Pending::Disabled => {
            BrowserError::new(ErrorCode::NotActionable, "The target stayed disabled until the deadline.").phase("actionability")
        }
        Pending::Readonly => {
            BrowserError::new(ErrorCode::NotActionable, "The field stayed read-only until the deadline.").phase("actionability")
        }
        Pending::Invisible => BrowserError::new(
            ErrorCode::NotActionable,
            "The target never became visible before the deadline (it may be hidden, collapsed or scrolled out of reach).",
        )
        .phase("actionability"),
        Pending::Moving => BrowserError::new(ErrorCode::NotActionable, "The target kept moving until the deadline.").phase("actionability"),
        Pending::Changing => {
            BrowserError::new(ErrorCode::NotActionable, "The target kept changing until the deadline.").phase("actionability")
        }
        Pending::Occluded(by) => {
            let what = match (by["role"].as_str(), by["name"].as_str()) {
                (Some(r), Some(n)) if !n.is_empty() => format!(" (a {r} named {n:?})"),
                (Some(r), _) => format!(" (a {r})"),
                _ => String::new(),
            };
            BrowserError::new(
                ErrorCode::Occluded,
                format!("Something else covers the target{what}, so it cannot be clicked safely. Close or move it first."),
            )
            .phase("actionability")
            .detail(json!({"occludedBy": by}))
        }
    }
}

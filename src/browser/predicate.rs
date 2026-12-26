//! Conditions: three-valued evaluation and waiting.
//!
//! Every leaf answers **true**, **false** or **unknown**. Unknown means the page
//! could not decide the question, and it is never treated as false:
//!
//! * an ambiguous target (or `within`) and a ref whose node changed meaning
//!   prove nothing either way;
//! * an absent target is a definite answer: it is not visible, not enabled, not
//!   checked and has no text (`hidden` is true);
//! * a ref whose element was removed (or whose document was replaced) is absent.
//!
//! `all` is true when every part is true and false when any part is false; `any`
//! is true when any part is true and false when every part is false; otherwise
//! both are unknown. One evaluation reads the accessibility tree at most once and
//! shares it between leaves, so a compound condition sees one consistent page.
//!
//! Some undecidable answers can never change by waiting (S4a): a ref that was
//! retired or never issued, a revision that is gone or was too large to keep.
//! Those are [`Tri::Never`], so a wait or an action's expectation stops at once
//! with the reason instead of spending its whole deadline. An ambiguous match is
//! only [`Tri::Unknown`]: the page may still remove the extra matches.
//!
//! Every evaluation also keeps short notes of what it saw (the text a
//! `textEquals` read, the candidates of an ambiguous target, whether a view
//! changed), so a condition that is never met can say why without another
//! request (`wait_for`'s error detail). Page text in notes is capped and tagged
//! as page content; protected fields are never read.
//!
//! **Action evidence (S4a #1).** An action's expectation is sampled immediately
//! before its input ([`Session::sample`]), after all of the action's own
//! preparation (resolving, scrolling the target into view, attempts that sent
//! nothing). A `changedSince` condition in an expectation is then judged against
//! the view as it was at that moment, not against the caller's older revision:
//! otherwise Schlub's own scrolling would look like the page's response to the
//! input. Waits and deltas keep the caller's revision.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use serde_json::{Value, json};
use tokio::time::Instant;

use super::index::PageIndex;
use super::locate::{RefState, Target, anchor_key, fresh_index, is_page_too_large};
use super::session::Session;
use super::view::{self, Unusable};
use super::{BrowserError, Res};
use crate::limits;
use crate::protocol::outcome::ErrorCode;
use crate::protocol::request::{Predicate, Selector, SelectorKind};

/// Re-evaluation interval when no page activity is reported.
const SAMPLE: Duration = Duration::from_millis(100);
/// Shortest spacing between evaluations driven by page activity, so a page that
/// changes continuously cannot make a wait spin on full tree reads.
const MIN_SPACING: Duration = Duration::from_millis(30);

/// `--experiment quiet-stop`: how long a page must stay quiet after an input
/// before an unmet expectation stops waiting. Above every delayed result in the
/// fixtures (at most 1.2 s), and short against the 10 s default deadline that
/// silent pages used up in the S13 baseline.
pub const QUIET_STOP: Duration = Duration::from_millis(2000);

/// Do two record lists match once the `focused` state is left out?
fn same_ignoring_focus(a: &[Value], b: &[Value]) -> bool {
    fn strip(r: &Value) -> Value {
        let mut r = r.clone();
        if let Some(states) = r.get_mut("states").and_then(Value::as_object_mut) {
            states.remove("focused");
            if states.is_empty() {
                r.as_object_mut().expect("records are objects").remove("states");
            }
        }
        r
    }
    a.len() == b.len() && a.iter().zip(b).all(|(x, y)| x == y || strip(x) == strip(y))
}

/// Three-valued result.
#[derive(Debug, Clone)]
pub enum Tri {
    True,
    False,
    /// Undecidable now, with the reason (agent-safe message).
    Unknown(String),
    /// Undecidable now and forever, whatever the page does: the condition
    /// itself names something that no longer exists (a retired ref, an evicted
    /// revision). Carries the error code that describes the problem.
    Never(ErrorCode, String),
}

impl Tri {
    pub fn is_true(&self) -> bool {
        matches!(self, Tri::True)
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Tri::True => "true",
            Tri::False => "false",
            Tri::Unknown(_) | Tri::Never(..) => "unknown",
        }
    }

    /// Why the condition is undecided, if it is.
    pub fn reason(&self) -> Option<&str> {
        match self {
            Tri::Unknown(why) | Tri::Never(_, why) => Some(why),
            _ => None,
        }
    }

    fn from_bool(b: bool) -> Tri {
        if b { Tri::True } else { Tri::False }
    }
}

/// The views `changedSince` conditions compared with just before an action's
/// input, by revision number. `None`: the view could not be read in full then,
/// so a later change cannot be told apart from the action's preparation.
pub type Bases = HashMap<u64, Option<Vec<Value>>>;

/// An expectation sampled immediately before an action's input.
#[derive(Debug, Clone)]
pub struct Sample {
    /// The condition at that moment, with every `changedSince` judged against
    /// the view at that moment (so it is false unless the view was unreadable).
    pub tri: Tri,
    /// Those views, for [`Session::verify_after_input`].
    pub bases: Arc<Bases>,
    /// Transfer mark at that moment (S4c): `downloadComplete` without a
    /// handle then means a download this input began.
    pub downloads_mark: Option<u64>,
}

/// Notes kept per evaluation (what a failed condition reports).
const MAX_NOTES: usize = 8;
/// Longest page text quoted in a note (bytes, cut on a character boundary).
pub const MAX_OBSERVED_VALUE: usize = 256;

/// One evaluation pass: the page index is read lazily, once.
#[derive(Default)]
struct Pass {
    index: Option<(PageIndex, String)>,
    /// The page is too large to read whole (S4a scale): targets are looked up
    /// in the part they are confined to (`within`, or the part a ref came
    /// from), each part read once per pass. `changedSince` and unconfined
    /// targets keep the page-too-large refusal.
    too_large: bool,
    parts: Vec<(String, (PageIndex, String))>,
    /// Sampling before input: record the view each `changedSince` compares.
    capture: Option<Bases>,
    /// Verifying after input: compare `changedSince` with these views.
    rebase: Option<Arc<Bases>>,
    /// Verifying after input: downloads after this mark are the action's.
    downloads_after: Option<u64>,
    /// What this evaluation saw, for an error that says why.
    notes: Vec<Value>,
}

impl Pass {
    fn note(&mut self, v: Value) {
        if self.notes.len() < MAX_NOTES {
            self.notes.push(v);
        }
    }

    /// Some reading in this pass found a modal dialog covering the document
    /// that `frame` names ([`PageIndex::covers_frame`]): the top document
    /// without one.
    fn covered(&self, frame: Option<&str>) -> bool {
        self.index.as_ref().is_some_and(|(i, _)| i.covers_frame(frame)) || self.parts.iter().any(|(_, (i, _))| i.covers_frame(frame))
    }
}

impl Pass {
    async fn index<'a>(&'a mut self, s: &Session, deadline: Instant) -> Res<&'a (PageIndex, String)> {
        if self.index.is_none() {
            self.index = Some(fresh_index(s, deadline).await?);
        }
        Ok(self.index.as_ref().expect("just set"))
    }

    /// An index in which target `sel` can be resolved: the whole page, or on
    /// a page too large to read whole, the part `sel` is confined to.
    async fn index_for<'a>(&'a mut self, s: &Session, sel: &Selector, deadline: Instant) -> Res<&'a (PageIndex, String)> {
        // `--experiment scoped-reads`: a target confined to a countable part
        // is looked up in that part even when the whole page would fit.
        let confined = match (&sel.kind, &sel.within) {
            (SelectorKind::Ref(r), _) => s.ref_root(r).is_some(),
            (_, Some(w)) => s.countable(w),
            _ => false,
        };
        // A ref issued in a part is always read there (`Session::index_for`).
        let rooted = s.rooted_ref(sel) || sel.within.as_ref().is_some_and(|w| s.rooted_ref(w));
        if rooted || (s.experiments.scoped_reads && confined) {
            return self.part(s, sel, deadline).await;
        }
        if !self.too_large(s, deadline).await? {
            return Ok(self.index.as_ref().expect("read above"));
        }
        self.part(s, sel, deadline).await
    }

    /// Whether the page is too large to read whole. The whole-page read is
    /// tried once per pass and kept when it fits.
    async fn too_large(&mut self, s: &Session, deadline: Instant) -> Res<bool> {
        if !self.too_large && self.index.is_none() {
            match fresh_index(s, deadline).await {
                Ok(v) => self.index = Some(v),
                Err(e) if is_page_too_large(&e) => self.too_large = true,
                Err(e) => return Err(e),
            }
        }
        Ok(self.too_large)
    }

    /// The part `sel` is confined to, read once per pass.
    async fn part<'a>(&'a mut self, s: &Session, sel: &Selector, deadline: Instant) -> Res<&'a (PageIndex, String)> {
        let key = match (&sel.kind, &sel.within) {
            (SelectorKind::Ref(r), _) => format!("ref {r}"),
            (_, Some(w)) => anchor_key(w),
            // The target read as its own part (counted over the document).
            (_, None) if s.countable(sel) => anchor_key(sel),
            (_, None) => String::new(),
        };
        if let Some(i) = self.parts.iter().position(|(k, _)| *k == key && !key.is_empty()) {
            return Ok(&self.parts[i].1);
        }
        let part = s.index_for(sel, deadline).await?;
        self.parts.push((key, part));
        Ok(&self.parts.last().expect("just pushed").1)
    }
}

/// Why a target that matches nothing is not taken as gone while a modal
/// dialog is open ([`PageIndex::covered`]).
const COVERED: &str = "A dialog is open and covers the rest of the page, so whether the target is still there cannot be checked until it closes. \
Read the dialog first: it may be asking you to confirm.";

/// How a target resolved for a condition.
enum Found {
    One(Target),
    Absent,
    /// Several matches (or a `within` that could not be resolved), with the
    /// reason and up to [`limits::MAX_CANDIDATES`] candidates. May resolve.
    Undecided(String, Vec<Value>),
    /// A ref that no longer points at its element, or was never issued: no
    /// later page state can make it point there again.
    Never(String),
}

const DISABLED_FN: &str = r#"function() {
  if (!this.isConnected) return null;
  return (typeof this.matches === 'function' && this.matches(':disabled'))
    || !!(this.closest && this.closest('[aria-disabled="true"]'));
}"#;

const CHECKED_FN: &str = r#"function() {
  if (!this.isConnected) return null;
  if (this instanceof HTMLInputElement && (this.type === 'checkbox' || this.type === 'radio')) {
    return this.indeterminate ? 'mixed' : this.checked;
  }
  const a = this.getAttribute && (this.getAttribute('aria-checked') ?? this.getAttribute('aria-pressed') ?? this.getAttribute('aria-selected'));
  if (a === 'true') return true;
  if (a === 'false') return false;
  if (a === 'mixed') return 'mixed';
  if (this instanceof HTMLOptionElement) return this.selected;
  return 'none';
}"#;

/// The text a person sees in an element: for an editable field its current
/// value (an `<input>` has no inner text), for a `<select>` its selected
/// options, otherwise its rendered text, whitespace-normalized. A protected
/// field ([`super::sensitive`]) is never read and answers `{secret: true}`:
/// comparing it with a guess would leak it bit by bit.
pub const TEXT_FN: &str = concat!(
    r#"function(max) {
  if (!this.isConnected) return null;
  const sensitive = "#,
    sensitive_js!(),
    r#";
  if (sensitive(this)) return {secret: true};
  let t;
  if (this instanceof HTMLInputElement) {
    t = ['checkbox', 'radio', 'button', 'submit', 'reset', 'image', 'file', 'hidden'].includes(this.type) ? '' : this.value;
  } else if (this instanceof HTMLTextAreaElement) {
    t = this.value;
  } else if (this instanceof HTMLSelectElement) {
    t = Array.from(this.selectedOptions).map(o => o.text).join(' ');
  } else {
    t = (typeof this.innerText === 'string' ? this.innerText : this.textContent) || '';
  }
  return t.replace(/\s+/g, ' ').trim().slice(0, max);
}"#
);

impl Session {
    /// Evaluate a condition once.
    pub async fn eval(&self, p: &Predicate, deadline: Instant) -> Res<Tri> {
        let mut pass = Pass::default();
        Box::pin(self.eval_in(p, &mut pass, deadline)).await
    }

    /// Sample an action's expectation immediately before its input (module
    /// comment, "Action evidence"). Every `changedSince` in it records the view
    /// as it is now and answers false against it (unknown when the view cannot
    /// be read in full, because then no later change could be attributed).
    pub async fn sample(&self, p: &Predicate, deadline: Instant) -> Res<Sample> {
        let downloads_mark = self.tabs.upgrade().map(|t| t.transfers().mark());
        let mut pass = Pass { capture: Some(Bases::new()), ..Pass::default() };
        let tri = Box::pin(self.eval_in(p, &mut pass, deadline)).await?;
        Ok(Sample { tri, bases: Arc::new(pass.capture.unwrap_or_default()), downloads_mark })
    }

    async fn eval_in(&self, p: &Predicate, pass: &mut Pass, deadline: Instant) -> Res<Tri> {
        match p {
            // State-only leaves: no page reads, so they also work while a dialog
            // blocks the page.
            Predicate::Dialog => return Ok(Tri::from_bool(self.state.with(|s| s.dialog.is_some()))),
            Predicate::UrlMatches { origin, path_prefix } => {
                let url = self.state.with(|s| s.url.clone());
                return Ok(Tri::from_bool(crate::policy::url_matches(&url, origin.as_deref(), path_prefix.as_deref())));
            }
            Predicate::DocumentReady(r) => {
                let ready = self.state.with(|s| s.lifecycle.contains(r.lifecycle_event()) && !s.nav_pending);
                return Ok(Tri::from_bool(ready));
            }
            // S4c: state only, like `dialog`. A download that can never finish
            // (refused, cancelled, too large, unknown) stops the wait at once.
            Predicate::DownloadComplete(handle) => {
                let Some(tabs) = self.tabs.upgrade() else {
                    return Ok(Tri::Never(ErrorCode::SessionLost, "The browser session has ended.".into()));
                };
                let t = tabs.transfers();
                let r = match handle {
                    Some(h) => Some(t.complete(h)),
                    // Sampled before an action's input: nothing it began yet.
                    None if pass.capture.is_some() => Some(Ok(false)),
                    None => t.complete_for_tab(&self.handle, pass.downloads_after),
                };
                return Ok(match r {
                    None => Tri::False,
                    Some(Ok(done)) => Tri::from_bool(done),
                    Some(Err((code, why))) => Tri::Never(code, why),
                });
            }
            Predicate::All(parts) => {
                // False wins; then a part that can never be decided (the whole
                // can then never become true); then an ordinary unknown.
                let (mut unknown, mut never) = (None, None);
                for q in parts {
                    match Box::pin(self.eval_in(q, pass, deadline)).await? {
                        Tri::False => return Ok(Tri::False),
                        Tri::Unknown(why) => unknown = unknown.or(Some(why)),
                        Tri::Never(c, why) => never = never.or(Some((c, why))),
                        Tri::True => {}
                    }
                }
                return Ok(match (never, unknown) {
                    (Some((c, why)), _) => Tri::Never(c, why),
                    (None, Some(why)) => Tri::Unknown(why),
                    (None, None) => Tri::True,
                });
            }
            Predicate::Any(parts) => {
                // True wins. `any` can never become true only when every part
                // can never be decided; a false part may still turn true.
                let (mut unknown, mut never, mut all_never) = (None, None, !parts.is_empty());
                for q in parts {
                    match Box::pin(self.eval_in(q, pass, deadline)).await? {
                        Tri::True => return Ok(Tri::True),
                        Tri::Unknown(why) => {
                            unknown = unknown.or(Some(why));
                            all_never = false;
                        }
                        Tri::Never(c, why) => never = never.or(Some((c, why))),
                        Tri::False => all_never = false,
                    }
                }
                return Ok(match (never, unknown) {
                    (Some((c, why)), _) if all_never => Tri::Never(c, why),
                    (_, Some(why)) => Tri::Unknown(why),
                    (Some((_, why)), None) => Tri::Unknown(why),
                    (None, None) => Tri::False,
                });
            }
            _ => {}
        }
        self.check_alive()?;
        let kind = p.kind_name();
        Ok(match p {
            Predicate::Visible(sel) | Predicate::Hidden(sel) => {
                let want_visible = matches!(p, Predicate::Visible(_));
                match self.find(sel, pass, deadline).await? {
                    Found::One(t) => {
                        let shown = self.is_visible(t.backend, deadline).await?;
                        if shown != want_visible {
                            pass.note(json!({"condition": kind, "target": Session::describe(sel), "found": 1, "visible": shown}));
                        }
                        Tri::from_bool(shown == want_visible)
                    }
                    Found::Absent => {
                        if want_visible {
                            pass.note(json!({"condition": kind, "target": Session::describe(sel), "found": 0}));
                        }
                        Tri::from_bool(!want_visible)
                    }
                    other => undecided(other, kind, sel, pass),
                }
            }
            Predicate::Enabled(sel, want) => match self.find(sel, pass, deadline).await? {
                Found::One(t) => match self.call_on(t.backend, DISABLED_FN, vec![], deadline).await? {
                    Some(Value::Bool(disabled)) => {
                        if disabled == *want {
                            pass.note(json!({"condition": kind, "target": Session::describe(sel), "found": 1, "enabled": !disabled}));
                        }
                        Tri::from_bool(disabled != *want)
                    }
                    _ => Tri::False,
                },
                Found::Absent => {
                    pass.note(json!({"condition": kind, "target": Session::describe(sel), "found": 0}));
                    Tri::False
                }
                other => undecided(other, kind, sel, pass),
            },
            Predicate::Checked(sel, want) => match self.find(sel, pass, deadline).await? {
                Found::One(t) => match self.call_on(t.backend, CHECKED_FN, vec![], deadline).await? {
                    Some(Value::Bool(c)) => {
                        if c != *want {
                            pass.note(json!({"condition": kind, "target": Session::describe(sel), "found": 1, "checked": c}));
                        }
                        Tri::from_bool(c == *want)
                    }
                    // Mixed is neither checked nor unchecked.
                    Some(Value::String(s)) if s == "mixed" => {
                        pass.note(json!({"condition": kind, "target": Session::describe(sel), "found": 1, "checked": "mixed"}));
                        Tri::False
                    }
                    Some(Value::String(_)) => Tri::Unknown("The target cannot be checked or unchecked.".into()),
                    _ => Tri::False,
                },
                Found::Absent => {
                    pass.note(json!({"condition": kind, "target": Session::describe(sel), "found": 0}));
                    Tri::False
                }
                other => undecided(other, kind, sel, pass),
            },
            Predicate::TextEquals(sel, text) => match self.find(sel, pass, deadline).await? {
                Found::One(t) => {
                    // Read enough to compare exactly and to quote what was there.
                    let max = json!((text.chars().count() + 1).max(MAX_OBSERVED_VALUE + 1));
                    match self.call_on(t.backend, TEXT_FN, vec![json!({"value": max})], deadline).await? {
                        Some(Value::String(actual)) => {
                            if actual != *text {
                                let shown = super::locate::truncate(&actual, MAX_OBSERVED_VALUE);
                                let mut n = json!({"condition": kind, "target": Session::describe(sel), "found": 1,
                                    "text": shown, "source": "untrusted_page"});
                                if shown.len() < actual.len() {
                                    n["truncated"] = json!(true);
                                }
                                // Same characters, other spacing or formatting: say so,
                                // because it is the commonest reason (a phone field that
                                // shows "(555) 123-4567" for "5551234567"). This only
                                // explains the mismatch; it never makes it a match.
                                if normalized(&actual) == normalized(text) {
                                    n["sameIgnoringFormatting"] = json!(true);
                                }
                                pass.note(n);
                            }
                            Tri::from_bool(actual == *text)
                        }
                        Some(Value::Object(o)) if o.contains_key("secret") => {
                            pass.note(json!({"condition": kind, "target": Session::describe(sel), "found": 1, "protected": true}));
                            Tri::Unknown(
                                "Protected fields (passwords, codes, card numbers) are never read, so their text cannot be compared."
                                    .into(),
                            )
                        }
                        _ => Tri::False,
                    }
                }
                Found::Absent => {
                    pass.note(json!({"condition": kind, "target": Session::describe(sel), "found": 0}));
                    Tri::False
                }
                other => undecided(other, kind, sel, pass),
            },
            Predicate::Count { target, min, max } => {
                // Whether matches may be missing behind a modal dialog, when
                // the count's own reading can tell (`Session::behind_modal`);
                // otherwise any covered reading in this pass says so.
                let mut behind = None;
                let n = match &target.kind {
                    // A ref names one element, found by identity rather than by
                    // searching the tree, so a modal dialog cannot hide further
                    // matches: its count (one if live, none if gone) is complete
                    // (PR #17 review).
                    SelectorKind::Ref(_) => {
                        behind = Some(false);
                        match self.find(target, pass, deadline).await? {
                            Found::One(_) => Some(1),
                            Found::Absent => Some(0),
                            other => return Ok(undecided(other, kind, target, pass)),
                        }
                    }
                    // On a page too large to read whole, a countable target
                    // with no `within` is counted over the whole document, with
                    // the same rules as a whole-page read (css includes
                    // unrendered matches there too). Reading it as its own part
                    // would demand one match and answer `ambiguous`, which is
                    // wrong for a count (benchmark: L3 waited for 200 rows).
                    // A count that stopped early is a lower bound.
                    _ if target.within.is_none() && self.countable(target) && pass.too_large(self, deadline).await? => {
                        let (n, cut) = self.document_count(target, limits::MAX_EXTRACT_MATCHES + 1, deadline).await?;
                        if cut {
                            let unsure =
                                || Tri::Unknown(format!("At least {n} elements match, and no more are counted on a page this large."));
                            return Ok(match (min, max) {
                                (_, Some(m)) if n > *m => Tri::False,
                                (Some(m), _) if n < *m => unsure(),
                                (_, None) => Tri::True,
                                _ => unsure(),
                            });
                        }
                        Some(n)
                    }
                    _ => {
                        let (idx, loader) = pass.index_for(self, target, deadline).await?;
                        behind = Some(self.behind_modal(idx, loader, target, deadline).await);
                        match self.matches(idx, loader, target, deadline).await {
                            // CSS matches stop one past the cap: the count is
                            // then only a lower bound, which decides `min` and a
                            // smaller `max` but not a larger one.
                            Ok(h) if matches!(target.kind, SelectorKind::Css(_)) && h.len() > limits::MAX_EXTRACT_MATCHES => {
                                let n = h.len() as u64;
                                return Ok(match (min, max) {
                                    (Some(m), _) if n < *m => Tri::Unknown(format!(
                                        "More than {} elements match, and only that many are counted.",
                                        limits::MAX_EXTRACT_MATCHES
                                    )),
                                    (_, Some(m)) if n > *m => Tri::False,
                                    (_, None) => Tri::True,
                                    _ => Tri::Unknown(format!(
                                        "More than {} elements match, and only that many are counted.",
                                        limits::MAX_EXTRACT_MATCHES
                                    )),
                                });
                            }
                            Ok(h) => Some(h.len() as u64),
                            Err(e) if e.code == ErrorCode::StaleRef => return Ok(Tri::Never(e.code, e.message)),
                            Err(e) if is_undecided(&e) => return Ok(Tri::Unknown(e.message)),
                            Err(e) if e.code == ErrorCode::NotFound => Some(0),
                            Err(e) => return Err(e),
                        }
                    }
                };
                let n = n.unwrap_or(0);
                let ok = min.is_none_or(|m| n >= m) && max.is_none_or(|m| n <= m);
                // Behind a modal dialog, matches are missing from the count, so
                // a count can only be too low: an upper bound proves nothing.
                // A count scoped inside the open dialog is complete.
                if ok && max.is_some() && behind.unwrap_or_else(|| pass.covered(target.frame.as_deref())) {
                    pass.note(json!({"condition": kind, "target": Session::describe(target), "count": n, "reason": COVERED}));
                    return Ok(Tri::Unknown(COVERED.into()));
                }
                if !ok {
                    pass.note(json!({"condition": kind, "target": Session::describe(target), "count": n}));
                }
                Tri::from_bool(ok)
            }
            Predicate::ChangedSince(rev) => self.changed_since(*rev, pass, deadline).await?,
            Predicate::Dialog
            | Predicate::DownloadComplete(_)
            | Predicate::UrlMatches { .. }
            | Predicate::DocumentReady(_)
            | Predicate::All(_)
            | Predicate::Any(_) => {
                unreachable!("handled above")
            }
        })
    }

    /// Resolve a condition's target strictly, mapping failures to absent or
    /// undecided. Only transport-level failures are errors.
    async fn find(&self, sel: &Selector, pass: &mut Pass, deadline: Instant) -> Res<Found> {
        // On a page read in parts, the part is chosen by counting the target
        // (or its `within`) over the whole document: what that count says
        // means here what a whole-page match would mean (pre-S6).
        let read = match pass.index_for(self, sel, deadline).await {
            Ok(v) => Some(v),
            Err(e) if e.code == ErrorCode::NotFound => None,
            Err(e) if is_undecided(&e) => return Ok(Found::Undecided(e.message, e.candidates)),
            Err(e) if e.detail.as_ref().is_some_and(|d| d["reason"] == "text_too_common") => {
                return Ok(Found::Undecided(e.message, Vec::new()));
            }
            Err(e) => return Err(e),
        };
        // A `within` that matches nothing: undecided too while a dialog covers
        // the page (see below).
        let Some((idx, loader)) = read else {
            return Ok(if pass.covered(sel.frame.as_deref()) { Found::Undecided(COVERED.into(), Vec::new()) } else { Found::Absent });
        };
        if let SelectorKind::Ref(r) = &sel.kind {
            // The element the ref was issued for, looked up before `ref_state`
            // retires it, so a change of meaning can say what the element
            // holds now.
            let before = match self.refs.lock().expect("refs poisoned").lookup(r) {
                super::refs::Lookup::Live(e) => Some(e.backend),
                _ => None,
            };
            return Ok(match self.ref_state(idx, loader, r, deadline).await? {
                RefState::Live(t) => Found::One(t),
                RefState::Gone => Found::Absent,
                // A ref never comes back to its element once it changed meaning:
                // waiting cannot decide the condition. The common case is an
                // expectation that an item goes away, on a list that reuses the
                // item's element for the next one (benchmark run 2, T1 s2:
                // `hidden` on the deleted row's ref answered outcome_unknown),
                // so the reason names the form that can decide it.
                // The condition stays undecided: the element now holding
                // something else does not show that the item went away (a row
                // whose status text changed changes meaning too, while still
                // shown). What the element holds now is kept as an
                // observation (page content), so the caller can read the
                // likely outcome without another request (usability pass: T1
                // sessions spent a read on exactly this).
                RefState::Changed | RefState::Retired => {
                    if let Some(i) = before.and_then(|b| idx.by_backend(b)) {
                        let n = &idx.nodes[i];
                        let mut now = json!({"role": n.role, "name": super::locate::truncate(&n.name, MAX_OBSERVED_VALUE)});
                        if let Some(c) = idx.place(i, 80) {
                            now["item"] = json!(c);
                        }
                        pass.note(json!({"ref": r, "nowHolds": now, "source": "untrusted_page"}));
                    }
                    Found::Never(format!(
                        "Ref {r} no longer points at the element it was issued for, so the condition cannot be checked. Observe again and use the new ref. \
                     To expect that an item goes away, name it by role and text, such as {{\"role\":\"row\",\"hasText\":\"…\"}}: a list may reuse its element for the next item."
                    ))
                }
                RefState::Unknown => Found::Never(format!("Ref {r} was never issued in this session.")),
            });
        }
        match self.matches(idx, loader, sel, deadline).await {
            // Nothing matches while a modal dialog covers the page: the target
            // may be behind the dialog, which Chrome leaves out of the tree.
            // Held-out evaluation, H17 (5 of 5 sessions on both builds): a
            // Remove click opened a confirmation dialog, and `hidden` on the
            // row answered verified although nothing had been removed.
            // A target scoped inside the open dialog is read in full there,
            // so its absence decides (`Session::behind_modal`).
            Ok(hits) if hits.is_empty() && self.behind_modal(idx, loader, sel, deadline).await => {
                Ok(Found::Undecided(COVERED.into(), Vec::new()))
            }
            Err(e) if e.code == ErrorCode::NotFound && self.behind_modal(idx, loader, sel, deadline).await => {
                Ok(Found::Undecided(COVERED.into(), Vec::new()))
            }
            Ok(hits) => Ok(match hits.as_slice() {
                [] => Found::Absent,
                [h] => Found::One(self.target_for(idx, loader, *h)),
                many => Found::Undecided(
                    format!(
                        "{} elements match the condition's target, so it cannot be checked. Name one by ref, or narrow it with `within`.",
                        many.len()
                    ),
                    many.iter().take(limits::MAX_CANDIDATES).map(|h| self.candidate(idx, loader, *h)).collect(),
                ),
            }),
            // A `within` ref that changed meaning stays that way.
            Err(e) if e.code == ErrorCode::StaleRef => Ok(Found::Never(e.message)),
            Err(e) if is_undecided(&e) => Ok(Found::Undecided(e.message, e.candidates)),
            Err(e) if e.code == ErrorCode::NotFound => Ok(Found::Absent),
            Err(e) => Err(e),
        }
    }

    /// Has the stored view `rev` changed? Compares a fresh read with the same
    /// filters, exactly. A replaced document counts as changed.
    ///
    /// While sampling before input (`pass.capture`), the fresh read is kept as
    /// the action's own base and the answer is false against it. While
    /// verifying after input (`pass.rebase`), the fresh read is compared with
    /// that base instead of `rev`, so only what changed after the input counts;
    /// a view that differs from `rev` only by the action's preparation (Schlub
    /// scrolling the target into view) is reported as such in the notes.
    async fn changed_since(&self, rev: u64, pass: &mut Pass, deadline: Instant) -> Res<Tri> {
        // A revision scoped to a part that was read on its own (its scope ref
        // came from a partial read, as on a page too large to read whole) is
        // compared in that part again, at any page size (pre-S6). The S4
        // benchmark refused 88 such actions because this compared the whole
        // page. Whole-page revisions still need the whole page.
        // A revision never issued (or long gone) is stale at any page size.
        // Checked first: on a huge page the whole-page read below would fail
        // and call it "a view of the whole page" (benchmark: L2 s8 expected
        // changedSince on an r1 it had invented after a find, which makes no
        // revision).
        {
            let views = self.views.lock().expect("views poisoned");
            if views.get(rev).is_none() {
                return Ok(Tri::Never(ErrorCode::StaleView, super::view::unknown_revision(rev, views.issued(rev))));
            }
        }
        let part = self.part_of_revision(rev);
        let read = match &part {
            Some(sel) => pass.part(self, sel, deadline).await,
            None => pass.index(self, deadline).await,
        };
        let (idx, loader) = match read {
            Ok(v) => v,
            // The part itself is gone or replaced: its view changed, as on
            // the whole-page path below (review of the pre-S6 branch: this
            // answered not_found after a write that replaced its row).
            Err(e) if part.is_some() && matches!(e.code, ErrorCode::NotFound | ErrorCode::StaleRef) => return Ok(Tri::True),
            // Comparing a view needs a whole-page read, and a `within` cannot
            // narrow it: the generic page-too-large advice does not apply. The
            // S4 benchmark saw 88 such refusals whose models kept following
            // that advice (docs/s5.md#benchmark-findings), so name what works.
            Err(mut e) if e.code == ErrorCode::BudgetExceeded && e.detail.as_ref().is_some_and(|d| d["reason"] == "page_too_large") => {
                e.message = format!(
                    "This page is too large to read whole, and r{rev} is a view of the whole page, so changedSince cannot compare it. \
                     Observe the part that will change with a `scope` and expect changedSince on that revision, or expect a \
                     condition on a target `within` that part (textEquals, visible or count)."
                );
                return Err(e);
            }
            Err(e) => return Err(e),
        };
        let base = {
            let views = self.views.lock().expect("views poisoned");
            match views.base(rev, loader) {
                Ok(s) => Ok(s.clone()),
                Err(e) => Err(e),
            }
        };
        let base = match base {
            Ok(b) => b,
            Err(Unusable::OtherDocument) => return Ok(Tri::True),
            Err(Unusable::Unknown) => {
                let issued = self.views.lock().expect("views poisoned").issued(rev);
                return Ok(Tri::Never(ErrorCode::StaleView, super::view::unknown_revision(rev, issued)));
            }
            Err(Unusable::Incomplete) => {
                return Ok(Tri::Never(
                    ErrorCode::StaleView,
                    format!("Revision r{rev} was too large to compare. Observe a narrower scope."),
                ));
            }
        };
        let scope = match &base.spec.scope {
            None => None,
            Some(r) => match self.ref_state(idx, loader, r, deadline).await? {
                RefState::Live(Target { node: Some(i), .. }) => Some(i),
                // The scope element itself is gone or changed: the view changed.
                _ => return Ok(Tri::True),
            },
        };
        let marks = self.page_marks(deadline).await?;
        let (records, complete) = {
            let mut refs = self.refs.lock().expect("refs poisoned");
            view::build(idx, &base.spec, scope, loader, &marks, &mut refs)
        };
        if let Some(cap) = pass.capture.as_mut() {
            cap.insert(rev, complete.then(|| records.clone()));
            return Ok(if complete { Tri::False } else { Tri::Unknown("The view was too large to read in full before the input.".into()) });
        }
        if !complete {
            return Ok(Tri::Unknown("The view is too large to compare.".into()));
        }
        // Focus moves with every click and key press, so it would make almost
        // any action look effective: `changedSince` compares the view without it.
        let since_rev = !same_ignoring_focus(&records, &base.records);
        let pre = pass.rebase.as_ref().and_then(|b| b.get(&rev).cloned());
        Ok(match pre {
            // Not sampled before this input (the revision belonged to another
            // document then, or the scope was gone): the caller's revision decides.
            None => {
                if !since_rev {
                    pass.note(json!({"condition": "changedSince", "revision": format!("r{rev}"), "changed": false}));
                }
                Tri::from_bool(since_rev)
            }
            Some(None) => Tri::Unknown(
                "The view was too large to read in full just before the input, so a change after it cannot be told apart from the action's preparation."
                    .into(),
            ),
            Some(Some(pre)) => {
                let after_input = !same_ignoring_focus(&records, &pre);
                if !after_input {
                    let mut n = json!({"condition": "changedSince", "revision": format!("r{rev}"), "changedAfterInput": false});
                    if since_rev {
                        // T8 in the S3 baseline: the only difference from the
                        // caller's revision is the action's own preparation.
                        n["changedBeforeInput"] = json!(true);
                        n["why"] = json!(
                            "The view differs from the revision only by changes made before the input (scrolling the target into view). Nothing changed after the input."
                        );
                    }
                    pass.note(n);
                }
                Tri::from_bool(after_input)
            }
        })
    }

    /// Wait until a condition is true (and, with `stable`, stays true that long).
    /// On the deadline, the error says whether the condition was last false or
    /// undecidable, and why. A condition that can never be decided ends at once.
    pub async fn wait_for(&self, p: &Predicate, stable: Option<Duration>, deadline: Instant) -> Res<Value> {
        self.wait_in(p, stable, None, None, None, deadline).await
    }

    /// Wait for an action's expectation after its input, judging `changedSince`
    /// against the views sampled just before the input ([`Session::sample`]).
    /// `input_at` is when the input was sent: with `--experiment quiet-stop`
    /// the wait may end early from then on (`quiet_stop_due`).
    pub async fn verify_after_input(&self, p: &Predicate, sample: &Sample, input_at: Instant, deadline: Instant) -> Res<Value> {
        let quiet_from = self.experiments.quiet_stop.then_some(input_at);
        self.wait_in(p, None, Some(sample.bases.clone()), sample.downloads_mark, quiet_from, deadline).await
    }

    /// `--experiment quiet-stop` (H6): when an unmet expectation may stop
    /// waiting. The page must have been quiet for [`QUIET_STOP`] since the
    /// later of the input, its last DOM activity report and its last request
    /// start or end, with no navigation pending, no request of the tab in
    /// flight and no dialog open. Returns the instant it may stop (in the
    /// future while quiet so far) or None while the page is busy.
    ///
    /// What it cannot see, and so can stop too early on: a result shown after
    /// a timer longer than [`QUIET_STOP`] with no activity before it, and
    /// requests made by out-of-process frames or workers. The fixtures'
    /// delayed results all come within 1.2 s; the regression tests hold that.
    pub(super) fn quiet_stop_due(&self, input_at: Instant) -> Option<Instant> {
        self.state.with(|s| {
            if s.nav_pending || s.dialog.is_some() || s.net_untracked || !s.net_inflight.is_empty() {
                return None;
            }
            let since = [Some(input_at), s.last_change, s.net_last].into_iter().flatten().max().unwrap_or(input_at);
            Some(since.max(input_at) + QUIET_STOP)
        })
    }

    async fn wait_in(
        &self,
        p: &Predicate,
        stable: Option<Duration>,
        rebase: Option<Arc<Bases>>,
        downloads_after: Option<u64>,
        quiet_from: Option<Instant>,
        deadline: Instant,
    ) -> Res<Value> {
        let started = Instant::now();
        let mut rx = self.state.subscribe();
        let mut true_since: Option<Instant> = None;
        // The last complete evaluation and what it saw.
        let mut last: Option<(Tri, Vec<Value>)> = None;
        loop {
            rx.borrow_and_update();
            let at = Instant::now();
            let mut pass = Pass { rebase: rebase.clone(), downloads_after, ..Pass::default() };
            let r = match Box::pin(self.eval_in(p, &mut pass, deadline)).await {
                Ok(r) => Some(r),
                // A probe cut off by this wait's own deadline: the condition was
                // still unmet, not a browser stall. Report the last complete check.
                Err(e) if e.code == ErrorCode::Deadline && Instant::now() >= deadline => None,
                Err(e) => return Err(e),
            };
            if let Some(r) = &r {
                last = Some((r.clone(), std::mem::take(&mut pass.notes)));
            }
            match (&r, stable) {
                (Some(Tri::True), None) => return Ok(json!({"met": true, "waitedMs": crate::exec::ms(started.elapsed())})),
                (Some(Tri::True), Some(hold)) => {
                    let since = *true_since.get_or_insert(at);
                    if at.saturating_duration_since(since) >= hold {
                        return Ok(
                            json!({"met": true, "stableMs": hold.as_millis() as u64, "waitedMs": crate::exec::ms(started.elapsed())}),
                        );
                    }
                }
                // Waiting cannot help: stop now and say why (S4a #4).
                // A failed download is the one case that is decided: the
                // condition is false for good, not unreadable.
                (Some(Tri::Never(code, why)), _) => {
                    let (_, notes) = last.take().expect("just set");
                    let (lead, seen) = if *code == ErrorCode::TransferFailed {
                        ("The condition can never become true", "false")
                    } else {
                        ("The condition can never be decided", "unknown")
                    };
                    return Err(BrowserError::new(*code, format!("{lead}: {why}")).detail(unmet_detail(
                        seen,
                        Some(why),
                        notes,
                        started,
                        true,
                    )));
                }
                _ => true_since = None,
            }
            let now = Instant::now();
            // `--experiment quiet-stop`: a condition seen false (not merely
            // undecided) on a page quiet since the input stops here, as at the
            // deadline, with `detail.quiet` saying why it stopped early.
            let quiet_due = quiet_from.and_then(|t| self.quiet_stop_due(t));
            if let (Some(due), Some((Tri::False, _))) = (quiet_due, &last)
                && now >= due
                && now < deadline
            {
                let (_, notes) = last.take().expect("matched");
                let mut d = unmet_detail("false", None, notes, started, false);
                d["quiet"] = json!({"quietMs": QUIET_STOP.as_millis() as u64});
                return Err(BrowserError::deadline("The condition did not become true, and the page stayed quiet.").detail(d));
            }
            if now >= deadline {
                let waited = started;
                return Err(match last {
                    None => BrowserError::deadline(
                        "The condition could not be checked even once before the deadline (the page did not answer in time).",
                    )
                    .detail(unmet_detail("unsampled", None, Vec::new(), waited, false)),
                    // Undecidable is not the same as false: say why, so the caller
                    // can fix the condition instead of waiting longer.
                    Some((Tri::Unknown(why), notes)) => {
                        BrowserError::deadline(format!("The condition could not be decided before the deadline: {why}"))
                            .detail(unmet_detail("unknown", Some(&why), notes, waited, false))
                    }
                    Some((_, notes)) if true_since.is_some() => {
                        BrowserError::deadline("The condition became true but did not stay true long enough before the deadline.")
                            .detail(unmet_detail("unstable", None, notes, waited, false))
                    }
                    Some((_, notes)) => BrowserError::deadline("The condition did not become true before the deadline.")
                        .detail(unmet_detail("false", None, notes, waited, false)),
                });
            }
            // Next check: on page activity (not sooner than MIN_SPACING) or after
            // SAMPLE, or when a stable hold would complete.
            let mut wake = (now + SAMPLE).min(deadline);
            if let Some(due) = quiet_due {
                wake = wake.min(due.max(now + MIN_SPACING));
            }
            if let (Some(since), Some(hold)) = (true_since, stable) {
                wake = wake.min(since + hold);
            }
            let _ = tokio::time::timeout_at(wake, rx.changed()).await;
            let earliest = at + MIN_SPACING;
            if Instant::now() < earliest {
                tokio::time::sleep_until(earliest.min(deadline)).await;
            }
        }
    }
}

/// The answer for a target that did not resolve to one element, with a note
/// naming the candidates (page-derived, capped; see `Session::candidate`).
fn undecided(found: Found, kind: &str, sel: &Selector, pass: &mut Pass) -> Tri {
    match found {
        Found::Undecided(why, candidates) => {
            let mut n = json!({"condition": kind, "target": Session::describe(sel), "reason": why});
            if !candidates.is_empty() {
                n["candidates"] = json!(candidates);
            }
            pass.note(n);
            Tri::Unknown(why)
        }
        Found::Never(why) => {
            pass.note(json!({"condition": kind, "target": Session::describe(sel), "reason": why}));
            Tri::Never(ErrorCode::StaleRef, why)
        }
        Found::One(_) | Found::Absent => unreachable!("only unresolved targets"),
    }
}

/// Text with formatting removed, to explain (never to decide) a mismatch:
/// letters and digits only, lower case.
fn normalized(s: &str) -> String {
    s.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

/// Error detail for a condition that was not met (S4a #2): how it last
/// evaluated (`false`, `unknown`, `unstable`, or `unsampled` when no check
/// completed), why, what the last check saw, how long it waited, and whether
/// waiting longer could ever help.
fn unmet_detail(last: &str, why: Option<&str>, observed: Vec<Value>, started: Instant, permanent: bool) -> Value {
    let mut d = json!({"last": last, "waitedMs": crate::exec::ms(started.elapsed())});
    if let Some(w) = why {
        d["reason"] = json!(w);
    }
    if !observed.is_empty() {
        d["observed"] = json!(observed);
    }
    if permanent {
        d["permanent"] = json!(true);
    }
    d
}

/// Failures that leave a condition undecided rather than false.
fn is_undecided(e: &BrowserError) -> bool {
    matches!(e.code, ErrorCode::Ambiguous | ErrorCode::StaleRef)
}

#[cfg(test)]
mod tests {
    use super::same_ignoring_focus;
    use serde_json::json;

    #[test]
    fn focus_alone_is_not_a_change() {
        let before = vec![json!({"ref": "e1", "role": "button", "name": "Edit"})];
        let focused = vec![json!({"ref": "e1", "role": "button", "name": "Edit", "states": {"focused": true}})];
        let pressed = vec![json!({"ref": "e1", "role": "button", "name": "Edit", "states": {"focused": true, "pressed": true}})];
        assert!(same_ignoring_focus(&before, &focused));
        assert!(!same_ignoring_focus(&before, &pressed));
        assert!(!same_ignoring_focus(&before, &[]));
    }
}

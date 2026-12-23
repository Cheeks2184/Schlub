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

use std::time::Duration;

use serde_json::{Value, json};
use tokio::time::Instant;

use super::index::PageIndex;
use super::locate::{RefState, Target, fresh_index};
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
}

impl Tri {
    pub fn is_true(&self) -> bool {
        matches!(self, Tri::True)
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Tri::True => "true",
            Tri::False => "false",
            Tri::Unknown(_) => "unknown",
        }
    }

    fn from_bool(b: bool) -> Tri {
        if b { Tri::True } else { Tri::False }
    }
}

/// One evaluation pass: the page index is read lazily, once.
#[derive(Default)]
struct Pass {
    index: Option<(PageIndex, String)>,
}

impl Pass {
    async fn index<'a>(&'a mut self, s: &Session, deadline: Instant) -> Res<&'a (PageIndex, String)> {
        if self.index.is_none() {
            self.index = Some(fresh_index(s, deadline).await?);
        }
        Ok(self.index.as_ref().expect("just set"))
    }
}

/// How a target resolved for a condition.
enum Found {
    One(Target),
    Absent,
    Undecided(String),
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

/// Visible text of an element, whitespace-normalized (values of fields excluded).
/// The text a person sees in an element: for an editable field its current
/// value (an `<input>` has no inner text), for a `<select>` its selected
/// options, otherwise its rendered text. A password field is never read and
/// answers `{secret: true}`: comparing it with a guess would leak it bit by bit.
pub const TEXT_FN: &str = r#"function(max) {
  if (!this.isConnected) return null;
  let t;
  if (this instanceof HTMLInputElement) {
    if (this.type === 'password') return {secret: true};
    t = ['checkbox', 'radio', 'button', 'submit', 'reset', 'image', 'file', 'hidden'].includes(this.type) ? '' : this.value;
  } else if (this instanceof HTMLTextAreaElement) {
    t = this.value;
  } else if (this instanceof HTMLSelectElement) {
    t = Array.from(this.selectedOptions).map(o => o.text).join(' ');
  } else {
    t = (typeof this.innerText === 'string' ? this.innerText : this.textContent) || '';
  }
  return t.replace(/\s+/g, ' ').trim().slice(0, max);
}"#;

impl Session {
    /// Evaluate a condition once.
    pub async fn eval(&self, p: &Predicate, deadline: Instant) -> Res<Tri> {
        let mut pass = Pass::default();
        Box::pin(self.eval_in(p, &mut pass, deadline)).await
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
            Predicate::All(parts) => {
                let mut unknown = None;
                for q in parts {
                    match Box::pin(self.eval_in(q, pass, deadline)).await? {
                        Tri::False => return Ok(Tri::False),
                        Tri::Unknown(why) => unknown = unknown.or(Some(why)),
                        Tri::True => {}
                    }
                }
                return Ok(unknown.map_or(Tri::True, Tri::Unknown));
            }
            Predicate::Any(parts) => {
                let mut unknown = None;
                for q in parts {
                    match Box::pin(self.eval_in(q, pass, deadline)).await? {
                        Tri::True => return Ok(Tri::True),
                        Tri::Unknown(why) => unknown = unknown.or(Some(why)),
                        Tri::False => {}
                    }
                }
                return Ok(unknown.map_or(Tri::False, Tri::Unknown));
            }
            _ => {}
        }
        self.check_alive()?;
        Ok(match p {
            Predicate::Visible(sel) => match self.find(sel, pass, deadline).await? {
                Found::One(t) => Tri::from_bool(self.is_visible(t.backend, deadline).await?),
                Found::Absent => Tri::False,
                Found::Undecided(why) => Tri::Unknown(why),
            },
            Predicate::Hidden(sel) => match self.find(sel, pass, deadline).await? {
                Found::One(t) => Tri::from_bool(!self.is_visible(t.backend, deadline).await?),
                Found::Absent => Tri::True,
                Found::Undecided(why) => Tri::Unknown(why),
            },
            Predicate::Enabled(sel, want) => match self.find(sel, pass, deadline).await? {
                Found::One(t) => match self.call_on(t.backend, DISABLED_FN, vec![], deadline).await? {
                    Some(Value::Bool(disabled)) => Tri::from_bool(disabled != *want),
                    _ => Tri::False,
                },
                Found::Absent => Tri::False,
                Found::Undecided(why) => Tri::Unknown(why),
            },
            Predicate::Checked(sel, want) => match self.find(sel, pass, deadline).await? {
                Found::One(t) => match self.call_on(t.backend, CHECKED_FN, vec![], deadline).await? {
                    Some(Value::Bool(c)) => Tri::from_bool(c == *want),
                    // Mixed is neither checked nor unchecked.
                    Some(Value::String(s)) if s == "mixed" => Tri::False,
                    Some(Value::String(_)) => Tri::Unknown("The target cannot be checked or unchecked.".into()),
                    _ => Tri::False,
                },
                Found::Absent => Tri::False,
                Found::Undecided(why) => Tri::Unknown(why),
            },
            Predicate::TextEquals(sel, text) => match self.find(sel, pass, deadline).await? {
                Found::One(t) => {
                    let max = json!(text.len() + 1);
                    match self.call_on(t.backend, TEXT_FN, vec![json!({"value": max})], deadline).await? {
                        Some(Value::String(actual)) => Tri::from_bool(actual == *text),
                        Some(Value::Object(o)) if o.contains_key("secret") => {
                            Tri::Unknown("Password fields are never read, so their text cannot be compared.".into())
                        }
                        _ => Tri::False,
                    }
                }
                Found::Absent => Tri::False,
                Found::Undecided(why) => Tri::Unknown(why),
            },
            Predicate::Count { target, min, max } => {
                let n = match &target.kind {
                    SelectorKind::Ref(_) => match self.find(target, pass, deadline).await? {
                        Found::One(_) => Some(1),
                        Found::Absent => Some(0),
                        Found::Undecided(why) => return Ok(Tri::Unknown(why)),
                    },
                    _ => {
                        let (idx, loader) = pass.index(self, deadline).await?;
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
                            Err(e) if is_undecided(&e) => return Ok(Tri::Unknown(e.message)),
                            Err(e) if e.code == ErrorCode::NotFound => Some(0),
                            Err(e) => return Err(e),
                        }
                    }
                };
                let n = n.unwrap_or(0);
                Tri::from_bool(min.is_none_or(|m| n >= m) && max.is_none_or(|m| n <= m))
            }
            Predicate::ChangedSince(rev) => self.changed_since(*rev, pass, deadline).await?,
            Predicate::Dialog | Predicate::UrlMatches { .. } | Predicate::DocumentReady(_) | Predicate::All(_) | Predicate::Any(_) => {
                unreachable!("handled above")
            }
        })
    }

    /// Resolve a condition's target strictly, mapping failures to absent or
    /// undecided. Only transport-level failures are errors.
    async fn find(&self, sel: &Selector, pass: &mut Pass, deadline: Instant) -> Res<Found> {
        let (idx, loader) = pass.index(self, deadline).await?;
        if let SelectorKind::Ref(r) = &sel.kind {
            return Ok(match self.ref_state(idx, loader, r, deadline).await? {
                RefState::Live(t) => Found::One(t),
                RefState::Gone => Found::Absent,
                RefState::Changed | RefState::Retired => Found::Undecided(format!(
                    "Ref {r} no longer points at the element it was issued for, so the condition cannot be checked."
                )),
                RefState::Unknown => Found::Undecided(format!("Ref {r} was never issued in this session.")),
            });
        }
        match self.matches(idx, loader, sel, deadline).await {
            Ok(hits) => Ok(match hits.as_slice() {
                [] => Found::Absent,
                [h] => Found::One(self.target_for(idx, loader, *h)),
                many => Found::Undecided(format!("{} elements match the condition's target, so it cannot be checked.", many.len())),
            }),
            Err(e) if is_undecided(&e) => Ok(Found::Undecided(e.message)),
            Err(e) if e.code == ErrorCode::NotFound => Ok(Found::Absent),
            Err(e) => Err(e),
        }
    }

    /// Has the stored view `rev` changed? Compares a fresh read with the same
    /// filters, exactly. A replaced document counts as changed.
    async fn changed_since(&self, rev: u64, pass: &mut Pass, deadline: Instant) -> Res<Tri> {
        let (idx, loader) = pass.index(self, deadline).await?;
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
            Err(Unusable::Unknown) => return Ok(Tri::Unknown(format!("Revision r{rev} is not available (never issued or too old)."))),
            Err(Unusable::Incomplete) => return Ok(Tri::Unknown(format!("Revision r{rev} was too large to compare."))),
        };
        let scope = match &base.spec.scope {
            None => None,
            Some(r) => match self.ref_state(idx, loader, r, deadline).await? {
                RefState::Live(Target { node: Some(i), .. }) => Some(i),
                // The scope element itself is gone or changed: the view changed.
                _ => return Ok(Tri::True),
            },
        };
        let scrollers = self.scrollers(deadline).await?;
        let (records, complete) = {
            let mut refs = self.refs.lock().expect("refs poisoned");
            view::build(idx, &base.spec, scope, loader, &scrollers, &mut refs)
        };
        if !complete {
            return Ok(Tri::Unknown("The view is too large to compare.".into()));
        }
        // Focus moves with every click and key press, so it would make almost
        // any action look effective: `changedSince` compares the view without it.
        Ok(Tri::from_bool(!same_ignoring_focus(&records, &base.records)))
    }

    /// Wait until a condition is true (and, with `stable`, stays true that long).
    /// On the deadline, the error says whether the condition was last false or
    /// undecidable, and why.
    pub async fn wait_for(&self, p: &Predicate, stable: Option<Duration>, deadline: Instant) -> Res<Value> {
        let started = Instant::now();
        let mut rx = self.state.subscribe();
        let mut true_since: Option<Instant> = None;
        let mut last: Option<Tri> = None;
        loop {
            rx.borrow_and_update();
            let at = Instant::now();
            let r = match self.eval(p, deadline).await {
                Ok(r) => r,
                // A probe cut off by this wait's own deadline: the condition was
                // still unmet, not a browser stall. Report the last complete check.
                Err(e) if e.code == ErrorCode::Deadline && Instant::now() >= deadline => last.take().unwrap_or(Tri::False),
                Err(e) => return Err(e),
            };
            last = Some(r.clone());
            match (&r, stable) {
                (Tri::True, None) => return Ok(json!({"met": true, "waitedMs": crate::exec::ms(started.elapsed())})),
                (Tri::True, Some(hold)) => {
                    let since = *true_since.get_or_insert(at);
                    if at.saturating_duration_since(since) >= hold {
                        return Ok(
                            json!({"met": true, "stableMs": hold.as_millis() as u64, "waitedMs": crate::exec::ms(started.elapsed())}),
                        );
                    }
                }
                _ => true_since = None,
            }
            let now = Instant::now();
            if now >= deadline {
                return Err(match (r, true_since) {
                    // Undecidable is not the same as false: say why, so the caller
                    // can fix the condition instead of waiting longer.
                    (Tri::Unknown(why), _) => {
                        BrowserError::deadline(format!("The condition could not be decided before the deadline: {why}"))
                            .detail(json!({"last": "unknown"}))
                    }
                    (_, Some(_)) => {
                        BrowserError::deadline("The condition became true but did not stay true long enough before the deadline.")
                    }
                    _ => BrowserError::deadline("The condition did not become true before the deadline."),
                });
            }
            // Next check: on page activity (not sooner than MIN_SPACING) or after
            // SAMPLE, or when a stable hold would complete.
            let mut wake = (now + SAMPLE).min(deadline);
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

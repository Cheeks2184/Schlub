//! Actions (`click`, `fill`) and conditions (`visible`, `hidden`).
//!
//! The action algorithm follows docs/architecture.md ("Action algorithm"):
//!
//! 1. resolve the target strictly;
//! 2. evaluate the expectation *before* dispatch, so an already-true condition is
//!    not mistaken for evidence;
//! 3. wait (within the deadline) until the target is attached, enabled, visible,
//!    stable across an animation frame and actually receives the pointer at its
//!    centre (hit test, never forcing through an overlay);
//! 4. revalidate document, attachment and policy immediately before input, then mark
//!    the dispatch boundary and send real browser input events;
//! 5. observe the requested evidence by re-evaluating on page changes and short
//!    sampling. A dispatched action is never repeated automatically.

use std::time::Duration;

use serde_json::{Value, json};
use tokio::time::Instant;

use super::locate::{Target, quad_area};
use super::session::Session;
use super::{BrowserError, DispatchMark, Res};
use crate::protocol::outcome::{ErrorCode, Warning};
use crate::protocol::request::{ActArgs, Action, Predicate, PredicateKind, Selector};

/// How often conditions and actionability are re-sampled when no page event arrives.
const SAMPLE: Duration = Duration::from_millis(40);
/// Times a semantic selector may be re-resolved when its node disappears before
/// dispatch (e.g. a framework re-render). Refs are never re-resolved.
const MAX_RERESOLVE: usize = 2;

const ACTIONABILITY_FN: &str = r#"function() {
  if (!this.isConnected || this.ownerDocument !== document) return {attached: false};
  const disabled = (typeof this.matches === 'function' && this.matches(':disabled'))
    || !!(this.closest && this.closest('[aria-disabled="true"]'));
  return {attached: true, disabled};
}"#;

const EDITABLE_FN: &str = r#"function() {
  if (!this.isConnected || this.ownerDocument !== document) return {attached: false};
  const t = this;
  const blocked = (e) => e.disabled || !!e.closest('[aria-disabled="true"]');
  if (t instanceof HTMLInputElement) {
    if (t.type === 'password') return {attached: true, why: 'password'};
    if (!['text', 'search', 'email', 'url', 'tel', 'number'].includes(t.type)) return {attached: true, why: 'type'};
    if (blocked(t)) return {attached: true, why: 'disabled'};
    if (t.readOnly) return {attached: true, why: 'readonly'};
    return {attached: true, kind: 'value'};
  }
  if (t instanceof HTMLTextAreaElement) {
    if (blocked(t)) return {attached: true, why: 'disabled'};
    if (t.readOnly) return {attached: true, why: 'readonly'};
    return {attached: true, kind: 'value'};
  }
  if (t.isContentEditable) return {attached: true, kind: 'content'};
  return {attached: true, why: 'not_editable'};
}"#;

const SELECT_ALL_FN: &str = r#"function() {
  this.focus();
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

const VALUE_FN: &str = r#"function() {
  return (this instanceof HTMLInputElement || this instanceof HTMLTextAreaElement) ? this.value : this.innerText;
}"#;

const CONTAINS_FN: &str = r#"function(hit) {
  let n = hit;
  while (n) { if (n === this) return true; n = n.parentNode || n.host || null; }
  return false;
}"#;

/// Result of one action.
#[derive(Debug, Clone)]
pub struct ActResult {
    pub verified: bool,
    pub evidence: Value,
    pub target: Value,
    pub warnings: Vec<Warning>,
}

/// Why actionability is still pending, for the error if the deadline passes.
#[derive(Debug, Clone, Copy)]
enum Pending {
    Disabled,
    Invisible,
    Moving,
    Occluded,
}

impl Session {
    /// Evaluate a condition once.
    pub async fn eval_predicate(&self, p: &Predicate, deadline: Instant) -> Res<bool> {
        self.check_alive()?;
        let visible = match self.resolve_optional(&p.target, deadline).await? {
            None => false,
            Some(t) => self.quads(t.backend, deadline).await?.iter().any(|q| quad_area(q) > 0.0),
        };
        Ok(match p.kind {
            PredicateKind::Visible => visible,
            PredicateKind::Hidden => !visible,
        })
    }

    /// Wait until a condition holds or the deadline passes.
    pub async fn wait_predicate(&self, p: &Predicate, deadline: Instant) -> Res<()> {
        let mut rx = self.state.subscribe();
        let not_met = || BrowserError::deadline("The condition did not become true before the deadline.");
        loop {
            rx.borrow_and_update();
            match self.eval_predicate(p, deadline).await {
                Ok(true) => return Ok(()),
                Ok(false) => {}
                // A probe cut off by this wait's own deadline means the condition
                // was still unmet, not that the browser stalled.
                Err(e) if e.code == ErrorCode::Deadline && Instant::now() >= deadline => return Err(not_met()),
                Err(e) => return Err(e),
            }
            if Instant::now() >= deadline {
                return Err(not_met());
            }
            let nap = (Instant::now() + SAMPLE).min(deadline);
            let _ = tokio::time::timeout_at(nap, rx.changed()).await;
        }
    }

    /// Perform one action with optional expectation.
    pub async fn act(&self, args: &ActArgs, mark: &DispatchMark, deadline: Instant) -> Res<ActResult> {
        let mut target = self.resolve(&args.target, deadline).await.map_err(|e| e.phase("resolve"))?;
        // Pre-state: an expectation that is already true cannot serve as evidence.
        let before = match &args.expect {
            Some(p) => Some(self.eval_predicate(p, deadline).await.map_err(|e| e.phase("resolve"))?),
            None => None,
        };
        let mut warnings = Vec::new();
        let mut evidence = json!({});
        let mut action_verified = true;
        match &args.action {
            Action::Click => {
                let point = self.ready_for_click(&args.target, &mut target, deadline).await?;
                self.dispatch_click(point, mark, deadline).await?;
                evidence = json!({"kind": "dispatch", "input": "click"});
            }
            Action::Fill { text } => {
                let kind = self.ready_for_fill(&args.target, &mut target, deadline).await?;
                let matches = self.dispatch_fill(&target, kind, text, mark, deadline).await?;
                evidence = json!({"kind": "value", "matches": matches});
                if !matches {
                    action_verified = false;
                    warnings.push(Warning::new(
                        "value_changed",
                        "The field holds a different value than the text sent (the site may have reformatted or rejected it).",
                    ));
                }
            }
        }
        let target_json = json!({"ref": target.r#ref, "role": target.role, "name": super::locate::truncate(&target.name, 80), "source": "untrusted_page"});
        let Some(expect) = &args.expect else {
            // Without an expectation, a dispatched click is all we can claim. A fill
            // is verified by reading the value back.
            let verified = matches!(args.action, Action::Fill { .. }) && action_verified;
            return Ok(ActResult { verified, evidence, target: target_json, warnings });
        };
        let before = before.unwrap_or(false);
        self.verify_after_dispatch(expect, deadline).await?;
        let mut ev = json!({"kind": kind_name(expect.kind), "before": before, "after": true});
        if let Action::Fill { .. } = args.action {
            ev["valueMatches"] = json!(action_verified);
        }
        if before {
            warnings.push(Warning::new(
                "expectation_already_met",
                "The expected condition was already true before the action, so it does not show that the action worked.",
            ));
        }
        Ok(ActResult { verified: !before && action_verified, evidence: ev, target: target_json, warnings })
    }

    /// After dispatch every failure is an uncertain outcome, reported as such.
    async fn verify_after_dispatch(&self, expect: &Predicate, deadline: Instant) -> Res<()> {
        match self.wait_predicate(expect, deadline).await {
            Ok(()) => Ok(()),
            Err(e) if e.code == ErrorCode::Deadline => Err(BrowserError::new(
                ErrorCode::OutcomeUnknown,
                "The action was sent, but the expected result did not appear in time. Check the site before trying again.",
            )
            .phase("verify")),
            Err(e) => Err(e.phase("verify")),
        }
    }

    /// Re-resolve a semantic selector whose node vanished; refs go stale instead.
    async fn reresolve(&self, sel: &Selector, target: &mut Target, attempts: &mut usize, deadline: Instant) -> Res<()> {
        if matches!(sel, Selector::Ref(_)) || *attempts >= MAX_RERESOLVE {
            if let Selector::Ref(r) = sel {
                self.refs.lock().expect("refs poisoned").retire(r);
            }
            return Err(BrowserError::new(
                ErrorCode::StaleRef,
                "The target was replaced or removed before it could be used. Observe again.",
            )
            .phase("actionability"));
        }
        *attempts += 1;
        *target = self.resolve(sel, deadline).await.map_err(|e| e.phase("resolve"))?;
        Ok(())
    }

    /// Wait for click actionability; returns the viewport point to press.
    async fn ready_for_click(&self, sel: &Selector, target: &mut Target, deadline: Instant) -> Res<(f64, f64)> {
        let mut attempts = 0;
        let mut pending;
        loop {
            self.check_alive().map_err(|e| e.phase("actionability"))?;
            let st = self.call_on(target.backend, ACTIONABILITY_FN, vec![], deadline).await?;
            match st {
                Some(v) if v["attached"] == true => {
                    if v["disabled"] == true {
                        pending = Pending::Disabled;
                    } else {
                        match self.stable_point(target.backend, deadline).await? {
                            Err(p) => pending = p,
                            Ok(pt) => {
                                if self.hit_target(target.backend, pt, deadline).await? {
                                    self.revalidate(target, deadline).await?;
                                    return Ok(pt);
                                }
                                pending = Pending::Occluded;
                            }
                        }
                    }
                }
                _ => {
                    self.reresolve(sel, target, &mut attempts, deadline).await?;
                    continue;
                }
            }
            if Instant::now() + SAMPLE >= deadline {
                return Err(not_ready(pending));
            }
            tokio::time::sleep(SAMPLE).await;
        }
    }

    /// Scroll into view and sample the content box twice across an animation frame.
    async fn stable_point(&self, backend: i64, deadline: Instant) -> Res<Result<(f64, f64), Pending>> {
        let _ = self.page("DOM.scrollIntoViewIfNeeded", json!({"backendNodeId": backend}), deadline).await;
        let q1 = self.quads(backend, deadline).await?;
        let Some(first) = q1.iter().find(|q| quad_area(q) > 0.0).copied() else {
            return Ok(Err(Pending::Invisible));
        };
        self.animation_frame(deadline).await;
        let q2 = self.quads(backend, deadline).await?;
        let Some(second) = q2.iter().find(|q| quad_area(q) > 0.0).copied() else {
            return Ok(Err(Pending::Invisible));
        };
        if first.iter().zip(second.iter()).any(|(a, b)| (a - b).abs() > 0.5) {
            return Ok(Err(Pending::Moving));
        }
        let cx = (second[0] + second[2] + second[4] + second[6]) / 4.0;
        let cy = (second[1] + second[3] + second[5] + second[7]) / 4.0;
        Ok(Ok((cx, cy)))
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

    /// Does the element (or its descendant) receive a pointer event at `pt`?
    async fn hit_target(&self, backend: i64, pt: (f64, f64), deadline: Instant) -> Res<bool> {
        let hit = match self
            .page(
                "DOM.getNodeForLocation",
                json!({"x": pt.0.round() as i64, "y": pt.1.round() as i64, "includeUserAgentShadowDOM": false, "ignorePointerEventsNone": false}),
                deadline,
            )
            .await
        {
            Ok(v) => v,
            Err(crate::cdp::CdpError::Protocol { .. }) => return Ok(false),
            Err(e) => return Err(e.into()),
        };
        let Some(hit_backend) = hit["backendNodeId"].as_i64() else { return Ok(false) };
        if hit_backend == backend {
            return Ok(true);
        }
        let ctx = self.world(deadline).await?;
        let obj = match self
            .page("DOM.resolveNode", json!({"backendNodeId": hit_backend, "executionContextId": ctx, "objectGroup": "schlub"}), deadline)
            .await
        {
            Ok(v) => v,
            Err(crate::cdp::CdpError::Protocol { .. }) => return Ok(false),
            Err(e) => return Err(e.into()),
        };
        let Some(hit_obj) = obj["object"]["objectId"].as_str() else { return Ok(false) };
        let r = self.call_on(backend, CONTAINS_FN, vec![json!({"objectId": hit_obj})], deadline).await?;
        Ok(r == Some(Value::Bool(true)))
    }

    /// Final checks immediately before input: same document, still attached, page
    /// still on a permitted origin, nothing blocking.
    async fn revalidate(&self, target: &Target, deadline: Instant) -> Res<()> {
        self.check_alive().map_err(|e| e.phase("dispatch"))?;
        if self.current_loader().as_deref() != Some(target.loader.as_str()) || !self.in_top_document(target.backend, deadline).await? {
            return Err(BrowserError::new(ErrorCode::StaleRef, "The page changed just before the action. Observe again.").phase("dispatch"));
        }
        let url = self.state.with(|s| s.url.clone());
        if !self.policy.allows(&url) {
            return Err(BrowserError::new(ErrorCode::Denied, "The page is no longer on an allowed site.").phase("dispatch"));
        }
        Ok(())
    }

    async fn dispatch_click(&self, (x, y): (f64, f64), mark: &DispatchMark, deadline: Instant) -> Res<()> {
        let base = json!({"x": x, "y": y});
        self.page("Input.dispatchMouseEvent", merge(&base, json!({"type": "mouseMoved"})), deadline).await?;
        // Dispatch boundary: from here on the click may have had an effect.
        mark.mark();
        self.page(
            "Input.dispatchMouseEvent",
            merge(&base, json!({"type": "mousePressed", "button": "left", "buttons": 1, "clickCount": 1})),
            deadline,
        )
        .await
        .map_err(|e| BrowserError::from(e).phase("dispatch"))?;
        if let Err(e) = self
            .page(
                "Input.dispatchMouseEvent",
                merge(&base, json!({"type": "mouseReleased", "button": "left", "buttons": 0, "clickCount": 1})),
                deadline,
            )
            .await
        {
            // Never leave the button held down if the page is still there.
            if !self.conn.is_closed() {
                let release = Instant::now() + Duration::from_millis(500);
                let _ = self
                    .page(
                        "Input.dispatchMouseEvent",
                        merge(&base, json!({"type": "mouseReleased", "button": "left", "buttons": 0, "clickCount": 1})),
                        release,
                    )
                    .await;
            }
            return Err(BrowserError::from(e).phase("dispatch"));
        }
        Ok(())
    }

    /// Wait for fill actionability; returns "value" or "content".
    async fn ready_for_fill(&self, sel: &Selector, target: &mut Target, deadline: Instant) -> Res<String> {
        let mut attempts = 0;
        loop {
            self.check_alive().map_err(|e| e.phase("actionability"))?;
            let pending = match self.call_on(target.backend, EDITABLE_FN, vec![], deadline).await? {
                Some(v) if v["attached"] == true => match v["why"].as_str() {
                    Some("password") => {
                        return Err(BrowserError::new(
                            ErrorCode::HumanRequired,
                            "This is a password field. Passwords must be entered by a person, not sent by an agent.",
                        )
                        .phase("actionability"));
                    }
                    Some("disabled") => Pending::Disabled,
                    Some(_) => {
                        return Err(
                            BrowserError::new(ErrorCode::NotActionable, "The target is not an editable text field.").phase("actionability")
                        );
                    }
                    None => {
                        let _ = self.page("DOM.scrollIntoViewIfNeeded", json!({"backendNodeId": target.backend}), deadline).await;
                        if self.quads(target.backend, deadline).await?.iter().any(|q| quad_area(q) > 0.0) {
                            self.revalidate(target, deadline).await?;
                            return Ok(v["kind"].as_str().unwrap_or("value").to_string());
                        }
                        Pending::Invisible
                    }
                },
                _ => {
                    self.reresolve(sel, target, &mut attempts, deadline).await?;
                    continue;
                }
            };
            if Instant::now() + SAMPLE >= deadline {
                return Err(not_ready(pending));
            }
            tokio::time::sleep(SAMPLE).await;
        }
    }

    /// Replace the field's content with `text`; returns whether the value reads back equal.
    async fn dispatch_fill(&self, target: &Target, kind: String, text: &str, mark: &DispatchMark, deadline: Instant) -> Res<bool> {
        // Focus and selection already change page state (focus handlers can run).
        mark.mark();
        self.page("DOM.focus", json!({"backendNodeId": target.backend}), deadline)
            .await
            .map_err(|e| BrowserError::from(e).phase("dispatch"))?;
        let sel = self.call_on(target.backend, SELECT_ALL_FN, vec![], deadline).await?;
        if sel != Some(Value::String("ok".into())) {
            self.page(
                "Input.dispatchKeyEvent",
                json!({"type": "rawKeyDown", "key": "a", "code": "KeyA", "windowsVirtualKeyCode": 65, "modifiers": 2, "commands": ["selectAll"]}),
                deadline,
            )
            .await?;
            self.page(
                "Input.dispatchKeyEvent",
                json!({"type": "keyUp", "key": "a", "code": "KeyA", "windowsVirtualKeyCode": 65, "modifiers": 2}),
                deadline,
            )
            .await?;
        }
        if text.is_empty() {
            self.page(
                "Input.dispatchKeyEvent",
                json!({"type": "rawKeyDown", "key": "Delete", "code": "Delete", "windowsVirtualKeyCode": 46}),
                deadline,
            )
            .await?;
            self.page(
                "Input.dispatchKeyEvent",
                json!({"type": "keyUp", "key": "Delete", "code": "Delete", "windowsVirtualKeyCode": 46}),
                deadline,
            )
            .await?;
        } else {
            self.page("Input.insertText", json!({"text": text}), deadline).await.map_err(|e| BrowserError::from(e).phase("dispatch"))?;
        }
        let value = self.call_on(target.backend, VALUE_FN, vec![], deadline).await?;
        let actual = value.as_ref().and_then(Value::as_str).unwrap_or_default();
        Ok(if kind == "content" { actual.trim_end_matches('\n') == text } else { actual == text })
    }
}

fn kind_name(k: PredicateKind) -> &'static str {
    match k {
        PredicateKind::Visible => "visible",
        PredicateKind::Hidden => "hidden",
    }
}

fn not_ready(p: Pending) -> BrowserError {
    let (code, msg) = match p {
        Pending::Disabled => (ErrorCode::NotActionable, "The target stayed disabled until the deadline."),
        Pending::Invisible => (ErrorCode::NotActionable, "The target never became visible before the deadline."),
        Pending::Moving => (ErrorCode::NotActionable, "The target kept moving until the deadline."),
        Pending::Occluded => (ErrorCode::Occluded, "Something else covers the target, so it cannot be clicked safely."),
    };
    BrowserError::new(code, msg).phase("actionability")
}

fn merge(base: &Value, extra: Value) -> Value {
    let mut out = base.clone();
    if let (Some(o), Value::Object(e)) = (out.as_object_mut(), extra) {
        o.extend(e);
    }
    out
}

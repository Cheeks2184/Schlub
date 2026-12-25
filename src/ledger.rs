//! Per-lifetime request ledger.
//!
//! Every request ID that reaches execution in a persistent lifetime (`stdio`,
//! `mcp`, the Rust client) is remembered until the lifetime ends:
//!
//! * an identical repeat (same ID, same normalized request) never runs twice: it
//!   gets the in-flight status or the recorded result back;
//! * the same ID with different content is an `id_conflict`;
//! * `request status` / `cancel` / `recent` read and steer entries by ID.
//!
//! Requests that fail validation are not recorded (nothing ran, so the caller may
//! fix and resend under the same ID). `describe` and `request` calls are effect-free
//! reads and are not recorded either.
//!
//! Memory is bounded: compact receipts for up to `MAX_LEDGER_IDS` IDs, full results
//! for the most recent `LEDGER_FULL_RESULTS`. When the ID budget is exhausted new
//! work is refused rather than forgetting an old ID, because forgetting would let a
//! reused ID dispatch twice. The ledger is in memory only: a new lifetime starts
//! empty and can never replay work from an earlier one.

use std::collections::{HashMap, VecDeque};
use std::hash::{BuildHasher, Hasher, RandomState};
use std::sync::Arc;

use serde::Serialize;
use serde_json::Value;
use tokio::sync::watch;
use tokio::time::Instant;

use crate::limits;
use crate::protocol::outcome::{Effect, ErrorCode, Outcome};

/// 128-bit keyed digest of a canonical request. Keys are random per lifetime, so
/// digests are meaningless outside it and cannot be precomputed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Digest(u64, u64);

#[derive(Debug)]
pub struct Digester(RandomState, RandomState);

impl Default for Digester {
    fn default() -> Self {
        Digester(RandomState::new(), RandomState::new())
    }
}

impl Digester {
    /// Digest the request's canonical form: parsed JSON re-serialized with sorted
    /// keys and no insignificant whitespace, so formatting and key order do not
    /// matter but every value does.
    pub fn digest(&self, canonical: &[u8]) -> Digest {
        let h = |s: &RandomState| {
            let mut h = s.build_hasher();
            h.write(canonical);
            h.finish()
        };
        Digest(h(&self.0), h(&self.1))
    }
}

/// Canonical bytes for digesting. `serde_json::Map` is ordered (no
/// `preserve_order` feature), so re-serializing a `Value` sorts keys.
pub fn canonical(input: &[u8]) -> Option<Vec<u8>> {
    let v: Value = serde_json::from_slice(input).ok()?;
    serde_json::to_vec(&v).ok()
}

/// A compact, safe summary of a finished request.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Receipt {
    pub op: &'static str,
    pub ok: bool,
    pub effect: Effect,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<ErrorCode>,
    pub elapsed_ms: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub seq: Option<u64>,
}

#[derive(Debug)]
enum State {
    Pending { cancel: watch::Sender<bool>, started: Instant, cancel_requested: bool },
    Done { receipt: Receipt, full: Option<Arc<Outcome>> },
}

#[derive(Debug)]
struct Entry {
    digest: Digest,
    op: &'static str,
    state: State,
}

/// What to do with an incoming request.
#[derive(Debug)]
pub enum Admit {
    /// Run it; the receiver signals cancellation.
    Run(watch::Receiver<bool>),
    /// The identical request is still running.
    Pending,
    /// The identical request already finished: return this instead of running it.
    Replay { full: Option<Arc<Outcome>>, receipt: Receipt },
    /// Same ID, different request. Names the earlier request's operation and
    /// whether it has finished, so the refusal can say what the ID was used
    /// for and whether checking on it is worth a turn.
    Conflict { op: &'static str, done: bool },
    /// The lifetime's ID budget is used up.
    Full,
}

/// Public view of one entry for `request status` / `recent`.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StatusView {
    pub request_id: String,
    pub op: &'static str,
    /// `pending` or `done`.
    pub state: &'static str,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub cancel_requested: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub running_ms: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub receipt: Option<Receipt>,
}

#[derive(Debug, Default)]
pub struct Ledger {
    entries: HashMap<String, Entry>,
    /// IDs in admission order (oldest first), for `recent` and full-result eviction.
    order: VecDeque<String>,
    /// IDs whose full result is retained, oldest first.
    full: VecDeque<String>,
}

impl Ledger {
    pub fn admit(&mut self, id: &str, digest: Digest, op: &'static str) -> Admit {
        if let Some(e) = self.entries.get(id) {
            if e.digest != digest {
                return Admit::Conflict { op: e.op, done: matches!(e.state, State::Done { .. }) };
            }
            return match &e.state {
                State::Pending { .. } => Admit::Pending,
                State::Done { receipt, full } => Admit::Replay { full: full.clone(), receipt: receipt.clone() },
            };
        }
        if self.entries.len() >= limits::MAX_LEDGER_IDS {
            return Admit::Full;
        }
        let (tx, rx) = watch::channel(false);
        self.entries.insert(
            id.to_string(),
            Entry { digest, op, state: State::Pending { cancel: tx, started: Instant::now(), cancel_requested: false } },
        );
        self.order.push_back(id.to_string());
        Admit::Run(rx)
    }

    /// Record the result of an admitted request.
    pub fn finish(&mut self, id: &str, outcome: &Outcome) {
        let Some(e) = self.entries.get_mut(id) else { return };
        let receipt = Receipt {
            op: e.op,
            ok: outcome.ok,
            effect: outcome.effect,
            error: outcome.error.as_ref().map(|b| b.code),
            elapsed_ms: outcome.elapsed_ms,
            seq: outcome.seq,
        };
        e.state = State::Done { receipt, full: Some(Arc::new(outcome.clone())) };
        self.full.push_back(id.to_string());
        while self.full.len() > limits::LEDGER_FULL_RESULTS {
            if let Some(old) = self.full.pop_front()
                && let Some(State::Done { full, .. }) = self.entries.get_mut(&old).map(|e| &mut e.state)
            {
                *full = None;
            }
        }
    }

    /// Ask a pending request to stop. Returns its view, or `None` if unknown.
    pub fn cancel(&mut self, id: &str) -> Option<StatusView> {
        if let Some(Entry { state: State::Pending { cancel, cancel_requested, .. }, .. }) = self.entries.get_mut(id) {
            *cancel_requested = true;
            let _ = cancel.send(true);
        }
        self.status(id)
    }

    /// Cancel everything still running (end of lifetime).
    pub fn cancel_all(&mut self) {
        for e in self.entries.values_mut() {
            if let State::Pending { cancel, cancel_requested, .. } = &mut e.state {
                *cancel_requested = true;
                let _ = cancel.send(true);
            }
        }
    }

    pub fn status(&self, id: &str) -> Option<StatusView> {
        let e = self.entries.get(id)?;
        Some(match &e.state {
            State::Pending { started, cancel_requested, .. } => StatusView {
                request_id: id.to_string(),
                op: e.op,
                state: "pending",
                cancel_requested: *cancel_requested,
                running_ms: Some(started.elapsed().as_millis() as u64),
                receipt: None,
            },
            State::Done { receipt, .. } => StatusView {
                request_id: id.to_string(),
                op: e.op,
                state: "done",
                cancel_requested: false,
                running_ms: None,
                receipt: Some(receipt.clone()),
            },
        })
    }

    /// Most recent first.
    pub fn recent(&self, n: usize) -> Vec<StatusView> {
        self.order.iter().rev().take(n).filter_map(|id| self.status(id)).collect()
    }

    /// Whether this ID was admitted in this lifetime.
    pub fn contains(&self, id: &str) -> bool {
        self.entries.contains_key(id)
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::outcome::{ErrorBody, Outcome};

    fn d(x: &str) -> Digest {
        Digest(x.len() as u64, x.bytes().map(u64::from).sum())
    }

    #[test]
    fn canonical_form_ignores_layout_and_key_order() {
        let a = canonical(br#"{"b":1,"a":{"y":2,"x":[1,2]}}"#).unwrap();
        let b = canonical(b"{ \"a\" : {\"x\":[1, 2], \"y\":2}, \"b\":1 }").unwrap();
        assert_eq!(a, b);
        let dg = Digester::default();
        assert_eq!(dg.digest(&a), dg.digest(&b));
        assert_ne!(dg.digest(&a), dg.digest(&canonical(br#"{"b":2,"a":{"y":2,"x":[1,2]}}"#).unwrap()));
    }

    #[test]
    fn repeats_replay_and_conflicts_are_detected() {
        let mut l = Ledger::default();
        assert!(matches!(l.admit("a", d("x"), "act"), Admit::Run(_)));
        assert!(matches!(l.admit("a", d("x"), "act"), Admit::Pending));
        assert!(matches!(l.admit("a", d("yy"), "act"), Admit::Conflict { .. }));
        l.finish("a", &Outcome::success(Some("a".into()), Effect::Verified, None, 5));
        match l.admit("a", d("x"), "act") {
            Admit::Replay { full: Some(o), receipt } => {
                assert_eq!(o.effect, Effect::Verified);
                assert_eq!(receipt.effect, Effect::Verified);
            }
            other => panic!("{other:?}"),
        }
        assert!(matches!(l.admit("a", d("yy"), "act"), Admit::Conflict { .. }));
    }

    #[test]
    fn cancellation_reaches_the_runner() {
        let mut l = Ledger::default();
        let Admit::Run(mut rx) = l.admit("slow", d("x"), "wait") else { panic!() };
        assert!(!*rx.borrow_and_update());
        let v = l.cancel("slow").unwrap();
        assert_eq!((v.state, v.cancel_requested), ("pending", true));
        assert!(*rx.borrow_and_update());
        assert!(l.cancel("nope").is_none());
        l.finish("slow", &Outcome::failure(Some("slow".into()), ErrorBody::new(crate::protocol::outcome::ErrorCode::Cancelled, "c"), 3));
        assert_eq!(l.status("slow").unwrap().receipt.unwrap().error, Some(crate::protocol::outcome::ErrorCode::Cancelled));
    }

    #[test]
    fn memory_is_bounded_without_forgetting_ids() {
        let mut l = Ledger::default();
        for i in 0..limits::MAX_LEDGER_IDS {
            let id = format!("r{i}");
            assert!(matches!(l.admit(&id, d("x"), "observe"), Admit::Run(_)));
            l.finish(&id, &Outcome::success(Some(id.clone()), Effect::None, None, 1));
        }
        assert_eq!(l.full.len(), limits::LEDGER_FULL_RESULTS);
        // The oldest ID still replays (compact receipt) and still conflicts.
        assert!(matches!(l.admit("r0", d("x"), "observe"), Admit::Replay { full: None, .. }));
        assert!(matches!(l.admit("r0", d("zz"), "observe"), Admit::Conflict { .. }));
        assert!(matches!(l.admit("new", d("x"), "observe"), Admit::Full));
        let recent = l.recent(3);
        assert_eq!(recent[0].request_id, format!("r{}", limits::MAX_LEDGER_IDS - 1));
        assert_eq!(recent.len(), 3);
    }
}

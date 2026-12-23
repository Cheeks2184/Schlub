//! `events`: an ordered page of what happened on the page since a sequence
//! number, with bounded long polling.
//!
//! The event pump records navigations, document readiness, merged DOM activity
//! (`changed`), focus moves, dialogs and loss of the page in a bounded ring with
//! session-wide sequence numbers. A reader resumes with `after` = the `next` it
//! was given. If the ring already dropped events the reader has not seen, the
//! answer says `gap: true`: the reader must refresh its view instead of assuming
//! it saw everything. Reading never touches the page, so it works while a dialog
//! is open, and in persistent lifetimes it runs beside other operations instead
//! of queueing behind them.

use serde_json::{Value, json};
use tokio::time::Instant;

use super::session::Session;
use super::{BrowserError, Res};
use crate::protocol::request::EventsArgs;

impl Session {
    pub async fn events(&self, a: &EventsArgs, deadline: Instant) -> Res<Value> {
        let until = (Instant::now() + a.wait).min(deadline);
        let mut rx = self.state.subscribe();
        loop {
            rx.borrow_and_update();
            // Merged activity is recorded on read, so a reader never waits out the
            // merge interval to see a change.
            let (events, gap, latest, lost) = self.state.quietly(|s| {
                s.events.flush();
                let (ev, gap) = s.events.read(a.after, &a.types, a.limit);
                (ev, gap, s.events.last_seq(), s.lost)
            });
            if !events.is_empty() || gap || lost || Instant::now() >= until {
                return Ok(self.events_answer(a, events, gap, latest));
            }
            if self.conn.is_closed() {
                return Err(BrowserError::session_lost());
            }
            let _ = tokio::time::timeout_at(until, rx.changed()).await;
        }
    }

    fn events_answer(&self, a: &EventsArgs, events: Vec<super::session::PageEvent>, gap: bool, latest: u64) -> Value {
        // Resume after the last event returned; with nothing returned, after the
        // newest sequence number (filtered types may have skipped some).
        let next = events.last().map_or(latest.max(a.after), |e| e.seq);
        let more = events.last().is_some_and(|e| e.seq < latest) && events.len() >= a.limit;
        let loader = self.current_loader();
        let mut out = json!({
            "source": "untrusted_page",
            "events": events,
            "next": next,
            "gap": gap,
        });
        if more {
            out["more"] = json!(true);
        }
        if let Some(l) = loader {
            out["document"] = json!(self.document_handle(&l));
            if let Some(s) = self.views.lock().expect("views poisoned").latest(&l) {
                out["revision"] = json!(format!("r{}", s.rev));
            }
        }
        out
    }
}

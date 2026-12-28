//! Minimal Chrome DevTools Protocol client over the private `--remote-debugging-pipe`.
//!
//! Wire format: JSON messages separated by a NUL byte, in both directions, on two
//! anonymous pipes inherited only by the browser (fd 3 = commands, fd 4 = replies).
//! Nothing listens on a port and no other process can attach.
//!
//! Design (docs/architecture.md, "Launch and transport"):
//!
//! * **One reader** owns the inbound pipe. It enforces [`MAX_CDP_MESSAGE`] *before*
//!   parsing, routes replies to their pending call by ID and forwards events to a
//!   bounded queue. A full event queue closes the connection (the session is then
//!   invalid) instead of silently dropping an event.
//! * An oversized **reply** (Chromium writes `{"id":N,` first) fails only its own
//!   call with [`CdpError::TooLarge`]: the reader stops buffering, discards the
//!   rest of that frame up to its NUL and carries on, so a page whose
//!   accessibility tree is too big to read whole no longer ends the session
//!   (S4a scale). An oversized frame without a readable reply ID (an event, or
//!   garbage) still closes the connection: dropping an event silently is unsafe.
//! * A **paused request** (`Fetch.requestPaused`) carries the page's whole request
//!   body and must be answered whatever its size. The reader takes the fields the
//!   policy needs as the frame arrives and never collects the body ([`paused`]).
//! * **One writer** drains a bounded outbound queue; callers wait for space.
//! * Calls are registered in the pending table **before** the frame is queued, and
//!   removed on deadline. Late replies for removed IDs are discarded.
//! * Any transport failure fails every pending call with the close reason and is
//!   permanent: a closed connection never reopens.
//!
//! The protocol types used are deliberately loose (`serde_json::Value`): we read
//! only the fields we need, tolerate new optional fields and treat a missing
//! required field as an engine incompatibility at the call site.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use serde::Deserialize;
use serde_json::{Value, json};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::sync::{mpsc, oneshot, watch};
use tokio::time::Instant;

mod paused;

use paused::PausedRequest;

use crate::limits::{CDP_EVENT_QUEUE, CDP_MAX_PENDING, CDP_WRITE_QUEUE, MAX_CDP_MESSAGE};

/// Why a connection ended. The first reason wins.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CloseReason {
    /// The browser closed its end (exit or crash).
    Eof,
    ReadFailed,
    WriteFailed,
    /// A single message exceeded [`MAX_CDP_MESSAGE`].
    MessageTooLarge,
    /// A frame was not valid protocol JSON.
    Malformed,
    /// The event consumer fell behind and the bounded queue filled.
    EventOverflow,
    /// We closed it.
    Shutdown,
}

#[derive(Debug, Clone, PartialEq)]
pub enum CdpError {
    /// The browser answered with a protocol error. The message comes from the engine
    /// and is never shown to agents verbatim.
    Protocol { code: i64, message: String },
    /// No reply before the deadline. The command may still have been executed.
    Timeout,
    /// The connection is gone. The command may or may not have been executed.
    Closed(CloseReason),
    /// Too many outstanding calls.
    Busy,
    /// The reply exceeded [`MAX_CDP_MESSAGE`] and was discarded unread. The
    /// command ran; only its answer is missing. The connection stays usable.
    TooLarge,
    /// The browser does not implement this method (JSON-RPC "method not found").
    /// Carries our own method name, never engine text, so it is safe to report:
    /// it means the engine lacks a capability Schlub needs.
    Unsupported(String),
    /// The target session the call was sent on detached (its tab closed,
    /// crashed or was replaced) before a reply arrived. Like `Closed`, the
    /// command may or may not have run; the rest of the connection is fine.
    Detached,
    /// The page opened a JavaScript dialog while the call waited, which
    /// pauses its scripts, so the reply may only come once the dialog is
    /// answered. Raised by `Session::page`, never by the connection itself.
    /// The command was sent and may have run (input often has: its handler
    /// opened the dialog).
    DialogOpened,
}

/// JSON-RPC "method not found", which Chromium uses for unknown protocol methods.
const METHOD_NOT_FOUND: i64 = -32601;

/// An event from the browser.
#[derive(Debug, Clone)]
pub struct Event {
    pub method: String,
    pub session_id: Option<String>,
    pub params: Value,
}

type Reply = Result<Value, CdpError>;

/// A call awaiting its reply: the session it was sent on (failed when that
/// session detaches) and where the reply goes.
type PendingCall = (Option<String>, oneshot::Sender<Reply>);

#[derive(Debug)]
struct Shared {
    next_id: AtomicU64,
    /// Outstanding calls by ID, with the target session each was sent on.
    pending: Mutex<HashMap<u64, PendingCall>>,
    closed: watch::Sender<Option<CloseReason>>,
    /// A `Network.*` event was dropped (see [`is_network_event`]).
    network_gap: AtomicBool,
}

impl Shared {
    /// Close once: record the reason and fail every pending call.
    fn close(&self, reason: CloseReason) {
        let first = self.closed.send_if_modified(|cur| {
            if cur.is_none() {
                *cur = Some(reason);
                true
            } else {
                false
            }
        });
        if first {
            let drained: Vec<_> = self.pending.lock().expect("pending poisoned").drain().collect();
            for (_, (_, tx)) in drained {
                let _ = tx.send(Err(CdpError::Closed(reason)));
            }
        }
    }

    fn close_reason(&self) -> Option<CloseReason> {
        *self.closed.borrow()
    }
}

/// Handle used to issue commands. Cheap to clone.
#[derive(Debug, Clone)]
pub struct Connection {
    shared: Arc<Shared>,
    out: mpsc::Sender<Vec<u8>>,
}

#[derive(Deserialize)]
struct Incoming {
    #[serde(default)]
    id: Option<u64>,
    #[serde(default)]
    method: Option<String>,
    #[serde(default, rename = "sessionId")]
    session_id: Option<String>,
    #[serde(default)]
    result: Option<Value>,
    #[serde(default)]
    error: Option<IncomingError>,
    #[serde(default)]
    params: Option<Value>,
}

#[derive(Deserialize)]
struct IncomingError {
    #[serde(default)]
    code: i64,
    #[serde(default)]
    message: String,
}

impl Connection {
    /// Start reader and writer tasks on the given pipe ends. Returns the command
    /// handle and the bounded event stream.
    pub fn start<R, W>(reader: R, writer: W) -> (Connection, mpsc::Receiver<Event>)
    where
        R: AsyncRead + Unpin + Send + 'static,
        W: AsyncWrite + Unpin + Send + 'static,
    {
        let (closed, _) = watch::channel(None);
        let shared = Arc::new(Shared {
            next_id: AtomicU64::new(1),
            pending: Mutex::new(HashMap::new()),
            closed,
            network_gap: AtomicBool::new(false),
        });
        let (out_tx, out_rx) = mpsc::channel::<Vec<u8>>(CDP_WRITE_QUEUE);
        let (ev_tx, ev_rx) = mpsc::channel::<Event>(CDP_EVENT_QUEUE);
        tokio::spawn(read_loop(reader, shared.clone(), ev_tx));
        tokio::spawn(write_loop(writer, out_rx, shared.clone()));
        (Connection { shared, out: out_tx }, ev_rx)
    }

    pub fn close_reason(&self) -> Option<CloseReason> {
        self.shared.close_reason()
    }

    /// Has any `Network.*` event been dropped ([`is_network_event`])? Requests
    /// in flight are then not known for the rest of the session.
    pub fn network_gap(&self) -> bool {
        self.shared.network_gap.load(Ordering::Relaxed)
    }

    pub fn is_closed(&self) -> bool {
        self.close_reason().is_some()
    }

    /// Resolves when the connection closes.
    pub async fn closed(&self) -> CloseReason {
        let mut rx = self.shared.closed.subscribe();
        loop {
            if let Some(r) = *rx.borrow_and_update() {
                return r;
            }
            if rx.changed().await.is_err() {
                return CloseReason::Shutdown;
            }
        }
    }

    /// Close from our side. Pending calls fail with `Closed(Shutdown)`; dropping the
    /// writer (when every handle is gone) closes the browser's command pipe.
    pub fn shutdown(&self) {
        self.shared.close(CloseReason::Shutdown);
    }

    fn frame(id: u64, method: &str, params: Value, session: Option<&str>) -> Vec<u8> {
        let mut msg = json!({ "id": id, "method": method, "params": params });
        if let Some(s) = session {
            msg["sessionId"] = Value::String(s.to_string());
        }
        let mut bytes = serde_json::to_vec(&msg).expect("serializing a Value cannot fail");
        bytes.push(0);
        bytes
    }

    /// Send a command and wait for its reply until `deadline`.
    ///
    /// A `Timeout` or `Closed` error after this returns does **not** mean the command
    /// was not executed; callers that dispatch side effects must record the dispatch
    /// boundary before calling.
    pub async fn call(&self, method: &str, params: Value, session: Option<&str>, deadline: Instant) -> Result<Value, CdpError> {
        self.enqueue(method, params, session, deadline).await?.reply(deadline).await
    }

    /// Send a command now and wait for its reply later ([`Queued::reply`]).
    ///
    /// Commands on one session are handled by the browser in the order they
    /// are sent, and awaiting `enqueue` calls one after another sends them in
    /// that order. That is what lets a paused new tab be set up: some of its
    /// commands (`Page.enable` on a tab opened without an opener) are only
    /// answered once it runs, yet everything queued before
    /// `Runtime.runIfWaitingForDebugger` is applied before its first script.
    pub async fn enqueue(&self, method: &str, params: Value, session: Option<&str>, deadline: Instant) -> Result<Queued, CdpError> {
        if let Some(r) = self.close_reason() {
            return Err(CdpError::Closed(r));
        }
        let id = self.shared.next_id.fetch_add(1, Ordering::Relaxed);
        let (tx, rx) = oneshot::channel();
        {
            let mut pending = self.shared.pending.lock().expect("pending poisoned");
            if pending.len() >= CDP_MAX_PENDING {
                return Err(CdpError::Busy);
            }
            pending.insert(id, (session.map(str::to_string), tx));
        }
        // From here on the entry is removed when `Queued` is dropped unanswered.
        let q = Queued { conn: self.clone(), id, rx: Some(rx), method: method.to_string() };
        // Re-check after registering: a close between the first check and insert
        // would otherwise leave this entry unfailed until the deadline.
        if let Some(r) = self.close_reason() {
            return Err(CdpError::Closed(r));
        }
        let frame = Self::frame(id, method, params, session);
        match tokio::time::timeout_at(deadline, self.out.send(frame)).await {
            Ok(Ok(())) => Ok(q),
            Ok(Err(_)) => Err(CdpError::Closed(self.close_reason().unwrap_or(CloseReason::WriteFailed))),
            Err(_) => Err(CdpError::Timeout),
        }
    }

    /// Queue a command whose reply we do not need (policy decisions on paused
    /// requests). The reply is discarded by the reader as an unknown ID. Never blocks:
    /// if the outbound queue is full the connection is overloaded and is closed.
    pub fn send_detached(&self, method: &str, params: Value, session: Option<&str>) {
        if self.is_closed() {
            return;
        }
        let id = self.shared.next_id.fetch_add(1, Ordering::Relaxed);
        if self.out.try_send(Self::frame(id, method, params, session)).is_err() {
            self.shared.close(CloseReason::WriteFailed);
        }
    }

    fn forget(&self, id: u64) {
        self.shared.pending.lock().expect("pending poisoned").remove(&id);
    }
}

/// A command that has been sent and whose reply is awaited separately
/// (see [`Connection::enqueue`]). Dropping it unanswered forgets the reply.
#[derive(Debug)]
pub struct Queued {
    conn: Connection,
    id: u64,
    rx: Option<oneshot::Receiver<Reply>>,
    method: String,
}

impl Queued {
    /// Wait for the reply until `deadline`.
    pub async fn reply(mut self, deadline: Instant) -> Result<Value, CdpError> {
        let rx = self.rx.take().expect("a reply is awaited once");
        match tokio::time::timeout_at(deadline, rx).await {
            Ok(Ok(Err(CdpError::Protocol { code: METHOD_NOT_FOUND, .. }))) => Err(CdpError::Unsupported(self.method.clone())),
            Ok(Ok(reply)) => reply,
            Ok(Err(_)) => Err(CdpError::Closed(self.conn.close_reason().unwrap_or(CloseReason::Shutdown))),
            Err(_) => Err(CdpError::Timeout),
        }
    }
}

impl Drop for Queued {
    fn drop(&mut self) {
        // Answered entries were already removed by the reader; this only
        // matters for a reply never awaited or timed out.
        self.conn.forget(self.id);
    }
}

/// Resolves once the connection is marked closed. The watch guard is dropped before
/// returning so the loops stay `Send`.
async fn wait_closed(rx: &mut watch::Receiver<Option<CloseReason>>) {
    let closed = rx.wait_for(|r| r.is_some()).await.is_ok();
    if !closed {
        std::future::pending::<()>().await;
    }
}

async fn write_loop<W: AsyncWrite + Unpin>(mut writer: W, mut rx: mpsc::Receiver<Vec<u8>>, shared: Arc<Shared>) {
    let mut closed_rx = shared.closed.subscribe();
    loop {
        tokio::select! {
            frame = rx.recv() => {
                let Some(frame) = frame else { break };
                if writer.write_all(&frame).await.is_err() || writer.flush().await.is_err() {
                    shared.close(CloseReason::WriteFailed);
                    break;
                }
            }
            _ = wait_closed(&mut closed_rx) => break,
        }
    }
    // Dropping the writer closes the browser's command pipe, which makes it exit.
    let _ = writer.shutdown().await;
}

async fn read_loop<R: AsyncRead + Unpin>(mut reader: R, shared: Arc<Shared>, events: mpsc::Sender<Event>) {
    let mut chunk = vec![0u8; 64 * 1024];
    let mut closed_rx = shared.closed.subscribe();
    let mut frame = Inbound::new();
    loop {
        let n = tokio::select! {
            r = reader.read(&mut chunk) => match r {
                Ok(0) => { shared.close(CloseReason::Eof); return; }
                Ok(n) => n,
                Err(_) => { shared.close(CloseReason::ReadFailed); return; }
            },
            _ = wait_closed(&mut closed_rx) => return,
        };
        let mut data = &chunk[..n];
        // NUL never occurs inside UTF-8 text, so splitting on it is safe even when a
        // multi-byte character straddles two reads.
        let read = loop {
            let Some(p) = find_byte(0, data) else { break frame.push(data, &shared) };
            if let Err(reason) = frame.push(&data[..p], &shared).and_then(|()| frame.end(&shared, &events)) {
                break Err(reason);
            }
            data = &data[p + 1..];
        };
        if let Err(reason) = read {
            shared.close(reason);
            return;
        }
    }
}

/// Where `byte` first is. The library's own search, which works on whole words:
/// a request body passes through here byte for byte, and a slow scan would hold
/// up the replies behind it (seen in an unoptimised build: more than a second
/// for 18 MB).
fn find_byte(byte: u8, bytes: &[u8]) -> Option<usize> {
    let mut rest = bytes;
    let read = std::io::BufRead::skip_until(&mut rest, byte).expect("reading a slice cannot fail");
    read.checked_sub(1).filter(|&i| bytes[i] == byte)
}

/// The frame being read.
struct Inbound {
    /// Its bytes so far. Holds at most [`MAX_CDP_MESSAGE`] and one read.
    /// Unused while `rest` says otherwise.
    buf: Vec<u8>,
    rest: Rest,
}

/// What happens to the rest of the frame.
enum Rest {
    /// Collected whole, then parsed.
    Collect,
    /// Skipped: the frame was too long and has been dealt with.
    Discard,
    /// A paused request, read without its body ([`paused`]).
    Paused(Box<PausedRequest>),
}

impl Inbound {
    fn new() -> Self {
        Inbound { buf: Vec::with_capacity(64 * 1024), rest: Rest::Collect }
    }

    /// More of the frame, without a NUL.
    fn push(&mut self, data: &[u8], shared: &Shared) -> Result<(), CloseReason> {
        match &mut self.rest {
            Rest::Discard => return Ok(()),
            Rest::Paused(p) => return p.feed(data),
            Rest::Collect => {}
        }
        // The kind is known once the prefix is complete, which may take more
        // than one read.
        let undecided = self.buf.len() < paused::PREFIX.len();
        self.buf.extend_from_slice(data);
        if undecided && self.buf.starts_with(paused::PREFIX) {
            let mut p = PausedRequest::new(MAX_CDP_MESSAGE);
            let read = p.feed(&self.buf);
            self.buf.clear();
            self.rest = Rest::Paused(Box::new(p));
            return read;
        }
        if self.buf.len() > MAX_CDP_MESSAGE {
            // Already too long: fail its call now and skip the remainder as it
            // arrives, without holding it in memory.
            refuse_oversized(&self.buf, shared)?;
            self.buf.clear();
            self.rest = Rest::Discard;
        }
        Ok(())
    }

    /// The frame's NUL has been read: act on it and start the next.
    fn end(&mut self, shared: &Shared, events: &mpsc::Sender<Event>) -> Result<(), CloseReason> {
        let done = match std::mem::replace(&mut self.rest, Rest::Collect) {
            Rest::Collect => dispatch(&self.buf, shared, events),
            Rest::Discard => Ok(()),
            Rest::Paused(p) => p.finish().and_then(|ev| queue(ev, events)),
        };
        self.buf.clear();
        done
    }
}

/// Handle a frame (or the start of one) longer than [`MAX_CDP_MESSAGE`]. A
/// reply's call fails with [`CdpError::TooLarge`] and reading continues. A
/// `Network.*` event is skipped ([`is_network_event`]). Anything else is an
/// error, which closes the connection. A paused request never comes here:
/// its body is not collected ([`paused`]).
fn refuse_oversized(frame: &[u8], shared: &Shared) -> Result<(), CloseReason> {
    if is_network_event(frame) {
        shared.network_gap.store(true, Ordering::Relaxed);
        return Ok(());
    }
    let id = reply_id(frame).ok_or(CloseReason::MessageTooLarge)?;
    if let Some((_, tx)) = shared.pending.lock().expect("pending poisoned").remove(&id) {
        let _ = tx.send(Err(CdpError::TooLarge));
    }
    Ok(())
}

/// Replace every `\uXXXX` escape of an unpaired UTF-16 surrogate with
/// `\uFFFD`. Returns None when there was nothing to repair. A backslash in
/// valid JSON occurs only inside strings and always starts an escape, so a
/// linear scan that steps over each escape is exact.
fn repair_lone_surrogates(frame: &[u8]) -> Option<Vec<u8>> {
    fn unit(b: &[u8], i: usize) -> Option<u16> {
        if b.get(i) != Some(&b'\\') || b.get(i + 1) != Some(&b'u') {
            return None;
        }
        let hex = std::str::from_utf8(b.get(i + 2..i + 6)?).ok()?;
        u16::from_str_radix(hex, 16).ok()
    }
    let high = |u: u16| (0xD800..0xDC00).contains(&u);
    let low = |u: u16| (0xDC00..0xE000).contains(&u);
    let mut out: Option<Vec<u8>> = None;
    let mut i = 0;
    while i < frame.len() {
        if frame[i] != b'\\' {
            if let Some(o) = out.as_mut() {
                o.push(frame[i]);
            }
            i += 1;
            continue;
        }
        let (len, lone) = match unit(frame, i) {
            Some(u) if high(u) && unit(frame, i + 6).is_some_and(low) => (12, false),
            Some(u) if high(u) || low(u) => (6, true),
            Some(_) => (6, false),
            None => (2, false),
        };
        let end = (i + len).min(frame.len());
        if lone {
            out.get_or_insert_with(|| frame[..i].to_vec()).extend_from_slice(b"\\uFFFD");
        } else if let Some(o) = out.as_mut() {
            o.extend_from_slice(&frame[i..end]);
        }
        i = end;
    }
    out
}

/// Is this frame a `Network.*` event, by its first bytes? Those events exist
/// only for the quiet stop (`session.rs`), which counts requests in flight.
/// They carry the page's own data: a request for a `data:` URL holds all of
/// it, and a page may start thousands at once. Losing one must never cost the
/// session, as an unknown oversized event or a full queue otherwise does, so
/// they are dropped instead and `network_gap` turns the count off (PR review:
/// `fetch` of an 18 MB `data:` URL ended the session).
fn is_network_event(frame: &[u8]) -> bool {
    frame.starts_with(b"{\"method\":\"Network.")
}

/// The `Network.*` events the quiet stop reads. The others (headers, data
/// chunks, extra info) are not queued.
fn wanted_network_event(method: &str) -> bool {
    matches!(method, "Network.requestWillBeSent" | "Network.loadingFinished" | "Network.loadingFailed")
}

/// The ID of a reply from its first bytes, which Chromium always writes as
/// `{"id":<digits>,`. Only this exact prefix counts: an event (`{"method":…`)
/// or anything unexpected yields None.
fn reply_id(frame: &[u8]) -> Option<u64> {
    let rest = frame.strip_prefix(b"{\"id\":")?;
    let digits = rest.iter().take_while(|b| b.is_ascii_digit()).count();
    if digits == 0 || digits > 19 || rest.get(digits) != Some(&b',') {
        return None;
    }
    std::str::from_utf8(&rest[..digits]).ok()?.parse().ok()
}

fn dispatch(frame: &[u8], shared: &Shared, events: &mpsc::Sender<Event>) -> Result<(), CloseReason> {
    if frame.is_empty() {
        return Ok(());
    }
    // Chromium serialises strings as UTF-16 and escapes an unpaired surrogate
    // as `\uD8xx`, which is not valid JSON text for serde (page text can hold
    // one). Such a frame is repaired (unpaired surrogates become U+FFFD) and
    // parsed again; anything else malformed still closes.
    let msg: Incoming = match serde_json::from_slice(frame) {
        Ok(m) => m,
        Err(_) => match repair_lone_surrogates(frame) {
            Some(fixed) => serde_json::from_slice(&fixed).map_err(|_| CloseReason::Malformed)?,
            None => return Err(CloseReason::Malformed),
        },
    };
    if let Some(id) = msg.id {
        let tx = shared.pending.lock().expect("pending poisoned").remove(&id);
        if let Some((_, tx)) = tx {
            let reply = match msg.error {
                Some(e) => Err(CdpError::Protocol { code: e.code, message: e.message }),
                None => Ok(msg.result.unwrap_or(Value::Null)),
            };
            let _ = tx.send(reply);
        }
        // Unknown ID: a late reply to a call that already timed out, or a detached
        // command. Discard.
        return Ok(());
    }
    let Some(method) = msg.method else {
        return Err(CloseReason::Malformed);
    };
    let network = method.starts_with("Network.");
    if network && !wanted_network_event(&method) {
        return Ok(());
    }
    let ev = Event { method, session_id: msg.session_id, params: msg.params.unwrap_or(Value::Null) };
    // A target session that detaches never answers the calls still waiting on
    // it (seen with a click on a page that closes itself: no reply to the mouse
    // release, S4b tabs probe). Fail them now rather than at their deadlines.
    if ev.method == "Target.detachedFromTarget"
        && let Some(sid) = ev.params["sessionId"].as_str()
    {
        let mut pending = shared.pending.lock().expect("pending poisoned");
        let gone: Vec<u64> = pending.iter().filter(|(_, (s, _))| s.as_deref() == Some(sid)).map(|(id, _)| *id).collect();
        for id in gone {
            if let Some((_, tx)) = pending.remove(&id) {
                let _ = tx.send(Err(CdpError::Detached));
            }
        }
    }
    // Request events never take the last half of the queue: a page that starts
    // thousands of requests would otherwise leave no room for the next
    // lifecycle or policy event, whose loss does close the connection.
    if network && events.capacity() <= CDP_EVENT_QUEUE / 2 {
        shared.network_gap.store(true, Ordering::Relaxed);
        return Ok(());
    }
    queue(ev, events)
}

/// Hand an event to the router. A full queue is an error, never a lost event.
fn queue(ev: Event, events: &mpsc::Sender<Event>) -> Result<(), CloseReason> {
    match events.try_send(ev) {
        Ok(()) => Ok(()),
        Err(mpsc::error::TrySendError::Full(_)) => Err(CloseReason::EventOverflow),
        // Nobody is listening any more (shutdown in progress); dropping is harmless.
        Err(mpsc::error::TrySendError::Closed(_)) => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    //! Scripted-transport tests: fragmented reads, split UTF-8, oversized and
    //! malformed messages, out-of-order and late replies, disconnects, overflow.
    use super::*;
    use std::time::Duration;
    use tokio::io::{AsyncBufReadExt, BufReader, DuplexStream, duplex};

    #[test]
    fn unpaired_surrogates_are_repaired_and_nothing_else_changes() {
        // A valid pair, an escaped backslash before `u`, and plain text stay.
        let fine = br#"{"a":"\ud83d\ude00 \\ud800 ok"}"#;
        assert!(repair_lone_surrogates(fine).is_none());
        // Lone high, lone low, a high followed by a non-surrogate, and one at
        // the very end of a string.
        let bad = br#"{"a":"x\ud800y\udc00z\ud83d\u0041","b":"\udbff"}"#;
        let fixed = repair_lone_surrogates(bad).expect("repaired");
        assert_eq!(fixed, br#"{"a":"x\uFFFDy\uFFFDz\uFFFD\u0041","b":"\uFFFD"}"#.to_vec());
        let v: Value = serde_json::from_slice(&fixed).unwrap();
        assert_eq!(v["a"], "x\u{FFFD}y\u{FFFD}z\u{FFFD}A");
        assert!(serde_json::from_slice::<Value>(bad).is_err(), "serde rejects the original");
    }

    #[tokio::test]
    async fn an_event_with_unpaired_surrogates_is_delivered_not_fatal() {
        let (conn, mut events, mut fake) = pair();
        fake.send_raw(b"{\"method\":\"Page.frameNavigated\",\"params\":{\"frame\":{\"id\":\"r1\",\"name\":\"\\ud800\\u0001\"}}}\0").await;
        let ev = tokio::time::timeout(Duration::from_secs(2), events.recv()).await.unwrap().unwrap();
        assert_eq!(ev.params["frame"], json!({"id": "r1", "name": "\u{FFFD}\u{1}"}));
        assert!(conn.close_reason().is_none());
    }

    /// A fake browser: the test reads our commands and writes replies byte by byte.
    struct Fake {
        from_ctrl: BufReader<DuplexStream>,
        to_ctrl: DuplexStream,
    }

    fn pair() -> (Connection, mpsc::Receiver<Event>, Fake) {
        let (ctrl_w, fake_r) = duplex(1 << 20);
        let (fake_w, ctrl_r) = duplex(1 << 20);
        let (c, ev) = Connection::start(ctrl_r, ctrl_w);
        (c, ev, Fake { from_ctrl: BufReader::new(fake_r), to_ctrl: fake_w })
    }

    impl Fake {
        async fn next_command(&mut self) -> Value {
            let mut buf = Vec::new();
            self.from_ctrl.read_until(0, &mut buf).await.unwrap();
            buf.pop();
            serde_json::from_slice(&buf).unwrap()
        }
        async fn send_raw(&mut self, bytes: &[u8]) {
            self.to_ctrl.write_all(bytes).await.unwrap();
            self.to_ctrl.flush().await.unwrap();
        }
    }

    fn soon() -> Instant {
        Instant::now() + Duration::from_secs(2)
    }

    #[tokio::test]
    async fn routes_replies_and_events_across_fragmented_reads() {
        let (c, mut ev, mut fake) = pair();
        let call = tokio::spawn({
            let c = c.clone();
            async move { c.call("Browser.getVersion", json!({}), None, soon()).await }
        });
        let cmd = fake.next_command().await;
        assert_eq!(cmd["method"], "Browser.getVersion");
        let id = cmd["id"].as_u64().unwrap();
        // An event arrives before the reply; "é" is split across two writes.
        let ev_frame = "{\"method\":\"Page.loadEventFired\",\"params\":{\"name\":\"caf\u{e9}\"},\"sessionId\":\"S\"}\0";
        let bytes = ev_frame.as_bytes();
        let split = ev_frame.find('\u{e9}').unwrap() + 1; // inside the 2-byte sequence
        fake.send_raw(&bytes[..split]).await;
        tokio::time::sleep(Duration::from_millis(10)).await;
        fake.send_raw(&bytes[split..]).await;
        let reply = format!("{{\"id\":{id},\"result\":{{\"product\":\"Chrome/1\",\"futureField\":[1]}}}}\0");
        for b in reply.as_bytes() {
            fake.send_raw(&[*b]).await;
        }
        let r = call.await.unwrap().unwrap();
        assert_eq!(r["product"], "Chrome/1");
        let e = ev.recv().await.unwrap();
        assert_eq!(e.method, "Page.loadEventFired");
        assert_eq!(e.session_id.as_deref(), Some("S"));
        assert_eq!(e.params["name"], "café");
    }

    #[tokio::test]
    async fn out_of_order_replies_reach_the_right_caller() {
        let (c, _ev, mut fake) = pair();
        let a = tokio::spawn({
            let c = c.clone();
            async move { c.call("A", json!({}), None, soon()).await }
        });
        let ida = fake.next_command().await["id"].as_u64().unwrap();
        let b = tokio::spawn({
            let c = c.clone();
            async move { c.call("B", json!({}), None, soon()).await }
        });
        let idb = fake.next_command().await["id"].as_u64().unwrap();
        fake.send_raw(
            format!("{{\"id\":{idb},\"result\":{{\"who\":\"b\"}}}}\0{{\"id\":{ida},\"error\":{{\"code\":-32000,\"message\":\"nope\"}}}}\0")
                .as_bytes(),
        )
        .await;
        assert_eq!(b.await.unwrap().unwrap()["who"], "b");
        assert!(matches!(a.await.unwrap(), Err(CdpError::Protocol { code: -32000, .. })));
    }

    #[tokio::test]
    async fn timeout_removes_pending_and_late_reply_is_discarded() {
        let (c, _ev, mut fake) = pair();
        let r = c.call("Slow", json!({}), None, Instant::now() + Duration::from_millis(50)).await;
        assert_eq!(r, Err(CdpError::Timeout));
        let id = fake.next_command().await["id"].as_u64().unwrap();
        assert!(c.shared.pending.lock().unwrap().is_empty());
        fake.send_raw(format!("{{\"id\":{id},\"result\":{{}}}}\0").as_bytes()).await;
        // The connection stays healthy after a late reply.
        let ok = tokio::spawn({
            let c = c.clone();
            async move { c.call("Next", json!({}), None, soon()).await }
        });
        let id2 = fake.next_command().await["id"].as_u64().unwrap();
        fake.send_raw(format!("{{\"id\":{id2},\"result\":{{\"ok\":true}}}}\0").as_bytes()).await;
        assert_eq!(ok.await.unwrap().unwrap()["ok"], true);
        assert!(!c.is_closed());
    }

    #[tokio::test]
    async fn disconnect_fails_pending_calls_with_reason() {
        let (c, _ev, mut fake) = pair();
        let call = tokio::spawn({
            let c = c.clone();
            async move { c.call("X", json!({}), None, soon()).await }
        });
        fake.next_command().await;
        drop(fake);
        assert_eq!(call.await.unwrap(), Err(CdpError::Closed(CloseReason::Eof)));
        assert_eq!(c.close_reason(), Some(CloseReason::Eof));
        assert_eq!(c.call("Y", json!({}), None, soon()).await, Err(CdpError::Closed(CloseReason::Eof)));
    }

    #[tokio::test]
    async fn malformed_frame_closes_the_connection() {
        let (c, _ev, mut fake) = pair();
        fake.send_raw(b"{not json}\0").await;
        assert_eq!(c.closed().await, CloseReason::Malformed);
    }

    #[tokio::test]
    async fn oversized_message_is_refused_before_parsing() {
        let (c, _ev, mut fake) = pair();
        let big = vec![b' '; MAX_CDP_MESSAGE + 1024];
        let writer = tokio::spawn(async move {
            let _ = fake.to_ctrl.write_all(&big).await;
            fake
        });
        assert_eq!(c.closed().await, CloseReason::MessageTooLarge);
        drop(writer);
    }

    /// S4a scale: a reply too large to accept fails only its own call; the
    /// connection keeps working, and memory stays bounded while the rest of
    /// the frame is skipped.
    #[tokio::test]
    async fn oversized_reply_fails_only_its_call() {
        let (c, _ev, mut fake) = pair();
        let c2 = c.clone();
        let big_call = tokio::spawn(async move { c2.call("Big", json!({}), None, soon()).await });
        let first = fake.next_command().await;
        let id = first["id"].as_u64().unwrap();
        let mut frame = format!("{{\"id\":{id},\"result\":{{\"pad\":\"").into_bytes();
        frame.extend(std::iter::repeat_n(b'x', MAX_CDP_MESSAGE + 4096));
        frame.extend_from_slice(b"\"}}\0");
        fake.send_raw(&frame).await;
        assert_eq!(big_call.await.unwrap(), Err(CdpError::TooLarge));
        assert_eq!(c.close_reason(), None, "the connection stays open");
        let c3 = c.clone();
        let next = tokio::spawn(async move { c3.call("Small", json!({}), None, soon()).await });
        let req = fake.next_command().await;
        fake.send_raw(format!("{{\"id\":{},\"result\":{{\"ok\":true}}}}\0", req["id"]).as_bytes()).await;
        assert_eq!(next.await.unwrap(), Ok(json!({"ok": true})));
    }

    /// A request body of any size is passed over while it is read, so the
    /// paused request still reaches the policy and the events around it keep
    /// their order. The body itself goes nowhere.
    #[tokio::test]
    async fn a_paused_request_is_delivered_whatever_its_body() {
        let (c, mut ev, mut fake) = pair();
        let writer = tokio::spawn(async move {
            for (id, size) in [("small", 3), ("large", MAX_CDP_MESSAGE + 4096), ("again", MAX_CDP_MESSAGE * 2)] {
                let head = format!(
                    "{{\"method\":\"A\",\"params\":{{}}}}\0{{\"method\":\"Fetch.requestPaused\",\"params\":{{\"requestId\":\"{id}\",\"request\":{{\"url\":\"https://a.test/\",\"method\":\"POST\",\"postData\":\""
                );
                fake.send_raw(head.as_bytes()).await;
                fake.send_raw(&vec![b'x'; size]).await;
                fake.send_raw(
                    b"\\ud800\"},\"frameId\":\"F\",\"resourceType\":\"XHR\"},\"sessionId\":\"S\"}\0{\"method\":\"Z\",\"params\":{}}\0",
                )
                .await;
            }
            fake
        });
        for id in ["small", "large", "again"] {
            assert_eq!(ev.recv().await.unwrap().method, "A");
            let e = ev.recv().await.unwrap();
            assert_eq!((e.method.as_str(), e.session_id.as_deref()), ("Fetch.requestPaused", Some("S")));
            assert_eq!(
                e.params,
                json!({"requestId": id, "frameId": "F", "resourceType": "XHR", "request": {"url": "https://a.test/", "method": "POST"}})
            );
            assert_eq!(ev.recv().await.unwrap().method, "Z");
        }
        assert!(!c.is_closed());
        drop(writer);
    }

    #[test]
    fn find_byte_finds_the_first_or_nothing() {
        for (bytes, want) in [(&b""[..], None), (b"abc", None), (b"xbx", Some(0)), (b"abxx", Some(2)), (b"abx", Some(2))] {
            assert_eq!(find_byte(b'x', bytes), want);
        }
    }

    /// The frame's memory does not grow with the body.
    #[tokio::test]
    async fn a_request_body_is_not_collected() {
        let shared = pair().0.shared;
        let mut frame = Inbound::new();
        frame.push(b"{\"method\":\"Fetch.req", &shared).unwrap();
        frame.push(b"uestPaused\",\"params\":{\"request\":{\"postData\":\"", &shared).unwrap();
        for _ in 0..(3 * MAX_CDP_MESSAGE / 65536) {
            frame.push(&[b'x'; 65536], &shared).unwrap();
        }
        assert!(matches!(frame.rest, Rest::Paused(_)) && frame.buf.is_empty() && frame.buf.capacity() <= 64 * 1024);
    }

    /// Only a paused request is read that way. An oversized event of another
    /// kind still closes, also when its name merely begins alike.
    #[tokio::test]
    async fn other_oversized_events_still_close_the_connection() {
        for name in ["Page.frameNavigated", "Fetch.requestPausedX"] {
            let (c, _ev, mut fake) = pair();
            let mut big = format!("{{\"method\":\"{name}\",\"params\":{{\"x\":\"").into_bytes();
            big.resize(MAX_CDP_MESSAGE + 4096, b'x');
            let writer = tokio::spawn(async move { drop(fake.to_ctrl.write_all(&big).await) });
            assert_eq!(c.closed().await, CloseReason::MessageTooLarge, "{name}");
            writer.abort();
        }
        // A paused request that breaks off is not guessed at.
        let (c, mut ev, mut fake) = pair();
        fake.send_raw(b"{\"method\":\"Fetch.requestPaused\",\"params\":{\"requestId\":\"r\"\0").await;
        assert_eq!(c.closed().await, CloseReason::Malformed);
        assert!(ev.recv().await.is_none(), "nothing reaches the policy");
    }

    #[test]
    fn only_a_reply_prefix_yields_an_id() {
        assert_eq!(reply_id(b"{\"id\":42,\"result\":{}}"), Some(42));
        assert_eq!(reply_id(b"{\"method\":\"E\",\"id\":1}"), None);
        assert_eq!(reply_id(b"{\"id\":,"), None);
        assert_eq!(reply_id(b"{\"id\":12"), None, "a prefix cut before the comma is not trusted");
        assert_eq!(reply_id(b"   "), None);
    }

    #[tokio::test]
    async fn event_overflow_invalidates_instead_of_dropping() {
        let (c, ev, mut fake) = pair();
        let mut burst = Vec::new();
        for _ in 0..(CDP_EVENT_QUEUE + 1) {
            burst.extend_from_slice(b"{\"method\":\"E\",\"params\":{}}\0");
        }
        fake.send_raw(&burst).await;
        assert_eq!(c.closed().await, CloseReason::EventOverflow);
        drop(ev);
    }

    /// Request events are only for the quiet stop, so a huge one (a `data:`
    /// URL) or more than the queue holds is dropped and noted, and the
    /// connection stays open. Kinds nobody reads never take a place.
    #[tokio::test]
    async fn lost_network_events_never_close_the_connection() {
        let (c, mut ev, mut fake) = pair();
        fake.send_raw(b"{\"method\":\"Network.dataReceived\",\"params\":{}}\0{\"method\":\"E\",\"params\":{}}\0").await;
        assert_eq!(ev.recv().await.unwrap().method, "E", "an unread kind is not queued");
        assert!(!c.network_gap());
        let mut big = b"{\"method\":\"Network.requestWillBeSent\",\"params\":{\"url\":\"data:".to_vec();
        big.extend(std::iter::repeat_n(b'x', MAX_CDP_MESSAGE + 4096));
        big.extend_from_slice(b"\"}}\0{\"method\":\"E\",\"params\":{}}\0");
        fake.send_raw(&big).await;
        assert_eq!(ev.recv().await.unwrap().method, "E", "reading continues after it");
        assert!(c.network_gap() && !c.is_closed());

        let (c, mut ev, mut fake) = pair();
        let mut burst = Vec::new();
        for _ in 0..(CDP_EVENT_QUEUE + 1) {
            burst.extend_from_slice(b"{\"method\":\"Network.requestWillBeSent\",\"params\":{}}\0");
        }
        // The burst leaves half the queue to the events that must not be lost.
        for _ in 0..(CDP_EVENT_QUEUE / 2) {
            burst.extend_from_slice(b"{\"method\":\"E\",\"params\":{}}\0");
        }
        fake.send_raw(&burst).await;
        for i in 0..CDP_EVENT_QUEUE {
            let want = if i < CDP_EVENT_QUEUE / 2 { "Network.requestWillBeSent" } else { "E" };
            assert_eq!(ev.recv().await.unwrap().method, want, "event {i}");
        }
        assert!(c.network_gap() && !c.is_closed());
    }

    #[tokio::test]
    async fn sessions_are_serialized_into_commands() {
        let (c, _ev, mut fake) = pair();
        let _call = tokio::spawn({
            let c = c.clone();
            async move { c.call("DOM.getDocument", json!({"depth":0}), Some("SID"), soon()).await }
        });
        let cmd = fake.next_command().await;
        assert_eq!(cmd["sessionId"], "SID");
        assert_eq!(cmd["params"]["depth"], 0);
    }
}

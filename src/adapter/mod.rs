//! Transport adapters over the shared [`Controller`](crate::controller::Controller).
//!
//! Adapters only frame and project: they never interpret page content, apply
//! policy or decide effects. Both persistent adapters speak newline-delimited
//! JSON-RPC 2.0 on stdin/stdout:
//!
//! * [`stdio`] – Schlub's own protocol: method `schlub.call` with the request
//!   object as `params`, the result object as `result`.
//! * [`mcp`] – the Model Context Protocol projection (`schlub_*` tools).
//!
//! Shared rules, implemented here: every frame is length-checked before parsing;
//! stdout carries only protocol messages, written by one task, one line each;
//! end of input or SIGINT/SIGTERM/SIGHUP ends the lifetime, cancels in-flight work
//! and closes the browser session before exit.

pub mod mcp;
pub mod stdio;

use std::sync::Arc;
use std::time::Duration;

use serde::Deserialize;
use serde_json::Value;
use serde_json::value::RawValue;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::sync::{mpsc, watch};

use crate::controller::Controller;
use crate::limits;

/// One input frame.
#[derive(Debug, PartialEq, Eq)]
pub enum Frame {
    Line(Vec<u8>),
    /// A line longer than the frame limit. Its bytes were discarded.
    Oversized,
}

/// Newline-delimited reader that never buffers more than `max` bytes of one line.
#[derive(Debug)]
pub struct LineReader<R> {
    r: R,
    buf: Vec<u8>,
    max: usize,
    discarding: bool,
    eof: bool,
}

impl<R: AsyncRead + Unpin> LineReader<R> {
    pub fn new(r: R, max: usize) -> Self {
        LineReader { r, buf: Vec::with_capacity(8 * 1024), max, discarding: false, eof: false }
    }

    /// Next frame, or `None` at end of input. A final line without a newline is
    /// still delivered.
    pub async fn next(&mut self) -> std::io::Result<Option<Frame>> {
        loop {
            if let Some(pos) = self.buf.iter().position(|&b| b == b'\n') {
                let mut line: Vec<u8> = self.buf.drain(..=pos).collect();
                line.pop();
                if line.last() == Some(&b'\r') {
                    line.pop();
                }
                // The length check matters even when the whole line arrived in one
                // read: the size guard below only sees lines still lacking a newline.
                if std::mem::take(&mut self.discarding) || line.len() > self.max {
                    return Ok(Some(Frame::Oversized));
                }
                return Ok(Some(Frame::Line(line)));
            }
            if self.buf.len() > self.max {
                // Drop what we have and keep dropping until the end of this line.
                self.buf.clear();
                self.discarding = true;
            }
            if self.eof {
                if self.buf.is_empty() && !self.discarding {
                    return Ok(None);
                }
                let line = std::mem::take(&mut self.buf);
                let oversized = std::mem::take(&mut self.discarding) || line.len() > self.max;
                return Ok(Some(if oversized { Frame::Oversized } else { Frame::Line(line) }));
            }
            let mut chunk = [0u8; 16 * 1024];
            let n = self.r.read(&mut chunk).await?;
            if n == 0 {
                self.eof = true;
            } else {
                self.buf.extend_from_slice(&chunk[..n]);
            }
        }
    }
}

/// The single stdout writer. Messages are serialized compactly (serde_json never
/// emits raw newlines), so each is exactly one line.
#[derive(Debug, Clone)]
pub struct Writer {
    tx: mpsc::Sender<Vec<u8>>,
}

impl Writer {
    /// Spawn the writer task. `closed` flips when stdout can no longer be written.
    pub fn spawn<W: AsyncWrite + Unpin + Send + 'static>(mut out: W) -> (Writer, watch::Receiver<bool>, tokio::task::JoinHandle<()>) {
        let (tx, mut rx) = mpsc::channel::<Vec<u8>>(64);
        let (closed_tx, closed_rx) = watch::channel(false);
        let task = tokio::spawn(async move {
            while let Some(mut line) = rx.recv().await {
                line.push(b'\n');
                if out.write_all(&line).await.is_err() || out.flush().await.is_err() {
                    let _ = closed_tx.send(true);
                    break;
                }
            }
        });
        (Writer { tx }, closed_rx, task)
    }

    pub async fn send(&self, msg: &Value) {
        let line = serde_json::to_vec(msg).expect("JSON values serialize");
        let _ = self.tx.send(line).await;
    }
}

/// JSON-RPC 2.0 request ID: a number or a string. `null` is not accepted.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Deserialize, serde::Serialize)]
#[serde(untagged)]
pub enum RpcId {
    Num(i64),
    Str(String),
}

/// A strictly parsed JSON-RPC message from the client. Unknown members and
/// duplicate keys are rejected.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Incoming<'a> {
    pub jsonrpc: String,
    #[serde(default, deserialize_with = "present")]
    pub id: Option<Option<RpcId>>,
    pub method: String,
    #[serde(default, borrow)]
    pub params: Option<&'a RawValue>,
}

/// Distinguish an absent `id` (notification) from `"id": null`.
fn present<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<Option<RpcId>>, D::Error> {
    Option::<RpcId>::deserialize(d).map(Some)
}

/// Parse outcome for one line.
#[derive(Debug)]
pub enum Parsed<'a> {
    Request {
        id: RpcId,
        method: String,
        params: Option<&'a RawValue>,
    },
    Notification {
        method: String,
        params: Option<&'a RawValue>,
    },
    /// JSON-RPC error to send back (`id` when recoverable).
    Error(Value),
}

pub const PARSE_ERROR: i64 = -32700;
pub const INVALID_REQUEST: i64 = -32600;
pub const METHOD_NOT_FOUND: i64 = -32601;
pub const INVALID_PARAMS: i64 = -32602;

pub fn rpc_error(id: Option<&RpcId>, code: i64, message: &str, data: Option<Value>) -> Value {
    let mut err = serde_json::json!({"code": code, "message": message});
    if let Some(d) = data {
        err["data"] = d;
    }
    serde_json::json!({"jsonrpc": "2.0", "id": id, "error": err})
}

pub fn rpc_result(id: &RpcId, result: Value) -> Value {
    serde_json::json!({"jsonrpc": "2.0", "id": id, "result": result})
}

/// Classify one line strictly.
pub fn parse_line(line: &[u8]) -> Parsed<'_> {
    if serde_json::from_slice::<serde::de::IgnoredAny>(line).is_err() {
        return Parsed::Error(rpc_error(None, PARSE_ERROR, "Parse error: each line must be one JSON value.", None));
    }
    let recover_id = || {
        #[derive(Deserialize)]
        struct OnlyId {
            id: RpcId,
        }
        serde_json::from_slice::<OnlyId>(line).ok().map(|o| o.id)
    };
    match serde_json::from_slice::<Incoming<'_>>(line) {
        Err(_) => Parsed::Error(rpc_error(
            recover_id().as_ref(),
            INVALID_REQUEST,
            "Invalid request: expected one JSON-RPC 2.0 object with jsonrpc, method and optional id and params, without duplicate or unknown members.",
            None,
        )),
        Ok(m) if m.jsonrpc != "2.0" => {
            Parsed::Error(rpc_error(recover_id().as_ref(), INVALID_REQUEST, "Invalid request: jsonrpc must be \"2.0\".", None))
        }
        Ok(Incoming { id: None, method, params, .. }) => Parsed::Notification { method, params },
        Ok(Incoming { id: Some(None), .. }) => {
            Parsed::Error(rpc_error(None, INVALID_REQUEST, "Invalid request: id must not be null.", None))
        }
        Ok(Incoming { id: Some(Some(id)), method, params, .. }) => Parsed::Request { id, method, params },
    }
}

/// Resolve on SIGINT, SIGTERM or SIGHUP.
pub async fn termination_signal() {
    use tokio::signal::unix::{SignalKind, signal};
    let mut sigs = Vec::new();
    for kind in [SignalKind::interrupt(), SignalKind::terminate(), SignalKind::hangup()] {
        if let Ok(s) = signal(kind) {
            sigs.push(s);
        }
    }
    if sigs.is_empty() {
        return std::future::pending().await;
    }
    std::future::poll_fn(|cx| {
        for s in sigs.iter_mut() {
            if s.poll_recv(cx).is_ready() {
                return std::task::Poll::Ready(());
            }
        }
        std::task::Poll::Pending
    })
    .await
}

/// Why a persistent adapter stopped reading.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stop {
    /// stdin reached end of file: no more requests.
    EndOfInput,
    /// SIGINT, SIGTERM or SIGHUP.
    Signal,
    /// stdout can no longer be written: nobody is listening.
    OutputClosed,
}

/// End a persistent lifetime.
///
/// End of input means "no more requests", not "abandon what was asked":
/// admitted requests run to completion first. Each is bounded by its own
/// deadline (queue time included), so the drain is bounded too, and `printf
/// '…' | schlub stdio` works as expected. A signal or a closed stdout, before or
/// during the drain, cancels everything promptly instead.
///
/// Then: cancel whatever remains, close the browser, give in-flight tasks a
/// bounded grace to deliver their (cancelled) results, and stop writing.
pub async fn finish<S>(
    controller: &Arc<Controller>,
    tasks: &mut tokio::task::JoinSet<()>,
    stop: Stop,
    signal: &mut S,
    out_closed: &mut watch::Receiver<bool>,
) where
    S: std::future::Future<Output = ()> + Unpin,
{
    if stop == Stop::EndOfInput {
        loop {
            tokio::select! {
                r = tasks.join_next() => if r.is_none() { break },
                _ = &mut *signal => break,
                _ = out_closed.wait_for(|c| *c) => break,
            }
        }
    }
    let _ = controller.shutdown().await;
    let grace = tokio::time::sleep(limits::CLEANUP_GRACE + Duration::from_millis(500));
    tokio::pin!(grace);
    loop {
        tokio::select! {
            r = tasks.join_next() => if r.is_none() { break },
            _ = &mut grace => { tasks.abort_all(); break }
        }
    }
    // A request that raced shutdown may have reopened nothing (the slot is ended),
    // but close again defensively; it is idempotent.
    let _ = controller.shutdown().await;
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn frames(input: &[u8], max: usize) -> Vec<Frame> {
        let mut r = LineReader::new(input, max);
        let mut out = Vec::new();
        while let Some(f) = r.next().await.unwrap() {
            out.push(f);
        }
        out
    }

    #[tokio::test]
    async fn splits_lines_and_bounds_them() {
        let f = frames(b"a\r\nbb\n\nccc", 8).await;
        assert_eq!(f, vec![Frame::Line(b"a".to_vec()), Frame::Line(b"bb".to_vec()), Frame::Line(vec![]), Frame::Line(b"ccc".to_vec())]);
        let mut big = vec![b'x'; 100];
        big.extend_from_slice(b"\nok\n");
        assert_eq!(frames(&big, 16).await, vec![Frame::Oversized, Frame::Line(b"ok".to_vec())]);
        assert_eq!(frames(&[b'y'; 50], 16).await, vec![Frame::Oversized]);
        // Exactly at the cap is fine; one byte over is not, even within one read.
        assert_eq!(
            frames(b"0123456789abcdef\n0123456789abcdefg\n", 16).await,
            vec![Frame::Line(b"0123456789abcdef".to_vec()), Frame::Oversized]
        );
    }

    #[test]
    fn parses_json_rpc_strictly() {
        assert!(matches!(parse_line(br#"{"jsonrpc":"2.0","id":1,"method":"m"}"#), Parsed::Request { id: RpcId::Num(1), .. }));
        assert!(matches!(parse_line(br#"{"jsonrpc":"2.0","id":"a","method":"m","params":{}}"#), Parsed::Request { .. }));
        assert!(matches!(parse_line(br#"{"jsonrpc":"2.0","method":"n"}"#), Parsed::Notification { .. }));
        let err = |l: &[u8]| match parse_line(l) {
            Parsed::Error(v) => v["error"]["code"].as_i64().unwrap(),
            other => panic!("{other:?}"),
        };
        assert_eq!(err(b"{"), PARSE_ERROR);
        assert_eq!(err(b"[]"), INVALID_REQUEST);
        assert_eq!(err(br#"{"jsonrpc":"1.0","id":1,"method":"m"}"#), INVALID_REQUEST);
        assert_eq!(err(br#"{"jsonrpc":"2.0","id":1,"id":2,"method":"m"}"#), INVALID_REQUEST);
        assert_eq!(err(br#"{"jsonrpc":"2.0","id":1,"method":"m","extra":1}"#), INVALID_REQUEST);
        assert_eq!(err(br#"{"jsonrpc":"2.0","id":null,"method":"m"}"#), INVALID_REQUEST);
        // The ID is echoed when it can be recovered.
        match parse_line(br#"{"jsonrpc":"2.0","id":7,"method":"m","x":1}"#) {
            Parsed::Error(v) => assert_eq!(v["id"], 7),
            _ => panic!(),
        }
    }
}

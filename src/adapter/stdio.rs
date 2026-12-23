//! `schlub stdio`: the persistent subprocess protocol.
//!
//! Newline-delimited JSON-RPC 2.0. One method:
//!
//! ```text
//! → {"jsonrpc":"2.0","id":1,"method":"schlub.call","params":{"v":1,"id":"nav1","op":"navigate","args":{...}}}
//! ← {"jsonrpc":"2.0","id":1,"result":{"v":1,"id":"nav1","ok":true,...}}
//! ```
//!
//! A malformed frame or envelope is a JSON-RPC error; a well-formed call always
//! gets one Schlub result, even when the operation failed or the request was
//! invalid. Calls run concurrently: `describe` and `request` answer immediately
//! while a page operation is running, which is how a caller checks on or cancels
//! it (`request cancel`). Responses may therefore arrive out of order; correlate
//! by JSON-RPC `id`. Notifications are ignored, as JSON-RPC requires.

use std::sync::Arc;

use tokio::task::JoinSet;

use super::{
    Frame, INVALID_PARAMS, INVALID_REQUEST, LineReader, METHOD_NOT_FOUND, Parsed, Stop, Writer, finish, parse_line, rpc_error, rpc_result,
    termination_signal,
};
use crate::controller::Controller;
use crate::limits;

pub const METHOD: &str = "schlub.call";

/// Serve until end of input or a termination signal.
pub async fn serve<R, W>(controller: Arc<Controller>, input: R, output: W)
where
    R: tokio::io::AsyncRead + Unpin,
    W: tokio::io::AsyncWrite + Unpin + Send + 'static,
{
    let (writer, mut out_closed, writer_task) = Writer::spawn(output);
    let mut reader = LineReader::new(input, limits::MAX_FRAME_BYTES);
    let mut tasks = JoinSet::new();
    let signal = termination_signal();
    tokio::pin!(signal);
    let stop = loop {
        let frame = tokio::select! {
            f = reader.next() => f,
            _ = &mut signal => break Stop::Signal,
            _ = out_closed.wait_for(|c| *c) => break Stop::OutputClosed,
            // Reap finished calls so the set stays small.
            Some(_) = tasks.join_next(), if !tasks.is_empty() => continue,
        };
        let line = match frame {
            Ok(Some(Frame::Line(l))) => l,
            Ok(Some(Frame::Oversized)) => {
                writer
                    .send(&rpc_error(
                        None,
                        INVALID_REQUEST,
                        &format!("Message larger than {} bytes; it was discarded.", limits::MAX_FRAME_BYTES),
                        None,
                    ))
                    .await;
                continue;
            }
            Ok(None) | Err(_) => break Stop::EndOfInput,
        };
        if line.iter().all(u8::is_ascii_whitespace) {
            continue;
        }
        match parse_line(&line) {
            Parsed::Error(e) => writer.send(&e).await,
            Parsed::Notification { .. } => {}
            Parsed::Request { id, method, params } => {
                if method != METHOD {
                    writer.send(&rpc_error(Some(&id), METHOD_NOT_FOUND, &format!("Unknown method; use {METHOD}."), None)).await;
                    continue;
                }
                let Some(params) = params else {
                    writer.send(&rpc_error(Some(&id), INVALID_PARAMS, "schlub.call needs params: the request object.", None)).await;
                    continue;
                };
                // JSON-RPC allows positional (array) params; this method takes
                // exactly one request object.
                if !params.get().trim_start().starts_with('{') {
                    writer.send(&rpc_error(Some(&id), INVALID_PARAMS, "schlub.call params must be the request object.", None)).await;
                    continue;
                }
                let body = params.get().as_bytes().to_vec();
                let (c, w) = (controller.clone(), writer.clone());
                tasks.spawn(async move {
                    let outcome = c.call(&body, None).await;
                    w.send(&rpc_result(&id, serde_json::to_value(&outcome).expect("outcome serializes"))).await;
                });
            }
        }
    };
    finish(&controller, &mut tasks, stop, &mut signal, &mut out_closed).await;
    drop(writer);
    let _ = writer_task.await;
}

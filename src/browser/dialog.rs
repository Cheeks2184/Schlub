//! JavaScript dialogs (S4b): `alert`, `confirm`, `prompt` and `beforeunload`.
//!
//! A dialog pauses its page's scripts until it is answered, so every page read
//! and action on that tab is refused with `dialog_pending` while it is open
//! (`Session::check_alive`), and anything already waiting returns as soon as
//! one opens (`Session::page`, `wait_state`, settling) instead of using up its
//! deadline. The error carries the dialog's handle (`g<n>`), type and text, so
//! the caller can decide in one more call: `dialog` with `accept` or `dismiss`
//! and that handle. A handle that no longer names the open dialog is refused,
//! so a later, different dialog is never answered by mistake.
//!
//! The text is the page's own and untrusted. It is cut to a bound and shown
//! under `source: "untrusted_page"`. Answering is not page input (no events
//! reach the page's handlers as input), so it does not need the foreground.

use serde_json::{Value, json};
use std::time::Duration;
use tokio::time::Instant;

use super::session::Session;
use super::{BrowserError, DispatchMark, Res};
use crate::policy::redact_url;
use crate::protocol::outcome::ErrorCode;

/// Longest dialog message and default prompt text shown, in bytes.
pub const MAX_DIALOG_TEXT: usize = 1024;

#[derive(Debug, Clone)]
pub struct OpenDialog {
    /// `g<n>`, unique within the tab.
    pub handle: String,
    /// `alert`, `confirm`, `prompt` or `beforeunload`.
    pub kind: String,
    pub message: String,
    pub default_prompt: String,
    pub url: String,
}

impl OpenDialog {
    pub fn from_event(p: &Value, n: u64) -> OpenDialog {
        let text = |k: &str| super::locate::truncate(p[k].as_str().unwrap_or_default(), MAX_DIALOG_TEXT);
        OpenDialog {
            handle: format!("g{n}"),
            kind: p["type"].as_str().unwrap_or("alert").to_string(),
            message: text("message"),
            default_prompt: text("defaultPrompt"),
            url: p["url"].as_str().unwrap_or_default().to_string(),
        }
    }

    pub fn to_json(&self) -> Value {
        let mut v = json!({
            "dialog": self.handle,
            "dialogType": self.kind,
            "message": self.message,
            "url": redact_url(&self.url),
            "source": "untrusted_page",
        });
        if self.kind == "prompt" {
            v["defaultText"] = json!(self.default_prompt);
        }
        if self.kind == "beforeunload" {
            // Chrome shows its own wording for this one; the page's text is
            // not displayed to people either.
            v["meaning"] =
                json!("The page asks whether to leave it. Accept to leave (the navigation or close goes ahead), dismiss to stay.");
        }
        v
    }

    /// `dialog_pending`, with what is needed to answer it in one call.
    pub fn pending_error(&self) -> BrowserError {
        BrowserError::new(
            ErrorCode::DialogPending,
            format!(
                "A page dialog ({}) is open and blocks this tab. Answer it with `dialog` (kind `accept` or `dismiss`, dialog {}).",
                self.kind, self.handle
            ),
        )
        .detail(self.to_json())
    }
}

impl Session {
    /// `dialog info`: the open dialog, or `open: false`.
    pub fn dialog_info(&self) -> Res<Value> {
        if self.conn.is_closed() {
            return Err(BrowserError::session_lost());
        }
        Ok(self.state.with(|s| match &s.dialog {
            Some(d) => {
                let mut v = d.to_json();
                v["open"] = json!(true);
                v
            }
            None => json!({"open": false}),
        }))
    }

    /// `dialog accept|dismiss`: answer the open dialog named `handle`, then
    /// wait for the browser to report it closed.
    pub async fn answer_dialog(
        &self,
        handle: &str,
        accept: bool,
        text: Option<&str>,
        mark: &DispatchMark,
        deadline: Instant,
    ) -> Res<Value> {
        if self.conn.is_closed() {
            return Err(BrowserError::session_lost());
        }
        let open = self.state.with(|s| s.dialog.clone());
        let Some(d) = open else {
            return Err(BrowserError::new(ErrorCode::NotFound, format!("No dialog is open in tab {}; nothing was sent.", self.handle))
                .phase("validate"));
        };
        if d.handle != handle {
            return Err(BrowserError::new(
                ErrorCode::StaleRef,
                format!("Dialog {handle} is no longer open; {} ({}) is. Nothing was sent; read it before answering.", d.handle, d.kind),
            )
            .detail(d.to_json())
            .phase("validate"));
        }
        if text.is_some() && d.kind != "prompt" {
            return Err(BrowserError::new(ErrorCode::InvalidRequest, format!("`text` applies only to a prompt; this is {}.", d.kind))
                .phase("validate"));
        }
        let mut params = json!({"accept": accept});
        if let Some(t) = text {
            params["promptText"] = json!(t);
        }
        mark.mark();
        // Answered at the browser: the page's scripts stay paused until then,
        // so this call is not raced against the dialog like page reads are.
        self.conn
            .call("Page.handleJavaScriptDialog", params, Some(&self.sid), deadline)
            .await
            .map_err(|e| BrowserError::from(e).phase("dispatch"))?;
        // The browser reports the close; a tab that closes as a result (an
        // accepted `beforeunload` on close) counts as closed too.
        let closed = super::session::wait_state(&self.state, deadline, |s| s.dialog.as_ref().is_none_or(|x| x.handle != handle)).await;
        // A leave-page dialog held a `tab close`: accepting it closes the tab,
        // which is reported once the tab is actually gone; dismissing it
        // cancels the close.
        let closing = d.kind == "beforeunload" && self.state.with(|s| s.closing);
        if closing && accept && closed.is_ok() {
            let _ = super::session::wait_state(&self.state, deadline, |s| s.lost).await;
        }
        // Cleared only now: the registry reads it when the tab detaches.
        self.state.quietly(|s| s.closing = false);
        let tab_closed = self.state.with(|s| s.lost);
        match closed {
            Ok(()) => {}
            Err(e) if e.code == ErrorCode::TabClosed || tab_closed => {}
            Err(e) => {
                return Err(BrowserError::new(
                    ErrorCode::OutcomeUnknown,
                    format!("The answer was sent, but the browser did not report the dialog closed ({}).", e.message),
                )
                .phase("verify"));
            }
        }
        let mut v = json!({"dialog": d.handle, "dialogType": d.kind, "accepted": accept, "closed": true});
        if tab_closed {
            v["tabClosed"] = json!(true);
            // The tab in front may have changed (the closed tab was in front).
            if let Some(tabs) = self.tabs.upgrade() {
                tabs.settle_foreground(deadline).await;
                tabs.foreground_json(&mut v);
            }
        } else if self.state.with(|s| s.dialog.is_none()) {
            // A barrier, so a dialog the same script opens straight after this
            // one is reported now rather than by a later call: the page runs
            // that script before it can answer a round trip, and a dialog it
            // opens meanwhile ends the round trip (`Session::page`). Bounded;
            // a page that is merely busy is not waited for.
            let barrier = deadline.min(Instant::now() + Duration::from_millis(500));
            let _ = self.page("Runtime.evaluate", json!({"expression": "0", "returnByValue": true}), barrier).await;
        }
        if let Some(next) = self.state.with(|s| s.dialog.as_ref().map(OpenDialog::to_json)) {
            // Pages can open another dialog straight away.
            v["next"] = next;
        }
        Ok(v)
    }
}

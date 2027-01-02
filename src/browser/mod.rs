//! Page-level operations over one attached page: navigation, observation, strict
//! targeting and actions. Engine protocol details stay inside this module tree; the
//! job layer sees only typed results and [`BrowserError`].

/// JavaScript expression for a function `(element) => boolean`: is this a
/// protected field whose value Schlub must never read or report (S4a)?
///
/// A password `type` alone is not enough, because pages build password, PIN
/// and card fields from plain text inputs. A field counts as protected when any
/// of these holds: it is a password input; its `autocomplete` names a password,
/// one-time code or card number, security code or expiry; the page masks it
/// (`-webkit-text-security`); or its name, id, label, `aria-label` or
/// placeholder mentions a password, passcode, PIN, one-time code, security
/// code, social security number, secret or token. Over-matching only hides a
/// harmless value; under-matching would leak one, so the rules lean wide.
/// Used by every reader of field values (views, conditions, error notes,
/// action read-backs), so one rule governs all outputs.
macro_rules! sensitive_js {
    () => {
        r#"((el) => {
    if (!el || el.nodeType !== 1) return false;
    const field = el instanceof HTMLInputElement || el instanceof HTMLTextAreaElement || el.isContentEditable;
    if (!field) return false;
    if (el instanceof HTMLInputElement && el.type === 'password') return true;
    const ac = (el.getAttribute('autocomplete') || '').toLowerCase();
    if (/(^|\s)(current-password|new-password|one-time-code|cc-number|cc-csc|cc-exp|cc-exp-month|cc-exp-year)(\s|$)/.test(ac)) return true;
    try {
      const st = getComputedStyle(el);
      const mask = st.webkitTextSecurity || st.getPropertyValue('-webkit-text-security');
      if (mask && mask !== 'none') return true;
    } catch (e) { return true; }
    const labels = el.labels ? Array.from(el.labels).map((l) => l.textContent || '').join(' ') : '';
    const words = [el.getAttribute('name'), el.id, labels, el.getAttribute('aria-label'), el.getAttribute('placeholder')]
      .filter(Boolean).join(' ').toLowerCase();
    return /pass(word|wd|code|phrase)?\b|passwd|\bpin\b|\bpin[-_ ]?code|\botp\b|one[-_ ]?time|\bcvv|\bcvc|security[-_ ]?code|\bssn\b|social[-_ ]?security|secret|token/.test(words);
  })"#
    };
}

pub mod act;
pub mod dialog;
pub mod drawn;
pub mod events;
pub mod extract;
pub mod files;
pub mod find;
pub mod frames;
pub mod index;
pub mod keys;
pub mod locate;
pub mod navigate;
pub mod observe;
pub mod page;
pub mod predicate;
pub mod refs;
pub mod session;
pub mod tabs;
pub mod told;
pub mod view;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use serde_json::Value;

use crate::cdp::CdpError;
use crate::protocol::outcome::{ErrorBody, ErrorCode};

pub type Res<T> = Result<T, BrowserError>;

/// A typed failure with an agent-safe message. Engine error text is never copied in.
#[derive(Debug, Clone)]
pub struct BrowserError {
    pub code: ErrorCode,
    pub message: String,
    pub phase: Option<&'static str>,
    pub candidates: Vec<Value>,
    /// Structured recovery information (e.g. what covers a target, the revision
    /// to page an oversized delta from). Page-derived parts are tagged untrusted.
    pub detail: Option<Value>,
    /// Internal: nothing was sent and the target changed during the last check,
    /// so the action may be attempted again from the actionability loop. Never
    /// set once anything crossed the dispatch boundary; never serialized.
    pub retry: bool,
}

impl BrowserError {
    pub fn new(code: ErrorCode, message: impl Into<String>) -> Self {
        BrowserError { code, message: message.into(), phase: None, candidates: Vec::new(), detail: None, retry: false }
    }

    pub fn internal(what: &str) -> Self {
        Self::new(ErrorCode::Internal, format!("Unexpected browser response: {what}."))
    }

    pub fn session_lost() -> Self {
        Self::new(ErrorCode::SessionLost, "The browser page was lost (it crashed, exited or was closed).")
    }

    pub fn dialog() -> Self {
        Self::new(
            ErrorCode::DialogPending,
            "A page dialog is open and blocks this tab. Read it with `dialog` (kind `info`), then accept or dismiss it.",
        )
    }

    /// The tab this operation was for has closed, crashed or detached.
    pub fn tab_closed(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::TabClosed, message)
    }

    pub fn deadline(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::Deadline, message)
    }

    pub fn phase(mut self, phase: &'static str) -> Self {
        if self.phase.is_none() {
            self.phase = Some(phase);
        }
        self
    }

    pub fn detail(mut self, detail: Value) -> Self {
        self.detail = Some(detail);
        self
    }

    pub fn into_body(self) -> ErrorBody {
        let mut b = ErrorBody::new(self.code, self.message);
        b.phase = self.phase.map(std::borrow::Cow::Borrowed);
        b.candidates = self.candidates;
        b.detail = self.detail;
        b
    }
}

impl From<CdpError> for BrowserError {
    fn from(e: CdpError) -> Self {
        match e {
            CdpError::Timeout => BrowserError::deadline("The browser did not answer in time."),
            CdpError::Closed(_) => BrowserError::session_lost(),
            CdpError::Detached => BrowserError::tab_closed("The tab closed before the browser answered."),
            CdpError::DialogOpened => BrowserError::dialog(),
            CdpError::Busy => BrowserError::new(ErrorCode::Internal, "Too many browser requests are outstanding."),
            // Callers that read something potentially large (the accessibility
            // tree) turn this into specific advice; see `locate::fresh_index`.
            CdpError::TooLarge => BrowserError::new(
                ErrorCode::BudgetExceeded,
                "The browser's answer was larger than Schlub accepts (16 MiB). Ask for less at a time.",
            ),
            // A missing protocol method is a compatibility problem, not a bug: report
            // it as such so the caller gets the compatibility remedy.
            CdpError::Unsupported(method) => BrowserError::new(
                ErrorCode::EngineIncompatible,
                format!("This browser does not support `{method}`, which Schlub needs. Run `schlub doctor` for the recommended fix."),
            ),
            // Protocol errors carry engine text; keep it out of agent output.
            CdpError::Protocol { .. } => BrowserError::internal("the browser rejected a command"),
        }
    }
}

/// Records whether a step crossed its dispatch boundary: the first moment at which
/// something with possible side effects (input, a navigation request) was handed to
/// the browser. Shared with the job layer so that a step interrupted by a deadline
/// or cancellation can still report an honest effect.
#[derive(Debug, Clone, Default)]
pub struct DispatchMark(Arc<AtomicBool>);

impl DispatchMark {
    pub fn mark(&self) {
        self.0.store(true, Ordering::SeqCst);
    }

    pub fn dispatched(&self) -> bool {
        self.0.load(Ordering::SeqCst)
    }

    /// Undo [`DispatchMark::mark`]. Only for input the dispatch guard proved
    /// never reached the page (see `Session::guarded`): every event was stopped
    /// by listeners that ran before any page listener.
    pub fn clear(&self) {
        self.0.store(false, Ordering::SeqCst);
    }
}

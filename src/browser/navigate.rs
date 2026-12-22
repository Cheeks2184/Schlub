//! `navigate go`: policy check, dispatch, readiness and document generation.

use serde_json::{Value, json};
use tokio::time::Instant;

use super::session::{Session, wait_state};
use super::{BrowserError, DispatchMark, Res};
use crate::policy::{Refusal, redact_url};
use crate::protocol::outcome::{ErrorCode, Warning};
use crate::protocol::request::NavigateArgs;

#[derive(Debug)]
pub struct Navigated {
    pub data: Value,
    pub warnings: Vec<Warning>,
}

impl Session {
    pub async fn navigate(&self, args: &NavigateArgs, mark: &DispatchMark, deadline: Instant) -> Res<Navigated> {
        self.check_alive()?;
        match self.policy.check(&args.url) {
            Ok(_) => {}
            Err(Refusal::Unparseable) => {
                return Err(BrowserError::new(ErrorCode::InvalidRequest, "The URL could not be parsed.").phase("validate"));
            }
            Err(Refusal::Scheme) => {
                return Err(BrowserError::new(ErrorCode::Denied, "Only http and https pages can be opened.").phase("validate"));
            }
            Err(Refusal::Origin) => {
                return Err(
                    BrowserError::new(ErrorCode::Denied, "That site is not on the operator's allowed list for this job.").phase("validate")
                );
            }
        }
        let denials_before = self.state.with(|s| s.denials.clone());
        let commits_before = self.state.with(|s| s.commits);
        mark.mark();
        let r =
            self.page("Page.navigate", json!({"url": args.url}), deadline).await.map_err(|e| BrowserError::from(e).phase("navigate"))?;
        let denials_after = self.state.with(|s| s.denials.clone());
        if let Some(err) = r["errorText"].as_str().filter(|e| !e.is_empty()) {
            // A navigation refused by our own request policy (e.g. a redirect to another
            // origin) is a denial, not a site failure.
            if denials_after.navigations > denials_before.navigations || err.contains("ERR_BLOCKED_BY_CLIENT") {
                return Err(BrowserError::new(
                    ErrorCode::Denied,
                    "The page tried to go to a site outside the allowed list, and it was blocked.",
                )
                .phase("navigate"));
            }
            // Chromium net error names (e.g. net::ERR_CONNECTION_REFUSED) are stable
            // identifiers, not page content, so they are safe to pass on.
            let code: String = err.chars().filter(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | ':' | '.')).take(64).collect();
            return Err(BrowserError::new(ErrorCode::NavigationFailed, format!("The page could not be loaded ({code}).")).phase("navigate"));
        }
        let event = args.until.lifecycle_event();
        // No loader ID means a same-document navigation: nothing to wait for.
        if let Some(loader) = r["loaderId"].as_str() {
            let loader = loader.to_string();
            // Ready when our document (or a later one that replaced it, e.g. a
            // client-side redirect) has reached the requested lifecycle point.
            wait_state(&self.state, deadline, |s| {
                let ours = s.loader.as_deref() == Some(loader.as_str());
                let later = s.commits > commits_before && s.loader.as_deref() != Some(loader.as_str());
                (ours || later) && s.lifecycle.contains(event)
            })
            .await
            .map_err(|e| e.phase("navigate"))?;
        }
        let (url, loader, denials) = self.state.with(|s| (s.url.clone(), s.loader.clone(), s.denials.clone()));
        if !self.policy.allows(&url) {
            return Err(BrowserError::new(ErrorCode::Denied, "The page ended up on a site outside the allowed list.").phase("navigate"));
        }
        if let Some(l) = &loader {
            self.refs.lock().expect("refs poisoned").retire_other_documents(l);
        }
        let mut warnings = Vec::new();
        let blocked = denials.count - denials_before.count;
        if blocked > 0 {
            warnings.push(Warning {
                code: "blocked_requests",
                message: format!("{blocked} request(s) from this page to other sites were blocked."),
                detail: Some(json!({"origins": denials.origins, "source": "untrusted_page"})),
            });
        }
        let title = self
            .page(
                "Runtime.evaluate",
                json!({"expression": "document.title", "contextId": self.world(deadline).await?, "returnByValue": true}),
                deadline,
            )
            .await
            .ok()
            .and_then(|v| v["result"]["value"].as_str().map(|t| super::locate::truncate(t, 200)));
        Ok(Navigated {
            data: json!({"url": redact_url(&url), "title": title, "until": args.until.lifecycle_event(), "source": "untrusted_page"}),
            warnings,
        })
    }
}

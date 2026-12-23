//! `navigate`: `go`, `back`, `forward`, `reload` and `stop`, with a policy
//! check before dispatch, readiness waiting and document generations.
//!
//! History moves are checked against policy like any other navigation: the
//! target entry's URL must be allowed before anything is sent. A history move
//! that stays in the same document (a single-page app route) completes without
//! a new document.

use serde_json::{Value, json};
use tokio::time::Instant;

use super::session::Session;
use super::{BrowserError, DispatchMark, Res};
use crate::policy::{Access, OriginPolicy, Refusal, redact_url};
use crate::protocol::outcome::ErrorCode;
use crate::protocol::request::{NavKind, NavigateArgs};

#[derive(Debug)]
pub struct Navigated {
    pub data: Value,
    /// The response was a file (S4c): it became a download and the page did
    /// not change. Sent, not verified as a page load.
    pub download: bool,
}

/// Whether policy allows opening `url`, as a typed refusal before anything is sent.
/// A refused site is recorded for the operator's review (`policy::Blocked`).
pub fn check_url(policy: &OriginPolicy, url: &str) -> Res<()> {
    match policy.check(url) {
        Ok(_) => Ok(()),
        Err(Refusal::Unparseable) => Err(BrowserError::new(ErrorCode::InvalidRequest, "The URL could not be parsed.").phase("validate")),
        Err(Refusal::Scheme) => Err(BrowserError::new(ErrorCode::Denied, "Only http and https pages can be opened.").phase("validate")),
        Err(Refusal::Origin) => {
            policy.record_blocked(url, Access::Page);
            Err(BrowserError::new(ErrorCode::Denied, "That site is not on the operator's allowed list.").phase("validate"))
        }
        Err(Refusal::Scope(_)) => {
            policy.record_blocked(url, Access::Page);
            Err(BrowserError::new(
                ErrorCode::Denied,
                "That site is allowed only inside other pages (in a frame or as a resource), not opened in a tab.",
            )
            .phase("validate"))
        }
    }
}

impl Session {
    pub async fn navigate(&self, args: &NavigateArgs, mark: &DispatchMark, deadline: Instant) -> Res<Navigated> {
        self.check_alive()?;
        if args.kind == NavKind::Stop {
            return self.stop_loading(mark, deadline).await;
        }
        // What to send, and the URL that policy must allow first.
        let (method, params, url) = match &args.kind {
            NavKind::Stop => unreachable!("handled above"),
            NavKind::Go(url) => ("Page.navigate", json!({"url": url}), url.clone()),
            NavKind::Reload => ("Page.reload", json!({}), self.state.with(|s| s.url.clone())),
            NavKind::Back | NavKind::Forward => {
                let h = self.page("Page.getNavigationHistory", json!({}), deadline).await?;
                let cur = h["currentIndex"].as_i64().unwrap_or(0);
                let want = if args.kind == NavKind::Back { cur - 1 } else { cur + 1 };
                let entry = h["entries"].as_array().and_then(|e| usize::try_from(want).ok().and_then(|i| e.get(i)));
                let Some(entry) = entry else {
                    let which = if args.kind == NavKind::Back { "back" } else { "forward" };
                    return Err(BrowserError::new(ErrorCode::NotFound, format!("There is no page to go {which} to.")).phase("validate"));
                };
                let id = entry["id"].as_i64().ok_or_else(|| BrowserError::internal("history entry without an id"))?;
                let url = entry["url"].as_str().unwrap_or_default().to_string();
                ("Page.navigateToHistoryEntry", json!({"entryId": id}), url)
            }
        };
        check_url(&self.policy, &url)?;
        let denials_before = self.state.with(|s| s.denials.clone());
        let (commits_before, loader_before, same_before) = self.state.with(|s| (s.commits, s.loader.clone(), s.same_doc_navs));
        let transfers = self.tabs.upgrade().map(|t| t.transfers());
        let dl_mark = transfers.as_ref().map(|t| t.mark());
        mark.mark();
        let r = self.page(method, params, deadline).await.map_err(|e| BrowserError::from(e).phase("navigate"))?;
        let denials_after = self.state.with(|s| s.denials.clone());
        if r["isDownload"] == true
            && let (Some(t), Some(m)) = (&transfers, dl_mark)
        {
            // A file (including any PDF, see engine::launch): the browser hands
            // it to the download system and the page stays as it was. Its
            // record appears with `Browser.downloadWillBegin`.
            let until = deadline.min(Instant::now() + std::time::Duration::from_secs(2));
            let mut rx = self.state.subscribe();
            let mut began = t.began_since(m, &self.handle);
            while began.is_empty() && tokio::time::timeout_at(until, rx.changed()).await.is_ok_and(|r| r.is_ok()) {
                began = t.began_since(m, &self.handle);
            }
            let url = self.state.with(|s| s.url.clone());
            return Ok(Navigated {
                data: json!({
                    "url": redact_url(&url),
                    "navigated": false,
                    "download": began.first().cloned(),
                    "source": "untrusted_page",
                }),
                download: true,
            });
        }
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
        if method != "Page.navigate" {
            // Reload and history moves do not return the new document's loader,
            // and a history move between pushState entries loads nothing at all.
            let reload = method == "Page.reload";
            // Done when a new document is ready, or (history moves only) when a
            // same-document URL change happened and no document load is pending.
            // A move that shows neither sign keeps waiting until the deadline
            // rather than being reported as finished.
            self.wait_page(deadline, |s| {
                let new_doc = s.commits > commits_before && s.loader != loader_before && s.lifecycle.contains(event);
                let same_doc = !reload && s.same_doc_navs > same_before && s.commits == commits_before && !s.nav_pending;
                new_doc || same_doc
            })
            .await
            .map_err(|e| e.phase("navigate"))?;
        } else if let Some(loader) = r["loaderId"].as_str() {
            // No loader ID means a same-document navigation: nothing to wait for.
            let loader = loader.to_string();
            // Ready when our document (or a later one that replaced it, e.g. a
            // client-side redirect) has reached the requested lifecycle point.
            self.wait_page(deadline, |s| {
                let ours = s.loader.as_deref() == Some(loader.as_str());
                let later = s.commits > commits_before && s.loader.as_deref() != Some(loader.as_str());
                (ours || later) && s.lifecycle.contains(event)
            })
            .await
            .map_err(|e| e.phase("navigate"))?;
        }
        let (url, loader) = self.state.with(|s| (s.url.clone(), s.loader.clone()));
        if !self.policy.allows(&url) {
            return Err(BrowserError::new(ErrorCode::Denied, "The page ended up on a site outside the allowed list.").phase("navigate"));
        }
        if let Some(l) = &loader {
            self.refs.lock().expect("refs poisoned").retire_other_documents(l);
        }
        // Blocked subresources are reported once per job (see `Session::denials`),
        // because a page's requests can still be in flight when it is "ready".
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
            data: json!({
                "url": redact_url(&url),
                "title": title,
                "until": args.until.lifecycle_event(),
                "document": loader.as_deref().map(|l| self.document_handle(l)),
                "source": "untrusted_page",
            }),
            download: false,
        })
    }

    /// `stop`: what the browser's stop button does. Loading that was under way
    /// ends where it is; a page that was not loading is unchanged. Reports
    /// whether anything was loading and the document left showing.
    async fn stop_loading(&self, mark: &DispatchMark, deadline: Instant) -> Res<Navigated> {
        let was_loading = self.state.with(|s| s.nav_pending);
        mark.mark();
        self.page("Page.stopLoading", json!({}), deadline).await.map_err(|e| BrowserError::from(e).phase("navigate"))?;
        let (url, loader) = self.state.with(|s| (s.url.clone(), s.loader.clone()));
        Ok(Navigated {
            data: json!({
                "stopped": was_loading,
                "url": redact_url(&url),
                "document": loader.as_deref().map(|l| self.document_handle(l)),
                "source": "untrusted_page",
            }),
            download: false,
        })
    }
}

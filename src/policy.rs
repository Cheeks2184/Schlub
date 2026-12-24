//! Exact-origin navigation and request policy.
//!
//! In S1 the operator grants origins on the command line (`--allow-origin`); a job
//! can never widen that set. Everything else is denied: other origins, other ports
//! on the same host, non-HTTP schemes and opaque origins. Matching uses parsed
//! origins (scheme, normalized host, effective port), never string prefixes.
//!
//! This check runs in two places: before a navigation is dispatched, and on every
//! network request the browser makes (browser-wide `Fetch` interception, including
//! redirect hops and subresources). It is a policy layer, not a network boundary:
//! S1 relies on an operator-provided isolated network for that (docs/security.md).
//!
//! S5 separates three kinds of access, each granted per origin ([`Access`]):
//! a *page* origin may be opened in a tab, framed and loaded from; a *frame*
//! origin may be shown (and read and acted in) inside another page's frame,
//! never opened as a tab; a *resource* origin may only serve loads (scripts,
//! styles, images, fonts, fetches) and is never a document anyone can read.
//! A dependency can then serve a script without becoming a site the agent can
//! visit. Requests refused anywhere are recorded per origin with the access they
//! would have needed ([`Blocked`]), so an operator can review them and relaunch
//! with an explicit policy file ([`parse_policy_file`]); nothing is ever
//! granted because a page or redirect asked for it.

use std::collections::BTreeMap;
use std::sync::Mutex;

use url::{Host, Origin, Url};

/// What an origin may do, in increasing order: each level includes the ones
/// below it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Access {
    /// Serve loads for a page: scripts, styles, images, fonts, fetches, workers.
    Resource,
    /// Also be shown, read and acted in inside another page's frame.
    Frame,
    /// Also be opened as a tab (top-level navigation).
    Page,
}

impl Access {
    pub fn name(self) -> &'static str {
        match self {
            Access::Resource => "resource",
            Access::Frame => "frame",
            Access::Page => "page",
        }
    }

    fn parse(s: &str) -> Option<Access> {
        match s {
            "page" => Some(Access::Page),
            "frame" => Some(Access::Frame),
            "resource" => Some(Access::Resource),
            _ => None,
        }
    }
}

/// Most distinct (origin, access) refusals kept for the operator's review;
/// more are only counted.
pub const MAX_BLOCKED_ORIGINS: usize = 64;

/// Longest origin the blocked log keeps by name (`scheme://` + a 253-byte
/// DNS name + `:port` fits); longer ones are only counted.
const MAX_LOGGED_ORIGIN: usize = 280;

/// Refusals of one origin for one kind of access, for the operator's review
/// (never shown to pages). An origin refused both as a frame and as a page
/// has two entries, so the operator can grant the lesser one alone.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Blocked {
    pub origin: String,
    /// The access the refused requests needed.
    pub needed: Access,
    /// What the origin was granted, if anything.
    pub granted: Option<Access>,
    pub requests: u64,
}

#[derive(Debug, Default)]
struct BlockedLog {
    /// Keyed by origin, then access (sorted for the report).
    by_origin: BTreeMap<(String, Access), Blocked>,
    /// Refusals of origins past [`MAX_BLOCKED_ORIGINS`], and of URLs without
    /// an origin (other schemes).
    other: u64,
}

#[derive(Debug, Default)]
pub struct OriginPolicy {
    allowed: Vec<(Origin, Access)>,
    /// Browser-wide record of refusals for the whole process (every session).
    blocked: Mutex<BlockedLog>,
    /// Under a host boundary: granted names and the recorded address each
    /// must resolve to (`crate::boundary`). Empty for local use.
    pins: Vec<(String, String)>,
}

impl Clone for OriginPolicy {
    /// A copy has the same grants and pins and starts with an empty record.
    fn clone(&self) -> Self {
        OriginPolicy { allowed: self.allowed.clone(), blocked: Mutex::default(), pins: self.pins.clone() }
    }
}

/// Why a URL was refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    Unparseable,
    Scheme,
    Origin,
    /// The origin is granted, but for less than this use (for example, a
    /// resource-only origin opened as a page).
    Scope(Access),
}

impl OriginPolicy {
    /// Every origin granted as a page origin (the S1–S4 meaning of
    /// `--allow-origin`).
    pub fn new(allowed: Vec<Origin>) -> Self {
        Self::with_access(allowed.into_iter().map(|o| (o, Access::Page)).collect())
    }

    /// Grants with their access. An origin listed twice keeps the higher
    /// access.
    pub fn with_access(grants: Vec<(Origin, Access)>) -> Self {
        let mut allowed: Vec<(Origin, Access)> = Vec::new();
        for (o, a) in grants {
            match allowed.iter_mut().find(|(x, _)| *x == o) {
                Some(e) => e.1 = e.1.max(a),
                None => allowed.push((o, a)),
            }
        }
        OriginPolicy { allowed, blocked: Mutex::default(), pins: Vec::new() }
    }

    /// Resolve these granted names only to these addresses (a host boundary's
    /// record, `crate::boundary::pinned_rules`): `(name, address)` pairs.
    pub fn pin(&mut self, pins: Vec<(String, String)>) {
        self.pins = pins;
    }

    /// Parse an operator grant such as `http://127.0.0.1:8400`. Paths, queries,
    /// fragments and credentials are rejected so a grant always means one origin.
    pub fn parse_grant(s: &str) -> Result<Origin, String> {
        let u = Url::parse(s).map_err(|e| format!("{s:?} is not a URL: {e}"))?;
        if !matches!(u.scheme(), "http" | "https") {
            return Err(format!("{s:?}: only http and https origins can be granted"));
        }
        if !u.username().is_empty() || u.password().is_some() {
            return Err(format!("{s:?}: origins must not contain credentials"));
        }
        if u.path() != "/" || u.query().is_some() || u.fragment().is_some() {
            return Err(format!("{s:?}: grant an origin only (scheme, host and port), without a path"));
        }
        match u.host() {
            None => return Err(format!("{s:?}: missing host")),
            // Names as DNS has them (letters, digits, `-`, `_`, dots; already
            // lowercased and punycoded by the parser). The URL standard also
            // admits `,` and `*`, which would split or widen the browser's
            // resolver rules built from grants (`MAP name address,...`).
            Some(Host::Domain(d)) if !d.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.')) => {
                return Err(format!("{s:?}: a host name may hold only letters, digits, '-', '_' and '.'"));
            }
            Some(_) => {}
        }
        Ok(u.origin())
    }

    pub fn is_empty(&self) -> bool {
        self.allowed.is_empty()
    }

    /// Every granted origin, at any access (resolver rules, boundary checks).
    pub fn origins(&self) -> impl Iterator<Item = String> + '_ {
        self.allowed.iter().map(|(o, _)| o.ascii_serialization())
    }

    /// The origins granted at exactly `access`, sorted.
    pub fn origins_at(&self, access: Access) -> Vec<String> {
        let mut v: Vec<String> = self.allowed.iter().filter(|(_, a)| *a == access).map(|(o, _)| o.ascii_serialization()).collect();
        v.sort();
        v
    }

    /// What `origin` (an ASCII serialization) is granted, if anything.
    pub fn access_of(&self, origin: &str) -> Option<Access> {
        self.allowed.iter().find(|(o, _)| o.ascii_serialization() == origin).map(|(_, a)| *a)
    }

    /// Check a URL about to be opened as a page (top-level navigation).
    pub fn check(&self, url: &str) -> Result<Url, Refusal> {
        self.check_as(url, Access::Page)
    }

    /// Check a URL the browser is about to load for `need`.
    pub fn check_as(&self, url: &str, need: Access) -> Result<Url, Refusal> {
        let u = Url::parse(url).map_err(|_| Refusal::Unparseable)?;
        if !matches!(u.scheme(), "http" | "https") {
            return Err(Refusal::Scheme);
        }
        if u.username() != "" || u.password().is_some() {
            return Err(Refusal::Origin);
        }
        let o = u.origin();
        match self.allowed.iter().find(|(x, _)| *x == o) {
            Some((_, a)) if *a >= need => Ok(u),
            Some((_, a)) => Err(Refusal::Scope(*a)),
            None => Err(Refusal::Origin),
        }
    }

    /// Whether `url` may be opened as a page.
    pub fn allows(&self, url: &str) -> bool {
        self.check(url).is_ok()
    }

    /// Whether `url` may be loaded for `need`.
    pub fn allows_as(&self, url: &str, need: Access) -> bool {
        self.check_as(url, need).is_ok()
    }

    /// Record a refused request for the operator's review. Bounded: past
    /// [`MAX_BLOCKED_ORIGINS`] origins, refusals are only counted.
    pub fn record_blocked(&self, url: &str, need: Access) {
        // An origin longer than any real one (a page can make up hosts) is
        // only counted, so the log stays bounded in bytes too.
        let origin = match Url::parse(url) {
            Ok(u) if matches!(u.scheme(), "http" | "https") => {
                Some(u.origin().ascii_serialization()).filter(|o| o.len() <= MAX_LOGGED_ORIGIN)
            }
            _ => None,
        };
        let granted = origin.as_deref().and_then(|o| self.access_of(o));
        let mut log = self.blocked.lock().unwrap_or_else(|p| p.into_inner());
        let Some(origin) = origin else {
            log.other += 1;
            return;
        };
        let key = (origin, need);
        let full = log.by_origin.len() >= MAX_BLOCKED_ORIGINS;
        match log.by_origin.get_mut(&key) {
            Some(b) => b.requests += 1,
            None if full => log.other += 1,
            None => {
                let origin = key.0.clone();
                log.by_origin.insert(key, Blocked { origin, needed: need, granted, requests: 1 });
            }
        }
    }

    /// The refusals recorded so far: per origin (sorted), and the count of
    /// others.
    pub fn blocked(&self) -> (Vec<Blocked>, u64) {
        let log = self.blocked.lock().unwrap_or_else(|p| p.into_inner());
        (log.by_origin.values().cloned().collect(), log.other)
    }

    /// The blocked origins as a policy file the operator can review: every
    /// line is commented out, so nothing is granted until a person removes
    /// the `#` from the lines they accept and relaunches with `--policy`.
    /// `None` when nothing was blocked.
    pub fn blocked_report(&self) -> Option<String> {
        let (list, other) = self.blocked();
        if list.is_empty() && other == 0 {
            return None;
        }
        let mut out = String::from(
            "# Schlub: origins blocked in this run, for review.\n\
             # Nothing here is granted. To allow one, remove the leading \"# \" from its line,\n\
             # then relaunch with --policy FILE. Pages and redirects asked for these; grant\n\
             # only what the task needs (docs/s5.md#origin-policy).\n",
        );
        for b in &list {
            let had = match b.granted {
                Some(a) => format!(", granted only as {}", a.name()),
                None => String::new(),
            };
            let n = if b.requests == 1 { "1 request".to_string() } else { format!("{} requests", b.requests) };
            out.push_str(&format!("# {} {}    # {n} blocked{had}\n", b.needed.name(), b.origin));
        }
        if other > 0 {
            out.push_str(&format!("# ({other} more requests blocked: other schemes, or past {MAX_BLOCKED_ORIGINS} origins)\n"));
        }
        Some(out)
    }

    /// Chromium `--host-resolver-rules` that make every host unresolvable except the
    /// granted ones. Chromium applies the `MAP *` rule to IP literals as well, so every
    /// granted host (name or address) gets an `EXCLUDE`. Defense in depth only: the
    /// network boundary remains the operator's responsibility.
    ///
    /// Under a host boundary, a granted name instead maps to its recorded
    /// address, and that rule comes first. Chromium checks every `EXCLUDE`
    /// before any `MAP` (an excluded name would skip its own `MAP` and need
    /// DNS, which the boundary blocks), so a pinned name gets no `EXCLUDE`;
    /// among `MAP` rules the first match wins.
    pub fn host_resolver_rules(&self) -> String {
        let mut rules: Vec<String> = self.pins.iter().map(|(name, addr)| format!("MAP {name} {addr}")).collect();
        rules.push("MAP * ~NOTFOUND".to_string());
        for (o, _) in &self.allowed {
            if let Origin::Tuple(_, host, _) = o {
                let h = match host {
                    Host::Domain(d) => d.clone(),
                    Host::Ipv4(a) => a.to_string(),
                    Host::Ipv6(a) => format!("[{a}]"),
                };
                if self.pins.iter().any(|(name, _)| *name == h) {
                    continue;
                }
                let rule = format!("EXCLUDE {h}");
                if !rules.contains(&rule) {
                    rules.push(rule);
                }
            }
        }
        rules.join(" , ")
    }
}

/// A URL reduced to what an agent needs: origin and path. A query or fragment
/// (which may carry tokens or personal data) is replaced by `?…` or `#…`, so the
/// reader can tell it was withheld and not mistake the address for a redirect.
pub fn redact_url(url: &str) -> String {
    match Url::parse(url) {
        Ok(u) if matches!(u.scheme(), "http" | "https") => {
            let q = if u.query().is_some() { "?…" } else { "" };
            let f = if u.fragment().is_some() { "#…" } else { "" };
            format!("{}{}{q}{f}", u.origin().ascii_serialization(), u.path())
        }
        Ok(u) => format!("{}:", u.scheme()),
        Err(_) => "(unparseable)".to_string(),
    }
}

/// Normalize an exact origin written by a caller (for `urlMatches`): the same rules
/// as an operator grant. Returns its ASCII serialization.
pub fn exact_origin(s: &str) -> Option<String> {
    OriginPolicy::parse_grant(s).ok().map(|o| o.ascii_serialization())
}

/// Does `url` have this exact origin and/or a path starting with `path_prefix`?
/// Parsed comparison: origins by scheme, host and effective port; paths as the
/// browser normalized them. No regular expressions, no substring tricks.
pub fn url_matches(url: &str, origin: Option<&str>, path_prefix: Option<&str>) -> bool {
    let Ok(u) = Url::parse(url) else { return false };
    if let Some(o) = origin
        && u.origin().ascii_serialization() != o
    {
        return false;
    }
    if let Some(p) = path_prefix
        && !u.path().starts_with(p)
    {
        return false;
    }
    true
}

/// Read an operator policy file: one grant per line, `page ORIGIN`,
/// `frame ORIGIN` or `resource ORIGIN`; `#` starts a comment; blank lines are
/// ignored. Any other line is an error naming its line number, so a typo can
/// never silently drop or widen a grant.
pub fn parse_policy_file(text: &str) -> Result<Vec<(Origin, Access)>, String> {
    let mut grants = Vec::new();
    for (i, raw) in text.lines().enumerate() {
        let line = raw.split('#').next().unwrap_or_default().trim();
        if line.is_empty() {
            continue;
        }
        let mut parts = line.split_whitespace();
        let (Some(kind), Some(origin), None) = (parts.next(), parts.next(), parts.next()) else {
            return Err(format!("line {}: expected \"page|frame|resource ORIGIN\", found {line:?}", i + 1));
        };
        let access = Access::parse(kind).ok_or_else(|| format!("line {}: {kind:?} is not page, frame or resource", i + 1))?;
        let o = OriginPolicy::parse_grant(origin).map_err(|e| format!("line {}: {e}", i + 1))?;
        grants.push((o, access));
    }
    Ok(grants)
}

/// Just the origin of a URL, for denial summaries.
pub fn origin_of(url: &str) -> String {
    match Url::parse(url) {
        Ok(u) if matches!(u.scheme(), "http" | "https") => u.origin().ascii_serialization(),
        Ok(u) => format!("{}:", u.scheme()),
        Err(_) => "(unparseable)".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn policy(origins: &[&str]) -> OriginPolicy {
        OriginPolicy::new(origins.iter().map(|o| OriginPolicy::parse_grant(o).unwrap()).collect())
    }

    #[test]
    fn grant_hosts_cannot_split_resolver_rules() {
        assert!(OriginPolicy::parse_grant("https://a,b.example").is_err());
        assert!(OriginPolicy::parse_grant("https://*.example").is_err());
        assert!(OriginPolicy::parse_grant("https://my_host.example:8443").is_ok());
        assert!(OriginPolicy::parse_grant("https://xn--bcher-kva.example").is_ok());
        assert!(OriginPolicy::parse_grant("https://Bücher.example").is_ok(), "punycoded by the parser");
    }

    #[test]
    fn an_overlong_origin_is_only_counted() {
        let p = policy(&["http://127.0.0.1:8400"]);
        let long = format!("http://{}.example/", vec!["a".repeat(60); 5].join("."));
        assert!(Url::parse(&long).is_ok(), "a URL the browser could request");
        p.record_blocked(&long, Access::Page);
        let (by, other) = p.blocked();
        assert!(by.is_empty());
        assert_eq!(other, 1);
    }

    #[test]
    fn grants_are_exact_origins() {
        assert!(OriginPolicy::parse_grant("http://127.0.0.1:8400").is_ok());
        assert!(OriginPolicy::parse_grant("http://127.0.0.1:8400/").is_ok());
        assert!(OriginPolicy::parse_grant("http://127.0.0.1:8400/form").is_err());
        assert!(OriginPolicy::parse_grant("http://u:p@127.0.0.1:8400").is_err());
        assert!(OriginPolicy::parse_grant("file:///etc/passwd").is_err());
        assert!(OriginPolicy::parse_grant("http://a/?q=1").is_err());
        assert!(OriginPolicy::parse_grant("not a url").is_err());
    }

    #[test]
    fn matching_uses_scheme_host_and_effective_port() {
        let p = policy(&["http://127.0.0.1:8400", "https://example.test"]);
        assert!(p.allows("http://127.0.0.1:8400/form?v=1#x"));
        assert!(!p.allows("http://127.0.0.1:8401/form"));
        assert!(!p.allows("https://127.0.0.1:8400/form"));
        assert!(!p.allows("http://localhost:8400/form"));
        assert!(p.allows("https://example.test:443/a"));
        assert!(p.allows("https://EXAMPLE.test/a"));
        assert!(!p.allows("https://example.test.evil/a"));
        assert!(!p.allows("https://sub.example.test/a"));
        assert!(!p.allows("http://example.test/a"));
        assert!(!p.allows("https://user@example.test/a"));
    }

    #[test]
    fn non_http_schemes_are_refused() {
        let p = policy(&["http://127.0.0.1:8400"]);
        assert_eq!(p.check("data:text/html,hi"), Err(Refusal::Scheme));
        assert_eq!(p.check("file:///etc/passwd"), Err(Refusal::Scheme));
        assert_eq!(p.check("javascript:alert(1)"), Err(Refusal::Scheme));
        assert_eq!(p.check("chrome://version"), Err(Refusal::Scheme));
        assert_eq!(p.check("::"), Err(Refusal::Unparseable));
    }

    #[test]
    fn empty_policy_denies_everything() {
        assert!(!OriginPolicy::default().allows("http://127.0.0.1:8400/"));
    }

    #[test]
    fn idn_hosts_compare_in_ascii_form() {
        let p = policy(&["https://bücher.example"]);
        assert!(p.allows("https://xn--bcher-kva.example/"));
    }

    #[test]
    fn redaction_drops_query_and_fragment() {
        assert_eq!(redact_url("http://127.0.0.1:8400/form?token=abc#f"), "http://127.0.0.1:8400/form?…#…");
        assert_eq!(redact_url("http://127.0.0.1:8400/form#f"), "http://127.0.0.1:8400/form#…");
        assert_eq!(redact_url("http://127.0.0.1:8400/form"), "http://127.0.0.1:8400/form");
        assert_eq!(redact_url("data:text/html,secret"), "data:");
    }

    fn tiered(lines: &str) -> OriginPolicy {
        OriginPolicy::with_access(parse_policy_file(lines).unwrap())
    }

    #[test]
    fn access_levels_include_the_ones_below() {
        let p = tiered("page http://a.test\nframe http://f.test\nresource http://r.test\n");
        assert!(p.allows("http://a.test/x"));
        assert!(p.allows_as("http://a.test/x", Access::Frame));
        assert!(p.allows_as("http://a.test/x", Access::Resource));
        assert_eq!(p.check("http://f.test/"), Err(Refusal::Scope(Access::Frame)));
        assert!(p.allows_as("http://f.test/", Access::Frame));
        assert!(p.allows_as("http://f.test/app.js", Access::Resource));
        assert_eq!(p.check_as("http://r.test/", Access::Frame), Err(Refusal::Scope(Access::Resource)));
        assert!(p.allows_as("http://r.test/lib.js", Access::Resource));
        assert_eq!(p.check_as("http://z.test/lib.js", Access::Resource), Err(Refusal::Origin));
    }

    #[test]
    fn a_repeated_origin_keeps_its_highest_access() {
        let p = tiered("resource http://a.test\npage http://a.test\nframe http://a.test");
        assert_eq!(p.access_of("http://a.test"), Some(Access::Page));
        assert_eq!(p.origins_at(Access::Page), vec!["http://a.test".to_string()]);
        assert!(p.origins_at(Access::Resource).is_empty());
    }

    #[test]
    fn policy_files_are_strict() {
        assert_eq!(parse_policy_file("# only comments\n\n   \n").unwrap().len(), 0);
        let g = parse_policy_file("page http://127.0.0.1:8400  # the fixture\nresource https://cdn.test\n").unwrap();
        assert_eq!(g.len(), 2);
        assert_eq!(g[1].1, Access::Resource);
        for bad in ["pages http://a.test", "page", "page http://a.test extra", "page http://a.test/path", "frame file:///etc"] {
            let e = parse_policy_file(bad).unwrap_err();
            assert!(e.starts_with("line 1:"), "{bad}: {e}");
        }
        assert!(parse_policy_file("page http://a.test\nwat http://b.test").unwrap_err().starts_with("line 2:"));
    }

    #[test]
    fn blocked_origins_are_bounded_and_reported_for_review() {
        let p = tiered("resource http://r.test\n");
        assert!(p.blocked_report().is_none());
        p.record_blocked("http://r.test/page", Access::Page);
        p.record_blocked("http://r.test/frame", Access::Frame);
        p.record_blocked("http://x.test/a.js?token=secret", Access::Resource);
        p.record_blocked("data:text/html,hi", Access::Page);
        let (list, other) = p.blocked();
        assert_eq!(list.len(), 3);
        // Each kind of access is listed apart, the lesser first.
        assert_eq!(
            (list[0].origin.as_str(), list[0].needed, list[0].granted, list[0].requests),
            ("http://r.test", Access::Frame, Some(Access::Resource), 1)
        );
        assert_eq!((list[1].origin.as_str(), list[1].needed, list[1].requests), ("http://r.test", Access::Page, 1));
        assert_eq!(list[2].origin, "http://x.test");
        assert_eq!(other, 1);
        let report = p.blocked_report().unwrap();
        // Nothing in the report is granted until a person uncomments it, and
        // it carries origins only, never paths or queries.
        assert!(parse_policy_file(&report).unwrap().is_empty(), "{report}");
        assert!(report.contains("# page http://r.test "), "{report}");
        assert!(report.contains("# frame http://r.test "), "{report}");
        assert!(!report.contains("secret") && !report.contains("/a.js"), "{report}");
        let reviewed: String = report
            .lines()
            .map(|l| l.strip_prefix("# resource ").map(|r| format!("resource {r}")).unwrap_or(l.to_string()))
            .collect::<Vec<_>>()
            .join("\n");
        assert_eq!(parse_policy_file(&reviewed).unwrap().len(), 1);
        for i in 0..(MAX_BLOCKED_ORIGINS + 5) {
            p.record_blocked(&format!("http://h{i}.test/"), Access::Resource);
        }
        let (list, other) = p.blocked();
        assert_eq!(list.len(), MAX_BLOCKED_ORIGINS);
        assert!(other >= 5);
    }

    #[test]
    fn resolver_rules_exclude_only_granted_hosts() {
        let p = policy(&["http://127.0.0.1:8400", "https://example.test"]);
        assert_eq!(p.host_resolver_rules(), "MAP * ~NOTFOUND , EXCLUDE 127.0.0.1 , EXCLUDE example.test");
    }
}

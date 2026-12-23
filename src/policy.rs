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

use url::{Host, Origin, Url};

#[derive(Debug, Clone, Default)]
pub struct OriginPolicy {
    allowed: Vec<Origin>,
}

/// Why a URL was refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    Unparseable,
    Scheme,
    Origin,
}

impl OriginPolicy {
    pub fn new(allowed: Vec<Origin>) -> Self {
        OriginPolicy { allowed }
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
        if u.host().is_none() {
            return Err(format!("{s:?}: missing host"));
        }
        Ok(u.origin())
    }

    pub fn is_empty(&self) -> bool {
        self.allowed.is_empty()
    }

    pub fn origins(&self) -> impl Iterator<Item = String> + '_ {
        self.allowed.iter().map(Origin::ascii_serialization)
    }

    /// Check a URL the browser is about to load.
    pub fn check(&self, url: &str) -> Result<Url, Refusal> {
        let u = Url::parse(url).map_err(|_| Refusal::Unparseable)?;
        if !matches!(u.scheme(), "http" | "https") {
            return Err(Refusal::Scheme);
        }
        if u.username() != "" || u.password().is_some() {
            return Err(Refusal::Origin);
        }
        let o = u.origin();
        if self.allowed.contains(&o) { Ok(u) } else { Err(Refusal::Origin) }
    }

    pub fn allows(&self, url: &str) -> bool {
        self.check(url).is_ok()
    }

    /// Chromium `--host-resolver-rules` that make every host unresolvable except the
    /// granted ones. Chromium applies the `MAP *` rule to IP literals as well, so every
    /// granted host (name or address) gets an `EXCLUDE`. Defense in depth only: the
    /// network boundary remains the operator's responsibility.
    pub fn host_resolver_rules(&self) -> String {
        let mut rules = vec!["MAP * ~NOTFOUND".to_string()];
        for o in &self.allowed {
            if let Origin::Tuple(_, host, _) = o {
                let h = match host {
                    Host::Domain(d) => d.clone(),
                    Host::Ipv4(a) => a.to_string(),
                    Host::Ipv6(a) => format!("[{a}]"),
                };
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

    #[test]
    fn resolver_rules_exclude_only_granted_hosts() {
        let p = policy(&["http://127.0.0.1:8400", "https://example.test"]);
        assert_eq!(p.host_resolver_rules(), "MAP * ~NOTFOUND , EXCLUDE 127.0.0.1 , EXCLUDE example.test");
    }
}

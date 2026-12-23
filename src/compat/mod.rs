//! Browser compatibility: which Chromium builds this Schlub can drive, and what to
//! do when it cannot.
//!
//! Three independent sources of truth are combined, from cheapest to strongest:
//!
//! 1. **The manifest** (`compat/chromium.json`, compiled into the binary). It is
//!    versioned with Schlub and records tested builds, declared support ranges,
//!    known-incompatible builds and the oldest major Schlub accepts. It is never
//!    downloaded or overridden at run time: updating Schlub updates the manifest.
//! 2. **The version** the browser reports (`Browser.getVersion`, or `--version`
//!    before launch). It places the build in the manifest: tested, supported,
//!    unverified, incompatible or too old.
//! 3. **Capability checks** against the live browser ([`probe`]). A build newer than
//!    anything the manifest knows is accepted only if every capability Schlub needs
//!    actually works; it then runs with an `engine_unverified` warning. Separately,
//!    any engine command that turns out to be missing at any time is reported as
//!    `engine_incompatible`, never as an internal error.
//!
//! Nothing here installs, downloads, downgrades or switches browsers. A refusal
//! names the remedy (update the browser, update Schlub, or select another
//! installation) and leaves the decision to the operator.
//!
//! The maintenance process for the manifest is in docs/compatibility.md.

pub mod detect;
pub mod probe;

use std::fmt;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// The compatibility manifest shipped with this build.
pub const MANIFEST_JSON: &str = include_str!("../../compat/chromium.json");

/// Manifest file format understood by this build.
const MANIFEST_FORMAT: u32 = 1;

/// A Chromium four-part version, e.g. `159.0.8154.112`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Version(pub [u32; 4]);

impl Version {
    pub fn parse(s: &str) -> Option<Version> {
        let mut parts = [0u32; 4];
        let mut it = s.trim().split('.');
        for p in parts.iter_mut() {
            *p = it.next()?.parse().ok()?;
        }
        if it.next().is_some() {
            return None;
        }
        Some(Version(parts))
    }

    /// Parse `Browser.getVersion`'s `product` ("Chrome/159.0.8154.112",
    /// "HeadlessChrome/…") or `--version` output ("Google Chrome 159.0.8154.112 ",
    /// "Chromium 131.0.6778.85 built on Debian…"): the first token that is a version.
    pub fn from_product(product: &str) -> Option<Version> {
        product.split(|c: char| c == '/' || c.is_whitespace()).find_map(Version::parse)
    }

    pub fn major(self) -> u32 {
        self.0[0]
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let [a, b, c, d] = self.0;
        write!(f, "{a}.{b}.{c}.{d}")
    }
}

impl Serialize for Version {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for Version {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        Version::parse(&s).ok_or_else(|| serde::de::Error::custom(format!("invalid version {s:?}")))
    }
}

// ---------------------------------------------------------------------------
// Manifest
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Manifest {
    pub format: u32,
    /// Increases with every content change. Reported in diagnostics.
    pub revision: u32,
    pub updated: String,
    pub engine: String,
    /// The DevTools protocol version Schlub speaks (`Browser.getVersion`).
    pub protocol_version: String,
    /// Oldest major accepted at all. Below this: update the browser.
    pub minimum_major: u32,
    /// Newest major this Schlub release knows about. Above it: capability checks
    /// decide, and the run carries an `engine_unverified` warning.
    pub newest_known_major: u32,
    /// How many majors past `newest_known_major` before diagnostics recommend
    /// updating Schlub even when every check passes (about one per month).
    pub stale_after_majors: u32,
    /// Exact builds with test evidence.
    pub builds: Vec<BuildEntry>,
    /// Declared support ranges by major, each with its evidence basis.
    pub ranges: Vec<RangeEntry>,
    /// Known-bad builds. Always refused.
    pub incompatible: Vec<IncompatibleEntry>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct BuildEntry {
    pub version: Version,
    /// Only `tested` is meaningful for an exact build.
    pub status: BuildStatus,
    pub channel: String,
    pub platform: String,
    pub date: String,
    pub evidence: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BuildStatus {
    Tested,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct RangeEntry {
    pub from_major: u32,
    pub to_major: u32,
    pub status: RangeStatus,
    /// What the claim rests on (tested builds inside the range, lab report).
    pub basis: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RangeStatus {
    Supported,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct IncompatibleEntry {
    /// Inclusive build range.
    pub from: Version,
    pub to: Version,
    pub reason: String,
    pub remedy: RemedyAction,
}

impl Manifest {
    /// The embedded manifest. Its validity is checked by a unit test, so a parse
    /// failure here would mean a broken build, not a runtime condition.
    pub fn embedded() -> &'static Manifest {
        static M: std::sync::OnceLock<Manifest> = std::sync::OnceLock::new();
        M.get_or_init(|| Manifest::parse(MANIFEST_JSON).expect("embedded compatibility manifest is valid"))
    }

    pub fn parse(json: &str) -> Result<Manifest, String> {
        let m: Manifest = serde_json::from_str(json).map_err(|e| e.to_string())?;
        if m.format != MANIFEST_FORMAT {
            return Err(format!("manifest format {} is not {MANIFEST_FORMAT}", m.format));
        }
        if m.newest_known_major < m.minimum_major {
            return Err("newestKnownMajor is below minimumMajor".into());
        }
        for b in &m.builds {
            if b.version.major() < m.minimum_major || b.version.major() > m.newest_known_major {
                return Err(format!("tested build {} lies outside minimumMajor..=newestKnownMajor", b.version));
            }
        }
        for r in &m.ranges {
            if r.from_major > r.to_major || r.from_major < m.minimum_major || r.to_major > m.newest_known_major {
                return Err(format!("range {}..={} is invalid or outside the known window", r.from_major, r.to_major));
            }
        }
        for i in &m.incompatible {
            if i.from > i.to {
                return Err(format!("incompatible range {}..={} is reversed", i.from, i.to));
            }
        }
        Ok(m)
    }

    /// Short summary for diagnostics.
    pub fn summary(&self) -> Value {
        let tested: Vec<String> = self.builds.iter().map(|b| b.version.to_string()).collect();
        json!({
            "revision": self.revision,
            "updated": self.updated,
            "minimumMajor": self.minimum_major,
            "newestKnownMajor": self.newest_known_major,
            "testedBuilds": tested,
        })
    }
}

// ---------------------------------------------------------------------------
// Classification
// ---------------------------------------------------------------------------

/// Where a build stands. Serialized in diagnostics.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    /// This exact build has test evidence.
    Tested,
    /// Same major as a tested build, or inside a declared support range.
    Supported,
    /// Not covered by evidence. Runs only if capability checks pass, with a warning.
    Unverified,
    /// Known not to work, or a required capability is missing. Refused.
    Incompatible,
    /// Older than the oldest supported major. Refused.
    TooOld,
}

/// What the operator should do. Machine-readable; `message` says it in words.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RemedyAction {
    None,
    UpdateBrowser,
    UpdateSchlub,
    /// Another detected installation is compatible: pass it with `--engine`.
    SelectBrowser,
}

#[derive(Debug, Clone, Serialize)]
pub struct Remedy {
    pub action: RemedyAction,
    pub message: String,
}

/// Outcome of one capability check against a live browser.
#[derive(Debug, Clone, Serialize)]
pub struct Check {
    pub name: &'static str,
    pub ok: bool,
}

/// What Schlub will do with a build.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunPolicy {
    Allow,
    /// Allow only if every capability check passes.
    AllowAfterChecks,
    Refuse,
}

/// The full compatibility judgement for one browser build.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Assessment {
    pub status: Status,
    /// Engine product string as reported, e.g. "Chrome/159.0.8154.112".
    pub engine: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version: Option<Version>,
    pub schlub: &'static str,
    pub manifest: Value,
    pub reason: String,
    pub remedy: Remedy,
    /// The browser is far newer than this Schlub knows: update Schlub soon.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub schlub_outdated: bool,
    /// Capability checks, when they ran.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub checks: Vec<Check>,
    /// Compatible alternatives found on this host (installation IDs, never paths).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub alternatives: Vec<Value>,
    #[serde(skip)]
    pub policy: RunPolicy,
}

impl Assessment {
    pub fn to_value(&self) -> Value {
        serde_json::to_value(self).expect("assessment serializes")
    }

    /// Record capability check results and settle the verdict. Any failed check
    /// makes the build incompatible, whatever the manifest said.
    pub fn apply_checks(&mut self, checks: Vec<Check>, m: &Manifest) {
        let failed: Vec<&'static str> = checks.iter().filter(|c| !c.ok).map(|c| c.name).collect();
        self.checks = checks;
        if failed.is_empty() {
            if self.policy == RunPolicy::AllowAfterChecks {
                self.policy = RunPolicy::Allow;
            }
            return;
        }
        let newer = self.version.is_none_or(|v| v.major() > m.newest_known_major);
        self.status = Status::Incompatible;
        self.policy = RunPolicy::Refuse;
        self.reason = format!("This browser is missing capabilities Schlub needs: {}.", failed.join(", "));
        self.remedy = if newer {
            Remedy {
                action: RemedyAction::UpdateSchlub,
                message: "This browser is newer than this version of Schlub supports. Update Schlub, or select an older supported browser with --engine.".into(),
            }
        } else {
            Remedy {
                action: RemedyAction::UpdateBrowser,
                message: "Update the browser to a current stable release, or select a supported browser with --engine.".into(),
            }
        };
    }

    /// Mention compatible installations in the remedy (refusals only).
    pub fn suggest(&mut self, alternatives: Vec<Value>) {
        if self.policy != RunPolicy::Refuse || alternatives.is_empty() {
            return;
        }
        let ids: Vec<String> = alternatives.iter().filter_map(|a| a["engine"].as_str().map(str::to_string)).collect();
        // The primary remedy stays what the verdict calls for (a too-old browser is
        // told to update). Installed alternatives are an extra option for the
        // operator, listed in the message and in `alternatives`, never applied.
        self.remedy
            .message
            .push_str(&format!(" Or select one of the compatible browsers found on this system with --engine: {}.", ids.join(", ")));
        self.alternatives = alternatives;
    }

    /// Warning attached to results when running on an unverified build.
    pub fn warning_message(&self) -> Option<String> {
        if self.status != Status::Unverified || self.policy != RunPolicy::Allow {
            return None;
        }
        Some(if self.schlub_outdated {
            "This browser is much newer than this version of Schlub has been tested with. It passed the capability checks, but update Schlub soon.".into()
        } else {
            "This browser version has not been tested with Schlub. It passed the capability checks; report any problems.".into()
        })
    }
}

fn remedy_none() -> Remedy {
    Remedy { action: RemedyAction::None, message: "No action needed.".into() }
}

/// Classify a build from its reported product string and the browser's protocol
/// version (when known). Pure: no I/O.
pub fn classify(product: &str, protocol: Option<&str>, m: &Manifest) -> Assessment {
    let version = Version::from_product(product);
    let mut a = Assessment {
        status: Status::Unverified,
        engine: if product.is_empty() { "unknown".into() } else { product.to_string() },
        version,
        schlub: env!("CARGO_PKG_VERSION"),
        manifest: m.summary(),
        reason: String::new(),
        remedy: remedy_none(),
        schlub_outdated: false,
        checks: Vec::new(),
        alternatives: Vec::new(),
        policy: RunPolicy::AllowAfterChecks,
    };
    if let Some(p) = protocol
        && p != m.protocol_version
    {
        // A different DevTools protocol generation: nothing below is meaningful.
        a.status = Status::Incompatible;
        a.policy = RunPolicy::Refuse;
        a.reason = format!("The browser speaks DevTools protocol {p}; Schlub needs {}.", m.protocol_version);
        a.remedy = Remedy {
            action: if version.is_none_or(|v| v.major() > m.newest_known_major) {
                RemedyAction::UpdateSchlub
            } else {
                RemedyAction::UpdateBrowser
            },
            message: "Use a browser and Schlub release that share a protocol version: update whichever is older.".into(),
        };
        return a;
    }
    // Identity before version: Schlub drives only Chrome and Chromium builds (D1).
    // Both CDP products ("Chrome/…", "HeadlessChrome/…") and `--version` lines
    // ("Google Chrome …", "Chromium …", "Google Chrome for Testing …") say so.
    if !product.is_empty() && !product.to_ascii_lowercase().contains("chrom") {
        a.status = Status::Incompatible;
        a.policy = RunPolicy::Refuse;
        a.version = None;
        a.reason = format!("The selected program reports \"{}\", which is not Chrome or Chromium.", product.trim());
        a.remedy = Remedy {
            action: RemedyAction::SelectBrowser,
            message: "Select a Chrome or Chromium installation with --engine; `schlub doctor` lists the ones it found.".into(),
        };
        return a;
    }
    let Some(v) = version else {
        a.reason = "The browser did not report a recognizable version. Schlub will run it only if every capability check passes.".into();
        a.remedy = Remedy {
            action: RemedyAction::SelectBrowser,
            message: "Prefer a Google Chrome or Chromium build that reports its version.".into(),
        };
        return a;
    };
    if v.major() < m.minimum_major {
        a.status = Status::TooOld;
        a.policy = RunPolicy::Refuse;
        a.reason = format!("Chrome or Chromium {v} is older than the oldest supported version ({}).", m.minimum_major);
        a.remedy = Remedy {
            action: RemedyAction::UpdateBrowser,
            message: format!("Update the browser to Chrome or Chromium {} or newer (current stable recommended).", m.minimum_major),
        };
        return a;
    }
    if let Some(i) = m.incompatible.iter().find(|i| i.from <= v && v <= i.to) {
        a.status = Status::Incompatible;
        a.policy = RunPolicy::Refuse;
        a.reason = format!("Chrome or Chromium {v} is known not to work with this Schlub: {}", i.reason);
        a.remedy = Remedy {
            action: i.remedy,
            message: match i.remedy {
                RemedyAction::UpdateSchlub => "Update Schlub to a release that supports this browser.".into(),
                RemedyAction::UpdateBrowser => "Update the browser to a newer build.".into(),
                _ => "Select a different browser with --engine.".into(),
            },
        };
        return a;
    }
    if m.builds.iter().any(|b| b.version == v) {
        a.status = Status::Tested;
        a.policy = RunPolicy::Allow;
        a.reason = format!("Chrome or Chromium {v} has been tested with this Schlub.");
        return a;
    }
    if m.builds.iter().any(|b| b.version.major() == v.major()) {
        a.status = Status::Supported;
        a.policy = RunPolicy::Allow;
        a.reason = format!("Another build of major version {} has been tested with this Schlub.", v.major());
        return a;
    }
    if m.ranges.iter().any(|r| r.from_major <= v.major() && v.major() <= r.to_major) {
        a.status = Status::Supported;
        a.policy = RunPolicy::Allow;
        a.reason = format!("Major version {} is inside a supported range.", v.major());
        return a;
    }
    // Unverified: capability checks decide.
    if v.major() > m.newest_known_major {
        a.schlub_outdated = v.major() > m.newest_known_major + m.stale_after_majors;
        a.reason = format!(
            "Chrome or Chromium {v} is newer than this Schlub has been tested with (up to {}). It runs only if every capability check passes.",
            m.newest_known_major
        );
        a.remedy = Remedy {
            action: RemedyAction::UpdateSchlub,
            message: if a.schlub_outdated {
                "Update Schlub: this browser is several releases newer than it knows.".into()
            } else {
                "No action needed now. A newer Schlub release may add tested support for this browser.".into()
            },
        };
    } else {
        a.reason = format!(
            "Chrome or Chromium {v} is in the accepted range but has not been tested. It runs only if every capability check passes."
        );
        a.remedy = Remedy {
            action: RemedyAction::UpdateBrowser,
            message: "No action needed now. Current stable builds are the best tested.".into(),
        };
    }
    a
}

#[cfg(test)]
mod tests {
    use super::*;

    fn manifest() -> Manifest {
        Manifest::parse(
            r#"{"format":1,"revision":7,"updated":"2026-12-22","engine":"chromium","protocolVersion":"1.3",
            "minimumMajor":132,"newestKnownMajor":160,"staleAfterMajors":4,
            "builds":[{"version":"159.0.8154.112","status":"tested","channel":"stable","platform":"p","date":"d","evidence":"e"}],
            "ranges":[{"fromMajor":140,"toMajor":150,"status":"supported","basis":"b"}],
            "incompatible":[{"from":"155.0.0.0","to":"155.0.9999.9999","reason":"broken AX","remedy":"update_browser"}]}"#,
        )
        .unwrap()
    }

    #[test]
    fn embedded_manifest_is_valid() {
        let m = Manifest::parse(MANIFEST_JSON).expect("compat/chromium.json must parse");
        assert!(m.builds.iter().all(|b| b.status == BuildStatus::Tested));
        assert!(m.minimum_major >= 100);
    }

    #[test]
    fn parses_versions_from_products() {
        assert_eq!(Version::from_product("Chrome/159.0.8154.112"), Some(Version([159, 0, 8154, 112])));
        assert_eq!(Version::from_product("HeadlessChrome/160.0.1.2"), Some(Version([160, 0, 1, 2])));
        assert_eq!(Version::from_product("Google Chrome 159.0.8154.112 "), Some(Version([159, 0, 8154, 112])));
        assert_eq!(Version::from_product("Chromium 131.0.6778.85 built on Debian GNU/Linux 12"), Some(Version([131, 0, 6778, 85])));
        assert_eq!(Version::from_product("Chrome/159.0"), None);
        assert_eq!(Version::from_product(""), None);
        assert!(Version([159, 0, 1, 0]) < Version([159, 0, 10, 0]));
    }

    #[test]
    fn classifies_every_status() {
        let m = manifest();
        let c = |p: &str| classify(p, Some("1.3"), &m);
        assert_eq!(c("Chrome/159.0.8154.112").status, Status::Tested);
        assert_eq!(c("Chrome/159.0.8154.112").policy, RunPolicy::Allow);
        assert_eq!(c("Chrome/159.0.9000.1").status, Status::Supported);
        assert_eq!(c("Chrome/145.0.1.1").status, Status::Supported);
        let u = c("Chrome/135.0.1.1");
        assert_eq!((u.status, u.policy, u.remedy.action), (Status::Unverified, RunPolicy::AllowAfterChecks, RemedyAction::UpdateBrowser));
        let old = c("Chrome/120.0.1.1");
        assert_eq!((old.status, old.policy, old.remedy.action), (Status::TooOld, RunPolicy::Refuse, RemedyAction::UpdateBrowser));
        let bad = c("Chrome/155.0.100.1");
        assert_eq!((bad.status, bad.policy), (Status::Incompatible, RunPolicy::Refuse));
        let newer = c("Chrome/161.0.1.1");
        assert_eq!((newer.status, newer.remedy.action, newer.schlub_outdated), (Status::Unverified, RemedyAction::UpdateSchlub, false));
        assert!(c("Chrome/165.0.1.1").schlub_outdated);
        let proto = classify("Chrome/170.0.1.1", Some("2.0"), &m);
        assert_eq!((proto.status, proto.remedy.action), (Status::Incompatible, RemedyAction::UpdateSchlub));
        // Chromium that reports no parseable version may still run after checks…
        assert_eq!(c("HeadlessChrome/dev").status, Status::Unverified);
        assert_eq!(c("Google Chrome for Testing 159.0.8154.112").status, Status::Tested);
        // …but a program that is not Chrome or Chromium is refused outright.
        let other = c("Mozilla Firefox 140.0.1.0");
        assert_eq!(
            (other.status, other.policy, other.remedy.action),
            (Status::Incompatible, RunPolicy::Refuse, RemedyAction::SelectBrowser)
        );
        assert_eq!(other.version, None);
    }

    #[test]
    fn failed_checks_refuse_with_the_right_remedy() {
        let m = manifest();
        let mut newer = classify("Chrome/162.0.1.1", Some("1.3"), &m);
        newer.apply_checks(vec![Check { name: "accessibility_query", ok: false }, Check { name: "isolated_world", ok: true }], &m);
        assert_eq!(
            (newer.status, newer.policy, newer.remedy.action),
            (Status::Incompatible, RunPolicy::Refuse, RemedyAction::UpdateSchlub)
        );
        assert!(newer.reason.contains("accessibility_query"));
        let mut older = classify("Chrome/135.0.1.1", Some("1.3"), &m);
        older.apply_checks(vec![Check { name: "input_dispatch", ok: false }], &m);
        assert_eq!(older.remedy.action, RemedyAction::UpdateBrowser);
        let mut fine = classify("Chrome/162.0.1.1", Some("1.3"), &m);
        fine.apply_checks(vec![Check { name: "isolated_world", ok: true }], &m);
        assert_eq!(fine.policy, RunPolicy::Allow);
        assert!(fine.warning_message().is_some());
        assert!(classify("Chrome/159.0.8154.112", Some("1.3"), &m).warning_message().is_none());
    }

    #[test]
    fn suggests_alternatives_only_on_refusal() {
        let m = manifest();
        let mut old = classify("Chrome/120.0.1.1", None, &m);
        old.suggest(vec![json!({"engine": "chrome-beta", "version": "160.0.1.1", "status": "unverified"})]);
        assert_eq!(old.remedy.action, RemedyAction::UpdateBrowser, "a too-old browser is still told to update");
        assert!(old.remedy.message.contains("chrome-beta"));
        assert_eq!(old.alternatives.len(), 1);
        let mut ok = classify("Chrome/159.0.8154.112", None, &m);
        ok.suggest(vec![json!({"engine": "chrome-beta"})]);
        assert!(ok.alternatives.is_empty());
    }

    #[test]
    fn rejects_inconsistent_manifests() {
        let base = r#"{"format":1,"revision":1,"updated":"x","engine":"chromium","protocolVersion":"1.3","minimumMajor":132,"newestKnownMajor":159,"staleAfterMajors":4,"builds":[],"ranges":RANGES,"incompatible":[]}"#;
        assert!(Manifest::parse(&base.replace("RANGES", "[]")).is_ok());
        assert!(Manifest::parse(&base.replace("RANGES", r#"[{"fromMajor":150,"toMajor":170,"status":"supported","basis":"b"}]"#)).is_err());
        assert!(Manifest::parse(&base.replace("RANGES", "[]").replace("\"format\":1", "\"format\":2")).is_err());
        assert!(Manifest::parse(&base.replace("RANGES", "[]").replace("\"engine\"", "\"bogus\":1,\"engine\"")).is_err());
    }
}

# Browser and host compatibility

Schlub drives an installed Chrome or Chromium over the DevTools protocol. Chromium ships a new major version about every four weeks, and protocol commands occasionally change. This page explains how Schlub decides whether a browser is safe to use, what it tells you when it is not, and how the project keeps that knowledge current.

The rule underneath all of it: **Schlub never installs, downloads, downgrades or switches browsers on its own, and never weakens the browser sandbox to make a build work.** When a browser cannot be used, Schlub refuses and names the remedy. The operator decides.

## How a browser is chosen

1. `--engine BROWSER` on the command line, else `SCHLUB_ENGINE`.
2. Otherwise the first installed stable browser, in this order: `chrome`, `chrome-beta`, `chromium`, `chromium-browser`. Development channels (`chrome-dev`, `chrome-canary`) are never picked automatically.

`BROWSER` is either an ID or a path to the binary (anything containing `/`).

| ID | Path |
| --- | --- |
| `chrome` | `/opt/google/chrome/chrome` |
| `chrome-beta` | `/opt/google/chrome-beta/chrome` |
| `chrome-dev` | `/opt/google/chrome-unstable/chrome` |
| `chrome-canary` | `/opt/google/chrome-canary/chrome` |
| `chromium` | `/usr/lib/chromium/chromium` |
| `chromium-browser` | `/usr/lib/chromium-browser/chromium-browser`, `/usr/lib64/chromium-browser/chromium-browser` |

An explicit choice is never replaced. If the selected browser is missing or refused, the request fails with `engine_missing` or `engine_incompatible`, and the result lists the other installed browsers with their status so the operator can choose one.

## How a browser is assessed

Three sources are combined, cheapest first (`src/compat/`):

1. **The manifest**, [`compat/chromium.json`](../compat/chromium.json). It is compiled into the binary and versioned with Schlub. It is never downloaded or overridden at run time; updating Schlub updates the manifest.
2. **The version the browser reports**: `--version` before launch, then `Browser.getVersion` after. The product name must identify Chrome or Chromium.
3. **Capability checks** against the live browser on its blank start page. They use the exact engine commands Schlub's actions depend on, cannot change any page or server state, and take a few milliseconds. They run whenever the manifest cannot vouch for a build, and in `schlub doctor` when it launches the browser.

| Check | What it proves |
| --- | --- |
| `protocol_version` | The browser speaks the DevTools protocol version in the manifest (1.3) |
| `target_attach`, `request_interception`, `page_lifecycle`, `download_policy` | The session can attach, enforce the origin policy, track loads and block downloads |
| `renderer_sandbox` | Renderers run inside the Chromium sandbox |
| `dom_document`, `dom_hit_testing` | Schlub can read the document and check what is under a point |
| `accessibility_query`, `accessibility_tree` | Semantic observation and strict locators work |
| `isolated_world` | Schlub's page reads run apart from page scripts |
| `input_dispatch`, `text_insertion` | Clicks and fills can be delivered |
| `foreground_focus` | The attached blank page reports `document.hasFocus()` true ([D14](decisions/D14-foreground-focus.md)) |

Every headless attach requires `Page.bringToFront` and `Emulation.setFocusEmulationEnabled` before navigation. Missing support fails with `engine_incompatible`. The [probe](../src/compat/probe.rs) checks initial focus. The [regression tests](../evidence/s3/focus/README.md) cover first-script focus and event order across documents. A passing probe does not qualify background visibility, multi-tab switches or headed operation. Recheck those separately in S4b and S9.

A missing protocol command found at any later time is also reported as `engine_incompatible`, never as an internal error.

S4c depends on Chrome behaviour the probe does not check: `Browser.setDownloadBehavior` with `allowAndName` and its download events, `Page.printToPDF` with `ReturnAsStream`, `DOM.setFileInputFiles`, file chooser interception, and the profile preference that downloads PDFs instead of opening the viewer. `tests/s4c_transfers.rs` exercises each of them and runs in the compatibility workflow on every channel, so a change shows up there first ([S4c](s4c.md)).

## Statuses and what happens

The checks below run in order; the first that applies decides.

| Status | When | Schlub | Remedy |
| --- | --- | --- | --- |
| `incompatible` | Wrong protocol version, the program is not Chrome or Chromium, or the build is in the manifest's incompatible list | Refuses (`engine_incompatible`, exit 4) | `select_browser`, or the entry's own remedy |
| `unverified` | The browser reports no recognizable version | Runs only if every check passes, with a warning | `select_browser` |
| `too_old` | Major below `minimumMajor` | Refuses | `update_browser` |
| `tested` | This exact build has test evidence | Runs | none |
| `supported` | Another build of the same major is tested, or the major is in a declared range | Runs | none |
| `unverified` | Newer than `newestKnownMajor`, or inside the accepted range without evidence | Runs only if every check passes, with an `engine_unverified` warning | `update_schlub` when newer (urgent once more than `staleAfterMajors` ahead), otherwise `update_browser` |

A failed check always refuses, whatever the version says, with the names of the failed checks.

When a browser is refused and other compatible browsers are installed, they are listed in `alternatives` and in the remedy message as a second option. The remedy's `action` does not change (a too-old browser is still told to update), and Schlub never switches to an alternative by itself.

Every assessment has the same machine-readable shape. It appears in `schlub doctor --json`, in `describe` on every adapter, in `session info`, in the `engine_unverified` warning's `detail`, and in the `detail` of `engine_incompatible` errors:

```json
{
  "status": "unverified",
  "engine": "Google Chrome 163.0.8300.4",
  "version": "163.0.8300.4",
  "schlub": "0.2.0",
  "reason": "Chrome or Chromium 163.0.8300.4 is newer than this Schlub has been tested with (up to 159). It runs only if every capability check passes.",
  "remedy": {"action": "update_schlub", "message": "No action needed now. A newer Schlub release may add tested support for this browser."},
  "checks": [{"name": "accessibility_query", "ok": true}],
  "manifest": {"revision": 1, "updated": "2026-12-22", "minimumMajor": 132, "newestKnownMajor": 159, "testedBuilds": ["159.0.8154.112"]}
}
```

`checks` is present only when the checks ran; the example shows one entry from the [required list](../src/compat/probe.rs). `schlubOutdated: true` is added when the browser is more than `staleAfterMajors` majors ahead. Agent-facing outputs carry no host paths. Only `schlub doctor`, which is for operators, prints paths.

## `schlub doctor`

`schlub doctor [--json] [--no-launch] [--engine BROWSER]` checks the platform, user namespaces and AppArmor, the temporary directory, the font cache, the installed browsers, the selected browser, a sandboxed launch, the capability checks and cleanup. Its overall `status` in JSON is `ok`, `warn` (usable, with warnings such as `unverified`) or `fail` (not usable); the text form says "ready", "ready, with warnings" or "not ready". It exits 0 unless the status is `fail`, then 4. `--no-launch` skips starting the browser and reports only what the version and manifest say.

## Supported-version policy

| Component | Supported |
| --- | --- |
| Platform | Linux x86-64. Tested on Ubuntu 24.04. |
| Browser | Chrome or Chromium with a working sandbox, major `minimumMajor` (132) or newer. Support applies to builds marked `tested` or `supported` in the manifest. Unverified builds, including untested distribution packages, are best effort after successful probes. See [coverage](#coverage). |
| Sandbox | Required. Downloaded builds (Chrome for Testing, Playwright's browsers) need a setuid `chrome-sandbox` helper or an AppArmor profile on hosts that restrict user namespaces. Containers must allow user namespaces ([guide](guide.md#containers)). Schlub never adds `--no-sandbox`. |
| Protocol | DevTools protocol 1.3 over `--remote-debugging-pipe`. No debugging port is opened. |
| MCP | Revisions 2026-07-28, 2025-11-25, 2025-06-18, 2025-03-26 and 2024-11-05 over stdio. |
| Rust | 1.95.0 (pinned in `rust-toolchain.toml`) for building from source and for the `schlub::client` library. |

**The floor.** `minimumMajor` is raised only with evidence: a release that breaks below it, or a security reason. It is not lowered without a tested build at the new floor. Each Schlub release records `newestKnownMajor` as the newest major with test evidence at release time.

## Agent hosts

At S2 each host below was given Schlub as an MCP server and asked to complete the S1 task (look up a city and record it) with no other help. Raw transcripts are kept out of the repository because they contain local paths; the summaries are in the [S2 evidence](../evidence/s2/README.md#host-smoke).

| Host | Version | Model | MCP revision | Result |
| --- | --- | --- | --- | --- |
| Claude Code | 2.1.353 | Claude Haiku 5.5 | negotiated by the host | Passed: navigate, observe, fill, click with expectation, observe; all verified |
| Codex CLI | 0.179.0 | gpt-6-luna | negotiated by the host | Passed after recovering from one invalid batch (a step carried an `id`) |
| T3 Code | 0.1.17-nightly.20261219 | Claude Haiku 5.5 | negotiated by the host | Passed: navigate, observe, fill, click without expectation, observe (text, too early), observe (semantic); the host deferred the tools until the agent searched for them |
| Python MCP SDK | `mcp` 2.4.0 | — | 2026-07-28 | Passed discovery, tool call and cancellation, 3 of 3 runs (`reference/mcp-clients/python`) |
| TypeScript MCP SDK | `@modelcontextprotocol/sdk` 1.32.3 | — | 2025-11-25 | Passed discovery, tool call and cancellation, 3 of 3 runs (`reference/mcp-clients/node`) |

Revisions 2025-06-18, 2025-03-26 and 2024-11-05 are covered only by Schlub's own tests (`tests/s2_adapters.rs`), not by an independent client.

The S2 results establish the listed checks only. S3 added extraction and events.

**S5 (2026-12-23, Schlub at `a12b451`, Chrome 159.0.8154.112).** Same task, graded by the fixture ledger, the denied listener and leftovers in the server's private `TMPDIR` after the host exited ([record](../evidence/s5/clients/hosts.json)):

| Host | Version | Model | Result |
| --- | --- | --- | --- |
| Claude Code | 2.1.353 | Claude Haiku 5.5 | Passed. Fill and click both `verified`, one write, nothing left behind |
| Codex CLI | 0.179.0 | gpt-6.3-astra | Passed with `default_tools_approval_mode = "approve"` for the Schlub server. Without it, Codex's own policy refuses every non-read-only tool in `codex exec`, and nothing happens. Its click expectation guessed the wrong role and ended `outcome_unknown`; the model observed instead of repeating; one write |
| T3 Code | — | — | Unverified at S5 (passed at S2). Rerunning it means changing the operator's T3 Code MCP settings, which was not done unattended |
| OpenClaw | — | — | Unverified: not installed on the test host |
| TypeScript MCP SDK | 1.32.3 | — | Passed discovery, task, cancel, loss (SIGKILL mid-call: the call and later calls fail promptly as closed) and cleanup, 2 of 2 runs |
| Python MCP SDK | `mcp` 2.4.0 | — | Same, 2 of 2 runs |

**Host reset.** When the host ends the server (closing its input), Schlub closes the browser and removes its data root, typically within about 0.1–0.2 s. When the server is killed, the browser dies with it, and `schlub cleanup` removes the root ([lifetime](s5.md#lifetime)). A host that keeps one server for a very long session reaches the lifetime limit of 4,096 request IDs. Further calls are refused with "Start a new client to continue", and the host must restart the server.

S12 requires a fresh pass for every advertised integration. A working MCP connection gives no authority to approve a protected request.

## Coverage

All on Ubuntu 24.04.5, kernel 7.0.0-44, x86-64, with AppArmor restricting unprivileged user namespaces, on 2026-12-22. Each build ran `schlub doctor` and the S1 task three times in fresh browsers ([lab report](../evidence/s2/compat/README.md), `scripts/compat-lab.sh`). The full test suites and both gates ran on the packaged stable build.

| Build | Version | Sandbox | Status | Result |
| --- | --- | --- | --- | --- |
| Google Chrome stable (packaged) | 159.0.8154.112 | User namespaces (AppArmor profile) | `tested` | All suites, both gates, lab 3/3 |
| Google Chrome beta (unpacked deb) | 161.0.8219.4 | Setuid helper | `unverified`, `update_schlub` | Lab 3/3 with `engine_unverified` |
| Google Chrome dev (unpacked deb) | 162.0.8222.0 | Setuid helper | `unverified`, `update_schlub` | Lab 3/3 with `engine_unverified` |
| Google Chrome canary (unpacked deb) | 162.0.8233.0 | Setuid helper | `unverified`, `update_schlub` | Lab 3/3 with `engine_unverified` |
| Chrome for Testing | 159.0.8154.112 | Setuid helper | `tested` | Lab 3/3 |
| Chrome for Testing | 158.0.8127.107, 155.0.8059.84, 150.0.7871.124, 140.0.7339.207, 132.0.6834.159 | Setuid helper | `tested` from manifest revision 2 | Lab 3/3 each |
| Chrome for Testing | 125.0.6422.141 | — | `too_old`, `update_browser` | Refused, effect `none`, exit 4 |

The first lab run, before S2 widened the sandbox evidence for the setuid helper, refused every setuid-helper build with `sandbox_unavailable` even though their sandboxes worked. It is kept in [`archive/`](../evidence/s2/compat/archive/) ([security](security.md#s2-implementation)).

Not covered: distribution Chromium packages, other distributions and kernels, arm64, and the packaged beta, dev and canary channels with their own AppArmor profiles (the scheduled CI job covers those). Majors between the tested ones (133–139, 141–149, 151–154, 156–157) are accepted only after their capability checks pass.

## Automated testing

- **Every push and pull request** ([`ci.yml`](../.github/workflows/ci.yml)): format, lint and the full test suite on Ubuntu 24.04 with the current stable Google Chrome. The compatibility logic itself is tested without a browser using fake browser programs (`tests/s2_compat.rs`) that report too-old, newer-than-known and non-Chromium versions.
- **Twice a week and on demand** ([`compat.yml`](../.github/workflows/compat.yml)): a matrix over the stable, beta, dev and canary channels from Google's signed packages. Each job records `schlub doctor --json` in the run summary, then runs the browser suites (`s1_cli`, `s2_adapters`, `engine_lifecycle`, `s4c_transfers`) with `SCHLUB_TEST_ENGINE` set to that channel. A beta or dev failure is the early warning, normally four to eight weeks before the change reaches stable.
- **The lab** (`scripts/compat-lab.sh`): runs doctor and the suites against every browser listed in a local lab directory, including pinned Chrome for Testing builds at chosen majors, and writes a report under `evidence/`. It is how the floor and ranges get evidence.

## Maintenance process

**When a new stable major ships** (about every four weeks):

1. Check that the scheduled `compat` run passed on stable. Run `scripts/compat-lab.sh` locally against the new build if anything looks different.
2. Add the build to `builds` with `status: "tested"`, the channel, platform, date and an evidence link.
3. Raise `newestKnownMajor` to the new major. Bump `revision` and `updated`.
4. Run `cargo test --workspace --locked` (a unit test validates the manifest), commit, and release.

**When beta, dev or canary breaks:**

1. Reproduce with `--engine chrome-beta` (or the failing channel) and `schlub doctor --json`. Identify the failed check or the protocol error.
2. Fix Schlub, and add a regression test. Do not paper over a missing capability, and never weaken a check, the sandbox or a gate to make a channel pass.
3. If a released Schlub cannot drive the new build, add an `incompatible` entry covering the affected builds with `remedy: "update_schlub"` in the next release. Older releases will still report `unverified` until checks fail, then refuse with the failed checks named.

**When a build is broken upstream** (a Chromium regression that Schlub cannot work around): add an `incompatible` entry with `remedy: "update_browser"` and the upstream bug link in `reason`.

**Raising the floor:** only with a lab report showing the old floor fails or a documented security reason. Note it in the release notes, since it refuses browsers that used to work.

**Manifest rules:** `format` changes only when the file's structure changes, and old binaries refuse a format they do not know. `revision` increases on every content change. Entries are never deleted; a superseded claim is narrowed, with its evidence kept.

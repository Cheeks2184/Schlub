# Evidence and competitive position

Scope review, 2026-12-22. Sources below describe upstream behavior and design. They may change as upstream projects evolve. This review used existing [pinned measurements](comparison.md) plus upstream documentation. No new binary comparisons were run. Before comparing, record immutable revisions, configuration and the license files of each component used. Treat advertised speedups and success rates as hypotheses.

## Where existing tools already win

| Project and primary source | What to learn or reuse | Implication for Schlub |
| --- | --- | --- |
| [Vercel agent-browser](https://github.com/vercel-labs/agent-browser) · [sessions](https://agent-browser.dev/sessions) | Native Rust CLI, per-session daemon driving CDP, compact interactive snapshots, refs and semantic locators. Its scope already extends to authentication, state and debugging. | Closest baseline. Rust, short refs and persistence alone are a weak reason to start another project. Benchmark the entire observe–act–verify loop. Compare or contribute upstream if a thin adapter meets the same isolation and evidence requirements. |
| [Playwright MCP](https://github.com/microsoft/playwright-mcp) · [CLI](https://github.com/microsoft/playwright-cli) | Accessibility-first snapshots, optional capability groups, isolated or persistent browsing and mature multi-engine automation. Upstream also recommends CLI workflows for coding agents with shell access. | Keep both paths first-class. Compare tool-list and history costs with shell and MCP clients separately. Use [actionability](https://playwright.dev/docs/actionability) and [locator strictness](https://playwright.dev/docs/locators) as behavioral references. A server exposing powerful tools is no isolation boundary. |
| [Browser Use](https://github.com/browser-use/browser-use) | Python automation and agent workflows, persistent execution and CDP, with local and managed options. General computation helps with open-ended transformations. | Keep reasoning and unrestricted Python with the caller. Compare the control layer separately from a complete agent with different prompts, models or hosting. |
| [Stagehand](https://github.com/browserbase/stagehand) | Combines conventional browser automation with model-directed observation, actions and schema extraction. Supports local use and managed infrastructure. | Borrow the separation of observation, action and extraction. Require explicit selectors and typed transforms in core. Semantic repair and interpretation cost inference and may change intent. |
| [Chrome DevTools MCP](https://github.com/ChromeDevTools/chrome-devtools-mcp) | Puppeteer-based browser control plus console, network and performance traces. Documents usage statistics and external performance lookups with opt-outs. | Strong developer baseline. Offer bounded diagnostics separately. No outbound analytics, automatic external enrichment or general debug channel in Schlub. |
| [PinchTab](https://github.com/pinchtab/pinchtab) · [Browserless](https://github.com/browserless/browserless) | Multi-instance management, self-hosted infrastructure, concurrency management and queueing. | Study operator workflows and compare equal quotas. Avoid a mandatory fleet, dashboard or public browser-control endpoint. |
| [Lightpanda](https://github.com/lightpanda-io/browser) · [Servo](https://github.com/servo/servo) | Alternative headless or embeddable engines have different compatibility and resource envelopes. | Useful research comparators for read-only work. Engine substitution changes the thing being inspected in frontend tests. Never silently replay a task on a different engine. |

The strongest case for Schlub is **a verifiable result per turn, bounded visual evidence and a privilege boundary that survives a compromised agent**. These are design goals. A competing project may already cover individual pieces. S2 inventoried pinned baselines. At S5 and S7 publish which user tasks actually benefit. If task success and cost are equivalent, narrow differentiation to proven benefits, document tradeoffs and reconsider duplicated maintenance.

## What changes after S3

These are observations from upstream documentation, distinct from the versions measured in S2. Recheck them at adoption.

- [Playwright CLI](https://github.com/microsoft/playwright-cli#snapshots) already exposes snapshot revisions and changes. [Playwright MCP](https://github.com/microsoft/playwright-mcp) distinguishes interactive sessions from shell workflows. [Actionability checks](https://playwright.dev/docs/actionability) already cover stability and hit testing. Compare exact filtered reconstruction, uncertain-effect recovery and total turns on the same task. Merely shipping a diff or auto-wait is weak differentiation.
- [Agent-browser sessions](https://agent-browser.dev/sessions) illustrate the genuine advantage of state between shell invocations, plus daemon limits, relaunch and restoration rules. First measure how often keeping stdio open fails the user. [Playwright's authentication guidance](https://playwright.dev/docs/auth) highlights the impersonation risk of saved state. A disposable session is a useful default even when a caller asks for convenience.
- [OpenClaw](https://docs.openclaw.ai/tools/mcp) accepts local stdio commands. Its [configuration](https://docs.openclaw.ai/gateway/config-extensions) documents host-managed process lifetime. Register Schlub where work executes, test loss on session reset and avoid duplicating host routing. This is a candidate integration. [S2 host evidence](compatibility.md#agent-hosts) covers three other hosts.
- [MCP elicitation](https://modelcontextprotocol.io/specification/2025-11-25/client/elicitation) separates URL acceptance from completion. Reuse optional UX where supported. It supplies no proof that a different actor approved a specific browser effect. Keep the [operator exchange](intervention.md) independent of MCP versions and notification channels.

## Engine choices

[Unified headless Chrome](https://developer.chrome.com/docs/chromium/headless) shares the regular browser implementation and creates platform windows without showing them. From Chrome 132 the old implementation is a separate binary. [Headless shell](https://developer.chrome.com/docs/automation-and-testing/headless-chrome-shell) wraps the content layer with fewer platform dependencies. A separate shell trial is deferred unless matched workload data justifies another engine target. Fewer dependencies establish neither rendering equivalence nor a specific speedup.

Use the full browser by default. Compare matching builds using navigation, PDF, popup, media, fonts, accessibility tree, worker, focus, input and pixel fixtures. Record missing features per build. A selectable shell preset needs a repeatable benefit and full coverage for its advertised subset. Do not carry patches to Chromium. Prefer reproducible upstream bug reports. Use [Chrome for Testing](https://developer.chrome.com/blog/chrome-for-testing/) for versioned test binaries where available. Pinning test builds does not patch deployments. Treat distro Chromium as a separate tested product.

## Rust control options

| Candidate | Evidence and evaluation |
| --- | --- |
| Direct CDP over private inherited pipes | Chromium has a [pipe handler](https://chromium.googlesource.com/chromium/src/+/main/content/browser/devtools/devtools_pipe_handler.cc). Own a small set of typed requests and responses, tolerate new fields, and fixture-test against [upstream definitions](https://github.com/ChromeDevTools/devtools-protocol). This gives precise cancellation, redaction and queue control at the cost of tracking protocol changes, process launch and event ordering. |
| [chromiumoxide](https://docs.rs/chromiumoxide/latest/chromiumoxide/) | Async client, continuously polled handler, generated CDP types and independent generator. Good reference or reusable bindings. Assess build time, memory, drift and whether its transport can meet the private-pipe and bounded-event requirements without a fork. Its WebSocket example is insufficient evidence of pipe support. |
| [headless_chrome](https://github.com/rust-headless-chrome/rust-headless-chrome) | High-level Rust API, synchronous-looking tab operations and familiar Puppeteer concepts. Assess blocking isolation, cancellation and low-level event access before considering reuse. |
| [chromist](https://docs.rs/chromist/latest/src/chromist/browser/config.rs.html) · [fluxwright-cdp](https://docs.rs/fluxwright-cdp/latest/fluxwright_cdp/struct.Connection.html) · [rho-browser](https://docs.rs/rho-browser/latest/rho_browser/) · [ssoxy-cdp](https://docs.rs/ssoxy-cdp/latest/ssoxy_cdp/) | Existing pipe options range from launchers to an owned-FD connection. Check actual crate releases, browser choice, unsafe surface, limits, event loss, default flags, dependency health and license. Documentation alone cannot establish safe lifecycle handling. |
| [Fantoccini](https://github.com/jonhoo/fantoccini) and [WebDriver BiDi](https://www.w3.org/TR/webdriver-bidi/) | WebDriver has portable primitives. Driver setup adds a process in typical deployments. BiDi is the standards path for bidirectional automation. Revisit for a second engine or if it meets the required Chromium inspection and input matrix. |
| [Playwright](https://playwright.dev/docs/browsers) or [Puppeteer](https://github.com/puppeteer/puppeteer) driver | Reuse mature orchestration in the test harness. A sidecar adds packaging and another lifecycle, but may beat custom waits on reliability. Keep as a documented alternative if the compatibility gate fails. |

## Reuse policy

Start from behavior and public protocols. Prefer maintained libraries behind private adapters when they meet hard requirements. Confirm license and notice obligations against exact artifacts before vendoring, including generated code, fonts, test data, browser distributions and optional analysis engines. The [CDP definitions](https://github.com/ChromeDevTools/devtools-protocol/blob/master/LICENSE) carry BSD terms. Playwright MCP and agent-browser publish Apache-2.0 terms, Browser Use and Stagehand publish MIT terms. Schlub's MIT license cannot replace third-party notices. Avoid copying upstream prompts, tests or source wholesale. Keep services and account-dependent features out of the build.

## Experiments that can change the plan

1. Keep the pinned S1 reference and extend matched-browser controls to later fixtures. Record setup cost and required exceptions. A library that fails hard isolation criteria may still be a test oracle.
2. Compare semantic-only, semantic plus bounded structure, and image-assisted turns on identical dynamic tasks. Measure wrong targets, total retries and full context charges. Remove extra fields and default tools that do not earn their cost.
3. Compare a single batch, an interactive subprocess and independent invocations. Include lost state, setup, cancellation and cleanup before proposing a daemon.
4. Compare element crops with viewport and tiled full-page images at equal legibility. Include capture, decoding, transport and model charges. Retain full resolution when text or geometry degrades.
5. Treat arbitrary JavaScript, stealth, broad remote attach, automatic cross-origin credential filling, free-running macros and always-on tracing as negative defaults. Their convenience does not establish a safe permission model.

See the [benchmark protocol](benchmarks.md) for comparison rules and the [decision log](decisions.md) for exit conditions.

## Authenticated interaction

[D16](decisions/D16-authenticated-browsing.md#existing-mechanisms-and-tradeoffs) compares live browser contexts, saved state, isolated headed takeover, native authenticators and site-side restrictions. Use browser continuity for one task. Treat role evidence, consent to release data and continuing human control as separate qualification questions. A narrower application API may better serve a harness when a browser session carries broad powers.

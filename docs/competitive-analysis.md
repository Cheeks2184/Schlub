# Competitive analysis: browser tools for agents (2026-12-24)

[Review and recommendations](agent-native-review.md) · [Measured comparisons](comparison.md) · [Earlier scope review](research.md) · [Decision D17](decisions/D17-replacement-readiness.md)

This page records what competing and complementary tools actually do as of 2026-12-24. It supports the [agent-native review](agent-native-review.md) and replaces nothing in the [measured comparison](comparison.md).

## Method and labels

Five research passes read primary documentation, changelogs, registry metadata and source on each project's main branch. **Nothing was installed or run for this page.** The only executed comparisons are Schlub's own benchmark runs against Playwright MCP 0.0.88 and agent-browser 0.45.1 ([comparison](comparison.md), [pre-S6 evidence](../evidence/pre-s6/README.md)).

| Label | Meaning |
| --- | --- |
| **Source** | Read in the project's code or generated reference on its main branch. Runtime behavior not executed. |
| **Docs** | Official documentation, changelog or registry metadata. |
| **Measured** | Run by this project under the [benchmark protocol](benchmarks.md), with the limits stated there. |
| **Claim** | Vendor statement or vendor-run benchmark with no independent reproduction. |
| **Unverified** | Third-party, conflicting or not checked. |

Versions move weekly. Playwright MCP published 33 releases in twelve months and Stagehand 48. Recheck every row at adoption.

## Summary

| | Schlub (main `62a94b5`) | Playwright MCP 0.0.88 | agent-browser 0.45.1 | Chrome DevTools MCP 1.17.0 | Stagehand 4.5.0 and Browserbase | browser-use 1.0.12 |
| --- | --- | --- | --- | --- | --- | --- |
| Licence and stack | MIT. Rust controller, private CDP pipe | Apache-2.0. Node, Playwright alpha build | Apache-2.0. Rust CLI and per-session daemon | BSD-3-Clause. Node, Puppeteer | MIT SDK. Runtime in a Chrome extension. Hosted platform proprietary | MIT. Python, agent-written code over raw CDP |
| Runs without an account, key or telemetry | Yes | Yes | Yes (no product telemetry found, **Unverified**) | Usage statistics and CrUX lookups on by default (**Docs**) | `browse` CLI yes, with PostHog events on by default (**Source**). SDK needs a model key | Telemetry on by default. Library default is the vendor cloud (**Source**) |
| Model call inside the tool | None | None | Only the optional `chat` command | None | One per `act`, `observe` or `extract`, two for some dropdowns (**Source**) | Library agent and its judge. CLI and MCP run the caller's code |
| Default MCP surface | 12 tools, under 16 KiB | 25 tools, 21.9 KB (**Measured**, S2) | `core` profile of 163 tool names (size **Unverified**) | 38 tools, 38.3 KB by default (**Measured**, S2). 68 with every category. `--slim` gives 3 | 6 tools, about 900 bytes, archived self-hosted server (**Source**) | 4 tools: run Python, screenshot, login, feedback |
| Reach a public site with no setup | **No.** Loopback only, or a root-prepared boundary listing every origin | Yes | Yes | Yes | Yes | Yes |
| Signed-in sites | No (S9 conditional) | Persistent profile by default, storage state, extension attach | Profiles, saved state, encrypted vault, attach | Attach to running Chrome, persistent profile | Local profile. Hosted contexts and 1Password | Drives the user's Chrome or a copied profile |
| Page model | AX-derived semantic, structure, text, delta, find. Fingerprinted refs | YAML aria snapshot with `eN` refs. Full snapshot goes to a file, reply carries a bounded diff (**Source**) | AX snapshot with `@eN` refs and filters | AX text snapshot with `uid` | Hybrid AX and DOM tree fed to a model | Whatever the model's code reads |
| Stale or ambiguous target | Refused. Up to five candidates returned. Never guessed | Strict locator. Ref resolved by role and name at click time. Label-swap issue #1880 closed as not planned (**Docs**) | Falls back to a unique role and name match, else fails. `find role` reported to act on the first match (#2999, **Unverified**) | `uid not found` error | Model picks an element | Model's responsibility |
| Effect after an action | `verified`, `dispatched`, `partial`, `unknown`, with the evidence. Request ledger. Never resends an uncertain write | Snapshot diff and events. No assertion of intended effect (**Source**) | Value read-back with a warning on rewrite. Optional `--observe` delta and network summary | Optional snapshot. No read-back or diff (**Source**) | Model judgment | Prompt tells the model to verify |
| Several steps in one call | `batch`, 16 steps with `when` (unused by benchmark agents) | `browser_fill_form`, `browser_run_code_unsafe` | `batch`, saved flows (experimental) | `fill_form`, CLI scripts | `experimentalBatch` | Many actions per code cell |
| Structured extraction | Typed selectors, rows, cursor, coverage. No model | `browser_evaluate` | `get`, `eval`. No schema extraction | `evaluate_script` | Schema extraction through a model call | Model-written code |
| Pagination, infinite or virtual lists | None | None (**Source**) | None. Manual scroll and re-snapshot | None | None automatic | Model-written code |
| Readable page text | `innerText` slice. No main-content isolation, no links | Snapshot only | `read`: Markdown negotiation, `.md`, `llms.txt`, readable-text fallback | None | Through `extract` | Model-written code |
| Consent banners, challenges | Overlay reported as `occluded`. Nothing automatic | Nothing (**Source**) | Nothing. Docs tell the agent to dismiss and retry | Nothing found | CAPTCHA solving and stealth are hosted-only | Stealth, CAPTCHA and proxies are cloud-only |
| Screenshots | No (S6) | Yes | Yes, with annotated refs | Yes | Yes | Yes |
| Console, network, traces | No. S7 plans counts only | Console, requests with bodies, routes, traces, video | Console, HAR, trace, profiler, React tree, axe | Console, network, traces, Lighthouse, heap, throttling | Network capture in CLI | Raw CDP |
| Page script execution by the agent | No | Yes, on by default, including code in the server process the README calls "RCE-equivalent" | Yes | Yes (`--javascriptEvaluation false` to disable) | Yes | Yes, that is the interface |
| Network containment | Exact origin grants. Connection relay or host firewall. Launch refused without it | `--allowed-origins` routes. README: "not a security boundary" | Opt-in `--allowed-domains`. "Not an operating-system firewall" | URL patterns. "Not a sandbox" | None locally. DevTools port opened with `--remote-allow-origins=*` (**Source**) | Main-frame guard "for an aligned model, not a sandbox" |
| Measured by this project, per success | 40/40, 5.33 requests, 52.3k tokens, 14.2 s (run 5, main) | 33/40, 6.10 requests, 65.2k tokens, 12.4 s, 3 repeated writes (run 1) | 19/24, 10.16 requests, 121k tokens (`0ef8047`) | Not run | Not run | Not run |

The measured row uses the ordinary-page tasks only and gives cost per successful outcome: every session's cost, failed ones included, divided by the sessions that passed. Per session, Playwright MCP used 5.03 requests, 53.8k tokens and 10.2 s. The Schlub and Playwright figures come from different runs of the [pre-S6 record](../evidence/pre-s6/README.md) and the agent-browser figure from an earlier build, so read them as a pilot and not as a matched comparison. Large pages and both tables are in the [review](agent-native-review.md#what-the-evidence-says). The first version of this row mixed per-session and per-success figures. It was corrected on 2026-12-25.

## Playwright MCP and CLI

Sources: [MCP README](https://github.com/microsoft/playwright-mcp/blob/main/README.md), [tool backend](https://github.com/microsoft/playwright/tree/main/packages/playwright-core/src/tools/backend), [CLI README](https://github.com/microsoft/playwright-cli/blob/main/README.md), [MCP guide](https://github.com/microsoft/playwright/blob/main/docs/src/getting-started-mcp.md).

- **Surface (Source).** 25 default tools, 47 more behind `--caps` (network, storage, devtools, vision, pdf, testing, config) and 11 that only the CLI and its skill reach, including `browser_webmcp_list` and `browser_webmcp_call`.
- **Answers carry the page (Source).** Every action reply names a snapshot revision and includes the changes since the last one when the diff is at most 4,000 characters. The full snapshot is written to a file and linked. Only an explicit `browser_snapshot` is inline. The public docs do not describe the file default, and it was not run here.
- **Search (Source).** `browser_find` searches the snapshot by text or regex and returns matches with context and tree path.
- **Timing (Source).** Action timeout 5 s, navigation 60 s, 500 ms settle, then up to 5 s for document, script and fetch responses.
- **State (Source, Docs).** Headed and a persistent profile by default. `--isolated`, storage state, named isolated contexts, extension attach to a running Chrome with a per-session approval, and a remote debugging endpoint.
- **Secrets (Source).** `--secrets` lets the agent name a secret. The value is substituted at dispatch and redacted from replies, snapshots and console text.
- **Safety (Docs).** The README says it "is **not** a security boundary". Origin lists are network routes. `browser_evaluate` and `browser_run_code_unsafe` are on by default. File paths must be inside workspace roots.
- **Not provided (Source).** No pagination, scroll tool in core, structured extraction, consent handling or challenge detection. An obscured click retries for five seconds and fails.
- **CLI (Docs).** One command per action through a per-session daemon on a Unix socket, installable skills and a live dashboard where a human can take over input. Microsoft recommends the CLI for coding agents with a shell because it avoids loading schemas and snapshots.
- **Token claims.** Microsoft's 114K against 26.8K comparison is a **Claim** from one task. [Checkly](https://www.checklyhq.com/blog/mcp-vs-cli-token-efficiency/) measured three runs of one task and found MCP and CLI roughly equal (**Docs**, third party, older version). No independent multi-task study was found.

**What Schlub measured.** In the pre-S6 run, Playwright MCP agents called `browser_evaluate` 23 times and `browser_run_code_unsafe` 5 times in 40 ordinary-page sessions, and made 3 repeated writes in 40 ordinary sessions and 20 in 60 large-page sessions (counted from the unpublished run transcripts and the [evidence summary](../evidence/pre-s6/README.md)). Its wall time per session was lower: 10.2 s against 14.2 s. Per success it was 12.4 s against 14.2 s.

## agent-browser

Sources: [README](https://github.com/vercel-labs/agent-browser/blob/main/README.md), [commands](https://github.com/vercel-labs/agent-browser/blob/main/docs/content/docs/commands.mdx), [snapshots](https://github.com/vercel-labs/agent-browser/blob/main/docs/content/docs/snapshots.mdx), [security](https://github.com/vercel-labs/agent-browser/blob/main/docs/content/docs/security.mdx), [network](https://github.com/vercel-labs/agent-browser/blob/main/docs/content/docs/network.mdx), [changelog](https://github.com/vercel-labs/agent-browser/blob/main/CHANGELOG.md).

- **Shape (Docs).** A native Rust CLI with a per-session daemon that exits after an idle hour. CDP by default, WebDriver BiDi for Firefox, WebDriver Classic for Safari. Optional cloud providers. An MCP server with profiles: 163 tool names in `all`, `core` by default.
- **Actions (Docs).** A click fails when the target is hidden, disabled or covered, and the error names the covering element. Fill, check and select read the value back and warn when the page rewrote it. `select` handles ARIA comboboxes and listboxes. Date, time, colour and range inputs have their own rules.
- **Deltas (Docs).** `--observe`, added in 0.45.1, returns a delta snapshot with a network summary: what it waited for, what is still loading, failed requests and page errors.
- **Reading (Docs).** `read` fetches without a browser, asks for `text/markdown`, tries `.md`, finds `llms.txt` and falls back to readable text.
- **Saved flows (Docs, experimental).** Record once, then replay the recorded requests directly, falling back to the page. Writes are detected and typed secrets scrubbed.
- **Safety (Docs).** "By default, agent-browser imposes no restrictions." Opt-in domain allowlist, action policy, confirmation prompts, an AES-256-GCM credential vault and content-boundary markers keyed by a per-process nonce.
- **Debugging (Docs).** Console, errors, network with HAR and mocks, trace, profiler, web vitals, a React inspector and bundled axe-core.
- **Token claims.** "Up to 97%" and "15×" figures are **Unverified** secondary coverage. Its own benchmark folder measures latency and memory, not tokens. An independent [web-agent-bench](https://github.com/nsosio/web-agent-bench) README reports the same CLI at 2.7k tokens per step in a minimal loop and 35k inside Claude Code (**Docs**, not rerun), which shows the host's context dominates.

**What Schlub measured.** 19/24 at 10.16 requests and 121k tokens per success on ordinary pages, with five repeated-write runs, at `0ef8047`.

## Chrome DevTools MCP

Sources: [README](https://github.com/ChromeDevTools/chrome-devtools-mcp/blob/main/README.md), [tool reference](https://github.com/ChromeDevTools/chrome-devtools-mcp/blob/main/docs/tool-reference.md), [configuration](https://github.com/ChromeDevTools/chrome-devtools-mcp/blob/main/docs/configuration.md), [1.0 announcement](https://developer.chrome.com/blog/devtools-for-agents-v1).

- **Shape (Docs).** 68 tools in 13 categories, each gated by a flag. The default list measured in S2 was 38 tools and 38.3 KB. `--slim` leaves navigate, evaluate and screenshot. A CLI with a daemon. Skills ship in the package.
- **Strength (Docs).** DevTools-grade analysis: source-mapped console, network inspection and mocks, performance traces with insights, Lighthouse, 14 heap-snapshot tools, CPU and network throttling, extension, PWA and WebAuthn tools.
- **Actions (Source).** No value read-back and no page diff. An unknown `uid` is an error.
- **Defaults (Docs).** Usage statistics go to Google and performance tools query the CrUX API unless disabled. `--autoConnect` attaches to the user's running Chrome with its sign-ins.
- **Not provided.** No readable-text mode, pagination, consent handling or challenge handling.

This is the baseline for frontend debugging. Schlub should not rebuild its analysis depth ([rejected](agent-native-review.md#rejected-and-deferred)).

## Stagehand and Browserbase

Sources: [Stagehand repository](https://github.com/browserbase/stagehand), [Stagehand docs](https://docs.stagehand.dev/), [Browserbase docs](https://docs.browserbase.com/), [archived MCP server](https://github.com/browserbase/mcp-server-browserbase), [v4 announcement](https://browserbase.com/blog/stagehand-v4).

- **Shape (Source).** Stagehand 4 drives Chromium over CDP with no Playwright dependency. Its runtime lives in a bundled Chrome extension. `act`, `observe` and `extract` each make one model call. `agent()` was removed in v4.
- **Local use (Docs, Source).** The `browse` CLI works locally with no key or account. SDK inference needs a provider key or a hosted session. The local launcher opens a DevTools port with `--remote-allow-origins=*`.
- **Self-heal (Source).** One re-snapshot and one more model call on an action error, only when `selfHeal` is set. The default is off, although the README says `act()` self-heals.
- **Caching (Source, Docs).** Server-side, hosted browsers only, enabled per project by support. The key includes the full accessibility tree, so any page change misses.
- **Hosted only (Docs).** CAPTCHA solving, "Verified" browsers, residential proxies, Web Bot Auth signing, session replay, the model gateway, Agents and the 1Password integration. Plans: Free, Developer at $20 a month, Startup at $99 a month.
- **MCP (Source).** The self-hosted server is archived (2026-07-20) and still on the v3 line. The hosted endpoint is the successor.
- **Claims.** "2x faster than Playwright" and "80% more token efficient" are **Claims**. No per-step token measurement is published.

What Browserbase sells that a local tool cannot honestly offer is identity: IP reputation, challenge solving and signed bot identity. Everything else in the table above is reachable locally.

## browser-use

Sources: [repository](https://github.com/browser-use/browser-use), [agent prompt](https://github.com/browser-use/browser-use/blob/main/browser_use/agent/prompt.py), [browser-harness](https://github.com/browser-use/browser-harness).

- **Shape (Source).** Since 1.0 the agent writes Python against raw CDP in a persistent session. "No Playwright or hidden selector/action engine." The MCP server has four tools.
- **No mechanics (Source).** The default mode has no actionability checks. The prompt tells the model to inspect overlays, verify every mutation and never replay an uncertain action. Those are the properties Schlub enforces in code.
- **Site knowledge (Source).** browser-harness ships 195 per-site playbook folders. Quality not verified.
- **Defaults (Source, Docs).** Telemetry on. A judge model call after each run. Stealth, CAPTCHA solving and proxy rotation are cloud features.
- **Token claim.** The vendor's comparison (median input tokens: browser-harness 2.1M, agent-browser 3.3M, Playwright MCP 4.4M, Chrome DevTools MCP 6.7M, overlapping score intervals, superseded versions) is a **Claim**.

## Browser tools built into agent harnesses

Sources are each vendor's documentation, read on 2026-12-24.

| Harness | What it gives the agent | Limit that matters here |
| --- | --- | --- |
| [Claude Code WebFetch](https://code.claude.com/docs/en/tools-reference.md) | A URL and a question. A separate model call reads the page and answers | No JavaScript, no interaction. The agent sees a summary. Refuses `localhost` |
| [Claude in Chrome](https://code.claude.com/docs/en/chrome) | The user's real Chrome and sign-ins in a visible window. Injection classifiers, per-site permission | Paid plans, desktop only, no headless or isolated profile. Tools add context to every session |
| Claude Desktop built-in browser | An isolated profile inside the Desktop app, optional cookie import | Requires the app running. Sign-in state lives in the vendor app |
| Anthropic API browser and computer toolsets | Accessibility refs, text and screenshots on a browser the developer runs | About 6,600 and 4,500 input tokens of definitions before any page. The developer builds the sandbox |
| Codex app in-app browser | A separate profile with sign-in, screenshots, read-only script | Desktop app only. Uploads not automated. The Codex CLI has no official browser tool |
| Cursor, VS Code and Copilot browser tools | A built-in or shared tab, console and network logs, Playwright code execution in VS Code | Tied to the editor. Approval per action by default in Cursor |
| Devin, Antigravity, Kiro, Roo, OpenCode | App-held browser or the user's Chrome, often through Chrome DevTools MCP or Puppeteer | Vendor-specific. Governance is mostly client-side |
| Gemini CLI, Cline | Fetch tools only | No browser |
| Hosted fetch (Firecrawl, Jina Reader, Tavily, Exa) | A URL turned into Markdown or search results | Hosted, metered, no interaction, no local sites |

**Common gaps.** No harness ships an isolated, scriptable, headless browser that works the same in a terminal, a CI job and a VM. Fetch tools cannot run page script, interact or reach a local dev server. Interactive tools hold the user's real profile or a vendor-held one. None publishes whole-task efficiency numbers. This is the opening the [vision](vision.md) describes.

## Emerging tools

| Tool | Relevance | Licence and status |
| --- | --- | --- |
| [Lightpanda](https://github.com/lightpanda-io/browser) | Own engine in Zig with CDP, BiDi and an MCP server. Markdown dump, `--obey-robots`. Its memory and speed figures are its own (**Claim**) | AGPL-3.0. Partial web API coverage |
| [dev-browser](https://github.com/SawyerHood/dev-browser) | Agent-written scripts in a QuickJS sandbox with no host access | MIT |
| [Vibium](https://github.com/VibiumDev/vibium) | Go binary over WebDriver BiDi with MCP and client libraries | Apache-2.0, early |
| Steel, Anchor, Kernel, Browserless, Hyperbrowser, Bright Data | Hosted browsers selling sessions, proxies, stealth and CAPTCHA solving. Kernel bundles stealth into its free plan (**Docs**) | Mostly proprietary |
| Skyvern, Notte, Magnitude, Nanobrowser | Model-driven agents, vision-first or planner and executor | AGPL-3.0, SSPL-1.0, Apache-2.0 |
| [workflow-use](https://github.com/browser-use/workflow-use), Unbrowse, [Integuru](https://github.com/Integuru-AI/Integuru), Notte Demonstrate, Anchor tasks | Record a run once, then replay it deterministically or call the site's own endpoints. Efficiency figures are self-reported | AGPL-3.0 for workflow-use and Integuru |

The one active frontier here is **recorded replay and site-API learning**. It removes model turns on repeated tasks. It also needs stored site knowledge, signed-in state and a judgment about which recorded requests are writes. The review [defers it](agent-native-review.md#rejected-and-deferred) to the harness.

## Machine-readable affordances

| Affordance | Status | Detection cost | Risk |
| --- | --- | --- | --- |
| JSON-LD, microdata, OpenGraph | JSON-LD on 41% of mobile pages ([Web Almanac 2024](https://almanac.httparchive.org/en/2024/structured-data), **Docs**) | None. Already in the loaded document | Site-authored. May be stale or differ from the visible page |
| [WebMCP](https://github.com/webmachinelearning/webmcp) | Origin trial in Chrome 149 and Edge 150. Declarative form API still exploratory (**Docs**) | A property check | Page-authored tool names and descriptions are an injection surface |
| [Markdown for Agents](https://developers.cloudflare.com/fundamentals/reference/markdown-for-agents/) | Cloudflare, opt-in per zone | One request with `Accept: text/markdown` | Bot-only content can differ from what people see |
| [llms.txt](https://llmstxt.org/) | No standards body. Adoption 9–25% of sampled sites in third-party surveys (**Unverified**) | One extra request | Site-authored summary |
| [Global Privacy Control](https://www.w3.org/TR/gpc/) | W3C Working Draft | A header and a property | None found |
| Consent rule lists | [DuckDuckGo autoconsent](https://github.com/duckduckgo/autoconsent) (MPL-2.0, over 1,000 rule files), [Consent-O-Matic](https://github.com/cavi-au/Consent-O-Matic) (MIT) | Bundled rules | File-level copyleft for autoconsent. Coverage figure not published. Not planned: [D17](decisions/D17-replacement-readiness.md) has Schlub identify consent controls and leave the decision to the agent |
| [Web Bot Auth](https://datatracker.ietf.org/doc/draft-ietf-webbotauth-httpsig-protocol/), AIPREF, pay-per-crawl | IETF drafts and private betas | Not applicable locally | A signature proves a key, not permission. Paying is authority |

Not researched in these passes, and noted as open in the review: feeds, `rel=next` and `rel=prev`, embedded application state, constraint-validation attributes and JSON behind lists. They are browser facts Schlub can verify on fixtures without a source.

**Bot detection.** Default Chromium over CDP is commonly detected by fingerprint, network and behavior signals (**Unverified**, vendor research). Vendors sell evasion as a tier. The honest options for a local tool are a truthful identity, site-offered surfaces where they exist, and treating a challenge as a stop that hands off to a person.

## Where each side leads

Capability entries come from documentation and source. Measured entries are pilots on this project's fixtures, and only the `0ef8047` run compared tools under matched conditions. Stagehand, browser-use and Chrome DevTools MCP were never run here.

**Others lead.**

1. Any public site works with no setup.
2. Signed-in work is possible, mostly by borrowing the user's real profile.
3. Screenshots, console, network and performance data.
4. An escape hatch: arbitrary script when the fixed tools do not fit.
5. Navigation and action replies already contain the page, which removes a read.
6. Readable Markdown with links, and site-offered Markdown where available.
7. Wall time on ordinary pages, per session and per success.

**Schlub leads.**

1. A result an agent can trust: a named effect state with evidence, and zero false verification in every recorded run.
2. No repeated writes: a request ledger, replay by ID and a rule never to resend an uncertain write. Playwright MCP, in a different run, made 3 repeated writes in 40 ordinary sessions and 20 in 60 large-page sessions.
3. Strict identity: an ambiguous or changed target is refused, never guessed.
4. Enforced containment: exact grants, a connection relay or a host firewall, and a launch that fails without them. Every competitor describes its controls as not a boundary.
5. No agent-supplied script, no raw protocol, no telemetry, no account and no model inside.
6. A small controller (5.6–8.1 MB of memory in the S5 soak) with six direct dependencies.
7. Large pages after the pre-S6 work: 60/60 against 40/60, in different runs and on tasks it was tuned on.
8. Cost per success on ordinary pages, by a small margin that no matched run has confirmed at the gate's size: 5.33–5.78 requests against 6.10.

**Nobody has.**

1. Deterministic pagination and virtual-list traversal with stated coverage.
2. Deterministic obstruction classification, with consent controls named for the agent.
3. Form constraints and validation feedback as structured data.
4. A local browser that is both contained and able to browse the public web.
5. Whole-task efficiency numbers from a benchmark the vendor did not write for itself.

These five are where Schlub can be first. The [review](agent-native-review.md) ranks them.

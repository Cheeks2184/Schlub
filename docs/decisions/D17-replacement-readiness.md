# D17: Replacement readiness: reach, turns and a revised order

**Status: proposed 2026-12-24. Not approved.** Written by the [agent-native review](../agent-native-review.md) on branch `t3/agent-native-browser-review`. Nothing here is authorized until the maintainer records a decision on each point. [D4](D4-host-boundary.md), [D10](D10-contract-and-adapters.md), [D15](D15-product-scope.md) and [D16](D16-authenticated-browsing.md) stand as written until then. Owner stages if approved: S13–S15, S7, S12.

## Question

The [vision](../vision.md) says an unfamiliar agent should be able to use Schlub in place of its usual browser tools and finish more tasks with fewer blockers, model calls and tokens. Does the approved plan get there, and if not, what is the smallest change that does?

## Context

- **Reach.** Any site beyond the machine needs a root-prepared boundary that lists every page, frame and resource origin, each pinned to one IPv4 address ([D4](D4-host-boundary.md)). A public page loads from origins nobody can list in advance. Every competing tool reaches any site with no setup ([competitive analysis](../competitive-analysis.md)).
- **Turns.** On ordinary pages the merged build uses 5.78 requests per session and S5 main used 5.33, against Playwright MCP's 5.03. The project's efficiency gate is unmet there ([review](../agent-native-review.md#what-the-evidence-says)).
- **Use.** Agents called four of twelve tools. `batch` and `extract` were never called on ordinary pages.
- **Order.** S6 to S9 add visual evidence, layout facts, an intervention contract and conditional sign-in. None addresses reach or turns.
- **Constraints kept.** A single unprivileged binary, no daemon, no account, no model, no telemetry, no stealth, no agent-supplied script, honest effect states, the same contract in every adapter.

## Proposed decisions

Each point can be approved, changed or declined on its own.

1. **Measure replacement directly.** Adopt the [replacement benchmark](../benchmarks.md#replacement-benchmark-proposed) as the test of the vision: held-out and external suites, four baselines, two models, two harnesses, and an agent that receives only the tool list and server instructions. Record a baseline on main before any change. Comparative claims wait for it.
2. **S13 next: turn economy.** Make `navigate` answer with a bounded orientation of the page. Project a smaller default MCP list (candidate: six tools near 8 KiB) with sequences inside `act`, and keep the full list as a preset. Rewrite the server instructions to match. Run adaptive action answers and early stops on quiet pages as experiments. Adopt each change only on a paired, measured win with unchanged safety.
3. **A public-web mode, off by default.** An operator option at launch lets a session open any public `http` or `https` site.
   - **Enforcement.** The connection relay resolves names itself, refuses every non-public address class in every notation, and connects to the address it checked. Ports 80 and 443 by default. QUIC, WebRTC UDP and browser-side name resolution stay off.
   - **Stronger variant.** A root-prepared boundary with a public rule set, for hosts that need enforcement outside the browser.
   - **No mixing.** A session's page-level scope is either listed origins or the public web. Private and loopback addresses are never reachable from a public session.
   - **Output.** Link and page addresses are returned whole in a public session with no sign-in, and reduced as today everywhere else.
   - **Identity.** The stock browser identity. No stealth, no fingerprint change, no challenge solving. A challenge returns `human_required`.
   - **Condition.** Not listed in discovery until an independent security review of the relay and this mode is recorded. That review is already a [release prerequisite](../../STATUS.md).
   - **The checks [AGENTS.md](../../AGENTS.md) asks for before new infrastructure.**
     - *Blocked task:* reading or using any public page whose origins are not known in advance, which is most of the web.
     - *Simpler alternatives:* the existing boundary with every origin listed (works only for a fixed set of sites), or the harness's fetch tool (no page script, no interaction).
     - *Total cost:* name resolution and an address classifier in the existing relay, a rule set in the boundary script, no new dependency or process, one lookup per new host, and a larger security review.
     - *Authority:* the operator, at launch only. Never a request argument, a model response or a page.
     - *Failure behavior:* the relay cannot start, so the browser is not launched. A name resolves to a non-public address, so the connection is refused and recorded in the blocked report. No fallback to a direct connection.
4. **Order and new stages.** Deliver S13 (turn economy), S14 (public web and blockers), S6, S15 (forms, collections and page data), S7, S8, S9, S12. If point 3 is declined or its review is pending, S6 moves ahead of S14 and S14 delivers only its reader view and blocker reports. Stage IDs stay stable. S10 and S11 stay retired.
5. **Diagnostics for a developer's own site.** Change the S7 exclusion: on sites the operator designates at launch (loopback by default), return bounded console messages, uncaught errors and failed requests as untrusted text. Everything else keeps counts only. Never bodies or headers. Split S7 into S7a (page facts and diagnostics) and S7b (paired pixel changes), with S7b built only if S6 and S7a leave tasks unanswered.
6. **Explicit bounded traversal.** Amend the interface rule "no implicit pagination" to allow a traversal the agent names: one list, one origin, a declared key, caps on rows, steps and time, coverage stated, and a stop on anything unexpected.

## Evidence

- Pre-S6 run 5 and run 1 ([record](../../evidence/pre-s6/README.md)): the request, token, wall-time and repeated-write figures above.
- Tool-use counts from the run-5 transcripts on the benchmark host: `navigate` 40, `observe` 117, `act` 92, `wait` 2, every other tool 0, in 40 ordinary sessions. Playwright MCP agents: 23 `browser_evaluate` and 5 `browser_run_code_unsafe` calls in 40.
- Cost model: about 9,800 input tokens and 2.7 seconds per request on ordinary tasks. The tool list is about 38% of ordinary-session input tokens by a four-bytes-per-token estimate.
- The `write-delta` experiment ([report](../../evidence/s5/bench/write-delta-87b32d2/README.md)): 71% of acts chose their own return form, and re-reads after writes did not fall. A default the agent can override does not change behavior.
- Competing tools, from documentation and source read on 2026-12-24 and not run: none verifies effects, none has pagination or consent handling, and every one calls its own controls "not a boundary" ([competitive analysis](../competitive-analysis.md)).

**Not evidence.** No proposed change has been built or measured. The gains in the review are estimates. The pre-S6 result is tuned on its own tasks. One model, one harness and one host produced every number.

## Alternatives considered

- **Keep the order and add reach after S9.** Schlub stays a fixture driver through four more stages, and each is tuned without knowing whether an agent would choose it.
- **Loosen the boundary by automatic expansion** (admit origins a page requests). Rejected in S5 and still wrong: the page would choose its own grants.
- **Schlub creating its own network namespace.** Rejected in [D4](D4-host-boundary.md) because the controlled process would enforce its own boundary. The relay has the same property, which is why point 3 keeps a root-prepared variant and a review condition.
- **A general HTTP proxy.** Rejected in D4. The relay is not one: it carries every browser connection and nothing else, and name resolution moves into it.
- **Reach through the user's everyday browser or a hosted browser.** Rejected by [D15](D15-product-scope.md). Unchanged.
- **Fewer turns through an agent script tool.** It works for competitors and removes every guarantee. Add the deterministic reads agents would otherwise script.
- **More tools for each new capability.** The evidence says unused tools cost tokens on every turn. New capabilities go into existing tools as views, options and sequences.
- **Trim answers instead of turns.** Envelope keys are about 0.3% of session tokens.

## Consequences and risks

- **A wider default threat surface when public mode is on.** Untrusted pages from anywhere, contained by the browser sandbox, the relay and no stored state. Without the boundary variant, a browser that ignores its proxy setting is not stopped. Stated in the operator guide, as local mode's limit is today.
- **Exfiltration by navigation.** A page can ask the agent to open an address carrying what the agent read. The no-mixing rule keeps private pages out of public sessions. Data the user pasted into the task remains the harness's concern.
- **Site terms and rate.** Schlub drives one browser at interactive speed for one user. Traversal is capped and delayed. Whether automatic traversal should also honor `robots.txt` is open.
- **A merged tool can be harder for a model.** The smaller list must win a paired comparison on two models or be dropped.
- **Bigger navigation answers.** If agents still make the second read, the change costs tokens. The paired arm decides.
- **Delay to S6–S9.** Two stages move ahead of visual evidence. The review ranks that cost below staying unusable on the public web.
- **More to review before release.** Public mode enlarges the relay review that is already owed.

## Open questions for the maintainer

1. Is public mode acceptable with relay enforcement alone, or only inside the boundary variant?
2. May a listed-origin session load public resources (fonts, scripts from a CDN) for a local app, as a separate resource-level option?
3. Should automatic traversal honor `robots.txt`?
4. Is consent rejection by bundled rule lists (MPL-2.0, script injected by Schlub) acceptable if measurement supports it, or should Schlub only name the controls?
5. Which second model and second harness count for the benchmark?

## Revisit when

- The replacement baseline is recorded. It may reorder everything below point 1.
- The relay review reports.
- A competing tool adds effect verification, or WebMCP reaches stable browsers.
- The sign-in blocker rate is known, which decides whether the profile question deferred in D15 is reopened.

# D17: Replacement readiness: reach, turns and a revised order

**Amended by [D18](D18-page-interface.md) (2026-12-27): S13 ended with its gate not met, S13b follows it, S6 is split, and the order below is replaced. [What changed](D18-page-interface.md#changes-to-d17).** The text below is the decision as approved.

**Status: approved by the maintainer on 2026-12-25, with the changes recorded below.** Proposed on 2026-12-24 by the [agent-native review](../agent-native-review.md). It approves a plan. It authorizes no implementation, no model-driven run and no release: each needs its own assignment. It amends the delivery order approved in [D15](D15-product-scope.md), and plans an amendment to [D4](D4-host-boundary.md) that takes effect only when S14 passes its review. [D16](D16-authenticated-browsing.md) is unchanged. Owner stages: S13–S15, S6, S7, S9, S12.

## Question

The [vision](../vision.md) says an unfamiliar agent should be able to use Schlub in place of its usual browser tools and finish more tasks with fewer blockers, model calls and tokens. Does the approved plan get there, and if not, what is the smallest change that does?

## Context

- **Reach.** Any site beyond the machine needs a root-prepared boundary that lists every page, frame and resource origin, each pinned to one IPv4 address ([D4](D4-host-boundary.md)). A public page loads from origins nobody can list in advance. Every competing tool reaches any site with no setup ([competitive analysis](../competitive-analysis.md)).
- **Turns.** In the only matched comparison on ordinary pages (`0ef8047`), Schlub used 6% fewer requests and 12% fewer tokens per success than Playwright MCP. The efficiency gate asks for 20% fewer tokens or one fewer median request. Every session still spends a forced read after `navigate` ([review](../agent-native-review.md#what-the-evidence-says)).
- **Use.** Agents called four of twelve tools. `batch` and `extract` were never called on ordinary pages.
- **Order.** S6 to S9 add visual evidence, layout facts, an intervention contract and conditional sign-in. None addresses reach or turns.
- **Constraints kept.** A single unprivileged binary, no daemon, no account, no model, no telemetry, no stealth, no agent-supplied script, honest effect states, the same contract in every adapter, and operator control of every grant. Schlub does not become an agent harness or a hosted browser.

## Decision

### 1. The replacement benchmark is the primary measure

The [replacement benchmark](../benchmarks.md#replacement-benchmark) tests the vision. It reports, in order: successful task completion, blockers and workarounds, and total inference per successful outcome with failed attempts included. Per-session figures are reported separately. No comparative claim of superiority is made without matched empirical evidence.

### 2. S13, S14 and S15 come before S6

The [delivery order](../roadmap.md#delivery-order) is S13 (turn economy), S14 (public web and blockers), S15 (forms, collections and page data), S6, S7, S8, S9, S12. Existing stage identifiers are kept for continuity. S10 and S11 stay retired.

### 3. Public-web mode, as close to plug-and-play as isolation allows

- **One operator option, no root, no list of sites,** if adequate isolation is independently demonstrated without root.
- **Enforcement.** The connection relay resolves names itself, refuses every non-public address class in every notation, and connects to the address it checked. Ports 80 and 443. QUIC, WebRTC UDP and browser-side name resolution stay off.
- **The stronger boundary is preserved.** A root-prepared boundary with a public rule set remains available, and remains the answer where enforcement must sit outside the browser.
- **Independent security review is a prerequisite for enabling.** The mode may be built and gated on stand-in addresses first. Until the review is recorded and the maintainer accepts it, the mode is behind a non-default build option and absent from discovery, the guide and release packages. The review answers first whether the relay's isolation is adequate without root. If it is not, the mode requires the boundary variant, with root once per host and not per site.
- **Public resources for local development.** An explicit operator option lets pages on listed origins load subresources from public sites. No public page or frame is opened. It uses the same relay rule and waits for the same review.
- **No mixing of page scope.** A session's pages are either listed origins or the public web. Private and loopback addresses are never reachable from a public session.
- **Output.** Link and page addresses are returned whole in a public session with no sign-in, and reduced as today everywhere else.
- **Identity.** The stock browser identity. No stealth, no fingerprint change, no challenge solving. A challenge returns `human_required`. Public-web mode never carries sign-in state.
- **The checks [AGENTS.md](../../AGENTS.md) asks for before new infrastructure.**
  - *Blocked task:* reading or using any public page whose origins are not known in advance, which is most of the web.
  - *Simpler alternatives:* the existing boundary with every origin listed (works only for a fixed set of sites), or the harness's fetch tool (no page script, no interaction).
  - *Total cost:* name resolution and an address classifier in the existing relay, a rule set in the boundary script, no new dependency or process, one lookup per new host, and a larger security review.
  - *Authority:* the operator, at launch only. Never a request argument, a model response or a page.
  - *Failure behavior:* the relay cannot start, so the browser is not launched. A name resolves to a non-public address, so the connection is refused and recorded in the blocked report. No fallback to a direct connection.

The design is in [security](../security.md#public-web-mode-planned).

### 4. Approved capabilities

- **Bounded traversal** of one list the agent names, with caps and stated coverage. The interface rule becomes "no implicit pagination, explicit bounded traversal". Automatic traversal respects applicable site restrictions and `robots.txt`: a disallowed address, an unreachable `robots.txt`, a rate-limit answer, a challenge or a sign-in stops it, and a published delay is honored.
- **Structured form support:** field constraints, validation feedback, submit controls, ARIA comboboxes and native date, time, colour and range inputs.
- **Reader views** of main content with links.
- **Declared page data:** what a page already publishes, labelled as page-declared.
- **Developer-site diagnostics:** console messages, uncaught errors and failed requests as untrusted text, on sites the operator designates at launch. S7 is split into S7a and S7b for this, and S7b is built only on a recorded decision.
- **Consent.** Schlub identifies a consent banner and its controls and leaves the decision to the agent. It never activates a consent control on its own. Automatic rejection, bundled rule lists and privacy signal headers are not planned.

### 5. Benchmark coverage

Claude Code with Claude Haiku, Claude Code with Claude Opus, and Codex with a GPT model ([arms](../benchmarks.md#models-and-harnesses)). Native browser integrations are included where a scripted, repeatable run is practical, and recorded as not testable otherwise. Every model-driven run needs separate authorization.

### 6. Reconciliation with work in progress

The plan was checked on 2026-12-25 against main `f854fd0` and the local branch `t3/schlub-usability`, first at `1dee3ac` and again at `240da6c` before this plan merged.

| Work | State | Effect on this plan |
| --- | --- | --- |
| Gate audit (PR #15, merged) | Gates fail on failed, skipped or empty checks. A pending check is `blocked` | Every new gate follows the same rules. Model-driven criteria are `blocked` until their run is authorized |
| Usability pass (`t3/schlub-usability`, not merged, evaluation in progress) | Collision-free request IDs, `id_conflict` wording, revision guidance, re-purposed ref detail, `data.found` on scroll-to-find, "sent but unconfirmed, not failed", `request` description. Tool list 14,914 bytes, 16,319 with files | S13 starts after its merge or recorded disposition, redoes none of it and keeps its wording and tests. With files the list is 65 bytes under the ceiling, which S13's surface work relieves |
| Usability pass, declined items | An early stop on quiet pages (no tracking of requests in flight), a compact envelope, a resend guard, network hints by default | S13 keeps the early stop as an experiment that must add that tracking first. The other three stay declined here too |
| Usability pass, post-evaluation fixes (`240da6c`) | Targets behind an open modal dialog are undecided instead of verified hidden. A closed disclosure section is a button with `expanded`. Number fields no longer show float widening | S13 and S15 build on these and redo none. The commit says the three were found by reading held-out transcripts after its held-out run. Under the [integrity rules](../benchmarks.md#held-out-integrity) that consumption is recorded: the present suite counts as a development suite for claims that touch those behaviors, and S13's confirmation run needs fresh sealed tasks unless the maintainer records otherwise |
| Held-out suite and harness (same branch) | A sealed 18-task suite, a `--heldout` loader that checks its manifest, three final reports and two separate grades | The replacement benchmark uses this path and its report vocabulary and adds nothing parallel. [Integrity rules](../benchmarks.md#held-out-integrity) govern its reuse |
| Schema drift | Four `next` values are emitted and not listed in the result schema. The usability pass does not touch them | First build item of S13, with a regression test |

Only the held-out suite's public summary was read for this plan. Its tasks, its results and the usability pass's unpublished run output were not opened.

### 7. Discoverability is a design requirement

A capability an unfamiliar agent does not find or use is not delivered. Every agent-facing change is measured by its selection rate, prefers a default over an option and an option over a new tool, and prefers deterministic browser-side work over guidance. Tool count and description size are hypotheses to test, bounded by the existing 16 KiB ceiling, not targets. The rules are in the [roadmap](../roadmap.md#requirements-for-every-agent-facing-change).

## What changed from the proposal

- All three new stages precede S6. The proposal placed S6 between S14 and S15.
- Root-free public browsing is the intended default path, conditional on independent review. The proposal left that open.
- Public resource loading for local development is permitted as an explicit operator option.
- Automatic traversal honors `robots.txt` and site restrictions.
- Consent is identified, never acted on. The proposed rejection experiment and privacy header are withdrawn.
- The benchmark arms are named. Results lead with success, blockers and inference per success.
- The proposal's target of a tool list near 8 KiB is dropped. Tool count and list size are measured hypotheses under the existing 16 KiB ceiling.

## Evidence

- **Matched, ordinary pages** (`0ef8047`, three seeds, [D12](D12-whole-task-comparison.md)): Schlub 24/24 at 5.42 requests and 53,168 tokens per success. Playwright MCP 21/24 at 5.76 and 60,159.
- **Unmatched, ordinary pages** ([pre-S6](../../evidence/pre-s6/README.md), run 5 against run 1): the merged build 40/40 at 5.78 requests and 56,685 tokens per success, S5 main 40/40 at 5.33 and 52,346, Playwright MCP 33/40 at 6.10 and 65,216 (5.03 and 53,803 per session). Wall time per session 17.2 s, 14.2 s and 10.2 s.
- **Unmatched, large pages:** the merged build 60/60 at 7.83 requests and 81,039 tokens per success. Playwright MCP 40/60 at 11.15 and 141,947 (7.43 and 94,631 per session), with 20 repeated writes. Tuned on these tasks.
- **Tool use,** from the run-5 Schlub transcripts and the run-1 Playwright MCP transcripts on the benchmark host: `navigate` 40, `observe` 117, `act` 92, `wait` 2, every other tool 0, in 40 ordinary sessions. Playwright MCP agents: 23 `browser_evaluate` and 5 `browser_run_code_unsafe` calls in 40.
- **Cost model:** about 9,800 input tokens and 2.7 seconds per request on ordinary tasks. The tool list is about 38% of ordinary-session input tokens by a four-bytes-per-token estimate.
- **The `write-delta` experiment** ([report](../../evidence/s5/bench/write-delta-87b32d2/README.md)): 71% of acts chose their own return form, and re-reads after writes did not fall. A default the agent can override does not change behavior.
- **Competing tools,** from documentation and source read on 2026-12-24 and not run: none verifies effects, none has pagination or consent handling, and every one calls its own controls "not a boundary" ([competitive analysis](../competitive-analysis.md)).

**Not evidence.** No approved change has been built or measured. The gains in the review are estimates. One model, one harness and one host produced every number.

## Alternatives considered

- **Keep the order and add reach after S9.** Schlub stays a fixture driver through four more stages, and each is tuned without knowing whether an agent would choose it.
- **Loosen the boundary by automatic expansion** (admit origins a page requests). Rejected in S5 and still wrong: the page would choose its own grants.
- **Schlub creating its own network namespace.** Rejected in [D4](D4-host-boundary.md) because the controlled process would enforce its own boundary. The relay has the same property, which is why the review must answer whether it is adequate and why the boundary variant is kept.
- **A general HTTP proxy.** Rejected in D4. The relay is not one: it carries every browser connection and nothing else, and name resolution moves into it.
- **Reach through the user's everyday browser or a hosted browser.** Rejected by [D15](D15-product-scope.md). Unchanged.
- **Fewer turns through an agent script tool.** It works for competitors and removes every guarantee. Add the deterministic reads agents would otherwise script.
- **More tools for each new capability.** Unused tools cost tokens on every turn. New capabilities go into existing answers and tools first.
- **Trim answers instead of turns.** Envelope keys are about 0.3% of session tokens.

## Consequences and risks

- **A wider threat surface when public mode is on.** Untrusted pages from anywhere, contained by the browser sandbox, the relay and no stored state. Without the boundary variant, a browser that ignores its proxy setting is not stopped. The review decides whether that is acceptable without root.
- **Exfiltration by navigation.** A page can ask the agent to open an address carrying what the agent read. The no-mixing rule keeps private pages out of public sessions. With public resources allowed, a local page can send its own data to a public host, which is why that option is explicit and for the developer's own sites.
- **Site terms and rate.** Schlub drives one browser at interactive speed for one user. Traversal is capped, delayed and subject to `robots.txt`.
- **A merged tool can be harder for a model.** Every surface change must win a paired comparison on at least two of the three arms and be no worse on the third.
- **Bigger navigation answers.** If agents still make the second read, the change costs tokens. The paired arm decides.
- **Delay to S6–S9.** Three stages move ahead of visual evidence.
- **More to review before release.** Public mode enlarges the relay review that is already owed.
- **The sealed suite wears out.** Each use for a stage decision consumes it. New sealed tasks are needed as stages close.

## Still open

1. Who performs the independent security review, and when.
2. The GPT model for the Codex arm, and the Opus version, pinned when a run is authorized. *Named 2026-12-25: Opus 5.5 (`claude-opus-5-5`) and GPT-6 Luna (`gpt-6-luna`, reasoning effort `medium`), which replaced GPT-6.3 Astra the same day; Astra is not used for benchmarking. Pinned in each run's manifest.*
3. Whether Stagehand and the native integrations can be run repeatably on the bench host. *Probed in S13 ([record](../benchmarks.md#baselines)): Claude in Chrome and the Codex app browser are not testable here; Stagehand makes its own model calls and needs a separate budget.*
4. Whether S7b is built, decided at S7a's close.
5. Who writes the next sealed tasks: for S13's confirmation run, now that per-task results of the present suite have informed fixes, and for reading, public-mode, collection, form and page-data claims. *S13's suite is done: suite 2, written on 2026-12-25 by an independent agent (20 tasks × 5 seeds, [record](../../evidence/s13/README.md#sealed-suite-2)). The later strata remain open.*

## Revisit when

- The replacement baseline is recorded. It may reorder the hypotheses in S13.
- The relay review reports.
- A competing tool adds effect verification, or WebMCP reaches stable browsers.
- The sign-in blocker rate is known, which decides whether the profile question deferred in D15 is reopened.

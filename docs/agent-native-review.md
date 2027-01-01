# Agent-native review: can Schlub replace an agent's browser tools?

[Competitive analysis](competitive-analysis.md) · [Decision D17](decisions/D17-replacement-readiness.md) · [Roadmap](roadmap.md#delivery-order) · [Replacement benchmark](benchmarks.md#replacement-benchmark) · [S13 handoff](s13.md) · [Status](../STATUS.md)

**Research and planning only, 2026-12-24, on main `62a94b5`.** Nothing in `src/` changed. No build, gate or benchmark was run for this page, and browser tests were inapplicable.

**Order changed 2026-12-27.** After S13's sealed shortfall, [D18](decisions/D18-page-interface.md) puts the page interface first and splits S6. The order and stage contents below are as decided on 2026-12-25.

**Decided 2026-12-25.** The maintainer approved the direction with seven decisions, recorded in [D17](decisions/D17-replacement-readiness.md) and [below](#decisions-recorded). Where a decision changed a recommendation, the entry says so. The plan is approved. Implementation, model-driven runs and enabling public-web mode each still need their own authorization.

**Corrected 2026-12-25.** The first version of this page compared tools by per-session means and said Schlub was level with Playwright MCP on tokens and behind on requests on ordinary pages. The benchmark protocol measures cost per successful outcome with failed attempts included. On that measure Schlub is modestly ahead in the available runs, short of the efficiency gate, and the comparison is not matched. The [evidence section](#what-the-evidence-says) now shows both.

The question is the [vision](vision.md)'s own: can an unfamiliar agent be given Schlub in place of its usual browser tools and finish more tasks with fewer blockers, fewer workarounds, fewer model calls and less inference?

## Verdict

**Not yet.** Schlub has the most trustworthy action layer of the three tools measured here. It is not yet a replacement, and the remaining roadmap does not make it one.

| Promise in the vision | State | Evidence |
| --- | --- | --- |
| Local, lightweight, no account, service, model or telemetry | **Met** | A controller using 5.6–8.1 MB of memory in the S5 soak, six direct dependencies, held-open subprocess ([D2](decisions/D2-process-model.md), [D3](decisions/D3-integration-surface.md)) |
| Honest results, no wrong or repeated effects | **Met** | 0 false verification and 0 repeated writes in the last runs of the merged build. Playwright MCP, in a different run: 3 repeated writes in 40 ordinary sessions and 20 in 60 large-page sessions ([pre-S6](../evidence/pre-s6/README.md)) |
| Contained browsing | **Met for listed sites** | Exact grants, connection relay, host boundary ([D4](decisions/D4-host-boundary.md)). Review still owed ([status](../STATUS.md)) |
| Substantially fewer model calls, tokens and time | **Not established on ordinary pages. Ahead on large pages, on tuned tasks** | Ordinary pages, per success, unmatched runs: 5.33–5.78 requests against Playwright MCP's 6.10, short of the gate. Per session Playwright MCP is lower on requests (5.03) and time (10.2 s against 14.2–17.2 s). Large pages: 7.83 requests per success and 60/60 against 11.15 and 40/60 |
| Fewer blockers than the agent's usual tools | **Not met** | No public site without root setup. No sign-in. No screenshot. No console text |
| An unfamiliar agent uses it well | **Partly** | Agents use four of twelve tools. `batch` and `extract`, the turn-saving tools, were called 0 times in 40 ordinary sessions |
| A compact, discoverable interface | **Partly** | The list fits 16 KiB. It is also about 38% of every request's input on ordinary tasks (estimate below) |

Three findings drive everything that follows.

1. **Reach is the largest gap.** An agent's most common browser task is reading a public page. Schlub cannot do that without a root-prepared network namespace listing every origin the page loads, pinned to one IPv4 address each ([D4](decisions/D4-host-boundary.md)). Every competing tool reaches any site with no setup. Until this changes, Schlub replaces a test browser for local sites and nothing else.
2. **Turns are the cost, and Schlub's sessions are no shorter.** Each model request on an ordinary task costs about 9,800 input tokens and 2.7 seconds. Schlub's lead per success comes from failing less, not from using fewer requests in a session. Its careful answers are small and its loop is one call longer than it needs to be.
3. **The correctness record is what sets Schlub apart.** No false verification in any recorded run, and no surveyed tool documents effect verification or a rule against resending an uncertain write. Most of those tools were never run here, so this is a capability difference and a pilot result, not a measured ranking. It is worth protecting through every change below.

The current plan spends S6 to S9 on visual evidence, layout facts, an intervention contract and conditional sign-in. Those are good stages. None of them touches findings 1 or 2. This review proposed three stages ahead of them, and D17 approved them.

## What the evidence says

All figures come from the project's own records. Model runs used Claude Haiku 5.5 through Claude Code on synthetic loopback fixtures, graded by the fixture server's ledger.

### Ordinary and large pages

**Per successful outcome.** The total cost of every session, failed ones included, divided by the sessions that passed. This is the measure the [benchmark protocol](benchmarks.md#replacement-benchmark) leads with.

| Run | Tool | Passed | Requests per success | Input tokens per success | Wall per success | Repeated writes |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| Pre-S6 run 5, ordinary | Schlub main `ddb3013` | 40/40 | 5.33 | 52,346 | 14.2 s | 0 |
| | Schlub with pre-S6 changes | 40/40 | 5.78 | 56,685 | 17.2 s | 0 |
| Pre-S6 run 1, ordinary | Playwright MCP 0.0.88 | 33/40 | 6.10 | 65,216 | 12.4 s | 3 |
| Pre-S6 run 5, large pages | Schlub main | 55/60 | 14.07 | 171,148 | 33.9 s | 0 |
| | Schlub with pre-S6 changes | 60/60 | 7.83 | 81,039 | 21.8 s | 0 |
| Pre-S6 run 1, large pages | Playwright MCP 0.0.88 | 40/60 | 11.15 | 141,947 | 32.7 s | 20 |

**Per session, reported separately.** The mean over every session, passed or not.

| Run | Tool | Requests per session | Input tokens per session | Wall per session |
| --- | --- | ---: | ---: | ---: |
| Pre-S6 run 5, ordinary | Schlub main `ddb3013` | 5.33 | 52,346 | 14.2 s |
| | Schlub with pre-S6 changes | 5.78 | 56,685 | 17.2 s |
| Pre-S6 run 1, ordinary | Playwright MCP 0.0.88 | 5.03 | 53,803 | 10.2 s |
| Pre-S6 run 5, large pages | Schlub main | 12.90 | 156,886 | 31.1 s |
| | Schlub with pre-S6 changes | 7.83 | 81,039 | 21.8 s |
| Pre-S6 run 1, large pages | Playwright MCP 0.0.88 | 7.43 | 94,631 | 21.8 s |

Read this as a pilot. The Playwright rows are from a different run, so no row pair is a matched comparison. The pre-S6 changes were tuned on these tasks and seeds, and the record says so. The merged build is the second Schlub row in each group: it gained 5 large-page passes and costs 0.45 more requests per ordinary task. The per-success figures here are derived from the published per-session means and pass counts.

**Against the project's own efficiency gate** (20% fewer tokens per success or one fewer median request than the strongest baseline, with an interval, [benchmarks](benchmarks.md#proposed-gates-and-calibration)): not established on ordinary pages.

- Per success Schlub used 5–13% fewer requests and 13–20% fewer tokens than Playwright MCP in these unmatched runs.
- In the one matched run (`0ef8047`, [D12](decisions/D12-whole-task-comparison.md)) it used 6% fewer requests and 12% fewer tokens: 5.42 and 53,168 against 5.76 and 60,159.
- No matched run shows the gate's margin, so no claim follows.
- The lead comes from failing less. Per session Schlub uses slightly more requests than Playwright MCP (5.33–5.78 against 5.03) and more wall time (14.2–17.2 s against 10.2 s).
- Success and safety are ahead.

### Where a session's tokens go

Counted for this review from the unpublished run-5 transcripts on the benchmark host (40 ordinary sessions, main):

| Tool | Calls | Per session |
| --- | ---: | ---: |
| `schlub_navigate` | 40 | 1.0 |
| `schlub_observe` | 117 | 2.9 |
| `schlub_act` | 92 | 2.3 |
| `schlub_wait` | 2 | 0.05 |
| `schlub_batch`, `schlub_extract`, `schlub_events` and the other five | 0 | 0 |

Three conclusions follow.

- **A turn costs about 9,800 input tokens** (52,346 ÷ 5.33) **and 2.7 seconds** (14.2 ÷ 5.33). Nearly all of it is cached context re-read on each request.
- **The tool list is a large share of that.** The core list is about 15 KB, roughly 3,700 tokens at four bytes each. Sent with every request, that is about 38% of an ordinary session's input tokens. This is an estimate: no tokenizer was used and hosts that defer tool definitions change it. Measuring it properly is the first S13 task.
- **Answer size matters least.** The unmerged usability pass measured envelope keys at 40–50% of an action answer's bytes and about 0.3% of session tokens.

So the levers rank: remove a turn (about 10,000 tokens and 2.7 s each), shrink what is re-sent every turn (about 250 tokens per turn per KB of tool list, at four bytes a token), then trim answers.

**The loop is one call too long.** Every session starts with `navigate` and then `observe`. The second call is forced, because `navigate` returns only an address and a title. The instructions teach exactly this: "Loop: schlub_navigate, schlub_observe … then schlub_act".

**The turn-savers are invisible.** `batch` and `extract` exist to remove turns. No agent called either on ordinary pages, and no recorded run at `0ef8047` made a `batch` call at all. A capability the agent never selects has no value.

**Agents with a script tool use it constantly.** Playwright MCP agents called `browser_evaluate` 23 times and `browser_run_code_unsafe` 5 times in 40 ordinary sessions. Schlub rightly offers neither. That makes every deterministic read Schlub lacks a blocker for Schlub and a workaround for everyone else.

**Wall time is spent waiting.** In run 5, 11 actions on main and 19 on the merged build ended `outcome_unknown` across 40 ordinary sessions. An expectation that never comes true waits out its deadline, ten seconds by default. The S3 analysis counted 190 seconds across 19 such waits.

### Limits of this evidence

- One model, one harness, one host, synthetic fixtures written by this project.
- No task has ever run against a site this project did not write.
- Competitors were not rerun for this review. Stagehand, browser-use, Chrome DevTools MCP and every harness-native tool have never been measured here.
- Batches, extraction on ordinary pages, and the file tools are unmeasured in agent runs.

## What an agent needs from a website

Working from the task, not from existing tools, a browser job has ten parts. Each has a turn cost and a way to block.

| Part | What the agent needs | Schlub today | Gap |
| --- | --- | --- | --- |
| Reach | Open the page it was asked about | Loopback, or a root boundary listing every origin | Public web. Sign-in |
| Orient | Know what kind of page this is and what is in the way | Second call after `navigate` | One wasted turn. No blocker report |
| Read | The main content with its links, cheaply | `innerText` slice, no links, no cursor | Reader view |
| Locate | The one control or row it means | Strict locators, `find`, refs | Strong. `find` does not enter frames |
| Act | Input that reaches the right element once | Guarded dispatch, 14 action kinds | Strong. Custom comboboxes and date inputs cost turns |
| Confirm | Whether it worked, without re-reading | Effect states, `expect`, `check` | Strong. Slow when nothing confirms |
| Collect | Every row of a list, with coverage stated | One page at a time | Pagination and virtual lists |
| Recover | A named reason and a safe next step | 26 error codes with `next` | No consent, challenge, sign-in or HTTP-error classes |
| See | Pixels and layout when text is not enough | Nothing | S6, S7 |
| Debug | The error text and failed request of its own app | Nothing. S7 plans counts only | Diagnostics on developer sites |

Schlub is strong in the middle of the job (locate, act, confirm) and weak at both ends (reach, orient, read at the start; collect, recover, see, debug at the end). Competitors are the reverse: they reach everything and confirm nothing.

## Assumptions worth challenging

| Assumption | Where | Challenge | Proposed change |
| --- | --- | --- | --- |
| Every site beyond the machine must be listed in a root-owned boundary | [D4](decisions/D4-host-boundary.md), S5 | Correct for a fixed set of sites. It makes open browsing impossible, so the product's main use case has no path | Add an operator-selected public-web mode ([O1](#o1--public-web-access)) |
| Addresses are always reduced to origin and path | [Security](security.md#policy-enforcement), S5 | Search results, pagination and citations live in the query string. On an anonymous public page the address holds no user secret | Full link addresses in public sessions only ([O2](#o2--link-addresses-in-public-sessions)) |
| Integrate in order: S6, S7, S8, S9 | [Roadmap](roadmap.md#how-to-advance) | The evidence says reach and turns limit usefulness now. Visual and sign-in work does not address either | Three stages first ([delivery order](roadmap.md#delivery-order)) |
| A list under 16 KiB is compact enough | [D10](decisions/D10-contract-and-adapters.md) | The budget counts bytes, not use. Agents use four tools, and pay for twelve on every turn | A smaller used surface, tested as a hypothesis ([O5](#o5--a-smaller-tool-list-that-agents-actually-use)) |
| `batch` is how an agent saves turns | [Interface](interface.md#bounded-workflows) | Zero calls. A separate tool with its own grammar is not discovered | Sequences inside `act` ([O5](#o5--a-smaller-tool-list-that-agents-actually-use)) |
| "No implicit pagination" | [Interface](interface.md#s3-implemented-subset) | Right about implicit. An explicit, bounded traversal the agent names is browser mechanics, and the vision already promises list coverage | Explicit bounded traversal ([O8](#o8--collections-pagination-and-virtual-lists)) |
| Diagnostics exclude console text and stacks | [S7](roadmap.md#s7--layout-diagnostics-and-change-evidence) | For a developer's own app the error text is the single most useful fact. Page text is already returned as untrusted data | Text on operator-designated developer sites ([O12](#o12--developer-diagnostics)) |
| Fixtures written and tuned here show whole-task benefit | [D12](decisions/D12-whole-task-comparison.md) | The latest result is tuned on its own tasks. No external site, second model or held-out run exists | A replacement benchmark before further claims ([O15](#o15--the-replacement-benchmark)) |

**Kept without challenge:** no agent-supplied script, no raw protocol, a disposable profile, strict targets, honest effects, no stealth, no embedded model, one browser per controller, the held-open subprocess, and MCP, CLI and Rust parity. The evidence supports each.

## Opportunities

Each entry states usefulness, expected gain, complexity, compatibility, resources, safety and how to measure it. Gains are estimates from the cost model above unless a measurement is cited. The stage is where the [roadmap](roadmap.md#delivery-order) places it.

### O1 · Public-web access

**Stage S14. Approved in [D17](decisions/D17-replacement-readiness.md). Not enabled before an independent security review.**

- **What.** An operator option at launch that lets the session open any public `http` or `https` site. The existing connection relay, which already carries every browser connection in local mode, resolves each name itself and connects only to public addresses. It refuses loopback, private, link-local, carrier-grade NAT, metadata, multicast, unspecified, documentation and reserved ranges in every notation, and connects to the address it checked so a second lookup cannot redirect it. A stronger variant puts the same rule in a root-prepared boundary for hosts that need enforcement outside the browser.
- **Usefulness.** Decisive. It is the difference between a fixture driver and a browser.
- **Expected gain.** Blockers, not turns: tasks on public sites go from impossible to possible. Against fetch tools it adds script-rendered pages and interaction.
- **Complexity.** Medium. The relay gains name resolution and an address classifier (a few hundred lines, no new dependency). The boundary script gains a public rule set. Most of the cost is the gate and the review.
- **Compatibility.** Additive and off by default. Listed-origin and loopback behavior is unchanged. A session is either listed-origin or public at page level. Mixing the two is refused, because reading a private page and then opening a public address is an exfiltration path.
- **Resources.** One resolver lookup per new host. No new process.
- **Safety.** The page is untrusted in every mode. Private networks stay unreachable. No sign-in state exists to steal. The residual risk is the one local mode already documents: a browser bug or renderer exploit that ignores the proxy, which only the boundary variant stops. No stealth, no fingerprint changes, no challenge solving. This is still stricter than every competitor's default.
- **Benchmark.** Address-class matrix, a rebinding fixture, zero arrivals at private and loopback listeners, and a packet capture showing every connection through the relay. Then the archived public pages of the [replacement benchmark](benchmarks.md#suites) (suite R3), served under stand-in public addresses.
- **Decided 2026-12-25.** As close to plug-and-play as isolation allows: one operator option and no root, if an independent review shows the relay's isolation is adequate. The boundary variant is kept, and becomes the requirement if the review says it is not. Independent review is a prerequisite for enabling the mode. An explicit option also lets pages on listed origins load public subresources for local development ([design](security.md#public-web-mode-planned)).

### O2 · Link addresses in public sessions

**Stage S14.**

- **What.** In a public session with no sign-in, links and the current address are returned whole, up to a byte cap. Listed-origin and signed-in sessions keep today's reduction.
- **Usefulness.** High for research: an agent cannot cite, compare or follow a search result it cannot read.
- **Expected gain.** Removes a blocker class. Saves the click-to-discover turn per followed link.
- **Complexity.** Small. One policy branch with tests.
- **Compatibility.** Mode-dependent output. No change elsewhere.
- **Resources.** More bytes per link, bounded by the read budget.
- **Safety.** An anonymous disposable session holds no user secret in an address. The rule must be tied to the session mode, never to a request argument.
- **Benchmark.** Synthetic sensitive markers must stay withheld in every other mode. Citation tasks in the replacement benchmark.

### O3 · Navigation answers that carry orientation

**Stage S13.**

- **What.** `navigate` returns a bounded brief by default: title, address, blockers, counts of fields, buttons and links, the heading outline, and the first part of the semantic view within a small budget with a cursor. A page too large to read whole returns the outline and names `find`.
- **Usefulness.** High. Every task starts with a navigation.
- **Expected gain.** Up to one request per navigation, about 19% of an ordinary session, if agents stop making the forced second call. Unproven: the `write-delta` experiment showed agents re-read after writes regardless of what the answer held ([S5 report](../evidence/s5/bench/write-delta-87b32d2/README.md)). Navigation differs because the agent has no prior view to trust, and the instructions will stop telling it to observe.
- **Complexity.** Small. The read exists. The work is the default, the budget and the instructions.
- **Compatibility.** Larger navigation answers. `return: "none"` stays for scripts.
- **Resources.** One accessibility read per navigation that most sessions make anyway.
- **Safety.** The brief is page data and carries the same untrusted marking.
- **Benchmark.** Paired arms on ordinary and held-out tasks. Adopt only if requests fall with the interval excluding zero and success and safety hold.

### O4 · Action answers that carry the right evidence

**Stage S13, experiment only.**

- **What.** The agent stops choosing a return form. The server chooses: a new document returns the navigation brief, a small change returns the changed part, a silent result returns the `check` read's outcome.
- **Usefulness.** Medium. It targets the 80 re-reads after writes that `write-delta` did not remove.
- **Expected gain.** Up to 0.3 requests per task on the evidence so far. Honest expectation: small.
- **Complexity.** Small to medium. It reuses the delta and brief paths.
- **Compatibility.** Removes `return` from the compact schema, the field 71% of acts set themselves.
- **Resources.** None beyond today's reads.
- **Safety.** Must never present a change as proof of the intended effect. `verified` keeps its meaning.
- **Benchmark.** Paired arms. Keep it off unless re-reads after writes fall and repeated writes do not rise.

### O5 · A smaller tool list that agents actually use

**Stage S13.**

- **What.** Change the MCP projection, not the contract. A candidate default of six tools: `navigate`, `observe` (absorbing `wait` as an `until` condition), `act` (absorbing `batch` as `steps` and `dialog` as an action kind), `extract`, `tab`, and one tool for the rare calls (`session`, `request`, `events`, `describe`). Rewrite the instructions around answers that carry the page and sequences in `act`. Keep the full list as a preset. Never change the list during a session, which would invalidate the host's cache.
- **Usefulness.** High. It attacks the per-turn cost and the discoverability failure together.
- **Expected gain.** Halving the list saves roughly 1,900 tokens per request, near 19% of ordinary-session input (estimate). Sequences save a request per extra step when used: a six-field form goes from several requests to one or two.
- **Complexity.** Medium. Schema generation, parity tests, golden transcripts for both presets.
- **Compatibility.** Tool names change before v1. CLI, stdio and Rust requests do not. Merged tools can confuse a model as easily as help it, so the candidate must win a paired comparison or be dropped.
- **Resources.** None.
- **Safety.** Every step of a sequence passes the same guard and policy. A sequence stops at the first failure and never reruns a step, as `batch` does now.
- **Benchmark.** List bytes, share of sessions that use a sequence where the scripted optimum does, requests and tokens on the three planned arms. More than one model is required because surface preferences are model-specific.
- **Decided 2026-12-25.** The tool count and description size are hypotheses to measure, not limits. The 16 KiB ceiling stays as the guard. Discoverability is an acceptance requirement ([roadmap](roadmap.md#requirements-for-every-agent-facing-change)).

### O6 · A reader view

**Stage S14.**

- **What.** A text view that isolates the main content, keeps headings, lists and tables, shows links with their refs and addresses, and pages by cursor. `find` enters frames.
- **Usefulness.** High. Reading is the most common task and today's text view is a truncated `innerText` slice with no links.
- **Expected gain.** Fewer requests and far fewer tokens than paging the semantic view on article and documentation pages. Unmeasured.
- **Complexity.** Medium. A content-scoring pass in the isolated world plus rendering. Reusing an existing readability library is an adoption-time choice.
- **Compatibility.** A new view or an option on `text`.
- **Resources.** One DOM walk, bounded like other reads.
- **Safety.** Hidden text is excluded as `find` already does. Output is untrusted page data.
- **Benchmark.** Content recall and boilerplate share against reference text on a fixed page set. Reading tasks against harness fetch tools.

### O7 · Blockers named

**Stage S14.**

- **What.** Navigation and observation answers list what is in the way, by kind: script dialog, modal, consent banner, challenge, sign-in required, HTTP error, network error, blocked origin, empty page. Structural signals (a pending dialog, a status code, a top-layer modal) are separated from heuristic ones (consent and challenge patterns). An `occluded` error names the covering element's dismiss controls. A consent banner is reported with its accept, reject and settings controls. A challenge returns `human_required` at once.
- **Usefulness.** High on the public web, where banners and interstitials are routine.
- **Expected gain.** One to three requests per obstructed page, and fewer false "the site is broken" reports. Unmeasured.
- **Complexity.** Small to medium. Classification and naming the controls. No rule list and no dependency.
- **Compatibility.** A new field. New `next` values need the schema to list them ([finding](#findings-outside-the-assignment)).
- **Resources.** A few hit tests per read.
- **Safety.** A wrong label wastes a turn, so each kind needs the project's existing bar for classifiers: ten positive and ten negative fixtures and 90% precision and recall ([visual](visual.md#layout-and-accessibility-evidence)). Accepting a banner would grant tracking consent the user never gave, and rejecting one is still a decision made for the user, so Schlub makes neither.
- **Benchmark.** Per-kind precision and recall. Obstructed-task requests against baselines. Zero consent controls activated by Schlub.
- **Decided 2026-12-25.** Identify consent controls and leave the decision to the agent. The operator option to reject banners, the rule-list experiment and a privacy signal header in the first version of this entry are withdrawn.

### O8 · Collections: pagination and virtual lists

**Stage S15.**

- **What.** `extract` gains an explicit `across`: scroll a named panel, or activate a named next or load-more control, collecting rows by a declared key until the end, a row cap, a step cap or the deadline. The answer states pages, steps, rows, why it stopped and whether coverage is complete. It stops on any dialog, new tab, origin change or blocker.
- **Usefulness.** High. No competitor has it. Agents currently spend two requests per page or write script.
- **Expected gain.** A ten-page table falls from about twenty requests to between one and three. This is the largest multiplier in this list.
- **Complexity.** Medium. It reuses extraction, scroll-to-find and the dispatch guard. The care is in deduplication and stopping rules.
- **Compatibility.** Amends "no implicit pagination" to "no implicit pagination, explicit bounded traversal". Replaces nothing.
- **Resources.** Bounded rows held per session, a cap on activations, a minimum delay between pages on public sites, and one cached `robots.txt` read per origin.
- **Safety.** One list on one origin, named by the agent. No link following, so it is not a crawler. Each activation passes the guard.
- **Benchmark.** Exact row sets on paged, infinite, virtual and load-more fixtures, with a list that changes underfoot reporting incomplete coverage. A disallowed next page stops the traversal with zero requests to it.
- **Decided 2026-12-25.** Approved. Automatic traversal respects applicable site restrictions and `robots.txt`: it stops on a disallowed address, an unreachable `robots.txt`, a rate-limit answer, a challenge or a sign-in, and honors a published delay ([S15](roadmap.md#s15--forms-collections-and-page-data)).

### O9 · Forms: discovery, constraints and feedback

**Stage S15.**

- **What.** Field records gain required, invalid, the error and hint text, type, range, pattern, length and choices. Each form reports its submit control and whether it sends data. Sequences in `act` fill several fields and return each field's read-back and validity. `select` works on ARIA comboboxes. Native date, time, colour and range inputs take a plain value.
- **Usefulness.** High. Forms are where most writes happen.
- **Expected gain.** One to four requests per form, and no submit-to-discover-errors round trip.
- **Complexity.** Medium. The facts are DOM properties. Comboboxes need a fixed open, pick and verify routine.
- **Compatibility.** Additive fields. S4a rejected a separate multi-fill tool because `batch` covered it. Sequences in `act` keep that reasoning and fix the discovery problem.
- **Resources.** Bytes per field record, within the read budget.
- **Safety.** Protected fields stay withheld. Error text is page data. Marking which controls submit lets a harness ask before writes.
- **Benchmark.** Field facts against a DOM oracle. Invalid input yields zero saves and an error naming the field. Form tasks in paired agent runs.

### O10 · Page data

**Stage S15.**

- **What.** A view that lists what the page already declares: JSON-LD, OpenGraph and meta fields, canonical, next, previous and alternate links, feeds, and embedded state blocks by name and size. Typed extraction reads a named path from them.
- **Usefulness.** Medium to high on product, article and event pages. JSON-LD is on 41% of pages.
- **Expected gain.** One call instead of locating each field.
- **Complexity.** Small to medium.
- **Compatibility.** A new view. No extra network requests, and no probing of well-known addresses.
- **Resources.** Bounded parse of blocks already in the document.
- **Safety.** Declared data can differ from what a person sees, so it is labeled as page-declared and never as verified. A filter drops key-like values. Off in signed-in sessions by default.
- **Benchmark.** Inventory against an oracle. A page whose declared data contradicts its visible text must carry the label.

### O11 · Visual evidence

**Stage S6, as planned.**

- **What.** The approved S6 scope, with three additions: images sized to the receiving model's documented limit by default with the scale reported, no image when nothing changed, and geometry as text before pixels.
- **Usefulness.** High for interface work, canvas and visually ambiguous pages.
- **Expected gain.** Removes a blocker class. An image costs tokens, so the default stays text.
- **Complexity.** As planned. The gate is the larger part.
- **Compatibility.** A new opt-in tool.
- **Resources.** Decoded-memory and byte caps as planned.
- **Safety.** As planned: deny a capture that would include protected content.
- **Benchmark.** The S6 gate plus a multimodal agent pilot.

### O12 · Developer diagnostics

**Stage S7a.**

- **What.** On sites the operator marks as the developer's own (loopback by default), return bounded console messages, uncaught errors with a few frames, and failed requests with method, status and address within policy. Other sites keep the planned counts only. No bodies or headers anywhere.
- **Usefulness.** High for coding agents. It is the reason they reach for Chrome DevTools MCP.
- **Expected gain.** Turns a guess into a fact on debugging tasks. Playwright agents made 10 console or network calls in 40 ordinary sessions.
- **Complexity.** Small to medium. Event capture with caps and a cursor.
- **Compatibility.** Changes the S7 exclusion for designated sites only.
- **Resources.** A bounded ring of messages.
- **Safety.** Console text is page-controlled and marked untrusted, like page text. The designation is the operator's at launch.
- **Benchmark.** Seeded errors reported exactly. A debugging pilot against Chrome DevTools MCP and Playwright MCP.

### O13 · Shorter waits when nothing will confirm

**Stage S13, experiment only.**

- **What.** When an expectation is unmet and the page has been quiet since the write (no request in flight, no change, no navigation), return `outcome_unknown` early instead of at the deadline.
- **Usefulness.** Medium. It targets the wall-time gap to Playwright MCP.
- **Expected gain.** Two to four seconds on tasks with a silent result. No change in requests.
- **Complexity.** Medium. It needs in-flight request tracking, which the `network-hints` experiment began. The usability pass considered the same change and declined it without that tracking, so the tracking comes first.
- **Compatibility.** Same effect states, sooner.
- **Resources.** None.
- **Safety.** It can only turn a late `verified` into an early `unknown`, never the reverse. A fixture with a delayed confirmation must still verify.
- **Benchmark.** Wall time and the count of confirmations missed.

### O14 · Sign-in

**Stage S9, unchanged, with a decision point.**

- **What.** Keep [D16](decisions/D16-authenticated-browsing.md). Count tasks stopped by sign-in in the replacement benchmark. After S14, decide with that number whether the dedicated operator-provisioned profile that [D15](decisions/D15-product-scope.md) deferred deserves its own proposal.
- **Usefulness.** Very high. After public reach, sign-in is the largest remaining blocker class.
- **Expected gain.** Not estimated.
- **Complexity.** High, as D16 records.
- **Compatibility.** None now.
- **Resources.** None now.
- **Safety.** Competitors solve this by borrowing the user's everyday profile. Schlub should keep refusing that.
- **Benchmark.** The sign-in blocker rate, and the S9 matrix when its time comes.

### O15 · The replacement benchmark

**Stage S13, before any behavior change. Approved in D17 as the primary measure.**

- **What.** The measurement that answers this review's question. Suites: today's fixtures as a regression, the sealed held-out suite, self-hosted site replicas, archived public pages replayed locally, and an optional live read-only probe that never gates. Baselines: Playwright MCP, agent-browser, Chrome DevTools MCP, the harness's own fetch tool on reading tasks, and Stagehand with its inference counted. Three arms: Claude Code with Claude Haiku, Claude Code with Claude Opus, and Codex with a GPT model, with native browser integrations where a repeatable run is practical. The agent receives only the tool list and server instructions. Results lead with success, then blockers and workarounds, then inference per successful outcome. The held-out suite and its harness come from the usability pass and are reused, not rebuilt.
- **Usefulness.** Decisive. Without it every gain above is an estimate.
- **Complexity.** Medium to high. Most of the harness exists.
- **Resources.** A budgeted model run, authorized separately. Never a commit prerequisite.
- **Safety.** No real accounts, no external writes.
- **Detail.** [Replacement benchmark](benchmarks.md#replacement-benchmark).

### O16 · Site-offered agent surfaces

**Watch. No stage.**

- **What.** WebMCP tools declared by a page, Markdown served on request, `llms.txt`.
- **Usefulness.** Low today, possibly high later. WebMCP is an origin trial and its form API is unsettled.
- **Disposition.** Do not probe for any of them. When WebMCP stabilizes, list a page's declared tools in the page-data view as untrusted data, and treat a call as an action under policy. An agent can already open a site's `llms.txt` itself.

## Prioritized recommendations

| Rank | Recommendation | Opportunities | Why this rank |
| --- | --- | --- | --- |
| 1 | Measure replacement honestly before changing anything | O15 | Every later decision needs a baseline that was not tuned here |
| 2 | Cut a turn and the per-turn overhead | O3, O5 | The cheapest large gain. Interface work only. It would turn a small per-success lead into one that meets the gate, if it holds |
| 3 | Public-web access and its review | O1, O2 | The largest gap. The review takes calendar time, so commission it early |
| 4 | Name blockers and add a reader view | O7, O6 | They make public reach usable |
| 5 | Collections and forms | O8, O9 | New ground no competitor covers. Large multipliers on common tasks |
| 6 | Page data | O10 | Useful, smaller, and delivered with forms and collections |
| 7 | Ship visual evidence as approved | O11 | Already designed. Needed for interface work on local sites |
| 8 | Developer diagnostics | O12 | Closes the debugging gap without a script tool |
| Experiments | Adaptive action answers, early stop on quiet pages | O4, O13 | Adopt only on a measured win |
| Decision point | Sign-in beyond D16 | O14 | Needs the blocker rate first |

Ranks 5 to 8 follow the maintainer's order of 2026-12-25 (S13, S14, S15, then S6 and S7). The first version of this page put visual evidence fifth.

## Rejected and deferred

| Item | Disposition | Reason |
| --- | --- | --- |
| Stealth, fingerprint changes, challenge solving, proxy or address rotation | **Reject** | Deceives sites. Sold by hosted vendors as identity, which a local tool cannot honestly supply. A challenge is a stop |
| A model inside the tool (`act`, `extract` by instruction, self-healing selectors) | **Reject** | The agent already has a model. It doubles inference and hides judgment |
| Agent-supplied page script or raw protocol access | **Reject** | Removes every guarantee Schlub offers. Add the deterministic read an agent would have scripted. Revisit only if a class of developer tasks stays blocked after S7a |
| Attaching to the user's everyday browser, cookie import, a credential vault, autofill | **Reject** | [D15](decisions/D15-product-scope.md) and [D16](decisions/D16-authenticated-browsing.md). The harness owns secrets |
| Hosted browsers, remote endpoints, fleets | **Reject** | Retired with S10 |
| Automatic consent handling: rejecting or accepting banners, bundled rule lists, privacy signal headers | **Not planned** | Decided 2026-12-25. Schlub identifies the controls and the agent decides. Revisit only by a new decision |
| Crawling, sitemap walking, search | **Reject** | The harness has search and fetch. Traversal stays one named list |
| A fetch path without a browser, automatic Markdown negotiation, `llms.txt` probing | **Reject** | Duplicates harness fetch tools, and served-to-bots content can differ from the page |
| Performance traces, Lighthouse, heap snapshots, throttling, accessibility audits | **Reject** | Chrome DevTools MCP and axe do these well. Schlub returns page facts |
| A pixel-coordinate control loop | **Reject** | The costliest loop per turn. S6 keeps a checked point-to-target route for canvas |
| Session video, timelines, HAR and response bodies | **Defer** | As D15. Paired evidence first |
| Recorded workflow replay and site-API learning | **Defer to the harness** | Stored site knowledge and write detection are judgment and state. Schlub's sequences are the deterministic part |
| Per-site playbooks in the tool | **Reject** | Upkeep without end. A harness skill can hold them |
| A compact text encoding of answers | **Defer** | Answers are a small share of tokens |
| A resident daemon or shell bridge | **Defer** | As D15. The held-open subprocess works |
| PDF text and OCR | **Defer** | As D15. Hand the file to the harness's document tools through the collect folder |
| Paired pixel differences | **Make conditional** | Build S7b only if facts and a single capture leave tasks unanswered |
| Other engines | **Reject** | No silent engine substitution. Unchanged |
| Rich-text editing: selecting a word or range in an editor, reading and applying formatting | **Capability gap, not yet planned** | Recorded 2026-12-25 from the usability pass (H06: no way to select a word or see formatting); today an agent can only type into an editor. Plan with S15's form input or after it, with its own fixtures (`contenteditable` and common editor widgets), sealed tasks and a selection-rate target. Not S13 work |

## Decisions recorded

The maintainer decided on 2026-12-25. [D17](decisions/D17-replacement-readiness.md) holds the record.

1. The replacement benchmark is the primary measure. Success, blockers and workarounds, and inference per successful outcome come first. Per-session figures are separate. No superiority claim without matched evidence.
2. S13, S14 and S15 are approved, in that order, all ahead of S6. Stage identifiers are kept.
3. Public-web mode is as close to plug-and-play as isolation allows: no root if adequate isolation is independently shown, the boundary kept, independent security review before enabling, and explicit public resource loading for local development.
4. Bounded traversal, structured form support, reader views, declared page data and developer-site diagnostics are approved. Traversal honors site restrictions and `robots.txt`. Consent controls are identified, never activated.
5. Benchmark coverage is planned for Claude Code with Haiku and with Opus and for Codex with a GPT model, with native integrations where testable. Model-driven runs need separate authorization.
6. The plan is reconciled with the usability pass and the held-out benchmark, keeps the sealed tasks sealed, and puts the schema drift in S13's first build item.
7. Discoverability and intuitive use are design requirements. Tool count and description size are hypotheses.

## Findings outside the assignment

Found while reading. None was changed, because each is production code or archived evidence. Each now has a place in the plan.

- **`next` values missing from the published schema.** `src/protocol/outcome.rs` emits `resolve_dialog`, `list_tabs`, `focus_tab` and `list_downloads`. The result schema's `next` list in `src/protocol/registry.rs` omits them. A client validating results against the schema would reject valid errors. Low risk to fix, with a regression test. It is the first build item of [S13](s13.md#increment-1-contract-hygiene).
- **Stale documentation.** [Comparison](comparison.md) stops at S4a. The interface page still describes "10 tools and about 14.5 KB" in its S3 section. Tool-list byte counts differ across pages and the current core figure is not recorded. This pass fixed only the "not merged" notes for the pre-S6 work and the README's stage sentence. The rest is in S13's first build item.
- **Pre-S6 intervals.** The evidence says they came from a separate script that is not in the repository. S13's first build item adds cross-build pairing to the bench.
- **Unmerged usability work.** Branch `t3/schlub-usability` holds interface wording and ID changes, a held-out benchmark harness and its own record. It was not merged into this branch. On 2026-12-25 its committed changes were read and reconciled with the plan ([D17](decisions/D17-replacement-readiness.md#6-reconciliation-with-work-in-progress)): S13 starts after it is merged or declined and redoes none of it.
- **Gate audit.** Merged in PR #15 while this review was open. Its rules apply to every new gate: a failed, skipped or empty check fails, and a criterion whose run is not authorized is `blocked`.

## Limits of this review

- Competitor facts come from documentation and source read on 2026-12-24. Nothing was installed or run. Labels are in the [competitive analysis](competitive-analysis.md).
- Gains are estimates from one model's cost profile. A model with cheaper turns or a host that defers tool definitions changes the ranking between O3 and O5.
- The sealed held-out suite's summary and the opening of its README were read to confirm it exists and how it is graded. No task, result or transcript was read, and nothing here was shaped by its content.
- Per-success figures for the pre-S6 runs are derived from published per-session means and pass counts, not recomputed from transcripts.
- The tool-use counts come from host transcripts that are not published with the evidence.
- No human trial of any proposed prompt or operator flow has been run.

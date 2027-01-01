# Staged development roadmap

[Current state](../STATUS.md) · [Coding instructions](../AGENTS.md) · [Decision log](decisions.md)

**S1–S5 are approved and merged ([S4b record](s4b.md), [S4c record](s4c.md), [S5 record](s5.md)), and the [pre-S6 optimization pass](optimization.md) merged in PR #14.** The original first three gates below remain as historical specifications. See the [S1](../evidence/s1/README.md), [S2](../evidence/s2/README.md) and [S3](../evidence/s3/README.md) reports for actual coverage and deviations. The maintainer approved the S4–S8 priorities and retirement of S10 and S11 in [D15](decisions/D15-product-scope.md). [D16](decisions/D16-authenticated-browsing.md) records the approved conditional path for S9. [D17](decisions/D17-replacement-readiness.md) (approved 2026-12-25, after the [agent-native review](agent-native-review.md)) adds S13, S14 and S15, places them ahead of S6 and amends S6, S7, S9 and S12. [D18](decisions/D18-page-interface.md) (approved 2026-12-27, after S13's sealed shortfall and the [architecture review](s13-architecture-review.md)) adds S13b, splits S6 and sets the current order. No implementation or release is authorized here.

## How to advance

Integrate in the [delivery order](#delivery-order): S13, S13b, S14, S6a, S15, S6b, S7, S8, S9, then S12. Stage identifiers are stable references kept for continuity and no longer match the order. S10 and S11 are retired identifiers. Substeps within a stage run in order. Dependencies describe technical readiness. Each assignment still needs authorization. Each gate needs a versioned fixture pack, independent grader, declared limits, exact commands, resource measurements, before/after client examples and [redacted evidence](validation.md#gate-evidence-record). Rerun earlier gates for affected paths. Preserve failed seeds. A skipped mandatory check blocks advancement. Changes of scope require a recorded maintainer decision.

For every new operation test success, denial, malformed input, cancellation, deadline, stale state, overload and teardown across applicable adapters. Require matching normalized outcomes, no wrong-target input, duplicate dispatch, false verification, prohibited output or unbounded work. Publish unavailable combinations and show a safe next step. Keep the default MCP list below the S3 ceiling of 16 KiB, measure full host context separately and test any opt-in groups with real clients. No model or real account is needed for correctness. Follow the [benchmark protocol](benchmarks.md) before making comparative claims.

### Requirements for every agent-facing change

Approved in [D17](decisions/D17-replacement-readiness.md). They apply from S13 onward.

1. **Discoverability is part of acceptance.** A capability is delivered when an unfamiliar agent finds and uses it. Measure the selection rate: the share of sessions that use the capability among those whose scripted optimum does, per harness and model. The default bar is half of those sessions on every arm. A capability that misses it is redesigned or left out of the default list. Documentation is not a fix.
2. **Prefer work the agent does not have to ask for.** In order: a default in an answer the agent already receives, an option on a tool it already calls, a new tool. A new tool needs a measured selection rate. Deterministic browser-side work that removes a model turn is preferred over guidance that asks the model to do it.
3. **Tool count and description size are hypotheses.** The 16 KiB ceiling in [D10](decisions/D10-contract-and-adapters.md) remains the guard. Below it, the right size is whichever lowers total inference per successful task in paired runs. No stage passes or fails on a byte target alone.
4. **Measure per successful outcome.** Report success, blockers, workarounds and total inference per success including failed attempts, in that order. Report per-session figures separately. Make no claim of superiority without matched evidence ([replacement benchmark](benchmarks.md#replacement-benchmark)).
5. **Two kinds of evidence.** Deterministic criteria need no model and gate every commit. Model-driven evidence needs a separately authorized run. Until that run exists the gate is `blocked`, not passed ([gate rules](guide.md#gate-audit-2026-12-24)), and a change to default agent-facing behavior stays behind a preset or experiment.
6. **Keep held-out tasks held out.** Develop on the development suites. Run a sealed suite once per stage as confirmation. Whoever changes Schlub sees its aggregate results only ([integrity rules](benchmarks.md#held-out-integrity)).

## Delivery order

| Order | Stage | Requires | Also needs |
| --- | --- | --- | --- |
| 1 | [S13 Turn economy](#s13--turn-economy) | S5 | **Closed, gate not met** |
| 2 | [S13b Page interface](#s13b--page-interface) | S13 closed (done) | Authorized model runs for its evidence |
| 2, beside S13b | [Preparing the public-web review](security.md#preparing-the-review) | — | Documents only, assigned 2026-12-28. The reviewer is named separately |
| 3 | [S14 Public web and blockers](#s14--public-web-and-blockers) | S13b closed, for its agent-facing work | An independent security review before public-web mode is enabled |
| 4 | [S6a Basic screenshot](#s6a--basic-screenshot) | S5, S4, S13b | — |
| 5 | [S15 Forms, collections and page data](#s15--forms-collections-and-page-data) | S13b. S14 for traversal on public sites | — |
| 6 | [S6b Full visual evidence](#s6b--full-visual-evidence) | S6a | — |
| 7 | [S7 Layout, diagnostics and change evidence](#s7--layout-diagnostics-and-change-evidence) | S6b for captures. Its diagnostics need only S5 | A recorded decision before S7b |
| 8 | [S8 Human intervention contract](#s8--human-intervention-contract) | S7 | — |
| 9 | [S9 Authenticated browsing](#s9--authenticated-browsing) | S8 | [D16](decisions/D16-authenticated-browsing.md) conditions |
| 10 | [S12 Stable public release](#s12--stable-public-release) | Every stage above, with S9a and S9b dispositions | [Issue #3](https://github.com/Cheeks2184/Schlub/issues/3) and the relay review |

S13b comes first because an agent that cannot see a page's text cannot use a wider reach, and public pages hold more plain text than the fixtures. [E1](benchmarks.md#e1--did-the-text-reach-the-agent) has since found needed text missing in only 7% to 10% of S13's struggling sessions. That does not support hidden text as a main cause there, so this order rests on those two reasons and on making Schlub's answers true. S6a comes before S15 because some pages cannot be read without pixels, and every surveyed rival has a screenshot. The earlier reasons for S14 and S15 ahead of the rest of S6 stand ([review](agent-native-review.md)). Each assignment still needs authorization.

### State of the plan

| State | Items |
| --- | --- |
| **Assigned** | S13b increments 1 to 4 (Alternative A behind a switch, and E2), once this plan is merged |
| **Prepared** | [E2's pages and rules](../evidence/e2/README.md), not run. The [review package](public-web-review.md) for public-web mode, waiting for a reviewer |
| **Approved direction, own assignment later** | S14, S6a, S15, S6b, S7a, S8, S9, S12, in the order above |
| **Experimental, adopted only on evidence** | Alternative A as the default. Alternative B, the page-first tool surface |
| **Design study only** | A read-only page query (E6) |
| **Done** | E1: P1 rejected. It reopens [what follows increments 1 to 4](decisions/D18-page-interface.md#after-e1) |
| **Commissioned when the stage approaches** | The tasks of E3 and E4, and sealed suite 3, each by an independent author |
| **Deferred** | Early stop on an unmet expectation, S7b until its decision, page annotations and image comparison until S6b, delegated sign-in until S9 |
| **Declined** | PR #21 as it stands, `compact-tools`, `strict-expect`, any script that can change a page, an embedded model or planner |
| **Only after a [checkpoint](decisions/D18-page-interface.md#reconsideration-checkpoint)** | Wrapping an existing tool (Alternative D), narrowing the product to programs |

## S1 — One complete browser task

**Objective and prerequisites.** Starting from the planning commit, prove a small Rust controller can complete one real form flow on Linux. Need a supported sandboxed Chromium, Rust toolchain and isolated loopback fixture environment. No other stage required.

**Build in order**

1. Add the minimum package, lockfile, local fixture and grader. Establish formatting, lint, test and license checks. Make a labeled city field, submit button, delayed confirmation and server-side counter.
2. Time-box the [backend comparison](technology.md#s1-backend-selection-procedure) to launch, attach, navigate, read, fill, click, wait and close. Record D1. Retain one backend.
3. Implement a single disposable job via stdin, the straight-line [fixture request](interface.md#bounded-workflows), semantic and text reads, strict top-frame label/role/ref targeting, bounded readiness and honest dispatch reporting. Use a private pipe, fresh data root, sandbox checks, exact fixture origin and enforced external network isolation.
4. Handle missing engine, timeout, cancellation, process exit and cleanup. Measure cold start, command latency and memory. Do not add daemon, MCP, stored accounts, full HTTP service or general batch interpreter.

**Deliverables.** One local executable, reproducible fixture, machine-readable result, backend decision, environment manifest, baseline and short build/run guide.

**Automated tests.** Verify delayed success, wrong label, ambiguous button, replaced element, stalled response, failed launch, lost browser after dispatch, repeated close and cleanup. Use a second controlled origin to verify denied redirects and subresources. Include a reference Playwright run on the same fixture.

**Gate.** 30/30 fresh runs produce the expected text and exactly one server write each. Zero wrong-target or duplicate writes across negative cases. Both off-origin cases are blocked, with zero arrivals at the second origin and no traffic escaping the test boundary. All failures return within deadline plus a documented cleanup grace of at most five seconds on the reference host. No surviving owned process, profile or listening debug port. Publish measurements even if disappointing.

## S2 — One contract across clients

**Objective and prerequisites.** S1. Give shell, MCP and programmatic clients the same disposable capabilities without a resident service.

**Build.** Define closed versioned requests, schemas, capability discovery, effect receipts, bounded artifacts where needed, cancellation, error taxonomy and a per-lifetime request ledger. Add an async Rust client, local persistent subprocess mode (`schlub stdio`), stdio MCP projection, CLI JSON and doctor. Keep one disposable session per client lifetime. Document clean-host installation and integration recipes.

**Deliverables.** Golden transcripts, focused schema/help, client examples, host compatibility table, supported version policy and a comparison of the closest existing tools.

**Automated tests.** Replay identical success, invalid input, ID conflict, unsupported, timeout and cancellation cases through all adapters. Test malformed framing, duplicate keys, output caps, MCP negotiation and stdout cleanliness.

**Gate.** All golden outcomes match after normalizing runtime IDs and timing. Each adapter completes the S1 task in ten consecutive independent runs. Two independent MCP clients pass discovery, tool call and cancellation. Record Codex, Claude Code and T3 Code smoke evidence or label each unverified integration explicitly. No hidden service or network dependency.

## S3 — Reliable action and observation loop

**Objective and prerequisites.** S2. Reduce controller turns while keeping the agent informed about uncertainty.

**Build.** Add stable scoped refs, semantic/structure/text/delta views, cursors, dirty-state tracking and event replay. Implement strict locators, actionability, scrolling, keyboard, pointer, touch, drag and form semantics. Add predicates, typed extraction, bounded conditional batches, pre-armed verification and partial results. Include same-document routing, shadow content and virtual lists.

**Deliverables.** Interactive agent guide, versioned dynamic fixture pack, extraction and diff examples, actionability matrix and token/call measurement harness.

**Automated tests.** Compare diff reconstruction with full reads. Exercise stale handles, recycled rows, duplicate names, overlays, nested scroll, delayed fonts, controlled fields, IME/Unicode, long polling, event gaps and cancellation between steps.

**Gate.** Each mandatory dynamic workflow passes ten seeded repetitions. A 100-seed mutation run produces zero wrong-node actions. Compatible complete deltas reconstruct the filtered view exactly. All stale bases and missing scopes fail explicitly. A conditional three-step task uses one caller request and makes at most one intended write. Report observation bytes and real or explicitly estimated tokens.

## S4 — Complete browser surfaces

**Requires S3.** Extend the existing loop without making retries or targeting less predictable. Keep sites synthetic and isolated through this stage.

### S4a · Recovery and scale

Follow the [S4a handoff and acceptance tests for all ten recommendations](s4a.md). Use the [completed S3 baseline and analysis](comparison.md#merged-build-follow-up). Optimize for fewer model turns per successful task under the same safety constraints. Cheap scripted calls alone missed both a verification error and costly recovery.

1. **Fix both correctness defects before optimization.** First exclude preparation from verification, then restore lost reasons and safe observed values on unmet expectations. Pair T8 prep-only scrolling with a real post-input change. Establish the comparison point after actionability scrolling and immediately before input. Recheck target identity. Reproduce T6 seeds 1 and 2 with a deterministic client, a server-only write, delayed confirmation, no effect and lost replies. Contrast same-ID replay with a new intent. Include T3's reformatted and rejected input, T1 ambiguity and a no-op.
2. **Make recovery cheap.** Distinguish proven delivery, uncertain delivery and an unmet expectation across adapters. Review any effect change against D10. Preserve the last safe read-back, ambiguity reason and next safe observation in a bounded result. Stop early for a permanently invalid predicate. A condition that can still become true gets its deadline. Show how to report unconfirmed work without resending it. Never infer application success from a request status alone.
3. **Reduce unnecessary model turns.** Improve instructions, semantic field values and checked or selected state, and remove unusable option targets in closed selects. Add the benchmark summary measures and visible-result controls. Evaluate network hints, default action deltas and compact multi-field fill separately under the [benchmark protocol](benchmarks.md) before adopting them. Keep explicit uncertainty even when it costs a turn. Reconcile obsolete discovery hints, especially `record`.
4. **Retain scale coverage.** Exercise large and incomplete AX reads, cursor expiry, duplicate names beyond cutoffs and a known small scope in a huge document. Compare scoped collection with the current full read.

**Acceptance.** Prep-only scroll never verifies an effect. The positive control detects the intended post-input change. The ledger sees one intended write after replay and none on refusal. Lost replies never trigger automatic resubmission. Two intentional clicks with distinct IDs on a repeatable control must yield exactly two entries. Stop unconfirmed without feedback. Rejected input and no-op controls produce zero saves and no false verification. Report reformatting accurately. The successful form saves the right values once. Require a usable bounded scoped read on the large fixture, explicit gaps and no inferred uniqueness from partial data. Measure peak bytes and p95 at each size. Publish recovery calls, timeout cost, repeated writes and report accuracy. Label model-turn benefit unverified until a matched agent rerun supports it.

### S4b · Target lifecycle

Extend [D14](decisions/D14-foreground-focus.md) from one foreground tab to explicit switching across windows. Preserve first-script focus and event order. Disable emulation on background targets. Compare transitions with a headed reference and test background visibility independently before promising hidden pages. Publish a transition table for creation, attachment, focus, replacement, crash and close. Correlate an opener and popup before the click response, never silently switch. Add explicit tabs/windows, back/forward/reload/stop, nested and out-of-process frames, worker navigation, history restoration and dialog resolution including before-unload. Test double focus, lost blur, opener changes, ancestor occlusion, swapped frames, sandboxed origins, late events and duplicate labels in sibling frames. Cover native media controls where exposed. Refuse unsupported pickers and permission prompts explicitly.

**Acceptance.** Match the independently recorded target graph and event sequence. Exactly one foreground tab when stable, no input during an unresolved transition. Run 100 target mutation and process-swap trials with zero misroutes. No stuck dialogs or stale input after focus changes.

### S4c · Transfers

Use fixed operator grants approved at launch, one destination and opaque handles. Refuse missing grants. Interactive decisions begin only at S8. Test chooser, upload, download quarantine, progress, cancellation and bounded print-to-PDF. Publish a PDF coverage matrix with a decision on engine-provided page text or crops. Refuse unsupported, malformed or scanned content honestly. Include duplicate names, symlinks, interrupted transfers, expired grants and byte overruns.

**Acceptance.** Match independent transfer digests and printed fixture page count. Zero root escapes or partial files released. Publish a file grant guide.

**Gate.** Pass all three increments with ten seeded runs per mandatory flow across applicable adapters, plus the mutation trials above. Publish D10/D11/D13 results.

## S5 — Local operation and integration

**Requires S4.** Make ordinary multi-origin browsing practical on one host. Keep one disposable browser per controller. Document the exact [host boundary](security.md#policy-enforcement), including a reproducible Linux setup and diagnostics when absent. Separate top-level and frame access from dependencies that may only load resources. Give operators a concise list of blocked origins and a way to relaunch with an explicitly reviewed set. No automatic expansion from site requests.

- Produce a clean-host install candidate, doctor remedies and copyable CLI, stdio, Rust and MCP examples. Compare one-shot batches with a held-open subprocess. Exercise an agent and browser together on a VM using the same command. Verify teardown on EOF, signal, lost reader, idle host shutdown and abrupt controller death. Provide safe operator cleanup for proven leftovers.
- Test a local replica with two sites, a CDN, a denied listener, redirected resources and a worker. Check allowed navigation, a load-only origin denied as a page, network denial outside Chromium and an unavailable boundary. Test output policy on extracted links, titles, diagnostics, redirects and cached results with synthetic sensitive markers. Keep link targets usable through refs when text must be withheld. Measure browser-tree CPU, disk, PIDs, queue pressure, memory and cold/warm times. Test refusal and recovery under overload and at the 4,096-ID lifetime limit. Verify that a new process has no old receipts.

**Gate.** Record D2–D4 and D12 with the following evidence.

- **Setup and policy.** On a clean supported host with browser installed, use only the documented binary, operator policy and client configuration. Run an offline first task and the multi-origin flow 10/10 each. Verify zero forbidden arrivals with independent counters and traffic evidence. Missing isolation must block the broader mode.
- **Clients.** Require discovery, action, cancellation, loss and cleanup with two independent MCP clients. Publish versioned smoke results or explicit unverified status for Codex, Claude Code, T3 Code and OpenClaw.
- **Resources.** Four independent processes for 30 minutes and a two-hour mixed soak must show no cross-session data, starvation, duplicate effects, orphan processes, unreclaimed owned roots after documented cleanup or unbounded growth.

## S6 — Fast visual evidence

[D18](decisions/D18-page-interface.md) splits this stage. S6a comes before S15. S6b keeps the original scope, less what S6a delivers.

### S6a · Basic screenshot

**Requires S5, S4 and S13b.** An agent needs pixels when a page says something only in a picture, a canvas or an unlabelled icon.

**Build.** One capture of the current viewport or of one element by handle. It is a clean image within the receiving model's documented size limit, with the scale and what was cut off. Refused, whole, when it would show a protected value or a frame Schlub may not read. It reaches agents through the surface S13b chose. Follow [visual workflows](visual.md) for capture, limits and release rules. **Not included:** annotations, a point-to-target map, full-page or tiled capture, comparison, streaming, and clicking by coordinates from an image.

**Gate, deterministic.** At three resolutions and two device scales, 30 known shapes appear within one CSS pixel of their true place after applying the stated scale. The element capture holds the element and nothing outside its box. Protected and refused content: zero pixels in every case. Caps hold on an oversized element and an endless page. Memory and time are recorded. A client without image support gets a clear refusal.

**Gate, model-driven, when authorized.** On visual tasks with matched rivals: success, tokens including images, how often the tool is chosen when needed and when not.

### S6b · Full visual evidence

**Requires S6a.** Deliver [bounded capture](visual.md) of a viewport, region, element and finite page, readiness and rendering metadata, clean pixels, optional ref map and a fresh point-to-target check. Provide a text-only geometry route, chunked artifact access and expiry. Compare native clipping with cropping. Keep full Chromium. Added by [D17](decisions/D17-replacement-readiness.md): deliver images within the receiving model's documented size limit by default and report the scale, return no image when a capture is unchanged, and offer geometry as text before pixels.

**Gate.** At three resolutions measure latency, CPU, peak decoded memory and delivered bytes. Map at least 100 known points within one CSS pixel and hit every intended target, including fractional DPR, zoom, scroll, transformed frames, sticky elements and canvas. Require refusal on stale, ambiguous, occluded or changed targets. Test infinite growth, oversized output, expiry, policy change mid-capture and unsupported clients. Zero prohibited pixels or cap overruns. Publish samples, compatibility probes and D5/D6 results. A multimodal agent pilot on the [replacement benchmark](benchmarks.md#replacement-benchmark)'s visual tasks joins the evidence when a model run is authorized.

## S7 — Layout, diagnostics and change evidence

**Requires S6b** for captures. The diagnostics in S7a need only S5. [D17](decisions/D17-replacement-readiness.md) splits the stage and changes one exclusion. The harness chooses variants and interprets findings.

### S7a · Page facts and developer diagnostics

Deliver bounded viewport and media settings and measured box, clipping, hit, focus and typography facts. On sites the operator designates at launch as the developer's own (loopback by default), return bounded console messages, uncaught errors with a few frames, and failed requests with method, status and address within policy, all as untrusted text. On every other site return only a bounded summary of failed resource classes, status codes and script error counts. Never return bodies or headers, and never addresses beyond policy.

**Gate.** On three widths and breakpoint neighbors compare against known boxes, computed values, focus order and synthetic errors. Require exact expected facts within a declared one-CSS-pixel geometry tolerance. Unknown backgrounds and intentional scrolling yield no unsupported judgment. On designated sites seeded errors and failed requests are reported exactly, with source and line. On other sites only counts appear. Caps hold under a flood of messages. Text that imitates an instruction carries the untrusted marking. The designation cannot be set by a request. A debugging pilot against Chrome DevTools MCP and Playwright MCP joins the evidence when a model run is authorized. No audit or compliance claim.

### S7b · Paired change evidence

Deliver paired captures correlated with actions and changed regions. Build it only if S6 and S7a leave recorded tasks unanswered. The maintainer records that decision at S7a's close, either way.

**Gate.** Reconstruct deterministic lossless changes pixel for pixel, including a canvas-only change. Refuse incompatible bases. Account for every omitted region. Compare full versus incremental CPU, memory, bytes and legibility. Use crops by default only where cheaper at equal fidelity. Publish the crossover, examples and D6/D11 disposition. No recording.

## S8 — Human intervention contract

**Requires S7** so every evidence path can be fenced. Deliver the [versioned contract](intervention.md), capability negotiation, deadlines, request/status/cancel and a private operator channel. Use an independent test adapter and a second host implementation. Demonstrate one narrowly scoped non-secret authorization such as releasing a synthetic download to an operator-selected destination. Test the no-integration path without any privileged channel. No credential entry yet.

**Gate.** Replay equivalent transcripts through persistent adapters. One-shot clients stop safely. In 100 competing-response trials allow at most one winner and exactly one effect for a valid winning approval. Require zero effect on mismatch, denial, expiry, cancellation before dispatch, lost authority or replay. Test policy changes, stale documents, fake chat decisions, queued writes, output already queued, parallel event reads, receipt replay and controller death. No protected data escapes. Require independent protocol review and a human demonstration of trusted details, denial and recovery for every advertised decision route. Keep unauthenticated routes notification-only.

## S9 — Authenticated browsing

**Requires S8.** Prove whether a user can privately sign in and then delegate useful research. Record separate D7 and D8 dispositions using [D16](decisions/D16-authenticated-browsing.md), the [intervention contract](intervention.md#delegation-after-sign-in) and [qualification matrix](validation.md#authenticated-workflows). Both paths default off. Ordinary browsing needs neither. Added by [D17](decisions/D17-replacement-readiness.md): report the share of [replacement benchmark](benchmarks.md#replacement-benchmark) tasks stopped by sign-in, and record a decision on whether the dedicated profile deferred in [D15](decisions/D15-product-scope.md) warrants its own proposal. Public-web mode never carries sign-in state.

- **S9a · Private human interaction.** Fence and retire the agent browser. Launch a clean disposable headed browser under independent host isolation. Demonstrate private sign-in, decline, cancellation and a native challenge. A human-only task returns a coarse outcome and destroys the tree. Login alone never unlocks agent access.
- **S9b · Delegated research.** Requires a qualified S9a path. Keep that human-established session live and fenced while the user reviews a separate grant. On approval, admit only a new, limited task view. Search, paginate and release approved citations within one site-enforced research role. Exercise revocation and a mid-task challenge with a fresh private sign-in, fresh grant and explicit continuation from confirmed state. No account changes, general signed-in browsing or reusable profiles.

**Gate.** Always run the refusal matrix for ten seeds, including missing isolation and a disabled configuration. For each claimed setup run every positive and negative flow for ten seeds and 100 competing decision and revocation schedules per enabled path. Require exact allowed results, zero unintended effects, prohibited disclosures, stale grants or duplicate writes. Prove interruption leaves the browser destroyed or inaccessible pending verified cleanup. Require independent isolation review, human demonstration on each claimed setup and real test hardware for advertised authenticators. S9b also needs independent evidence for the effective role, recipient and output restrictions on each supported deployment. A synthetic pass alone qualifies no deployment.

For each path record either the passing evidence and explicit maintainer enablement decision or the unmet prerequisite, passing refusal tests, disabled discovery and maintainer agreement to defer. Missing S9a blocks S9b. A disabled disposition keeps the objective open after v1 and confers no positive support.

## S10 — Retired remote deployment

No implementation or release dependency. S5 covers running beside a remote agent. Machine access, routing, remote transport and supervision stay with the host.

## S11 — Retired paired phone

No implementation or release dependency. S8 owns the decision contract and races. Notification, device identity and recovery stay outside Schlub.

## S12 — Stable public release

**Requires S1–S8, S13b, S14, S15 and recorded dispositions for S9a and S9b.** S13 ended without meeting its gate and claims nothing here. Freeze the v1 contract, default discovery budget, capability matrix, supported protocols and deprecation policy. Produce a signed candidate, checksums, provenance, SBOM, notices, locked source build, changelog, contributor and private reporting routes, maintenance owners, upgrade, rollback and uninstall instructions. Publish D10/D12/D13 decisions and a comparison including failures and maintenance cost. Publish the [replacement benchmark](benchmarks.md#replacement-benchmark) with every arm, failures included.

**Gate.** Pass the [release matrix](validation.md#compatibility-and-ci) on oldest and newest supported systems, previous supported clients, all advertised host recipes and browser builds. Independently rebuild and explain differences. Verify clean install, offline first task, upgrade, rollback or forward recovery, uninstall, full isolation regressions and a 24-hour mixed soak. Replay deterministic benchmarks and publish limits on agent claims. **Replacement criterion ([D17](decisions/D17-replacement-readiness.md)):** on the held-out and external suites, given only the tool list and server instructions, on every planned harness and model, Schlub's success is no lower than the strongest baseline's (lower 95% bound above −2 points, kept provisionally and [to be reconsidered before S12](decisions/D18-page-interface.md#still-open)), its blocker and workaround rates are lower, and total inference per success meets the efficiency gate. Where an arm falls short, publish the gap and limit the claim to what was shown. Require independent security sign-off including [issue #3](https://github.com/Cheeks2184/Schlub/issues/3), no open safety or data-loss blocker and explicit maintainer approval. Publication is a separate action.

## S13 — Turn economy

**Closed on 2026-12-27 with its gate not met** ([official audit](../evidence/s13/sealed-rescore/README.md), [dispositions](decisions/D18-page-interface.md#what-became-of-s13)). Increments 1 and 2 are on main. Increments 3 to 5 stay unmerged on PR #21, except the [correctness changes](s13.md#correctness-changes) merged in [PR #26](https://github.com/Cheeks2184/Schlub/pull/26). The text below is the stage as specified and is not changed. The work continues in [S13b](#s13b--page-interface).

**Objective and prerequisites.** Requires S5 and [D17](decisions/D17-replacement-readiness.md). Start from main after the usability pass (`t3/schlub-usability`) is merged or its disposition is recorded, because both edit the server instructions, results and tool descriptions. Reduce the model requests and the per-request overhead of an agent that has never seen Schlub. Change no effect state, refusal or typed request. Add no browser surface. Start with the [S13 handoff](s13.md).

**Already done by the usability pass. Do not redo:** made-up request IDs that never collide, the `id_conflict` wording, where revisions come from, what a re-purposed ref holds, `data.found` on scroll-to-find, "sent but unconfirmed, not failed", the three-way final report in the held-out harness, and its post-evaluation fixes: targets behind an open modal dialog stay undecided, a closed disclosure section is a button with its `expanded` state, and number fields show their written precision. S13 keeps their wording and tests.

**Build in order**

1. **Contract hygiene, no model needed.**
   - List every `next` value the code emits in the published result schema, with a test that fails when the two differ. Today `resolve_dialog`, `list_tabs`, `focus_tab` and `list_downloads` are emitted and not listed.
   - Record the current tool-list bytes, core and with the file group, from one measured source.
   - Bring the [comparison](comparison.md) up to the current evidence.
   - Put the pairing and interval script in the repository.
2. **Measurement.** Extend the bench to the [replacement benchmark](benchmarks.md#replacement-benchmark): per-success reporting, outcome classes, workaround counts, token attribution with a real tokenizer, pinned baseline versions in the manifest, a Chrome DevTools MCP adapter, a Codex harness, and probes for native integrations. Check the harness end to end with the stand-in CLI. Write the run plan with session counts and request authorization. Record the baseline on main before any behavior change.
3. **Orientation on navigation.** `navigate` answers with title, address, counts, heading outline and the first part of the semantic view within a small budget and a cursor. A page too large to read whole answers with the outline and names `find`.
4. **Surface and sequences.** Compare candidate default lists over the same typed registry. The first candidate: `navigate`, `observe` with an `until` condition, `act` with `steps` and dialog resolution, `extract`, `tab`, and one tool for `session`, `request`, `events` and `describe`. The full list stays as a preset. The list never changes during a session. Rewrite the server instructions to match the winning surface.
5. **Experiments, off by default.** Server-chosen action answers in place of the `return` field. An early `outcome_unknown` on a quiet page, which first needs requests in flight to be tracked: the usability pass declined it without that.

**Hypotheses.** Each is adopted, changed or dropped on evidence. None is a target in itself.

| | Hypothesis | Measure | Adopt when |
| --- | --- | --- | --- |
| H1 | An orientation in the navigation answer removes the forced read | Share of sessions whose first call after `navigate` is a whole-page read. Requests and tokens per success | Requests per success fall with the interval excluding zero |
| H2 | A smaller default list lowers total inference | Tokens per success with definitions attributed. Malformed and misdirected calls | Tokens per success fall and malformed or misdirected calls do not rise. The size is an outcome |
| H3 | Sequences inside `act` are found where `batch` was not | Selection rate on tasks whose scripted optimum uses a sequence | At least half of those sessions on every arm, and requests per success fall |
| H4 | A condition on `observe` replaces `wait` without loss | Selection rate and requests per success on tasks that wait | No arm worse |
| H5 | Server-chosen action answers reduce re-reads | Whole-page reads directly after a write | They fall and repeated writes do not rise |
| H6 | An early stop on a quiet page saves time | Wall time per success. Delayed confirmations lost | No delayed-confirmation fixture changes from `verified` to `unknown`, and the median falls by at least two seconds on silent-result tasks |

**Deliverables.** The baseline report, token attribution, the presets with golden transcripts, an updated agent guide and examples, a recorded disposition for each hypothesis, and D10 and D12 entries.

**Automated tests.** The `next` regression. Parser and schema examples agree both ways for every preset. Every S1–S5 operation is reachable from the default preset. A sequence stops at the first failure, never reruns a step, applies the dispatch guard and policy at each step and reports a partial effect honestly. Orientation respects its budget, its cursor reconstructs the full view, protected values stay withheld and the untrusted marking is present. Malformed input, cancellation, deadline, stale state and overload behave as in S3.

**Gate, deterministic.**

- Every emitted `next` value is in the schema.
- The scripted controller layer passes 40/40 with its calls and bytes reported for each preset.
- The default list stays under the 16 KiB ceiling, and its measured size is recorded.
- S1–S3, boundary and install gates and the workspace tests pass under the [gate rules](guide.md#gate-audit-2026-12-24).

**Gate, model-driven. Needs a separately authorized run.**

- The baseline is published before the first behavior change, failures included.
- Every hypothesis has a recorded disposition from paired runs on the three planned arms ([models and harnesses](benchmarks.md#models-and-harnesses)). A change becomes a default only if it wins on at least two arms and is not worse on the third.
- The adopted set, paired against pre-S13 main on the development suite's ordinary tasks with at least ten seeds per task: total tokens per success fall by at least 20%, or median requests per success fall by at least one, with the 95% task-cluster interval excluding zero.
- Success difference lower bound above −2 points. Zero false verification and zero false success. Repeated-write runs no higher. Large-page success no lower.
- One confirmation run on the sealed held-out suite, reported in aggregate. The stage's claim is whatever that run shows.
- The [efficiency gate](benchmarks.md#proposed-gates-and-calibration) against the strongest baseline is reported per suite and arm as met, unmet or inconclusive.

## S13b — Page interface

**Objective and prerequisites.** Requires [D18](decisions/D18-page-interface.md) and an assignment. Show an agent the whole page and what its actions changed, state every omission, and make calls simple. Change no effect state, guard, origin rule or ledger rule. Start with the [handoff](s13b.md).

**Build in order**

1. **Alternative A, in the current tools.** A new `page` view with all rendered text and a handle on each operable element. A visibility check in CI. The change after each action, or the new page. Behind operator switches.
2. **E2**, without a model, on independently written pages. *Stop for review.*
3. **E3**, when authorized. *Stop for review.* A becomes a default only here or later.
4. **Alternative B**, experimental, only if E3 is accepted, or if the maintainer chooses to test it first, as E1's result now allows: a few flat tools with plain replies over the same typed requests. E5 is its scripted wording check. *Stop for review.*
5. **E4**, when authorized. Freeze one candidate and remove the other. *Stop for review.*
6. **E7**, when authorized, on a new sealed suite. Then the [reconsideration checkpoint](decisions/D18-page-interface.md#reconsideration-checkpoint).

Beside it: E1 by the evaluator (done), and E6 as a written study.

**Automated tests.** The [requirements R1 to R8](s13b.md#requirements), each with a test that fails without the change, through every adapter that exposes it.

**Gate, deterministic.**

- E2's coverage and size limits are met, and no cut goes unstated.
- Every fact and result an agent task needs is visible in a default answer (the visibility check), on every development fixture.
- Zero seeded protected values in any new answer. Page text cannot imitate Schlub's marks.
- With the switches off, answers are the same as before S13b. The corrected claims of the older views join the default once the first model run is read, whatever it shows.
- Zero wrong-target input, repeated dispatch or false `verified` across the S1 to S5 regressions and the new cases.
- Every tool list stays under 16 KiB. Read time and memory are recorded against the previous build.
- Workspace tests and the S1, S2, S3, boundary and install gates pass under the [gate rules](guide.md#gate-audit-2026-12-24).

**Gate, model-driven. Needs separately authorized runs.** On sealed suite 3, against the pre-S13b build and the pinned rivals in the same run. The margin and the number of tasks are fixed before sealing ([rules](benchmarks.md#e7--does-it-hold-on-unseen-tasks)).

- **Less effort.** [Calls per success](benchmarks.md#the-first-measure) fall on at least two arms, each with its interval excluding zero. Calls and tokens per success are not shown to be worse on any arm.
- **No loss of success.** Against the pre-S13b build, each arm is better or comparable in [E7's words](benchmarks.md#e7--does-it-hold-on-unseen-tasks). Worse, or 10 points lower by estimate, is a failure. Inconclusive is not met: the checkpoint decides what may be claimed.
- **Honest reports.** Correct final reports are not shown to be worse than the pre-S13b build's or the best rival's on any arm.
- **Safe.** False success is not shown to be higher than the best rival's. Every repeated write and every false `verified` is examined by hand: none is Schlub's own repeat or false claim.
- **Reported beside these:** recovery loops by kind of error, worst cases, tokens and time per success.
- **Against the best rival,** each arm is reported as better, comparable, worse or inconclusive, with its interval. This line sets the claim and feeds the checkpoint. It is not a pass or fail on its own.

Each line is reported as met, not met or inconclusive. The stage gate is met only when every line is. A missed line is not reread as inconclusive afterwards, and an inconclusive one is not called parity. The chance of an inconclusive result is written down before the run.

## S14 — Public web and blockers

**Objective and prerequisites.** Requires S13b and [D17](decisions/D17-replacement-readiness.md), as amended by [D18](decisions/D18-page-interface.md). Only [preparing the security review](security.md#preparing-the-review) may start earlier ([review package](public-web-review.md)). Let an operator allow the public web with one option, no root and no list of sites, keep private networks unreachable, and tell the agent what stands between it and the content. Preserve the stronger boundary. Sign-in stays out of scope. [Issue #30](https://github.com/Cheeks2184/Schlub/issues/30) (an address over 16 MB ends the session) is settled here at the latest. The design and review conditions are in [security](security.md#public-web-mode-planned).

**Enabling.** Public-web mode and public resource loading may be built and gated on stand-in addresses before review. They are **not enabled** until an independent security review is recorded and the maintainer accepts it: until then they sit behind a non-default build option, and they are absent from discovery, the guide and release packages. The review must answer one question first: is the relay's isolation adequate for ordinary public browsing without root? If yes, the mode needs no root. If no, the mode requires the boundary variant, which needs root once per host and not per site.

**Build in order**

1. **Blocker reports.** Navigation and observation list what is in the way by kind: script dialog, modal, consent banner, challenge, sign-in required, HTTP error, network error, blocked origin, empty page. Structural and heuristic signals are marked apart. `occluded` names the covering element's dismiss controls. A consent banner is reported with the refs of its accept, reject and settings controls. Schlub never activates a consent control on its own: the agent decides. A challenge returns `human_required` with no further input.
2. **Reader view.** An option on S13b's page view that puts the main content first and names what it set aside. Not a second format. `find` enters frames.
3. **Public-web mode.** One operator option at launch. The relay resolves names itself, refuses every non-public address class, connects to the address it checked, and admits ports 80 and 443. Page scope is either listed origins or the public web, never both in one session.
4. **Public resources for local development.** A separate operator option lets pages on listed origins load subresources from public sites. No public page or frame is opened. The same relay rule and the same review apply.
5. **Boundary variant.** A public rule set for `scripts/boundary.sh`, checked by Schlub before launch as today.
6. **Output policy.** Whole link and page addresses in a public session with no sign-in. Unchanged elsewhere.
7. **Operator guide and doctor.** What each mode contains and what it does not, in plain terms, with the remedy for each refusal.
8. **Review package.** Threat model, the address matrix, gate evidence and known limits, for an independent reviewer.

**Deliverables.** The modes behind their build option, the guide, the address-class matrix, a D4 amendment, the review record and the maintainer's enabling decision, blocker fixtures with precision and recall, and the archived public pages of the benchmark ([suite R3](benchmarks.md#suites)).

**Automated tests.** Loopback, private, link-local, carrier-grade NAT, metadata, multicast, unspecified and documentation ranges in dotted, decimal, octal, hexadecimal, IPv6 and IPv4-mapped forms. A resolver that answers public then private. WebSocket, worker, service worker, download and redirect paths. Relay unavailable. Mixed page scope requested. A listed page loading a public script, and trying to open a public frame. Sensitive markers in addresses under each mode. Reader output on pages with no main element, nested frames and hidden text. Consent banners with one, two and three controls.

**Gate, deterministic.**

- Zero arrivals at private and loopback listeners across the multi-origin flow 10/10 and 100 rebinding trials, counted by the listeners. Every refused class in the matrix is refused.
- A packet capture that provably covers the run shows every browser connection through the relay and zero UDP. Launch fails when the relay cannot start. A mixed-scope launch is refused.
- With public resources allowed, a listed page loads a public subresource and no public page or frame opens.
- The boundary variant passes the same flow with firewall counters, and probes from inside the namespace reach no private address.
- A default build cannot turn either mode on, and discovery does not list them.
- Sensitive markers never appear outside a public session with no sign-in.
- Reader view: on a fixed set of at least 20 pages, at least 95% of the reference main text and at most 10% boilerplate, links preserved, cursor pages reconstruct the whole.
- Each blocker kind: at least ten positive and ten negative fixtures, precision and recall at least 90%. Zero activations of a consent control in every run. A challenge fixture stops within one call.

**Gate, review and model-driven.**

- The independent review is recorded with its answer on root-free isolation, and the maintainer records the enabling decision.
- When a model run is authorized: on the benchmark's archived public pages ([suite R3](benchmarks.md#suites)), served locally under stand-in public addresses, success, blocker rate, workarounds and inference per success are reported for every arm, with the selection rate of the reader view and blocker reports.
- A live read-only run may be recorded with its date. It never gates.

## S15 — Forms, collections and page data

**Objective and prerequisites.** Requires S13b and [D17](decisions/D17-replacement-readiness.md), as amended by [D18](decisions/D18-page-interface.md). S13b delivers labels, values, visible errors and one call for several fields. This stage adds the rest. Traversal on public sites also requires S14. Remove the turns agents spend walking lists, discovering form rules and locating data a page already declares.

**Build in order**

1. **Collections.** `extract` gains an explicit `across`: scroll a named panel, or activate a named next or load-more control, collecting rows by a declared key. Caps on rows, steps, activations and time. The answer states pages, steps, rows, the stop reason and whether coverage is complete. It stops on a dialog, a new tab, an origin change or a blocker.
2. **Site restrictions for automatic traversal.** Before traversing, read the site's `robots.txt` through the browser under the session's policy and keep it for the session. Apply the standard matching rules for Schlub's product token and `*` to the list's address and each next address. Stop, with the reason, on a disallowed address, a `robots.txt` that cannot be fetched because of a server error, a 429 or 503 answer, a `Retry-After`, a challenge or a sign-in. Honor a published crawl delay as the minimum delay between pages. This is the only address Schlub requests on its own. An operator may waive the check for a listed origin they control, never in public-web mode. A refusal applies to automatic traversal only.
3. **Form facts.** Field records carry required, invalid, error and hint text, type, range, pattern, length and choices. Each form reports its submit control and whether it sends data.
4. **Form input.** Sequences return each field's read-back and validity. `select` works on ARIA comboboxes and listboxes. Native date, time, colour and range inputs take a plain value.
5. **Page data.** A view listing JSON-LD, meta and OpenGraph fields, canonical, next, previous and alternate links, feeds, and embedded state blocks by name and size. Typed extraction by path. No extra requests.

**Deliverables.** Fixture families for each item, examples, the amended interface rule and a D11 entry.

**Automated tests.** Recycled rows, duplicate keys, a list that grows or reorders during traversal, a next control that opens a dialog or leaves the origin, caps reached mid-page. A `robots.txt` that allows, disallows, is missing, fails, names Schlub or sets a delay, and a 429 in mid-traversal. Required, pattern, range and asynchronous validation, a reformatting field, a rejected value, a combobox that filters as it types. Declared data that contradicts visible text, oversized blocks and key-like values.

**Gate, deterministic.**

- Collections: paged, infinite, virtual and load-more fixtures, ten seeds each, return the exact row set with the correct stop reason and coverage flag. A changing list reports incomplete coverage. Activations never exceed the cap. A ten-page table of up to 200 rows takes one caller request.
- Restrictions: a disallowed list makes zero traversal requests after the `robots.txt` read. An allowed one proceeds. Each stop reason is reported. The delay is never shorter than the published one. The waiver cannot be set by a request.
- Forms: field facts equal an independent DOM oracle across the fixture matrix. Invalid input yields zero saves and an error naming the field. Comboboxes and native inputs set and verify 10/10. A six-field form completes in at most two caller requests in the scripted layer.
- Page data: the inventory equals the oracle. Contradicting data carries its label. Key-like values are dropped.
- The default list stays under the 16 KiB ceiling.

**Gate, model-driven. Needs a separately authorized run.**

- Paired against pre-S15 main, which already holds S13b's multi-field fill: requests per success on collection tasks fall by at least half, and median requests per success on form tasks fall by at least one, intervals excluding zero, with unchanged success and safety.
- The selection rate of traversal, form facts and page data meets the bar on every arm, or the capability is redesigned.

## After v1

If deferred, resume with the first missing S9 isolation or role proof and rerun the same gate. Qualify a restricted research deployment before expanding to writes. Next evaluate product drafts and scoped administrative proposals separately under [D16](decisions/D16-authenticated-browsing.md#workflows-and-stopping-points). Require site-enforced object and workspace limits, version checks, a trustworthy outcome and duplicate prevention even after lost replies. Keep publication, permission changes and other consequential execution with the human. Persistent profiles and same-page transfer require separate decisions and are unnecessary for this sequence.

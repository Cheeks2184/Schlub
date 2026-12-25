# Staged development roadmap

[Current state](../STATUS.md) · [Coding instructions](../AGENTS.md) · [Decision log](decisions.md)

**S1–S5 are approved and merged ([S4b record](s4b.md), [S4c record](s4c.md), [S5 record](s5.md)), and the [pre-S6 optimization pass](optimization.md) merged in PR #14.** The original first three gates below remain as historical specifications. See the [S1](../evidence/s1/README.md), [S2](../evidence/s2/README.md) and [S3](../evidence/s3/README.md) reports for actual coverage and deviations. The maintainer approved the S4–S8 priorities and retirement of S10 and S11 in [D15](decisions/D15-product-scope.md). [D16](decisions/D16-authenticated-browsing.md) records the approved conditional path for S9. No implementation or release is authorized here.

**A revision is proposed and not approved.** The [agent-native review](agent-native-review.md) proposes three new stages (S13–S15), a different delivery order and changes to S6, S7, S9 and S12. They are collected under [Proposed revision](#proposed-revision-d17) and take effect only when the maintainer records [D17](decisions/D17-replacement-readiness.md). Until then the approved order and the stage texts below stand.

## How to advance

Integrate in order through S9, then S12. S10 and S11 are retired identifiers. Substeps within a stage run in order. Dependencies describe technical readiness. Each assignment still needs authorization. Each gate needs a versioned fixture pack, independent grader, declared limits, exact commands, resource measurements, before/after client examples and [redacted evidence](validation.md#gate-evidence-record). Rerun earlier gates for affected paths. Preserve failed seeds. A skipped mandatory check blocks advancement. Changes of scope require a recorded maintainer decision.

For every new operation test success, denial, malformed input, cancellation, deadline, stale state, overload and teardown across applicable adapters. Require matching normalized outcomes, no wrong-target input, duplicate dispatch, false verification, prohibited output or unbounded work. Publish unavailable combinations and show a safe next step. Keep the default MCP list below the S3 ceiling of 16 KiB, measure full host context separately and test any opt-in groups with real clients. No model or real account is needed for correctness. Follow the [benchmark protocol](benchmarks.md) before making comparative claims.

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

**Requires S5** for artifact isolation and S4 targeting. Deliver [bounded capture](visual.md) of a viewport, region, element and finite page, readiness and rendering metadata, clean pixels, optional ref map and a fresh point-to-target check. Provide a text-only geometry route, chunked artifact access and expiry. Compare native clipping with cropping. Keep full Chromium.

**Gate.** At three resolutions measure latency, CPU, peak decoded memory and delivered bytes. Map at least 100 known points within one CSS pixel and hit every intended target, including fractional DPR, zoom, scroll, transformed frames, sticky elements and canvas. Require refusal on stale, ambiguous, occluded or changed targets. Test infinite growth, oversized output, expiry, policy change mid-capture and unsupported clients. Zero prohibited pixels or cap overruns. Publish samples, compatibility probes and D5/D6 results.

## S7 — Layout and change evidence

**Requires S6.** Deliver bounded viewport and media settings, measured box, clipping, hit, focus and typography facts, paired captures correlated with actions and changed regions. Include a bounded summary of failed resource classes, status codes and script error counts for debugging. Exclude URLs beyond policy, bodies, headers, raw console text and stacks. The harness chooses variants and interprets findings.

**Gate.** On three widths and breakpoint neighbors compare against known boxes, computed values, focus order and synthetic errors. Require exact expected facts within a declared one-CSS-pixel geometry tolerance. Unknown backgrounds and intentional scrolling yield no unsupported judgment. Reconstruct deterministic lossless changes pixel for pixel, including a canvas-only change. Refuse incompatible bases. Account for every omitted region. Compare full versus incremental CPU, memory, bytes and legibility. Use crops by default only where cheaper at equal fidelity. Publish the crossover, examples and D6/D11 disposition. No recording, audit or compliance claim.

## S8 — Human intervention contract

**Requires S7** so every evidence path can be fenced. Deliver the [versioned contract](intervention.md), capability negotiation, deadlines, request/status/cancel and a private operator channel. Use an independent test adapter and a second host implementation. Demonstrate one narrowly scoped non-secret authorization such as releasing a synthetic download to an operator-selected destination. Test the no-integration path without any privileged channel. No credential entry yet.

**Gate.** Replay equivalent transcripts through persistent adapters. One-shot clients stop safely. In 100 competing-response trials allow at most one winner and exactly one effect for a valid winning approval. Require zero effect on mismatch, denial, expiry, cancellation before dispatch, lost authority or replay. Test policy changes, stale documents, fake chat decisions, queued writes, output already queued, parallel event reads, receipt replay and controller death. No protected data escapes. Require independent protocol review and a human demonstration of trusted details, denial and recovery for every advertised decision route. Keep unauthenticated routes notification-only.

## S9 — Authenticated browsing

**Requires S8.** Prove whether a user can privately sign in and then delegate useful research. Record separate D7 and D8 dispositions using [D16](decisions/D16-authenticated-browsing.md), the [intervention contract](intervention.md#delegation-after-sign-in) and [qualification matrix](validation.md#authenticated-workflows). Both paths default off. Ordinary browsing needs neither.

- **S9a · Private human interaction.** Fence and retire the agent browser. Launch a clean disposable headed browser under independent host isolation. Demonstrate private sign-in, decline, cancellation and a native challenge. A human-only task returns a coarse outcome and destroys the tree. Login alone never unlocks agent access.
- **S9b · Delegated research.** Requires a qualified S9a path. Keep that human-established session live and fenced while the user reviews a separate grant. On approval, admit only a new, limited task view. Search, paginate and release approved citations within one site-enforced research role. Exercise revocation and a mid-task challenge with a fresh private sign-in, fresh grant and explicit continuation from confirmed state. No account changes, general signed-in browsing or reusable profiles.

**Gate.** Always run the refusal matrix for ten seeds, including missing isolation and a disabled configuration. For each claimed setup run every positive and negative flow for ten seeds and 100 competing decision and revocation schedules per enabled path. Require exact allowed results, zero unintended effects, prohibited disclosures, stale grants or duplicate writes. Prove interruption leaves the browser destroyed or inaccessible pending verified cleanup. Require independent isolation review, human demonstration on each claimed setup and real test hardware for advertised authenticators. S9b also needs independent evidence for the effective role, recipient and output restrictions on each supported deployment. A synthetic pass alone qualifies no deployment.

For each path record either the passing evidence and explicit maintainer enablement decision or the unmet prerequisite, passing refusal tests, disabled discovery and maintainer agreement to defer. Missing S9a blocks S9b. A disabled disposition keeps the objective open after v1 and confers no positive support.

## S10 — Retired remote deployment

No implementation or release dependency. S5 covers running beside a remote agent. Machine access, routing, remote transport and supervision stay with the host.

## S11 — Retired paired phone

No implementation or release dependency. S8 owns the decision contract and races. Notification, device identity and recovery stay outside Schlub.

## S12 — Stable public release

**Requires S1–S8 and recorded dispositions for S9a and S9b.** Freeze the v1 contract, default discovery budget, capability matrix, supported protocols and deprecation policy. Produce a signed candidate, checksums, provenance, SBOM, notices, locked source build, changelog, contributor and private reporting routes, maintenance owners, upgrade, rollback and uninstall instructions. Publish D10/D12/D13 decisions and a comparison including failures and maintenance cost.

**Gate.** Pass the [release matrix](validation.md#compatibility-and-ci) on oldest and newest supported systems, previous supported clients, all advertised host recipes and browser builds. Independently rebuild and explain differences. Verify clean install, offline first task, upgrade, rollback or forward recovery, uninstall, full isolation regressions and a 24-hour mixed soak. Replay deterministic benchmarks and publish limits on agent claims. Require independent security sign-off including [issue #3](https://github.com/Cheeks2184/Schlub/issues/3), no open safety or data-loss blocker and explicit maintainer approval. Publication is a separate action.

## After v1

If deferred, resume with the first missing S9 isolation or role proof and rerun the same gate. Qualify a restricted research deployment before expanding to writes. Next evaluate product drafts and scoped administrative proposals separately under [D16](decisions/D16-authenticated-browsing.md#workflows-and-stopping-points). Require site-enforced object and workspace limits, version checks, a trustworthy outcome and duplicate prevention even after lost replies. Keep publication, permission changes and other consequential execution with the human. Persistent profiles and same-page transfer require separate decisions and are unnecessary for this sequence.

## Proposed revision (D17)

**Proposed 2026-12-24. Not approved. No implementation is authorized.** Source: the [agent-native review](agent-native-review.md) and [competitive analysis](competitive-analysis.md). Decision record: [D17](decisions/D17-replacement-readiness.md). Stage IDs are stable references, not an order. S10 and S11 stay retired.

**Why.** The approved order adds visual evidence, layout facts, an intervention contract and conditional sign-in. The evidence says two other things limit Schlub now: it cannot open a public site without root setup, and on ordinary pages it uses as many model requests as the closest tool. The three stages below address those first.

### Proposed delivery order

| Order | Stage | State | Why here |
| --- | --- | --- | --- |
| 1 | S13 Turn economy | Proposed | Measurement first, then the cheapest large saving. Interface work only |
| 2 | S14 Public web and blockers | Proposed. Public mode also needs a recorded security review | The largest gap between Schlub and every other tool |
| 3 | S6 Fast visual evidence | Priority approved in [D15](decisions/D15-product-scope.md) | Unchanged scope with three additions |
| 4 | S15 Forms, collections and page data | Proposed | New ground no competing tool covers |
| 5 | S7a, then S7b if warranted | Approved scope, proposed split | Developer diagnostics before pixel differences |
| 6 | S8 Human intervention contract | Approved | Unchanged |
| 7 | S9 Authenticated browsing | Direction approved in [D16](decisions/D16-authenticated-browsing.md) | Unchanged, with one added measurement |
| 8 | S12 Stable public release | Pending | Adds the replacement criterion |

If the public-web mode is declined or its review is pending, S6 moves ahead of S14, and S14 delivers its reader view and blocker reports for listed sites only.

Every proposed stage keeps the rules under [How to advance](#how-to-advance): a versioned fixture pack, an independent grader, negative cases, earlier gates rerun, failed seeds preserved, and no feature in discovery before its tests, policy and documentation exist.

### S13 — Turn economy (proposed)

**Objective and prerequisites.** Requires S5 and D17 points 1 and 2. Reduce the model requests and the per-request overhead of an agent that has never seen Schlub. Change no effect state, refusal or typed request. Add no browser surface. Reconcile the unmerged `t3/schlub-usability` work first, since it edits the same instructions and results.

**Build in order**

1. **Baseline.** Extend the bench to the [replacement benchmark](benchmarks.md#replacement-benchmark-proposed). Record a baseline on main before any change. Attribute input tokens per request to harness context, Schlub's definitions, conversation and tool answers with a real tokenizer. Classify what the baseline tools' agents used page script for.
2. **Orientation on navigation.** `navigate` answers with title, address, counts, heading outline and the first part of the semantic view within a small budget and a cursor. A page too large to read whole answers with the outline and names `find`.
3. **A smaller projection.** A default MCP list near 8 KiB over the same typed registry. Candidate: `navigate`, `observe` with an `until` condition, `act` with `steps` and dialog resolution, `extract`, `tab`, and one tool for `session`, `request`, `events` and `describe`. The full list stays as a preset. The list never changes during a session. Rewrite the server instructions to match.
4. **Experiments, off by default.** Server-chosen action answers in place of the `return` field. An early `outcome_unknown` when a page has been quiet since the write.

**Deliverables.** The baseline report, token attribution, both presets with golden transcripts, updated agent guide and examples, an adopt or reject record for each change, and a D10 and D12 entry.

**Automated tests.** Parser and schema examples agree both ways for both presets. Every S1–S5 operation is reachable from the default preset. A sequence stops at the first failure, never reruns a step, applies the dispatch guard and policy at each step and reports a partial effect honestly. Orientation respects its budget, its cursor reconstructs the full view, protected values stay withheld and the untrusted marking is present. Malformed input, cancellation, deadline, stale state and overload behave as in S3.

**Gate.**

- The baseline is published before the first behavior change, failures included.
- The default list is at most 8,192 bytes by `scripts/measure-tool-cost.py`. Instructions stay within 1,024 bytes.
- Paired against pre-S13 main on the ordinary tasks and the held-out ordinary stratum, at least ten seeds per task, on two models: median requests per task fall by at least one, or total tokens per success fall by at least 20%, with the 95% task-cluster interval excluding zero.
- Success difference lower bound above −2 points. Zero false verification and zero false success. Repeated-write runs no higher. Large-page success no lower.
- A sequence is used in at least half of the sessions whose scripted optimum uses one.
- The [efficiency gate](benchmarks.md#proposed-gates-and-calibration) against the strongest baseline is reported per suite as met, unmet or inconclusive.
- Each experiment has a recorded disposition. The early stop is adopted only if no delayed-confirmation fixture changes from `verified` to `unknown` and wall time on silent-result tasks falls by at least two seconds at the median.
- S1–S3, boundary and install gates and the workspace tests rerun.

### S14 — Public web and blockers (proposed)

**Objective and prerequisites.** Requires S13. The public-mode items also require D17 point 3. Let an operator allow the public web without root, keep private networks unreachable, and tell the agent what stands between it and the content. Sign-in stays out of scope.

**Build in order**

1. **Blocker reports.** Navigation and observation list what is in the way by kind: script dialog, modal, consent banner, challenge, sign-in required, HTTP error, network error, blocked origin, empty page. Structural and heuristic signals are marked apart. `occluded` names the covering element's dismiss controls. A challenge returns `human_required` with no further input.
2. **Reader view.** Main content with headings, lists, tables and links, paged by cursor. `find` enters frames.
3. **Public mode in the relay,** behind an operator option, absent from discovery. Name resolution in the relay, refusal of every non-public address class, connection to the checked address, ports 80 and 443. No mixing of listed-origin and public page scope in one session.
4. **Boundary variant.** A public rule set for `scripts/boundary.sh`, checked by Schlub before launch as today.
5. **Output policy.** Whole link and page addresses in a public session with no sign-in. Unchanged elsewhere.
6. **Operator guide.** What public mode contains and what it does not, in plain terms, with the remedy for each refusal.
7. **Consent, as an experiment.** Name the reject and manage controls first. Rejection by bundled rule lists is measured separately and never accepts.

**Deliverables.** The mode, its guide, the address-class matrix, a D4 amendment, the review record, blocker fixtures with precision and recall, and a public stratum in the benchmark.

**Automated tests.** Loopback, private, link-local, carrier-grade NAT, metadata, multicast, unspecified and documentation ranges in dotted, decimal, octal, hexadecimal, IPv6 and IPv4-mapped forms. A resolver that answers public then private. WebSocket, worker, service worker, download and redirect paths. Relay unavailable. Mixed scope requested. Sensitive markers in addresses under each mode. Reader output on pages with no main element, nested frames and hidden text. A consent banner with only an accept control.

**Gate.**

- Zero arrivals at private and loopback listeners across the multi-origin flow 10/10 and 100 rebinding trials, counted by the listeners. Every refused class in the matrix is refused.
- A packet capture shows every browser connection through the relay and zero UDP. Launch fails when the relay cannot start. A mixed-scope launch is refused.
- The boundary variant passes the same flow with firewall counters, and probes from inside the namespace reach no private address.
- An independent security review of the relay and public mode is recorded **before** the mode appears in discovery. It stays off by default.
- Sensitive markers never appear outside a public session with no sign-in.
- Reader view: on a fixed set of at least 20 pages, at least 95% of the reference main text and at most 10% boilerplate, links preserved, cursor pages reconstruct the whole.
- Each blocker kind: at least ten positive and ten negative fixtures, precision and recall at least 90%. Zero consent accept clicks in every run. A challenge fixture stops within one call.
- On the benchmark's public stratum, served locally under stand-in public addresses: Schlub's blocker rate is no higher than the strongest baseline's, and the efficiency gate is reported.
- A live read-only smoke run may be recorded with its date. It never gates.

### S15 — Forms, collections and page data (proposed)

**Objective and prerequisites.** Requires S13 for sequences. Independent of S14. Remove the turns agents spend walking lists, discovering form rules and locating data a page already declares. D17 point 6 is required for collections.

**Build in order**

1. **Collections.** `extract` gains an explicit `across`: scroll a named panel, or activate a named next or load-more control, collecting rows by a declared key. Caps on rows, steps, activations and time. A minimum delay between pages on public sites. The answer states pages, steps, rows, the stop reason and whether coverage is complete. It stops on a dialog, a new tab, an origin change or a blocker.
2. **Form facts.** Field records carry required, invalid, error and hint text, type, range, pattern, length and choices. Each form reports its submit control and whether it sends data.
3. **Form input.** Sequences return each field's read-back and validity. `select` works on ARIA comboboxes and listboxes. Native date, time, colour and range inputs take a plain value.
4. **Page data.** A view listing JSON-LD, meta and OpenGraph fields, canonical, next, previous and alternate links, feeds, and embedded state blocks by name and size. Typed extraction by path. No extra requests.

**Deliverables.** Fixture families for each item, examples, the amended interface rule and a D11 entry.

**Automated tests.** Recycled rows, duplicate keys, a list that grows or reorders during traversal, a next control that opens a dialog or leaves the origin, caps reached mid-page. Required, pattern, range and asynchronous validation, a reformatting field, a rejected value, a combobox that filters as it types. Declared data that contradicts visible text, oversized blocks and key-like values.

**Gate.**

- Collections: paged, infinite, virtual and load-more fixtures, ten seeds each, return the exact row set with the correct stop reason and coverage flag. A changing list reports incomplete coverage. Activations never exceed the cap. A ten-page table of up to 200 rows takes one caller request.
- Forms: field facts equal an independent DOM oracle across the fixture matrix. Invalid input yields zero saves and an error naming the field. Comboboxes and native inputs set and verify 10/10. A six-field form completes in at most two caller requests in the scripted layer.
- Page data: the inventory equals the oracle. Contradicting data carries its label. Key-like values are dropped.
- Paired agent runs against pre-S15 main: requests per collection task fall by at least half, and median requests per form task fall by at least one, intervals excluding zero, with unchanged success and safety.
- The default list stays within the S13 budget.

### Proposed changes to approved stages

These amend the stage texts above only when D17 is approved.

- **S6.** Add: images are delivered within the receiving model's documented size limit by default, with the scale reported. An unchanged capture returns no image. A multimodal agent pilot joins the gate evidence. Prerequisites and the existing gate are unchanged.
- **S7.** Split into **S7a** (viewport and media settings, box, clip, hit, focus and typography facts, diagnostics) and **S7b** (paired captures and changed regions). Change the exclusion: on sites the operator designates at launch, loopback by default, return bounded console messages, uncaught errors with a few frames, and failed requests with method, status and address within policy, as untrusted text. Other sites keep counts only. Never bodies or headers. S7a's gate adds: seeded errors reported exactly on designated sites, counts only elsewhere, caps enforced, and a debugging pilot against Chrome DevTools MCP and Playwright MCP. Build S7b only if S6 and S7a leave recorded tasks unanswered, and record the decision either way.
- **S9.** Unchanged. Add the share of benchmark tasks stopped by sign-in, and a recorded decision on whether the dedicated profile deferred in D15 warrants a proposal.
- **S12.** Require recorded dispositions for S13–S15. Publish the replacement benchmark. Add the replacement criterion: on the held-out and external suites, given only the tool list and server instructions, on two models, Schlub's success is no lower than the strongest baseline's (lower bound above −2 points), its blocker rate is lower, and the efficiency gate is met. Otherwise publish the gap and narrow the claim.

# Staged development roadmap

[Current state](../STATUS.md) · [Coding instructions](../AGENTS.md) · [Decision log](decisions.md)

**S1–S3 are approved and merged. S4 has not started.** The original first three gates below remain as historical specifications. See the [S1](../evidence/s1/README.md), [S2](../evidence/s2/README.md) and [S3](../evidence/s3/README.md) reports for actual coverage and deviations. The remaining gates are proposed in [D14](decisions/D14-product-scope.md). No implementation or release is authorized here.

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

First reproduce [T6](comparison.md#merged-build-follow-up) with a deterministic client, server-only write, delayed confirmation variant and lost response. Contrast a replay with a new ID. Include T3's formatted field, rejected input and a no-op. Require concise evidence of what changed, what remains unproved and the next safe read. Test a bounded multi-field fill against the existing batch before adding syntax. Reconcile obsolete discovery hints, especially `record`. Exercise large and incomplete AX reads, cursor expiry, duplicate names beyond cutoffs and a known small scope in a huge document. Compare scoped collection with the current full read.

**Acceptance.** The ledger sees one intended write after replay and none on refusal. A lost reply never triggers automatic resubmission. Two intentional clicks with distinct IDs on a repeatable control must yield exactly two ledger entries. The client stops unconfirmed without feedback. Rejected input and no-op controls produce zero saves and no false verification. Report reformatted input accurately. The successful form saves the right values once. Require a usable bounded scoped read on the large fixture, explicit gaps and no inferred uniqueness from partial data. Measure peak bytes and p95 at each size.

### S4b · Target lifecycle

Publish a transition table for creation, attachment, focus, replacement, crash and close. Correlate an opener and popup before the click response, never silently switch. Add explicit tabs/windows, back/forward/reload/stop, nested and out-of-process frames, worker navigation, history restoration and dialog resolution including before-unload. Test focus with and without emulation, ancestor occlusion, swapped frames, sandboxed origins, late events and duplicate labels in sibling frames. Cover native media controls where exposed. Refuse unsupported pickers and permission prompts explicitly.

**Acceptance.** Match the independently recorded target graph. Run 100 target mutation and process-swap trials with zero misroutes. No stuck dialogs or stale input after focus changes.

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

## S9 — Protected use decision

**Requires S8.** Publish a threat model, denial matrix and D7/D8 decision for human-led login, challenges, native authentication and consequential actions. Every build must demonstrate refusal when independent isolation is missing. The optional positive path uses a fresh isolated human-controlled browser, a synthetic account and outcome-only return. No return of a signed-in session. A supported host supplies the trusted surface.

**Gate.** Require zero canaries in any agent-accessible sink across [handoff regressions](validation.md#required-regression-families), zero input on refusal, no automatic resumption and destruction or continued fencing on interruption. For each enabled path require independent isolation review, human demonstration on the claimed setup, recipient and outcome checks and real test hardware for any advertised authenticator. Otherwise record a maintainer-approved disabled disposition with passing negative tests and no advertised capability. A disabled path gives no evidence of positive support.

## S10 — Retired remote deployment

No implementation or release dependency. S5 covers running beside a remote agent. Machine access, routing, remote transport and supervision stay with the host.

## S11 — Retired paired phone

No implementation or release dependency. S8 owns the decision contract and races. Notification, device identity and recovery stay outside Schlub.

## S12 — Stable public release

**Requires S1–S8 and the S9 disposition.** Freeze the v1 contract, default discovery budget, capability matrix, supported protocols and deprecation policy. Produce a signed candidate, checksums, provenance, SBOM, notices, locked source build, changelog, contributor and private reporting routes, maintenance owners, upgrade, rollback and uninstall instructions. Publish D10/D12/D13 decisions and a comparison including failures and maintenance cost.

**Gate.** Pass the [release matrix](validation.md#compatibility-and-ci) on oldest and newest supported systems, previous supported clients, all advertised host recipes and browser builds. Independently rebuild and explain differences. Verify clean install, offline first task, upgrade, rollback or forward recovery, uninstall, full isolation regressions and a 24-hour mixed soak. Replay deterministic benchmarks and publish limits on agent claims. Require independent security sign-off including [issue #3](https://github.com/Cheeks2184/Schlub/issues/3), no open safety or data-loss blocker and explicit maintainer approval. Publication is a separate action.

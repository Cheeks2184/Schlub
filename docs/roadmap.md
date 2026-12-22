# Staged development roadmap

[Current state](../STATUS.md) · [Coding instructions](../AGENTS.md) · [Decision log](decisions.md)

Each stage delivers a usable increment or a verified capability decision. The numbers below are proposed acceptance criteria. Nothing has passed yet. Start with S1. Do not build the entire platform to demonstrate the first task.

The first useful local build is S1. S2 opens it to agent clients. S3 and S4 fill out interaction coverage. S5 is the first resident deployment candidate. S6 and S7 add the frontend workflow. S8 through S11 introduce progressively more sensitive operating modes. S12 tests the supported combinations as a public release.

## How to advance

Use the listed order as the default integration sequence. Dependencies identify minimum prerequisites for independent work. S6 can follow S3 on disposable pages. S8 can follow S5 with all capture paths disabled. S10 can ship an agent-only deployment before S9 if protected features are absent. Revalidate all combinations before enabling them. The integration order does not authorize parallel feature branches by itself.

For every gate, rerun previous mandatory checks for affected paths, review dependency and permission changes, update documentation and [status](../STATUS.md), and preserve reproducible redacted evidence. A skipped mandatory test cannot pass a gate. If a capability is unsafe or infeasible, record the decision and keep it disabled. An experimental feature may be explicitly deferred with maintainer approval and a revised scope. Never waive a safety requirement to enable it. A stage gate does not itself publish a release.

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

**Objective and prerequisites.** S3. Handle workflows that leave one document or require browser-managed UI.

**Build.** Track tabs, windows, focus, openers, nested and out-of-process frames, worker-driven navigation, history and native dialogs. Add scoped file import, file chooser handling, download quarantine, progress, cancellation, PDF printing and bounded PDF reading. Define behavior for permission prompts, media controls and unsupported native UI.

**Deliverables.** Target lifecycle diagram or transition table, transfer state machine, PDF and permission capability matrix, multi-origin fixtures and operator import/export guide.

**Automated tests.** Trigger popup-before-response, frame process changes, sandboxed frames, history restoration, before-unload, prompt cancellation, duplicate filenames, interrupted and oversized transfers, invalid PDFs and denied media access.

**Gate.** Every supported surface has positive and denial tests. Ten repetitions per mandatory flow yield correct tab/frame and transfer digests, no cross-frame retargeting, no stuck dialogs, no file outside the assigned roots and no incomplete artifact exposed as complete. Unsupported paths return typed reasons.

## S5 — Resident operation and independent identities

**Objective and prerequisites.** S4. Support concurrent agents and profile continuity on one Linux host.

**Build.** Add explicit serve/call mode, private peer-authenticated socket, profile locks, session leases, isolated workers, egress policy, quota admission, event backpressure and idle reclamation. Add safe receipt journal, restart fencing, metadata migrations, crash cleanup and redacted diagnostics. Provide disposable and named profiles with deliberate deletion. Keep separate principals in separate OS boundaries.

**Deliverables.** Service runbook, resource defaults, deployment profiles, profile recovery guide, measured scalability report and evidence for D2, D3, D4 and D12.

**Automated tests.** Cover owner separation across storage, refs, events, files and permissions. Contest locks, crash at dispatch boundaries, restart with stale handles, test revoked leases, fill queues and disk, and verify expired data cleanup.

**Gate.** Four active identities for 30 minutes plus a two-hour mixed soak on the declared host. No cross-owner observations, duplicate dispatch, starvation, orphan processes or unbounded growth. Named profile survives clean reopen, disposable state does not. Demonstrate overload rejection and recovery. If OS isolation is unavailable, restrict to the documented single-trust deployment and keep managed mode blocked.

## S6 — Fast visual evidence

**Objective and prerequisites.** S3 for disposable capture, S4 for cross-frame targeting, S5 before multi-owner use. Provide accurate visual observations at controlled cost.

**Build.** Add viewport, page, region and element capture, capability probes, byte and pixel limits, visual readiness modes, annotation maps, coordinate transforms, owner-bound artifacts and incremental tile delivery. Measure native clip versus crop and shell versus full browser on matched builds.

**Deliverables.** Capture API, clean and annotated samples on synthetic pages, reproducible rendering manifest, image delivery profiles and D5/D6 decisions.

**Automated tests.** Use fractional DPR, zoom, nested frames, scrolling, transforms, sticky headers, infinite pages, policy changes, oversized documents, changing canvas and expired bases.

**Gate.** Lossless tile reconstruction is pixel-exact on fixed fixtures. At least 100 known visible points map within one CSS pixel and hit the intended targets. All stale or ambiguous point tests refuse dispatch. No budget overrun or prohibited image release. Publish latency, CPU and bytes at three resolutions.

## S7 — Frontend evaluation and recording

**Objective and prerequisites.** S6 and S5 for concurrent runs. Explain changes across time and viewports.

**Build.** Add computed layout and typography inspection, before/after comparison, matrix scheduling, bounded recordings, frame index, interaction markers, safe developer diagnostics and evidence-backed findings. Start with overflow, occlusion, accessible names and known-background contrast. Expand only with labeled tests.

**Deliverables.** Responsive report with crops and measured evidence, replayable synthetic flow, finding taxonomy, accuracy report and comparison against existing tools.

**Automated tests.** Cover three widths and breakpoint neighbors, serial versus parallel runs, intended clipping, sticky controls, unknown contrast, keyboard focus, dropped frames, animation and stop on revocation.

**Gate.** Serial and parallel controlled runs agree on all expected findings and final state. Each enabled rule has at least ten positive and ten negative fixtures and published precision/recall. Require ≥90% precision and recall on that initial controlled set or mark the rule experimental. Recordings account for all captured and dropped frames and respect duration limits. No compliance claim.

## S8 — Protected desktop handoff

**Objective and prerequisites.** S5 and an independently reviewed isolation design. Verify one-time human interaction before storing anything. Recheck S6/S7 sinks if present.

**Build.** Implement distinct broker identity, trusted local surface, explicit permission displays, exclusive lease fencing, all-output suppression, cancellation, one-time entry, human control and outcome-only return. Start with a fresh protected browser and synthetic login. Resume only a newly authorized clean agent task. No vault, payment or phone.

**Deliverables.** Threat-model update, broker state machine, desktop runbook, supported Linux environment matrix and independent review record.

**Automated tests.** Inject synthetic canaries through labels, fields, redirects, popup, logs, events, captures, post-login reflection and crash paths. Race timeout, revocation and broker failure against input and queued actions.

**Gate.** Zero canary releases to agent-accessible sinks. Every interrupted ceremony leaves control fenced or destroyed. Denied requests cause zero input. A human reviewer demonstrates trusted origin display, takeover, cancel and safe continuation on a supported desktop. Without a verified boundary the feature stays off.

## S9 — Scoped authorization and authenticated work

**Objective and prerequisites.** S8. Support repeat sign-in and narrowly delegated authenticated tasks only where a real authorization boundary exists.

**Build.** Add optional encrypted keyring support, exact-origin workflow grants and revocation. Integrate native passkey and MFA handoff where supported. Implement separate post-login release policy. Add transaction-specific confirmation with authoritative test merchant terms and human-only checkout elsewhere. Separate these features behind independent capability flags.

**Deliverables.** Per-workflow risk assessment, supported keyring/authenticator matrix, grant management and recovery guide, transaction test report and D7/D8 decisions.

**Automated tests.** Verify locked keyring, changed frame, changed totals, replay, expired grants, user denial, device absence, post-login reflection and interrupted confirmation. Use synthetic identities and a test merchant only.

**Gate.** Every changed or reused approval is refused, no unauthorized continuation and no second charge in the test ledger. Confirm at least one complete supported login workflow with a real test authenticator before claiming passkey support. Independent review for each enabled protected capability. Unsupported transactions remain human-only.

## S10 — Self-hosted remote deployment

**Objective and prerequisites.** S5 for ordinary tasks. S8/S9 plus separate review before any corresponding protected use.

**Build.** Expose the typed API through an authenticated gateway. Add Streamable HTTP interoperability, encrypted transport, tenant routing, delegated scopes, origin checks, request limits, cancellation, reconnect and revocation. Provide an operator deployment example with egress controls and no public CDP.

**Deliverables.** Single-host reference deployment, upgrade and rollback guide, identity configuration, incident and capacity runbook, separate local/remote performance results.

**Automated tests.** Exercise two tenants, invalid audience, untrusted origin, expired access, partial stream, slow consumer, lost response, duplicate request, worker death, session affinity and broker separation.

**Gate.** Two independently configured clients complete the reference task. All denied operations fail closed. No duplicate effect on reconnect, no data crossing tenants and bounded queues under overload. Prove operation without a Schlub-hosted service. Publish supported transport revisions.

## S11 — Paired phone approvals

**Objective and prerequisites.** S8 and S10, plus S9 for reusable grants or transaction decisions. Enable remote human decisions without exposing secrets to the agent.

**Build.** Choose a reviewed pairing and user-verification approach. Add authenticated enrollment, device revocation, private routing, trusted details, one-use decisions, offline handling and desktop recovery. Keep notification text generic. Distinguish approval from actual authenticator support.

**Deliverables.** Pairing and loss-recovery guide, platform matrix, phone/desktop decision parity report and D9 review.

**Automated tests.** Simulate enrollment expiry, lost device, two simultaneous responders, stale terms, duplicated delivery, offline denial and cancellation. Check output suppression end to end.

**Gate.** One winning decision at most per ticket across 100 race trials. No action from an expired, revoked or disconnected approval. Complete a real-device review of one supported route with no mandatory external account. Keep unsupported routes disabled.

## S12 — Stable public release

**Objective and prerequisites.** S1–S7 and explicit disposition for each S8–S11 capability. Ship only combinations with passing gates. Carry deferred capabilities forward visibly.

**Build.** Freeze supported v1 schemas and compatibility policy. Publish signed artifacts, checksums, SBOM, notices, source build, upgrade, rollback, migration and uninstall docs. Complete the [validation matrix](validation.md), benchmark report, contributor guide, maintainer ownership and private reporting route. Exercise the real integration recipes.

**Deliverables.** Release candidate, support matrix, public changelog, reproducibility record, known limitations, task comparison and next roadmap.

**Automated tests.** Run clean-install smoke tests, older-client fixtures, browser-version matrix, release provenance and dependency checks, full isolation regressions, benchmark replay and 24-hour soak.

**Gate.** All mandatory suites pass on the declared support matrix. No unresolved safety or data-loss blocker. Verify rollback or documented forward recovery, clean removal and all advertised integrations. Publish limitations, skipped optional experiments and uncertainty. A maintainer explicitly approves the release. No publication is authorized by this plan.

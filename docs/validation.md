# Validation and release strategy

Test observable behavior and independent outcomes. A clean protocol transcript alone cannot tell whether the right account changed or a button worked twice. Keep ordinary CI local, deterministic and free of real identities and model keys.

## Test layers

| Layer | What to implement | Failure oracle |
| --- | --- | --- |
| Pure logic | Unit and property tests for budgets, URL normalization, selector strictness, ref lifetimes, diffs, geometry, waits, capabilities and receipt transitions | Invariants under generated inputs, fake monotonic time and shrinking to a minimal failing seed |
| Protocol | Scripted transport for fragmented reads, split UTF-8, large messages, unknown fields, out-of-order replies, disconnects and late events | No cross-routing, bounded buffers, settled futures and correct uncertain effects |
| Engine | Local HTTP(S) sites on distinct test origins, real sandboxed browser trees, stable fixture clock where appropriate | Server state, DOM snapshots from an independent runner, downloaded hashes and measured geometry |
| Contract | Golden JSON, CLI exits, Rust outcomes, MCP clients, schema compatibility and cancellation | Normalized result equality and identical policy decisions across adapters |
| Integration | Real client startup, independent processes, permissions, browser and worker crash, operator channel loss | Correct ownership, cleanup and visibility with an external supervisor |
| Visual | Pinned goldens plus live rendering checks, hand-labeled examples and deterministic changed regions | Pixel evidence, hit tests, geometry and human review of baseline changes |
| Long-running | Load steps, pressure, power-loss simulation, upgrade/rollback and host restarts | No cross-owner state, duplicate effect, unbounded growth or leaked owned resources |

### First fixture and grader

Bind an isolated loopback site to an allocated port. Supply its exact origin through the test harness. Use an associated label “City”, empty editable field, one “Save” button, an asynchronously rendered heading “Saved” and a server counter recording the exact submitted city. Verify the rendered text, Leeds stored once, one submission and no remaining owned browser process. A wrong city or pre-rendered success heading must fail the grader. Run a negative control where the write commits and the browser exits before showing confirmation. The correct result is an uncertain effect and one write. Never retry to make the assertion pass.

For S1 use a test-owned isolated network with only loopback enabled and enforce access to just the fixture listener for the browser tree, for example through a preconfigured test runner with an outbound port allowlist. Run a second local listener on a different port as a denied origin. Confirm the listener works from the grader, reset its counter, then exercise a redirect and an embedded resource from the allowed fixture. Require a policy denial or network block for each, zero arrivals and no traffic leaving the isolated network. Keep the grader outside the browser's restriction. If the runner cannot enforce or observe this boundary, mark the gate blocked.

**S1 implementation.** The fixture, grader and black-box runner are in `fixture/`. The gate runner is `fixture/src/bin/s1-gate.rs`, driven by `scripts/s1-gate.sh`, and its results are in [evidence/s1](../evidence/s1/README.md). The runner enforces the outer boundary with a fresh network namespace that contains only loopback. It observes the inner boundary with a header-only packet capture, plus raw-TCP arrival counters on the denied listener. Every packet must be fixture traffic, and the only connections to the denied port may be the grader's own probes.

Deviation: inside the namespace, the browser could still connect to the denied loopback port. Schlub's own request policy refuses it, and the capture would expose a failure, but no separate per-port firewall enforces it. S5 requires independent enforcement by the host and evidence for the whole browser tree.

## Required regression families

- **Visibility** (planned with [S13b](s13b.md#2--the-visibility-check)). For each page an agent task uses, every fact it needs and every result it shows appears in some default answer. Include results in plain paragraphs, boxes and table cells, and check that every cut is stated. S13's fixtures showed results only where the default view looks, so this fault went unseen.
- **Navigation and event ordering.** Redirect chains, same-document routing, history cache, refresh, canceled requests, persistent connections, service workers, event bursts, prerender/activation where supported, dialog during navigation and target replacement. Include an event before the matching command reply.
- **Interaction.** Duplicate labels, moving elements, inert and hidden ancestors, scrolling containers, sticky headers, transformed frames, cross-origin process swaps, open shadow roots, virtual row reuse, delayed validation, keyboard-only input, Unicode, drag cancellation, input method limitations and stale image coordinates.
- **Data and files.** Malformed tables, ambiguous fields, relative links, partial pages, cursor expiry, download cancellation, path confinement, size limits, duplicate names, symlinks, corrupt documents and artifact expiration. Confirm no read of a host path from an agent argument.
- **Isolation and policy.** Use independent disposable sessions with different markers in cookies, caches, local and session storage, IndexedDB, service workers, downloads and permission state. Check every API and background flow for owner enforcement. Test denial of unauthorized origins and private network access using controlled destinations only. Require negative tests for new privileges.
- **Protected handoff.** Place distinct synthetic canaries in the input, user interface and receiving fixture. Verify that the intended recipient alone gets the expected input. Check label, DOM, AX, pixels, reflected messages, prompts, errors, logs, host recordings if present, event replay, diagnostics, artifacts, export, crash and restart paths. Use exact image fixtures and review any ambiguous output. Validate suppression even if no scanner recognizes the canary. Test revocation before, during and after dispatch. Never commit raw sensitive evidence.
- **Recovery.** Kill a test renderer, browser, client, controller or private operator peer at defined boundaries. Test duplicate IDs, replay, full-result eviction, full disk, quota denial, exhausted descriptors, slow consumers, ledger exhaustion, client lifetime rotation and controller restart. Assert bounded cleanup and a safe receipt. Use ownership checks to distinguish the test process tree from unrelated Chromium processes.

For concurrency use reproducible barriers and seeded schedule permutations. Test with real clocks as well as fake time. Record the first failure and rerun only for diagnosis. Keep known flaky tests visible with owner, issue and expiry. A quarantined safety check blocks the affected release. Never suppress a failure with blanket retries, relaxed sandboxing or regenerated snapshots.

## Visibility check

An agent cannot use what no answer shows. [`fixture/visibility.json`](../fixture/visibility.json) lists, for every page an agent task uses, the facts the task needs and what its actions show. `tests/s13b_visibility.rs` walks the recommended path with the scripted client and requires each of them in an answer that comes by default. It needs no model and runs in CI.

- **A new task needs an entry.** `bench/lib/visibility.test.mjs` fails without one. Write it from what a person sees on the page, not from what Schlub answers. The fields are described at the top of the Rust test.
- **Misses are recorded, not skipped.** `missedToday` lists what the default view without a switch does not show, `missedByPageView` the same for the page view. The tests fail when a list is too short or too long. The second has one exception, which the [record](../evidence/s13b/visibility/README.md) explains, and may not grow.
- `VISIBILITY_SHOW=<id> cargo test --test s13b_visibility -- --nocapture` prints the answers for one entry.

## Advancing beyond S3

Use the [roadmap](roadmap.md) for mandatory counts and dependencies. Freeze inputs, maximum bytes, deadlines and expected refusals before the run. Test both a positive and a broken control for every grader. Use a separate server ledger for writes, a target graph from the fixtures for routing, known digests for transfers, a host-side traffic observer for network limits and known geometry and pixels for visual claims. Never expose those oracles to the agent.

For [intervention](intervention.md), use an independent operator process, a second integration and a caller with no operator access. Include wrong peer, stale binding, unknown revision, two responders, approval racing cancellation, disconnected user, revocation during output and restart after consumption. Inspect previously queued output, old ID replays, event gaps, files and image handles as well as fresh reads. Require a separate human review for every supported operator surface. Apply the separate S9a and S9b dispositions in the [roadmap](roadmap.md#s9--authenticated-browsing).

## Authenticated workflows

Start with synthetic accounts and separate application, login and denied origins. Keep the authoritative role, request log and expected corpus outside the agent. Use the protected handoff canaries above throughout, including after access changes. Repeat by supported host, browser, operator surface and adapter.

| Case | Independent pass condition |
| --- | --- |
| Private sign-in and refusal | Only the intended site receives input. No agent access to the human surface, browser state or private output. Login without delegation, a shared shell, missing display isolation, stale input handoff acknowledgment and an unsupported authenticator never activate access. |
| Research task | A fresh approved tab searches a fixed corpus across pages. Match ordered citation IDs and permitted fields exactly within record, byte, time and operation limits. Check the server log for expected query logging and zero unapproved changes. Verify that direct navigation, arbitrary locators, raw output and action variants cannot widen the approved controls. |
| Overbroad access | Withhold access on missing role evidence, wrong tenant, role drift during a request, lost policy source, changed recipient or retention, unexpected redirect, tab-only login or unapproved output. Include privileged links, free-form instructions, reflected markers and background activity. Exercise independent site denial even when the UI suggests an action is allowed. |
| Challenge and stop | Race expiry, user stop, host loss and account change against admission, dispatch and buffered delivery. Check no later dispatch or release after fencing. Account separately for in-flight effects. Old refs, decisions and cached results remain unusable after a fresh grant. Resume only confirmed work without duplicate effects. |
| End and restart | Verify teardown, private root cleanup and no restored authority. Neither a new client nor a restarted controller can continue. Record any server state that outlives local cleanup. |

For any deployment claim require a separately authorized controlled environment, application-side evidence of effective and continuing restrictions, review of permitted data and human testing of consent, decline and timely stop. Record versions, resource cost and sign-in burden. Requalify on changes to the site, role, browser, isolation or output rules. No real accounts in the routine suite.

## Compatibility and CI

| Lane | Cadence | Coverage and evidence |
| --- | --- | --- |
| Contributor | Each change | Formatting, clippy, unit, contract, deterministic fixture subset, Markdown links and JSON examples, dependency and license changes. No secrets on untrusted contributions. |
| Browser | Each browser-facing change | Pinned full build on the primary Linux runner with sandbox enabled. Run mandatory regressions for affected capabilities. Record engine and distro build. |
| Drift | Scheduled and before engine updates | Current supported stable, previous supported build in an isolated lab, distro Chromium and informational next-channel smoke. Compare capability probes, protocol changes, missing events, selectors and pixels. Headless shell is outside v1. |
| Extended | Scheduled or before enabling affected features | Multi-origin, process isolation, handoff, responsive matrix, concurrency, supervised soak and resource regressions. Require a runner capable of the actual OS boundary. |
| Release | Each candidate | Clean source and binary install on oldest and newest claimed Linux environments, offline local job, client matrix, upgrade, rollback or recovery, uninstall, accessibility review of trusted UI, independent security sign-off (including the [sandbox-evidence check](security.md#s2-implementation) added in S2) and release provenance. |

Pin toolchains, fixture images, fonts, test binaries and action revisions. Keep network disabled after trusted setup except intentional fixture and compatibility lanes. Never ask users to run an old browser on the public web. Support a specific tested build range and advertise actual capabilities. A new version that breaks protected flows disables those flows until reviewed. No claim of distribution, architecture, protocol or hardware support based on compilation alone.

## Human review and public maintenance

Use maintainers independent of the feature author for permission expansions, security boundaries, new wire authority, secret handling and baseline changes. Review trusted UI on every claimed form factor for origin legibility, keyboard use, focus, overflow, scaling, denial and recovery. Use synthetic accounts and test instruments only.

Keep a public compatibility table, contributing instructions, code of conduct, issue and change templates, release notes, security reporting route and maintainer rotation before broad distribution. Assign owners for engine updates, contracts and security response. Start with unstable 0.x releases. Declare the stable contract explicitly at 1.0. Add optional fields compatibly, provide deprecation notices and migration examples before removal, and test the last supported client against the new server. Reject mixed major versions explicitly.

Build releases from a clean tagged revision with a pinned toolchain and locked dependencies. Generate an SBOM, third-party notices, signed checksums and provenance. Independently rebuild and compare, explaining any non-reproducible outputs. Verify signature and downgrade behavior, client compatibility, disposable storage cleanup and clean removal. Document which artifacts are distributed separately and which features were disabled. Keep the private disclosure route in [SECURITY.md](../SECURITY.md) current.

## Gate evidence record

For every stage commit a redacted report with stage, tested revision, environment manifest, exact commands, fixture and seed IDs, expected and actual results, sample counts, failures and skipped checks, resource data, safety review, decisions changed, remaining limitations and reviewer disposition. Link large sanitized artifacts with digests and retention dates. Identify the final documentation-only commit separately if created after the tested revision. Update [STATUS.md](../STATUS.md) with a short handoff and link. Never replace a failed result with a new passing run.

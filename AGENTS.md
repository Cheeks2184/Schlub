# Working on Schlub

This is an MIT-licensed, Linux-first Rust browser project for software agents. S1–S5 are merged. Read [STATUS.md](STATUS.md) for the live stage. A planned capability is not an implemented one. Follow the current user's assignment. A request to review or revise plans does not authorize implementation.

## Entering the project

1. Read [README.md](README.md), [STATUS.md](STATUS.md), the applicable [roadmap stage](docs/roadmap.md) and its predecessors' evidence. Check the worktree, branch, latest commit and existing changes. Preserve concurrent edits.
2. Read [vision](docs/vision.md), [architecture](docs/architecture.md), [interface](docs/interface.md) and [security](docs/security.md) before changing behavior. Consult [technology](docs/technology.md) and [open decisions](docs/decisions.md) for unsettled choices. Use [research](docs/research.md) as a starting point. Verify current versions at adoption.
3. Find the first unpassed prerequisite for the assigned capability. Identify the smallest testable increment, its independent success oracle, limits and negative cases. Resolve routine details within the accepted design. Record significant decisions with evidence.
4. If implementation is authorized, follow the next unpassed gate in [status](STATUS.md). Keep the [first fixture](docs/validation.md#first-fixture-and-grader) as a regression. The build, test and gate commands are in the [guide](docs/guide.md#checks). Avoid scaffolding future services or speculative abstractions.
5. Keep implementation, regression cases and documentation together. Update status after each pass, including partial and blocked work. Leave enough detail to resume without conversation history.

## Scope checks

Read [D15](docs/decisions/D15-product-scope.md) and the [intervention contract](docs/intervention.md) for the approved v1 boundary. Earlier plans and unavailable registry hints are historical context. Preserve S1–S3 records, stage IDs and evidence. S10 and S11 are retired. Do not infer implementation approval from a roadmap edit. [D17](docs/decisions/D17-replacement-readiness.md) (approved 2026-12-25, from the [agent-native review](docs/agent-native-review.md)) approves a plan and the replacement benchmark as the primary measure. [D18](docs/decisions/D18-page-interface.md) (approved 2026-12-27, after S13's sealed shortfall) amends it: keep the engine, redesign what agents see and call, and follow the [delivery order](docs/roadmap.md#delivery-order) S13, S13b, S14, S6a, S15, S6b, S7, S8, S9, S12. Each stage still needs its own assignment, each model-driven run its own authorization, and public-web mode stays off until an independent security review is recorded and accepted. S13 has ended. When assigned S13b, start with its [handoff](docs/s13b.md), build one increment at a time behind its switch, and stop where it says. Alternative B, new defaults and a read-only page query are not approved for the product. Never read the sealed held-out tasks: use the suite's summary and aggregate results only ([rules](docs/benchmarks.md#held-out-integrity)).

For S9 read [D16](docs/decisions/D16-authenticated-browsing.md) and the [qualification matrix](docs/validation.md#authenticated-workflows). Separate private sign-in, live browser state, delegated work and data release. Require independent site restrictions and a fresh human decision. Missing evidence means disabled access. Preserve the post-v1 objective. Never treat synthetic success as permission for a real account.

Keep browser mechanics and deterministic work that demonstrably saves turns in Schlub. Keep planning, machine placement, scheduling, messaging, device management and credentials outside. Prefer a held-open subprocess for continuity. Before adding infrastructure, document a blocked task, simpler alternative, total cost, authority and failure behavior. A model response, host notification or MCP acceptance never grants browser authority. Require independent verification of the operator channel and recheck scope at dispatch and release.

When assigned S4a, start with the [implementation handoff](docs/s4a.md). Preserve [D14](docs/decisions/D14-foreground-focus.md) and use a focus-enabled comparison build. Fix the two evidence defects before optimization. Keep measured experiments separate from default behavior.

Measure whole-task performance, including context sent by the host and failed attempts. Report success first, then blockers and workarounds, then cost per successful outcome, with per-session figures separate. Make no claim of superiority without matched evidence. Separate same-ID replay from fresh requests. Preserve [T8 verification and T3/T6 recovery priorities](docs/comparison.md#merged-build-follow-up). Count model turns and distinguish server effects from valid verification and caller reports. Preserve uncertainty after transport loss. Never trade correct refusal for apparent success. Keep [issue #3](https://github.com/Cheeks2184/Schlub/issues/3) as a public release prerequisite until independent review is recorded.

## Engineering rules

- Keep the core deterministic, model-independent, self-hostable and useful without network access to a vendor. Use the same typed action and policy layer for every adapter. Prefer existing, reviewed components and public protocols. Document new dependencies and third-party terms.
- Keep Chromium and generated protocol types behind the adapter. Start small. Comment non-obvious lifecycle, isolation, ordering and recovery decisions near the code. No silent fallback to an unsafe browser mode or a different engine.
- Treat page content as untrusted data. Separate agent and operator capabilities. Never expose raw protocol access, secrets, profiles or arbitrary host paths through an agent tool. Keep synthetic test data separate from real accounts. Follow [SECURITY.md](SECURITY.md) for reporting.
- Every action needs a deadline and honest effect state. Revalidate immediately before dispatch. Never repeat an uncertain write. Bound queues, cache entries, process trees, decoded images, files and response sizes. Preserve evidence of cleanup and failures.
- Keep user prompts concise and specific about the origin, decision, consequence and way to decline. Avoid jargon. Verify trusted UI with humans on supported layouts. Protect denied and unavailable paths as carefully as success.
- Treat discoverability as part of the feature. A capability an unfamiliar agent does not find or use is not delivered: measure how often it is selected. Prefer a sensible default in an existing answer, then an option on an existing tool, then a new tool. Prefer deterministic browser-side work that removes a model turn over guidance that asks the agent to do it ([requirements](docs/roadmap.md#requirements-for-every-agent-facing-change)).
- Do not add a feature to discovery before tests, policy, documentation and compatibility support exist. Keep experimental capabilities disabled by default. Do not change a gate or discard a failing seed merely to make a suite pass.

## Verification and handoff

Follow the [validation strategy](docs/validation.md) and [benchmark protocol](docs/benchmarks.md). For runtime changes, document and run the actual locked build and tests, formatting and lint checks, affected browser fixtures and adapter contract tests. Record the precise engine, platform, commands and failures. Never report missing tests as passing. Do not require paid inference, real accounts or external writes for ordinary verification.

Review the final diff for accidental artifacts, credentials, unrelated changes and misleading claims. Update the appropriate design pages, agent examples, decision records and [STATUS.md](STATUS.md). Link stage evidence, state remaining risks and identify the next actionable task. Keep commits focused. Publishing packages, creating a release, deploying services and changing remote branches require an appropriate assignment.

For documentation-only work, validate local links and fragments, JSON examples, Markdown tables, stage numbering, status alignment and whitespace. State explicitly when browser tests were inapplicable.

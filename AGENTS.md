# Working on Schlub

This is an MIT-licensed, Linux-first Rust browser project for software agents. The repository began as plans only. Read [STATUS.md](STATUS.md) for the live stage. A planned capability is not an implemented one. Follow the current user's assignment. A request to review or revise plans does not authorize implementation.

## Entering the project

1. Read [README.md](README.md), [STATUS.md](STATUS.md), the applicable [roadmap stage](docs/roadmap.md) and its predecessors' evidence. Check the worktree, branch, latest commit and existing changes. Preserve concurrent edits.
2. Read [vision](docs/vision.md), [architecture](docs/architecture.md), [interface](docs/interface.md) and [security](docs/security.md) before changing behavior. Consult [technology](docs/technology.md) and [open decisions](docs/decisions.md) for unsettled choices. Use [research](docs/research.md) as a starting point. Verify current versions at adoption.
3. Find the first unpassed prerequisite for the assigned capability. Identify the smallest testable increment, its independent success oracle, limits and negative cases. Resolve routine details within the accepted design. Record significant decisions with evidence.
4. If implementation is authorized and no stage has begun, start with the [first fixture](docs/validation.md#first-fixture-and-grader). The build, test and gate commands are in the [guide](docs/guide.md#checks). Avoid scaffolding future services or speculative abstractions.
5. Keep implementation, regression cases and documentation together. Update status after each pass, including partial and blocked work. Leave enough detail to resume without conversation history.

## Engineering rules

- Keep the core deterministic, model-independent, self-hostable and useful without network access to a vendor. Use the same typed action and policy layer for every adapter. Prefer existing, reviewed components and public protocols. Document new dependencies and third-party terms.
- Keep Chromium and generated protocol types behind the adapter. Start small. Comment non-obvious lifecycle, isolation, ordering and recovery decisions near the code. No silent fallback to an unsafe browser mode or a different engine.
- Treat page content as untrusted data. Separate agent and operator capabilities. Never expose raw protocol access, secrets, profiles or arbitrary host paths through an agent tool. Keep synthetic test data separate from real accounts. Follow [SECURITY.md](SECURITY.md) for reporting.
- Every action needs a deadline and honest effect state. Revalidate immediately before dispatch. Never repeat an uncertain write. Bound queues, cache entries, process trees, decoded images, files and response sizes. Preserve evidence of cleanup and failures.
- Keep user prompts concise and specific about the origin, decision, consequence and way to decline. Avoid jargon. Verify trusted UI with humans on supported layouts. Protect denied and unavailable paths as carefully as success.
- Do not add a feature to discovery before tests, policy, documentation and compatibility support exist. Keep experimental capabilities disabled by default. Do not change a gate or discard a failing seed merely to make a suite pass.

## Verification and handoff

Follow the [validation strategy](docs/validation.md) and [benchmark protocol](docs/benchmarks.md). Once a Rust workspace exists, document and run the actual locked build and tests, formatting and lint checks, affected browser fixtures and adapter contract tests. Record the precise engine, platform, commands and failures. Never report missing tests as passing. Do not require paid inference, real accounts or external writes for ordinary verification.

Review the final diff for accidental artifacts, credentials, unrelated changes and misleading claims. Update the appropriate design pages, agent examples, decision records and [STATUS.md](STATUS.md). Link stage evidence, state remaining risks and identify the next actionable task. Keep commits focused. Publishing packages, creating a release, deploying services and changing remote branches require an appropriate assignment.

For documentation-only work, validate local links and fragments, JSON examples, Markdown tables, stage numbering, status alignment and whitespace. State explicitly when browser tests were inapplicable.

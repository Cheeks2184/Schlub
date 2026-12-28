# D12: Whole-task comparison against existing tools

**Status:** recorded at S5 (2026-12-23), approved with S5 and merged in PR #12 (2026-12-24). Open through S12: each stage that changes agent-facing behavior adds a dated entry. Owner stages: S4–S12.

## Question

Does Schlub save an agent work against existing browser tools (Playwright MCP, agent-browser) on whole tasks? The measure counts model requests, tokens, failed attempts and wall time, without trading correct refusal for apparent success. Where the benefit disappears, narrow the scope or reuse upstream components ([benchmarks](../benchmarks.md), [comparison](../comparison.md)).

## Method

The same tasks, prompt, model (Claude Haiku 5.5 through Claude Code 2.1.353), Chrome build and seeds for every tool. The fixture server's own ledger grades each run. Repeated writes, false success, false verification and under-claimed success are counted separately from success. Experiments run as Schlub-only arms paired with the default arm by task and seed. Each arm reports 95% intervals from a task-cluster bootstrap. Transcripts of every failed or repeated-write run are read. Runs are pilots: three seeds per task.

## Entries

### S3 baseline, `a151d8b` (2026-12-23)

[Analysis](../../evidence/s3/bench/analysis-a151d8b.md). Schlub 21/24, 7.76 requests and 77,296 input tokens per success. Playwright MCP 20/24, with 5.90 and 62,018. Low scripted cost. The causes were expectations that could not come true, a false `verified` (fixed in S4a), and missing field values.

### S4, merged S4b build `0ef8047` (2026-12-23)

[Analysis](../../evidence/s4b/bench/analysis-0ef8047.md), 255 sessions.

- **Headline tasks:** Schlub 24/24, 5.42 requests and 53,168 input tokens per success, wall p50 8.6 s, no repeated write, no false success or false verification. That is 30% fewer requests and 31% fewer tokens per success than its baseline. It is now below Playwright MCP (21/24, 5.76, 60,159) and agent-browser (19/24, 10.16, 120,973).
- **Visible-result variants:** Schlub and Playwright both 9/9. Playwright uses about one request fewer per task.
- **Large pages:** Schlub 10/18 at 27 requests per success, against Playwright 14/18 at 9. This is Schlub's main gap. Causes: refusals of `changedSince` with advice that did not apply (fixed in S5), the documented row-by-text gap, and silent writes.
- **Regression:** under-claimed success rose from 7 to 9 runs, all on tasks whose effect is visible only on the server. These are honest reports, not repeated writes.
- **Experiments:**
  - `write-delta` saved 0.33 requests and 3,954 tokens per headline task, with intervals excluding zero. It is not adopted: its safety on silent large-page writes is unproven, since its three repeated trims were model errors with no delta delivered. A targeted rerun is the next step.
  - `scoped-reads` showed no benefit and is not adopted.
  - Both stay off by default.

## Current decision

Keep building Schlub's own action and observation layer. On ordinary pages, the whole-task evidence now favors it on requests, tokens, repeated writes and verification honesty. The adapter, policy and evidence guarantees that existing tools lack are kept. Narrow nothing yet. Large pages are the area where an existing tool does materially better, and closing that gap ranks ahead of further token optimization. No comparative claim is published from pilots. The [efficiency target](../benchmarks.md) governs public claims at S12.

## Primary measure (D17, 2026-12-25)

The [replacement benchmark](../benchmarks.md#replacement-benchmark) is the approved primary measure of the product claim ([D17](D17-replacement-readiness.md)). Results lead with successful task completion, then blockers and workarounds, then total inference per successful outcome with failed attempts included. Per-session figures are reported separately. The planned arms are Claude Code with Claude Haiku, Claude Code with Claude Opus, and Codex with a GPT model, with native browser integrations where a repeatable run is practical. No run is authorized by this entry. Comparisons from different runs are context, and no claim of superiority is made without matched evidence. Every entry above already reports per success where it compares tools.

## After S13 (D18, 2026-12-27)

The [corrected sealed run](../../evidence/s13/sealed-rescore/README.md) shows Schlub behind Chrome DevTools MCP on Haiku and Luna, before and after S13, and level on Opus. That replaces the reading above, which came from development tasks. Keep the engine and redesign the agent interface ([D18](D18-page-interface.md)). If the evidence of S13b does not support that, the [reconsideration checkpoint](D18-page-interface.md#reconsideration-checkpoint) weighs a narrower product or reuse of an existing tool. Efficiency margins are now set together with the number of tasks needed to show them ([E7](../benchmarks.md#e7--does-it-hold-on-unseen-tasks)).

## Revisit when

- A stage changes agent-facing behavior (add an entry with a paired run).
- `write-delta` gets its targeted rerun.
- Large-page support changes (`changedSince` on a part, row-by-text).
- An upstream tool closes the verification-honesty gap at lower cost.

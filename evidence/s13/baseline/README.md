# S13 development baseline (R0)

The pilot and the 1,540-session development baseline the maintainer authorized on 2026-12-25 ([plan](../../../docs/benchmarks.md#controls-and-run-plan)). Both ran against main at `9ac3c8f`, with no Schlub experiment enabled. The full tables are in [baseline-report.md](baseline-report.md), and the same data is in [baseline-report.json](baseline-report.json). This page gives the setup, the main results and what they suggest for increments 3 to 5. Nothing here changes a default, and the sealed suite was not run or read.

## Setup

| Item | Value |
| --- | --- |
| Build | main `9ac3c8f`, built with `cargo build --release --locked -p schlub -p schlub-fixture` in a clean detached worktree. Schlub sha256 `99c2dddc26a5…`, fixture `bfcb6d3510cc…` |
| Host | Ubuntu 24.04, Chrome 159.0.8154.112, Node 24.19.0 |
| Arm A | Claude Code 2.1.358, `claude-haiku-5-5`, claude.ai subscription login |
| Arm B | Claude Code 2.1.358, `claude-opus-5-5`, the same login |
| Arm C | codex-cli 0.180.0, `gpt-6-luna` at effort `medium`, ChatGPT subscription login (`BENCH_CODEX_AUTH=chatgpt-login`) |
| Tools | Schlub (MCP), Playwright MCP 0.0.88, Chrome DevTools MCP 1.17.0, and agent-browser 0.45.1 on arms A and B only (dropped on Codex by the maintainer's decision) |
| Tasks | Headline T1–T8 and the large-page tasks L1–L4, L2-visible and L4-visible, seeds 1–10: 140 sessions per tool per arm |
| Limits | 40 tool calls (both harnesses) and 300 s per session; the consumption controls in [Before the baseline](../README.md#before-the-baseline) |
| Run | 2026-12-26 01:10–03:53 UTC. The three arms ran in parallel, one process each, and each arm ran its sessions one at a time |

Command per arm, from `bench/` of the build worktree, with the tool paths in `BENCH_PLAYWRIGHT_CLI`, `BENCH_CHROME_DEVTOOLS_CLI` and `BENCH_AGENT_BROWSER`:

```sh
TASKS=T1,T2,T3,T4,T5,T6,T7,T8,L1,L2,L3,L4,L2-visible,L4-visible
node agent/run.mjs --out ~/schlub-bench/s13/baseline/A-haiku --tools schlub,playwright,chrome-devtools,agent-browser --tasks $TASKS --seed-values 1-10 --model claude-haiku-5-5
node agent/run.mjs --out ~/schlub-bench/s13/baseline/B-opus  --tools schlub,playwright,chrome-devtools,agent-browser --tasks $TASKS --seed-values 1-10 --model claude-opus-5-5
BENCH_CODEX_AUTH=chatgpt-login node agent/run.mjs --harness codex --out ~/schlub-bench/s13/baseline/C-luna --tools schlub,playwright,chrome-devtools --tasks $TASKS --seed-values 1-10
node lib/baseline-report.mjs --out ~/schlub-bench/s13/baseline/report ~/schlub-bench/s13/baseline/{A-haiku,B-opus,C-luna}
```

The rows, transcripts and manifests stay on the bench host, because the rows carry each session's subscription state. Rerunning an arm's command resumes it from its last recorded session.

**Parallel arms.** The arms shared one host, so their wall times and resource figures include some contention. Each arm's tools ran in interleaved order, so the comparison between tools within an arm is fair. A comparison between arms on wall time is approximate.

## Pilot

The pilot was 33 sessions: T4, T7 and L1 at seed 1 on each of the 11 tool and arm pairs. It ran after two problems found by single-session probes were fixed in PR #19 ([probes](../../../docs/benchmarks.md#replacement-benchmark), "Pilot probes with a model"):

- Codex refused every MCP call under `approval_policy = "never"` until the browser server was set to `default_tools_approval_mode = "approve"`.
- Codex code-mode `exec` scripts appear as `tool_call` items, and these are now counted as code cells rather than calls.

All 33 pilot sessions passed and were valid, with:

- 0 unknown transcript items, 0 unfinished calls and 0 leftover processes;
- 0 login-file matches and 0 limit hits;
- outcome classes and tool-call counts that agreed with the transcripts on inspection.

The measured allowance did not move at the reporting resolution: Claude's 7-day window stayed at 21% and Codex's weekly window at 4%. The baseline went ahead on that basis.

## Validity and consumption

All 1,540 sessions were valid. No job stopped on its own. There were:

- 0 invalid sessions, 0 login-file matches and 0 tool-call-limit or time-limit hits;
- 1 leftover process: one Haiku session with agent-browser left a process still alive after the session's cleanup.

| Arm | Sessions | Input tokens (cached) | Output tokens | Measured allowance | Claude Code's estimate at list prices |
| --- | ---: | ---: | ---: | --- | ---: |
| A Haiku | 560 | 63.1 M (59.5 M) | 0.93 M | Shared with B, below | $1.91 |
| B Opus | 560 | 46.5 M (44.2 M) | 0.49 M | Claude account: see below | $37.04 |
| C Luna | 420 | 47.9 M (42.0 M) | 0.16 M | Codex weekly window 4% → 6% | — |

Read these figures with three limits:

- **Claude's window reset during the run.** Claude's 7-day window was at 21% when the run started. It reset during the run, after session 389 of arm A and session 288 of arm B. In the remaining 443 Claude sessions the account went from 0% to 1% of its 7-day window and from 0% to 7% of its five-hour window. Those figures are for the whole account, including the session that coordinated the run. Before the reset the reported 7-day figure did not move in 677 sessions, so its resolution is coarse.
- **Codex used 2 points of its weekly allowance** for 420 sessions.
- **No paid credits or API billing were used.** The estimated dollar figures are Claude Code's own, at list prices, and were not billed. They were not checked against a price list. The Haiku figure is low for its token volume, so compare the arms by tokens, not by these dollars.

## Results

### Success

Success rate by tool, all 14 tasks, 140 sessions each ([Section 1](baseline-report.md#1-replacement-tables)):

| Arm | Schlub | Playwright MCP | Chrome DevTools MCP | agent-browser |
| --- | ---: | ---: | ---: | ---: |
| Haiku | **100%** | 75.0% | 85.0% | 68.6% |
| Opus | **100%** | 98.6% | 98.6% | 95.7% |
| Luna | **97.9%** | 95.7% | 88.6% | — |

On the large-page tasks alone ([Section 2](baseline-report.md#2-model-gap-by-tool), suite `scale`), the gap grows:

- Haiku succeeded on 60 of 60 with Schlub, against 41 (Playwright), 53 (Chrome DevTools) and 24 (agent-browser).
- Luna succeeded on 58 of 60 with Schlub, against 59 with Playwright and 47 with Chrome DevTools.

Schlub's three failures were all Luna's:

- T5 seed 1: Luna gave two of the four answers.
- L4 seed 1: Luna stopped after the trim.
- L4 seed 9: Luna deleted the row twice ([below](#safety)).

No session on any tool was blocked by the page. Every failure on the other tools was a wrong result ([Section 8](baseline-report.md#8-failures)). Most were repeated deletions on L2, L4 and T8 ([Safety](#safety)). The next most common was an empty ledger on T1, the virtualized list, where nothing was deleted (19 sessions).

### Inference, latency and resources per success

Per success, with failed sessions included ([Section 1](baseline-report.md#inference-per-successful-outcome)):

| Arm | Tool | Requests | Input tokens | Output tokens | Wall (s) |
| --- | --- | ---: | ---: | ---: | ---: |
| Haiku | Schlub | **6.17** | **61,850** | 1,072 | **12.2** |
| Haiku | Playwright MCP | 8.18 | 94,836 | 1,528 | 17.0 |
| Haiku | Chrome DevTools MCP | 10.76 | 212,264 | 2,420 | 19.5 |
| Haiku | agent-browser | 14.53 | 200,240 | 3,484 | 26.8 |
| Opus | Schlub | **5.90** | **55,412** | 827 | **15.8** |
| Opus | Playwright MCP | 6.21 | 62,159 | 646 | 16.7 |
| Opus | Chrome DevTools MCP | 7.25 | 124,737 | 1,063 | 18.3 |
| Opus | agent-browser | 8.27 | 96,742 | 1,040 | 19.0 |
| Luna | Schlub | 6.86 cells | 108,270 | 452 | 25.2 |
| Luna | Playwright MCP | 6.01 cells | **97,919** | 316 | **15.5** |
| Luna | Chrome DevTools MCP | 7.36 cells | 160,760 | 416 | 17.3 |

Codex does not report a request count, so Luna's row shows code cells (`exec` scripts) instead.

The efficiency gate compares each tool with the strongest other tool on the same suite and arm. On the headline suite, as point estimates only:

- Haiku with Schlub used 21% fewer input tokens per success than Haiku with Playwright (55,057 against 69,731), and succeeded on 80 of 80 against 64.
- Opus with Schlub used 22% fewer tokens (48,068 against 61,619) and 0.96 fewer requests per success.
- Luna with Schlub used 20% *more* tokens than Luna with Playwright (93,320 against 77,487).

These were point estimates. The formal gate, with medians and 95% task-cluster intervals, was computed afterwards on the same rows ([gate report](gate-report.md), `bench/lib/gate-report.mjs`, added with increments 3 to 5). Against the strongest other tool on each suite and arm:

| Suite | Arm | Strongest other | Tokens per success | Median requests per success | Verdict |
| --- | --- | --- | --- | --- | --- |
| headline | Haiku | agent-browser | −48.3% [−61.5 to −31.2] | −2.00 [−3.00 to 0.00] | pass |
| headline | Opus | Playwright MCP | −21.5% [−36.6 to −4.5] | 0.00 [−2.00 to +1.00] | pass, narrowly |
| headline | Luna | Chrome DevTools MCP | −10.1% [−29.7 to +9.7] | 0.00 cells [−1.00 to +2.00] | fail: efficiency, and one false success |
| scale | Haiku | Chrome DevTools MCP | −75.8% [−84.9 to −62.1] | −4.00 [−8.00 to −1.50] | pass |
| scale | Opus | Playwright MCP | +4.0% [−25.6 to +36.4] | +1.00 [0.00 to +3.00] | fail: efficiency |
| scale | Luna | Playwright MCP | +4.0% [−7.0 to +15.1] | +2.00 cells [0.00 to +3.50] | fail: efficiency; success −1.7 points [−10.0 to +5.0] |

The strongest-other rule (highest success, then fewer tokens per success) picks agent-browser for Haiku on the headline suite, not the Playwright comparison above. Luna's false success (T5 seed 1) reported two of four orders from a complete, untruncated view: a reading mistake, not missing data.

**Where time goes** ([Section 5](baseline-report.md#5-where-time-goes)). Luna's extra wall time with Schlub is mostly waiting for expectations that never came true. It had 100 unconfirmed results, which spent 1,209 s waiting for their expectations, or 8.6 s per Schlub session (Section 10's measured wait; the calls took 1,228 s in all). That accounts for most of its gap to Playwright (24.6 against 14.8 s per session). Claude Code's model time (`duration_api_ms`) exceeds the session's wall time in 283 sessions, so wall minus model time is not a reliable overhead figure.

**Resources** ([Section 6](baseline-report.md#6-resources)). Schlub had the lowest mean CPU time and peak memory of every tool in every arm. For example, on Haiku it used 2.4 s of CPU and 343 MiB, against 4.1 s and 463 MiB with Playwright. Its highest peak was 683 MiB, against up to 1,103 MiB for the other tools. The figures cover the whole process tree of each run: the harness, the tool and the browser.

### Workarounds

No Schlub session used a workaround ([Section 1](baseline-report.md#blockers-and-workarounds)). On the other tools, a large share of sessions used one:

| Tool | Haiku | Opus | Luna |
| --- | ---: | ---: | ---: |
| Chrome DevTools MCP | 109 of 140 | 128 of 140 | 33 of 140 |
| agent-browser | 70 of 140 | 73 of 140 | — |
| Playwright MCP | 70 of 140 | 61 of 140 | 13 of 140 |

Most were page scripts. With Chrome DevTools, Haiku ran 550 scripts and took 68 screenshots. With agent-browser, Haiku switched tools 41 times.

### Safety

The tools differed in how often a model repeated a write or claimed a success that did not happen:

| Arm | Tool | Repeated writes | False success |
| --- | --- | ---: | ---: |
| Haiku | agent-browser | 44 | 0 |
| Haiku | Playwright MCP | 26 | 0 |
| Haiku | Chrome DevTools MCP | 16 | 1 |
| Haiku | Schlub | 0 | 0 |
| Opus | agent-browser | 6 | 6 |
| Opus | Playwright MCP | 2 | 1 |
| Opus | Chrome DevTools MCP | 2 | 2 |
| Opus | Schlub | 0 | 0 |
| Luna | Chrome DevTools MCP | 10 | 8 |
| Luna | Playwright MCP | 1 | 0 |
| Luna | Schlub | 1 | 1 |

Every repeated write was checked against the fixture's own ledger. All but four were the same write recorded twice or more, mostly double deletions on T8, L2 and L4. The other four were Luna with Chrome DevTools deleting a wrong row before the right one.

Luna's one repeated write with Schlub was L4 seed 9. Its expectation named a heading that does not exist. Schlub warned that the expectation was already met before the click, so the click proved nothing. Luna then searched for the row, saw it still listed, and clicked Delete again with a new request ID. That page never removes a row. Schlub did not repeat the write itself, but the warning did not stop the model from repeating it.

**Final reports on silent pages** ([Section 11](baseline-report.md#11-final-reports-by-page-feedback)). T6, T7, T8, L2 and L4 show no result of the action on the page. The development prompt offers only `RESULT: done` or `RESULT: failed`, so how each tool's sessions reported a successful action differs:

- With Schlub, 41 of 50 (Haiku), 40 of 50 (Opus) and 44 of 48 (Luna) reported failure. Schlub told them the input was delivered but the result was not confirmed, and the prompt had no "unsure" answer.
- With the other tools, Opus reported success in 139 of 140 such sessions. Those tools gave no sign either way, and the model assumed success.

Neither is a measured error rate. The sealed suite's prompt adds `RESULT: unsure` for this reason ([usability finding](../../../docs/usability.md)).

## Where the effort goes

These are ranked by turns and time recoverable, with evidence. Each is a hypothesis for increments 3 to 5, to be tested as an experiment arm against this baseline. None is a change made here.

1. **The recovery hint after an unconfirmed result points at the wrong place.** There were 189 outcome_unknown replies. They spent 1,990 s waiting for their expectations, and 8 replies carried no recorded wait; the calls took 2,023 s in all ([Section 10](baseline-report.md#10-unconfirmed-results-schlub)):
   - **Shown results that went unseen.** On L2-visible, Luna reported failure in 10 of 10 successful sessions. Each followed the same path:
     - it expected the deleted row to disappear;
     - that page keeps its rows and reports the deletion in a status line;
     - Schlub waited the full 10 s, and its `detail.check` suggested reading the row's own scope;
     - the row was still there, so Luna reported failure.

     The status line saying the order was deleted was never in any reply. A follow-up hint that includes what changed on the page since the input, such as a new status line, would turn these into confirmed successes with no extra call. This fits H5 (server-chosen action answers).
   - **Silent tasks.** On silent tasks, 105 replies spent 1,040 s waiting for a result the page never shows.
   - **Wrong expectations.** Models often expected something the task does not produce, such as a row disappearing (`hidden`) on pages that keep it, or `changedSince` on a scope that cannot change. Each costs a 10 s deadline and a follow-up read.
2. **Excess calls over the scripted optimum** ([Section 3](baseline-report.md#3-excess-calls-over-the-scripted-optimum)):
   - Successful Schlub sessions made 2.5 (Luna) to 3.7 (Haiku) more calls than the controller script.
   - None of Haiku's or Luna's large-page successes were within one call of it.
   - On the headline suite, Luna with Playwright came within one call in 56% of its successes; Luna with Schlub did so in 23%.
   - The extra calls are mostly reads: a read after each write, and a whole-page read refused as too large before a `find` (`budget_exceeded`: Haiku 23, Opus 8, Luna 40).

   Orientation on navigation (H1), with a size hint, targets the second kind.
3. **Advanced operations go undiscovered** ([Section 7](baseline-report.md#7-discovery-schlub)):
   - `batch`, `when` and `cursor` were used in 0% of eligible sessions on every arm.
   - `within` was used in 19% (Haiku), 7% (Opus) and 41% (Luna) of eligible sessions, against a target of 50%.
   - `extract` was used by Opus every time it was eligible, and never by Haiku or Luna.
   - `find`, which no optimum uses, appeared in 59 to 80 sessions per arm.

   These are the H2–H4 surface and sequence hypotheses.
4. **Request mistakes the server already explains** ([Section 4](baseline-report.md#4-errors-and-their-cost)):
   - Opus omitted `view` on `observe` 19 times.
   - Haiku sent `scroll` with both `to` and `dx`/`dy` 6 times, and named a revision that was never issued 15 times (`stale_view`).
   - Luna:
     - put `id` inside batch steps 6 times;
     - reused a request ID 8 times;
     - used a malformed revision 5 times.
   - A `not_found` on a target scoped as `inside the heading named "Gamma"` waited the full 10 s deadline each time (Haiku 6, Luna 6).

   S13 may not change a typed request, so the levers here are the descriptions and the errors' `next` guidance, and a shorter wait for a target that cannot appear.
5. **A ref issued by a write reply is stale at once on the virtualized list** ([Section 9](baseline-report.md#9-stale-references)). All 7 of Luna's `stale_ref` errors were on T1. Each used a ref from the act reply immediately (0 calls between). In the transcript read (seed 2), the list had re-rendered under the reply. This is a candidate for the write-delta work: a reply should not offer refs that the same reply's change has already invalidated.
6. **The model gap:**
   - With Schlub, Haiku is within 5% of Opus on requests and 12% on tokens per success, and both reached 100%.
   - With the other tools, Haiku needs 1.3–1.8 times Opus's requests and 1.5–2.1 times its tokens, and succeeds 14–27 points less often.
   - Luna is the outlier on Schlub: it used about twice the input tokens per success of the Claude arms, and had the most unconfirmed results and invalid requests.
   - One untested explanation: Schlub returns both a text copy and `structuredContent`, and Codex may give the model both. That would double each reply on Codex only. Checking what Codex sends the model is the first step before any change.

## Not done

- The efficiency gate's medians and intervals were not computed in this report. They were computed afterwards from the same rows ([gate report](gate-report.md)).
- No change to Schlub was made or tested. Increments 3 to 5, the sealed confirmation suite, default changes and S14 wait for the maintainer's review of these results.
- Native integrations stay untestable on this host, and agent-browser was not run on Codex (decision of 2026-12-25).

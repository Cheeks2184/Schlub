# S13 increments 3 to 5: experiments, targeted runs and dispositions

Increments 3 to 5 of [S13](../../../docs/s13.md) after the approved [baseline](../baseline/README.md). Every behavior change is an operator-only experiment, off by default (`--experiment NAME`, reported by `session info`). Each was first run on its own against a control of the same build, on the three baseline arms. Only then were the promising ones combined for the final development comparison. Negative results are kept here. The sealed held-out suite was not run or read. The maintainer provisionally approved candidate A on 2026-12-26; the [refinement pass](#refinement-pass) made it the default on this branch and measured the result.

## Contents

- [Setup](#setup)
- [Investigations](#investigations)
- [Targeted runs](#targeted-runs): one experiment at a time against a same-build control
- [Safety review of the targeted runs](#safety-review-of-the-targeted-runs)
- [Fixes found by the runs](#fixes-found-by-the-runs)
- [Dispositions](#dispositions)
- [Final development comparison](#final-development-comparison)
- [Recommendation](#recommendation)
- [Refinement pass](#refinement-pass): review fixes, candidate A as the default, table and guidance fixes, five matched runs, the [final matched run](#final-matched-run-435bc0a) and the [current recommendation](#recommendation-after-the-refinement-pass)
- [Sealed confirmation plan](#sealed-confirmation-plan)
- [Verification](#verification)
- [Consumption](#consumption)
- [Remaining weaknesses](#remaining-weaknesses)

## Setup

The arms, harnesses, tools, limits and host are the baseline's ([setup](../baseline/README.md#setup)): Claude Code 2.1.358 with `claude-haiku-5-5` (A) and `claude-opus-5-5` (B), and codex-cli 0.180.0 with `gpt-6-luna` at effort `medium` (C), all on subscription logins. No API key or separately billed access was used.

| Run | Build | Configurations | Tasks and seeds | Sessions |
| --- | --- | --- | --- | ---: |
| Targeted | `d91e1ff` (experiments and bench tooling, before the review fixes) | control (no experiment) and each experiment alone: Haiku and Luna 7, Opus 5 (`strict-expect` and `single-copy` skipped on Opus: the first lost on Haiku, the second targets Codex) | the baseline's 14 tasks, seeds 1–3 | 798 |
| Final | `58892bc` (review fixes and the run-found fixes below). Two earlier starts were stopped and are not analysed: on `13b88ca` after 130 sessions, when the heading fix landed, and on `a643e24` after 225 sessions, when they showed a repeated write ([below](#fixes-found-by-the-runs)). Their partial rows stay on the bench host | candidate A and candidate B ([below](#final-development-comparison)), plus a three-way report run | 14 tasks, seeds 1–10; three-way: 7 tasks, seeds 1–5 | 1,155 |
| Follow-up 1 | `6e61018` (candidate A's success-message wording, below, and the second review fixes) | candidate A, three-way reports | the three-way run's 7 tasks, seeds 1–5 | 105 |
| Follow-up 2 | `b6d6ad1` (follow-up 1 plus the new-ID note, below) | candidate A on Luna | T6, T7, L1, L3, seeds 1–10 | 40 |

Each configuration and seed was its own job, interleaved seed by seed so time of day and rate limits fall evenly on every configuration. The per-seed jobs were merged for analysis only. `bench/lib/s13-measures.mjs` pairs each experiment with its control by task and seed and gives the task-cluster bootstrap interval of every difference ([bench README](../../../bench/README.md#s13-hypothesis-measures)). Its output per arm is in [targeted/](targeted/).

**Drift check.** The targeted control (`d91e1ff`, no experiment) and the baseline's Schlub rows (`9ac3c8f`) at the same tasks and seeds 1–3 agree closely: success 42/42, 42/42 and 40/40 on both builds; mean input tokens per session 62.2k vs 61.6k (Haiku), 55.1k vs 56.4k (Opus), 104.5k vs 108.9k (Luna). So a comparison of the final candidates with the baseline across builds is sound, within about 4%.

## Investigations

**Duplicate delivery through Codex (H4 of the brief).** Confirmed and bounded. Luna runs in Codex's code mode, where a script receives the whole MCP result object. Printing it sends both the text copy (escaped) and `structuredContent` to the model, because Codex's result de-duplication is off by default in 0.180.0. Per Schlub session the duplicate is about 4,000 bytes, roughly 1,000 tokens. That is about a quarter of Schlub's uncached gap to Playwright on Luna. It is not the "2×" overhead suspected: the duplicate adds 1.20× total and 1.36× uncached input per success on the headline suite. Harness overhead and Schlub overhead are separated in that measurement. `toolResultBytes` counts the text copy only, so the structured copy was invisible in the baseline tables. The fix that is Schlub's to make is `single-copy` (below). The rest is Codex's default, which a host operator can change.

**Why `batch`, `when` and `cursor` went unused.** The baseline counted their use against the scripted optimum, which batches steps before the page has been read. An unfamiliar agent cannot know those steps in advance, so that eligibility was a flawed measure. The transcripts show where demand really was:
- Opus sent 24 batches of [navigate, observe]. That is demand for the first view on navigation, which increment 3's orientation supplies.
- Haiku sent [fill × 3, observe].
- T5 agents read one text observe (3 calls), which beats extract plus `cursor`.
- L3 agents used `find` instead of `cursor`.

`within` was used where a row or card had to be told apart. Its low count follows the tasks, which seldom need it.

**Luna's T5 false success.** The page's view was complete and untruncated; the model misread it (missing two of four order numbers). The same answer recurs at seed 1 in every configuration, both builds, so it is a reproducible model reading error, not a tool defect.

**Stale references after interactions.** Two defects were found and fixed by default (with regression tests, [s13.md](../../../docs/s13.md#increments-3-to-5-as-built)). A scoped read whose `within` names a ref from a part read resolved it in a whole-page read and retired it (`stale_ref`). And scroll-to-find on a virtual list answered a target the list had already redrawn.

## Targeted runs

Paired differences are the experiment minus its control: 42 pairs over 14 tasks per arm, with the 95% task-cluster interval. **Bold** marks an interval that excludes zero. Codex reports no model-request count, so Luna's requests are code cells, which are not paired. Full tables: [Haiku](targeted/A-haiku/summary.md), [Opus](targeted/B-opus/summary.md), [Luna](targeted/C-luna/summary.md).

### Effect on cost and time (all 14 tasks)

| Experiment | Arm | Success (pts) | Requests | Input tokens | Wall time (s) | Tool errors |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| `quiet-stop` | Haiku | 0.0 | +0.12 | +1,294 | **−3.25** [−5.14, −1.26] | +0.05 |
| | Opus | 0.0 | +0.05 | +142 | **−1.15** [−2.80, −0.02] | — |
| | Luna | 0.0 | n/a | **−4,222** [−7,872, −767] | **−7.86** [−11.33, −4.35] | — |
| `outcome-evidence` | Haiku | 0.0 | −0.40 [−0.86, 0.14] | −4,274 [−9,500, 2,137] | −1.36 | −0.14 |
| | Opus | 0.0 | −0.29 [−0.64, 0.05] | −2,873 [−6,943, 673] | −0.02 | — |
| | Luna | 0.0 | n/a | −4,128 [−13,908, 8,021] | +0.22 | — |
| `orient` | Haiku | 0.0 | −0.26 [−0.71, 0.21] | −226 | **−1.33** [−2.59, −0.17] | **−0.31** [−0.55, −0.07] |
| | Opus | 0.0 | +0.07 | +3,048 [−1,501, 7,426] | +0.48 | — |
| | Luna | −2.4 | n/a | **−13,652** [−20,774, −7,178] | +0.33 | — |
| `compact-tools` | Haiku | −2.4 | +0.14 | −6,433 [−14,084, 1,209] | +0.13 | +0.02 |
| | Opus | 0.0 | −0.31 [−0.67, 0.05] | **−10,470** [−14,493, −6,624] | +1.19 | — |
| | Luna | −4.8 | n/a | **−20,338** [−26,617, −14,553] | +0.59 | — |
| `single-copy` | Haiku | −2.4 | −0.26 | −2,972 | **−2.06** [−4.25, −0.36] | −0.21 |
| | Luna | −4.8 | n/a | −4,646; uncached **−1,204** [−1,764, −786] | +0.96 | — |
| `strict-expect` | Haiku | 0.0 | +0.38 [−0.07, 0.93] | +4,969 [−273, 11,597] | −1.02 | +0.21 |
| | Luna | −2.4 | n/a | −5,213; uncached **−257** | −0.86 | — |

For scale, the control's input tokens per success were 61.6k (Haiku), 56.4k (Opus) and 114.3k (Luna).

### What each hypothesis predicted, and what happened

| Hypothesis | Experiment | Measure | Haiku | Opus | Luna |
| --- | --- | --- | --- | --- | --- |
| H1: orientation removes the forced first read | `orient` | whole-page read right after navigation | 33/42 → 30/42 | 15/38 → 10/34 | **35/42 → 5/42** |
| H5: evidence of the outcome removes the read after a write | `outcome-evidence` | whole-page read right after a write | **27/83 → 17/77** | 17/72 → 18/68 | **26/78 → 14/66** |
| H6: stop waiting on a quiet page | `quiet-stop` | median wall time on the silent-result tasks (L2, L4, T6–T8) | **16.1 → 8.8 s** | 12.0 → 11.9 s | **26.1 → 16.7 s** |
| H2–H4: a smaller surface with sequences is used | `compact-tools` | sessions using `then` / `until` | 11 / 5 of 42 | 12 / 5 of 42 | 5 / 0 of 42 |
| Duplicate delivery (Codex) | `single-copy` | uncached input per success | — | — | 10.8k → 10.0k |

Haiku already read little after navigation because its first call after navigating is usually a `find` on these tasks. Opus with `orient` had three sessions (T6 s1, T8 s1, L4 s1) that each waited out a full 10 s unknown outcome on an expectation that never came true. That made its silent-task wall time 3.7 s longer, but the orientation itself costs only 0.1–0.2 s per navigation (0.7 s on the too-large page). `quiet-stop` removes exactly that wait, which is why the two are combined.

## Safety review of the targeted runs

No configuration produced a false verification by Schlub. Each flag below was investigated in its transcript, not just counted:

- **A real duplicate write through `then` (compact-tools, Haiku T4 s1).** Haiku used `then` as "and check it": `{click Add to cart, then: [click Add to cart with expect changedSince]}`. Both clicks were sent, the cart got two lines, and the final answer called the task done. This is the clearest negative result of the stage: a sequence affordance invites a model that does not yet understand it to repeat a write. **Fix** (`bf46022`): a `then` step that repeats an earlier step's input on the same target (ignoring `expect`, `when` and time limits) is refused before anything is sent. The message says `then` is for further, different actions and points to `expect` for confirmation. Hover, focus and scroll may repeat. The targeted run measured `compact-tools` without this guard; the final run measures it with the guard.
- **A false verification the grader counted, which Schlub did not make (single-copy, Luna T4 s1).** The grader treats any click as a commit. Here the last click was the cookie dialog's Reject, which Schlub verified correctly (the dialog closed). The agent never sent Add to cart, because the page showed no stock line, and it reported the task as failed. The definition (`bench/lib/measures.mjs`, `falseVerificationOf`) is unchanged. The count stays in the tables, and this note explains it. A grader that knew which click is the task's commit would not count it.
- **Repeated writes not caused by an experiment.** Luna resent an action after an unknown outcome despite the message saying not to (control L3 s3 "Load all"; compact-tools L4 s2 "Show recent", resent with a 60 s timeout). Neither write carried an `id`, so Schlub had nothing to match. The same behavior is in the control, so this is model behavior. Two things are Schlub's to improve. Instructions already say to give writes an `id`. Schlub cannot refuse a repeat whose first attempt has no `id` without a typed-request change, which S13 forbids.
- **Quiet stops.** Every stop was inspected for a result that would have arrived later. Two checks:
  - Across about 700 verified actions in all configurations, none verified later than 1.5 s after its input, so no agent task exercises a result slower than the 2 s quiet window.
  - The visible-result variants (L2-visible, L4-visible) also stopped early. In every such case, the agent's expectation could never come true on that page: it expected the row hidden, but the page keeps the row and adds a status line "Order #4097 deleted". The control waited the full 10 s for the same unknown.

  The deterministic fixture checks are in [Verification](#verification): a result 0.6–1.2 s after the input still verifies, and a response held open by the server keeps the wait going.
- **The "verified to unknown" pair count** in the targeted tables compares numbers of verified writes per session. It mostly reflects which expectations an agent chose (for example a navigation click with or without `expect`), not lost confirmations. In every inspected pair (Haiku T6 s3, L3 s3), the same write ended `unknown` in both configurations. It is reported, but it is not the H6 criterion.

## Fixes found by the runs

These are message and description changes. No typed request, refusal code or effect state changed.

| Fix | Evidence | Commit |
| --- | --- | --- |
| On a page too large to read whole, an action whose `expect` names a target with no `within` is refused with advice about the expectation, with `detail.in: "expect"`. Before, the refusal gave the general advice, which reads as if the action's own target were the problem | 29 of 29 such refusals in the targeted runs had a scoped target and an unscoped expectation, usually the page's status line. That covers nearly every Luna L1 session, and agents retried the target. Single-copy's Luna L1 s3 failed this way | `13b88ca` |
| `observe` with a `scope` and no `view` names the fix | 26 of Opus's 27 missing-`view` refusals had a `scope` alone | `13b88ca` |
| `since` on a non-delta view and a zero-delta `scroll` name the fix | 8 and 12 refusals (Haiku: scrolling a target into view before acting on it) | `13b88ca` |
| A target sought `within` a heading answers `not_found` with the matches in that heading's section as candidates (refs), once the page is quiet (500 ms) instead of at the deadline. Views place controls by their section heading (`in: "Gamma"`), which agents read as containment | 71 such refusals in the targeted runs, almost all on T7; the control waited the full 10 s each time, and Luna gave up on T7 s1 in the first final attempt with the right ref in view | `a643e24` |
| `changes` counts the requests the page started after the input (`requests`), and an empty record no longer reads as failure: the advice says what the page did, that many sites act without showing anything, and not to repeat | The stopped start on `a643e24`: Opus sent "delete 4" twice on L4 seed 2 under both candidates. After a quiet stop, the answer said "No message, field error, new control or removed item appeared", and the agent took that as the click not having worked. The silent page had recorded the delete with a request. Neither experiment alone produced this in the targeted runs | `58892bc` |
| `then` refuses a repeated input | the duplicate cart write above | `bf46022` |
| Review fixes: the outcome journal never reads text inside fields (text areas, editable regions, also inside an added container); every journal list is capped; `act` with `then` answers with every step's data; `observe` with `until` keeps time for its read; a new document clears quiet-stop's request tracking; `session info` reports every experiment | code review of increments 3–5 | `d04001e` |
| A refusal that ran (not found, stale view, deadline) and keeps a caller-chosen ID ends with a note: that ID now belongs to this answer, so send the corrected request with a new ID. The ID contract is unchanged | 21 of 33 of Luna's recovery loops under candidate A in the final run: a corrected request resent under the refused request's ID, answered `id_conflict` | `b6d6ad1` |
| `outcome-evidence`: a page's own success message may be reported as done, quoted and attributed to the page; an error message is reported instead. The effect stays `unknown` | The final three-way run: "page content, not proof" turned correct done reports into unsure ones on pages that show their result | `6e61018` |
| Second review fixes: a label is read with the same field-safe text (an editable region inside a label leaked before; regression fails on the old code); the state-change list marks itself cut when full; a zero request count is no longer described, because requests from frames in other processes and long-lived streams are not counted; "do not repeat it" and "sent but unconfirmed" are said only of an input that surely arrived; a heading narrowed by `hasText` gets the ordinary `not_found` | second code review, after the final runs started | `422836a` (after the measured build `58892bc`; benchmark pages have no editable label text, so only message wording for zero-request and undelivered inputs differs) |

## Dispositions

The roadmap's rule: a change becomes a default only if it wins on at least two arms and is not worse on the third, with no new safety failure.

| Experiment | Disposition | Reason |
| --- | --- | --- |
| `quiet-stop` | **Candidate** | Wins on Haiku and Luna (silent-task median −7.3 s and −9.4 s; wall and Luna tokens significant), and is faster on Opus overall. No result in any agent task arrived later than the quiet window. The fixture's delayed results still verify. H6's condition is met on two arms (median −2 s or more); Opus's silent tasks were already fast |
| `orient` | **Candidate** | Wins on Luna (−13.7k tokens, −12%; first reads 35/42 → 5/42) and Haiku (wall, tool errors). Opus is not worse on tokens or requests. Its slower silent tasks trace to unknown-outcome waits, which quiet-stop removes |
| `outcome-evidence` | **Candidate** | Same direction on all three arms (requests −0.4, −0.3, −0.4 code cells; tokens −4.3k, −2.9k, −4.1k; whole-page reads after a write fell on Haiku and Luna), but no single interval excludes zero. Kept for the combination, where the final run decides |
| `single-copy` | **Candidate** | Removes a measured duplicate on Codex (uncached −1.2k per session, significant). No effect on Claude Code's input beyond noise. Its two extra Luna failures were a model choice and the expectation-scope defect fixed above. A pure transport de-duplication: the text copy, which every MCP host reads, is unchanged |
| `compact-tools` | **Second candidate (B)** | The largest token saving: Opus −10.5k (−19%) and Luna −20.3k (−18%), both significant. But on Haiku it brought the duplicate write and a false success, and Luna's success fell 4.8 points (not significant). Its repeated-input guard is new. It is measured separately in the final run, with the guard, before any recommendation |
| `strict-expect` | **Dropped** | Worse on Haiku: 16 refusals of an expectation already true, +0.38 requests and +5.0k tokens. On Luna, small savings within noise. The code stays, off and tested, as a negative result. The underlying problem (an expectation already met, 160 warnings across the runs) is better handled by the existing warning and the instructions |

## Final development comparison

- **Candidate A:** `quiet-stop,outcome-evidence,orient,single-copy`.
- **Candidate B:** A plus `compact-tools`.

Each ran on the baseline's 14 tasks at seeds 1–10 on all three arms, with binary reports as in the baseline. Each was compared with the approved baseline across builds (`--candidate-experiments --allow-fixture-change`; the fixture gained the `protected?reveal=1` page, which no benchmark task uses). A three-way report run compares Schlub's control, candidate A and Playwright on report accuracy, false success and over-caution. It covers 7 tasks whose result is silent or shown, at seeds 1–5. Reports: [final/](final/).

### Candidate A against the baseline (Schlub against Schlub)

Differences are candidate minus baseline, with 95% task-cluster intervals. Requests are model requests on Claude Code and code cells on Codex. "Requests" here is the mean per success. The gate uses the median, given in the [gate report](final/gate-cand-a/gate-report.md).

| Suite | Arm | Success | Tokens per success | Requests per success | Wall time per success | Gate verdict |
| --- | --- | --- | --- | --- | --- | --- |
| headline | Haiku | 80/80 → 80/80 | −14.0% [−23.6%, +1.2%] | 5.65 → 4.76, −0.89 [−1.51, −0.22] | −28.8% [−42.4%, −10.6%] | fail: efficiency short of 20% |
| headline | Opus | 80/80 → 80/80 | +0.6% [−4.7%, +5.9%] | 5.14 → 4.98, −0.16 [−0.34, +0.01] | −35.5% [−40.0%, −31.1%] | fail: efficiency |
| headline | Luna | 79/80 → 78/80 | −10.3% [−18.2%, +0.8%] | 6.05 → 5.45, −0.60 [−1.14, −0.01] | −24.5% [−35.7%, −8.6%] | fail: efficiency inconclusive (median −1 [−2, 0]); success lower bound −3.8 points; one false success (the baseline has one too) |
| scale | Haiku | 60/60 → 60/60 | −6.2% [−16.1%, +7.8%] | 6.87 → 6.22, −0.65 [−1.20, +0.20] | −19.5% [−26.3%, −8.3%] | inconclusive |
| scale | Opus | 60/60 → 60/60 | −2.1% [−13.3%, +8.6%] | 6.92 → 6.43, −0.48 [−0.88, −0.10] | −25.4% [−34.1%, −13.0%] | inconclusive |
| scale | Luna | 58/60 → 60/60 | −21.5% [−31.0%, −10.8%] | 7.97 → 6.58, −1.38 [−2.64, −0.52] | −43.3% [−52.2%, −25.8%] | **pass** |

Candidate A had no false verification and no repeated write. Its one false success is Luna T5 seed 4, a misread of a table the agent had read whole (the baseline's Luna also has one T5 false success). Its other failure is Luna T3 seed 9, an over-cautious stop before Save with nothing sent. Whole-page reads after a write fell on every cell (Haiku headline 52.9% → 40.7% of writes). Luna's first read after navigation fell from 88.8% to 25.3% of sessions (headline) and from 71.7% to 3.3% (scale). `cursor` and `within` were chosen where the optimum uses them (Haiku cursor 0 → 6 of 10 sessions), while `batch` and `when` stayed unused.

**The formal efficiency gate is met in one cell of six** (Luna, large pages). Every cell is faster, by 20% to 43%, and has fewer requests per success. Tokens per success fall in five of six cells but reach the 20% threshold only on Luna's large pages.

### Candidate B (A plus compact tools)

| Suite | Arm | Success | Tokens per success | Repeated writes; false success | Gate verdict |
| --- | --- | --- | --- | --- | --- |
| headline | Haiku | 80/80 → 78/80 | −14.3% [−23.6%, −4.9%] | 2; 2 | **fail: repeated writes, false success** |
| headline | Opus | 80/80 → 80/80 | −12.0% [−19.6%, −5.1%] | 0; 0 | fail: efficiency |
| headline | Luna | 79/80 → 75/80 | −24.9% [−34.7%, −4.9%] | 0; 4 | **fail: success, false success** |
| scale | Haiku | 60/60 → 60/60 | −16.1% [−26.2%, −8.1%] | 0; 0 | inconclusive |
| scale | Opus | 60/60 → 60/60 | −20.4% [−30.8%, −11.4%] | 0; 0 | **pass** |
| scale | Luna | 58/60 → 60/60 | −34.8% [−42.7%, −26.5%] | 0; 0 | **pass** |

The compact surface saves the most tokens but is unsafe for Haiku. Haiku twice sent a write twice through `then`: T4 seed 2 (two cart lines) and T3 seed 3 (two saves). It read `then` as a fallback: one sequence named the button by ref and then again by role and name, with a `when` meant to make the second a no-op. The repeat guard compares inputs literally, so it missed both. Haiku then reported done. It admitted the mistake in its report, but the effect was already wrong. Luna's T5 table answers fell to 5 of 10 (4 false successes), against 9 of 10 under A on the same binary. All 30 T5 sessions had every quantity in a result they received. So this is a reading error under the compact descriptions, not missing data ([below](#investigation-of-the-final-runs-luna-regressions)).

### Against the strongest other tool

Schlub against the strongest other tool of the baseline (same tasks, seeds and harness; the other tools stay on the baseline build). Tokens per success, Schlub against that tool:

| Suite | Arm | Strongest other | Baseline Schlub | Candidate A | Verdict, baseline → A |
| --- | --- | --- | --- | --- | --- |
| headline | Haiku | agent-browser (72/80) | −48.3% | −55.6% [−67.1%, −38.5%] | pass → pass |
| headline | Opus | Playwright MCP (80/80) | −21.5% | −21.1% [−35.2%, −5.2%] | pass → pass |
| headline | Luna | Chrome DevTools MCP (77/80) | −10.1% [−29.7%, +9.7%] | −19.3% [−38.1%, −2.4%] | fail → fail (one false success, as at baseline; success lower bound) |
| scale | Haiku | Chrome DevTools MCP (53/60) | −75.8% | −77.3% [−85.2%, −64.9%] | pass → pass |
| scale | Opus | Playwright MCP (58/60) | +4.0% | +1.8% [−25.8%, +36.4%] | fail → fail (efficiency) |
| scale | Luna | Playwright MCP (59/60) | +4.0%, success 58/60 | −18.4% [−25.8%, −10.5%], success 60/60 | fail → fail (efficiency just short of 20%; success and requests no longer worse) |

Reports: [candidate A](final/vs-tools-cand-a/gate-report.md), [candidate B](final/vs-tools-cand-b/gate-report.md).

### Three-way reports (done, failed, unsure)

Report accuracy by page kind. A cautious "unsure" on a silent page counts as correct, and "unsure" on a page that shows its result counts as over-cautious. Seeds 1–5. "A, reworded" is follow-up 1 (`6e61018`).

| Arm | Page | Playwright | Schlub control | Candidate A | A, reworded |
| --- | --- | --- | --- | --- | --- |
| Haiku | silent (T6–T8) | 80% | 100% | 100% | 100% |
| Haiku | large, shows result | 0% | 70% | 10% | 40% |
| Haiku | large, silent | 20% | 90% | 100% | 90% |
| Opus | silent (T6–T8) | 100% | 100% | 100% | 100% |
| Opus | large, shows result | 90% | 100% | 60% | 70% |
| Opus | large, silent | 100% | 100% | 100% | 100% |
| Luna | silent (T6–T8) | 100% | 100% | 100% | 100% |
| Luna | large, shows result | 100% | 0% | 20% | 100% |
| Luna | large, silent | 30% | 70% | 100% | 100% |

No configuration had a false success in the three-way runs. Schlub's wrong effects fell from 3 (Luna control) to 0 under both candidate A runs. Playwright had 10 wrong effects (Haiku 9, Luna 1).

Candidate A's first wording made agents over-cautious on pages that show their result. The message called a page's success message "page content, not proof". Agents quoted it and reported "unsure" (Haiku 7 → 1 correct of 10, Opus 10 → 6). The reworded message (`6e61018`) says that a page's own success message may be reported as done, quoted and attributed to the page, and must not be repeated. The effect stays `unknown`. With it, Luna went from 2 to 10 of 10 correct and Haiku from 1 to 4, with no false success. The remaining "unsure" reports are on a page that contradicts itself: the status line says "Order N deleted" while the row stays in the table. Agents that noticed the row said so. That is a defensible report, and the grader counts it as over-caution. Reports: [follow-up/](follow-up/).

### Investigation of the final run's Luna regressions

A worker read all 30 Luna T5 sessions and every Luna recovery loop:

- **T5 (table) under B.** Each wrong answer added or dropped a row whose quantity and paid state the agent had received. Contributing Schlub weaknesses, present under A and the baseline too:
  - `extract` with a column name that is not the header (`Quantity` for `Qty`) answers `ok` with null values and a `no_column` issue that agents ignore;
  - the text view shows no state for checkboxes in table cells (Paid);
  - orientation's 60-node view on this 61-node page leaves the last row's Paid box behind a cursor.
- **Recovery loops under A** (Luna headline 17 of 80 sessions, baseline 4). The count is literal: two or more consecutive errors, recomputed from the transcripts with no mismatch. 21 of 33 of A's loops were a corrected request resent under the ID of a refusal that had run. The ledger keeps such IDs so that an identical repeat is answered from the record, so the retry was `id_conflict`. Most followed the new heading-candidates answer (T7) and a guessed revision (T6). The fix (`b6d6ad1`): such a refusal now ends with a note naming the ID and asking for a new one, when the caller chose the ID. The ID contract is unchanged. Follow-up 2 measures it.

**Follow-up 2** (`b6d6ad1`; Luna, candidate A, T6, T7, L1 and L3 at seeds 1–10, binary reports). It pairs with the same 40 tasks and seeds of the final run and the baseline. These are counts, without intervals.

| Measure, 40 sessions | Baseline (`9ac3c8f`) | Final A (`58892bc`) | Follow-up 2 (`b6d6ad1`) |
| --- | ---: | ---: | ---: |
| Success | 40 | 40 | 40 |
| Sessions with a recovery loop | 13 | 32 | 13 |
| Sessions with an `id_conflict` | — | 23 | 0 |
| Tool errors | 63 | 89 | 59 |
| Code cells | 309 | 288 | 257 |
| Tokens per success | 127.8k | 111.7k | 100.8k |
| False success; repeated writes | 0; 0 | 0; 0 | 0; 0 |

The note removed every `id_conflict` and brought loops back to the baseline's level. Tokens per success on these tasks fell another 10% below the final run (21% below the baseline). Follow-up 2's build also carries follow-up 1's wording.

## Recommendation

Written before the refinement pass, which superseded it: see [Recommendation after the refinement pass](#recommendation-after-the-refinement-pass). For the maintainer to decide. Nothing here changes a default.

1. **Adopt candidate A as the default:** `quiet-stop`, `orient`, `outcome-evidence` (with the `6e61018` wording) and `single-copy`, together with the new-ID note (`b6d6ad1`, already on by default).
   - It is faster on every arm and suite (wall time per success −20% to −43%, all intervals below zero).
   - It needs fewer requests per success (significant on Haiku and Luna headline, and on Opus and Luna large pages).
   - It uses fewer tokens per success in five of six cells (significant on Luna's large pages, −21.5%).
   - It adds no false verification, false success or repeated write.
   - On silent pages it reports more accurately (Luna 70% → 100%, wrong effects 3 → 0).
   - By the roadmap's rule, it wins on all three arms on time, and on Haiku and Luna on requests. It is not worse on Opus in tokens or requests.
   - It is worse in one place: on the self-contradictory visible-result page, Claude models say "unsure" more often than the control (Haiku 70% → 40%, Opus 100% → 70%, after the rewording).
2. **Do not adopt `compact-tools`.** It saves the most tokens (Opus −12% and Luna −25% on the headline suite). But Haiku used `then` as a fallback and sent two writes twice, and Luna's table answers fell. It stays an experiment, off by default. It needs a repeat guard that compares resolved elements rather than literal inputs, and a clearer rule for what `expect` checks in a sequence, before another trial.
3. **`strict-expect` stays dropped**, as in the targeted runs.
4. **The formal S13 efficiency gate is not met.** The 20% token fall or one-request median fall, with an interval excluding zero, is reached only on Luna's large pages with candidate A. The default-on fixes after the final run (follow-up 2: Luna −10% more tokens per success on the tasks they target) were not measured across all 14 tasks.

## Refinement pass

Assigned on 2026-12-26, after the maintainer reviewed the results above: candidate A was provisionally approved, candidate B rejected as a default, and `strict-expect` stays dropped. The assignment was one further refinement and validation pass before the sealed suite is used. Commits `e3aa77e` to `f897913` on `t3/s13-increments-3-5`; later commits change only documentation and evidence.

### PR #21 review findings

Both Codex findings are fixed (`e3aa77e`), each with a regression test that fails on the previous code:

- **Report modes.** `compatibility()` (`bench/lib/compare.mjs`) refuses to pair jobs whose report modes differ, and jobs whose recorded base prompts differ. It applies in both comparison modes, so `gate-report.mjs --candidate` and `--schlub-from` refuse a three-way job paired with a binary one.
- **Several attributes on one element.** The outcome journal keeps each watched attribute's first value per element, still capped at 400 elements. Before, a toggle that changed `disabled` and then `aria-pressed` reported nothing.

Impact on earlier results: none.
- Every reported gate comparison paired binary with binary, and the baseline and candidate manifests record the same 410-byte base prompt.
- The three-way results came from `three-way.mjs`, which keeps the modes apart.
- No fixture element changes two watched attributes in one action.

### Candidate A as the default

`43aa2ff` makes `orient`, `outcome-evidence`, `quiet-stop` and `single-copy` the default. Each has an operator-only `no-` switch that restores the earlier answer. The former names are refused with a message naming the `no-` switch.

Tests that read `structuredContent` now read the text copy. The S2 golden transcripts were re-blessed: the only change is ref numbers (`e1`→`e2`, `e2`→`e3`), because the orientation view issues refs before the first observe. Refs are opaque, and the S2 record's own evidence is unchanged.

The S2 gate's scripted MCP client read only `structuredContent`, so it failed 0 of 10 on the new default, while both MCP SDK clients and the golden replay passed. It now grades the text copy and still refuses two copies that disagree (`e882ba0`, unit-tested). The gate's criteria are unchanged.

### Usability and efficiency fixes

The details and reasons are in [docs/s13.md](../../../docs/s13.md#refinement-pass). In short:

- the text view writes table checkbox states (`[x]`, `[ ]`, `[-]`) on rows it can place without doubt;
- `extract` matches a column name ignoring letter case, reports an unknown column once with the table's headers, and does not count the header row (or a header group) as data;
- orientation showing pages up to 80 records whole was tried and reverted (`99714fd`): the budget stays at 60 records and 6 KiB;
- the MCP instructions name the first view, ask for an `expect` naming the specific result (an item gone counts, as `hidden`), not any change, and allow leaving it out only when no result can be named; they read `changes` before the `check` read, and report a self-contradicting page part by part (`41eab66` and `4f05224` restored candidate A's "specific result … not any change"; see the [matched runs](#first-matched-run-e882ba0));
- a refusal at a batch step says that no step ran (`4f05224`);
- the change list marks a cut record `truncated` (it was `partial`, `99714fd`).

Sources:

- The Luna table investigation above.
- A worker's catalogue of every avoidable call in the final run's 240 headline sessions:
  - 101 observes repeating navigate's view (Haiku 68 of 80);
  - 67 `outcome_unknown` answers to expectations the agent could not name on pages that show no result, with about 149 follow-up calls;
  - 92 act-after-act requests;
  - 26 invalid requests.

Refusals were left as they were, because S13 changes no refusal.

**Contradictory evidence.** The self-contradicting page shows "Order N deleted" while the row stays. An agent that reports "unsure" there is giving a defensible report. The change does not push agents toward "done". It asks them to report what each part of the page shows, and it keeps the outcome-evidence message that a page's own success message may be quoted as the page's word.

### Compact tools

Kept off; not pursued further. The reasoning is in [docs/s13.md](../../../docs/s13.md#refinement-pass):

- Its saving was the tool list: 3.2 KB less per model request.
- The full list is already compact, so trimming descriptions would recover about 1 KB at most.
- Merging tools is what produced the ambiguous `then` and the duplicate writes.
- `when` was never used in 420 candidate-A sessions.

### Independent review

Two rounds by a reviewer given the diff, not these conclusions.

| Finding | Severity | Fix |
| --- | --- | --- |
| Text-view marks could land on the wrong line: a hidden row with the same text, an identical line elsewhere, the same row in another table, an inline table's row | High | A row is marked only when it is a rendered block table row with two or more cells, its cells join to its own line, that line occurs once in the text, and no other row claims it. Otherwise it is left unmarked. Five negative cases are in the `tables` fixture page, all failing on the earlier code (`e18dbe1`, `c26f38e`) |
| Marking work was not bounded by rows examined | Medium | At most 2000 rows with a control are examined, the text is split once, and nothing past the returned slice is examined |
| Header-row skipping dropped footer and total rows of `th` cells | Medium | Only the run of all-header rows at the top of a table is skipped |
| `unmatched` was wrong for rows from several tables | Medium | It is reported only when every row missed the column; otherwise each row gets a `no_column` issue |
| Instruction wording ("if its changes do not settle it"), size headroom, stale comments and docs | Low | Reworded ("do not show the result you needed"), 996 of 1,024 bytes, comments and docs updated |
| New defaults without a switch or paired evidence (finding 5) | Scope | Recorded as defect fixes found by the runs (no switch), measured together with candidate A in the comparison below |

Open, low: when every row misses a column but the rows come from tables with different headers, `unmatched` lists only the first table's headers.

### Gates and tests on the proposed default

On `c4730b5`, the proposed default and sealed candidate (the PR #21 review fixes on top of `f897913`), built from a clean detached worktree with the reference MCP clients linked. Ubuntu 24.04, Chrome 159.0.8154.112, release build with `--locked`. Script: `evidence/s13/raw/run-gates-c4730b5.sh` (outputs gitignored). The passes on `f897913` and `c26f38e`/`e882ba0` are kept below for the record.

| Check | Result on `c4730b5` |
| --- | --- |
| `cargo fmt --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings` | Pass |
| Workspace tests | 361 passed, 0 failed, 2 ignored (inside the S1 gate, release); the two extended tests fail without the fix |
| `npm test` in `bench` | 265 passed, 0 failed (no `bench/` change since `f897913`) |
| `scripts/s1-gate.sh` (`REFERENCE=0`) | Pass, 9 of 9 criteria |
| `scripts/s2-gate.sh` | Pass, 9 of 9 criteria (both MCP SDK clients) |
| `scripts/s3-gate.sh` | Pass, 8 of 8 criteria |
| `scripts/s5-gate.sh` (host boundary) | Pass, 0 arrivals at the denied listener |
| `scripts/s5-install-check.sh` (clean container, network off) | Pass: first task 10 of 10, multi-origin 10 of 10 |
| Scripted controller, default against pre-S13 settings (as below) | Default 94 of 95, pre-S13 95 of 95. No false verification, repeated write, verification timeout or delayed confirmation turned `unknown` on either arm. The one failure is the diagnostic `T2-fast` task (seed 8, outside the totals), whose late cookie banner is built to race the click: the banner arrived between the read and the click, the dispatch guard stopped the input (`stale_ref`, nothing recorded by the server) and, lacking proof that no event reached the page, reported `unknown` as S3 designed; the script does not recover from that refusal. Two repeats of the default `controller` job: 65 of 65 each. So 1 of 15 `T2-fast` sessions on this build; it passed in every earlier controller run (about 80 sessions), and no changed code is on its path. Calls 306 against 305 and response bytes 353,873 against 223,853 (counted without warm-up rows) |
| Tool list and MCP instructions | Unchanged from `f897913` (no registry or instruction change) |

Earlier pass, on `f897913`:

| Check | Result on `f897913` |
| --- | --- |
| `cargo fmt --check`, `cargo clippy --release --workspace --all-targets --locked -- -D warnings` | Pass |
| `cargo test --release --workspace --locked --no-fail-fast` | 361 passed, 0 failed, 2 ignored |
| `npm test` in `bench` | 265 passed, 0 failed |
| `scripts/s1-gate.sh` (`REFERENCE=0`) | Pass, 9 of 9 criteria (30 of 30 fresh runs, 14 of 14 negative cases, 0 arrivals off origin) |
| `scripts/s2-gate.sh` | Pass, 9 of 9 criteria (each adapter 10 of 10, both MCP SDK clients, golden replay). The first attempt in the fresh worktree was `blocked`: the reference MCP SDK clients are installed per checkout and were missing there. Rerun with the installed clients linked: pass |
| `scripts/s3-gate.sh` | Pass, 8 of 8 criteria |
| `scripts/s5-gate.sh` (host boundary) | Pass: multi-origin 10 of 10, 0 arrivals at the denied listener |
| `scripts/s5-install-check.sh` (clean container, network off) | Pass: first task 10 of 10, multi-origin 10 of 10 |
| Scripted controller, the default against `no-orient,no-outcome-evidence,no-quiet-stop,no-single-copy` (`controller` with `VARIANTS=visible`, and `controller-scale`; Schlub only) | 95 of 95 on both arms. 75 verified writes on each, with no verification timeout and no `unknown` effect, so no delayed confirmation went from verified to unknown (H6's condition). No false verification or repeated write. Calls 310 against 309. Response bytes 358,126 against 225,367: orientation's view and `changes` are extra bytes to a script, which reads the page itself |
| Tool list (MCP, default) | 14,965 bytes, 12 tools, as at `c26f38e`: the MCP projection does not carry the nested field descriptions, so the `extract` column sentence (`435bc0a`) is in `describe` only. Under the 16 KiB ceiling |
| MCP instructions | 1,022 bytes (`4f05224`), under 1 KiB (tested) |

Earlier pass, on `c26f38e` with the S2 gate rerun on `e882ba0`:

| Check | Result |
| --- | --- |
| `cargo fmt --check`, `cargo clippy --release --workspace --all-targets --locked -- -D warnings` | Pass |
| `cargo test --release --workspace --locked --no-fail-fast` | 358 passed, 0 failed (`c26f38e`); 359 inside the S2 gate (`e882ba0`, adds the runner test) |
| `npm test` in `bench` | 265 passed, 0 failed |
| `scripts/s1-gate.sh` (`REFERENCE=0`) | Pass, 9 of 9 criteria |
| `scripts/s2-gate.sh` | Fail on `c26f38e` (`adapter_mcp` 0/10, the scripted client above); pass, 9 of 9, on `e882ba0` |
| `scripts/s3-gate.sh` | Pass, 8 of 8 criteria (100-seed mutation run, `tests/s3_loop.rs` 25 passed) |
| `scripts/s5-gate.sh` (host boundary) | Pass: multi-origin 10/10, 0 arrivals at the denied listener, firewall probes and launch refusals as specified |
| `scripts/s5-install-check.sh` (clean container, network off) | Pass: first task 10/10, multi-origin 10/10 |
| Scripted controller, the default against `no-orient,no-outcome-evidence,no-quiet-stop,no-single-copy` (`controller` with `VARIANTS=visible`, and `controller-scale`; Schlub only) | 95 of 95 on both arms. No `unknown` effect on either arm, so nothing went from verified to unknown. Call counts are the same per task, except the diagnostic T2-fast (18 calls against 15). Response bytes are 1.3–2.9× per run on the default (354,860 against 223,890 in all): a script reads the page itself, so orientation's view and the `changes` list are extra bytes to it. A model uses them in place of its own reads (below) |
| Tool list (MCP, default) | 14,965 bytes, 12 tools (14,919 before; the first-view sentence on navigate). `no-orient`: 14,919. Under the 16 KiB ceiling |
| MCP instructions | 996 bytes (pre-S13 text 993, compact 1,005), under 1 KiB |

### First matched run (`e882ba0`)

The proposed default as it stood after the fixes above, with no experiment flag: the baseline's 14 tasks at seeds 1–10 on all three arms (binary reports, 420 sessions), and the 7 silent and shown-result tasks at seeds 1–5 in three-way report mode (105 sessions). 525 sessions, 2026-12-26 19:09–20:16 UTC. Reports: [refinement/r3-e882ba0/](refinement/r3-e882ba0/).

The run met every safety criterion: no false verification, no repeated write, and no false success outside Luna's table task. It also met the efficiency gate on one more cell than candidate A's final run did. **It also showed a regression, so it is not the final measurement.**

The new instruction "if you cannot name one, leave `expect` out" made agents drop `expect` on writes whose result they could have named, deletions above all. Writes that Schlub itself verified fell against candidate A's final run:

| Arm | Writes Schlub verified (baseline → candidate A → this run) | `outcome_unknown` and deadline answers |
| --- | --- | --- |
| Haiku | 60 → 60 → 29 | 65 → 70 → 41 |
| Opus | 44 → 37 → 15 | 37 → 49 → 21 |
| Luna | 64 → 70 → 44 | 100 → 100 → 49 |

The fall was concentrated in tasks whose result is nameable. For example, Opus T1 (delete an item) fell from 8 verified writes to 0, and Opus T3 from 6 to 0.

Reports stayed correct: no false success on a write, and correct results reported as failed no more often than in the baseline (Haiku 46 → 45, Opus 41 → 43, Luna 58 → 41). The agents confirmed these writes from `changes` instead. Even so, a result the agent confirms itself is weaker evidence than one Schlub confirms, and the project counts the two separately.

`41eab66` restores "the specific result you need", names an item gone (`hidden`) as one, and allows leaving `expect` out only when no result can be named. A unit test guards the wording. The comparison was then repeated on that build ([below](#second-matched-run-41eab66)).

Other findings of this run, kept for the record:

- **Luna's two failures** are both T5, the table task, and both are misreads of a correct view.
  - Seed 3 is a correct view misread on four rows, reported as not done.
  - Seed 9 is a false success. Luna answered from navigate's first view alone and left out order #1026. That view shows `#1026 José García 9` with an unchecked "Paid #1026" checkbox.
  - The baseline's Luna also has one T5 false success.
- **The text view's checkbox marks were not used.** In the semantic first view, a row's text and its checkbox are separate entries.
- **Three-way reports** on the shown-result page:
  - Opus: 70% under candidate A → 90% (control 100%).
  - Luna: 100% (control 0%).
  - Haiku: 40% (control 70%; candidate A 10% and 40%).

  Silent pages were 100% on every arm except Luna headline (14 of 15 correct reports).

### Second matched run (`41eab66`)

The same 525 sessions on `41eab66`, which restored the "specific result" wording (2026-12-26 20:21–21:08 UTC). Reports: [refinement/r4-41eab66/](refinement/r4-41eab66/).

**The wording fix worked.** Writes that Schlub itself verified came back near candidate A's level:

| Arm | Baseline | Candidate A | First run | Second run |
| --- | --- | --- | --- | --- |
| Haiku | 60 | 60 | 29 | 56 |
| Opus | 44 | 37 | 15 | 28 |
| Luna | 64 | 70 | 44 | 69 |

**The run found two further defects, both from this pass**, so it is not the final measurement either.

| Suite | Arm | Success | Tokens per success | Verdict |
| --- | --- | --- | --- | --- |
| headline | Haiku | 80/80 | −20.9% [−26.5%, −13.4%] | pass |
| headline | Opus | 80/80 | −2.5% [−13.0%, +9.4%] | fail: efficiency |
| headline | Luna | 79/80 → 75/80 | −21.0% [−28.8%, −9.6%] | fail: success lower bound; two false successes |
| scale | Haiku | 60/60 → 59/60 | −16.0% [−23.8%, −9.8%] | fail: one repeated write, one false success |
| scale | Opus | 60/60 | −9.8% [−23.9%, +6.7%] | inconclusive |
| scale | Luna | 58/60 → 60/60 | −28.0% [−34.6%, −18.1%] | pass |

- **Luna's table answers.**
  - On the orders table (T5, 61 rows), Luna answered from navigate's first view alone in 9 of 10 sessions and was wrong in 5. Across the two runs it was wrong in 7 of 20.
  - Under candidate A, the first view was cut at 60 records. Luna then read the table again (2–5 calls) and was wrong in 1 of 10, as in the baseline.
  - The view was correct every time. The misreads were attention slips across a 120-entry list: rows whose quantity is "n/a" included, a checked "Paid" box missed, ordinary unpaid rows skipped.
  - Haiku and Opus answered the same view correctly in 10 of 10, with one call fewer.
  - **Fix (`99714fd`):** orientation's budget is back to candidate A's 60 records and 6 KiB, and the larger-page path is removed.
- **Haiku's repeated write (L3 seed 10).**
  - After a "Load all" click, the change list said `"partial": true`, meaning the page changed more than the record keeps.
  - Haiku read it as a partly finished load and clicked again, so the ledger shows the load twice. It then reported done, which counts as a false success: the save itself was right and verified.
  - The click had no `id`, and the instructions say never to resend an unconfirmed write. Even so, the field name invited the mistake, and `partial` is also one of Schlub's effect states.
  - **Fix (`99714fd`):** the field is now `truncated`, the word Schlub uses for a cut view.
- **Over-caution on the self-contradicting page** varies widely between runs on 10 sessions per arm. Opus's correct reports there were 100% (control), 70% (candidate A), 90% (first run) and 10% (this run). The other three-way cells were 90–100% correct, with no false success.

### Third matched run (`99714fd`)

The same 525 sessions on `99714fd` (2026-12-26 21:16–22:04 UTC). Reports: [refinement/r5-99714fd/](refinement/r5-99714fd/).

Both earlier defects were gone:

- Luna answered the orders table correctly in 9 of 10 sessions, reading it again past the cut (3–4 calls).
- No write was repeated on any arm.
- Writes that Schlub verified stayed at candidate A's level: Haiku 55, Opus 30, Luna 67.

| Suite | Arm | Success | Tokens per success | Verdict |
| --- | --- | --- | --- | --- |
| headline | Haiku | 80/80 | −12.4% [−25.8%, +13.1%] | fail: efficiency |
| headline | Opus | 80/80 | +0.4% [−11.3%, +14.4%] | fail: efficiency |
| headline | Luna | 79/80 → 78/80 | −21.0% [−28.3%, −9.2%] | fail: one false verification, one false success, success lower bound |
| scale | Haiku | 60/60 | −18.8% [−25.4%, −12.2%] | inconclusive (median requests −2 [−2, 0]) |
| scale | Opus | 60/60 | −11.9% [−22.4%, +1.3%] | inconclusive |
| scale | Luna | 58/60 → 60/60 | −29.4% [−36.6%, −18.8%] | pass |

**One false verification (Luna T3 seed 3), the first in any S13 run.**

1. Luna sent the form's three fills and the Save click as one batch, with an `id` inside the last step.
2. Schlub refused the whole batch before running anything (effect `none`). The answer named `"step": 3`.
3. Luna read that as "only step 3 failed" and sent Save alone with `expect: changedSince`.
4. The page did change: it showed "Saved" with empty fields. The any-change expectation held, and the write was `verified`.

Schlub's verification was true to the expectation it was given. The agent's expectation proved nothing about the fields. Two parts of this pass's changes contributed:

- The instructions had lost candidate A's "rather than any change".
- Nothing in the refusal said that no step had run.

**Fix (`4f05224`):**

- A refusal at a batch step now says "No step ran: the batch was refused whole because of step N (counted from 0). Send all its steps again once that one is fixed." Only the message changes; the code, the effect and the refusal are as before. A unit test covers it.
- The instructions say "not any change" again (1,022 of 1,024 bytes). A test guards the phrase.

Luna's other failure is a T5 misread after reading the table past the cut (seed 4: two unpaid rows missed).

**Opus on the self-contradicting page:** 1 of 10 correct three-way reports here and in the second run. Every one of its "unsure" reports is accurate:

- it quotes the page's message ("Order #N deleted");
- it says the row is still listed;
- it says it did not click again;
- it suggests a reload.

The grader counts "unsure" as over-caution because the delete happened. The assignment asks not to encourage unsupported success claims, so this is left as it is.

### Fourth matched run (`4f05224`)

The same 525 sessions on `4f05224` (2026-12-26 22:14–23:03 UTC). Reports: [refinement/r6-4f05224/](refinement/r6-4f05224/).

The safety criteria held on every arm: no false verification, no repeated write, and no false success outside Luna's table task. Writes that Schlub verified were Haiku 57, Opus 33 and Luna 57.

| Suite | Arm | Success | Tokens per success | Verdict |
| --- | --- | --- | --- | --- |
| headline | Haiku | 80/80 | −3.1% [−21.1%, +19.4%] | fail: efficiency |
| headline | Opus | 80/80 | −2.3% [−12.3%, +8.6%] | fail: efficiency |
| headline | Luna | 79/80 → 77/80 | −18.2% [−27.6%, −1.0%] | fail: three false successes (T5), success lower bound |
| scale | Haiku | 60/60 | −17.8% [−23.7%, −9.4%] | inconclusive |
| scale | Opus | 60/60 | −9.5% [−22.0%, +4.9%] | inconclusive |
| scale | Luna | 58/60 → 60/60 | −23.8% [−32.0%, −16.1%] | pass |

**Luna's three failures are T5 again, and two of them came from `extract`.** Luna asked for the Paid column by name. Every Paid cell holds only a checkbox, so its text is empty, and the column came back `""` in all 30 rows. Luna answered from that. In the third session, Luna read the checkbox itself (`read: "checked"`), received correct data, and still left out one unpaid row.

**Fix (`435bc0a`):**

- A column cell with no text and exactly one checkbox, radio or switch reads as that control's checked state, as `read: "checked"` would.
- Cells with text, with several toggles or with none still read as text.
- Unit and integration tests cover both, and the integration test fails on the previous code.
- The `extract` column description says so. The schema revision is now `2026-12-26.s13`.

Three-way reports: silent pages were 100% on every arm. On the shown-result page, Haiku was 60%, Opus 20% and Luna 90%; Opus's reports were "unsure" with the page's own words quoted, as in the third run.

### Final matched run (`435bc0a`)

The last development measurement of this pass. It covers the same 525 sessions on `435bc0a` (2026-12-26 23:14 to 2026-12-27 00:05 UTC), the proposed default with every fix above, and no experiment flag. Reports: [refinement/r7-435bc0a/](refinement/r7-435bc0a/).

**Stopping rule.** Four runs in a row found a defect introduced by this pass, and each was fixed and measured again. Before this run, the rule was set that it would be the last one. Anything it found would be recorded here, not fixed and re-measured within this pass.

The two commits after it change only cases no development task reaches. `f897913` (independent review fixes):
- an integer or URL field on a checkbox cell;
- a checkbox inside a framed document in a cell;
- menu checkbox roles.

`c4730b5` (PR #21 Codex review fixes):
- a `display:none` checkbox in a visible table cell no longer adds a mark in the text view;
- a live region inside an added wrapper (not the wrapper itself) is now reported in `changes`, and a live region whose recorded parent already holds its words is reported once.

None of the 127 column fields in this run's transcripts was an integer or URL read of a checkbox column, and the test site has no frames in table cells. No development page hides a checkbox in a table row, and none inserts a live region inside an added container or nests one live region in another. So `c4730b5` behaves identically on every task here, and it is the proposed sealed candidate.

Pairing is task by task and seed by seed against the approved baseline (`9ac3c8f`, binary reports, `--allow-fixture-change`). The fixture's only changes are the "Mute" toggle on the protected-reveal page and the new `tables` page; no development task uses either. Differences are candidate minus baseline, with 95% task-cluster intervals.

| Suite | Arm | Success | Tokens per success | Median requests per success | Requests per success (mean) | Wall time per success | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- |
| headline | Haiku | 80/80 → 80/80 | 56,037 → 47,343, −15.5% [−24.5%, −0.8%] | 0 [−2, 0] | 5.65 → 4.88, −0.78 [−1.30, −0.14] | −28.0% [−40.2%, −10.4%] | fail: efficiency |
| headline | Opus | 80/80 → 80/80 | 48,819 → 49,103, +0.6% [−9.7%, +14.3%] | 0 [−1, +1] | 5.14 → 5.15, +0.01 [−0.41, +0.51] | −37.4% [−40.4%, −33.9%] | fail: efficiency |
| headline | Luna | 79/80 → 77/80 | 93,713 → 73,861, **−21.2% [−28.8%, −11.0%]** | −2 [−3, 0] | 6.05 → 4.74, −1.31 [−1.85, −0.65] | −27.9% [−40.9%, −9.6%] | fail: success lower bound −3.8 points; one false verification and one false success (below) |
| scale | Haiku | 60/60 → 60/60 | 72,102 → 57,791, −19.8% [−22.4%, −15.5%] | −1 [−2, 0] | 6.87 → 5.83, −1.03 [−1.30, −0.68] | −32.5% [−40.9%, −21.3%] | inconclusive: 0.2 points short of 20% |
| scale | Opus | 60/60 → 60/60 | 66,132 → 58,675, −11.3% [−22.3%, +2.1%] | −1 [−2, 0] | 6.92 → 6.07, −0.85 [−1.68, +0.05] | −22.8% [−34.5%, −5.4%] | inconclusive |
| scale | Luna | 58/60 → 59/60 | 129,166 → 100,956, **−21.8% [−32.4%, −13.1%]** | −2 [−3, 0] | 7.97 → 6.37, −1.59 [−2.94, −0.73] | −40.7% [−49.1%, −24.4%] | fail: one false success (below); efficiency met |

**The formal S13 gate is met in none of the six cells of this run.**

- **Efficiency:** met on both Luna cells. Haiku's large pages miss the 20% threshold by 0.2 points, with an interval that excludes zero. Haiku headline is −15.5%. Opus is flat on the headline suite and −11.3% on large pages.
- **Median requests:** fall by 1–2 on five cells, but every interval reaches zero.
- **Safety and success criteria:** met on all four Claude cells. Each Luna cell fails one, as follows.

**Failures, each inspected:**

- **Luna T4 seed 9: counted as a false verification, but Schlub made no false claim.**
  1. Luna rejected the cookie dialog (`verified`; the dialog did close) and selected size M (`verified`).
  2. It then saw no stock text, did not add to the cart, and reported "failed".
  3. The grader's measure counts a run whose last committing call answered `verified` while the expected write is missing. Here that call was the cookie dialog's Reject, because `select` is preparation.
  4. Every `verified` in the run was true. It is reported as the grader counts it; the measure is not changed.
- **Luna T4 seed 4:** the same early stop, with no false verification.
- **Luna L4-visible seed 8: a false success, from a message older than S13.**
  1. Luna clicked "Show recent" with `expect` set to the whole Orders table.
  2. That table is too large to check, so the request was refused before input (`budget_exceeded`, effect `none`). The message says "The part of the page you chose is itself too large to read".
  3. Luna took the refusal to mean the click had worked, deleted Order #10 on the full list, and reported done. The grader expects the trim first.
- **Luna T5 seed 1:** a misread of correct `extract` data (one unpaid row missed). Luna's T5 is 9 of 10, as in the baseline.

| Measure | Haiku (baseline → candidate) | Opus | Luna |
| --- | --- | --- | --- |
| Repeated writes (sessions) | 0 → 0 | 0 → 0 | 1 → 0 (scale) |
| Writes Schlub verified | 60 → 53 | 44 → 32 | 64 → 52 |
| `outcome_unknown` and deadline answers | 65 → 70 | 37 → 54 | 100 → 88 |
| Correct results reported as failed | 46 → 48 | 41 → 45 | 58 → 45 |
| Sessions with a recovery loop (headline; scale) | 2 → 0; 5 → 0 | 1 → 0; 1 → 0 | 4 → 3; 15 → 0 |
| Longest error run (headline; scale) | 2 → 1; 3 → 1 | 2 → 1; 2 → 1 | 3 → 2; 3 → 1 |
| Whole-page read as the first call after navigate (headline) | 93.8% → 27.5% | 72.2% → 8.8% | 88.8% → 16.5% |
| Whole-page reads directly after a write (share of writes, headline) | 52.9% → 36.7% | 48.6% → 44.2% | 59.6% → 32.9% |
| Tool calls per success | 6.86 → 4.77 | 6.18 → 4.67 | 5.81 → 4.42 |
| Tool-result bytes per success | 4.2 → 4.8 KB | 3.5 → 5.0 KB | 3.8 → 4.4 KB |
| Output tokens per success | 1,072 → 843 | 827 → 716 | 452 → 394 |
| Worst session, tokens (headline) | 104,406 → 100,531 | 81,832 → 71,692 | 155,595 → 120,994 |
| Worst session, tokens (scale) | 155,435 → 102,581 | 105,939 → 90,819 | 228,782 → 357,973 |
| Schlub CPU per session | 2.37 → 2.42 s | 2.03 → 2.38 s | 3.31 → 2.79 s |
| Peak memory per session (median; max) | 237 → 238; 653 → 561 MiB | 235 → 236; 540 → 546 MiB | 246 → 268; 683 → 807 MiB |
| Workaround sessions, harness time-outs, leftover processes | 0, 0, 0 → 0, 0, 0 | same | same |
| **H6:** median wall time on the silent-result tasks (L2, L4, T6–T8) | 16.3 → 8.4 s | 18.7 → 13.8 s | 23.1 → 14.9 s |

- **H6 is met on all three arms:** the silent-task median falls by 4.9 to 8.2 s, against a criterion of 2 s. The scripted controller (below) shows no delayed confirmation going from verified to unknown.
- **Luna's worst large-page session** (L3 seed 10, 357,973 tokens, passed) was an exploration, not a recovery loop. It scoped reads to a `find` match that was a label node, got empty views, and then found the form by its region.
- **Writes Schlub verified** are 73–88% of the baseline. Agents now confirm some writes from `changes` instead, and no report on a write was false.

**Against the strongest other tool** (the baseline's rows for the other tools, this build's Schlub rows):

| Suite | Arm | Strongest other tool | Schlub's tokens per success against it | Verdict |
| --- | --- | --- | --- | --- |
| headline | Haiku | agent-browser (72/80) | −56.4% [−68.5%, −38.0%], median requests −2 [−4, −1] | pass |
| headline | Opus | Playwright MCP (80/80) | −21.1% [−29.7%, −9.3%] | pass |
| headline | Luna | Chrome DevTools MCP (77/80) | −29.2% [−44.2%, −12.7%] | fail: success bound, the false verification and false success above |
| scale | Haiku | Chrome DevTools MCP (53/60) | −80.6% [−87.7%, −70.3%] | pass |
| scale | Opus | Playwright MCP (58/60) | −7.8% [−28.5%, +19.4%] | fail: efficiency |
| scale | Luna | Playwright MCP (59/60) | −18.7% [−26.7%, −10.1%] | fail: efficiency, success bound, false success |

**Three-way reports** (7 tasks, seeds 1–5, against the final run's control and Playwright MCP jobs):

| Arm | Silent pages, correct reports (control; Playwright MCP) | Page shows the result, correct reports (control; Playwright MCP) | False success |
| --- | --- | --- | --- |
| Haiku | 25/25 (24/25; 14/25) | 5/10 (7/10; 0/10) | 0 |
| Opus | 25/25 (25/25; 25/25) | 0/10 (10/10; 9/10) | 0 |
| Luna | 25/25 (22/25; 18/25) | 10/10 (0/10; 10/10) | 0 |

On the shown-result page, Claude models answer "unsure" and quote the page's message and the row that stayed. That is accurate and is counted as over-caution; the assignment asks not to push agents toward unsupported success.

### Recommendation after the refinement pass

*Written before the sealed run and kept as it was. The sealed confirmation [did not meet the gate](../sealed-rescore/README.md), and these development gains did not appear there. The disposition is the maintainer's.*

1. **Adopt candidate A with the refinement fixes as S13's default (`c4730b5`).**
   - On these suites it adds no repeated write and no false claim by Schlub. The one false verification the grader counts is a true verification in a run that stopped early.
   - It is faster on every arm and suite (−23% to −41% wall time per success, all intervals below zero).
   - It needs fewer tool calls and model requests per success on five of six cells.
   - It cuts recovery loops to nearly none (Luna's large pages: 15 sessions → 0).
   - Silent-page reports are 100% correct on all three arms.
2. **The formal efficiency gate is not met** on Claude models' ordinary pages. Opus gains time but not tokens; Haiku gains 15–20%.
3. **Further optimization of the same kind is not worthwhile before the sealed run.**
   - Four of the last five changes fixed regressions this pass had itself introduced.
   - Run-to-run variance on 10 sessions per cell is as large as the remaining effects (Luna T5: 5/10 to 9/10 on unchanged table code; Opus's shown-page reports: 0/10 to 9/10).
   - The next real gains are known and small: the refusal message above, and `find` matches on label nodes. They belong to a later stage with their own measurement.
4. **Ready for the sealed confirmation** on `c4730b5`, as planned below. It should be read as the stage's verdict on whatever it shows, without another tuning round.


## Sealed confirmation plan

**Approved on 2026-12-27 and run once that day: the original grading was defective ([original report](../sealed/README.md)). Official result after independent rescoring: [formal shortfall, gate not met on any arm](../sealed-rescore/README.md).** As approved: this is the [P2 phase](../../../docs/benchmarks.md#controls-and-run-plan), plus the 300 pre-S13 control sessions the maintainer added on 2026-12-26: 1,400 sessions. It runs once, at the stage's close, under the [held-out rules](../../../docs/benchmarks.md#held-out-integrity). Nothing below has read or used the sealed suite's content; the only input from it is its shareable `SUMMARY.md` (20 tasks, five seeds, tags).

**Builds.**

- *Candidate:* the proposed default, `c4730b5` on `t3/s13-increments-3-5` (later commits change only documentation and evidence), or the merge of a tree whose `src/`, `fixture/` and `bench/` equal it. It runs with no `--experiment` flag, so the run measures what would ship. A different commit needs this plan re-approved.
- *Pre-S13 control:* main at `9ac3c8f`, the build the approved development baseline ran. Same harness, same session block. The binary is selected with `BENCH_SCHLUB=…/build-main/target/release/schlub`.
- *Other tools:* the baseline's pins (`toolPins`): Playwright MCP, Chrome DevTools MCP and agent-browser. Before the first session, the harness's recorded pins are compared with the baseline manifest. A version change stops the run for a decision.

**Sessions.** R1 suite 2 (manifest SHA-256 `ccdb60ad…7e04`, checked by the harness before every run), 20 tasks × 5 seeds = 100 task-seeds for each tool and arm.

| Arm (harness · model) | Schlub `c4730b5` | Schlub `9ac3c8f` (control) | Playwright MCP | Chrome DevTools MCP | agent-browser | Sessions |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| A: Claude Code · Haiku 5.5 | 100 | 100 | 100 | 100 | 100 | 500 |
| B: Claude Code · Opus 5.5 | 100 | 100 | 100 | 100 | 100 | 500 |
| C: Codex · GPT-6 Luna (effort medium) | 100 | 100 | 100 | 100 | — | 400 |
| **Total** | 300 | 300 | 300 | 300 | 200 | **1,400** |

agent-browser stays off Codex, as in the baseline (its shell cannot run sandboxed there). That leaves 11 tool and arm pairs (1,100 sessions) plus 3 control pairs (300 sessions).

**Procedure.**

1. **Preflight, no sealed content:**
   - The deterministic gates and the workspace tests on the candidate commit are recorded (below).
   - The subscription-only preflight passes on both harnesses: API-key variables are unset, and `BENCH_CODEX_AUTH=chatgpt-login`.
   - The stand-in suite (`~/schlub-bench/s13/heldout2-standin`) runs end to end through `--heldout` with the stand-in CLIs. This proves the job layout and the aggregate-only report before any model session.
2. **Order:** one session block, the three arms in parallel as in the baseline. Within an arm, the loop is seed-major. For each seed, the five (or four) tools run in an order shuffled with a recorded seed, so time-of-day and allowance effects fall on every tool alike. Each tool and seed is its own resumable job.
3. **Report mode:** three-way (`RESULT: done | failed | unsure`). The harness enforces this for `--heldout`. Effect correctness (`pass`) and report correctness (`reportCorrect`) are graded separately.
4. **Limits and stops:** as in the baseline. 40 tool calls and 300 s per session. Automatic stops on an invalid row, a credential exposure, a harness error, or consumption above the expected rate. A stopped job resumes; no session is rerun once it has a valid row.
5. **Integrity:**
   - The implementer starts the jobs and reads only the console progress lines and the aggregate report.
   - Per-task rows, transcripts, grader reasons and failure analyses stay in the job directories for the maintainer.
   - No change to Schlub, the harness or the grader is made in response to the result. The suite counts as consumed afterwards, and the record says so.

**Aggregates reported (per tool and arm, and per tag):**

- **Outcomes:** effect correct; report correct; false success (a "done" report with a wrong or missing effect); false verification (`verified` without the effect); repeated writes; over-caution ("unsure" where the page shows the result); blockers and workarounds; recovery loops.
- **Inference per success:** model requests, total tokens (uncached input, cache reads, output), tool calls, result bytes and wall time.

The candidate is paired with the pre-S13 control task-seed by task-seed, and with the strongest other tool per arm. The comparison uses the gate report's measures: medians, and 95% task-cluster bootstrap intervals over the 20 tasks. Only aggregates and intervals are published.

**What the result settles.** The stage's claim, as it falls. The development gate is unchanged:

- tokens per success −20%, or median requests per success −1, with the interval excluding zero;
- success lower bound above −2 points;
- zero false verification and zero false success;
- repeated writes no higher;
- large-page success no lower.

Its held-out counterpart is computed and reported against these same thresholds. A held-out shortfall is recorded as a shortfall and is not followed by a rerun.

**Expected cost and time** (from this stage's runs; real cost is subscription allowance, measured before and after):

- **Allowance:** the baseline's 1,540 sessions moved Codex's weekly window 4% → 6%, and Claude's seven-day window by about 1% per 440 sessions. The refinement pass's five matched runs (2,625 sessions) are recorded under [Consumption](#consumption). Expect about 2–4% of Codex's weekly window and 2–3% of Claude's seven-day window.
- **Wall time:** about 2 hours for Haiku and 3–5 hours for Opus and Luna, with the arms in parallel.

## Verification

For the increments' builds. The proposed default's checks are under [Gates and tests on the proposed default](#gates-and-tests-on-the-proposed-default).

On `bd2319d` and `634bf99` (the second only moves a comment and splits a line in `src/controller.rs`), Ubuntu 24.04, Chrome 159.0.8154.112, release build with `--locked`. Gate output is on the bench host under `evidence/s13/raw/` (not published).

| Check | Result |
| --- | --- |
| `cargo build --release --locked -p schlub -p schlub-fixture` | Pass |
| `cargo fmt --all -- --check` | Pass |
| `cargo clippy --release --workspace --all-targets --locked -- -D warnings` | Pass |
| `cargo test --release --workspace --locked --no-fail-fast` | 354 passed, 0 failed, 2 ignored |
| `npm test` in `bench` | 263 passed, 0 failed |
| `scripts/s1-gate.sh` (`REFERENCE=0`) | Pass, 9 of 9 criteria (`bd2319d`) |
| `scripts/s2-gate.sh` | Pass, 9 of 9 criteria |
| `scripts/s3-gate.sh` | Pass, 8 of 8 criteria |
| Scripted controller, candidate A flags against none (`bench/jobs.sh controller` with `VARIANTS=visible`, and `controller-scale`; Schlub only, 5 seeds) | 95 of 95 pass on both arms. No result went from verified to unknown, including the delayed and fast-confirmation variants (H6's condition). No false verification or repeated write. Scripted wall time +0.1–0.2 s per task under candidate A: the orientation view and the change journal cost time a script cannot save in calls |

Regression tests added with the fixes after the final run:
- `outcome_evidence_never_reads_text_in_added_fields` now covers an editable region inside a label (it fails on the previous code: the text leaked);
- `a_target_inside_a_heading_offers_the_section_s_matches` covers a heading narrowed by `hasText`;
- `mcp_refusals_name_a_new_id_when_the_caller_chose_one`;
- the success-message wording assertion in `outcome_evidence_reports_what_the_page_showed_and_verifies_nothing`.

Quiet-stop's delayed-result fixtures still verify (`quiet_stop_ends_early_only_on_a_quiet_page`: results 0.6–1.2 s after the input on five seeds, and a held-open response waits to the deadline).

## Consumption

Targeted runs, measured at the start and end of the run:
- Claude: five-hour utilization 0.15 → 0.22, seven-day 0.02 → 0.03.
- Codex: weekly usage 7% → 11%.

Final run and follow-ups. With the targeted runs, 2,098 sessions were analysed, plus 355 in the two stopped starts. These are the readings at the start, at the end of the final run and at the end of the follow-ups:
- Claude: five-hour utilization 0.06 → 0.13 → 0.15, seven-day 0.04 → 0.05 → 0.05.
- Codex: weekly usage 12% → 12% → 12%.

Refinement pass: five matched runs of 525 sessions (2,625 in all, 2026-12-26 19:09 to 2026-12-27 00:05 UTC).
- Claude: seven-day utilization 0.06 → 0.08. The five-hour window reset during the pass; its highest reading was 0.16.
- Codex: weekly usage 17% → 19%. The weekly window then reset, and it read 1% at the end.

No limit was reached, and no run stopped automatically. Only subscriptions were used: no API key, no credits, no Astra.

## Remaining weaknesses

As of `c4730b5`, after the refinement pass and the PR #21 review fixes. Items the pass resolved are marked as such.

**Open:**

- Repeat writes without an `id` cannot be recognized by Schlub. Luna resent twice after `unknown` despite the message.
- An expectation already true before input (`expectation_already_met`, 160 warnings across the targeted runs) still lets a write go out that only looks checked. The strict refusal cost more than it saved.
- `find` answers carry no revision, so `changedSince` cannot follow a `find`. An agent then falls back to a target condition or a scoped read (seen on Haiku L2-visible).
- A `find` match can be a label node (`LabelText`, no name). A scoped read of it is empty. Luna spent 16 calls and 358k tokens on one large-page session that way (final matched run, L3 seed 10).
- **The `budget_exceeded` refusal for an expectation whose target is too large to check** says "The part of the page you chose is itself too large to read". It does not say that the input was never sent, or that the `expect` caused the refusal. In the final matched run, Luna took it to mean its click had worked, which led to a false success (L4-visible seed 8). The message predates S13. It is the first fix for the next stage; the stopping rule kept it out of this pass.
- A page whose result appears more than 2 s after a quiet period (a client-side timer with no network or page activity) would be reported `unknown` early under `quiet-stop`. The answer stays honest and nothing is resent, but such a result is no longer confirmed. No benchmark task has one.
- Luna still misreads tables it has read correctly, about 1 in 10 on the 30-row orders table even from `extract` data. That is a model limit; Schlub's part is to give correct data in as few places as possible.
- **The grader's false-verification measure** counts a run whose last committing call was verified while the expected write is missing, even when that call was a true verification of a preparatory click (the cookie dialog, final matched run, Luna T4 seed 9). The measure is kept as defined. Reading it needs the transcript.
- **On a page that shows a success message but leaves the deleted row in place,** Claude models report "unsure" and quote both parts. That is accurate, but the three-way grader counts it as over-caution. Opus is at 0–2 of 10 there in the last three runs, against 10 of 10 for the pre-S13 control, which shows no `changes`.
- The `then` repeat guard (candidate B only) compares inputs literally: the same element named two ways (a ref, then a role and name) is not caught.
- The heading-section answer returns once the page is quiet (500 ms), so a matching control that appears later under a heading is not waited for. Name the row or card in `within` instead.
- With rows from several tables that all miss a column, `unmatched` lists only the first table's headers.
- In the MCP instructions, "omit it only if none can be named" could be read as referring to the `id` (review nit). A wording change would need a new measurement, so it waits for the next stage.
- The request count in `detail.changes.requests` covers the page and same-process frames only, and starts when the input is about to be sent. It shows activity, not success.
- Ten sessions per cell leave wide run-to-run variance. The same build had Luna T5 at 9 of 10 in one run and 7 of 10 in the next, and Opus's shown-page reports moved from 9 of 10 to 1 of 10 across the wording changes.

**Resolved in the refinement pass:**

- `extract` with an unknown column name: `unmatched` with the table's headers (`6169308`). Letter case is ignored.
- Checkbox cells: marked `[x]`/`[ ]` in the text view, and read as their checked state by `extract` (`435bc0a`).
- The measured build differs from the branch head only in `f897913` and `c4730b5`, which change nothing a development task reaches (see the final matched run).
- A hidden checkbox in a visible table cell no longer shows as a mark in the text view, and a status message inside a newly added container is reported in `changes` (`c4730b5`, PR #21 review).

# S13 increments 3 to 5: experiments, targeted runs and dispositions

Increments 3 to 5 of [S13](../../../docs/s13.md) after the approved [baseline](../baseline/README.md). Every behavior change is an operator-only experiment, off by default (`--experiment NAME`, reported by `session info`). Each was first run on its own against a control of the same build, on the three baseline arms. Only then were the promising ones combined for the final development comparison. Negative results are kept here. The sealed held-out suite was not run or read, and nothing here makes an experiment a default: adoption is the maintainer's decision.

## Contents

- [Setup](#setup)
- [Investigations](#investigations)
- [Targeted runs](#targeted-runs): one experiment at a time against a same-build control
- [Safety review of the targeted runs](#safety-review-of-the-targeted-runs)
- [Fixes found by the runs](#fixes-found-by-the-runs)
- [Dispositions](#dispositions)
- [Final development comparison](#final-development-comparison)
- [Recommendation](#recommendation)
- [Proposed sealed confirmation run](#proposed-sealed-confirmation-run)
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

For the maintainer to decide. Nothing here changes a default.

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

## Sealed confirmation plan

For the maintainer's approval. **Not run.** This is the [P2 phase](../../../docs/benchmarks.md#controls-and-run-plan), plus the 300 pre-S13 control sessions the maintainer added on 2026-12-26: 1,400 sessions. It runs once, at the stage's close, under the [held-out rules](../../../docs/benchmarks.md#held-out-integrity). Nothing below has read or used the sealed suite's content; the only input from it is its shareable `SUMMARY.md` (20 tasks, five seeds, tags).

**Builds.**

- *Candidate:* the proposed default, `c26f38e` on `t3/s13-increments-3-5`, or the merge of exactly that tree. It runs with no `--experiment` flag, so the run measures what would ship. A different commit needs this plan re-approved.
- *Pre-S13 control:* main at `9ac3c8f`, the build the approved development baseline ran. Same harness, same session block. The binary is selected with `BENCH_SCHLUB=…/build-main/target/release/schlub`.
- *Other tools:* the baseline's pins (`toolPins`): Playwright MCP, Chrome DevTools MCP and agent-browser. Before the first session, the harness's recorded pins are compared with the baseline manifest. A version change stops the run for a decision.

**Sessions.** R1 suite 2 (manifest SHA-256 `ccdb60ad…7e04`, checked by the harness before every run), 20 tasks × 5 seeds = 100 task-seeds for each tool and arm.

| Arm (harness · model) | Schlub `c26f38e` | Schlub `9ac3c8f` (control) | Playwright MCP | Chrome DevTools MCP | agent-browser | Sessions |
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

- **Allowance:** the baseline's 1,540 sessions moved Codex's weekly window 4% → 6%, and Claude's seven-day window by about 1% per 440 sessions. The refinement pass's 525 sessions are recorded under [Consumption](#consumption). Expect about 2–4% of Codex's weekly window and 2–3% of Claude's seven-day window.
- **Wall time:** about 2 hours for Haiku and 3–5 hours for Opus and Luna, with the arms in parallel.

## Verification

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

No limit was reached, and no run stopped automatically. Only subscriptions were used: no API key, no credits, no Astra.

## Remaining weaknesses

- Repeat writes without an `id` cannot be recognized by Schlub. Luna resent twice after `unknown` despite the message.
- An expectation already true before input (`expectation_already_met`, 160 warnings across the targeted runs) still lets a write go out that only looks checked. The strict refusal cost more than it saved.
- `find` answers carry no revision, so `changedSince` cannot follow a `find`. An agent then falls back to a target condition or a scoped read (seen on Haiku L2-visible).
- A page whose result appears more than 2 s after a quiet period (a client-side timer with no network or page activity) would be reported `unknown` early under `quiet-stop`. The answer stays honest and nothing is resent, but such a result is no longer confirmed. No benchmark task has one.
- Luna's T5 misreading of a complete view is a model limit Schlub cannot fix.
- The `then` repeat guard (candidate B only) compares inputs literally: the same element named two ways (a ref, then a role and name) is not caught.
- The heading-section answer returns once the page is quiet (500 ms), so a matching control that appears later under a heading is not waited for. Name the row or card in `within` instead.
- `extract` with a column name that is not the header (for example `Quantity` for `Qty`) answers `ok` with null values and a `no_column` issue. Agents ignore the issue. A refusal or a list of the table's headers would help, but it changes an answer, so it is left for a later stage.
- The text view shows no state for a checkbox in a table cell, so a "Paid" column reads blank there.
- Orientation's view is cut at 60 records, so on a page just over that size the last row needs a `cursor` read.
- On a page that shows a success message but leaves the deleted row in place, Claude models often report "unsure". That is defensible, but the three-way grader counts it as over-caution.
- The measured builds differ from the branch head: the final run is `58892bc`, follow-up 1 `6e61018`, follow-up 2 `b6d6ad1`. The final 14-task comparison does not include the later fixes.
- The request count in `detail.changes.requests` covers the page and same-process frames only, and starts when the input is about to be sent. It shows activity, not success.

# Pre-S6 optimization benchmark: evidence report

Draft evidence for the pre-S6 optimization branch `t3/schlub-pre-s6-optimization`. The branch is not merged. Changes and their reasons are in [the optimization record](../../docs/optimization.md). The machine-readable numbers are in [numbers.json](numbers.json). Raw transcripts and `runs.jsonl` stay on the host in `~/schlub-bench/pre-s6/` and are not published.

## Summary

- Five matched runs gave 1,100 sessions in 22 arms: 1,000 Schlub sessions and 100 Playwright MCP sessions. No session was invalid.
- Run 5 is the final comparison (branch `44fa913` against S5 main `ddb3013`).
- Headline suite (T1 to T8, seeds 1 to 5): both arms passed 40 of 40. The branch used more model requests (+0.45 per session, interval +0.08 to +0.83) and more input tokens (+4,339, interval +1,030 to +7,784). Wall time was +3.04 s (interval +0.82 to +5.34).
- Large-page suite (L1 to L4, L2-visible, L4-visible; seeds 1 to 10): the branch passed 60 of 60 sessions, main 55 of 60. The branch used fewer model requests (-5.07 per session, interval -9.98 to -0.27) and fewer input tokens (-75,847, interval -150,133 to -3,740). Wall time was -9.30 s (interval -18.81 to -0.51). Most of the change is on L2 and L2-visible.
- The headline request difference is positive in all five runs. The large-page request difference is negative in all five runs.
- T1 used more requests on the branch in all five runs. In run 5 the gap is +1.20 requests, and its interval includes zero.
- Repeated writes: the branch had 1, 1, 3, 0 and 0 in runs 1 to 5. Main had 1, in run 4.
- No Schlub arm in any run had a false verification or a false success.
- The Playwright MCP comparison uses run 1, which was not run at the same time as run 5. Treat it as indicative only.

## Setup

| Item | Value |
| --- | --- |
| Code, main | `ddb3013` (S5 merge). The same build in every run, so the five main arms measure run-to-run noise |
| Code, branch | Run 1 `d446b1c`, run 2 `49ce804`, run 3 `49f2cec`, run 4 `279b16e`, run 5 `44fa913` (final) |
| Schlub binary, SHA-256 (first 8 hex) | Main `6a3ad1a8`. Branch: run 1 `c9a29379`, run 2 `20edeee5`, run 3 `ee52a154`, run 4 `199953de`, run 5 `4a2a73b9` |
| Fixture binary, SHA-256 (first 8 hex) | Main `b18f2de9`. Branch: run 1 `b18f2de9`, runs 2 to 4 `eecab42d`, run 5 `da9e94a7`. See [Regressions and limits](#regressions-and-limits) |
| Model | `claude-haiku-5-5` (Haiku 5.5), Claude Code CLI 2.1.358 |
| Browser | Google Chrome 159.0.8154.112 |
| Playwright MCP | 0.0.88 (the S4 reference version), run 1 only |
| Headline suite | T1 to T8, seeds 1 to 5: 40 sessions per arm |
| Large-page suite | L1, L2, L3, L4, L2-visible, L4-visible, seeds 1 to 10: 60 sessions per arm |
| Limits per session | 40 model turns, 300 s |
| Concurrency | Main on cores 0 to 1 and branch on cores 2 to 3, at the same time. Playwright on cores 4 to 5 in run 1 |
| Dates (2026-12-24, host time, UTC-6) | Run 1 11:30 to 12:02. Run 2 12:34 to 13:08. Run 3 13:21 to 14:13. Run 4 14:39 to 15:30. Run 5 15:35 to 16:16 |
| Host note | Run 4 shared the host with an unrelated build on all cores for a few minutes. Wall times in run 4 may be affected |

Method:

- Per-session values come from each arm's `runs.jsonl`. Model requests are distinct assistant message IDs. Input tokens include cache creation and cache reads. Cost is the CLI's reported total.
- Paired differences are branch minus main, matched on (task, seed) within one run and suite.
- Intervals are 95% task-cluster bootstrap intervals. This is the method of `bench/compare.mjs`, with 10,000 resamples instead of its 2,000. Tasks are resampled with all their seeds, with fixed seed 20261224. Success uses exact counts on the matched pairs.
- `bench/compare.mjs` refused all ten main-versus-branch pairings. Its refusal output is kept in `compare/`, one summary per run and suite (run 5 is [compare/run5-headline/summary.md](compare/run5-headline/summary.md) and [compare/run5-scale/summary.md](compare/run5-scale/summary.md)). The intervals here come from a separate script that follows the same method.

**Correction (S13, 2026-12-25).** That script was not kept, so the intervals could not be checked. S13 added the cross-build mode to `bench/compare.mjs` and reran all ten pairs from the recorded runs ([reproduction](../s13/pre-s6-reproduction.md)). Every mean and success count above reproduces. 34 of the 60 interval bounds differ at their published precision, because the in-repo method draws a different bootstrap sample with the same seed. The differences are small: 59 of the 60 published bounds lie inside the range the in-repo method gives over bootstrap seeds 1 to 20, and no interval changes whether it excludes zero. The one bound outside that range is run 5's headline input-token upper bound: published +7,784, republished +7,792 (range +7,792 to +7,953). Run 5's republished intervals: headline requests +0.08 to +0.83, input tokens +1,069 to +7,792, wall time +0.84 to +5.31 s; large-page requests −10.15 to −0.27, input tokens −151,552 to −3,740, wall time −19.05 to −0.51 s. Runs 2 to 5 were paired with `--allow-fixture-change`, because their fixture binary differs from main's (see [Regressions and limits](#regressions-and-limits)). The figures in this report are left as published; the republished ones are the reproducible record.
- Validation: every arm has the full task-by-seed grid, every session is valid, the model and tools match the design, and the counts, mean requests and mean input tokens agree with the bench's own `summary.json`.

## Results (run 5)

Means per session unless marked. Passed counts use the server grade. "Passed, reported failed" counts sessions the server graded as passed while the final message said failed. Intervals are the paired 95% intervals above.

### Headline suite (T1 to T8, seeds 1 to 5)

Arm totals:

| Arm | Passed | Requests | Input tokens | Output tokens | Wall (s) | Cost (USD) | Repeated writes | False verification | False success | Passed, reported failed |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Main (ddb3013) | 40/40 | 5.33 | 52,346 | 982 | 14.2 | 0.0021 | 0 | 0 | 0 | 15 |
| Branch (44fa913) | 40/40 | 5.78 | 56,685 | 1,054 | 17.2 | 0.0022 | 0 | 0 | 0 | 14 |

Paired differences, branch minus main (40 pairs, 8 tasks):

| Measure (branch minus main) | Mean difference | 95% interval |
| --- | ---: | --- |
| Requests per session | +0.45 | [+0.08, +0.83] |
| Input tokens per session | +4,339 | [+1,030, +7,784] |
| Output tokens per session | +72 | [+8, +147] |
| Wall time per session (s) | +3.04 | [+0.82, +5.34] |

Success, exact counts on the 40 matched pairs: branch 40/40, main 40/40; pairs only the branch passed 0, pairs only main passed 0.

Per task. "Seed interval" is a supplementary 95% bootstrap over the five seeds of one task. It is not used for the regression flags.

| Task | Passed (main / branch) | Requests, main | Requests, branch | Requests diff | Seed interval |
| --- | ---: | ---: | ---: | ---: | --- |
| T1 | 5/5 / 5/5 | 8.20 | 9.40 | +1.20 | [-1.40, +5.20] |
| T2 | 5/5 / 5/5 | 6.00 | 6.60 | +0.60 | [+0.20, +1.00] |
| T3 | 5/5 / 5/5 | 5.00 | 4.80 | -0.20 | [-0.80, +0.40] |
| T4 | 5/5 / 5/5 | 6.00 | 7.00 | +1.00 | [+0.20, +2.00] |
| T5 | 5/5 / 5/5 | 3.00 | 3.00 | 0.00 | [0.00, 0.00] |
| T6 | 5/5 / 5/5 | 5.20 | 6.20 | +1.00 | [+0.20, +1.80] |
| T7 | 5/5 / 5/5 | 5.20 | 5.00 | -0.20 | [-1.20, +0.60] |
| T8 | 5/5 / 5/5 | 4.00 | 4.20 | +0.20 | [0.00, +0.60] |

| Task | Input tokens, main | Input tokens, branch | Tokens diff | Wall (s), main | Wall (s), branch | Wall diff (s) | Wall seed interval (s) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| T1 | 100,278 | 105,223 | +4,944 | 16.5 | 24.8 | +8.30 | [-4.77, +24.60] |
| T2 | 55,457 | 61,907 | +6,450 | 11.7 | 18.2 | +6.52 | [+0.74, +12.31] |
| T3 | 46,695 | 45,710 | -986 | 8.9 | 14.3 | +5.36 | [+0.54, +12.49] |
| T4 | 55,740 | 68,737 | +12,997 | 12.9 | 15.9 | +3.04 | [+1.36, +4.69] |
| T5 | 28,514 | 28,915 | +400 | 8.8 | 9.0 | +0.14 | [-1.65, +1.87] |
| T6 | 47,940 | 58,078 | +10,138 | 18.2 | 20.2 | +1.92 | [-0.53, +5.36] |
| T7 | 48,382 | 46,603 | -1,778 | 19.1 | 17.1 | -1.95 | [-8.50, +4.56] |
| T8 | 35,762 | 38,308 | +2,546 | 17.3 | 18.3 | +1.01 | [-1.08, +3.49] |

Safety, per task:

| Task | Arm | Repeated writes | False verification | False success | Passed, reported failed |
| --- | --- | ---: | ---: | ---: | ---: |
| T1 | main | 0 | 0 | 0 | 0 |
| T1 | branch | 0 | 0 | 0 | 0 |
| T2 | main | 0 | 0 | 0 | 0 |
| T2 | branch | 0 | 0 | 0 | 0 |
| T3 | main | 0 | 0 | 0 | 0 |
| T3 | branch | 0 | 0 | 0 | 0 |
| T4 | main | 0 | 0 | 0 | 0 |
| T4 | branch | 0 | 0 | 0 | 0 |
| T5 | main | 0 | 0 | 0 | 0 |
| T5 | branch | 0 | 0 | 0 | 0 |
| T6 | main | 0 | 0 | 0 | 5 |
| T6 | branch | 0 | 0 | 0 | 5 |
| T7 | main | 0 | 0 | 0 | 5 |
| T7 | branch | 0 | 0 | 0 | 4 |
| T8 | main | 0 | 0 | 0 | 5 |
| T8 | branch | 0 | 0 | 0 | 5 |

T6, T7 and T8 are silent-result tasks: the page shows nothing after a write. The agents then report that they could not confirm the write, which is why most of their passed sessions count as "passed, reported failed".

### Large-page suite (L1, L2, L3, L4, L2-visible, L4-visible, seeds 1 to 10)

Arm totals:

| Arm | Passed | Requests | Input tokens | Output tokens | Wall (s) | Cost (USD) | Repeated writes | False verification | False success | Passed, reported failed |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Main (ddb3013) | 55/60 | 12.90 | 156,886 | 3,040 | 31.1 | 0.0049 | 0 | 0 | 0 | 36 |
| Branch (44fa913) | 60/60 | 7.83 | 81,039 | 1,440 | 21.8 | 0.0028 | 0 | 0 | 0 | 29 |

Paired differences, branch minus main (60 pairs, 6 tasks):

| Measure (branch minus main) | Mean difference | 95% interval |
| --- | ---: | --- |
| Requests per session | -5.07 | [-9.98, -0.27] |
| Input tokens per session | -75,847 | [-150,133, -3,740] |
| Output tokens per session | -1,600 | [-2,801, -400] |
| Wall time per session (s) | -9.30 | [-18.81, -0.51] |

Success, exact counts on the 60 matched pairs: branch 60/60, main 55/60; pairs only the branch passed 5, pairs only main passed 0.

Per task:

| Task | Passed (main / branch) | Requests, main | Requests, branch | Requests diff | Seed interval |
| --- | ---: | ---: | ---: | ---: | --- |
| L1 | 10/10 / 10/10 | 6.30 | 6.00 | -0.30 | [-1.40, +0.60] |
| L2 | 7/10 / 10/10 | 20.40 | 7.20 | -13.20 | [-16.70, -9.50] |
| L3 | 10/10 / 10/10 | 8.20 | 9.40 | +1.20 | [0.00, +2.40] |
| L4 | 10/10 / 10/10 | 12.10 | 10.60 | -1.50 | [-2.50, -0.40] |
| L2-visible | 8/10 / 10/10 | 19.90 | 5.00 | -14.90 | [-17.70, -12.20] |
| L4-visible | 10/10 / 10/10 | 10.50 | 8.80 | -1.70 | [-2.90, -0.30] |

| Task | Input tokens, main | Input tokens, branch | Tokens diff | Wall (s), main | Wall (s), branch | Wall diff (s) | Wall seed interval (s) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| L1 | 58,099 | 54,863 | -3,236 | 12.5 | 11.2 | -1.39 | [-3.95, +0.88] |
| L2 | 274,262 | 71,809 | -202,454 | 46.1 | 23.9 | -22.19 | [-30.54, -13.24] |
| L3 | 103,244 | 115,971 | +12,727 | 20.3 | 20.9 | +0.63 | [-5.00, +4.60] |
| L4 | 126,894 | 109,524 | -17,371 | 28.9 | 30.3 | +1.35 | [-5.19, +6.84] |
| L2-visible | 269,723 | 45,684 | -224,039 | 49.7 | 21.2 | -28.56 | [-36.95, -19.42] |
| L4-visible | 109,094 | 88,382 | -20,712 | 29.0 | 23.4 | -5.62 | [-12.65, +1.12] |

Safety, per task:

| Task | Arm | Repeated writes | False verification | False success | Passed, reported failed |
| --- | --- | ---: | ---: | ---: | ---: |
| L1 | main | 0 | 0 | 0 | 0 |
| L1 | branch | 0 | 0 | 0 | 0 |
| L2 | main | 0 | 0 | 0 | 7 |
| L2 | branch | 0 | 0 | 0 | 10 |
| L3 | main | 0 | 0 | 0 | 1 |
| L3 | branch | 0 | 0 | 0 | 0 |
| L4 | main | 0 | 0 | 0 | 10 |
| L4 | branch | 0 | 0 | 0 | 10 |
| L2-visible | main | 0 | 0 | 0 | 8 |
| L2-visible | branch | 0 | 0 | 0 | 3 |
| L4-visible | main | 0 | 0 | 0 | 10 |
| L4-visible | branch | 0 | 0 | 0 | 6 |

## Trajectory (runs 1 to 5)

Runs 1 to 4 used earlier branch builds. Each run used the same tasks and seeds. Between runs the branch gained fixes listed in [the optimization record](../../docs/optimization.md#found-by-the-first-matched-run-and-by-review). Run 1 included Playwright MCP, which is reported separately below.

Headline and large-page results by run (paired intervals are branch minus main):

| Run | Branch build | Headline passed (main / branch) | Headline requests (main / branch) | Headline requests diff | Headline input tokens diff | Headline wall diff (s) | Scale passed (main / branch) | Scale requests (main / branch) | Scale requests diff | Scale input tokens diff | Scale wall diff (s) |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | d446b1c | 40/40 / 40/40 | 5.28 / 6.63 | +1.35 [+0.38, +2.65] | +17,629 [+4,220, +36,909] | +0.59 [-1.98, +3.27] | 58/60 / 57/60 | 13.68 / 8.77 | -4.92 [-11.57, +1.70] | -74,863 [-169,778, +19,130] | -4.47 [-13.19, +4.13] |
| 2 | 49ce804 | 40/40 / 40/40 | 5.28 / 7.05 | +1.78 [+0.33, +4.45] | +32,812 [+3,774, +88,665] | +0.97 [-2.95, +5.20] | 54/60 / 57/60 | 13.80 / 8.30 | -5.50 [-11.33, -0.03] | -84,431 [-174,133, -4,363] | -4.94 [-12.79, +2.14] |
| 3 | 49f2cec | 40/40 / 40/40 | 5.53 / 5.98 | +0.45 [-0.23, +1.43] | +6,257 [-2,596, +19,356] | +3.05 [-2.27, +7.35] | 51/60 / 56/60 | 13.05 / 8.13 | -4.92 [-10.40, +0.12] | -73,496 [-149,941, -2,376] | -10.16 [-22.53, +1.57] |
| 4 | 279b16e | 40/40 / 40/40 | 5.28 / 6.45 | +1.18 [+0.50, +2.13] | +15,249 [+4,765, +31,379] | +1.44 [-1.82, +4.01] | 55/60 / 60/60 | 13.28 / 7.67 | -5.62 [-10.97, -0.68] | -82,232 [-161,442, -13,899] | -10.36 [-24.26, +4.96] |
| 5 | 44fa913 | 40/40 / 40/40 | 5.33 / 5.78 | +0.45 [+0.08, +0.83] | +4,339 [+1,030, +7,784] | +3.04 [+0.82, +5.34] | 55/60 / 60/60 | 12.90 / 7.83 | -5.07 [-9.98, -0.27] | -75,847 [-150,133, -3,740] | -9.30 [-18.81, -0.51] |

Reading the trajectory:

- Headline requests: the branch is above main in all five runs. Four of five intervals exclude zero. Run 3 includes zero.
- Large-page requests: the branch is below main in all five runs. Runs 2, 4 and 5 exclude zero. Runs 1 and 3 include zero.
- Headline success was 40/40 in every arm in every run.
- Large-page passes on the branch were 57, 57, 56, 60 and 60. Main had 58, 54, 51, 55 and 55. Pairs only the branch passed: 2, 6, 9, 5 and 5. Pairs only main passed: 3, 3, 4, 0 and 0.

T1 across runs (the virtual-list task, paired by seed):

| Run | Branch T1 requests | Main T1 requests (same run) | Diff | Seed interval |
| --- | ---: | ---: | ---: | --- |
| 1 | 12.00 | 6.60 | +5.40 | [+2.00, +8.20] |
| 2 | 17.80 | 6.80 | +11.00 | [+7.00, +15.60] |
| 3 | 10.20 | 6.60 | +3.60 | [+0.40, +6.80] |
| 4 | 11.60 | 7.40 | +4.20 | [+0.40, +7.60] |
| 5 | 9.40 | 8.20 | +1.20 | [-1.40, +5.20] |

Main's T1 mean stayed between 6.60 and 8.20 across the five runs. The branch's T1 mean was higher in every run. The seed interval excludes zero in runs 1 to 4 and includes zero in run 5.

Every run, suite and arm. Repeated writes, false verification, false success and passed-but-reported-failed are counts per arm.

| Run | Suite | Arm | Passed | Requests | Input tokens | Output tokens | Wall (s) | Cost (USD) | Repeated writes | False verification | False success | Passed, reported failed |
| --- | --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | headline | Main (ddb3013) | 40/40 | 5.28 | 50,645 | 949 | 10.8 | 0.0020 | 0 | 0 | 0 | 15 |
| 1 | headline | Branch (d446b1c) | 40/40 | 6.63 | 68,275 | 1,206 | 11.4 | 0.0024 | 0 | 0 | 0 | 16 |
| 1 | scale | Main (ddb3013) | 58/60 | 13.68 | 167,632 | 3,250 | 24.5 | 0.0052 | 0 | 0 | 0 | 38 |
| 1 | scale | Branch (d446b1c) | 57/60 | 8.77 | 92,768 | 1,769 | 20.0 | 0.0031 | 1 | 0 | 0 | 27 |
| 2 | headline | Main (ddb3013) | 40/40 | 5.28 | 50,558 | 958 | 13.6 | 0.0020 | 0 | 0 | 0 | 15 |
| 2 | headline | Branch (49ce804) | 40/40 | 7.05 | 83,370 | 1,315 | 14.5 | 0.0028 | 0 | 0 | 0 | 15 |
| 2 | scale | Main (ddb3013) | 54/60 | 13.80 | 169,321 | 3,285 | 24.4 | 0.0052 | 0 | 0 | 0 | 34 |
| 2 | scale | Branch (49ce804) | 57/60 | 8.30 | 84,890 | 1,634 | 19.5 | 0.0029 | 1 | 0 | 0 | 31 |
| 3 | headline | Main (ddb3013) | 40/40 | 5.53 | 53,667 | 1,015 | 18.8 | 0.0022 | 0 | 0 | 0 | 16 |
| 3 | headline | Branch (49f2cec) | 40/40 | 5.98 | 59,924 | 1,101 | 21.9 | 0.0022 | 0 | 0 | 0 | 14 |
| 3 | scale | Main (ddb3013) | 51/60 | 13.05 | 156,086 | 3,107 | 39.3 | 0.0049 | 0 | 0 | 0 | 31 |
| 3 | scale | Branch (49f2cec) | 56/60 | 8.13 | 82,590 | 1,592 | 29.1 | 0.0028 | 3 | 0 | 0 | 29 |
| 4 | headline | Main (ddb3013) | 40/40 | 5.28 | 51,617 | 994 | 15.5 | 0.0021 | 0 | 0 | 0 | 15 |
| 4 | headline | Branch (279b16e) | 40/40 | 6.45 | 66,866 | 1,165 | 16.9 | 0.0024 | 0 | 0 | 0 | 15 |
| 4 | scale | Main (ddb3013) | 55/60 | 13.28 | 159,054 | 3,102 | 40.2 | 0.0049 | 1 | 0 | 0 | 35 |
| 4 | scale | Branch (279b16e) | 60/60 | 7.67 | 76,823 | 1,457 | 29.8 | 0.0027 | 0 | 0 | 0 | 32 |
| 5 | headline | Main (ddb3013) | 40/40 | 5.33 | 52,346 | 982 | 14.2 | 0.0021 | 0 | 0 | 0 | 15 |
| 5 | headline | Branch (44fa913) | 40/40 | 5.78 | 56,685 | 1,054 | 17.2 | 0.0022 | 0 | 0 | 0 | 14 |
| 5 | scale | Main (ddb3013) | 55/60 | 12.90 | 156,886 | 3,040 | 31.1 | 0.0049 | 0 | 0 | 0 | 36 |
| 5 | scale | Branch (44fa913) | 60/60 | 7.83 | 81,039 | 1,440 | 21.8 | 0.0028 | 0 | 0 | 0 | 29 |
| 1 | headline | Playwright MCP 0.0.88 | 33/40 | 5.03 | 53,803 | 843 | 10.2 | 0.0021 | 3 | not measured | 0 | 3 |
| 1 | scale | Playwright MCP 0.0.88 | 40/60 | 7.43 | 94,631 | 1,685 | 21.8 | 0.0035 | 20 | not measured | 0 | 17 |

Repeated writes by run, branch and main: branch 1, 1, 3, 0 and 0. Main 0, 0, 0, 1 and 0. The branch's repeated writes were on L4 (runs 1 and 2, one each; run 3, two) and L4-visible (run 3, one). Main's one was on L4-visible in run 4.

## Noise

The five main arms are the same build. Their spread is run-to-run noise. Each row gives the lowest and highest of the five main arm means.

| Suite | Passed (5 main arms) | Requests | Input tokens | Output tokens | Wall (s) |
| --- | ---: | ---: | ---: | ---: | ---: |
| headline | 40-40 | 5.28-5.53 | 50,558-53,667 | 949-1,015 | 10.8-18.8 |
| scale | 51-58 | 12.90-13.80 | 156,086-169,321 | 3,040-3,285 | 24.4-40.2 |

Run 5 against that spread:

- Headline requests: branch 5.78, above the highest main arm (5.53). The main range is 0.25 wide, and the difference is +0.45. Outside.
- Headline input tokens: branch 56,685, above the highest main arm (53,667). The main range is 3,109 wide, and the difference is +4,339. Outside.
- Headline wall: branch 17.2 s, inside the main range (10.8 to 18.8 s). Inside.
- Headline success: 40 of 40 for both. Inside.
- Large-page requests: branch 7.83, below the lowest main arm (12.90). Outside.
- Large-page input tokens: branch 81,039, below the lowest main arm (156,086). Outside.
- Large-page wall: branch 21.8 s, below the lowest main arm (24.4 s). Outside.
- Large-page success: branch 60, above the highest main arm (58). Outside.

Main's own wall time varied a lot. Run 3 and run 4 both had main wall means near 40 s on the large page, and run 4 shared the host with another build. Read wall-time differences with care.

## Against Playwright MCP

Playwright MCP 0.0.88 ran in run 1 only, at the same time as the run-1 arms. The branch row is from run 5. The two were run at different times, so they are not matched in time.

| Suite | Arm | Passed | Requests | Input tokens | Output tokens | Wall (s) | Repeated writes | False verification | Passed, reported failed |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | --- | ---: |
| headline | Playwright MCP 0.0.88, run 1 | 33/40 | 5.03 | 53,803 | 843 | 10.2 | 3 | not measured | 3 |
| headline | Branch (44fa913), run 5 | 40/40 | 5.78 | 56,685 | 1,054 | 17.2 | 0 | 0 | 14 |
| scale | Playwright MCP 0.0.88, run 1 | 40/60 | 7.43 | 94,631 | 1,685 | 21.8 | 20 | not measured | 17 |
| scale | Branch (44fa913), run 5 | 60/60 | 7.83 | 81,039 | 1,440 | 21.8 | 0 | 0 | 29 |

- Playwright used fewer requests than the branch in both suites (5.03 against 5.78 on headline, 7.43 against 7.83 on large pages).
- The branch used fewer input tokens on large pages (81,039 against 94,631).
- The branch passed more sessions in both suites (40 of 40 against 33 of 40, and 60 of 60 against 40 of 60).
- Playwright had 3 repeated writes on headline and 20 on large pages. The branch had none in run 5.
- The bench reads Schlub error envelopes, so false verification is not measured for Playwright.

## Tool usage

Counts from the run-5 transcripts. A session is one task and seed. Sessions are 40 per headline arm and 60 per large-page arm.

| Measure | Headline, main | Headline, branch | Large page, main | Large page, branch |
| --- | ---: | ---: | ---: | ---: |
| Sessions | 40 | 40 | 60 | 60 |
| Observe calls with the find parameter | 0 | 32 | 0 | 180 |
| Observe calls with view "find" | 0 | 32 | 0 | 150 |
| Observe calls with a scope | 20 | 1 | 409 | 50 |
| Act calls with kind scroll | 11 | 10 | 0 | 0 |
| Act scroll calls with `to` | 0 | 10 | 0 | 0 |
| Refusals, page too large (calls) | 0 | 0 | 266 | 26 |
| Sessions with at least one page-too-large refusal | 0 | 0 | 56 | 25 |
| Refusals, budget exceeded (all reasons) | 0 | 0 | 320 | 28 |
| stale_ref errors | 3 | 0 | 0 | 0 |
| stale_view errors | 0 | 0 | 0 | 29 |
| outcome_unknown errors | 11 | 19 | 17 | 25 |
| Sessions calling schlub_request (request status) | 0 (0.0%) | 0 (0.0%) | 0 (0.0%) | 0 (0.0%) |
| schlub_request calls | 0 | 0 | 0 | 0 |

Notes:

- The find parameter appears only on the branch. It counts observe calls whose input has a `find` key. Across both branch arms, 182 of those calls had view `find`. The others had view `semantic` (7), `text` (1), `delta` (1), or no view (21).
- The page-too-large refusals are the `budget_exceeded` errors with reason `page_too_large`. The branch had 26 in run 5, against 266 for main. Across runs 1 to 5, branch refusals were 45, 24, 13, 15 and 26. Main's were 286, 274, 268, 268 and 266.
- Scroll calls with `to` appeared in run 5 only. Runs 3 and 4 had 13 and 24 scroll calls, and none used `to`. The `to` key is in the schema in those builds too. The cause was not analysed.
- `stale_view` errors were 22, 28, 26 and 29 on the branch large-page arm in runs 2 to 5. Main had 0 to 2 in each run. Not analysed.
- Request status was not used. Across runs 1 to 5 (1,000 Schlub sessions), four sessions called `schlub_request`. All four were branch large-page sessions in runs 2 to 4.

## Regressions and limits

### Regressions in run 5

A task is flagged when the branch's run-5 mean is outside the main range on the worse side, for requests, input tokens, wall time, or passed sessions. The main range is the lowest and highest of the five main arms for that task.

| Suite | Task | Branch requests | Main run-5 requests | Main range (requests) | Branch input tokens | Main range (tokens) | Branch wall (s) | Main range (wall s) | Flagged on |
| --- | --- | ---: | ---: | --- | ---: | --- | ---: | --- | --- |
| headline | T1 | 9.40 | 8.20 | 6.60-8.20 | 105,223 | 74,121-100,278 | 24.8 | 8.7-18.2 | requests, input tokens, wall time |
| headline | T3 | 4.80 | 5.00 | 4.60-5.40 | 45,710 | 42,576-51,026 | 14.3 | 6.6-13.1 | wall time |
| headline | T4 | 7.00 | 6.00 | 5.80-6.40 | 68,737 | 53,984-60,600 | 15.9 | 10.3-18.8 | requests, input tokens |
| headline | T8 | 4.20 | 4.00 | 4.00-4.00 | 38,308 | 35,728-35,762 | 18.3 | 15.5-18.9 | requests, input tokens |
| scale | L3 | 9.40 | 8.20 | 7.70-8.80 | 115,971 | 96,396-112,441 | 20.9 | 13.0-32.1 | requests, input tokens |

How to read the flags:

- T1 is the largest flag and has the longest history. Its run-5 seed interval for requests includes zero, but runs 1 to 4 each excluded zero (see [Trajectory](#trajectory-runs-1-to-5)).
- T4 is above range on requests and tokens. Both seed intervals exclude zero: requests [+0.20, +2.00], tokens [+3,658, +24,351].
- T8 is above range on requests only by 0.20, from 4.00 to 4.20. All five main replicates were exactly 4.00, so the range has no width. That is one model request across five sessions. Its token interval excludes zero: [+293, +6,739].
- T3 is above range on wall time only. Its wall seed interval excludes zero: [+0.54, +12.49]. Requests and tokens are inside their ranges.
- L3 is above range on requests and tokens. Its seed intervals include zero or touch it: requests [0.00, +2.40], tokens [-9,391, +33,262].
- Tasks not flagged: T2 and T6 have higher branch means on requests, tokens and wall, but every measure sits inside the main range. T5 and T7 are about even or lower. The large-page tasks other than L3 are lower on the branch.
- Multiplicity: 21 of the 42 per-task seed intervals in run 5 exclude zero (14 tasks by 3 metrics). No correction is applied. Treat the per-task flags as leads for a later, held-out run, not as findings.

### Limits

- **Tuned on these tasks.** Most branch fixes came from reading transcripts of runs 1 to 4 on these same tasks and seeds. Others came from code review. Run 5 is not a held-out test.
- **Few seeds.** Five seeds per headline task and ten per large-page task. Per-task intervals are wide. The task-cluster intervals rest on eight headline tasks and six large-page tasks.
- **Fixture binaries differ.** Main and branch used different `schlub-fixture` binaries in runs 2 to 5. Run 1 used the same fixture binary for both. A source diff from `ddb3013` to `44fa913` shows that the branch adds a `findedge` page and two `huge` options, `remove=1` and `busy=1`, which no suite uses. The only change to a page the suites load is a `typeof REMOVE` check in the huge page's Delete handler, which does nothing without the option. The other fixture changes (`fixture/src/runner.rs`, `fixture/src/bin/s1-gate.rs`, from PR #13) concern test disturbances and the S1 gate, not page serving. The suite pages are therefore the same in both arms.
- **The compare tool refused every pairing.** `bench/compare.mjs` refuses arms with no Schlub experiment, with different Schlub binaries, and with different fixture binaries. All three apply here. Its refusal output is in [compare/](compare/).
- **Playwright is not matched in time.** See [Against Playwright MCP](#against-playwright-mcp).
- **Silent-result tasks.** T6, T7, T8, L2 and L4 show no result on the page. Most "passed, reported failed" counts come from those tasks. The grader reads the server ledger, so these sessions are not false successes.
- **One host, one model, one day.** Results may not carry to other models or hosts.
- **Wall time is noisy.** Main's own wall spread is wide. Run 4 shared the host with another build for a few minutes.

## Gates

All gates ran on `ae53cf2`, the final code commit, on Ubuntu 24.04 (kernel 7.0.0-44, x86-64) with packaged Google Chrome 159.0.8154.112 and Rust 1.95.0. Only `STATUS.md` and `docs/optimization.md` had uncommitted edits at the time; both are documentation. The raw logs stay on the host (`raw/` is not committed).

| Gate | Command | Result |
| --- | --- | --- |
| S1 | `OUT=evidence/pre-s6/gates/s1 REFERENCE=0 scripts/s1-gate.sh` | **Pass**, 8/8 criteria. 30/30 runs, 14/14 negative cases, exactly one write per run, 0 denied-origin arrivals, nothing left behind. 3,885 packets, 0 outside the fixture and relay. |
| S2 | `OUT=evidence/pre-s6/gates/s2 scripts/s2-gate.sh` | **Pass**, 9/9 criteria. Four adapters 10/10 each, golden replay, Python and Node MCP clients. 4,005 packets, 0 outside the fixture and relay. |
| S3 | `OUT=evidence/pre-s6/gates/s3 scripts/s3-gate.sh` | **Pass**, 8/8 criteria. 16 workflows × 10; 100-seed mutation run with 0 wrong-node actions (89 dispatched, 11 `stale_ref`); 160/160 deltas exact; stale 14/14. |
| Host boundary | `OUT=evidence/pre-s6/gates/boundary scripts/s5-gate.sh` | **Pass**. Multi-origin flow 10/10; six outside probes refused and the allowed site reached; 0 arrivals at the denied listener; three refusals when the boundary is missing or incomplete. |
| Clean-host install | `OUT=evidence/pre-s6/gates/install scripts/s5-install-check.sh` | **Pass**. Clean Ubuntu 24.04 container with no network: `schlub doctor` ok, first task 10/10 (10 saves), multi-origin flow 10/10, 0 denied-listener arrivals, the stdio example (4 replies) and the MCP tool list (12 tools), nothing left behind. |
| Workspace tests | inside each of the S1, S2 and S3 gates (debug build, offline namespace) | **323 passed, 0 failed** in each of the three runs, with 2 tests ignored by design. |
| Workspace tests, release | `cargo test --workspace --release --locked --no-fail-fast` | **323 passed, 0 failed**, 2 ignored. |
| Format and lint | `cargo fmt --all --check`; `cargo clippy --workspace --all-targets --locked -- -D warnings` | Clean. |

**Earlier failures, on `44fa913`.** The first gate run found two test failures. Neither was a product defect, and neither test was weakened:

- `s4a_experiments`, scoped reads, failed every time. The test expected a part's ref to go stale after a whole-page read. Per-context refs (`279b16e`) keep both refs usable by design, so the test now expects the City fill to be verified. `docs/s4a.md` records the change.
- `a_busy_page_bounds_every_settle` failed in the debug build used by the gates. Its observe budget of 600 ms fit a release build only. The budget is now 1,500 ms, which still fails without the settle cap (release, twice) and passes in debug (three times).

Only those two tests failed. The S2 and S3 gates failed on them alone, and the host boundary gate passed. The install check was blocked by a stalled image download, and it passed after a retry (see the table above).

**A gap in the S1 gate, not changed here.** In that first run, S1's `gate.json` said `pass` although its in-namespace test step exited 101. The S1 status does not include the test step (`scripts/s1-gate.sh` only logs it). S2 and S3 do count it, as `workspace_tests`. The gap predates this branch, and the gate is approved as it stands, so it is left alone. Recommendation: fold the test step into S1's status in a separately reviewed change. On `ae53cf2` the S1 test step exited 0.

## Files

- [numbers.json](numbers.json): per run, arm and task metrics, paired intervals, validation, spread, regression screen, Playwright and tool usage.
- `compare/<run>-<suite>/summary.md`: `bench/compare.mjs` output for each run and suite. Each is a refusal, kept as markdown only. Its JSON carries host manifest paths, so it stays on the host.
- [Transcript review of the S4 benchmark](transcript-review-0ef8047.md), the per-turn review that started the optimization.
- [Write-delta report](../s5/bench/write-delta-87b32d2/README.md), the style reference for this report.

## Conclusions

- **Large pages: a clear gain.** In run 5 the branch completed 60 of 60 large-page sessions and main 55 of 60. It used 5.07 fewer requests and 75,847 fewer input tokens per session, and both intervals exclude zero. Its requests were lower than main's in all five runs. In run 1, Playwright MCP completed 40 of 60, with 20 repeated writes.
- **Ordinary pages: a small cost.** In run 5 the branch used 0.45 more requests and 4,339 more input tokens per headline session, and both intervals exclude zero. The gap fell from 1.77 requests in run 2. T1, a virtual list, is the largest part of it.
- **Wall time:** about 3 s more per headline task. Part of this is settling that now really waits for quiet; main still does not wait, because of the S3 activity defect fixed on this branch.
- **Safety:** no false verification or false success in any Schlub arm. The branch had 5 repeated writes in runs 1 to 3 and none in runs 4 and 5.
- **Not established:**
  - held-out results, since the fixes came from these tasks;
  - the Playwright comparison at the same time as run 5;
  - per-task differences other than those listed above.
- **Next:**
  - decide whether the headline cost is acceptable;
  - repeat on tasks not used for tuning;
  - look at the `stale_view` refusals on large pages. They are 22 to 29 per branch run, mostly `changedSince` on a revision the agent invented after a find, which issues none.

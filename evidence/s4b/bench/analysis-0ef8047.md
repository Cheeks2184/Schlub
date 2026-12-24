# S4 benchmark: analysis (`0ef8047`, merged S4b build)

This is the [S4 evaluation plan](../../../docs/benchmarks.md#s4-evaluation-plan), run once in full against the merged S4b build. It measures the default configuration against the official S3 baseline at [`a151d8b`](../../s3/bench/analysis-a151d8b.md), and Schlub's two experiments (`scoped-reads`, `write-delta`) against the default in paired arms. The raw summaries in this folder were published unchanged by `bench/jobs.sh`. Full transcripts stay local, because they repeat page content and local paths.

- **Build:** Schlub `0ef8047` (S4b merged, PR #9). It ran in an isolated clone pinned to that commit, so later S4c and S5 work on this host could not change it.
- **Environment:** Google Chrome 159.0.8154.112, Ubuntu 24.04.5. The benchmark ran on 2026-12-23 from 17:15 to 18:23 local time, on six reserved cores (0–5) at normal priority. S5 development ran at the same time on the other six cores at lower priority. Wall times may carry some of that load. Requests, tokens and outcomes do not depend on it.
- **Model-driven runs:** `claude-haiku-5-5` through Claude Code 2.1.353 in headless mode. The model, client, Chrome build, prompt, master seed (20261222) and turn and time limits are the same as the baseline.

  | Suite | Runs |
  | --- | ---: |
  | Default headline: 3 tools × 8 tasks × 3 seeds | 72 |
  | Visible-result variants | 27 |
  | Large-page suite | 54 |
  | `scoped-reads` arm, Schlub only, same suites | 51 |
  | `write-delta` arm, Schlub only, same suites | 51 |
  | **Total** | **255** |

  All 255 were valid. Total model cost was $0.74.
- **Scripted runs:** the grader self-check passed 310 controls. The large-page controller ran 30 runs.

**Read the rates as a pilot.** With three seeds per task, a difference of one or two successes is not a finding. The paired arm comparisons give 95% intervals from a task-cluster bootstrap. Where an interval includes zero, the result is inconclusive. Every failed and every repeated-write Schlub run was read in its transcript, and the causes below come from that reading.

## Default configuration against the S3 baseline

### Headline tasks (T1–T8, 24 runs per tool)

| | Schlub `a151d8b` | **Schlub `0ef8047`** | Playwright MCP (now) | agent-browser (now) |
| --- | ---: | ---: | ---: | ---: |
| Success | 21/24 | **24/24** | 21/24 | 19/24 |
| Model requests per success | 7.76 | **5.42** | 5.76 | 10.16 |
| Input tokens per success | 77,296 | **53,168** | 60,159 | 120,973 |
| Wall p50 (s) | 17.0 | **8.6** | 8.3 | 11.2 |
| Cost per success (USD) | 0.0030 | 0.0019 | 0.0021 | 0.0034 |
| Runs with a repeated write | 2 | **0** | 1 | 5 |
| False success / false verification | 0 / 0 | 0 / 0 | 0 / n/a | 0 / n/a |
| Passed but the model reported failure | 7 | 9 | 3 | 3 |
| Verification timeouts | 19 in 10 runs, 190 s | 7 in 7 runs, 70 s | — | — |

Against its own baseline, Schlub succeeded more often and was cheaper. Every Schlub run succeeded (21 → 24 of 24). Model requests per success fell 30% (7.76 → 5.42), and input tokens per success fell 31% (77,296 → 53,168). Wall p50 halved (17.0 → 8.6 s). Repeated writes fell from 2 runs to 0. Verification timeouts fell from 19 to 7. Schlub now uses fewer requests and tokens per success than Playwright MCP, which led on both at the baseline (5.90 and 62,018 then; 5.76 and 60,159 now). Playwright's p50 wall time is still slightly lower.

| Task | Schlub `a151d8b` | Schlub `0ef8047` | Playwright (now) |
| --- | --- | --- | --- |
| T1 list_delete | 3/3 · 9.0 req | 3/3 · 7.3 | 1/3 · 9.0 |
| T2 overlay_buy | 3/3 · 5.7 | 3/3 · 6.3 | 3/3 · 5.7 |
| T3 controlled_form | 2/3 · 11.0 | **3/3 · 5.0** | 3/3 · 3.3 |
| T4 cart | 3/3 · 7.3 | 3/3 · 6.3 | 3/3 · 5.3 |
| T5 table | 3/3 · 3.0 | 3/3 · 3.0 | 3/3 · 2.7 |
| T6 spa_cancel | 1/3 · 8.3 | **3/3 · 6.0** | 3/3 · 5.7 |
| T7 dupes_edit | 3/3 · 5.0 | 3/3 · 5.0 | 3/3 · 3.0 |
| T8 nested_scroll | 3/3 · 5.0 | 3/3 · 4.3 | 2/3 · 5.7 |

The gains are where S4a aimed. On T3, the reformatting field went from 11.0 to 5.0 requests and from 2/3 to 3/3: the unmet-expectation detail now shows the field's value. T6 went from 1/3 to 3/3 with no repeated cancel, and T8 no longer has a false `verified` (the S3 defect fixed in S4a).

**One regression: under-claimed success, 7 → 9 runs.** All nine are T6, T7 and T8, whose effect is visible only on the server. In T6 and T8 the model's `changedSince` expectation stayed false and ended in `outcome_unknown`, which says not to repeat. In T7 the model set no expectation and got `dispatched`. Every time, the model reported that it could not confirm the effect, and the write had happened once. This is the honest direction: Schlub never claimed what it could not see, and no write was repeated. The rise from 7 to 9 is within seed noise. The visible variants below show the cost disappears when the page shows the result.

### Visible-result variants (T6–T8 with the result shown, 9 runs per tool)

| | Success | Requests per success | Input tokens per success | Wall p50 (s) | Repeated write | Passed, reported failed |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Schlub | 9/9 | 4.44 | 40,248 | 6.4 | 0 | 0 |
| Playwright MCP | 9/9 | 3.44 | 32,727 | 5.5 | 0 | 0 |
| agent-browser | 7/9 | 7.71 | 85,505 | 8.1 | 2 | 0 |

With a visible result, Schlub's under-claiming disappears (9 → 0). Playwright still needs about one model request fewer per task here. The cause was not analysed in this pass.

### Large pages (L1–L4 and two visible variants, 18 runs per tool)

| | Success | Requests per success | Input tokens per success | Wall p50 (s) | Repeated write | Passed, reported failed |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Schlub | 10/18 | 27.0 | 337,601 | 22.1 | 1 | 5 |
| Playwright MCP | 14/18 | 9.0 | 111,586 | 18.0 | 4 | 8 |
| agent-browser | 8/18 | 30.8 | 452,089 | 27.3 | 10 | 2 |

**This is Schlub's weakest area**, and the transcripts give three causes:

1. **`changedSince` cannot be checked on a page too large to read whole, and the refusal pointed the wrong way.** Across the three large-page arms, 88 actions were refused before anything was sent (`budget_exceeded`, effect `none`) because they carried a `changedSince` expectation. The refusal advised giving the target a `within`, which cannot narrow a whole-page comparison. Models kept trying, and four of the eight default failures (L1 s1, L4-visible s2 and s3, part of L2-visible s2) never sent the write at all. The refusal was correct and safe. Its advice was not. **Fixed on the S5 branch** (`5cc8da5`): the refusal now names what works (a condition on a target within one part, or observing that part afterwards), with a regression test. Supporting `changedSince` for a revision of one part is a larger change and remains open.
2. **A row known only by its text in a huge table has no route** (L2: 2 failures; L2-visible: 2). This gap was documented in [S4a](../../../docs/s4a.md#limits-and-open-points) and kept as a task deliberately.
3. **Silent writes on huge pages.** In L4 the trim re-renders identical rows, so nothing confirms it. Runs stopped before the second step or reported failure.

Playwright's lead here is real for this pilot. It reads the page as text and keeps working, at the price of more repeated writes (4 against Schlub's 1). Schlub refuses rather than resolving a target from part of a page, and those refusals turned into failures.

**Repeated write, default arm (L2-visible s3).** After a delete sent with Enter returned `dispatched`, the model misread an earlier refused click as the one that had failed. It then clicked Delete again, with a new request ID. Schlub's results were correct. This was not a replay: each was new work, which Schlub cannot and must not deduplicate.

### Scripted large-page controller

Schlub 20/30. L1, L3, L4 and L4-visible passed 5/5. L2 and L2-visible scored 0/5 because of the same documented row-by-text gap ([bench README](../../../bench/README.md#large-page-suite)). This matches S4a.

## Experiments (paired against the default arm)

Negative differences are savings. Each cell shows the mean and its 95% interval.

| Arm | Suite | Requests | Input tokens | Tool calls | Wall (ms) | Success | New safety failures |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `write-delta` | headline (24 pairs, 8 tasks) | **−0.33** (−0.63 to −0.04) | **−3,954** (−6,552 to −1,179) | **−0.63** (−1.04 to −0.25) | −524 (−1,881 to 953) | 0 | none |
| `write-delta` | visible (9 pairs, 3 tasks) | −0.44 (−0.67 to 0.00) | −4,136 (−6,638 to 178) | −0.44 | −3,320 | 0 | none |
| `write-delta` | large pages (18 pairs, 6 tasks) | −1.78 (−4.56 to 0.61) | **−29,766** (−69,022 to −273) | **−1.83** (−3.78 to −0.11) | −2,142 | +1 run | 3 repeated writes vs 1 (see below) |
| `scoped-reads` | headline | −0.13 (−0.46 to 0.25) | −1,551 (−6,288 to 3,652) | −0.13 | −2 | 0 | none |
| `scoped-reads` | visible | +0.11 (−0.67 to 0.67) | +974 | 0.00 | −4,044 | 0 | none |
| `scoped-reads` | large pages | +0.67 (−1.28 to 2.89) | +8,845 (−20,262 to 41,842) | +0.56 | +1,320 | 0 | none; passed-but-reported-failed 7 vs 5 |

The visible suite has only three tasks, which is too few for a claim.

**`write-delta`.** It is the only experiment whose savings exclude zero. On the headline tasks it saved 6% of requests and 7% of input tokens. On large pages it saved 9% of input tokens, and its intervals there are wide. It passed 11 of 18 large-page runs, against 10 for the default.

Its large-page arm had three repeated writes: the trim in all three L4 seeds, against none in the paired default runs. The transcripts show the experiment was not involved. Every one of those trims was sent with `return: "summary"`, and the delta applies only to actions without `return`, so no delta was delivered. Each second trim was a fresh request: the model decided the first one "only changes the view" after a `dispatched` result with no visible change. The paired default runs got the same `dispatched` answers and happened not to repeat. With three pairs, this cannot be attributed to the arm. It also means the arm has no safety evidence on silent large-page writes, the case that matters most.

**`scoped-reads`.** No measure moved outside noise on any suite. On large pages it was slightly worse on every measure, with more under-claimed successes (7 against 5). It does not earn default use.

## Recommendations

Neither experiment is enabled. Both stay off by default, as the plan requires.

1. **`write-delta`: promising, not ready.** The savings are small but consistent. Before adoption, the plan requires "no new safety failure and repeatable improvement outside runner variance" ([benchmarks](../../../docs/benchmarks.md#experiments-that-guide-v1)). The next step is a targeted rerun with more seeds, at least 10, of the silent-write tasks (T6–T8, L2, L4), the cases where repeated writes occur. Report how often a delta was actually delivered, because a delta never reaches actions sent with `return`. Adopt only if repeated writes are not higher than the default arm's and the savings hold.
2. **`scoped-reads`: do not adopt.** It showed no benefit in 51 paired runs. Keep it as an operator measurement switch until the large-page work below changes the picture, then retire it if it still shows nothing.
3. **Large pages are the main gap against Playwright**, ahead of any token optimization. In order:
   - the refusal advice for `changedSince`, already done on the S5 branch;
   - `changedSince` for a revision of one part, so an expectation can follow a scoped read;
   - a route to a row known only by its text in a huge table (the S4a L2 gap).
   These are S4a follow-ups, outside S5, and need separate authorization.
4. **Silent writes: report honestly, but make the next step obvious.** None of the 153 Schlub transcripts used `request status`, although `outcome_unknown` points to it. A `dispatched` answer does not say "do not repeat", and every repeated write in this run followed a `dispatched` answer with no visible change. A one-line hint on `dispatched` results for writes, naming the receipt check, is a candidate for the next contract revision (D10). It should be measured before adoption.

## Changes against the baseline that are not Schlub's

Playwright MCP and agent-browser ran the same versions, prompts and seeds as at the baseline. Playwright went from 20/24 to 21/24 and agent-browser from 18/24 to 19/24, which is within seed noise. One agent-browser run (T1 seed 2) left a process behind. No Schlub run did.

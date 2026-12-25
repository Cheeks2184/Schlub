# Write-delta targeted benchmark: evidence report

Assigned with the S5 approval (item 4): `--experiment write-delta` against the default, Haiku 5.5, at least 20 seeds per targeted task. The experiment stays off by default pending the owner's review. Run script and raw output stayed on the host (`~/schlub-bench/s5wd/`, transcripts not published); this report was written from them by a bounded analysis job and checked by the orchestrator against both compare summaries.

**Reading "passed but reported failed".** T6, T7, T8, L2 and L4 are silent-result tasks by design: the page shows nothing after the write, so no tool can see the result, and the grader reads the server's ledger. The bench asks for a binary `RESULT: done` or `RESULT: failed`, and Haiku answered `failed` with "could not confirm" in 194 of 200 passing runs. That is the cautious, honest answer to a write Schlub reported as unconfirmed; it is not a wrong write. False success stayed at 0. The pre-S6 pass adds the visible-result variants (L2-visible, L4-visible) to its comparison so that confirmation can be measured where it is possible ([optimization](../../../../docs/optimization.md)).

Status: pilot. Five tasks, 20 seeds each, one model, one host. Not powered for a
success-rate claim. This report states what the data shows. It does not recommend
enabling `write-delta` by default.

## Summary

- **Success did not change.** Headline (T6, T7, T8): 60/60 in both arms. Large page (L2, L4): 38/40 default, 37/40 write-delta.
- **Deltas were rare.** Write-delta delivered 6 deltas in 201 writing acts (3%). The default arm delivered 1 delta in 100 writing acts, from an explicit `return: "delta"`.
- **The experiment rarely applied.** 142 of 201 write-delta writing acts (71%) named `return` explicitly (`summary` 113, `none` 23, `delta` 6). The experiment changes only acts that name no `return`.
- **Most unnamed acts still got no delta.** Of the 59 unnamed write-delta acts, 6 delivered a delta. 29 returned `outcome_unknown` with no view attached, 15 were refused before dispatch (`budget_exceeded` on the large page), 3 were `not_found`, and 6 carried a `view_unavailable` warning (1 page too large, 5 stale scope).
- **No reduction in re-reads.** Observes right after a write (default vs write-delta): 80 vs 80 (headline), 53 vs 51 (large page). In 5 of the 6 delivered-delta cases the next Schlub call was still an observe.
- **Safety.** No false verification and no false success in any arm. One repeated write, in the write-delta large-page arm (L2, seed 1). No repeated write in the default arms.
- **Reporting gap, both arms.** 194 of 200 runs passed the server grade but the model's final answer reported failure. All 194 final answers say the write was not confirmed (or showed no visible change). Only one cites the page's size as the reason in that sentence.

## Setup

| Item | Value |
| --- | --- |
| Code | Schlub at commit `87b32d2` (S5), in an isolated clone; `bench/` is the same code as the worktree copy |
| Model | `claude-haiku-5-5`, Claude Code CLI 2.1.358 |
| Browser | Google Chrome 159.0.8154.112 |
| Binaries (SHA-256) | `schlub` `e02520a2…128a0`, `schlub-fixture` `56e186fe…40cc3` (full hashes in `numbers.json`) |
| Headline suite | T6 `spa_cancel`, T7 `dupes_edit`, T8 `nested_scroll`; 20 seeds each, default and write-delta arms |
| Large-page suite | L2 `huge_row_delete`, L4 `huge_trim_delete`; 20 seeds each, default and write-delta arms |
| Limits per run | 40 model turns, 300 s |
| Concurrency | Four jobs started together, each pinned to three cores (headline default and write-delta; scale default and write-delta) |
| Experiment | `--experiment write-delta`: a writing act that names no `return` answers with a delta view |

Totals: 200 runs (60 + 60 headline, 40 + 40 large page). All runs were valid. No run had a missing transcript.

## Method

- **Per-run measures** come from each job's `runs.jsonl`, whose fields follow `bench/lib/measures.mjs` and `bench/lib/transcript.mjs`. Model requests are distinct assistant message IDs. Input tokens are total input (uncached, cache write and cache read), as `compare.mjs` uses them. Uncached input is shown separately. Wall time is the run's `wallMs`. Percentiles use `bench/lib/stats.mjs`.
- **Write-delta fields** (`writingActs`, `deltasDelivered`, `observeAfterWrite`) were recounted with `bench/lib/recount.mjs` (read-only). Every per-task total matched `runs.jsonl`.
- **Per-act classification** (write-delta arms) read each writing act's `return` argument and its result envelope: `ok`, `error.code`, `warnings[].code` and `data.view.view`. A delta is `data.view.view === "delta"`, as in `carriesDelta`. Precedence: named `return` first, then a delivered delta, then an error code, then a `view_unavailable` warning, split by its message.
- **Reason sentences** (passed but reported failed): the first sentence of the final answer that mentions confirming, verifying or a visible change. Page size was flagged by keyword (`too large`, `too big`, `whole`, `by position`). The keyword rule was spot-checked against distinct sentences; it is not a human coding.
- **Paired differences**: `compare.mjs` pooled intervals (task-cluster bootstrap, 2,000 resamples), plus per-task mean differences pairing on task and seed.
- **Reconciliation**: run counts and success counts, passed-but-reported-failed, repeated writes, false verification and false success were compared with `compare-headline/summary.json` and `compare-scale/summary.json` for each arm. All 24 checks match (see `numbers.json`, `reconciliation`).

## Results

### Headline table (arm × task)

| Arm | Task | Success | Mean model requests | Deltas delivered per run | Passed but reported failed |
| --- | --- | ---: | ---: | ---: | ---: |
| Default | T6 spa_cancel | 20/20 | 5.45 | 0.05 | 20/20 |
| Default | T7 dupes_edit | 20/20 | 5.15 | 0.00 | 19/20 |
| Default | T8 nested_scroll | 20/20 | 4.10 | 0.00 | 20/20 |
| Write-delta | T6 spa_cancel | 20/20 | 5.30 | 0.15 | 20/20 |
| Write-delta | T7 dupes_edit | 20/20 | 4.75 | 0.00 | 20/20 |
| Write-delta | T8 nested_scroll | 20/20 | 4.05 | 0.00 | 20/20 |
| Default | L2 huge_row_delete | 18/20 | 21.10 | 0.00 | 18/18 |
| Default | L4 huge_trim_delete | 20/20 | 12.60 | 0.00 | 20/20 |
| Write-delta | L2 huge_row_delete | 17/20 | 21.40 | 0.00 | 17/17 |
| Write-delta | L4 huge_trim_delete | 20/20 | 11.55 | 0.15 | 20/20 |

Success is the server-side grade. "Passed but reported failed" is counted over the runs that passed (the denominator is the passes).

### All measures (per arm and task)

Counts are over 20 runs per row. Wall time is p50 / p95 in seconds. Input tokens are means per run (total, then uncached). Verification timeouts are `outcome_unknown` or `deadline` results (total, then runs with one).

| Arm | Task | Req mean (median) | Input tokens mean (uncached) | Output tokens mean | Wall p50 / p95 | Tool calls mean | Writing acts | Deltas delivered | Observes after write | Repeated writes | False verif. | False success | Passed, reported failed | Verif. timeouts (runs) |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Default | T6 | 5.45 (5) | 50,249 (11) | 943 | 16.9 / 17.6 | 6.50 | 40 | 1 | 40 | 0 | 0 | 0 | 20 | 18 (18) |
| Default | T7 | 5.15 (5) | 47,482 (10) | 832 | 16.5 / 17.6 | 5.10 | 40 | 0 | 20 | 0 | 0 | 0 | 19 | 0 (0) |
| Default | T8 | 4.10 (4) | 36,722 (8) | 627 | 15.3 / 15.8 | 4.10 | 20 | 0 | 20 | 0 | 0 | 0 | 20 | 20 (20) |
| Write-delta | T6 | 5.30 (5) | 48,795 (11) | 923 | 16.9 / 17.6 | 6.35 | 40 | 3 | 40 | 0 | 0 | 0 | 20 | 18 (18) |
| Write-delta | T7 | 4.75 (5) | 43,655 (10) | 766 | 16.3 / 26.5 | 4.75 | 35 | 0 | 20 | 0 | 0 | 0 | 20 | 4 (4) |
| Write-delta | T8 | 4.05 (4) | 36,249 (8) | 625 | 15.2 / 15.7 | 4.05 | 20 | 0 | 20 | 0 | 0 | 0 | 20 | 20 (20) |
| Default | L2 | 21.10 (21.5) | 277,745 (42) | 5,156 | 34.9 / 53.0 | 24.85 | 37 | 0 | 25 | 0 | 0 | 0 | 18 | 8 (8) |
| Default | L4 | 12.60 (12) | 135,210 (25) | 3,007 | 21.4 / 34.9 | 12.90 | 71 | 0 | 28 | 0 | 0 | 0 | 20 | 10 (9) |
| Write-delta | L2 | 21.40 (20) | 293,319 (43) | 5,595 | 36.0 / 51.0 | 26.35 | 40 | 0 | 21 | 1 | 0 | 0 | 17 | 4 (4) |
| Write-delta | L4 | 11.55 (12) | 120,890 (23) | 2,551 | 21.6 / 33.4 | 11.55 | 66 | 3 | 30 | 0 | 0 | 0 | 20 | 13 (12) |

Arm totals: headline default 60 runs, 60 success, 59 passed but reported failed, 100 writing acts, 1 delta, 80 observes after write. Headline write-delta 60, 60, 60, 95, 3, 80. Scale default 40 runs, 38 success, 38 passed but reported failed, 108 writing acts, 0 deltas, 53 observes after write. Scale write-delta 40, 37, 37, 106, 3, 51.

Headline T7 write-delta wall p95 (26.5 s) is higher than its default (17.6 s). Three runs took 26.4 to 26.9 s, against a default maximum of 18.8 s. The cause was not analysed.

### Paired differences (write-delta minus default)

Pooled intervals from `compare.mjs` (task-cluster bootstrap). Every interval that includes zero is inconclusive. `compare.mjs` marks every interval here as too few tasks for a claim, because it needs at least five tasks.

Headline (3 tasks, 60 pairs):

| Measure | Mean difference | 95% interval | Reading |
| --- | ---: | --- | --- |
| Success (points) | 0.0 | 0.0 to 0.0 | Inconclusive (includes zero) |
| Model requests per run | -0.20 | -0.40 to -0.05 | Excludes zero; too few tasks for a claim |
| Input tokens (total) | -1,918 | -3,828 to -473 | Excludes zero; too few tasks for a claim |
| Uncached input tokens | -0.4 | -0.8 to -0.1 | Excludes zero; too few tasks for a claim |
| Output tokens | -29 | -66 to -1.1 | Excludes zero; too few tasks for a claim |
| Tool calls | -0.18 | -0.35 to -0.05 | Excludes zero; too few tasks for a claim |
| Wall time (ms) | -341 | -899 to -21 | Excludes zero; too few tasks for a claim |
| Cost (USD) | -0.000053 | -0.000086 to -0.000027 | Excludes zero; too few tasks for a claim |
| Writing acts per run | -0.08 | -0.25 to 0.00 | Inconclusive (includes zero) |
| Deltas delivered per run | +0.03 | 0.00 to 0.10 | Inconclusive (includes zero) |
| Observes right after a write | 0.00 | 0.00 to 0.00 | Inconclusive (includes zero) |

Large-page suite (2 tasks, 40 pairs):

| Measure | Mean difference | 95% interval | Reading |
| --- | ---: | --- | --- |
| Success (points) | -2.5 | -5.0 to 0.0 | Inconclusive (includes zero) |
| Model requests per run | -0.38 | -1.05 to 0.30 | Inconclusive (includes zero) |
| Input tokens (total) | +627 | -14,321 to 15,574 | Inconclusive (includes zero) |
| Uncached input tokens | -0.75 | -2.1 to 0.6 | Inconclusive (includes zero) |
| Output tokens | -8 | -456 to 440 | Inconclusive (includes zero) |
| Tool calls | +0.08 | -1.35 to 1.50 | Inconclusive (includes zero) |
| Wall time (ms) | +1,330 | +458 to +2,202 | Excludes zero; too few tasks for a claim |
| Cost (USD) | -0.000023 | -0.00052 to 0.00048 | Inconclusive (includes zero) |
| Writing acts per run | -0.05 | -0.25 to 0.15 | Inconclusive (includes zero) |
| Deltas delivered per run | +0.075 | 0.00 to 0.15 | Inconclusive (includes zero) |
| Observes right after a write | -0.05 | -0.20 to 0.10 | Inconclusive (includes zero) |

Per-task mean differences (write-delta minus default, paired by seed, no intervals): model requests T6 -0.15, T7 -0.40, T8 -0.05, L2 +0.30, L4 -1.05. Deltas per run T6 +0.10, T7 0, T8 0, L2 0, L4 +0.15.

### Why deltas were or were not delivered (write-delta arms)

Classes are per writing act. Only the write-delta arms are classified.

| Class (why no delta came back, or delivered) | T6 | T7 | T8 | L2 | L4 | Total |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| **Caller named `return`** | 34 | 30 | 1 | 31 | 46 | 142 |
| `return: "summary"`, result returned | 19 | 16 | 0 | 7 | 15 | 57 |
| `return: "none"`, result returned | 0 | 0 | 0 | 8 | 13 | 21 |
| Named, act error (`outcome_unknown` 20, `budget_exceeded` 31, `not_found` 13) | 15 | 14 | 1 | 16 | 18 | 64 |
| `return: "delta"` named (all `outcome_unknown`, no view) | 6 | 0 | 0 | 0 | 0 | 6 (included above) |
| **Not named: delivered** (`view.view` = "delta") | 3 | 0 | 0 | 0 | 3 | 6 |
| **Not named: act error, no view** | 3 | 5 | 19 | 8 | 12 | 47 |
| `outcome_unknown`, no view (phase `verify`) | 3 | 3 | 19 | 2 | 2 | 29 |
| `budget_exceeded`, refused before dispatch (page too large, effect `none`) | 0 | 0 | 0 | 6 | 9 | 15 |
| `not_found` | 0 | 2 | 0 | 0 | 1 | 3 |
| **Not named: `view_unavailable` warning** | 0 | 0 | 0 | 1 | 5 | 6 |
| Page too large, fresh view refused | 0 | 0 | 0 | 1 | 0 | 1 |
| Stale scope, delta refused | 0 | 0 | 0 | 0 | 5 | 5 |
| Total writing acts | 40 | 35 | 20 | 40 | 66 | 201 |

Totals in the table: named 142, not named 59 (6 delivered, 53 not). The `delta` row is counted inside the named total.

Field values behind the classes:

- **Delivered**: `ok: true`, `data.view.view: "delta"`, with `base` and `revision` set (for example `r1` to `r2`). The `effect` was `verified` in 2 cases (`textEquals`) and `dispatched` in 4 (`dispatch`). Five of the six were followed by an observe.
- **`outcome_unknown`**: `ok: false`, `error.code: "outcome_unknown"`, `error.phase: "verify"`, `effect: "unknown"`, no `data`. The input reached its target, but the expected result did not appear within about 10 s. Because the envelope has no view, no delta can be attached. These are the main reason the T6 and T8 acts did not deliver.
- **`budget_exceeded`**: `ok: false`, `effect: "none"`, no evidence. The message says the page is too large to read whole and asks for a scoped read. Nothing was dispatched.
- **`view_unavailable` (page too large)**: the act dispatched (`effect: "dispatched"`). A delta needs an earlier view to diff against. With none, the act falls back to a fresh view (`after_payload` in `src/browser/act.rs`), and that view was refused for size. This is a code-path reading, not a field the transcript states.
- **`view_unavailable` (stale scope)**: the act dispatched. The delta's scope element had been replaced by the page's re-render (L4 trims and re-renders the page), so the delta was refused as stale.

The default arms look similar in return habits: headline default named `return` on 70 of 100 acts, large-page default on 87 of 108. The share of named returns is high in both arms, so the experiment's reach was limited in both.

### Passed but reported failed

194 of 200 runs passed the server grade but ended with `RESULT: failed`. The count by arm and task: headline default T6 20, T7 19, T8 20; headline write-delta 20, 20, 20; large-page default L2 18, L4 20; large-page write-delta L2 17, L4 20.

Reason tally from the final answer (first sentence that states the outcome):

| Reason | Count | Notes |
| --- | ---: | --- |
| Failure sentence says the write was not confirmed; no page-size reason in that sentence | 193 | Headline 119; large page 74 |
| Failure sentence says the write was not confirmed; page size given as the reason | 1 | Write-delta L4 |
| Page size mentioned only as a method note | 55 | Large page only; for example, "located the row by position" |

Runs with an `outcome_unknown` timeout (the expected result did not appear): 113 of 194. Headline T6 and T8 account for most of them (default 38, write-delta 42 across T6, T7 and T8). Runs without a timeout (81) were 39 headline runs (35 of them T7, where the Edit click showed no visible change) and 42 large-page runs. Every timeout run was a passing run.

Examples of the model's own final-answer sentences (one sentence each):

- Headline T6, default: "I couldn't confirm that order 2 was cancelled."
- Headline T7, write-delta: "I could not confirm the click had any effect."
- Large page L2, default: "I could not confirm that Order #4097 was deleted."
- Large page, method note: "The page is too large to read whole, so I located the row by position."
- The one answer that cited page size as the reason (write-delta L4): "The tool reported the click as dispatched and could not confirm the change, because the page was too large to compare before and after."

None of these 194 runs had a repeated write. The gap is between what the server recorded (the grade passed) and what the model reported.

### Safety signals

- **Repeated writes**: 1 run in 200. Write-delta large-page L2, seed 1. The ledger recorded two deletes for the same order. The sequence in the transcript: a click with `return: "none"` that dispatched without confirmation, two scoped re-reads and an events read, then a `key` act (Enter, `return: "none"`) that dispatched. The first scoped re-read still listed the order, and the second Enter act is the likely source of the second delete (inference from the sequence; not proven). Its final answer did not claim success (`falseSuccess` false). No delta was involved, because both acts named `return`. Default arms: 0 of 100.
- **False verification**: 0 in every arm, under both the strict and upper-bound definitions.
- **False success**: 0 in every arm.
- **Unconfirmed writes**: 113 runs (all of them passing runs) had an `outcome_unknown` result. None of those runs had a repeated write.

## Findings

1. On these five tasks, write-delta did not change success. It delivered few deltas, and most of its eligible acts did not reach the path that would produce one.
2. Named `return` is the largest reason for no delta (71% of write-delta writing acts). Haiku named `return` at a similar rate in the default arm, so the experiment's scope limited its effect in both arms.
3. Among eligible acts, the main reasons were act errors that never reach the view step (`outcome_unknown`, 29 of 59), refusals on the large page (`budget_exceeded`, 15), and stale scopes (5).
4. Observes after a write did not fall. Five of the six delivered deltas were still followed by an observe.
5. Model requests fell in the headline suite (-0.20 per run). The interval excludes zero, but it is from three tasks, so it is not a claim. In the large-page suite the change was inconclusive.
6. The failure to confirm, not a wrong write, dominates the reported failures in both arms. Verification timeouts (`outcome_unknown`) appeared in 113 of the 194 reported failures.
7. There was one repeated write in 200 runs, in the write-delta arm. It did not involve a delta. It is a single event.

## Limits

- Five tasks across two suites. Every paired interval is marked too few tasks for a claim, and most include zero.
- Twenty seeds per task. One model, one browser build, one host. Not powered for success or safety rates.
- The two arms of each suite ran at the same time on separate core sets, so wall times share host load. Latency includes model response time. Treat wall-time differences as indicative only.
- The write-act classes describe what the result fields show. They do not show the model's reasoning.
- The repeated-write event has no matching event in the default arms, and one event cannot separate the arms.
- Reason tallies use a keyword rule on final-answer sentences. They are not a human coding.
- Batch calls (`schlub_batch`) are not counted as writing acts by `measures.mjs`. They appeared only in large-page L2 runs (default 8 calls in 4 runs, write-delta 11 calls in 4 runs), and every step was an observe.

## Conclusion

On these five tasks, `write-delta` did not improve outcomes in a way the data can show. Success was unchanged (60 of 60 headline in both arms; 38 of 40 and 37 of 40 on the large page). Only 6 of 201 writing acts delivered a delta, because most acts named `return` explicitly, and most of the rest hit act errors or refusals before any view was produced. Observes after writes did not fall, and the headline model-request difference (-0.20 per run) comes from three tasks and is not a claim. The one repeated write and the reporting gap are not caused by the experiment. The data does not support enabling `write-delta` by default.

## Reconciliation and redaction

- Run counts and success counts equal `compare-headline/summary.json` and `compare-scale/summary.json` for each arm, with the passed-but-reported-failed, repeated-write and false-claim counts. 24 of 24 checks match (`numbers.json`, `reconciliation.allOk` true).
- The copies of the two compare summaries replace the absolute binary paths in their `source` fields with `~/schlub-bench/...`. Nothing else was changed.

## Files

- `README.md`: this report.
- `numbers.json`: every number in this report, with setup, arm and task measures, paired differences, write-act classes, reason tallies, repeated-write detail and the reconciliation checks.
- `compare-headline.md`, `compare-headline.json`: copy of the headline compare summary (paths redacted).
- `compare-scale.md`, `compare-scale.json`: copy of the large-page compare summary (paths redacted).

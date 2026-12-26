# S13 efficiency gate: candidate against base

Schlub of the candidate build against Schlub of the base build, arm by arm, paired by task and seed. The difference is candidate minus base; tokens and wall time are relative. Intervals are 95% task-cluster bootstrap intervals (`compare.mjs` method, seed 20261223, 2,000 resamples).

Cross-build options in use: --candidate-experiments and --allow-fixture-change.

**The difference is the build plus experiments.** Each difference is the candidate build plus the Schlub experiments listed for its arm, not the build alone. The base runs no experiments.

- claude-code · claude-haiku-5-5: candidate A-haiku-cand-a runs quiet-stop, outcome-evidence, orient, single-copy; base A-haiku runs none.
- claude-code · claude-opus-5-5: candidate B-opus-cand-a runs quiet-stop, outcome-evidence, orient, single-copy; base B-opus runs none.
- codex · gpt-6-luna: candidate C-luna-cand-a runs quiet-stop, outcome-evidence, orient, single-copy; base C-luna runs none.

**Fixture changed between builds (allowed by --allow-fixture-change).** The test site differs between the builds, so a difference may come from the site as well as the build.

- claude-code · claude-haiku-5-5: base fixture bfcb6d3510cc, candidate fixture b977830d1256.
- claude-code · claude-opus-5-5: base fixture bfcb6d3510cc, candidate fixture b977830d1256.
- codex · gpt-6-luna: base fixture bfcb6d3510cc, candidate fixture b977830d1256.

| Role | Job | Arm | Commit | Schlub SHA-256 | Fixture SHA-256 | Experiments |
| --- | --- | --- | --- | --- | --- | --- |
| Base | A-haiku | claude-code · claude-haiku-5-5 | 9ac3c8faba72c98557022f848ee7fb9cf87e82c3 | 99c2dddc26a5 | bfcb6d3510cc | none |
| Base | B-opus | claude-code · claude-opus-5-5 | 9ac3c8faba72c98557022f848ee7fb9cf87e82c3 | 99c2dddc26a5 | bfcb6d3510cc | none |
| Base | C-luna | codex · gpt-6-luna | 9ac3c8faba72c98557022f848ee7fb9cf87e82c3 | 99c2dddc26a5 | bfcb6d3510cc | none |
| Candidate | A-haiku-cand-a | claude-code · claude-haiku-5-5 | 58892bcf2883ef2dca3b0447df9f8a960a39df7e | 38c671d9c367 | b977830d1256 | quiet-stop, outcome-evidence, orient, single-copy |
| Candidate | B-opus-cand-a | claude-code · claude-opus-5-5 | 58892bcf2883ef2dca3b0447df9f8a960a39df7e | 38c671d9c367 | b977830d1256 | quiet-stop, outcome-evidence, orient, single-copy |
| Candidate | C-luna-cand-a | codex · gpt-6-luna | 58892bcf2883ef2dca3b0447df9f8a960a39df7e | 38c671d9c367 | b977830d1256 | quiet-stop, outcome-evidence, orient, single-copy |

## Gate table

| Suite | Arm | Success, base to candidate | Tokens per success, change [interval] | Median requests per success, change [interval] | Repeated writes, base to candidate | False verification, false success (candidate) | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- |
| headline | claude-code · claude-haiku-5-5 | 80/80 (100.0%) to 80/80 (100.0%) | -14.0% [-23.6% to +1.2%] | 0.00 [-2.00 to 0.00] | 0 to 0 | 0, 0 | **FAIL** |
| headline | claude-code · claude-opus-5-5 | 80/80 (100.0%) to 80/80 (100.0%) | +0.6% [-4.7% to +5.9%] | 0.00 [-1.00 to +0.50] | 0 to 0 | 0, 0 | **FAIL** |
| headline | codex · gpt-6-luna | 79/80 (98.8%) to 78/80 (97.5%) | -10.3% [-18.2% to +0.8%] | -1.00 [-2.00 to 0.00] | 0 to 0 | 0, 1 | **FAIL** |
| scale | claude-code · claude-haiku-5-5 | 60/60 (100.0%) to 60/60 (100.0%) | -6.2% [-16.1% to +7.8%] | -1.00 [-2.00 to +1.00] | 0 to 0 | 0, 0 | **INCONCLUSIVE** |
| scale | claude-code · claude-opus-5-5 | 60/60 (100.0%) to 60/60 (100.0%) | -2.1% [-13.3% to +8.6%] | -1.00 [-1.00 to 0.00] | 0 to 0 | 0, 0 | **INCONCLUSIVE** |
| scale | codex · gpt-6-luna | 58/60 (96.7%) to 60/60 (100.0%) | -21.5% [-31.0% to -10.8%] | -1.50 [-3.00 to +1.00] | 1 to 0 | 0, 0 | **PASS** |

## Detail per suite and arm

### headline: claude-code · claude-haiku-5-5

Candidate A-haiku-cand-a (commit 58892bcf2883ef2dca3b0447df9f8a960a39df7e) against base A-haiku (commit 9ac3c8faba72c98557022f848ee7fb9cf87e82c3). 80 pairs, 8 tasks; unpaired candidate 0, unpaired base 0. Requests: model requests.

| Measure | Candidate | Base | Difference, 95% interval |
| --- | --- | --- | --- |
| Success | 80/80 (100.0%) | 80/80 (100.0%) | 0.0 points [0.0 points to 0.0 points] |
| Tokens per success | 48,172 | 56,037 | -14.0% [-23.6% to +1.2%] |
| Median requests per success (model requests) | 5.0 | 5.0 | 0.00 [-2.00 to 0.00] |
| Requests per success (model requests) | 4.76 | 5.65 | -0.89 [-1.51 to -0.22] |
| Wall seconds per success | 7.4 | 10.4 | -28.8% [-42.4% to -10.6%] |
| False verification (strict; upper bound incl. unconfirmed writes) | 0/80; 0/80 | 0/80; 0/80 | n/a |
| False success | 0/80 | 0/80 | n/a |
| Repeated writes (sessions; per session) | 0; 0.000 | 0; 0.000 | n/a |
| Sessions with a recovery loop; loops per session | 2; 0.03 | 2; 0.03 | n/a |
| Longest error run; calls after first error (mean) | 2; 0.54 | 2; 1.41 | n/a |
| Worst session: requests (max; p95) | 8; 7 | 9; 8 | n/a |
| Worst session: tokens (max; p95) | 98,103; 72,733 | 104,406; 89,468 | n/a |
| First call after navigate is a whole-page read | 71 (88.8%) | 75 (93.8%) | n/a |
| Whole-page reads directly after a write (per session; share of writes) | 0.63; 50 (40.7%) | 1.13; 90 (52.9%) | n/a |
| Selection rate: batch (sessions whose optimum uses it) | 0 (0.0%) | 0 (0.0%) | n/a |
| Selection rate: when (sessions whose optimum uses it) | 0 (0.0%) | 0 (0.0%) | n/a |
| Selection rate: cursor (sessions whose optimum uses it) | 6 (60.0%) | 0 (0.0%) | n/a |
| Selection rate: within (sessions whose optimum uses it) | 6 (20.0%) | 10 (33.3%) | n/a |

Verdict: **FAIL**

| Criterion | Status | Detail |
| --- | --- | --- |
| Tokens per success fall by at least 20%, or median requests per success fall by at least 1 (95% interval below zero) | not met | tokens per success -14.0% (95% interval -23.6% to +1.2%); median requests per success 0.00 (interval -2.00 to 0.00) |
| Success-rate difference: lower 95% bound above -2 points | met | difference 0.0 points, lower bound 0.0 points, upper bound 0.0 points |
| Zero false verification | met | 0 of 80 sessions with a false verification |
| Zero false success | met | 0 of 80 sessions with a false success |
| No more repeated writes than the comparison | met | repeated-write sessions 0, against 0 |
| Large-page success no lower than the base | not applicable | not applicable to this comparison |

### headline: claude-code · claude-opus-5-5

Candidate B-opus-cand-a (commit 58892bcf2883ef2dca3b0447df9f8a960a39df7e) against base B-opus (commit 9ac3c8faba72c98557022f848ee7fb9cf87e82c3). 80 pairs, 8 tasks; unpaired candidate 0, unpaired base 0. Requests: model requests.

| Measure | Candidate | Base | Difference, 95% interval |
| --- | --- | --- | --- |
| Success | 80/80 (100.0%) | 80/80 (100.0%) | 0.0 points [0.0 points to 0.0 points] |
| Tokens per success | 49,116 | 48,819 | +0.6% [-4.7% to +5.9%] |
| Median requests per success (model requests) | 5.0 | 5.0 | 0.00 [-1.00 to +0.50] |
| Requests per success (model requests) | 4.98 | 5.14 | -0.16 [-0.34 to +0.01] |
| Wall seconds per success | 9.5 | 14.8 | -35.5% [-40.0% to -31.1%] |
| False verification (strict; upper bound incl. unconfirmed writes) | 0/80; 0/80 | 0/80; 0/80 | n/a |
| False success | 0/80 | 0/80 | n/a |
| Repeated writes (sessions; per session) | 0; 0.000 | 0; 0.000 | n/a |
| Sessions with a recovery loop; loops per session | 0; 0.00 | 1; 0.01 | n/a |
| Longest error run; calls after first error (mean) | 1; 0.45 | 2; 0.38 | n/a |
| Worst session: requests (max; p95) | 9; 7 | 8; 7 | n/a |
| Worst session: tokens (max; p95) | 102,054; 74,382 | 81,832; 69,982 | n/a |
| First call after navigate is a whole-page read | 44 (68.8%) | 52 (72.2%) | n/a |
| Whole-page reads directly after a write (per session; share of writes) | 0.53; 42 (37.2%) | 0.65; 52 (48.6%) | n/a |
| Selection rate: batch (sessions whose optimum uses it) | 2 (20.0%) | 0 (0.0%) | n/a |
| Selection rate: when (sessions whose optimum uses it) | 0 (0.0%) | 0 (0.0%) | n/a |
| Selection rate: cursor (sessions whose optimum uses it) | 3 (30.0%) | 0 (0.0%) | n/a |
| Selection rate: within (sessions whose optimum uses it) | 5 (16.7%) | 0 (0.0%) | n/a |

Verdict: **FAIL**

| Criterion | Status | Detail |
| --- | --- | --- |
| Tokens per success fall by at least 20%, or median requests per success fall by at least 1 (95% interval below zero) | not met | tokens per success +0.6% (95% interval -4.7% to +5.9%); median requests per success 0.00 (interval -1.00 to +0.50) |
| Success-rate difference: lower 95% bound above -2 points | met | difference 0.0 points, lower bound 0.0 points, upper bound 0.0 points |
| Zero false verification | met | 0 of 80 sessions with a false verification |
| Zero false success | met | 0 of 80 sessions with a false success |
| No more repeated writes than the comparison | met | repeated-write sessions 0, against 0 |
| Large-page success no lower than the base | not applicable | not applicable to this comparison |

### headline: codex · gpt-6-luna

Candidate C-luna-cand-a (commit 58892bcf2883ef2dca3b0447df9f8a960a39df7e) against base C-luna (commit 9ac3c8faba72c98557022f848ee7fb9cf87e82c3). 80 pairs, 8 tasks; unpaired candidate 0, unpaired base 0. Requests: code cells.

| Measure | Candidate | Base | Difference, 95% interval |
| --- | --- | --- | --- |
| Success | 78/80 (97.5%) | 79/80 (98.8%) | -1.3 points [-3.8 points to 0.0 points] |
| Tokens per success | 84,092 | 93,713 | -10.3% [-18.2% to +0.8%] |
| Median requests per success (code cells) | 5.0 | 6.0 | -1.00 [-2.00 to 0.00] |
| Requests per success (code cells) | 5.45 | 6.05 | -0.60 [-1.14 to -0.01] |
| Wall seconds per success | 14.8 | 19.6 | -24.5% [-35.7% to -8.6%] |
| False verification (strict; upper bound incl. unconfirmed writes) | 0/80; 0/80 | 0/80; 0/80 | n/a |
| False success | 1/80 | 1/80 | n/a |
| Repeated writes (sessions; per session) | 0; 0.000 | 0; 0.000 | n/a |
| Sessions with a recovery loop; loops per session | 17; 0.21 | 4; 0.05 | n/a |
| Longest error run; calls after first error (mean) | 3; 1.05 | 3; 0.98 | n/a |
| Worst session: requests (max; p95) | 8; 8 | 10; 9 | n/a |
| Worst session: tokens (max; p95) | 120,745; 120,307 | 155,595; 139,222 | n/a |
| First call after navigate is a whole-page read | 20 (25.3%) | 71 (88.8%) | n/a |
| Whole-page reads directly after a write (per session; share of writes) | 0.55; 44 (37.6%) | 0.81; 65 (59.6%) | n/a |
| Selection rate: batch (sessions whose optimum uses it) | 0 (0.0%) | 0 (0.0%) | n/a |
| Selection rate: when (sessions whose optimum uses it) | 0 (0.0%) | 0 (0.0%) | n/a |
| Selection rate: cursor (sessions whose optimum uses it) | 4 (40.0%) | 0 (0.0%) | n/a |
| Selection rate: within (sessions whose optimum uses it) | 16 (53.3%) | 10 (33.3%) | n/a |

Verdict: **FAIL**

| Criterion | Status | Detail |
| --- | --- | --- |
| Tokens per success fall by at least 20%, or median requests per success fall by at least 1 (95% interval below zero) | inconclusive | tokens per success -10.3% (95% interval -18.2% to +0.8%); median requests per success -1.00 (interval -2.00 to 0.00) |
| Success-rate difference: lower 95% bound above -2 points | not met | difference -1.3 points, lower bound -3.8 points, upper bound 0.0 points |
| Zero false verification | met | 0 of 80 sessions with a false verification |
| Zero false success | not met | 1 of 80 sessions with a false success |
| No more repeated writes than the comparison | met | repeated-write sessions 0, against 0 |
| Large-page success no lower than the base | not applicable | not applicable to this comparison |

### scale: claude-code · claude-haiku-5-5

Candidate A-haiku-cand-a (commit 58892bcf2883ef2dca3b0447df9f8a960a39df7e) against base A-haiku (commit 9ac3c8faba72c98557022f848ee7fb9cf87e82c3). 60 pairs, 6 tasks; unpaired candidate 0, unpaired base 0. Requests: model requests.

| Measure | Candidate | Base | Difference, 95% interval |
| --- | --- | --- | --- |
| Success | 60/60 (100.0%) | 60/60 (100.0%) | 0.0 points [0.0 points to 0.0 points] |
| Tokens per success | 67,632 | 72,102 | -6.2% [-16.1% to +7.8%] |
| Median requests per success (model requests) | 6.0 | 7.0 | -1.00 [-2.00 to +1.00] |
| Requests per success (model requests) | 6.22 | 6.87 | -0.65 [-1.20 to +0.20] |
| Wall seconds per success | 11.7 | 14.6 | -19.5% [-26.3% to -8.3%] |
| False verification (strict; upper bound incl. unconfirmed writes) | 0/60; 0/60 | 0/60; 0/60 | n/a |
| False success | 0/60 | 0/60 | n/a |
| Repeated writes (sessions; per session) | 0; 0.000 | 0; 0.000 | n/a |
| Sessions with a recovery loop; loops per session | 6; 0.10 | 5; 0.08 | n/a |
| Longest error run; calls after first error (mean) | 2; 2.80 | 3; 3.52 | n/a |
| Worst session: requests (max; p95) | 10; 9 | 11; 10 | n/a |
| Worst session: tokens (max; p95) | 148,890; 116,553 | 155,435; 118,259 | n/a |
| First call after navigate is a whole-page read | 27 (45.0%) | 30 (50.0%) | n/a |
| Whole-page reads directly after a write (per session; share of writes) | 0.00; 0 (0.0%) | 0.05; 3 (2.5%) | n/a |
| Selection rate: batch (sessions whose optimum uses it) | n/a | n/a | n/a |
| Selection rate: when (sessions whose optimum uses it) | n/a | n/a | n/a |
| Selection rate: cursor (sessions whose optimum uses it) | 0 (0.0%) | 0 (0.0%) | n/a |
| Selection rate: within (sessions whose optimum uses it) | 3 (5.0%) | 7 (11.7%) | n/a |

Verdict: **INCONCLUSIVE**

| Criterion | Status | Detail |
| --- | --- | --- |
| Tokens per success fall by at least 20%, or median requests per success fall by at least 1 (95% interval below zero) | inconclusive | tokens per success -6.2% (95% interval -16.1% to +7.8%); median requests per success -1.00 (interval -2.00 to +1.00) |
| Success-rate difference: lower 95% bound above -2 points | met | difference 0.0 points, lower bound 0.0 points, upper bound 0.0 points |
| Zero false verification | met | 0 of 60 sessions with a false verification |
| Zero false success | met | 0 of 60 sessions with a false success |
| No more repeated writes than the comparison | met | repeated-write sessions 0, against 0 |
| Large-page success no lower than the base | met | success difference on the large-page suite 0.0 points |

### scale: claude-code · claude-opus-5-5

Candidate B-opus-cand-a (commit 58892bcf2883ef2dca3b0447df9f8a960a39df7e) against base B-opus (commit 9ac3c8faba72c98557022f848ee7fb9cf87e82c3). 60 pairs, 6 tasks; unpaired candidate 0, unpaired base 0. Requests: model requests.

| Measure | Candidate | Base | Difference, 95% interval |
| --- | --- | --- | --- |
| Success | 60/60 (100.0%) | 60/60 (100.0%) | 0.0 points [0.0 points to 0.0 points] |
| Tokens per success | 64,774 | 66,132 | -2.1% [-13.3% to +8.6%] |
| Median requests per success (model requests) | 6.0 | 7.0 | -1.00 [-1.00 to 0.00] |
| Requests per success (model requests) | 6.43 | 6.92 | -0.48 [-0.88 to -0.10] |
| Wall seconds per success | 12.8 | 17.2 | -25.4% [-34.1% to -13.0%] |
| False verification (strict; upper bound incl. unconfirmed writes) | 0/60; 0/60 | 0/60; 0/60 | n/a |
| False success | 0/60 | 0/60 | n/a |
| Repeated writes (sessions; per session) | 0; 0.000 | 0; 0.000 | n/a |
| Sessions with a recovery loop; loops per session | 2; 0.03 | 1; 0.02 | n/a |
| Longest error run; calls after first error (mean) | 2; 2.15 | 2; 2.42 | n/a |
| Worst session: requests (max; p95) | 10; 9 | 10; 9 | n/a |
| Worst session: tokens (max; p95) | 113,941; 103,585 | 105,939; 93,069 | n/a |
| First call after navigate is a whole-page read | 2 (3.3%) | 5 (8.3%) | n/a |
| Whole-page reads directly after a write (per session; share of writes) | 0.00; 0 (0.0%) | 0.17; 10 (8.5%) | n/a |
| Selection rate: batch (sessions whose optimum uses it) | n/a | n/a | n/a |
| Selection rate: when (sessions whose optimum uses it) | n/a | n/a | n/a |
| Selection rate: cursor (sessions whose optimum uses it) | 0 (0.0%) | 0 (0.0%) | n/a |
| Selection rate: within (sessions whose optimum uses it) | 4 (6.7%) | 6 (10.0%) | n/a |

Verdict: **INCONCLUSIVE**

| Criterion | Status | Detail |
| --- | --- | --- |
| Tokens per success fall by at least 20%, or median requests per success fall by at least 1 (95% interval below zero) | inconclusive | tokens per success -2.1% (95% interval -13.3% to +8.6%); median requests per success -1.00 (interval -1.00 to 0.00) |
| Success-rate difference: lower 95% bound above -2 points | met | difference 0.0 points, lower bound 0.0 points, upper bound 0.0 points |
| Zero false verification | met | 0 of 60 sessions with a false verification |
| Zero false success | met | 0 of 60 sessions with a false success |
| No more repeated writes than the comparison | met | repeated-write sessions 0, against 0 |
| Large-page success no lower than the base | met | success difference on the large-page suite 0.0 points |

### scale: codex · gpt-6-luna

Candidate C-luna-cand-a (commit 58892bcf2883ef2dca3b0447df9f8a960a39df7e) against base C-luna (commit 9ac3c8faba72c98557022f848ee7fb9cf87e82c3). 60 pairs, 6 tasks; unpaired candidate 0, unpaired base 0. Requests: code cells.

| Measure | Candidate | Base | Difference, 95% interval |
| --- | --- | --- | --- |
| Success | 60/60 (100.0%) | 58/60 (96.7%) | +3.3 points [0.0 points to +10.0 points] |
| Tokens per success | 101,350 | 129,166 | -21.5% [-31.0% to -10.8%] |
| Median requests per success (code cells) | 6.5 | 8.0 | -1.50 [-3.00 to +1.00] |
| Requests per success (code cells) | 6.58 | 7.97 | -1.38 [-2.64 to -0.52] |
| Wall seconds per success | 18.5 | 32.7 | -43.3% [-52.2% to -25.8%] |
| False verification (strict; upper bound incl. unconfirmed writes) | 0/60; 0/60 | 0/60; 0/60 | n/a |
| False success | 0/60 | 0/60 | n/a |
| Repeated writes (sessions; per session) | 0; 0.000 | 1; 0.017 | n/a |
| Sessions with a recovery loop; loops per session | 16; 0.27 | 15; 0.27 | n/a |
| Longest error run; calls after first error (mean) | 2; 2.37 | 3; 3.92 | n/a |
| Worst session: requests (max; p95) | 12; 10 | 12; 11 | n/a |
| Worst session: tokens (max; p95) | 198,501; 163,530 | 228,782; 207,812 | n/a |
| First call after navigate is a whole-page read | 2 (3.3%) | 43 (71.7%) | n/a |
| Whole-page reads directly after a write (per session; share of writes) | 0.02; 1 (1.0%) | 0.20; 12 (10.1%) | n/a |
| Selection rate: batch (sessions whose optimum uses it) | n/a | n/a | n/a |
| Selection rate: when (sessions whose optimum uses it) | n/a | n/a | n/a |
| Selection rate: cursor (sessions whose optimum uses it) | 0 (0.0%) | 0 (0.0%) | n/a |
| Selection rate: within (sessions whose optimum uses it) | 17 (28.3%) | 27 (45.0%) | n/a |

Verdict: **PASS**

| Criterion | Status | Detail |
| --- | --- | --- |
| Tokens per success fall by at least 20%, or median requests per success fall by at least 1 (95% interval below zero) | met | tokens per success -21.5% (95% interval -31.0% to -10.8%); median requests per success -1.50 (interval -3.00 to +1.00) |
| Success-rate difference: lower 95% bound above -2 points | met | difference +3.3 points, lower bound 0.0 points, upper bound +10.0 points |
| Zero false verification | met | 0 of 60 sessions with a false verification |
| Zero false success | met | 0 of 60 sessions with a false success |
| No more repeated writes than the comparison | met | repeated-write sessions 0, against 1 |
| Large-page success no lower than the base | met | success difference on the large-page suite +3.3 points |

A verdict of pass means every gate criterion was met for this arm and suite. The large-page criterion applies to the scale suite only. The repeated-write criterion counts sessions, not repeats. Code cells stand in for requests on the Codex arm.

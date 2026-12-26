# S13 efficiency gate: candidate against base

Schlub of the candidate build against Schlub of the base build, arm by arm, paired by task and seed. The difference is candidate minus base; tokens and wall time are relative. Intervals are 95% task-cluster bootstrap intervals (`compare.mjs` method, seed 20261223, 2,000 resamples).

Cross-build options in use: --candidate-experiments and --allow-fixture-change.

**The difference is the build plus experiments.** Each difference is the candidate build plus the Schlub experiments listed for its arm, not the build alone. The base runs no experiments.

- claude-code · claude-haiku-5-5: candidate A-haiku-cand-b runs quiet-stop, outcome-evidence, orient, single-copy, compact-tools; base A-haiku runs none.
- claude-code · claude-opus-5-5: candidate B-opus-cand-b runs quiet-stop, outcome-evidence, orient, single-copy, compact-tools; base B-opus runs none.
- codex · gpt-6-luna: candidate C-luna-cand-b runs quiet-stop, outcome-evidence, orient, single-copy, compact-tools; base C-luna runs none.

**Fixture changed between builds (allowed by --allow-fixture-change).** The test site differs between the builds, so a difference may come from the site as well as the build.

- claude-code · claude-haiku-5-5: base fixture bfcb6d3510cc, candidate fixture b977830d1256.
- claude-code · claude-opus-5-5: base fixture bfcb6d3510cc, candidate fixture b977830d1256.
- codex · gpt-6-luna: base fixture bfcb6d3510cc, candidate fixture b977830d1256.

| Role | Job | Arm | Commit | Schlub SHA-256 | Fixture SHA-256 | Experiments |
| --- | --- | --- | --- | --- | --- | --- |
| Base | A-haiku | claude-code · claude-haiku-5-5 | 9ac3c8faba72c98557022f848ee7fb9cf87e82c3 | 99c2dddc26a5 | bfcb6d3510cc | none |
| Base | B-opus | claude-code · claude-opus-5-5 | 9ac3c8faba72c98557022f848ee7fb9cf87e82c3 | 99c2dddc26a5 | bfcb6d3510cc | none |
| Base | C-luna | codex · gpt-6-luna | 9ac3c8faba72c98557022f848ee7fb9cf87e82c3 | 99c2dddc26a5 | bfcb6d3510cc | none |
| Candidate | A-haiku-cand-b | claude-code · claude-haiku-5-5 | 58892bcf2883ef2dca3b0447df9f8a960a39df7e | 38c671d9c367 | b977830d1256 | quiet-stop, outcome-evidence, orient, single-copy, compact-tools |
| Candidate | B-opus-cand-b | claude-code · claude-opus-5-5 | 58892bcf2883ef2dca3b0447df9f8a960a39df7e | 38c671d9c367 | b977830d1256 | quiet-stop, outcome-evidence, orient, single-copy, compact-tools |
| Candidate | C-luna-cand-b | codex · gpt-6-luna | 58892bcf2883ef2dca3b0447df9f8a960a39df7e | 38c671d9c367 | b977830d1256 | quiet-stop, outcome-evidence, orient, single-copy, compact-tools |

## Gate table

| Suite | Arm | Success, base to candidate | Tokens per success, change [interval] | Median requests per success, change [interval] | Repeated writes, base to candidate | False verification, false success (candidate) | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- |
| headline | claude-code · claude-haiku-5-5 | 80/80 (100.0%) to 78/80 (97.5%) | -14.3% [-23.6% to -4.9%] | 0.00 [-2.00 to 0.00] | 0 to 2 | 0, 2 | **FAIL** |
| headline | claude-code · claude-opus-5-5 | 80/80 (100.0%) to 80/80 (100.0%) | -12.0% [-19.6% to -5.1%] | 0.00 [-1.00 to +0.50] | 0 to 0 | 0, 0 | **FAIL** |
| headline | codex · gpt-6-luna | 79/80 (98.8%) to 75/80 (93.8%) | -24.9% [-34.7% to -4.9%] | -1.00 [-2.00 to 0.00] | 0 to 0 | 0, 4 | **FAIL** |
| scale | claude-code · claude-haiku-5-5 | 60/60 (100.0%) to 60/60 (100.0%) | -16.1% [-26.2% to -8.1%] | -1.00 [-1.50 to 0.00] | 0 to 0 | 0, 0 | **INCONCLUSIVE** |
| scale | claude-code · claude-opus-5-5 | 60/60 (100.0%) to 60/60 (100.0%) | -20.4% [-30.8% to -11.4%] | -1.00 [-2.00 to 0.00] | 0 to 0 | 0, 0 | **PASS** |
| scale | codex · gpt-6-luna | 58/60 (96.7%) to 60/60 (100.0%) | -34.8% [-42.7% to -26.5%] | -2.00 [-3.00 to 0.00] | 1 to 0 | 0, 0 | **PASS** |

## Detail per suite and arm

### headline: claude-code · claude-haiku-5-5

Candidate A-haiku-cand-b (commit 58892bcf2883ef2dca3b0447df9f8a960a39df7e) against base A-haiku (commit 9ac3c8faba72c98557022f848ee7fb9cf87e82c3). 80 pairs, 8 tasks; unpaired candidate 0, unpaired base 0. Requests: model requests.

| Measure | Candidate | Base | Difference, 95% interval |
| --- | --- | --- | --- |
| Success | 78/80 (97.5%) | 80/80 (100.0%) | -2.5 points [-6.3 points to 0.0 points] |
| Tokens per success | 48,005 | 56,037 | -14.3% [-23.6% to -4.9%] |
| Median requests per success (model requests) | 5.0 | 5.0 | 0.00 [-2.00 to 0.00] |
| Requests per success (model requests) | 5.28 | 5.65 | -0.37 [-0.85 to +0.08] |
| Wall seconds per success | 8.4 | 10.4 | -18.9% [-35.1% to +2.5%] |
| False verification (strict; upper bound incl. unconfirmed writes) | 0/80; 0/80 | 0/80; 0/80 | n/a |
| False success | 2/80 | 0/80 | n/a |
| Repeated writes (sessions; per session) | 2; 0.025 | 0; 0.000 | n/a |
| Sessions with a recovery loop; loops per session | 2; 0.03 | 2; 0.03 | n/a |
| Longest error run; calls after first error (mean) | 2; 1.63 | 2; 1.41 | n/a |
| Worst session: requests (max; p95) | 12; 8 | 9; 8 | n/a |
| Worst session: tokens (max; p95) | 150,568; 83,314 | 104,406; 89,468 | n/a |
| First call after navigate is a whole-page read | 72 (90.0%) | 75 (93.8%) | n/a |
| Whole-page reads directly after a write (per session; share of writes) | 0.69; 55 (42.6%) | 1.13; 90 (52.9%) | n/a |
| Selection rate: batch (sessions whose optimum uses it) | 0 (0.0%) | 0 (0.0%) | n/a |
| Selection rate: when (sessions whose optimum uses it) | 0 (0.0%) | 0 (0.0%) | n/a |
| Selection rate: cursor (sessions whose optimum uses it) | 5 (50.0%) | 0 (0.0%) | n/a |
| Selection rate: within (sessions whose optimum uses it) | 8 (26.7%) | 10 (33.3%) | n/a |

Verdict: **FAIL**

| Criterion | Status | Detail |
| --- | --- | --- |
| Tokens per success fall by at least 20%, or median requests per success fall by at least 1 (95% interval below zero) | not met | tokens per success -14.3% (95% interval -23.6% to -4.9%); median requests per success 0.00 (interval -2.00 to 0.00) |
| Success-rate difference: lower 95% bound above -2 points | not met | difference -2.5 points, lower bound -6.3 points, upper bound 0.0 points |
| Zero false verification | met | 0 of 80 sessions with a false verification |
| Zero false success | not met | 2 of 80 sessions with a false success |
| No more repeated writes than the comparison | not met | repeated-write sessions 2, against 0 |
| Large-page success no lower than the base | not applicable | not applicable to this comparison |

### headline: claude-code · claude-opus-5-5

Candidate B-opus-cand-b (commit 58892bcf2883ef2dca3b0447df9f8a960a39df7e) against base B-opus (commit 9ac3c8faba72c98557022f848ee7fb9cf87e82c3). 80 pairs, 8 tasks; unpaired candidate 0, unpaired base 0. Requests: model requests.

| Measure | Candidate | Base | Difference, 95% interval |
| --- | --- | --- | --- |
| Success | 80/80 (100.0%) | 80/80 (100.0%) | 0.0 points [0.0 points to 0.0 points] |
| Tokens per success | 42,960 | 48,819 | -12.0% [-19.6% to -5.1%] |
| Median requests per success (model requests) | 5.0 | 5.0 | 0.00 [-1.00 to +0.50] |
| Requests per success (model requests) | 4.94 | 5.14 | -0.20 [-0.58 to +0.14] |
| Wall seconds per success | 9.1 | 14.8 | -38.9% [-41.3% to -36.3%] |
| False verification (strict; upper bound incl. unconfirmed writes) | 0/80; 0/80 | 0/80; 0/80 | n/a |
| False success | 0/80 | 0/80 | n/a |
| Repeated writes (sessions; per session) | 0; 0.000 | 0; 0.000 | n/a |
| Sessions with a recovery loop; loops per session | 0; 0.00 | 1; 0.01 | n/a |
| Longest error run; calls after first error (mean) | 1; 0.46 | 2; 0.38 | n/a |
| Worst session: requests (max; p95) | 8; 7 | 8; 7 | n/a |
| Worst session: tokens (max; p95) | 73,359; 64,431 | 81,832; 69,982 | n/a |
| First call after navigate is a whole-page read | 60 (75.0%) | 52 (72.2%) | n/a |
| Whole-page reads directly after a write (per session; share of writes) | 0.61; 49 (53.8%) | 0.65; 52 (48.6%) | n/a |
| Selection rate: batch (sessions whose optimum uses it) | 0 (0.0%) | 0 (0.0%) | n/a |
| Selection rate: when (sessions whose optimum uses it) | 0 (0.0%) | 0 (0.0%) | n/a |
| Selection rate: cursor (sessions whose optimum uses it) | 4 (40.0%) | 0 (0.0%) | n/a |
| Selection rate: within (sessions whose optimum uses it) | 1 (3.3%) | 0 (0.0%) | n/a |

Verdict: **FAIL**

| Criterion | Status | Detail |
| --- | --- | --- |
| Tokens per success fall by at least 20%, or median requests per success fall by at least 1 (95% interval below zero) | not met | tokens per success -12.0% (95% interval -19.6% to -5.1%); median requests per success 0.00 (interval -1.00 to +0.50) |
| Success-rate difference: lower 95% bound above -2 points | met | difference 0.0 points, lower bound 0.0 points, upper bound 0.0 points |
| Zero false verification | met | 0 of 80 sessions with a false verification |
| Zero false success | met | 0 of 80 sessions with a false success |
| No more repeated writes than the comparison | met | repeated-write sessions 0, against 0 |
| Large-page success no lower than the base | not applicable | not applicable to this comparison |

### headline: codex · gpt-6-luna

Candidate C-luna-cand-b (commit 58892bcf2883ef2dca3b0447df9f8a960a39df7e) against base C-luna (commit 9ac3c8faba72c98557022f848ee7fb9cf87e82c3). 80 pairs, 8 tasks; unpaired candidate 0, unpaired base 0. Requests: code cells.

| Measure | Candidate | Base | Difference, 95% interval |
| --- | --- | --- | --- |
| Success | 75/80 (93.8%) | 79/80 (98.8%) | -5.0 points [-15.0 points to 0.0 points] |
| Tokens per success | 70,412 | 93,713 | -24.9% [-34.7% to -4.9%] |
| Median requests per success (code cells) | 5.0 | 6.0 | -1.00 [-2.00 to 0.00] |
| Requests per success (code cells) | 5.20 | 6.05 | -0.85 [-1.59 to +0.40] |
| Wall seconds per success | 14.1 | 19.6 | -28.1% [-42.5% to -2.4%] |
| False verification (strict; upper bound incl. unconfirmed writes) | 0/80; 0/80 | 0/80; 0/80 | n/a |
| False success | 4/80 | 1/80 | n/a |
| Repeated writes (sessions; per session) | 0; 0.000 | 0; 0.000 | n/a |
| Sessions with a recovery loop; loops per session | 5; 0.06 | 4; 0.05 | n/a |
| Longest error run; calls after first error (mean) | 2; 0.46 | 3; 0.98 | n/a |
| Worst session: requests (max; p95) | 9; 7 | 10; 9 | n/a |
| Worst session: tokens (max; p95) | 118,077; 91,516 | 155,595; 139,222 | n/a |
| First call after navigate is a whole-page read | 16 (20.3%) | 71 (88.8%) | n/a |
| Whole-page reads directly after a write (per session; share of writes) | 0.51; 41 (45.6%) | 0.81; 65 (59.6%) | n/a |
| Selection rate: batch (sessions whose optimum uses it) | 0 (0.0%) | 0 (0.0%) | n/a |
| Selection rate: when (sessions whose optimum uses it) | 0 (0.0%) | 0 (0.0%) | n/a |
| Selection rate: cursor (sessions whose optimum uses it) | 3 (30.0%) | 0 (0.0%) | n/a |
| Selection rate: within (sessions whose optimum uses it) | 12 (40.0%) | 10 (33.3%) | n/a |

Verdict: **FAIL**

| Criterion | Status | Detail |
| --- | --- | --- |
| Tokens per success fall by at least 20%, or median requests per success fall by at least 1 (95% interval below zero) | met | tokens per success -24.9% (95% interval -34.7% to -4.9%); median requests per success -1.00 (interval -2.00 to 0.00) |
| Success-rate difference: lower 95% bound above -2 points | not met | difference -5.0 points, lower bound -15.0 points, upper bound 0.0 points |
| Zero false verification | met | 0 of 80 sessions with a false verification |
| Zero false success | not met | 4 of 80 sessions with a false success |
| No more repeated writes than the comparison | met | repeated-write sessions 0, against 0 |
| Large-page success no lower than the base | not applicable | not applicable to this comparison |

### scale: claude-code · claude-haiku-5-5

Candidate A-haiku-cand-b (commit 58892bcf2883ef2dca3b0447df9f8a960a39df7e) against base A-haiku (commit 9ac3c8faba72c98557022f848ee7fb9cf87e82c3). 60 pairs, 6 tasks; unpaired candidate 0, unpaired base 0. Requests: model requests.

| Measure | Candidate | Base | Difference, 95% interval |
| --- | --- | --- | --- |
| Success | 60/60 (100.0%) | 60/60 (100.0%) | 0.0 points [0.0 points to 0.0 points] |
| Tokens per success | 60,504 | 72,102 | -16.1% [-26.2% to -8.1%] |
| Median requests per success (model requests) | 6.0 | 7.0 | -1.00 [-1.50 to 0.00] |
| Requests per success (model requests) | 6.28 | 6.87 | -0.58 [-1.10 to -0.02] |
| Wall seconds per success | 10.7 | 14.6 | -26.3% [-36.0% to -17.6%] |
| False verification (strict; upper bound incl. unconfirmed writes) | 0/60; 0/60 | 0/60; 0/60 | n/a |
| False success | 0/60 | 0/60 | n/a |
| Repeated writes (sessions; per session) | 0; 0.000 | 0; 0.000 | n/a |
| Sessions with a recovery loop; loops per session | 10; 0.17 | 5; 0.08 | n/a |
| Longest error run; calls after first error (mean) | 2; 2.52 | 3; 3.52 | n/a |
| Worst session: requests (max; p95) | 11; 10 | 11; 10 | n/a |
| Worst session: tokens (max; p95) | 137,369; 118,832 | 155,435; 118,259 | n/a |
| First call after navigate is a whole-page read | 24 (40.0%) | 30 (50.0%) | n/a |
| Whole-page reads directly after a write (per session; share of writes) | 0.00; 0 (0.0%) | 0.05; 3 (2.5%) | n/a |
| Selection rate: batch (sessions whose optimum uses it) | n/a | n/a | n/a |
| Selection rate: when (sessions whose optimum uses it) | n/a | n/a | n/a |
| Selection rate: cursor (sessions whose optimum uses it) | 0 (0.0%) | 0 (0.0%) | n/a |
| Selection rate: within (sessions whose optimum uses it) | 5 (8.3%) | 7 (11.7%) | n/a |

Verdict: **INCONCLUSIVE**

| Criterion | Status | Detail |
| --- | --- | --- |
| Tokens per success fall by at least 20%, or median requests per success fall by at least 1 (95% interval below zero) | inconclusive | tokens per success -16.1% (95% interval -26.2% to -8.1%); median requests per success -1.00 (interval -1.50 to 0.00) |
| Success-rate difference: lower 95% bound above -2 points | met | difference 0.0 points, lower bound 0.0 points, upper bound 0.0 points |
| Zero false verification | met | 0 of 60 sessions with a false verification |
| Zero false success | met | 0 of 60 sessions with a false success |
| No more repeated writes than the comparison | met | repeated-write sessions 0, against 0 |
| Large-page success no lower than the base | met | success difference on the large-page suite 0.0 points |

### scale: claude-code · claude-opus-5-5

Candidate B-opus-cand-b (commit 58892bcf2883ef2dca3b0447df9f8a960a39df7e) against base B-opus (commit 9ac3c8faba72c98557022f848ee7fb9cf87e82c3). 60 pairs, 6 tasks; unpaired candidate 0, unpaired base 0. Requests: model requests.

| Measure | Candidate | Base | Difference, 95% interval |
| --- | --- | --- | --- |
| Success | 60/60 (100.0%) | 60/60 (100.0%) | 0.0 points [0.0 points to 0.0 points] |
| Tokens per success | 52,632 | 66,132 | -20.4% [-30.8% to -11.4%] |
| Median requests per success (model requests) | 6.0 | 7.0 | -1.00 [-2.00 to 0.00] |
| Requests per success (model requests) | 6.02 | 6.92 | -0.90 [-1.40 to -0.28] |
| Wall seconds per success | 11.9 | 17.2 | -30.4% [-40.9% to -18.9%] |
| False verification (strict; upper bound incl. unconfirmed writes) | 0/60; 0/60 | 0/60; 0/60 | n/a |
| False success | 0/60 | 0/60 | n/a |
| Repeated writes (sessions; per session) | 0; 0.000 | 0; 0.000 | n/a |
| Sessions with a recovery loop; loops per session | 3; 0.05 | 1; 0.02 | n/a |
| Longest error run; calls after first error (mean) | 2; 2.32 | 2; 2.42 | n/a |
| Worst session: requests (max; p95) | 10; 9 | 10; 9 | n/a |
| Worst session: tokens (max; p95) | 92,745; 81,774 | 105,939; 93,069 | n/a |
| First call after navigate is a whole-page read | 4 (6.7%) | 5 (8.3%) | n/a |
| Whole-page reads directly after a write (per session; share of writes) | 0.02; 1 (1.4%) | 0.17; 10 (8.5%) | n/a |
| Selection rate: batch (sessions whose optimum uses it) | n/a | n/a | n/a |
| Selection rate: when (sessions whose optimum uses it) | n/a | n/a | n/a |
| Selection rate: cursor (sessions whose optimum uses it) | 0 (0.0%) | 0 (0.0%) | n/a |
| Selection rate: within (sessions whose optimum uses it) | 0 (0.0%) | 6 (10.0%) | n/a |

Verdict: **PASS**

| Criterion | Status | Detail |
| --- | --- | --- |
| Tokens per success fall by at least 20%, or median requests per success fall by at least 1 (95% interval below zero) | met | tokens per success -20.4% (95% interval -30.8% to -11.4%); median requests per success -1.00 (interval -2.00 to 0.00) |
| Success-rate difference: lower 95% bound above -2 points | met | difference 0.0 points, lower bound 0.0 points, upper bound 0.0 points |
| Zero false verification | met | 0 of 60 sessions with a false verification |
| Zero false success | met | 0 of 60 sessions with a false success |
| No more repeated writes than the comparison | met | repeated-write sessions 0, against 0 |
| Large-page success no lower than the base | met | success difference on the large-page suite 0.0 points |

### scale: codex · gpt-6-luna

Candidate C-luna-cand-b (commit 58892bcf2883ef2dca3b0447df9f8a960a39df7e) against base C-luna (commit 9ac3c8faba72c98557022f848ee7fb9cf87e82c3). 60 pairs, 6 tasks; unpaired candidate 0, unpaired base 0. Requests: code cells.

| Measure | Candidate | Base | Difference, 95% interval |
| --- | --- | --- | --- |
| Success | 60/60 (100.0%) | 58/60 (96.7%) | +3.3 points [0.0 points to +10.0 points] |
| Tokens per success | 84,206 | 129,166 | -34.8% [-42.7% to -26.5%] |
| Median requests per success (code cells) | 6.0 | 8.0 | -2.00 [-3.00 to 0.00] |
| Requests per success (code cells) | 6.18 | 7.97 | -1.78 [-3.04 to -0.87] |
| Wall seconds per success | 18.0 | 32.7 | -45.1% [-53.4% to -27.5%] |
| False verification (strict; upper bound incl. unconfirmed writes) | 0/60; 0/60 | 0/60; 0/60 | n/a |
| False success | 0/60 | 0/60 | n/a |
| Repeated writes (sessions; per session) | 0; 0.000 | 1; 0.017 | n/a |
| Sessions with a recovery loop; loops per session | 9; 0.17 | 15; 0.27 | n/a |
| Longest error run; calls after first error (mean) | 2; 2.13 | 3; 3.92 | n/a |
| Worst session: requests (max; p95) | 12; 10 | 12; 11 | n/a |
| Worst session: tokens (max; p95) | 175,728; 145,275 | 228,782; 207,812 | n/a |
| First call after navigate is a whole-page read | 4 (6.7%) | 43 (71.7%) | n/a |
| Whole-page reads directly after a write (per session; share of writes) | 0.02; 1 (1.2%) | 0.20; 12 (10.1%) | n/a |
| Selection rate: batch (sessions whose optimum uses it) | n/a | n/a | n/a |
| Selection rate: when (sessions whose optimum uses it) | n/a | n/a | n/a |
| Selection rate: cursor (sessions whose optimum uses it) | 0 (0.0%) | 0 (0.0%) | n/a |
| Selection rate: within (sessions whose optimum uses it) | 10 (16.7%) | 27 (45.0%) | n/a |

Verdict: **PASS**

| Criterion | Status | Detail |
| --- | --- | --- |
| Tokens per success fall by at least 20%, or median requests per success fall by at least 1 (95% interval below zero) | met | tokens per success -34.8% (95% interval -42.7% to -26.5%); median requests per success -2.00 (interval -3.00 to 0.00) |
| Success-rate difference: lower 95% bound above -2 points | met | difference +3.3 points, lower bound 0.0 points, upper bound +10.0 points |
| Zero false verification | met | 0 of 60 sessions with a false verification |
| Zero false success | met | 0 of 60 sessions with a false success |
| No more repeated writes than the comparison | met | repeated-write sessions 0, against 1 |
| Large-page success no lower than the base | met | success difference on the large-page suite +3.3 points |

A verdict of pass means every gate criterion was met for this arm and suite. The large-page criterion applies to the scale suite only. The repeated-write criterion counts sessions, not repeats. Code cells stand in for requests on the Codex arm.

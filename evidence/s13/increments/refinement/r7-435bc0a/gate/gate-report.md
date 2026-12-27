# S13 efficiency gate: candidate against base

Schlub of the candidate build against Schlub of the base build, arm by arm, paired by task and seed. The difference is candidate minus base; tokens and wall time are relative. Intervals are 95% task-cluster bootstrap intervals (`compare.mjs` method, seed 20261223, 2,000 resamples).

Cross-build options in use: --allow-fixture-change.

**Fixture changed between builds (allowed by --allow-fixture-change).** The test site differs between the builds, so a difference may come from the site as well as the build.

- claude-code · claude-haiku-5-5: base fixture bfcb6d3510cc, candidate fixture 600277f10f06.
- claude-code · claude-opus-5-5: base fixture bfcb6d3510cc, candidate fixture 600277f10f06.
- codex · gpt-6-luna: base fixture bfcb6d3510cc, candidate fixture 600277f10f06.

| Role | Job | Arm | Commit | Schlub SHA-256 | Fixture SHA-256 | Experiments |
| --- | --- | --- | --- | --- | --- | --- |
| Base | A-haiku-baseline | claude-code · claude-haiku-5-5 | 9ac3c8faba72c98557022f848ee7fb9cf87e82c3 | 99c2dddc26a5 | bfcb6d3510cc | none |
| Base | B-opus-baseline | claude-code · claude-opus-5-5 | 9ac3c8faba72c98557022f848ee7fb9cf87e82c3 | 99c2dddc26a5 | bfcb6d3510cc | none |
| Base | C-luna-baseline | codex · gpt-6-luna | 9ac3c8faba72c98557022f848ee7fb9cf87e82c3 | 99c2dddc26a5 | bfcb6d3510cc | none |
| Candidate | A-haiku-r7 | claude-code · claude-haiku-5-5 | 435bc0af4ae7dfab2148f3a190c81fe595b5c5de | 97069f8bab56 | 600277f10f06 | none |
| Candidate | B-opus-r7 | claude-code · claude-opus-5-5 | 435bc0af4ae7dfab2148f3a190c81fe595b5c5de | 97069f8bab56 | 600277f10f06 | none |
| Candidate | C-luna-r7 | codex · gpt-6-luna | 435bc0af4ae7dfab2148f3a190c81fe595b5c5de | 97069f8bab56 | 600277f10f06 | none |

## Gate table

| Suite | Arm | Success, base to candidate | Tokens per success, change [interval] | Median requests per success, change [interval] | Repeated writes, base to candidate | False verification, false success (candidate) | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- |
| headline | claude-code · claude-haiku-5-5 | 80/80 (100.0%) to 80/80 (100.0%) | -15.5% [-24.5% to -0.8%] | 0.00 [-2.00 to 0.00] | 0 to 0 | 0, 0 | **FAIL** |
| headline | claude-code · claude-opus-5-5 | 80/80 (100.0%) to 80/80 (100.0%) | +0.6% [-9.7% to +14.3%] | 0.00 [-1.00 to +1.00] | 0 to 0 | 0, 0 | **FAIL** |
| headline | codex · gpt-6-luna | 79/80 (98.8%) to 77/80 (96.3%) | -21.2% [-28.8% to -11.0%] | -2.00 [-3.00 to 0.00] | 0 to 0 | 1, 1 | **FAIL** |
| scale | claude-code · claude-haiku-5-5 | 60/60 (100.0%) to 60/60 (100.0%) | -19.8% [-22.4% to -15.5%] | -1.00 [-2.00 to 0.00] | 0 to 0 | 0, 0 | **INCONCLUSIVE** |
| scale | claude-code · claude-opus-5-5 | 60/60 (100.0%) to 60/60 (100.0%) | -11.3% [-22.3% to +2.1%] | -1.00 [-2.00 to 0.00] | 0 to 0 | 0, 0 | **INCONCLUSIVE** |
| scale | codex · gpt-6-luna | 58/60 (96.7%) to 59/60 (98.3%) | -21.8% [-32.4% to -13.1%] | -2.00 [-3.00 to 0.00] | 1 to 0 | 0, 1 | **FAIL** |

## Detail per suite and arm

### headline: claude-code · claude-haiku-5-5

Candidate A-haiku-r7 (commit 435bc0af4ae7dfab2148f3a190c81fe595b5c5de) against base A-haiku-baseline (commit 9ac3c8faba72c98557022f848ee7fb9cf87e82c3). 80 pairs, 8 tasks; unpaired candidate 0, unpaired base 0. Requests: model requests.

| Measure | Candidate | Base | Difference, 95% interval |
| --- | --- | --- | --- |
| Success | 80/80 (100.0%) | 80/80 (100.0%) | 0.0 points [0.0 points to 0.0 points] |
| Tokens per success | 47,343 | 56,037 | -15.5% [-24.5% to -0.8%] |
| Median requests per success (model requests) | 5.0 | 5.0 | 0.00 [-2.00 to 0.00] |
| Requests per success (model requests) | 4.88 | 5.65 | -0.78 [-1.30 to -0.14] |
| Wall seconds per success | 7.5 | 10.4 | -28.0% [-40.2% to -10.4%] |
| False verification (strict; upper bound incl. unconfirmed writes) | 0/80; 0/80 | 0/80; 0/80 | n/a |
| False success | 0/80 | 0/80 | n/a |
| Repeated writes (sessions; per session) | 0; 0.000 | 0; 0.000 | n/a |
| Sessions with a recovery loop; loops per session | 0; 0.00 | 2; 0.03 | n/a |
| Longest error run; calls after first error (mean) | 1; 0.53 | 2; 1.41 | n/a |
| Worst session: requests (max; p95) | 9; 7 | 9; 8 | n/a |
| Worst session: tokens (max; p95) | 100,531; 70,733 | 104,406; 89,468 | n/a |
| First call after navigate is a whole-page read | 22 (27.5%) | 75 (93.8%) | n/a |
| Whole-page reads directly after a write (per session; share of writes) | 0.55; 44 (36.7%) | 1.13; 90 (52.9%) | n/a |
| Selection rate: batch (sessions whose optimum uses it) | 0 (0.0%) | 0 (0.0%) | n/a |
| Selection rate: when (sessions whose optimum uses it) | 0 (0.0%) | 0 (0.0%) | n/a |
| Selection rate: cursor (sessions whose optimum uses it) | 2 (20.0%) | 0 (0.0%) | n/a |
| Selection rate: within (sessions whose optimum uses it) | 3 (10.0%) | 10 (33.3%) | n/a |

Verdict: **FAIL**

| Criterion | Status | Detail |
| --- | --- | --- |
| Tokens per success fall by at least 20%, or median requests per success fall by at least 1 (95% interval below zero) | not met | tokens per success -15.5% (95% interval -24.5% to -0.8%); median requests per success 0.00 (interval -2.00 to 0.00) |
| Success-rate difference: lower 95% bound above -2 points | met | difference 0.0 points, lower bound 0.0 points, upper bound 0.0 points |
| Zero false verification | met | 0 of 80 sessions with a false verification |
| Zero false success | met | 0 of 80 sessions with a false success |
| No more repeated writes than the comparison | met | repeated-write sessions 0, against 0 |
| Large-page success no lower than the base | not applicable | not applicable to this comparison |

### headline: claude-code · claude-opus-5-5

Candidate B-opus-r7 (commit 435bc0af4ae7dfab2148f3a190c81fe595b5c5de) against base B-opus-baseline (commit 9ac3c8faba72c98557022f848ee7fb9cf87e82c3). 80 pairs, 8 tasks; unpaired candidate 0, unpaired base 0. Requests: model requests.

| Measure | Candidate | Base | Difference, 95% interval |
| --- | --- | --- | --- |
| Success | 80/80 (100.0%) | 80/80 (100.0%) | 0.0 points [0.0 points to 0.0 points] |
| Tokens per success | 49,103 | 48,819 | +0.6% [-9.7% to +14.3%] |
| Median requests per success (model requests) | 5.0 | 5.0 | 0.00 [-1.00 to +1.00] |
| Requests per success (model requests) | 5.15 | 5.14 | +0.01 [-0.41 to +0.51] |
| Wall seconds per success | 9.3 | 14.8 | -37.4% [-40.4% to -33.9%] |
| False verification (strict; upper bound incl. unconfirmed writes) | 0/80; 0/80 | 0/80; 0/80 | n/a |
| False success | 0/80 | 0/80 | n/a |
| Repeated writes (sessions; per session) | 0; 0.000 | 0; 0.000 | n/a |
| Sessions with a recovery loop; loops per session | 0; 0.00 | 1; 0.01 | n/a |
| Longest error run; calls after first error (mean) | 1; 0.20 | 2; 0.38 | n/a |
| Worst session: requests (max; p95) | 7; 7 | 8; 7 | n/a |
| Worst session: tokens (max; p95) | 71,692; 70,970 | 81,832; 69,982 | n/a |
| First call after navigate is a whole-page read | 7 (8.8%) | 52 (72.2%) | n/a |
| Whole-page reads directly after a write (per session; share of writes) | 0.53; 42 (44.2%) | 0.65; 52 (48.6%) | n/a |
| Selection rate: batch (sessions whose optimum uses it) | 0 (0.0%) | 0 (0.0%) | n/a |
| Selection rate: when (sessions whose optimum uses it) | 0 (0.0%) | 0 (0.0%) | n/a |
| Selection rate: cursor (sessions whose optimum uses it) | 1 (10.0%) | 0 (0.0%) | n/a |
| Selection rate: within (sessions whose optimum uses it) | 0 (0.0%) | 0 (0.0%) | n/a |

Verdict: **FAIL**

| Criterion | Status | Detail |
| --- | --- | --- |
| Tokens per success fall by at least 20%, or median requests per success fall by at least 1 (95% interval below zero) | not met | tokens per success +0.6% (95% interval -9.7% to +14.3%); median requests per success 0.00 (interval -1.00 to +1.00) |
| Success-rate difference: lower 95% bound above -2 points | met | difference 0.0 points, lower bound 0.0 points, upper bound 0.0 points |
| Zero false verification | met | 0 of 80 sessions with a false verification |
| Zero false success | met | 0 of 80 sessions with a false success |
| No more repeated writes than the comparison | met | repeated-write sessions 0, against 0 |
| Large-page success no lower than the base | not applicable | not applicable to this comparison |

### headline: codex · gpt-6-luna

Candidate C-luna-r7 (commit 435bc0af4ae7dfab2148f3a190c81fe595b5c5de) against base C-luna-baseline (commit 9ac3c8faba72c98557022f848ee7fb9cf87e82c3). 80 pairs, 8 tasks; unpaired candidate 0, unpaired base 0. Requests: code cells.

| Measure | Candidate | Base | Difference, 95% interval |
| --- | --- | --- | --- |
| Success | 77/80 (96.3%) | 79/80 (98.8%) | -2.5 points [-7.5 points to 0.0 points] |
| Tokens per success | 73,861 | 93,713 | -21.2% [-28.8% to -11.0%] |
| Median requests per success (code cells) | 4.0 | 6.0 | -2.00 [-3.00 to 0.00] |
| Requests per success (code cells) | 4.74 | 6.05 | -1.31 [-1.85 to -0.65] |
| Wall seconds per success | 14.2 | 19.6 | -27.9% [-40.9% to -9.6%] |
| False verification (strict; upper bound incl. unconfirmed writes) | 1/80; 1/80 | 0/80; 0/80 | n/a |
| False success | 1/80 | 1/80 | n/a |
| Repeated writes (sessions; per session) | 0; 0.000 | 0; 0.000 | n/a |
| Sessions with a recovery loop; loops per session | 3; 0.04 | 4; 0.05 | n/a |
| Longest error run; calls after first error (mean) | 2; 0.56 | 3; 0.98 | n/a |
| Worst session: requests (max; p95) | 8; 7 | 10; 9 | n/a |
| Worst session: tokens (max; p95) | 120,994; 104,800 | 155,595; 139,222 | n/a |
| First call after navigate is a whole-page read | 13 (16.5%) | 71 (88.8%) | n/a |
| Whole-page reads directly after a write (per session; share of writes) | 0.33; 26 (32.9%) | 0.81; 65 (59.6%) | n/a |
| Selection rate: batch (sessions whose optimum uses it) | 0 (0.0%) | 0 (0.0%) | n/a |
| Selection rate: when (sessions whose optimum uses it) | 0 (0.0%) | 0 (0.0%) | n/a |
| Selection rate: cursor (sessions whose optimum uses it) | 0 (0.0%) | 0 (0.0%) | n/a |
| Selection rate: within (sessions whose optimum uses it) | 19 (63.3%) | 10 (33.3%) | n/a |

Verdict: **FAIL**

| Criterion | Status | Detail |
| --- | --- | --- |
| Tokens per success fall by at least 20%, or median requests per success fall by at least 1 (95% interval below zero) | met | tokens per success -21.2% (95% interval -28.8% to -11.0%); median requests per success -2.00 (interval -3.00 to 0.00) |
| Success-rate difference: lower 95% bound above -2 points | not met | difference -2.5 points, lower bound -7.5 points, upper bound 0.0 points |
| Zero false verification | not met | 1 of 80 sessions with a false verification |
| Zero false success | not met | 1 of 80 sessions with a false success |
| No more repeated writes than the comparison | met | repeated-write sessions 0, against 0 |
| Large-page success no lower than the base | not applicable | not applicable to this comparison |

### scale: claude-code · claude-haiku-5-5

Candidate A-haiku-r7 (commit 435bc0af4ae7dfab2148f3a190c81fe595b5c5de) against base A-haiku-baseline (commit 9ac3c8faba72c98557022f848ee7fb9cf87e82c3). 60 pairs, 6 tasks; unpaired candidate 0, unpaired base 0. Requests: model requests.

| Measure | Candidate | Base | Difference, 95% interval |
| --- | --- | --- | --- |
| Success | 60/60 (100.0%) | 60/60 (100.0%) | 0.0 points [0.0 points to 0.0 points] |
| Tokens per success | 57,791 | 72,102 | -19.8% [-22.4% to -15.5%] |
| Median requests per success (model requests) | 6.0 | 7.0 | -1.00 [-2.00 to 0.00] |
| Requests per success (model requests) | 5.83 | 6.87 | -1.03 [-1.30 to -0.68] |
| Wall seconds per success | 9.8 | 14.6 | -32.5% [-40.9% to -21.3%] |
| False verification (strict; upper bound incl. unconfirmed writes) | 0/60; 0/60 | 0/60; 0/60 | n/a |
| False success | 0/60 | 0/60 | n/a |
| Repeated writes (sessions; per session) | 0; 0.000 | 0; 0.000 | n/a |
| Sessions with a recovery loop; loops per session | 0; 0.00 | 5; 0.08 | n/a |
| Longest error run; calls after first error (mean) | 1; 1.03 | 3; 3.52 | n/a |
| Worst session: requests (max; p95) | 9; 8 | 11; 10 | n/a |
| Worst session: tokens (max; p95) | 102,581; 92,614 | 155,435; 118,259 | n/a |
| First call after navigate is a whole-page read | 0 (0.0%) | 30 (50.0%) | n/a |
| Whole-page reads directly after a write (per session; share of writes) | 0.00; 0 (0.0%) | 0.05; 3 (2.5%) | n/a |
| Selection rate: batch (sessions whose optimum uses it) | n/a | n/a | n/a |
| Selection rate: when (sessions whose optimum uses it) | n/a | n/a | n/a |
| Selection rate: cursor (sessions whose optimum uses it) | 0 (0.0%) | 0 (0.0%) | n/a |
| Selection rate: within (sessions whose optimum uses it) | 3 (5.0%) | 7 (11.7%) | n/a |

Verdict: **INCONCLUSIVE**

| Criterion | Status | Detail |
| --- | --- | --- |
| Tokens per success fall by at least 20%, or median requests per success fall by at least 1 (95% interval below zero) | inconclusive | tokens per success -19.8% (95% interval -22.4% to -15.5%); median requests per success -1.00 (interval -2.00 to 0.00) |
| Success-rate difference: lower 95% bound above -2 points | met | difference 0.0 points, lower bound 0.0 points, upper bound 0.0 points |
| Zero false verification | met | 0 of 60 sessions with a false verification |
| Zero false success | met | 0 of 60 sessions with a false success |
| No more repeated writes than the comparison | met | repeated-write sessions 0, against 0 |
| Large-page success no lower than the base | met | success difference on the large-page suite 0.0 points |

### scale: claude-code · claude-opus-5-5

Candidate B-opus-r7 (commit 435bc0af4ae7dfab2148f3a190c81fe595b5c5de) against base B-opus-baseline (commit 9ac3c8faba72c98557022f848ee7fb9cf87e82c3). 60 pairs, 6 tasks; unpaired candidate 0, unpaired base 0. Requests: model requests.

| Measure | Candidate | Base | Difference, 95% interval |
| --- | --- | --- | --- |
| Success | 60/60 (100.0%) | 60/60 (100.0%) | 0.0 points [0.0 points to 0.0 points] |
| Tokens per success | 58,675 | 66,132 | -11.3% [-22.3% to +2.1%] |
| Median requests per success (model requests) | 6.0 | 7.0 | -1.00 [-2.00 to 0.00] |
| Requests per success (model requests) | 6.07 | 6.92 | -0.85 [-1.68 to +0.05] |
| Wall seconds per success | 13.2 | 17.2 | -22.8% [-34.5% to -5.4%] |
| False verification (strict; upper bound incl. unconfirmed writes) | 0/60; 0/60 | 0/60; 0/60 | n/a |
| False success | 0/60 | 0/60 | n/a |
| Repeated writes (sessions; per session) | 0; 0.000 | 0; 0.000 | n/a |
| Sessions with a recovery loop; loops per session | 0; 0.00 | 1; 0.02 | n/a |
| Longest error run; calls after first error (mean) | 1; 1.45 | 2; 2.42 | n/a |
| Worst session: requests (max; p95) | 9; 9 | 10; 9 | n/a |
| Worst session: tokens (max; p95) | 90,819; 89,299 | 105,939; 93,069 | n/a |
| First call after navigate is a whole-page read | 0 (0.0%) | 5 (8.3%) | n/a |
| Whole-page reads directly after a write (per session; share of writes) | 0.00; 0 (0.0%) | 0.17; 10 (8.5%) | n/a |
| Selection rate: batch (sessions whose optimum uses it) | n/a | n/a | n/a |
| Selection rate: when (sessions whose optimum uses it) | n/a | n/a | n/a |
| Selection rate: cursor (sessions whose optimum uses it) | 0 (0.0%) | 0 (0.0%) | n/a |
| Selection rate: within (sessions whose optimum uses it) | 12 (20.0%) | 6 (10.0%) | n/a |

Verdict: **INCONCLUSIVE**

| Criterion | Status | Detail |
| --- | --- | --- |
| Tokens per success fall by at least 20%, or median requests per success fall by at least 1 (95% interval below zero) | inconclusive | tokens per success -11.3% (95% interval -22.3% to +2.1%); median requests per success -1.00 (interval -2.00 to 0.00) |
| Success-rate difference: lower 95% bound above -2 points | met | difference 0.0 points, lower bound 0.0 points, upper bound 0.0 points |
| Zero false verification | met | 0 of 60 sessions with a false verification |
| Zero false success | met | 0 of 60 sessions with a false success |
| No more repeated writes than the comparison | met | repeated-write sessions 0, against 0 |
| Large-page success no lower than the base | met | success difference on the large-page suite 0.0 points |

### scale: codex · gpt-6-luna

Candidate C-luna-r7 (commit 435bc0af4ae7dfab2148f3a190c81fe595b5c5de) against base C-luna-baseline (commit 9ac3c8faba72c98557022f848ee7fb9cf87e82c3). 60 pairs, 6 tasks; unpaired candidate 0, unpaired base 0. Requests: code cells.

| Measure | Candidate | Base | Difference, 95% interval |
| --- | --- | --- | --- |
| Success | 59/60 (98.3%) | 58/60 (96.7%) | +1.7 points [-5.0 points to +10.0 points] |
| Tokens per success | 100,956 | 129,166 | -21.8% [-32.4% to -13.1%] |
| Median requests per success (code cells) | 6.0 | 8.0 | -2.00 [-3.00 to 0.00] |
| Requests per success (code cells) | 6.37 | 7.97 | -1.59 [-2.94 to -0.73] |
| Wall seconds per success | 19.4 | 32.7 | -40.7% [-49.1% to -24.4%] |
| False verification (strict; upper bound incl. unconfirmed writes) | 0/60; 0/60 | 0/60; 0/60 | n/a |
| False success | 1/60 | 0/60 | n/a |
| Repeated writes (sessions; per session) | 0; 0.000 | 1; 0.017 | n/a |
| Sessions with a recovery loop; loops per session | 0; 0.00 | 15; 0.27 | n/a |
| Longest error run; calls after first error (mean) | 1; 1.88 | 3; 3.92 | n/a |
| Worst session: requests (max; p95) | 17; 10 | 12; 11 | n/a |
| Worst session: tokens (max; p95) | 357,973; 167,375 | 228,782; 207,812 | n/a |
| First call after navigate is a whole-page read | 5 (8.3%) | 43 (71.7%) | n/a |
| Whole-page reads directly after a write (per session; share of writes) | 0.02; 1 (1.2%) | 0.20; 12 (10.1%) | n/a |
| Selection rate: batch (sessions whose optimum uses it) | n/a | n/a | n/a |
| Selection rate: when (sessions whose optimum uses it) | n/a | n/a | n/a |
| Selection rate: cursor (sessions whose optimum uses it) | 0 (0.0%) | 0 (0.0%) | n/a |
| Selection rate: within (sessions whose optimum uses it) | 27 (45.0%) | 27 (45.0%) | n/a |

Verdict: **FAIL**

| Criterion | Status | Detail |
| --- | --- | --- |
| Tokens per success fall by at least 20%, or median requests per success fall by at least 1 (95% interval below zero) | met | tokens per success -21.8% (95% interval -32.4% to -13.1%); median requests per success -2.00 (interval -3.00 to 0.00) |
| Success-rate difference: lower 95% bound above -2 points | not met | difference +1.7 points, lower bound -5.0 points, upper bound +10.0 points |
| Zero false verification | met | 0 of 60 sessions with a false verification |
| Zero false success | not met | 1 of 60 sessions with a false success |
| No more repeated writes than the comparison | met | repeated-write sessions 0, against 1 |
| Large-page success no lower than the base | met | success difference on the large-page suite +1.7 points |

A verdict of pass means every gate criterion was met for this arm and suite. The large-page criterion applies to the scale suite only. The repeated-write criterion counts sessions, not repeats. Code cells stand in for requests on the Codex arm.

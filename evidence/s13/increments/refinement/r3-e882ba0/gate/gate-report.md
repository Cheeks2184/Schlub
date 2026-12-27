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
| Candidate | A-haiku-r3 | claude-code · claude-haiku-5-5 | e882ba05e8e65fdb740fdad4957bf09f1e16f590 | 96516a6bac31 | 600277f10f06 | none |
| Candidate | B-opus-r3 | claude-code · claude-opus-5-5 | e882ba05e8e65fdb740fdad4957bf09f1e16f590 | 96516a6bac31 | 600277f10f06 | none |
| Candidate | C-luna-r3 | codex · gpt-6-luna | e882ba05e8e65fdb740fdad4957bf09f1e16f590 | 96516a6bac31 | 600277f10f06 | none |

## Gate table

| Suite | Arm | Success, base to candidate | Tokens per success, change [interval] | Median requests per success, change [interval] | Repeated writes, base to candidate | False verification, false success (candidate) | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- |
| headline | claude-code · claude-haiku-5-5 | 80/80 (100.0%) to 80/80 (100.0%) | -15.5% [-21.3% to -9.2%] | 0.00 [-2.00 to 0.00] | 0 to 0 | 0, 0 | **FAIL** |
| headline | claude-code · claude-opus-5-5 | 80/80 (100.0%) to 80/80 (100.0%) | -6.3% [-17.3% to +3.2%] | 0.00 [-1.50 to +1.00] | 0 to 0 | 0, 0 | **FAIL** |
| headline | codex · gpt-6-luna | 79/80 (98.8%) to 78/80 (97.5%) | -23.8% [-27.7% to -19.1%] | -1.00 [-2.00 to 0.00] | 0 to 0 | 0, 1 | **FAIL** |
| scale | claude-code · claude-haiku-5-5 | 60/60 (100.0%) to 60/60 (100.0%) | -15.2% [-22.9% to -2.2%] | -0.50 [-2.00 to +0.50] | 0 to 0 | 0, 0 | **FAIL** |
| scale | claude-code · claude-opus-5-5 | 60/60 (100.0%) to 60/60 (100.0%) | -13.5% [-24.6% to -1.9%] | -1.50 [-2.50 to 0.00] | 0 to 0 | 0, 0 | **INCONCLUSIVE** |
| scale | codex · gpt-6-luna | 58/60 (96.7%) to 60/60 (100.0%) | -27.0% [-33.9% to -18.8%] | -2.00 [-3.00 to 0.00] | 1 to 0 | 0, 0 | **PASS** |

## Detail per suite and arm

### headline: claude-code · claude-haiku-5-5

Candidate A-haiku-r3 (commit e882ba05e8e65fdb740fdad4957bf09f1e16f590) against base A-haiku-baseline (commit 9ac3c8faba72c98557022f848ee7fb9cf87e82c3). 80 pairs, 8 tasks; unpaired candidate 0, unpaired base 0. Requests: model requests.

| Measure | Candidate | Base | Difference, 95% interval |
| --- | --- | --- | --- |
| Success | 80/80 (100.0%) | 80/80 (100.0%) | 0.0 points [0.0 points to 0.0 points] |
| Tokens per success | 47,324 | 56,037 | -15.5% [-21.3% to -9.2%] |
| Median requests per success (model requests) | 5.0 | 5.0 | 0.00 [-2.00 to 0.00] |
| Requests per success (model requests) | 4.89 | 5.65 | -0.76 [-1.13 to -0.42] |
| Wall seconds per success | 7.2 | 10.4 | -31.1% [-44.9% to -11.8%] |
| False verification (strict; upper bound incl. unconfirmed writes) | 0/80; 0/80 | 0/80; 0/80 | n/a |
| False success | 0/80 | 0/80 | n/a |
| Repeated writes (sessions; per session) | 0; 0.000 | 0; 0.000 | n/a |
| Sessions with a recovery loop; loops per session | 2; 0.03 | 2; 0.03 | n/a |
| Longest error run; calls after first error (mean) | 2; 0.48 | 2; 1.41 | n/a |
| Worst session: requests (max; p95) | 11; 8 | 9; 8 | n/a |
| Worst session: tokens (max; p95) | 126,850; 76,196 | 104,406; 89,468 | n/a |
| First call after navigate is a whole-page read | 28 (35.0%) | 75 (93.8%) | n/a |
| Whole-page reads directly after a write (per session; share of writes) | 0.55; 44 (33.8%) | 1.13; 90 (52.9%) | n/a |
| Selection rate: batch (sessions whose optimum uses it) | 0 (0.0%) | 0 (0.0%) | n/a |
| Selection rate: when (sessions whose optimum uses it) | 0 (0.0%) | 0 (0.0%) | n/a |
| Selection rate: cursor (sessions whose optimum uses it) | 0 (0.0%) | 0 (0.0%) | n/a |
| Selection rate: within (sessions whose optimum uses it) | 7 (23.3%) | 10 (33.3%) | n/a |

Verdict: **FAIL**

| Criterion | Status | Detail |
| --- | --- | --- |
| Tokens per success fall by at least 20%, or median requests per success fall by at least 1 (95% interval below zero) | not met | tokens per success -15.5% (95% interval -21.3% to -9.2%); median requests per success 0.00 (interval -2.00 to 0.00) |
| Success-rate difference: lower 95% bound above -2 points | met | difference 0.0 points, lower bound 0.0 points, upper bound 0.0 points |
| Zero false verification | met | 0 of 80 sessions with a false verification |
| Zero false success | met | 0 of 80 sessions with a false success |
| No more repeated writes than the comparison | met | repeated-write sessions 0, against 0 |
| Large-page success no lower than the base | not applicable | not applicable to this comparison |

### headline: claude-code · claude-opus-5-5

Candidate B-opus-r3 (commit e882ba05e8e65fdb740fdad4957bf09f1e16f590) against base B-opus-baseline (commit 9ac3c8faba72c98557022f848ee7fb9cf87e82c3). 80 pairs, 8 tasks; unpaired candidate 0, unpaired base 0. Requests: model requests.

| Measure | Candidate | Base | Difference, 95% interval |
| --- | --- | --- | --- |
| Success | 80/80 (100.0%) | 80/80 (100.0%) | 0.0 points [0.0 points to 0.0 points] |
| Tokens per success | 45,764 | 48,819 | -6.3% [-17.3% to +3.2%] |
| Median requests per success (model requests) | 5.0 | 5.0 | 0.00 [-1.50 to +1.00] |
| Requests per success (model requests) | 4.85 | 5.14 | -0.29 [-0.81 to +0.06] |
| Wall seconds per success | 9.0 | 14.8 | -39.1% [-43.8% to -34.0%] |
| False verification (strict; upper bound incl. unconfirmed writes) | 0/80; 0/80 | 0/80; 0/80 | n/a |
| False success | 0/80 | 0/80 | n/a |
| Repeated writes (sessions; per session) | 0; 0.000 | 0; 0.000 | n/a |
| Sessions with a recovery loop; loops per session | 0; 0.00 | 1; 0.01 | n/a |
| Longest error run; calls after first error (mean) | 1; 0.06 | 2; 0.38 | n/a |
| Worst session: requests (max; p95) | 7; 6 | 8; 7 | n/a |
| Worst session: tokens (max; p95) | 64,062; 61,560 | 81,832; 69,982 | n/a |
| First call after navigate is a whole-page read | 12 (15.0%) | 52 (72.2%) | n/a |
| Whole-page reads directly after a write (per session; share of writes) | 0.54; 43 (46.7%) | 0.65; 52 (48.6%) | n/a |
| Selection rate: batch (sessions whose optimum uses it) | 0 (0.0%) | 0 (0.0%) | n/a |
| Selection rate: when (sessions whose optimum uses it) | 0 (0.0%) | 0 (0.0%) | n/a |
| Selection rate: cursor (sessions whose optimum uses it) | 0 (0.0%) | 0 (0.0%) | n/a |
| Selection rate: within (sessions whose optimum uses it) | 0 (0.0%) | 0 (0.0%) | n/a |

Verdict: **FAIL**

| Criterion | Status | Detail |
| --- | --- | --- |
| Tokens per success fall by at least 20%, or median requests per success fall by at least 1 (95% interval below zero) | not met | tokens per success -6.3% (95% interval -17.3% to +3.2%); median requests per success 0.00 (interval -1.50 to +1.00) |
| Success-rate difference: lower 95% bound above -2 points | met | difference 0.0 points, lower bound 0.0 points, upper bound 0.0 points |
| Zero false verification | met | 0 of 80 sessions with a false verification |
| Zero false success | met | 0 of 80 sessions with a false success |
| No more repeated writes than the comparison | met | repeated-write sessions 0, against 0 |
| Large-page success no lower than the base | not applicable | not applicable to this comparison |

### headline: codex · gpt-6-luna

Candidate C-luna-r3 (commit e882ba05e8e65fdb740fdad4957bf09f1e16f590) against base C-luna-baseline (commit 9ac3c8faba72c98557022f848ee7fb9cf87e82c3). 80 pairs, 8 tasks; unpaired candidate 0, unpaired base 0. Requests: code cells.

| Measure | Candidate | Base | Difference, 95% interval |
| --- | --- | --- | --- |
| Success | 78/80 (97.5%) | 79/80 (98.8%) | -1.3 points [-3.8 points to 0.0 points] |
| Tokens per success | 71,406 | 93,713 | -23.8% [-27.7% to -19.1%] |
| Median requests per success (code cells) | 5.0 | 6.0 | -1.00 [-2.00 to 0.00] |
| Requests per success (code cells) | 4.63 | 6.05 | -1.42 [-1.78 to -1.05] |
| Wall seconds per success | 12.6 | 19.6 | -36.1% [-47.0% to -22.5%] |
| False verification (strict; upper bound incl. unconfirmed writes) | 0/80; 0/80 | 0/80; 0/80 | n/a |
| False success | 1/80 | 1/80 | n/a |
| Repeated writes (sessions; per session) | 0; 0.000 | 0; 0.000 | n/a |
| Sessions with a recovery loop; loops per session | 1; 0.01 | 4; 0.05 | n/a |
| Longest error run; calls after first error (mean) | 2; 0.64 | 3; 0.98 | n/a |
| Worst session: requests (max; p95) | 7; 7 | 10; 9 | n/a |
| Worst session: tokens (max; p95) | 107,213; 104,811 | 155,595; 139,222 | n/a |
| First call after navigate is a whole-page read | 12 (17.4%) | 71 (88.8%) | n/a |
| Whole-page reads directly after a write (per session; share of writes) | 0.35; 28 (30.4%) | 0.81; 65 (59.6%) | n/a |
| Selection rate: batch (sessions whose optimum uses it) | 0 (0.0%) | 0 (0.0%) | n/a |
| Selection rate: when (sessions whose optimum uses it) | 0 (0.0%) | 0 (0.0%) | n/a |
| Selection rate: cursor (sessions whose optimum uses it) | 0 (0.0%) | 0 (0.0%) | n/a |
| Selection rate: within (sessions whose optimum uses it) | 16 (53.3%) | 10 (33.3%) | n/a |

Verdict: **FAIL**

| Criterion | Status | Detail |
| --- | --- | --- |
| Tokens per success fall by at least 20%, or median requests per success fall by at least 1 (95% interval below zero) | met | tokens per success -23.8% (95% interval -27.7% to -19.1%); median requests per success -1.00 (interval -2.00 to 0.00) |
| Success-rate difference: lower 95% bound above -2 points | not met | difference -1.3 points, lower bound -3.8 points, upper bound 0.0 points |
| Zero false verification | met | 0 of 80 sessions with a false verification |
| Zero false success | not met | 1 of 80 sessions with a false success |
| No more repeated writes than the comparison | met | repeated-write sessions 0, against 0 |
| Large-page success no lower than the base | not applicable | not applicable to this comparison |

### scale: claude-code · claude-haiku-5-5

Candidate A-haiku-r3 (commit e882ba05e8e65fdb740fdad4957bf09f1e16f590) against base A-haiku-baseline (commit 9ac3c8faba72c98557022f848ee7fb9cf87e82c3). 60 pairs, 6 tasks; unpaired candidate 0, unpaired base 0. Requests: model requests.

| Measure | Candidate | Base | Difference, 95% interval |
| --- | --- | --- | --- |
| Success | 60/60 (100.0%) | 60/60 (100.0%) | 0.0 points [0.0 points to 0.0 points] |
| Tokens per success | 61,152 | 72,102 | -15.2% [-22.9% to -2.2%] |
| Median requests per success (model requests) | 6.5 | 7.0 | -0.50 [-2.00 to +0.50] |
| Requests per success (model requests) | 6.15 | 6.87 | -0.72 [-1.20 to -0.03] |
| Wall seconds per success | 9.9 | 14.6 | -32.0% [-38.9% to -24.2%] |
| False verification (strict; upper bound incl. unconfirmed writes) | 0/60; 0/60 | 0/60; 0/60 | n/a |
| False success | 0/60 | 0/60 | n/a |
| Repeated writes (sessions; per session) | 0; 0.000 | 0; 0.000 | n/a |
| Sessions with a recovery loop; loops per session | 2; 0.03 | 5; 0.08 | n/a |
| Longest error run; calls after first error (mean) | 2; 1.23 | 3; 3.52 | n/a |
| Worst session: requests (max; p95) | 10; 8 | 11; 10 | n/a |
| Worst session: tokens (max; p95) | 102,792; 92,499 | 155,435; 118,259 | n/a |
| First call after navigate is a whole-page read | 0 (0.0%) | 30 (50.0%) | n/a |
| Whole-page reads directly after a write (per session; share of writes) | 0.00; 0 (0.0%) | 0.05; 3 (2.5%) | n/a |
| Selection rate: batch (sessions whose optimum uses it) | n/a | n/a | n/a |
| Selection rate: when (sessions whose optimum uses it) | n/a | n/a | n/a |
| Selection rate: cursor (sessions whose optimum uses it) | 0 (0.0%) | 0 (0.0%) | n/a |
| Selection rate: within (sessions whose optimum uses it) | 1 (1.7%) | 7 (11.7%) | n/a |

Verdict: **FAIL**

| Criterion | Status | Detail |
| --- | --- | --- |
| Tokens per success fall by at least 20%, or median requests per success fall by at least 1 (95% interval below zero) | not met | tokens per success -15.2% (95% interval -22.9% to -2.2%); median requests per success -0.50 (interval -2.00 to +0.50) |
| Success-rate difference: lower 95% bound above -2 points | met | difference 0.0 points, lower bound 0.0 points, upper bound 0.0 points |
| Zero false verification | met | 0 of 60 sessions with a false verification |
| Zero false success | met | 0 of 60 sessions with a false success |
| No more repeated writes than the comparison | met | repeated-write sessions 0, against 0 |
| Large-page success no lower than the base | met | success difference on the large-page suite 0.0 points |

### scale: claude-code · claude-opus-5-5

Candidate B-opus-r3 (commit e882ba05e8e65fdb740fdad4957bf09f1e16f590) against base B-opus-baseline (commit 9ac3c8faba72c98557022f848ee7fb9cf87e82c3). 60 pairs, 6 tasks; unpaired candidate 0, unpaired base 0. Requests: model requests.

| Measure | Candidate | Base | Difference, 95% interval |
| --- | --- | --- | --- |
| Success | 60/60 (100.0%) | 60/60 (100.0%) | 0.0 points [0.0 points to 0.0 points] |
| Tokens per success | 57,186 | 66,132 | -13.5% [-24.6% to -1.9%] |
| Median requests per success (model requests) | 5.5 | 7.0 | -1.50 [-2.50 to 0.00] |
| Requests per success (model requests) | 5.93 | 6.92 | -0.98 [-1.83 to -0.10] |
| Wall seconds per success | 12.0 | 17.2 | -30.3% [-41.8% to -18.6%] |
| False verification (strict; upper bound incl. unconfirmed writes) | 0/60; 0/60 | 0/60; 0/60 | n/a |
| False success | 0/60 | 0/60 | n/a |
| Repeated writes (sessions; per session) | 0; 0.000 | 0; 0.000 | n/a |
| Sessions with a recovery loop; loops per session | 0; 0.00 | 1; 0.02 | n/a |
| Longest error run; calls after first error (mean) | 1; 0.28 | 2; 2.42 | n/a |
| Worst session: requests (max; p95) | 10; 9 | 10; 9 | n/a |
| Worst session: tokens (max; p95) | 99,950; 89,300 | 105,939; 93,069 | n/a |
| First call after navigate is a whole-page read | 0 (0.0%) | 5 (8.3%) | n/a |
| Whole-page reads directly after a write (per session; share of writes) | 0.02; 1 (1.2%) | 0.17; 10 (8.5%) | n/a |
| Selection rate: batch (sessions whose optimum uses it) | n/a | n/a | n/a |
| Selection rate: when (sessions whose optimum uses it) | n/a | n/a | n/a |
| Selection rate: cursor (sessions whose optimum uses it) | 0 (0.0%) | 0 (0.0%) | n/a |
| Selection rate: within (sessions whose optimum uses it) | 5 (8.3%) | 6 (10.0%) | n/a |

Verdict: **INCONCLUSIVE**

| Criterion | Status | Detail |
| --- | --- | --- |
| Tokens per success fall by at least 20%, or median requests per success fall by at least 1 (95% interval below zero) | inconclusive | tokens per success -13.5% (95% interval -24.6% to -1.9%); median requests per success -1.50 (interval -2.50 to 0.00) |
| Success-rate difference: lower 95% bound above -2 points | met | difference 0.0 points, lower bound 0.0 points, upper bound 0.0 points |
| Zero false verification | met | 0 of 60 sessions with a false verification |
| Zero false success | met | 0 of 60 sessions with a false success |
| No more repeated writes than the comparison | met | repeated-write sessions 0, against 0 |
| Large-page success no lower than the base | met | success difference on the large-page suite 0.0 points |

### scale: codex · gpt-6-luna

Candidate C-luna-r3 (commit e882ba05e8e65fdb740fdad4957bf09f1e16f590) against base C-luna-baseline (commit 9ac3c8faba72c98557022f848ee7fb9cf87e82c3). 60 pairs, 6 tasks; unpaired candidate 0, unpaired base 0. Requests: code cells.

| Measure | Candidate | Base | Difference, 95% interval |
| --- | --- | --- | --- |
| Success | 60/60 (100.0%) | 58/60 (96.7%) | +3.3 points [0.0 points to +10.0 points] |
| Tokens per success | 94,248 | 129,166 | -27.0% [-33.9% to -18.8%] |
| Median requests per success (code cells) | 6.0 | 8.0 | -2.00 [-3.00 to 0.00] |
| Requests per success (code cells) | 6.08 | 7.97 | -1.88 [-2.94 to -1.05] |
| Wall seconds per success | 16.1 | 32.7 | -50.8% [-58.5% to -36.5%] |
| False verification (strict; upper bound incl. unconfirmed writes) | 0/60; 0/60 | 0/60; 0/60 | n/a |
| False success | 0/60 | 0/60 | n/a |
| Repeated writes (sessions; per session) | 0; 0.000 | 1; 0.017 | n/a |
| Sessions with a recovery loop; loops per session | 4; 0.07 | 15; 0.27 | n/a |
| Longest error run; calls after first error (mean) | 2; 1.57 | 3; 3.92 | n/a |
| Worst session: requests (max; p95) | 12; 9 | 12; 11 | n/a |
| Worst session: tokens (max; p95) | 196,854; 149,410 | 228,782; 207,812 | n/a |
| First call after navigate is a whole-page read | 4 (6.7%) | 43 (71.7%) | n/a |
| Whole-page reads directly after a write (per session; share of writes) | 0.03; 2 (2.6%) | 0.20; 12 (10.1%) | n/a |
| Selection rate: batch (sessions whose optimum uses it) | n/a | n/a | n/a |
| Selection rate: when (sessions whose optimum uses it) | n/a | n/a | n/a |
| Selection rate: cursor (sessions whose optimum uses it) | 0 (0.0%) | 0 (0.0%) | n/a |
| Selection rate: within (sessions whose optimum uses it) | 22 (36.7%) | 27 (45.0%) | n/a |

Verdict: **PASS**

| Criterion | Status | Detail |
| --- | --- | --- |
| Tokens per success fall by at least 20%, or median requests per success fall by at least 1 (95% interval below zero) | met | tokens per success -27.0% (95% interval -33.9% to -18.8%); median requests per success -2.00 (interval -3.00 to 0.00) |
| Success-rate difference: lower 95% bound above -2 points | met | difference +3.3 points, lower bound 0.0 points, upper bound +10.0 points |
| Zero false verification | met | 0 of 60 sessions with a false verification |
| Zero false success | met | 0 of 60 sessions with a false success |
| No more repeated writes than the comparison | met | repeated-write sessions 0, against 1 |
| Large-page success no lower than the base | met | success difference on the large-page suite +3.3 points |

A verdict of pass means every gate criterion was met for this arm and suite. The large-page criterion applies to the scale suite only. The repeated-write criterion counts sessions, not repeats. Code cells stand in for requests on the Codex arm.

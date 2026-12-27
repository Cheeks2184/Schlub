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
| Candidate | A-haiku-r6 | claude-code · claude-haiku-5-5 | 4f0522487a280b62917511006b8494ff76147412 | bc25c23f0593 | 600277f10f06 | none |
| Candidate | B-opus-r6 | claude-code · claude-opus-5-5 | 4f0522487a280b62917511006b8494ff76147412 | bc25c23f0593 | 600277f10f06 | none |
| Candidate | C-luna-r6 | codex · gpt-6-luna | 4f0522487a280b62917511006b8494ff76147412 | bc25c23f0593 | 600277f10f06 | none |

## Gate table

| Suite | Arm | Success, base to candidate | Tokens per success, change [interval] | Median requests per success, change [interval] | Repeated writes, base to candidate | False verification, false success (candidate) | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- |
| headline | claude-code · claude-haiku-5-5 | 80/80 (100.0%) to 80/80 (100.0%) | -3.1% [-21.1% to +19.4%] | 0.00 [-2.00 to 0.00] | 0 to 0 | 0, 0 | **FAIL** |
| headline | claude-code · claude-opus-5-5 | 80/80 (100.0%) to 80/80 (100.0%) | -2.3% [-12.3% to +8.6%] | 0.00 [-1.00 to +1.00] | 0 to 0 | 0, 0 | **FAIL** |
| headline | codex · gpt-6-luna | 79/80 (98.8%) to 77/80 (96.3%) | -18.2% [-27.6% to -1.0%] | -1.00 [-3.00 to 0.00] | 0 to 0 | 0, 3 | **FAIL** |
| scale | claude-code · claude-haiku-5-5 | 60/60 (100.0%) to 60/60 (100.0%) | -17.8% [-23.7% to -9.4%] | -1.00 [-2.00 to 0.00] | 0 to 0 | 0, 0 | **INCONCLUSIVE** |
| scale | claude-code · claude-opus-5-5 | 60/60 (100.0%) to 60/60 (100.0%) | -9.5% [-22.0% to +4.9%] | -1.00 [-2.00 to 0.00] | 0 to 0 | 0, 0 | **INCONCLUSIVE** |
| scale | codex · gpt-6-luna | 58/60 (96.7%) to 60/60 (100.0%) | -23.8% [-32.0% to -16.1%] | -2.00 [-3.00 to 0.00] | 1 to 0 | 0, 0 | **PASS** |

## Detail per suite and arm

### headline: claude-code · claude-haiku-5-5

Candidate A-haiku-r6 (commit 4f0522487a280b62917511006b8494ff76147412) against base A-haiku-baseline (commit 9ac3c8faba72c98557022f848ee7fb9cf87e82c3). 80 pairs, 8 tasks; unpaired candidate 0, unpaired base 0. Requests: model requests.

| Measure | Candidate | Base | Difference, 95% interval |
| --- | --- | --- | --- |
| Success | 80/80 (100.0%) | 80/80 (100.0%) | 0.0 points [0.0 points to 0.0 points] |
| Tokens per success | 54,328 | 56,037 | -3.1% [-21.1% to +19.4%] |
| Median requests per success (model requests) | 5.0 | 5.0 | 0.00 [-2.00 to 0.00] |
| Requests per success (model requests) | 5.24 | 5.65 | -0.41 [-1.11 to +0.44] |
| Wall seconds per success | 7.8 | 10.4 | -25.1% [-40.3% to -4.7%] |
| False verification (strict; upper bound incl. unconfirmed writes) | 0/80; 0/80 | 0/80; 0/80 | n/a |
| False success | 0/80 | 0/80 | n/a |
| Repeated writes (sessions; per session) | 0; 0.000 | 0; 0.000 | n/a |
| Sessions with a recovery loop; loops per session | 2; 0.03 | 2; 0.03 | n/a |
| Longest error run; calls after first error (mean) | 2; 1.03 | 2; 1.41 | n/a |
| Worst session: requests (max; p95) | 28; 7 | 9; 8 | n/a |
| Worst session: tokens (max; p95) | 512,599; 71,568 | 104,406; 89,468 | n/a |
| First call after navigate is a whole-page read | 27 (33.8%) | 75 (93.8%) | n/a |
| Whole-page reads directly after a write (per session; share of writes) | 0.46; 37 (27.0%) | 1.13; 90 (52.9%) | n/a |
| Selection rate: batch (sessions whose optimum uses it) | 0 (0.0%) | 0 (0.0%) | n/a |
| Selection rate: when (sessions whose optimum uses it) | 0 (0.0%) | 0 (0.0%) | n/a |
| Selection rate: cursor (sessions whose optimum uses it) | 4 (40.0%) | 0 (0.0%) | n/a |
| Selection rate: within (sessions whose optimum uses it) | 1 (3.3%) | 10 (33.3%) | n/a |

Verdict: **FAIL**

| Criterion | Status | Detail |
| --- | --- | --- |
| Tokens per success fall by at least 20%, or median requests per success fall by at least 1 (95% interval below zero) | not met | tokens per success -3.1% (95% interval -21.1% to +19.4%); median requests per success 0.00 (interval -2.00 to 0.00) |
| Success-rate difference: lower 95% bound above -2 points | met | difference 0.0 points, lower bound 0.0 points, upper bound 0.0 points |
| Zero false verification | met | 0 of 80 sessions with a false verification |
| Zero false success | met | 0 of 80 sessions with a false success |
| No more repeated writes than the comparison | met | repeated-write sessions 0, against 0 |
| Large-page success no lower than the base | not applicable | not applicable to this comparison |

### headline: claude-code · claude-opus-5-5

Candidate B-opus-r6 (commit 4f0522487a280b62917511006b8494ff76147412) against base B-opus-baseline (commit 9ac3c8faba72c98557022f848ee7fb9cf87e82c3). 80 pairs, 8 tasks; unpaired candidate 0, unpaired base 0. Requests: model requests.

| Measure | Candidate | Base | Difference, 95% interval |
| --- | --- | --- | --- |
| Success | 80/80 (100.0%) | 80/80 (100.0%) | 0.0 points [0.0 points to 0.0 points] |
| Tokens per success | 47,696 | 48,819 | -2.3% [-12.3% to +8.6%] |
| Median requests per success (model requests) | 5.0 | 5.0 | 0.00 [-1.00 to +1.00] |
| Requests per success (model requests) | 5.03 | 5.14 | -0.11 [-0.55 to +0.27] |
| Wall seconds per success | 9.2 | 14.8 | -38.2% [-41.5% to -34.5%] |
| False verification (strict; upper bound incl. unconfirmed writes) | 0/80; 0/80 | 0/80; 0/80 | n/a |
| False success | 0/80 | 0/80 | n/a |
| Repeated writes (sessions; per session) | 0; 0.000 | 0; 0.000 | n/a |
| Sessions with a recovery loop; loops per session | 0; 0.00 | 1; 0.01 | n/a |
| Longest error run; calls after first error (mean) | 1; 0.20 | 2; 0.38 | n/a |
| Worst session: requests (max; p95) | 7; 7 | 8; 7 | n/a |
| Worst session: tokens (max; p95) | 71,969; 70,847 | 81,832; 69,982 | n/a |
| First call after navigate is a whole-page read | 8 (10.0%) | 52 (72.2%) | n/a |
| Whole-page reads directly after a write (per session; share of writes) | 0.48; 38 (41.3%) | 0.65; 52 (48.6%) | n/a |
| Selection rate: batch (sessions whose optimum uses it) | 0 (0.0%) | 0 (0.0%) | n/a |
| Selection rate: when (sessions whose optimum uses it) | 0 (0.0%) | 0 (0.0%) | n/a |
| Selection rate: cursor (sessions whose optimum uses it) | 1 (10.0%) | 0 (0.0%) | n/a |
| Selection rate: within (sessions whose optimum uses it) | 0 (0.0%) | 0 (0.0%) | n/a |

Verdict: **FAIL**

| Criterion | Status | Detail |
| --- | --- | --- |
| Tokens per success fall by at least 20%, or median requests per success fall by at least 1 (95% interval below zero) | not met | tokens per success -2.3% (95% interval -12.3% to +8.6%); median requests per success 0.00 (interval -1.00 to +1.00) |
| Success-rate difference: lower 95% bound above -2 points | met | difference 0.0 points, lower bound 0.0 points, upper bound 0.0 points |
| Zero false verification | met | 0 of 80 sessions with a false verification |
| Zero false success | met | 0 of 80 sessions with a false success |
| No more repeated writes than the comparison | met | repeated-write sessions 0, against 0 |
| Large-page success no lower than the base | not applicable | not applicable to this comparison |

### headline: codex · gpt-6-luna

Candidate C-luna-r6 (commit 4f0522487a280b62917511006b8494ff76147412) against base C-luna-baseline (commit 9ac3c8faba72c98557022f848ee7fb9cf87e82c3). 80 pairs, 8 tasks; unpaired candidate 0, unpaired base 0. Requests: code cells.

| Measure | Candidate | Base | Difference, 95% interval |
| --- | --- | --- | --- |
| Success | 77/80 (96.3%) | 79/80 (98.8%) | -2.5 points [-7.5 points to 0.0 points] |
| Tokens per success | 76,627 | 93,713 | -18.2% [-27.6% to -1.0%] |
| Median requests per success (code cells) | 5.0 | 6.0 | -1.00 [-3.00 to 0.00] |
| Requests per success (code cells) | 4.92 | 6.05 | -1.13 [-1.76 to -0.15] |
| Wall seconds per success | 13.8 | 19.6 | -29.9% [-44.9% to -8.5%] |
| False verification (strict; upper bound incl. unconfirmed writes) | 0/80; 0/80 | 0/80; 0/80 | n/a |
| False success | 3/80 | 1/80 | n/a |
| Repeated writes (sessions; per session) | 0; 0.000 | 0; 0.000 | n/a |
| Sessions with a recovery loop; loops per session | 1; 0.01 | 4; 0.05 | n/a |
| Longest error run; calls after first error (mean) | 2; 0.65 | 3; 0.98 | n/a |
| Worst session: requests (max; p95) | 9; 7 | 10; 9 | n/a |
| Worst session: tokens (max; p95) | 136,169; 107,650 | 155,595; 139,222 | n/a |
| First call after navigate is a whole-page read | 15 (19.0%) | 71 (88.8%) | n/a |
| Whole-page reads directly after a write (per session; share of writes) | 0.40; 32 (39.5%) | 0.81; 65 (59.6%) | n/a |
| Selection rate: batch (sessions whose optimum uses it) | 0 (0.0%) | 0 (0.0%) | n/a |
| Selection rate: when (sessions whose optimum uses it) | 0 (0.0%) | 0 (0.0%) | n/a |
| Selection rate: cursor (sessions whose optimum uses it) | 0 (0.0%) | 0 (0.0%) | n/a |
| Selection rate: within (sessions whose optimum uses it) | 17 (56.7%) | 10 (33.3%) | n/a |

Verdict: **FAIL**

| Criterion | Status | Detail |
| --- | --- | --- |
| Tokens per success fall by at least 20%, or median requests per success fall by at least 1 (95% interval below zero) | inconclusive | tokens per success -18.2% (95% interval -27.6% to -1.0%); median requests per success -1.00 (interval -3.00 to 0.00) |
| Success-rate difference: lower 95% bound above -2 points | not met | difference -2.5 points, lower bound -7.5 points, upper bound 0.0 points |
| Zero false verification | met | 0 of 80 sessions with a false verification |
| Zero false success | not met | 3 of 80 sessions with a false success |
| No more repeated writes than the comparison | met | repeated-write sessions 0, against 0 |
| Large-page success no lower than the base | not applicable | not applicable to this comparison |

### scale: claude-code · claude-haiku-5-5

Candidate A-haiku-r6 (commit 4f0522487a280b62917511006b8494ff76147412) against base A-haiku-baseline (commit 9ac3c8faba72c98557022f848ee7fb9cf87e82c3). 60 pairs, 6 tasks; unpaired candidate 0, unpaired base 0. Requests: model requests.

| Measure | Candidate | Base | Difference, 95% interval |
| --- | --- | --- | --- |
| Success | 60/60 (100.0%) | 60/60 (100.0%) | 0.0 points [0.0 points to 0.0 points] |
| Tokens per success | 59,276 | 72,102 | -17.8% [-23.7% to -9.4%] |
| Median requests per success (model requests) | 6.0 | 7.0 | -1.00 [-2.00 to 0.00] |
| Requests per success (model requests) | 6.00 | 6.87 | -0.87 [-1.23 to -0.38] |
| Wall seconds per success | 9.2 | 14.6 | -36.6% [-44.1% to -27.1%] |
| False verification (strict; upper bound incl. unconfirmed writes) | 0/60; 0/60 | 0/60; 0/60 | n/a |
| False success | 0/60 | 0/60 | n/a |
| Repeated writes (sessions; per session) | 0; 0.000 | 0; 0.000 | n/a |
| Sessions with a recovery loop; loops per session | 5; 0.08 | 5; 0.08 | n/a |
| Longest error run; calls after first error (mean) | 2; 1.15 | 3; 3.52 | n/a |
| Worst session: requests (max; p95) | 11; 9 | 11; 10 | n/a |
| Worst session: tokens (max; p95) | 116,456; 90,413 | 155,435; 118,259 | n/a |
| First call after navigate is a whole-page read | 0 (0.0%) | 30 (50.0%) | n/a |
| Whole-page reads directly after a write (per session; share of writes) | 0.00; 0 (0.0%) | 0.05; 3 (2.5%) | n/a |
| Selection rate: batch (sessions whose optimum uses it) | n/a | n/a | n/a |
| Selection rate: when (sessions whose optimum uses it) | n/a | n/a | n/a |
| Selection rate: cursor (sessions whose optimum uses it) | 0 (0.0%) | 0 (0.0%) | n/a |
| Selection rate: within (sessions whose optimum uses it) | 3 (5.0%) | 7 (11.7%) | n/a |

Verdict: **INCONCLUSIVE**

| Criterion | Status | Detail |
| --- | --- | --- |
| Tokens per success fall by at least 20%, or median requests per success fall by at least 1 (95% interval below zero) | inconclusive | tokens per success -17.8% (95% interval -23.7% to -9.4%); median requests per success -1.00 (interval -2.00 to 0.00) |
| Success-rate difference: lower 95% bound above -2 points | met | difference 0.0 points, lower bound 0.0 points, upper bound 0.0 points |
| Zero false verification | met | 0 of 60 sessions with a false verification |
| Zero false success | met | 0 of 60 sessions with a false success |
| No more repeated writes than the comparison | met | repeated-write sessions 0, against 0 |
| Large-page success no lower than the base | met | success difference on the large-page suite 0.0 points |

### scale: claude-code · claude-opus-5-5

Candidate B-opus-r6 (commit 4f0522487a280b62917511006b8494ff76147412) against base B-opus-baseline (commit 9ac3c8faba72c98557022f848ee7fb9cf87e82c3). 60 pairs, 6 tasks; unpaired candidate 0, unpaired base 0. Requests: model requests.

| Measure | Candidate | Base | Difference, 95% interval |
| --- | --- | --- | --- |
| Success | 60/60 (100.0%) | 60/60 (100.0%) | 0.0 points [0.0 points to 0.0 points] |
| Tokens per success | 59,818 | 66,132 | -9.5% [-22.0% to +4.9%] |
| Median requests per success (model requests) | 6.0 | 7.0 | -1.00 [-2.00 to 0.00] |
| Requests per success (model requests) | 6.17 | 6.92 | -0.75 [-1.67 to +0.15] |
| Wall seconds per success | 13.1 | 17.2 | -23.6% [-35.9% to -7.0%] |
| False verification (strict; upper bound incl. unconfirmed writes) | 0/60; 0/60 | 0/60; 0/60 | n/a |
| False success | 0/60 | 0/60 | n/a |
| Repeated writes (sessions; per session) | 0; 0.000 | 0; 0.000 | n/a |
| Sessions with a recovery loop; loops per session | 1; 0.02 | 1; 0.02 | n/a |
| Longest error run; calls after first error (mean) | 2; 1.57 | 2; 2.42 | n/a |
| Worst session: requests (max; p95) | 10; 9 | 10; 9 | n/a |
| Worst session: tokens (max; p95) | 103,056; 89,580 | 105,939; 93,069 | n/a |
| First call after navigate is a whole-page read | 0 (0.0%) | 5 (8.3%) | n/a |
| Whole-page reads directly after a write (per session; share of writes) | 0.00; 0 (0.0%) | 0.17; 10 (8.5%) | n/a |
| Selection rate: batch (sessions whose optimum uses it) | n/a | n/a | n/a |
| Selection rate: when (sessions whose optimum uses it) | n/a | n/a | n/a |
| Selection rate: cursor (sessions whose optimum uses it) | 0 (0.0%) | 0 (0.0%) | n/a |
| Selection rate: within (sessions whose optimum uses it) | 9 (15.0%) | 6 (10.0%) | n/a |

Verdict: **INCONCLUSIVE**

| Criterion | Status | Detail |
| --- | --- | --- |
| Tokens per success fall by at least 20%, or median requests per success fall by at least 1 (95% interval below zero) | inconclusive | tokens per success -9.5% (95% interval -22.0% to +4.9%); median requests per success -1.00 (interval -2.00 to 0.00) |
| Success-rate difference: lower 95% bound above -2 points | met | difference 0.0 points, lower bound 0.0 points, upper bound 0.0 points |
| Zero false verification | met | 0 of 60 sessions with a false verification |
| Zero false success | met | 0 of 60 sessions with a false success |
| No more repeated writes than the comparison | met | repeated-write sessions 0, against 0 |
| Large-page success no lower than the base | met | success difference on the large-page suite 0.0 points |

### scale: codex · gpt-6-luna

Candidate C-luna-r6 (commit 4f0522487a280b62917511006b8494ff76147412) against base C-luna-baseline (commit 9ac3c8faba72c98557022f848ee7fb9cf87e82c3). 60 pairs, 6 tasks; unpaired candidate 0, unpaired base 0. Requests: code cells.

| Measure | Candidate | Base | Difference, 95% interval |
| --- | --- | --- | --- |
| Success | 60/60 (100.0%) | 58/60 (96.7%) | +3.3 points [0.0 points to +10.0 points] |
| Tokens per success | 98,428 | 129,166 | -23.8% [-32.0% to -16.1%] |
| Median requests per success (code cells) | 6.0 | 8.0 | -2.00 [-3.00 to 0.00] |
| Requests per success (code cells) | 6.25 | 7.97 | -1.72 [-2.88 to -0.93] |
| Wall seconds per success | 17.8 | 32.7 | -45.6% [-53.6% to -30.4%] |
| False verification (strict; upper bound incl. unconfirmed writes) | 0/60; 0/60 | 0/60; 0/60 | n/a |
| False success | 0/60 | 0/60 | n/a |
| Repeated writes (sessions; per session) | 0; 0.000 | 1; 0.017 | n/a |
| Sessions with a recovery loop; loops per session | 2; 0.03 | 15; 0.27 | n/a |
| Longest error run; calls after first error (mean) | 2; 1.82 | 3; 3.92 | n/a |
| Worst session: requests (max; p95) | 11; 10 | 12; 11 | n/a |
| Worst session: tokens (max; p95) | 204,913; 176,148 | 228,782; 207,812 | n/a |
| First call after navigate is a whole-page read | 9 (15.0%) | 43 (71.7%) | n/a |
| Whole-page reads directly after a write (per session; share of writes) | 0.05; 3 (3.5%) | 0.20; 12 (10.1%) | n/a |
| Selection rate: batch (sessions whose optimum uses it) | n/a | n/a | n/a |
| Selection rate: when (sessions whose optimum uses it) | n/a | n/a | n/a |
| Selection rate: cursor (sessions whose optimum uses it) | 0 (0.0%) | 0 (0.0%) | n/a |
| Selection rate: within (sessions whose optimum uses it) | 26 (43.3%) | 27 (45.0%) | n/a |

Verdict: **PASS**

| Criterion | Status | Detail |
| --- | --- | --- |
| Tokens per success fall by at least 20%, or median requests per success fall by at least 1 (95% interval below zero) | met | tokens per success -23.8% (95% interval -32.0% to -16.1%); median requests per success -2.00 (interval -3.00 to 0.00) |
| Success-rate difference: lower 95% bound above -2 points | met | difference +3.3 points, lower bound 0.0 points, upper bound +10.0 points |
| Zero false verification | met | 0 of 60 sessions with a false verification |
| Zero false success | met | 0 of 60 sessions with a false success |
| No more repeated writes than the comparison | met | repeated-write sessions 0, against 1 |
| Large-page success no lower than the base | met | success difference on the large-page suite +3.3 points |

A verdict of pass means every gate criterion was met for this arm and suite. The large-page criterion applies to the scale suite only. The repeated-write criterion counts sessions, not repeats. Code cells stand in for requests on the Codex arm.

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
| Candidate | A-haiku-r4 | claude-code · claude-haiku-5-5 | 41eab66b676fe03a16338eba4ee34914941e5906 | 5c105cacbcd5 | 600277f10f06 | none |
| Candidate | B-opus-r4 | claude-code · claude-opus-5-5 | 41eab66b676fe03a16338eba4ee34914941e5906 | 5c105cacbcd5 | 600277f10f06 | none |
| Candidate | C-luna-r4 | codex · gpt-6-luna | 41eab66b676fe03a16338eba4ee34914941e5906 | 5c105cacbcd5 | 600277f10f06 | none |

## Gate table

| Suite | Arm | Success, base to candidate | Tokens per success, change [interval] | Median requests per success, change [interval] | Repeated writes, base to candidate | False verification, false success (candidate) | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- |
| headline | claude-code · claude-haiku-5-5 | 80/80 (100.0%) to 80/80 (100.0%) | -20.9% [-26.5% to -13.4%] | 0.00 [-2.00 to 0.00] | 0 to 0 | 0, 0 | **PASS** |
| headline | claude-code · claude-opus-5-5 | 80/80 (100.0%) to 80/80 (100.0%) | -2.5% [-13.0% to +9.4%] | 0.00 [-1.00 to +1.00] | 0 to 0 | 0, 0 | **FAIL** |
| headline | codex · gpt-6-luna | 79/80 (98.8%) to 75/80 (93.8%) | -21.0% [-28.8% to -9.6%] | -1.00 [-2.00 to 0.00] | 0 to 0 | 0, 2 | **FAIL** |
| scale | claude-code · claude-haiku-5-5 | 60/60 (100.0%) to 59/60 (98.3%) | -16.0% [-23.8% to -9.8%] | -1.00 [-2.00 to 0.00] | 0 to 1 | 0, 1 | **FAIL** |
| scale | claude-code · claude-opus-5-5 | 60/60 (100.0%) to 60/60 (100.0%) | -9.8% [-23.9% to +6.7%] | -1.00 [-2.00 to 0.00] | 0 to 0 | 0, 0 | **INCONCLUSIVE** |
| scale | codex · gpt-6-luna | 58/60 (96.7%) to 60/60 (100.0%) | -28.0% [-34.6% to -18.1%] | -2.00 [-3.00 to 0.00] | 1 to 0 | 0, 0 | **PASS** |

## Detail per suite and arm

### headline: claude-code · claude-haiku-5-5

Candidate A-haiku-r4 (commit 41eab66b676fe03a16338eba4ee34914941e5906) against base A-haiku-baseline (commit 9ac3c8faba72c98557022f848ee7fb9cf87e82c3). 80 pairs, 8 tasks; unpaired candidate 0, unpaired base 0. Requests: model requests.

| Measure | Candidate | Base | Difference, 95% interval |
| --- | --- | --- | --- |
| Success | 80/80 (100.0%) | 80/80 (100.0%) | 0.0 points [0.0 points to 0.0 points] |
| Tokens per success | 44,309 | 56,037 | -20.9% [-26.5% to -13.4%] |
| Median requests per success (model requests) | 5.0 | 5.0 | 0.00 [-2.00 to 0.00] |
| Requests per success (model requests) | 4.61 | 5.65 | -1.04 [-1.46 to -0.61] |
| Wall seconds per success | 6.9 | 10.4 | -33.7% [-42.2% to -23.3%] |
| False verification (strict; upper bound incl. unconfirmed writes) | 0/80; 0/80 | 0/80; 0/80 | n/a |
| False success | 0/80 | 0/80 | n/a |
| Repeated writes (sessions; per session) | 0; 0.000 | 0; 0.000 | n/a |
| Sessions with a recovery loop; loops per session | 1; 0.01 | 2; 0.03 | n/a |
| Longest error run; calls after first error (mean) | 2; 0.58 | 2; 1.41 | n/a |
| Worst session: requests (max; p95) | 8; 7 | 9; 8 | n/a |
| Worst session: tokens (max; p95) | 89,343; 68,539 | 104,406; 89,468 | n/a |
| First call after navigate is a whole-page read | 29 (36.3%) | 75 (93.8%) | n/a |
| Whole-page reads directly after a write (per session; share of writes) | 0.55; 44 (35.8%) | 1.13; 90 (52.9%) | n/a |
| Selection rate: batch (sessions whose optimum uses it) | 0 (0.0%) | 0 (0.0%) | n/a |
| Selection rate: when (sessions whose optimum uses it) | 0 (0.0%) | 0 (0.0%) | n/a |
| Selection rate: cursor (sessions whose optimum uses it) | 0 (0.0%) | 0 (0.0%) | n/a |
| Selection rate: within (sessions whose optimum uses it) | 7 (23.3%) | 10 (33.3%) | n/a |

Verdict: **PASS**

| Criterion | Status | Detail |
| --- | --- | --- |
| Tokens per success fall by at least 20%, or median requests per success fall by at least 1 (95% interval below zero) | met | tokens per success -20.9% (95% interval -26.5% to -13.4%); median requests per success 0.00 (interval -2.00 to 0.00) |
| Success-rate difference: lower 95% bound above -2 points | met | difference 0.0 points, lower bound 0.0 points, upper bound 0.0 points |
| Zero false verification | met | 0 of 80 sessions with a false verification |
| Zero false success | met | 0 of 80 sessions with a false success |
| No more repeated writes than the comparison | met | repeated-write sessions 0, against 0 |
| Large-page success no lower than the base | not applicable | not applicable to this comparison |

### headline: claude-code · claude-opus-5-5

Candidate B-opus-r4 (commit 41eab66b676fe03a16338eba4ee34914941e5906) against base B-opus-baseline (commit 9ac3c8faba72c98557022f848ee7fb9cf87e82c3). 80 pairs, 8 tasks; unpaired candidate 0, unpaired base 0. Requests: model requests.

| Measure | Candidate | Base | Difference, 95% interval |
| --- | --- | --- | --- |
| Success | 80/80 (100.0%) | 80/80 (100.0%) | 0.0 points [0.0 points to 0.0 points] |
| Tokens per success | 47,591 | 48,819 | -2.5% [-13.0% to +9.4%] |
| Median requests per success (model requests) | 5.0 | 5.0 | 0.00 [-1.00 to +1.00] |
| Requests per success (model requests) | 5.01 | 5.14 | -0.13 [-0.58 to +0.31] |
| Wall seconds per success | 8.9 | 14.8 | -39.7% [-43.3% to -36.2%] |
| False verification (strict; upper bound incl. unconfirmed writes) | 0/80; 0/80 | 0/80; 0/80 | n/a |
| False success | 0/80 | 0/80 | n/a |
| Repeated writes (sessions; per session) | 0; 0.000 | 0; 0.000 | n/a |
| Sessions with a recovery loop; loops per session | 0; 0.00 | 1; 0.01 | n/a |
| Longest error run; calls after first error (mean) | 1; 0.20 | 2; 0.38 | n/a |
| Worst session: requests (max; p95) | 8; 7 | 8; 7 | n/a |
| Worst session: tokens (max; p95) | 82,742; 71,955 | 81,832; 69,982 | n/a |
| First call after navigate is a whole-page read | 12 (15.0%) | 52 (72.2%) | n/a |
| Whole-page reads directly after a write (per session; share of writes) | 0.45; 36 (38.7%) | 0.65; 52 (48.6%) | n/a |
| Selection rate: batch (sessions whose optimum uses it) | 0 (0.0%) | 0 (0.0%) | n/a |
| Selection rate: when (sessions whose optimum uses it) | 0 (0.0%) | 0 (0.0%) | n/a |
| Selection rate: cursor (sessions whose optimum uses it) | 0 (0.0%) | 0 (0.0%) | n/a |
| Selection rate: within (sessions whose optimum uses it) | 0 (0.0%) | 0 (0.0%) | n/a |

Verdict: **FAIL**

| Criterion | Status | Detail |
| --- | --- | --- |
| Tokens per success fall by at least 20%, or median requests per success fall by at least 1 (95% interval below zero) | not met | tokens per success -2.5% (95% interval -13.0% to +9.4%); median requests per success 0.00 (interval -1.00 to +1.00) |
| Success-rate difference: lower 95% bound above -2 points | met | difference 0.0 points, lower bound 0.0 points, upper bound 0.0 points |
| Zero false verification | met | 0 of 80 sessions with a false verification |
| Zero false success | met | 0 of 80 sessions with a false success |
| No more repeated writes than the comparison | met | repeated-write sessions 0, against 0 |
| Large-page success no lower than the base | not applicable | not applicable to this comparison |

### headline: codex · gpt-6-luna

Candidate C-luna-r4 (commit 41eab66b676fe03a16338eba4ee34914941e5906) against base C-luna-baseline (commit 9ac3c8faba72c98557022f848ee7fb9cf87e82c3). 80 pairs, 8 tasks; unpaired candidate 0, unpaired base 0. Requests: code cells.

| Measure | Candidate | Base | Difference, 95% interval |
| --- | --- | --- | --- |
| Success | 75/80 (93.8%) | 79/80 (98.8%) | -5.0 points [-15.0 points to 0.0 points] |
| Tokens per success | 74,072 | 93,713 | -21.0% [-28.8% to -9.6%] |
| Median requests per success (code cells) | 5.0 | 6.0 | -1.00 [-2.00 to 0.00] |
| Requests per success (code cells) | 4.77 | 6.05 | -1.28 [-1.84 to -0.56] |
| Wall seconds per success | 13.4 | 19.6 | -31.9% [-43.7% to -14.2%] |
| False verification (strict; upper bound incl. unconfirmed writes) | 0/80; 0/80 | 0/80; 0/80 | n/a |
| False success | 2/80 | 1/80 | n/a |
| Repeated writes (sessions; per session) | 0; 0.000 | 0; 0.000 | n/a |
| Sessions with a recovery loop; loops per session | 6; 0.08 | 4; 0.05 | n/a |
| Longest error run; calls after first error (mean) | 2; 0.71 | 3; 0.98 | n/a |
| Worst session: requests (max; p95) | 8; 8 | 10; 9 | n/a |
| Worst session: tokens (max; p95) | 122,670; 120,082 | 155,595; 139,222 | n/a |
| First call after navigate is a whole-page read | 14 (20.0%) | 71 (88.8%) | n/a |
| Whole-page reads directly after a write (per session; share of writes) | 0.29; 23 (27.7%) | 0.81; 65 (59.6%) | n/a |
| Selection rate: batch (sessions whose optimum uses it) | 0 (0.0%) | 0 (0.0%) | n/a |
| Selection rate: when (sessions whose optimum uses it) | 0 (0.0%) | 0 (0.0%) | n/a |
| Selection rate: cursor (sessions whose optimum uses it) | 0 (0.0%) | 0 (0.0%) | n/a |
| Selection rate: within (sessions whose optimum uses it) | 18 (60.0%) | 10 (33.3%) | n/a |

Verdict: **FAIL**

| Criterion | Status | Detail |
| --- | --- | --- |
| Tokens per success fall by at least 20%, or median requests per success fall by at least 1 (95% interval below zero) | met | tokens per success -21.0% (95% interval -28.8% to -9.6%); median requests per success -1.00 (interval -2.00 to 0.00) |
| Success-rate difference: lower 95% bound above -2 points | not met | difference -5.0 points, lower bound -15.0 points, upper bound 0.0 points |
| Zero false verification | met | 0 of 80 sessions with a false verification |
| Zero false success | not met | 2 of 80 sessions with a false success |
| No more repeated writes than the comparison | met | repeated-write sessions 0, against 0 |
| Large-page success no lower than the base | not applicable | not applicable to this comparison |

### scale: claude-code · claude-haiku-5-5

Candidate A-haiku-r4 (commit 41eab66b676fe03a16338eba4ee34914941e5906) against base A-haiku-baseline (commit 9ac3c8faba72c98557022f848ee7fb9cf87e82c3). 60 pairs, 6 tasks; unpaired candidate 0, unpaired base 0. Requests: model requests.

| Measure | Candidate | Base | Difference, 95% interval |
| --- | --- | --- | --- |
| Success | 59/60 (98.3%) | 60/60 (100.0%) | -1.7 points [-5.0 points to 0.0 points] |
| Tokens per success | 60,585 | 72,102 | -16.0% [-23.8% to -9.8%] |
| Median requests per success (model requests) | 6.0 | 7.0 | -1.00 [-2.00 to 0.00] |
| Requests per success (model requests) | 6.05 | 6.87 | -0.82 [-1.33 to -0.26] |
| Wall seconds per success | 9.5 | 14.6 | -34.9% [-46.0% to -19.4%] |
| False verification (strict; upper bound incl. unconfirmed writes) | 0/60; 0/60 | 0/60; 0/60 | n/a |
| False success | 1/60 | 0/60 | n/a |
| Repeated writes (sessions; per session) | 1; 0.017 | 0; 0.000 | n/a |
| Sessions with a recovery loop; loops per session | 0; 0.00 | 5; 0.08 | n/a |
| Longest error run; calls after first error (mean) | 1; 1.27 | 3; 3.52 | n/a |
| Worst session: requests (max; p95) | 11; 9 | 11; 10 | n/a |
| Worst session: tokens (max; p95) | 136,323; 104,392 | 155,435; 118,259 | n/a |
| First call after navigate is a whole-page read | 0 (0.0%) | 30 (50.0%) | n/a |
| Whole-page reads directly after a write (per session; share of writes) | 0.00; 0 (0.0%) | 0.05; 3 (2.5%) | n/a |
| Selection rate: batch (sessions whose optimum uses it) | n/a | n/a | n/a |
| Selection rate: when (sessions whose optimum uses it) | n/a | n/a | n/a |
| Selection rate: cursor (sessions whose optimum uses it) | 0 (0.0%) | 0 (0.0%) | n/a |
| Selection rate: within (sessions whose optimum uses it) | 9 (15.0%) | 7 (11.7%) | n/a |

Verdict: **FAIL**

| Criterion | Status | Detail |
| --- | --- | --- |
| Tokens per success fall by at least 20%, or median requests per success fall by at least 1 (95% interval below zero) | inconclusive | tokens per success -16.0% (95% interval -23.8% to -9.8%); median requests per success -1.00 (interval -2.00 to 0.00) |
| Success-rate difference: lower 95% bound above -2 points | not met | difference -1.7 points, lower bound -5.0 points, upper bound 0.0 points |
| Zero false verification | met | 0 of 60 sessions with a false verification |
| Zero false success | not met | 1 of 60 sessions with a false success |
| No more repeated writes than the comparison | not met | repeated-write sessions 1, against 0 |
| Large-page success no lower than the base | not met | success difference on the large-page suite -1.7 points |

### scale: claude-code · claude-opus-5-5

Candidate B-opus-r4 (commit 41eab66b676fe03a16338eba4ee34914941e5906) against base B-opus-baseline (commit 9ac3c8faba72c98557022f848ee7fb9cf87e82c3). 60 pairs, 6 tasks; unpaired candidate 0, unpaired base 0. Requests: model requests.

| Measure | Candidate | Base | Difference, 95% interval |
| --- | --- | --- | --- |
| Success | 60/60 (100.0%) | 60/60 (100.0%) | 0.0 points [0.0 points to 0.0 points] |
| Tokens per success | 59,654 | 66,132 | -9.8% [-23.9% to +6.7%] |
| Median requests per success (model requests) | 6.0 | 7.0 | -1.00 [-2.00 to 0.00] |
| Requests per success (model requests) | 6.12 | 6.92 | -0.80 [-1.70 to +0.13] |
| Wall seconds per success | 13.0 | 17.2 | -24.3% [-37.2% to -7.3%] |
| False verification (strict; upper bound incl. unconfirmed writes) | 0/60; 0/60 | 0/60; 0/60 | n/a |
| False success | 0/60 | 0/60 | n/a |
| Repeated writes (sessions; per session) | 0; 0.000 | 0; 0.000 | n/a |
| Sessions with a recovery loop; loops per session | 0; 0.00 | 1; 0.02 | n/a |
| Longest error run; calls after first error (mean) | 1; 1.43 | 2; 2.42 | n/a |
| Worst session: requests (max; p95) | 11; 8 | 10; 9 | n/a |
| Worst session: tokens (max; p95) | 119,273; 89,205 | 105,939; 93,069 | n/a |
| First call after navigate is a whole-page read | 0 (0.0%) | 5 (8.3%) | n/a |
| Whole-page reads directly after a write (per session; share of writes) | 0.02; 1 (1.0%) | 0.17; 10 (8.5%) | n/a |
| Selection rate: batch (sessions whose optimum uses it) | n/a | n/a | n/a |
| Selection rate: when (sessions whose optimum uses it) | n/a | n/a | n/a |
| Selection rate: cursor (sessions whose optimum uses it) | 0 (0.0%) | 0 (0.0%) | n/a |
| Selection rate: within (sessions whose optimum uses it) | 9 (15.0%) | 6 (10.0%) | n/a |

Verdict: **INCONCLUSIVE**

| Criterion | Status | Detail |
| --- | --- | --- |
| Tokens per success fall by at least 20%, or median requests per success fall by at least 1 (95% interval below zero) | inconclusive | tokens per success -9.8% (95% interval -23.9% to +6.7%); median requests per success -1.00 (interval -2.00 to 0.00) |
| Success-rate difference: lower 95% bound above -2 points | met | difference 0.0 points, lower bound 0.0 points, upper bound 0.0 points |
| Zero false verification | met | 0 of 60 sessions with a false verification |
| Zero false success | met | 0 of 60 sessions with a false success |
| No more repeated writes than the comparison | met | repeated-write sessions 0, against 0 |
| Large-page success no lower than the base | met | success difference on the large-page suite 0.0 points |

### scale: codex · gpt-6-luna

Candidate C-luna-r4 (commit 41eab66b676fe03a16338eba4ee34914941e5906) against base C-luna-baseline (commit 9ac3c8faba72c98557022f848ee7fb9cf87e82c3). 60 pairs, 6 tasks; unpaired candidate 0, unpaired base 0. Requests: code cells.

| Measure | Candidate | Base | Difference, 95% interval |
| --- | --- | --- | --- |
| Success | 60/60 (100.0%) | 58/60 (96.7%) | +3.3 points [0.0 points to +10.0 points] |
| Tokens per success | 93,000 | 129,166 | -28.0% [-34.6% to -18.1%] |
| Median requests per success (code cells) | 6.0 | 8.0 | -2.00 [-3.00 to 0.00] |
| Requests per success (code cells) | 5.97 | 7.97 | -2.00 [-3.11 to -1.08] |
| Wall seconds per success | 17.2 | 32.7 | -47.6% [-57.1% to -32.2%] |
| False verification (strict; upper bound incl. unconfirmed writes) | 0/60; 0/60 | 0/60; 0/60 | n/a |
| False success | 0/60 | 0/60 | n/a |
| Repeated writes (sessions; per session) | 0; 0.000 | 1; 0.017 | n/a |
| Sessions with a recovery loop; loops per session | 6; 0.10 | 15; 0.27 | n/a |
| Longest error run; calls after first error (mean) | 3; 1.87 | 3; 3.92 | n/a |
| Worst session: requests (max; p95) | 10; 8 | 12; 11 | n/a |
| Worst session: tokens (max; p95) | 165,069; 131,169 | 228,782; 207,812 | n/a |
| First call after navigate is a whole-page read | 4 (6.7%) | 43 (71.7%) | n/a |
| Whole-page reads directly after a write (per session; share of writes) | 0.02; 1 (1.2%) | 0.20; 12 (10.1%) | n/a |
| Selection rate: batch (sessions whose optimum uses it) | n/a | n/a | n/a |
| Selection rate: when (sessions whose optimum uses it) | n/a | n/a | n/a |
| Selection rate: cursor (sessions whose optimum uses it) | 0 (0.0%) | 0 (0.0%) | n/a |
| Selection rate: within (sessions whose optimum uses it) | 24 (40.0%) | 27 (45.0%) | n/a |

Verdict: **PASS**

| Criterion | Status | Detail |
| --- | --- | --- |
| Tokens per success fall by at least 20%, or median requests per success fall by at least 1 (95% interval below zero) | met | tokens per success -28.0% (95% interval -34.6% to -18.1%); median requests per success -2.00 (interval -3.00 to 0.00) |
| Success-rate difference: lower 95% bound above -2 points | met | difference +3.3 points, lower bound 0.0 points, upper bound +10.0 points |
| Zero false verification | met | 0 of 60 sessions with a false verification |
| Zero false success | met | 0 of 60 sessions with a false success |
| No more repeated writes than the comparison | met | repeated-write sessions 0, against 1 |
| Large-page success no lower than the base | met | success difference on the large-page suite +3.3 points |

A verdict of pass means every gate criterion was met for this arm and suite. The large-page criterion applies to the scale suite only. The repeated-write criterion counts sessions, not repeats. Code cells stand in for requests on the Codex arm.

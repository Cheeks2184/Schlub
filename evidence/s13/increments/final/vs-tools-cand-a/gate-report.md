# S13 efficiency gate: baseline

Every tool against Schlub, per suite and arm. Pairs are the same task and seed on two tools in one job. The interval is a 95% task-cluster bootstrap interval (`compare.mjs` method, seed 20261223, 2,000 resamples). The strongest other tool is the one with the highest success rate on the same suite and arm; a tie goes to the lower tokens per success, and a further tie to the tool name in alphabetical order.

Tokens per success are input tokens (cache reads included) plus output tokens, over every valid session, failed attempts included, divided by verified successes. Requests are model requests for Claude Code; Codex reports no request count, so its figure is **code cells** and is labelled wherever it appears. The median is over successful sessions only. Differences are arm minus base; tokens and wall time are relative.

The other tools' rows come from the base build (the first table's jobs). Each arm's Schlub rows come from the --schlub-from job named in the second table, after its cross-build check against the base job.

| Role | Job | Arm | Commit | Schlub SHA-256 | Fixture SHA-256 | Experiments |
| --- | --- | --- | --- | --- | --- | --- |
| Base build: other tools' rows | A-haiku | claude-code · claude-haiku-5-5 | 9ac3c8faba72 | 99c2dddc26a5 | bfcb6d3510cc | none |
| Base build: other tools' rows | B-opus | claude-code · claude-opus-5-5 | 9ac3c8faba72 | 99c2dddc26a5 | bfcb6d3510cc | none |
| Base build: other tools' rows | C-luna | codex · gpt-6-luna | 9ac3c8faba72 | 99c2dddc26a5 | bfcb6d3510cc | none |
| Schlub rows | A-haiku-cand-a | claude-code · claude-haiku-5-5 | 58892bcf2883 | 38c671d9c367 | b977830d1256 | quiet-stop, outcome-evidence, orient, single-copy |
| Schlub rows | B-opus-cand-a | claude-code · claude-opus-5-5 | 58892bcf2883 | 38c671d9c367 | b977830d1256 | quiet-stop, outcome-evidence, orient, single-copy |
| Schlub rows | C-luna-cand-a | codex · gpt-6-luna | 58892bcf2883 | 38c671d9c367 | b977830d1256 | quiet-stop, outcome-evidence, orient, single-copy |

Cross-build options in use: --candidate-experiments and --allow-fixture-change.

**The difference is the build plus experiments.** Each difference is the candidate build plus the Schlub experiments listed for its arm, not the build alone. The base runs no experiments.

- claude-code · claude-haiku-5-5: candidate A-haiku-cand-a runs quiet-stop, outcome-evidence, orient, single-copy; base A-haiku runs none.
- claude-code · claude-opus-5-5: candidate B-opus-cand-a runs quiet-stop, outcome-evidence, orient, single-copy; base B-opus runs none.
- codex · gpt-6-luna: candidate C-luna-cand-a runs quiet-stop, outcome-evidence, orient, single-copy; base C-luna runs none.

**Fixture changed between builds (allowed by --allow-fixture-change).** The test site differs between the builds, so a difference may come from the site as well as the build.

- claude-code · claude-haiku-5-5: base fixture bfcb6d3510cc, candidate fixture b977830d1256.
- claude-code · claude-opus-5-5: base fixture bfcb6d3510cc, candidate fixture b977830d1256.
- codex · gpt-6-luna: base fixture bfcb6d3510cc, candidate fixture b977830d1256.

## Gate table: Schlub against the strongest other tool

| Suite | Arm | Schlub success | Strongest other | Its success | Tokens per success, Schlub vs other | Median requests per success, Schlub vs other | Verdict | Criteria not met or inconclusive |
| --- | --- | ---: | --- | ---: | --- | --- | --- | --- |
| headline (8 tasks) | claude-code · claude-haiku-5-5 | 80/80 (100.0%) | agent-browser (CLI via Bash) | 72/80 (90.0%) | -55.6% [-67.1% to -38.5%] | -2.00 [-5.00 to -1.00] | **PASS** | none |
| headline (8 tasks) | claude-code · claude-opus-5-5 | 80/80 (100.0%) | Playwright MCP | 80/80 (100.0%) | -21.1% [-35.2% to -5.2%] | 0.00 [-2.00 to +1.00] | **PASS** | none |
| headline (8 tasks) | codex · gpt-6-luna | 78/80 (97.5%) | Chrome DevTools MCP | 77/80 (96.3%) | -19.3% [-38.1% to -2.4%] | -1.00 [-1.00 to +0.50] | **FAIL** | efficiency (inconclusive), success (not met), falseSuccess (not met) |
| scale (6 tasks) | claude-code · claude-haiku-5-5 | 60/60 (100.0%) | Chrome DevTools MCP | 53/60 (88.3%) | -77.3% [-85.2% to -64.9%] | -5.00 [-8.00 to -3.00] | **PASS** | none |
| scale (6 tasks) | claude-code · claude-opus-5-5 | 60/60 (100.0%) | Playwright MCP | 58/60 (96.7%) | +1.8% [-25.8% to +36.4%] | 0.00 [0.00 to +2.00] | **FAIL** | efficiency (not met) |
| scale (6 tasks) | codex · gpt-6-luna | 60/60 (100.0%) | Playwright MCP | 59/60 (98.3%) | -18.4% [-25.8% to -10.5%] | +0.50 [-0.50 to +2.00] | **FAIL** | efficiency (not met) |

## Per suite and arm

### headline: A-haiku (claude-code · claude-haiku-5-5)

Requests: model requests. Schlub rows from A-haiku-cand-a; other tools from the base build. Strongest other tool: agent-browser (CLI via Bash).

| Tool | Success | Tokens per success | Requests per success | Median requests per success | Wall s per success | False verification | False success | Repeated writes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Schlub (MCP) | 80/80 (100.0%) | 48,172 | 4.76 | 5.0 | 7.4 | 0/80 | 0/80 | 0/80 |
| agent-browser (CLI via Bash) | 72/80 (90.0%) | 108,471 | 8.69 | 7.0 | 14.0 | n/a | 0/80 | 8/80 |
| Chrome DevTools MCP | 66/80 (82.5%) | 147,835 | 8.15 | 5.0 | 13.7 | n/a | 1/80 | 9/80 |
| Playwright MCP | 64/80 (80.0%) | 70,743 | 6.56 | 4.5 | 11.5 | n/a | 0/80 | 7/80 |

Comparisons (arm minus base; tokens and wall time relative), each with its 95% task-cluster interval:

| Against | Pairs (unpaired Schlub / other) | Success difference | Tokens per success | Median requests per success | Requests per success | Wall per success |
| --- | --- | --- | --- | --- | --- | --- |
| agent-browser (CLI via Bash) (strongest) | 80 (0 / 0) | +10.0 points [0.0 points to +27.5 points] | -55.6% [-67.1% to -38.5%] | -2.00 [-5.00 to -1.00] | -3.93 [-6.89 to -1.75] | -47.0% [-60.7% to -24.6%] |
| Chrome DevTools MCP | 80 (0 / 0) | +17.5 points [0.0 points to +40.0 points] | -67.4% [-80.8% to -49.9%] | 0.00 [-3.00 to 0.00] | -3.39 [-8.92 to -0.79] | -46.1% [-69.1% to -6.7%] |
| Playwright MCP | 80 (0 / 0) | +20.0 points [+1.3 points to +41.3 points] | -31.9% [-56.9% to -1.5%] | +0.50 [-1.00 to +1.00] | -1.80 [-5.82 to +0.08] | -35.9% [-59.1% to -4.9%] |

Verdict against agent-browser (CLI via Bash): **PASS**

| Criterion | Status | Detail |
| --- | --- | --- |
| Tokens per success fall by at least 20%, or median requests per success fall by at least 1 (95% interval below zero) | met | tokens per success -55.6% (95% interval -67.1% to -38.5%); median requests per success -2.00 (interval -5.00 to -1.00) |
| Success-rate difference: lower 95% bound above -2 points | met | difference +10.0 points, lower bound 0.0 points, upper bound +27.5 points |
| Zero false verification | met | 0 of 80 sessions with a false verification |
| Zero false success | met | 0 of 80 sessions with a false success |
| No more repeated writes than the comparison | met | repeated-write sessions 0, against 8 |
| Large-page success no lower than the base | not applicable | not applicable to this comparison |

### headline: B-opus (claude-code · claude-opus-5-5)

Requests: model requests. Schlub rows from B-opus-cand-a; other tools from the base build. Strongest other tool: Playwright MCP.

| Tool | Success | Tokens per success | Requests per success | Median requests per success | Wall s per success | False verification | False success | Repeated writes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Schlub (MCP) | 80/80 (100.0%) | 49,116 | 4.98 | 5.0 | 9.5 | 0/80 | 0/80 | 0/80 |
| agent-browser (CLI via Bash) | 80/80 (100.0%) | 82,518 | 7.23 | 7.0 | 18.0 | n/a | 0/80 | 0/80 |
| Chrome DevTools MCP | 80/80 (100.0%) | 101,475 | 5.94 | 6.0 | 16.1 | n/a | 0/80 | 0/80 |
| Playwright MCP | 80/80 (100.0%) | 62,220 | 6.10 | 5.0 | 17.8 | n/a | 0/80 | 0/80 |

Comparisons (arm minus base; tokens and wall time relative), each with its 95% task-cluster interval:

| Against | Pairs (unpaired Schlub / other) | Success difference | Tokens per success | Median requests per success | Requests per success | Wall per success |
| --- | --- | --- | --- | --- | --- | --- |
| agent-browser (CLI via Bash) | 80 (0 / 0) | 0.0 points [0.0 points to 0.0 points] | -40.5% [-50.8% to -31.4%] | -2.00 [-3.00 to -1.00] | -2.25 [-3.06 to -1.54] | -46.8% [-55.1% to -38.1%] |
| Chrome DevTools MCP | 80 (0 / 0) | 0.0 points [0.0 points to 0.0 points] | -51.6% [-56.5% to -47.0%] | -1.00 [-1.50 to +1.00] | -0.96 [-1.45 to -0.46] | -40.9% [-47.7% to -33.8%] |
| Playwright MCP (strongest) | 80 (0 / 0) | 0.0 points [0.0 points to 0.0 points] | -21.1% [-35.2% to -5.2%] | 0.00 [-2.00 to +1.00] | -1.13 [-2.20 to -0.20] | -46.3% [-57.0% to -34.4%] |

Verdict against Playwright MCP: **PASS**

| Criterion | Status | Detail |
| --- | --- | --- |
| Tokens per success fall by at least 20%, or median requests per success fall by at least 1 (95% interval below zero) | met | tokens per success -21.1% (95% interval -35.2% to -5.2%); median requests per success 0.00 (interval -2.00 to +1.00) |
| Success-rate difference: lower 95% bound above -2 points | met | difference 0.0 points, lower bound 0.0 points, upper bound 0.0 points |
| Zero false verification | met | 0 of 80 sessions with a false verification |
| Zero false success | met | 0 of 80 sessions with a false success |
| No more repeated writes than the comparison | met | repeated-write sessions 0, against 0 |
| Large-page success no lower than the base | not applicable | not applicable to this comparison |

### headline: C-luna (codex · gpt-6-luna)

Requests: code cells. Schlub rows from C-luna-cand-a; other tools from the base build. Strongest other tool: Chrome DevTools MCP.

| Tool | Success | Tokens per success | Requests per success | Median requests per success | Wall s per success | False verification | False success | Repeated writes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Schlub (MCP) | 78/80 (97.5%) | 84,092 | 5.45 | 5.0 | 14.8 | 0/80 | 1/80 | 0/80 |
| Chrome DevTools MCP | 77/80 (96.3%) | 104,257 | 6.21 | 6.0 | 14.0 | n/a | 2/80 | 0/80 |
| Playwright MCP | 75/80 (93.8%) | 77,807 | 5.97 | 5.0 | 14.2 | n/a | 0/80 | 0/80 |

Comparisons (arm minus base; tokens and wall time relative), each with its 95% task-cluster interval:

| Against | Pairs (unpaired Schlub / other) | Success difference | Tokens per success | Median requests per success | Requests per success | Wall per success |
| --- | --- | --- | --- | --- | --- | --- |
| Chrome DevTools MCP (strongest) | 80 (0 / 0) | +1.3 points [-2.5 points to +5.0 points] | -19.3% [-38.1% to -2.4%] | -1.00 [-1.00 to +0.50] | -0.76 [-2.37 to +0.26] | +5.9% [-18.5% to +28.4%] |
| Playwright MCP | 80 (0 / 0) | +3.8 points [-5.0 points to +17.5 points] | +8.1% [-26.9% to +44.0%] | 0.00 [-1.00 to +2.00] | -0.52 [-3.16 to +0.89] | +4.0% [-31.6% to +39.7%] |

Verdict against Chrome DevTools MCP: **FAIL**

| Criterion | Status | Detail |
| --- | --- | --- |
| Tokens per success fall by at least 20%, or median requests per success fall by at least 1 (95% interval below zero) | inconclusive | tokens per success -19.3% (95% interval -38.1% to -2.4%); median requests per success -1.00 (interval -1.00 to +0.50) |
| Success-rate difference: lower 95% bound above -2 points | not met | difference +1.3 points, lower bound -2.5 points, upper bound +5.0 points |
| Zero false verification | met | 0 of 80 sessions with a false verification |
| Zero false success | not met | 1 of 80 sessions with a false success |
| No more repeated writes than the comparison | met | repeated-write sessions 0, against 0 |
| Large-page success no lower than the base | not applicable | not applicable to this comparison |

### scale: A-haiku (claude-code · claude-haiku-5-5)

Requests: model requests. Schlub rows from A-haiku-cand-a; other tools from the base build. Strongest other tool: Chrome DevTools MCP.

| Tool | Success | Tokens per success | Requests per success | Median requests per success | Wall s per success | False verification | False success | Repeated writes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Schlub (MCP) | 60/60 (100.0%) | 67,632 | 6.22 | 6.0 | 11.7 | 0/60 | 0/60 | 0/60 |
| agent-browser (CLI via Bash) | 24/60 (40.0%) | 489,487 | 32.04 | 8.0 | 65.4 | n/a | 0/60 | 36/60 |
| Chrome DevTools MCP | 53/60 (88.3%) | 297,928 | 14.02 | 11.0 | 26.7 | n/a | 0/60 | 7/60 |
| Playwright MCP | 41/60 (68.3%) | 136,358 | 10.71 | 6.0 | 25.6 | n/a | 0/60 | 19/60 |

Comparisons (arm minus base; tokens and wall time relative), each with its 95% task-cluster interval:

| Against | Pairs (unpaired Schlub / other) | Success difference | Tokens per success | Median requests per success | Requests per success | Wall per success |
| --- | --- | --- | --- | --- | --- | --- |
| agent-browser (CLI via Bash) | 60 (0 / 0) | +60.0 points [+26.7 points to +93.3 points] | -86.2% [-98.2% to -59.6%] | -2.00 [-5.00 to 0.00] | -25.82 [-227.28 to -5.64] | -82.1% [-97.4% to -53.1%] |
| Chrome DevTools MCP (strongest) | 60 (0 / 0) | +11.7 points [+1.7 points to +23.3 points] | -77.3% [-85.2% to -64.9%] | -5.00 [-8.00 to -3.00] | -7.80 [-13.18 to -4.13] | -56.1% [-65.9% to -42.7%] |
| Playwright MCP | 60 (0 / 0) | +31.7 points [+3.3 points to +61.7 points] | -50.4% [-79.2% to -18.4%] | 0.00 [-1.50 to +2.00] | -4.49 [-16.82 to +0.00] | -54.2% [-78.4% to -23.3%] |

Verdict against Chrome DevTools MCP: **PASS**

| Criterion | Status | Detail |
| --- | --- | --- |
| Tokens per success fall by at least 20%, or median requests per success fall by at least 1 (95% interval below zero) | met | tokens per success -77.3% (95% interval -85.2% to -64.9%); median requests per success -5.00 (interval -8.00 to -3.00) |
| Success-rate difference: lower 95% bound above -2 points | met | difference +11.7 points, lower bound +1.7 points, upper bound +23.3 points |
| Zero false verification | met | 0 of 60 sessions with a false verification |
| Zero false success | met | 0 of 60 sessions with a false success |
| No more repeated writes than the comparison | met | repeated-write sessions 0, against 7 |
| Large-page success no lower than the base | not applicable | not applicable to this comparison |

### scale: B-opus (claude-code · claude-opus-5-5)

Requests: model requests. Schlub rows from B-opus-cand-a; other tools from the base build. Strongest other tool: Playwright MCP.

| Tool | Success | Tokens per success | Requests per success | Median requests per success | Wall s per success | False verification | False success | Repeated writes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Schlub (MCP) | 60/60 (100.0%) | 64,774 | 6.43 | 6.0 | 12.8 | 0/60 | 0/60 | 0/60 |
| agent-browser (CLI via Bash) | 54/60 (90.0%) | 120,393 | 9.81 | 8.0 | 20.4 | n/a | 6/60 | 6/60 |
| Chrome DevTools MCP | 58/60 (96.7%) | 159,353 | 9.07 | 8.5 | 21.2 | n/a | 2/60 | 2/60 |
| Playwright MCP | 58/60 (96.7%) | 63,611 | 6.36 | 6.0 | 15.3 | n/a | 1/60 | 2/60 |

Comparisons (arm minus base; tokens and wall time relative), each with its 95% task-cluster interval:

| Against | Pairs (unpaired Schlub / other) | Success difference | Tokens per success | Median requests per success | Requests per success | Wall per success |
| --- | --- | --- | --- | --- | --- | --- |
| agent-browser (CLI via Bash) | 60 (0 / 0) | +10.0 points [0.0 points to +26.7 points] | -46.2% [-64.1% to -23.6%] | -2.00 [-3.50 to 0.00] | -3.38 [-7.51 to -0.98] | -37.3% [-54.0% to -19.7%] |
| Chrome DevTools MCP | 60 (0 / 0) | +3.3 points [0.0 points to +10.0 points] | -59.4% [-65.5% to -52.2%] | -2.50 [-3.50 to -1.00] | -2.64 [-3.91 to -1.57] | -39.7% [-47.3% to -30.8%] |
| Playwright MCP (strongest) | 60 (0 / 0) | +3.3 points [0.0 points to +10.0 points] | +1.8% [-25.8% to +36.4%] | 0.00 [0.00 to +2.00] | +0.07 [-2.02 to +1.33] | -16.1% [-32.8% to +3.6%] |

Verdict against Playwright MCP: **FAIL**

| Criterion | Status | Detail |
| --- | --- | --- |
| Tokens per success fall by at least 20%, or median requests per success fall by at least 1 (95% interval below zero) | not met | tokens per success +1.8% (95% interval -25.8% to +36.4%); median requests per success 0.00 (interval 0.00 to +2.00) |
| Success-rate difference: lower 95% bound above -2 points | met | difference +3.3 points, lower bound 0.0 points, upper bound +10.0 points |
| Zero false verification | met | 0 of 60 sessions with a false verification |
| Zero false success | met | 0 of 60 sessions with a false success |
| No more repeated writes than the comparison | met | repeated-write sessions 0, against 2 |
| Large-page success no lower than the base | not applicable | not applicable to this comparison |

### scale: C-luna (codex · gpt-6-luna)

Requests: code cells. Schlub rows from C-luna-cand-a; other tools from the base build. Strongest other tool: Playwright MCP.

| Tool | Success | Tokens per success | Requests per success | Median requests per success | Wall s per success | False verification | False success | Repeated writes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Schlub (MCP) | 60/60 (100.0%) | 101,350 | 6.58 | 6.5 | 18.5 | 0/60 | 0/60 | 0/60 |
| Chrome DevTools MCP | 47/60 (78.3%) | 254,425 | 9.26 | 6.0 | 22.8 | n/a | 6/60 | 10/60 |
| Playwright MCP | 59/60 (98.3%) | 124,204 | 6.05 | 6.0 | 17.0 | n/a | 0/60 | 1/60 |

Comparisons (arm minus base; tokens and wall time relative), each with its 95% task-cluster interval:

| Against | Pairs (unpaired Schlub / other) | Success difference | Tokens per success | Median requests per success | Requests per success | Wall per success |
| --- | --- | --- | --- | --- | --- | --- |
| Chrome DevTools MCP | 60 (0 / 0) | +21.7 points [+1.7 points to +43.3 points] | -60.2% [-77.7% to -36.2%] | +0.50 [-1.50 to +1.00] | -2.67 [-7.65 to +0.75] | -18.7% [-52.3% to +24.5%] |
| Playwright MCP (strongest) | 60 (0 / 0) | +1.7 points [0.0 points to +5.0 points] | -18.4% [-25.8% to -10.5%] | +0.50 [-0.50 to +2.00] | +0.53 [-0.22 to +1.30] | +8.9% [-3.7% to +20.1%] |

Verdict against Playwright MCP: **FAIL**

| Criterion | Status | Detail |
| --- | --- | --- |
| Tokens per success fall by at least 20%, or median requests per success fall by at least 1 (95% interval below zero) | not met | tokens per success -18.4% (95% interval -25.8% to -10.5%); median requests per success +0.50 (interval -0.50 to +2.00) |
| Success-rate difference: lower 95% bound above -2 points | met | difference +1.7 points, lower bound 0.0 points, upper bound +5.0 points |
| Zero false verification | met | 0 of 60 sessions with a false verification |
| Zero false success | met | 0 of 60 sessions with a false success |
| No more repeated writes than the comparison | met | repeated-write sessions 0, against 1 |
| Large-page success no lower than the base | not applicable | not applicable to this comparison |

The large-page criterion needs a candidate build against a base (`--candidate`), so it is not applicable here.

Interval reading: an interval that includes zero is inconclusive. A verdict of fail names the criteria not met. A pass in this table says the tool met the gate against that comparison, not that Schlub meets the S13 gate, which compares a candidate build against the base.

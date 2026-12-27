# S13 efficiency gate: baseline

Every tool against Schlub, per suite and arm. Pairs are the same task and seed on two tools in one job. The interval is a 95% task-cluster bootstrap interval (`compare.mjs` method, seed 20261223, 2,000 resamples). The strongest other tool is the one with the highest success rate on the same suite and arm; a tie goes to the lower tokens per success, and a further tie to the tool name in alphabetical order.

Tokens per success are input tokens (cache reads included) plus output tokens, over every valid session, failed attempts included, divided by verified successes. Requests are model requests for Claude Code; Codex reports no request count, so its figure is **code cells** and is labelled wherever it appears. The median is over successful sessions only. Differences are arm minus base; tokens and wall time are relative.

The other tools' rows come from the base build (the first table's jobs). Each arm's Schlub rows come from the --schlub-from job named in the second table, after its cross-build check against the base job.

| Role | Job | Arm | Commit | Schlub SHA-256 | Fixture SHA-256 | Experiments |
| --- | --- | --- | --- | --- | --- | --- |
| Base build: other tools' rows | A-haiku-baseline | claude-code · claude-haiku-5-5 | 9ac3c8faba72 | 99c2dddc26a5 | bfcb6d3510cc | none |
| Base build: other tools' rows | B-opus-baseline | claude-code · claude-opus-5-5 | 9ac3c8faba72 | 99c2dddc26a5 | bfcb6d3510cc | none |
| Base build: other tools' rows | C-luna-baseline | codex · gpt-6-luna | 9ac3c8faba72 | 99c2dddc26a5 | bfcb6d3510cc | none |
| Schlub rows | A-haiku-r7 | claude-code · claude-haiku-5-5 | 435bc0af4ae7 | 97069f8bab56 | 600277f10f06 | none |
| Schlub rows | B-opus-r7 | claude-code · claude-opus-5-5 | 435bc0af4ae7 | 97069f8bab56 | 600277f10f06 | none |
| Schlub rows | C-luna-r7 | codex · gpt-6-luna | 435bc0af4ae7 | 97069f8bab56 | 600277f10f06 | none |

Cross-build options in use: --allow-fixture-change.

**Fixture changed between builds (allowed by --allow-fixture-change).** The test site differs between the builds, so a difference may come from the site as well as the build.

- claude-code · claude-haiku-5-5: base fixture bfcb6d3510cc, candidate fixture 600277f10f06.
- claude-code · claude-opus-5-5: base fixture bfcb6d3510cc, candidate fixture 600277f10f06.
- codex · gpt-6-luna: base fixture bfcb6d3510cc, candidate fixture 600277f10f06.

## Gate table: Schlub against the strongest other tool

| Suite | Arm | Schlub success | Strongest other | Its success | Tokens per success, Schlub vs other | Median requests per success, Schlub vs other | Verdict | Criteria not met or inconclusive |
| --- | --- | ---: | --- | ---: | --- | --- | --- | --- |
| headline (8 tasks) | claude-code · claude-haiku-5-5 | 80/80 (100.0%) | agent-browser (CLI via Bash) | 72/80 (90.0%) | -56.4% [-68.5% to -38.0%] | -2.00 [-4.00 to -1.00] | **PASS** | none |
| headline (8 tasks) | claude-code · claude-opus-5-5 | 80/80 (100.0%) | Playwright MCP | 80/80 (100.0%) | -21.1% [-29.7% to -9.3%] | 0.00 [-2.00 to +1.00] | **PASS** | none |
| headline (8 tasks) | codex · gpt-6-luna | 77/80 (96.3%) | Chrome DevTools MCP | 77/80 (96.3%) | -29.2% [-44.2% to -12.7%] | -2.00 [-2.00 to 0.00] | **FAIL** | success (not met), falseVerification (not met), falseSuccess (not met) |
| scale (6 tasks) | claude-code · claude-haiku-5-5 | 60/60 (100.0%) | Chrome DevTools MCP | 53/60 (88.3%) | -80.6% [-87.7% to -70.3%] | -5.00 [-9.00 to -3.00] | **PASS** | none |
| scale (6 tasks) | claude-code · claude-opus-5-5 | 60/60 (100.0%) | Playwright MCP | 58/60 (96.7%) | -7.8% [-28.5% to +19.4%] | 0.00 [-1.00 to +1.50] | **FAIL** | efficiency (not met) |
| scale (6 tasks) | codex · gpt-6-luna | 59/60 (98.3%) | Playwright MCP | 59/60 (98.3%) | -18.7% [-26.7% to -10.1%] | 0.00 [-1.00 to +1.00] | **FAIL** | efficiency (not met), success (not met), falseSuccess (not met) |

## Per suite and arm

### headline: A-haiku-baseline (claude-code · claude-haiku-5-5)

Requests: model requests. Schlub rows from A-haiku-r7; other tools from the base build. Strongest other tool: agent-browser (CLI via Bash).

| Tool | Success | Tokens per success | Requests per success | Median requests per success | Wall s per success | False verification | False success | Repeated writes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Schlub (MCP) | 80/80 (100.0%) | 47,343 | 4.88 | 5.0 | 7.5 | 0/80 | 0/80 | 0/80 |
| agent-browser (CLI via Bash) | 72/80 (90.0%) | 108,471 | 8.69 | 7.0 | 14.0 | n/a | 0/80 | 8/80 |
| Chrome DevTools MCP | 66/80 (82.5%) | 147,835 | 8.15 | 5.0 | 13.7 | n/a | 1/80 | 9/80 |
| Playwright MCP | 64/80 (80.0%) | 70,743 | 6.56 | 4.5 | 11.5 | n/a | 0/80 | 7/80 |

Comparisons (arm minus base; tokens and wall time relative), each with its 95% task-cluster interval:

| Against | Pairs (unpaired Schlub / other) | Success difference | Tokens per success | Median requests per success | Requests per success | Wall per success |
| --- | --- | --- | --- | --- | --- | --- |
| agent-browser (CLI via Bash) (strongest) | 80 (0 / 0) | +10.0 points [0.0 points to +27.5 points] | -56.4% [-68.5% to -38.0%] | -2.00 [-4.00 to -1.00] | -3.82 [-6.86 to -1.58] | -46.4% [-63.2% to -19.2%] |
| Chrome DevTools MCP | 80 (0 / 0) | +17.5 points [0.0 points to +40.0 points] | -68.0% [-82.3% to -49.9%] | 0.00 [-3.00 to 0.00] | -3.28 [-8.92 to -0.65] | -45.5% [-70.1% to -0.7%] |
| Playwright MCP | 80 (0 / 0) | +20.0 points [+1.3 points to +41.3 points] | -33.1% [-56.8% to -1.5%] | +0.50 [-1.00 to +1.00] | -1.69 [-5.46 to +0.24] | -35.1% [-61.7% to +2.0%] |

Verdict against agent-browser (CLI via Bash): **PASS**

| Criterion | Status | Detail |
| --- | --- | --- |
| Tokens per success fall by at least 20%, or median requests per success fall by at least 1 (95% interval below zero) | met | tokens per success -56.4% (95% interval -68.5% to -38.0%); median requests per success -2.00 (interval -4.00 to -1.00) |
| Success-rate difference: lower 95% bound above -2 points | met | difference +10.0 points, lower bound 0.0 points, upper bound +27.5 points |
| Zero false verification | met | 0 of 80 sessions with a false verification |
| Zero false success | met | 0 of 80 sessions with a false success |
| No more repeated writes than the comparison | met | repeated-write sessions 0, against 8 |
| Large-page success no lower than the base | not applicable | not applicable to this comparison |

### headline: B-opus-baseline (claude-code · claude-opus-5-5)

Requests: model requests. Schlub rows from B-opus-r7; other tools from the base build. Strongest other tool: Playwright MCP.

| Tool | Success | Tokens per success | Requests per success | Median requests per success | Wall s per success | False verification | False success | Repeated writes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Schlub (MCP) | 80/80 (100.0%) | 49,103 | 5.15 | 5.0 | 9.3 | 0/80 | 0/80 | 0/80 |
| agent-browser (CLI via Bash) | 80/80 (100.0%) | 82,518 | 7.23 | 7.0 | 18.0 | n/a | 0/80 | 0/80 |
| Chrome DevTools MCP | 80/80 (100.0%) | 101,475 | 5.94 | 6.0 | 16.1 | n/a | 0/80 | 0/80 |
| Playwright MCP | 80/80 (100.0%) | 62,220 | 6.10 | 5.0 | 17.8 | n/a | 0/80 | 0/80 |

Comparisons (arm minus base; tokens and wall time relative), each with its 95% task-cluster interval:

| Against | Pairs (unpaired Schlub / other) | Success difference | Tokens per success | Median requests per success | Requests per success | Wall per success |
| --- | --- | --- | --- | --- | --- | --- |
| agent-browser (CLI via Bash) | 80 (0 / 0) | 0.0 points [0.0 points to 0.0 points] | -40.5% [-46.7% to -35.3%] | -2.00 [-3.00 to -1.00] | -2.07 [-2.65 to -1.59] | -48.4% [-55.8% to -40.1%] |
| Chrome DevTools MCP | 80 (0 / 0) | 0.0 points [0.0 points to 0.0 points] | -51.6% [-56.7% to -47.0%] | -1.00 [-2.00 to 0.00] | -0.79 [-1.26 to -0.38] | -42.6% [-49.1% to -34.3%] |
| Playwright MCP (strongest) | 80 (0 / 0) | 0.0 points [0.0 points to 0.0 points] | -21.1% [-29.7% to -9.3%] | 0.00 [-2.00 to +1.00] | -0.95 [-1.72 to -0.22] | -47.9% [-58.8% to -35.1%] |

Verdict against Playwright MCP: **PASS**

| Criterion | Status | Detail |
| --- | --- | --- |
| Tokens per success fall by at least 20%, or median requests per success fall by at least 1 (95% interval below zero) | met | tokens per success -21.1% (95% interval -29.7% to -9.3%); median requests per success 0.00 (interval -2.00 to +1.00) |
| Success-rate difference: lower 95% bound above -2 points | met | difference 0.0 points, lower bound 0.0 points, upper bound 0.0 points |
| Zero false verification | met | 0 of 80 sessions with a false verification |
| Zero false success | met | 0 of 80 sessions with a false success |
| No more repeated writes than the comparison | met | repeated-write sessions 0, against 0 |
| Large-page success no lower than the base | not applicable | not applicable to this comparison |

### headline: C-luna-baseline (codex · gpt-6-luna)

Requests: code cells. Schlub rows from C-luna-r7; other tools from the base build. Strongest other tool: Chrome DevTools MCP.

| Tool | Success | Tokens per success | Requests per success | Median requests per success | Wall s per success | False verification | False success | Repeated writes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Schlub (MCP) | 77/80 (96.3%) | 73,861 | 4.74 | 4.0 | 14.2 | 1/80 | 1/80 | 0/80 |
| Chrome DevTools MCP | 77/80 (96.3%) | 104,257 | 6.21 | 6.0 | 14.0 | n/a | 2/80 | 0/80 |
| Playwright MCP | 75/80 (93.8%) | 77,807 | 5.97 | 5.0 | 14.2 | n/a | 0/80 | 0/80 |

Comparisons (arm minus base; tokens and wall time relative), each with its 95% task-cluster interval:

| Against | Pairs (unpaired Schlub / other) | Success difference | Tokens per success | Median requests per success | Requests per success | Wall per success |
| --- | --- | --- | --- | --- | --- | --- |
| Chrome DevTools MCP (strongest) | 80 (0 / 0) | 0.0 points [-6.3 points to +5.0 points] | -29.2% [-44.2% to -12.7%] | -2.00 [-2.00 to 0.00] | -1.47 [-2.95 to -0.40] | +1.3% [-20.2% to +18.0%] |
| Playwright MCP | 80 (0 / 0) | +2.5 points [-8.8 points to +17.5 points] | -5.1% [-34.3% to +27.8%] | -1.00 [-2.00 to +1.00] | -1.23 [-3.74 to +0.27] | -0.6% [-33.5% to +31.9%] |

Verdict against Chrome DevTools MCP: **FAIL**

| Criterion | Status | Detail |
| --- | --- | --- |
| Tokens per success fall by at least 20%, or median requests per success fall by at least 1 (95% interval below zero) | met | tokens per success -29.2% (95% interval -44.2% to -12.7%); median requests per success -2.00 (interval -2.00 to 0.00) |
| Success-rate difference: lower 95% bound above -2 points | not met | difference 0.0 points, lower bound -6.3 points, upper bound +5.0 points |
| Zero false verification | not met | 1 of 80 sessions with a false verification |
| Zero false success | not met | 1 of 80 sessions with a false success |
| No more repeated writes than the comparison | met | repeated-write sessions 0, against 0 |
| Large-page success no lower than the base | not applicable | not applicable to this comparison |

### scale: A-haiku-baseline (claude-code · claude-haiku-5-5)

Requests: model requests. Schlub rows from A-haiku-r7; other tools from the base build. Strongest other tool: Chrome DevTools MCP.

| Tool | Success | Tokens per success | Requests per success | Median requests per success | Wall s per success | False verification | False success | Repeated writes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Schlub (MCP) | 60/60 (100.0%) | 57,791 | 5.83 | 6.0 | 9.8 | 0/60 | 0/60 | 0/60 |
| agent-browser (CLI via Bash) | 24/60 (40.0%) | 489,487 | 32.04 | 8.0 | 65.4 | n/a | 0/60 | 36/60 |
| Chrome DevTools MCP | 53/60 (88.3%) | 297,928 | 14.02 | 11.0 | 26.7 | n/a | 0/60 | 7/60 |
| Playwright MCP | 41/60 (68.3%) | 136,358 | 10.71 | 6.0 | 25.6 | n/a | 0/60 | 19/60 |

Comparisons (arm minus base; tokens and wall time relative), each with its 95% task-cluster interval:

| Against | Pairs (unpaired Schlub / other) | Success difference | Tokens per success | Median requests per success | Requests per success | Wall per success |
| --- | --- | --- | --- | --- | --- | --- |
| agent-browser (CLI via Bash) | 60 (0 / 0) | +60.0 points [+26.7 points to +93.3 points] | -88.2% [-98.5% to -67.1%] | -2.00 [-5.50 to 0.00] | -26.21 [-227.57 to -5.74] | -85.0% [-97.9% to -59.9%] |
| Chrome DevTools MCP (strongest) | 60 (0 / 0) | +11.7 points [+1.7 points to +23.3 points] | -80.6% [-87.7% to -70.3%] | -5.00 [-9.00 to -3.00] | -8.19 [-13.58 to -4.26] | -63.2% [-72.9% to -49.0%] |
| Playwright MCP | 60 (0 / 0) | +31.7 points [+3.3 points to +61.7 points] | -57.6% [-82.8% to -26.8%] | 0.00 [-3.00 to +2.00] | -4.87 [-17.46 to -0.07] | -61.6% [-83.7% to -33.6%] |

Verdict against Chrome DevTools MCP: **PASS**

| Criterion | Status | Detail |
| --- | --- | --- |
| Tokens per success fall by at least 20%, or median requests per success fall by at least 1 (95% interval below zero) | met | tokens per success -80.6% (95% interval -87.7% to -70.3%); median requests per success -5.00 (interval -9.00 to -3.00) |
| Success-rate difference: lower 95% bound above -2 points | met | difference +11.7 points, lower bound +1.7 points, upper bound +23.3 points |
| Zero false verification | met | 0 of 60 sessions with a false verification |
| Zero false success | met | 0 of 60 sessions with a false success |
| No more repeated writes than the comparison | met | repeated-write sessions 0, against 7 |
| Large-page success no lower than the base | not applicable | not applicable to this comparison |

### scale: B-opus-baseline (claude-code · claude-opus-5-5)

Requests: model requests. Schlub rows from B-opus-r7; other tools from the base build. Strongest other tool: Playwright MCP.

| Tool | Success | Tokens per success | Requests per success | Median requests per success | Wall s per success | False verification | False success | Repeated writes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Schlub (MCP) | 60/60 (100.0%) | 58,675 | 6.07 | 6.0 | 13.2 | 0/60 | 0/60 | 0/60 |
| agent-browser (CLI via Bash) | 54/60 (90.0%) | 120,393 | 9.81 | 8.0 | 20.4 | n/a | 6/60 | 6/60 |
| Chrome DevTools MCP | 58/60 (96.7%) | 159,353 | 9.07 | 8.5 | 21.2 | n/a | 2/60 | 2/60 |
| Playwright MCP | 58/60 (96.7%) | 63,611 | 6.36 | 6.0 | 15.3 | n/a | 1/60 | 2/60 |

Comparisons (arm minus base; tokens and wall time relative), each with its 95% task-cluster interval:

| Against | Pairs (unpaired Schlub / other) | Success difference | Tokens per success | Median requests per success | Requests per success | Wall per success |
| --- | --- | --- | --- | --- | --- | --- |
| agent-browser (CLI via Bash) | 60 (0 / 0) | +10.0 points [0.0 points to +26.7 points] | -51.3% [-66.3% to -37.9%] | -2.00 [-3.00 to -1.00] | -3.75 [-7.79 to -1.93] | -35.2% [-53.9% to -16.6%] |
| Chrome DevTools MCP | 60 (0 / 0) | +3.3 points [0.0 points to +10.0 points] | -63.2% [-66.0% to -59.7%] | -2.50 [-4.00 to -1.50] | -3.00 [-4.08 to -1.93] | -37.6% [-49.4% to -22.6%] |
| Playwright MCP (strongest) | 60 (0 / 0) | +3.3 points [0.0 points to +10.0 points] | -7.8% [-28.5% to +19.4%] | 0.00 [-1.00 to +1.50] | -0.30 [-2.18 to +0.97] | -13.3% [-31.3% to +13.6%] |

Verdict against Playwright MCP: **FAIL**

| Criterion | Status | Detail |
| --- | --- | --- |
| Tokens per success fall by at least 20%, or median requests per success fall by at least 1 (95% interval below zero) | not met | tokens per success -7.8% (95% interval -28.5% to +19.4%); median requests per success 0.00 (interval -1.00 to +1.50) |
| Success-rate difference: lower 95% bound above -2 points | met | difference +3.3 points, lower bound 0.0 points, upper bound +10.0 points |
| Zero false verification | met | 0 of 60 sessions with a false verification |
| Zero false success | met | 0 of 60 sessions with a false success |
| No more repeated writes than the comparison | met | repeated-write sessions 0, against 2 |
| Large-page success no lower than the base | not applicable | not applicable to this comparison |

### scale: C-luna-baseline (codex · gpt-6-luna)

Requests: code cells. Schlub rows from C-luna-r7; other tools from the base build. Strongest other tool: Playwright MCP.

| Tool | Success | Tokens per success | Requests per success | Median requests per success | Wall s per success | False verification | False success | Repeated writes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Schlub (MCP) | 59/60 (98.3%) | 100,956 | 6.37 | 6.0 | 19.4 | 0/60 | 1/60 | 0/60 |
| Chrome DevTools MCP | 47/60 (78.3%) | 254,425 | 9.26 | 6.0 | 22.8 | n/a | 6/60 | 10/60 |
| Playwright MCP | 59/60 (98.3%) | 124,204 | 6.05 | 6.0 | 17.0 | n/a | 0/60 | 1/60 |

Comparisons (arm minus base; tokens and wall time relative), each with its 95% task-cluster interval:

| Against | Pairs (unpaired Schlub / other) | Success difference | Tokens per success | Median requests per success | Requests per success | Wall per success |
| --- | --- | --- | --- | --- | --- | --- |
| Chrome DevTools MCP | 60 (0 / 0) | +20.0 points [-1.7 points to +43.3 points] | -60.3% [-77.8% to -36.3%] | 0.00 [-2.00 to 0.00] | -2.88 [-7.74 to +0.39] | -14.9% [-50.0% to +31.0%] |
| Playwright MCP (strongest) | 60 (0 / 0) | 0.0 points [-5.0 points to +5.0 points] | -18.7% [-26.7% to -10.1%] | 0.00 [-1.00 to +1.00] | +0.32 [-0.29 to +0.92] | +14.0% [+1.9% to +26.0%] |

Verdict against Playwright MCP: **FAIL**

| Criterion | Status | Detail |
| --- | --- | --- |
| Tokens per success fall by at least 20%, or median requests per success fall by at least 1 (95% interval below zero) | not met | tokens per success -18.7% (95% interval -26.7% to -10.1%); median requests per success 0.00 (interval -1.00 to +1.00) |
| Success-rate difference: lower 95% bound above -2 points | not met | difference 0.0 points, lower bound -5.0 points, upper bound +5.0 points |
| Zero false verification | met | 0 of 60 sessions with a false verification |
| Zero false success | not met | 1 of 60 sessions with a false success |
| No more repeated writes than the comparison | met | repeated-write sessions 0, against 1 |
| Large-page success no lower than the base | not applicable | not applicable to this comparison |

The large-page criterion needs a candidate build against a base (`--candidate`), so it is not applicable here.

Interval reading: an interval that includes zero is inconclusive. A verdict of fail names the criteria not met. A pass in this table says the tool met the gate against that comparison, not that Schlub meets the S13 gate, which compares a candidate build against the base.

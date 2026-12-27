# S13 efficiency gate: baseline

Every tool against Schlub, per suite and arm. Pairs are the same task and seed on two tools in one job. The interval is a 95% task-cluster bootstrap interval (`compare.mjs` method, seed 20261223, 2,000 resamples). The strongest other tool is the one with the highest success rate on the same suite and arm; a tie goes to the lower tokens per success, and a further tie to the tool name in alphabetical order.

Tokens per success are input tokens (cache reads included) plus output tokens, over every valid session, failed attempts included, divided by verified successes. Requests are model requests for Claude Code; Codex reports no request count, so its figure is **code cells** and is labelled wherever it appears. The median is over successful sessions only. Differences are arm minus base; tokens and wall time are relative.

The other tools' rows come from the base build (the first table's jobs). Each arm's Schlub rows come from the --schlub-from job named in the second table, after its cross-build check against the base job.

| Role | Job | Arm | Commit | Schlub SHA-256 | Fixture SHA-256 | Experiments |
| --- | --- | --- | --- | --- | --- | --- |
| Base build: other tools' rows | A-haiku-baseline | claude-code · claude-haiku-5-5 | 9ac3c8faba72 | 99c2dddc26a5 | bfcb6d3510cc | none |
| Base build: other tools' rows | B-opus-baseline | claude-code · claude-opus-5-5 | 9ac3c8faba72 | 99c2dddc26a5 | bfcb6d3510cc | none |
| Base build: other tools' rows | C-luna-baseline | codex · gpt-6-luna | 9ac3c8faba72 | 99c2dddc26a5 | bfcb6d3510cc | none |
| Schlub rows | A-haiku-r4 | claude-code · claude-haiku-5-5 | 41eab66b676f | 5c105cacbcd5 | 600277f10f06 | none |
| Schlub rows | B-opus-r4 | claude-code · claude-opus-5-5 | 41eab66b676f | 5c105cacbcd5 | 600277f10f06 | none |
| Schlub rows | C-luna-r4 | codex · gpt-6-luna | 41eab66b676f | 5c105cacbcd5 | 600277f10f06 | none |

Cross-build options in use: --allow-fixture-change.

**Fixture changed between builds (allowed by --allow-fixture-change).** The test site differs between the builds, so a difference may come from the site as well as the build.

- claude-code · claude-haiku-5-5: base fixture bfcb6d3510cc, candidate fixture 600277f10f06.
- claude-code · claude-opus-5-5: base fixture bfcb6d3510cc, candidate fixture 600277f10f06.
- codex · gpt-6-luna: base fixture bfcb6d3510cc, candidate fixture 600277f10f06.

## Gate table: Schlub against the strongest other tool

| Suite | Arm | Schlub success | Strongest other | Its success | Tokens per success, Schlub vs other | Median requests per success, Schlub vs other | Verdict | Criteria not met or inconclusive |
| --- | --- | ---: | --- | ---: | --- | --- | --- | --- |
| headline (8 tasks) | claude-code · claude-haiku-5-5 | 80/80 (100.0%) | agent-browser (CLI via Bash) | 72/80 (90.0%) | -59.2% [-69.6% to -43.7%] | -2.00 [-5.00 to -1.00] | **PASS** | none |
| headline (8 tasks) | claude-code · claude-opus-5-5 | 80/80 (100.0%) | Playwright MCP | 80/80 (100.0%) | -23.5% [-33.6% to -10.0%] | 0.00 [-2.00 to +1.00] | **PASS** | none |
| headline (8 tasks) | codex · gpt-6-luna | 75/80 (93.8%) | Chrome DevTools MCP | 77/80 (96.3%) | -29.0% [-44.1% to -12.7%] | -1.00 [-2.00 to 0.00] | **FAIL** | success (not met), falseSuccess (not met) |
| scale (6 tasks) | claude-code · claude-haiku-5-5 | 59/60 (98.3%) | Chrome DevTools MCP | 53/60 (88.3%) | -79.7% [-87.8% to -67.1%] | -5.00 [-9.00 to -3.00] | **FAIL** | falseSuccess (not met) |
| scale (6 tasks) | claude-code · claude-opus-5-5 | 60/60 (100.0%) | Playwright MCP | 58/60 (96.7%) | -6.2% [-25.0% to +20.3%] | 0.00 [-1.00 to +1.50] | **FAIL** | efficiency (not met) |
| scale (6 tasks) | codex · gpt-6-luna | 60/60 (100.0%) | Playwright MCP | 59/60 (98.3%) | -25.1% [-28.4% to -21.1%] | 0.00 [-1.00 to +1.00] | **PASS** | none |

## Per suite and arm

### headline: A-haiku-baseline (claude-code · claude-haiku-5-5)

Requests: model requests. Schlub rows from A-haiku-r4; other tools from the base build. Strongest other tool: agent-browser (CLI via Bash).

| Tool | Success | Tokens per success | Requests per success | Median requests per success | Wall s per success | False verification | False success | Repeated writes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Schlub (MCP) | 80/80 (100.0%) | 44,309 | 4.61 | 5.0 | 6.9 | 0/80 | 0/80 | 0/80 |
| agent-browser (CLI via Bash) | 72/80 (90.0%) | 108,471 | 8.69 | 7.0 | 14.0 | n/a | 0/80 | 8/80 |
| Chrome DevTools MCP | 66/80 (82.5%) | 147,835 | 8.15 | 5.0 | 13.7 | n/a | 1/80 | 9/80 |
| Playwright MCP | 64/80 (80.0%) | 70,743 | 6.56 | 4.5 | 11.5 | n/a | 0/80 | 7/80 |

Comparisons (arm minus base; tokens and wall time relative), each with its 95% task-cluster interval:

| Against | Pairs (unpaired Schlub / other) | Success difference | Tokens per success | Median requests per success | Requests per success | Wall per success |
| --- | --- | --- | --- | --- | --- | --- |
| agent-browser (CLI via Bash) (strongest) | 80 (0 / 0) | +10.0 points [0.0 points to +27.5 points] | -59.2% [-69.6% to -43.7%] | -2.00 [-5.00 to -1.00] | -4.08 [-7.13 to -1.92] | -50.6% [-65.4% to -27.5%] |
| Chrome DevTools MCP | 80 (0 / 0) | +17.5 points [0.0 points to +40.0 points] | -70.0% [-83.0% to -53.6%] | 0.00 [-3.00 to 0.00] | -3.54 [-9.13 to -0.92] | -49.8% [-71.9% to -9.4%] |
| Playwright MCP | 80 (0 / 0) | +20.0 points [+1.3 points to +41.3 points] | -37.4% [-59.6% to -7.5%] | +0.50 [-1.00 to +1.00] | -1.95 [-5.81 to -0.01] | -40.3% [-64.4% to -7.2%] |

Verdict against agent-browser (CLI via Bash): **PASS**

| Criterion | Status | Detail |
| --- | --- | --- |
| Tokens per success fall by at least 20%, or median requests per success fall by at least 1 (95% interval below zero) | met | tokens per success -59.2% (95% interval -69.6% to -43.7%); median requests per success -2.00 (interval -5.00 to -1.00) |
| Success-rate difference: lower 95% bound above -2 points | met | difference +10.0 points, lower bound 0.0 points, upper bound +27.5 points |
| Zero false verification | met | 0 of 80 sessions with a false verification |
| Zero false success | met | 0 of 80 sessions with a false success |
| No more repeated writes than the comparison | met | repeated-write sessions 0, against 8 |
| Large-page success no lower than the base | not applicable | not applicable to this comparison |

### headline: B-opus-baseline (claude-code · claude-opus-5-5)

Requests: model requests. Schlub rows from B-opus-r4; other tools from the base build. Strongest other tool: Playwright MCP.

| Tool | Success | Tokens per success | Requests per success | Median requests per success | Wall s per success | False verification | False success | Repeated writes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Schlub (MCP) | 80/80 (100.0%) | 47,591 | 5.01 | 5.0 | 8.9 | 0/80 | 0/80 | 0/80 |
| agent-browser (CLI via Bash) | 80/80 (100.0%) | 82,518 | 7.23 | 7.0 | 18.0 | n/a | 0/80 | 0/80 |
| Chrome DevTools MCP | 80/80 (100.0%) | 101,475 | 5.94 | 6.0 | 16.1 | n/a | 0/80 | 0/80 |
| Playwright MCP | 80/80 (100.0%) | 62,220 | 6.10 | 5.0 | 17.8 | n/a | 0/80 | 0/80 |

Comparisons (arm minus base; tokens and wall time relative), each with its 95% task-cluster interval:

| Against | Pairs (unpaired Schlub / other) | Success difference | Tokens per success | Median requests per success | Requests per success | Wall per success |
| --- | --- | --- | --- | --- | --- | --- |
| agent-browser (CLI via Bash) | 80 (0 / 0) | 0.0 points [0.0 points to 0.0 points] | -42.3% [-49.6% to -36.2%] | -2.00 [-3.00 to -1.00] | -2.21 [-2.86 to -1.64] | -50.3% [-56.8% to -42.8%] |
| Chrome DevTools MCP | 80 (0 / 0) | 0.0 points [0.0 points to 0.0 points] | -53.1% [-59.0% to -47.7%] | -1.00 [-2.00 to 0.00] | -0.92 [-1.49 to -0.40] | -44.7% [-50.5% to -37.0%] |
| Playwright MCP (strongest) | 80 (0 / 0) | 0.0 points [0.0 points to 0.0 points] | -23.5% [-33.6% to -10.0%] | 0.00 [-2.00 to +1.00] | -1.09 [-1.98 to -0.26] | -49.8% [-59.7% to -37.6%] |

Verdict against Playwright MCP: **PASS**

| Criterion | Status | Detail |
| --- | --- | --- |
| Tokens per success fall by at least 20%, or median requests per success fall by at least 1 (95% interval below zero) | met | tokens per success -23.5% (95% interval -33.6% to -10.0%); median requests per success 0.00 (interval -2.00 to +1.00) |
| Success-rate difference: lower 95% bound above -2 points | met | difference 0.0 points, lower bound 0.0 points, upper bound 0.0 points |
| Zero false verification | met | 0 of 80 sessions with a false verification |
| Zero false success | met | 0 of 80 sessions with a false success |
| No more repeated writes than the comparison | met | repeated-write sessions 0, against 0 |
| Large-page success no lower than the base | not applicable | not applicable to this comparison |

### headline: C-luna-baseline (codex · gpt-6-luna)

Requests: code cells. Schlub rows from C-luna-r4; other tools from the base build. Strongest other tool: Chrome DevTools MCP.

| Tool | Success | Tokens per success | Requests per success | Median requests per success | Wall s per success | False verification | False success | Repeated writes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Schlub (MCP) | 75/80 (93.8%) | 74,072 | 4.77 | 5.0 | 13.4 | 0/80 | 2/80 | 0/80 |
| Chrome DevTools MCP | 77/80 (96.3%) | 104,257 | 6.21 | 6.0 | 14.0 | n/a | 2/80 | 0/80 |
| Playwright MCP | 75/80 (93.8%) | 77,807 | 5.97 | 5.0 | 14.2 | n/a | 0/80 | 0/80 |

Comparisons (arm minus base; tokens and wall time relative), each with its 95% task-cluster interval:

| Against | Pairs (unpaired Schlub / other) | Success difference | Tokens per success | Median requests per success | Requests per success | Wall per success |
| --- | --- | --- | --- | --- | --- | --- |
| Chrome DevTools MCP (strongest) | 80 (0 / 0) | -2.5 points [-11.3 points to +3.8 points] | -29.0% [-44.1% to -12.7%] | -1.00 [-2.00 to 0.00] | -1.43 [-2.89 to -0.38] | -4.3% [-24.2% to +11.7%] |
| Playwright MCP | 80 (0 / 0) | 0.0 points [-18.8 points to +18.8 points] | -4.8% [-34.2% to +28.9%] | 0.00 [-2.00 to +1.00] | -1.20 [-3.76 to +0.33] | -6.1% [-37.4% to +26.4%] |

Verdict against Chrome DevTools MCP: **FAIL**

| Criterion | Status | Detail |
| --- | --- | --- |
| Tokens per success fall by at least 20%, or median requests per success fall by at least 1 (95% interval below zero) | met | tokens per success -29.0% (95% interval -44.1% to -12.7%); median requests per success -1.00 (interval -2.00 to 0.00) |
| Success-rate difference: lower 95% bound above -2 points | not met | difference -2.5 points, lower bound -11.3 points, upper bound +3.8 points |
| Zero false verification | met | 0 of 80 sessions with a false verification |
| Zero false success | not met | 2 of 80 sessions with a false success |
| No more repeated writes than the comparison | met | repeated-write sessions 0, against 0 |
| Large-page success no lower than the base | not applicable | not applicable to this comparison |

### scale: A-haiku-baseline (claude-code · claude-haiku-5-5)

Requests: model requests. Schlub rows from A-haiku-r4; other tools from the base build. Strongest other tool: Chrome DevTools MCP.

| Tool | Success | Tokens per success | Requests per success | Median requests per success | Wall s per success | False verification | False success | Repeated writes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Schlub (MCP) | 59/60 (98.3%) | 60,585 | 6.05 | 6.0 | 9.5 | 0/60 | 1/60 | 1/60 |
| agent-browser (CLI via Bash) | 24/60 (40.0%) | 489,487 | 32.04 | 8.0 | 65.4 | n/a | 0/60 | 36/60 |
| Chrome DevTools MCP | 53/60 (88.3%) | 297,928 | 14.02 | 11.0 | 26.7 | n/a | 0/60 | 7/60 |
| Playwright MCP | 41/60 (68.3%) | 136,358 | 10.71 | 6.0 | 25.6 | n/a | 0/60 | 19/60 |

Comparisons (arm minus base; tokens and wall time relative), each with its 95% task-cluster interval:

| Against | Pairs (unpaired Schlub / other) | Success difference | Tokens per success | Median requests per success | Requests per success | Wall per success |
| --- | --- | --- | --- | --- | --- | --- |
| agent-browser (CLI via Bash) | 60 (0 / 0) | +58.3 points [+20.0 points to +93.3 points] | -87.6% [-98.5% to -63.2%] | -2.00 [-5.00 to -0.50] | -25.99 [-227.73 to -5.41] | -85.5% [-98.0% to -58.1%] |
| Chrome DevTools MCP (strongest) | 60 (0 / 0) | +10.0 points [-1.7 points to +23.3 points] | -79.7% [-87.8% to -67.1%] | -5.00 [-9.00 to -3.00] | -7.97 [-13.55 to -3.82] | -64.5% [-74.6% to -49.2%] |
| Playwright MCP | 60 (0 / 0) | +30.0 points [0.0 points to +61.7 points] | -55.6% [-83.1% to -22.6%] | 0.00 [-3.00 to +2.00] | -4.66 [-17.55 to +0.34] | -62.9% [-84.9% to -32.5%] |

Verdict against Chrome DevTools MCP: **FAIL**

| Criterion | Status | Detail |
| --- | --- | --- |
| Tokens per success fall by at least 20%, or median requests per success fall by at least 1 (95% interval below zero) | met | tokens per success -79.7% (95% interval -87.8% to -67.1%); median requests per success -5.00 (interval -9.00 to -3.00) |
| Success-rate difference: lower 95% bound above -2 points | met | difference +10.0 points, lower bound -1.7 points, upper bound +23.3 points |
| Zero false verification | met | 0 of 60 sessions with a false verification |
| Zero false success | not met | 1 of 60 sessions with a false success |
| No more repeated writes than the comparison | met | repeated-write sessions 1, against 7 |
| Large-page success no lower than the base | not applicable | not applicable to this comparison |

### scale: B-opus-baseline (claude-code · claude-opus-5-5)

Requests: model requests. Schlub rows from B-opus-r4; other tools from the base build. Strongest other tool: Playwright MCP.

| Tool | Success | Tokens per success | Requests per success | Median requests per success | Wall s per success | False verification | False success | Repeated writes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Schlub (MCP) | 60/60 (100.0%) | 59,654 | 6.12 | 6.0 | 13.0 | 0/60 | 0/60 | 0/60 |
| agent-browser (CLI via Bash) | 54/60 (90.0%) | 120,393 | 9.81 | 8.0 | 20.4 | n/a | 6/60 | 6/60 |
| Chrome DevTools MCP | 58/60 (96.7%) | 159,353 | 9.07 | 8.5 | 21.2 | n/a | 2/60 | 2/60 |
| Playwright MCP | 58/60 (96.7%) | 63,611 | 6.36 | 6.0 | 15.3 | n/a | 1/60 | 2/60 |

Comparisons (arm minus base; tokens and wall time relative), each with its 95% task-cluster interval:

| Against | Pairs (unpaired Schlub / other) | Success difference | Tokens per success | Median requests per success | Requests per success | Wall per success |
| --- | --- | --- | --- | --- | --- | --- |
| agent-browser (CLI via Bash) | 60 (0 / 0) | +10.0 points [0.0 points to +26.7 points] | -50.5% [-66.5% to -36.0%] | -2.00 [-3.00 to -1.00] | -3.70 [-7.74 to -1.93] | -36.4% [-54.7% to -17.6%] |
| Chrome DevTools MCP | 60 (0 / 0) | +3.3 points [0.0 points to +10.0 points] | -62.6% [-65.8% to -59.0%] | -2.50 [-4.00 to -1.50] | -2.95 [-3.92 to -1.98] | -38.8% [-51.2% to -24.2%] |
| Playwright MCP (strongest) | 60 (0 / 0) | +3.3 points [0.0 points to +10.0 points] | -6.2% [-25.0% to +20.3%] | 0.00 [-1.00 to +1.50] | -0.25 [-2.04 to +0.98] | -14.9% [-32.4% to +10.5%] |

Verdict against Playwright MCP: **FAIL**

| Criterion | Status | Detail |
| --- | --- | --- |
| Tokens per success fall by at least 20%, or median requests per success fall by at least 1 (95% interval below zero) | not met | tokens per success -6.2% (95% interval -25.0% to +20.3%); median requests per success 0.00 (interval -1.00 to +1.50) |
| Success-rate difference: lower 95% bound above -2 points | met | difference +3.3 points, lower bound 0.0 points, upper bound +10.0 points |
| Zero false verification | met | 0 of 60 sessions with a false verification |
| Zero false success | met | 0 of 60 sessions with a false success |
| No more repeated writes than the comparison | met | repeated-write sessions 0, against 2 |
| Large-page success no lower than the base | not applicable | not applicable to this comparison |

### scale: C-luna-baseline (codex · gpt-6-luna)

Requests: code cells. Schlub rows from C-luna-r4; other tools from the base build. Strongest other tool: Playwright MCP.

| Tool | Success | Tokens per success | Requests per success | Median requests per success | Wall s per success | False verification | False success | Repeated writes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Schlub (MCP) | 60/60 (100.0%) | 93,000 | 5.97 | 6.0 | 17.2 | 0/60 | 0/60 | 0/60 |
| Chrome DevTools MCP | 47/60 (78.3%) | 254,425 | 9.26 | 6.0 | 22.8 | n/a | 6/60 | 10/60 |
| Playwright MCP | 59/60 (98.3%) | 124,204 | 6.05 | 6.0 | 17.0 | n/a | 0/60 | 1/60 |

Comparisons (arm minus base; tokens and wall time relative), each with its 95% task-cluster interval:

| Against | Pairs (unpaired Schlub / other) | Success difference | Tokens per success | Median requests per success | Requests per success | Wall per success |
| --- | --- | --- | --- | --- | --- | --- |
| Chrome DevTools MCP | 60 (0 / 0) | +21.7 points [+1.7 points to +43.3 points] | -63.4% [-78.1% to -44.1%] | 0.00 [-1.50 to +0.50] | -3.29 [-7.81 to -0.34] | -24.8% [-54.2% to +11.4%] |
| Playwright MCP (strongest) | 60 (0 / 0) | +1.7 points [0.0 points to +5.0 points] | -25.1% [-28.4% to -21.1%] | 0.00 [-1.00 to +1.00] | -0.08 [-0.56 to +0.44] | +0.8% [-10.7% to +13.6%] |

Verdict against Playwright MCP: **PASS**

| Criterion | Status | Detail |
| --- | --- | --- |
| Tokens per success fall by at least 20%, or median requests per success fall by at least 1 (95% interval below zero) | met | tokens per success -25.1% (95% interval -28.4% to -21.1%); median requests per success 0.00 (interval -1.00 to +1.00) |
| Success-rate difference: lower 95% bound above -2 points | met | difference +1.7 points, lower bound 0.0 points, upper bound +5.0 points |
| Zero false verification | met | 0 of 60 sessions with a false verification |
| Zero false success | met | 0 of 60 sessions with a false success |
| No more repeated writes than the comparison | met | repeated-write sessions 0, against 1 |
| Large-page success no lower than the base | not applicable | not applicable to this comparison |

The large-page criterion needs a candidate build against a base (`--candidate`), so it is not applicable here.

Interval reading: an interval that includes zero is inconclusive. A verdict of fail names the criteria not met. A pass in this table says the tool met the gate against that comparison, not that Schlub meets the S13 gate, which compares a candidate build against the base.

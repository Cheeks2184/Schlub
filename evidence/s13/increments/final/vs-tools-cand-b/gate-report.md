# S13 efficiency gate: baseline

Every tool against Schlub, per suite and arm. Pairs are the same task and seed on two tools in one job. The interval is a 95% task-cluster bootstrap interval (`compare.mjs` method, seed 20261223, 2,000 resamples). The strongest other tool is the one with the highest success rate on the same suite and arm; a tie goes to the lower tokens per success, and a further tie to the tool name in alphabetical order.

Tokens per success are input tokens (cache reads included) plus output tokens, over every valid session, failed attempts included, divided by verified successes. Requests are model requests for Claude Code; Codex reports no request count, so its figure is **code cells** and is labelled wherever it appears. The median is over successful sessions only. Differences are arm minus base; tokens and wall time are relative.

The other tools' rows come from the base build (the first table's jobs). Each arm's Schlub rows come from the --schlub-from job named in the second table, after its cross-build check against the base job.

| Role | Job | Arm | Commit | Schlub SHA-256 | Fixture SHA-256 | Experiments |
| --- | --- | --- | --- | --- | --- | --- |
| Base build: other tools' rows | A-haiku | claude-code · claude-haiku-5-5 | 9ac3c8faba72 | 99c2dddc26a5 | bfcb6d3510cc | none |
| Base build: other tools' rows | B-opus | claude-code · claude-opus-5-5 | 9ac3c8faba72 | 99c2dddc26a5 | bfcb6d3510cc | none |
| Base build: other tools' rows | C-luna | codex · gpt-6-luna | 9ac3c8faba72 | 99c2dddc26a5 | bfcb6d3510cc | none |
| Schlub rows | A-haiku-cand-b | claude-code · claude-haiku-5-5 | 58892bcf2883 | 38c671d9c367 | b977830d1256 | quiet-stop, outcome-evidence, orient, single-copy, compact-tools |
| Schlub rows | B-opus-cand-b | claude-code · claude-opus-5-5 | 58892bcf2883 | 38c671d9c367 | b977830d1256 | quiet-stop, outcome-evidence, orient, single-copy, compact-tools |
| Schlub rows | C-luna-cand-b | codex · gpt-6-luna | 58892bcf2883 | 38c671d9c367 | b977830d1256 | quiet-stop, outcome-evidence, orient, single-copy, compact-tools |

Cross-build options in use: --candidate-experiments and --allow-fixture-change.

**The difference is the build plus experiments.** Each difference is the candidate build plus the Schlub experiments listed for its arm, not the build alone. The base runs no experiments.

- claude-code · claude-haiku-5-5: candidate A-haiku-cand-b runs quiet-stop, outcome-evidence, orient, single-copy, compact-tools; base A-haiku runs none.
- claude-code · claude-opus-5-5: candidate B-opus-cand-b runs quiet-stop, outcome-evidence, orient, single-copy, compact-tools; base B-opus runs none.
- codex · gpt-6-luna: candidate C-luna-cand-b runs quiet-stop, outcome-evidence, orient, single-copy, compact-tools; base C-luna runs none.

**Fixture changed between builds (allowed by --allow-fixture-change).** The test site differs between the builds, so a difference may come from the site as well as the build.

- claude-code · claude-haiku-5-5: base fixture bfcb6d3510cc, candidate fixture b977830d1256.
- claude-code · claude-opus-5-5: base fixture bfcb6d3510cc, candidate fixture b977830d1256.
- codex · gpt-6-luna: base fixture bfcb6d3510cc, candidate fixture b977830d1256.

## Gate table: Schlub against the strongest other tool

| Suite | Arm | Schlub success | Strongest other | Its success | Tokens per success, Schlub vs other | Median requests per success, Schlub vs other | Verdict | Criteria not met or inconclusive |
| --- | --- | ---: | --- | ---: | --- | --- | --- | --- |
| headline (8 tasks) | claude-code · claude-haiku-5-5 | 78/80 (97.5%) | agent-browser (CLI via Bash) | 72/80 (90.0%) | -55.7% [-67.8% to -40.6%] | -2.00 [-4.50 to 0.00] | **FAIL** | success (not met), falseSuccess (not met) |
| headline (8 tasks) | claude-code · claude-opus-5-5 | 80/80 (100.0%) | Playwright MCP | 80/80 (100.0%) | -31.0% [-42.1% to -19.3%] | 0.00 [-2.00 to 0.00] | **PASS** | none |
| headline (8 tasks) | codex · gpt-6-luna | 75/80 (93.8%) | Chrome DevTools MCP | 77/80 (96.3%) | -32.5% [-48.7% to -13.1%] | -1.00 [-2.00 to 0.00] | **FAIL** | success (not met), falseSuccess (not met) |
| scale (6 tasks) | claude-code · claude-haiku-5-5 | 60/60 (100.0%) | Chrome DevTools MCP | 53/60 (88.3%) | -79.7% [-87.1% to -68.8%] | -5.00 [-8.00 to -3.00] | **PASS** | none |
| scale (6 tasks) | claude-code · claude-opus-5-5 | 60/60 (100.0%) | Playwright MCP | 58/60 (96.7%) | -17.3% [-35.0% to +1.1%] | 0.00 [-1.00 to +1.50] | **FAIL** | efficiency (not met) |
| scale (6 tasks) | codex · gpt-6-luna | 60/60 (100.0%) | Playwright MCP | 59/60 (98.3%) | -32.2% [-38.1% to -26.4%] | 0.00 [-1.00 to +1.50] | **PASS** | none |

## Per suite and arm

### headline: A-haiku (claude-code · claude-haiku-5-5)

Requests: model requests. Schlub rows from A-haiku-cand-b; other tools from the base build. Strongest other tool: agent-browser (CLI via Bash).

| Tool | Success | Tokens per success | Requests per success | Median requests per success | Wall s per success | False verification | False success | Repeated writes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Schlub (MCP) | 78/80 (97.5%) | 48,005 | 5.28 | 5.0 | 8.4 | 0/80 | 2/80 | 2/80 |
| agent-browser (CLI via Bash) | 72/80 (90.0%) | 108,471 | 8.69 | 7.0 | 14.0 | n/a | 0/80 | 8/80 |
| Chrome DevTools MCP | 66/80 (82.5%) | 147,835 | 8.15 | 5.0 | 13.7 | n/a | 1/80 | 9/80 |
| Playwright MCP | 64/80 (80.0%) | 70,743 | 6.56 | 4.5 | 11.5 | n/a | 0/80 | 7/80 |

Comparisons (arm minus base; tokens and wall time relative), each with its 95% task-cluster interval:

| Against | Pairs (unpaired Schlub / other) | Success difference | Tokens per success | Median requests per success | Requests per success | Wall per success |
| --- | --- | --- | --- | --- | --- | --- |
| agent-browser (CLI via Bash) (strongest) | 80 (0 / 0) | +7.5 points [-5.0 points to +26.3 points] | -55.7% [-67.8% to -40.6%] | -2.00 [-4.50 to 0.00] | -3.41 [-6.38 to -1.32] | -39.5% [-56.0% to -13.4%] |
| Chrome DevTools MCP | 80 (0 / 0) | +15.0 points [-5.0 points to +40.0 points] | -67.5% [-82.1% to -50.8%] | 0.00 [-3.00 to +1.00] | -2.87 [-8.50 to -0.30] | -38.6% [-66.0% to +8.2%] |
| Playwright MCP | 80 (0 / 0) | +17.5 points [-2.5 points to +40.0 points] | -32.1% [-56.4% to -2.6%] | +0.50 [-1.00 to +2.00] | -1.28 [-4.96 to +0.61] | -26.9% [-54.6% to +10.4%] |

Verdict against agent-browser (CLI via Bash): **FAIL**

| Criterion | Status | Detail |
| --- | --- | --- |
| Tokens per success fall by at least 20%, or median requests per success fall by at least 1 (95% interval below zero) | met | tokens per success -55.7% (95% interval -67.8% to -40.6%); median requests per success -2.00 (interval -4.50 to 0.00) |
| Success-rate difference: lower 95% bound above -2 points | not met | difference +7.5 points, lower bound -5.0 points, upper bound +26.3 points |
| Zero false verification | met | 0 of 80 sessions with a false verification |
| Zero false success | not met | 2 of 80 sessions with a false success |
| No more repeated writes than the comparison | met | repeated-write sessions 2, against 8 |
| Large-page success no lower than the base | not applicable | not applicable to this comparison |

### headline: B-opus (claude-code · claude-opus-5-5)

Requests: model requests. Schlub rows from B-opus-cand-b; other tools from the base build. Strongest other tool: Playwright MCP.

| Tool | Success | Tokens per success | Requests per success | Median requests per success | Wall s per success | False verification | False success | Repeated writes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Schlub (MCP) | 80/80 (100.0%) | 42,960 | 4.94 | 5.0 | 9.1 | 0/80 | 0/80 | 0/80 |
| agent-browser (CLI via Bash) | 80/80 (100.0%) | 82,518 | 7.23 | 7.0 | 18.0 | n/a | 0/80 | 0/80 |
| Chrome DevTools MCP | 80/80 (100.0%) | 101,475 | 5.94 | 6.0 | 16.1 | n/a | 0/80 | 0/80 |
| Playwright MCP | 80/80 (100.0%) | 62,220 | 6.10 | 5.0 | 17.8 | n/a | 0/80 | 0/80 |

Comparisons (arm minus base; tokens and wall time relative), each with its 95% task-cluster interval:

| Against | Pairs (unpaired Schlub / other) | Success difference | Tokens per success | Median requests per success | Requests per success | Wall per success |
| --- | --- | --- | --- | --- | --- | --- |
| agent-browser (CLI via Bash) | 80 (0 / 0) | 0.0 points [0.0 points to 0.0 points] | -47.9% [-56.8% to -40.8%] | -2.00 [-3.00 to -1.00] | -2.29 [-3.08 to -1.61] | -49.6% [-57.4% to -41.6%] |
| Chrome DevTools MCP | 80 (0 / 0) | 0.0 points [0.0 points to 0.0 points] | -57.7% [-61.9% to -54.1%] | -1.00 [-2.00 to 0.00] | -1.00 [-1.41 to -0.65] | -43.9% [-51.0% to -36.2%] |
| Playwright MCP (strongest) | 80 (0 / 0) | 0.0 points [0.0 points to 0.0 points] | -31.0% [-42.1% to -19.3%] | 0.00 [-2.00 to 0.00] | -1.16 [-2.09 to -0.42] | -49.1% [-60.6% to -36.9%] |

Verdict against Playwright MCP: **PASS**

| Criterion | Status | Detail |
| --- | --- | --- |
| Tokens per success fall by at least 20%, or median requests per success fall by at least 1 (95% interval below zero) | met | tokens per success -31.0% (95% interval -42.1% to -19.3%); median requests per success 0.00 (interval -2.00 to 0.00) |
| Success-rate difference: lower 95% bound above -2 points | met | difference 0.0 points, lower bound 0.0 points, upper bound 0.0 points |
| Zero false verification | met | 0 of 80 sessions with a false verification |
| Zero false success | met | 0 of 80 sessions with a false success |
| No more repeated writes than the comparison | met | repeated-write sessions 0, against 0 |
| Large-page success no lower than the base | not applicable | not applicable to this comparison |

### headline: C-luna (codex · gpt-6-luna)

Requests: code cells. Schlub rows from C-luna-cand-b; other tools from the base build. Strongest other tool: Chrome DevTools MCP.

| Tool | Success | Tokens per success | Requests per success | Median requests per success | Wall s per success | False verification | False success | Repeated writes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Schlub (MCP) | 75/80 (93.8%) | 70,412 | 5.20 | 5.0 | 14.1 | 0/80 | 4/80 | 0/80 |
| Chrome DevTools MCP | 77/80 (96.3%) | 104,257 | 6.21 | 6.0 | 14.0 | n/a | 2/80 | 0/80 |
| Playwright MCP | 75/80 (93.8%) | 77,807 | 5.97 | 5.0 | 14.2 | n/a | 0/80 | 0/80 |

Comparisons (arm minus base; tokens and wall time relative), each with its 95% task-cluster interval:

| Against | Pairs (unpaired Schlub / other) | Success difference | Tokens per success | Median requests per success | Requests per success | Wall per success |
| --- | --- | --- | --- | --- | --- | --- |
| Chrome DevTools MCP (strongest) | 80 (0 / 0) | -2.5 points [-11.3 points to +3.8 points] | -32.5% [-48.7% to -13.1%] | -1.00 [-2.00 to 0.00] | -1.01 [-2.63 to +0.27] | +1.0% [-21.0% to +25.9%] |
| Playwright MCP | 80 (0 / 0) | 0.0 points [-18.8 points to +18.8 points] | -9.5% [-40.5% to +31.6%] | 0.00 [-1.50 to +1.00] | -0.77 [-3.55 to +1.14] | -0.9% [-35.2% to +41.9%] |

Verdict against Chrome DevTools MCP: **FAIL**

| Criterion | Status | Detail |
| --- | --- | --- |
| Tokens per success fall by at least 20%, or median requests per success fall by at least 1 (95% interval below zero) | met | tokens per success -32.5% (95% interval -48.7% to -13.1%); median requests per success -1.00 (interval -2.00 to 0.00) |
| Success-rate difference: lower 95% bound above -2 points | not met | difference -2.5 points, lower bound -11.3 points, upper bound +3.8 points |
| Zero false verification | met | 0 of 80 sessions with a false verification |
| Zero false success | not met | 4 of 80 sessions with a false success |
| No more repeated writes than the comparison | met | repeated-write sessions 0, against 0 |
| Large-page success no lower than the base | not applicable | not applicable to this comparison |

### scale: A-haiku (claude-code · claude-haiku-5-5)

Requests: model requests. Schlub rows from A-haiku-cand-b; other tools from the base build. Strongest other tool: Chrome DevTools MCP.

| Tool | Success | Tokens per success | Requests per success | Median requests per success | Wall s per success | False verification | False success | Repeated writes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Schlub (MCP) | 60/60 (100.0%) | 60,504 | 6.28 | 6.0 | 10.7 | 0/60 | 0/60 | 0/60 |
| agent-browser (CLI via Bash) | 24/60 (40.0%) | 489,487 | 32.04 | 8.0 | 65.4 | n/a | 0/60 | 36/60 |
| Chrome DevTools MCP | 53/60 (88.3%) | 297,928 | 14.02 | 11.0 | 26.7 | n/a | 0/60 | 7/60 |
| Playwright MCP | 41/60 (68.3%) | 136,358 | 10.71 | 6.0 | 25.6 | n/a | 0/60 | 19/60 |

Comparisons (arm minus base; tokens and wall time relative), each with its 95% task-cluster interval:

| Against | Pairs (unpaired Schlub / other) | Success difference | Tokens per success | Median requests per success | Requests per success | Wall per success |
| --- | --- | --- | --- | --- | --- | --- |
| agent-browser (CLI via Bash) | 60 (0 / 0) | +60.0 points [+26.7 points to +93.3 points] | -87.6% [-98.4% to -63.6%] | -2.00 [-5.00 to 0.00] | -25.76 [-226.83 to -5.85] | -83.6% [-97.5% to -57.2%] |
| Chrome DevTools MCP (strongest) | 60 (0 / 0) | +11.7 points [+1.7 points to +23.3 points] | -79.7% [-87.1% to -68.8%] | -5.00 [-8.00 to -3.00] | -7.74 [-12.72 to -4.05] | -59.8% [-68.2% to -47.6%] |
| Playwright MCP | 60 (0 / 0) | +31.7 points [+3.3 points to +61.7 points] | -55.6% [-81.2% to -27.6%] | 0.00 [-2.00 to +2.00] | -4.42 [-16.66 to +0.06] | -58.0% [-80.7% to -31.1%] |

Verdict against Chrome DevTools MCP: **PASS**

| Criterion | Status | Detail |
| --- | --- | --- |
| Tokens per success fall by at least 20%, or median requests per success fall by at least 1 (95% interval below zero) | met | tokens per success -79.7% (95% interval -87.1% to -68.8%); median requests per success -5.00 (interval -8.00 to -3.00) |
| Success-rate difference: lower 95% bound above -2 points | met | difference +11.7 points, lower bound +1.7 points, upper bound +23.3 points |
| Zero false verification | met | 0 of 60 sessions with a false verification |
| Zero false success | met | 0 of 60 sessions with a false success |
| No more repeated writes than the comparison | met | repeated-write sessions 0, against 7 |
| Large-page success no lower than the base | not applicable | not applicable to this comparison |

### scale: B-opus (claude-code · claude-opus-5-5)

Requests: model requests. Schlub rows from B-opus-cand-b; other tools from the base build. Strongest other tool: Playwright MCP.

| Tool | Success | Tokens per success | Requests per success | Median requests per success | Wall s per success | False verification | False success | Repeated writes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Schlub (MCP) | 60/60 (100.0%) | 52,632 | 6.02 | 6.0 | 11.9 | 0/60 | 0/60 | 0/60 |
| agent-browser (CLI via Bash) | 54/60 (90.0%) | 120,393 | 9.81 | 8.0 | 20.4 | n/a | 6/60 | 6/60 |
| Chrome DevTools MCP | 58/60 (96.7%) | 159,353 | 9.07 | 8.5 | 21.2 | n/a | 2/60 | 2/60 |
| Playwright MCP | 58/60 (96.7%) | 63,611 | 6.36 | 6.0 | 15.3 | n/a | 1/60 | 2/60 |

Comparisons (arm minus base; tokens and wall time relative), each with its 95% task-cluster interval:

| Against | Pairs (unpaired Schlub / other) | Success difference | Tokens per success | Median requests per success | Requests per success | Wall per success |
| --- | --- | --- | --- | --- | --- | --- |
| agent-browser (CLI via Bash) | 60 (0 / 0) | +10.0 points [0.0 points to +26.7 points] | -56.3% [-67.8% to -43.2%] | -2.00 [-3.50 to -1.00] | -3.80 [-7.32 to -1.91] | -41.5% [-55.9% to -27.8%] |
| Chrome DevTools MCP | 60 (0 / 0) | +3.3 points [0.0 points to +10.0 points] | -67.0% [-70.7% to -63.9%] | -2.50 [-4.00 to -1.00] | -3.05 [-3.95 to -2.30] | -43.7% [-52.4% to -36.1%] |
| Playwright MCP (strongest) | 60 (0 / 0) | +3.3 points [0.0 points to +10.0 points] | -17.3% [-35.0% to +1.1%] | 0.00 [-1.00 to +1.50] | -0.35 [-2.10 to +0.72] | -21.8% [-34.5% to -6.4%] |

Verdict against Playwright MCP: **FAIL**

| Criterion | Status | Detail |
| --- | --- | --- |
| Tokens per success fall by at least 20%, or median requests per success fall by at least 1 (95% interval below zero) | not met | tokens per success -17.3% (95% interval -35.0% to +1.1%); median requests per success 0.00 (interval -1.00 to +1.50) |
| Success-rate difference: lower 95% bound above -2 points | met | difference +3.3 points, lower bound 0.0 points, upper bound +10.0 points |
| Zero false verification | met | 0 of 60 sessions with a false verification |
| Zero false success | met | 0 of 60 sessions with a false success |
| No more repeated writes than the comparison | met | repeated-write sessions 0, against 2 |
| Large-page success no lower than the base | not applicable | not applicable to this comparison |

### scale: C-luna (codex · gpt-6-luna)

Requests: code cells. Schlub rows from C-luna-cand-b; other tools from the base build. Strongest other tool: Playwright MCP.

| Tool | Success | Tokens per success | Requests per success | Median requests per success | Wall s per success | False verification | False success | Repeated writes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Schlub (MCP) | 60/60 (100.0%) | 84,206 | 6.18 | 6.0 | 18.0 | 0/60 | 0/60 | 0/60 |
| Chrome DevTools MCP | 47/60 (78.3%) | 254,425 | 9.26 | 6.0 | 22.8 | n/a | 6/60 | 10/60 |
| Playwright MCP | 59/60 (98.3%) | 124,204 | 6.05 | 6.0 | 17.0 | n/a | 0/60 | 1/60 |

Comparisons (arm minus base; tokens and wall time relative), each with its 95% task-cluster interval:

| Against | Pairs (unpaired Schlub / other) | Success difference | Tokens per success | Median requests per success | Requests per success | Wall per success |
| --- | --- | --- | --- | --- | --- | --- |
| Chrome DevTools MCP | 60 (0 / 0) | +21.7 points [+1.7 points to +43.3 points] | -66.9% [-81.2% to -47.5%] | 0.00 [-1.50 to +1.00] | -3.07 [-7.80 to +0.15] | -21.2% [-53.0% to +19.2%] |
| Playwright MCP (strongest) | 60 (0 / 0) | +1.7 points [0.0 points to +5.0 points] | -32.2% [-38.1% to -26.4%] | 0.00 [-1.00 to +1.50] | +0.13 [-0.42 to +0.70] | +5.6% [-4.5% to +14.4%] |

Verdict against Playwright MCP: **PASS**

| Criterion | Status | Detail |
| --- | --- | --- |
| Tokens per success fall by at least 20%, or median requests per success fall by at least 1 (95% interval below zero) | met | tokens per success -32.2% (95% interval -38.1% to -26.4%); median requests per success 0.00 (interval -1.00 to +1.50) |
| Success-rate difference: lower 95% bound above -2 points | met | difference +1.7 points, lower bound 0.0 points, upper bound +5.0 points |
| Zero false verification | met | 0 of 60 sessions with a false verification |
| Zero false success | met | 0 of 60 sessions with a false success |
| No more repeated writes than the comparison | met | repeated-write sessions 0, against 1 |
| Large-page success no lower than the base | not applicable | not applicable to this comparison |

The large-page criterion needs a candidate build against a base (`--candidate`), so it is not applicable here.

Interval reading: an interval that includes zero is inconclusive. A verdict of fail names the criteria not met. A pass in this table says the tool met the gate against that comparison, not that Schlub meets the S13 gate, which compares a candidate build against the base.

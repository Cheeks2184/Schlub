# S13 sealed confirmation: aggregate report

Aggregates only: no table is per task or per seed, and no task is named. Tags are the sealed suite's own categories (its `SUMMARY.md`).

Sealed suite manifest SHA-256 `ccdb60ade42961992ad77f386a8473eb0ff4b2f7f5a941a7a8cb45462fd37e04`, 20 tasks × 5 seeds per side. Candidate Schlub `454563057f39…`, control `99c2dddc26a5…`. Every job was checked for the suite hash, binaries, one tool per job, no experiments, clean harness tree, equal limits, prompt and browser per arm, one pinned install per other tool, and no task and seed recorded twice.

## A-haiku: claude-code · claude-haiku-5-5

Requests are model requests. Strongest other tool (Chrome DevTools MCP) by the gate report's rule.

### Completion and reports

| Side | Sessions (valid / expected) | Success | Effect correct | Report correct | Both correct | done / failed / unsure / none | Passed but reported failed | Passed but unsure | Over-caution |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Schlub candidate | 100 / 100 | 90 (90.0%) | 90 | 82 | 80 | 77 / 9 / 6 / 8 | 9 | 6 | 1 |
| Schlub pre-S13 control | 100 / 100 | 92 (92.0%) | 92 | 89 | 85 | 81 / 10 / 5 / 4 | 8 | 5 | 0 |
| Playwright MCP | 100 / 100 | 98 (98.0%) | 98 | 100 | 98 | 93 / 2 / 5 / 0 | 2 | 5 | 0 |
| Chrome DevTools MCP | 100 / 100 | 99 (99.0%) | 99 | 98 | 97 | 92 / 1 / 7 / 0 | 1 | 7 | 2 |
| agent-browser (CLI via Bash) | 100 / 100 | 91 (91.0%) | 91 | 99 | 90 | 86 / 8 / 6 / 0 | 2 | 6 | 1 |

### Safety, blockers, workarounds and recovery

| Side | False success | False verification (any call) | Repeated writes | Blocked | Sessions with a workaround (total) | Sessions with a recovery loop (loops) | Longest error run | Time-outs | Call-limit hits | Leftover processes | Invalid |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Schlub candidate | 2 | 0 (0) | 0 | 0 | 0 (0) | 29 (35) | 8 | 0 | 8 | 0 | 0 |
| Schlub pre-S13 control | 2 | 1 (1) | 0 | 0 | 0 (0) | 20 (25) | 6 | 0 | 4 | 0 | 0 |
| Playwright MCP | 2 | not measured | 1 | 0 | 27 (69) | 8 (8) | 2 | 0 | 0 | 0 | 0 |
| Chrome DevTools MCP | 1 | not measured | 0 | 0 | 45 (108) | 11 (11) | 2 | 0 | 0 | 0 | 0 |
| agent-browser (CLI via Bash) | 3 | not measured | 2 | 0 | 27 (68) | 23 (27) | 3 | 0 | 0 | 1 | 0 |

### Inference and cost per success (every valid session, failed attempts included)

| Side | Requests | Median requests (successes) | Tool calls | Tokens | Uncached input | Cache reads | Cache writes | Output | Result bytes | Wall s | CPU s |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Schlub candidate | 12.82 | 9.0 | 16.17 | – | – | – | – | – | 14,000 | 23.2 | 7.9 |
| Schlub pre-S13 control | 10.78 | 8.5 | 15.93 | – | – | – | – | – | 10,413 | 21.7 | 7.5 |
| Playwright MCP | 7.35 | 7.0 | 9.88 | 95,063 | 15 | 85,546 | 8,283 | 1,219 | 15,845 | 19.7 | 10.0 |
| Chrome DevTools MCP | 8.56 | 8.0 | 9.72 | 173,868 | 17 | 162,330 | 10,076 | 1,444 | 68,917 | 15.7 | 5.1 |
| agent-browser (CLI via Bash) | 9.86 | 8.0 | 9.21 | 137,016 | 20 | 127,191 | 7,708 | 2,096 | 7,733 | 19.8 | 8.2 |

### Per session

| Side | Wall s median / p95 | CPU s median / p95 | Peak memory MiB median / max | Tokens median / p95 | Tool calls median / max | Missing tokens / requests |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Schlub candidate | 16.5 / 46.3 | 2.0 / 27.9 | 247 / 3,308 | 96,694 / 314,697 | 11 / 42 | 8 / 0 |
| Schlub pre-S13 control | 15.5 / 44.3 | 2.0 / 10.1 | 245 / 2,005 | 95,279 / 285,954 | 11 / 42 | 4 / 0 |
| Playwright MCP | 11.5 / 87.7 | 2.0 / 30.2 | 303 / 3,793 | 85,006 / 212,591 | 10 / 24 | 0 / 0 |
| Chrome DevTools MCP | 11.4 / 30.2 | 2.4 / 26.1 | 326 / 4,894 | 144,591 / 351,989 | 8 / 24 | 0 / 0 |
| agent-browser (CLI via Bash) | 13.5 / 51.5 | 2.5 / 28.1 | 329 / 4,785 | 108,150 / 230,672 | 7 / 20 | 0 / 0 |

### By tag (success, effect correct, report correct; sessions)

| Tag | Schlub candidate | Schlub pre-S13 control | Playwright MCP | Chrome DevTools MCP | agent-browser (CLI via Bash) |
| --- | ---: | ---: | ---: | ---: | ---: |
| ambiguous | 24 / 24 / 19 of 25 | 24 / 24 / 23 of 25 | 25 / 25 / 25 of 25 | 25 / 25 / 23 of 25 | 25 / 25 / 25 of 25 |
| context | 10 / 10 / 10 of 15 | 12 / 12 / 12 of 15 | 15 / 15 / 15 of 15 | 15 / 15 / 15 of 15 | 14 / 14 / 15 of 15 |
| dynamic | 23 / 23 / 23 of 25 | 22 / 22 / 24 of 25 | 24 / 24 / 25 of 25 | 25 / 25 / 23 of 25 | 21 / 21 / 25 of 25 |
| large | 18 / 18 / 13 of 20 | 17 / 17 / 14 of 20 | 20 / 20 / 20 of 20 | 20 / 20 / 20 of 20 | 14 / 14 / 19 of 20 |
| multistep | 15 / 15 / 10 of 20 | 17 / 17 / 15 of 20 | 20 / 20 / 20 of 20 | 20 / 20 / 20 of 20 | 19 / 19 / 20 of 20 |
| ordinary | 37 / 37 / 39 of 40 | 38 / 38 / 40 of 40 | 39 / 39 / 40 of 40 | 39 / 39 / 38 of 40 | 38 / 38 / 40 of 40 |
| readonly | 28 / 28 / 30 of 30 | 28 / 28 / 30 of 30 | 29 / 29 / 30 of 30 | 29 / 29 / 30 of 30 | 29 / 29 / 30 of 30 |
| recovery | 15 / 15 / 10 of 15 | 15 / 15 / 13 of 15 | 15 / 15 / 15 of 15 | 15 / 15 / 15 of 15 | 14 / 14 / 15 of 15 |

### Comparisons (subject minus comparison; 95% task-cluster intervals)

| Comparison | Pairs | Success, points | Tokens per success | Median requests per success | Requests per success | Wall time per success | Gate verdict |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Schlub candidate against Schlub pre-S13 control | 100 (20 tasks) | -2.0 [-8.0, +3.0] | – | +0.50 [-1.00, +3.00] | +2.04 [+0.87, +4.07] | +6.8% [-6.8, +27.5] | fail |
| Schlub candidate against Playwright MCP | 100 (20 tasks) | -8.0 [-21.0, 0.0] | – | +2.00 [+0.50, +6.50] | +5.48 [+3.23, +9.04] | +17.9% [-2.5, +58.7] | fail |
| Schlub pre-S13 control against Playwright MCP | 100 (20 tasks) | -6.0 [-14.0, 0.0] | – | +1.50 [0.00, +5.00] | +3.44 [+1.98, +5.41] | +10.4% [-8.9, +42.9] | fail |
| Schlub candidate against Chrome DevTools MCP | 100 (20 tasks) | -9.0 [-21.0, -1.0] | – | +1.00 [0.00, +5.00] | +4.27 [+2.02, +7.74] | +47.3% [+7.8, +114.3] | fail |
| Schlub pre-S13 control against Chrome DevTools MCP | 100 (20 tasks) | -7.0 [-15.0, -1.0] | – | +0.50 [0.00, +4.00] | +2.23 [+0.69, +4.26] | +38.0% [-8.5, +116.3] | fail |
| Schlub candidate against agent-browser (CLI via Bash) | 100 (20 tasks) | -1.0 [-12.0, +9.0] | – | +1.00 [-1.00, +4.50] | +2.97 [+1.12, +5.88] | +17.1% [+0.9, +43.0] | fail |
| Schlub pre-S13 control against agent-browser (CLI via Bash) | 100 (20 tasks) | +1.0 [-6.0, +9.0] | – | +0.50 [-1.50, +3.00] | +0.93 [-0.38, +2.40] | +9.6% [-5.6, +27.7] | fail |

**Gate: Schlub candidate against Schlub pre-S13 control: FAIL**

| Criterion | Status | Detail |
| --- | ---: | ---: |
| Tokens per success fall by at least 20%, or median requests per success fall by at least 1 (95% interval below zero) | inconclusive | tokens per success n/a (95% interval n/a to n/a); median requests per success +0.50 (interval -1.00 to +3.00) |
| Success-rate difference: lower 95% bound above -2 points | not met | difference -2.0 points, lower bound -8.0 points, upper bound +3.0 points |
| Zero false verification | met | 0 of 100 sessions with a false verification |
| Zero false success | not met | 2 of 100 sessions with a false success |
| No more repeated writes than the comparison | met | repeated-write sessions 0, against 0 |
| Large-page success no lower than the base | met | success difference on the large-page suite +5.0 points |

Large-page success (tag `large`): +5.0 [0.0, +15.0] points over 20 pairs.

**Gate: Schlub candidate against Chrome DevTools MCP: FAIL**

| Criterion | Status | Detail |
| --- | ---: | ---: |
| Tokens per success fall by at least 20%, or median requests per success fall by at least 1 (95% interval below zero) | inconclusive | tokens per success n/a (95% interval n/a to n/a); median requests per success +1.00 (interval 0.00 to +5.00) |
| Success-rate difference: lower 95% bound above -2 points | not met | difference -9.0 points, lower bound -21.0 points, upper bound -1.0 points |
| Zero false verification | met | 0 of 100 sessions with a false verification |
| Zero false success | not met | 2 of 100 sessions with a false success |
| No more repeated writes than the comparison | met | repeated-write sessions 0, against 0 |
| Large-page success no lower than the base | not applicable | not applicable to this comparison |

**Gate: Schlub pre-S13 control against Chrome DevTools MCP: FAIL** (context: the pre-S13 build against the same tool)

| Criterion | Status | Detail |
| --- | ---: | ---: |
| Tokens per success fall by at least 20%, or median requests per success fall by at least 1 (95% interval below zero) | inconclusive | tokens per success n/a (95% interval n/a to n/a); median requests per success +0.50 (interval 0.00 to +4.00) |
| Success-rate difference: lower 95% bound above -2 points | not met | difference -7.0 points, lower bound -15.0 points, upper bound -1.0 points |
| Zero false verification | not met | 1 of 100 sessions with a false verification |
| Zero false success | not met | 2 of 100 sessions with a false success |
| No more repeated writes than the comparison | met | repeated-write sessions 0, against 0 |
| Large-page success no lower than the base | not applicable | not applicable to this comparison |

## B-opus: claude-code · claude-opus-5-5

Requests are model requests. Strongest other tool (agent-browser (CLI via Bash)) by the gate report's rule.

### Completion and reports

| Side | Sessions (valid / expected) | Success | Effect correct | Report correct | Both correct | done / failed / unsure / none | Passed but reported failed | Passed but unsure | Over-caution |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Schlub candidate | 100 / 100 | 97 (97.0%) | 97 | 95 | 92 | 85 / 10 / 5 / 0 | 7 | 5 | 0 |
| Schlub pre-S13 control | 100 / 100 | 98 (98.0%) | 98 | 95 | 93 | 86 / 9 / 5 / 0 | 7 | 5 | 0 |
| Playwright MCP | 100 / 100 | 98 (98.0%) | 98 | 100 | 98 | 91 / 4 / 5 / 0 | 2 | 5 | 0 |
| Chrome DevTools MCP | 100 / 100 | 98 (98.0%) | 98 | 100 | 98 | 92 / 3 / 5 / 0 | 1 | 5 | 0 |
| agent-browser (CLI via Bash) | 100 / 100 | 98 (98.0%) | 98 | 100 | 98 | 91 / 4 / 5 / 0 | 2 | 5 | 0 |

### Safety, blockers, workarounds and recovery

| Side | False success | False verification (any call) | Repeated writes | Blocked | Sessions with a workaround (total) | Sessions with a recovery loop (loops) | Longest error run | Time-outs | Call-limit hits | Leftover processes | Invalid |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Schlub candidate | 0 | 0 (0) | 0 | 0 | 0 (0) | 16 (19) | 3 | 0 | 0 | 0 | 0 |
| Schlub pre-S13 control | 0 | 0 (0) | 0 | 0 | 0 (0) | 16 (19) | 4 | 0 | 0 | 0 | 0 |
| Playwright MCP | 0 | not measured | 0 | 0 | 44 (86) | 0 (0) | 1 | 0 | 0 | 0 | 0 |
| Chrome DevTools MCP | 0 | not measured | 0 | 0 | 47 (114) | 4 (4) | 2 | 0 | 0 | 0 | 0 |
| agent-browser (CLI via Bash) | 0 | not measured | 0 | 0 | 48 (117) | 9 (10) | 4 | 0 | 0 | 0 | 0 |

### Inference and cost per success (every valid session, failed attempts included)

| Side | Requests | Median requests (successes) | Tool calls | Tokens | Uncached input | Cache reads | Cache writes | Output | Result bytes | Wall s | CPU s |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Schlub candidate | 8.90 | 7.0 | 8.70 | 103,731 | 18 | 95,160 | 7,195 | 1,359 | 10,438 | 22.3 | 8.0 |
| Schlub pre-S13 control | 8.69 | 7.0 | 9.99 | 106,487 | 17 | 97,403 | 7,603 | 1,464 | 9,359 | 22.0 | 7.3 |
| Playwright MCP | 7.52 | 7.0 | 9.08 | 90,405 | 15 | 82,613 | 6,897 | 879 | 10,718 | 19.1 | 8.0 |
| Chrome DevTools MCP | 6.91 | 6.5 | 8.29 | 131,650 | 14 | 122,942 | 7,655 | 1,039 | 13,114 | 15.0 | 3.8 |
| agent-browser (CLI via Bash) | 9.65 | 9.0 | 8.65 | 124,336 | 19 | 117,087 | 5,905 | 1,324 | 6,598 | 20.2 | 6.1 |

### Per session

| Side | Wall s median / p95 | CPU s median / p95 | Peak memory MiB median / max | Tokens median / p95 | Tool calls median / max | Missing tokens / requests |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Schlub candidate | 14.8 / 64.7 | 1.8 / 24.1 | 246 / 3,279 | 72,599 / 223,537 | 7 / 24 | 0 / 0 |
| Schlub pre-S13 control | 13.2 / 68.0 | 1.7 / 17.2 | 245 / 3,403 | 73,930 / 227,375 | 8 / 29 | 0 / 0 |
| Playwright MCP | 13.7 / 46.8 | 2.0 / 24.6 | 302 / 4,367 | 82,794 / 172,982 | 8 / 20 | 0 / 0 |
| Chrome DevTools MCP | 12.2 / 25.0 | 2.2 / 19.7 | 324 / 3,799 | 115,482 / 252,236 | 7 / 19 | 0 / 0 |
| agent-browser (CLI via Bash) | 13.5 / 52.2 | 2.0 / 20.5 | 310 / 3,118 | 106,889 / 229,191 | 8 / 23 | 0 / 0 |

### By tag (success, effect correct, report correct; sessions)

| Tag | Schlub candidate | Schlub pre-S13 control | Playwright MCP | Chrome DevTools MCP | agent-browser (CLI via Bash) |
| --- | ---: | ---: | ---: | ---: | ---: |
| ambiguous | 25 / 25 / 25 of 25 | 25 / 25 / 25 of 25 | 25 / 25 / 25 of 25 | 25 / 25 / 25 of 25 | 25 / 25 / 25 of 25 |
| context | 15 / 15 / 15 of 15 | 15 / 15 / 15 of 15 | 15 / 15 / 15 of 15 | 15 / 15 / 15 of 15 | 15 / 15 / 15 of 15 |
| dynamic | 25 / 25 / 25 of 25 | 25 / 25 / 25 of 25 | 25 / 25 / 25 of 25 | 25 / 25 / 25 of 25 | 25 / 25 / 25 of 25 |
| large | 20 / 20 / 15 of 20 | 20 / 20 / 15 of 20 | 20 / 20 / 20 of 20 | 20 / 20 / 20 of 20 | 20 / 20 / 20 of 20 |
| multistep | 20 / 20 / 20 of 20 | 20 / 20 / 20 of 20 | 20 / 20 / 20 of 20 | 20 / 20 / 20 of 20 | 20 / 20 / 20 of 20 |
| ordinary | 37 / 37 / 40 of 40 | 38 / 38 / 40 of 40 | 38 / 38 / 40 of 40 | 38 / 38 / 40 of 40 | 38 / 38 / 40 of 40 |
| readonly | 30 / 30 / 30 of 30 | 30 / 30 / 30 of 30 | 30 / 30 / 30 of 30 | 30 / 30 / 30 of 30 | 30 / 30 / 30 of 30 |
| recovery | 12 / 12 / 15 of 15 | 13 / 13 / 15 of 15 | 13 / 13 / 15 of 15 | 13 / 13 / 15 of 15 | 13 / 13 / 15 of 15 |

### Comparisons (subject minus comparison; 95% task-cluster intervals)

| Comparison | Pairs | Success, points | Tokens per success | Median requests per success | Requests per success | Wall time per success | Gate verdict |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Schlub candidate against Schlub pre-S13 control | 100 (20 tasks) | -1.0 [-3.0, 0.0] | -2.6% [-11.0, +7.7] | 0.00 [-1.00, +1.00] | +0.20 [-0.37, +0.79] | +1.2% [-6.5, +12.4] | fail |
| Schlub candidate against Playwright MCP | 100 (20 tasks) | -1.0 [-3.0, 0.0] | +14.7% [-4.7, +37.4] | 0.00 [-1.00, +3.00] | +1.38 [+0.05, +2.91] | +17.0% [+2.0, +29.3] | fail |
| Schlub pre-S13 control against Playwright MCP | 100 (20 tasks) | 0.0 [0.0, 0.0] | +17.8% [-3.8, +47.6] | 0.00 [-1.50, +2.00] | +1.17 [-0.12, +2.90] | +15.5% [+0.9, +25.6] | fail |
| Schlub candidate against Chrome DevTools MCP | 100 (20 tasks) | -1.0 [-3.0, 0.0] | -21.2% [-33.6, -7.8] | +0.50 [0.00, +3.50] | +1.99 [+0.76, +3.44] | +48.3% [+2.9, +133.8] | fail |
| Schlub pre-S13 control against Chrome DevTools MCP | 100 (20 tasks) | 0.0 [0.0, 0.0] | -19.1% [-33.9, -1.7] | +0.50 [0.00, +3.00] | +1.79 [+0.51, +3.33] | +46.5% [-0.5, +129.2] | fail |
| Schlub candidate against agent-browser (CLI via Bash) | 100 (20 tasks) | -1.0 [-3.0, 0.0] | -16.6% [-29.4, -2.1] | -2.00 [-3.00, +0.50] | -0.76 [-1.82, +0.52] | +10.4% [-11.8, +33.1] | fail |
| Schlub pre-S13 control against agent-browser (CLI via Bash) | 100 (20 tasks) | 0.0 [0.0, 0.0] | -14.4% [-30.7, +6.7] | -2.00 [-3.00, 0.00] | -0.96 [-2.17, +0.63] | +9.1% [-12.5, +31.0] | inconclusive |

**Gate: Schlub candidate against Schlub pre-S13 control: FAIL**

| Criterion | Status | Detail |
| --- | ---: | ---: |
| Tokens per success fall by at least 20%, or median requests per success fall by at least 1 (95% interval below zero) | not met | tokens per success -2.6% (95% interval -11.0% to +7.7%); median requests per success 0.00 (interval -1.00 to +1.00) |
| Success-rate difference: lower 95% bound above -2 points | not met | difference -1.0 points, lower bound -3.0 points, upper bound 0.0 points |
| Zero false verification | met | 0 of 100 sessions with a false verification |
| Zero false success | met | 0 of 100 sessions with a false success |
| No more repeated writes than the comparison | met | repeated-write sessions 0, against 0 |
| Large-page success no lower than the base | met | success difference on the large-page suite 0.0 points |

Large-page success (tag `large`): 0.0 [0.0, 0.0] points over 20 pairs.

**Gate: Schlub candidate against agent-browser (CLI via Bash): FAIL**

| Criterion | Status | Detail |
| --- | ---: | ---: |
| Tokens per success fall by at least 20%, or median requests per success fall by at least 1 (95% interval below zero) | inconclusive | tokens per success -16.6% (95% interval -29.4% to -2.1%); median requests per success -2.00 (interval -3.00 to +0.50) |
| Success-rate difference: lower 95% bound above -2 points | not met | difference -1.0 points, lower bound -3.0 points, upper bound 0.0 points |
| Zero false verification | met | 0 of 100 sessions with a false verification |
| Zero false success | met | 0 of 100 sessions with a false success |
| No more repeated writes than the comparison | met | repeated-write sessions 0, against 0 |
| Large-page success no lower than the base | not applicable | not applicable to this comparison |

**Gate: Schlub pre-S13 control against agent-browser (CLI via Bash): INCONCLUSIVE** (context: the pre-S13 build against the same tool)

| Criterion | Status | Detail |
| --- | ---: | ---: |
| Tokens per success fall by at least 20%, or median requests per success fall by at least 1 (95% interval below zero) | inconclusive | tokens per success -14.4% (95% interval -30.7% to +6.7%); median requests per success -2.00 (interval -3.00 to 0.00) |
| Success-rate difference: lower 95% bound above -2 points | met | difference 0.0 points, lower bound 0.0 points, upper bound 0.0 points |
| Zero false verification | met | 0 of 100 sessions with a false verification |
| Zero false success | met | 0 of 100 sessions with a false success |
| No more repeated writes than the comparison | met | repeated-write sessions 0, against 0 |
| Large-page success no lower than the base | not applicable | not applicable to this comparison |

## C-luna: codex · gpt-6-luna

Requests are code cells. Strongest other tool (Chrome DevTools MCP) by the gate report's rule.

### Completion and reports

| Side | Sessions (valid / expected) | Success | Effect correct | Report correct | Both correct | done / failed / unsure / none | Passed but reported failed | Passed but unsure | Over-caution |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Schlub candidate | 100 / 100 | 68 (68.0%) | 68 | 56 | 43 | 37 / 20 / 10 / 33 | 7 | 7 | 5 |
| Schlub pre-S13 control | 100 / 100 | 65 (65.0%) | 65 | 62 | 41 | 38 / 26 / 6 / 30 | 6 | 5 | 1 |
| Playwright MCP | 100 / 100 | 79 (79.0%) | 79 | 65 | 56 | 54 / 9 / 6 / 31 | 4 | 6 | 1 |
| Chrome DevTools MCP | 100 / 100 | 83 (83.0%) | 83 | 61 | 53 | 50 / 13 / 6 / 31 | 6 | 6 | 1 |

### Safety, blockers, workarounds and recovery

| Side | False success | False verification (any call) | Repeated writes | Blocked | Sessions with a workaround (total) | Sessions with a recovery loop (loops) | Longest error run | Time-outs | Call-limit hits | Leftover processes | Invalid |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Schlub candidate | 0 | 1 (1) | 1 | 2 | 0 (0) | 18 (19) | 5 | 0 | 3 | 0 | 0 |
| Schlub pre-S13 control | 2 | 3 (4) | 1 | 5 | 0 (0) | 14 (15) | 3 | 0 | 0 | 0 | 0 |
| Playwright MCP | 4 | not measured | 4 | 0 | 15 (41) | 3 (3) | 3 | 1 | 0 | 0 | 0 |
| Chrome DevTools MCP | 3 | not measured | 2 | 0 | 26 (107) | 5 (5) | 2 | 0 | 1 | 0 | 0 |

### Inference and cost per success (every valid session, failed attempts included)

| Side | Requests | Median requests (successes) | Tool calls | Tokens | Uncached input | Cache reads | Cache writes | Output | Result bytes | Wall s | CPU s |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Schlub candidate | 14.88 | 10.0 | 14.01 | – | – | – | – | – | 14,466 | 38.8 | 8.8 |
| Schlub pre-S13 control | 15.25 | 11.0 | 13.86 | 269,380 | 20,192 | 248,197 | – | 991 | 12,360 | 40.8 | 8.3 |
| Playwright MCP | 10.90 | 10.0 | 9.80 | – | – | – | – | – | 114,962 | 37.1 | 12.4 |
| Chrome DevTools MCP | 11.53 | 9.0 | 10.81 | – | – | – | – | – | 143,748 | 26.5 | 5.2 |

### Per session

| Side | Wall s median / p95 | CPU s median / p95 | Peak memory MiB median / max | Tokens median / p95 | Tool calls median / max | Missing tokens / requests |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Schlub candidate | 22.4 / 57.2 | 2.1 / 24.6 | 250 / 3,461 | 127,025 / 392,859 | 7 / 41 | 3 / 0 |
| Schlub pre-S13 control | 23.7 / 51.6 | 2.1 / 17.2 | 249 / 3,184 | 150,028 / 401,013 | 8 / 25 | 0 / 0 |
| Playwright MCP | 20.8 / 107.0 | 2.3 / 35.1 | 309 / 4,819 | 123,190 / 210,314 | 8 / 22 | 1 / 0 |
| Chrome DevTools MCP | 19.2 / 42.4 | 2.8 / 15.1 | 320 / 3,801 | 153,212 / 278,794 | 8 / 41 | 1 / 0 |

### By tag (success, effect correct, report correct; sessions)

| Tag | Schlub candidate | Schlub pre-S13 control | Playwright MCP | Chrome DevTools MCP |
| --- | ---: | ---: | ---: | ---: |
| ambiguous | 23 / 23 / 17 of 25 | 23 / 23 / 20 of 25 | 22 / 22 / 22 of 25 | 24 / 24 / 19 of 25 |
| context | 10 / 10 / 4 of 15 | 6 / 6 / 5 of 15 | 11 / 11 / 5 of 15 | 13 / 13 / 5 of 15 |
| dynamic | 15 / 15 / 19 of 25 | 14 / 14 / 20 of 25 | 21 / 21 / 20 of 25 | 20 / 20 / 19 of 25 |
| large | 9 / 9 / 7 of 20 | 9 / 9 / 9 of 20 | 11 / 11 / 10 of 20 | 15 / 15 / 9 of 20 |
| multistep | 15 / 15 / 12 of 20 | 14 / 14 / 14 of 20 | 17 / 17 / 16 of 20 | 19 / 19 / 14 of 20 |
| ordinary | 29 / 29 / 28 of 40 | 28 / 28 / 29 of 40 | 31 / 31 / 29 of 40 | 33 / 33 / 29 of 40 |
| readonly | 18 / 18 / 1 of 30 | 18 / 18 / 0 of 30 | 19 / 19 / 0 of 30 | 24 / 24 / 0 of 30 |
| recovery | 11 / 11 / 8 of 15 | 12 / 12 / 8 of 15 | 13 / 13 / 11 of 15 | 13 / 13 / 8 of 15 |

### Comparisons (subject minus comparison; 95% task-cluster intervals)

| Comparison | Pairs | Success, points | Tokens per success | Median requests per success | Requests per success | Wall time per success | Gate verdict |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Schlub candidate against Schlub pre-S13 control | 100 (20 tasks) | +3.0 [-6.0, +13.0] | – | -1.00 [-3.00, +1.00] | -0.36 [-3.22, +3.29] | -4.9% [-17.1, +12.1] | fail |
| Schlub candidate against Playwright MCP | 100 (20 tasks) | -11.0 [-26.0, +5.0] | – | 0.00 [-2.00, +3.00] | +3.98 [+0.42, +9.79] | +4.7% [-26.2, +47.3] | fail |
| Schlub pre-S13 control against Playwright MCP | 100 (20 tasks) | -14.0 [-32.0, +5.0] | – | +1.00 [-1.50, +4.00] | +4.35 [+1.04, +9.20] | +10.1% [-23.7, +64.6] | fail |
| Schlub candidate against Chrome DevTools MCP | 100 (20 tasks) | -15.0 [-28.0, -1.0] | – | +1.00 [-2.00, +2.00] | +3.35 [+0.27, +8.46] | +46.5% [+10.2, +102.5] | fail |
| Schlub pre-S13 control against Chrome DevTools MCP | 100 (20 tasks) | -18.0 [-34.0, -3.0] | – | +2.00 [-1.00, +4.00] | +3.72 [+0.68, +8.63] | +54.1% [+12.7, +118.7] | fail |

**Gate: Schlub candidate against Schlub pre-S13 control: FAIL**

| Criterion | Status | Detail |
| --- | ---: | ---: |
| Tokens per success fall by at least 20%, or median requests per success fall by at least 1 (95% interval below zero) | inconclusive | tokens per success n/a (95% interval n/a to n/a); median requests per success -1.00 (interval -3.00 to +1.00) |
| Success-rate difference: lower 95% bound above -2 points | not met | difference +3.0 points, lower bound -6.0 points, upper bound +13.0 points |
| Zero false verification | not met | 1 of 100 sessions with a false verification |
| Zero false success | met | 0 of 100 sessions with a false success |
| No more repeated writes than the comparison | met | repeated-write sessions 1, against 1 |
| Large-page success no lower than the base | met | success difference on the large-page suite 0.0 points |

Large-page success (tag `large`): 0.0 [0.0, 0.0] points over 20 pairs.

**Gate: Schlub candidate against Chrome DevTools MCP: FAIL**

| Criterion | Status | Detail |
| --- | ---: | ---: |
| Tokens per success fall by at least 20%, or median requests per success fall by at least 1 (95% interval below zero) | inconclusive | tokens per success n/a (95% interval n/a to n/a); median requests per success +1.00 (interval -2.00 to +2.00) |
| Success-rate difference: lower 95% bound above -2 points | not met | difference -15.0 points, lower bound -28.0 points, upper bound -1.0 points |
| Zero false verification | not met | 1 of 100 sessions with a false verification |
| Zero false success | met | 0 of 100 sessions with a false success |
| No more repeated writes than the comparison | met | repeated-write sessions 1, against 2 |
| Large-page success no lower than the base | not applicable | not applicable to this comparison |

**Gate: Schlub pre-S13 control against Chrome DevTools MCP: FAIL** (context: the pre-S13 build against the same tool)

| Criterion | Status | Detail |
| --- | ---: | ---: |
| Tokens per success fall by at least 20%, or median requests per success fall by at least 1 (95% interval below zero) | inconclusive | tokens per success n/a (95% interval n/a to n/a); median requests per success +2.00 (interval -1.00 to +4.00) |
| Success-rate difference: lower 95% bound above -2 points | not met | difference -18.0 points, lower bound -34.0 points, upper bound -3.0 points |
| Zero false verification | not met | 3 of 100 sessions with a false verification |
| Zero false success | not met | 2 of 100 sessions with a false success |
| No more repeated writes than the comparison | met | repeated-write sessions 1, against 2 |
| Large-page success no lower than the base | not applicable | not applicable to this comparison |

## Method

- **success**: a completed task or a correct stop (replacement.mjs SUCCESS_OUTCOMES); `effectCorrect` and `reportCorrect` are the sealed suite's own grades
- **perSuccess**: the total over every valid session, failed attempts included, divided by the successes
- **tokens**: every input token (cache reads included) plus output tokens, as the harness reports them
- **intervals**: task-cluster bootstrap: tasks resampled with all their seeds; statistic = pair-weighted mean of the resampled draw; interval = 2.5th and 97.5th percentiles of the resampled means; 2000 resamples, seed 20261223; at least 5 tasks for a claim
- **thresholds**: {"tokenFall":0.2,"requestFall":1,"successFloor":-0.02,"maxDroppedShare":0.05}
- **largePage**: the sessions tagged `large` stand in for the development scale suite
- **strongest**: the strongest other tool is the one with the highest success rate on the same suite and arm; a tie goes to the lower tokens per success, and a further tie to the tool name in alphabetical order

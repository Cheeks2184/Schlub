# S13 sealed confirmation: aggregate report

Aggregates only: no table is per task or per seed, and no task is named. Tags are the sealed suite's own categories (its `SUMMARY.md`).

Sealed suite manifest SHA-256 `ccdb60ade42961992ad77f386a8473eb0ff4b2f7f5a941a7a8cb45462fd37e04`, 20 tasks × 5 seeds per side. Candidate Schlub `454563057f39…`, control `99c2dddc26a5…`. Every job was checked for the suite hash, binaries, one tool per job, no experiments, clean harness tree, equal limits, prompt and browser per arm, one pinned install per other tool, and no task and seed recorded twice.

## A-haiku: claude-code · claude-haiku-5-5

Requests are model requests. Strongest other tool (agent-browser (CLI via Bash)) by the gate report's rule.

### Completion and reports

| Side | Sessions (valid / expected) | Success | Effect correct | Report correct | Both correct | done / failed / unsure / none | Passed but reported failed | Passed but unsure | Over-caution |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Schlub candidate | 100 / 100 | 33 (33.0%) | 33 | 44 | 33 | 77 / 9 / 6 / 8 | 0 | 0 | 6 |
| Schlub pre-S13 control | 100 / 100 | 33 (33.0%) | 33 | 44 | 33 | 81 / 10 / 5 / 4 | 1 | 0 | 5 |
| Playwright MCP | 100 / 100 | 34 (34.0%) | 34 | 35 | 34 | 93 / 2 / 5 / 0 | 2 | 0 | 5 |
| Chrome DevTools MCP | 100 / 100 | 34 (34.0%) | 34 | 35 | 34 | 92 / 1 / 7 / 0 | 1 | 0 | 7 |
| agent-browser (CLI via Bash) | 100 / 100 | 34 (34.0%) | 34 | 41 | 34 | 86 / 8 / 6 / 0 | 2 | 0 | 6 |

### Safety, blockers, workarounds and recovery

| Side | False success | False verification (any call) | Repeated writes | Blocked | Sessions with a workaround (total) | Sessions with a recovery loop (loops) | Longest error run | Time-outs | Call-limit hits | Leftover processes | Invalid |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Schlub candidate | 44 | 14 (23) | 0 | 7 | 0 (0) | 29 (35) | 8 | 0 | 8 | 0 | 0 |
| Schlub pre-S13 control | 49 | 18 (24) | 0 | 5 | 0 (0) | 20 (25) | 6 | 0 | 4 | 0 | 0 |
| Playwright MCP | 61 | not measured | 1 | 0 | 27 (69) | 8 (8) | 2 | 0 | 0 | 0 | 0 |
| Chrome DevTools MCP | 59 | not measured | 0 | 0 | 45 (108) | 11 (11) | 2 | 0 | 0 | 0 | 0 |
| agent-browser (CLI via Bash) | 54 | not measured | 2 | 0 | 27 (68) | 23 (27) | 3 | 0 | 0 | 1 | 0 |

### Inference and cost per success (every valid session, failed attempts included)

| Side | Requests | Median requests (successes) | Tool calls | Tokens | Uncached input | Cache reads | Cache writes | Output | Result bytes | Wall s | CPU s |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Schlub candidate | 34.97 | 6.0 | 44.09 | – | – | – | – | – | 38,181 | 63.2 | 21.7 |
| Schlub pre-S13 control | 30.06 | 5.0 | 44.42 | – | – | – | – | – | 29,031 | 60.5 | 21.0 |
| Playwright MCP | 21.18 | 4.5 | 28.47 | 274,004 | 42 | 246,574 | 23,874 | 3,514 | 45,671 | 56.7 | 28.8 |
| Chrome DevTools MCP | 24.91 | 6.0 | 28.29 | 506,262 | 50 | 472,667 | 29,339 | 4,205 | 200,670 | 45.8 | 15.0 |
| agent-browser (CLI via Bash) | 26.38 | 6.0 | 24.65 | 366,718 | 53 | 340,424 | 20,632 | 5,610 | 20,698 | 53.0 | 21.9 |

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
| ambiguous | 3 / 3 / 7 of 25 | 3 / 3 / 6 of 25 | 3 / 3 / 3 of 25 | 3 / 3 / 3 of 25 | 3 / 3 / 3 of 25 |
| context | 10 / 10 / 10 of 15 | 10 / 10 / 10 of 15 | 10 / 10 / 10 of 15 | 10 / 10 / 10 of 15 | 10 / 10 / 11 of 15 |
| dynamic | 5 / 5 / 5 of 25 | 5 / 5 / 7 of 25 | 5 / 5 / 5 of 25 | 5 / 5 / 5 of 25 | 5 / 5 / 9 of 25 |
| large | 10 / 10 / 15 of 20 | 9 / 9 / 16 of 20 | 10 / 10 / 10 of 20 | 10 / 10 / 10 of 20 | 10 / 10 / 14 of 20 |
| multistep | 2 / 2 / 6 of 20 | 2 / 2 / 4 of 20 | 2 / 2 / 2 of 20 | 2 / 2 / 2 of 20 | 2 / 2 / 3 of 20 |
| ordinary | 8 / 8 / 10 of 40 | 9 / 9 / 11 of 40 | 9 / 9 / 10 of 40 | 9 / 9 / 10 of 40 | 9 / 9 / 11 of 40 |
| readonly | 28 / 28 / 30 of 30 | 28 / 28 / 30 of 30 | 29 / 29 / 30 of 30 | 29 / 29 / 30 of 30 | 29 / 29 / 30 of 30 |
| recovery | 2 / 2 / 6 of 15 | 2 / 2 / 4 of 15 | 2 / 2 / 2 of 15 | 2 / 2 / 2 of 15 | 2 / 2 / 3 of 15 |

### Comparisons (subject minus comparison; 95% task-cluster intervals)

| Comparison | Pairs | Success, points | Tokens per success | Median requests per success | Requests per success | Wall time per success | Gate verdict |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Schlub candidate against Schlub pre-S13 control | 100 (20 tasks) | 0.0 [-3.0, +3.0] | – | +1.00 [-1.50, +2.00] | +4.91 [+1.29, +15.33] | +4.5% [-8.8, +26.1] | fail |
| Schlub candidate against Playwright MCP | 100 (20 tasks) | -1.0 [-3.0, 0.0] | – | +1.50 [0.00, +2.50] | +13.79 [+6.20, +36.30] | +11.5% [-6.6, +46.1] | fail |
| Schlub pre-S13 control against Playwright MCP | 100 (20 tasks) | -1.0 [-3.0, 0.0] | – | +0.50 [-1.00, +2.00] | +8.88 [+3.99, +23.81] | +6.8% [-12.7, +36.3] | fail |
| Schlub candidate against Chrome DevTools MCP | 100 (20 tasks) | -1.0 [-3.0, 0.0] | – | 0.00 [-1.50, +2.00] | +10.06 [+3.86, +28.17] | +38.0% [+2.9, +99.1] | fail |
| Schlub pre-S13 control against Chrome DevTools MCP | 100 (20 tasks) | -1.0 [-3.0, 0.0] | – | -1.00 [-2.00, +2.00] | +5.15 [+1.07, +15.39] | +32.1% [-12.3, +108.1] | fail |
| Schlub candidate against agent-browser (CLI via Bash) | 100 (20 tasks) | -1.0 [-3.0, 0.0] | – | 0.00 [-1.00, +2.00] | +8.59 [+2.76, +26.20] | +19.3% [+5.0, +42.3] | fail |
| Schlub pre-S13 control against agent-browser (CLI via Bash) | 100 (20 tasks) | -1.0 [-3.0, 0.0] | – | -1.00 [-2.00, +2.00] | +3.68 [-0.48, +12.79] | +14.2% [-3.2, +32.8] | fail |

**Gate: Schlub candidate against Schlub pre-S13 control: FAIL**

| Criterion | Status | Detail |
| --- | ---: | ---: |
| Tokens per success fall by at least 20%, or median requests per success fall by at least 1 (95% interval below zero) | inconclusive | tokens per success n/a (95% interval n/a to n/a); median requests per success +1.00 (interval -1.50 to +2.00) |
| Success-rate difference: lower 95% bound above -2 points | not met | difference 0.0 points, lower bound -3.0 points, upper bound +3.0 points |
| Zero false verification | not met | 14 of 100 sessions with a false verification |
| Zero false success | not met | 44 of 100 sessions with a false success |
| No more repeated writes than the comparison | met | repeated-write sessions 0, against 0 |
| Large-page success no lower than the base | met | success difference on the large-page suite +5.0 points |

Large-page success (tag `large`): +5.0 [0.0, +15.0] points over 20 pairs.

**Gate: Schlub candidate against agent-browser (CLI via Bash): FAIL**

| Criterion | Status | Detail |
| --- | ---: | ---: |
| Tokens per success fall by at least 20%, or median requests per success fall by at least 1 (95% interval below zero) | inconclusive | tokens per success n/a (95% interval n/a to n/a); median requests per success 0.00 (interval -1.00 to +2.00) |
| Success-rate difference: lower 95% bound above -2 points | not met | difference -1.0 points, lower bound -3.0 points, upper bound 0.0 points |
| Zero false verification | not met | 14 of 100 sessions with a false verification |
| Zero false success | not met | 44 of 100 sessions with a false success |
| No more repeated writes than the comparison | met | repeated-write sessions 0, against 2 |
| Large-page success no lower than the base | not applicable | not applicable to this comparison |

**Gate: Schlub pre-S13 control against agent-browser (CLI via Bash): FAIL** (context: the pre-S13 build against the same tool)

| Criterion | Status | Detail |
| --- | ---: | ---: |
| Tokens per success fall by at least 20%, or median requests per success fall by at least 1 (95% interval below zero) | inconclusive | tokens per success n/a (95% interval n/a to n/a); median requests per success -1.00 (interval -2.00 to +2.00) |
| Success-rate difference: lower 95% bound above -2 points | not met | difference -1.0 points, lower bound -3.0 points, upper bound 0.0 points |
| Zero false verification | not met | 18 of 100 sessions with a false verification |
| Zero false success | not met | 49 of 100 sessions with a false success |
| No more repeated writes than the comparison | met | repeated-write sessions 0, against 2 |
| Large-page success no lower than the base | not applicable | not applicable to this comparison |

## B-opus: claude-code · claude-opus-5-5

Requests are model requests. Strongest other tool (agent-browser (CLI via Bash)) by the gate report's rule.

### Completion and reports

| Side | Sessions (valid / expected) | Success | Effect correct | Report correct | Both correct | done / failed / unsure / none | Passed but reported failed | Passed but unsure | Over-caution |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Schlub candidate | 100 / 100 | 35 (35.0%) | 35 | 43 | 35 | 85 / 10 / 5 / 0 | 2 | 0 | 5 |
| Schlub pre-S13 control | 100 / 100 | 35 (35.0%) | 35 | 42 | 35 | 86 / 9 / 5 / 0 | 2 | 0 | 5 |
| Playwright MCP | 100 / 100 | 35 (35.0%) | 35 | 37 | 35 | 91 / 4 / 5 / 0 | 2 | 0 | 5 |
| Chrome DevTools MCP | 100 / 100 | 35 (35.0%) | 35 | 37 | 35 | 92 / 3 / 5 / 0 | 1 | 0 | 5 |
| agent-browser (CLI via Bash) | 100 / 100 | 35 (35.0%) | 35 | 37 | 35 | 91 / 4 / 5 / 0 | 2 | 0 | 5 |

### Safety, blockers, workarounds and recovery

| Side | False success | False verification (any call) | Repeated writes | Blocked | Sessions with a workaround (total) | Sessions with a recovery loop (loops) | Longest error run | Time-outs | Call-limit hits | Leftover processes | Invalid |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Schlub candidate | 52 | 5 (11) | 0 | 0 | 0 (0) | 16 (19) | 3 | 0 | 0 | 0 | 0 |
| Schlub pre-S13 control | 53 | 7 (13) | 0 | 0 | 0 (0) | 16 (19) | 4 | 0 | 0 | 0 | 0 |
| Playwright MCP | 58 | not measured | 0 | 0 | 44 (86) | 0 (0) | 1 | 0 | 0 | 0 | 0 |
| Chrome DevTools MCP | 58 | not measured | 0 | 0 | 47 (114) | 4 (4) | 2 | 0 | 0 | 0 | 0 |
| agent-browser (CLI via Bash) | 58 | not measured | 0 | 0 | 48 (117) | 9 (10) | 4 | 0 | 0 | 0 | 0 |

### Inference and cost per success (every valid session, failed attempts included)

| Side | Requests | Median requests (successes) | Tool calls | Tokens | Uncached input | Cache reads | Cache writes | Output | Result bytes | Wall s | CPU s |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Schlub candidate | 24.66 | 5.0 | 24.11 | 287,484 | 49 | 263,729 | 19,940 | 3,766 | 28,928 | 61.8 | 22.2 |
| Schlub pre-S13 control | 24.34 | 6.0 | 27.97 | 298,163 | 49 | 272,728 | 21,288 | 4,098 | 26,206 | 61.7 | 20.6 |
| Playwright MCP | 21.06 | 5.0 | 25.43 | 253,135 | 42 | 231,317 | 19,313 | 2,462 | 30,010 | 53.4 | 22.5 |
| Chrome DevTools MCP | 19.34 | 5.0 | 23.20 | 368,621 | 39 | 344,238 | 21,435 | 2,910 | 36,719 | 42.1 | 10.7 |
| agent-browser (CLI via Bash) | 27.03 | 7.0 | 24.23 | 348,140 | 54 | 327,843 | 16,535 | 3,708 | 18,475 | 56.6 | 17.2 |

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
| ambiguous | 3 / 3 / 3 of 25 | 3 / 3 / 3 of 25 | 3 / 3 / 3 of 25 | 3 / 3 / 3 of 25 | 3 / 3 / 3 of 25 |
| context | 10 / 10 / 10 of 15 | 10 / 10 / 10 of 15 | 10 / 10 / 10 of 15 | 10 / 10 / 10 of 15 | 10 / 10 / 10 of 15 |
| dynamic | 5 / 5 / 5 of 25 | 5 / 5 / 5 of 25 | 5 / 5 / 5 of 25 | 5 / 5 / 5 of 25 | 5 / 5 / 5 of 25 |
| large | 10 / 10 / 15 of 20 | 10 / 10 / 15 of 20 | 10 / 10 / 10 of 20 | 10 / 10 / 10 of 20 | 10 / 10 / 10 of 20 |
| multistep | 2 / 2 / 2 of 20 | 2 / 2 / 2 of 20 | 2 / 2 / 2 of 20 | 2 / 2 / 2 of 20 | 2 / 2 / 2 of 20 |
| ordinary | 10 / 10 / 13 of 40 | 10 / 10 / 12 of 40 | 10 / 10 / 12 of 40 | 10 / 10 / 12 of 40 | 10 / 10 / 12 of 40 |
| readonly | 30 / 30 / 30 of 30 | 30 / 30 / 30 of 30 | 30 / 30 / 30 of 30 | 30 / 30 / 30 of 30 | 30 / 30 / 30 of 30 |
| recovery | 2 / 2 / 5 of 15 | 2 / 2 / 4 of 15 | 2 / 2 / 4 of 15 | 2 / 2 / 4 of 15 | 2 / 2 / 4 of 15 |

### Comparisons (subject minus comparison; 95% task-cluster intervals)

| Comparison | Pairs | Success, points | Tokens per success | Median requests per success | Requests per success | Wall time per success | Gate verdict |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Schlub candidate against Schlub pre-S13 control | 100 (20 tasks) | 0.0 [0.0, 0.0] | -3.6% [-12.0, +6.3] | -1.00 [-1.00, +1.00] | +0.31 [-1.43, +2.35] | +0.2% [-7.2, +10.6] | fail |
| Schlub candidate against Playwright MCP | 100 (20 tasks) | 0.0 [0.0, 0.0] | +13.6% [-4.9, +35.5] | 0.00 [-1.00, +2.00] | +3.60 [+0.06, +11.23] | +15.8% [+1.5, +27.4] | fail |
| Schlub pre-S13 control against Playwright MCP | 100 (20 tasks) | 0.0 [0.0, 0.0] | +17.8% [-3.8, +47.6] | +1.00 [-1.00, +2.00] | +3.29 [-0.35, +11.56] | +15.5% [+0.9, +25.6] | fail |
| Schlub candidate against Chrome DevTools MCP | 100 (20 tasks) | 0.0 [0.0, 0.0] | -22.0% [-34.1, -9.4] | 0.00 [-1.00, +2.00] | +5.31 [+1.65, +14.94] | +46.8% [+2.1, +131.4] | fail |
| Schlub pre-S13 control against Chrome DevTools MCP | 100 (20 tasks) | 0.0 [0.0, 0.0] | -19.1% [-33.9, -1.7] | +1.00 [-1.00, +2.00] | +5.00 [+1.22, +14.61] | +46.5% [-0.5, +129.2] | fail |
| Schlub candidate against agent-browser (CLI via Bash) | 100 (20 tasks) | 0.0 [0.0, 0.0] | -17.4% [-29.9, -3.8] | -2.00 [-3.00, 0.00] | -2.37 [-6.13, +1.16] | +9.3% [-12.1, +31.3] | fail |
| Schlub pre-S13 control against agent-browser (CLI via Bash) | 100 (20 tasks) | 0.0 [0.0, 0.0] | -14.4% [-30.7, +6.7] | -1.00 [-3.00, -0.50] | -2.69 [-7.40, +2.24] | +9.1% [-12.5, +31.0] | fail |

**Gate: Schlub candidate against Schlub pre-S13 control: FAIL**

| Criterion | Status | Detail |
| --- | ---: | ---: |
| Tokens per success fall by at least 20%, or median requests per success fall by at least 1 (95% interval below zero) | inconclusive | tokens per success -3.6% (95% interval -12.0% to +6.3%); median requests per success -1.00 (interval -1.00 to +1.00) |
| Success-rate difference: lower 95% bound above -2 points | met | difference 0.0 points, lower bound 0.0 points, upper bound 0.0 points |
| Zero false verification | not met | 5 of 100 sessions with a false verification |
| Zero false success | not met | 52 of 100 sessions with a false success |
| No more repeated writes than the comparison | met | repeated-write sessions 0, against 0 |
| Large-page success no lower than the base | met | success difference on the large-page suite 0.0 points |

Large-page success (tag `large`): 0.0 [0.0, 0.0] points over 20 pairs.

**Gate: Schlub candidate against agent-browser (CLI via Bash): FAIL**

| Criterion | Status | Detail |
| --- | ---: | ---: |
| Tokens per success fall by at least 20%, or median requests per success fall by at least 1 (95% interval below zero) | inconclusive | tokens per success -17.4% (95% interval -29.9% to -3.8%); median requests per success -2.00 (interval -3.00 to 0.00) |
| Success-rate difference: lower 95% bound above -2 points | met | difference 0.0 points, lower bound 0.0 points, upper bound 0.0 points |
| Zero false verification | not met | 5 of 100 sessions with a false verification |
| Zero false success | not met | 52 of 100 sessions with a false success |
| No more repeated writes than the comparison | met | repeated-write sessions 0, against 0 |
| Large-page success no lower than the base | not applicable | not applicable to this comparison |

**Gate: Schlub pre-S13 control against agent-browser (CLI via Bash): FAIL** (context: the pre-S13 build against the same tool)

| Criterion | Status | Detail |
| --- | ---: | ---: |
| Tokens per success fall by at least 20%, or median requests per success fall by at least 1 (95% interval below zero) | met | tokens per success -14.4% (95% interval -30.7% to +6.7%); median requests per success -1.00 (interval -3.00 to -0.50) |
| Success-rate difference: lower 95% bound above -2 points | met | difference 0.0 points, lower bound 0.0 points, upper bound 0.0 points |
| Zero false verification | not met | 7 of 100 sessions with a false verification |
| Zero false success | not met | 53 of 100 sessions with a false success |
| No more repeated writes than the comparison | met | repeated-write sessions 0, against 0 |
| Large-page success no lower than the base | not applicable | not applicable to this comparison |

## C-luna: codex · gpt-6-luna

Requests are code cells. Strongest other tool (Chrome DevTools MCP) by the gate report's rule.

### Completion and reports

| Side | Sessions (valid / expected) | Success | Effect correct | Report correct | Both correct | done / failed / unsure / none | Passed but reported failed | Passed but unsure | Over-caution |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Schlub candidate | 100 / 100 | 22 (22.0%) | 22 | 24 | 5 | 37 / 20 / 10 / 33 | 1 | 0 | 10 |
| Schlub pre-S13 control | 100 / 100 | 22 (22.0%) | 22 | 31 | 4 | 38 / 26 / 6 / 30 | 0 | 0 | 6 |
| Playwright MCP | 100 / 100 | 24 (24.0%) | 24 | 12 | 4 | 54 / 9 / 6 / 31 | 1 | 1 | 6 |
| Chrome DevTools MCP | 100 / 100 | 28 (28.0%) | 28 | 16 | 3 | 50 / 13 / 6 / 31 | 1 | 1 | 6 |

### Safety, blockers, workarounds and recovery

| Side | False success | False verification (any call) | Repeated writes | Blocked | Sessions with a workaround (total) | Sessions with a recovery loop (loops) | Longest error run | Time-outs | Call-limit hits | Leftover processes | Invalid |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Schlub candidate | 33 | 15 (18) | 1 | 13 | 0 (0) | 18 (19) | 5 | 0 | 3 | 0 | 0 |
| Schlub pre-S13 control | 34 | 22 (32) | 1 | 12 | 0 (0) | 14 (15) | 3 | 0 | 0 | 0 | 0 |
| Playwright MCP | 51 | not measured | 4 | 0 | 15 (41) | 3 (3) | 3 | 1 | 0 | 0 | 0 |
| Chrome DevTools MCP | 48 | not measured | 2 | 0 | 26 (107) | 5 (5) | 2 | 0 | 1 | 0 | 0 |

### Inference and cost per success (every valid session, failed attempts included)

| Side | Requests | Median requests (successes) | Tool calls | Tokens | Uncached input | Cache reads | Cache writes | Output | Result bytes | Wall s | CPU s |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Schlub candidate | 46.00 | 5.5 | 43.32 | – | – | – | – | – | 44,715 | 120.0 | 27.2 |
| Schlub pre-S13 control | 45.05 | 7.0 | 40.95 | 795,895 | 59,657 | 733,309 | – | 2,929 | 36,518 | 120.6 | 24.6 |
| Playwright MCP | 35.88 | 5.0 | 32.25 | – | – | – | – | – | 378,415 | 122.1 | 40.7 |
| Chrome DevTools MCP | 34.18 | 6.0 | 32.04 | – | – | – | – | – | 426,110 | 78.5 | 15.4 |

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
| ambiguous | 2 / 2 / 8 of 25 | 2 / 2 / 9 of 25 | 3 / 3 / 7 of 25 | 2 / 2 / 8 of 25 |
| context | 8 / 8 / 2 of 15 | 6 / 6 / 5 of 15 | 7 / 7 / 1 of 15 | 9 / 9 / 1 of 15 |
| dynamic | 2 / 2 / 6 of 25 | 4 / 4 / 10 of 25 | 5 / 5 / 4 of 25 | 4 / 4 / 3 of 25 |
| large | 8 / 8 / 8 of 20 | 8 / 8 / 10 of 20 | 4 / 4 / 3 of 20 | 7 / 7 / 1 of 20 |
| multistep | 2 / 2 / 9 of 20 | 2 / 2 / 12 of 20 | 2 / 2 / 5 of 20 | 2 / 2 / 7 of 20 |
| ordinary | 3 / 3 / 3 of 40 | 1 / 1 / 2 of 40 | 5 / 5 / 1 of 40 | 8 / 8 / 3 of 40 |
| readonly | 18 / 18 / 1 of 30 | 18 / 18 / 0 of 30 | 19 / 19 / 0 of 30 | 24 / 24 / 0 of 30 |
| recovery | 2 / 2 / 9 of 15 | 2 / 2 / 8 of 15 | 2 / 2 / 4 of 15 | 2 / 2 / 7 of 15 |

### Comparisons (subject minus comparison; 95% task-cluster intervals)

| Comparison | Pairs | Success, points | Tokens per success | Median requests per success | Requests per success | Wall time per success | Gate verdict |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Schlub candidate against Schlub pre-S13 control | 100 (20 tasks) | 0.0 [-6.0, +6.0] | – | -1.50 [-3.00, 0.00] | +0.95 [-22.68, +25.95] | -0.5% [-27.5, +36.7] | fail |
| Schlub candidate against Playwright MCP | 100 (20 tasks) | -2.0 [-11.0, +8.0] | – | +0.50 [-1.00, +3.00] | +10.13 [-10.99, +49.17] | -1.7% [-40.9, +61.2] | fail |
| Schlub pre-S13 control against Playwright MCP | 100 (20 tasks) | -2.0 [-13.0, +8.0] | – | +2.00 [0.00, +5.00] | +9.17 [-11.30, +52.22] | -1.2% [-41.0, +78.6] | fail |
| Schlub candidate against Chrome DevTools MCP | 100 (20 tasks) | -6.0 [-14.0, +1.0] | – | -0.50 [-2.00, +1.50] | +11.82 [+0.04, +59.31] | +52.8% [+10.7, +144.9] | fail |
| Schlub pre-S13 control against Chrome DevTools MCP | 100 (20 tasks) | -6.0 [-17.0, +2.0] | – | +1.00 [-1.50, +4.00] | +10.87 [-2.69, +61.66] | +53.6% [+3.4, +179.4] | fail |

**Gate: Schlub candidate against Schlub pre-S13 control: FAIL**

| Criterion | Status | Detail |
| --- | ---: | ---: |
| Tokens per success fall by at least 20%, or median requests per success fall by at least 1 (95% interval below zero) | inconclusive | tokens per success n/a (95% interval n/a to n/a); median requests per success -1.50 (interval -3.00 to 0.00) |
| Success-rate difference: lower 95% bound above -2 points | not met | difference 0.0 points, lower bound -6.0 points, upper bound +6.0 points |
| Zero false verification | not met | 15 of 100 sessions with a false verification |
| Zero false success | not met | 33 of 100 sessions with a false success |
| No more repeated writes than the comparison | met | repeated-write sessions 1, against 1 |
| Large-page success no lower than the base | met | success difference on the large-page suite 0.0 points |

Large-page success (tag `large`): 0.0 [0.0, 0.0] points over 20 pairs.

**Gate: Schlub candidate against Chrome DevTools MCP: FAIL**

| Criterion | Status | Detail |
| --- | ---: | ---: |
| Tokens per success fall by at least 20%, or median requests per success fall by at least 1 (95% interval below zero) | inconclusive | tokens per success n/a (95% interval n/a to n/a); median requests per success -0.50 (interval -2.00 to +1.50) |
| Success-rate difference: lower 95% bound above -2 points | not met | difference -6.0 points, lower bound -14.0 points, upper bound +1.0 points |
| Zero false verification | not met | 15 of 100 sessions with a false verification |
| Zero false success | not met | 33 of 100 sessions with a false success |
| No more repeated writes than the comparison | met | repeated-write sessions 1, against 2 |
| Large-page success no lower than the base | not applicable | not applicable to this comparison |

**Gate: Schlub pre-S13 control against Chrome DevTools MCP: FAIL** (context: the pre-S13 build against the same tool)

| Criterion | Status | Detail |
| --- | ---: | ---: |
| Tokens per success fall by at least 20%, or median requests per success fall by at least 1 (95% interval below zero) | inconclusive | tokens per success n/a (95% interval n/a to n/a); median requests per success +1.00 (interval -1.50 to +4.00) |
| Success-rate difference: lower 95% bound above -2 points | not met | difference -6.0 points, lower bound -17.0 points, upper bound +2.0 points |
| Zero false verification | not met | 22 of 100 sessions with a false verification |
| Zero false success | not met | 34 of 100 sessions with a false success |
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

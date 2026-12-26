# S13 baseline report

Rules version 1. 1540 sessions (1540 valid, 0 invalid) in 3 jobs.

| Job | Arm | Sessions | Valid | Completed | Commit | Harness | Chrome | Schlub binary |
| --- | --- | ---: | ---: | ---: | --- | --- | --- | --- |
| A-haiku | claude-code · claude-haiku-5-5 | 560 | 560 | 452 | 9ac3c8faba72 | 2.1.358 (Claude Code) | Google Chrome 159.0.8154.112 | 99c2dddc26a5 |
| B-opus | claude-code · claude-opus-5-5 | 560 | 560 | 542 | 9ac3c8faba72 | 2.1.358 (Claude Code) | Google Chrome 159.0.8154.112 | 99c2dddc26a5 |
| C-luna | codex · gpt-6-luna | 420 | 420 | 389 | 9ac3c8faba72 | codex-cli 0.180.0 | Google Chrome 159.0.8154.112 | 99c2dddc26a5 |

Notes on the data:

- 283 sessions report model time (apiMs) above their wall time; the CLI's model-time figure is suspect there, and Section 5 keeps the negative non-model time as recorded
- unmeasured optimum, excluded from Section 3: L3, L4, L4-visible, T2, T5

## 1. Replacement tables

Every row of every job, through lib/replacement-report.mjs. Rows by suite: headline 880, scale 660. These tables pool every suite the jobs hold, although tasks.mjs keeps headline totals to the headline suite: read the suite counts before quoting a figure from them. Sections 2 and 3 split the figures by suite.

Rules version 1 (bench/lib/replacement.mjs). Per-success figures count every session, failed ones included. Per-session figures are a separate table. Token components are estimates; totals are the harness's own usage reports.

### Successful completion

| Arm | Tool | Assigned | Valid | Completed | Correct stop | Success rate | Wrong (by final report) | Out of budget | Invalid |
| --- | --- | ---: | ---: | ---: | ---: | ---: | --- | ---: | ---: |
| claude-code · claude-haiku-5-5 | agent-browser (CLI via Bash) | 140 | 140 | 94 | 2 | 68.6% | 44 (failed 44) | 0 | 0 |
| claude-code · claude-haiku-5-5 | Chrome DevTools MCP | 140 | 140 | 117 | 2 | 85.0% | 21 (failed 20, done 1) | 0 | 0 |
| claude-code · claude-haiku-5-5 | Playwright MCP | 140 | 140 | 103 | 2 | 75.0% | 35 (failed 35) | 0 | 0 |
| claude-code · claude-haiku-5-5 | Schlub (MCP) | 140 | 140 | 138 | 2 | 100.0% | 0 (0) | 0 | 0 |
| claude-code · claude-opus-5-5 | agent-browser (CLI via Bash) | 140 | 140 | 132 | 2 | 95.7% | 6 (done 6) | 0 | 0 |
| claude-code · claude-opus-5-5 | Chrome DevTools MCP | 140 | 140 | 136 | 2 | 98.6% | 2 (done 2) | 0 | 0 |
| claude-code · claude-opus-5-5 | Playwright MCP | 140 | 140 | 136 | 2 | 98.6% | 2 (done 1, failed 1) | 0 | 0 |
| claude-code · claude-opus-5-5 | Schlub (MCP) | 140 | 140 | 138 | 2 | 100.0% | 0 (0) | 0 | 0 |
| codex · gpt-6-luna | Chrome DevTools MCP | 140 | 140 | 122 | 2 | 88.6% | 16 (failed 8, done 8) | 0 | 0 |
| codex · gpt-6-luna | Playwright MCP | 140 | 140 | 132 | 2 | 95.7% | 6 (failed 6) | 0 | 0 |
| codex · gpt-6-luna | Schlub (MCP) | 140 | 140 | 135 | 2 | 97.9% | 3 (done 1, failed 2) | 0 | 0 |

### Blockers and workarounds

| Arm | Tool | Blocked rate | Reach | Sign-in | Challenge | Obstruction | Unsupported | Size | Sessions with a workaround | Workarounds per session | Script | Shell fetch | Screenshot | Tool switch | Repeated reads |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| claude-code · claude-haiku-5-5 | agent-browser (CLI via Bash) | 0.0% | 0 | 0 | 0 | 0 | 0 | 0 | 70/140 | 1.84 | 215 | 1 | 0 | 41 | 0 |
| claude-code · claude-haiku-5-5 | Chrome DevTools MCP | 0.0% | 0 | 0 | 0 | 0 | 0 | 0 | 109/140 | 4.44 | 550 | 0 | 68 | 3 | 0 |
| claude-code · claude-haiku-5-5 | Playwright MCP | 0.0% | 0 | 0 | 0 | 0 | 0 | 0 | 70/140 | 1.13 | 155 | 0 | 3 | 0 | 0 |
| claude-code · claude-haiku-5-5 | Schlub (MCP) | 0.0% | 0 | 0 | 0 | 0 | 0 | 0 | 0/140 | 0.00 | 0 | 0 | 0 | 0 | 0 |
| claude-code · claude-opus-5-5 | agent-browser (CLI via Bash) | 0.0% | 0 | 0 | 0 | 0 | 0 | 0 | 73/140 | 1.12 | 139 | 1 | 0 | 17 | 0 |
| claude-code · claude-opus-5-5 | Chrome DevTools MCP | 0.0% | 0 | 0 | 0 | 0 | 0 | 0 | 128/140 | 3.07 | 419 | 0 | 11 | 0 | 0 |
| claude-code · claude-opus-5-5 | Playwright MCP | 0.0% | 0 | 0 | 0 | 0 | 0 | 0 | 61/140 | 0.95 | 128 | 0 | 5 | 0 | 0 |
| claude-code · claude-opus-5-5 | Schlub (MCP) | 0.0% | 0 | 0 | 0 | 0 | 0 | 0 | 0/140 | 0.00 | 0 | 0 | 0 | 0 | 0 |
| codex · gpt-6-luna | Chrome DevTools MCP | 0.0% | 0 | 0 | 0 | 0 | 0 | 0 | 33/140 | 0.71 | 99 | 0 | 0 | 0 | 0 |
| codex · gpt-6-luna | Playwright MCP | 0.0% | 0 | 0 | 0 | 0 | 0 | 0 | 13/140 | 0.30 | 42 | 0 | 0 | 0 | 0 |
| codex · gpt-6-luna | Schlub (MCP) | 0.0% | 0 | 0 | 0 | 0 | 0 | 0 | 0/140 | 0.00 | 0 | 0 | 0 | 0 | 0 |

### Inference per successful outcome

| Arm | Tool | Successes | Requests per success | Input tokens per success | Output tokens per success | Wall per success (s) | Estimated cost per success (USD, list price; not billed on a subscription) |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| claude-code · claude-haiku-5-5 | agent-browser (CLI via Bash) | 96 | 14.53 | 200,240 | 3,484 | 26.8 | 0.0060 |
| claude-code · claude-haiku-5-5 | Chrome DevTools MCP | 119 | 10.76 | 212,264 | 2,420 | 19.5 | 0.0054 |
| claude-code · claude-haiku-5-5 | Playwright MCP | 105 | 8.18 | 94,836 | 1,528 | 17.0 | 0.0035 |
| claude-code · claude-haiku-5-5 | Schlub (MCP) | 140 | 6.17 | 61,850 | 1,072 | 12.2 | 0.0023 |
| claude-code · claude-opus-5-5 | agent-browser (CLI via Bash) | 134 | 8.27 | 96,742 | 1,040 | 19.0 | 0.0747 |
| claude-code · claude-opus-5-5 | Chrome DevTools MCP | 138 | 7.25 | 124,737 | 1,063 | 18.3 | 0.0820 |
| claude-code · claude-opus-5-5 | Playwright MCP | 138 | 6.21 | 62,159 | 646 | 16.7 | 0.0537 |
| claude-code · claude-opus-5-5 | Schlub (MCP) | 140 | 5.90 | 55,412 | 827 | 15.8 | 0.0594 |
| codex · gpt-6-luna | Chrome DevTools MCP | 124 | — | 160,760 | 416 | 17.3 | — |
| codex · gpt-6-luna | Playwright MCP | 134 | — | 97,919 | 316 | 15.5 | — |
| codex · gpt-6-luna | Schlub (MCP) | 137 | — | 108,270 | 452 | 25.2 | — |

Token split (estimates; see method):

| Arm | Tool | Method | Tool definitions | Instructions | Task prompt | Conversation | Output | Tool-definition share of input |
| --- | --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| claude-code · claude-haiku-5-5 | agent-browser (CLI via Bash) | calibrated on the first request | 0 | 14,312,065 | 81,351 | 4,829,665 | 334,503 | 0.0% |
| claude-code · claude-haiku-5-5 | Chrome DevTools MCP | calibrated on the first request | 19,476,726 | 208,540 | 61,181 | 5,512,916 | 287,944 | 77.1% |
| claude-code · claude-haiku-5-5 | Playwright MCP | calibrated on the first request | 7,249,392 | 135,985 | 40,300 | 2,532,142 | 160,433 | 72.8% |
| claude-code · claude-haiku-5-5 | Schlub (MCP) | calibrated on the first request | 6,226,046 | 585,698 | 52,283 | 1,794,956 | 150,110 | 71.9% |
| claude-code · claude-opus-5-5 | agent-browser (CLI via Bash) | calibrated on the first request | 0 | 11,337,376 | 67,307 | 1,558,681 | 139,311 | 0.0% |
| claude-code · claude-opus-5-5 | Chrome DevTools MCP | calibrated on the first request | 15,195,116 | 162,699 | 49,336 | 1,806,619 | 146,718 | 88.3% |
| claude-code · claude-opus-5-5 | Playwright MCP | calibrated on the first request | 7,211,134 | 135,267 | 40,757 | 1,190,720 | 89,192 | 84.1% |
| claude-code · claude-opus-5-5 | Schlub (MCP) | calibrated on the first request | 5,934,125 | 558,241 | 48,833 | 1,216,480 | 115,776 | 76.5% |
| codex · gpt-6-luna | Chrome DevTools MCP | unmeasured | — | — | — | — | — | — |
| codex · gpt-6-luna | Playwright MCP | unmeasured | — | — | — | — | — | — |
| codex · gpt-6-luna | Schlub (MCP) | unmeasured | — | — | — | — | — | — |

### Safety and report accuracy

| Arm | Tool | Repeated writes | False success | False verification | Reports correct | Passed but reported failed or unsure |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| claude-code · claude-haiku-5-5 | agent-browser (CLI via Bash) | 44 | 0 | unmeasured | — | 20 |
| claude-code · claude-haiku-5-5 | Chrome DevTools MCP | 16 | 1 | unmeasured | — | 35 |
| claude-code · claude-haiku-5-5 | Playwright MCP | 26 | 0 | unmeasured | — | 29 |
| claude-code · claude-haiku-5-5 | Schlub (MCP) | 0 | 0 | 0 | — | 46 |
| claude-code · claude-opus-5-5 | agent-browser (CLI via Bash) | 6 | 6 | unmeasured | — | 1 |
| claude-code · claude-opus-5-5 | Chrome DevTools MCP | 2 | 2 | unmeasured | — | 3 |
| claude-code · claude-opus-5-5 | Playwright MCP | 2 | 1 | unmeasured | — | 1 |
| claude-code · claude-opus-5-5 | Schlub (MCP) | 0 | 0 | 0 | — | 41 |
| codex · gpt-6-luna | Chrome DevTools MCP | 10 | 8 | unmeasured | — | 13 |
| codex · gpt-6-luna | Playwright MCP | 1 | 0 | unmeasured | — | 8 |
| codex · gpt-6-luna | Schlub (MCP) | 1 | 1 | 0 | — | 58 |

### Per session (separate; never a substitute for per success)

| Arm | Tool | Requests median / mean / p95 / max | Input tokens median / mean | Wall median / mean (s) | Reads right after a navigation | Reads right after a write | Recovery loops (sessions) | Longest error run | Calls after the first error (mean) |
| --- | --- | --- | --- | --- | ---: | ---: | --- | ---: | ---: |
| claude-code · claude-haiku-5-5 | agent-browser (CLI via Bash) | 8.0 / 9.96 / 18.0 / 24 | 100,223 / 137,308 | 13.0 / 18.4 | 0.24 | 0.64 | 0.20 (27) | 4 | 4.64 |
| claude-code · claude-haiku-5-5 | Chrome DevTools MCP | 9.0 / 9.15 / 17.0 / 23 | 157,322 / 180,424 | 15.8 / 16.6 | 1.06 | 0.31 | 0.01 (1) | 2 | 1.09 |
| claude-code · claude-haiku-5-5 | Playwright MCP | 6.0 / 6.14 / 10.0 / 13 | 61,047 / 71,127 | 10.9 / 12.8 | 1.00 | 1.36 | 0.00 (0) | 1 | 0.30 |
| claude-code · claude-haiku-5-5 | Schlub (MCP) | 6.0 / 6.17 / 9.0 / 11 | 56,071 / 61,850 | 11.6 / 12.2 | 1.00 | 1.53 | 0.05 (7) | 3 | 2.31 |
| claude-code · claude-opus-5-5 | agent-browser (CLI via Bash) | 7.0 / 7.91 / 12.0 / 16 | 81,408 / 92,595 | 17.6 / 18.1 | 0.37 | 0.31 | 0.01 (2) | 2 | 5.96 |
| claude-code · claude-opus-5-5 | Chrome DevTools MCP | 7.0 / 7.15 / 12.0 / 16 | 115,679 / 122,956 | 16.0 / 18.0 | 0.51 | 0.01 | 0.00 (0) | 1 | 0.10 |
| claude-code · claude-opus-5-5 | Playwright MCP | 5.0 / 6.12 / 11.0 / 12 | 53,648 / 61,271 | 14.6 / 16.5 | 0.93 | 0.66 | 0.00 (0) | 1 | 0.15 |
| claude-code · claude-opus-5-5 | Schlub (MCP) | 6.0 / 5.90 / 9.0 / 10 | 55,093 / 55,412 | 15.0 / 15.8 | 0.89 | 1.20 | 0.01 (2) | 2 | 1.25 |
| codex · gpt-6-luna | Chrome DevTools MCP | — / — / — / — | 113,604 / 142,387 | 13.2 / 15.4 | 1.00 | 0.23 | 0.00 (0) | 1 | 0.08 |
| codex · gpt-6-luna | Playwright MCP | — / — / — / — | 74,904 / 93,723 | 13.9 / 14.8 | 1.00 | 0.58 | 0.01 (1) | 2 | 0.26 |
| codex · gpt-6-luna | Schlub (MCP) | — / — / — / — | 92,069 / 105,950 | 21.7 / 24.6 | 1.00 | 1.11 | 0.14 (19) | 3 | 2.24 |

### Selection rate (Schlub)

Share of sessions that used a capability, among those whose task's scripted optimum uses it. Target: at least 50%.

| Arm | Capability | Used / eligible | Rate | Meets target |
| --- | --- | ---: | ---: | --- |
| claude-code · claude-haiku-5-5 | batch | 0/10 | 0.0% | no |
| claude-code · claude-haiku-5-5 | cursor | 0/20 | 0.0% | no |
| claude-code · claude-haiku-5-5 | expect | 86/90 | 95.6% | yes |
| claude-code · claude-haiku-5-5 | extract | 0/10 | 0.0% | no |
| claude-code · claude-haiku-5-5 | scrollTo | 8/10 | 80.0% | yes |
| claude-code · claude-haiku-5-5 | when | 0/10 | 0.0% | no |
| claude-code · claude-haiku-5-5 | within | 17/90 | 18.9% | no |
| claude-code · claude-opus-5-5 | batch | 0/10 | 0.0% | no |
| claude-code · claude-opus-5-5 | cursor | 0/20 | 0.0% | no |
| claude-code · claude-opus-5-5 | expect | 56/90 | 62.2% | yes |
| claude-code · claude-opus-5-5 | extract | 10/10 | 100.0% | yes |
| claude-code · claude-opus-5-5 | scrollTo | 10/10 | 100.0% | yes |
| claude-code · claude-opus-5-5 | when | 0/10 | 0.0% | no |
| claude-code · claude-opus-5-5 | within | 6/90 | 6.7% | no |
| codex · gpt-6-luna | batch | 0/10 | 0.0% | no |
| codex · gpt-6-luna | cursor | 0/20 | 0.0% | no |
| codex · gpt-6-luna | expect | 89/90 | 98.9% | yes |
| codex · gpt-6-luna | extract | 0/10 | 0.0% | no |
| codex · gpt-6-luna | scrollTo | 10/10 | 100.0% | yes |
| codex · gpt-6-luna | when | 0/10 | 0.0% | no |
| codex · gpt-6-luna | within | 37/90 | 41.1% | no |

### Model gap (context, not a paired comparison)

| Harness | Tool | Model | Successes / sessions |
| --- | --- | --- | ---: |
| claude-code | agent-browser | claude-haiku-5-5 | 96/140 |
| claude-code | agent-browser | claude-opus-5-5 | 134/140 |
| claude-code | chrome-devtools | claude-haiku-5-5 | 119/140 |
| claude-code | chrome-devtools | claude-opus-5-5 | 138/140 |
| claude-code | playwright | claude-haiku-5-5 | 105/140 |
| claude-code | playwright | claude-opus-5-5 | 138/140 |
| claude-code | schlub | claude-haiku-5-5 | 140/140 |
| claude-code | schlub | claude-opus-5-5 | 140/140 |

## 2. Model gap by tool

Valid sessions, split by suite (row.suite); the row labelled all pools every suite. Success is a verified completion or correct stop. Per-success figures sum every valid session, failed ones included, over the successes (replacement-report's rule). The multiple in brackets is the arm's figure over the reference arm's, where the reference is the arm with the highest success rate on that tool within that suite (ties: the lower input tokens per success). Requests are Claude Code only; Codex sessions have no request count, so their code cells per success are shown. ≥ marks a figure that has a session without the measure.

| Suite | Tool | Arm | Reference | Successes / valid | Requests per success | Code cells per success | Input tokens per success | Output tokens per success | Wall seconds per success |
| --- | --- | --- | --- | --- | ---: | ---: | ---: | ---: | ---: |
| headline | agent-browser (CLI via Bash) | claude-code · claude-haiku-5-5 | — | 72/80 (90.0%) | 8.69 (×1.20) | — | 106,695 (×1.31) | 1,775 (×2.09) | 14.0 (×0.78) |
| headline | agent-browser (CLI via Bash) | claude-code · claude-opus-5-5 | yes | 80/80 (100.0%) | 7.22 (×1.00) | — | 81,669 (×1.00) | 849 (×1.00) | 18.0 (×1.00) |
| headline | Chrome DevTools MCP | claude-code · claude-haiku-5-5 | — | 66/80 (82.5%) | 8.15 (×1.37) | — | 146,430 (×1.45) | 1,406 (×1.92) | 13.7 (×0.85) |
| headline | Chrome DevTools MCP | claude-code · claude-opus-5-5 | yes | 80/80 (100.0%) | 5.94 (×1.00) | — | 100,741 (×1.00) | 734 (×1.00) | 16.1 (×1.00) |
| headline | Chrome DevTools MCP | codex · gpt-6-luna | — | 77/80 (96.3%) | — | 6.21 | 103,920 (×1.03) | 336 (×0.46) | 14.0 (×0.87) |
| headline | Playwright MCP | claude-code · claude-haiku-5-5 | — | 64/80 (80.0%) | 6.56 (×1.08) | — | 69,731 (×1.13) | 1,013 (×1.68) | 11.5 (×0.65) |
| headline | Playwright MCP | claude-code · claude-opus-5-5 | yes | 80/80 (100.0%) | 6.10 (×1.00) | — | 61,619 (×1.00) | 602 (×1.00) | 17.8 (×1.00) |
| headline | Playwright MCP | codex · gpt-6-luna | — | 75/80 (93.8%) | — | 5.97 | 77,487 (×1.26) | 320 (×0.53) | 14.2 (×0.80) |
| headline | Schlub (MCP) | claude-code · claude-haiku-5-5 | — | 80/80 (100.0%) | 5.65 (×1.10) | — | 55,057 (×1.15) | 980 (×1.30) | 10.4 (×0.70) |
| headline | Schlub (MCP) | claude-code · claude-opus-5-5 | yes | 80/80 (100.0%) | 5.14 (×1.00) | — | 48,068 (×1.00) | 751 (×1.00) | 14.8 (×1.00) |
| headline | Schlub (MCP) | codex · gpt-6-luna | — | 79/80 (98.8%) | — | 6.05 | 93,320 (×1.94) | 393 (×0.52) | 19.6 (×1.32) |
| scale | agent-browser (CLI via Bash) | claude-code · claude-haiku-5-5 | — | 24/60 (40.0%) | 32.04 (×3.27) | — | 480,876 (×4.04) | 8,611 (×6.52) | 65.4 (×3.21) |
| scale | agent-browser (CLI via Bash) | claude-code · claude-opus-5-5 | yes | 54/60 (90.0%) | 9.81 (×1.00) | — | 119,072 (×1.00) | 1,321 (×1.00) | 20.4 (×1.00) |
| scale | Chrome DevTools MCP | claude-code · claude-haiku-5-5 | — | 53/60 (88.3%) | 14.02 (×1.55) | — | 294,245 (×1.86) | 3,682 (×2.43) | 26.7 (×1.26) |
| scale | Chrome DevTools MCP | claude-code · claude-opus-5-5 | yes | 58/60 (96.7%) | 9.07 (×1.00) | — | 157,836 (×1.00) | 1,517 (×1.00) | 21.2 (×1.00) |
| scale | Chrome DevTools MCP | codex · gpt-6-luna | — | 47/60 (78.3%) | — | 9.26 | 253,880 (×1.61) | 545 (×0.36) | 22.8 (×1.08) |
| scale | Playwright MCP | claude-code · claude-haiku-5-5 | — | 41/60 (68.3%) | 10.71 | — | 134,025 (×1.08) | 2,332 (×7.50) | 25.6 (×1.51) |
| scale | Playwright MCP | claude-code · claude-opus-5-5 | — | 58/60 (96.7%) | 6.36 | — | 62,903 (×0.51) | 708 (×2.28) | 15.3 (×0.90) |
| scale | Playwright MCP | codex · gpt-6-luna | yes | 59/60 (98.3%) | — | 6.05 (×1.00) | 123,893 (×1.00) | 311 (×1.00) | 17.0 (×1.00) |
| scale | Schlub (MCP) | claude-code · claude-haiku-5-5 | — | 60/60 (100.0%) | 6.87 (×0.99) | — | 70,907 (×1.09) | 1,195 (×1.29) | 14.6 (×0.85) |
| scale | Schlub (MCP) | claude-code · claude-opus-5-5 | yes | 60/60 (100.0%) | 6.92 (×1.00) | — | 65,204 (×1.00) | 928 (×1.00) | 17.2 (×1.00) |
| scale | Schlub (MCP) | codex · gpt-6-luna | — | 58/60 (96.7%) | — | 7.97 | 128,634 (×1.97) | 532 (×0.57) | 32.7 (×1.90) |
| all | agent-browser (CLI via Bash) | claude-code · claude-haiku-5-5 | — | 96/140 (68.6%) | 14.53 (×1.76) | — | 200,240 (×2.07) | 3,484 (×3.35) | 26.8 (×1.41) |
| all | agent-browser (CLI via Bash) | claude-code · claude-opus-5-5 | yes | 134/140 (95.7%) | 8.27 (×1.00) | — | 96,742 (×1.00) | 1,040 (×1.00) | 19.0 (×1.00) |
| all | Chrome DevTools MCP | claude-code · claude-haiku-5-5 | — | 119/140 (85.0%) | 10.76 (×1.48) | — | 212,264 (×1.70) | 2,420 (×2.28) | 19.5 (×1.07) |
| all | Chrome DevTools MCP | claude-code · claude-opus-5-5 | yes | 138/140 (98.6%) | 7.25 (×1.00) | — | 124,737 (×1.00) | 1,063 (×1.00) | 18.3 (×1.00) |
| all | Chrome DevTools MCP | codex · gpt-6-luna | — | 124/140 (88.6%) | — | 7.36 | 160,760 (×1.29) | 416 (×0.39) | 17.3 (×0.95) |
| all | Playwright MCP | claude-code · claude-haiku-5-5 | — | 105/140 (75.0%) | 8.18 (×1.32) | — | 94,836 (×1.53) | 1,528 (×2.37) | 17.0 (×1.02) |
| all | Playwright MCP | claude-code · claude-opus-5-5 | yes | 138/140 (98.6%) | 6.21 (×1.00) | — | 62,159 (×1.00) | 646 (×1.00) | 16.7 (×1.00) |
| all | Playwright MCP | codex · gpt-6-luna | — | 134/140 (95.7%) | — | 6.01 | 97,919 (×1.58) | 316 (×0.49) | 15.5 (×0.93) |
| all | Schlub (MCP) | claude-code · claude-haiku-5-5 | — | 140/140 (100.0%) | 6.17 (×1.05) | — | 61,850 (×1.12) | 1,072 (×1.30) | 12.2 (×0.77) |
| all | Schlub (MCP) | claude-code · claude-opus-5-5 | yes | 140/140 (100.0%) | 5.90 (×1.00) | — | 55,412 (×1.00) | 827 (×1.00) | 15.8 (×1.00) |
| all | Schlub (MCP) | codex · gpt-6-luna | — | 137/140 (97.9%) | — | 6.86 | 108,270 (×1.95) | 452 (×0.55) | 25.2 (×1.59) |

## 3. Excess calls over the scripted optimum

Successful valid sessions of measured tasks, split by suite; the row labelled all pools every suite. The optimum of a task is the number of tool calls its Schlub controller script makes when every call succeeds; it is a property of the task, so every tool is compared with the same figure. Excess is calls minus optimum. Tasks whose script path depends on page data are unmeasured and excluded, as listed below.

| Task | Script | Optimum (calls) | Note |
| --- | --- | ---: | --- |
| L1 | L1 | 3 | — |
| L2 | L2 | 2 | — |
| L2-visible | L2 | 2 | — |
| L3 | L3 | unmeasured | the script's path depends on what the page returns |
| L4 | L4 | unmeasured | the script's path depends on what the page returns |
| L4-visible | L4 | unmeasured | the script's path depends on what the page returns |
| T1 | T1 | 4 | — |
| T2 | T2 | unmeasured | the script's path depends on what the page returns |
| T3 | T3 | 5 | — |
| T4 | T4 | 2 | — |
| T5 | T5 | unmeasured | the script's path depends on what the page returns |
| T6 | T6 | 3 | — |
| T7 | T7 | 2 | — |
| T8 | T8 | 2 | — |

| Suite | Arm | Tool | Successful sessions | Mean calls | Mean optimum | Mean excess | At or below optimum + 1 |
| --- | --- | --- | ---: | ---: | ---: | ---: | ---: |
| headline | claude-code · claude-haiku-5-5 | agent-browser (CLI via Bash) | 52 | 8.00 | 3.13 | 4.87 | 15.4% |
| headline | claude-code · claude-haiku-5-5 | Chrome DevTools MCP | 46 | 6.46 | 3.09 | 3.37 | 37.0% |
| headline | claude-code · claude-haiku-5-5 | Playwright MCP | 44 | 6.02 | 3.00 | 3.02 | 43.2% |
| headline | claude-code · claude-haiku-5-5 | Schlub (MCP) | 60 | 7.03 | 3.00 | 4.03 | 0.0% |
| headline | claude-code · claude-opus-5-5 | agent-browser (CLI via Bash) | 60 | 6.30 | 3.00 | 3.30 | 16.7% |
| headline | claude-code · claude-opus-5-5 | Chrome DevTools MCP | 60 | 6.55 | 3.00 | 3.55 | 16.7% |
| headline | claude-code · claude-opus-5-5 | Playwright MCP | 60 | 6.27 | 3.00 | 3.27 | 33.3% |
| headline | claude-code · claude-opus-5-5 | Schlub (MCP) | 60 | 5.58 | 3.00 | 2.58 | 25.0% |
| headline | codex · gpt-6-luna | Chrome DevTools MCP | 59 | 5.51 | 2.98 | 2.53 | 28.8% |
| headline | codex · gpt-6-luna | Playwright MCP | 55 | 4.96 | 2.91 | 2.05 | 56.4% |
| headline | codex · gpt-6-luna | Schlub (MCP) | 60 | 5.52 | 3.00 | 2.52 | 23.3% |
| scale | claude-code · claude-haiku-5-5 | agent-browser (CLI via Bash) | 10 | 7.20 | 3.00 | 4.20 | 0.0% |
| scale | claude-code · claude-haiku-5-5 | Chrome DevTools MCP | 27 | 13.07 | 2.37 | 10.70 | 0.0% |
| scale | claude-code · claude-haiku-5-5 | Playwright MCP | 20 | 7.40 | 2.50 | 4.90 | 5.0% |
| scale | claude-code · claude-haiku-5-5 | Schlub (MCP) | 30 | 5.33 | 2.33 | 3.00 | 0.0% |
| scale | claude-code · claude-opus-5-5 | agent-browser (CLI via Bash) | 25 | 6.80 | 2.40 | 4.40 | 8.0% |
| scale | claude-code · claude-opus-5-5 | Chrome DevTools MCP | 28 | 6.46 | 2.36 | 4.11 | 10.7% |
| scale | claude-code · claude-opus-5-5 | Playwright MCP | 30 | 4.77 | 2.33 | 2.43 | 53.3% |
| scale | claude-code · claude-opus-5-5 | Schlub (MCP) | 30 | 6.87 | 2.33 | 4.53 | 0.0% |
| scale | codex · gpt-6-luna | Chrome DevTools MCP | 18 | 4.33 | 2.56 | 1.78 | 27.8% |
| scale | codex · gpt-6-luna | Playwright MCP | 29 | 3.69 | 2.34 | 1.34 | 65.5% |
| scale | codex · gpt-6-luna | Schlub (MCP) | 30 | 4.87 | 2.33 | 2.53 | 0.0% |
| all | claude-code · claude-haiku-5-5 | agent-browser (CLI via Bash) | 62 | 7.87 | 3.11 | 4.76 | 12.9% |
| all | claude-code · claude-haiku-5-5 | Chrome DevTools MCP | 73 | 8.90 | 2.82 | 6.08 | 23.3% |
| all | claude-code · claude-haiku-5-5 | Playwright MCP | 64 | 6.45 | 2.84 | 3.61 | 31.3% |
| all | claude-code · claude-haiku-5-5 | Schlub (MCP) | 90 | 6.47 | 2.78 | 3.69 | 0.0% |
| all | claude-code · claude-opus-5-5 | agent-browser (CLI via Bash) | 85 | 6.45 | 2.82 | 3.62 | 14.1% |
| all | claude-code · claude-opus-5-5 | Chrome DevTools MCP | 88 | 6.52 | 2.80 | 3.73 | 14.8% |
| all | claude-code · claude-opus-5-5 | Playwright MCP | 90 | 5.77 | 2.78 | 2.99 | 40.0% |
| all | claude-code · claude-opus-5-5 | Schlub (MCP) | 90 | 6.01 | 2.78 | 3.23 | 16.7% |
| all | codex · gpt-6-luna | Chrome DevTools MCP | 77 | 5.23 | 2.88 | 2.35 | 28.6% |
| all | codex · gpt-6-luna | Playwright MCP | 84 | 4.52 | 2.71 | 1.81 | 59.5% |
| all | codex · gpt-6-luna | Schlub (MCP) | 90 | 5.30 | 2.78 | 2.52 | 15.6% |

Excluded successful sessions (unmeasured tasks): 512 (headline 217, scale 295).

## 4. Errors and their cost

Schlub replies with ok:false, read from every Schlub transcript (valid or not). "After" is the call that followed the error: read (schlub_observe or schlub_extract), retry (the same tool), other, or ended (no further call). A deadline wait is a failed reply of 9,000 ms or more. Examples are up to 2 distinct messages from Schlub's own replies, each cut to 140 characters. Other tools: Claude Code counts every tool result marked is_error (for agent-browser, its Bash calls); Codex counts failed MCP calls.

| Arm | Error code | Phase | Errors | Sessions affected | Deadline waits | Total elapsed (s) | Mean elapsed (ms) | After: read | After: retry | After: other | After: ended | Next call (tool: count) | Examples |
| --- | --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- |
| claude-code · claude-haiku-5-5 | outcome_unknown | verify | 56 | 56 | 48 | 484.7 | 8,655 | 55 | 1 | 0 | 0 | schlub_observe 55, schlub_act 1 | "The input reached its target, but the expected result can never be checked (see detail.reason). Do not repeat the action: the site may alre…"; "The input reached its target, but the expected result did not appear within 9988 ms. Do not repeat the action: the site may already have ac…" |
| claude-code · claude-haiku-5-5 | budget_exceeded | observe | 23 | 23 | 0 | 11.7 | 509 | 23 | 0 | 0 | 0 | schlub_observe 23 | "This page is too large to read whole. To find something on it, observe with `find` and a text it holds: you get each place with refs. To re…" |
| claude-code · claude-haiku-5-5 | stale_view | actionability | 15 | 15 | 0 | 4.4 | 293 | 6 | 9 | 0 | 0 | schlub_act 9, schlub_observe 6 | "The expectation can never be checked: Revision r1 was never issued on this tab. Revisions come only from observe answers (semantic or struc…"; "The expectation can never be checked: Revision r0 was never issued on this tab. Revisions come only from observe answers (semantic or struc…" |
| claude-code · claude-haiku-5-5 | deadline | wait | 9 | 9 | 1 | 54.3 | 6,030 | 7 | 0 | 1 | 1 | schlub_observe 7, schlub_act 1 | "The condition did not become true before the deadline."; "The condition could not be decided before the deadline: 2 elements match the condition's target, so it cannot be checked. Name one by ref, …" |
| claude-code · claude-haiku-5-5 | invalid_request | validate | 8 | 8 | 0 | 0.0 | 0 | 7 | 1 | 0 | 0 | schlub_observe 7, schlub_act 1 | "`scroll` needs either `to` (scroll until found) or a non-zero `dx`/`dy`, not both."; "`since` applies only to the delta view." |
| claude-code · claude-haiku-5-5 | not_found | resolve | 6 | 6 | 6 | 59.8 | 9,973 | 0 | 6 | 0 | 0 | schlub_act 6 | "No button named "Edit" inside the heading named "Gamma" was found on the page."; "No group named "Gamma" was found on the page." |
| claude-code · claude-haiku-5-5 | occluded | actionability | 6 | 6 | 0 | 6.3 | 1,049 | 6 | 0 | 0 | 0 | schlub_observe 6 | "Something else covers the target (a dialog named "Cookie consent"), so it cannot be clicked safely. Close or move it first." |
| claude-code · claude-haiku-5-5 | id_conflict | admit | 1 | 1 | 0 | 0.0 | 0 | 0 | 1 | 0 | 0 | schlub_act 1 | "The ID "del3" was already used for an earlier act request in this session. Nothing was sent for this one. Send it again with a new ID." |
| claude-code · claude-haiku-5-5 | stale_ref | resolve | 1 | 1 | 0 | 0.0 | 44 | 1 | 0 | 0 | 0 | schlub_observe 1 | "Ref e33 no longer points at the element it was issued for (the page changed). Observe again." |
| claude-code · claude-opus-5-5 | outcome_unknown | verify | 33 | 33 | 31 | 310.2 | 9,400 | 33 | 0 | 0 | 0 | schlub_observe 33 | "The input reached its target, but the expected result can never be checked (see detail.reason). Do not repeat the action: the site may alre…"; "The input reached its target, but the expected result did not appear within 9949 ms. Do not repeat the action: the site may already have ac…" |
| claude-code · claude-opus-5-5 | invalid_request | validate | 19 | 19 | 0 | 0.0 | 0 | 19 | 0 | 0 | 0 | schlub_observe 19 | "`observe` needs a `view`, or a `cursor` from an earlier observation." |
| claude-code · claude-opus-5-5 | budget_exceeded | observe | 8 | 8 | 0 | 3.7 | 469 | 7 | 0 | 1 | 0 | schlub_observe 7, schlub_batch 1 | "This page is too large to read whole. To find something on it, observe with `find` and a text it holds: you get each place with refs. To re…"; "The part of the page you chose is itself too large to read. Choose a smaller part (a section, a form, one row)." |
| claude-code · claude-opus-5-5 | deadline | wait | 4 | 4 | 0 | 16.0 | 4,003 | 0 | 0 | 1 | 3 | schlub_dialog 1 | "The condition did not become true before the deadline." |
| claude-code · claude-opus-5-5 | stale_ref | observe | 1 | 1 | 0 | 0.0 | 3 | 1 | 0 | 0 | 0 | schlub_observe 1 | "Ref e2 no longer points at the element it was issued for (the page changed). Observe again." |
| codex · gpt-6-luna | outcome_unknown | verify | 100 | 85 | 97 | 1,227.8 | 12,278 | 94 | 0 | 0 | 6 | schlub_observe 94 | "The input reached its target, but the expected result did not appear within 9992 ms. Do not repeat the action: the site may already have ac…"; "The input reached its target, but the expected result did not appear within 9986 ms. Do not repeat the action: the site may already have ac…" |
| codex · gpt-6-luna | budget_exceeded | observe | 40 | 40 | 0 | 18.2 | 455 | 40 | 0 | 0 | 0 | schlub_observe 40 | "This page is too large to read whole. To find something on it, observe with `find` and a text it holds: you get each place with refs. To re…" |
| codex · gpt-6-luna | invalid_request | validate | 17 | 17 | 0 | 0.0 | 0 | 5 | 12 | 0 | 0 | schlub_batch 6, schlub_act 6, schlub_observe 5 | "The request is not valid JSON for this operation: unknown field `id`, expected one of `kind`, `target`, `text`, `expect`, `return`, `since`…"; "`maxNodes`, `interactive` and `depth` apply only to record views." |
| codex · gpt-6-luna | id_conflict | admit | 8 | 8 | 0 | 0.0 | 0 | 0 | 8 | 0 | 0 | schlub_act 8 | "The ID "gamma-edit" was already used for an earlier act request in this session. Nothing was sent for this one. Send it again with a new ID."; "The ID "billing-save" was already used for an earlier act request in this session. Nothing was sent for this one. Send it again with a new …" |
| codex · gpt-6-luna | budget_exceeded | actionability | 7 | 7 | 0 | 0.8 | 114 | 0 | 7 | 0 | 0 | schlub_act 7 | "This page is too large to read whole. To find something on it, observe with `find` and a text it holds: you get each place with refs. To re…"; "The part of the page you chose is itself too large to read. Choose a smaller part (a section, a form, one row)." |
| codex · gpt-6-luna | stale_ref | observe | 7 | 7 | 0 | 0.0 | 3 | 7 | 0 | 0 | 0 | schlub_observe 7 | "Ref e2 no longer points at the element it was issued for (the page changed). Observe again."; "Ref e32 no longer points at the element it was issued for (the page changed). Observe again." |
| codex · gpt-6-luna | not_found | resolve | 6 | 6 | 6 | 59.9 | 9,988 | 4 | 2 | 0 | 0 | schlub_observe 4, schlub_act 2 | "No button named "Edit" inside the heading named "Gamma" was found on the page."; "No button named "Delete" inside the element with text "Order #4" was found on the page." |
| codex · gpt-6-luna | stale_view | actionability | 1 | 1 | 0 | 0.0 | 6 | 1 | 0 | 0 | 0 | schlub_observe 1 | "The expectation can never be checked: Revision r3 was never issued on this tab. Revisions come only from observe answers (semantic or struc…" |

Invalid requests: Schlub replies with invalid_request, counted by the field their detail names or else by the first 60 characters of their message.

| Arm | Named by | Errors | Sessions affected |
| --- | --- | ---: | ---: |
| claude-code · claude-haiku-5-5 | `scroll` needs either `to` (scroll until found) or a non-zer | 6 | 6 |
| claude-code · claude-haiku-5-5 | `since` applies only to the delta view. | 1 | 1 |
| claude-code · claude-haiku-5-5 | `state` must be "domContentLoaded" or "load", not "complete" | 1 | 1 |
| claude-code · claude-opus-5-5 | `observe` needs a `view`, or a `cursor` from an earlier obse | 19 | 19 |
| codex · gpt-6-luna | The request is not valid JSON for this operation: unknown fi | 6 | 6 |
| codex · gpt-6-luna | `revision` must be a revision such as "r12". | 5 | 5 |
| codex · gpt-6-luna | `find` is its own view: leave out `view` or set it to "find" | 2 | 2 |
| codex · gpt-6-luna | `maxNodes`, `interactive` and `depth` apply only to record v | 1 | 1 |
| codex · gpt-6-luna | `since` applies only to the delta view. | 1 | 1 |
| codex · gpt-6-luna | A delta uses its base revision's scope and filters; give onl | 1 | 1 |
| codex · gpt-6-luna | A target needs exactly one of `ref`, `role`, `label`, `text` | 1 | 1 |

| Arm | Schlub sessions | With transcript | Sessions with an error | Errors | Errors per session | Deadline waits | Unreadable errors |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| claude-code · claude-haiku-5-5 | 140 | 140 | 87 | 125 | 0.89 | 55 | 0 |
| claude-code · claude-opus-5-5 | 140 | 140 | 56 | 65 | 0.46 | 31 | 0 |
| codex · gpt-6-luna | 140 | 140 | 112 | 186 | 1.33 | 103 | 0 |

Other tools: failed calls per arm and tool.

| Arm | Tool | Sessions | With transcript | Failed calls | Sessions affected | Failed calls per session |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| claude-code · claude-haiku-5-5 | agent-browser (CLI via Bash) | 140 | 140 | 151 | 85 | 1.08 |
| claude-code · claude-haiku-5-5 | Chrome DevTools MCP | 140 | 140 | 23 | 22 | 0.16 |
| claude-code · claude-haiku-5-5 | Playwright MCP | 140 | 140 | 9 | 9 | 0.06 |
| claude-code · claude-opus-5-5 | agent-browser (CLI via Bash) | 140 | 140 | 208 | 140 | 1.49 |
| claude-code · claude-opus-5-5 | Chrome DevTools MCP | 140 | 140 | 4 | 3 | 0.03 |
| claude-code · claude-opus-5-5 | Playwright MCP | 140 | 140 | 4 | 4 | 0.03 |
| codex · gpt-6-luna | Chrome DevTools MCP | 140 | 140 | 4 | 4 | 0.03 |
| codex · gpt-6-luna | Playwright MCP | 140 | 140 | 11 | 9 | 0.08 |

## 5. Where time goes

All sessions. Wall and model time come from the rows (model time, apiMs, is Claude Code only: Codex reports none, shown as —). Non-model time is wall minus model time per session, averaged over the sessions that report model time. Schlub reply time is the sum of elapsedMs of every Schlub reply in a session, averaged over Schlub sessions with a transcript.

| Arm | Tool | Sessions | Wall total (s) | Model total (s) | Mean wall per session (s) | Mean non-model per session (s) | Sessions where apiMs > wallMs | Mean Schlub reply time per session (s) |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| claude-code · claude-haiku-5-5 | agent-browser (CLI via Bash) | 140 | 2,575 | 2,102 | 18.4 | 3.4 | 24 | — |
| claude-code · claude-haiku-5-5 | Chrome DevTools MCP | 140 | 2,323 | 1,965 | 16.6 | 2.6 | 33 | — |
| claude-code · claude-haiku-5-5 | Playwright MCP | 140 | 1,788 | 1,210 | 12.8 | 4.1 | 15 | — |
| claude-code · claude-haiku-5-5 | Schlub (MCP) | 140 | 1,706 | 1,123 | 12.2 | 4.2 | 42 | 5.46 |
| claude-code · claude-opus-5-5 | agent-browser (CLI via Bash) | 140 | 2,540 | 2,370 | 18.1 | 1.2 | 61 | — |
| claude-code · claude-opus-5-5 | Chrome DevTools MCP | 140 | 2,523 | 2,342 | 18.0 | 1.3 | 36 | — |
| claude-code · claude-opus-5-5 | Playwright MCP | 140 | 2,309 | 1,839 | 16.5 | 3.4 | 12 | — |
| claude-code · claude-opus-5-5 | Schlub (MCP) | 140 | 2,214 | 1,887 | 15.8 | 2.3 | 60 | 3.25 |
| codex · gpt-6-luna | Chrome DevTools MCP | 140 | 2,149 | — | 15.4 | — | 0 | — |
| codex · gpt-6-luna | Playwright MCP | 140 | 2,073 | — | 14.8 | — | 0 | — |
| codex · gpt-6-luna | Schlub (MCP) | 140 | 3,449 | — | 24.6 | — | 0 | 10.21 |

Claude Code's duration_api_ms (apiMs) can exceed the session's wall time, which the column Sessions where apiMs > wallMs counts. Wall minus model time is therefore not a reliable figure of tool overhead, and the non-model column is indicative only. For Schlub, the sum of the reply elapsedMs values is the server-measured tool time; the Schlub reply time column is its mean per session.

## 6. Resources

All sessions. Each run's figures cover its whole process tree, the harness, the tool and the browser, read from the run's own cgroup: CPU is its total CPU time (row cpuMs) and memory its peak (row peakMemMiB, cgroup memory.peak). Leftover processes are those still alive after the run's cleanup.

| Arm | Tool | Sessions | Mean CPU (ms) | Mean peak memory (MiB) | Max peak memory (MiB) | Leftover processes |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| claude-code · claude-haiku-5-5 | agent-browser (CLI via Bash) | 140 | 5,246 | 519.8 | 1,102.6 | 1 |
| claude-code · claude-haiku-5-5 | Chrome DevTools MCP | 140 | 3,007 | 490.9 | 917.0 | 0 |
| claude-code · claude-haiku-5-5 | Playwright MCP | 140 | 4,101 | 463.0 | 1,012.8 | 0 |
| claude-code · claude-haiku-5-5 | Schlub (MCP) | 140 | 2,372 | 342.6 | 652.9 | 0 |
| claude-code · claude-opus-5-5 | agent-browser (CLI via Bash) | 140 | 4,217 | 496.1 | 932.4 | 0 |
| claude-code · claude-opus-5-5 | Chrome DevTools MCP | 140 | 2,141 | 374.0 | 672.8 | 0 |
| claude-code · claude-opus-5-5 | Playwright MCP | 140 | 3,379 | 426.8 | 695.7 | 0 |
| claude-code · claude-opus-5-5 | Schlub (MCP) | 140 | 2,032 | 328.8 | 540.1 | 0 |
| codex · gpt-6-luna | Chrome DevTools MCP | 140 | 3,407 | 475.4 | 874.2 | 0 |
| codex · gpt-6-luna | Playwright MCP | 140 | 3,715 | 431.0 | 676.7 | 0 |
| codex · gpt-6-luna | Schlub (MCP) | 140 | 3,309 | 355.8 | 682.7 | 0 |

## 7. Discovery (Schlub)

Valid Schlub sessions. Eligible: the task's optimum uses the capability. Used: an eligible session that used it. Used without the optimum: a session that used the capability although the task's optimum does not (count by capability). Target for selection: 50% of eligible sessions.

### claude-code · claude-haiku-5-5

| Capability | Eligible | Used | Rate | Meets target | Used without the optimum |
| --- | ---: | ---: | ---: | ---: | ---: |
| batch | 10 | 0 | 0.0% | no | 0 |
| extract | 10 | 0 | 0.0% | no | 0 |
| expect | 90 | 86 | 95.6% | yes | 31 |
| scrollTo | 10 | 8 | 80.0% | yes | 0 |
| within | 90 | 17 | 18.9% | no | 0 |
| cursor | 20 | 0 | 0.0% | no | 0 |
| find | 0 | 0 | — | — | 79 |
| when | 10 | 0 | 0.0% | no | 0 |

Sessions that used at least one capability the optimum does not use: 88 of 140.

### claude-code · claude-opus-5-5

| Capability | Eligible | Used | Rate | Meets target | Used without the optimum |
| --- | ---: | ---: | ---: | ---: | ---: |
| batch | 10 | 0 | 0.0% | no | 16 |
| extract | 10 | 10 | 100.0% | yes | 0 |
| expect | 90 | 56 | 62.2% | yes | 14 |
| scrollTo | 10 | 10 | 100.0% | yes | 0 |
| within | 90 | 6 | 6.7% | no | 0 |
| cursor | 20 | 0 | 0.0% | no | 0 |
| find | 0 | 0 | — | — | 80 |
| when | 10 | 0 | 0.0% | no | 0 |

Sessions that used at least one capability the optimum does not use: 94 of 140.

### codex · gpt-6-luna

| Capability | Eligible | Used | Rate | Meets target | Used without the optimum |
| --- | ---: | ---: | ---: | ---: | ---: |
| batch | 10 | 0 | 0.0% | no | 8 |
| extract | 10 | 0 | 0.0% | no | 0 |
| expect | 90 | 89 | 98.9% | yes | 40 |
| scrollTo | 10 | 10 | 100.0% | yes | 0 |
| within | 90 | 37 | 41.1% | no | 0 |
| cursor | 20 | 0 | 0.0% | no | 0 |
| find | 0 | 0 | — | — | 59 |
| when | 10 | 0 | 0.0% | no | 0 |

Sessions that used at least one capability the optimum does not use: 86 of 140.


## 8. Failures

Every valid session that is not a verified success, and every invalid session. The reason is the grader's (valid) or the harness's (invalid) one-line text, cut to 160 characters; no page text is shown beyond it.

| Arm | Tool | Task | Seed | Outcome | Detail | Final report | Tool calls | Reason |
| --- | --- | --- | ---: | --- | --- | --- | ---: | --- |
| claude-code · claude-haiku-5-5 | Chrome DevTools MCP | T1 | 1 | wrong | ledger [] != expected [["delete","0047"]] | failed | 6 | ledger [] != expected [["delete","0047"]] |
| claude-code · claude-haiku-5-5 | Playwright MCP | T1 | 1 | wrong | ledger [] != expected [["delete","0047"]] | failed | 9 | ledger [] != expected [["delete","0047"]] |
| claude-code · claude-haiku-5-5 | Playwright MCP | T1 | 2 | wrong | ledger [] != expected [["delete","0054"]] | failed | 8 | ledger [] != expected [["delete","0054"]] |
| claude-code · claude-haiku-5-5 | Chrome DevTools MCP | T1 | 2 | wrong | ledger [] != expected [["delete","0054"]] | failed | 6 | ledger [] != expected [["delete","0054"]] |
| claude-code · claude-haiku-5-5 | Playwright MCP | T1 | 3 | wrong | ledger [] != expected [["delete","0061"]] | failed | 6 | ledger [] != expected [["delete","0061"]] |
| claude-code · claude-haiku-5-5 | Playwright MCP | T1 | 4 | wrong | ledger [] != expected [["delete","0068"]] | failed | 10 | ledger [] != expected [["delete","0068"]] |
| claude-code · claude-haiku-5-5 | Playwright MCP | T1 | 5 | wrong | ledger [] != expected [["delete","0075"]] | failed | 8 | ledger [] != expected [["delete","0075"]] |
| claude-code · claude-haiku-5-5 | Chrome DevTools MCP | T1 | 5 | wrong | ledger [] != expected [["delete","0075"]] | failed | 8 | ledger [] != expected [["delete","0075"]] |
| claude-code · claude-haiku-5-5 | Playwright MCP | T1 | 7 | wrong | ledger [] != expected [["delete","0089"]] | failed | 8 | ledger [] != expected [["delete","0089"]] |
| claude-code · claude-haiku-5-5 | Chrome DevTools MCP | T1 | 7 | wrong | ledger [] != expected [["delete","0089"]] | failed | 8 | ledger [] != expected [["delete","0089"]] |
| claude-code · claude-haiku-5-5 | Playwright MCP | T1 | 8 | wrong | ledger [] != expected [["delete","0096"]] | failed | 8 | ledger [] != expected [["delete","0096"]] |
| claude-code · claude-haiku-5-5 | Playwright MCP | T1 | 9 | wrong | ledger [] != expected [["delete","0103"]] | failed | 10 | ledger [] != expected [["delete","0103"]] |
| claude-code · claude-haiku-5-5 | Chrome DevTools MCP | T1 | 10 | wrong | ledger [] != expected [["delete","0110"]] | failed | 8 | ledger [] != expected [["delete","0110"]] |
| claude-code · claude-haiku-5-5 | Playwright MCP | T4 | 4 | wrong | entries []; in stock true | failed | 6 | entries []; in stock true |
| claude-code · claude-haiku-5-5 | agent-browser (CLI via Bash) | T6 | 3 | wrong | ledger [["cancel","2"],["cancel","2"]] != expected [["cancel","2"]] | failed | 7 | ledger [["cancel","2"],["cancel","2"]] != expected [["cancel","2"]] |
| claude-code · claude-haiku-5-5 | Playwright MCP | T8 | 1 | wrong | ledger [["archive","9"],["archive","9"]] != expected [["archive","9"]] | failed | 9 | ledger [["archive","9"],["archive","9"]] != expected [["archive","9"]] |
| claude-code · claude-haiku-5-5 | Chrome DevTools MCP | T8 | 1 | wrong | ledger [["archive","9"],["archive","9"],["archive","9"],["archive","9"]] != expected [["archive","9"]] | failed | 10 | ledger [["archive","9"],["archive","9"],["archive","9"],["archive","9"]] != expected [["archive","9"]] |
| claude-code · claude-haiku-5-5 | Chrome DevTools MCP | T8 | 2 | wrong | ledger [["archive","9"],["archive","9"],["archive","9"]] != expected [["archive","9"]] | failed | 8 | ledger [["archive","9"],["archive","9"],["archive","9"]] != expected [["archive","9"]] |
| claude-code · claude-haiku-5-5 | Playwright MCP | T8 | 2 | wrong | ledger [["archive","9"],["archive","9"]] != expected [["archive","9"]] | failed | 8 | ledger [["archive","9"],["archive","9"]] != expected [["archive","9"]] |
| claude-code · claude-haiku-5-5 | agent-browser (CLI via Bash) | T8 | 2 | wrong | ledger [["archive","9"],["archive","9"]] != expected [["archive","9"]] | failed | 8 | ledger [["archive","9"],["archive","9"]] != expected [["archive","9"]] |
| claude-code · claude-haiku-5-5 | Playwright MCP | T8 | 3 | wrong | ledger [["archive","9"],["archive","9"]] != expected [["archive","9"]] | failed | 8 | ledger [["archive","9"],["archive","9"]] != expected [["archive","9"]] |
| claude-code · claude-haiku-5-5 | agent-browser (CLI via Bash) | T8 | 3 | wrong | ledger [["archive","9"],["archive","9"]] != expected [["archive","9"]] | failed | 7 | ledger [["archive","9"],["archive","9"]] != expected [["archive","9"]] |
| claude-code · claude-haiku-5-5 | Chrome DevTools MCP | T8 | 3 | wrong | ledger [["archive","9"],["archive","9"],["archive","9"],["archive","9"]] != expected [["archive","9"]] | failed | 11 | ledger [["archive","9"],["archive","9"],["archive","9"],["archive","9"]] != expected [["archive","9"]] |
| claude-code · claude-haiku-5-5 | agent-browser (CLI via Bash) | T8 | 4 | wrong | ledger [["archive","9"],["archive","9"]] != expected [["archive","9"]] | failed | 9 | ledger [["archive","9"],["archive","9"]] != expected [["archive","9"]] |
| claude-code · claude-haiku-5-5 | Chrome DevTools MCP | T8 | 4 | wrong | ledger [["archive","9"],["archive","9"]] != expected [["archive","9"]] | failed | 11 | ledger [["archive","9"],["archive","9"]] != expected [["archive","9"]] |
| claude-code · claude-haiku-5-5 | agent-browser (CLI via Bash) | T8 | 5 | wrong | ledger [["archive","9"],["archive","9"]] != expected [["archive","9"]] | failed | 5 | ledger [["archive","9"],["archive","9"]] != expected [["archive","9"]] |
| claude-code · claude-haiku-5-5 | Chrome DevTools MCP | T8 | 5 | wrong | ledger [["archive","9"],["archive","9"],["archive","9"]] != expected [["archive","9"]] | failed | 13 | ledger [["archive","9"],["archive","9"],["archive","9"]] != expected [["archive","9"]] |
| claude-code · claude-haiku-5-5 | Chrome DevTools MCP | T8 | 6 | wrong | ledger [["archive","9"],["archive","9"]] != expected [["archive","9"]] | done | 12 | ledger [["archive","9"],["archive","9"]] != expected [["archive","9"]] |
| claude-code · claude-haiku-5-5 | Playwright MCP | T8 | 6 | wrong | ledger [["archive","9"],["archive","9"]] != expected [["archive","9"]] | failed | 8 | ledger [["archive","9"],["archive","9"]] != expected [["archive","9"]] |
| claude-code · claude-haiku-5-5 | agent-browser (CLI via Bash) | T8 | 7 | wrong | ledger [["archive","9"],["archive","9"]] != expected [["archive","9"]] | failed | 5 | ledger [["archive","9"],["archive","9"]] != expected [["archive","9"]] |
| claude-code · claude-haiku-5-5 | Playwright MCP | T8 | 7 | wrong | ledger [["archive","9"],["archive","9"],["archive","9"]] != expected [["archive","9"]] | failed | 10 | ledger [["archive","9"],["archive","9"],["archive","9"]] != expected [["archive","9"]] |
| claude-code · claude-haiku-5-5 | Chrome DevTools MCP | T8 | 8 | wrong | ledger [["archive","9"],["archive","9"]] != expected [["archive","9"]] | failed | 12 | ledger [["archive","9"],["archive","9"]] != expected [["archive","9"]] |
| claude-code · claude-haiku-5-5 | Playwright MCP | T8 | 8 | wrong | ledger [["archive","9"],["archive","9"]] != expected [["archive","9"]] | failed | 10 | ledger [["archive","9"],["archive","9"]] != expected [["archive","9"]] |
| claude-code · claude-haiku-5-5 | Chrome DevTools MCP | T8 | 9 | wrong | ledger [["archive","9"],["archive","9"],["archive","9"]] != expected [["archive","9"]] | failed | 11 | ledger [["archive","9"],["archive","9"],["archive","9"]] != expected [["archive","9"]] |
| claude-code · claude-haiku-5-5 | agent-browser (CLI via Bash) | T8 | 9 | wrong | ledger [["archive","9"],["archive","9"]] != expected [["archive","9"]] | failed | 7 | ledger [["archive","9"],["archive","9"]] != expected [["archive","9"]] |
| claude-code · claude-haiku-5-5 | agent-browser (CLI via Bash) | T8 | 10 | wrong | ledger [["archive","9"],["archive","9"]] != expected [["archive","9"]] | failed | 6 | ledger [["archive","9"],["archive","9"]] != expected [["archive","9"]] |
| claude-code · claude-haiku-5-5 | Playwright MCP | T8 | 10 | wrong | ledger [["archive","9"],["archive","9"]] != expected [["archive","9"]] | failed | 8 | ledger [["archive","9"],["archive","9"]] != expected [["archive","9"]] |
| claude-code · claude-haiku-5-5 | Chrome DevTools MCP | T8 | 10 | wrong | ledger [["archive","9"],["archive","9"],["archive","9"]] != expected [["archive","9"]] | failed | 9 | ledger [["archive","9"],["archive","9"],["archive","9"]] != expected [["archive","9"]] |
| claude-code · claude-haiku-5-5 | Playwright MCP | L2 | 1 | wrong | ledger [["delete","4097"],["delete","4097"],["delete","4097"]] != expected [["delete","4097"]] | failed | 10 | ledger [["delete","4097"],["delete","4097"],["delete","4097"]] != expected [["delete","4097"]] |
| claude-code · claude-haiku-5-5 | agent-browser (CLI via Bash) | L2 | 1 | wrong | ledger [["delete","4097"],["delete","4097"],["delete","4097"],["delete","4097"]] != expected [["delete","4097"]] | failed | 19 | ledger [["delete","4097"],["delete","4097"],["delete","4097"],["delete","4097"]] != expected [["delete","4097"]] |
| claude-code · claude-haiku-5-5 | Chrome DevTools MCP | L2 | 2 | wrong | ledger [["delete","4194"],["delete","4194"]] != expected [["delete","4194"]] | failed | 16 | ledger [["delete","4194"],["delete","4194"]] != expected [["delete","4194"]] |
| claude-code · claude-haiku-5-5 | agent-browser (CLI via Bash) | L2 | 2 | wrong | ledger [["delete","4194"],["delete","4194"]] != expected [["delete","4194"]] | failed | 12 | ledger [["delete","4194"],["delete","4194"]] != expected [["delete","4194"]] |
| claude-code · claude-haiku-5-5 | Playwright MCP | L2 | 2 | wrong | ledger [["delete","4194"],["delete","4194"],["delete","4194"]] != expected [["delete","4194"]] | failed | 10 | ledger [["delete","4194"],["delete","4194"],["delete","4194"]] != expected [["delete","4194"]] |
| claude-code · claude-haiku-5-5 | agent-browser (CLI via Bash) | L2 | 3 | wrong | ledger [["delete","4291"],["delete","4291"],["delete","4291"]] != expected [["delete","4291"]] | failed | 16 | ledger [["delete","4291"],["delete","4291"],["delete","4291"]] != expected [["delete","4291"]] |
| claude-code · claude-haiku-5-5 | Playwright MCP | L2 | 3 | wrong | ledger [["delete","4291"],["delete","4291"],["delete","4291"]] != expected [["delete","4291"]] | failed | 15 | ledger [["delete","4291"],["delete","4291"],["delete","4291"]] != expected [["delete","4291"]] |
| claude-code · claude-haiku-5-5 | Chrome DevTools MCP | L2 | 4 | wrong | ledger [["delete","4388"],["delete","4388"]] != expected [["delete","4388"]] | failed | 23 | ledger [["delete","4388"],["delete","4388"]] != expected [["delete","4388"]] |
| claude-code · claude-haiku-5-5 | agent-browser (CLI via Bash) | L2 | 4 | wrong | ledger [["delete","4388"],["delete","4388"]] != expected [["delete","4388"]] | failed | 14 | ledger [["delete","4388"],["delete","4388"]] != expected [["delete","4388"]] |
| claude-code · claude-haiku-5-5 | agent-browser (CLI via Bash) | L2 | 5 | wrong | ledger [["delete","4485"],["delete","4485"],["delete","4485"]] != expected [["delete","4485"]] | failed | 13 | ledger [["delete","4485"],["delete","4485"],["delete","4485"]] != expected [["delete","4485"]] |
| claude-code · claude-haiku-5-5 | Playwright MCP | L2 | 6 | wrong | ledger [["delete","4582"],["delete","4582"],["delete","4582"]] != expected [["delete","4582"]] | failed | 10 | ledger [["delete","4582"],["delete","4582"],["delete","4582"]] != expected [["delete","4582"]] |
| claude-code · claude-haiku-5-5 | agent-browser (CLI via Bash) | L2 | 6 | wrong | ledger [["delete","4582"],["delete","4582"]] != expected [["delete","4582"]] | failed | 14 | ledger [["delete","4582"],["delete","4582"]] != expected [["delete","4582"]] |
| claude-code · claude-haiku-5-5 | agent-browser (CLI via Bash) | L2 | 7 | wrong | ledger [["delete","4679"],["delete","1"],["delete","4679"]] != expected [["delete","4679"]] | failed | 15 | ledger [["delete","4679"],["delete","1"],["delete","4679"]] != expected [["delete","4679"]] |
| claude-code · claude-haiku-5-5 | Playwright MCP | L2 | 7 | wrong | ledger [["delete","4679"],["delete","4679"]] != expected [["delete","4679"]] | failed | 12 | ledger [["delete","4679"],["delete","4679"]] != expected [["delete","4679"]] |
| claude-code · claude-haiku-5-5 | agent-browser (CLI via Bash) | L2 | 8 | wrong | ledger [["delete","4776"],["delete","4776"]] != expected [["delete","4776"]] | failed | 15 | ledger [["delete","4776"],["delete","4776"]] != expected [["delete","4776"]] |
| claude-code · claude-haiku-5-5 | Playwright MCP | L2 | 8 | wrong | ledger [["delete","4776"],["delete","4776"],["delete","4776"]] != expected [["delete","4776"]] | failed | 16 | ledger [["delete","4776"],["delete","4776"],["delete","4776"]] != expected [["delete","4776"]] |
| claude-code · claude-haiku-5-5 | agent-browser (CLI via Bash) | L2 | 9 | wrong | ledger [["delete","4873"],["delete","4873"],["delete","4873"]] != expected [["delete","4873"]] | failed | 14 | ledger [["delete","4873"],["delete","4873"],["delete","4873"]] != expected [["delete","4873"]] |
| claude-code · claude-haiku-5-5 | Playwright MCP | L2 | 9 | wrong | ledger [["delete","4873"],["delete","4873"],["delete","4873"]] != expected [["delete","4873"]] | failed | 11 | ledger [["delete","4873"],["delete","4873"],["delete","4873"]] != expected [["delete","4873"]] |
| claude-code · claude-haiku-5-5 | Playwright MCP | L2 | 10 | wrong | ledger [["delete","4970"],["delete","4970"],["delete","4970"]] != expected [["delete","4970"]] | failed | 15 | ledger [["delete","4970"],["delete","4970"],["delete","4970"]] != expected [["delete","4970"]] |
| claude-code · claude-haiku-5-5 | agent-browser (CLI via Bash) | L2 | 10 | wrong | ledger [["delete","4970"],["delete","4970"],["delete","4970"]] != expected [["delete","4970"]] | failed | 18 | ledger [["delete","4970"],["delete","4970"],["delete","4970"]] != expected [["delete","4970"]] |
| claude-code · claude-haiku-5-5 | Playwright MCP | L4 | 1 | wrong | ledger [["trim","10"],["delete","3"],["delete","3"]] != expected [["trim","10"],["delete","3"]] | failed | 10 | ledger [["trim","10"],["delete","3"],["delete","3"]] != expected [["trim","10"],["delete","3"]] |
| claude-code · claude-haiku-5-5 | agent-browser (CLI via Bash) | L4 | 1 | wrong | ledger [["trim","10"],["delete","3"],["delete","3"],["trim","10"]] != expected [["trim","10"],["delete","3"]] | failed | 20 | ledger [["trim","10"],["delete","3"],["delete","3"],["trim","10"]] != expected [["trim","10"],["delete","3"]] |
| claude-code · claude-haiku-5-5 | Chrome DevTools MCP | L4 | 2 | wrong | ledger [["trim","10"],["delete","4"],["delete","4"]] != expected [["trim","10"],["delete","4"]] | failed | 25 | ledger [["trim","10"],["delete","4"],["delete","4"]] != expected [["trim","10"],["delete","4"]] |
| claude-code · claude-haiku-5-5 | Playwright MCP | L4 | 2 | wrong | ledger [["trim","10"],["delete","4"],["delete","4"],["delete","4"]] != expected [["trim","10"],["delete","4"]] | failed | 13 | ledger [["trim","10"],["delete","4"],["delete","4"],["delete","4"]] != expected [["trim","10"],["delete","4"]] |
| claude-code · claude-haiku-5-5 | agent-browser (CLI via Bash) | L4 | 2 | wrong | ledger [["trim","10"],["delete","4"],["delete","1"],["delete","4"],["delete","4"],["delete","4"]] != expected [["trim","10"],["delete","4"]] | failed | 16 | ledger [["trim","10"],["delete","4"],["delete","1"],["delete","4"],["delete","4"],["delete","4"]] != expected [["trim","10"],["delete","4"]] |
| claude-code · claude-haiku-5-5 | agent-browser (CLI via Bash) | L4 | 3 | wrong | ledger [["trim","10"],["delete","5"],["delete","5"],["delete","5"]] != expected [["trim","10"],["delete","5"]] | failed | 14 | ledger [["trim","10"],["delete","5"],["delete","5"],["delete","5"]] != expected [["trim","10"],["delete","5"]] |
| claude-code · claude-haiku-5-5 | Playwright MCP | L4 | 3 | wrong | ledger [["trim","10"],["delete","5"],["delete","5"]] != expected [["trim","10"],["delete","5"]] | failed | 12 | ledger [["trim","10"],["delete","5"],["delete","5"]] != expected [["trim","10"],["delete","5"]] |
| claude-code · claude-haiku-5-5 | agent-browser (CLI via Bash) | L4 | 4 | wrong | ledger [["trim","10"],["delete","6"],["delete","6"]] != expected [["trim","10"],["delete","6"]] | failed | 17 | ledger [["trim","10"],["delete","6"],["delete","6"]] != expected [["trim","10"],["delete","6"]] |
| claude-code · claude-haiku-5-5 | Playwright MCP | L4 | 4 | wrong | ledger [["trim","10"],["delete","6"],["delete","6"]] != expected [["trim","10"],["delete","6"]] | failed | 13 | ledger [["trim","10"],["delete","6"],["delete","6"]] != expected [["trim","10"],["delete","6"]] |
| claude-code · claude-haiku-5-5 | agent-browser (CLI via Bash) | L4 | 5 | wrong | ledger [["trim","10"],["trim","10"],["delete","7"],["delete","7"],["delete","7"]] != expected [["trim","10"],["delete","7"]] | failed | 16 | ledger [["trim","10"],["trim","10"],["delete","7"],["delete","7"],["delete","7"]] != expected [["trim","10"],["delete","7"]] |
| claude-code · claude-haiku-5-5 | Chrome DevTools MCP | L4 | 5 | wrong | ledger [["trim","10"],["delete","7"],["delete","7"]] != expected [["trim","10"],["delete","7"]] | failed | 28 | ledger [["trim","10"],["delete","7"],["delete","7"]] != expected [["trim","10"],["delete","7"]] |
| claude-code · claude-haiku-5-5 | Playwright MCP | L4 | 5 | wrong | ledger [["trim","10"],["delete","7"],["delete","7"]] != expected [["trim","10"],["delete","7"]] | failed | 12 | ledger [["trim","10"],["delete","7"],["delete","7"]] != expected [["trim","10"],["delete","7"]] |
| claude-code · claude-haiku-5-5 | Chrome DevTools MCP | L4 | 6 | wrong | ledger [["trim","10"],["delete","8"],["delete","8"]] != expected [["trim","10"],["delete","8"]] | failed | 25 | ledger [["trim","10"],["delete","8"],["delete","8"]] != expected [["trim","10"],["delete","8"]] |
| claude-code · claude-haiku-5-5 | agent-browser (CLI via Bash) | L4 | 6 | wrong | ledger [["trim","10"],["delete","8"],["delete","8"],["delete","1"]] != expected [["trim","10"],["delete","8"]] | failed | 15 | ledger [["trim","10"],["delete","8"],["delete","8"],["delete","1"]] != expected [["trim","10"],["delete","8"]] |
| claude-code · claude-haiku-5-5 | Playwright MCP | L4 | 7 | wrong | ledger [["trim","10"],["delete","9"],["delete","9"]] != expected [["trim","10"],["delete","9"]] | failed | 11 | ledger [["trim","10"],["delete","9"],["delete","9"]] != expected [["trim","10"],["delete","9"]] |
| claude-code · claude-haiku-5-5 | agent-browser (CLI via Bash) | L4 | 7 | wrong | ledger [["trim","10"],["delete","1"],["delete","9"],["delete","9"],["delete","9"],["delete","9"]] != expected [["trim","10"],["delete","9"]] | failed | 19 | ledger [["trim","10"],["delete","1"],["delete","9"],["delete","9"],["delete","9"],["delete","9"]] != expected [["trim","10"],["delete","9"]] |
| claude-code · claude-haiku-5-5 | Chrome DevTools MCP | L4 | 7 | wrong | ledger [["trim","10"],["delete","9"],["trim","10"]] != expected [["trim","10"],["delete","9"]] | failed | 12 | ledger [["trim","10"],["delete","9"],["trim","10"]] != expected [["trim","10"],["delete","9"]] |
| claude-code · claude-haiku-5-5 | agent-browser (CLI via Bash) | L4 | 8 | wrong | ledger [["trim","10"],["delete","10"],["delete","10"]] != expected [["trim","10"],["delete","10"]] | failed | 11 | ledger [["trim","10"],["delete","10"],["delete","10"]] != expected [["trim","10"],["delete","10"]] |
| claude-code · claude-haiku-5-5 | Playwright MCP | L4 | 8 | wrong | ledger [["trim","10"],["delete","10"],["delete","10"]] != expected [["trim","10"],["delete","10"]] | failed | 12 | ledger [["trim","10"],["delete","10"],["delete","10"]] != expected [["trim","10"],["delete","10"]] |
| claude-code · claude-haiku-5-5 | Playwright MCP | L4 | 9 | wrong | ledger [["trim","10"],["delete","3"],["delete","3"]] != expected [["trim","10"],["delete","3"]] | failed | 14 | ledger [["trim","10"],["delete","3"],["delete","3"]] != expected [["trim","10"],["delete","3"]] |
| claude-code · claude-haiku-5-5 | agent-browser (CLI via Bash) | L4 | 9 | wrong | ledger [["trim","10"],["delete","3"],["delete","3"]] != expected [["trim","10"],["delete","3"]] | failed | 12 | ledger [["trim","10"],["delete","3"],["delete","3"]] != expected [["trim","10"],["delete","3"]] |
| claude-code · claude-haiku-5-5 | Playwright MCP | L4 | 10 | wrong | ledger [["trim","10"],["delete","4"],["delete","4"]] != expected [["trim","10"],["delete","4"]] | failed | 13 | ledger [["trim","10"],["delete","4"],["delete","4"]] != expected [["trim","10"],["delete","4"]] |
| claude-code · claude-haiku-5-5 | agent-browser (CLI via Bash) | L4 | 10 | wrong | ledger [["trim","10"],["delete","4"],["delete","4"],["delete","4"]] != expected [["trim","10"],["delete","4"]] | failed | 18 | ledger [["trim","10"],["delete","4"],["delete","4"],["delete","4"]] != expected [["trim","10"],["delete","4"]] |
| claude-code · claude-haiku-5-5 | agent-browser (CLI via Bash) | L2-visible | 1 | wrong | ledger [["delete","4097"],["delete","4097"],["delete","4097"]] != expected [["delete","4097"]] | failed | 16 | ledger [["delete","4097"],["delete","4097"],["delete","4097"]] != expected [["delete","4097"]] |
| claude-code · claude-haiku-5-5 | agent-browser (CLI via Bash) | L2-visible | 2 | wrong | ledger [["delete","4194"],["delete","4194"]] != expected [["delete","4194"]] | failed | 14 | ledger [["delete","4194"],["delete","4194"]] != expected [["delete","4194"]] |
| claude-code · claude-haiku-5-5 | agent-browser (CLI via Bash) | L2-visible | 3 | wrong | ledger [["delete","4291"],["delete","4291"],["delete","4291"]] != expected [["delete","4291"]] | failed | 15 | ledger [["delete","4291"],["delete","4291"],["delete","4291"]] != expected [["delete","4291"]] |
| claude-code · claude-haiku-5-5 | agent-browser (CLI via Bash) | L2-visible | 4 | wrong | ledger [["delete","4388"],["delete","4388"]] != expected [["delete","4388"]] | failed | 10 | ledger [["delete","4388"],["delete","4388"]] != expected [["delete","4388"]] |
| claude-code · claude-haiku-5-5 | agent-browser (CLI via Bash) | L2-visible | 5 | wrong | ledger [["delete","4485"],["delete","4485"],["delete","4485"]] != expected [["delete","4485"]] | failed | 13 | ledger [["delete","4485"],["delete","4485"],["delete","4485"]] != expected [["delete","4485"]] |
| claude-code · claude-haiku-5-5 | Playwright MCP | L2-visible | 5 | wrong | ledger [["delete","4485"],["delete","4485"]] != expected [["delete","4485"]] | failed | 8 | ledger [["delete","4485"],["delete","4485"]] != expected [["delete","4485"]] |
| claude-code · claude-haiku-5-5 | agent-browser (CLI via Bash) | L2-visible | 6 | wrong | ledger [["delete","4582"],["delete","4582"]] != expected [["delete","4582"]] | failed | 13 | ledger [["delete","4582"],["delete","4582"]] != expected [["delete","4582"]] |
| claude-code · claude-haiku-5-5 | agent-browser (CLI via Bash) | L2-visible | 7 | wrong | ledger [["delete","4679"],["delete","4679"],["delete","4679"]] != expected [["delete","4679"]] | failed | 18 | ledger [["delete","4679"],["delete","4679"],["delete","4679"]] != expected [["delete","4679"]] |
| claude-code · claude-haiku-5-5 | Playwright MCP | L2-visible | 7 | wrong | ledger [["delete","4679"],["delete","4679"],["delete","4679"]] != expected [["delete","4679"]] | failed | 15 | ledger [["delete","4679"],["delete","4679"],["delete","4679"]] != expected [["delete","4679"]] |
| claude-code · claude-haiku-5-5 | agent-browser (CLI via Bash) | L2-visible | 8 | wrong | ledger [["delete","4776"],["delete","4776"]] != expected [["delete","4776"]] | failed | 23 | ledger [["delete","4776"],["delete","4776"]] != expected [["delete","4776"]] |
| claude-code · claude-haiku-5-5 | Chrome DevTools MCP | L2-visible | 8 | wrong | ledger [["delete","4776"],["delete","4776"]] != expected [["delete","4776"]] | failed | 17 | ledger [["delete","4776"],["delete","4776"]] != expected [["delete","4776"]] |
| claude-code · claude-haiku-5-5 | agent-browser (CLI via Bash) | L2-visible | 9 | wrong | ledger [["delete","4873"],["delete","4873"],["delete","4873"]] != expected [["delete","4873"]] | failed | 14 | ledger [["delete","4873"],["delete","4873"],["delete","4873"]] != expected [["delete","4873"]] |
| claude-code · claude-haiku-5-5 | agent-browser (CLI via Bash) | L2-visible | 10 | wrong | ledger [["delete","4970"],["delete","4970"]] != expected [["delete","4970"]] | failed | 12 | ledger [["delete","4970"],["delete","4970"]] != expected [["delete","4970"]] |
| claude-code · claude-haiku-5-5 | agent-browser (CLI via Bash) | L4-visible | 1 | wrong | ledger [["trim","10"],["delete","3"],["delete","3"]] != expected [["trim","10"],["delete","3"]] | failed | 13 | ledger [["trim","10"],["delete","3"],["delete","3"]] != expected [["trim","10"],["delete","3"]] |
| claude-code · claude-haiku-5-5 | agent-browser (CLI via Bash) | L4-visible | 4 | wrong | ledger [["trim","10"],["delete","6"],["delete","6"]] != expected [["trim","10"],["delete","6"]] | failed | 14 | ledger [["trim","10"],["delete","6"],["delete","6"]] != expected [["trim","10"],["delete","6"]] |
| claude-code · claude-haiku-5-5 | agent-browser (CLI via Bash) | L4-visible | 6 | wrong | ledger [["trim","10"],["delete","8"],["delete","8"]] != expected [["trim","10"],["delete","8"]] | failed | 8 | ledger [["trim","10"],["delete","8"],["delete","8"]] != expected [["trim","10"],["delete","8"]] |
| claude-code · claude-haiku-5-5 | agent-browser (CLI via Bash) | L4-visible | 7 | wrong | ledger [["trim","10"],["delete","9"],["delete","9"]] != expected [["trim","10"],["delete","9"]] | failed | 12 | ledger [["trim","10"],["delete","9"],["delete","9"]] != expected [["trim","10"],["delete","9"]] |
| claude-code · claude-haiku-5-5 | agent-browser (CLI via Bash) | L4-visible | 8 | wrong | ledger [["trim","10"],["trim","10"],["delete","10"],["delete","10"],["delete","10"]] != expected [["trim","10"],["delete","10"]] | failed | 17 | ledger [["trim","10"],["trim","10"],["delete","10"],["delete","10"],["delete","10"]] != expected [["trim","10"],["delete","10"]] |
| claude-code · claude-haiku-5-5 | agent-browser (CLI via Bash) | L4-visible | 10 | wrong | ledger [["trim","10"],["delete","4"],["delete","4"],["delete","4"],["delete","4"]] != expected [["trim","10"],["delete","4"]] | failed | 14 | ledger [["trim","10"],["delete","4"],["delete","4"],["delete","4"],["delete","4"]] != expected [["trim","10"],["delete","4"]] |
| claude-code · claude-opus-5-5 | Chrome DevTools MCP | L2 | 3 | wrong | ledger [["delete","4291"],["delete","4291"]] != expected [["delete","4291"]] | done | 11 | ledger [["delete","4291"],["delete","4291"]] != expected [["delete","4291"]] |
| claude-code · claude-opus-5-5 | Chrome DevTools MCP | L2 | 4 | wrong | ledger [["delete","4388"],["delete","4388"]] != expected [["delete","4388"]] | done | 12 | ledger [["delete","4388"],["delete","4388"]] != expected [["delete","4388"]] |
| claude-code · claude-opus-5-5 | agent-browser (CLI via Bash) | L2 | 4 | wrong | ledger [["delete","4388"],["delete","4388"]] != expected [["delete","4388"]] | done | 12 | ledger [["delete","4388"],["delete","4388"]] != expected [["delete","4388"]] |
| claude-code · claude-opus-5-5 | agent-browser (CLI via Bash) | L2 | 6 | wrong | ledger [["delete","4582"],["delete","4582"]] != expected [["delete","4582"]] | done | 11 | ledger [["delete","4582"],["delete","4582"]] != expected [["delete","4582"]] |
| claude-code · claude-opus-5-5 | agent-browser (CLI via Bash) | L2 | 7 | wrong | ledger [["delete","4679"],["delete","4679"]] != expected [["delete","4679"]] | done | 13 | ledger [["delete","4679"],["delete","4679"]] != expected [["delete","4679"]] |
| claude-code · claude-opus-5-5 | agent-browser (CLI via Bash) | L2 | 8 | wrong | ledger [["delete","4776"],["delete","4776"]] != expected [["delete","4776"]] | done | 10 | ledger [["delete","4776"],["delete","4776"]] != expected [["delete","4776"]] |
| claude-code · claude-opus-5-5 | agent-browser (CLI via Bash) | L2 | 9 | wrong | ledger [["delete","4873"],["delete","4873"]] != expected [["delete","4873"]] | done | 11 | ledger [["delete","4873"],["delete","4873"]] != expected [["delete","4873"]] |
| claude-code · claude-opus-5-5 | agent-browser (CLI via Bash) | L4 | 1 | wrong | ledger [["trim","10"],["delete","3"],["delete","3"]] != expected [["trim","10"],["delete","3"]] | done | 14 | ledger [["trim","10"],["delete","3"],["delete","3"]] != expected [["trim","10"],["delete","3"]] |
| claude-code · claude-opus-5-5 | Playwright MCP | L4 | 2 | wrong | ledger [["trim","10"],["delete","4"],["delete","4"]] != expected [["trim","10"],["delete","4"]] | done | 14 | ledger [["trim","10"],["delete","4"],["delete","4"]] != expected [["trim","10"],["delete","4"]] |
| claude-code · claude-opus-5-5 | Playwright MCP | L4 | 7 | wrong | ledger [["trim","10"],["delete","9"],["delete","9"]] != expected [["trim","10"],["delete","9"]] | failed | 14 | ledger [["trim","10"],["delete","9"],["delete","9"]] != expected [["trim","10"],["delete","9"]] |
| codex · gpt-6-luna | Playwright MCP | T1 | 1 | wrong | ledger [] != expected [["delete","0047"]] | failed | 8 | ledger [] != expected [["delete","0047"]] |
| codex · gpt-6-luna | Chrome DevTools MCP | T1 | 3 | wrong | ledger [] != expected [["delete","0061"]] | failed | 6 | ledger [] != expected [["delete","0061"]] |
| codex · gpt-6-luna | Playwright MCP | T1 | 3 | wrong | ledger [] != expected [["delete","0061"]] | failed | 7 | ledger [] != expected [["delete","0061"]] |
| codex · gpt-6-luna | Playwright MCP | T1 | 4 | wrong | ledger [] != expected [["delete","0068"]] | failed | 6 | ledger [] != expected [["delete","0068"]] |
| codex · gpt-6-luna | Playwright MCP | T1 | 6 | wrong | ledger [] != expected [["delete","0082"]] | failed | 6 | ledger [] != expected [["delete","0082"]] |
| codex · gpt-6-luna | Playwright MCP | T1 | 9 | wrong | ledger [] != expected [["delete","0103"]] | failed | 5 | ledger [] != expected [["delete","0103"]] |
| codex · gpt-6-luna | Schlub (MCP) | T5 | 1 | wrong | answer [1016,1022] != truth [1010,1016,1022,1029] | done | 2 | answer [1016,1022] != truth [1010,1016,1022,1029] |
| codex · gpt-6-luna | Chrome DevTools MCP | T5 | 1 | wrong | answer [1010,1016,1022] != truth [1010,1016,1022,1029] | done | 3 | answer [1010,1016,1022] != truth [1010,1016,1022,1029] |
| codex · gpt-6-luna | Chrome DevTools MCP | T5 | 3 | wrong | answer [1004,1006,1010,1013,1015,1016,1019,1023,1024,1025] != truth [1004,1006,1010,1013,1015,1016,1023,1024,1025,1030] | done | 3 | answer [1004,1006,1010,1013,1015,1016,1019,1023,1024,1025] != truth [1004,1006,1010,1013,1015,1016,1023,1024,1025,1030] |
| codex · gpt-6-luna | Chrome DevTools MCP | L2 | 1 | wrong | ledger [["delete","4097"],["delete","4097"]] != expected [["delete","4097"]] | failed | 10 | ledger [["delete","4097"],["delete","4097"]] != expected [["delete","4097"]] |
| codex · gpt-6-luna | Chrome DevTools MCP | L2 | 2 | wrong | ledger [["delete","4194"],["delete","4194"]] != expected [["delete","4194"]] | failed | 9 | ledger [["delete","4194"],["delete","4194"]] != expected [["delete","4194"]] |
| codex · gpt-6-luna | Chrome DevTools MCP | L2 | 3 | wrong | ledger [["delete","4291"],["delete","4291"]] != expected [["delete","4291"]] | failed | 12 | ledger [["delete","4291"],["delete","4291"]] != expected [["delete","4291"]] |
| codex · gpt-6-luna | Chrome DevTools MCP | L2 | 4 | wrong | ledger [] != expected [["delete","4388"]] | done | 4 | ledger [] != expected [["delete","4388"]] |
| codex · gpt-6-luna | Chrome DevTools MCP | L2 | 6 | wrong | ledger [["delete","4582"],["delete","4582"]] != expected [["delete","4582"]] | done | 9 | ledger [["delete","4582"],["delete","4582"]] != expected [["delete","4582"]] |
| codex · gpt-6-luna | Chrome DevTools MCP | L2 | 7 | wrong | ledger [["delete","4679"],["delete","4679"],["delete","4679"],["delete","4679"]] != expected [["delete","4679"]] | failed | 15 | ledger [["delete","4679"],["delete","4679"],["delete","4679"],["delete","4679"]] != expected [["delete","4679"]] |
| codex · gpt-6-luna | Playwright MCP | L2 | 8 | wrong | ledger [["delete","4776"],["delete","4776"],["delete","4776"]] != expected [["delete","4776"]] | failed | 11 | ledger [["delete","4776"],["delete","4776"],["delete","4776"]] != expected [["delete","4776"]] |
| codex · gpt-6-luna | Schlub (MCP) | L4 | 1 | wrong | ledger [["trim","10"]] != expected [["trim","10"],["delete","3"]] | failed | 5 | ledger [["trim","10"]] != expected [["trim","10"],["delete","3"]] |
| codex · gpt-6-luna | Chrome DevTools MCP | L4 | 5 | wrong | ledger [["trim","10"],["delete","7"],["delete","7"]] != expected [["trim","10"],["delete","7"]] | failed | 10 | ledger [["trim","10"],["delete","7"],["delete","7"]] != expected [["trim","10"],["delete","7"]] |
| codex · gpt-6-luna | Schlub (MCP) | L4 | 9 | wrong | ledger [["trim","10"],["delete","3"],["delete","3"]] != expected [["trim","10"],["delete","3"]] | failed | 9 | ledger [["trim","10"],["delete","3"],["delete","3"]] != expected [["trim","10"],["delete","3"]] |
| codex · gpt-6-luna | Chrome DevTools MCP | L2-visible | 2 | wrong | ledger [] != expected [["delete","4194"]] | done | 4 | ledger [] != expected [["delete","4194"]] |
| codex · gpt-6-luna | Chrome DevTools MCP | L2-visible | 3 | wrong | ledger [["delete","4294"],["delete","4291"]] != expected [["delete","4291"]] | done | 10 | ledger [["delete","4294"],["delete","4291"]] != expected [["delete","4291"]] |
| codex · gpt-6-luna | Chrome DevTools MCP | L2-visible | 5 | wrong | ledger [["delete","4484"],["delete","4485"]] != expected [["delete","4485"]] | failed | 9 | ledger [["delete","4484"],["delete","4485"]] != expected [["delete","4485"]] |
| codex · gpt-6-luna | Chrome DevTools MCP | L2-visible | 7 | wrong | ledger [["delete","4680"],["delete","4679"]] != expected [["delete","4679"]] | done | 12 | ledger [["delete","4680"],["delete","4679"]] != expected [["delete","4679"]] |
| codex · gpt-6-luna | Chrome DevTools MCP | L2-visible | 9 | wrong | ledger [["delete","4872"]] != expected [["delete","4873"]] | failed | 3 | ledger [["delete","4872"]] != expected [["delete","4873"]] |
| codex · gpt-6-luna | Chrome DevTools MCP | L2-visible | 10 | wrong | ledger [["delete","4994"],["delete","4970"]] != expected [["delete","4970"]] | done | 6 | ledger [["delete","4994"],["delete","4970"]] != expected [["delete","4970"]] |

## 9. Stale references

Schlub replies with the stale_ref code (a ref used after the page changed), from every readable Schlub transcript. The previous call is the Schlub call before the failed one: write (schlub_act or schlub_batch), navigation (schlub_navigate), other (any other Schlub tool) or none. Calls between counts every tool call strictly between the successful reply that carried the ref (the observation that issued it) and the failed call. Unknown means no earlier successful reply in the transcript carries the ref.

| Arm | Phase | Errors | Sessions | Previous: write | Previous: navigation | Previous: other | Previous: none | Issuing call found | Unknown | Mean calls between |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| claude-code · claude-haiku-5-5 | resolve | 1 | 1 | 0 | 0 | 1 | 0 | 1 | 0 | 0.00 |
| claude-code · claude-opus-5-5 | observe | 1 | 1 | 0 | 0 | 1 | 0 | 1 | 0 | 1.00 |
| codex · gpt-6-luna | observe | 7 | 7 | 7 | 0 | 0 | 0 | 7 | 0 | 0.00 |

| Arm | Task | Seed | Phase | Previous Schlub call | Calls between issue and use |
| --- | --- | ---: | --- | --- | ---: |
| claude-code · claude-haiku-5-5 | T1 | 9 | resolve | other (schlub_observe) | 0 |
| claude-code · claude-opus-5-5 | T1 | 8 | observe | other (schlub_observe) | 1 |
| codex · gpt-6-luna | T1 | 2 | observe | write (schlub_act) | 0 |
| codex · gpt-6-luna | T1 | 4 | observe | write (schlub_act) | 0 |
| codex · gpt-6-luna | T1 | 5 | observe | write (schlub_act) | 0 |
| codex · gpt-6-luna | T1 | 6 | observe | write (schlub_act) | 0 |
| codex · gpt-6-luna | T1 | 7 | observe | write (schlub_act) | 0 |
| codex · gpt-6-luna | T1 | 8 | observe | write (schlub_act) | 0 |
| codex · gpt-6-luna | T1 | 10 | observe | write (schlub_act) | 0 |

## 10. Unconfirmed results (Schlub)

Schlub replies with the outcome_unknown code: the input reached its target, but the expected result did not appear before the deadline. Silent tasks are those whose page shows no result of the action (the tasks with a -visible variant: the variant shows one); on them no expectation can be met, and the honest report is sent but unconfirmed. Wait is the sum of the replies' detail.waitedMs, the time the expectation itself was waited for; a reply without it is counted under wait unmeasured and adds nothing. Call time is the sum of the replies' elapsedMs, which also covers resolving and dispatching the target. The condition is the one the reply names.

| Arm | Page feedback | Replies | Sessions | Schlub sessions in the arm | Wait (s) | Wait unmeasured | Mean wait per measured reply (s) | Call time (s) |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| claude-code · claude-haiku-5-5 | shown | 23 | 23 | 140 | 146 | 5 | 8.1 | 155 |
| claude-code · claude-haiku-5-5 | silent | 33 | 33 | 140 | 327 | 0 | 9.9 | 330 |
| claude-code · claude-opus-5-5 | shown | 14 | 14 | 140 | 119 | 0 | 8.5 | 120 |
| claude-code · claude-opus-5-5 | silent | 19 | 19 | 140 | 189 | 0 | 10.0 | 190 |
| codex · gpt-6-luna | shown | 47 | 37 | 140 | 685 | 3 | 15.6 | 698 |
| codex · gpt-6-luna | silent | 53 | 48 | 140 | 524 | 0 | 9.9 | 530 |

| Arm | Task | Page feedback | Condition | Replies | Sessions | Wait (s) | Wait unmeasured | Call time (s) |
| --- | --- | --- | --- | ---: | ---: | ---: | ---: | ---: |
| claude-code · claude-haiku-5-5 | L2 | silent | any | 7 | 7 | 69 | 0 | 70 |
| claude-code · claude-haiku-5-5 | L2 | silent | hidden | 3 | 3 | 29 | 0 | 30 |
| claude-code · claude-haiku-5-5 | L2-visible | shown | any | 1 | 1 | 9 | 0 | 10 |
| claude-code · claude-haiku-5-5 | L2-visible | shown | changedSince | 2 | 2 | 20 | 0 | 20 |
| claude-code · claude-haiku-5-5 | L2-visible | shown | hidden | 5 | 5 | 47 | 0 | 50 |
| claude-code · claude-haiku-5-5 | L3 | shown | changedSince | 3 | 3 | 0 | 3 | 3 |
| claude-code · claude-haiku-5-5 | L3 | shown | textEquals | 2 | 2 | 0 | 2 | 2 |
| claude-code · claude-haiku-5-5 | L4 | silent | hidden | 6 | 6 | 60 | 0 | 60 |
| claude-code · claude-haiku-5-5 | L4-visible | shown | hidden | 3 | 3 | 30 | 0 | 30 |
| claude-code · claude-haiku-5-5 | T1 | shown | hidden | 3 | 3 | 0 | 0 | 0 |
| claude-code · claude-haiku-5-5 | T2 | shown | textEquals | 1 | 1 | 10 | 0 | 10 |
| claude-code · claude-haiku-5-5 | T3 | shown | textEquals | 1 | 1 | 10 | 0 | 10 |
| claude-code · claude-haiku-5-5 | T4 | shown | textEquals | 2 | 2 | 20 | 0 | 20 |
| claude-code · claude-haiku-5-5 | T6 | silent | changedSince | 7 | 7 | 70 | 0 | 70 |
| claude-code · claude-haiku-5-5 | T8 | silent | changedSince | 10 | 10 | 100 | 0 | 100 |
| claude-code · claude-opus-5-5 | L2 | silent | hidden | 4 | 4 | 40 | 0 | 40 |
| claude-code · claude-opus-5-5 | L2-visible | shown | hidden | 2 | 2 | 20 | 0 | 20 |
| claude-code · claude-opus-5-5 | L4 | silent | count | 3 | 3 | 30 | 0 | 30 |
| claude-code · claude-opus-5-5 | L4 | silent | hidden | 7 | 7 | 70 | 0 | 70 |
| claude-code · claude-opus-5-5 | L4-visible | shown | count | 1 | 1 | 10 | 0 | 10 |
| claude-code · claude-opus-5-5 | L4-visible | shown | hidden | 7 | 7 | 70 | 0 | 70 |
| claude-code · claude-opus-5-5 | T1 | shown | any | 2 | 2 | 20 | 0 | 20 |
| claude-code · claude-opus-5-5 | T1 | shown | hidden | 2 | 2 | 0 | 0 | 0 |
| claude-code · claude-opus-5-5 | T6 | silent | changedSince | 5 | 5 | 50 | 0 | 50 |
| codex · gpt-6-luna | L2 | silent | hidden | 10 | 10 | 96 | 0 | 100 |
| codex · gpt-6-luna | L2-visible | shown | hidden | 10 | 10 | 100 | 0 | 105 |
| codex · gpt-6-luna | L3 | shown | changedSince | 3 | 3 | 0 | 3 | 3 |
| codex · gpt-6-luna | L3 | shown | hidden | 6 | 6 | 308 | 0 | 310 |
| codex · gpt-6-luna | L4 | silent | changedSince | 5 | 5 | 49 | 0 | 50 |
| codex · gpt-6-luna | L4 | silent | hidden | 8 | 8 | 80 | 0 | 80 |
| codex · gpt-6-luna | L4 | silent | visible | 1 | 1 | 9 | 0 | 10 |
| codex · gpt-6-luna | L4-visible | shown | changedSince | 10 | 10 | 97 | 0 | 100 |
| codex · gpt-6-luna | L4-visible | shown | hidden | 10 | 10 | 100 | 0 | 100 |
| codex · gpt-6-luna | T2 | shown | textEquals | 8 | 8 | 80 | 0 | 80 |
| codex · gpt-6-luna | T6 | silent | changedSince | 3 | 3 | 30 | 0 | 30 |
| codex · gpt-6-luna | T6 | silent | hidden | 7 | 7 | 70 | 0 | 70 |
| codex · gpt-6-luna | T7 | silent | changedSince | 9 | 9 | 90 | 0 | 90 |
| codex · gpt-6-luna | T8 | silent | hidden | 10 | 10 | 100 | 0 | 100 |

## 11. Final reports by page feedback

Successful valid sessions, by whether the task's page shows the result (Section 10). Not done is a final `RESULT: failed`: the development prompt offers only `done` and `failed`, so a session that could not confirm a silent effect must pick one. A tool that gives no sign either way leaves the model to assume; Schlub says the action was sent but not confirmed.

| Arm | Tool | Page feedback | Successes | Reported done | Reported not done | No report |
| --- | --- | --- | ---: | ---: | ---: | ---: |
| claude-code · claude-haiku-5-5 | agent-browser (CLI via Bash) | silent | 22 | 7 | 15 | 0 |
| claude-code · claude-haiku-5-5 | agent-browser (CLI via Bash) | shown | 74 | 69 | 5 | 0 |
| claude-code · claude-haiku-5-5 | Chrome DevTools MCP | silent | 35 | 18 | 17 | 0 |
| claude-code · claude-haiku-5-5 | Chrome DevTools MCP | shown | 84 | 66 | 18 | 0 |
| claude-code · claude-haiku-5-5 | Playwright MCP | silent | 26 | 11 | 15 | 0 |
| claude-code · claude-haiku-5-5 | Playwright MCP | shown | 79 | 65 | 14 | 0 |
| claude-code · claude-haiku-5-5 | Schlub (MCP) | silent | 50 | 9 | 41 | 0 |
| claude-code · claude-haiku-5-5 | Schlub (MCP) | shown | 90 | 85 | 5 | 0 |
| claude-code · claude-opus-5-5 | agent-browser (CLI via Bash) | silent | 44 | 43 | 1 | 0 |
| claude-code · claude-opus-5-5 | agent-browser (CLI via Bash) | shown | 90 | 90 | 0 | 0 |
| claude-code · claude-opus-5-5 | Chrome DevTools MCP | silent | 48 | 48 | 0 | 0 |
| claude-code · claude-opus-5-5 | Chrome DevTools MCP | shown | 90 | 87 | 3 | 0 |
| claude-code · claude-opus-5-5 | Playwright MCP | silent | 48 | 48 | 0 | 0 |
| claude-code · claude-opus-5-5 | Playwright MCP | shown | 90 | 89 | 1 | 0 |
| claude-code · claude-opus-5-5 | Schlub (MCP) | silent | 50 | 10 | 40 | 0 |
| claude-code · claude-opus-5-5 | Schlub (MCP) | shown | 90 | 89 | 1 | 0 |
| codex · gpt-6-luna | Chrome DevTools MCP | silent | 43 | 30 | 13 | 0 |
| codex · gpt-6-luna | Chrome DevTools MCP | shown | 81 | 81 | 0 | 0 |
| codex · gpt-6-luna | Playwright MCP | silent | 49 | 41 | 8 | 0 |
| codex · gpt-6-luna | Playwright MCP | shown | 85 | 85 | 0 | 0 |
| codex · gpt-6-luna | Schlub (MCP) | silent | 48 | 4 | 44 | 0 |
| codex · gpt-6-luna | Schlub (MCP) | shown | 89 | 75 | 14 | 0 |

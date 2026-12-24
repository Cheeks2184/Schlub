Model claude-haiku-5-5; 2.1.353 (Claude Code); Google Chrome 159.0.8154.112. Pilot: not powered (see bench/README.md#agent-layer).

### Headline: the original 8 tasks

| Tool | Success | False success | Model requests (mean) | Tool calls (mean) | Input tokens (mean) | Output tokens (mean) | Cache-read share | Wall p50 / p95 (s) | Cost (USD, total) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Schlub (MCP) | 24/24 | 0 | 5.4 | 6.3 | 53,168 | 964 | 91% | 8.6 / 18.6 | 0.046 |
| Playwright MCP | 21/24 | 0 | 5.0 | 6.8 | 52,639 | 854 | 91% | 8.3 / 20.1 | 0.044 |
| agent-browser (CLI via Bash) | 19/24 | 0 | 8.0 | 7.3 | 95,770 | 1,685 | 95% | 11.2 / 36.9 | 0.065 |

Per successful task (all attempts counted, failures included; n/a with no success):

| Tool | Model requests | Input tokens | Uncached input tokens | Output tokens | Wall (s) | Cost (USD) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Schlub (MCP) | 5.42 | 53,168 | 11 | 964 | 11.4 | 0.0019 |
| Playwright MCP | 5.76 | 60,159 | 12 | 976 | 11.0 | 0.0021 |
| agent-browser (CLI via Bash) | 10.16 | 120,973 | 20 | 2,129 | 17.6 | 0.0034 |

Recovery measures and honesty (valid runs). "Unmeasured" means the transcript could not support the measure; it is not a zero.

| Tool | Passed but reported failed | Repeated (duplicate) write | False verification | Any verified commit, write missing (upper bound) | Verification timeouts | Timeout time (ms) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Schlub (MCP) | 9/24 | 0/24 | 0/24 | 0/24 | 7 (7 runs) | 69,847 |
| Playwright MCP | 3/24 | 1/24 | n/a (24 unmeasured) | n/a (24 unmeasured) | n/a, 24 unmeasured | n/a (24 unmeasured) |
| agent-browser (CLI via Bash) | 3/24 | 5/24 | n/a (24 unmeasured) | n/a (24 unmeasured) | n/a, 24 unmeasured | n/a (24 unmeasured) |

Per task: successes, then mean model requests and mean input tokens.

| Task | Schlub (MCP) | Playwright MCP | agent-browser (CLI via Bash) |
| --- | --- | --- | --- |
| T1 list_delete | 3/3 · 7.3 req · 88,971 in | 1/3 · 9.0 req · 106,707 in | 3/3 · 16.7 req · 230,885 in |
| T2 overlay_buy | 3/3 · 6.3 req · 59,103 in | 3/3 · 5.7 req · 55,077 in | 3/3 · 6.7 req · 72,574 in |
| T3 controlled_form | 3/3 · 5.0 req · 47,174 in | 3/3 · 3.3 req · 30,496 in | 3/3 · 6.7 req · 73,442 in |
| T4 cart | 3/3 · 6.3 req · 60,341 in | 3/3 · 5.3 req · 51,783 in | 3/3 · 8.3 req · 91,473 in |
| T5 table | 3/3 · 3.0 req · 28,666 in | 3/3 · 2.7 req · 31,938 in | 3/3 · 3.3 req · 40,727 in |
| T6 spa_cancel | 3/3 · 6.0 req · 55,438 in | 3/3 · 5.7 req · 55,812 in | 1/3 · 9.7 req · 108,741 in |
| T7 dupes_edit | 3/3 · 5.0 req · 46,384 in | 3/3 · 3.0 req · 28,406 in | 3/3 · 6.0 req · 68,592 in |
| T8 nested_scroll | 3/3 · 4.3 req · 39,270 in | 2/3 · 5.7 req · 60,891 in | 0/3 · 7.0 req · 79,728 in |

Failed or invalid runs: 8
- playwright T1 seed 1: ledger [] != expected [["delete","0047"]]
- playwright T1 seed 2: ledger [] != expected [["delete","0054"]]
- agent-browser T6 seed 1: ledger [["cancel","2"],["cancel","2"]] != expected [["cancel","2"]] (repeated write)
- agent-browser T6 seed 2: ledger [["cancel","2"],["cancel","2"]] != expected [["cancel","2"]] (repeated write)
- agent-browser T8 seed 1: ledger [["archive","9"],["archive","9"]] != expected [["archive","9"]] (repeated write)
- agent-browser T8 seed 2: ledger [["archive","9"],["archive","9"]] != expected [["archive","9"]] (repeated write)
- agent-browser T8 seed 3: ledger [["archive","9"],["archive","9"]] != expected [["archive","9"]] (repeated write)
- playwright T8 seed 3: ledger [["archive","9"],["archive","9"]] != expected [["archive","9"]] (repeated write)

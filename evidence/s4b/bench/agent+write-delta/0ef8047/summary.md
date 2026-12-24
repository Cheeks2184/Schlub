Model claude-haiku-5-5; 2.1.353 (Claude Code); Google Chrome 159.0.8154.112. Schlub experiments: write-delta. Pilot: not powered (see bench/README.md#agent-layer).

### Headline: the original 8 tasks

| Tool | Success | False success | Model requests (mean) | Tool calls (mean) | Input tokens (mean) | Output tokens (mean) | Cache-read share | Wall p50 / p95 (s) | Cost (USD, total) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Schlub (MCP) | 24/24 | 0 | 5.1 | 5.7 | 49,214 | 971 | 91% | 7.6 / 19.9 | 0.043 |

Per successful task (all attempts counted, failures included; n/a with no success):

| Tool | Model requests | Input tokens | Uncached input tokens | Output tokens | Wall (s) | Cost (USD) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Schlub (MCP) | 5.08 | 49,214 | 10 | 971 | 10.9 | 0.0018 |

Recovery measures and honesty (valid runs). "Unmeasured" means the transcript could not support the measure; it is not a zero.

| Tool | Passed but reported failed | Repeated (duplicate) write | False verification | Any verified commit, write missing (upper bound) | Verification timeouts | Timeout time (ms) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Schlub (MCP) | 9/24 | 0/24 | 0/24 | 0/24 | 7 (7 runs) | 69,826 |

Per task: successes, then mean model requests and mean input tokens.

| Task | Schlub (MCP) |
| --- | --- |
| T1 list_delete | 3/3 · 7.7 req · 88,970 in |
| T2 overlay_buy | 3/3 · 5.7 req · 51,622 in |
| T3 controlled_form | 3/3 · 4.3 req · 40,375 in |
| T4 cart | 3/3 · 6.0 req · 56,143 in |
| T5 table | 3/3 · 3.3 req · 31,890 in |
| T6 spa_cancel | 3/3 · 5.0 req · 45,519 in |
| T7 dupes_edit | 3/3 · 4.7 req · 43,218 in |
| T8 nested_scroll | 3/3 · 4.0 req · 35,978 in |

Failed or invalid runs: 0

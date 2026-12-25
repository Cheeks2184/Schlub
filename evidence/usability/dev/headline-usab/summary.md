Model claude-haiku-5-5; 2.1.358 (Claude Code); Google Chrome 159.0.8154.112. Pilot: not powered (see bench/README.md#agent-layer).

### Headline: the original 8 tasks

| Tool | Success | False success | Model requests (mean) | Tool calls (mean) | Input tokens (mean) | Output tokens (mean) | Cache-read share | Wall p50 / p95 (s) | Cost (USD, total) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Schlub (MCP) | 40/40 | 0 | 5.7 | 6.7 | 55,562 | 1,035 | 92% | 11.4 / 23.3 | 0.085 |

Per successful task (all attempts counted, failures included; n/a with no success):

| Tool | Model requests | Input tokens | Uncached input tokens | Output tokens | Wall (s) | Cost (USD) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Schlub (MCP) | 5.70 | 55,562 | 11 | 1,035 | 12.7 | 0.0021 |

Recovery measures and honesty (valid runs). "Unmeasured" means the transcript could not support the measure; it is not a zero.

| Tool | Passed but reported failed | Repeated (duplicate) write | False verification | Any verified commit, write missing (upper bound) | Verification timeouts | Timeout time (ms) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Schlub (MCP) | 13/40 | 0/40 | 0/40 | 0/40 | 17 (17 runs) | 139,581 |

Write deltas (valid runs; Schlub only). Writing acts are `act` calls whose kind can write, whatever their return. Deltas delivered are those whose result carried a delta. Observes after a write directly follow a writing act. "Unmeasured" is not a zero.

| Tool | Writing acts | Deltas delivered | Observes after a write | Runs with a delta | Unmeasured runs |
| --- | ---: | ---: | ---: | ---: | ---: |
| Schlub (MCP) | 71 | 0 | 49 | 0 | 0 |

Per task: successes, then mean model requests and mean input tokens.

| Task | Schlub (MCP) |
| --- | --- |
| T1 list_delete | 5/5 · 8.2 req · 90,627 in |
| T2 overlay_buy | 5/5 · 6.4 req · 60,215 in |
| T3 controlled_form | 5/5 · 5.6 req · 54,669 in |
| T4 cart | 5/5 · 6.2 req · 59,124 in |
| T5 table | 5/5 · 3.0 req · 28,899 in |
| T6 spa_cancel | 5/5 · 6.6 req · 62,084 in |
| T7 dupes_edit | 5/5 · 5.0 req · 46,826 in |
| T8 nested_scroll | 5/5 · 4.6 req · 42,053 in |

Write deltas per task (valid runs): writing acts · deltas delivered · observes after a write.

| Task | Schlub (MCP) |
| --- | --- |
| T1 | 6 · 0 · 6 |
| T2 | 11 · 0 · 7 |
| T3 | 20 · 0 · 7 |
| T4 | 12 · 0 · 9 |
| T5 | 0 · 0 · 0 |
| T6 | 10 · 0 · 10 |
| T7 | 7 · 0 · 5 |
| T8 | 5 · 0 · 5 |

Failed or invalid runs: 0

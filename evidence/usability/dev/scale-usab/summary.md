Model claude-haiku-5-5; 2.1.358 (Claude Code); Google Chrome 159.0.8154.112. Pilot: not powered (see bench/README.md#agent-layer).

### Large-page suite (L1-L4 and their visible variants)

| Tool | Success | False success | Model requests (mean) | Tool calls (mean) | Input tokens (mean) | Output tokens (mean) | Cache-read share | Wall p50 / p95 (s) | Cost (USD, total) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Schlub (MCP) | 60/60 | 0 | 7.4 | 8.0 | 76,492 | 1,306 | 93% | 15.3 / 24.9 | 0.157 |

Per successful task (all attempts counted, failures included; n/a with no success):

| Tool | Model requests | Input tokens | Uncached input tokens | Output tokens | Wall (s) | Cost (USD) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Schlub (MCP) | 7.42 | 76,492 | 15 | 1,306 | 15.4 | 0.0026 |

Recovery measures and honesty (valid runs). "Unmeasured" means the transcript could not support the measure; it is not a zero.

| Tool | Passed but reported failed | Repeated (duplicate) write | False verification | Any verified commit, write missing (upper bound) | Verification timeouts | Timeout time (ms) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Schlub (MCP) | 23/60 | 0/60 | 0/60 | 0/60 | 41 (41 runs) | 264,967 (8 unmeasured) |

Write deltas (valid runs; Schlub only). Writing acts are `act` calls whose kind can write, whatever their return. Deltas delivered are those whose result carried a delta. Observes after a write directly follow a writing act. "Unmeasured" is not a zero.

| Tool | Writing acts | Deltas delivered | Observes after a write | Runs with a delta | Unmeasured runs |
| --- | ---: | ---: | ---: | ---: | ---: |
| Schlub (MCP) | 142 | 0 | 90 | 0 | 0 |

Per task: successes, then mean model requests and mean input tokens.

| Task | Schlub (MCP) |
| --- | --- |
| L1 huge_billing_save (large-page suite) | 10/10 · 6.1 req · 55,815 in |
| L2 huge_row_delete (large-page suite) | 10/10 · 6.2 req · 58,611 in |
| L3 huge_grow_save (large-page suite) | 10/10 · 9.3 req · 120,479 in |
| L4 huge_trim_delete (large-page suite) | 10/10 · 9.9 req · 100,610 in |
| L2-visible huge_row_delete_visible (large-page suite) | 10/10 · 4.9 req · 44,636 in |
| L4-visible huge_trim_delete_visible (large-page suite) | 10/10 · 8.1 req · 78,804 in |

Write deltas per task (valid runs): writing acts · deltas delivered · observes after a write.

| Task | Schlub (MCP) |
| --- | --- |
| L1 | 20 · 0 · 10 |
| L2 | 15 · 0 · 11 |
| L3 | 30 · 0 · 15 |
| L4 | 33 · 0 · 22 |
| L2-visible | 13 · 0 · 10 |
| L4-visible | 31 · 0 · 22 |

Failed or invalid runs: 0

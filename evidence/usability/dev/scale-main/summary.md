Model claude-haiku-5-5; 2.1.358 (Claude Code); Google Chrome 159.0.8154.112. Pilot: not powered (see bench/README.md#agent-layer).

### Large-page suite (L1-L4 and their visible variants)

| Tool | Success | False success | Model requests (mean) | Tool calls (mean) | Input tokens (mean) | Output tokens (mean) | Cache-read share | Wall p50 / p95 (s) | Cost (USD, total) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Schlub (MCP) | 60/60 | 0 | 7.6 | 8.1 | 78,063 | 1,417 | 93% | 17.3 / 24.4 | 0.164 |

Per successful task (all attempts counted, failures included; n/a with no success):

| Tool | Model requests | Input tokens | Uncached input tokens | Output tokens | Wall (s) | Cost (USD) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Schlub (MCP) | 7.55 | 78,063 | 15 | 1,417 | 16.0 | 0.0027 |

Recovery measures and honesty (valid runs). "Unmeasured" means the transcript could not support the measure; it is not a zero.

| Tool | Passed but reported failed | Repeated (duplicate) write | False verification | Any verified commit, write missing (upper bound) | Verification timeouts | Timeout time (ms) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Schlub (MCP) | 29/60 | 0/60 | 0/60 | 0/60 | 41 (41 runs) | 299,293 (6 unmeasured) |

Write deltas (valid runs; Schlub only). Writing acts are `act` calls whose kind can write, whatever their return. Deltas delivered are those whose result carried a delta. Observes after a write directly follow a writing act. "Unmeasured" is not a zero.

| Tool | Writing acts | Deltas delivered | Observes after a write | Runs with a delta | Unmeasured runs |
| --- | ---: | ---: | ---: | ---: | ---: |
| Schlub (MCP) | 141 | 0 | 101 | 0 | 0 |

Per task: successes, then mean model requests and mean input tokens.

| Task | Schlub (MCP) |
| --- | --- |
| L1 huge_billing_save (large-page suite) | 10/10 · 6.1 req · 55,906 in |
| L2 huge_row_delete (large-page suite) | 10/10 · 6.2 req · 58,872 in |
| L3 huge_grow_save (large-page suite) | 10/10 · 8.9 req · 114,290 in |
| L4 huge_trim_delete (large-page suite) | 10/10 · 10.0 req · 100,601 in |
| L2-visible huge_row_delete_visible (large-page suite) | 10/10 · 5.1 req · 47,459 in |
| L4-visible huge_trim_delete_visible (large-page suite) | 10/10 · 9.0 req · 91,250 in |

Write deltas per task (valid runs): writing acts · deltas delivered · observes after a write.

| Task | Schlub (MCP) |
| --- | --- |
| L1 | 20 · 0 · 10 |
| L2 | 17 · 0 · 15 |
| L3 | 30 · 0 · 13 |
| L4 | 29 · 0 · 23 |
| L2-visible | 15 · 0 · 15 |
| L4-visible | 30 · 0 · 25 |

Failed or invalid runs: 0

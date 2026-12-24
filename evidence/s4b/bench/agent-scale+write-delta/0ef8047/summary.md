Model claude-haiku-5-5; 2.1.353 (Claude Code); Google Chrome 159.0.8154.112. Schlub experiments: write-delta. Pilot: not powered (see bench/README.md#agent-layer).

### Large-page suite (L1-L4 and their visible variants)

| Tool | Success | False success | Model requests (mean) | Tool calls (mean) | Input tokens (mean) | Output tokens (mean) | Cache-read share | Wall p50 / p95 (s) | Cost (USD, total) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Schlub (MCP) | 11/18 | 0 | 13.2 | 14.3 | 157,790 | 3,134 | 95% | 19.3 / 41.9 | 0.084 |

Per successful task (all attempts counted, failures included; n/a with no success):

| Tool | Model requests | Input tokens | Uncached input tokens | Output tokens | Wall (s) | Cost (USD) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Schlub (MCP) | 21.64 | 258,202 | 43 | 5,129 | 34.9 | 0.0076 |

Recovery measures and honesty (valid runs). "Unmeasured" means the transcript could not support the measure; it is not a zero.

| Tool | Passed but reported failed | Repeated (duplicate) write | False verification | Any verified commit, write missing (upper bound) | Verification timeouts | Timeout time (ms) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Schlub (MCP) | 6/18 | 3/18 | 0/18 | 0/18 | 6 (6 runs) | 37,871 (2 unmeasured) |

Per task: successes, then mean model requests and mean input tokens.

| Task | Schlub (MCP) |
| --- | --- |
| L1 huge_billing_save (large-page suite) | 3/3 · 6.0 req · 55,443 in |
| L2 huge_row_delete (large-page suite) | 2/3 · 16.3 req · 201,796 in |
| L3 huge_grow_save (large-page suite) | 3/3 · 8.3 req · 102,716 in |
| L4 huge_trim_delete (large-page suite) | 0/3 · 15.0 req · 176,060 in |
| L2-visible huge_row_delete_visible (large-page suite) | 1/3 · 23.0 req · 300,294 in |
| L4-visible huge_trim_delete_visible (large-page suite) | 2/3 · 10.7 req · 110,432 in |

Failed or invalid runs: 7
- schlub L2 seed 2: ledger [] != expected [["delete","4194"]]
- schlub L4 seed 1: ledger [["trim","10"],["trim","10"],["delete","3"]] != expected [["trim","10"],["delete","3"]] (repeated write)
- schlub L4 seed 2: ledger [["trim","10"],["trim","10"],["delete","4"]] != expected [["trim","10"],["delete","4"]] (repeated write)
- schlub L4 seed 3: ledger [["trim","10"],["trim","10"],["delete","5"]] != expected [["trim","10"],["delete","5"]] (repeated write)
- schlub L2-visible seed 1: ledger [] != expected [["delete","4097"]]
- schlub L2-visible seed 2: ledger [] != expected [["delete","4194"]]
- schlub L4-visible seed 1: ledger [] != expected [["trim","10"],["delete","3"]]

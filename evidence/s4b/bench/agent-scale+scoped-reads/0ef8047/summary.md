Model claude-haiku-5-5; 2.1.353 (Claude Code); Google Chrome 159.0.8154.112. Schlub experiments: scoped-reads. Pilot: not powered (see bench/README.md#agent-layer).

### Large-page suite (L1-L4 and their visible variants)

| Tool | Success | False success | Model requests (mean) | Tool calls (mean) | Input tokens (mean) | Output tokens (mean) | Cache-read share | Wall p50 / p95 (s) | Cost (USD, total) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Schlub (MCP) | 10/18 | 0 | 15.7 | 16.7 | 196,401 | 3,820 | 95% | 19.0 / 48.0 | 0.101 |

Per successful task (all attempts counted, failures included; n/a with no success):

| Tool | Model requests | Input tokens | Uncached input tokens | Output tokens | Wall (s) | Cost (USD) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Schlub (MCP) | 28.20 | 353,522 | 56 | 6,876 | 44.6 | 0.0101 |

Recovery measures and honesty (valid runs). "Unmeasured" means the transcript could not support the measure; it is not a zero.

| Tool | Passed but reported failed | Repeated (duplicate) write | False verification | Any verified commit, write missing (upper bound) | Verification timeouts | Timeout time (ms) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Schlub (MCP) | 7/18 | 1/18 | 0/18 | 0/18 | 5 (5 runs) | 29,851 (2 unmeasured) |

Per task: successes, then mean model requests and mean input tokens.

| Task | Schlub (MCP) |
| --- | --- |
| L1 huge_billing_save (large-page suite) | 0/3 · 11.7 req · 125,289 in |
| L2 huge_row_delete (large-page suite) | 2/3 · 25.0 req · 361,613 in |
| L3 huge_grow_save (large-page suite) | 3/3 · 9.3 req · 118,026 in |
| L4 huge_trim_delete (large-page suite) | 1/3 · 13.0 req · 143,036 in |
| L2-visible huge_row_delete_visible (large-page suite) | 2/3 · 22.0 req · 289,503 in |
| L4-visible huge_trim_delete_visible (large-page suite) | 2/3 · 13.0 req · 140,940 in |

Failed or invalid runs: 8
- schlub L1 seed 1: ledger [] != expected [["save","York"]]
- schlub L1 seed 2: ledger [] != expected [["save","Bath"]]
- schlub L1 seed 3: ledger [] != expected [["save","Ely"]]
- schlub L2 seed 1: ledger [] != expected [["delete","4097"]]
- schlub L4 seed 2: ledger [] != expected [["trim","10"],["delete","4"]]
- schlub L4 seed 3: ledger [["trim","10"]] != expected [["trim","10"],["delete","5"]]
- schlub L2-visible seed 3: ledger [["delete","4291"],["delete","4291"]] != expected [["delete","4291"]] (repeated write)
- schlub L4-visible seed 3: ledger [["trim","10"]] != expected [["trim","10"],["delete","5"]]

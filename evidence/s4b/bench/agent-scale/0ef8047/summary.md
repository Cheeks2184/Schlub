Model claude-haiku-5-5; 2.1.353 (Claude Code); Google Chrome 159.0.8154.112. Pilot: not powered (see bench/README.md#agent-layer).

### Large-page suite (L1-L4 and their visible variants)

| Tool | Success | False success | Model requests (mean) | Tool calls (mean) | Input tokens (mean) | Output tokens (mean) | Cache-read share | Wall p50 / p95 (s) | Cost (USD, total) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Schlub (MCP) | 10/18 | 0 | 15.0 | 16.1 | 187,556 | 3,565 | 95% | 22.1 / 43.0 | 0.096 |
| Playwright MCP | 14/18 | 0 | 7.0 | 9.4 | 86,789 | 1,463 | 92% | 18.0 / 30.4 | 0.053 |
| agent-browser (CLI via Bash) | 8/18 | 0 | 13.7 | 12.8 | 200,928 | 3,560 | 95% | 27.3 / 48.9 | 0.100 |

Per successful task (all attempts counted, failures included; n/a with no success):

| Tool | Model requests | Input tokens | Uncached input tokens | Output tokens | Wall (s) | Cost (USD) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Schlub (MCP) | 27.00 | 337,601 | 54 | 6,417 | 42.3 | 0.0096 |
| Playwright MCP | 9.00 | 111,586 | 18 | 1,881 | 23.2 | 0.0038 |
| agent-browser (CLI via Bash) | 30.75 | 452,089 | 62 | 8,009 | 63.4 | 0.0125 |

Recovery measures and honesty (valid runs). "Unmeasured" means the transcript could not support the measure; it is not a zero.

| Tool | Passed but reported failed | Repeated (duplicate) write | False verification | Any verified commit, write missing (upper bound) | Verification timeouts | Timeout time (ms) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Schlub (MCP) | 5/18 | 1/18 | 0/18 | 0/18 | 6 (6 runs) | 20,987 (2 unmeasured) |
| Playwright MCP | 8/18 | 4/18 | n/a (18 unmeasured) | n/a (18 unmeasured) | n/a, 18 unmeasured | n/a (18 unmeasured) |
| agent-browser (CLI via Bash) | 2/18 | 10/18 | n/a (18 unmeasured) | n/a (18 unmeasured) | n/a, 18 unmeasured | n/a (18 unmeasured) |

Per task: successes, then mean model requests and mean input tokens.

| Task | Schlub (MCP) | Playwright MCP | agent-browser (CLI via Bash) |
| --- | --- | --- | --- |
| L1 huge_billing_save (large-page suite) | 2/3 · 6.3 req · 60,418 in | 3/3 · 4.3 req · 40,664 in | 3/3 · 8.3 req · 102,759 in |
| L2 huge_row_delete (large-page suite) | 2/3 · 23.7 req · 311,424 in | 1/3 · 9.3 req · 107,228 in | 0/3 · 15.7 req · 219,308 in |
| L3 huge_grow_save (large-page suite) | 3/3 · 11.0 req · 149,822 in | 3/3 · 6.3 req · 137,305 in | 3/3 · 7.7 req · 157,814 in |
| L4 huge_trim_delete (large-page suite) | 2/3 · 16.0 req · 183,987 in | 1/3 · 8.3 req · 92,115 in | 0/3 · 17.7 req · 262,972 in |
| L2-visible huge_row_delete_visible (large-page suite) | 0/3 · 20.0 req · 279,037 in | 3/3 · 6.3 req · 66,027 in | 1/3 · 16.0 req · 224,314 in |
| L4-visible huge_trim_delete_visible (large-page suite) | 1/3 · 13.0 req · 140,650 in | 3/3 · 7.3 req · 77,396 in | 1/3 · 16.7 req · 238,404 in |

Failed or invalid runs: 22
- schlub L1 seed 1: ledger [] != expected [["save","York"]]
- playwright L2 seed 1: ledger [["delete","4097"],["delete","4097"]] != expected [["delete","4097"]] (repeated write)
- agent-browser L2 seed 1: ledger [["delete","4097"],["delete","4097"],["delete","4097"]] != expected [["delete","4097"]] (repeated write)
- agent-browser L2 seed 2: ledger [["delete","4194"],["delete","4194"]] != expected [["delete","4194"]] (repeated write)
- playwright L2 seed 2: ledger [["delete","4194"],["delete","4194"]] != expected [["delete","4194"]] (repeated write)
- schlub L2 seed 2: ledger [] != expected [["delete","4194"]]
- agent-browser L2 seed 3: ledger [["delete","4291"],["delete","4291"]] != expected [["delete","4291"]] (repeated write)
- agent-browser L4 seed 1: ledger [["trim","10"],["delete","3"],["delete","1"],["delete","3"]] != expected [["trim","10"],["delete","3"]] (repeated write)
- playwright L4 seed 1: ledger [["trim","10"],["delete","3"],["delete","3"]] != expected [["trim","10"],["delete","3"]] (repeated write)
- playwright L4 seed 2: ledger [["trim","10"],["delete","4"],["delete","4"]] != expected [["trim","10"],["delete","4"]] (repeated write)
- agent-browser L4 seed 2: ledger [["trim","10"],["delete","4"],["delete","1"],["delete","4"]] != expected [["trim","10"],["delete","4"]] (repeated write)
- agent-browser L4 seed 3: ledger [["trim","10"],["delete","5"],["delete","5"],["delete","1"],["delete","5"]] != expected [["trim","10"],["delete","5"]] (repeated write)
- schlub L4 seed 3: ledger [["trim","10"]] != expected [["trim","10"],["delete","5"]]
- schlub L2-visible seed 1: ledger [] != expected [["delete","4097"]]
- agent-browser L2-visible seed 1: ledger [["delete","4097"],["delete","4097"],["delete","4097"]] != expected [["delete","4097"]] (repeated write)
- agent-browser L2-visible seed 2: ledger [["delete","4194"],["delete","4194"],["delete","4194"]] != expected [["delete","4194"]] (repeated write)
- schlub L2-visible seed 2: ledger [] != expected [["delete","4194"]]
- schlub L2-visible seed 3: ledger [["delete","4291"],["delete","4291"]] != expected [["delete","4291"]] (repeated write)
- agent-browser L4-visible seed 1: ledger [["trim","10"],["delete","3"],["delete","3"],["delete","3"]] != expected [["trim","10"],["delete","3"]] (repeated write)
- agent-browser L4-visible seed 2: ledger [["trim","10"],["delete","4"],["delete","4"]] != expected [["trim","10"],["delete","4"]] (repeated write)
- schlub L4-visible seed 2: ledger [] != expected [["trim","10"],["delete","4"]]
- schlub L4-visible seed 3: ledger [["trim","10"]] != expected [["trim","10"],["delete","5"]]

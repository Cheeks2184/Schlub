| Tool | Task | Pass | Mean calls | Mean response bytes | Wall p50 / p95 (ms) | Mean CPU (ms) | Mean peak (MiB) |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| schlub | L1 huge_billing_save (large-page suite, not in totals) | 5/5 | 3.0 | 1,155 | 1,937 / 1,957 | 2,126 | 468.2 |
| schlub | L2 huge_row_delete (large-page suite, not in totals) | 0/5 | 2.0 | 695 | 1,277 / 1,365 | 1,612 | 467.8 |
| schlub | L3 huge_grow_save (large-page suite, not in totals) | 5/5 | 7.0 | 15,577 | 2,202 / 2,382 | 2,285 | 470.6 |
| schlub | L4 huge_trim_delete (large-page suite, not in totals) | 5/5 | 5.0 | 3,090 | 1,748 / 1,819 | 1,866 | 467.7 |
| schlub | L2-visible huge_row_delete_visible (large-page suite, not in totals) | 0/5 | 2.0 | 695 | 1,325 / 1,440 | 1,620 | 467.9 |
| schlub | L4-visible huge_trim_delete_visible (large-page suite, not in totals) | 5/5 | 5.0 | 3,150 | 1,643 / 1,715 | 1,866 | 468.3 |

| Tool | Pass | Mean calls per run | Mean response bytes | Total response bytes | Wall p50 / p95 (ms) | Mean CPU (ms) | Mean peak (MiB) | Startup p50 (ms) | tools/list bytes | Instructions |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |

Recovery measures (automated; see bench/README.md#recovery-measures). "Unmeasured" means the result did not allow the measure; it is not a zero.

| Tool | Passed but reported failed | Repeated write | False verification | Verification timeouts | Timeout time (ms) |
| --- | ---: | ---: | ---: | ---: | ---: |

Large-page suite (own totals, not in the headline):

| Tool | Pass | Mean calls | Mean response bytes | Wall p50 / p95 (ms) | Mean peak (MiB) | Passed but reported failed | Repeated write | False verification | Verification timeouts |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| schlub | 20/30 | 4.0 | 4,060 | 1,702 / 2,238 | 468.4 | 0/30 | 0/30 | 0/30 | 0 (0 runs) |

| Tool | Task | Passed but reported failed | Repeated write | False verification | Verification timeouts | Timeout time (ms) |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| schlub | L1 huge_billing_save (large-page suite, not in totals) | 0/5 | 0/5 | 0/5 | 0 (0 runs) | 0 |
| schlub | L2 huge_row_delete (large-page suite, not in totals) | 0/5 | 0/5 | 0/5 | 0 (0 runs) | 0 |
| schlub | L3 huge_grow_save (large-page suite, not in totals) | 0/5 | 0/5 | 0/5 | 0 (0 runs) | 0 |
| schlub | L4 huge_trim_delete (large-page suite, not in totals) | 0/5 | 0/5 | 0/5 | 0 (0 runs) | 0 |
| schlub | L2-visible huge_row_delete_visible (large-page suite, not in totals) | 0/5 | 0/5 | 0/5 | 0 (0 runs) | 0 |
| schlub | L4-visible huge_trim_delete_visible (large-page suite, not in totals) | 0/5 | 0/5 | 0/5 | 0 (0 runs) | 0 |

Failed measured runs: 0
Failed diagnostic, variant and large-page runs (not in totals): 10
- schlub L2 seed 1: driver error: delete row: {"v":1,"id":"mcp-2","ok":false,"session":"s1","tab":"t1","seq":2,"effect":"none","elapsedMs":629,"error":{"code":"budget_exceeded","retryable":false,"next":"narrow_request","message":"This page is too large to read whole, so a part of it must be named by a role and exact name, by css, or by a ref fr
- schlub L2 seed 2: driver error: delete row: {"v":1,"id":"mcp-2","ok":false,"session":"s1","tab":"t1","seq":2,"effect":"none","elapsedMs":633,"error":{"code":"budget_exceeded","retryable":false,"next":"narrow_request","message":"This page is too large to read whole, so a part of it must be named by a role and exact name, by css, or by a ref fr
- schlub L2 seed 3: driver error: delete row: {"v":1,"id":"mcp-2","ok":false,"session":"s1","tab":"t1","seq":2,"effect":"none","elapsedMs":645,"error":{"code":"budget_exceeded","retryable":false,"next":"narrow_request","message":"This page is too large to read whole, so a part of it must be named by a role and exact name, by css, or by a ref fr
- schlub L2 seed 4: driver error: delete row: {"v":1,"id":"mcp-2","ok":false,"session":"s1","tab":"t1","seq":2,"effect":"none","elapsedMs":649,"error":{"code":"budget_exceeded","retryable":false,"next":"narrow_request","message":"This page is too large to read whole, so a part of it must be named by a role and exact name, by css, or by a ref fr
- schlub L2 seed 5: driver error: delete row: {"v":1,"id":"mcp-2","ok":false,"session":"s1","tab":"t1","seq":2,"effect":"none","elapsedMs":640,"error":{"code":"budget_exceeded","retryable":false,"next":"narrow_request","message":"This page is too large to read whole, so a part of it must be named by a role and exact name, by css, or by a ref fr
- schlub L2-visible seed 1: driver error: delete row: {"v":1,"id":"mcp-2","ok":false,"session":"s1","tab":"t1","seq":2,"effect":"none","elapsedMs":637,"error":{"code":"budget_exceeded","retryable":false,"next":"narrow_request","message":"This page is too large to read whole, so a part of it must be named by a role and exact name, by css, or by a ref fr
- schlub L2-visible seed 2: driver error: delete row: {"v":1,"id":"mcp-2","ok":false,"session":"s1","tab":"t1","seq":2,"effect":"none","elapsedMs":634,"error":{"code":"budget_exceeded","retryable":false,"next":"narrow_request","message":"This page is too large to read whole, so a part of it must be named by a role and exact name, by css, or by a ref fr
- schlub L2-visible seed 3: driver error: delete row: {"v":1,"id":"mcp-2","ok":false,"session":"s1","tab":"t1","seq":2,"effect":"none","elapsedMs":667,"error":{"code":"budget_exceeded","retryable":false,"next":"narrow_request","message":"This page is too large to read whole, so a part of it must be named by a role and exact name, by css, or by a ref fr
- schlub L2-visible seed 4: driver error: delete row: {"v":1,"id":"mcp-2","ok":false,"session":"s1","tab":"t1","seq":2,"effect":"none","elapsedMs":644,"error":{"code":"budget_exceeded","retryable":false,"next":"narrow_request","message":"This page is too large to read whole, so a part of it must be named by a role and exact name, by css, or by a ref fr
- schlub L2-visible seed 5: driver error: delete row: {"v":1,"id":"mcp-2","ok":false,"session":"s1","tab":"t1","seq":2,"effect":"none","elapsedMs":671,"error":{"code":"budget_exceeded","retryable":false,"next":"narrow_request","message":"This page is too large to read whole, so a part of it must be named by a role and exact name, by css, or by a ref fr

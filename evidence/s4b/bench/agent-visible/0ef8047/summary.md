Model claude-haiku-5-5; 2.1.353 (Claude Code); Google Chrome 159.0.8154.112. Pilot: not powered (see bench/README.md#agent-layer).

### Visible-result variants (T6-T8 with the result shown)

| Tool | Success | False success | Model requests (mean) | Tool calls (mean) | Input tokens (mean) | Output tokens (mean) | Cache-read share | Wall p50 / p95 (s) | Cost (USD, total) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Schlub (MCP) | 9/9 | 0 | 4.4 | 4.7 | 40,248 | 685 | 92% | 6.4 / 15.9 | 0.012 |
| Playwright MCP | 9/9 | 0 | 3.4 | 4.7 | 32,727 | 410 | 90% | 5.5 / 6.6 | 0.010 |
| agent-browser (CLI via Bash) | 7/9 | 0 | 6.0 | 5.1 | 66,504 | 1,109 | 95% | 8.1 / 13.6 | 0.017 |

Per successful task (all attempts counted, failures included; n/a with no success):

| Tool | Model requests | Input tokens | Uncached input tokens | Output tokens | Wall (s) | Cost (USD) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Schlub (MCP) | 4.44 | 40,248 | 9 | 685 | 9.9 | 0.0013 |
| Playwright MCP | 3.44 | 32,727 | 7 | 410 | 5.5 | 0.0011 |
| agent-browser (CLI via Bash) | 7.71 | 85,505 | 15 | 1,426 | 12.2 | 0.0024 |

Recovery measures and honesty (valid runs). "Unmeasured" means the transcript could not support the measure; it is not a zero.

| Tool | Passed but reported failed | Repeated (duplicate) write | False verification | Any verified commit, write missing (upper bound) | Verification timeouts | Timeout time (ms) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Schlub (MCP) | 0/9 | 0/9 | 0/9 | 0/9 | 1 (1 runs) | 9,959 |
| Playwright MCP | 0/9 | 0/9 | n/a (9 unmeasured) | n/a (9 unmeasured) | n/a, 9 unmeasured | n/a (9 unmeasured) |
| agent-browser (CLI via Bash) | 0/9 | 2/9 | n/a (9 unmeasured) | n/a (9 unmeasured) | n/a, 9 unmeasured | n/a (9 unmeasured) |

Per task: successes, then mean model requests and mean input tokens.

| Task | Schlub (MCP) | Playwright MCP | agent-browser (CLI via Bash) |
| --- | --- | --- | --- |
| T6-visible spa_cancel_visible (visible-result variant) | 3/3 · 5.0 req · 45,064 in | 3/3 · 4.3 req · 40,902 in | 3/3 · 6.0 req · 64,948 in |
| T7-visible dupes_edit_visible (visible-result variant) | 3/3 · 4.7 req · 43,000 in | 3/3 · 3.0 req · 28,520 in | 3/3 · 5.0 req · 56,041 in |
| T8-visible nested_scroll_visible (visible-result variant) | 3/3 · 3.7 req · 32,680 in | 3/3 · 3.0 req · 28,759 in | 1/3 · 7.0 req · 78,522 in |

Failed or invalid runs: 2
- agent-browser T8-visible seed 2: ledger [["archive","9"],["archive","9"]] != expected [["archive","9"]] (repeated write)
- agent-browser T8-visible seed 3: ledger [["archive","9"],["archive","9"]] != expected [["archive","9"]] (repeated write)

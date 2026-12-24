Model claude-haiku-5-5; 2.1.353 (Claude Code); Google Chrome 159.0.8154.112. Schlub experiments: scoped-reads. Pilot: not powered (see bench/README.md#agent-layer).

### Visible-result variants (T6-T8 with the result shown)

| Tool | Success | False success | Model requests (mean) | Tool calls (mean) | Input tokens (mean) | Output tokens (mean) | Cache-read share | Wall p50 / p95 (s) | Cost (USD, total) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Schlub (MCP) | 9/9 | 0 | 4.6 | 4.7 | 41,222 | 618 | 93% | 4.7 / 14.8 | 0.012 |

Per successful task (all attempts counted, failures included; n/a with no success):

| Tool | Model requests | Input tokens | Uncached input tokens | Output tokens | Wall (s) | Cost (USD) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Schlub (MCP) | 4.56 | 41,222 | 9 | 618 | 5.9 | 0.0013 |

Recovery measures and honesty (valid runs). "Unmeasured" means the transcript could not support the measure; it is not a zero.

| Tool | Passed but reported failed | Repeated (duplicate) write | False verification | Any verified commit, write missing (upper bound) | Verification timeouts | Timeout time (ms) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Schlub (MCP) | 0/9 | 0/9 | 0/9 | 0/9 | 0 (0 runs) | 0 |

Per task: successes, then mean model requests and mean input tokens.

| Task | Schlub (MCP) |
| --- | --- |
| T6-visible spa_cancel_visible (visible-result variant) | 3/3 · 5.7 req · 51,762 in |
| T7-visible dupes_edit_visible (visible-result variant) | 3/3 · 4.0 req · 36,155 in |
| T8-visible nested_scroll_visible (visible-result variant) | 3/3 · 4.0 req · 35,749 in |

Failed or invalid runs: 0

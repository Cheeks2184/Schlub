**Partial: 35 of 72 runs recorded.** Tools and tasks without runs are left out.

Model claude-haiku-5-5; 2.1.353 (Claude Code); Google Chrome 159.0.8154.112. Pilot: not powered (see bench/README.md#agent-layer).

| Tool | Pass | False success | Model requests (mean) | Tool calls (mean) | Input tokens (mean) | Output tokens (mean) | Tool result bytes (mean) | Wall p50 (s) | Input tokens per success | Model requests per success | Cost (USD, total) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Schlub (MCP) | 8/11 | 0 | 7.3 | 10.0 | 72,623 | 1,681 | 4,931 | 19.0 | 99,857 | 10.00 | 0.031 |
| Playwright MCP | 11/12 | 0 | 6.2 | 7.9 | 68,891 | 959 | 12,872 | 12.4 | 75,154 | 6.73 | 0.027 |
| agent-browser (CLI via Bash) | 12/12 | 0 | 10.9 | 10.8 | 138,425 | 2,195 | 2,821 | 13.0 | 138,425 | 10.92 | 0.044 |

Per task: passes, then mean model requests and mean input tokens.

| Task | Schlub (MCP) | Playwright MCP | agent-browser (CLI via Bash) |
| --- | --- | --- | --- |
| T1 list_delete | 0/3 · 6.7 req · 67,645 in | 2/3 · 10.0 req · 128,352 in | 3/3 · 19.3 req · 275,876 in |
| T2 overlay_buy | 3/3 · 6.3 req · 57,450 in | 3/3 · 5.7 req · 57,026 in | 3/3 · 7.3 req · 83,858 in |
| T3 controlled_form | 3/3 · 9.7 req · 104,396 in | 3/3 · 3.7 req · 36,501 in | 3/3 · 8.3 req · 94,054 in |
| T4 cart | 2/2 · 6.0 req · 55,189 in | 3/3 · 5.3 req · 53,686 in | 3/3 · 8.7 req · 99,911 in |

Failed or invalid runs: 4
- schlub T1 seed 1: ledger [] != expected [["delete","0047"]]
- schlub T1 seed 2: ledger [] != expected [["delete","0054"]]
- playwright T1 seed 2: ledger [] != expected [["delete","0054"]]
- schlub T1 seed 3: ledger [] != expected [["delete","0061"]]

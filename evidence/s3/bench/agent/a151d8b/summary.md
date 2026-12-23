Model claude-haiku-5-5; 2.1.353 (Claude Code); Google Chrome 159.0.8154.112. Pilot: not powered (see bench/README.md#agent-layer).

| Tool | Pass | False success | Model requests (mean) | Tool calls (mean) | Input tokens (mean) | Output tokens (mean) | Tool result bytes (mean) | Wall p50 (s) | Input tokens per success | Model requests per success | Cost (USD, total) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Schlub (MCP) | 21/24 | 0 | 6.8 | 8.0 | 67,634 | 1,373 | 5,158 | 16.7 | 77,296 | 7.76 | 0.062 |
| Playwright MCP | 20/24 | 0 | 4.9 | 6.3 | 51,681 | 801 | 6,354 | 8.4 | 62,018 | 5.90 | 0.049 |
| agent-browser (CLI via Bash) | 18/24 | 0 | 8.0 | 7.6 | 96,814 | 1,681 | 3,525 | 10.6 | 129,085 | 10.61 | 0.072 |

Per task: passes, then mean model requests and mean input tokens.

| Task | Schlub (MCP) | Playwright MCP | agent-browser (CLI via Bash) |
| --- | --- | --- | --- |
| T1 list_delete | 3/3 · 9.0 req · 102,672 in | 0/3 · 6.7 req · 74,557 in | 3/3 · 15.7 req · 214,832 in |
| T2 overlay_buy | 3/3 · 5.7 req · 50,110 in | 3/3 · 6.0 req · 60,466 in | 3/3 · 7.7 req · 86,362 in |
| T3 controlled_form | 2/3 · 11.0 req · 119,739 in | 3/3 · 3.7 req · 35,483 in | 3/3 · 7.0 req · 79,673 in |
| T4 cart | 3/3 · 7.3 req · 69,674 in | 3/3 · 5.7 req · 57,279 in | 3/3 · 8.7 req · 100,460 in |
| T5 table | 3/3 · 3.0 req · 27,886 in | 3/3 · 2.7 req · 32,950 in | 3/3 · 3.0 req · 38,089 in |
| T6 spa_cancel | 1/3 · 8.3 req · 80,198 in | 3/3 · 5.7 req · 56,430 in | 0/3 · 8.3 req · 96,844 in |
| T7 dupes_edit | 3/3 · 5.0 req · 46,158 in | 3/3 · 3.0 req · 28,989 in | 3/3 · 5.3 req · 61,909 in |
| T8 nested_scroll | 3/3 · 5.0 req · 44,634 in | 2/3 · 6.0 req · 67,298 in | 0/3 · 8.0 req · 96,343 in |

Failed or invalid runs: 13
- playwright T1 seed 1: ledger [] != expected [["delete","0047"]]
- playwright T1 seed 2: ledger [] != expected [["delete","0054"]]
- playwright T1 seed 3: ledger [] != expected [["delete","0061"]]
- schlub T3 seed 1: ledger [] != expected [["save","{\"phone\":\"5551234567\",\"qty\":\"3\",\"name\":\"Zoë\"}"]]
- agent-browser T6 seed 1: ledger [["cancel","2"],["cancel","2"],["cancel","2"]] != expected [["cancel","2"]]
- schlub T6 seed 1: ledger [["cancel","2"],["cancel","2"]] != expected [["cancel","2"]]
- agent-browser T6 seed 2: ledger [["cancel","2"],["cancel","2"]] != expected [["cancel","2"]]
- schlub T6 seed 2: ledger [["cancel","2"],["cancel","2"]] != expected [["cancel","2"]]
- agent-browser T6 seed 3: ledger [["cancel","2"],["cancel","2"]] != expected [["cancel","2"]]
- agent-browser T8 seed 1: ledger [["archive","9"],["archive","9"],["archive","9"]] != expected [["archive","9"]]
- playwright T8 seed 2: ledger [["archive","9"],["archive","9"]] != expected [["archive","9"]]
- agent-browser T8 seed 2: ledger [["archive","9"],["archive","9"],["archive","9"]] != expected [["archive","9"]]
- agent-browser T8 seed 3: ledger [["archive","9"],["archive","9"]] != expected [["archive","9"]]

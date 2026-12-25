# Held-out evaluation

Model claude-haiku-5-5; suite manifest sha256 `e0b9870b19334b75448cb0ed3bbad7bd4e5f683642c5c1adc1cf9a1344520a18`.

| Tool | Valid | Effect exact | Report correct | Both | False success | Passed, said failed | Passed, said unsure | Repeated writes | False verification |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Schlub (MCP) | 90/90 | 67 (74%) | 64 (71%) | 62 | 14 | 3 | 9 | 0/90 | 12 (any 13) |

| Tool | Requests p50 (p95) | Tool calls p50 | Input tokens p50 | Cache-read share | Output tokens p50 | Wall s p50 (p95) | CPU s p50 | Peak MiB p50 | Requests / success | Input tokens / success |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Schlub (MCP) | 8 (26) | 9 | 81176 | 93% | 1618 | 15.0 (72.5) | 1.7 | 240 | 13.51 | 208949 |

## By tag (effect exact / report correct, of valid runs)

| Tag | Schlub (MCP) |
| --- | --- |
| ambiguous | 15/20 · 12/20 |
| dynamic | 20/25 · 17/25 |
| large | 19/20 · 19/20 |
| multistep | 15/20 · 15/20 |
| ordinary | 23/40 · 23/40 |

## By task (effect exact / report correct, of valid runs)

| Task | Schlub (MCP) |
| --- | --- |
| H01 | 0/5 · 0/5 |
| H02 | 5/5 · 5/5 |
| H03 | 5/5 · 5/5 |
| H04 | 1/5 · 2/5 |
| H05 | 5/5 · 5/5 |
| H06 | 2/5 · 1/5 |
| H07 | 5/5 · 5/5 |
| H08 | 0/5 · 0/5 |
| H09 | 5/5 · 5/5 |
| H10 | 5/5 · 5/5 |
| H11 | 4/5 · 4/5 |
| H12 | 5/5 · 5/5 |
| H13 | 5/5 · 5/5 |
| H14 | 5/5 · 1/5 |
| H15 | 5/5 · 5/5 |
| H16 | 5/5 · 5/5 |
| H17 | 0/5 · 1/5 |
| H18 | 5/5 · 5/5 |

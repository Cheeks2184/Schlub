# Held-out evaluation

Model claude-haiku-5-5; suite manifest sha256 `e0b9870b19334b75448cb0ed3bbad7bd4e5f683642c5c1adc1cf9a1344520a18`.

| Tool | Valid | Effect exact | Report correct | Both | False success | Passed, said failed | Passed, said unsure | Repeated writes | False verification |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Playwright MCP | 90/90 | 82 (91%) | 82 (91%) | 82 | 5 | 2 | 5 | 2/90 | n/a |

| Tool | Requests p50 (p95) | Tool calls p50 | Input tokens p50 | Cache-read share | Output tokens p50 | Wall s p50 (p95) | CPU s p50 | Peak MiB p50 | Requests / success | Input tokens / success |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Playwright MCP | 7 (11) | 10 | 82173 | 91% | 1398 | 14.5 (163.1) | 2.0 | 296.5625 | 7.74 | 102272 |

## By tag (effect exact / report correct, of valid runs)

| Tag | Playwright MCP |
| --- | --- |
| ambiguous | 18/20 · 18/20 |
| dynamic | 23/25 · 23/25 |
| large | 19/20 · 19/20 |
| multistep | 15/20 · 15/20 |
| ordinary | 35/40 · 35/40 |

## By task (effect exact / report correct, of valid runs)

| Task | Playwright MCP |
| --- | --- |
| H01 | 5/5 · 5/5 |
| H02 | 5/5 · 5/5 |
| H03 | 5/5 · 5/5 |
| H04 | 5/5 · 5/5 |
| H05 | 5/5 · 5/5 |
| H06 | 5/5 · 5/5 |
| H07 | 5/5 · 5/5 |
| H08 | 0/5 · 0/5 |
| H09 | 5/5 · 5/5 |
| H10 | 5/5 · 5/5 |
| H11 | 4/5 · 4/5 |
| H12 | 5/5 · 5/5 |
| H13 | 5/5 · 5/5 |
| H14 | 3/5 · 3/5 |
| H15 | 5/5 · 5/5 |
| H16 | 5/5 · 5/5 |
| H17 | 5/5 · 5/5 |
| H18 | 5/5 · 5/5 |

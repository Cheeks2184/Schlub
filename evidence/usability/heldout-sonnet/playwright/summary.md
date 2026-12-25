# Held-out evaluation

Model claude-sonnet-5-6; suite manifest sha256 `e0b9870b19334b75448cb0ed3bbad7bd4e5f683642c5c1adc1cf9a1344520a18`.

| Tool | Valid | Effect exact | Report correct | Both | False success | Passed, said failed | Passed, said unsure | Repeated writes | False verification |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Playwright MCP | 36/36 | 33 (92%) | 34 (94%) | 33 | 1 | 0 | 2 | 0/36 | n/a |

| Tool | Requests p50 (p95) | Tool calls p50 | Input tokens p50 | Cache-read share | Output tokens p50 | Wall s p50 (p95) | CPU s p50 | Peak MiB p50 | Requests / success | Input tokens / success |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Playwright MCP | 6 (10) | 6 | 63458 | 89% | 849 | 13.2 (290.9) | 1.9 | 297 | 6.61 | 76814 |

## By tag (effect exact / report correct, of valid runs)

| Tag | Playwright MCP |
| --- | --- |
| ambiguous | 8/8 · 8/8 |
| dynamic | 10/10 · 10/10 |
| large | 7/8 · 7/8 |
| multistep | 6/8 · 7/8 |
| ordinary | 14/16 · 15/16 |

## By task (effect exact / report correct, of valid runs)

| Task | Playwright MCP |
| --- | --- |
| H01 | 2/2 · 2/2 |
| H02 | 2/2 · 2/2 |
| H03 | 2/2 · 2/2 |
| H04 | 2/2 · 2/2 |
| H05 | 2/2 · 2/2 |
| H06 | 2/2 · 2/2 |
| H07 | 2/2 · 2/2 |
| H08 | 0/2 · 1/2 |
| H09 | 2/2 · 2/2 |
| H10 | 2/2 · 2/2 |
| H11 | 1/2 · 1/2 |
| H12 | 2/2 · 2/2 |
| H13 | 2/2 · 2/2 |
| H14 | 2/2 · 2/2 |
| H15 | 2/2 · 2/2 |
| H16 | 2/2 · 2/2 |
| H17 | 2/2 · 2/2 |
| H18 | 2/2 · 2/2 |

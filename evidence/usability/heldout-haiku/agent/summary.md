# Held-out evaluation

Model claude-haiku-5-5; suite manifest sha256 `e0b9870b19334b75448cb0ed3bbad7bd4e5f683642c5c1adc1cf9a1344520a18`.

| Tool | Valid | Effect exact | Report correct | Both | False success | Passed, said failed | Passed, said unsure | Repeated writes | False verification |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| agent-browser (CLI via Bash) | 90/90 | 72 (80%) | 72 (80%) | 69 | 11 | 3 | 7 | 5/90 | n/a |

| Tool | Requests p50 (p95) | Tool calls p50 | Input tokens p50 | Cache-read share | Output tokens p50 | Wall s p50 (p95) | CPU s p50 | Peak MiB p50 | Requests / success | Input tokens / success |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| agent-browser (CLI via Bash) | 10 (19) | 9 | 135476 | 95% | 2226 | 18.3 (68.9) | 3.2 | 378.95703125 | 13.01 | 188389 |

## By tag (effect exact / report correct, of valid runs)

| Tag | agent-browser (CLI via Bash) |
| --- | --- |
| ambiguous | 16/20 · 16/20 |
| dynamic | 21/25 · 21/25 |
| large | 18/20 · 19/20 |
| multistep | 15/20 · 15/20 |
| ordinary | 28/40 · 27/40 |

## By task (effect exact / report correct, of valid runs)

| Task | agent-browser (CLI via Bash) |
| --- | --- |
| H01 | 0/5 · 0/5 |
| H02 | 5/5 · 5/5 |
| H03 | 5/5 · 5/5 |
| H04 | 3/5 · 3/5 |
| H05 | 5/5 · 5/5 |
| H06 | 5/5 · 4/5 |
| H07 | 5/5 · 5/5 |
| H08 | 0/5 · 0/5 |
| H09 | 5/5 · 5/5 |
| H10 | 5/5 · 5/5 |
| H11 | 3/5 · 4/5 |
| H12 | 5/5 · 5/5 |
| H13 | 5/5 · 5/5 |
| H14 | 3/5 · 1/5 |
| H15 | 5/5 · 5/5 |
| H16 | 5/5 · 5/5 |
| H17 | 3/5 · 5/5 |
| H18 | 5/5 · 5/5 |

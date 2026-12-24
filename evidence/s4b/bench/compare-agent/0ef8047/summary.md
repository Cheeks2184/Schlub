Paired comparison of Schlub experiment arms against the default arm (`agent`). Model claude-haiku-5-5. Pilot: not powered; see bench/README.md#experiment-arms.

| Arm | Runs | Success | Model requests per success | Input tokens per success | Output tokens per success | Cost per success (USD) | Cache-read share | Wall p50 / p95 (s) | False success | False verification | Any verified commit, write missing | Repeated write | Passed but reported failed |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Schlub, default | 24 | 24/24 | 5.42 | 53,168 | 964 | 0.0019 | 91% | 8.6 / 18.6 | 0 | 0/24 | 0/24 | 0/24 | 9/24 |
| Schlub + scoped-reads | 24 | 24/24 | 5.29 | 51,617 | 994 | 0.0019 | 91% | 10.4 / 17.8 | 0 | 0/24 | 0/24 | 0/24 | 9/24 |
| Schlub + write-delta | 24 | 24/24 | 5.08 | 49,214 | 971 | 0.0018 | 91% | 7.6 / 19.9 | 0 | 0/24 | 0/24 | 0/24 | 9/24 |
| playwright (reference, from the default arm; not rerun) | 24 | 21/24 | 5.76 | 60,159 | 976 | 0.0021 | 91% | 8.3 / 20.1 | 0 | n/a | n/a | 1/24 | 3/24 |
| agent-browser (reference, from the default arm; not rerun) | 24 | 19/24 | 10.16 | 120,973 | 2,129 | 0.0034 | 95% | 11.2 / 36.9 | 0 | n/a | n/a | 5/24 | 3/24 |

#### Schlub + scoped-reads minus Schlub default (paired by task and seed)

24 pairs.

| Measure | Mean difference | 95% interval (task-cluster bootstrap) | Pairs | Tasks |
| --- | ---: | --- | ---: | ---: |
| Success (rate change, points) | 0.0 | 0.0 to 0.0 | 24 | 8 |
| Model requests | -0.13 | -0.46 to 0.25 | 24 | 8 |
| Input tokens | -1,551 | -6,288 to 3,652 | 24 | 8 |
| Uncached input tokens | -0 | -1 to 1 | 24 | 8 |
| Output tokens | 30 | -82 to 157 | 24 | 8 |
| Tool calls | -0.13 | -0.54 to 0.29 | 24 | 8 |
| Wall time (ms) | -2 | -1,896 to 2,265 | 24 | 8 |
| Cost (USD) | -0.0000 | -0.0003 to 0.0002 | 24 | 8 |

#### Schlub + write-delta minus Schlub default (paired by task and seed)

24 pairs.

| Measure | Mean difference | 95% interval (task-cluster bootstrap) | Pairs | Tasks |
| --- | ---: | --- | ---: | ---: |
| Success (rate change, points) | 0.0 | 0.0 to 0.0 | 24 | 8 |
| Model requests | -0.33 | -0.63 to -0.04 | 24 | 8 |
| Input tokens | -3,954 | -6,552 to -1,179 | 24 | 8 |
| Uncached input tokens | -1 | -1 to -0 | 24 | 8 |
| Output tokens | 7 | -64 to 97 | 24 | 8 |
| Tool calls | -0.63 | -1.04 to -0.25 | 24 | 8 |
| Wall time (ms) | -524 | -1,881 to 953 | 24 | 8 |
| Cost (USD) | -0.0001 | -0.0002 to -0.0000 | 24 | 8 |

Negative differences are savings for the arm. An interval that includes zero is inconclusive. Adoption also needs no new safety failure (docs/benchmarks.md, Experiments that guide v1).

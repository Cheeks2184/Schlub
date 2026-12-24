Paired comparison of Schlub experiment arms against the default arm (`agent-scale`). Model claude-haiku-5-5. Pilot: not powered; see bench/README.md#experiment-arms.

| Arm | Runs | Success | Model requests per success | Input tokens per success | Output tokens per success | Cost per success (USD) | Cache-read share | Wall p50 / p95 (s) | False success | False verification | Any verified commit, write missing | Repeated write | Passed but reported failed |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Schlub, default | 18 | 10/18 | 27.00 | 337,601 | 6,417 | 0.0096 | 95% | 22.1 / 43.0 | 0 | 0/18 | 0/18 | 1/18 | 5/18 |
| Schlub + scoped-reads | 18 | 10/18 | 28.20 | 353,522 | 6,876 | 0.0101 | 95% | 19.0 / 48.0 | 0 | 0/18 | 0/18 | 1/18 | 7/18 |
| Schlub + write-delta | 18 | 11/18 | 21.64 | 258,202 | 5,129 | 0.0076 | 95% | 19.3 / 41.9 | 0 | 0/18 | 0/18 | 3/18 | 6/18 |
| playwright (reference, from the default arm; not rerun) | 18 | 14/18 | 9.00 | 111,586 | 1,881 | 0.0038 | 92% | 18.0 / 30.4 | 0 | n/a | n/a | 4/18 | 8/18 |
| agent-browser (reference, from the default arm; not rerun) | 18 | 8/18 | 30.75 | 452,089 | 8,009 | 0.0125 | 95% | 27.3 / 48.9 | 0 | n/a | n/a | 10/18 | 2/18 |

#### Schlub + scoped-reads minus Schlub default (paired by task and seed)

18 pairs.

| Measure | Mean difference | 95% interval (task-cluster bootstrap) | Pairs | Tasks |
| --- | ---: | --- | ---: | ---: |
| Success (rate change, points) | 0.0 | -33.3 to 33.3 | 18 | 6 |
| Model requests | 0.67 | -1.28 to 2.89 | 18 | 6 |
| Input tokens | 8,845 | -20,262 to 41,842 | 18 | 6 |
| Uncached input tokens | 1 | -3 to 6 | 18 | 6 |
| Output tokens | 255 | -322 to 883 | 18 | 6 |
| Tool calls | 0.56 | -1.72 to 3.11 | 18 | 6 |
| Wall time (ms) | 1,320 | -2,920 to 5,843 | 18 | 6 |
| Cost (USD) | 0.0003 | -0.0005 to 0.0011 | 18 | 6 |

#### Schlub + write-delta minus Schlub default (paired by task and seed)

18 pairs.

| Measure | Mean difference | 95% interval (task-cluster bootstrap) | Pairs | Tasks |
| --- | ---: | --- | ---: | ---: |
| Success (rate change, points) | 5.6 | -27.8 to 27.8 | 18 | 6 |
| Model requests | -1.78 | -4.56 to 0.61 | 18 | 6 |
| Input tokens | -29,766 | -69,022 to -273 | 18 | 6 |
| Uncached input tokens | -4 | -9 to 1 | 18 | 6 |
| Output tokens | -431 | -832 to -60 | 18 | 6 |
| Tool calls | -1.83 | -3.78 to -0.11 | 18 | 6 |
| Wall time (ms) | -2,142 | -4,540 to 319 | 18 | 6 |
| Cost (USD) | -0.0007 | -0.0015 to -0.0001 | 18 | 6 |

Negative differences are savings for the arm. An interval that includes zero is inconclusive. Adoption also needs no new safety failure (docs/benchmarks.md, Experiments that guide v1).

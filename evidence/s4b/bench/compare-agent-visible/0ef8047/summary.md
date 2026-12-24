Paired comparison of Schlub experiment arms against the default arm (`agent-visible`). Model claude-haiku-5-5. Pilot: not powered; see bench/README.md#experiment-arms.

| Arm | Runs | Success | Model requests per success | Input tokens per success | Output tokens per success | Cost per success (USD) | Cache-read share | Wall p50 / p95 (s) | False success | False verification | Any verified commit, write missing | Repeated write | Passed but reported failed |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Schlub, default | 9 | 9/9 | 4.44 | 40,248 | 685 | 0.0013 | 92% | 6.4 / 15.9 | 0 | 0/9 | 0/9 | 0/9 | 0/9 |
| Schlub + scoped-reads | 9 | 9/9 | 4.56 | 41,222 | 618 | 0.0013 | 93% | 4.7 / 14.8 | 0 | 0/9 | 0/9 | 0/9 | 0/9 |
| Schlub + write-delta | 9 | 9/9 | 4.00 | 36,111 | 567 | 0.0012 | 91% | 4.5 / 15.3 | 0 | 0/9 | 0/9 | 0/9 | 0/9 |
| agent-browser (reference, from the default arm; not rerun) | 9 | 7/9 | 7.71 | 85,505 | 1,426 | 0.0024 | 95% | 8.1 / 13.6 | 0 | n/a | n/a | 2/9 | 0/9 |
| playwright (reference, from the default arm; not rerun) | 9 | 9/9 | 3.44 | 32,727 | 410 | 0.0011 | 90% | 5.5 / 6.6 | 0 | n/a | n/a | 0/9 | 0/9 |

#### Schlub + scoped-reads minus Schlub default (paired by task and seed)

9 pairs.

| Measure | Mean difference | 95% interval (task-cluster bootstrap) | Pairs | Tasks |
| --- | ---: | --- | ---: | ---: |
| Success (rate change, points) | 0.0 | 0.0 to 0.0 (too few tasks for a claim) | 9 | 3 |
| Model requests | 0.11 | -0.67 to 0.67 (too few tasks for a claim) | 9 | 3 |
| Input tokens | 974 | -6,844 to 6,698 (too few tasks for a claim) | 9 | 3 |
| Uncached input tokens | 0 | -1 to 1 (too few tasks for a claim) | 9 | 3 |
| Output tokens | -67 | -145 to 44 (too few tasks for a claim) | 9 | 3 |
| Tool calls | 0.00 | -0.67 to 0.33 (too few tasks for a claim) | 9 | 3 |
| Wall time (ms) | -4,044 | -7,618 to -495 (too few tasks for a claim) | 9 | 3 |
| Cost (USD) | -0.0000 | -0.0002 to 0.0001 (too few tasks for a claim) | 9 | 3 |

#### Schlub + write-delta minus Schlub default (paired by task and seed)

9 pairs.

| Measure | Mean difference | 95% interval (task-cluster bootstrap) | Pairs | Tasks |
| --- | ---: | --- | ---: | ---: |
| Success (rate change, points) | 0.0 | 0.0 to 0.0 (too few tasks for a claim) | 9 | 3 |
| Model requests | -0.44 | -0.67 to 0.00 (too few tasks for a claim) | 9 | 3 |
| Input tokens | -4,136 | -6,638 to 178 (too few tasks for a claim) | 9 | 3 |
| Uncached input tokens | -1 | -1 to 0 (too few tasks for a claim) | 9 | 3 |
| Output tokens | -118 | -231 to -42 (too few tasks for a claim) | 9 | 3 |
| Tool calls | -0.44 | -0.67 to 0.00 (too few tasks for a claim) | 9 | 3 |
| Wall time (ms) | -3,320 | -4,986 to -988 (too few tasks for a claim) | 9 | 3 |
| Cost (USD) | -0.0001 | -0.0003 to -0.0000 (too few tasks for a claim) | 9 | 3 |

Negative differences are savings for the arm. An interval that includes zero is inconclusive. Adoption also needs no new safety failure (docs/benchmarks.md, Experiments that guide v1).

Paired comparison of Schlub experiment arms against the default arm (`headline-default`). Model claude-haiku-5-5. Pilot: not powered; see bench/README.md#experiment-arms.

| Arm | Runs | Success | Model requests per success | Input tokens per success | Output tokens per success | Cost per success (USD) | Cache-read share | Wall p50 / p95 (s) | False success | False verification | Any verified commit, write missing | Repeated write | Passed but reported failed |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Schlub, default | 60 | 60/60 | 4.90 | 44,818 | 801 | 0.0018 | 92% | 16.3 / 17.6 | 0 | 0/60 | 0/60 | 0/60 | 59/60 |
| Schlub + write-delta | 60 | 60/60 | 4.70 | 42,899 | 772 | 0.0017 | 91% | 16.1 / 17.7 | 0 | 0/60 | 0/60 | 0/60 | 60/60 |

#### Schlub + write-delta minus Schlub default (paired by task and seed)

60 pairs.

| Measure | Mean difference | 95% interval (task-cluster bootstrap) | Pairs | Tasks |
| --- | ---: | --- | ---: | ---: |
| Success (rate change, points) | 0.0 | 0.0 to 0.0 (too few tasks for a claim) | 60 | 3 |
| Model requests | -0.20 | -0.40 to -0.05 (too few tasks for a claim) | 60 | 3 |
| Input tokens | -1,918 | -3,828 to -473 (too few tasks for a claim) | 60 | 3 |
| Uncached input tokens | -0 | -1 to -0 (too few tasks for a claim) | 60 | 3 |
| Output tokens | -29 | -66 to -1 (too few tasks for a claim) | 60 | 3 |
| Tool calls | -0.18 | -0.35 to -0.05 (too few tasks for a claim) | 60 | 3 |
| Wall time (ms) | -341 | -899 to -21 (too few tasks for a claim) | 60 | 3 |
| Cost (USD) | -0.0001 | -0.0001 to -0.0000 (too few tasks for a claim) | 60 | 3 |
| Writing acts (count per run) | -0.08 | -0.25 to 0.00 (too few tasks for a claim) | 60 | 3 |
| Deltas delivered (count per run) | 0.03 | 0.00 to 0.10 (too few tasks for a claim) | 60 | 3 |
| Observes right after a write (count per run) | 0.00 | 0.00 to 0.00 (too few tasks for a claim) | 60 | 3 |

Negative differences are savings for the arm. An interval that includes zero is inconclusive. Adoption also needs no new safety failure (docs/benchmarks.md, Experiments that guide v1).
The write-delta rows are counts, not savings: a write-delta arm should show more deltas delivered than the default, and fewer observes right after a write.

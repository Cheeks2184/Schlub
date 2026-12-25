Paired comparison of Schlub experiment arms against the default arm (`scale-default`). Model claude-haiku-5-5. Pilot: not powered; see bench/README.md#experiment-arms.

| Arm | Runs | Success | Model requests per success | Input tokens per success | Output tokens per success | Cost per success (USD) | Cache-read share | Wall p50 / p95 (s) | False success | False verification | Any verified commit, write missing | Repeated write | Passed but reported failed |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Schlub, default | 40 | 38/40 | 17.74 | 217,345 | 4,296 | 0.0065 | 95% | 27.1 / 46.9 | 0 | 0/40 | 0/40 | 0/40 | 38/40 |
| Schlub + write-delta | 40 | 37/40 | 17.81 | 223,896 | 4,403 | 0.0067 | 95% | 29.6 / 47.9 | 0 | 0/40 | 0/40 | 1/40 | 37/40 |

#### Schlub + write-delta minus Schlub default (paired by task and seed)

40 pairs.

| Measure | Mean difference | 95% interval (task-cluster bootstrap) | Pairs | Tasks |
| --- | ---: | --- | ---: | ---: |
| Success (rate change, points) | -2.5 | -5.0 to 0.0 (too few tasks for a claim) | 40 | 2 |
| Model requests | -0.38 | -1.05 to 0.30 (too few tasks for a claim) | 40 | 2 |
| Input tokens | 627 | -14,321 to 15,574 (too few tasks for a claim) | 40 | 2 |
| Uncached input tokens | -1 | -2 to 1 (too few tasks for a claim) | 40 | 2 |
| Output tokens | -8 | -456 to 440 (too few tasks for a claim) | 40 | 2 |
| Tool calls | 0.08 | -1.35 to 1.50 (too few tasks for a claim) | 40 | 2 |
| Wall time (ms) | 1,330 | 458 to 2,202 (too few tasks for a claim) | 40 | 2 |
| Cost (USD) | -0.0000 | -0.0005 to 0.0005 (too few tasks for a claim) | 40 | 2 |
| Writing acts (count per run) | -0.05 | -0.25 to 0.15 (too few tasks for a claim) | 40 | 2 |
| Deltas delivered (count per run) | 0.08 | 0.00 to 0.15 (too few tasks for a claim) | 40 | 2 |
| Observes right after a write (count per run) | -0.05 | -0.20 to 0.10 (too few tasks for a claim) | 40 | 2 |

Negative differences are savings for the arm. An interval that includes zero is inconclusive. Adoption also needs no new safety failure (docs/benchmarks.md, Experiments that guide v1).
The write-delta rows are counts, not savings: a write-delta arm should show more deltas delivered than the default, and fewer observes right after a write.

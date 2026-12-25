Paired comparison of Schlub experiment arms against the default arm (`scale-main`). Model claude-haiku-5-5. Pilot: not powered; see bench/README.md#experiment-arms.

| Arm | Runs | Success | Model requests per success | Input tokens per success | Output tokens per success | Cost per success (USD) | Cache-read share | Wall p50 / p95 (s) | False success | False verification | Any verified commit, write missing | Repeated write | Passed but reported failed |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Schlub, default | 60 | 58/60 | 14.16 | 173,412 | 3,362 | 0.0054 | 95% | 22.8 / 46.8 | 0 | 0/60 | 0/60 | 0/60 | 38/60 |
| Schlub + ? | 60 | 57/60 | 9.23 | 97,651 | 1,862 | 0.0033 | 94% | 19.9 / 34.1 | 0 | 0/60 | 0/60 | 1/60 | 27/60 |

#### Schlub +  minus Schlub default (paired by task and seed)

Not compared: the arm has no Schlub experiment, so there is nothing to compare; the Schlub binaries differ (another commit or build): compare arms of one build only.

Negative differences are savings for the arm. An interval that includes zero is inconclusive. Adoption also needs no new safety failure (docs/benchmarks.md, Experiments that guide v1).
The write-delta rows are counts, not savings: a write-delta arm should show more deltas delivered than the default, and fewer observes right after a write.

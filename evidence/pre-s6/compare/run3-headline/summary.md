Paired comparison of Schlub experiment arms against the default arm (`headline-main`). Model claude-haiku-5-5. Pilot: not powered; see bench/README.md#experiment-arms.

| Arm | Runs | Success | Model requests per success | Input tokens per success | Output tokens per success | Cost per success (USD) | Cache-read share | Wall p50 / p95 (s) | False success | False verification | Any verified commit, write missing | Repeated write | Passed but reported failed |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Schlub, default | 40 | 40/40 | 5.53 | 53,667 | 1,015 | 0.0022 | 91% | 18.1 / 28.5 | 0 | 0/40 | 0/40 | 0/40 | 16/40 |
| Schlub + ? | 40 | 40/40 | 5.97 | 59,924 | 1,101 | 0.0022 | 92% | 21.8 / 35.5 | 0 | 0/40 | 0/40 | 0/40 | 14/40 |

#### Schlub +  minus Schlub default (paired by task and seed)

Not compared: the arm has no Schlub experiment, so there is nothing to compare; the Schlub binaries differ (another commit or build): compare arms of one build only; the fixture binaries differ.

Negative differences are savings for the arm. An interval that includes zero is inconclusive. Adoption also needs no new safety failure (docs/benchmarks.md, Experiments that guide v1).
The write-delta rows are counts, not savings: a write-delta arm should show more deltas delivered than the default, and fewer observes right after a write.

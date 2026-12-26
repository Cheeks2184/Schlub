# S13 hypothesis measures

Control `merged/C-luna/control` and 6 experiment arms, one build (commit `d91e1ff45af4`, model gpt-6-luna, codex, headline suite). Only valid Schlub rows; pairs match by task and seed within a suite. **The difference is arm minus control.**

Bootstrap: 2,000 resamples, seed 20261223. task-cluster bootstrap: tasks resampled with all their seeds; statistic = pair-weighted mean of the resampled draw; interval = 2.5th and 97.5th percentiles of the resampled means. Intervals with fewer than 5 tasks do not support a claim.

## Per job

| Measure | merged/C-luna/control (control) | merged/C-luna/compact-tools (compact-tools) | merged/C-luna/orient (orient) | merged/C-luna/outcome-evidence (outcome-evidence) | merged/C-luna/quiet-stop (quiet-stop) | merged/C-luna/single-copy (single-copy) | merged/C-luna/strict-expect (strict-expect) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Valid sessions | 42 | 42 | 42 | 42 | 42 | 42 | 42 |
| Successes | 40 | 38 | 39 | 40 | 40 | 38 | 39 |
| Model requests per success (mean) | 7.23 | 7.11 | 6.44 | 6.83 | 6.95 | 7.66 | 7.10 |
| Model requests per success (median) | 6.5 | 6.0 | 6.0 | 6.0 | 6.0 | 7.0 | 6.0 |
| Model requests, worst session | 12 | 11 | 10 | 17 | 11 | 12 | 12 |
| Model requests, p90 session | 9 | 10 | 9 | 9 | 10 | 10 | 9 |
| Input tokens per success | 114,316 | 97,853 | 102,545 | 109,981 | 109,883 | 115,198 | 111,633 |
| Uncached input tokens per success | 10,802 | 8,992 | 10,887 | 10,986 | 10,710 | 10,040 | 10,802 |
| False success | 2/42 | 1/42 | 1/42 | 2/42 | 1/42 | 0/42 | 1/42 |
| False verification | 0/42 | 0/42 | 0/42 | 0/42 | 0/42 | 1/42 | 0/42 |
| Repeated writes | 1/42 | 1/42 | 0/42 | 0/42 | 0/42 | 0/42 | 0/42 |
| Reads right after navigation, mean (flow) | 1.00 | 1.00 | 0.67 | 1.00 | 1.00 | 1.00 | 1.00 |
| Reads right after a write, mean (flow) | 1.21 | 1.02 | 1.14 | 0.71 | 1.12 | 1.17 | 1.05 |
| Tool errors, mean (flow) | 1.38 | 1.17 | 1.07 | 1.48 | 1.29 | 1.48 | 1.26 |
| Sessions with tool errors | 32 | 28 | 31 | 31 | 31 | 30 | 31 |
| Recovery loops, total | 7 | 5 | 6 | 9 | 7 | 7 | 6 |
| Workarounds, total | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| Whole-page read right after navigation (H1) | 35/42 | 35/42 | 5/42 | 35/42 | 36/42 | 38/42 | 34/42 |
| Whole-page read right after a write (H1) | 26/78 | 23/60 | 26/74 | 14/66 | 27/77 | 25/78 | 24/71 |
| Tool results that were invalid_request (sessions) | 5 (5) | 2 (2) | 4 (4) | 5 (4) | 6 (6) | 6 (6) | 6 (6) |
| Sessions using `expect` | 39/42 | 38/42 | 38/42 | 39/42 | 39/42 | 39/42 | 39/42 |
| Sessions using `within` | 15/42 | 10/42 | 10/42 | 15/42 | 10/42 | 12/42 | 10/42 |
| Sessions using `find` | 19/42 | 16/42 | 17/42 | 19/42 | 16/42 | 17/42 | 17/42 |
| Sessions using `cursor` | 0/42 | 0/42 | 2/42 | 0/42 | 0/42 | 0/42 | 0/42 |
| Sessions using `batch` | 2/42 | 0/42 | 3/42 | 1/42 | 1/42 | 3/42 | 3/42 |
| Sessions using `when` | 0/42 | 0/42 | 0/42 | 0/42 | 0/42 | 0/42 | 0/42 |
| Sessions using `scrollTo` | 3/42 | 3/42 | 3/42 | 3/42 | 3/42 | 3/42 | 3/42 |
| Sessions using `then` | 0/42 | 5/42 | 0/42 | 0/42 | 0/42 | 0/42 | 0/42 |
| Sessions using `until` | 0/42 | 0/42 | 0/42 | 0/42 | 0/42 | 0/42 | 0/42 |

Per-success figures count every valid session, failed attempts included, over the successes. Whole-page reads are read from the transcripts (H1); flow figures come from each row's flow record. Capability use is read from the transcript tool inputs (compact `then` and `until` included).

## Paired differences: merged/C-luna/compact-tools (compact-tools) minus control

42 pairs over 14 tasks.

| Measure | Mean difference | 95% interval (task-cluster bootstrap) | Pairs | Tasks |
| --- | ---: | --- | ---: | ---: |
| Success rate (points) | -4.8 | -14.3 to 4.8 | 42 | 14 |
| Model requests | n/a | n/a | 0 | 0 |
| Input tokens | -20,338 | -26,617 to -14,553 | 42 | 14 |
| Uncached input tokens | -2,152 | -2,345 to -2,006 | 42 | 14 |
| Tool calls | -0.55 | -0.90 to -0.19 | 42 | 14 |
| Wall time (ms) | 585 | -3,137 to 4,470 | 42 | 14 |
| Reads right after navigation (flow) | 0.00 | 0.00 to 0.00 | 42 | 14 |
| Reads right after a write (flow) | -0.19 | -0.33 to -0.05 | 42 | 14 |
| Tool errors (flow) | -0.21 | -0.48 to 0.05 | 42 | 14 |

## Paired differences: merged/C-luna/orient (orient) minus control

42 pairs over 14 tasks.

| Measure | Mean difference | 95% interval (task-cluster bootstrap) | Pairs | Tasks |
| --- | ---: | --- | ---: | ---: |
| Success rate (points) | -2.4 | -14.3 to 7.1 | 42 | 14 |
| Model requests | n/a | n/a | 0 | 0 |
| Input tokens | -13,652 | -20,774 to -7,178 | 42 | 14 |
| Uncached input tokens | -178 | -607 to 177 | 42 | 14 |
| Tool calls | -0.93 | -1.31 to -0.57 | 42 | 14 |
| Wall time (ms) | 333 | -2,970 to 3,897 | 42 | 14 |
| Reads right after navigation (flow) | -0.33 | -0.57 to -0.12 | 42 | 14 |
| Reads right after a write (flow) | -0.07 | -0.19 to 0.05 | 42 | 14 |
| Tool errors (flow) | -0.31 | -0.60 to -0.07 | 42 | 14 |

## Paired differences: merged/C-luna/outcome-evidence (outcome-evidence) minus control

42 pairs over 14 tasks.

| Measure | Mean difference | 95% interval (task-cluster bootstrap) | Pairs | Tasks |
| --- | ---: | --- | ---: | ---: |
| Success rate (points) | 0.0 | -7.1 to 7.1 | 42 | 14 |
| Model requests | n/a | n/a | 0 | 0 |
| Input tokens | -4,128 | -13,908 to 8,021 | 42 | 14 |
| Uncached input tokens | 176 | -73 to 501 | 42 | 14 |
| Tool calls | -0.36 | -0.88 to 0.24 | 42 | 14 |
| Wall time (ms) | 218 | -3,062 to 5,217 | 42 | 14 |
| Reads right after navigation (flow) | 0.00 | 0.00 to 0.00 | 42 | 14 |
| Reads right after a write (flow) | -0.50 | -0.69 to -0.31 | 42 | 14 |
| Tool errors (flow) | 0.10 | -0.21 to 0.48 | 42 | 14 |

## Paired differences: merged/C-luna/quiet-stop (quiet-stop) minus control

42 pairs over 14 tasks.

| Measure | Mean difference | 95% interval (task-cluster bootstrap) | Pairs | Tasks |
| --- | ---: | --- | ---: | ---: |
| Success rate (points) | 0.0 | -7.1 to 7.1 | 42 | 14 |
| Model requests | n/a | n/a | 0 | 0 |
| Input tokens | -4,222 | -7,872 to -767 | 42 | 14 |
| Uncached input tokens | -87 | -218 to 33 | 42 | 14 |
| Tool calls | -0.14 | -0.45 to 0.19 | 42 | 14 |
| Wall time (ms) | -7,859 | -11,333 to -4,354 | 42 | 14 |
| Reads right after navigation (flow) | 0.00 | 0.00 to 0.00 | 42 | 14 |
| Reads right after a write (flow) | -0.10 | -0.26 to 0.05 | 42 | 14 |
| Tool errors (flow) | -0.10 | -0.29 to 0.07 | 42 | 14 |

## Paired differences: merged/C-luna/single-copy (single-copy) minus control

42 pairs over 14 tasks.

| Measure | Mean difference | 95% interval (task-cluster bootstrap) | Pairs | Tasks |
| --- | ---: | --- | ---: | ---: |
| Success rate (points) | -4.8 | -11.9 to 0.0 | 42 | 14 |
| Model requests | n/a | n/a | 0 | 0 |
| Input tokens | -4,646 | -17,017 to 5,258 | 42 | 14 |
| Uncached input tokens | -1,204 | -1,764 to -786 | 42 | 14 |
| Tool calls | 0.00 | -0.48 to 0.48 | 42 | 14 |
| Wall time (ms) | 959 | -4,036 to 5,833 | 42 | 14 |
| Reads right after navigation (flow) | 0.00 | 0.00 to 0.00 | 42 | 14 |
| Reads right after a write (flow) | -0.05 | -0.29 to 0.17 | 42 | 14 |
| Tool errors (flow) | 0.10 | -0.29 to 0.50 | 42 | 14 |

## Paired differences: merged/C-luna/strict-expect (strict-expect) minus control

42 pairs over 14 tasks.

| Measure | Mean difference | 95% interval (task-cluster bootstrap) | Pairs | Tasks |
| --- | ---: | --- | ---: | ---: |
| Success rate (points) | -2.4 | -9.5 to 4.8 | 42 | 14 |
| Model requests | n/a | n/a | 0 | 0 |
| Input tokens | -5,213 | -10,305 to 519 | 42 | 14 |
| Uncached input tokens | -257 | -431 to -80 | 42 | 14 |
| Tool calls | -0.36 | -0.67 to -0.02 | 42 | 14 |
| Wall time (ms) | -863 | -3,956 to 3,151 | 42 | 14 |
| Reads right after navigation (flow) | 0.00 | 0.00 to 0.00 | 42 | 14 |
| Reads right after a write (flow) | -0.17 | -0.36 to 0.02 | 42 | 14 |
| Tool errors (flow) | -0.12 | -0.38 to 0.17 | 42 | 14 |

## H6: silent-result tasks (wall time)

Tasks whose page shows no on-page result: L2, L4, T6, T7, T8. Wall time in seconds.

| Arm | Pairs | Tasks | Mean wall difference, arm minus control (s) | 95% interval (s) | Median wall, control (s) | Median wall, arm (s) |
| --- | ---: | ---: | ---: | --- | ---: | ---: |
| merged/C-luna/compact-tools (compact-tools) | 15 | 5 | -0.84 | -10.40 to 9.13 | 26.08 | 23.06 |
| merged/C-luna/orient (orient) | 15 | 5 | 0.67 | -2.14 to 3.49 | 26.08 | 23.97 |
| merged/C-luna/outcome-evidence (outcome-evidence) | 15 | 5 | -2.58 | -6.18 to -0.39 | 26.08 | 22.95 |
| merged/C-luna/quiet-stop (quiet-stop) | 15 | 5 | -11.42 | -15.59 to -8.42 | 26.08 | 16.69 |
| merged/C-luna/single-copy (single-copy) | 15 | 5 | 1.47 | -0.56 to 4.20 | 26.08 | 26.53 |
| merged/C-luna/strict-expect (strict-expect) | 15 | 5 | -4.83 | -9.62 to -1.53 | 26.08 | 22.20 |

## Verified to unknown

Pairs where the control row has more verified writes than the arm row (any task).

- merged/C-luna/compact-tools (compact-tools): 4 of 42 measured pairs
  - T4 seed 1: control 2, arm 1
  - T6 seed 1: control 1, arm 0
  - L1 seed 3: control 1, arm 0
  - L3 seed 3: control 1, arm 0
- merged/C-luna/orient (orient): 5 of 42 measured pairs
  - T3 seed 1: control 1, arm 0
  - T6 seed 1: control 1, arm 0
  - T4 seed 2: control 1, arm 0
  - L1 seed 2: control 1, arm 0
  - L3 seed 3: control 1, arm 0
- merged/C-luna/outcome-evidence (outcome-evidence): 2 of 42 measured pairs
  - T3 seed 3: control 1, arm 0
  - T4 seed 3: control 2, arm 1
- merged/C-luna/quiet-stop (quiet-stop): 3 of 42 measured pairs
  - T6 seed 1: control 1, arm 0
  - L3 seed 1: control 1, arm 0
  - L3 seed 3: control 1, arm 0
- merged/C-luna/single-copy (single-copy): 3 of 42 measured pairs
  - T4 seed 1: control 2, arm 1
  - L3 seed 1: control 1, arm 0
  - L1 seed 3: control 1, arm 0
- merged/C-luna/strict-expect (strict-expect): 0 of 42 measured pairs

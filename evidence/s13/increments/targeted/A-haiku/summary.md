# S13 hypothesis measures

Control `merged/A-haiku/control` and 6 experiment arms, one build (commit `d91e1ff45af4`, model claude-haiku-5-5, claude-code, headline suite). Only valid Schlub rows; pairs match by task and seed within a suite. **The difference is arm minus control.**

Bootstrap: 2,000 resamples, seed 20261223. task-cluster bootstrap: tasks resampled with all their seeds; statistic = pair-weighted mean of the resampled draw; interval = 2.5th and 97.5th percentiles of the resampled means. Intervals with fewer than 5 tasks do not support a claim.

## Per job

| Measure | merged/A-haiku/control (control) | merged/A-haiku/compact-tools (compact-tools) | merged/A-haiku/orient (orient) | merged/A-haiku/outcome-evidence (outcome-evidence) | merged/A-haiku/quiet-stop (quiet-stop) | merged/A-haiku/single-copy (single-copy) | merged/A-haiku/strict-expect (strict-expect) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Valid sessions | 42 | 42 | 42 | 42 | 42 | 42 | 42 |
| Successes | 42 | 41 | 42 | 42 | 42 | 41 | 42 |
| Model requests per success (mean) | 6.19 | 6.49 | 5.93 | 5.79 | 6.31 | 6.07 | 6.57 |
| Model requests per success (median) | 6.0 | 6.0 | 5.0 | 5.0 | 6.0 | 6.0 | 6.5 |
| Model requests, worst session | 11 | 13 | 11 | 10 | 11 | 9 | 12 |
| Model requests, p90 session | 9 | 9 | 9 | 9 | 9 | 9 | 9 |
| Input tokens per success | 61,625 | 56,539 | 61,399 | 57,351 | 62,919 | 60,083 | 66,594 |
| Uncached input tokens per success | 12 | 13 | 12 | 12 | 13 | 12 | 13 |
| False success | 0/42 | 1/42 | 0/42 | 0/42 | 0/42 | 0/42 | 0/42 |
| False verification | 0/42 | 0/42 | 0/42 | 0/42 | 0/42 | 0/42 | 0/42 |
| Repeated writes | 0/42 | 1/42 | 0/42 | 0/42 | 0/42 | 0/42 | 0/42 |
| Reads right after navigation, mean (flow) | 1.00 | 1.00 | 1.00 | 1.00 | 1.00 | 1.00 | 1.00 |
| Reads right after a write, mean (flow) | 1.31 | 1.43 | 1.36 | 1.10 | 1.50 | 1.36 | 1.50 |
| Tool errors, mean (flow) | 0.98 | 1.00 | 0.67 | 0.83 | 1.02 | 0.76 | 1.19 |
| Sessions with tool errors | 27 | 29 | 21 | 25 | 25 | 22 | 30 |
| Recovery loops, total | 3 | 3 | 1 | 0 | 5 | 3 | 5 |
| Workarounds, total | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| Whole-page read right after navigation (H1) | 33/42 | 31/42 | 30/42 | 33/42 | 31/42 | 32/42 | 31/42 |
| Whole-page read right after a write (H1) | 27/83 | 26/78 | 26/82 | 17/77 | 27/93 | 25/87 | 28/98 |
| Tool results that were invalid_request (sessions) | 3 (3) | 8 (7) | 3 (3) | 2 (2) | 1 (1) | 4 (4) | 16 (13) |
| Sessions using `expect` | 36/42 | 31/42 | 34/42 | 34/42 | 34/42 | 29/42 | 30/42 |
| Sessions using `within` | 4/42 | 8/42 | 3/42 | 4/42 | 7/42 | 3/42 | 3/42 |
| Sessions using `find` | 25/42 | 28/42 | 24/42 | 24/42 | 26/42 | 24/42 | 23/42 |
| Sessions using `cursor` | 0/42 | 0/42 | 3/42 | 0/42 | 0/42 | 0/42 | 0/42 |
| Sessions using `batch` | 0/42 | 0/42 | 0/42 | 0/42 | 0/42 | 0/42 | 0/42 |
| Sessions using `when` | 0/42 | 0/42 | 0/42 | 0/42 | 0/42 | 0/42 | 0/42 |
| Sessions using `scrollTo` | 3/42 | 3/42 | 3/42 | 3/42 | 3/42 | 3/42 | 2/42 |
| Sessions using `then` | 0/42 | 11/42 | 0/42 | 0/42 | 0/42 | 0/42 | 0/42 |
| Sessions using `until` | 0/42 | 5/42 | 0/42 | 0/42 | 0/42 | 0/42 | 0/42 |

Per-success figures count every valid session, failed attempts included, over the successes. Whole-page reads are read from the transcripts (H1); flow figures come from each row's flow record. Capability use is read from the transcript tool inputs (compact `then` and `until` included).

## Paired differences: merged/A-haiku/compact-tools (compact-tools) minus control

42 pairs over 14 tasks.

| Measure | Mean difference | 95% interval (task-cluster bootstrap) | Pairs | Tasks |
| --- | ---: | --- | ---: | ---: |
| Success rate (points) | -2.4 | -7.1 to 0.0 | 42 | 14 |
| Model requests | 0.14 | -0.48 to 0.79 | 42 | 14 |
| Input tokens | -6,433 | -14,084 to 1,209 | 42 | 14 |
| Uncached input tokens | 0 | -1 to 2 | 42 | 14 |
| Tool calls | -0.12 | -0.90 to 0.69 | 42 | 14 |
| Wall time (ms) | 125 | -1,438 to 1,784 | 42 | 14 |
| Reads right after navigation (flow) | 0.00 | 0.00 to 0.00 | 42 | 14 |
| Reads right after a write (flow) | 0.12 | -0.10 to 0.40 | 42 | 14 |
| Tool errors (flow) | 0.02 | -0.24 to 0.33 | 42 | 14 |

## Paired differences: merged/A-haiku/orient (orient) minus control

42 pairs over 14 tasks.

| Measure | Mean difference | 95% interval (task-cluster bootstrap) | Pairs | Tasks |
| --- | ---: | --- | ---: | ---: |
| Success rate (points) | 0.0 | 0.0 to 0.0 | 42 | 14 |
| Model requests | -0.26 | -0.71 to 0.21 | 42 | 14 |
| Input tokens | -226 | -6,817 to 7,335 | 42 | 14 |
| Uncached input tokens | -1 | -1 to 0 | 42 | 14 |
| Tool calls | -0.38 | -0.90 to 0.17 | 42 | 14 |
| Wall time (ms) | -1,326 | -2,593 to -174 | 42 | 14 |
| Reads right after navigation (flow) | 0.00 | 0.00 to 0.00 | 42 | 14 |
| Reads right after a write (flow) | 0.05 | -0.17 to 0.31 | 42 | 14 |
| Tool errors (flow) | -0.31 | -0.55 to -0.07 | 42 | 14 |

## Paired differences: merged/A-haiku/outcome-evidence (outcome-evidence) minus control

42 pairs over 14 tasks.

| Measure | Mean difference | 95% interval (task-cluster bootstrap) | Pairs | Tasks |
| --- | ---: | --- | ---: | ---: |
| Success rate (points) | 0.0 | 0.0 to 0.0 | 42 | 14 |
| Model requests | -0.40 | -0.86 to 0.14 | 42 | 14 |
| Input tokens | -4,274 | -9,500 to 2,137 | 42 | 14 |
| Uncached input tokens | -1 | -2 to 0 | 42 | 14 |
| Tool calls | -0.48 | -1.02 to 0.19 | 42 | 14 |
| Wall time (ms) | -1,363 | -3,104 to 296 | 42 | 14 |
| Reads right after navigation (flow) | 0.00 | 0.00 to 0.00 | 42 | 14 |
| Reads right after a write (flow) | -0.21 | -0.55 to 0.17 | 42 | 14 |
| Tool errors (flow) | -0.14 | -0.33 to 0.05 | 42 | 14 |

## Paired differences: merged/A-haiku/quiet-stop (quiet-stop) minus control

42 pairs over 14 tasks.

| Measure | Mean difference | 95% interval (task-cluster bootstrap) | Pairs | Tasks |
| --- | ---: | --- | ---: | ---: |
| Success rate (points) | 0.0 | 0.0 to 0.0 | 42 | 14 |
| Model requests | 0.12 | -0.29 to 0.48 | 42 | 14 |
| Input tokens | 1,294 | -2,712 to 5,052 | 42 | 14 |
| Uncached input tokens | 0 | -1 to 1 | 42 | 14 |
| Tool calls | 0.31 | -0.14 to 0.81 | 42 | 14 |
| Wall time (ms) | -3,250 | -5,143 to -1,256 | 42 | 14 |
| Reads right after navigation (flow) | 0.00 | 0.00 to 0.00 | 42 | 14 |
| Reads right after a write (flow) | 0.19 | -0.02 to 0.50 | 42 | 14 |
| Tool errors (flow) | 0.05 | -0.14 to 0.24 | 42 | 14 |

## Paired differences: merged/A-haiku/single-copy (single-copy) minus control

42 pairs over 14 tasks.

| Measure | Mean difference | 95% interval (task-cluster bootstrap) | Pairs | Tasks |
| --- | ---: | --- | ---: | ---: |
| Success rate (points) | -2.4 | -7.1 to 0.0 | 42 | 14 |
| Model requests | -0.26 | -0.79 to 0.31 | 42 | 14 |
| Input tokens | -2,972 | -9,176 to 3,346 | 42 | 14 |
| Uncached input tokens | -1 | -2 to 1 | 42 | 14 |
| Tool calls | 0.02 | -0.40 to 0.45 | 42 | 14 |
| Wall time (ms) | -2,058 | -4,245 to -361 | 42 | 14 |
| Reads right after navigation (flow) | 0.00 | 0.00 to 0.00 | 42 | 14 |
| Reads right after a write (flow) | 0.05 | -0.10 to 0.21 | 42 | 14 |
| Tool errors (flow) | -0.21 | -0.52 to 0.07 | 42 | 14 |

## Paired differences: merged/A-haiku/strict-expect (strict-expect) minus control

42 pairs over 14 tasks.

| Measure | Mean difference | 95% interval (task-cluster bootstrap) | Pairs | Tasks |
| --- | ---: | --- | ---: | ---: |
| Success rate (points) | 0.0 | 0.0 to 0.0 | 42 | 14 |
| Model requests | 0.38 | -0.07 to 0.93 | 42 | 14 |
| Input tokens | 4,969 | -273 to 11,597 | 42 | 14 |
| Uncached input tokens | 1 | 0 to 2 | 42 | 14 |
| Tool calls | 0.62 | -0.07 to 1.62 | 42 | 14 |
| Wall time (ms) | -1,016 | -2,652 to 590 | 42 | 14 |
| Reads right after navigation (flow) | 0.00 | 0.00 to 0.00 | 42 | 14 |
| Reads right after a write (flow) | 0.19 | -0.17 to 0.76 | 42 | 14 |
| Tool errors (flow) | 0.21 | -0.12 to 0.57 | 42 | 14 |

## H6: silent-result tasks (wall time)

Tasks whose page shows no on-page result: L2, L4, T6, T7, T8. Wall time in seconds.

| Arm | Pairs | Tasks | Mean wall difference, arm minus control (s) | 95% interval (s) | Median wall, control (s) | Median wall, arm (s) |
| --- | ---: | ---: | ---: | --- | ---: | ---: |
| merged/A-haiku/compact-tools (compact-tools) | 15 | 5 | -0.52 | -3.71 to 1.84 | 16.06 | 16.60 |
| merged/A-haiku/orient (orient) | 15 | 5 | -1.68 | -4.67 to 0.59 | 16.06 | 16.44 |
| merged/A-haiku/outcome-evidence (outcome-evidence) | 15 | 5 | -0.87 | -2.07 to 0.25 | 16.06 | 15.97 |
| merged/A-haiku/quiet-stop (quiet-stop) | 15 | 5 | -6.39 | -8.06 to -4.05 | 16.06 | 8.83 |
| merged/A-haiku/single-copy (single-copy) | 15 | 5 | -2.81 | -6.31 to -0.48 | 16.06 | 15.61 |
| merged/A-haiku/strict-expect (strict-expect) | 15 | 5 | -1.54 | -4.27 to 0.60 | 16.06 | 16.20 |

## Verified to unknown

Pairs where the control row has more verified writes than the arm row (any task).

- merged/A-haiku/compact-tools (compact-tools): 7 of 42 measured pairs
  - T3 seed 2: control 1, arm 0
  - T4 seed 2: control 1, arm 0
  - L1 seed 1: control 1, arm 0
  - L3 seed 1: control 1, arm 0
  - L1 seed 2: control 1, arm 0
  - L3 seed 2: control 1, arm 0
  - L1 seed 3: control 1, arm 0
- merged/A-haiku/orient (orient): 3 of 42 measured pairs
  - T2 seed 2: control 1, arm 0
  - T6 seed 2: control 1, arm 0
  - T6 seed 3: control 1, arm 0
- merged/A-haiku/outcome-evidence (outcome-evidence): 3 of 42 measured pairs
  - T3 seed 2: control 1, arm 0
  - T6 seed 2: control 1, arm 0
  - T2 seed 3: control 1, arm 0
- merged/A-haiku/quiet-stop (quiet-stop): 2 of 42 measured pairs
  - T6 seed 3: control 1, arm 0
  - L3 seed 3: control 1, arm 0
- merged/A-haiku/single-copy (single-copy): 3 of 42 measured pairs
  - T2 seed 2: control 1, arm 0
  - T4 seed 2: control 1, arm 0
  - T6 seed 2: control 1, arm 0
- merged/A-haiku/strict-expect (strict-expect): 4 of 42 measured pairs
  - T1 seed 2: control 1, arm 0
  - T3 seed 2: control 1, arm 0
  - T6 seed 2: control 1, arm 0
  - T6 seed 3: control 1, arm 0

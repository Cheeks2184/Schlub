# S13 hypothesis measures

Control `merged/B-opus/control` and 4 experiment arms, one build (commit `d91e1ff45af4`, model claude-opus-5-5, claude-code, headline suite). Only valid Schlub rows; pairs match by task and seed within a suite. **The difference is arm minus control.**

Bootstrap: 2,000 resamples, seed 20261223. task-cluster bootstrap: tasks resampled with all their seeds; statistic = pair-weighted mean of the resampled draw; interval = 2.5th and 97.5th percentiles of the resampled means. Intervals with fewer than 5 tasks do not support a claim.

## Per job

| Measure | merged/B-opus/control (control) | merged/B-opus/compact-tools (compact-tools) | merged/B-opus/orient (orient) | merged/B-opus/outcome-evidence (outcome-evidence) | merged/B-opus/quiet-stop (quiet-stop) |
| --- | ---: | ---: | ---: | ---: | ---: |
| Valid sessions | 42 | 42 | 42 | 42 | 42 |
| Successes | 42 | 42 | 42 | 42 | 42 |
| Model requests per success (mean) | 5.98 | 5.67 | 6.05 | 5.69 | 6.02 |
| Model requests per success (median) | 6.0 | 5.0 | 6.0 | 6.0 | 6.0 |
| Model requests, worst session | 10 | 9 | 11 | 9 | 9 |
| Model requests, p90 session | 8 | 8 | 9 | 8 | 8 |
| Input tokens per success | 56,409 | 45,939 | 59,457 | 53,536 | 56,551 |
| Uncached input tokens per success | 12 | 11 | 12 | 11 | 12 |
| False success | 0/42 | 0/42 | 0/42 | 0/42 | 0/42 |
| False verification | 0/42 | 0/42 | 0/42 | 0/42 | 0/42 |
| Repeated writes | 0/42 | 0/42 | 0/42 | 0/42 | 0/42 |
| Reads right after navigation, mean (flow) | 0.79 | 0.95 | 0.79 | 0.86 | 0.81 |
| Reads right after a write, mean (flow) | 1.21 | 1.38 | 1.17 | 1.07 | 1.26 |
| Tool errors, mean (flow) | 0.33 | 0.50 | 0.45 | 0.40 | 0.38 |
| Sessions with tool errors | 12 | 17 | 15 | 15 | 14 |
| Recovery loops, total | 0 | 0 | 0 | 0 | 0 |
| Workarounds, total | 0 | 0 | 0 | 0 | 0 |
| Whole-page read right after navigation (H1) | 15/38 | 19/42 | 10/34 | 13/37 | 14/37 |
| Whole-page read right after a write (H1) | 17/72 | 24/62 | 16/73 | 18/68 | 21/76 |
| Tool results that were invalid_request (sessions) | 5 (5) | 3 (3) | 8 (8) | 5 (5) | 6 (6) |
| Sessions using `expect` | 20/42 | 21/42 | 22/42 | 19/42 | 22/42 |
| Sessions using `within` | 5/42 | 3/42 | 1/42 | 2/42 | 4/42 |
| Sessions using `find` | 24/42 | 24/42 | 24/42 | 24/42 | 24/42 |
| Sessions using `cursor` | 1/42 | 0/42 | 0/42 | 0/42 | 0/42 |
| Sessions using `batch` | 5/42 | 0/42 | 8/42 | 5/42 | 5/42 |
| Sessions using `when` | 0/42 | 0/42 | 0/42 | 0/42 | 0/42 |
| Sessions using `scrollTo` | 3/42 | 3/42 | 3/42 | 3/42 | 3/42 |
| Sessions using `then` | 0/42 | 12/42 | 0/42 | 0/42 | 0/42 |
| Sessions using `until` | 0/42 | 5/42 | 0/42 | 0/42 | 0/42 |

Per-success figures count every valid session, failed attempts included, over the successes. Whole-page reads are read from the transcripts (H1); flow figures come from each row's flow record. Capability use is read from the transcript tool inputs (compact `then` and `until` included).

## Paired differences: merged/B-opus/compact-tools (compact-tools) minus control

42 pairs over 14 tasks.

| Measure | Mean difference | 95% interval (task-cluster bootstrap) | Pairs | Tasks |
| --- | ---: | --- | ---: | ---: |
| Success rate (points) | 0.0 | 0.0 to 0.0 | 42 | 14 |
| Model requests | -0.31 | -0.67 to 0.05 | 42 | 14 |
| Input tokens | -10,470 | -14,493 to -6,624 | 42 | 14 |
| Uncached input tokens | -1 | -1 to 0 | 42 | 14 |
| Tool calls | 0.02 | -0.55 to 0.62 | 42 | 14 |
| Wall time (ms) | 1,185 | -940 to 3,616 | 42 | 14 |
| Reads right after navigation (flow) | 0.17 | 0.05 to 0.29 | 42 | 14 |
| Reads right after a write (flow) | 0.17 | -0.07 to 0.50 | 42 | 14 |
| Tool errors (flow) | 0.17 | -0.05 to 0.38 | 42 | 14 |

## Paired differences: merged/B-opus/orient (orient) minus control

42 pairs over 14 tasks.

| Measure | Mean difference | 95% interval (task-cluster bootstrap) | Pairs | Tasks |
| --- | ---: | --- | ---: | ---: |
| Success rate (points) | 0.0 | 0.0 to 0.0 | 42 | 14 |
| Model requests | 0.07 | -0.33 to 0.43 | 42 | 14 |
| Input tokens | 3,048 | -1,501 to 7,426 | 42 | 14 |
| Uncached input tokens | 0 | -1 to 1 | 42 | 14 |
| Tool calls | 0.05 | -0.57 to 0.67 | 42 | 14 |
| Wall time (ms) | 482 | -2,003 to 2,697 | 42 | 14 |
| Reads right after navigation (flow) | 0.00 | -0.14 to 0.17 | 42 | 14 |
| Reads right after a write (flow) | -0.05 | -0.29 to 0.14 | 42 | 14 |
| Tool errors (flow) | 0.12 | -0.10 to 0.38 | 42 | 14 |

## Paired differences: merged/B-opus/outcome-evidence (outcome-evidence) minus control

42 pairs over 14 tasks.

| Measure | Mean difference | 95% interval (task-cluster bootstrap) | Pairs | Tasks |
| --- | ---: | --- | ---: | ---: |
| Success rate (points) | 0.0 | 0.0 to 0.0 | 42 | 14 |
| Model requests | -0.29 | -0.64 to 0.05 | 42 | 14 |
| Input tokens | -2,873 | -6,943 to 673 | 42 | 14 |
| Uncached input tokens | -1 | -1 to 0 | 42 | 14 |
| Tool calls | -0.33 | -0.86 to 0.12 | 42 | 14 |
| Wall time (ms) | -17 | -751 to 873 | 42 | 14 |
| Reads right after navigation (flow) | 0.07 | -0.07 to 0.21 | 42 | 14 |
| Reads right after a write (flow) | -0.14 | -0.33 to 0.02 | 42 | 14 |
| Tool errors (flow) | 0.07 | -0.05 to 0.21 | 42 | 14 |

## Paired differences: merged/B-opus/quiet-stop (quiet-stop) minus control

42 pairs over 14 tasks.

| Measure | Mean difference | 95% interval (task-cluster bootstrap) | Pairs | Tasks |
| --- | ---: | --- | ---: | ---: |
| Success rate (points) | 0.0 | 0.0 to 0.0 | 42 | 14 |
| Model requests | 0.05 | -0.19 to 0.26 | 42 | 14 |
| Input tokens | 142 | -2,390 to 2,486 | 42 | 14 |
| Uncached input tokens | 0 | 0 to 1 | 42 | 14 |
| Tool calls | 0.00 | -0.33 to 0.33 | 42 | 14 |
| Wall time (ms) | -1,151 | -2,801 to -18 | 42 | 14 |
| Reads right after navigation (flow) | 0.02 | -0.10 to 0.14 | 42 | 14 |
| Reads right after a write (flow) | 0.05 | -0.07 to 0.17 | 42 | 14 |
| Tool errors (flow) | 0.05 | -0.10 to 0.19 | 42 | 14 |

## H6: silent-result tasks (wall time)

Tasks whose page shows no on-page result: L2, L4, T6, T7, T8. Wall time in seconds.

| Arm | Pairs | Tasks | Mean wall difference, arm minus control (s) | 95% interval (s) | Median wall, control (s) | Median wall, arm (s) |
| --- | ---: | ---: | ---: | --- | ---: | ---: |
| merged/B-opus/compact-tools (compact-tools) | 15 | 5 | 4.80 | 1.37 to 9.02 | 12.04 | 21.19 |
| merged/B-opus/orient (orient) | 15 | 5 | 3.69 | 1.60 to 6.28 | 12.04 | 15.56 |
| merged/B-opus/outcome-evidence (outcome-evidence) | 15 | 5 | 0.95 | -0.42 to 2.74 | 12.04 | 11.63 |
| merged/B-opus/quiet-stop (quiet-stop) | 15 | 5 | -0.77 | -2.52 to 0.41 | 12.04 | 11.86 |

## Verified to unknown

Pairs where the control row has more verified writes than the arm row (any task).

- merged/B-opus/compact-tools (compact-tools): 4 of 42 measured pairs
  - T2 seed 2: control 2, arm 0
  - T1 seed 3: control 1, arm 0
  - L1 seed 1: control 1, arm 0
  - L1 seed 2: control 1, arm 0
- merged/B-opus/orient (orient): 4 of 42 measured pairs
  - T3 seed 1: control 1, arm 0
  - T2 seed 2: control 2, arm 1
  - T2 seed 3: control 2, arm 1
  - T3 seed 3: control 1, arm 0
- merged/B-opus/outcome-evidence (outcome-evidence): 6 of 42 measured pairs
  - T2 seed 2: control 2, arm 1
  - T1 seed 3: control 1, arm 0
  - T2 seed 3: control 2, arm 1
  - T6 seed 3: control 1, arm 0
  - L1 seed 1: control 1, arm 0
  - L1 seed 2: control 1, arm 0
- merged/B-opus/quiet-stop (quiet-stop): 2 of 42 measured pairs
  - T6 seed 1: control 1, arm 0
  - T1 seed 2: control 1, arm 0

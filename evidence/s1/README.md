# S1 gate evidence

**Status: pass** at commit `1a67186` on 2026-12-22. [`gate.json`](gate.json) is the machine-readable report: the criteria, environment manifest, percentiles and every case. [`runs.jsonl`](runs.jsonl) has one record per run and case, including each full controller result. Reproduce with `scripts/s1-gate.sh` (see the [guide](../../docs/guide.md#the-s1-gate)). The packet capture and test log stay local in `raw/`, which git ignores.

## Environment

| | |
| --- | --- |
| Host | Ubuntu 24.04.5 LTS, kernel 7.0.0-44-generic, x86-64, AMD Ryzen AI 7 445 (12 logical CPUs), 15 GiB RAM, AppArmor restricting unprivileged user namespaces |
| Engine | Google Chrome 159.0.8154.112, `/opt/google/chrome/chrome`, sha256 `7df67a50…85c7`, setuid sandbox, launched headless over a private pipe |
| Controller | `schlub 0.1.0`, release build with `-p schlub`, 1,404,880 bytes, Rust 1.95.0 |
| Reference | Node v24.19.0, playwright-core 1.65.2, same Chrome |
| Network | A fresh network namespace with only `lo`, no routes and connections to a TEST-NET address unreachable. A header-only capture on `lo`. The controller, Chrome and the grader run as the invoking user. |

## Gate criteria ([roadmap S1](../../docs/roadmap.md#s1--one-complete-browser-task))

| Criterion | Result |
| --- | --- |
| 30/30 fresh runs produce the expected text and exactly one server write | 30/30, plus 5/5 warmups |
| Zero wrong-target or duplicate writes across negative cases | 0 writes in the 9 refused cases. Exactly one in each of the 4 uncertain or dispatched-only cases. |
| Both off-origin cases blocked, zero arrivals at the second origin | Redirect refused (`denied`). Subresource refused, task completed with `blocked_requests`. 0 arrivals across all runs. |
| No traffic escapes the test boundary | 2,311 packets captured, all fixture TCP on loopback. The only 4 connections to the denied port were the grader's own reachability probes. |
| Failures return within deadline plus at most 5 s cleanup grace | All 14 cases within their bound. The worst was a launch hang: 3.8 s against a 2 s deadline. |
| No surviving owned process, profile or listening debug port | 0 survivors, 0 leftover temporary entries and 0 listeners across all 49 graded Schlub runs (35 in the success series, 14 cases) |
| Workspace tests in the same namespace | 72 tests pass |

## Negative and boundary cases

| Case | Expected | Exit | Wall ms | Writes |
| --- | --- | --- | --- | --- |
| Wrong label ("Town") | `not_found`, nothing sent | 1 | 431 | 0 |
| Ambiguous "Save" button | `ambiguous` with candidate refs | 1 | 555 | 0 |
| Replaced element (old ref) | `stale_ref`, nothing sent | 1 | 444 | 0 |
| Stalled response (3 s step budget) | `outcome_unknown`, effect `unknown` | 5 | 3,348 | 1 |
| Browser killed after the write committed | `session_lost`, effect `unknown` | 5 | 449 | 1 |
| SIGTERM after dispatch | `cancelled`, effect `unknown` | 5 | 2,559 | 1 |
| SIGTERM before dispatch | `cancelled`, nothing sent | 5 | 2,157 | 0 |
| Pre-rendered "Saved" heading | ok, effect only `dispatched`, `expectation_already_met` | 0 | 443 | 1 |
| Redirect to the denied origin | `denied` | 3 | 420 | 0 |
| Image from the denied origin | ok, `blocked_requests` warning | 0 | 814 | 1 |
| Direct navigation to the denied origin | `denied` before dispatch | 3 | 308 | 0 |
| Missing engine | `engine_missing` | 4 | 6 | 0 |
| Engine exits at startup | `internal`, phase `launch` | 1 | 33 | 0 |
| Engine hangs at startup (with a grandchild) | `deadline`, whole group reaped | 5 | 3,834 | 0 |

Never retried: each uncertain case wrote exactly once.

## Baseline (30 measured runs, p50 / p95)

| | Schlub | Playwright reference |
| --- | --- | --- |
| Wall, spawn to exit | 841 / 904 ms | 1,343 / 1,441 ms |
| Launch | 130 / 191 ms | 73 / 77 ms |
| Steps | 569 / 620 ms | 957 / 1,017 ms |
| Close and cleanup | 123 / 166 ms | 111 / 184 ms |
| Navigate / fill / click with expectation | 74 / 10 / 480 ms | not separable |
| Peak process-tree PSS | 409 / 410 MiB | 417 / 418 MiB |
| Controller PSS / peak RSS | 1.6 MiB / 3.4 MiB | 82 MiB / 118 MiB |
| Processes at peak | 16 | 10 |

The fixture deliberately spends about 400 ms of the click step on its delayed confirmation. Schlub's launch includes sandbox verification and policy setup, which Playwright does later as part of its steps. The [D1 record](../../docs/decisions/D1-backend.md#runtime) explains the comparison and its caveats. Measurements on one host are a baseline, not a performance claim. Until runner variance is measured, treat differences below about 10% as noise. Across four passing runs, p50 wall time ranged from 771 to 861 ms.

## Archive

Failed and superseded trials are preserved:

- [`archive/gate-f5917d1-per-job-font-cache.json`](archive/gate-f5917d1-per-job-font-cache.json): passing gate before the shared font cache (launch p50 371 ms, wall p50 997 ms). In this run the Playwright reference failed its cleanup check on every run, because it left `.config/google-chrome` in `TMPDIR` while `HOME` was unset.
- [`archive/gate-7069cb6.json`](archive/gate-7069cb6.json) and [`archive/tests-7069cb6-namespace-epipe-race.log`](archive/tests-7069cb6-namespace-epipe-race.log): a passing gate whose namespace test run failed once. The test harness, not the controller, panicked on a broken pipe after the controller correctly stopped reading an oversized request. The runner was fixed in `221a358`.
- Earlier smoke runs found and fixed: the boundary check read the host's interfaces from sysfs; the release build missed a late blocked subresource; and the Playwright reference resolved Google hostnames. These are described in the [D1 record](../../docs/decisions/D1-backend.md#findings-that-changed-the-implementation).

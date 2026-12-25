# Gate audit (2026-12-24)

Assigned after the pre-S6 optimization approval: make the S1 gate fail when the workspace tests fail, and audit the other gates for similar false passes. The audit preserves every acceptance criterion. Only the way each one is decided changed: a step that fails, did not run or checked nothing can no longer read as a pass.

Branch `t3/schlub-gate-test-status`, on main `62a94b5`. The design rules are in the [guide](../../docs/guide.md#gate-audit-2026-12-24).

## What was wrong and what changed

Each row below gave a pass, or no failure, when it should not have.

| # | Gate | False pass | Fix |
| --- | --- | --- | --- |
| 1 | S1 | `scripts/s1-gate.sh` ran the workspace tests inside the namespace, but only printed their exit code. A failing suite left `gate.json` at `pass` | New criterion `workspace_tests`, registered as "not run" and recorded by `s1-gate record` once the suite finishes. It passes only with exit 0, no `test result: FAILED` and at least one test run |
| 2 | S1 | The gate's status was the conjunction of the recorded criteria. A criterion still marked pending ("not run") could not block it | `status()`: any failure is `fail`, otherwise any pending check is `blocked` |
| 3 | S1, S2 | `verify-capture` with no report wrote nothing and exited 0 | It exits 3 (blocked) when the report is missing |
| 4 | S1, S2 | The capture check counted packets, but never checked the capture covered the run. A tcpdump that started late, dropped packets or died early still passed | `--tcpdump-log`: requires `listening on`, `0 packets dropped by kernel` and `tcpdump exit 0` (appended by the wrapper after `wait`) |
| 5 | S1 | A denied-listener probe that failed to run counted as "no arrival" | A failed probe fails its case |
| 6 | S1, S2, S3, S5 | Wrappers left the previous `gate.json` in place. A run that died before writing showed the old result | Each wrapper deletes its previous report, run list and test log before it starts |
| 7 | S2 | A failed `s2-gate record` was ignored by the wrapper | A failed record sets a non-zero exit. `record` returns 2 when the report is missing |
| 8 | S2, S3 | A test suite that ran no tests passed (`0 passed; 0 failed`) | `suite_ok`: exit 0, no `FAILED`, at least one test passed |
| 9 | S3 | Status was pass/fail only. Criteria registered later (`browser_suite`, `workspace_tests`) could be missing without effect, and `--only` runs looked complete | `status()`: fail, then blocked (a pending "not run" check), then `partial` for `--only`, then pass. Both criteria are pre-registered on full runs. `TESTS=0` and a missing report exit 3 |
| 10 | S3 | `mutation_100` passed with no landed delete, or with seeds that never reached the write | It also needs `unreached == 0` and `landed > 0` |
| 11 | S3 | A delta page whose first read failed, and the changing-list check, were skipped rather than failed | Recorded as failures |
| 12 | S5 boundary | A firewall probe that could not run at all (shell error, missing tool) read as a refusal | Each probe prints label, state and exit code. An exit of 125 or above, other than 137 (killed on its deadline), is an error. `probe_exit_codes` is in the report |
| 13 | S5 boundary | The probe set was not checked, so a probe that never ran was never missed | The exact label set is required |
| 14 | S5 boundary | Each launch refusal only had to fail, not for the right reason | Each message must name its cause: "not running inside the host boundary", "need a host boundary", "does not allow" |
| 15 | S5 boundary | `flow_ok` accepted a flow with fewer steps | Exactly 5 steps, and at least 10 runs |
| 16 | S5 install | The first-task check read the last job's success line. It never checked the server ledger, and ledger state carried over between runs | Ledger read and reset per run (`state-first-$i.json`). A run passes only with `ok`, effect `verified`, the text "City saved: Lisbon" and writes exactly `["Lisbon"]` (the S1 rule). 4 steps, at least 10 runs |

## Found and not fixed

| Gate | Weakness | Why it stays |
| --- | --- | --- |
| S1 | No positive control that the process watcher sees processes (`processesSeen >= 1`). A watcher that saw nothing would report no survivors | Low risk: the same watcher records the peak memory every run reports. Worth adding with the next runner change |
| S1 | Refused cases do not check `effect` | The job-level effect for a refusal is `partial` by design (earlier steps succeeded), so requiring `none` would be wrong. The ledger check (zero writes) already covers it |
| S1, S5 | The `host_ssh` and UDP probes have no positive control (a listener that should be reached) | Needs a second listener in the namespace. The TCP probes have one |
| All | Exit codes of individual steps are logged, not graded; teardown uses `|| true` | Teardown failures leave evidence (`no_surviving_process_profile_or_port`) rather than a false pass |
| S3 | `observation_cost_reported` is true whenever the numbers are printed | It is a reporting criterion, not a performance one |
| S1 | `count_entries` treats an unreadable temp directory as empty | The directory is created by the runner, mode 0700, so it cannot be unreadable without a runner failure that fails the run |
| S1 | A skipped Playwright reference (`REFERENCE=0`) leaves `reference: null` without a "not run" marker | The reference is a comparison, not a criterion |
| S1, S2 | `s1-gate run` and `s2-gate run` exit 0 when the status is `blocked` | The wrappers read the status from `gate.json`. A direct caller must too |
| CI | CI runs no gate script | The gates need root (namespaces, firewall, Docker). CI runs the workspace tests, fmt and lint |

## Demonstrations

**The S1 fix catches a real failure.** The first full chain ran while another worktree was compiling on the same cores. Inside the namespace, `golden_cli` failed: the fixture recorded no save in time. The old S1 gate would have reported `pass`. The new one reported `fail` on `workspace_tests` only: "cargo test --workspace: 168 passed, 1 failed, exit 101". In the same loaded window, S2 failed `adapter_cli` (2 of 10 runs: one unconfirmed dispatch, one "first tab could not be brought to the front"). Both reports are kept in [`under-load/`](under-load/). They show the gates now fail on a loaded host. That is the intended behaviour, and the reruns below were made on an idle host.

**Clean reruns.** See [Results](#results).

**Negative checks of the new rules** (unit tests in the gate binaries):

- `pending_and_failed_checks_never_pass` (S1): a pending check gives `blocked`, a failed one `fail`.
- `capture_coverage_needs_a_clean_complete_capture` (S1): a log without `listening on`, with dropped packets, or without `tcpdump exit 0` is refused.
- `bash -n` passes on all five wrappers.

## Results

Run on an idle host (Ubuntu 24.04, 12 cores, Chrome 159.0.8154.112, Rust 1.95), on this branch:

| Gate | Commit | Result | Report |
| --- | --- | --- | --- |
| S1 (`REFERENCE=0`) | `ee84396` | **pass**, 9/9 criteria. 30/30 fresh runs, 14/14 negative cases, workspace tests 327 passed, 0 failed (inside the namespace); capture 3,942 packets, 0 non-fixture, tcpdump clean | [s1/gate.json](s1/gate.json) |
| S2 | `ee84396` | **pass**, 9/9. Each adapter 10/10, golden replay, workspace tests 327 passed, independent MCP clients (Python and Node SDKs) 3/3 each | [s2/gate.json](s2/gate.json) |
| S3 | `ae97a32` | **pass**, 8/8. 16 workflows × 10, mutation 100 seeds with 90 deletes landed and 0 wrong-node actions, 160 exact deltas, 14 stale checks, browser suite 25 passed, workspace tests 327 passed. Wrapper exit 0 | [s3/gate.json](s3/gate.json) |
| S5 boundary | `ee84396` | **pass**. 10 flows, denied listener 0 arrivals after the probes, firewall 101 allowed and 4 denied, all three refusals for their stated cause | [boundary/gate.json](boundary/gate.json) |
| S5 install | `bdae9d3` (same scripts as `ee84396`; only the commit message and a guide date differ) | **pass**. First task 10/10, each verified with exactly one save; 0 denied-listener arrivals; 0 leftover roots | [install/check.json](install/check.json) |

**Two problems the reruns found and the branch fixes:**

- **S3 exited 1 on a passing report.** `s3-gate run` now reports `blocked` while its suites are pending, and the wrapper kept that exit code. Fixed in `ae97a32`: the wrapper's exit code is the final report's status. S1 and S2 already ended with `verify-capture`, which exits with the final status.
- **S2 was blocked, not passed, in a fresh worktree** because the independent MCP clients were not installed (`reference/mcp-clients/*/README.md`). Before the audit that criterion stayed unrecorded and the gate passed. It is now blocked until the clients are installed, as intended.

The first chain's install check stalled for 10 minutes on `apt-get update` inside Docker while the network was degraded, and was stopped. The rerun above passed once the package mirrors answered again.

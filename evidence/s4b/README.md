# S4b evidence

The checks for the [S4b target lifecycle](../../docs/s4b.md) work, on branch `t3/schlub-s4b-lifecycle`.

**Tested revisions.** The final code is `30a0bb0`, the fixes from the PR #9 review ([review fixes](#review-fixes-pr-9)). All three gates were rerun on it and passed, and the gate files in `regression/` are from that run. Before the review, the S1 and S2 gates ran on `f07e47d`, and the S3 gate, the workspace tests and the suite runs below ran on `9ccce41`. Later commits add only documentation, this evidence and `42e54ef`, a fix to the test-only benchmark harness's false-verification measure from a second reviewer on PR #9 ([bench README](../../bench/README.md#recovery-measures)). It changes no shipped code; the bench unit tests (52/52), its 310-control self-check and the no-model harness smoke pass. The platform was Ubuntu 24.04.5 on x86-64 with kernel 7.0.0-44, packaged Google Chrome 159.0.8154.112 (headless) and Rust 1.95.0.

## Review fixes (PR #9)

An automated review of PR #9 found ten defects; all were verified and fixed in `30a0bb0` ([list](../../docs/s4b.md#review-fixes-pr-9)). Seven browser tests were added, one per behaviour that could be reproduced (S4b 23 → 30). Each was checked against the defect it covers. For example, putting the old frame scale back makes `frames_with_scrollbars_are_mapped_at_their_scale` fail with `not_actionable`.

| Check on `30a0bb0` | Result |
| --- | --- |
| `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings` | Clean |
| `cargo test --workspace --locked` (local, and inside the S3 and S2 gates) | 242 passed, 0 failed, 2 ignored as before. S4b 30/30 |
| `dialogs_in_background_tabs_do_not_unsettle_the_foreground`, three runs | 3/3 |
| S3 gate | **Pass**, 8/8. Mutation run 0 wrong-node actions (90 `ok`, 10 `stale_ref`). 160/160 deltas exact (130/130 against a fresh read). Stale 14/14, conditional 10/10, `tests/s3_loop.rs` 25/25, workspace 242/242 |
| S1 gate | **Pass**, 8/8. 30/30 runs with exactly one write, 14/14 negative cases, 0 arrivals at the denied origin, 2,179 packets with 0 non-fixture, nothing left behind |
| S2 gate | **Pass**, 9/9. CLI, stdio, MCP and client 10/10 each. 1,524 packets with 0 non-fixture. Golden replay 9/9, workspace 242/242. Python and Node MCP SDKs 3/3 each |

The tables below record the pre-review runs on `9ccce41` and `f07e47d`.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check` | Clean |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | Clean |
| `cargo test --workspace --locked` (inside the S3 gate on `9ccce41`, the S2 gate on `f07e47d`, and locally against Chrome for Testing 158.0.8127.107) | 235 passed, 0 failed each time: library 101, main 3, engine 1, S1 17, S2 adapters 9, S2 compatibility 6, S3 loop 25, S4a experiments 4, S4a recovery 9, S4a scale 4, S4b 23, fixture 29, gate units 3, doc 1 |
| `cargo test --locked --test s4b_lifecycle -- --test-threads=3`, three runs on `f07e47d` and one on `9ccce41` | 23/23 each. Each run includes 100 mutation trials with 20 process swaps and zero misroutes (32.8–33.3 s) |

## Regression gates

Before the review, each gate ran in a fresh output directory inside the offline namespace: S3 on `9ccce41`, and S1 and S2 on `f07e47d`. The files now in `regression/` are from the rerun on `30a0bb0` ([review fixes](#review-fixes-pr-9)). S3 also passed on `f07e47d` (89 `ok`, 11 `stale_ref`, workspace 235/235). S1 and S2 were not rerun after `9ccce41`, because that change only affects documents inside frames, which no S1 or S2 fixture has. The S1 and S2 suites (`s1_cli`, `s2_adapters`, `s2_compat`) passed inside the S3 gate's workspace run. Only `gate.json` is kept; `raw/` (packet captures, logs) stays local and is git-ignored.

| Gate | Result |
| --- | --- |
| S3 ([`regression/s3/gate.json`](regression/s3/gate.json)) | **Pass**, all 8 criteria. 16 workflows × 10 seeds. The 100-seed mutation run had 0 wrong-node actions (90 `ok`, 10 `stale_ref`). 160/160 deltas exact (130/130 against a fresh read). Stale 14/14, conditional 10/10, `tests/s3_loop.rs` 25/25, workspace 235/235. |
| S1 ([`regression/s1/gate.json`](regression/s1/gate.json)) | **Pass**, 8/8. 30/30 runs with exactly one write, 14/14 negative cases, 0 arrivals at the denied origin, 1,978 packets with 0 non-fixture, nothing left behind. |
| S2 ([`regression/s2/gate.json`](regression/s2/gate.json)) | **Pass**, 9/9. CLI, stdio, MCP and client 10/10 each. 1,529 packets with 0 non-fixture. Golden replay passed, workspace 235/235. Python MCP SDK 2.4.0 and Node SDK 1.32.3 passed 3/3 each with 12 tools. |

### Gate attempts

The gates were run five times before they all passed. Each failed attempt is recorded here, because each found something. The output directories were reused, so only the final attempt's files are kept.

1. **`56fd7c1`, S3 gate.** Workspace tests: 201 passed, 1 failed. In `pages_cannot_move_the_foreground` the focus request fired before the switch away had finished, a test race. Fixed in the fixture (`fd9d000`). The run was stopped before S1 and S2.
2. **`fd9d000`, S3 gate.** Workspace tests: 201 passed, 1 failed. In `switching_tabs_matches_the_headed_order` the old tab saw `visibility hidden` before its blur. Investigated in the [transition order](../../docs/s4b.md#transition-order) work; the test now asserts what the browser can guarantee (`9165611`).
3. **`9165611`, all three gates.** S3 and S1 passed. In S2 the independent MCP clients failed only their exact tool-name check (they expected the ten S3 tools). Updated in `dda7959`.
4. **`dda7959`, S2 gate.** The MCP clients passed 3/3 each. Workspace tests: 201 passed, 1 failed. In `closed_tabs_answer_with_tab_closed` a popup that closed itself while it was being brought to the front left the foreground uncertain. This was a product defect, fixed in `f07e47d`.
5. **`f07e47d`, all three gates.** Pass.
6. **`9ccce41`, S3 gate**, after the CI finding below. Pass (above).
7. **`30a0bb0`, all three gates**, after the PR #9 review fixes. Pass ([review fixes](#review-fixes-pr-9)).

In every attempt the gates' own criteria (workflows, mutation run, deltas, adapters, network isolation, negative cases) passed. Only the workspace-test and MCP-client criteria failed.

## CI finding

The first CI run on the pushed branch (run 51417190393, `6c08d90`) failed `frames_are_observed_and_never_entered_implicitly`. CI installs Google Chrome 158.0.8127.88. Chrome 158 reports a sandboxed frame's `securityOrigin` as the site it came from (`http://127.0.0.1:…`), where 159 reports `"://"`, so the view showed the sandboxed frame as an ordinary one. Reproduced locally with Chrome for Testing 158.0.8127.107. Since `9ccce41` the frame's document is asked itself (`self.origin` is `"null"` for an opaque origin, read in Schlub's isolated world, once per document). The frame tests pass on 158 and 159, and the whole workspace passes on 158 (235/235).

## Measurements

All of these were measured on this machine with four browsers at once unless noted.

**Lost presses on pages with out-of-process frames** ([analysis](../../docs/s4b.md#lost-presses-on-pages-with-out-of-process-frames)). Each run is four parallel browsers × 12 fresh loads of the frames fixture, each followed by a click.

| Configuration | Lost presses |
| --- | --- |
| No barrier (four runs, page debug loggers on) | 39 / 192 |
| No barrier (three runs, loggers off) | 35 / 144 |
| One extra rendering frame before input | 3 / 192 |
| Two or three extra frames | 0 / 384 |
| Barrier as shipped | 0 / 192 |
| Frameless page, no barrier (one run) | 0 / 48 |
| No barrier, 200 / 500 / 1,500 ms wait after load | 0 / 48 each |
| No barrier, frame attachment disabled | lost (1–5 of 12 per browser) |

Two frames cost 12.6 ms at the median and 58 ms at p95 per pointer action, only on pages with out-of-process frames.

**Switch order** (`switching_tabs_matches_the_headed_order`, ten switches per run, final code). Sequential, five runs: 47/50 exactly in the headed order. Four browsers at once, 20 runs: 194/200. Every switch held the guaranteed properties: each tab's own events, its focus order, and loss before gain.

**Close during a switch** (`closed_tabs_answer_with_tab_closed`, final code). 40/40 with four browsers at once.

**MCP tool list.** 12 tools, 16,299 bytes; the adapter test enforces a 16 KiB budget.

Browser-driven benchmark tasks were not run: the model-driven S4 plan awaits authorization, and no scripted controller task covers tabs or frames.

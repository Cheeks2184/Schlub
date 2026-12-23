# S3 evidence

**Status: gate passes** with the code at commit `3dc2bb7` on 2026-12-22. S3 was provisionally approved on 2026-12-22, subject to optimizing the post-action settle; that change is `fe3bdee`. Automated review of PR #5 then found two defects (a native `select` applying stale option positions, and a removed ref turning from absent to unknown), fixed in `3dc2bb7` with regression tests. Every gate below was rerun on `3dc2bb7`. [`gate.json`](gate.json) is the machine-readable gate report. It holds every workflow repetition summary, all 100 mutation trials, every delta check and every stale-base check. Reproduce with `scripts/s3-gate.sh` ([guide](../../docs/guide.md#the-s3-gate)). Logs stay local in `raw/`, which git ignores.

**Implementation readiness and benchmarks are separate.** The gate criteria below, the S1 and S2 regressions and the workspace tests decide readiness. The comparative [benchmarks](#benchmarks) inform [D12](../../docs/decisions.md) and are partly pending.

| Evidence | Where |
| --- | --- |
| S3 gate | [`gate.json`](gate.json) |
| S1 and S2 gates rerun on the S3 build | [`s1-regression/`](s1-regression/), [`s2-regression/`](s2-regression/) |
| Controller benchmark (completed at `032b8d2`) | [`bench/controller/032b8d2/`](bench/controller/032b8d2/summary.md) |
| Model-driven pilot (partial at `032b8d2`) | [`bench/agent/032b8d2/`](bench/agent/032b8d2/summary.md) |
| Dynamic fixture pack | [fixtures-s3](../../docs/fixtures-s3.md), `fixture/src/s3.rs` |
| Actionability matrix | [actionability](../../docs/actionability.md) |
| Agent guide with real requests and results | [agent-guide](../../docs/agent-guide.md) |
| Decision record | [D11](../../docs/decisions/D11-observation-loop.md) |

## Environment

| | |
| --- | --- |
| Host | Ubuntu 24.04.5 LTS, kernel 7.0.0-44-generic, x86-64, 12 logical CPUs, 15 GiB RAM. Other workloads shared the host (load average 7 to 10 during the gates). |
| Engine | Google Chrome 159.0.8154.112, packaged, selected automatically (`schlub doctor`: tested, all capability checks passed) |
| Controller | `schlub 0.2.0` release build, Rust 1.95.0, `cargo build --release --locked` |
| Network | `sudo -n unshare --net`: a fresh network namespace with only `lo`. The gate, the browser suite and the workspace tests all ran inside it. |

## Gate criteria ([roadmap S3](../../docs/roadmap.md#s3--reliable-action-and-observation-loop))

| Criterion | Result |
| --- | --- |
| Each mandatory dynamic workflow passes ten seeded repetitions | 16 workflows × 10 seeds, 160/160. Graded by the fixture's server-side ledger and truth endpoints, never by Schlub's own success flag. |
| A 100-seed mutation run produces zero wrong-node actions | 100 seeds, **0 wrong-node actions**. Half the trials target by semantic locator, half by a ref observed earlier with a 0–160 ms delay while the list recycles, inserts and removes rows. Outcomes: 90 `ok` (each exactly one write, on the intended row) and 10 `stale_ref` (all by ref, each with zero writes). |
| Compatible complete deltas reconstruct the filtered view exactly | 160/160 deltas reproduce the stored target revision exactly. On static pages, 130/130 also match a fresh full read. 44 were `unchanged`. Delta bytes are 66% of the full views they replace (110,969 vs 169,104). |
| All stale bases and missing scopes fail explicitly | 14/14: never-issued revision, cursor and extraction; renamed row ref; changed scope; replaced node; missing scope (observe and delta); wait on a gone ref is not `true`; delta, cursor, extraction and ref from a replaced document; and no ledger write from any of them |
| A conditional three-step task uses one caller request and makes at most one intended write | 10 seeds through one `batch` call: banner on odd seeds, out of stock when the seed is a multiple of 5. Each seed took the expected branch at all three steps and made exactly its expected add (none when out of stock). The workflow suite repeats the task as `conditional_cart`, 10/10. |
| Observation bytes and real or estimated tokens are reported | Per workflow in `gate.json` (`requestBytes`, `responseBytes`, `observationBytes`, `estTokens` = ceil(bytes/4)), and below. Real model tokens are in the [agent pilot](bench/agent/032b8d2/summary.md). |
| S3 browser suite | `tests/s3_loop.rs`: 24/24 |
| Workspace tests | `cargo test --workspace --locked`: 182 passed, 0 failed |

Also checked on `3dc2bb7`: `cargo fmt --all --check` and `cargo clippy --workspace --all-targets --locked -- -D warnings` are clean.

## Regression gates on the S3 build

| Gate | Result |
| --- | --- |
| S1 ([`s1-regression/`](s1-regression/gate.json)) | **Pass.** 30/30 fresh runs, 14/14 negative cases, 0 arrivals at the denied origin, 0 surviving processes, profiles or ports. |
| S2 ([`s2-regression/`](s2-regression/gate.json)) | **Pass**, all 9 criteria: each of the four adapters 10/10, network isolated, 1,693 packets with 0 non-fixture, golden replay, workspace tests, and the Python and Node MCP SDKs 3/3 each (their expected tool list now has S3's ten tools). |

**Settling and latency.** At review, the S1 task was slower on the S3 build (p95 +16%) because every action that sent input waited for 100 ms of page quiet before answering. `fe3bdee` makes that settle owed rather than always paid ([settling](../../docs/actionability.md#settling), [D11 item 9](../../docs/decisions/D11-observation-loop.md)): the answer waits only when its content depends on a settled page, and otherwise the next operation settles first, measured from the input. The S1 task, p50 / p95 in ms:

| Measure | S1 build (`1a67186`) | S3 before (`018a0a1`) | S3 after (`fe3bdee`) |
| --- | ---: | ---: | ---: |
| `fill` | 10 / 20 | 121 / 128 | **18 / 26** |
| click with verification | 480 / 482 | 513 / 515 | 617 / 618 |
| navigate | 74 / 117 | 53 / 108 | 53 / 100 |
| Whole run (wall) | 841 / 904 | 940 / 1,046 | 940 / 1,030 |
| Peak tree memory (PSS p50) | 409 MiB | 383 MiB | 382 MiB |

`fill` no longer waits. The S1 script sends its click the moment the fill answers, so the click pays the fill's owed settle first and the whole run is unchanged: back-to-back operations still never read a page that is still reacting, which is the guarantee kept on purpose. The saving appears when time passes between calls (an agent choosing its next call takes seconds, by which time the owed settle is free) or when the verified action is the last one. The remaining gap against the S1 build comes from that settle and from the checks S3 adds to each action (the dispatch guard, scroll containers, identity signatures); it was not broken down further. The S3 workflows below gained where actions used to settle twice (`check`, `select` and scroll-to settle as part of their own check): `form_controls` p50 1,683 → 1,084 ms, `conditional_cart` 600 → 405 ms, `recycled_list` 1,133 → 934 ms, `late_overlay` 400 → 300 ms, `keyboard` 921 → 818 ms; none got slower beyond noise. The new regression test `unsettled_answers_owe_the_settle_to_the_next_operation` fails 3 of 3 runs with the owed settle disabled.

Rerun on `3dc2bb7` after the review fixes, the S1 task measured `fill` 17 / 26, click with verification 616 / 619, navigate 48 / 67, whole run 914 / 1,029 and 382 MiB, and every workflow's p50 stayed within 20 ms of the `fe3bdee` figures below, so the fixes cost nothing measurable. The tables keep the `fe3bdee` figures.

## Per-workflow cost (means of 10 seeds)

Calls are tool requests from the caller. Bytes are UTF-8 JSON on the wire. Tokens are estimated as ceil(bytes/4). p50 is shown before (`018a0a1`) and after (`fe3bdee`) the settling change.

| Workflow | Calls | Request B | Response B | Est. tokens | p50 ms before | p50 ms after |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| recycled_list | 4.0 | 593 | 3,181 | 944 | 1,133 | 934 |
| duplicate_names | 3.0 | 332 | 1,433 | 442 | 399 | 400 |
| late_overlay | 2.0 | 285 | 695 | 246 | 400 | 300 |
| nested_scroll | 2.0 | 202 | 703 | 227 | 400 | 400 |
| layout_shift | 2.0 | 204 | 704 | 228 | 400 | 400 |
| controlled_fields | 5.0 | 550 | 2,128 | 670 | 716 | 617 |
| unicode_text | 5.0 | 542 | 1,892 | 609 | 717 | 717 |
| long_polling | 3.0 | 419 | 854 | 319 | 2,448 | 2,466 |
| spa_routing | 5.0 | 527 | 1,530 | 515 | 517 | 517 |
| shadow_dom | 4.0 | 394 | 1,521 | 479 | 617 | 617 |
| drag_pointer | 3.0 | 440 | 1,178 | 405 | 633 | 633 |
| keyboard | 6.5 | 626 | 1,990 | 654 | 921 | 818 |
| form_controls | 9.0 | 886 | 3,625 | 1,128 | 1,683 | 1,084 |
| conditional_cart | 2.0 | 775 | 979 | 439 | 600 | 405 |
| table_extraction | 2.0 | 554 | 3,387 | 986 | 26 | 25 |
| stale_rerender | 5.0 | 518 | 1,704 | 556 | 516 | 517 |

`long_polling` waits on a condition that becomes true after a seeded 1–3 s delay while a clock keeps changing the page. Its wall time is the fixture's delay, not Schlub's overhead.

## Benchmarks

Separate from readiness. Each benchmark runs as an independent job with `bench/jobs.sh` ([how](../../bench/README.md#running-the-benchmarks-as-jobs)) and publishes here per commit, under `bench/<job>/<commit>/`.

| Job | State | Result |
| --- | --- | --- |
| Controller, `032b8d2` | **Completed** | 120/120 measured runs (40/40 per tool) and 30/30 diagnostics. Schlub 2.9 calls and 1,717 response bytes per task on average; Playwright MCP 3.7 and 3,662; agent-browser 4.0 and 2,221. agent-browser returned fewer bytes on 5 of 8 tasks. [Summary](bench/controller/032b8d2/summary.md), [comparison](../../docs/comparison.md#s3-task-benchmarks). |
| Model-driven pilot, `032b8d2` | **Partial** (35 of 72 runs, stopped) | Schlub 8/11, Playwright MCP 11/12, agent-browser 12/12; 0 false successes. [Summary](bench/agent/032b8d2/summary.md). Findings below. |
| Controller, `a151d8b` (merged S3, **official baseline**) | **Completed** | 120/120 measured runs and 30/30 diagnostics. Schlub 2.9 calls, 1,713 bytes, wall p50 674 ms; Playwright MCP 3.7, 3,662, 1,558 ms; agent-browser 4.0, 2,221, 729 ms. [Summary](bench/controller/a151d8b/summary.md). |
| Model-driven pilot, `a151d8b` (merged S3, **official baseline**) | **Completed** (72 of 72) | Schlub 21/24, Playwright MCP 20/24, agent-browser 18/24; 0 false successes. Per success: Schlub 7.76 requests and 77,296 input tokens; Playwright 5.90 and 62,018; agent-browser 10.61 and 129,085. [Summary](bench/agent/a151d8b/summary.md), **[analysis and recommendations](bench/analysis-a151d8b.md)**. |

What the partial pilot found, all fixed in `d0b5549` with regression tests:

- **T1, 0/3.** The semantic view did not show the fixed-height panel holding the virtual list, and a page-level scroll found nothing, so the model concluded the row did not exist. Scroll containers that hide content are now records with their directions, and scroll-to-find searches the page, then each panel.
- **T3, 9.7 model requests against Playwright's 3.7.** `textEquals` on a text field compared the element's text, not its value, and an unnamed status record hid "Saved", so the model could not confirm the save. `textEquals` now compares a field's value (never a password's), and status, alert and tooltip records carry their text.
- **Redirect confusion.** A query string withheld from the URL made the page look redirected. Withheld parts are now marked (`?…`, `#…`).
- **A missing row took the whole deadline** and reported `outcome_unknown`. Scroll-to-find now stops 0.75 s early with `not_found`.

The pilot was stopped because a development build replaced its binary mid-run; the one run in flight then was discarded as ambiguous, and the 35 finished before it were kept. The runners now copy their binaries before the first run, and jobs build in their own target directory.

## Failures on the way (not discarded)

- **First official run (commit `45d8d0a` plus work in progress): `long_polling` 9/10.** On seed 9 the dispatch guard blocked the click (`blocked 3, changed 3`). The ref's context digest then covered all text beside the button, including a ticking clock, so the target's identity signature changed between arming and the press. Schlub correctly refused and reported `stale_ref` with effect `unknown`, and no write happened. The workflow still failed, so the gate failed. Root cause: identity was too broad. The fix scopes ref identity to the node's item, or else its section heading or labelled container (`PageIndex::context`, D11 item 2), with the same rule in the in-page signature. A regression test (`clocks_do_not_move_identity_but_a_new_section_does`) keeps it fixed. Every other criterion passed in that run (mutation 0 wrong, delta 160/160, stale 14/14, conditional 10/10).
- **`layout_shift_never_misclicks` was intermittent under host load** (2 refusals in about 65 clicks). The guard stopped clicks when Cancel slid into Confirm's place between the hit test and the press. That was correct, but it was reported as an unknown effect, because the guard's listeners were added after the page's own. Fix: the guard's listeners are now installed when each document is created, before page scripts. A block that provably reached no page code is retried within the deadline and reported in `evidence.attempts`. New test: `evasive_targets_are_never_misclicked_and_refusals_are_honest` (50 clicks against a target that jumps on a timer: 0 misclicks; a target that flees on hover: honest `stale_ref`, empty ledger). A separate measurement of 120 timer-mode clicks gave 120 confirmed, 4 with `attempts: 2` and 0 misclicks.
- **Gate grader bugs** (fixed in the gate, not the product): the ledger was compared as JSON strings, which made key order matter, and the stale-phase lookups were wrong.
- **Code review of the branch (after `d0b5549`)** found that the dispatch guard did not judge pointer boundary events (`out`/`leave`/`enter`), so a click could be retried after the page had seen the pointer leave another element, and that `pointer` and `drag` could be retried although their moves were never judged. Fixed in `018a0a1` with a regression fixture (`evasive?mode=leave`): before the fix that click came back `ok` with `attempts: 2`; after it, `stale_ref` with effect `unknown` and no click. The same review fixed drag's end measurement (`drag?gap=300` dropped at a stale point and lost the move), drag cleanup, a guard left armed after a failed read, navigation to a new tab or download leaving the page waiting, an undetected CSS match cap, a stalled `return: delta` under a dialog and a scroll-to that reported input it never sent. It also suggested that `checked`/`enabled` on an absent target should be true for `false`; that was declined (an absent element is neither checked nor unchecked) and documented.

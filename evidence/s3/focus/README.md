# Foreground focus (D14): gates and measurements

The change that presents Schlub's tab to pages as a person's foreground tab in a focused window ([D14](../../../docs/decisions/D14-foreground-focus.md)). These are its runs of every existing gate, written here so the approved S3 records in [`evidence/s3/`](../README.md) stay as they were. Code: the commit that adds this file, on branch `t3/schlub-s3-followup`, based on the merged S3 build `a151d8b`. Same host and browser as S3: Ubuntu 24.04.5 and Google Chrome 159.0.8154.112. Logs stay local in each `raw/`, which git ignores.

## Gates

| Gate | Result |
| --- | --- |
| S3 ([`s3/gate.json`](s3/gate.json)) | **Pass**, all 8 criteria. 16 workflows × 10 seeds; 100-seed mutation run with 0 wrong-node actions (90 `ok`, 10 `stale_ref`, as at S3); 160/160 deltas exact (130/130 also against a fresh read), 110,969 delta bytes as at the baseline; stale 14/14; conditional 10/10; `tests/s3_loop.rs` 25/25; workspace 183 passed. |
| S1 ([`s1-regression/`](s1-regression/gate.json)) | **Pass.** 30/30 fresh runs, 14/14 negative cases, 0 arrivals at the denied origin, 2,015 packets with 0 non-fixture, 0 surviving processes, profiles or ports. |
| S2 ([`s2-regression/`](s2-regression/gate.json)) | **Pass**, all 9 criteria: each of the four adapters 10/10, network isolated, 1,668 packets with 0 non-fixture, golden replay, workspace tests, and the Python and Node MCP SDKs. |

`cargo fmt --check` and `cargo clippy --workspace --all-targets --locked -- -D warnings` are clean. `schlub doctor` reports every capability check passing, including the new `foreground_focus`.

## Regression tests

- `pages_see_a_focused_foreground_tab` (new, fixture page `focus`). The page logs every window and element focus event in order, and reports the log in one ledger entry. With the change, a fresh browser's first document logs `start hasFocus=true`, `focus auto`, then `blur`/`focus` pairs at each `focus`, `fill` and `click`, and no `window focus`; a second document is the same. With the foreground step disabled (2 of 2 runs), the page logged `start hasFocus=false`, then a late `window focus`, and the `autofocus` and first `focus` events never fired at all.
- `native_select_resolves_values_when_applied` no longer needs a warm-up click to make the page's focus handler run between Schlub's plan and its choice.

## Behaviour and performance differences

**Behaviour.** Pages now see `document.hasFocus()` true from their first script. `autofocus` and every focus Schlub causes fire `focus`/`blur` when they happen, before the input that follows. The first click no longer fires a `window` `focus` event or releases held-back focus events. Every gate workflow, delta and byte count was unchanged: the fixtures' observable results did not depend on the old behaviour.

**Performance.** The step adds two protocol commands at attach. To separate its cost from host noise, the same source was built with and without the step and run on the controller benchmark's Schlub tasks (8 tasks × 5 seeds, plus warm-ups). The runs alternated off, on, off, on, so both builds ran under the same conditions ([summaries](ab/)):

| Build | Pass | Wall p50 / p95 (ms) | CPU (ms) | Peak (MiB) | First call (launch + navigate) p50 / p95 (ms) |
| --- | ---: | ---: | ---: | ---: | ---: |
| Without the step (blocks 1, 2) | 40/40, 40/40 | 630 / 1,218; 627 / 1,248 | 733; 749 | 193.5; 193.4 | 211 / 297 (80 runs) |
| With the step (blocks 1, 2) | 40/40, 40/40 | 611 / 1,225; 671 / 1,347 | 746; 743 | 193.2; 193.3 | 218.5 / 299 (80 runs) |

The cost is about 7 ms at launch, within noise elsewhere. The S1 gate run above shows launch p50 220 ms and peak tree PSS 262 MiB, against 146 ms and 382 MiB in the S3 record. The interleaved comparison shows no such difference, so these come from the host's other load at different times. PSS in particular shares pages with other Chrome processes on the machine. They are not attributable to the change.

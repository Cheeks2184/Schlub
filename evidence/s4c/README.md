# S4c evidence

The checks for [S4c transfers](../../docs/s4c.md), on branch `t3/schlub-s4c-transfers`.

**Tested revision.** The final code is `1c6fa25`. All three gates ran on it, and the gate files in `regression/` are from that run. Before its first push, the branch was rebuilt without its change to `.github/workflows/compat.yml`, because the push credential may not change workflow files. Every commit therefore has a new hash, and the source trees are otherwise identical. The gates ran under the original hash `3e28282`, which `regression/s1/gate.json` records. That workflow change (adding `s4c_transfers` to the channel matrix) came in a separate, later commit. The platform was Ubuntu 24.04.5 on x86-64 with kernel 7.0.0-44, packaged Google Chrome 159.0.8154.112 (headless) and Rust 1.95.0. Only controlled synthetic sites were used. No real account, no paid inference and no external write.

## Checks

| Check on `1c6fa25` | Result |
| --- | --- |
| `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings` | Clean |
| `cargo test --workspace --locked` (inside the S3 and S2 gates) | 266 passed, 0 failed each time, 2 ignored (the two measurement sweeps, as before). S4c 11/11, S4b 30/30 |
| `cargo test --locked --test s4c_transfers`, repeated (on `78b1546`: three runs, then three at `--test-threads 4`; on `1c6fa25`: two runs after the gates) | 11/11 each |
| `cargo test --locked --test s4b_lifecycle`, three runs on `1c6fa25` after the gates | 30/30 each (39.9–40.3 s), including 100 mutation trials per run with zero misroutes |
| `switching_tabs_matches_the_headed_order`, five sequential runs (50 switches) | Hand-over 50/50. Old tab exact 50/50. Exactly the headed order 0/50: the new tab saw focus before `visibilitychange` in all 50 |
| Four `switching_tabs_matches_the_headed_order` runs at once, six busy cores, 20 runs (200 switches) | 20/20 pass. Hand-over 200/200. Exactly the headed order 10/200, old tab exact 180/200 ([S4b transition order](../../docs/s4b.md#transition-order)) |
| Four `printing_refuses_protected_values` runs at once, six busy cores, 20 runs | 20/20 |
| Seeded transfer runs (`seeded_transfers_across_adapters`) | 10/10 seeds: even seeds on JSON-RPC stdio through the Rust client, odd seeds on MCP. Each uploads into a visible input, several files, a chooser opened by a button and a cross-site frame input (graded by the fixture server's own SHA-256). Each downloads a file and a page-made blob (graded by the test's own digest) and prints a PDF (page count checked by the test and by `pdfinfo`) |
| MCP tool list (`tools/list`, bytes as served) | Core 12 tools, 14,829 bytes. With the file group, 13 tools, 16,250 bytes. Budget 16,384, enforced by the adapter tests ([budget](../../docs/s4c.md#tool-description-budget)) |

## Regression gates

Each gate ran in a fresh output directory inside the offline namespace. `gate.json` (and, for S1 and S2, `runs.jsonl`) is kept; `raw/` (packet captures, logs) stays local and is git-ignored.

| Gate | Result |
| --- | --- |
| S3 ([`regression/s3/gate.json`](regression/s3/gate.json)) | **Pass**, all 8 criteria. 16 workflows × 10 seeds. The 100-seed mutation run had 0 wrong-node actions (91 `ok`, 9 `stale_ref`). 160/160 deltas exact (130/130 against a fresh read). Stale 14/14, conditional 10/10, `tests/s3_loop.rs` 25/25, workspace 266/266. |
| S1 ([`regression/s1/gate.json`](regression/s1/gate.json)) | **Pass**, 8/8. 30/30 runs with exactly one write, 14/14 negative cases, 0 arrivals at the denied origin, 1,144 packets with 0 non-fixture, nothing left behind. |
| S2 ([`regression/s2/gate.json`](regression/s2/gate.json)) | **Pass**, 9/9. CLI, stdio, MCP and client 10/10 each. 1,740 packets with 0 non-fixture. Golden replay 9/9, workspace 266/266. Python and Node MCP SDKs 3/3 each. |

### Gate attempts

1. **`f13ee51`, all three gates** (fixture pages, tests and the surrogate fix, before the review). Pass.
2. **`f24a6a8`, all three gates** (review fixes `78b1546` plus documentation). S1 passed. S3 failed its workspace-test criterion: `printing_refuses_protected_values` was refused as `protected_unchecked` at 0 ms, because the cross-site card frame was still attaching. S2 failed its workspace-test criterion: in `switching_tabs_matches_the_headed_order` the new tab gained focus before the old tab's window blur (`a focusout`, `b window focus`, `a window blur`). That is an S4b guarantee. Both were fixed in `1c6fa25` ([what was found](../../docs/s4c.md#found-by-the-regression-gates)).
3. **`1c6fa25`, all three gates** (16:34–16:49). Pass. The files in `regression/` are from this run.

In every attempt the gates' own criteria (workflows, mutation run, deltas, adapters, network isolation, negative cases) passed.

## Focus hand-over

The S2 failure was reproduced before the fix by running four suites at once. With the first attempted fix (wait for the old blur after `Page.bringToFront`), it still happened, because that one command causes both changes. With `1c6fa25` the old tab's window is minimized first and its blur is awaited before the new tab is brought forward. Measured:

| Measure | S4b (`0ef8047`) | `1c6fa25` |
| --- | --- | --- |
| Switch latency, client side, 30 switches | median 11 ms, max 13 ms | median 14 ms, max 15 ms |
| `tests/s4b_lifecycle.rs`, whole suite | about 50 s | about 40 s |
| Hand-over, four browsers at once, 200 switches | 200/200 (one failure later seen in the S2 gate) | 200/200, by construction |
| Exactly the headed order, same runs | 194/200 | 10/200 (sequential: 0/50, against 47/50 for S4b) |

The exact-order drop comes from restoring the window, which delivers the new tab's focus before its `visibilitychange`; during the focus handler `visibilityState` still reads `hidden`. Where a visibility event falls was already outside the guarantee. The first version of the wait required a counted window blur and timed out (1 s) where focus was inside a frame, so the top window had blurred earlier. That made the mutation trials 20 s slower. Two reads in a row that find the page unfocused now suffice there ([reasoning](../../docs/s4b.md#transition-order)).

## Review

An independent read-only review of `f13ee51` found no high-severity issue and fifteen others. All were addressed in `78b1546` or documented ([dispositions](../../docs/s4c.md#review)).

## Other observations

- Under deliberate overload (four whole suites at once, about forty browsers on twelve cores), some browsers failed to start (`The browser exited during startup`). One tab setup ended with `internal: the new tab could not be set up`, because the new target was closed or crashed during setup. Both are pre-existing behaviour, not S4c. Neither occurred under the gates' load or the four-browser protocol.

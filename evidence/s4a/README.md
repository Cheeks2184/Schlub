# S4a evidence: recovery and scale

Results for [S4a](../../docs/s4a.md) on branch `t3/schlub-s4a-recovery`. Code under test: `220249a` (the benchmark jobs ran at `3c07b68`, which adds only this gate evidence). Base: `bae7415`. Host: Ubuntu 24.04.5, kernel 7.0.0-44, x86-64, packaged Google Chrome 159.0.8154.112, Rust 1.95.0. Logs, packet captures and transcripts stay local in each `raw/` directory, which git ignores. The approved S1–S3 records in `evidence/s1` to `evidence/s3` are unchanged.

## Regression gates

In [`regression/`](regression/). Each gate ran in a fresh output directory inside the offline namespace, on `220249a`.

| Gate | Result |
| --- | --- |
| S3 ([`s3/gate.json`](regression/s3/gate.json)) | **Pass**, all 8 criteria: 16 workflows × 10 seeds; 100-seed mutation run, 0 wrong-node actions (89 `ok`, 11 `stale_ref`); 160/160 deltas exact (130/130 against a fresh read); stale 14/14; conditional 10/10; `tests/s3_loop.rs` 25/25; workspace 205 tests |
| S1 ([`s1/gate.json`](regression/s1/gate.json)) | **Pass**, 8/8: 30/30 runs with exactly one write, 14/14 negative cases, 0 arrivals at the denied origin, 1,362 packets with 0 non-fixture, nothing left behind |
| S2 ([`s2/gate.json`](regression/s2/gate.json)) | **Pass**, 9/9: CLI, stdio, MCP and client 10/10 each, 1,864 packets with 0 non-fixture, golden replay, workspace tests, Python and Node MCP SDKs 3/3 |

The same gates also passed on `9db69b6`, before the fixes from the [independent review](../../docs/s4a.md#independent-review).

After the [PR #8 review](../../docs/s4a.md#pr-8-review) fixes (`6d23f4a`, which change the protected-field scan in observations and the controller bench's grading), the S3 gate ran again: [`regression/pr8/s3/gate.json`](regression/pr8/s3/gate.json), **pass**, all 8 criteria (mutation run 0 wrong-node actions, 90 `ok`, 10 `stale_ref`; 160/160 deltas exact; workspace tests included). The S1 and S2 gates were not rerun: the scan change alters results only on pages with more than 16 scroll containers, which no S1 or S2 fixture has, and their test suites (`s1_cli`, `s2_adapters`, `s2_compat`) passed inside the gate's workspace run.

## Scripted benchmarks

In [`bench/`](bench/): `bench/jobs.sh` with `EVIDENCE=evidence/s4a/bench`. Scripts only; no model was used and no `agent` job was run.

| Job | Commit | Result |
| --- | --- | --- |
| [`controller/bae7415`](bench/controller/bae7415/summary.md) | `bae7415` | **Matched post-focus control** (the merged build with D14, before S4a). 40/40 per tool. Schlub 2.9 calls, 1,713 bytes, p50/p95 663/1,269 ms |
| [`controller/3c07b68`](bench/controller/3c07b68/summary.md) | S4a | 40/40 per tool. Schlub 2.9 calls, 1,715 bytes, p50/p95 656/1,222 ms. Recovery measures: 0 passed-but-reported-failed, 0 repeated writes, 0 verification timeouts |
| [`controller-visible/3c07b68`](bench/controller-visible/3c07b68/summary.md) | S4a | Same matrix plus T6-, T7- and T8-visible: 15/15 per tool, outside the totals |
| [`controller-visible+write-delta/3c07b68`](bench/controller-visible+write-delta/3c07b68/summary.md) | S4a, `--experiment write-delta` | 40/40; Schlub 2.9 calls, 2,514 bytes (the scripts never observe after acting, so the delta is extra) |

The official pre-focus baseline stays in [`evidence/s3/bench`](../s3/bench/analysis-a151d8b.md). An interim candidate run at `66114d1` (before the review fixes) used an agent-browser path without its skills directory, so agent-browser's skill cost read 0; it was discarded and the candidate was run again on the final code with the path the control used.

## Measurements

In [`experiments/`](experiments/): one JSON line per measure, from the ignored tests in `tests/s4a_scale.rs` and `tests/s4a_experiments.rs` on a release build, 10 repetitions ([commands](../../docs/guide.md#checks)). Analysis and decisions: [S4a experiments](../../docs/s4a.md#experiments).

| File | What |
| --- | --- |
| `scale-default.jsonl` | `huge?rows=N`, 500 to 32,000 rows: whole-page and Billing-scope observe, default settings, peak controller memory |
| `scale-default-scoped-only.jsonl` | The same without whole reads (memory of scoped reads alone) |
| `scale-scoped-reads.jsonl` | `--experiment scoped-reads`, whole and scoped reads interleaved |
| `scale-scoped-reads-only.jsonl` | `--experiment scoped-reads`, scoped reads alone, 500 to 4,000 rows |
| `experiments.jsonl` | `write-delta` against act then observe; `network-hints` overhead; compact multi-field fill against batch; bytes added by field values in views |

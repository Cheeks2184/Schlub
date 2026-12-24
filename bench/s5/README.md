# S5 resource measurements

Measurement and soak tools for the S5 resource gate (see [roadmap](../../docs/roadmap.md#s5--local-operation-and-integration)):

> Four independent processes for 30 minutes and a two-hour mixed soak must show no
> cross-session data, starvation, duplicate effects, orphan processes, unreclaimed owned
> roots after documented cleanup or unbounded growth.

This directory is test-only. Nothing in `bench/` ships, and `src/` must not import it. It has
no npm dependencies: Node 24 and the standard library only. It drives the release binaries
`target/release/schlub` and `target/release/schlub-fixture`, and Google Chrome at
`/usr/bin/google-chrome` (override with `BENCH_CHROME`, the binaries with `BENCH_SCHLUB_BIN`
and `BENCH_FIXTURE_BIN`).

| File | Role |
| --- | --- |
| `common.mjs` | Fixture process, `schlub stdio` client, one-shot `run --json`, `/proc` accounting, statistics |
| `sampler.mjs` | 200 ms browser-tree sampler (worker thread) used by `resources.mjs` |
| `resources.mjs` | Cold versus warm, one-shot versus held-open batches, queue burst |
| `soak.mjs` | N controllers for M minutes, optionally mixed; judges the criteria below |

## Running

Build first, from the repository root:

```sh
taskset -c 6-11 nice -n 10 cargo build --release --locked -p schlub -p schlub-fixture
```

Every command runs under the benchmark CPU policy. A long benchmark owns cores 0-5, so the
measurement tools stay on 6-11 (`taskset -c 6-11 nice -n 10`). Never run more than four
browsers at once: `soak.mjs` refuses `--procs` above 4.

Resource measurements (one browser at a time, about three minutes at the default 20 tasks):

```sh
taskset -c 6-11 nice -n 10 node bench/s5/resources.mjs --out <file.json> [--tasks 20]
```

Soak, four controllers, plain form loop, 30 minutes:

```sh
taskset -c 6-11 nice -n 10 node bench/s5/soak.mjs --procs 4 --minutes 30 --out <file.json>
```

Two-hour mixed soak, four controllers:

```sh
taskset -c 6-11 nice -n 10 node bench/s5/soak.mjs --procs 4 --minutes 120 --mixed --out <file.json>
```

Options: `--sample-seconds S` (default 30; only for validation runs that need more growth
samples), `--mixed` (see [mixed workload](#mixed-workload)). Each soak exits 0 only when its
overall verdict is `PASS`. Its JSON is written in every case, including an error.

Each run creates `/tmp/sb5-<run id>/` with one private `TMPDIR` per controller, and removes it
at the end after the evidence is written. Nothing else under `/tmp` is touched.

Syntax check of every script: `node --check bench/s5/*.mjs`.

## resources.mjs

Part (a), cold versus warm, navigate and observe on `/form`:

- `oneShot`: each task is a `schlub run --json` job, so each one is cold. `launchMs` comes
  from the result's `timings` when reported.
- `heldOpen`: one `schlub stdio`. Task 1 starts the browser (cold); the rest are warm.

Part (b), the five-step task on the S1 form (navigate, fill City, click Save and expect the
`Saved` heading, wait for it, observe the text), in three modes:

| Mode | Calls per task (model-turn equivalents) |
| --- | --- |
| `oneShotBatch`: one `run --json` per task, a fresh browser each time | 1 |
| `heldOpenBatch`: one `batch` call on a held-open controller | 1 |
| `heldOpenSteps`: the five steps as five calls on a held-open controller | 5 |

Per mode the evidence has wall time (p50, p90, p99, max), the browser tree's CPU seconds
(`utime + stime` of every process in the tree, per task too), peak summed PSS (`Pss` from
`smaps_rollup`), peak process count, data-root disk bytes at the peak, the write check and
the cleanup check. After `heldOpenSteps`, eight concurrent `observe` calls measure queue
pressure (`queueBurst`).

What "browser tree" means: the controller and its descendants, every process in a browser
session named by an owner record under the run's private `TMPDIR`, and every process whose
command line names that `TMPDIR`. Zombies do not count. The rule matches the S5 lifetime
tests.

The script exits 0 when every check passes. Its `checks` section lists each one:
cold/warm tasks all ok, no roots left after each run or close, every batch task ok, each
submitted value written exactly once, and no leftover processes after close.

## soak.mjs

### Criteria

Every criterion is judged from the evidence file. The overall verdict is `FAIL` if any
criterion fails, `INCONCLUSIVE` if any is inconclusive (and none fails), otherwise `PASS`.

| Criterion | What it checks | PASS when |
| --- | --- | --- |
| `crossSession` | Each controller's results are scanned for every `SOAK-MARK-<i>-END` marker | No result names another controller's marker |
| `starvation` | Completed tasks per controller, the slowest tasks, and early exits | Every controller completes a task; min count ≥ 50% of the median count; no task over 30 s; no controller stopped before the deadline |
| `duplicateEffects` | The fixture's `writes` against the values submitted | No value written twice; every value whose save was reported verified written exactly once; no unexpected write |
| `orphanProcesses` | After every controller closed, processes in a recorded browser session or naming a private `TMPDIR` | None remain after a 10 s grace period (the count at first look is recorded too) |
| `unreclaimedRoots` | `schlub-*` roots in each private `TMPDIR` after close | None remain. If any remain, `TMPDIR=<dir> schlub cleanup` runs, and none may remain after it |
| `forbiddenArrivals` | The fixture's denied listener connection count | Zero |
| `unboundedGrowth` | Per controller: RSS, tree PSS, tree process count, controller file descriptors, data-root disk bytes, sampled every 30 s | For each metric, the least-squares slope per hour is at most 10% of the metric's median |

The thresholds are at the top of `soak.mjs` (`THRESHOLDS`) and are copied into every
evidence file under `config.thresholds`:

| Threshold | Value | Reason |
| --- | --- | --- |
| `maxProcs` | 4 | The benchmark policy: never more than four browsers at once |
| `slowTaskMs` | 30000 | No task on this fixture should take 30 s. Longer is starvation |
| `transportStallMs` | 60000 | Node-side guard. No reply within 60 s counts as a stall (and so as a slow task) |
| `starvationMinRatio` | 0.5 | A controller under half the median count is starved, not merely slower. Loose on purpose, since mixed tasks differ in cost |
| `growthFractionPerHour` | 0.10 | More than 10% of the median per hour is growth. A two-hour run allows about 20% total drift, which browser memory and process counts can show as tabs open and close. Falls never count |
| `minGrowthSamples` | 8 | Four minutes at 30 s. Fewer samples are `INCONCLUSIVE`, never a pass |
| `sampleSeconds` | 30 | The sampling interval the work order sets |
| `orphanGraceMs` | 10000 | Helpers that die with their browser may take a moment to be reaped |

### Mixed workload

Without `--mixed`, each controller submits the S1 form in a loop, one unique value per
iteration. With `--mixed`, the loop rotates through eight slots, and every 25th iteration
closes the session and opens a new one:

| Task | What it does | Checks |
| --- | --- | --- |
| `form` (3 of 8 slots) | Navigate `/form`, fill City, click Save, observe | Confirmation shows the submitted value |
| `page` | `/s5/page` with frame and resource grants | Navigation and observation succeed (script text absence is informational) |
| `tabs` | `tab new`, then `tab close` on the new tab | Both succeed |
| `cancel` | A `wait` for text that never appears, cancelled after 1 s with `request cancel` | The wait returns `cancelled` |
| `extract` | Rows from `/s3/table?seed=1` | Rows come back |
| `session` | `session close`, then `session open` | Both succeed |

### Output

Top level: `config`, `host` (versions, binary SHA-256, CPU affinity), `shutdowns` (how each
controller ended: `eof` is the documented path), `fixture` (writes and denied arrivals),
`criteria`, `overall`, and `controllers`. Each controller has its counts, latency summary
per task kind, slow tasks (the first 20), failure messages, its roots before and after
cleanup, and its 30-second samples.

## Limits

- Accounting is `/proc`-based, not cgroup-based. A process that exits between two samples
  loses the CPU it used after its last sample. The disk figure at a PSS peak can be up to
  one second old. The sampler's own work is outside the tree.
- The soak samples every 30 s, so a short spike between samples is not seen by the growth
  check. The 200 ms sampling is in `resources.mjs` only.
- Orphan detection uses session ids and private-`TMPDIR` command lines. A helper that left
  both and was re-parented is not seen. The S5 lifetime tests rely on the same session-id
  property for the browser tree.
- Abrupt controller death (SIGKILL) is not part of these scripts. `tests/s5_lifetime.rs`
  covers it, with `schlub cleanup`.
- The growth verdict needs real time. A two-minute run is `INCONCLUSIVE` by design.

## Long runs, for the orchestrator

These two commands are the ones the gate needs. Choose `--out` paths outside `/tmp/sb5-*`
(the scripts remove their own base directory).

```sh
taskset -c 6-11 nice -n 10 node bench/s5/soak.mjs --procs 4 --minutes 30 --out <evidence>/s5-soak-4x30.json
taskset -c 6-11 nice -n 10 node bench/s5/soak.mjs --procs 4 --minutes 120 --mixed --out <evidence>/s5-soak-mixed-4x120.json
```

Each run takes its minutes plus shutdown (a fraction of a second per controller in the
validation runs). Read the evidence's
`overall` and `criteria`, not the exit status alone, since `INCONCLUSIVE` also exits
non-zero.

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
| `common.mjs` | Fixture process, `schlub stdio` client (with request-ID accounting), one-shot `run --json`, `/proc` accounting, statistics |
| `sampler.mjs` | 200 ms browser-tree sampler (worker thread) used by `resources.mjs` |
| `resources.mjs` | Cold versus warm, one-shot versus held-open batches, queue burst |
| `soak.mjs` | N lanes for M minutes, optionally mixed; rotates a lane's controller at the request-ID limit; judges the criteria below |
| `growth-selftest.mjs` | Synthetic checks of the growth gate. No browser. Exits 1 on a wrong verdict |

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

Syntax check of every script: `node --check bench/s5/*.mjs`. Growth gate self-test (no browser,
a few seconds): `node bench/s5/growth-selftest.mjs`.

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
| `crossSession` | Each lane's results are scanned for every `SOAK-MARK-<i>-END` marker | No result names another lane's marker |
| `starvation` | Completed tasks per lane, the slowest tasks, and early stops | Every lane completes a task; min count ≥ 50% of the median count; no task over 30 s; no lane stopped before the deadline. A controller that died without a budget refusal counts as stopped. Refused-at-admit attempts are not tasks and are not counted |
| `duplicateEffects` | The fixture's `writes` against the values submitted | No value written twice; every value whose save was reported verified written exactly once; no unexpected write; no value refused at admit written |
| `orphanProcesses` | After every lane closed, processes in a browser session of any controller the lane ever had, or naming a private `TMPDIR` | None remain after a 10 s grace period (the count at first look is recorded too) |
| `unreclaimedRoots` | `schlub-*` roots in each lane's `TMPDIR` after close | None remain. If any remain, `TMPDIR=<dir> schlub cleanup` runs, and none may remain after it |
| `forbiddenArrivals` | The fixture's denied listener connection count | Zero |
| `lifetimeRotation` | Every refusal at the request-ID limit, and every rotation's teardown | Every rotation is clean (root removed and no leftover processes within 10 s of close), every refusal arrives at exactly the 4,097th new ID with exactly 4,096 admitted before it, and no controller gets past 4,096 without a refusal. INCONCLUSIVE when no lane reached the limit |
| `unboundedGrowth` | Cross-generation drift per lane: the start and end levels of each full generation, for RSS, tree PSS, tree process count, file descriptors and data-root disk bytes | Every lane has at least three full generations, and no start or end level rises more than 10% of its lane median per hour. INCONCLUSIVE until then. Ramps within a generation are reported, not judged. See [growth](#growth) |

The thresholds are at the top of `soak.mjs` (`THRESHOLDS`) and are copied into every
evidence file under `config.thresholds`:

| Threshold | Value | Reason |
| --- | --- | --- |
| `maxProcs` | 4 | The benchmark policy: never more than four browsers at once |
| `slowTaskMs` | 30000 | No task on this fixture should take 30 s. Longer is starvation |
| `transportStallMs` | 60000 | Node-side guard. No reply within 60 s counts as a stall (and so as a slow task) |
| `starvationMinRatio` | 0.5 | A lane under half the median count is starved, not merely slower. Loose on purpose, since mixed tasks differ in cost |
| `growthFractionPerHour` | 0.10 | A rise above 10% of the metric's lane median per hour is growth. Falls never count |
| `minGrowthSamples` | 8 | Four minutes at 30 s. A generation with fewer samples is not full |
| `minFullGenerations` | 3 | A lane's growth verdict needs at least three full generations (rotated out) |
| `maxRotationsPerLane` | 20 | A lane that keeps rotating is stopped and reported, never looped on |
| `rotationVerifyMs` | 10000 | Time allowed for the old controller's root and processes to be gone |
| `sampleSeconds` | 30 | The sampling interval the work order sets |
| `orphanGraceMs` | 10000 | Helpers that die with their browser may take a moment to be reaped |

### Mixed workload

Without `--mixed`, each lane submits the S1 form in a loop, one unique value per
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

Each lane has one `TMPDIR`, `/tmp/sb5-<run id>/s<i>/`, and at any moment one controller
in it. A plain form task admits four request IDs (navigate, fill, click, observe), so a
plain lane reaches the limit after 1,024 tasks, about eleven minutes at the validated pace.

### Lifetime rotation

A held-open process admits at most 4,096 new request IDs (`MAX_LEDGER_IDS` in
`src/limits.rs`). The next new ID is refused with `budget_exceeded`, phase `admit`, and
nothing runs. A long-lived client must start a new process. The product's lifetime rules are
in [docs/s5.md#lifetime](../../docs/s5.md#lifetime). `describe` and `request` do not use an
ID, so they never count. A new process has an empty ledger.

The soak does not rotate early. The refusal is the behaviour under test. When a lane sees
it, the lane:

1. records the refused call (it executed nothing), the admitted count before it, and the
   ID number of the refused call (which must be 4,097);
2. closes the old controller by EOF, then within 10 s checks that its data root is gone from
   the lane `TMPDIR` and that no process remains in its browser sessions or names its root.
   `schlub cleanup` runs only if a check fails, and the run records it;
3. starts a new controller in the same `TMPDIR` and opens a session;
4. redoes the interrupted task from scratch with a new index: a new value and new IDs. A save
   refused at admit was never sent, so its value must never appear in the writes.

Each rotation record holds `atTask`, `idsUsed` (the admitted count before the refusal, 4,096),
`refusedAtId` (4,097), `closeMs`, `rootRemoved`, `leftoverProcs`, `verifyMs`, and
`newControllerReadyMs` (the time from starting the new controller to its session being open),
plus `clean` and `refusalAtExpectedId`. The lane's browser sessions are kept across rotations,
so the final orphan check covers every controller the lane ever had.

The request-ID count per controller is a cross-check. The client counts every metered call it
sends (`ledgerIds`) and every response that was not refused at admit (`admitted`). The
generation list records both, and the evidence's `rotations` section summarises the close
times.

### Growth

Growth is judged across generations, never inside one. A **generation** is one controller's life
in one lane. The request-ID limit ends it, so a plain-loop generation lasts about 11 minutes,
too short for a per-hour rate to mean much. A rotation's sawtooth is therefore never growth.

- A **full generation** rotated out (closed by the request-ID limit) and has at least
  `minGrowthSamples` samples. The generation still running when the lane stops is not full.
- Each full generation has a **start level** (median of its first 3 samples) and an **end
  level** (median of its last 3), for each metric: controller RSS, tree PSS, tree process
  count, controller file descriptors and data-root disk bytes. Both sit at the generation's
  midpoint time.
- For each lane and metric, the least-squares slope per hour of the start levels and of the end
  levels is compared with `growthFractionPerHour` (10%) of the metric's median over the lane's
  samples. A rise above that limit is growth. A fall never is. No slope crosses a rotation.
- A lane needs `minFullGenerations` (3) full generations, or it is `INCONCLUSIVE`.
  `unboundedGrowth` is `PASS` only when every lane passes, `FAIL` when any lane fails, and
  `INCONCLUSIVE` otherwise.
- The slope of each metric within a generation, and the generation's end level, are reported
  under `withinGeneration` for information. They are not judged.

The ramp inside a generation is expected, and it is bounded:

- The ledger keeps a receipt for each admitted request ID, up to 4,096 per process. Controller
  RSS therefore rises across a generation and resets when the controller is replaced at rotation.
- The browser's data root rises in steps and then holds level. Its HTTP disk cache is capped at
  64 MiB (`BROWSER_DISK_CACHE_BYTES`, passed to Chrome as `--disk-cache-size`), so that cache
  cannot grow without limit.

The gate's own logic is checked without a browser by `node bench/s5/growth-selftest.mjs`: a flat
sawtooth (PASS), a sawtooth whose end level rises 30% per hour across generations (FAIL), two
generations (INCONCLUSIVE), and an unrotated generation that must be ignored (PASS).

### Output

Top level: `config`, `host` (versions, binary SHA-256, CPU affinity), `shutdowns` (how each
controller ended: `eof` is the documented path), `fixture` (writes and denied arrivals),
`criteria`, `rotations` (count per lane, clean count, close ms p50 and max, verify and
ready times), `overall`, and `controllers`. Each lane has its counts, latency summary per
task kind, slow tasks (the first 20), failure messages, its `generations`, its `rotations`,
its roots before and after cleanup, and its samples.

The growth verdict is in `criteria.unboundedGrowth.perLane.<lane>`: `fullGenerations`, `generations`
(start and end levels of each generation), `drift` (per metric: the start-level and end-level
slopes per hour, and the limit) and `withinGeneration` (information only).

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
- The growth verdict needs three full generations per lane: about 35 minutes of the plain loop.
  Shorter runs are `INCONCLUSIVE` by design.
- Small integer counts are not suited to a per-hour limit. The tree process count has a median of
  about 17, so its limit is under 2 processes per hour. One extra process that persists across three
  full generations reads as growth. Open: decide whether counts need an absolute minimum change
  before the gate relies on `treePids`.
- A refusal lands wherever the ID budget runs out. In the plain loop that is always the
  navigate that starts a task (four IDs per task), so a plain run never refuses a save. The
  refused-save path (its value must never be written) is checked by a deterministic probe
  against the binary, not by a soak. The mixed loop can refuse a save, depending on its phase.
- The lifetime criterion needs a lane to reach 4,096 IDs. Mixed lanes use about 2.4 IDs per
  iteration, so a three-minute mixed run never reaches the limit.

## Long runs, for the orchestrator

These two commands are the ones the gate needs. Choose `--out` paths outside `/tmp/sb5-*`
(the scripts remove their own base directory). A plain 30-minute lane rotates once, at about
eleven minutes; the two-hour mixed run rotates several times per lane. Both are expected
rotations, and each must come out clean. The growth verdict needs three full generations per
lane, so the 30-minute plain run (two full generations) is `INCONCLUSIVE` for growth. A plain
lane needs about 35 minutes to be assessed.

```sh
taskset -c 6-11 nice -n 10 node bench/s5/soak.mjs --procs 4 --minutes 30 --out <evidence>/s5-soak-4x30.json
taskset -c 6-11 nice -n 10 node bench/s5/soak.mjs --procs 4 --minutes 120 --mixed --out <evidence>/s5-soak-mixed-4x120.json
```

Each run takes its minutes plus shutdown (a fraction of a second per controller in the
validation runs). Read the evidence's
`overall` and `criteria`, not the exit status alone, since `INCONCLUSIVE` also exits
non-zero.

## PSS and other browsers

`pss-sharing.mjs` checks how much one browser tree's PSS depends on other browsers on the host. PSS splits each shared page, such as Chrome's own code, among every process that maps it. One controller stays idle on `/s5/page` and its tree is sampled three times: alone, with `--others` more controllers on the same page, and alone again after they close. It reports PSS and private memory (USS) for each phase. Run it on an otherwise idle host:

```sh
node bench/s5/pss-sharing.mjs --out evidence/s5/soak/pss-sharing.json --others 8
```

On the S5 host the tree measured 441 MB alone, 223 MB beside eight browsers and 411 MB alone again. USS fell too, from 256 to 158 MB, because file-backed pages that only one process maps count as private until another process maps them. Neither measure is independent of the host. A soak's growth verdict is only meaningful when nothing else runs a browser during it ([evidence](../../evidence/s5/README.md#soaks)).

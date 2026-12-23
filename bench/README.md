# Controller benchmark

A deterministic, model-free comparison of what three browser tools cost an agent's
controller layer on the same eight tasks. It drives real tools against the S3 fixture,
grades every run from the fixture's server-side ledger, and reports calls, model-visible
response bytes, wall time, CPU and peak memory.

This directory is test-only. Nothing in `bench/` ships, and `src/` must not import it.

## What it measures

| Column | Meaning |
| --- | --- |
| Pass | Grader outcome from the fixture ledger and truth endpoints, not the tool's own success flag |
| Mean calls | Tool invocations per run, including retries |
| Mean response bytes | UTF-8 bytes of text returned to the model (MCP `content[].text`; CLI stdout plus stderr) |
| Wall p50 / p95 | First tool call to grading read, in milliseconds |
| Mean CPU | cgroup `cpu.stat` `usage_usec` for the run's slice |
| Mean peak | cgroup `memory.peak` for the run's slice, in MiB |
| Startup p50 | MCP `initialize` time; for the CLI, the `--version` probe (not in wall time) |
| tools/list bytes, Instructions | MCP schema bytes; Schlub server instructions; for the CLI, the `agent-browser skills get core` text |

It does not measure model tokens, planning quality, or accuracy under real model behavior.
Those are measured by the model-driven layer in `bench/agent/` ([below](#agent-layer)).

The S4a recovery measures (passed but reported failed, repeated writes, verification timeouts)
are added to every row and summary of both layers. See [recovery measures](#recovery-measures).

## Running the benchmarks as jobs

Benchmarks are slow, and the model-driven one costs model usage, so they never gate a
commit. The correctness gates (`scripts/s{1,2,3}-gate.sh`, `cargo test`) decide whether an
implementation is ready. `bench/jobs.sh` runs each benchmark as an independent job that can
be stopped and resumed, for example overnight:

```sh
export BENCH_PLAYWRIGHT_CLI=/path/to/@playwright/mcp/cli.js
export BENCH_AGENT_BROWSER=/path/to/agent-browser
bench/jobs.sh                  # every pending job for the current commit, in order
bench/jobs.sh controller       # one job (selfcheck, controller or agent)
bench/jobs.sh status           # done, partial or pending, with run counts
bench/jobs.sh stop             # finish the run in flight, keep results, exit 3
VARIANTS=visible bench/jobs.sh controller   # the controller job with the visible-result variants
EVIDENCE=evidence/s4a/bench bench/jobs.sh controller   # publish to another root
EXPERIMENTS=write-delta bench/jobs.sh controller agent  # a Schlub experiment arm (job controller+write-delta, ...)
```

| Job | What it runs | Time | Resume |
| --- | --- | --- | --- |
| `selfcheck` | Grader self-check against the live fixture | seconds | Reruns |
| `controller` | Fixed scripts: 3 tools × 8 tasks × 5 seeds, plus the two diagnostic tasks | about 4 min | A stopped matrix is moved aside (`controller.partial-<time>`) and the job starts over, because its blocks are randomized as a whole |
| `controller-visible` | `controller` with `VARIANTS=visible`: the same matrix plus T6-visible, T7-visible, T8-visible (outside the totals) | about 5 min | As `controller` |
| `agent` | Model-driven pilot: 3 tools × 8 tasks × 3 seeds (`SEEDS`) | about 45 min, model usage | Continues from the last finished run |
| `<job>+<experiment>` | `controller`, `controller-visible` or `agent` with `EXPERIMENTS` set: Schlub runs with `--experiment` for each name; the other tools are unchanged | As the job | As the job |

- **Separate builds.** Jobs build `schlub` and `schlub-fixture` into `target/bench-build/`, never
  `target/release/`, so a job and a gate or test run never swap binaries under each other. Each
  runner also copies the binaries into its `bin/` and records their SHA-256 hashes.
- **Per commit.** Raw results go to `target/bench/<commit>/<job>/` (`-dirty` is appended for a
  worktree with uncommitted tracked changes). A finished job writes `DONE` and is not rerun for
  the same commit. It then publishes a redacted copy (no transcripts, no host paths; publishing
  refuses if the home directory or user name remains) to `evidence/s3/bench/<job>/<commit>/`.
  Results for earlier commits stay where they are.
- **Stopping.** Ctrl-C, SIGTERM, `bench/jobs.sh stop` or a `STOP` file in a job's directory lets
  the run in flight finish, records `stoppedAt` and `completedRuns` in the manifest, and exits 3.
  Runners start in their own session, so a Ctrl-C reaches only the job script, never a half-finished run.
- `OUT` changes the output root; `SEEDS` the agent seeds per task.
- `EVIDENCE` changes the publish root (default `evidence/s3/bench`, relative to the repository root). An S4a run publishes to `evidence/s4a/bench`. Nothing is published by a run that stops early.
- `EXPERIMENTS` (comma-separated: `write-delta`, `network-hints`, `scoped-reads`; see [S4a experiments](../docs/s4a.md#experiments)) runs Schlub with those operator switches. The job gets its own name, such as `agent+write-delta`, so the default arm for the commit is untouched, and the manifest records `schlubExperiments`. An unknown name is refused before any run (`bench/lib/experiments.mjs`, tested in `experiments.test.mjs`). Compare an arm only with the default arm of the same commit.
- `VARIANTS=visible` adds the visible-result variants to the controller job. It runs as its own job, `controller-visible`, with its own directory and `DONE` marker, so the default matrix for a commit is not touched. Any other value is refused.

The commands below run one layer directly, without the job wrapper.

## Layout

- `tasks.mjs`: the eight tasks, seed derivation, graders, the expected writes per task, the diagnostic tasks and the visible-result variants.
- `controller/run.mjs`: schedule, runner, summary and report.
- `controller/drivers/schlub.mjs`, `playwright.mjs`, `agent-browser.mjs`: one fixed script per task for each tool.
- `lib/`: MCP stdio client, cgroup accounting, fixture control, recorder, PRNG, stats, manifest, report (`report.mjs`), the stop signal (`stop.mjs`) and the grader self-check.
- `lib/measures.mjs`: the recovery measures, shared by both layers and both reports.
- `lib/transcript.mjs`, `lib/agent-report.mjs`: the agent layer's transcript reader and its summary and report.
- `lib/report.test.mjs`: the unit tests (`npm test`).
- `agent/run.mjs`: the model-driven layer ([below](#agent-layer)).
- `jobs.sh`: the job wrapper ([above](#running-the-benchmarks-as-jobs)).

## Requirements

- Linux with a systemd user manager and cgroup v2. The runner uses `systemd-run --user --scope`,
  and the slice parent is derived from `/proc/self/cgroup` (`user@<uid>.service`).
- Node.js with ESM support (Node 24 was used). `package.json` has no dependencies, and the harness never runs `npm install`.
- Google Chrome at `/usr/bin/google-chrome`.
- `schlub` and `schlub-fixture` built from the same revision: `cargo build --release --locked -p schlub -p schlub-fixture`.
- `@playwright/mcp` 0.0.88 and `agent-browser` 0.45.1, already installed. Point the harness at them with the environment variables below.

## Reproduce

```sh
cd bench

# 0. Unit tests for the summaries and recovery measures (no fixture, no browser, no dependencies).
npm test

# 1. Grader self-check. Every task's grader must reject wrong-target and empty ledgers.
node lib/selfcheck.mjs --exe ../target/release/schlub-fixture

# 2. Full matrix: 3 tools x 8 tasks x 5 seeds, plus one discarded warm-up per tool.
BENCH_SCHLUB_BIN=../target/release/schlub \
BENCH_FIXTURE_BIN=../target/release/schlub-fixture \
BENCH_BUILD_REVISION="$(git -C .. rev-parse HEAD)" \
BENCH_PLAYWRIGHT_CLI=/path/to/@playwright/mcp/cli.js \
BENCH_AGENT_BROWSER=/path/to/agent-browser \
node controller/run.mjs --out /path/to/out
```

Options: `--tools schlub,playwright,agent-browser`, `--tasks T1,...,T8`, `--master-seed N`
(default `20261222`), `--no-warmup`. Diagnostic tasks run only when named, for example
`--tasks T2-now,T2-fast`. Visible-result variants run only when named, for example
`--tasks T6-visible,T7-visible,T8-visible` (see [visible-result variants](#visible-result-variants)).

The runner copies both binaries into `<out>/bin/` before the first run, so a rebuild in the
workspace cannot change them mid-run. `manifest.json` records their SHA-256 hashes.
`BENCH_BUILD_REVISION` is only a label. The hashes identify the binaries, and the repository
`dirty` flag and `dirtyPaths` record uncommitted changes.

Outputs in `<out>/`: `summary.md` (the Markdown tables), `summary.json`, `rows.jsonl` (one row
per run with call log, notes, profile evidence and recovery measures), `schedule.json` and
`manifest.json`. Per-run work directories are removed at the end of each run.

`callLog` entries are `[name, status, responseBytes, elapsedMs, errorCode, waitedMs]`. The first
four fields are unchanged. `errorCode` and `waitedMs` come from Schlub's response envelope and are
`null` for other tools and for successful calls.

## Protocol

- **Seeds.** Five per task (1 to 5). Each run's seed is derived from the master seed with FNV-1a and fed to mulberry32.
- **Warm-up.** One run per tool (task T7, seed 99). Warm-ups are excluded from every statistic.
- **Order.** Each seed block runs all tasks. Task order and tool order come from the seeded PRNG. `schedule.json` lists every run.
- **Per run.** Reset the fixture and confirm its state is empty. Start the tool in its own cgroup slice with `DBUS_SESSION_BUS_ADDRESS` unset, because otherwise Chrome moves itself out of the slice. Run `initialize`, then the fixed script (150 s timeout), then a 250 ms settle (the same settle the S3 gate uses). Read the ledger and truth, grade, and read CPU and peak memory. Assert that the browser argv has no `--no-sandbox`. Close the tool with a 3 s grace period, then SIGKILL. Stop the slice and verify that the browser profile directory is gone.
- **Failures.** A failed run is a row with `pass: false` and a reason. Nothing is re-run or dropped from a denominator.

## Fairness rules

1. Same fixture binary, same URLs, same seeds and same grader for every tool.
2. Same Chrome (`/usr/bin/google-chrome`; version in `manifest.json`). Sandbox on for every tool.
3. Drivers are fixed scripts written from each tool's documented affordances. They are not model-generated, so they measure controller cost for a competent script, not planning.
4. A driver may retry only after a tool error that tells it to observe again (for example a covered click, or `occluded`). Each retry is counted in calls and `retries`. A driver never repeats a write whose effect is unknown.
5. Warm-ups and diagnostic tasks are reported but excluded from totals. Failures are listed verbatim.

## Visible-result variants

The fixture's `result=` query shows what a page does after a recorded action. The original pages
are `silent`: the action is recorded and nothing appears, so an observation cannot confirm it. The
variants show the result at once (`visible`) and are scored separately:

| Task | Variant | Page | Status line the Schlub script waits for |
| --- | --- | --- | --- |
| T6 | `T6-visible` | `spa?seed=N&result=visible` | `Order 2 cancelled` |
| T7 | `T7-visible` | `dupes?seed=N&result=visible` | `Editing Gamma` |
| T8 | `T8-visible` | `scroll?seed=N&result=visible` | `Message 9 archived` |

Each variant uses its original grader, instruction and script. For Schlub, the script's write
action carries `expect: { kind: "visible", target: { role: "status", hasText: ... } }`, so a missing
result is reported as `outcome_unknown` or `deadline` rather than passing silently. The silent scripts
are unchanged. Playwright and agent-browser run their existing scripts for the variants, so their
variant rows are not waiting for the status line. Compare variant rows within a tool, not across tools.

Variant rows get their own cells and summary rows. They are excluded from the 8-task totals and the
recovery totals, the same as the diagnostic tasks.

## Recovery measures

These measures record what happened after a write or a verification timeout. They come from the
rows, so a published `rows.jsonl` can be recomputed.

| Measure | Definition | Controller rows | Agent rows |
| --- | --- | --- | --- |
| `passedButReportedFailed` | Graded pass, and the final report said failure | The last recorded call was not `ok` | `RESULT: failed` (or no `RESULT` line) in the final message |
| `repeatedWrite` | The ledger has more entries than the grader expects, or an exact `[action, item]` pair occurs twice | Ledger | Ledger |
| `verificationTimeouts` | Tool results whose error code is `outcome_unknown` or `deadline` | Recorded call results | Tool results in the transcript |
| `verificationTimeoutMs` | Sum of those results' `detail.waitedMs`; the call's elapsed time when `waitedMs` is absent | Recorded call results and elapsed time | Transcript `waitedMs`; `null` if a timeout has none, because the reader keeps no per-call duration |

Rules that keep the measures honest:

- **Expected writes come from the grader.** Each task's `expectedLedger` mirrors its grader's exact
  expectation (`tasks.mjs`). `report.test.mjs` checks that every grader accepts its own expectation.
  No label is compared beyond the exact pairs.
- **`repeatedWrite` is literal.** An extra entry is counted whatever its action, including a consent
  entry or a wrong-target write. The grader still decides the pass, so these rows also fail.
- **The server grade is independent of the driver.** A controller row's `pass` needs the driver to
  finish, but `serverPass` comes from the ledger alone and is computed even after a driver error.
  The recovery measures use `serverPass`, so a write that reached the server behind an error answer
  counts as passed but reported failed (`gradeControllerRun` in `lib/measures.mjs`).
- **Null is not zero.** A measure that cannot be derived is `null`, with the reason in the row's
  `unmeasured` object. Playwright and agent-browser return plain text, so both verification measures
  are `null` for them. Rows from before these measures existed are also unmeasured. Summaries count
  unmeasured rows separately.
- **Unknown reports stay separate.** `claimedDone` is `null` when the agent run produced no final
  result (killed or cut off). It is `false` only when a final result exists without a `RESULT: done`
  line. A pass with an unknown report is `passedButReportedFailed: null`.
- **Agent measures are computed when a run finishes.** They are derived from the in-memory transcript
  and stored in the row, so a published `runs.jsonl` still carries them. Transcripts are not published.
- **Batches count once.** A Schlub `batch` result is one tool result. Its error code is the failing
  step's code, and nested step records are not counted separately.

Run `npm test` to check the derivations against synthetic positive and broken controls. The live
form of the timeout control is a `result=noop` page, where the status line never appears: Schlub
returns an `outcome_unknown` envelope with `detail.waitedMs`, which the derivation counts.

## Known asymmetries

Read these before comparing numbers.

- **Playwright snapshots by file.** `browser_navigate` and `browser_click` return a link to a snapshot file under `.playwright-mcp/`, plus a diff. The driver calls `browser_snapshot` when it needs refs. File contents are not counted as response bytes.
- **Playwright T1 row pitch.** The driver scrolls the Results list by `index * 40` px, assuming the list's 40 px row pitch from the page contract. Schlub's `scroll ... to` needs no pitch.
- **Wait after scroll.** The Playwright and agent-browser T1 drivers wait for the target item's text after each scroll, before snapshotting. Without the wait, agent-browser deleted the wrong row in one seed (run 1, seed 2: a stale recycled row). The Schlub driver does not add this wait. Its `act` carries an `expect` check (count 0 after delete), and the driver reads that result.
- **Form fills.** Playwright's `browser_fill_form` fills the three T3 fields in one call. agent-browser fills each field with its own command, which is how that CLI works.
- **Observe-first on T2 (Schlub).** The Schlub driver observes before buying, so it can see the cookie dialog. That observation is counted as a call.
- **Startup.** MCP startup is `initialize`. CLI startup is the `--version` probe and is not in wall time. Browser launch falls inside the first call's wall time for every tool. The startup column is not comparable across tool kinds.
- **Per-call process for agent-browser.** Each command is a new process, so its wall time includes CLI process startup on every call.
- **Late banner.** For measured seeds 1 to 5, the fixture's late banner appears 395 to 558 ms after load, so it never covers Buy in the matrix. The occlusion path runs only in the diagnostic tasks `T2-now` and `T2-fast`.
- **Memory.** cgroup `memory.peak` includes page cache charged to the slice. Read it as an upper bound on the run's footprint.
- **Chrome flags.** Each tool launches Chrome with its own flags: Schlub's own launch, Playwright `--headless --isolated --sandbox`, and agent-browser `--headless=new`. Flags are not normalized. Each browser argv is recorded in `manifest.json`.
- **List item formula.** T1 uses `40 + 7 * seed` from the task spec. The S3 gate uses `20 + 7 * seed`. The matrix follows the spec.
- **Variant scripts.** The visible-result variants use the Schlub script's status expectation only. Playwright and agent-browser run their silent scripts (see [visible-result variants](#visible-result-variants)).

## Unit tests

`npm test` runs `lib/report.test.mjs` with the node test runner, with no dependencies. The tests use
synthetic rows built the way the runners build theirs. They cover a positive control (a pass with a
claimed done and one write, no flags), a passed-but-reported-failed row, a repeated write, a false
success, verification timeout accounting, null measures staying null, diagnostic and variant rows
outside the totals, the expected writes against each grader, and the Schlub driver's expectation for
the variants (silent scripts unchanged).

The script is `node --test "lib/*.test.mjs"`. The bare `node --test lib/` form does not work on
Node 24: it treats the directory as a module path.

## Grader self-check

`lib/selfcheck.mjs` builds controls from the live fixture truth endpoints for every task and seed:

- positive, which must pass;
- wrong target, empty and duplicate, which must fail;
- task-specific controls, such as accepted consent, wrong size, a missing answer row, or a write during a read-only task.

Where an empty ledger is the correct outcome (cart seeds that are out of stock), the check reports
that and requires a pass. A control that does not behave as expected exits non-zero. The output
ends with `SELF-CHECK PASS: N controls` when every control behaves.

## Limits

- Not powered. Five seeds per task, and with n = 5 the nearest-rank p95 equals the maximum.
- One host, one Chrome build and one workspace revision per run.
- Scripts are hand-written. A different competent script would change the numbers.

## Known gaps

- The profile census in `manifest.json` counts every `/tmp/schlub-*` directory on the machine, so other Schlub sessions appear in it. The per-run profile fields in `rows.jsonl` are the authoritative check.
- `BENCH_PLAYWRIGHT_CLI` and `BENCH_AGENT_BROWSER` have no defaults. Preflight stops with a message when a selected tool's path is unset.

## Agent layer

`agent/run.mjs` gives the same eight tasks to a model that chooses its own calls. It is a **pilot**: it measures real model requests and tokens on the same tasks, but it is not powered to show a difference in success rate.

One run is one fresh Claude Code headless session (`claude -p`) with exactly one browser tool:

| Tool | How the model reaches it |
| --- | --- |
| `schlub` | `schlub mcp --allow-origin <fixture> --engine /usr/bin/google-chrome`, over MCP. Only its tool descriptions and server instructions. |
| `playwright` | `@playwright/mcp --headless --isolated --executable-path /usr/bin/google-chrome --sandbox`, over MCP. Only its tool descriptions. |
| `agent-browser` | The CLI through the Bash tool (allowed only as `Bash(agent-browser:*)`). Its own core skill (`agent-browser skills get core`) is appended to the system prompt, because the CLI's documentation says to read it before any command. |

Held equal: the model, the base system prompt (in `run.mjs`), the task text, the fixture page and seed, the grader, the turn limit (40) and timeout (300 s), the Chrome binary with its sandbox on, and session isolation. The isolation flags are `--setting-sources ""` (no user or project settings), `--strict-mcp-config`, `--tools` (no built-in tools except Bash for agent-browser), `--disable-slash-commands` and `--system-prompt` (replaces Claude Code's own prompt). Each run uses an empty working directory, so no `CLAUDE.md` is found. A run whose initial tool list is not exactly the tool under test is marked invalid and never counted as a pass.

Measured from the stream-json transcript:

- model requests (distinct assistant message IDs);
- tool calls and tool-result bytes;
- input tokens, with uncached, cache-write and cache-read counts kept separately, and output tokens;
- the CLI's reported cost;
- wall time;
- CPU and peak memory of the whole run's cgroup (the Claude Code client, the tool and the browser).

Success comes only from the fixture's server-side ledger and, for T5, a machine-checkable `ANSWER:` line. A run that ends with `RESULT: done` but fails the grader is counted as a **false success**.

```sh
cd bench
BENCH_PLAYWRIGHT_CLI=/path/to/@playwright/mcp/cli.js BENCH_AGENT_BROWSER=/path/to/agent-browser \
node agent/run.mjs --out /path/to/out --seeds 3 [--tools ...] [--tasks ...] [--model claude-haiku-5-5]
```

The recovery measures are derived from each run's transcript when it finishes, and stored in its
row. Results from before these measures existed have them unmeasured. `--report` recomputes the
summary from `runs.jsonl`.

This needs a logged-in `claude` CLI and costs model usage; ordinary verification never runs it. Outputs: `summary.md`, `summary.json`, `runs.jsonl` (one row per run, resumable: rerunning the command skips finished runs), `manifest.json` and `transcripts/` (full stream-json per run, kept local because it repeats page content and local paths).

Limits of the agent layer:

- One model, one sampling configuration and three seeds per task. Read success differences as inconclusive.
- Input tokens include the fixed per-request cost of each tool's descriptions or skill text, which is the point of measuring them. Cache reads make repeated tool lists cheap in money but not in context.
- Claude Code adds its own tool-calling wrapper. Other hosts will differ.
- The agent-browser arm pays for Bash's own tool description and a CLI process per command. That is how the tool is meant to be used, not an artifact.

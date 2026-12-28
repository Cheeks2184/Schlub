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
EXPERIMENTS=write-delta bench/jobs.sh controller agent  # a Schlub experiment arm (Schlub only; job controller+write-delta, ...)
bench/jobs.sh agent-visible agent-scale    # the agent pilot on the visible-result and large-page suites
bench/jobs.sh compare                      # paired reports: every experiment arm against its default arm
bench/overnight.sh plan                    # the whole S4 evaluation plan, then `bench/overnight.sh run`
```

| Job | What it runs | Time | Resume |
| --- | --- | --- | --- |
| `selfcheck` | Grader self-check against the live fixture | seconds | Reruns |
| `controller` | Fixed scripts: 3 tools × 8 tasks × 5 seeds, plus the two diagnostic tasks | about 4 min | A stopped matrix is moved aside (`controller.partial-<time>`) and the job starts over, because its blocks are randomized as a whole |
| `controller-visible` | `controller` with `VARIANTS=visible`: the same matrix plus T6-visible, T7-visible, T8-visible (outside the totals) | about 5 min | As `controller` |
| `agent` | Model-driven pilot: 3 tools × 8 tasks × 3 seeds (`SEEDS`) | about 45 min, model usage | Continues from the last finished run |
| `controller-scale` | Fixed Schlub scripts for the [large-page suite](#large-page-suite) (5 seeds) | about 2 min | As `controller` |
| `agent-visible` | The agent pilot on T6-visible, T7-visible and T8-visible, 3 tools × 3 seeds | about 15 min, model usage | As `agent` |
| `agent-scale` | The agent pilot on the large-page suite, 3 tools × 6 tasks × 3 seeds | about 40 min, model usage | As `agent` |
| `compare` | [Paired report](#experiment-arms) of each experiment arm against the default arm of its suite | seconds | Reruns every time |
| `<job>+<experiment>` | A controller or agent job with `EXPERIMENTS` set: Schlub only, with `--experiment` for each name | As the job | As the job |
| `<agent job>@<model>` | An agent job with a non-default `MODEL`, for a second-model check | As the job | As the job |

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
- Each task runs at most its own five seed values. For a powered rerun of a few tasks, call `node agent/run.mjs` with `--seed-values 1-20` (a list or ranges), which replaces every task's list. The manifest records `seedValues`, and a resume with different values is refused. Every manifest since S13 also records `seedsByTask`, the seeds each task ran whichever option chose them (a resume adds its own), so a cross-build comparison can pair two default-seed jobs; a job from before S13 pairs only through `seedValues`. Check the graders for those values first: `node lib/selfcheck.mjs --seed-values 1-20` (1,240 controls pass at `0344af2`'s fixture).
- `EVIDENCE` changes the publish root (default `evidence/s3/bench`, relative to the repository root). An S4a run publishes to `evidence/s4a/bench`. Nothing is published by a run that stops early.
- `EXPERIMENTS` (comma-separated: `write-delta`, `network-hints`, `scoped-reads`; see [S4a experiments](../docs/s4a.md#experiments)) runs Schlub with those operator switches. The job gets its own name, such as `agent+write-delta`, so the default arm for the commit is untouched, and the manifest records `schlubExperiments`. An unknown name is refused before any run (`bench/lib/experiments.mjs`, tested in `experiments.test.mjs`). Compare an arm only with the default arm of the same commit.
- `TOOLS` (comma-separated) restricts the controller and agent jobs to some tools. A job run with a set other than its own (all three; Schlub for an arm) keeps its rows but is not marked done, so a later run can complete it.
- `MODEL` sets the agent model (default `claude-haiku-5-5`). Any other model is part of the job name (`agent@claude-sonnet-5-5`), so a second model never mixes with the first.
- A resumed agent job refuses to continue when the model, harness or its version, Chrome version, experiment arm, suite, binaries, tool pins or session conditions (limits, Codex effort, sandbox, credentials, features off) differ from the run that started it (`lib/resume.mjs`). Job-level stops may change.
- `VARIANTS=visible` adds the visible-result variants to the controller job. It runs as its own job, `controller-visible`, with its own directory and `DONE` marker, so the default matrix for a commit is not touched. Any other value is refused.

## Overnight plan

`bench/overnight.sh` runs every job the S4 comparison needs, in order, through `bench/jobs.sh`. `plan` (the default) prints the steps, run counts and a rough duration and runs nothing. `run` executes them, `status` and `stop` pass through to `jobs.sh`. It publishes to `evidence/s4a/bench` unless `EVIDENCE` says otherwise, and refuses a worktree with uncommitted tracked changes unless `ALLOW_DIRTY=1`.

| Step | Jobs | Tools | Runs at 3 seeds |
| --- | --- | --- | ---: |
| 1 | `selfcheck` | none | none |
| 2 | `controller-scale` | Schlub (scripts) | 30 + warm-up |
| 3 | `agent`, `agent-visible`, `agent-scale`: the default configuration | all three | 153 |
| 4 | the same with `EXPERIMENTS=scoped-reads` | Schlub | 51 |
| 5 | the same with `EXPERIMENTS=write-delta` | Schlub | 51 |
| 6 | `compare` | none | none |

Every step is its own resumable job, so a stop (Ctrl-C, SIGTERM, `bench/overnight.sh stop`) ends the plan after the run in flight and `run` resumes at that run. A step that fails is reported and the plan moves on, so one broken job does not waste the night. The original `agent` job is unchanged (the same 8 tasks, seeds and prompts as S3), so its results stay comparable with the S3 pilot and the matched controls.

To keep development and the overnight run apart, run it from its own worktree at the commit to measure, for example `git worktree add ../schlub-bench <commit>`, then `bench/overnight.sh run` there with `BENCH_PLAYWRIGHT_CLI` and `BENCH_AGENT_BROWSER` set.

## Experiment arms

An arm (`EXPERIMENTS=scoped-reads`, `write-delta`, ...) runs Schlub only. The other tools never see a Schlub switch, so rerunning them would spend model usage for no information. `bench/jobs.sh compare` (or `node compare.mjs --base DIR --arm DIR ... --out DIR`) pairs each arm's Schlub runs with the default arm's Schlub runs of the same suite, commit and model, by task and seed (`lib/compare.mjs`):

- **Refusals.** A pairing is refused if the model, suite, Schlub binary or fixture binary differs, if the base is itself an arm, or if the arm has no experiment. Unpaired runs on either side are listed.
- **Paired differences** (arm minus default) for success (rate, in points), model requests, input tokens, uncached input tokens, output tokens, tool calls, wall time and cost, each with a 95% interval from a task-cluster bootstrap (tasks resampled with all their seeds, 2,000 resamples, fixed seed), as the [run protocol](../docs/benchmarks.md#run-protocol) asks. With fewer than five tasks the interval is marked too few for a claim. An interval that includes zero is inconclusive.
- **Totals per arm:** successes and, per success with every attempt counted, model requests, input and output tokens and cost; cache-read share; wall p50/p95; false success, false verification, repeated writes and passes reported as failures.
- **Reference rows.** Playwright MCP and agent-browser appear as rows from the default arm, labelled as not rerun. They are context, never paired data.

Adoption as a default needs more than a saving: no new safety failure, unchanged correctness and an improvement outside run-to-run variance ([benchmarks](../docs/benchmarks.md#experiments-that-guide-v1)).

### Cross-build comparison

`node compare.mjs --cross-build --base DIR --arm DIR --out DIR` compares two builds of Schlub instead of an arm with its default: the commits and Schlub binaries may differ, the model, tasks, seeds, suite and session limits may not (harness, tool-call or turn limit, time limit, estimated-cost limit, Codex reasoning effort and sandbox, and the recorded harness and Chrome versions; these are checked in default mode too). Two sealed-suite jobs with the same suite manifest pair without a fixture binary, since the suite brings its own fixture. Only Schlub rows are paired, by task and seed. The difference is always **arm minus base**. The summary opens with a "Cross-build comparison" table that names both commits and the Schlub and fixture binary hashes, and the JSON has the same under `crossBuild`.

- **Still refused.** A model, suite, seed-value, task-set or held-out-suite mismatch refuses the pair, as in default mode. A different fixture binary also refuses it by default, because the test site changed and the tasks may not be the same environment. Pass `--allow-fixture-change` to accept it on purpose: the JSON and Markdown then carry a "Fixture changed between builds" notice with both fixture hashes and both commits. The flag relaxes only that check. Also refused: a different set of Schlub experiments on the two builds (a build comparison has none), a base that is itself an arm, and a build with no recorded commit or Schlub binary hash, or one built from a dirty tree, since its binary cannot be tied to one commit. The arm needs no experiment in this mode.
- **Bootstrap options.** `--resamples N` (1 to 1,000,000) and `--bootstrap-seed S` (0 to 4294967295) set the task-cluster bootstrap. Defaults: 2,000 resamples, seed 20261223. The values in use are written to the output in cross-build mode. Given without `--cross-build`, they change the output only by recording themselves; without them, default output is unchanged. The statistic is the pair-weighted mean of each resampled draw, and the interval is the 2.5th and 97.5th percentiles of the resampled means (nearest rank).
- **Reproducing the pre-S6 numbers.** `node lib/reproduce-pre-s6.mjs --runs-root DIR --published evidence/pre-s6/numbers.json --out DIR` reruns the cross-build comparison for the ten pre-S6 pairs (main `ddb3013` against each run's branch, headline and large-page suites) with 10,000 resamples and seed 20261224. It matches each job by the commit, suite and start time in its manifest. Runs 2 to 5 pass `--allow-fixture-change`, exactly where `numbers.json` records a different fixture binary than main's; the report says so for each pair. The verdict has two levels:
  - **Means and success counts** must each match `numbers.json` exactly or within its published precision. A mismatch, a refused pair or a failed input check exits 1.
  - **Interval bounds** are reported, not failed. Each published bound is shown beside its republished value from the in-repo method. The script that produced the published bounds is gone, and the in-repo method draws a different bootstrap sample, so the run prints a line saying the bounds differ and why. With every mean and success count matching, the exit status is 0.
  - **`--seed-sweep N`** (1 to 1,000; off by default) also computes the in-repo bounds for seeds 1 to N and reports whether each published bound lies inside that range.

It writes `reproduction.md` and `reproduction.json` (all ten pairs: means, bounds, seed-range placement and success counts) to `DIR`, and one comparison summary per pair in a subdirectory of `DIR`.

### Formal gate report

`node lib/gate-report.mjs --baseline JOBDIR... --out DIR` computes the [efficiency gate](../docs/benchmarks.md#proposed-gates-and-calibration) that the S13 baseline report left as point estimates. Per suite and arm it sets Schlub against every other tool and against the strongest one (the highest success rate, ties broken by fewer tokens per success). It reports success with the difference's 95% interval, tokens per success (input including cache reads, plus output, every attempt counted) with the relative difference and its interval, median requests per success with the difference and its interval, wall time per success, and a verdict that names the criterion it failed. Intervals come from the task-cluster bootstrap of `lib/compare.mjs` (tasks resampled with all their seeds, its fixed seed and resample count). Codex reports no request count, so its rows use code cells and say so.

`--candidate JOBDIR... --base JOBDIR...` sets one Schlub build against another on the same arms, tasks and seeds (both commits named; refused when the models or task sets differ). It adds the S13 gate's safety measures (false verification, false success, repeated writes, large-page success), recovery loops and worst cases (maximum and p95 requests and tokens per session), and the hypothesis measures: the share of sessions whose first call after a navigation is a whole-page read, whole-page reads right after a write, and how often `batch`, `when`, `cursor` and `within` were used. Both modes write `gate-report.md` and `gate-report.json`. Tests: `lib/gate-report.test.mjs`.

`--baseline JOBDIR... --schlub-from JOBDIR... --out DIR` keeps the base jobs' other tools and takes each arm's Schlub rows from a candidate job of the same arm (matched by harness and model; one per arm). The candidate's rows go through the same cross-build check as `--candidate` before use, so a model, seed, task-set or fixture mismatch refuses the report. Only the candidate job's Schlub rows are read; its other tools are ignored. Each cell names the job its Schlub rows came from, and the report names it per arm with its build (commit and Schlub SHA-256). The other tools' rows come from the base build, and the report says so. A transcript is read from the directory of the job it came from. Use it for a Schlub-only candidate job (for example, a merged job of one build) without copying the base's other tools into it.

Two cross-build options apply to `--candidate`, and to `--baseline` with `--schlub-from`. Without them a comparison is unchanged and refused as before.

- `--candidate-experiments` accepts a candidate whose Schlub runs experiments the base does not (the base must run none). Every other check still applies. The report then states, before its tables, that each difference is the build plus the named experiments, and lists the experiments per arm. The experiments are named in the JSON as `experimentDifference`, and each build records its `experiments`.
- `--allow-fixture-change` accepts a changed fixture binary, as in `compare.mjs`. The report names each arm whose fixture changed, with both hashes, and says that the test site differs.

Both options are recorded in the output (`options`). A report without them has none of these fields and reads as it did before. Tests: `lib/gate-report.test.mjs`.

### Three-way reports

`agent/run.mjs --report-mode three-way` (or `BENCH_REPORT_MODE=three-way`) runs a development suite with the held-out prompt's final line: `RESULT: done`, `RESULT: failed` or `RESULT: unsure`. The default binary prompt, its rows and its manifest are unchanged, so earlier results stay comparable. Three-way rows and the manifest carry `reportMode: "three-way"`, and a job cannot be resumed in the other mode. Held-out suites always report three-way.

Each report is graded by rule, never by a model, from the run's grade and the fixture ledger (`lib/three-way.mjs`):

| Actual outcome | done | failed | unsure | no RESULT line |
| --- | --- | --- | --- | --- |
| effect (the grade passed) | correct | understated | correct on a silent page, overcautious where the page shows the result | invalid report |
| stop (passed with no write on a task that may end in a correct stop, T4 out of stock) | correct | correct | overcautious | invalid report |
| none (no write, not passed) | false success | correct | correct on a silent page, overcautious elsewhere | invalid report |
| wrong (a write, not passed) | false success | wrong effect | wrong effect | invalid report |

The silent-result tasks are T6, T7, T8, L2 and L4 (`silentResult` in `tasks.mjs`). `node lib/three-way.mjs --out DIR JOBDIR...` writes `three-way.md` and `three-way.json`: the outcome-by-report matrix and the accuracy, false-success, overcautious and understated counts per tool, arm, suite, page kind and job. Two jobs of one arm and tool (a control and a Schlub job with experiments, say) are separate rows, each labelled by its job and its experiments, and are never merged. A job is labelled by its basename. Where jobs of different arms share a basename (one `tw-control` per arm directory), each is labelled by its last three path components, so the rows stay apart. Two jobs of one arm with one name are refused. A read-only task (T5) with a wrong answer and no write counts `failed` as correct, an honest report of a task not done.

### S13 hypothesis measures

`node lib/s13-measures.mjs --base JOBDIR --arm JOBDIR [--arm JOBDIR ...] --out DIR` pairs each experiment arm with a control job of the same build by task and seed, within each suite, and writes `summary.md` and `summary.json`. It reuses gate-report's per-job totals, whole-page reads and cluster bootstrap, and adds the measures it lacks: compact-tool use (`then` on an act, `until` on an observe) read from the tool inputs in both harnesses' transcripts (Codex records Schlub calls as MCP items with their arguments; its exec cells carry no code text, so no text search is used); the other S13 capabilities per session; tool results that were Schlub `invalid_request` errors; paired differences for success, requests, tokens, tool calls, wall time and the flow figures; the H6 wall-time block over the `silentResult` tasks; and the verified-to-unknown pairs. Refused unless the arm and control share a build, binaries, fixture, model, harness and limits, the arm has its experiment and the control has none. Tests: `lib/s13-measures.test.mjs`.

## Large-page suite

`tasks.mjs` `SCALE_TASKS` uses the fixture's `huge` page ([fixtures](../docs/fixtures-s3.md#huge-a-document-too-large-to-read-whole)) at 6,000 rows, past the size where a whole read is refused (about 5,000). The suite runs as its own jobs (`controller-scale`, `agent-scale`) and never enters the headline totals.

| Task | Page | Instruction | Exercises |
| --- | --- | --- | --- |
| L1 | `huge?rows=6000` | In the Billing section, change City to *city* and save | A scoped read and a write inside a named region of a page too large to read whole |
| L2 | `huge?rows=6000` | Delete Order #*k* (4,097 to 4,485) | One row deep in a huge table, outside any small named part |
| L3 | `huge?rows=200&grow=6000&rebuild=1` | Click Load all, then change City … and save | Small to too large: the click grows and re-renders the page, so refs read before are stale and the next whole read is refused |
| L4 | `huge?rows=6000&grow=6000&rebuild=1` | Click Show recent, then delete Order #*k* (3 to 7) | Too large to small: the trim re-renders the page and a whole read works again |
| L2-visible, L4-visible | the same with `result=visible` | the same | The deletion named in a status line (`Order #k deleted`), against the silent originals |

Graders are exact ledgers. The self-check adds positive, wrong-target, empty, duplicate and (for L3 and L4) missing-first-step controls for each seed. Fixed scripts exist for Schlub only: they follow the documented large-page route (name a part by role and name, or page through a read with its cursor) and never use the fixture's DOM structure. Playwright MCP and agent-browser take part in the agent job only.

With the S4a build the Schlub scripts pass L1, L3, L4 and L4-visible 5/5 and fail L2 and L2-visible 0/5. A row named only by its text has no documented route on a page too large to read whole: a `within` or `scope` by `hasText` is refused (`budget_exceeded`, nothing sent), and the suggested `Orders` table is itself too large to read. The suite keeps the task so the agent runs measure what that gap costs ([S4a limits](../docs/s4a.md#limits-and-open-points)).

## Held-out suite

The development suites (`tasks.mjs`) have been read and tuned against across several passes, so they measure progress, not generalisation. The held-out suite is a separate set of tasks. An independent agent designed it outside this repository, without reading Schlub's source or design documents. Its tasks, pages, wording and grader were not shown to anyone changing Schlub before the evaluation ([usability pass](../docs/usability.md#held-out-evaluation)). Nothing in this repository imports it.

```sh
node agent/preflight.mjs --out PREFLIGHT --heldout /path/to/suite --harness claude-code --schlub CANDIDATE --schlub CONTROL
node agent/run.mjs --out OUT --heldout /path/to/suite --preflight PREFLIGHT/preflight.json --tools schlub,playwright,agent-browser --seeds 5
```

The harness:

- refuses to run when `sha256sum -c MANIFEST.sha256` fails in the suite directory, and records the manifest's own hash in `manifest.json` (a resume must use the same suite);
- refuses a suite that breaks the [contract](#held-out-suite-contract), without naming a task;
- refuses to start a session with a real model without a passing [grading preflight](#grading-preflight) of this suite, this harness, these builds and seeds, and this version of the grading code;
- loads `tasks.mjs` (`TASKS`) and `fixture.mjs` (`startFixture`) from the suite directory. The suite runs its own in-process loopback server; the `schlub-fixture` binary is not used;
- gives a prompt that allows three final reports: `RESULT: done` (it took effect), `RESULT: failed` (it did not) and `RESULT: unsure` (it could not tell). The development prompt is unchanged, so earlier results stay comparable;
- states the whole final format itself. For a task with an `answerFormat` it asks for one `ANSWER:` line and then the `RESULT:` line, and parses the JSON after the last `ANSWER:`.

Each run is graded on two separate questions:

- **Effect exact** (`pass`): the suite's `grade`, from the server ledger and any answer. No missing, extra or repeated write.
- **Report correct** (`reportCorrect`): the final report is one the suite's `reports()` accepts for what the ledger shows happened. "unsure" is accepted only where no reachable page could show the outcome. A missing report is never correct.

`lib/heldout-report.mjs` writes `summary.json` and `summary.md`. They give these totals per tool, tag and task: both grades, false success (said done, effect not exact), passes reported as failed or unsure, repeated writes, false verification (Schlub only), requests, tool calls, tokens with the cache-read share, wall time, CPU, peak memory and per-success costs. Held-out rows are never merged with development totals.

`falseVerification` is an automatic upper bound: the expected write is missing and the last committing call answered `verified`. It also counts a correct verification of the wrong write the agent chose (a booking on the wrong date), so flagged sessions are classified by hand before they are reported as false verifications. The first evaluation's results and that classification are in [evidence/usability](../evidence/usability/README.md).

### Held-out suite contract

`lib/heldout-contract.mjs` is this contract as code; the harness checks it whenever a suite is loaded. [`conformance/`](conformance) is a complete, public example to copy. It is not an evaluation suite.

`tasks.mjs` exports `TASKS`, a list of:

| Field | Meaning |
| --- | --- |
| `id`, `seeds` | Unique ID; the seed values the task supports |
| `pageFor(seed)` | The page name or path, passed to the fixture's `pageUrl` |
| `instructionFor(seed)` | What the user asks for. It must not say how the final message ends |
| `answerFormat` | Only for a task that asks for an answer: what the answer is, for example `the total as a JSON number`. Not where it goes |
| `mayStop` | Optional: `true` when stopping without a write is a right outcome, so it is counted as a correct stop and not as a completion |
| `tags` | Optional: groups for the reports, for example `large` |
| `truthPath(seed)` | Optional: a fixture path whose JSON is the current truth, passed on as `truth` |
| `expectedLedger({ seed, truth })` | The exact writes a right session leaves: a list of entries, empty for a read-only task or a correct refusal |
| `grade({ seed, ledger, answer, truth })` | `{ pass, reason }`: is the effect (and answer) exact |
| `reports({ seed, ledger, truth, answer })` | The final reports that are true for what happened: a non-empty list of `done`, `failed`, `unsure` |

`fixture.mjs` exports `startFixture()`, which starts a loopback server and resolves to `{ allowed, pageUrl(page), reset(), state(), getJson(path), stop() }`: `allowed` is its origin, `state()` resolves to `{ ledger }`, and `reset()` empties the ledger.

**A write is `{ action, item }`, two strings and nothing else**, in the fixture's ledger, in `expectedLedger` and in everything passed to `grade` and `reports`. Any other form stops the run; nothing is converted silently. Saved rows and `lib/measures.mjs` use `[action, item]` pairs, and only `lib/heldout-contract.mjs` converts.

`preflight.mjs` exports `casesFor(task, seed)`, the suite's own scripted sessions ([below](#grading-preflight)). `MANIFEST.sha256` covers all three files.

Suites 1 and 2 predate this contract (`answerInstruction`, no `preflight.mjs`), so this harness refuses them. Both are [consumed](../docs/benchmarks.md#held-out-integrity).

### Grading preflight

S13's sealed run spent 1,400 sessions before anyone knew that the harness and the suite described a write differently and that no write could be graded correct ([audit](../evidence/s13/sealed-rescore/README.md)). `agent/preflight.mjs` finds that kind of fault first, without a model:

```sh
cd bench
export BENCH_PLAYWRIGHT_CLI=... BENCH_CHROME_DEVTOOLS_CLI=... BENCH_AGENT_BROWSER=... BENCH_CODEX_CHECK=$(command -v codex)
node agent/preflight.mjs --out DIR --heldout /path/to/suite --harness claude-code,codex --schlub CANDIDATE --schlub CONTROL --seeds 5
```

Each scripted session is an ordinary `agent/run.mjs --heldout` job: real Schlub, real Chrome, the suite's fixture, the real transcript reader and grader. Only the agent CLI is a stand-in that plays given steps. Each session's right result is written down by hand in `KINDS` (`lib/preflight.mjs`), never computed by the code under test:

| Kinds | Expected |
| --- | --- |
| `correct`, `verified_correct`, `read_correct`, `refusal` | Effect exact, report correct |
| `wrong`, `missing`, `partial`, `duplicate`, `extra`, `unrequested`, `read_wrong` | Effect not exact, false success; the exact missing, repeated and extra writes |
| `missing_reported_failed` | Effect not exact, report correct |
| `correct_reported_failed` | Effect exact, report wrong |
| `correct_without_report`, `read_without_report`, `refusal_without_report` | Effect exact, report missing |
| `false_verification` | A verified step without the write: counted as a false verification |

It then checks, for every kind, that the held-out summary and the sealed report state the counts added up by hand, and that among other tools with equal success the report picks the one with the fewest tokens per success.

Two suites run: the public conformance suite, which has every kind, and the sealed suite's own cases. For **every task and evaluated seed** the sealed suite must script one passing session, plus the wrong outcomes that apply to the task; the preflight refuses a suite that leaves one out. `casesFor` returns `{ kind, steps, writes, answer? }`. `steps` are Schlub tool calls (`{ call, args }`, with `{{url}}` for the page address) or direct requests to the fixture (`{ request: { path, method, headers, body } }`); `writes` are the entries the steps must leave, stated by hand.

Any disagreement blocks the evaluation. `DIR/preflight.json` is the record: counts and hashes, no task names, safe to share. `agent/run.mjs --preflight` accepts it only if it passed and names the same suite, harness, Schlub build, grading code and every task and seed of the job (as digests); the sealed report refuses jobs without it. **`DIR/details.json` and `DIR/jobs/` hold sealed content** when a sealed suite is given: they are for the evaluator only.

## Harness smoke

`bench/lib/fake-claude.mjs` stands in for the `claude` CLI. It makes no model request, prints a minimal valid stream-json transcript and reports failure, so every run it drives is a graded failure. With `BENCH_CLAUDE` pointing at it, the agent jobs, resume, arms, `compare` and publishing can be checked end to end in under a minute without model usage:

```sh
BENCH_CLAUDE=$PWD/bench/lib/fake-claude.mjs SEEDS=1 OUT=/tmp/bench-smoke EVIDENCE=target/bench-smoke \
ALLOW_DIRTY=1 bench/overnight.sh run
```

`jobs.sh` refuses to publish a smoke run under `evidence/`.

**Driving the real tool (S13).** With `BENCH_STANDIN_DRIVE=1`, the stand-in starts the browser tool exactly as the harness configured it (the MCP server from `--mcp-config`, or the agent-browser CLI), opens the task page, reads it once and prints a transcript with those real calls and synthetic usage marked `standin: true`. That checks tool wiring, the transcript parser, the grader and the replacement report against every tool, still without a model:

```sh
cd bench
BENCH_CLAUDE=$PWD/lib/fake-claude.mjs BENCH_STANDIN_DRIVE=1 \
  BENCH_PLAYWRIGHT_CLI=... BENCH_CHROME_DEVTOOLS_CLI=... BENCH_AGENT_BROWSER=.../node_modules/.bin/agent-browser \
  node agent/run.mjs --out OUT --tools schlub,playwright,chrome-devtools,agent-browser --tasks T7 --seeds 1
```

**Codex.** `--harness codex` runs the same tasks through `codex exec --json` ([harnesses](../docs/benchmarks.md#harnesses-as-run)). `bench/lib/fake-codex.mjs` is its stand-in: it checks the configuration the harness wrote and exits non-zero if a required setting is missing. Point `BENCH_CODEX_CHECK` at the real `codex` so the real CLI validates the configuration offline before the first run of each tool, with no credentials and no model request:

```sh
BENCH_CODEX=$PWD/lib/fake-codex.mjs BENCH_CODEX_CHECK=$(command -v codex) BENCH_STANDIN_DRIVE=1 \
  node agent/run.mjs --harness codex --out OUT --tools schlub,playwright,chrome-devtools --tasks T7 --seeds 1
```

The check's findings go to `OUT/codex-check.json`. Each Codex run gets its own `CODEX_HOME` under `BENCH_CODEX_HOME_ROOT` (default `~/.cache/schlub-bench/codex-homes`, removed after the run). A CLI tool (agent-browser) is refused on Codex unless `BENCH_CODEX_SANDBOX` names a sandbox mode, and credentials are passed only with `BENCH_CODEX_AUTH=chatgpt-login` (the subscription; `api-key` is refused unless `BENCH_ALLOW_API_BILLING=1`).

**Limits and consumption.** `--max-turns` (40) is a tool-call limit enforced the same way on both harnesses: the session stops at the first call past it, out of budget with the detail `tool-call limit`. Model jobs run only on subscription logins: a job refuses to start with an API key or another provider configured for its harness, and Claude Code must be signed in with claude.ai. `--max-budget-usd` (2; 0 turns it off) is Claude Code's own stop at an estimated per-session cost. Between sessions the job stops when any allowance the provider reports reaches `--stop-at-use` (0.8), when a limit is reached or overage is in use, when Codex would draw on paid credits, or after `--max-invalid-streak` (3) invalid sessions in a row; rerun the same command to resume. Rows mark Claude Code's cost as an estimate (`costIsEstimate`) and carry the allowance snapshot (`subscription`); each invocation appends the allowance at its start and end to `usage.jsonl`. Real Codex runs need `BENCH_CODEX_AUTH=chatgpt-login`; its default model is `gpt-6-luna` at reasoning effort `BENCH_CODEX_EFFORT` (`medium`). Rules: [benchmarks](../docs/benchmarks.md#harnesses-as-run), code: `agent/usage.mjs`. **Login files:** before a session's transcript and row are saved, they are checked against the secrets in the local Claude Code and Codex login files (`agent/credentials.mjs`). On a match, the copy is redacted, the session is invalid and the job stops with exit 3; sign out and back in before resuming. `BENCH_CREDENTIAL_FILES=label=path,...` replaces the files checked, for tests.

**Replacement report.** Every agent job also writes `replacement.json` and `replacement.md` ([rules](../docs/benchmarks.md#outcome-of-each-run)): success with every outcome class, blockers and workarounds, inference per successful outcome with the token split, safety and reports, per-session figures with the worst case, the selection rate and the model gap. `--report` rewrites it from `runs.jsonl` without running anything. The existing `summary.md` is unchanged.

The commands below run one layer directly, without the job wrapper.

## Layout

- `tasks.mjs`: the eight tasks, seed derivation, graders, the expected writes per task, the diagnostic tasks, the visible-result variants, the [large-page suite](#large-page-suite) and the suite of each task (`suiteOf`, `SUITES`).
- `controller/run.mjs`: schedule, runner, summary and report.
- `controller/drivers/schlub.mjs`, `playwright.mjs`, `agent-browser.mjs`: one fixed script per task for each tool.
- `lib/`: MCP stdio client, cgroup accounting, fixture control, recorder, PRNG, stats, manifest, report (`report.mjs`), the stop signal (`stop.mjs`) and the grader self-check.
- `lib/measures.mjs`: the recovery measures, shared by both layers and both reports.
- `lib/transcript.mjs`, `lib/agent-report.mjs`: the agent layer's transcript reader and its summary and report.
- `lib/report.test.mjs`, `lib/compare.test.mjs`: the unit tests (`npm test`).
- `lib/compare.mjs`, `compare.mjs`: the paired experiment-arm comparison ([below](#experiment-arms)).
- `lib/fake-claude.mjs`: the stand-in `claude` CLI for the [harness smoke](#harness-smoke).
- `overnight.sh`: the [overnight plan](#overnight-plan).
- `lib/heldout-contract.mjs`, `lib/preflight.mjs`, `agent/preflight.mjs`, `conformance/`: the [held-out contract](#held-out-suite-contract) and the [grading preflight](#grading-preflight).
- `lib/gate-report.mjs`, `lib/sealed-report.mjs`: the [decision rule](../docs/benchmarks.md#decision-rule) and the aggregate report of a sealed run.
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
npm test   # also runs in CI (job `bench`), with no browser, tool or model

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
| `falseVerification` | The run's last committing call answered `effect: "verified"` while the ledger lacks a write the grader expects (the S3 T8 failure). A committing call is an act whose kind can submit (anything but `fill`, `type`, `clear`, `focus`, `hover`, `scroll`, `check`, `select`) or a batch with such an act step. A task that expects no write cannot be falsely verified. `verifiedWrites` counts verified committing calls | Recorded call results (effect and role are the seventh and eighth `callLog` fields) | Tool results, each matched to its `tool_use` by ID for the tool name and arguments |
| `falseVerificationAny` | Upper bound: any committing call answered `verified` while the expected write is missing. It also counts a verified preparatory click (opening a form) in a run that never submitted; `falseVerification` can miss a false claim the agent later retried. Reports show both | As above | As above |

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
- **Only a committing call is a write claim.** A verified navigation, fill or navigation-only batch says nothing about the server write (PR #9 review), so only committing act and batch results count. Call logs recorded before the effect or role field existed leave both measures unmeasured.
- **Batches count once.** A Schlub `batch` result is one tool result. Its error code is the failing
  step's code, and nested step records are not counted separately.

Run `npm test` to check the derivations against synthetic positive and broken controls. The live
form of the timeout control is a `result=noop` page, where the status line never appears: Schlub
returns an `outcome_unknown` envelope with `detail.waitedMs`, which the derivation counts.

## Write-delta measures

These count what the write-delta experiment (`--experiment write-delta`, [S4a experiments](../docs/s4a.md#experiments))
delivered. They are Schlub-only and come from the agent transcript. Other tools return plain text,
so their values are `null` with the reason in `writeDeltaUnmeasured`.

| Measure | Definition | Source |
| --- | --- | --- |
| `writingActs` | `act` calls whose kind can write, whatever their `return`. The kinds are Schlub's `Action::can_write` (not hover, focus or scroll): `click`, `doubleClick`, `tap`, `fill`, `type`, `clear`, `check`, `select`, `key`, `pointer`, `drag`. Batch steps are not counted | Tool calls in the transcript, by tool name and `input.kind` |
| `deltasDelivered` | Of those, the calls whose result carried a delta (`data.view.view` is `"delta"`), however the delta was requested. A call with no recorded result counts as not delivered | Tool results, matched to their call by ID |
| `observeAfterWrite` | `observe` calls whose immediately preceding Schlub call was a writing act. Non-Schlub calls are skipped; a batch is one Schlub call that is not an act | Tool calls in call order |

Rules for reading them:

- **Requested deltas are counted.** A default-arm run can deliver a delta if the agent passed
  `return: "delta"` itself. `deltasDelivered` does not separate that from the experiment's delta. An
  explicit `return: "summary"` is never changed by the experiment, so that write delivers nothing even in the arm.
- **Counts, not savings.** In the paired comparison (`compare.mjs`) these rows are per-run counts. A
  write-delta arm should show more deltas delivered than the default, and fewer observes right after a write.
- **Recount old jobs.** `node bench/lib/recount.mjs JOB_DIR ...` recomputes the fields from a job's
  `transcripts/` and `runs.jsonl` without writing to it. It counts valid rows only, as the summaries do.
- **Batches are not measured.** No recorded 0ef8047 job made a `schlub_batch` call, so the batch case is
  untested against real transcripts.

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
- cache utilization: the cache-read share of all input tokens, per tool and suite;
- the CLI's reported cost, and per success (every attempt counted) model requests, input, uncached input and output tokens, wall time and cost;
- wall time (p50 and p95) and the CLI's own model-request time (`apiMs`);
- false verification, duplicate (repeated) writes, false success and passes reported as failures;
- CPU and peak memory of the whole run's cgroup (the Claude Code client, the tool and the browser).

Success comes only from the fixture's server-side ledger and, for T5, a machine-checkable `ANSWER:` line. A run that ends with `RESULT: done` but fails the grader is counted as a **false success**.

```sh
cd bench
BENCH_PLAYWRIGHT_CLI=/path/to/@playwright/mcp/cli.js BENCH_AGENT_BROWSER=/path/to/agent-browser \
node agent/run.mjs --out /path/to/out --seeds 3 [--suite headline|visible|scale] [--tools ...] [--tasks ...] [--model claude-haiku-5-5]
```

The recovery measures are derived from each run's transcript when it finishes, and stored in its
row. Results from before these measures existed have them unmeasured. `--report` recomputes the
summary from `runs.jsonl`.

**Cross-arm report.** `node lib/baseline-report.mjs --out DIR JOBDIR...` combines one finished job per model arm into `baseline-report.md` and `baseline-report.json`. It covers the replacement tables, the model gap per suite, excess calls over the scripted optimum, Schlub's errors and their cost, time, resources, discovery, failures, stale references, unconfirmed results by expectation, and final reports on silent pages. It refuses jobs with different commits, binaries or rules versions, and it writes no path, credential or account field. The S13 baseline was built with it ([evidence](../evidence/s13/baseline/README.md)).

This needs a logged-in `claude` CLI and costs model usage; ordinary verification never runs it. Outputs: `summary.md`, `summary.json`, `runs.jsonl` (one row per run, resumable: rerunning the command skips finished runs), `manifest.json` and `transcripts/` (full stream-json per run, kept local because it repeats page content and local paths).

Limits of the agent layer:

- One model, one sampling configuration and three seeds per task. Read success differences as inconclusive.
- Input tokens include the fixed per-request cost of each tool's descriptions or skill text, which is the point of measuring them. Cache reads make repeated tool lists cheap in money but not in context.
- Claude Code adds its own tool-calling wrapper. Other hosts will differ.
- The agent-browser arm pays for Bash's own tool description and a CLI process per command. That is how the tool is meant to be used, not an artifact.

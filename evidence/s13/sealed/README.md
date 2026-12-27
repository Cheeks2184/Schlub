# S13 sealed confirmation (R1, suite 2)

> **Superseded on 2026-12-27; kept as the historical record of a grading defect.** The official result is the [independent rescoring](../sealed-rescore/README.md) of these same sessions: a formal shortfall, with the gate not met on any arm. Do not cite the success, report, false-success, false-verification, per-success or gate figures below. Everything under this notice, and both files in `report/`, are as written on the day. The questions under "Decisions for the maintainer" are settled: suite 2 is consumed, nothing is rerun, and the [benchmark repairs](../../../bench/README.md#grading-preflight) are made. The report generator that wrote these files is `bench/lib/sealed-report.mjs` at `6284831`; later versions refuse jobs without a preflight record.

The 1,400-session confirmation run the maintainer approved on 2026-12-27, run once as documented in the [sealed confirmation plan](../increments/README.md#sealed-confirmation-plan).

**Result: no verdict.** All 1,400 sessions ran and were valid, and no job stopped. But the grading of writes did not work: **none of the 830 sessions that recorded a write passed, on any tool, model or build.** Every pass is a session with no write: a read-only task or a correct stop. So effect correctness, success, false success, false verification and report correctness are not measurements of the tools here. The formal gate cannot be decided from this run. In line with the assignment, nothing was fixed or rerun, and no task, row, transcript or grader reason was opened. The decision on what comes next is the maintainer's ([below](#decisions-for-the-maintainer)).

Aggregate report, as generated: [report/sealed-report.md](report/sealed-report.md) ([JSON](report/sealed-report.json)). **Read its success-based figures with the [validity table](#what-is-and-is-not-valid): most are invalid.**

## Setup

| Item | Value |
| --- | --- |
| Candidate | `c4730b5` (branch `t3/s13-increments-3-5`), built with `cargo build --release --locked -p schlub -p schlub-fixture` in a clean detached worktree. Schlub SHA-256 `454563057f39…`. Default settings, no experiment flag |
| Pre-S13 control | main `9ac3c8f`, the approved baseline's build. Schlub SHA-256 `99c2dddc26a5…`, the baseline's. Selected with `BENCH_SCHLUB`, same harness and session block |
| Harness | `bench/` at `c4730b5` (`agent/run.mjs --heldout`), unchanged from the development runs |
| Sealed suite | Suite 2, manifest SHA-256 `ccdb60ade429…e04`: 20 tasks × seeds 1–5. Checked by the harness against its `MANIFEST.sha256` before each job, and by the run script by hash before each job |
| Arms | A: Claude Code 2.1.358 · `claude-haiku-5-5`. B: Claude Code · `claude-opus-5-5`. C: codex-cli 0.180.0 · `gpt-6-luna`, effort medium, ChatGPT login. Subscriptions only |
| Other tools | Playwright MCP 0.0.88, Chrome DevTools MCP 1.17.0, agent-browser 0.45.1 (A and B only). Entry hashes equal to the baseline's `toolPins`, checked before every job |
| Host | Ubuntu 24.04, Google Chrome 159.0.8154.112, Node 24.19.0 |
| Limits | 40 tool calls and 300 s per session; three-way final report (`done`, `failed`, `unsure`) |
| Order | Seed-major. For each seed the sides ran in an order shuffled with a recorded seed ([order.json](order.json)); each side and seed was its own resumable job ([run.sh](run.sh)) |
| Run | 2026-12-27 03:16 to 06:19 UTC, the three arms in parallel |

## Preflight

All before the first model session:

- **Gates on the candidate:** S1, S2, S3, the S5 boundary gate and the clean-install check pass, along with the workspace and bench tests ([results](../increments/README.md#gates-and-tests-on-the-proposed-default)).
- **Billing:** no API-key or billing variable set; Claude Code on its subscription login; Codex with `BENCH_CODEX_AUTH=chatgpt-login`.
- **Versions:** Chrome, Claude Code, Codex and the three other tools' entry hashes equal the baseline manifests'.
- **Aggregate report:** no existing report paired held-out jobs across builds and tools. `bench/lib/sealed-report.mjs` was written and committed for this (`89da337`) before any model session. It reuses the gate report's measures, pairing, bootstrap and frozen thresholds, copies no row or task ID, and its tests check that a task ID cannot reach its output.
- **Stand-in pass:** all 14 tool and arm pairs, seed 1, through `run.sh` with the stand-in CLIs (280 sessions, no model request). All valid, and the aggregate report ran end to end. A stand-in never writes, so this pass could not exercise write grading.

## Execution and consumption

- 1,400 of 1,400 sessions recorded and valid. No job stopped: no invalid streak, credential exposure, allowance stop or harness error. 0 time-outs on the Claude arms and 1 on Luna (Playwright MCP); 0 leftover processes except 1 agent-browser session on Haiku.
- **Allowance** (provider-reported, account-wide): Claude's seven-day window 9% → 11%, five-hour window at most 14%; Codex's weekly window 6% → 9%, ordinary usage allowed throughout. No credits, API billing or Astra. Claude Code's own list-price estimate for the Claude sessions is $51.54, not billed.
- The run script's consumption stop (3× the plan's expected rate) did not fire.

## The measurement problem

After the run, the generated aggregates showed a pattern no tool behavior explains:
- On Haiku and Opus, all five sides had the same success to within one or two sessions: 33–34 of 100 on Haiku, 35 on every Opus side.
- Per-tag counts were identical across tools and models, including counts that are not multiples of the five seeds.
- False success ran at 33–61 per 100 sessions on every tool, against roughly 0–2 per 100 in development.

One aggregate validity check was then run over all 1,400 rows by script, printing counts only:

| Count | Sessions |
| --- | ---: |
| Sessions | 1,400 |
| With at least one recorded write | 830 |
| Recorded write entries (none with an empty field) | 840 |
| **Passed, with a recorded write** | **0** |
| Passed, with no write | 439 |

No session that wrote anything passed, on any of 14 tool and arm pairs. In development the same models completed nearly every write task with Schlub (the final matched run: 77–80 of 80 ordinary tasks and 59–60 of 60 large-page tasks per model). So the grade cannot be crediting a correct write, which points to the interface between the harness and the suite:
- the harness hands the suite's grader each write as an `[action, item]` pair (`agent/run.mjs`, as for the first held-out suite);
- the suite's own contract is in its sealed README, which the implementer may not read;
- the suite's self-check (1,170 of 1,170) tests its graders against its own ledger, not the harness's.

The stand-in pass never wrote, and by design no model pilot ran on the sealed suite. So nothing before this run exercised that path.

This is a hypothesis about the cause, from aggregates. Confirming it requires reading the sealed contract, which is for the maintainer or an evaluator.

## What is and is not valid

| Measure | Valid? | Why |
| --- | --- | --- |
| Success, effect correct, both correct | **No** | No recorded write was ever credited |
| False success | **No** | It is "reported done and not graded a pass"; correct writes count as false successes |
| False verification | **No** | It needs the expected write to be missing (harness-side, from the suite's `expectedLedger`). If the expected entries are in another form, every write looks missing |
| Report correct, over-caution | **No** for write tasks | The suite's `reports()` reads the same ledger |
| Per-success figures (tokens, requests, calls, wall, CPU per success) | **No** | Their denominator is the success count |
| Gate verdicts and comparison intervals on success or per-success figures | **No** | As above |
| Repeated writes | Probably | They count entries beyond the expected number or an exact duplicate pair, which does not depend on the entries' form. Unconfirmed |
| Per-session effort and resources: tokens, model requests or code cells, tool calls, result bytes, wall time, CPU, peak memory | Yes | Measured from transcripts and the process slice, independent of grading |
| Validity, limits, time-outs, leftover processes, workaround and recovery-loop classes | Yes | From transcripts and calls |
| Read-only tag success | Probably | Graded on the answer with no write; unconfirmed until the cause is known |
| Final-report distribution (`done`, `failed`, `unsure`, none) | Yes, as counts | What the agents said, not whether it was right |

## Valid descriptive results

These are per session and descriptive, with no intervals. Effort per success and the gate's paired measures need a valid success count.

| Arm | Side | Tokens per session, median / p95 | Tool calls, median | Wall s, median / p95 | CPU s, median | Peak MiB, median | Sessions with a recovery loop | Sessions with a workaround |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Haiku | Candidate | 96,694 / 314,697 | 11 | 16.5 / 46.3 | 2.0 | 247 | 29 | 0 |
| Haiku | Control | 95,279 / 285,954 | 11 | 15.5 / 44.3 | 2.0 | 245 | 20 | 0 |
| Haiku | Playwright MCP | 85,006 / 212,591 | 10 | 11.5 / 87.7 | 2.0 | 303 | 8 | 27 |
| Haiku | Chrome DevTools MCP | 144,591 / 351,989 | 8 | 11.4 / 30.2 | 2.4 | 326 | 11 | 45 |
| Haiku | agent-browser | 108,150 / 230,672 | 7 | 13.5 / 51.5 | 2.5 | 329 | 23 | 27 |
| Opus | Candidate | 72,599 / 223,537 | 7 | 14.8 / 64.7 | 1.8 | 246 | 16 | 0 |
| Opus | Control | 73,930 / 227,375 | 8 | 13.2 / 68.0 | 1.7 | 245 | 16 | 0 |
| Opus | Playwright MCP | 82,794 / 172,982 | 8 | 13.7 / 46.8 | 2.0 | 302 | 0 | 44 |
| Opus | Chrome DevTools MCP | 115,482 / 252,236 | 7 | 12.2 / 25.0 | 2.2 | 324 | 4 | 47 |
| Opus | agent-browser | 106,889 / 229,191 | 8 | 13.5 / 52.2 | 2.0 | 310 | 9 | 48 |
| Luna | Candidate | 127,025 / 392,859 | 7 | 22.4 / 57.2 | 2.1 | 250 | 18 | 0 |
| Luna | Control | 150,028 / 401,013 | 8 | 23.7 / 51.6 | 2.1 | 249 | 14 | 0 |
| Luna | Playwright MCP | 123,190 / 210,314 | 8 | 20.8 / 107.0 | 2.3 | 309 | 3 | 15 |
| Luna | Chrome DevTools MCP | 153,212 / 278,794 | 8 | 19.2 / 42.4 | 2.8 | 320 | 5 | 26 |

What they show, with the caveat that the sealed tasks' write half was graded wrongly but run correctly:

- **Candidate against control, per session:**
  - Median tokens are nearly equal on Haiku (+1.5%) and Opus (−1.8%), and 15% lower on Luna.
  - Median tool calls are equal or one lower.
  - Median wall time is 1–1.6 s higher on the Claude arms and 1.3 s lower on Luna.
  - The development suites' large per-success gains (wall −23% to −41%) do not show up as a per-session difference here. That difference could only be confirmed paired and per success, with valid grading.
- **Recovery loops:** the candidate has more sessions with a loop than the control on Haiku (29 against 20) and Luna (18 against 14), and the same on Opus (16). In development, the candidate cut loops to nearly none. Here, without valid outcomes, it is unknown whether those loops ended in success.
- **Workarounds:** Schlub needed none on either build. The other tools needed one in 15–48 of 100 sessions (scripts, screenshots or repeated reads).
- **Resources:** Schlub's median peak memory per session (245–250 MiB, browser included) is the lowest of the tools.
- **Final reports on Luna:** 30–33 sessions per tool ended with no `RESULT` line, on every tool, so it is not specific to Schlub. On the Claude arms it was 0–8 per tool.
- **Repeated writes** (probably valid): Schlub 0 of 100 on both builds on Haiku and Opus, and 1 of 100 on each build on Luna. Playwright MCP: 1, 0 and 4. agent-browser: 2 on Haiku. Chrome DevTools MCP: 2 on Luna.

## Integrity

- The implementer started the jobs and read only:
  - the console progress lines (`held-out run N: recorded`) and the run script's checks;
  - the generated aggregate report;
  - the seven counts of the validity check above, computed by a script over all rows without printing any row, task or ledger content.
- No task, page, row, transcript, answer or grader reason was opened.
- The aggregate report was regenerated once, unchanged, after the run's `logs` directory was moved out of the job tree, where the report had listed it as an empty fourth arm.
- Schlub, the harness, the grader and the methodology were not changed in response to the result.
- No per-task result has informed any change. The suite's tasks remain unread by anyone working on Schlub. Its aggregate results have now been seen, so whether it still counts as sealed for a corrected run is the maintainer's decision.

## Decisions for the maintainer

1. **Diagnosis.** Someone with access to the sealed contract (the maintainer, or an evaluator who does not change Schlub) compares what the suite's `grade`, `reports` and `expectedLedger` expect with what the harness passes: `[action, item]` pairs from `fixture.state().ledger`. Only aggregates should come back to the implementer.
2. **Regrade or rerun.** If the cause is the ledger's form, the recorded sessions cannot simply be regraded. Each row stores only the mapped `[action, item]` pairs; the fixture's full state is gone, and only the transcripts remain. The options are:
   - (a) fix the interface, prove it with a write-path conformance check through the harness (one known-correct and one known-wrong write per task, run by the evaluator), then run the sealed confirmation once more as the stage's single confirmation;
   - (b) write a fresh sealed suite with that conformance check built in.

   The implementer's view: (a) keeps integrity, because no Schlub change has been or will be informed by this run. A second run is then the first valid one, not a rerun after tuning.
3. **S13's verdict and PR #21.** See the recommendation in [STATUS.md](../../../STATUS.md) and the S13 handoff ([docs/s13.md](../../../docs/s13.md#progress)).

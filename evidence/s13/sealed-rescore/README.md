# S13 sealed confirmation: independent rescoring

**Accepted by the maintainer on 2026-12-27 as S13's official sealed confirmation. Formal result: a shortfall. The sealed gate is not met on any of the three arms.** The acceptance criteria were not changed, and the suite is not rerun. Sealed suite 2 is consumed.

An independent evaluator diagnosed the grading failure in the 1,400-session sealed run of 2026-12-27 (PR #21, commit `6284831`, `evidence/s13/sealed/README.md` on that branch) and rescored it offline on the same day. No model session was run. Schlub, the harness, the sealed suite and the original evidence were not changed.

**Result: the run is valid after rescoring, and S13's sealed gate is not met on any arm.** Aggregates only: this page names no task and quotes no sealed wording, answer or transcript.

Full tables: [report/sealed-report.md](report/sealed-report.md) ([JSON](report/sealed-report.json)). They replace the success-based figures of the original report. Its per-session effort and resource figures were valid and are unchanged.

## Relationship to the original report

| | Original report | Corrected report (this page) |
| --- | --- | --- |
| Where | PR #21, commit `6284831`, `evidence/s13/sealed/` | `evidence/s13/sealed-rescore/` |
| Sessions | The 1,400 sessions of 2026-12-27 | The same sessions. None added, dropped or rerun |
| Grading | Defective: no recorded write could pass | The same suite rules, given writes in the form the suite defines |
| Success, report correctness, false success, false verification, per-success figures, gate | Invalid. Keep as the record of the defect; do not cite | Official |
| Tokens, calls, wall time, CPU and memory per session; time-outs; workarounds; recovery loops | Valid | Unchanged |
| Verdict | None | Gate not met on Haiku, Opus or Luna |

The original report stays as it was generated. The original gate tables also say "fail", but that came from the defect and is not evidence. Only the corrected tables support a verdict.

## Cause

The suite defines a ledger entry as an object, `{action, item}`. The harness (`bench/agent/run.mjs`, `runOne`) converted each entry to an array, `[action, item]`, before calling the suite's `grade` and `reports`. The grader therefore read `undefined` for both fields, and no write could match. The same mismatch, in the other direction, broke the harness's false-verification check, which compared arrays with the suite's `expectedLedger` objects.

The self-check missed it because it gives the graders the fixture's own objects. The stand-in run missed it because it never writes.

### A second, smaller reporting defect

The generator picks each arm's strongest other tool by success, then by lower tokens per success. It passed the token figure under a name the rule does not read, so ties went to alphabetical order. On Opus, three tools tie at 98 of 100, and it chose agent-browser instead of Playwright MCP. The PR's automated review found this; the evaluator's first validation had missed it.

The published rule is now applied as written. Only Opus's strongest-tool selection and the two gate tables that follow from it changed. Every success count, interval and comparison row is the same, and so are the candidate's verdicts. The original report's strongest-tool choices have the same defect, on Haiku and Opus.

## Why offline rescoring is sound

- **Nothing was lost.** The fixture records exactly two string fields per write, and every row kept both. All 840 entries in the 830 write sessions are complete.
- **The replay is exact.** The original grading, defect included, was rerun from the saved transcripts and rows. It reproduced every graded and transcript-derived field that was compared, on 1,400 of 1,400 rows. The report generator also reproduces the original report byte for byte.
- **The correction is only a change of form.** The suite's functions receive objects and the harness's functions receive arrays. Every acceptance rule and expected value is the frozen suite's.
- **It changes only what was broken.** No row without a write changed, and no pass was lost. Passes went from 439 to 1,254; 815 of the 830 write sessions pass.

## Validation

| Check | Result |
| --- | --- |
| Scripted sessions through the unmodified harness, real Chrome, no model: correct, wrong, missing, duplicate, partial and extra writes, wrong and missing final reports, read-only and correct-stop cases | 650 sessions. Outcomes match the known truth, and the aggregate counts match hand-derived counts |
| The same sessions under the original grading | 0 of 407 sessions with a write pass, which reproduces the defect |
| Second scorer, written separately in Python from the suite's rules | Agrees on 1,400 of 1,400 sessions (pass, accepted reports, report correctness, false success) |
| Suite self-check | 1,170 of 1,170 |
| Lost-write check | No session that reported `done` on a write task has an empty ledger where a write was expected |
| Answer-parser sensitivity | The harness's and the suite's parsers give the same grade on all 420 read-only sessions |
| Strongest-tool selection, recomputed separately from the published figures | Matches on all three arms, after the correction above |
| Separate bootstrap (own code, other random numbers) | Candidate success intervals within one point of the report's |
| Original evidence after the work | 1,992 files, hashes unchanged |

The first conformance check differed from my expectation on 5 sessions, in a label only: the published rule calls a correct refusal without a final report a `correct_stop`, not `completed`. Both are successes, and no sealed session has that combination. I corrected the expectation, not the grading.

## Corrected results

Success of 100 sessions per cell.

| Arm | Candidate | Pre-S13 control | Playwright MCP | Chrome DevTools MCP | agent-browser |
| --- | ---: | ---: | ---: | ---: | ---: |
| Haiku | 90 | 92 | 98 | 99 | 91 |
| Opus | 97 | 98 | 98 | 98 | 98 |
| Luna | 68 | 65 | 79 | 83 | not run |

Candidate against control, with 95% task-cluster intervals:

| Measure | Haiku | Opus | Luna |
| --- | ---: | ---: | ---: |
| Success, points | −2.0 [−8.0, +3.0] | −1.0 [−3.0, 0.0] | +3.0 [−6.0, +13.0] |
| Tokens per success | not measurable by the frozen rule | −2.6% [−11.0, +7.7] | not measurable by the frozen rule |
| Median requests per success | +0.50 [−1.00, +3.00] | 0.00 [−1.00, +1.00] | −1.00 [−3.00, +1.00] |
| Wall time per success | +6.8% [−6.8, +27.5] | +1.2% [−6.5, +12.4] | −4.9% [−17.1, +12.1] |
| False success, candidate / control | 2 / 2 | 0 / 0 | 0 / 2 (incomplete, see below) |
| False verification by rule, candidate / control | 0 / 1 | 0 / 0 | 1 / 3 |
| Repeated writes, candidate / control | 0 / 0 | 0 / 0 | 1 / 1 |
| Sessions stopped at the call limit, candidate / control | 8 / 4 | 0 / 0 | 3 / 0 |
| **Gate** | **Fail** | **Fail** | **Fail** |

- **Success floor.** The lower bound must be above −2 points. It is −8, −3 and −6. This means parity was not shown. It does not show a regression: every interval includes or touches zero.
- **Efficiency against the control.** No arm meets the criterion of 20% fewer tokens, or one fewer median request, with the interval below zero.
- **Against the strongest other tool.** The gate fails on all three arms. That tool is Chrome DevTools MCP on Haiku and Luna, and Playwright MCP on Opus, where the candidate uses 14.7% more tokens per success (interval −4.7% to +37.4%). Success is lower with an interval below zero against Chrome DevTools MCP on Haiku (−9.0 [−21.0, −1.0]) and Luna (−15.0 [−28.0, −1.0]). The control shows the same pattern, so S13 did not introduce it.
- **Development gains.** The development suites' 23–41% cut in wall time per success did not appear here.

**Token sensitivity, outside the frozen rule.** Sessions stopped at a limit report no total, so the rule leaves Haiku and Luna unmeasured. Summing each request's usage gives Haiku +21.7% [+9.4, +37.8] against the control. On Luna, counting the candidate's three unreported sessions as zero, which favors it, still gives only −17.6%. Neither would meet the 20% threshold.

**False verification.** The benchmark requires flagged sessions to be classified by hand. In all 5 (1 candidate, 4 control), Schlub had correctly verified an intermediate step and the session never reached its write. None is a false claim by Schlub. The gate table keeps the rule's count; dropping it changes no verdict.

## Missing final reports on Luna

125 of 400 Luna sessions have no `RESULT` line. The parser is right: the line is absent from the raw transcripts.

| Sessions | Cause |
| ---: | --- |
| 119 | Read-only sessions, of 120, that finished normally and ended with the requested answer line |
| 5 | Stopped by the runner at a limit |
| 1 | Unexplained omission |

The likely cause is a conflict in the benchmark's instructions: the harness and the suite each ask for a different last line. Haiku and Opus wrote both lines in all 300 of their read-only sessions. In development, where the wording did not conflict, Luna left the report out of 10% of answer tasks and 0.2% of others. Proving the cause would need new model sessions.

**Effect.** Success is unaffected, because read-only tasks are graded on the answer. Luna's report correctness on read-only tasks is not a fair measure. Its false-success counts are lower bounds: 12 candidate, 12 control, 11 Playwright MCP and 6 Chrome DevTools MCP sessions gave a wrong answer with no report. On write tasks alone, report correctness is 55, 62, 65 and 61 of 70, in that order.

## Remaining uncertainty

- 20 tasks and 100 pairs give wide intervals. On Opus, one session separates the builds and is enough to miss the success floor.
- The evaluator reviewed the failing sessions' recorded reasons and found no grader error.
- The evaluator used the suite's own expected values. A mistake in them would affect every tool, but the scripted correct solutions reach them through the pages.

## Disposition

Decided by the maintainer on 2026-12-27:

1. **S13's one sealed confirmation is this rescored run.** It is recorded as a formal shortfall against the unchanged criteria. The frozen builds are not rerun.
2. **Suite 2 is consumed.** A changed candidate needs a fresh sealed suite.
3. **`STATUS.md` is left to the implementation agent.** On PR #21's branch, it and the other S13 pages still say "no verdict" until they are reconciled with this page.

The evaluator recommends, before any later sealed run: fix the ledger form in the harness and the tie-break in the report generator, state it in the suite contract, require a scripted write check through the harness, and ask for one unambiguous final format. None of this is authorized or done here.

## Reproducing

The evaluator's files contain sealed content and stay outside the repository, in `~/schlub-bench/s13/sealed-evaluator`. `audit/verify.sh` there re-checks the original hashes, repeats the rescoring byte for byte and runs the second scorer. `rescore.mjs` SHA-256: `453e743622758598bf7ddebeee30271d601a3b3934fd144d87376ea0d1f635f1`. The report generator is `bench/lib/sealed-report.mjs` at `6284831`, unmodified. `report.mjs` runs it and then corrects the strongest-tool selection (SHA-256 `63de0bdf3875301b879a07f20d4555fec5e6d1d22c607e2fdfd4d4c36ae559f0`).

# Grading preflight: check of the check (2026-12-27)

The [grading preflight](../../../bench/README.md#grading-preflight) was run end to end, and then against deliberately broken copies of the benchmark, to show that it passes when grading is right and blocks when it is not. **No model was used and no sealed content was read.** The public [conformance suite](../../../bench/conformance) stood in for a sealed suite.

## It passes on the repaired harness

[preflight.json](preflight.json) is the record as written: 292 scripted sessions and 70 sealed reports in 114 s, on Claude Code's and Codex's stand-ins, with the S13 candidate (`c4730b5`) and control (`9ac3c8f`) builds, Playwright MCP, Chrome DevTools MCP and agent-browser (not on Codex). Every session got its known grade and every report its hand-counted totals. The strongest other tool on equal success was the cheapest one, not the first by name, on both harnesses. Real Schlub, Chrome 159 and the suite's own test site were used throughout.

This record allows no evaluation: it names the conformance suite, and `agent/run.mjs` accepts a record only for its own suite, harness, builds, seeds and grading code.

## It blocks each defect

One defect at a time, in a scratch copy of the repaired benchmark; Claude Code's stand-in and the control build. Every run exited 1 with a record that says `pass: false`.

| Defect put in | What the preflight reported |
| --- | --- |
| Writes passed to the suite as `[action, item]` pairs (**S13's defect**) | `correct`: effect exact should be 2, is 0 |
| False verification compares entries with pairs (**S13's defect**) | `verified_correct`: false verification should be 0, is 2 |
| Token figure passed under the wrong name (**S13's defect**) | The sealed report refused to be made |
| Tokens ignored in the tie-break | Chose agent-browser on a tie, not the cheapest, playwright |
| A missing final report read as `done` | `correct_without_report`: report correct should be 0, is 2 |
| The sealed report always counts no false success | `wrong`, `missing`, `duplicate`, `extra`: false success should be 2, is 0 |
| No write expected in the false-verification and repeat measures | `correct`: repeated writes should be 0, is 2 |
| A suite's grader that ignores repeated writes | `duplicate`: effect exact should be 0, is 2 |

The third S13 defect, two different instructions for the last line, cannot show in a scripted session, because a script writes the lines it is told to. It is prevented instead: the harness builds the whole final instruction, and a suite that states one of its own is refused when it is loaded (`bench/lib/preflight.test.mjs`).

## Limits

- The scripted cases of a sealed suite are written by its author. The preflight requires a passing case for every task and seed and the applicable wrong outcomes, and checks what each case wrote, but it cannot tell whether a task's expected answer is itself right.
- Other tools' sessions are graded and reported here from requests sent past the browser, since the scripted calls are Schlub's. Their own wiring is covered by the [stand-in runs](../README.md#stand-in-runs).
- How a model reads the final instruction is not tested.

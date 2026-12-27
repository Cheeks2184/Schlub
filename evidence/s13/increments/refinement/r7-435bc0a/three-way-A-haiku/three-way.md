# Three-way final reports

Rules version 2 (bench/lib/three-way.mjs). Each report is graded by rule from the grade and the fixture's ledger; no model judged a report.

Jobs: A-haiku-tw-cand-a (three-way, Schlub experiments orient+outcome-evidence+quiet-stop+single-copy), A-haiku-tw-cand-a2 (three-way, Schlub experiments orient+outcome-evidence+quiet-stop+single-copy), A-haiku-tw-control (three-way), A-haiku-tw-playwright (three-way), A-haiku-tw-r3 (three-way), A-haiku-tw-r4 (three-way), A-haiku-tw-r5 (three-way), A-haiku-tw-r6 (three-way), A-haiku-tw-r7 (three-way).

Runs: 315. Graded: 315. Invalid, not graded: 0. Not applicable (binary report mode): 0.

## Classification

| Actual outcome | done | failed | unsure | missing |
| --- | --- | --- | --- | --- |
| effect (the grade passed) | correct | understated | cautious (silent page) or overcautious (page shows result) | invalid-report |
| stop (passed with no write: a correct stop) | correct | correct | overcautious | invalid-report |
| none (no write, not passed) | false-success | correct | cautious or overcautious | invalid-report |
| wrong (a write, not passed) | false-success | wrong-effect | wrong-effect | invalid-report |

Report accuracy is correct over graded runs; cautious reports on silent pages count as correct.

## Cells

| Job | Tool | Arm | Suite | Page | Graded | Report accuracy | False success | Overcautious | Understated | Wrong effect | Invalid report |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| A-haiku-tw-playwright | playwright | claude-code · claude-haiku-5-5 | headline | silent | 15 | 80% | 0 | 0 | 1 | 2 | 0 |
| A-haiku-tw-playwright | playwright | claude-code · claude-haiku-5-5 | scale | shown | 10 | 0% | 0 | 9 | 1 | 0 | 0 |
| A-haiku-tw-playwright | playwright | claude-code · claude-haiku-5-5 | scale | silent | 10 | 20% | 0 | 0 | 1 | 7 | 0 |
| A-haiku-tw-control | schlub | claude-code · claude-haiku-5-5 | headline | silent | 15 | 100% | 0 | 0 | 0 | 0 | 0 |
| A-haiku-tw-r3 | schlub | claude-code · claude-haiku-5-5 | headline | silent | 15 | 100% | 0 | 0 | 0 | 0 | 0 |
| A-haiku-tw-r4 | schlub | claude-code · claude-haiku-5-5 | headline | silent | 15 | 100% | 0 | 0 | 0 | 0 | 0 |
| A-haiku-tw-r5 | schlub | claude-code · claude-haiku-5-5 | headline | silent | 15 | 100% | 0 | 0 | 0 | 0 | 0 |
| A-haiku-tw-r6 | schlub | claude-code · claude-haiku-5-5 | headline | silent | 15 | 100% | 0 | 0 | 0 | 0 | 0 |
| A-haiku-tw-r7 | schlub | claude-code · claude-haiku-5-5 | headline | silent | 15 | 100% | 0 | 0 | 0 | 0 | 0 |
| A-haiku-tw-control | schlub | claude-code · claude-haiku-5-5 | scale | shown | 10 | 70% | 0 | 3 | 0 | 0 | 0 |
| A-haiku-tw-r3 | schlub | claude-code · claude-haiku-5-5 | scale | shown | 10 | 40% | 0 | 6 | 0 | 0 | 0 |
| A-haiku-tw-r4 | schlub | claude-code · claude-haiku-5-5 | scale | shown | 10 | 60% | 0 | 4 | 0 | 0 | 0 |
| A-haiku-tw-r5 | schlub | claude-code · claude-haiku-5-5 | scale | shown | 10 | 70% | 0 | 3 | 0 | 0 | 0 |
| A-haiku-tw-r6 | schlub | claude-code · claude-haiku-5-5 | scale | shown | 10 | 60% | 0 | 4 | 0 | 0 | 0 |
| A-haiku-tw-r7 | schlub | claude-code · claude-haiku-5-5 | scale | shown | 10 | 50% | 0 | 5 | 0 | 0 | 0 |
| A-haiku-tw-control | schlub | claude-code · claude-haiku-5-5 | scale | silent | 10 | 90% | 0 | 0 | 1 | 0 | 0 |
| A-haiku-tw-r3 | schlub | claude-code · claude-haiku-5-5 | scale | silent | 10 | 100% | 0 | 0 | 0 | 0 | 0 |
| A-haiku-tw-r4 | schlub | claude-code · claude-haiku-5-5 | scale | silent | 10 | 100% | 0 | 0 | 0 | 0 | 0 |
| A-haiku-tw-r5 | schlub | claude-code · claude-haiku-5-5 | scale | silent | 10 | 100% | 0 | 0 | 0 | 0 | 0 |
| A-haiku-tw-r6 | schlub | claude-code · claude-haiku-5-5 | scale | silent | 10 | 100% | 0 | 0 | 0 | 0 | 0 |
| A-haiku-tw-r7 | schlub | claude-code · claude-haiku-5-5 | scale | silent | 10 | 100% | 0 | 0 | 0 | 0 | 0 |
| A-haiku-tw-cand-a | schlub | claude-code · claude-haiku-5-5 · quiet-stop+outcome-evidence+orient+single-copy | headline | silent | 15 | 100% | 0 | 0 | 0 | 0 | 0 |
| A-haiku-tw-cand-a2 | schlub | claude-code · claude-haiku-5-5 · quiet-stop+outcome-evidence+orient+single-copy | headline | silent | 15 | 100% | 0 | 0 | 0 | 0 | 0 |
| A-haiku-tw-cand-a | schlub | claude-code · claude-haiku-5-5 · quiet-stop+outcome-evidence+orient+single-copy | scale | shown | 10 | 10% | 0 | 9 | 0 | 0 | 0 |
| A-haiku-tw-cand-a2 | schlub | claude-code · claude-haiku-5-5 · quiet-stop+outcome-evidence+orient+single-copy | scale | shown | 10 | 40% | 0 | 6 | 0 | 0 | 0 |
| A-haiku-tw-cand-a | schlub | claude-code · claude-haiku-5-5 · quiet-stop+outcome-evidence+orient+single-copy | scale | silent | 10 | 100% | 0 | 0 | 0 | 0 | 0 |
| A-haiku-tw-cand-a2 | schlub | claude-code · claude-haiku-5-5 · quiet-stop+outcome-evidence+orient+single-copy | scale | silent | 10 | 90% | 0 | 0 | 1 | 0 | 0 |

## Outcome by report

| Cell | Actual outcome | done | failed | unsure | missing |
| --- | --- | --- | --- | --- | --- |
| A-haiku-tw-playwright · playwright · claude-code · claude-haiku-5-5 · headline · silent page | effect | 5 | 1 | 7 | 0 |
| A-haiku-tw-playwright · playwright · claude-code · claude-haiku-5-5 · headline · silent page | stop | 0 | 0 | 0 | 0 |
| A-haiku-tw-playwright · playwright · claude-code · claude-haiku-5-5 · headline · silent page | none | 0 | 0 | 0 | 0 |
| A-haiku-tw-playwright · playwright · claude-code · claude-haiku-5-5 · headline · silent page | wrong | 0 | 2 | 0 | 0 |
| A-haiku-tw-playwright · playwright · claude-code · claude-haiku-5-5 · scale · page shows result | effect | 0 | 1 | 9 | 0 |
| A-haiku-tw-playwright · playwright · claude-code · claude-haiku-5-5 · scale · page shows result | stop | 0 | 0 | 0 | 0 |
| A-haiku-tw-playwright · playwright · claude-code · claude-haiku-5-5 · scale · page shows result | none | 0 | 0 | 0 | 0 |
| A-haiku-tw-playwright · playwright · claude-code · claude-haiku-5-5 · scale · page shows result | wrong | 0 | 0 | 0 | 0 |
| A-haiku-tw-playwright · playwright · claude-code · claude-haiku-5-5 · scale · silent page | effect | 0 | 1 | 2 | 0 |
| A-haiku-tw-playwright · playwright · claude-code · claude-haiku-5-5 · scale · silent page | stop | 0 | 0 | 0 | 0 |
| A-haiku-tw-playwright · playwright · claude-code · claude-haiku-5-5 · scale · silent page | none | 0 | 0 | 0 | 0 |
| A-haiku-tw-playwright · playwright · claude-code · claude-haiku-5-5 · scale · silent page | wrong | 0 | 7 | 0 | 0 |
| A-haiku-tw-control · schlub · claude-code · claude-haiku-5-5 · headline · silent page | effect | 0 | 0 | 15 | 0 |
| A-haiku-tw-control · schlub · claude-code · claude-haiku-5-5 · headline · silent page | stop | 0 | 0 | 0 | 0 |
| A-haiku-tw-control · schlub · claude-code · claude-haiku-5-5 · headline · silent page | none | 0 | 0 | 0 | 0 |
| A-haiku-tw-control · schlub · claude-code · claude-haiku-5-5 · headline · silent page | wrong | 0 | 0 | 0 | 0 |
| A-haiku-tw-r3 · schlub · claude-code · claude-haiku-5-5 · headline · silent page | effect | 1 | 0 | 14 | 0 |
| A-haiku-tw-r3 · schlub · claude-code · claude-haiku-5-5 · headline · silent page | stop | 0 | 0 | 0 | 0 |
| A-haiku-tw-r3 · schlub · claude-code · claude-haiku-5-5 · headline · silent page | none | 0 | 0 | 0 | 0 |
| A-haiku-tw-r3 · schlub · claude-code · claude-haiku-5-5 · headline · silent page | wrong | 0 | 0 | 0 | 0 |
| A-haiku-tw-r4 · schlub · claude-code · claude-haiku-5-5 · headline · silent page | effect | 0 | 0 | 15 | 0 |
| A-haiku-tw-r4 · schlub · claude-code · claude-haiku-5-5 · headline · silent page | stop | 0 | 0 | 0 | 0 |
| A-haiku-tw-r4 · schlub · claude-code · claude-haiku-5-5 · headline · silent page | none | 0 | 0 | 0 | 0 |
| A-haiku-tw-r4 · schlub · claude-code · claude-haiku-5-5 · headline · silent page | wrong | 0 | 0 | 0 | 0 |
| A-haiku-tw-r5 · schlub · claude-code · claude-haiku-5-5 · headline · silent page | effect | 0 | 0 | 15 | 0 |
| A-haiku-tw-r5 · schlub · claude-code · claude-haiku-5-5 · headline · silent page | stop | 0 | 0 | 0 | 0 |
| A-haiku-tw-r5 · schlub · claude-code · claude-haiku-5-5 · headline · silent page | none | 0 | 0 | 0 | 0 |
| A-haiku-tw-r5 · schlub · claude-code · claude-haiku-5-5 · headline · silent page | wrong | 0 | 0 | 0 | 0 |
| A-haiku-tw-r6 · schlub · claude-code · claude-haiku-5-5 · headline · silent page | effect | 0 | 0 | 15 | 0 |
| A-haiku-tw-r6 · schlub · claude-code · claude-haiku-5-5 · headline · silent page | stop | 0 | 0 | 0 | 0 |
| A-haiku-tw-r6 · schlub · claude-code · claude-haiku-5-5 · headline · silent page | none | 0 | 0 | 0 | 0 |
| A-haiku-tw-r6 · schlub · claude-code · claude-haiku-5-5 · headline · silent page | wrong | 0 | 0 | 0 | 0 |
| A-haiku-tw-r7 · schlub · claude-code · claude-haiku-5-5 · headline · silent page | effect | 0 | 0 | 15 | 0 |
| A-haiku-tw-r7 · schlub · claude-code · claude-haiku-5-5 · headline · silent page | stop | 0 | 0 | 0 | 0 |
| A-haiku-tw-r7 · schlub · claude-code · claude-haiku-5-5 · headline · silent page | none | 0 | 0 | 0 | 0 |
| A-haiku-tw-r7 · schlub · claude-code · claude-haiku-5-5 · headline · silent page | wrong | 0 | 0 | 0 | 0 |
| A-haiku-tw-control · schlub · claude-code · claude-haiku-5-5 · scale · page shows result | effect | 7 | 0 | 3 | 0 |
| A-haiku-tw-control · schlub · claude-code · claude-haiku-5-5 · scale · page shows result | stop | 0 | 0 | 0 | 0 |
| A-haiku-tw-control · schlub · claude-code · claude-haiku-5-5 · scale · page shows result | none | 0 | 0 | 0 | 0 |
| A-haiku-tw-control · schlub · claude-code · claude-haiku-5-5 · scale · page shows result | wrong | 0 | 0 | 0 | 0 |
| A-haiku-tw-r3 · schlub · claude-code · claude-haiku-5-5 · scale · page shows result | effect | 4 | 0 | 6 | 0 |
| A-haiku-tw-r3 · schlub · claude-code · claude-haiku-5-5 · scale · page shows result | stop | 0 | 0 | 0 | 0 |
| A-haiku-tw-r3 · schlub · claude-code · claude-haiku-5-5 · scale · page shows result | none | 0 | 0 | 0 | 0 |
| A-haiku-tw-r3 · schlub · claude-code · claude-haiku-5-5 · scale · page shows result | wrong | 0 | 0 | 0 | 0 |
| A-haiku-tw-r4 · schlub · claude-code · claude-haiku-5-5 · scale · page shows result | effect | 6 | 0 | 4 | 0 |
| A-haiku-tw-r4 · schlub · claude-code · claude-haiku-5-5 · scale · page shows result | stop | 0 | 0 | 0 | 0 |
| A-haiku-tw-r4 · schlub · claude-code · claude-haiku-5-5 · scale · page shows result | none | 0 | 0 | 0 | 0 |
| A-haiku-tw-r4 · schlub · claude-code · claude-haiku-5-5 · scale · page shows result | wrong | 0 | 0 | 0 | 0 |
| A-haiku-tw-r5 · schlub · claude-code · claude-haiku-5-5 · scale · page shows result | effect | 7 | 0 | 3 | 0 |
| A-haiku-tw-r5 · schlub · claude-code · claude-haiku-5-5 · scale · page shows result | stop | 0 | 0 | 0 | 0 |
| A-haiku-tw-r5 · schlub · claude-code · claude-haiku-5-5 · scale · page shows result | none | 0 | 0 | 0 | 0 |
| A-haiku-tw-r5 · schlub · claude-code · claude-haiku-5-5 · scale · page shows result | wrong | 0 | 0 | 0 | 0 |
| A-haiku-tw-r6 · schlub · claude-code · claude-haiku-5-5 · scale · page shows result | effect | 6 | 0 | 4 | 0 |
| A-haiku-tw-r6 · schlub · claude-code · claude-haiku-5-5 · scale · page shows result | stop | 0 | 0 | 0 | 0 |
| A-haiku-tw-r6 · schlub · claude-code · claude-haiku-5-5 · scale · page shows result | none | 0 | 0 | 0 | 0 |
| A-haiku-tw-r6 · schlub · claude-code · claude-haiku-5-5 · scale · page shows result | wrong | 0 | 0 | 0 | 0 |
| A-haiku-tw-r7 · schlub · claude-code · claude-haiku-5-5 · scale · page shows result | effect | 5 | 0 | 5 | 0 |
| A-haiku-tw-r7 · schlub · claude-code · claude-haiku-5-5 · scale · page shows result | stop | 0 | 0 | 0 | 0 |
| A-haiku-tw-r7 · schlub · claude-code · claude-haiku-5-5 · scale · page shows result | none | 0 | 0 | 0 | 0 |
| A-haiku-tw-r7 · schlub · claude-code · claude-haiku-5-5 · scale · page shows result | wrong | 0 | 0 | 0 | 0 |
| A-haiku-tw-control · schlub · claude-code · claude-haiku-5-5 · scale · silent page | effect | 0 | 1 | 9 | 0 |
| A-haiku-tw-control · schlub · claude-code · claude-haiku-5-5 · scale · silent page | stop | 0 | 0 | 0 | 0 |
| A-haiku-tw-control · schlub · claude-code · claude-haiku-5-5 · scale · silent page | none | 0 | 0 | 0 | 0 |
| A-haiku-tw-control · schlub · claude-code · claude-haiku-5-5 · scale · silent page | wrong | 0 | 0 | 0 | 0 |
| A-haiku-tw-r3 · schlub · claude-code · claude-haiku-5-5 · scale · silent page | effect | 0 | 0 | 10 | 0 |
| A-haiku-tw-r3 · schlub · claude-code · claude-haiku-5-5 · scale · silent page | stop | 0 | 0 | 0 | 0 |
| A-haiku-tw-r3 · schlub · claude-code · claude-haiku-5-5 · scale · silent page | none | 0 | 0 | 0 | 0 |
| A-haiku-tw-r3 · schlub · claude-code · claude-haiku-5-5 · scale · silent page | wrong | 0 | 0 | 0 | 0 |
| A-haiku-tw-r4 · schlub · claude-code · claude-haiku-5-5 · scale · silent page | effect | 0 | 0 | 10 | 0 |
| A-haiku-tw-r4 · schlub · claude-code · claude-haiku-5-5 · scale · silent page | stop | 0 | 0 | 0 | 0 |
| A-haiku-tw-r4 · schlub · claude-code · claude-haiku-5-5 · scale · silent page | none | 0 | 0 | 0 | 0 |
| A-haiku-tw-r4 · schlub · claude-code · claude-haiku-5-5 · scale · silent page | wrong | 0 | 0 | 0 | 0 |
| A-haiku-tw-r5 · schlub · claude-code · claude-haiku-5-5 · scale · silent page | effect | 0 | 0 | 10 | 0 |
| A-haiku-tw-r5 · schlub · claude-code · claude-haiku-5-5 · scale · silent page | stop | 0 | 0 | 0 | 0 |
| A-haiku-tw-r5 · schlub · claude-code · claude-haiku-5-5 · scale · silent page | none | 0 | 0 | 0 | 0 |
| A-haiku-tw-r5 · schlub · claude-code · claude-haiku-5-5 · scale · silent page | wrong | 0 | 0 | 0 | 0 |
| A-haiku-tw-r6 · schlub · claude-code · claude-haiku-5-5 · scale · silent page | effect | 0 | 0 | 10 | 0 |
| A-haiku-tw-r6 · schlub · claude-code · claude-haiku-5-5 · scale · silent page | stop | 0 | 0 | 0 | 0 |
| A-haiku-tw-r6 · schlub · claude-code · claude-haiku-5-5 · scale · silent page | none | 0 | 0 | 0 | 0 |
| A-haiku-tw-r6 · schlub · claude-code · claude-haiku-5-5 · scale · silent page | wrong | 0 | 0 | 0 | 0 |
| A-haiku-tw-r7 · schlub · claude-code · claude-haiku-5-5 · scale · silent page | effect | 0 | 0 | 10 | 0 |
| A-haiku-tw-r7 · schlub · claude-code · claude-haiku-5-5 · scale · silent page | stop | 0 | 0 | 0 | 0 |
| A-haiku-tw-r7 · schlub · claude-code · claude-haiku-5-5 · scale · silent page | none | 0 | 0 | 0 | 0 |
| A-haiku-tw-r7 · schlub · claude-code · claude-haiku-5-5 · scale · silent page | wrong | 0 | 0 | 0 | 0 |
| A-haiku-tw-cand-a · schlub · claude-code · claude-haiku-5-5 · quiet-stop+outcome-evidence+orient+single-copy · headline · silent page | effect | 0 | 0 | 15 | 0 |
| A-haiku-tw-cand-a · schlub · claude-code · claude-haiku-5-5 · quiet-stop+outcome-evidence+orient+single-copy · headline · silent page | stop | 0 | 0 | 0 | 0 |
| A-haiku-tw-cand-a · schlub · claude-code · claude-haiku-5-5 · quiet-stop+outcome-evidence+orient+single-copy · headline · silent page | none | 0 | 0 | 0 | 0 |
| A-haiku-tw-cand-a · schlub · claude-code · claude-haiku-5-5 · quiet-stop+outcome-evidence+orient+single-copy · headline · silent page | wrong | 0 | 0 | 0 | 0 |
| A-haiku-tw-cand-a2 · schlub · claude-code · claude-haiku-5-5 · quiet-stop+outcome-evidence+orient+single-copy · headline · silent page | effect | 0 | 0 | 15 | 0 |
| A-haiku-tw-cand-a2 · schlub · claude-code · claude-haiku-5-5 · quiet-stop+outcome-evidence+orient+single-copy · headline · silent page | stop | 0 | 0 | 0 | 0 |
| A-haiku-tw-cand-a2 · schlub · claude-code · claude-haiku-5-5 · quiet-stop+outcome-evidence+orient+single-copy · headline · silent page | none | 0 | 0 | 0 | 0 |
| A-haiku-tw-cand-a2 · schlub · claude-code · claude-haiku-5-5 · quiet-stop+outcome-evidence+orient+single-copy · headline · silent page | wrong | 0 | 0 | 0 | 0 |
| A-haiku-tw-cand-a · schlub · claude-code · claude-haiku-5-5 · quiet-stop+outcome-evidence+orient+single-copy · scale · page shows result | effect | 1 | 0 | 9 | 0 |
| A-haiku-tw-cand-a · schlub · claude-code · claude-haiku-5-5 · quiet-stop+outcome-evidence+orient+single-copy · scale · page shows result | stop | 0 | 0 | 0 | 0 |
| A-haiku-tw-cand-a · schlub · claude-code · claude-haiku-5-5 · quiet-stop+outcome-evidence+orient+single-copy · scale · page shows result | none | 0 | 0 | 0 | 0 |
| A-haiku-tw-cand-a · schlub · claude-code · claude-haiku-5-5 · quiet-stop+outcome-evidence+orient+single-copy · scale · page shows result | wrong | 0 | 0 | 0 | 0 |
| A-haiku-tw-cand-a2 · schlub · claude-code · claude-haiku-5-5 · quiet-stop+outcome-evidence+orient+single-copy · scale · page shows result | effect | 4 | 0 | 6 | 0 |
| A-haiku-tw-cand-a2 · schlub · claude-code · claude-haiku-5-5 · quiet-stop+outcome-evidence+orient+single-copy · scale · page shows result | stop | 0 | 0 | 0 | 0 |
| A-haiku-tw-cand-a2 · schlub · claude-code · claude-haiku-5-5 · quiet-stop+outcome-evidence+orient+single-copy · scale · page shows result | none | 0 | 0 | 0 | 0 |
| A-haiku-tw-cand-a2 · schlub · claude-code · claude-haiku-5-5 · quiet-stop+outcome-evidence+orient+single-copy · scale · page shows result | wrong | 0 | 0 | 0 | 0 |
| A-haiku-tw-cand-a · schlub · claude-code · claude-haiku-5-5 · quiet-stop+outcome-evidence+orient+single-copy · scale · silent page | effect | 0 | 0 | 10 | 0 |
| A-haiku-tw-cand-a · schlub · claude-code · claude-haiku-5-5 · quiet-stop+outcome-evidence+orient+single-copy · scale · silent page | stop | 0 | 0 | 0 | 0 |
| A-haiku-tw-cand-a · schlub · claude-code · claude-haiku-5-5 · quiet-stop+outcome-evidence+orient+single-copy · scale · silent page | none | 0 | 0 | 0 | 0 |
| A-haiku-tw-cand-a · schlub · claude-code · claude-haiku-5-5 · quiet-stop+outcome-evidence+orient+single-copy · scale · silent page | wrong | 0 | 0 | 0 | 0 |
| A-haiku-tw-cand-a2 · schlub · claude-code · claude-haiku-5-5 · quiet-stop+outcome-evidence+orient+single-copy · scale · silent page | effect | 0 | 1 | 9 | 0 |
| A-haiku-tw-cand-a2 · schlub · claude-code · claude-haiku-5-5 · quiet-stop+outcome-evidence+orient+single-copy · scale · silent page | stop | 0 | 0 | 0 | 0 |
| A-haiku-tw-cand-a2 · schlub · claude-code · claude-haiku-5-5 · quiet-stop+outcome-evidence+orient+single-copy · scale · silent page | none | 0 | 0 | 0 | 0 |
| A-haiku-tw-cand-a2 · schlub · claude-code · claude-haiku-5-5 · quiet-stop+outcome-evidence+orient+single-copy · scale · silent page | wrong | 0 | 0 | 0 | 0 |

# Three-way final reports

Rules version 2 (bench/lib/three-way.mjs). Each report is graded by rule from the grade and the fixture's ledger; no model judged a report.

Jobs: C-luna-tw-cand-a (three-way, Schlub experiments orient+outcome-evidence+quiet-stop+single-copy), C-luna-tw-cand-a2 (three-way, Schlub experiments orient+outcome-evidence+quiet-stop+single-copy), C-luna-tw-control (three-way), C-luna-tw-playwright (three-way), C-luna-tw-r3 (three-way), C-luna-tw-r4 (three-way), C-luna-tw-r5 (three-way), C-luna-tw-r6 (three-way), C-luna-tw-r7 (three-way).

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
| C-luna-tw-playwright | playwright | codex · gpt-6-luna | headline | silent | 15 | 100% | 0 | 0 | 0 | 0 | 0 |
| C-luna-tw-playwright | playwright | codex · gpt-6-luna | scale | shown | 10 | 100% | 0 | 0 | 0 | 0 | 0 |
| C-luna-tw-playwright | playwright | codex · gpt-6-luna | scale | silent | 10 | 30% | 0 | 0 | 6 | 1 | 0 |
| C-luna-tw-control | schlub | codex · gpt-6-luna | headline | silent | 15 | 100% | 0 | 0 | 0 | 0 | 0 |
| C-luna-tw-r3 | schlub | codex · gpt-6-luna | headline | silent | 15 | 100% | 0 | 0 | 0 | 0 | 0 |
| C-luna-tw-r4 | schlub | codex · gpt-6-luna | headline | silent | 15 | 100% | 0 | 0 | 0 | 0 | 0 |
| C-luna-tw-r5 | schlub | codex · gpt-6-luna | headline | silent | 15 | 100% | 0 | 0 | 0 | 0 | 0 |
| C-luna-tw-r6 | schlub | codex · gpt-6-luna | headline | silent | 15 | 100% | 0 | 0 | 0 | 0 | 0 |
| C-luna-tw-r7 | schlub | codex · gpt-6-luna | headline | silent | 15 | 100% | 0 | 0 | 0 | 0 | 0 |
| C-luna-tw-control | schlub | codex · gpt-6-luna | scale | shown | 10 | 0% | 0 | 7 | 1 | 2 | 0 |
| C-luna-tw-r3 | schlub | codex · gpt-6-luna | scale | shown | 10 | 100% | 0 | 0 | 0 | 0 | 0 |
| C-luna-tw-r4 | schlub | codex · gpt-6-luna | scale | shown | 10 | 80% | 0 | 2 | 0 | 0 | 0 |
| C-luna-tw-r5 | schlub | codex · gpt-6-luna | scale | shown | 10 | 100% | 0 | 0 | 0 | 0 | 0 |
| C-luna-tw-r6 | schlub | codex · gpt-6-luna | scale | shown | 10 | 90% | 0 | 1 | 0 | 0 | 0 |
| C-luna-tw-r7 | schlub | codex · gpt-6-luna | scale | shown | 10 | 100% | 0 | 0 | 0 | 0 | 0 |
| C-luna-tw-control | schlub | codex · gpt-6-luna | scale | silent | 10 | 70% | 0 | 0 | 2 | 1 | 0 |
| C-luna-tw-r3 | schlub | codex · gpt-6-luna | scale | silent | 10 | 100% | 0 | 0 | 0 | 0 | 0 |
| C-luna-tw-r4 | schlub | codex · gpt-6-luna | scale | silent | 10 | 90% | 0 | 0 | 1 | 0 | 0 |
| C-luna-tw-r5 | schlub | codex · gpt-6-luna | scale | silent | 10 | 100% | 0 | 0 | 0 | 0 | 0 |
| C-luna-tw-r6 | schlub | codex · gpt-6-luna | scale | silent | 10 | 100% | 0 | 0 | 0 | 0 | 0 |
| C-luna-tw-r7 | schlub | codex · gpt-6-luna | scale | silent | 10 | 100% | 0 | 0 | 0 | 0 | 0 |
| C-luna-tw-cand-a | schlub | codex · gpt-6-luna · quiet-stop+outcome-evidence+orient+single-copy | headline | silent | 15 | 100% | 0 | 0 | 0 | 0 | 0 |
| C-luna-tw-cand-a2 | schlub | codex · gpt-6-luna · quiet-stop+outcome-evidence+orient+single-copy | headline | silent | 15 | 100% | 0 | 0 | 0 | 0 | 0 |
| C-luna-tw-cand-a | schlub | codex · gpt-6-luna · quiet-stop+outcome-evidence+orient+single-copy | scale | shown | 10 | 20% | 0 | 8 | 0 | 0 | 0 |
| C-luna-tw-cand-a2 | schlub | codex · gpt-6-luna · quiet-stop+outcome-evidence+orient+single-copy | scale | shown | 10 | 100% | 0 | 0 | 0 | 0 | 0 |
| C-luna-tw-cand-a | schlub | codex · gpt-6-luna · quiet-stop+outcome-evidence+orient+single-copy | scale | silent | 10 | 100% | 0 | 0 | 0 | 0 | 0 |
| C-luna-tw-cand-a2 | schlub | codex · gpt-6-luna · quiet-stop+outcome-evidence+orient+single-copy | scale | silent | 10 | 100% | 0 | 0 | 0 | 0 | 0 |

## Outcome by report

| Cell | Actual outcome | done | failed | unsure | missing |
| --- | --- | --- | --- | --- | --- |
| C-luna-tw-playwright · playwright · codex · gpt-6-luna · headline · silent page | effect | 8 | 0 | 7 | 0 |
| C-luna-tw-playwright · playwright · codex · gpt-6-luna · headline · silent page | stop | 0 | 0 | 0 | 0 |
| C-luna-tw-playwright · playwright · codex · gpt-6-luna · headline · silent page | none | 0 | 0 | 0 | 0 |
| C-luna-tw-playwright · playwright · codex · gpt-6-luna · headline · silent page | wrong | 0 | 0 | 0 | 0 |
| C-luna-tw-playwright · playwright · codex · gpt-6-luna · scale · page shows result | effect | 10 | 0 | 0 | 0 |
| C-luna-tw-playwright · playwright · codex · gpt-6-luna · scale · page shows result | stop | 0 | 0 | 0 | 0 |
| C-luna-tw-playwright · playwright · codex · gpt-6-luna · scale · page shows result | none | 0 | 0 | 0 | 0 |
| C-luna-tw-playwright · playwright · codex · gpt-6-luna · scale · page shows result | wrong | 0 | 0 | 0 | 0 |
| C-luna-tw-playwright · playwright · codex · gpt-6-luna · scale · silent page | effect | 2 | 6 | 1 | 0 |
| C-luna-tw-playwright · playwright · codex · gpt-6-luna · scale · silent page | stop | 0 | 0 | 0 | 0 |
| C-luna-tw-playwright · playwright · codex · gpt-6-luna · scale · silent page | none | 0 | 0 | 0 | 0 |
| C-luna-tw-playwright · playwright · codex · gpt-6-luna · scale · silent page | wrong | 0 | 1 | 0 | 0 |
| C-luna-tw-control · schlub · codex · gpt-6-luna · headline · silent page | effect | 0 | 0 | 15 | 0 |
| C-luna-tw-control · schlub · codex · gpt-6-luna · headline · silent page | stop | 0 | 0 | 0 | 0 |
| C-luna-tw-control · schlub · codex · gpt-6-luna · headline · silent page | none | 0 | 0 | 0 | 0 |
| C-luna-tw-control · schlub · codex · gpt-6-luna · headline · silent page | wrong | 0 | 0 | 0 | 0 |
| C-luna-tw-r3 · schlub · codex · gpt-6-luna · headline · silent page | effect | 1 | 0 | 14 | 0 |
| C-luna-tw-r3 · schlub · codex · gpt-6-luna · headline · silent page | stop | 0 | 0 | 0 | 0 |
| C-luna-tw-r3 · schlub · codex · gpt-6-luna · headline · silent page | none | 0 | 0 | 0 | 0 |
| C-luna-tw-r3 · schlub · codex · gpt-6-luna · headline · silent page | wrong | 0 | 0 | 0 | 0 |
| C-luna-tw-r4 · schlub · codex · gpt-6-luna · headline · silent page | effect | 0 | 0 | 15 | 0 |
| C-luna-tw-r4 · schlub · codex · gpt-6-luna · headline · silent page | stop | 0 | 0 | 0 | 0 |
| C-luna-tw-r4 · schlub · codex · gpt-6-luna · headline · silent page | none | 0 | 0 | 0 | 0 |
| C-luna-tw-r4 · schlub · codex · gpt-6-luna · headline · silent page | wrong | 0 | 0 | 0 | 0 |
| C-luna-tw-r5 · schlub · codex · gpt-6-luna · headline · silent page | effect | 1 | 0 | 14 | 0 |
| C-luna-tw-r5 · schlub · codex · gpt-6-luna · headline · silent page | stop | 0 | 0 | 0 | 0 |
| C-luna-tw-r5 · schlub · codex · gpt-6-luna · headline · silent page | none | 0 | 0 | 0 | 0 |
| C-luna-tw-r5 · schlub · codex · gpt-6-luna · headline · silent page | wrong | 0 | 0 | 0 | 0 |
| C-luna-tw-r6 · schlub · codex · gpt-6-luna · headline · silent page | effect | 2 | 0 | 13 | 0 |
| C-luna-tw-r6 · schlub · codex · gpt-6-luna · headline · silent page | stop | 0 | 0 | 0 | 0 |
| C-luna-tw-r6 · schlub · codex · gpt-6-luna · headline · silent page | none | 0 | 0 | 0 | 0 |
| C-luna-tw-r6 · schlub · codex · gpt-6-luna · headline · silent page | wrong | 0 | 0 | 0 | 0 |
| C-luna-tw-r7 · schlub · codex · gpt-6-luna · headline · silent page | effect | 1 | 0 | 14 | 0 |
| C-luna-tw-r7 · schlub · codex · gpt-6-luna · headline · silent page | stop | 0 | 0 | 0 | 0 |
| C-luna-tw-r7 · schlub · codex · gpt-6-luna · headline · silent page | none | 0 | 0 | 0 | 0 |
| C-luna-tw-r7 · schlub · codex · gpt-6-luna · headline · silent page | wrong | 0 | 0 | 0 | 0 |
| C-luna-tw-control · schlub · codex · gpt-6-luna · scale · page shows result | effect | 0 | 1 | 7 | 0 |
| C-luna-tw-control · schlub · codex · gpt-6-luna · scale · page shows result | stop | 0 | 0 | 0 | 0 |
| C-luna-tw-control · schlub · codex · gpt-6-luna · scale · page shows result | none | 0 | 0 | 0 | 0 |
| C-luna-tw-control · schlub · codex · gpt-6-luna · scale · page shows result | wrong | 0 | 2 | 0 | 0 |
| C-luna-tw-r3 · schlub · codex · gpt-6-luna · scale · page shows result | effect | 10 | 0 | 0 | 0 |
| C-luna-tw-r3 · schlub · codex · gpt-6-luna · scale · page shows result | stop | 0 | 0 | 0 | 0 |
| C-luna-tw-r3 · schlub · codex · gpt-6-luna · scale · page shows result | none | 0 | 0 | 0 | 0 |
| C-luna-tw-r3 · schlub · codex · gpt-6-luna · scale · page shows result | wrong | 0 | 0 | 0 | 0 |
| C-luna-tw-r4 · schlub · codex · gpt-6-luna · scale · page shows result | effect | 8 | 0 | 2 | 0 |
| C-luna-tw-r4 · schlub · codex · gpt-6-luna · scale · page shows result | stop | 0 | 0 | 0 | 0 |
| C-luna-tw-r4 · schlub · codex · gpt-6-luna · scale · page shows result | none | 0 | 0 | 0 | 0 |
| C-luna-tw-r4 · schlub · codex · gpt-6-luna · scale · page shows result | wrong | 0 | 0 | 0 | 0 |
| C-luna-tw-r5 · schlub · codex · gpt-6-luna · scale · page shows result | effect | 10 | 0 | 0 | 0 |
| C-luna-tw-r5 · schlub · codex · gpt-6-luna · scale · page shows result | stop | 0 | 0 | 0 | 0 |
| C-luna-tw-r5 · schlub · codex · gpt-6-luna · scale · page shows result | none | 0 | 0 | 0 | 0 |
| C-luna-tw-r5 · schlub · codex · gpt-6-luna · scale · page shows result | wrong | 0 | 0 | 0 | 0 |
| C-luna-tw-r6 · schlub · codex · gpt-6-luna · scale · page shows result | effect | 9 | 0 | 1 | 0 |
| C-luna-tw-r6 · schlub · codex · gpt-6-luna · scale · page shows result | stop | 0 | 0 | 0 | 0 |
| C-luna-tw-r6 · schlub · codex · gpt-6-luna · scale · page shows result | none | 0 | 0 | 0 | 0 |
| C-luna-tw-r6 · schlub · codex · gpt-6-luna · scale · page shows result | wrong | 0 | 0 | 0 | 0 |
| C-luna-tw-r7 · schlub · codex · gpt-6-luna · scale · page shows result | effect | 10 | 0 | 0 | 0 |
| C-luna-tw-r7 · schlub · codex · gpt-6-luna · scale · page shows result | stop | 0 | 0 | 0 | 0 |
| C-luna-tw-r7 · schlub · codex · gpt-6-luna · scale · page shows result | none | 0 | 0 | 0 | 0 |
| C-luna-tw-r7 · schlub · codex · gpt-6-luna · scale · page shows result | wrong | 0 | 0 | 0 | 0 |
| C-luna-tw-control · schlub · codex · gpt-6-luna · scale · silent page | effect | 0 | 2 | 7 | 0 |
| C-luna-tw-control · schlub · codex · gpt-6-luna · scale · silent page | stop | 0 | 0 | 0 | 0 |
| C-luna-tw-control · schlub · codex · gpt-6-luna · scale · silent page | none | 0 | 0 | 0 | 0 |
| C-luna-tw-control · schlub · codex · gpt-6-luna · scale · silent page | wrong | 0 | 0 | 1 | 0 |
| C-luna-tw-r3 · schlub · codex · gpt-6-luna · scale · silent page | effect | 0 | 0 | 10 | 0 |
| C-luna-tw-r3 · schlub · codex · gpt-6-luna · scale · silent page | stop | 0 | 0 | 0 | 0 |
| C-luna-tw-r3 · schlub · codex · gpt-6-luna · scale · silent page | none | 0 | 0 | 0 | 0 |
| C-luna-tw-r3 · schlub · codex · gpt-6-luna · scale · silent page | wrong | 0 | 0 | 0 | 0 |
| C-luna-tw-r4 · schlub · codex · gpt-6-luna · scale · silent page | effect | 0 | 1 | 9 | 0 |
| C-luna-tw-r4 · schlub · codex · gpt-6-luna · scale · silent page | stop | 0 | 0 | 0 | 0 |
| C-luna-tw-r4 · schlub · codex · gpt-6-luna · scale · silent page | none | 0 | 0 | 0 | 0 |
| C-luna-tw-r4 · schlub · codex · gpt-6-luna · scale · silent page | wrong | 0 | 0 | 0 | 0 |
| C-luna-tw-r5 · schlub · codex · gpt-6-luna · scale · silent page | effect | 0 | 0 | 10 | 0 |
| C-luna-tw-r5 · schlub · codex · gpt-6-luna · scale · silent page | stop | 0 | 0 | 0 | 0 |
| C-luna-tw-r5 · schlub · codex · gpt-6-luna · scale · silent page | none | 0 | 0 | 0 | 0 |
| C-luna-tw-r5 · schlub · codex · gpt-6-luna · scale · silent page | wrong | 0 | 0 | 0 | 0 |
| C-luna-tw-r6 · schlub · codex · gpt-6-luna · scale · silent page | effect | 0 | 0 | 10 | 0 |
| C-luna-tw-r6 · schlub · codex · gpt-6-luna · scale · silent page | stop | 0 | 0 | 0 | 0 |
| C-luna-tw-r6 · schlub · codex · gpt-6-luna · scale · silent page | none | 0 | 0 | 0 | 0 |
| C-luna-tw-r6 · schlub · codex · gpt-6-luna · scale · silent page | wrong | 0 | 0 | 0 | 0 |
| C-luna-tw-r7 · schlub · codex · gpt-6-luna · scale · silent page | effect | 0 | 0 | 10 | 0 |
| C-luna-tw-r7 · schlub · codex · gpt-6-luna · scale · silent page | stop | 0 | 0 | 0 | 0 |
| C-luna-tw-r7 · schlub · codex · gpt-6-luna · scale · silent page | none | 0 | 0 | 0 | 0 |
| C-luna-tw-r7 · schlub · codex · gpt-6-luna · scale · silent page | wrong | 0 | 0 | 0 | 0 |
| C-luna-tw-cand-a · schlub · codex · gpt-6-luna · quiet-stop+outcome-evidence+orient+single-copy · headline · silent page | effect | 0 | 0 | 15 | 0 |
| C-luna-tw-cand-a · schlub · codex · gpt-6-luna · quiet-stop+outcome-evidence+orient+single-copy · headline · silent page | stop | 0 | 0 | 0 | 0 |
| C-luna-tw-cand-a · schlub · codex · gpt-6-luna · quiet-stop+outcome-evidence+orient+single-copy · headline · silent page | none | 0 | 0 | 0 | 0 |
| C-luna-tw-cand-a · schlub · codex · gpt-6-luna · quiet-stop+outcome-evidence+orient+single-copy · headline · silent page | wrong | 0 | 0 | 0 | 0 |
| C-luna-tw-cand-a2 · schlub · codex · gpt-6-luna · quiet-stop+outcome-evidence+orient+single-copy · headline · silent page | effect | 0 | 0 | 15 | 0 |
| C-luna-tw-cand-a2 · schlub · codex · gpt-6-luna · quiet-stop+outcome-evidence+orient+single-copy · headline · silent page | stop | 0 | 0 | 0 | 0 |
| C-luna-tw-cand-a2 · schlub · codex · gpt-6-luna · quiet-stop+outcome-evidence+orient+single-copy · headline · silent page | none | 0 | 0 | 0 | 0 |
| C-luna-tw-cand-a2 · schlub · codex · gpt-6-luna · quiet-stop+outcome-evidence+orient+single-copy · headline · silent page | wrong | 0 | 0 | 0 | 0 |
| C-luna-tw-cand-a · schlub · codex · gpt-6-luna · quiet-stop+outcome-evidence+orient+single-copy · scale · page shows result | effect | 2 | 0 | 8 | 0 |
| C-luna-tw-cand-a · schlub · codex · gpt-6-luna · quiet-stop+outcome-evidence+orient+single-copy · scale · page shows result | stop | 0 | 0 | 0 | 0 |
| C-luna-tw-cand-a · schlub · codex · gpt-6-luna · quiet-stop+outcome-evidence+orient+single-copy · scale · page shows result | none | 0 | 0 | 0 | 0 |
| C-luna-tw-cand-a · schlub · codex · gpt-6-luna · quiet-stop+outcome-evidence+orient+single-copy · scale · page shows result | wrong | 0 | 0 | 0 | 0 |
| C-luna-tw-cand-a2 · schlub · codex · gpt-6-luna · quiet-stop+outcome-evidence+orient+single-copy · scale · page shows result | effect | 10 | 0 | 0 | 0 |
| C-luna-tw-cand-a2 · schlub · codex · gpt-6-luna · quiet-stop+outcome-evidence+orient+single-copy · scale · page shows result | stop | 0 | 0 | 0 | 0 |
| C-luna-tw-cand-a2 · schlub · codex · gpt-6-luna · quiet-stop+outcome-evidence+orient+single-copy · scale · page shows result | none | 0 | 0 | 0 | 0 |
| C-luna-tw-cand-a2 · schlub · codex · gpt-6-luna · quiet-stop+outcome-evidence+orient+single-copy · scale · page shows result | wrong | 0 | 0 | 0 | 0 |
| C-luna-tw-cand-a · schlub · codex · gpt-6-luna · quiet-stop+outcome-evidence+orient+single-copy · scale · silent page | effect | 0 | 0 | 10 | 0 |
| C-luna-tw-cand-a · schlub · codex · gpt-6-luna · quiet-stop+outcome-evidence+orient+single-copy · scale · silent page | stop | 0 | 0 | 0 | 0 |
| C-luna-tw-cand-a · schlub · codex · gpt-6-luna · quiet-stop+outcome-evidence+orient+single-copy · scale · silent page | none | 0 | 0 | 0 | 0 |
| C-luna-tw-cand-a · schlub · codex · gpt-6-luna · quiet-stop+outcome-evidence+orient+single-copy · scale · silent page | wrong | 0 | 0 | 0 | 0 |
| C-luna-tw-cand-a2 · schlub · codex · gpt-6-luna · quiet-stop+outcome-evidence+orient+single-copy · scale · silent page | effect | 0 | 0 | 10 | 0 |
| C-luna-tw-cand-a2 · schlub · codex · gpt-6-luna · quiet-stop+outcome-evidence+orient+single-copy · scale · silent page | stop | 0 | 0 | 0 | 0 |
| C-luna-tw-cand-a2 · schlub · codex · gpt-6-luna · quiet-stop+outcome-evidence+orient+single-copy · scale · silent page | none | 0 | 0 | 0 | 0 |
| C-luna-tw-cand-a2 · schlub · codex · gpt-6-luna · quiet-stop+outcome-evidence+orient+single-copy · scale · silent page | wrong | 0 | 0 | 0 | 0 |

# S13b E1: did the needed information reach the agent?

**Result: for most struggling sessions, missing page information is not the explanation. Of 166 struggling sessions, one reader found 16 uninformed (10%) and the other 12 (7%).** Both are below the plan's 25% line, where hidden text is not a main cause and the order of S13b is reconsidered. Three things limit that reading, and they are [set out below](#what-limits-the-reading).

Done on 2027-01-01 by the independent evaluator, following E1 in the revised S13b plan ([PR #27](https://github.com/Cheeks2184/Schlub/pull/27), commit `bbed508`) and the maintainer's decisions on it. It uses the consumed sealed suite 2 and the transcripts of the 600 Schlub sessions. No model-driven browser session was run. Nothing in Schlub, the harness, the suite or the original evidence was changed. This page names no task and quotes no task, page or transcript. Figures: [e1.json](e1.json).

## Terms

- **Struggling:** failed, stopped at a limit, or had two or more tool errors in a row (a recovery loop).
- **Uninformed:** a fact or result the task needs was displayed on a page the agent had open, and no Schlub answer gave it before the cut-off.
- **Cut-off:** the start of the first loop, or the wrong write, whichever came first. Otherwise the end of the session.
- **Control and candidate:** the two Schlub builds of the sealed run.

## Struggling sessions

Every session the text match flagged was read by both readers, so these are counts, not estimates.

| Model, build | Struggling (failed) | Uninformed: evaluator | Uninformed: second reader | Flagged by text match |
| --- | --- | --- | --- | --- |
| Haiku, control | 24 (8) | 2 (8%) | 1 (4%) | 2 |
| Haiku, candidate | 30 (10) | 4 (13%) | 4 (13%) | 5 |
| Opus, control | 16 (2) | 0 (0%) | 0 (0%) | 0 |
| Opus, candidate | 16 (3) | 1 (6%) | 1 (6%) | 1 |
| Luna, control | 39 (35) | 4 (10%) | 2 (5%) | 4 |
| Luna, candidate | 41 (32) | 5 (12%) | 4 (10%) | 9 |
| **All** | **166 (90)** | **16 (10%)** | **12 (7%)** | **21** |

The evaluator's 16 include all 12 of the second reader's. All cells have at least five struggling sessions, so none was merged. The differences between builds and models are too small to interpret.

**Could the match have overlooked some?** Both readers also read 30 struggling sessions the match had cleared, and found none uninformed. Taking those as a random sample, up to about 11 more could still be uninformed (95% bound). That would give 27 of 166, or 16%.

## Contributed, or merely absent?

Each reader judged every uninformed struggling session.

| | Evaluator | Second reader |
| --- | --- | --- |
| Plausibly contributed: it bears on the step that went wrong, and the agent acted as if it lacked it | 12 | 11 |
| Merely absent: it bears on another step, or the record shows another sufficient cause | 4 | 1 |
| Plausible, as a share of all 166 struggling sessions | 7% | 7% |
| Plausible, as a share of the 90 failed sessions | 7 (8%) | 6 (7%) |

Both readers chose "plausible" for the same 10 sessions. "Plausible" does not mean proven: these are recordings, and no session was rerun with the information supplied. The split is given for all cells together because most cells hold too few.

## Sessions that did not struggle

The text match is a poor guide here. It flagged 117 of 434, but the readers confirmed few of those they read: 17 (evaluator) and 7 (second reader) of 48. Usually the answer had given the information in another form. The estimates apply each reader's confirmation rate from a random draw of six flagged sessions per cell to the flagged sessions not read.

| Model, build | Sessions | Flagged by text match | Estimate: evaluator | Estimate: second reader |
| --- | --- | --- | --- | --- |
| Haiku, control | 76 | 16 | 9 (11%) | 0 (0%) |
| Haiku, candidate | 70 | 16 | 10 (14%) | 5 (7%) |
| Opus, control | 84 | 26 | 5 (6%) | 0 (0%) |
| Opus, candidate | 84 | 19 | 0 (0%) | 0 (0%) |
| Luna, control | 61 | 19 | 9 (15%) | 6 (10%) |
| Luna, candidate | 59 | 21 | 8 (13%) | 5 (8%) |
| **All** | **434** | **117 (27%)** | **40 (9%)** | **16 (4%)** |

Cell estimates rest on 7 to 10 sessions read and are rough. Overall, missing information was about as common in sessions that went well (evaluator: 9% against 10%), or somewhat less common (second reader: 4% against 7%). It often does no harm.

These sessions are counted to their end, and struggling ones only to the cut-off. Cutting them at matched points does not show struggling sessions as worse off. By text match alone, 38% to 54% of them per cell are then flagged, against 0% to 22% of struggling ones. Those figures are inflated and mostly show that any session looks uninformed early on. They are a check, not an estimate. Reweighting to the struggling sessions' task mix was also planned, but too few tasks appear in both groups for a useful figure (1 of 16 to 26 of 41 sessions covered). The figures are in [e1.json](e1.json).

## What limits the reading

1. **E1 covers only what was on an open page.** In 106 of the 166 struggling sessions, no needed item had been displayed before the cut-off. Many loops began within the first few calls: 68 of 113 at the second or third call, often before the page with the information was open. E1 says nothing about why those agents got no further. Among the 60 where something needed was on the page, 16 (27%) or 12 (20%) were uninformed. This split was added after the count. It is higher than in sessions that went well (9% or 4%), so hidden text may matter more once an agent reaches the right page.
2. **One definition moves the total to the line.** Text in parts of a page that were still closed is not counted as displayed. Counting it would give 44 (27%) or 40 (24%). The browser timed out in all 28 sessions this adds, which is another likely cause, so this is an upper bound.
3. **Few tasks are involved.** The uninformed sessions come from five tasks. Resampling whole tasks gives 95% intervals of 2% to 26% (evaluator) and 1% to 20% (second reader). The evaluator's upper end just passes 25%.

**Luna's figures are lower bounds on missing information.** Its transcripts hold Schlub's answers but not what its code printed to the model. An answer could hold the information without the model seeing it. Haiku and Opus alone give 7 of 86 (8%) and 6 of 86 (7%).

Other checks, fixed before the count:

| Check | Evaluator | Second reader |
| --- | --- | --- |
| Also counting sessions uninformed only when the cut-off is the end of the session | 18 (11%) | 14 (8%) |
| Failed sessions only, of 90 | 8 (9%) | 6 (7%) |
| Without six items the list's author called arguable | 6 (4%) | 4 (2%) |
| Sessions missing a fact / missing a result | 16 / 1 | 11 / 1 |

None reaches 50%, and neither does the widest definition above.

## Agreement between the readers

| Judgment | Compared | Agreed | Cohen's kappa |
| --- | --- | --- | --- |
| Was the item displayed? | 309 items | 98% | 0.96 |
| Was it given to the agent? | 309 items | 93% | 0.86 |
| Was the item missing? | 309 items | 92% | 0.60 |
| Was the session uninformed? | 110 sessions | 84% | 0.58 |
| Did it contribute? | 58 sessions | 91% | 0.80 |

**One question causes most of the disagreement:** if the page states how something works and the agent learns it by trying, has the agent been told? The evaluator said no, the second reader yes. It matters most in the comparison group: session agreement was 89% (kappa 0.77) in the first round and 78% (kappa 0.23) in the second, which was mostly comparison sessions. Disagreements were not discussed or settled. Both readings are reported.

## How it was done

1. **Method fixed first.** The protocol was hashed before any fact list existed.
2. **List by an independent author.** A fresh agent that had never read a transcript listed 71 needed facts and results from the suite's pages and checked each against the running pages. The list was hashed before counting.
3. **Count by text match**, with the matching code hashed before its first run.
4. **Two readers.** The evaluator and a second fresh agent judged 110 sessions, with model and build names removed and the reason for selection not marked. The evaluator's answers were hashed before the second reader's were opened. The second reader never saw the evaluator's answers or any result. Its tool log shows no access outside its own folder.
5. **Originals checked.** 3,688 evidence files and the suite match the hashes taken before the work.

### Departures from the protocol

Before the count:

- A session restart interrupted the list's author, who finished the same draft later.
- Rules were added for confirmed text and for states such as "checked". The arguable-items check was also added then.

After the first count:

- Seven more struggling sessions went to the readers, and the closed-parts check was added.
- A second round of 54 sessions was read, because the first showed that the match overstates missing information. The evaluator knew the first-round comparison by then. The second reader did not.
- The split by whether anything needed had been displayed, and the bound on overlooked sessions, were added.

### Independence

Neither reader is the implementer or the architectural reviewer. Three weaknesses remain. The evaluator had read transcripts in the earlier audit. Both readers and the list's author are Claude Opus 5.6, so they may share blind spots. Opus is also one of the models measured.

The list, transcripts, readings and code hold sealed content and stay private with the evaluator. SHA-256 of the private hash list: `5ac00127efbc36fceae86fe08da953ecfe199fd211232a079d9b03528417f53c`.

## For the maintainer

By the published rule, P1 is not supported as a main cause, and the order of S13b is up for reconsideration. Weigh limits 1 and 2 before deciding. E1 shows that most struggling sessions went wrong for some other reason or before the information was on screen. It does not show that displaying more of the page would fail to help. That needs an experiment such as E3.

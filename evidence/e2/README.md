# E2 · Evaluation requirements

**The page set was written, checked and split on 2027-01-01. No page has been shown to any tool, and nothing has been measured.** [E2](../../docs/benchmarks.md#e2--is-the-page-complete-and-affordable) asks how much of a page each tool shows an agent, whether it says what it left out, and what that costs. It uses no model. The limits it is judged by are on that page. This page says how the page set is made, kept and scored.

| File | For |
| --- | --- |
| [`brief.md`](brief.md) | The page author. The only thing they are given |
| [`check.md`](check.md) | The checker, with the brief and the finished set |
| [`pack.py`](pack.py) | The split, and the encrypted archive of the closed half |
| [`open/`](open/PLAN.md) | The open half: pages, answer sheets, the checker's records and logs |
| [`record.json`](record.json) | Hash, size and totals of both halves, as `pack.py` wrote them |

## Who does what

| Role | Held by | May see |
| --- | --- | --- |
| Coordinator | The agent that wrote the plan | The brief, the open half, totals |
| Page author | A fresh agent | The brief, its own pages, the checker's questions |
| Checker | A second fresh agent | The brief, its task, the whole set. No tool's code or answers |
| Implementer | The S13b agent | The open half. The closed half after the freeze |
| Maintainer | – | Everything. Holds the key to the closed half |

- **Author and checker work in an empty folder outside every repository,** so that no project instructions or notes reach them. Each records what its tools loaded anyway.
- **They settle differences between themselves,** in files the coordinator does not read. The coordinator passes on only "questions ready" and "done", and reads neither thread.
- **The coordinator knows the review's findings,** so the brief names kinds of pages, origins and sizes, never markup patterns. The author decides what typical pages are made of. A pattern missing from the set is a result, not a reason to add it.

## Open and closed halves

- **Split by rule,** stated in `pack.py` and run by the checker. Nobody picks. The halves differ by at most one page, overall and among the pages that respond.
- **Open half:** committed to this folder as `open/`. For building and trying the runner.
- **Closed half:** never committed before the run. One encrypted archive outside every working copy, with its hash, size and totals recorded below. **The maintainer moves the key away.** Encryption stops accidents. It does not stop a program of the same user that finds the key, and the threads of author and checker still hold what they wrote.
- **Opened once,** after the build, the runner and the scorer are frozen and their hashes recorded in the pull request. The implementer asks, and the maintainer hands over the key. The set is then committed and becomes development material.
- **Seen too early?** Any reading of closed pages, or of the author's or checker's thread, before the freeze is recorded. Newly written pages of the same kind replace the affected ones in the same half, under new IDs.
- **A second round,** if the result falls between accept and reject, needs newly written pages under the same rules.

After the split, **no page, sheet or record changes because of what a tool showed.** A page found to be wrong later is left out for every tool, with the reason published.

## Running it

- **Tools:** the frozen build with `page-view` and `page-changes` on, main with no switches, Playwright MCP and Chrome DevTools MCP. Exact versions, recommended defaults, the same Chrome where the tool allows it, the same host and session. Each is used only through its public interface, as an agent would use it.
- **Reads:** the *first answer* is what the tool returns for opening the page, plus its default read if opening returns none. *All parts* begins 2.5 seconds after opening returns, and adds the calls the tool itself recommends for the rest, until nothing is left or 50 calls. Which calls count is fixed for each tool on the open half, and published, before the closed half is opened.
- **Steps:** the step's input through the tool's own actions. Then one read at once and one 2.5 seconds after the input was sent, for every tool. The second decides. A target the tool offers no way to operate is a miss, with no script or coordinates as a way round.
- **Order:** pages and tools shuffled from a recorded seed. Three loads each for time and memory. Text and handles from the first load, and any difference between loads is reported.
- **No page is changed for a tool,** and no tool gets page-specific settings. One exception, equal for all: the separate load for handles adds a script that reports which element an input reached.

## Scoring

**The scorer is code,** written on the open half, tested with made-up answers (complete, cut, duplicated, reordered), read by someone other than the implementer, and frozen with the runner. Where this page and the code differ, the difference is settled and published before the closed half is opened. Per page and tool, then medians over pages, always beside the worst five.

| Measure | Rule |
| --- | --- |
| **Visible text** | Share of the words in the checker's blocks that the tool returned. Words are compared without case, after unifying Unicode forms and spaces. A word counts as part of a run in the block's order, longest blocks first, and each returned word is used once. So a word repeated 30 times must come back 30 times |
| **Preparing an answer** | For each tool, a published rule strips its own syntax (roles, handles, quotes, escapes) and joins text it split for formatting. Nothing else is removed |
| **Facts** | Share of the author's facts found whole. A second reading of the same question, easier to check by hand |
| **Handles** | Share of operable items the tool offers a handle for. Up to 30 a page, drawn from the whole list with the recorded seed. For each, try the tool's handles in the answer's order, those shown with the item's name first, at most ten, each in a fresh load with the item's `action`. It counts when the input reaches the item. A field and its label are one item |
| **Handles without meaning** | Handles that reached nothing on the list. Reported, not scored |
| **Stated cuts** | A missing block is *stated* if the answer names the place, or gives a count that covers it, in a form fixed for each tool on the open half. Otherwise it is a *silent cut*. Counted in blocks and words |
| **Results** | Share of steps whose `result` is present, or whose `gone` is absent, in the action's own answer or in the deciding read. The two are reported apart. A tool whose answer shows neither the old nor the new state has not shown that something is gone |
| **Withheld as it should be** | Any `private` value in any answer. Must be zero for Schlub. Reported for the others, with the number of chances. No chance means "not measured", not a pass |
| **Wrongly shown** | The checker's `hidden` text returned as if visible. Names such as alternative text do not count, nor does text that is also visible |
| **Links** | Against the checker's list: whether an address is given, apart from text |
| **Cost** | Bytes of everything an agent must read for the full read, files the tool writes included. Time at the median and p95. Memory of the browser and of the tool |

**What Schlub does not do on purpose, decided before any result:**

| Case | How it is scored |
| --- | --- |
| The content of a link's query is withheld, by [policy](../../docs/security.md) | Not a miss. Stated beside the figure |
| A step that fills a password field is refused, by policy | Left out of the main figure for every tool, and a second figure includes it |
| Values of fields inside frames are withheld, because Schlub cannot yet tell which are protected | **A miss.** This is a limitation, not a goal. It can be a stated cut |

**Report:** open and closed halves apart, the closed half first. Each table by kind and size as well. Every page below 90% with its cause. Raw answers kept. The verdict is read from the closed half against the limits set in the plan, which are not adjusted afterwards.

**What E2 cannot show:** whether an agent does better. That is E3. Nor that the pages stand for the whole web: they are one author's idea of it, and author, checker and implementer may be models of the same family.

## Record

| Item | Value |
| --- | --- |
| Brief, SHA-256 | `5ea9512411326c349a150ae553c07c8fc533b3b97c2f6345ba194e72420e8c22` |
| Checker's task, SHA-256 | `3b2799a89297ffb4e7d742592fe16ccf32b0ba473bd592e49d288f5bfce2e1cc` |
| `pack.py`, SHA-256 | `29478817d145a687a14f9a63452acd0185d64210ddf08bcf86668534f6577dfe` |
| Author | Claude Opus 5.6, a fresh thread in an empty folder ([its record](open/AUTHOR.md)) |
| Checker | Claude Opus 5.6, a second fresh thread ([its record](open/CHECKER.md)) |
| Set | 44 pages, 32 of them respond, 128 steps, 540 facts, 2,243 operable items |
| Questions from the checker | 15, all settled. The author changed 8 pages and 12 sheets. None came from a tool's answer |
| Open half | 22 pages, 16 respond |
| Closed half | 22 pages, 16 respond. Archive `E2-closed-set.tar.gz.gpg`, 1,112,070 bytes, SHA-256 `15d10c205a8b519f6cb4ef84f009368de87d89a8ae4fa5f977bbb68127450d1a`. Held by the maintainer |

**To know when reading results**

- **The halves match in number and behaviour, not in everything.** The closed half has 10 short, 5 medium and 7 long pages against 5, 11 and 6, and none of the four pages of origin `other`. The rule was fixed before the pages existed, so this is chance. Tables by size and origin rest on few pages.
- **What the author and checker had in view besides their task:** the general instructions of their tools, and the owner's working rules for all projects. Neither names Schlub. Lists of installed browser tools were visible, and neither used them. The checker once saw the names of the folders in the owner's home directory, this project's among them, and opened none.
- **The author chose the patterns.** Its plan says that quality varies on purpose, with missing labels and buttons that are not buttons among the examples. The brief did not ask for either.
- **Traces of closed pages** remain in the two threads and in the tools' own session logs on the maintainer's machine. They are as closed as the archive.

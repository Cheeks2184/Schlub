# E2 · Evaluation requirements

**Prepared 2026-12-28. No page has been shown to any tool, and nothing has been measured.** [E2](../../docs/benchmarks.md#e2--is-the-page-complete-and-affordable) asks how much of a page each tool shows an agent, whether it says what it left out, and what that costs. It uses no model. The limits it is judged by are on that page. This page says how the page set is made, kept and scored.

## Who does what

| Role | Held by | May see |
| --- | --- | --- |
| Coordinator | The agent that wrote the plan | The [brief](brief.md), the open half, totals |
| Page author | A fresh agent, given only the brief | Its own pages |
| Checker | A second fresh agent, given only the brief, the finished set and [its task](#the-check-before-any-tool-runs) | The whole set. No tool's code or answers |
| Implementer | The S13b agent | The open half. The closed half after the build is frozen |
| Maintainer | – | Everything. Holds the closed half |

The coordinator knows the review's findings, so the brief names kinds of pages, origins and sizes, never markup patterns. The author decides what typical pages are made of. If a pattern the review cares about is missing from the set, that is a result, not a reason to add it.

## Open and closed halves

- **Split after both checks pass,** by rule: within each kind, sort the page IDs by the SHA-256 of `e2-split-2026-12-28:<id>`, then deal them alternately, starting with the open half. The next kind starts with the half that has fewer pages. Nobody picks.
- **Open half:** committed to this folder as `open/`. For building and trying the runner.
- **Closed half:** never committed before the run, and stored outside every working copy as one archive marked "E2 closed set". This folder holds its SHA-256, size and page count.
- **Opened once,** by the implementer, after the build and the runner are frozen and their hashes recorded in the pull request. The maintainer is told when. It is then committed and becomes development material.
- **Seen too early?** Any reading of the closed half before the freeze is recorded, and the affected pages are replaced by newly written ones.

## The check before any tool runs

The checker writes a page oracle without reading any browser tool's code. For each page, in Chrome at 1280 × 720:

- **Visible text:** text a person can read when the page opens, scrolling included, in frames too. Not text that is hidden, clipped to nothing, transparent, covered for good or outside any scrollable area. Values in ordinary fields and chosen options count. Contents of password, card and one-time code fields never do.
- **Operable elements:** the author's list, each selector matching exactly one visible, enabled element.
- **Steps:** each run from a fresh page. The result is absent before and appears in time.
- **Rules:** no request leaves the static server, two loads give the same text, no test marks in the pages, no text addressed to software.

The oracle's text and the author's facts must agree. Where they do not, the author corrects the page or the sheet, or the checker corrects the oracle, and the reason is logged. The oracle and the log are frozen with the set. **After that, no page, sheet or oracle changes because of what a tool showed.** A page found to be wrong later is left out for every tool, with the reason published.

## Running it

- **Tools:** the frozen build, main, Playwright MCP and Chrome DevTools MCP. Exact versions, recommended defaults, the same Chrome where the tool allows it, the same host and session. Each is used only through its public interface, as an agent would use it.
- **Reads:** the *first answer* is what the tool returns for opening the page, plus its default read if opening returns none. *All parts* adds the calls the tool itself recommends for the rest, until nothing is left or 50 calls. Which calls count is fixed for each tool on the open half, and published, before the closed half is opened.
- **Order:** pages and tools shuffled from a recorded seed. Three loads each for time and memory. Text and handles from the first load, and any difference between loads is reported.
- **No page is changed for a tool,** and no tool gets page-specific settings.

## Scoring

Per page and tool, then medians over pages, always beside the worst five.

| Measure | Rule |
| --- | --- |
| **Visible text** | The oracle's text in words, after merging spaces and Unicode forms. Share of its words the tool returned, matched as runs in order within a block, so that a word seen elsewhere on the page does not count |
| **Facts** | Share of the author's facts found whole. A second reading of the same question, and the easier one to check by hand |
| **Handles** | Share of the author's operable elements that the tool offers a handle for. A handle counts when operating it reaches that element, watched by a listener in a separate load. On pages with more than 30, a sample of 30 drawn with the recorded seed |
| **Handles without meaning** | Handles on elements the author did not list, reported but not scored |
| **Stated cuts** | Every missing block is either announced in the answer that lacks it, or a silent cut. Counted in words |
| **Results** | Share of steps whose result is in the action's own answer, or in the next read the tool recommends. The two are reported apart |
| **Withheld as it should be** | Contents of the author's `private` list anywhere in an answer. Must be zero for Schlub. Reported for the others |
| **Wrongly shown** | `notShown` text returned as if visible |
| **Links** | Whether an address is given, apart from text. Schlub shows that a query exists and withholds its content, by [policy](../../docs/security.md). That is not a miss, and it is stated beside the figure |
| **Cost** | Bytes of all answers for the full read, time at the median and p95, memory of the browser and of the tool |

**Report:** open and closed halves apart, the closed half first. Each table by kind and size as well. Every page below 90% with its cause. Raw answers kept. The verdict is read from the closed half against the limits set in the plan. Those limits are not adjusted afterwards.

**What E2 cannot show:** whether an agent does better. That is E3. Nor that the pages stand for the whole web: they are one author's idea of it, and author, checker and implementer may be models of the same family.

## Record

| Item | Value |
| --- | --- |
| Brief, SHA-256 | `7d43b8edc401efc5481efa3d6c89c76debe3598460ce7e07d53e36f6cdf019bc` |
| Author | not started |
| Checker | not started |
| Set | not started |

# Pre-S6 optimization pass

Assigned with the S5 approval (2026-12-24, item 5): a dedicated pass on its own branch, `t3/schlub-pre-s6-optimization`, before S6. It is **not merged**: the branch is pushed for the owner's review, and S6 has not started. Interface changes are listed in the [interface](interface.md#pre-s6-optimization-branch-not-merged); the [agent guide](agent-guide.md#pages-too-large-to-read-whole) shows them in use.

## What the evidence showed

Two benchmark records were read before choosing anything:

- **The S4 benchmark** (`0ef8047`, 255 sessions, [analysis](../evidence/s4b/bench/analysis-0ef8047.md)), with a [per-turn review](../evidence/pre-s6/transcript-review-0ef8047.md) of every Schlub transcript. In the large-page suite, 595 of 790 Schlub model requests (75%) were wasted:
  - 227 reads and 114 actions refused as too large;
  - 90 reads re-locating after a refusal;
  - 81 reads after an already verified write;
  - 36 lookup errors.

  Playwright MCP needed fewer requests because its whole-page text search (`browser_find`) returns refs for every match, about 400 bytes per answer. After an oversized snapshot, its next call was a find in 7 of 7 cases. Schlub's L2 runs guessed the row position with a css `nth-child` in 16 of 18 runs. 86 requests searched by text, and 63 of them were refused by the size limit.
- **The targeted write-delta run** (S5 code, 200 sessions, [report](../evidence/s5/bench/write-delta-87b32d2/README.md)). Write-delta delivered 6 deltas in 201 writing acts, because 71% of acts named `return` themselves. Observes after a write did not fall. On the silent-result tasks, 194 of 200 passing runs reported "could not confirm", which is honest.

Findings for each weakness in the assignment:

| Weakness | Evidence | Cause |
| --- | --- | --- |
| Large-page observation, navigation and extraction | Whole-page reads refused 16 to 84 times per arm. Scoped reads worked only for labelled regions | Every selector form except a role with a name, css or a ref needed the whole accessibility tree. A 6,000-row table is itself too large to read as a part |
| Finding specific content in huge tables and documents | No search existed. Models tried `hasText`, `text` and row positions | No whole-document search, and text selectors needed the whole tree |
| Scoped revisions and `changedSince` | 88 refused actions had `changedSince` on a part's revision | `changedSince` and deltas always re-read the whole page, even for a scoped revision |
| Recovery guidance agents follow | 135 unconfirmed results. Agents followed "observe once" (79 next turns were that read), and 8 of those reads were refused by the size limit | Nothing said *which* read would show the result. The `next` labels (`inspect_receipt`) name no tool |
| Unneeded turns, tokens and repeated writes | 37 invalid requests. 4 asked for `maxBytes` above 32,768. 5 resends, all after `dispatched` | Refusals without a usable alternative; strict budget validation |
| Why request status was never used (0 of 153 sessions) | No transport was ever lost in the benchmark. A receipt repeats the answer the agent already holds | Request status is for an answer that never arrived. It carries no new evidence about the page, so not using it was correct. The guide wrongly told agents to "check the receipt" after `dispatched` |

## Choices and alternatives

**A whole-document text search, confirmed part by part (built).** A walk of the DOM runs in Schlub's isolated world, out of reach of page scripts. It descends only into elements whose text holds the needle and returns the smallest rendered ones, at most 64. Each candidate's accessibility ancestors come from one `Accessibility.getPartialAXTree`. Each element a selector could name there is then read on its own and matched with the same rules as a whole-page read. Text is compared with whitespace removed and case folded, which is looser than any selector form, so the candidates are a superset. Confirmation keeps selectors exact. A search cut short never proves uniqueness.

Alternatives considered:

- **Raise the 16 MiB message limit, or read the tree in pieces.** Rejected. It trades bounded memory for size, the view would still exceed the 2,000 records a revision stores, and it gives no way to locate a row.
- **`DOM.performSearch`.** Rejected. It also matches tag and attribute names (searching "Delete" hits markup), cannot tell rendered from hidden text, and pushes every match's ancestors into the inspector.
- **Windowed reads of a huge scope** (rows 1–200 of a table). Deferred. Search and text selectors cover locating, and extraction reads up to 50 rows per call. A positional window would invite the `nth-child` guessing the transcripts show.

**`observe {find}` (built).** One argument on an existing operation, not a new tool, so the tool list stays inside its 16 KiB budget (16,382 bytes). Each place comes back as its row or list item, which is the unit an agent acts in, with up to 8 records of its controls. It also says which named containers it sits in and gives the total count. Refs issued there remember their row, so they work on the huge page.

**Text selectors at any size (built).** `hasText`, `text` and a role with a name now work as a target, `within`, `scope`, `rows` or condition target on a page too large to read whole. Their meaning does not change, so a call that works on a small page works on a large one. On a huge page an ambiguous target lists candidates read inside their own rows, with refs that work there.

**Part revisions compared in their part (built).** `changedSince` and `delta` on a scoped revision re-read only that part, at any page size. A whole-page revision on a page that has grown too large is still refused before any input, and the advice now names the part to observe.

**A `check` read on unconfirmed writes (built).** It holds the observe arguments that show the result with the least reading: the part the target was found in, or the changes since the newest whole-page revision. Schlub never runs it itself, so the caller still decides. The MCP instructions say to send it once and never resend. They also say that request status is for an answer that never arrived.

**Budgets clamped (built).** A `maxBytes` or `maxNodes` above its maximum is reduced to it. The answer already reports what it left out.

**Considered, not built:**

- **A resend guard.** It would refuse a second identical write to an element whose first write is unconfirmed, unless the caller confirms it. It would have stopped the 5 resends of the S4 run and the one of the write-delta run. It would also add a turn to legitimate repeats ("Load more" twice, an increment button). Recommended as a disabled experiment, measured against the visible-result variants.
- **Write-delta by default.** Not done: the owner asked to keep it off, and the targeted run shows why it helps little as built. It applies only when the caller names no `return`.
- **Renaming the `next` labels** (`inspect_receipt`). Kept. They are a documented contract. The `check` field and the instructions carry the actionable step instead.

## Found by the first matched run and by review

The first matched run used the branch at `d446b1c`. Its transcripts and an independent code review of the branch found the defects below. Each is fixed with a test that fails without the fix:

| Found | Defect | Fix |
| --- | --- | --- |
| Run: 17 of 178 finds | `{"view":"semantic","find":…}` was refused, costing a turn | A find answers in semantic records, so that view is accepted |
| Run: L4 s10, a repeated write | A button read as its own part gave a `check` of only that button, which showed nothing. The agent clicked again | A part that is the target itself is no check |
| Run: L3, 2 runs | `count` on a huge page answered `ambiguous`: the target was read as its own part, which demands one match | Counts are counted over the whole document. A css count is exact, without per-node reads |
| Run: L2 s8 | An invented revision was called "a view of the whole page". The input was then sent anyway, and the outcome could never be checked | An unknown revision is `stale_view` at any size. Any expectation that can never be decided before the input is now refused before any input. This applies to all page sizes and was S4a behavior |
| Run: T1 and T4 | Refs from `find` read as changed on a page that reads whole. A part carries other headings and item text than the whole page | A ref issued in a part is always resolved in its part. `check`, `select`, `scroll` and file targets resolve the same way, so they also work on huge pages |
| Run: T1, a virtualized list | A find for an undrawn row found nothing. The agent then read the page after every scroll to find the panel | An empty find names up to three panels that can scroll (`scrollable`, with refs) |
| Run 2: T1, 17.8 requests against 6.8 | With the panel named, agents scrolled it by guessed distances (3,000 px, then back), alternating a find and a read after each step. `scroll` with `to` already searched a panel, but no agent used it | A panel whose role names its items carries `scrollTo`, a ready `act` that scrolls until an item holding the text is drawn |
| Run 3: L4, 3 repeated writes (main: none in three runs) | After "Show recent" replaced 6,000 rows, its unconfirmed answer said `changed: false` and `events` listed no activity, so agents clicked again. The cause was a defect from S3: the activity-report binding never reached Schlub's world, so no report ever arrived, on any page | The binding is added for each new world. Unconfirmed answers report `changed` again, `events` lists activity, and settling waits for real quiet. Main has the defect too: its agents happened to read the table after the click instead |
| Run 3: T1 s5 | The list ref from a semantic read answered `stale_ref` after a find named the same list again: one ref per element, and the find's part ref replaced it. This came from the branch's own fix that resolves part refs in their part | One ref per element per reading context (the whole page, or each part). Issuing one never retires the other |
| Run 4: T1, 11.6 requests against 7.4 | No agent sent `scrollTo`. Agents began with a find even on small pages, as the connection instructions said, then scrolled by guessed distances with a find after each step. Small headline tasks rose 0.6 to 1.2 requests each | The instructions name `find` only for pages too large to read whole, where the size refusal also names it. An empty find with a `scrollTo` adds a top-level `next` line |
| Review of the run-3 fixes | `scrollTo` ignored a find's scope: an item with the same text in another panel could answer it | `to` carries `within` the panel |
| Review of the run-3 fixes | Activity in an out-of-process frame was still dropped: its session had no handler for the report | Frame sessions' reports count toward their tab |
| Review of the run-3 fixes | With settling working, an owed settle on a page that never goes quiet could use a short timeout's whole budget; a busy scroll-to paid the 1.5 s bound twice | An owed settle takes at most half the operation's remaining time; an action's own settle start is kept whether or not it went quiet |
| Run 2: T1 s2 | `hidden` on the deleted row's ref answered `outcome_unknown`: the list reused that element for the next row, so the ref could not decide | Still undecidable, by design. The reason now names the role-and-text form that can decide it |
| Review | Hidden text matched: a hidden cell, `display:none`, a closed `<details>` | Candidates are judged on readable text only |
| Review | Editable content matched, so a protected value in a `contenteditable` field could be recovered by bisecting on `total` | Editable content is never searched |
| Review | `changedSince` on a part that the action removed answered `not_found` after the write | A gone or replaced part has changed, as on the whole-page path |
| Review | A scoped find could show a unit above its scope. Places that were skipped left `truncated: false` | Places stop at the scope. A skipped place marks the answer truncated, and a vanished candidate makes a count incomplete |

Not fixed:

- **An unconfirmed `changed` reports any activity.** On a page with a ticking clock it is always true, so it says the page changed, not that the action changed it.
- **A removed part's ref answers `not_found`, not `stale_ref`.** Nothing wrong is targeted. The ref only stays live until a read retires it.
- **Scroll-to near its deadline** can answer a deadline error instead of `not_found`, when a settle used the margin.
- **Find text and `hasText` disagree on case and spacing.** `scrollTo` copies the find text as typed.

- **A `check` can name a refused read.** It may name a whole-page delta after the action has grown the page past the limit. The refusal then names `find` and `scope`, at the cost of one turn.
- **The cost of a find is bounded by the deadline and the read limits.** Its answer size is not otherwise bounded: one item of 40,000 nodes took 4.5 s.

## Bounds and safety

- **Search.** At most 64 candidates and 10,000 counted matches per search. Each candidate costs one ancestor read plus one small subtree read. A find shows at most 10 places, and an empty one names at most three scrolling panels. Matches are judged on readable text. Script, style, template, noscript and textarea content never matches, and neither do subtrees that do not render, `visibility:hidden` text or editable content. A find therefore cannot count a field's value. Records in find answers withhold protected values exactly as views do, and everything found is tagged `source: "untrusted_page"`. Both walks in the page use explicit stacks.
- **Strictness.** No target resolves from partial data. Uniqueness is either proven over the whole document or refused (`ambiguous`, `text_too_common`, `budget_exceeded`). Expectations that still need the whole page (labels, whole-page revisions) are refused before any input is sent.
- **Not covered.** Frames: the search covers the top document only, as `css` does. Text drawn by stylesheets. A table column on a huge page: a row read on its own has no header row, so the field is `no_column`.

## Verification

- `tests/large_pages.rs` covers:
  - find, with refs that act;
  - counts, budgets and scope;
  - text selectors and extraction on a 12,000-row page;
  - candidates whose refs work;
  - scoped `changedSince` and deltas;
  - `check`;
  - a small page;
  - script-only text.
- `tests/s4a_scale.rs` now asserts the refusals that remain. Request parsing and the MCP budgets are unit-tested.
- The [gates](guide.md#checks) on the final commit are recorded in the [evidence](../evidence/pre-s6/README.md#gates).
- `7543921` fixed two defects found in review after the first benchmark build (`d446b1c`) was pinned:
  - text held only by an inline script made `<body>` a find match;
  - a hidden matching child could hide its rendered parent.

  Neither occurs on the benchmark's pages.
- Each fix found by a benchmark run or a review has a test that fails without it (checked by reverting the fix).

## Benchmark

Five matched runs, all with Haiku 5.5 on the same tasks and seeds: the headline suite (T1 to T8, seeds 1 to 5) and the large-page suite (L1 to L4 and the visible-result L2 and L4, seeds 1 to 10). In each run Schlub at S5 main (`ddb3013`) ran at the same time as the branch build, on separate cores, so the five main arms also measure run-to-run noise. Full tables, paired intervals and tool usage are in the [evidence](../evidence/pre-s6/README.md).

| Run | Branch build | What it measured |
| --- | --- | --- |
| 1 | `d446b1c` | The first build, with Playwright MCP 0.0.88 on the same tasks |
| 2 | `49ce804` | Fixes for run 1's defects and the first review |
| 3 | `49f2cec` | `scrollTo` on empty finds |
| 4 | `279b16e` | Activity reports reaching Schlub; part and whole-page refs side by side |
| 5 | `44fa913` | Find named only for huge pages; the review fixes. The final code |

Run 5, branch against main (means per session):

| Suite | Arm | Success | Requests | Input tokens | Wall | Repeated writes |
| --- | --- | --- | --- | --- | --- | --- |
| Large page | main | 55/60 | 12.90 | 157k | 31.1 s | 0 |
| Large page | branch | **60/60** | **7.83** | **81k** | **21.8 s** | 0 |
| Headline | main | 40/40 | 5.33 | 52k | 14.2 s | 0 |
| Headline | branch | 40/40 | 5.78 | 57k | 17.2 s | 0 |

No arm in any run had a false verification or a false success.

- **Large pages.** The branch completed every large-page session in runs 4 and 5, and main 51 to 58 of 60 across the five runs. L2, deleting one row of a 6,000-row table, fell from about 20 requests to 5 to 7. In run 1 Playwright MCP completed 40/60 with 20 repeated writes.
- **Ordinary pages.** The branch is still slightly more expensive: 0.45 more requests and about 4,300 more input tokens per task in run 5 (paired), down from 1.8 more in run 2. T1 (a virtual list) went from 17.8 requests in run 2 to 9.4, against 8.2 for main in the same run. Wall time is about 3 s higher per headline task. Part of that is settling that now really waits for the page to go quiet, which main does not do.
- **Repeated writes.** The branch had 1, 1 and 3 in runs 1 to 3, all on the L4 task (one in its visible-result variant). It had none in runs 4 and 5, once unconfirmed answers reported the page's change again. Main had 1 in five runs.
- **Not held out.** Most fixes came from transcripts of these same tasks, so run 5 measures the tuned tasks. A run on tasks not used for tuning is still needed.

## Remaining limits and next steps

See the [evidence](../evidence/pre-s6/README.md#conclusions) and the "Not fixed" list above. In brief:

- Labels still need a whole-page read, and `find` searches neither frames nor text drawn by stylesheets. A column in a huge table is `no_column` when its row is read on its own.
- A search keeps at most 64 candidates. Its cost is bounded by the deadline and the read limits, not by a separate budget.
- A `check` can still name a read that the action has made too large.
- An unconfirmed `changed` reports any page activity, not only the action's.
- Recommended next: a resend guard as a disabled experiment, measured on the visible-result tasks. Write-delta should not be adopted as built.

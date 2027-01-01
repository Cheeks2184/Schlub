# S13b increment 1: the page view

What was measured for [increment 1](../../../docs/s13b.md#increments), on 2027-01-01. The build is the one this record is committed with, the comparison (A0) is main at `4aa2425`. Chrome 159.0.8154.112, headless, Ubuntu 24.04, x86-64, 12 threads. No model-driven run was made, and no sealed or E2 material was read.

The view itself is described in the [interface](../../../docs/interface.md#s13b-the-page-view-experiment-off-by-default).

## The review's eleven pages

`node eleven-pages.mjs <schlub>`, one default read a page.

| | Before (A0) | Page view | Asked for |
| --- | --- | --- | --- |
| Facts that are page text | 7 of all 29 facts | **27 of 27** | 27 |
| Links whose fact is a query, shown with `?…` | (in the line above) | **2 of 2** | 2 |
| Controls with a handle | 14 of 18 named | **18 of 18** | 18 |

The first column is the [review's own probe](../../architecture-review/README.md), which the implementation reproduced before it started.

## Cost

`node cost.mjs <A0> <schlub>`, inside a memory limit. Milliseconds of one read over MCP, median and 95th percentile of 40 reads (7 on the large pages). A0 is the semantic view. The same view of the new build with its switches off is not listed: its answers have the same size on every page (on the page that never stops changing they differ with the moment of the read), and its times are within the noise of A0's.

| Page | A0 | Page view | Answer, bytes: A0, page | Peak memory: A0, page |
| --- | --- | --- | --- | --- |
| booking | 2.5 / 3.6 | 2 / 2.8 | 739, 624 | 7 MB, 7 MB |
| dashboard | 1 / 1.8 | 1.5 / 2.5 | 393, 502 | 7 MB, 6 MB |
| table | 8.1 / 9.9 | 10.1 / 11.5 | 2,618, 2,172 | 10 MB, 9 MB |
| plainTable | 1.5 / 2.6 | 1.2 / 2.2 | 334, 331 | 6 MB, 6 MB |
| article | 3.5 / 4.6 | 4.9 / 6.8 | 2,126, 6,783 | 8 MB, 8 MB |
| widgets | 1.1 / 2.6 | 1.6 / 2.6 | 347, 464 | 6 MB, 6 MB |
| inlineError | 1.2 / 2.1 | 1.2 / 2.5 | 532, 408 | 7 MB, 6 MB |
| inlineResult | 1.2 / 1.9 | 1.3 / 2.1 | 401, 353 | 6 MB, 6 MB |
| toast | 0.8 / 1.8 | 1.4 / 2.3 | 450, 365 | 6 MB, 6 MB |
| newPage | 1.1 / 1.9 | 1.4 / 2.2 | 387, 353 | 6 MB, 6 MB |
| frame | 1.3 / 2.6 | 1.5 / 2.4 | 537, 438 | 6 MB, 7 MB |
| 1,000 rows | 183.1 / 208.3 | 219.5 / 247.8 | 4,987, 7,573 | 81 MB, 79 MB |
| 3,000 plain rows | 318.5 / 355.2 | 389.8 / 426.6 | 444, 7,586 | 132 MB, 133 MB |
| 50,000 nodes | 2.2 / 804.9 (refused) | 285.3 / 1067 | 575, 7,676 | 22 MB, 100 MB |
| 10,000 buttons in a line | 533.3 / 599.6 | 628.3 / 714.7 | 4,629, 6,892 | 229 MB, 228 MB |
| one 5 MB text | 0.8 / 2373.3 (refused) | 82.9 / 2368 | 575, 6,506 | 22 MB, 47 MB |
| nested 400 deep | 4.8 / 10.5 | 7.7 / 14.1 | 482, 449 | 8 MB, 8 MB |
| changes without end | 10.8 / 15.6 | 49.2 / 67.9 | 5,006, 5,018 | 10 MB, 13 MB |
| 1,000 frames | 171.6 / 580.2 | 248.5 / 494.9 | 5,599, 7,542 | 20 MB, 37 MB |

- **Slower by up to 2 ms on ordinary pages, and by 18% to 45% on the large tables, the long line and the many frames.** The deeply nested page takes 3 ms more, the one that never stops changing 40 ms more. That is above the 10% at which the plan asks for a reason. The view reads two things where A0 reads one: the accessibility tree and the layout snapshot. The snapshot is the smaller part, about a quarter of the tree's time and a sixth of its size. On the page that never stops changing it reads up to three times, to give as many controls a handle as it can.
- **Two of the large pages were refused before** (`budget_exceeded`) and are now read, without handles. Most of their first read is the attempt to read the tree, in both builds.
- **Memory** of Schlub's own process is A0's on ordinary pages and on large tables. It is 17 MB more with 1,000 frames and 25 to 78 MB more where A0 refuses.

## A defect found on the way

The first version used 6 GB for the page with one 5 MB text. Each of its 2,500 lines was cut from the whole text with `truncate`, which keeps the room of the original. The machine ran out of memory. The probes now run inside a limit, lines hold only their own bytes, and `a_long_text_takes_the_memory_of_its_length` fails on the old code.

## Two sources

| Page (`/s3/huge`) | Accessibility tree | Layout snapshot |
| --- | --- | --- |
| 1,000 rows | 3.3 MB, 104 ms | 0.6 MB, 25 ms |
| 4,000 rows | 13.2 MB, 409 ms | 2.3 MB, 103 ms |
| 16,000 rows | 53.3 MB, 1,645 ms | 9.5 MB, 393 ms |
| 32,000 rows | 106.9 MB, 3,556 ms | 19.2 MB, 870 ms |

One answer from the browser may hold 16 MiB, so the snapshot reaches about six times further.

Neither is enough alone. The tree leaves out everything behind an open modal dialog and everything marked `aria-hidden`, and lists text that is clipped away for sighted people. The snapshot has no roles, names or states, and holds typed passwords in plain text. So the snapshot decides what is drawn and in what order, the tree says what an element is, and a typed value is shown only when the existing withholding rules have answered for that field.

## Elements without a role

`node clickable.mjs`. Twenty patterns, as told by Chrome's `isClickable`, by the pointer cursor (the rule Playwright uses), and by either.

| Responds to input | `isClickable` | Pointer begins here | Chosen rule |
| --- | --- | --- | --- |
| `onclick`, listener, mousedown, icon, `contenteditable` | found | missed unless styled | found |
| Listener and pointer, card | found | found | found |
| Label of a hidden checkbox, table row | found | missed | found |
| Children served by one listener on their list, with pointer | **missed** | found | found |
| The same without a pointer | **missed** | **missed** | found |
| `tabindex` with a key listener | **missed** | **missed** | found |
| `pointerdown` only, `dblclick` only | missed | missed | **missed** |

| Does not respond | `isClickable` | Pointer begins here | Chosen rule |
| --- | --- | --- | --- |
| Pointer, but nothing listens | right | false mark | false mark |
| Section with a counting listener | false mark | right | false mark without controls in it, right with |
| Wrapper that stops clicks from leaving a dialog | false mark | right | false mark without controls in it, right with |
| Title in a card, text in a button, `mouseover` only | right | right | right |

The rule is written at `roleless` in `src/browser/page.rs`. It costs nothing beyond the snapshot.

## Tests

`tests/s13b_page_view.rs` (13, with Chrome) and unit tests in `browser::page`, `browser::refs` and `adapter::mcp`. Checked that they fail without the code they cover. For the first version the escape for page text, the withholding of a value without an accessibility node, the row count at a cut and the count of undrawn text were each removed. For the second review's fixes eight were: withholding by place, names made without values, the surroundings of a scoped read, the comparison of drawn words, rows that hold lines of their own, the cut at the page limit, the count of `aria-hidden` text and of repeated labels. Each time the matching test failed.

The tool list with the switch is within its ceiling of 16,384 bytes with a file grant, and the instructions within 1,024.

## Found in review

Independent reviews ran the view on pages of their own. Every defect is fixed, each with a test.

### First round, seven defects

| Defect | Now |
| --- | --- |
| A box with a fixed name whose text changed kept its handle, and a click opened the new order | A handle whose line shows text is refused once that text changed (corrected in the second round) |
| A 33,000-character hint made a line no answer could hold, and nothing after it could be read | Text in a mark is at most 1,024 bytes, cut with `…`. Marks count towards the page's limit |
| An open custom list showed as one line, without its choices and its button | They follow the field |
| A label was left out although its field had no line | Only a field that has a line replaces its label. A transparent field that can be clicked has one, `not drawn` |
| `leftOut` ignored `depth`, and stayed after the text was gone | It counts what the answer leaves out, anew each time |
| A long table row counted as several | Rows are counted, and a cut inside one says so |
| The place of each control was searched among all controls before it | Read once for the page: 10,000 buttons in a line took 631 ms, not 821 |

Fixing the third, a further case turned up: behind a dialog, the chosen text of a custom list in a frame was shown. Such fields are now known by their `role` attribute where the browser has no accessibility node for them.

### Second round, nine defects

Most were the first round's causes in another place, so the rules were moved rather than the cases added.

| Defect | Now |
| --- | --- |
| Text in a withheld field reached the hint of the next field (`perhaps for "…"`) | What may be written of a field is decided before it is entered, for a whole, a deep and a scoped read. Names the browser made with such a value in them are made again without it |
| A scoped read of a paragraph in a framed editor showed it. Text in a transparent or closed box was shown when asked for alone | A part is read under the clipping, the field and the frame around it |
| An editor with `display: contents`, or with the role of a button, and a list with `role="COMBOBOX"` or two roles, were not recognised in a frame | The browser's own computed style says what can be typed in, `designMode` included. Roles are compared as browsers do, any of several |
| A handle stayed valid when text marked `aria-hidden`, or text beyond byte 520, changed | The handle is bound to a digest of the words drawn in the element, without a length limit, and compared with a new layout snapshot before each use |
| Forty nested lists with long names made a line no answer could hold | A line is split again whenever something is put before it |
| `[searchbox …` was not escaped in page text, nor `#` at the start of a table row | One vocabulary for writing and escaping marks, checked at each mark in debug builds |
| A 5 MB text was kept whole, over the limit of 4 MiB | Cut at the limit before it is kept |
| A row of 31 cells lost its place in the count of rows | Rows are counted by where they begin, in any layout |
| `leftOut` missed a paragraph with the words of a label, and `aria-hidden` text | Counted over what is drawn. A label counts once for each field |

Own probes after the fixes found three more: a whole document could be marked `clickable`, a list lost its name when it held only choices, and an empty editor in a frame claimed a value.

## Found on main, not changed here

The semantic view shows a card number in two places where the page view withholds it. Changing the older view changes a default answer, so both wait for the maintainer.

- A field in a **closed** shadow root: the search for protected fields cannot look there.
- A protected field that stands **in the label of another control**: the browser makes the control's name from the label, the typed number included.

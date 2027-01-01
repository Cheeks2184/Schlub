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
| booking | 1.8 / 2.5 | 2.2 / 3.1 | 739, 624 | 7 MB, 7 MB |
| dashboard | 1.4 / 2.2 | 2.2 / 3.4 | 393, 502 | 6 MB, 6 MB |
| table | 10 / 15.6 | 9.8 / 12.2 | 2,618, 2,173 | 10 MB, 9 MB |
| plainTable | 1.2 / 1.8 | 2 / 6.2 | 334, 331 | 6 MB, 6 MB |
| article | 4 / 5.7 | 4.7 / 5.6 | 2,126, 6,783 | 8 MB, 8 MB |
| widgets | 1.2 / 1.9 | 1.3 / 2 | 347, 464 | 6 MB, 6 MB |
| inlineError | 1.3 / 2 | 2 / 2.7 | 532, 408 | 6 MB, 6 MB |
| inlineResult | 0.8 / 2.1 | 1 / 2.3 | 401, 353 | 6 MB, 6 MB |
| toast | 1 / 1.4 | 1.3 / 2.1 | 450, 365 | 6 MB, 6 MB |
| newPage | 1 / 1.9 | 1.3 / 2.1 | 387, 353 | 6 MB, 6 MB |
| frame | 1.1 / 1.7 | 1.4 / 2.6 | 537, 438 | 6 MB, 6 MB |
| 1,000 rows | 184.9 / 208.1 | 252.7 / 260.3 | 4,987, 7,573 | 81 MB, 79 MB |
| 3,000 plain rows | 316.3 / 365.3 | 383 / 419.4 | 444, 7,586 | 132 MB, 133 MB |
| 50,000 nodes | 2.2 / 777.9 (refused) | 278.7 / 1059.5 | 575, 7,676 | 22 MB, 99 MB |
| 10,000 buttons in a line | 546.3 / 611.2 | 821.1 / 842.5 | 4,629, 6,892 | 229 MB, 228 MB |
| one 5 MB text | 0.2 / 2269.1 (refused) | 83.3 / 2358.1 | 575, 6,506 | 22 MB, 54 MB |
| nested 400 deep | 4.8 / 11.7 | 8.6 / 15.5 | 482, 449 | 8 MB, 8 MB |
| changes without end | 10.7 / 13.8 | 52.6 / 65 | 4,753, 5,826 | 11 MB, 13 MB |
| 1,000 frames | 171.7 / 368.9 | 248.9 / 454.5 | 5,599, 7,542 | 20 MB, 37 MB |

- **Slower by up to 1 ms on ordinary pages, and by 21% to 50% on the large tables, the long line and the many frames.** The deeply nested page takes 4 ms more, the one that never stops changing 42 ms more. That is above the 10% at which the plan asks for a reason. The view reads two things where A0 reads one: the accessibility tree and the layout snapshot. The snapshot is the smaller part, about a quarter of the tree's time and a sixth of its size. On the page that never stops changing it reads up to three times, to give as many controls a handle as it can.
- **Two of the large pages were refused before** (`budget_exceeded`) and are now read, without handles. Most of their first read is the attempt to read the tree, in both builds.
- **Memory** of Schlub's own process is A0's on ordinary pages and on large tables. It is 17 MB more with 1,000 frames and 32 to 77 MB more where A0 refuses.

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

`tests/s13b_page_view.rs` (12, with Chrome) and unit tests in `browser::page`, `browser::refs` and `adapter::mcp`. Checked that they fail without the code they cover: the escape for page text, the withholding of a value without an accessibility node, the row count at a cut, and the count of undrawn text were each removed, and the matching test failed.

The tool list with the switch is within its ceiling of 16,384 bytes with a file grant, and the instructions within 1,024.

## Found on main, not changed here

The semantic view shows the value of a field in a **closed** shadow root even when the field is a card number, because the search for protected fields cannot look there. The page view withholds such a value. Changing the older view changes a default answer, so it waits for the maintainer.

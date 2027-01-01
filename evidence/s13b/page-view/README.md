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
| booking | 1.8 / 2.5 | 2.7 / 3.8 | 739, 624 | 7 MB, 7 MB |
| dashboard | 1 / 2.4 | 1.4 / 2.6 | 393, 502 | 6 MB, 6 MB |
| table | 8.1 / 10 | 9.8 / 13 | 2,618, 2,172 | 10 MB, 9 MB |
| plainTable | 1 / 1.9 | 1.6 / 2.7 | 334, 331 | 6 MB, 6 MB |
| article | 3.7 / 4.4 | 4.7 / 6.6 | 2,126, 6,783 | 8 MB, 8 MB |
| widgets | 1.1 / 2.5 | 1.4 / 2.4 | 347, 464 | 6 MB, 6 MB |
| inlineError | 1.2 / 2.1 | 1.7 / 2.4 | 532, 408 | 6 MB, 6 MB |
| inlineResult | 0.9 / 1.7 | 1.2 / 2.1 | 401, 353 | 6 MB, 6 MB |
| toast | 1 / 1.5 | 1.3 / 2 | 450, 365 | 6 MB, 6 MB |
| newPage | 0.9 / 2.1 | 1.1 / 1.8 | 387, 353 | 6 MB, 6 MB |
| frame | 1.6 / 2.7 | 1.5 / 2.4 | 537, 438 | 7 MB, 6 MB |
| 1,000 rows | 184.1 / 211 | 222.3 / 242.8 | 4,987, 7,573 | 81 MB, 79 MB |
| 3,000 plain rows | 309.6 / 351.8 | 387.3 / 419.9 | 444, 7,586 | 132 MB, 133 MB |
| 50,000 nodes | 2.1 / 780.8 (refused) | 282.5 / 1065.7 | 575, 7,676 | 22 MB, 99 MB |
| 10,000 buttons in a line | 549.4 / 607.4 | 638.3 / 706.7 | 4,629, 6,892 | 229 MB, 229 MB |
| one 5 MB text | 0.3 / 2261.8 (refused) | 81 / 2341.3 | 575, 6,506 | 22 MB, 47 MB |
| nested 400 deep | 5.1 / 11.8 | 8.6 / 14.9 | 482, 449 | 8 MB, 8 MB |
| changes without end | 9.8 / 15 | 45.6 / 65.1 | 5,131, 5,543 | 11 MB, 13 MB |
| 1,000 frames | 176.4 / 395.7 | 250.4 / 455.8 | 5,599, 7,542 | 20 MB, 36 MB |

- **Slower by up to 2 ms on ordinary pages, and by 16% to 42% on the large tables, the long line and the many frames.** The deeply nested page takes 4 ms more, the one that never stops changing 36 ms more. That is above the 10% at which the plan asks for a reason. The view reads two things where A0 reads one: the accessibility tree and the layout snapshot. The snapshot is the smaller part, about a quarter of the tree's time and a sixth of its size. On the page that never stops changing it reads up to three times, to give as many controls a handle as it can.
- **Two of the large pages were refused before** (`budget_exceeded`) and are now read, without handles. Most of their first read is the attempt to read the tree, in both builds.
- **Memory** of Schlub's own process is A0's on ordinary pages and on large tables. It is 16 MB more with 1,000 frames and 25 to 77 MB more where A0 refuses.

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

`tests/s13b_page_view.rs` (14, with Chrome) and unit tests in `browser::page`, `browser::refs` and `adapter::mcp`. Checked that they fail without the code they cover. For the first version the escape for page text, the withholding of a value without an accessibility node, the row count at a cut and the count of undrawn text were each removed. For the second review's fixes eight were: withholding by place, names made without values, the surroundings of a scoped read, the comparison of drawn words, rows that hold lines of their own, the cut at the page limit, the count of `aria-hidden` text and of repeated labels. For the third review's fixes thirteen were, one for each rule that changed, and ten for the fourth's. Each time the matching test failed.

`node probe.mjs <schlub>` tries three rules on pages made by machine, in half a minute: a withheld value in 459 combinations of field and label, pieces of marks spread over random elements, and the count of what a record view leaves out. On the build the third review read it found 51 names with a value in them and 193 copied headings or marks, and counts that were too low. On this one it finds none.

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

### Third round, eight defects

Again mostly two causes: names were cleared by knowing how a browser makes them, and a line was made safe in pieces. Both rules now look at the result.

| Defect | Now |
| --- | --- |
| The outline of later sections, and the answer to an action, used the name that was kept for recognising the element, with the withheld value in it | The browser's name is only compared. What is written is a separate name |
| A value reached a name in three ways that were not foreseen: an element inside a field, the misspelt `aria-labeledby`, and an `id` that another shadow tree has too | Besides following the ways a name is made, each name is searched for every withheld text of its document. With more than 300 of those, or a name cut at its limit, the browser's name is not used at all. An `id` is looked up in its own tree |
| An editor with `display: contents` in a table row was shown | Only wrappers that are nothing else are opened up into cells. Everything else is read under the ordinary rules |
| A button named only by text marked `aria-hidden` kept its handle when that text changed | Any control told by drawn text is bound to it |
| `#` before a link, or alone in the first cell of a row, read as a heading. Found with it: `[` and `e5 button]` on two lines of one cell read as a handle | Page text is made plain in the finished line, not piece by piece |
| `leftOut` missed the text of a custom field without a value, a row of stars, and a hidden text with the words of some label. Found with it: a list marked `aria-hidden` | Anything drawn counts. A label is known by what it labels, never by its words |
| A page of 220,000 lines of one word took several times what it was counted as | Lines are counted with all they take in memory, and keep no spare room. At most 20 MB a page |
| `tools_for(bool)`, a public function, had a new parameter | As before. The new one is `tools_offered` |

### Fourth round, nine defects and one remark

No cause from an earlier round came back. Most of these are things a browser draws that are not in the document, or that a line says besides a name.

| Defect | Now |
| --- | --- |
| An open `<select>` in a frame told which choice is chosen | It lists the choices and says that the value is withheld, as a closed one does. The other views still tell it |
| A button with an `aria-label` equal to its text kept its handle when only the text changed | The text counts whenever the name was given by the author |
| A link kept its handle when its address changed | The address, without its query, is part of what the handle means. A tooltip the line shows counts too |
| Text a stylesheet adds was taken as said by the record around it, for `leftOut` | Only if the record has those words |
| `<details>` without a summary was missing, with Chrome's own "Details" button | The browser's own button has a line and a handle |
| Text that a stylesheet puts after an element came before it: `%12` | In the order in which it is drawn |
| Of a list number made of several parts, one was read: `: Mix` | All parts: `Step 7: Mix` |
| Stars and units in custom fields were missing: `= "57"` for `57 lb` | Shown beside the value |
| A paragraph with bars reads like a table row | **Not changed**, now a known limit. A page can make a real table with the same words, and none of Schlub's own are copied. Escaping every bar would change ordinary text that an agent may have to quote |
| A control with a long name and many choices exceeds 2,000 bytes a line | The documentation says so. It stays within a default answer |

Going through what else a browser draws by itself, three more were found and fixed: the name of a chosen file, the links in parts of a picture (`<area>`) and the labels of groups in an open list.

## Found on main, not changed here

The semantic view shows a card number in two places where the page view withholds it. Changing the older view changes a default answer, so both wait for the maintainer.

- A field in a **closed** shadow root: the search for protected fields cannot look there.
- A protected field that stands **in the label of another control**: the browser makes the control's name from the label, the typed number included.

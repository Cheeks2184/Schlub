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
| booking | 1.8 / 2.9 | 2.1 / 2.9 | 739, 624 | 7 MB, 7 MB |
| dashboard | 1.6 / 2.2 | 1.6 / 2.8 | 393, 502 | 6 MB, 6 MB |
| table | 7.9 / 10.4 | 10.2 / 12.6 | 2,618, 2,172 | 10 MB, 9 MB |
| plainTable | 1.3 / 2.1 | 1.5 / 3.1 | 334, 331 | 6 MB, 6 MB |
| article | 3.7 / 5.4 | 5.9 / 6.6 | 2,126, 6,783 | 8 MB, 8 MB |
| widgets | 1.4 / 2.2 | 2 / 2.9 | 347, 464 | 6 MB, 6 MB |
| inlineError | 1.8 / 2.8 | 2.1 / 2.9 | 532, 408 | 6 MB, 6 MB |
| inlineResult | 1.1 / 1.8 | 1.1 / 2.2 | 401, 353 | 6 MB, 6 MB |
| toast | 1.3 / 2.2 | 1.3 / 2.3 | 450, 365 | 6 MB, 6 MB |
| newPage | 1.4 / 2.3 | 1.8 / 2.5 | 387, 353 | 6 MB, 6 MB |
| frame | 2.1 / 3.1 | 2.7 / 3.5 | 537, 438 | 6 MB, 6 MB |
| 1,000 rows | 201.4 / 228.6 | 245 / 280.5 | 4,987, 7,573 | 81 MB, 79 MB |
| 3,000 plain rows | 321.4 / 383.8 | 393.5 / 431.6 | 444, 7,586 | 132 MB, 133 MB |
| 50,000 nodes | 2.1 / 783.4 (refused) | 294.9 / 1070 | 575, 7,676 | 22 MB, 100 MB |
| 10,000 buttons in a line | 562.1 / 617.3 | 648.1 / 726.4 | 4,629, 6,892 | 228 MB, 229 MB |
| one 5 MB text | 0.4 / 2283.6 (refused) | 81.8 / 2364.4 | 575, 6,506 | 22 MB, 47 MB |
| nested 400 deep | 6.7 / 10.8 | 8.2 / 13.9 | 482, 449 | 8 MB, 8 MB |
| changes without end | 9.2 / 15.6 | 51.7 / 68.3 | 4,943, 5,898 | 10 MB, 13 MB |
| 1,000 frames | 170.8 / 361.4 | 261.9 / 505.1 | 5,599, 7,542 | 20 MB, 36 MB |

- **Slower by up to 2.3 ms on ordinary pages, and by 15% to 53% on the large tables, the long line and the many frames.** The deeply nested page takes 1.5 ms more, the one that never stops changing 43 ms more. That is above the 10% at which the plan asks for a reason. The view reads two things where A0 reads one: the accessibility tree and the layout snapshot. The snapshot is the smaller part, about a quarter of the tree's time and a sixth of its size. On the page that never stops changing it reads up to three times, to give as many controls a handle as it can.
- **Two of the large pages were refused before** (`budget_exceeded`) and are now read, without handles. Most of their first read is the attempt to read the tree, in both builds.
- **Memory** of Schlub's own process is A0's on ordinary pages and on large tables. It is 16 MB more with 1,000 frames and 25 to 78 MB more where A0 refuses.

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

`tests/s13b_page_view.rs` (16, with Chrome) and unit tests in `browser::page`, `browser::refs` and `adapter::mcp`. Checked that they fail without the code they cover. For the first version the escape for page text, the withholding of a value without an accessibility node, the row count at a cut and the count of undrawn text were each removed. For the second review's fixes eight were: withholding by place, names made without values, the surroundings of a scoped read, the comparison of drawn words, rows that hold lines of their own, the cut at the page limit, the count of `aria-hidden` text and of repeated labels. For the third review's fixes thirteen were, one for each rule that changed, ten for the fourth's and thirteen for the fifth's. Each time the matching test failed.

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

### Fifth round, eight defects and one remark

A narrower review, of the fourth round's changes and of ordinary pages. Two of the blockers were a handle that outlived its line, one was a handle that died without need, and one was text missing in a framed list.

| Defect | Now |
| --- | --- |
| `Invoice 1 23 USD` became `Invoice 12 3 USD` and the handle stayed | The comparison keeps the spaces between words, also those that only a margin makes |
| A button with a given name and no text got the text `Order 42` and kept its handle | That it had none counts |
| Groups in an open list in a frame were missing, so two choices "London" looked the same | Shown, as outside a frame. The chosen one stays withheld |
| A tooltip that no line shows, such as "2 unread", ended a handle | It counts only where the line shows it. A symbol beside a name, such as a tick, does not count either: it is a state |
| The first query on a link's address ended its handle | No query or fragment counts, old or new |
| The author's own marker beside a summary was missing | Shown: `Step 1: Bake`. Only the browser's triangle is left out |
| The sentence of a consent box with a link in it came twice | Once, and the link keeps its handle |
| `leftOut` did not count a chosen file's name or the groups of a list | It does |
| Text a stylesheet repeats was copied for each element | Shared, except where it is put together from parts, and there up to 4 MB in all. With 400 elements of 50 KB each, Schlub's process peaks at 59 MB |

The automated review on the pull request found one more, and a serious one: a control whose mark is longer than a line, followed in the same line by a text longer than a line, ended the controller. Any page could do that to a session with the switch on. Fixed, with a test that stops on the old code.

## Found on main, not changed here

The semantic view shows a card number in two places where the page view withholds it. Changing the older view changes a default answer, so both wait for the maintainer.

- A field in a **closed** shadow root: the search for protected fields cannot look there.
- A protected field that stands **in the label of another control**: the browser makes the control's name from the label, the typed number included.

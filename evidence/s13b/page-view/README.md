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
| booking | 1.7 / 2.7 | 2.5 / 3.3 | 739, 624 | 7 MB, 7 MB |
| dashboard | 1.3 / 2 | 1.7 / 2.8 | 393, 502 | 6 MB, 7 MB |
| table | 8.2 / 9.9 | 12.1 / 13.8 | 2,618, 2,173 | 10 MB, 10 MB |
| plainTable | 0.9 / 1.6 | 1.6 / 2.6 | 334, 331 | 6 MB, 7 MB |
| article | 4 / 4.9 | 5.6 / 7.6 | 2,126, 6,783 | 8 MB, 8 MB |
| widgets | 1.2 / 1.9 | 1.7 / 2.7 | 347, 464 | 6 MB, 6 MB |
| inlineError | 1.2 / 2.1 | 1.2 / 1.9 | 532, 408 | 6 MB, 7 MB |
| inlineResult | 0.7 / 1.4 | 1.3 / 2.2 | 401, 353 | 6 MB, 6 MB |
| toast | 0.9 / 2 | 1.3 / 2.1 | 450, 365 | 6 MB, 6 MB |
| newPage | 0.7 / 1.3 | 1 / 1.5 | 387, 353 | 6 MB, 6 MB |
| frame | 1.2 / 2.1 | 1.9 / 3.4 | 537, 460 | 6 MB, 7 MB |
| 1,000 rows | 181 / 205.9 | 264.9 / 293.7 | 4,987, 7,573 | 81 MB, 79 MB |
| 3,000 plain rows | 305.5 / 352.7 | 464.7 / 503.2 | 444, 7,586 | 132 MB, 134 MB |
| 3,000 plain rows, scrolled | 311.6 / 358.5 | 460.6 / 536.5 | 454, 7,599 | 132 MB, 133 MB |
| 50,000 nodes | 1.8 / 776.1 (refused) | 537.3 / 1313 | 575, 7,676 | 22 MB, 142 MB |
| 10,000 buttons in a line | 540.2 / 596.9 | 734.9 / 926.1 | 4,629, 6,892 | 228 MB, 229 MB |
| one 5 MB text | 0.4 / 2244.3 (refused) | 89.3 / 2340.4 | 575, 6,506 | 22 MB, 47 MB |
| nested 400 deep | 4.8 / 13.8 | 11 / 19 | 482, 450 | 8 MB, 9 MB |
| changes without end | 10.4 / 12.5 | 64.6 / 95.9 | 5,169, 6,571 | 10 MB, 14 MB |
| 1,000 frames | 178.7 / 388 | 1070.9 / 1276.3 | 5,599, 7,534 | 20 MB, 45 MB |

- **Slower by 4 ms or less on the eleven ordinary pages, and by 36% to 52% on the large tables and the long line.** The deeply nested page takes 6 ms more, the one that never stops changing 54 ms more. That is above the 10% at which the plan asks for a reason. The view reads two things where A0 reads one: the accessibility tree and the layout snapshot, with how far each box was scrolled. On the page that never stops changing it reads up to three times, to give as many controls a handle as it can.
- **The scroll offsets are about half of that.** Without them the large tables took 22% longer, or 62% where a box had been scrolled, and a page could read differently for it ([eleventh look](#eleventh-look-ten-more)). Measured alone on 3,000 rows, they take Chrome 80 ms and the styles that go with them 40 ms.
- **1,000 frames take six times as long** (1,071 ms instead of 179). Chrome checks the layout of all frames again for each element whose offset it reads: 716 ms for this snapshot instead of 58. It is the worst case found, and it does not show with one frame.
- **Two of the large pages were refused before** (`budget_exceeded`) and are now read, without handles. Most of their first read is the attempt to read the tree, in both builds.
- **Memory** of Schlub's own process is A0's on ordinary pages and on large tables. It is 25 MB more with 1,000 frames and 25 to 120 MB more where A0 refuses.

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

`tests/s13b_page_view.rs` (30, with Chrome) and unit tests in `browser::page`, `browser::drawn`, `browser::told`, `browser::refs` and `adapter::mcp`. Checked that they fail without the code they cover. For the first version the escape for page text, the withholding of a value without an accessibility node, the row count at a cut and the count of undrawn text were each removed. For the second review's fixes eight were: withholding by place, names made without values, the surroundings of a scoped read, the comparison of drawn words, rows that hold lines of their own, the cut at the page limit, the count of `aria-hidden` text and of repeated labels. For the third review's fixes thirteen were, one for each rule that changed, ten for the fourth's and thirteen for the fifth's, six for its re-check's, fourteen for the third look's, sixteen for the fourth's, six for the fifth's, six for the sixth's, eighteen for the seventh's, thirteen for the eighth's, eighteen for the ninth's, sixteen for the tenth's, twenty for the eleventh's, twenty-four for the twelfth's, eighteen for the thirteenth's, eighteen for the fourteenth's, eleven each for the next three and five for the eighteenth's. Each time the matching test failed, or the check in the debug build stopped it.

`node probe.mjs <schlub>` tries ten rules on pages made by machine, in about two minutes: a withheld value in 527 combinations of field and label, pieces of marks spread over random elements, the count of what a record view leaves out, the life of a handle while the content around it changes, labels beside fields with almost the same name, cards read alone and with the whole page, captions, typed texts and choices in elements with any role and name, boxes and lists scrolled to different places, the sides to which 840 kinds of boxes scroll, and what the browser itself finds by scrolling. On the build the third review read it found 51 names with a value in them and 193 copied headings or marks, and counts that were too low. On this one it finds none.

The tool list with the switch is within its ceiling of 16,384 bytes with a file grant, and the instructions within 1,024.

**Regression gates.** S1, S2, S3 and the S5 boundary gate pass on `084d032`, run one after another with nothing beside them. What was committed after that is documentation only. The workspace suite there is 443 passed, none failed and 2 ignored, which are measurements. The page view tests also pass on Chrome 158.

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
| Text a stylesheet repeats was copied for each element | Shared, and put together only while it is read |

The automated review on the pull request found one more, and a serious one: a control whose mark is longer than a line, followed in the same line by a text longer than a line, ended the controller. Any page could do that to a session with the switch on. Fixed, with a test that stops on the old code.

### Re-check of the fifth round, eight more

The fixes of the fifth round were read again by themselves. Three of the four blockers had one cause: the comparison behind a handle read the page by rules of its own, a little different from those that write the line.

| Defect | Now |
| --- | --- |
| A picture nobody sees between two digits counted as a space, so `Invoice 123 USD` and `Invoice 1 23 USD` were the same | A line and its handle use the same rules for where a space stands. Another line break, or a hidden element, changes neither |
| `Order…` in a stylesheet was taken for a cut, and the number after it was lost | Nothing is cut there any more |
| A consent box named `Pay 12 3 USD today.` hid the sentence `Pay 1 23 USD today.` beside it, and a link in it lost its own words | Spaces count when a name was given by the author. A control in a label keeps its text |
| The limit on copied text was itself exceeded | There is no copy to limit |
| A button that became narrower ended its handle | See the first |
| The tooltip of a symbol that the line tells by its label ended its handle | Only the one that is shown counts |
| A group with another name than its label was not counted in `leftOut` | It is |
| The author's `⚠` beside a summary was missing | Shown. Only the browser's own triangle and dots are left out |

`probe.mjs` has a fourth part since: 1,800 controls whose content changes a little, in a space, a word, a wrapper or something nobody sees. A handle must live exactly as long as its line says the same. It found 73 wrong ones in the build before the fifth round and 25 in the one after it. The next check showed that it was itself too lenient, and it is stricter now (see there).

### Third look at the same rule, seven more

The comparison behind a handle still had rules of its own, and two of the three blockers were again a difference between them and the writer's. So it no longer has any. The code that writes a line makes the digest of what the line says in the same step, and a handle is checked by writing that one element again with the same code ([`page::still_says`](../../../src/browser/page.rs), [`told.rs`](../../../src/browser/told.rs)). A label is compared with its field's name in the same way: by writing it. The separate reader is gone.

| Defect | Now |
| --- | --- |
| `€20` became `$20`, the sign being the author's list marker, and the handle stayed | The same code reads both. Signs count as the line has them |
| `1`, a picture of one pixel (or a space without size, or a generated box) and `23` counted as `1 23`, while the line said `123` | See the first |
| A label drawn `Pay 1 23 USD` was left out beside a box named `Pay 123 USD`, and `Use 5 mW` beside `Use 5 MW` | A label is left to a name of the author's only if the name has the same words to the letter |
| The probe did not notice a space beside a full stop or a comma, and took two missing handles for one that lived | It compares to the letter, and both must be there |
| A part of a label with a listener of its own had no handle | `[e2 clickable "terms"]` |
| `Delete 17` with a second space in a tooltip ended a handle, though the line stayed the same | The tooltip counts as the line shows it |
| Texts in withheld fields were all gathered before their limit was applied | The limit applies to each |

Found with them by the stricter probe and by reading the writer again: a browser's own name lost a price too (`Cost 199` for a drawn `1 99`), a progress bar in a clickable box vanished beside its text, and a clickable text was cut at 1,024 bytes instead of following its mark.

The probe has a fifth part now, 600 labels beside fields with almost the same name, and uses a third of the handles before the page is read again. In four runs with different seeds it tried 7,200 handles and 2,400 labels and found nothing wrong. In the build of the fifth round it finds 89 and 214.

### Fourth look, eight more

Six blockers and two smaller ones. Most came from comparing only a part of what a line says, by one rule when it was written and by another when it was checked. A handle now has one digest of all that its line says beside the role and name, made by the same code both times and compared whole.

| Defect | Now |
| --- | --- |
| An empty message in the middle of a number counted as a space: `Pay 123 USD` and `Pay 1 23 USD` were the same | What has no content leaves no trace |
| `A \| B` and `C` in two cells were the same as `A` and `B \| C` | The edge of a cell is counted as a sign that page text cannot have |
| `⚙` got the tooltip `Delete order 17` and kept its handle | A tooltip that the line gains or loses counts |
| A card with a field's label in it read one way with the page and another way alone, and each reading ended the handle of the other | In something clickable a label is always written. What a card says no longer depends on what else is read |
| `Pay 1 99 USD`, one of two labels of a box, was left out because the browser's name had the words in one place and the numbers in another | One place must have both, each number whole |
| A choice in a closed list, named by a paragraph with a card number in it, was listed with the number | Choices are named under the rule for all names |
| A button lost its handle when a name equal to its text was taken away, though its line stayed | The same line is the same digest, whoever gave the name |
| The price in a button, as the name of a picture, was missing when the author had named the button | The content follows: `[e4 button "Show"] Buy [image "Price 17"]` |

Found while fixing them: a name that its author gave and that says more than the content was left out when the content took several lines.

Debug builds now read the digest off the finished lines of every control and box, wherever nothing but text, pictures and cells stands in them, and stop when it differs. All browser tests and two runs of the probe ran under that check. The probe changes tooltips, uses table rows and empty messages, no longer skips the lists of choices, tries two labels for one field, and has a sixth part: 200 cards with labels in them, read alone and with the page. Six runs with different seeds tried 10,800 handles, 3,600 single labels, 7,200 labels in pairs and 1,200 cards, and found nothing wrong, also after the fifth and the sixth look. In the build before, one run finds 11 choices with a value, 14 handles and 216 differences between a card and its page. It does not find the pair of labels there, which a test covers.

### Fifth look, five more

All eight of the fourth look's were confirmed as fixed. Four blockers and a smaller one remained, the first of them made by the fourth look's own fix.

| Defect | Now |
| --- | --- |
| In a list in a frame, the name of the chosen choice came out empty and the others did not. That told which one is chosen | A choice is named from its author's words alone. Whether it is chosen, or has a withheld text in it, plays no part |
| The value of a custom list was the name of a choice, with a card number in it: `= "Card 4111… on file"` | A value that does not stand in the field itself is searched for withheld text, and the choice's name is written in its place |
| A card kept its handle when a link in it led elsewhere, though the line had the new address | A card is told by the addresses in its lines too, without what follows the path |
| `aria-label="Choose between €17 and €42"` hid which of the two prices the button showed | What is drawn is left out only if the author's name is the same to the letter. Otherwise both are said: `[e4 button "Monthly or yearly" shows "Monthly"]` |
| A change in a tooltip beyond the part that the line shows ended the handle | The digest has as much as the line |

Found while fixing them: the words of a choice included the text of a script in it. The probe has 100 lists in frames since, each read three times with another choice chosen. The three readings must be the same.

A card is told by its texts, names and addresses. The states, the values and the lists of choices of the controls in it may change, and it is the same card.

### Sixth look, two more

The five of the fifth look were confirmed as fixed. Both new ones have the cause of its fourth in other places: a name that *has* the drawn words was taken to *say* them. So the rule is now one, for controls, labels, choices and values, and for names from any source: what is drawn is left to a name only if the two are the same words. In a name that the browser made of them, spaces and capitals may differ.

| Defect | Now |
| --- | --- |
| A button with the tooltip "Switch between Monthly and Yearly" as its name did not say which one it showed | `shows "Monthly"`. The same for words that only a screen reader gets beside the drawn ones, and for `<input type="button">` |
| The choices of a `<select>` with names of their author's (`Window seat`) came without what the list draws (`12A`) | `= "Window seat" shows "12A" options ("Window seat" shows "12A", …)`. The drawn text is also what `select` accepts |

Two labels of one field are left out only if together they are its name.

One thing is accepted: a button that is known by the name the browser made of its text is checked by that name alone, as in every other view. If only a space that the name does not have appears on the page, its handle stays until the page is read again.

### Seventh look, six more

The two of the sixth look were confirmed as fixed. Five blockers and a smaller one remained. Three of them came with the last two rounds: captions are read from an attribute since, and that path skipped rules which the others follow.

| Defect | Now |
| --- | --- |
| A masked `<input type="button">` with a code as its caption was written out | `[e1 button "Reveal code" protected]`. Masked, or with `autocomplete="one-time-code"` and the like, in frames too. Words such as "password" in its name do not count on a button: "Reset password" says what it does |
| The caption of a button that its author calls a link changed from `Order 217` to `Order 829`, and its handle still clicked it | A button is never taken for a field, whatever its role. Its caption is a part of what the handle stands for |
| A list that draws `5 MW` for a choice named `5 mW` gave its value as `5 mW` only | Capitals count everywhere. The browser makes its names after `text-transform`, so they have the capitals that are drawn |
| `Order 1<!-- -->23` in a choice was written as `Order 1 23` | Pieces of one text stay together |
| A name of 1,024 bytes or more left out the caption beside it, and the handle did not notice when that changed | A long name is cut and never hides what is drawn |
| One list of choices full of quotation marks made a line of 20 KB | The choices of one list take at most 2,000 bytes. The rest is counted |

The same causes were then looked for in other places. Found and fixed: text typed in a field that its author calls a button was missing, as was the chosen one of such a list; `<input type="submit">` without a caption of its own did not say the browser's ("Submit"); a value of 1 was taken to be said by a "12" beside it; a hint (`placeholder`) that differs from the name only by capitals was left out; and a value differing by a space from what its author's name says was not shown.

The probe has a seventh part for this: 600 elements that draw a text from an attribute, from what is typed or for a choice, with any role and a name that is nearly the same, much longer or none. What the page's own script reads as the text must be in the line to the letter. In the build before, one run finds 217 breaches. Here none.

One thing is accepted: where the layout snapshot has no drawn text (captions of `<input>`, choices, hints), capitals set by a stylesheet are not known, and the text is written as its author wrote it.

### Eighth look, six more and one declined

The six of the seventh look were confirmed as fixed. Three blockers and three smaller ones were new.

| Defect | Now |
| --- | --- |
| A list that stands open showed only its chosen one if its author called it a menu, or behind a dialog | Whether a list stands open is told by what makes the browser draw it so, not by its role. Its choices are written with or without a handle |
| The record views did not count the caption of a button, a hint or a chosen text that their records do not say | `leftOut` counts them, and text typed in a field whose record has no value |
| A hint of symbols alone (`€`, `__/__/____`) was dropped | Any hint that can be seen is written, also in an empty password field |
| A value of 1 counted as said by "Maximum 1,250" | A value is left to the text after the mark only if the two are the same |
| The choices of a closed list that its author calls a button were neither listed nor counted | Listed like those of any closed list |
| A name cut at 1,024 bytes did not say so | It ends in `…` |

Found while fixing them: a page with a visible field marked `aria-hidden` was said to keep changing, and was read three times. The browser has no entry for such a field, so it is shown without a handle and the note is gone.

**Declined:** a button with the role of a picker (`<input type="button" role="combobox" value="Order 217">`) keeps its handle when another value is chosen in it. That is the rule for every field, and the same as for a native list: the handle stands for the picker, and its line writes what is chosen as a value (`= "Order 217"`), not as what the control is. Ending it would end the handle of every picker each time it is used.

The probe's seventh part has hints and open lists of any role since. It reads a quarter of its pages behind a dialog, and compares `leftOut` with what the record views do not say.

What the browser itself writes in an empty field or a file button is not repeated: "mm/dd/yyyy", "Choose File", "No file chosen".

### Ninth look, seven more

The six of the eighth look were confirmed as fixed, and the reason for the one that was declined was accepted. Five blockers and two smaller ones were new. Three of the five had one cause, which went further than the review's examples.

| Defect | Now |
| --- | --- |
| **What a box was scrolled past was missing.** Anything above or left of the document counted as out of reach, also inside a box that scrolls. A list of messages at the top of a page, read to its end, lost its earlier ones and only counted them in `undrawn` | Inside such a box the limits are those of its content, wherever it was scrolled to. Text put far to the left for screen readers is outside them and stays unseen. The same holds where a page scrolls in its `<body>`, and where a box is zoomed or scaled |
| So a framed list showed other choices for each chosen one, which gave that away | The same lines whichever is chosen |
| And choosing in an open list ended the handle of the list | It stays the same list |
| A choice that was out of sight when its words changed was still clicked through its old handle | An element that is not to be seen now but may still be clicked is written as if it were, and compared. This holds for a button that became transparent too |
| A number field showed the browser's number, not the typed one: 123456789 as `123456790`, `25 kg` as `25`, and `0` instead of a hint | What is typed is written, to the letter |
| A list for several choices with one line (`<select multiple size="1">`) was read as an open list, and its chosen one was lost | It is a closed list: `= "Bergen"`, or `= "2 selected" shows "Lima, Quito"` |
| Choices inside other elements of their list vanished behind a dialog, and choices with a role of their own were not listed | Choices are found by what they are, wherever they stand in the list and whatever their role |

How far each box was scrolled was asked for only when something in a box that scrolls began above or left of the document. That did not last: see the [eleventh look](#eleventh-look-ten-more).

The probe has an eighth part for this: 60 pages a run, 20 random layouts, each scrolled to the start, to the end and between. Boxes scroll in all four directions, stand in one another, are drawn at other sizes and hold lists longer than their window. Some pages scroll in their `<body>`. The lines must be the same each time. On the build before the seventh look one seed finds 96 breaches, here three seeds find none.

### Tenth look, eleven more

The seven of the ninth look were confirmed as fixed. This review was stopped by its model provider's content filter before it wrote a report, so it gave no verdict. Its notes and pages show nine new defects, most of them in the fix for the first of the seven. All nine were seen on its own pages, before they were fixed and after. The last two came up when the probe got pages that begin at the right. So this build still needs a complete independent look.

| Defect | Now |
| --- | --- |
| In a box scrolled sideways, controls that are placed by themselves were missing, such as the months of a carousel | They count as content that was scrolled past, as any other |
| In a scrolled box, a box that has room for its content lost it | Its limits are those of its content too, whether it scrolls or not |
| After a choice changed, the line `[e1 listbox … scrolls down]` still had the handle that had just ended | The marks of one element have one handle, on a later read too |
| Text put far away for screen readers was shown in a box at the start of its offset, if the box was tall or wide enough | A box goes on only to the side its content runs to, by its direction, its order and its writing mode |
| A framed list with its bar hidden by a stylesheet (`overflow: hidden`) showed other choices for each chosen one, which gave that away | A list always has all its choices |
| The same where the page is so large that the offsets do not fit the answer | Then all content of boxes that scroll is shown, whatever the offset |
| A faded button with a text for screen readers in it was refused as changed | What is put more than 1,000 pixels away from an element is not part of what it shows |
| A page that begins at the right by its stylesheet and not by `dir` lost its content to the left | The direction is the one that the browser uses |
| In a box that scrolls in one direction, text cut off in the other was shown | The cut side counts in `undrawn` |
| On a page that begins at the right, text put away to the right was shown | The window has a limit on that side |
| A page with upright lines that run to the left (`writing-mode: vertical-rl`) showed those of its first screen only | The window scrolls to the left there too |

The reviewer's pairs of framed lists, alike but for the chosen one, were compared in the page's own frame and another site's, one and two frames deep: 100 pairs at 25 styles and sizes read the same. On the build before, 24 did not. The probe now makes such boxes, lists and pages too.

A limit that remains: a number that is typed but not finished, such as `12e`, reads as an empty field. The browser gives a page no value for it, and Schlub none either.

### Eleventh look, ten more

The eleven of the tenth look were confirmed as fixed on the review's own pages. Seven blockers and three smaller ones were new, five of them next to the last corrections and three caused by them. This was the third look in a row at boxes that scroll, so the rule was replaced and not corrected again.

**The cause was two ways to read a page.** How far boxes were scrolled was asked for only when something lay out of place. Without it one rule said what can be seen, with it another, and the two did not agree everywhere. So scrolling one box changed what was said of another one, or ended its handles.

Now there is one way. The offsets are part of every snapshot. And one rule says what can be seen in a box that scrolls: **the part of the box that can be seen itself, moved by as much as the box can be scrolled to each side.** Where it is scrolled to at the moment cancels out.

| Defect | Now |
| --- | --- |
| A framed list whose value is withheld did not change itself, but what stood beside it did, by the chosen option | Nothing on a page depends on where something else was scrolled to |
| The same list with upright lines at the right edge lost options itself | All of them |
| On a page that begins at the right, a carousel lost what it was scrolled past | All of it, in both positions |
| Scrolling a feed ended the handle of a button that has nothing to do with it | It stays |
| A box that holds its placed rows only by a `transform` lost those it was scrolled past | What holds placed content is told as the browser does it: `transform`, `filter`, `contain`, `will-change` and the like, not only `position` |
| A box that scrolls, in a narrower one that cuts it off, showed what the outer one hides for good | That part counts in `undrawn` |
| `area scrolls down` where only up was left, in a chat log that begins at its newest line. The same for left and right | The sides that are left. The older views still have this ([issue #45](https://github.com/Cheeks2184/Schlub/issues/45)) |
| Rows that wrap upwards (`wrap-reverse`) were lost | To which sides a box scrolls is the same as in Chrome for 840 combinations of display, direction, writing mode, order, wrapping and alignment |
| A faded button with a helper text 999 pixels away was refused as changed | It is written in its own place first, only not transparent |
| A page with upright lines and only placed controls read as empty | They are there |

Four more came up on the way, all in what lies beside the window or a border: a menu parked to the right of a page that hides its sideways overflow, a fixed drawer or message outside the window, and content beyond a window that leaves scrolling to `<body>` were shown, and so was text under the border of a box that cuts it off. They count in `undrawn` now.

**An independent judge.** The probe's expectations were made by hand until now, and shared the mistakes. Its last part has none. Each of 80 random pages a run has boxes of every kind in one another. The page itself scrolls to each text in several ways and asks the browser what stands at its place. The page view must show exactly the texts that were found there. On nine seeds, 39,000 texts, none is wrong. About 3% are seen only by a small part and not judged. On the build before, the first four pages alone had more than 30 breaches.

### Twelfth look, eight more

The ten of the eleventh look were confirmed as fixed. Seven blockers and a smaller one were new. In six of the eight, text and controls that a person can see were missing, in four of them because the last correction cut more strictly.

**The rule had the wrong default.** It hid what it could not place. But the two mistakes are not alike. A text too many costs an agent a few words, and a click on it is refused. A missing button ends the task. So now **text is left out only where it is certain that nobody can see it.** Where a page turns or mirrors a part, draws it on top of everything or names another place to cut, all that might be seen is shown.

| Defect | Now |
| --- | --- |
| A page with `overflow-x: hidden` on both `<html>` and `<body>`, as many have, lost everything below its first screen | The `<body>` counts as the one that scrolls only if it has something to scroll or is no higher than the window |
| An open popover inside a menu that cuts its content off was missing, and so was a dialog in a frame | What is drawn on top of the page (`overlay: auto`) is not cut off, moved or faded by what is around it in the document |
| In a form turned by 2°, a framed list whose value is withheld showed other choices for each chosen one, which gave away the part of the list | In a turned, slanted or mirrored part all content of a box that scrolls is shown |
| A conversation that a page turns over so that it grows upwards, and a mirrored carousel, lost rows depending on where they were scrolled to | The same |
| A box that scrolls had no handle and no mark in a frame or a closed shadow root | The mark comes from the layout snapshot, which has them all. It is no longer limited to 16 boxes on a page |
| Text outside the edge of a box was missing though the page allows it there (`overflow-clip-margin`) | The cut is at the farthest place that the page can mean |
| Where `<html>` itself is moved by a `transform`, a footer fixed to its end was missing until the page was scrolled there | It is read as part of the page, as Chrome draws it |
| Text below a `<body>` of one screen that cuts it off (`overflow: clip`) was shown | It counts in `undrawn` |

Two more were found before the next look:

- **A row of a table with `overflow: hidden` cut off its cells that go on in the next rows.** Chrome shows them, and so does the page view now.
- **A frame that scrolls as a whole did not say so,** and nothing in it had a handle to scroll it. Chat windows are often made that way. It has one now: `[e1 area scrolls down]` after the line that names the frame.

That a field in a frame scrolls is not said: it would tell something of a value that is withheld. Neither is it said of a list whose value is withheld.

**The judge had a gap as well.** It looked for a text by moving each box towards it. In a mirrored part that leads away from it, so it found nothing and agreed with the wrong answer. Now it also puts the boxes at offsets of their own, in both directions. And its pages have what this look was about: turned, slanted and mirrored parts, parts in space, popovers, other places to cut, and six more ways to style `<html>` and `<body>`. It found two mistakes in the first version of this correction. In a quarter of the pages, those with turned parts, it only asks that nothing is missing, and counts what is shown to be safe. On twelve seeds, 53,000 texts, none is wrong, 4,000 are shown to be safe and 1,000 are seen only by a small part and not judged. On the build before, 30 texts are missing in the first 13 pages.

### Thirteenth look, seven more

The eight of the twelfth look were confirmed as fixed. Seven blockers were new, three of them caused by the last correction. They are of two kinds: what a scroll mark says and does, and four layouts in which the cut was wrong.

| Defect | Now |
| --- | --- |
| The mark of a box that scrolls told something of a withheld value: `scrolls right` beside one of two possible choices, `scrolls down` around a long note and not around a short one | A field whose value is withheld has no such mark. A box around one, or in one, only says `may scroll`, whatever the value is |
| The handle of a `<body>` that scrolls in a window that does not moved nothing | It moves that `<body>`. On a page of its own such a `<body>` has a mark now too |
| The handle of a list moved the page once the list had nothing more to scroll | A handle that a line offered for scrolling moves that box and no other. If it no longer scrolls, the answer is `stale_ref` and nothing is moved. Other handles still move the nearest box around them, as a wheel does |
| A panel uncovered from one side (`clip-path: inset(50% 0 0 0)`) was missing | Only a clip of all of it, from two opposite sides together, hides it |
| A popover in a menu that is turned, scrolls and has faded out was missing | It is read as part of the page, wherever it stands |
| Behind a dialog that locks the window, a wide page that had been scrolled lost what was in sight | A `<body>` counts as the one that scrolls only if the window was never scrolled |
| `rotate: 0deg` counted as turned, so a drawer parked beside its box was shown | What turns nothing does not count: a turn by zero, a move in space, a `perspective` with nothing turned in it |

The smaller one stays: a frame that changes its document's title ends the handles in it. That is the same on main, and errs to the safe side.

**The probe** has turns by zero, cameras and moves in space among its ordinary pages now, where the answer must be exact, and looks longer at the turned ones. On twelve seeds, 48,600 texts, none is wrong, 2,900 are shown to be safe and 1,100 are seen only by a small part and not judged. One text on the way was wrongly reported as missing. A picture showed that it is not drawn: where a box that scrolls also names another place to cut, which has no effect there, Chrome says that a text in that margin can be hit. The probe no longer makes such boxes.

### Fourteenth look, six more

The seven of the thirteenth look were confirmed as fixed. Six blockers and a smaller one were new, five of them older than the last correction. They are about what a scroll mark says, what its handle moves, and two more ways in which a page cuts or moves its parts.

| Defect | Now |
| --- | --- |
| A box around a form field that grows with its value still told something of it: `scrolls right` beside one of two choices, `scrolls down` around a long draft | A box around any field whose value is withheld only says `may scroll`, unless the field cannot grow: a slider, an open list |
| `scroll` with a handle and `to` brought the element into view by moving the page around the box as well | Only the box is moved, and boxes in it that the element stands in. An element that is not in the box is refused with `not_found`, and nothing is sent |
| The handle of a frame still scrolled it after its page had locked the scrolling | A script can scroll what a person cannot, so every handle for scrolling is checked for that first: `stale_ref`, and nothing is sent. Neither does it move a box to a side where the box hides what it has |
| A wide page that was scrolled sideways and then shut to that side lost what was in sight | What is in sight when the page is read counts as seen |
| Under a clip of all of it, content that is `absolute` or `fixed` was shown, and so was a button that is clipped to nothing itself | A clip path takes all that stands in the element, and the element. A clip in pixels, an ellipse and corners on one line are understood too |
| With a `perspective` on the box and depth in it, a row was lost when the box was scrolled | The two together count as a turned part, so all is shown. One without the other does nothing, as before |
| `scroll` with `to` only searched downwards from zero, so in a conversation that grows upwards, or a strip that scrolls sideways, it found nothing and said that it had looked everywhere | With a handle for scrolling it begins at the farthest end, and goes sideways where that is the only way. It also looks in the frame that the box is in. Without such a handle nothing has changed ([issue #47](https://github.com/Cheeks2184/Schlub/issues/47)) |

**The price of the first one:** every box with a scrolling style around a text field, and every frame with such a field in it, now has a line `may scroll`, also where there is nothing to scroll.

**The probe** clips boxes to nothing, and by a part on the lenient pages. Depth and a camera stand together only on those. On twelve seeds, 48,400 texts, one is wrong: a strip half a pixel high, where Chrome rounds the size of a box that is drawn at 1.3 times its size. 2,600 are shown to be safe and 1,000 are seen only by a small part and not judged. It also found that a strip of a scrolling box too thin to see let all its content count as seen.

The cost was measured again and is the same within its noise.

### Fifteenth look, and a browser that CI has

CI failed on `870daa0`, in one test and every time: it has Chrome 158, and the looks so far were all on 159. The page view called an ordinary frame with `srcdoc` `sandboxed`. Chrome 158 reports no origin for a frame without an address, sandboxed or not. The page view now asks the document of such a frame. The default views have the same defect, and keep it for now, because correcting them changes a default answer ([issue #49](https://github.com/Cheeks2184/Schlub/issues/49)). The tests of the page view were run on both versions from here on.

The re-check of `870daa0` confirmed all earlier fixes on their own pages and found six blockers and five smaller defects, two of the blockers and most of the smaller ones new in `870daa0`. That commit had replaced the browser's way of bringing an element into view by one of its own, and most of this came from there. It is gone again.

| Defect | Now |
| --- | --- |
| A panel clipped by something calculated, `inset(calc(100% - 60px) 0 0)`, was lost though a part of it was in sight | A clip path with something calculated in it never counts as a clip of everything |
| A field that grows with its withheld value takes room from what is beside it, so the mark of a box beside it told of the value | One rule for a document: if it draws such a field, every box in it only says `may scroll` |
| Scrolling such a box told how far it went, and so how long the value is | The answer says `moved: "withheld"`, and a search in it does not say how many steps it took |
| A search in a box that was locked meanwhile put it back to its start | Each step asks again whether a person could scroll the box to that side |
| A search in one list found a button of the same name beside it, if that was in sight | What is not in the box is not found, in sight or not |
| A clip of all of a zoomed panel was not understood, so text that nobody sees was shown | The lengths in a clip path are compared with the panel's own size |
| In a mirrored list, in a slot of a closed shadow root, under a wide border and for an element that is placed by the page, `scroll` with `to` went the wrong way, refused, or moved a box for nothing | The browser brings the element into view, as it does before a click. That can move the page around the box too, which the fourteenth look had taken for a defect |
| A frame that is locked as a whole was offered for scrolling, and its handle refused at once | It has no mark |

On the way, two of my own: a list that draws its rows anew while it scrolls was reported as not having the element, because the one that was read had just been replaced. It is read again now. And form fields beside a withheld one had a second line with a mark. Their own line has a handle already, which scrolls them too.

**The price:** in a document with a withheld field no box says to which side it scrolls. In the page itself that means one with a password, a card number or a code, drawn. In a frame any text field is enough.

### Sixteenth look, six more, and fewer rules

The re-check of `3c3354a` confirmed the earlier fixes and found six blockers and two smaller defects. Five of the six are about scrolling with a handle, and each was an edge of a condition that an earlier round had added there. So the conditions were replaced.

| Defect | Now |
| --- | --- |
| A box told how far it was scrolled, and so something of a withheld value, if its handle was older than the field, or if the field itself was the target | With the page view no answer to scrolling a target measures anything, whatever is in it. The line of the box says which sides are left |
| A search ended with one of two messages, and which one told a short draft from a long one | One message: not there, to the end of the box or to the limit |
| A handle that had said `scrolls right` was refused or not, depending on a withheld choice that had come into its box | A handle goes by the last line that was written for it, which then says `may scroll` |
| In a component with a closed shadow root, a button of its toolbar counted as in its list | The box is asked which elements its slots hold |
| The browser, bringing an element into view, also scrolled a box to a side that its page had locked | What a person could not scroll is put back at once. If the element is then out of sight, the answer is `not_found` |
| A visible banner was lost whose clip path is measured from its margin | A path that is not one of the border box never counts as a clip of everything |
| Of several elements of one name, those outside the box were offered too | Only those in the box |
| An element in a frame below the window, or in a slot that its list had scrolled away, counted as in sight | The first is always brought into view, for the second the slot is asked |

That a scroll no longer says how far it went is a loss on pages without withheld fields too. It is the price of a rule without conditions.

**What stays:** how long a search takes can tell how much there is to scroll. And what a page draws depends on what is typed in it. Where a long value pushes a text out of a box that cuts it off, that text is no longer read, and that tells something as well. Schlub reads the page as it is drawn, so this is not prevented.

### Seventeenth look, two more and three smaller

The re-check of `ba2813b` confirmed seven of the nine fixes before it and found two blockers, both where a rule still had an exception.

| Defect | Now |
| --- | --- |
| A handle that had said `scrolls right` was still refused or not depending on a withheld choice, if it was used before the page was read again | A handle is refused only if a person can no longer scroll its box. How much is in the box is not looked at |
| An element in a frame was always brought into view, and the browser then also moved a locked window, dialog or carousel around the frame. Some were reported as in sight that were cut off by the page around the frame | Schlub scrolls each box itself, in the pages around a frame too, and only if a person can. So there is nothing to put back |
| In a closed component nested in the list, a locked pane was moved | The same. The element is then `not_found` |
| A button under the border of its list counted as in sight, and so did a placed row in a list with a layer of its own | The browser is asked what is in sight (`IntersectionObserver`), and the middle of the element has to be |
| A search without a target told how many panels and steps it took | With the page view no search does |

To tell which way a box moves what is in it, Schlub scrolls it once and looks. That also serves for lists that are turned upside down or on their side, as conversations often are. The reviewer's pages with such lists failed with the first version of this change, which took every box to be upright.

Two rules got shorter: a handle either scrolls or not, without a note of what its last line said, and an element that a search finds in sight is left where it is.

**What stays:** a box in a closed component nested in another one cannot be asked, so what is only reached by scrolling it is `not_found`. Something that lies on top of an element, such as a heading that stays in place, does not count against its being in sight. The next click moves it.

### Eighteenth look, one more and three smaller

The re-check of `e3ccf4a` confirmed all six fixes before it. It compared 137 pages with the build before, and all read the same.

| Defect | Now |
| --- | --- |
| A frame that its page keeps still with `scrolling="no"` had a handle for scrolling, and moved. The page in the frame does not know of it. All builds before had this | The line and the action ask the `<iframe>`, also when the frame is of another site. A handle from before is `stale_ref` |
| In a list that a locked pane cuts off, an element was brought to the middle of the list, below the cut, and then called `not_found` | It is brought to the middle of what is left of the list |
| A strip that stops only at some of its cards did not move by a page, and was taken for one that does not move | It is tried as far as it goes |
| A frame that is stretched only to one side was measured as if to both | Each side has its own measure |

**What stays:** a list in a frame that is itself cut off by a locked pane is still brought to its own middle, and `not_found` if that is under the cut. A scroll by a distance reaches it.

## Found on main, not changed here

Under something that lets clicks through (`pointer-events: none`), a click is refused as covered. The backdrop of an open popover is like that, so until the popover closes no click works outside it ([issue #46](https://github.com/Cheeks2184/Schlub/issues/46)). Nothing is sent.

No click works on a right-to-left page that is wider than its window: the press is tested at the wrong place, and refused ([issue #45](https://github.com/Cheeks2184/Schlub/issues/45)). Nothing is sent.

The semantic view writes a large number in a number field as the browser rounds it: 123456789 as `123456790`. The accessibility tree has no other number. The page view reads it from the field ([issue #44](https://github.com/Cheeks2184/Schlub/issues/44)).

A button is refused as covered by itself when the click would land on text from a stylesheet ([issue #40](https://github.com/Cheeks2184/Schlub/issues/40)). Nothing is sent.

The semantic view shows a code or card number in four places where the page view withholds it. Changing the older view changes a default answer, so all four wait for the maintainer.

- A field in a **closed** shadow root: the search for protected fields cannot look there.
- A protected field that stands **in the label of another control**: the browser makes the control's name from the label, the typed number included.
- A protected field in a paragraph **that names a choice** of a closed list: the list has the choice by that name.
- A **masked button** (`<input type="button">`) without another name: its caption is its name.

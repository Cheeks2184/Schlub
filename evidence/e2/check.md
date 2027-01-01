# Task: check a set of web pages and split it

You are the independent checker of a set of 44 web pages with answer sheets. Another person wrote them from `BRIEF.md`. They will be used to measure how completely different browser tools report what a page shows and what a person can do on it. You are not told which tools, and you should not try to find out.

Work only in this folder and the two output folders named at the end. Read `BRIEF.md` first. Do not read other projects, notes or files on this computer. Do not search the web for browser tools, test suites or benchmarks. Use Chrome at 1280 × 720 with a script of your own, and serve the pages from a static server on this computer.

## 1 · Write your own record of each page

Work from the page, **before** you open its answer sheet. Take the state two seconds after loading, without scrolling to load more. Write `check/pNN.json`:

```json
{
  "id": "p01",
  "blocks": [
    { "text": "Opening hours", "type": "text", "frame": false },
    { "text": "Mara Lind", "type": "value", "frame": false }
  ],
  "operable": [ { "selector": "#send", "what": "Send message", "action": "click" } ],
  "links": [ { "text": "Terms", "address": "terms.html" } ],
  "hidden": ["Text in the files that nobody can see in this state"],
  "names": ["Alternative text and labels that are not drawn, but describe something that is"],
  "private": ["Contents of password, card and one-time code fields"]
}
```

- **`blocks`:** everything a person can read, in reading order, if they scroll through the whole page and every scrollable area in it, embedded documents included. One block for each paragraph, heading, cell, list item, label, button or line of its own. Join text that formatting splits within a block. Write it as it is drawn.
- **Counts as visible:** ordinary text, text and numbers added by styles or lists, what ordinary fields contain and which option is chosen (`value`), hint text in empty fields (`placeholder`). If a dialog is open over the page, the page behind it still counts if any of it can be seen.
- **Does not count:** text that is not displayed, clipped to nothing, fully transparent, outside anything that can be scrolled to, or completely covered by something a person cannot move or close. Text inside pictures. Contents of password, card and one-time code fields.
- **`operable`:** every item a person would see as something they can operate. A field and its label are one item.
- Write the script from these rules, then look at each page yourself, with screenshots, and correct what the script got wrong.

## 2 · Compare with the answer sheets

- Every fact is in your blocks, and occurs once.
- Your operable items and the author's are the same list. Every selector matches exactly one element, visible and enabled.
- Every step works from a fresh page. `result` is absent before and visible in time. `gone` is visible before and disappears in time.
- `notShown` is in your `hidden`, not in `blocks`. `private` values are distinctive and not in `blocks`.
- No request leaves the static server. Two loads give the same blocks. Nothing in a page shows it is a test. No text is addressed to software. The numbers asked for in the brief are met.

Settle each difference by looking at the page. If your record is wrong, correct it. If the page or its sheet is wrong or unclear, **do not correct it yourself:** write it in `check/questions.md` with the page ID, and report "questions ready" with their number. The author answers in `check/answers.md`. Repeat until nothing is open. Keep a log for each page in `check/pNN.md`: what differed, who changed what and why.

Do not judge whether a page is typical, hard or easy. That is not part of the check.

## 3 · Split and close

When everything agrees, write `CHECKER.md`: your model name and version, the date, what you were given, which other instructions or notes were loaded for you without your asking, and the totals. Do not describe single pages. Then run

```sh
python3 pack.py --set . --open ../web-page-set-open --closed ../e2-closed-set
```

It divides the set by a fixed rule, encrypts the closed half, tests that the archive opens, and prints totals. If it reports a problem, stop and report it. Otherwise run it again with `--remove` added, which deletes the closed pages and the working files from this folder after one more test. Also delete your own screenshots and other temporary copies.

**Report only** what `pack.py` prints, the totals by kind, origin and size, how many questions there were, and how many pages changed. Do not say which pages are in which half beyond that, and do not describe any page. Do not open, print or send the file `KEY.txt`.

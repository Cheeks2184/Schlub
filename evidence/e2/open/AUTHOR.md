# Author

- **Model:** Claude Opus 5.6 (`claude-opus-5-6`), working in Claude Code inside T3 Code
- **Date:** 1 January 2027, according to the clock of the computer
- **Tools used:** Node 24, Python 3 with Pillow and NumPy, and Google Chrome in headless mode, started by my own scripts

## What I was given

`BRIEF.md`, and a short message from another thread that asked me to carry it out. The message added these conditions: work only in this folder, no subagents and no image generation, no mockups or design reviews, checks with Chrome from a server on 127.0.0.1, scripts and screenshots under `/tmp`, no repository and no publishing. It said nothing about which tools will be measured, and nobody told me since.

Later the same thread sent a second message: answer the checker's questions in `check/questions.md`, correct what is wrong, and open no other file in `check/` except my own answers. I saw the names of the checker's records in that folder, but opened none of them. Eight pages and twelve sheets were corrected. `check/answers.md` says what and why.

## What was loaded without my asking

- The general instructions of Claude Code and of T3 Code. They deal with how to use their own tools, pull requests, threads and the like.
- The owner's general working instructions for all projects (`~/.claude/CLAUDE.md`). They ask for finished product work, code comments, documentation, mockups, review panels and delegation to a smaller model. The message above switched off the last three. I followed the rest only where it did not conflict with the brief; in particular, comments in the pages are only those that such a site would have.
- Lists of available tools, plugins and skills, with short descriptions. Some are browser automation tools. I used none of them and did not read their documentation. I do not know whether any of them will be measured.
- The owner's e-mail address, and instructions for a memory folder. I neither read nor wrote any memory.
- Short automatic reminders during the work: to say now and then what I was doing, to keep commands fast without leaving out checks, and not to delete things I had not made.

The work was longer than one context window. Part of it was continued from a summary I had written myself.

## What else I looked at

The versions of Node, Python and Chrome, the installed fonts, and the files I made. I read no other project, note, thread or file, and did not search the web.

## Good to know when using the set

- **How the sheets were made.** I wrote the facts, hidden texts, private values, steps and the meaning of each item by hand. A script collected candidates for `operable` from the page in Chrome, gave each a unique selector and reported everything I had not named. I then decided what belongs in the list. A second script opened every page again from the finished sheets, checked facts, selectors and hidden texts, and did every step on a freshly opened page. Since the corrections it also checks that `result` cannot be read anywhere, fields included, just before the last action of a step. A third one clicked the listed items, but only the first two of a group with the same wording and effect, and it did not follow links to other pages.
- **Shared blind spots.** The same author wrote pages, sheets and checks. An item that I did not recognise as operable, and that my script did not find either, would be missing without a warning.
- **Items that are switched off** when the page opens are not in `operable`. Neither are items that only appear when the pointer is over something, skip links that only appear with the keyboard, and entries in closed menus.
- **Items that are in the list but change nothing at first.** The tab, filter or option that is already chosen is listed, because a person sees it as something to operate. The same goes for buttons that do nothing visible while a field is empty.
- **Several links to one place** (a picture and a title, for example) are separate items if a person sees them separately.
- **Language.** On pages that are not in English, `what` and `does` are written in the language of the page.
- **Pictures** are drawn by scripts of mine. Words inside pictures or drawn on a canvas are not used as facts. Alternative texts that are not visible are not used as facts either.
- **Facts** occur once in the visible text. A few also occur in labels that only screen readers announce.
- **Results** can appear in two places at once, for instance as a line and as a total.
- **Times.** `withinMs` is an upper limit with some reserve, at least 600 and never more than 2000. Measured times are usually shorter.
- **Sizes** were measured in Chrome at 1280 × 720 with the fonts of this computer (Noto, Ubuntu, DejaVu and Liberation). With other fonts, pages close to a limit can end up on the other side of it.
- **Character set.** Every page that needs it declares its own. The pages were checked from a server that sends the character set and from one that does not.
- **Loose ends on purpose.** Most links lead to pages that do not exist. Forms only imitate a server.
- **Invented places** return on several pages, as if many of the organisations came from the same region. Names of people and firms are invented; if one matches a real one, that is a coincidence. The checker found a few real brand names that I had missed; they have been replaced. I did not look names or telephone numbers up on the web, so others may remain. General technical names, such as those of programming languages and compression methods, are used where such a page would use them.
- The plan changed for the size of three pages. The rows in `PLAN.md` say so.

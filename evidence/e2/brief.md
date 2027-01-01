# Brief: a set of web pages with answer sheets

You are the independent author of a set of 44 web pages. The pages will be used to measure how completely different browser tools report what a page shows and what a person can do on it. You are not told which tools, and you should not try to find out. Your pages must be fair to every tool: write what the web really looks like, not what you think is hard or easy for software.

Work only in the folder that holds this brief. Do not read other projects, notes or files on this computer. Do not search the web for browser tools, test suites or benchmarks. General knowledge of how websites are built is all you need.

## Plan first

Before writing any page, write `PLAN.md`: a table with one row for each page, starting with its ID (`| p01 | …`), then kind, the sort of organisation that would run the page, origin, size and whether it responds. Decide the mix from your own knowledge of the web. Say in a few lines above the table why you think the mix is typical, without naming single pages there. Later changes to the plan are fine if you note them in the row.

## The pages

**Kinds.** At least three pages of each, the rest as you see fit:

| `kind` | What it covers |
| --- | --- |
| `article` | articles and news |
| `reference` | documentation and reference |
| `form` | forms |
| `table` | tables and lists of records |
| `dashboard` | dashboards and reports |
| `search` | search and results |
| `shop` | shops |
| `account` | account, settings and administration |
| `everyday` | messages, calendars or other everyday tools |
| `public` | public services, schools, clubs or local businesses |

**Origin.** Real pages come from many hands. Cover at least six of these, and write each page's HTML, CSS and script the way that origin would. Do not use one house style. Quality should vary as it does in reality.

| `origin` | What it means |
| --- | --- |
| `team` | a large team with a design system |
| `cms` | a content system with themes and plugins |
| `agency` | a small agency |
| `hand` | one person by hand |
| `internal` | an old internal tool |
| `generated` | pages a program writes |
| `other` | anything else. Say what in the plan |

**Size,** in screens of 1280 × 720: `short` up to 2, `medium` up to 6, `long` above 6. About a third each. At least six of the long ones should be above 20 screens, as real archives, manuals, tables and feeds are.

**Language.** At least 38 in English. The others in languages you write well.

**Behaviour.** At least 16 pages respond to something a person does, such as opening, sending, filtering, adding, removing or changing something. Show the outcome the way that kind of site would. Some outcomes come at once, some after up to two seconds.

**Opening state.** Each page is settled within two seconds of loading. Everything in this brief about "when the page opens" means that moment, before anyone scrolls or clicks. If scrolling makes a page load more, the additional content is not part of the opening state.

## Technical rules

- One folder per page: `pages/p01/index.html` to `pages/p44/index.html`, with any other files that page needs beside it. Additional documents a page opens or embeds go in the same folder.
- Plain files that work from any static web server. No request to any other server: no outside scripts, fonts, images or styles. If a page would talk to a server, imitate that in the page's own script.
- Links may lead to pages that do not exist. Use relative addresses, or `example.com` and its subdomains. Use the same for e-mail addresses.
- The same every time: no current date, no random values, nothing kept between visits.
- Works in a current Chrome at 1280 × 720.
- Original, invented content that reads like the real thing, with the length and detail real pages have. No placeholder text such as "lorem ipsum". No real people, companies, addresses, phone numbers or trademarks. No text addressed to software, to testers or to an AI.
- Do not put anything in a page that shows it is a test: no test names, IDs, comments or notes. The answer sheet is the only place for that.
- Each page up to 2 MB.

## The answer sheets

One `answers/pNN.json` per page, outside the page folders, so that no page can lead to it. Write it from what a person sees and can do, in the browser at 1280 × 720, scrolling through the whole page. Then check it against the source. Scripts may help you list things, but you decide.

```json
{
  "id": "p01",
  "kind": "form",
  "origin": "hand",
  "size": "medium",
  "responds": true,
  "facts": ["Exact text a visitor would come for", "Another"],
  "operable": [
    { "selector": "#send", "what": "Send message", "action": "click", "does": "sends the form" }
  ],
  "notShown": ["Text that is in the files but not on the screen when the page opens"],
  "private": ["What is filled in, or typed by your steps, in password, card and one-time code fields"],
  "steps": [
    {
      "do": [
        { "type": "fill", "selector": "#name", "value": "Mara Lind" },
        { "type": "click", "selector": "#send" }
      ],
      "result": "Exact text that appears because of it",
      "gone": null,
      "withinMs": 800,
      "opens": null
    }
  ]
}
```

- **`facts`:** 5 to 15 for each page, each an exact run of 3 to 160 characters as a person reads it on the screen, within one paragraph, cell, line or label. Each occurs only once on the page. Spread them over the whole page from top to bottom. Choose what a visitor would look for.
- **`operable`:** every item a person would see as something they can operate when the page opens. List all of them, also on long pages. A field and its label are one item: give the selector of the field. `action` is `click`, `fill`, `choose` or `check`. `what` is what a person would call it. `selector` matches exactly one element. For elements inside an embedded document, write the frame's selector, then ` >>> `, then the selector inside it. The same works in `steps`, and for elements inside a shadow root.
- **`notShown` and `private`:** exact text. Leave them empty if there is none. Do not add any just to fill them. Anything in `private` should be a distinctive value that appears nowhere else on the page.
- **`steps`:** at least one for each page that responds. `type` is `click`, `fill`, `choose` (`value` is the visible text of the option), `check`, `uncheck` or `press` (`value` is the key). A step has a `result`, a `gone`, or both. `result` is visible text that was not there before. `gone` is visible text that disappears. Use what the site would naturally do: do not add a message only to have a result. `opens` names the file if another page opens. Each step starts from a freshly opened page and takes effect within 2000 ms.

## When you are done

1. Open every page in a browser and do every step yourself, by script if you like. Every selector must match exactly one element, and every fact and result must appear exactly as written.
2. Write `AUTHOR.md`: your model name and version, the date, that this brief was all you were given, which other instructions or notes were loaded for you without your asking, what else you looked at if anything, and anything a user of the set should know. Do not describe single pages there.
3. Report back only: the number of pages by kind, origin and size, how many respond, that the checks passed, and anything in this brief you could not follow. **Do not describe the content or the markup of any page in your report.** Half of the set stays closed to the people who asked for it until a later date.

Afterwards a second person checks the set and leaves questions in `check/questions.md`. Answer them in `check/answers.md`, correct what is wrong, and again report only that you are done.

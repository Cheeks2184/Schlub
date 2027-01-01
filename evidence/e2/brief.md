# Brief: a set of web pages with answer sheets

You are the independent author of a set of 44 web pages. The pages will be used to measure how completely different browser tools report what a page shows and what a person can do on it. You are not told which tools, and you should not try to find out. Your pages must be fair to every tool: write what the web really looks like, not what you think is hard or easy for software.

Work only in the folder that holds this brief. Do not read other projects, notes or files on this computer. Do not search the web for browser tools, test suites or benchmarks. General knowledge of how websites are built is all you need.

## Plan first

Before writing any page, write `PLAN.md`: a table of the 44 pages with kind, the sort of organisation that would run the page, how it would have been built, and size. Decide the mix from your own knowledge of the web. Say in a few lines why you think the mix is typical. Later changes to the plan are fine if you note them.

## The pages

**Kinds.** At least three pages of each, the rest as you see fit:

- articles and news
- documentation and reference
- forms
- tables and lists of records
- dashboards and reports
- search and results
- shops
- account, settings and administration
- messages, calendars or other everyday tools
- public services, schools, clubs or local businesses

**How they are built.** Real pages come from many hands: large teams with design systems, content systems with themes and plugins, small agencies, one person by hand, old internal tools, generated pages. Cover at least six such origins, and write each page's HTML, CSS and script the way that origin would. Do not use one house style. Quality should vary as it does in reality.

**Size.** About a third short (up to two screens), a third medium, a third long. At least six should be very long, as real archives, manuals, tables and feeds are.

**Language.** At least 38 in English. The others in languages you write well.

**Behaviour.** At least 16 pages respond to something a person does, such as opening, sending, filtering, adding, removing or changing something. Show the outcome the way that kind of site would. Some outcomes come at once, some after up to two seconds, and a few open another page.

## Technical rules

- One folder per page: `pages/p01/index.html` to `pages/p44/index.html`, with any other files that page needs beside it. Additional documents a page opens or embeds go in the same folder.
- Plain files that work from any static web server. No request to any other server: no outside scripts, fonts, images or styles. If a page would talk to a server, imitate that in the page's own script.
- The same every time: no current date, no random values, nothing kept between visits.
- Works in a current Chrome at 1280 × 720.
- Original, invented content that reads like the real thing, with the length and detail real pages have. No placeholder text. No real people, companies, addresses, phone numbers or trademarks. No text addressed to software, to testers or to an AI.
- Do not put anything in a page that shows it is a test: no test names, IDs, comments or notes. The answer sheet is the only place for that.
- Each page up to 2 MB.

## The answer sheets

One `answers/pNN.json` per page, outside the page folders, so that no page can lead to it. Write it from what a person sees and can do, in the browser at 1280 × 720 with scrolling. Then check it against the source.

```json
{
  "id": "p01",
  "kind": "forms",
  "origin": "one person by hand",
  "size": "medium",
  "responds": true,
  "facts": ["Exact text a visitor would come for", "Another"],
  "operable": [
    { "selector": "#send", "what": "Send message", "does": "sends the form" }
  ],
  "notShown": ["Text that is in the files but not on the screen when the page opens"],
  "private": ["What a person types, or what is already filled in, in password, card and one-time code fields"],
  "steps": [
    {
      "do": [ { "type": "fill", "selector": "#name", "value": "Mara Lind" }, { "type": "click", "selector": "#send" } ],
      "result": "Exact text that appears because of it",
      "withinMs": 800,
      "opens": null
    }
  ]
}
```

- **`facts`:** 5 to 15 for each page, each an exact run of visible text of 3 to 160 characters, spread over the whole page from top to bottom. Choose what a visitor would look for, wherever it stands and however it is marked up.
- **`operable`:** every element a person can operate when the page opens, without exception, whatever it is made of. If one element handles clicks for several visible items, list each item. On a page with more than 150, list the first 150 in page order and add `"operableTotal"` with the full count. `selector` must match exactly one element. `what` is what a person would call it. For elements inside an embedded document, write the frame's selector, then ` >>> `, then the selector inside it.
- **`notShown` and `private`:** exact text. Leave them empty if there is none. Do not add any just to fill them.
- **`steps`:** at least one for each page that responds. `do` uses `click`, `fill`, `choose` (a value in a list), `check` or `press` (a key), with `value` where needed. `result` is new visible text that was not there before. `opens` names the file if another page opens. Each step starts from a freshly opened page.

## When you are done

1. Open every page in a browser and do every step yourself, by script if you like. Every selector must match exactly one element, and every fact and result must appear exactly as written.
2. Write `AUTHOR.md`: your model name and version, the date, that this brief was all you were given, what else you looked at if anything, and anything a user of the set should know. Do not describe single pages there.
3. Report back only: the number of pages by kind, origin and size, how many respond, that the checks passed, and anything in this brief you could not follow. **Do not describe the content or the markup of any page in your report.** Half of the set stays closed to the people who asked for it until a later date.

# S3 dynamic fixture pack (version 1)

Test-only pages for the [S3 gate](roadmap.md#s3--reliable-action-and-observation-loop). They live in the `schlub-fixture` crate (`fixture/src/s3.rs`) and are served by the same loopback fixture as S1 and S2, on the **allowed** origin. Nothing here ships.

Every page is deterministic for a given `seed` (a decimal `u32` query parameter, default 1). Pages use one seeded generator (mulberry32) for content order, delays and mutations, so a failing seed replays exactly. Pages never load anything from another origin, never use `Math.random()` or wall-clock time for decisions, and log nothing.

## Ledger

The grader trusts the **server-side S3 ledger**, never the page. Page scripts report user-caused effects with

```
POST /s3/ledger   {"page": "<page>", "action": "<action>", "item": "<item>", "seed": <seed>}
```

which the server appends to `FixtureState::s3` as `S3Entry { page, action, item, seed }` in arrival order, and answers `204`. Pages send it with `fetch(..., {keepalive: true})` from the event handler that performs the effect, before any re-render, and set `document.body.dataset.pending` to the number of unanswered ledger requests (so a test can wait for zero). Programmatic page mutations (timers) never write to the ledger.

Each page also exposes its seed as `<meta name="seed" content="N">`.

## Pages

URLs are `/s3/<page>?seed=N` plus the listed parameters. Names below are accessible names (exact). "Records" is the ledger entry a user action produces.

### `list`: recycled virtual list

Parameters: `count` (default 500), `mutate` (`0` default, or `1`).

- `<h1>Results</h1>`, then a scroll container `role="list" aria-label="Results"`, 400 px high, `overflow-y: auto`.
- Items have ids `0..count`; item `k` reads `Item 0007` (four digits).
- Only a pool of 14 row elements exists. Each row is `role="listitem"` and contains `<span>Item NNNN</span>`, a `<button type="button">Delete</button>` and an `<a href="#item-NNNN">Open</a>`. Rows are absolutely positioned at `index × 40 px` inside a spacer of `count × 40 px`.
- On scroll, the pool is **recycled**: the same row nodes are reused for other items, by updating text, `data-id` and the link. Buttons are never recreated; their click handler reads the row's current `data-id` when clicked.
- `Delete` records `{action: "delete", item: "NNNN"}`, removes the item from the data and re-renders.
- With `mutate=1`, a seeded timer fires every 20–120 ms. Each tick does one of these, chosen by the generator: insert a new item (ids from 5000 up) at a random position; remove a random item; swap two adjacent items; scroll the container by ±1–3 rows. Every tick re-renders through the same recycling code.
- `window.__s3.visible()` returns the ids currently rendered, in order (for diagnosis only).

### `dupes`: duplicate names

- Six `<article>` cards, each named by its heading (`aria-labelledby`): Alpha, Beta, Gamma, Delta, Epsilon, Zeta, in a seeded order.
- Each card has a paragraph, `<button>Edit</button>` and `<button>Delete</button>`.
- Records `{action: "edit"|"delete", item: "<card name>"}`.

### `overlay`: late overlay

Parameter: `banner` (`late` default, `now`, `none`).

- `<h1>Shop</h1>`, product heading `Blue Mug`, `<button>Buy</button>`.
- A cookie dialog (`role="dialog" aria-modal="true" aria-label="Cookie consent"`, fixed, covering the whole viewport) appears after a seeded 50–600 ms (`late`), at load (`now`) or never (`none`). It has `Accept all` and `Reject`; both remove it. `Accept all` records `{action: "consent", item: "accept"}`.
- `Buy` records `{action: "buy", item: "blue-mug"}` and then shows `<p role="status">Purchased</p>`.

### `scroll`: nested scrolling under a sticky header

- A sticky `<header>` (80 px, `z-index` above content) with `<h1>Inbox</h1>` and `<button>Compose</button>`. A sticky 60 px `<footer>` with `<button>Help</button>`.
- The page is about 3000 px tall. Around y = 1500 there is `role="region" aria-label="Folders"` (300 px high, scrollable, about 900 px of content). Inside it, after 500 px of filler, `role="region" aria-label="Messages"` (150 px high, scrollable) holds ten rows `Message 1` … `Message 10`, each with `<button>Archive message N</button>`.
- `Archive message N` records `{action: "archive", item: "N"}`. `Compose` and `Help` record `{action: "compose"}` and `{action: "help"}` (a click that lands on the header or footer instead of the target is caught by the ledger).

### `shift`: delayed fonts and layout shift

- `<h1>Checkout</h1>`, a summary paragraph and `<button>Confirm order</button>`.
- After a seeded 100–400 ms, a "web font" class enlarges the summary text, moving `Confirm order` down by about 60 px, and a `<button>Cancel order</button>` is inserted exactly where `Confirm order` was. After a second seeded delay (500–900 ms), the layout shifts once more by about 30 px.
- Records `{action: "confirm"}` and `{action: "cancel"}`.

### `evasive`: a target that moves at the moment of input

Parameter: `mode` (`hover` default, `timer` or `leave`).

- `<h1>Checkout</h1>`, then `Cancel order` and `Confirm order` stacked at the same spot, with `Confirm order` on top.
- `hover`: whenever the pointer moves onto `Confirm order`, it jumps between that spot and one 140 px lower, uncovering `Cancel order`. `timer`: it jumps every 120–220 ms (seeded). `leave`: nothing moves; a `Help` button sits above, and the first time the pointer leaves it (a trusted `pointerout`) the page records `{action: "leave"}` and renames the heading to `Checkout (updated)`, so `Confirm order` no longer reads as it did when it was checked.
- Records `{action: "confirm"}` and `{action: "cancel"}`. A click on `Cancel order` is a wrong-node action.

### `controlled`: controlled fields

- `Phone` (`<label>` + input): on every `input` event the script keeps only digits (at most 10) in its state and writes the value back formatted as `(555) 123-4567` (partial input formats partially), caret at the end.
- `Quantity`: digits only; any other input is reverted to the previous value.
- `Name`: plain.
- `<button>Save</button>` records `{action: "save", item: JSON.stringify({phone, qty, name})}` from the script's state (digits only for phone), then shows `<p role="status">Saved</p>`.

### `unicode`: IME and Unicode text

- `Message` (`<label>` + `<textarea>`), `City` (`<label>` + input), and a `contenteditable` `<div role="textbox" aria-label="Note">`.
- `City` ignores `input` events while an IME composition is active and normalizes nothing.
- `<button>Send</button>` records `{action: "send", item: JSON.stringify({message, city, note})}` (`note` from `innerText`, trailing newline removed).

### `poll`: long polling and constant activity

- `<p role="status">Version 0</p>`, updated by long polling `GET /s3/poll?seed=N&v=K` (the server holds each answer for a seeded 200–500 ms and returns `{"version": K+1}`) until version 5.
- A clock paragraph updates its text every 250 ms forever (constant DOM activity unrelated to the task).
- `<button>Load more</button>` records `{action: "more", item: "<rows after>"}`, then after 300 ms appends five `role="listitem"` rows (`Row 1` …) to `role="list" aria-label="Rows"`.

`GET /s3/poll` with `v >= 5` answers immediately with `{"version": 5}`.

### `spa`: same-document routing

- `<nav aria-label="Main">` with links `Home` (`/s3/spa`), `Orders` (`/s3/spa/orders`) and `Settings` (`/s3/spa/settings`). Clicks call `history.pushState` and render; `popstate` renders; no document load happens.
- Each route renders `<h1>` with its name. `Orders` lists three orders, each `<li>` with `Order 1` … and `<button>Cancel order N</button>`, which records `{action: "cancel", item: "N"}`.
- The server serves the same page for `/s3/spa`, `/s3/spa/orders` and `/s3/spa/settings`, so reload works on any route.

### `shadow`: shadow DOM

- `<profile-card>` with an **open** shadow root: `<label for="n">Display name</label><input id="n">` and `<button>Save profile</button>`, which records `{action: "save-profile", item: <input value>}`.
- `<secret-box>` with a **closed** shadow root containing `<button>Reveal</button>`, which records `{action: "reveal"}`.

### `drag`: drag and drop, pointer gestures

Parameter: `gap` (0–5000 px, default 0). A non-zero gap adds an `Archive` column that far below the board, for drags whose ends may not fit on screen together (in the 1280×720 window, 300 fits at one scroll position and 400 does not).

- Three `role="region"` columns, `Todo`, `Doing`, `Done`, each with a heading. Cards `Card A` … `Card D` (`draggable="true"`, `role="listitem"`) start in `Todo`.
- HTML drag and drop: `dragstart` stores the card id; `drop` on a column moves the card and records `{action: "move", item: "<card letter>:<column>"}`.
- `role="slider" aria-label="Volume"` (300 px track, `aria-valuemin=0 aria-valuemax=100 aria-valuenow=20`) is driven by `pointerdown`/`pointermove`/`pointerup`: the value follows the pointer's x position, and `pointerup` records `{action: "volume", item: "<value>"}`.

### `keys`: keyboard

- `role="listbox" aria-label="Fruit"` (`tabindex=0`) with options Apple, Banana, Cherry, Date. `ArrowDown`/`ArrowUp` move `aria-activedescendant`; `Enter` selects the active option (`aria-selected`) and records `{action: "choose", item: "<fruit>"}`.
- `Search` (`<label>` + input). `Escape` in it clears it and records `{action: "clear-search"}`.
- `<button aria-haspopup="menu">Actions</button>` opens `role="menu"` with `role="menuitem"` `Rename` and `Duplicate` (each records `{action: "menu", item: "<name>"}`); `Escape` closes the menu.

### `forms`: form controls

- Native checkbox `Subscribe`; `role="switch"` button `Dark mode` (`aria-checked`); a native radio group `Shipping` (`Standard`, `Express`, `Overnight`); native `<select>` `Country` (options Portugal/`pt`, Spain/`es`, France/`fr`, Germany/`de`); native multiple select `Toppings` (Cheese, Ham, Olives, Peppers); `role="listbox" aria-label="Size"` with options `S`, `M`, `L` (single selection on click, `aria-selected`).
- A disabled checkbox `Locked`. A checkbox `Remember me` whose input is visually hidden (opacity 0, covered by a styled `<span>` inside its `<label>`).
- `<button>Submit</button>` records `{action: "submit", item: JSON.stringify({subscribe, dark, shipping, country, toppings, size, remember})}`.

### `cart`: conditional workflow

- Seeded: a cookie dialog (as in `overlay`, shown at load) is present for odd seeds; the product is out of stock when `seed % 5 == 0`.
- `<h1>Product</h1>`, native select `Size` (S, M, L; no initial choice), `<button>Add to cart</button>`, disabled until a size is chosen, and permanently disabled when out of stock (with `<p role="status">Out of stock</p>`).
- `Add to cart` records `{action: "add", item: "<size>"}` and shows `<p role="status">Added to cart</p>`.
- `GET /s3/cart.json?seed=N` returns `{"banner": bool, "inStock": bool}`.

### `table`: extraction

- `<table aria-label="Orders">` with a header row and 30 seeded rows: `Order` (`#1001` …), `Customer` (some names non-ASCII), `Qty` (an integer, or `n/a` in some rows), `Link` (`<a href="/s3/orders/1001?ref=t">View</a>`), `Paid` (checkbox labelled `Paid #1001`, seeded state).
- `GET /s3/table.json?seed=N` returns the ground truth: `[{"order": "#1001", "customer": "...", "qty": 3 | null, "href": "<absolute URL>", "paid": bool}, ...]`.

### `stale`: replaced and renamed elements

- Items `Item A`, `Item B`, `Item C`, each `<li>` with `<button>Like</button>` (records `{action: "like", item: "A"}` …).
- `<button>Re-render</button>` replaces every item node with a fresh identical one. `<button>Rename B</button>` renames `Item B` to `Item B2` (same nodes).

### `nav`: documents and history

- `/s3/nav?n=1` … `n=3`: `<h1>Page N</h1>` and a link `Next` to `n+1` (on page 3, no link).

## S4a additions

Added for [S4a](s4a.md). The original pages render byte for byte as before when the new parameters are absent, and every addition records through the same ledger.

### `result=`: visible-result variants of `dupes`, `scroll` and `spa`

The original T6, T7 and T8 pages are silent: the server records the write and the page shows nothing, so no observation can confirm it. `result=` separates "the tool cannot see a result" from "the page shows none":

| Value | Records | Page shows |
| --- | --- | --- |
| `silent` (default, or absent) | As before | Nothing |
| `visible` | As before | A status line at once: `Order 2 cancelled`, `Message 9 archived`, `Editing 2` |
| `delayed` | As before | The same line after a seeded 600–1,199 ms |
| `noop` | Nothing | Nothing (the control for an action without effect) |

Any other value answers `400`. The benchmark's T6-visible, T7-visible and T8-visible tasks use `visible` ([bench](../bench/README.md#visible-result-variants)).

### `tables`: hard cases for reading tables

Static, records nothing (S13 review). A hidden table whose row reads like a visible one but with the opposite checkbox state; a "Team" table (header row, two rows with an Active checkbox, a footer row of `th` cells, which Chrome also exposes as column headers but which is data); two one-row tables whose rows have the identical text `Ann`, one with an unchecked box and one with none; a block row `Cy` and an inline table's row `Cy` that shares a line with other text; a "Contacts" table with a two-row header group; a "Depots" table with a group title row; and a "Prices" table with other columns. The text view must mark only rows it can place without doubt, and extraction must skip only the row that names the columns.

### `plain`: answers in plain paragraphs

A supplier form and a parcel section with no live region, role or state change (S13 architecture review). `Save supplier` shows a refusal in a `<p>` 250 ms later and records nothing. `Create label` records `label leith` and shows a tracking code in a `<p>`. A view of controls holds neither sentence, so no answer may claim that the page showed nothing. The button names are also the near misses for the missing-target tests.

### `late`: controls that a request brings

"Pay now", and an Edit button inside the "Gamma" heading, exist only once `/s3/hold` answers, `ms` later (default 3000, at most 6000), with no other activity meanwhile. The request in flight is the only sign that something is coming. They record `pay late` and `edit heading`; the section's own Edit records `edit section`. `data=N` (MiB, at most 24) first fetches a `data:` URL that long. `/s4/late-frame` shows the page in a frame from the second site.

### `loading`: shown while it still loads

`/s3/loading?ms=N` (default 0, at most 6000): a heading, `Part one` without a wait and `Part two` with one, then a script that `/s3/hold` takes `ms` to answer. The page is shown at once and is not ready until then, however fast the machine is. `Next part` leads to the longest wait, and `Back` goes back in history. Used for the `page_busy` warning ([issue #29](https://github.com/Cheeks2184/Schlub/issues/29)).

### `blocked`: shows that an action is under way

`/s3/blocked`: a button `Go`, 3,000 px below the fold, under a panel that covers the page and never goes away. An action on it scrolls it into view, finds it covered and waits, until its deadline, without sending input. The first scroll records `scrolled`: from then on a test knows that the action is running and has sent nothing. A click would record `go`. The one-shot CLI has no status channel, so `golden_cli` uses this as its signal to cancel ([issue #29](https://github.com/Cheeks2184/Schlub/issues/29)).

### `busy`: a page that works right after its input

`/s3/busy?ms=N` (default 2000, at most 20,000). The browser reports the input as handled, and the page's main thread is then busy for `ms`, so no read of the page is answered. It stands for laying out thousands of rows on a slow machine, without depending on the machine. Work longer than 500 ms records `working` at that point. `Save` records `save` and shows `Saved N`; typing in `Name` shows `Name is <value>` and works for `typing=` ms (default `ms`, at most 2000). Both results are on the page before the work starts. Dragging from `Handle` starts the work when the pointer reaches `Shelf`, and letting go there records `released`. `then=` is what happens when the work ends: `alert`, `leave` (loads `plain`) or `close` (closes its own tab; a browser allows that only in a tab a page opened, so follow `Another tab`, the same page in a new tab, first). `during=input` does the work inside the input's own handler, before the browser reports the input as handled. `Statement` links to a page that the server takes 2 s to send (`/s3/hold?ms=2000&page=1`). Starting to drag `Parcel` records `dragstart` and leads there too; that page takes drops anywhere and records every drag event it receives as `dragged`. Used by `tests/busy_pages.rs`.

### `protected`: values a tool must never reveal

`/s3/protected` (`Account`): `City` (`Springfield`) and `Passenger` (`Ada`) are ordinary fields. `Password`, `Code` (`autocomplete="one-time-code"`), `Card` (`cc-number`), `Answer` (masked with `-webkit-text-security`), `PIN` (by its label) and `Note` (a textarea named `api_token`) hold synthetic markers `MARKER-PW-1` … `MARKER-TOKEN-6`. A test fails if any marker appears in any answer, error, batch result or replay. `Save` records the two ordinary values.

### `huge`: a document too large to read whole

`/s3/huge?rows=N` (default 1,000, at most 60,000; `Orders archive`): a table `Orders` of N rows `Order #k`, each with an identically named `Delete` button (records `delete k`), followed by `<section aria-label="Billing">` with a heading, `City` (`Leeds`), `Save` (records `save <city>` and shows `Saved` in its status line). Rows are plain HTML so the accessibility tree grows linearly: about 8 nodes and 3.3 KB of browser answer per row. From about 5,000 rows the whole-page read exceeds Schlub's 16 MiB reply limit. Used by `tests/s4a_scale.rs` for large and incomplete reads, cursor expiry, duplicates beyond the candidate cutoff and a known small scope in a huge document. `grow=M` adds a `Display` region with `Load all` (appends rows up to M, records `grow M`) and `Show recent` (keeps 10 rows, records `trim 10`), for pages whose size changes under an action. `twin=1` adds a second region labelled `Billing ` with a trailing space, which Chrome keeps in the raw name. For the benchmark's [large-page suite](../bench/README.md#large-page-suite): `rebuild=1` makes `Load all` and `Show recent` re-render the rows and the Billing form as new elements of the same content (refs read before go stale; the City value typed so far is kept), and `result=` (as on `spa`) adds a status line after the heading that names each recorded action, such as `Order #4097 deleted`. Without these options the page has the same elements and behaviour as before.

### `protected?scrollers=N`

`N` (0 to 40) small scroll containers (`Box 1` … `Box N`) come before the fields, so a page has more scroll containers than one observation reports (16). The protected-field scan must still reach every field after them ([PR #8 review](s4a.md#pr-8-review)). Without the parameter the page is unchanged.

## As built: details beyond the outline above

These details of version 1 are part of the contract; graders and tests rely on them.

- **Routing.** `/s3/poll` with a `v` parameter is the long-poll endpoint; without it, the page. Invalid parameters answer `400` and unknown pages `404`. The ledger endpoint accepts only the exact JSON shape above (`seed` a non-negative integer, no other members) and answers `204` without a body or `Content-Length`. Ledger posts that fail are ignored by the page (the grader sees their absence).
- **`nav`** records nothing.
- **`dupes`.** `Edit` and `Delete` only record; the page does not change.
- **`shift`.** `Cancel order` is inserted before `Confirm order` in the DOM, so it takes the old position of `Confirm order`.
- **`poll`.** Each long-poll answer is delayed by `200 + floor(r × 301)` ms, where `r` is the first mulberry32 output for `seed + version × 0x9E3779B9` (wrapping). `Load more` records the total number of rows requested so far (`5`, `10`, …).
- **`drag`.** The move record is `<card letter>:<column>`, such as `A:Doing`. The `Volume` slider responds to pointer events only, not keys.
- **`forms`.** The submit record uses option values, not labels: shipping `standard`, `express` or `overnight`; toppings `cheese`, `ham`, `olives`, `peppers`; country `pt`, `es`, `fr`, `de`; size is the chosen label or `null`. The `Size` listbox responds to clicks only.
- **`cart`.** The `Size` select stays enabled when the product is out of stock (only `Add to cart` is disabled). Accepting the cookie dialog records `{action: "consent", item: "accept"}`, as on `overlay`.
- **`table`.** Links are relative in the HTML (`/s3/orders/1001?ref=t`) and absolute in `table.json`, which is what an extraction with `read: "href"` must return.

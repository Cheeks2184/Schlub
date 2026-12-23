# D14: Pages see a foreground tab in a focused window

**Status:** decided and approved by the maintainer 2026-12-23, with the S3 follow-up. Owner stage: S3 follow-up; extended by S4 (tabs, popups and windows).

## Context

During review of PR #5, a regression test for native `select` showed that a page's focus handler ran only at the next click, not when Schlub focused the list. Schlub launches Chrome with `--headless` and never told it that its tab was in front, so the page behaved like a tab in a window that had never been focused. A person's browser does not behave like that. Pages that do work on `focus` or `blur` (formatting fields, re-ordering options, validating, showing help) behaved differently under Schlub, and their handlers ran late or not at all.

The aim is to reproduce a person's foreground browser as faithfully as possible, with a design that extends to background tabs and windows when S4 adds them.

## Measurements

The probe in [`experiments/focus-probe/`](../../experiments/focus-probe/) serves one page on two loopback sites. The second navigation is cross-site, so it swaps the renderer process. The page logs every window and element focus event from its first script on. The probe then focuses an element with `element.focus()`, focuses another through the protocol (`DOM.focus`, which Schlub's `fill`, `focus` and `select` use), clicks a button and presses Tab. The reference is a normal visible Chrome window (headed, on a private Xvfb display) brought to the front. Results on Google Chrome 159.0.8154.112, Ubuntu 24.04.5, across four probe runs, two of them recorded in [`results.txt`](../../experiments/focus-probe/results.txt).

| Mode | `document.hasFocus()` at first script | `autofocus` fires at load | `focus()` / `DOM.focus` fire events before any input | Extra `window` `focus` event | After a cross-site navigation |
| --- | --- | --- | --- | --- | --- |
| Headless, as Schlub ran at S3 | false | no | no. The active element moves silently; at the first input only the last one fires, the others never do | yes, at the first input | normal, once input has happened |
| Headless, focus emulation | true | yes | yes | none | same, kept |
| Headless, `Page.bringToFront` | varies: true in 2 of 4 runs; in the others false, then true about 9 ms later | yes | yes | in 2 of 4 runs, about 9 ms after the first script | normal |
| **Headless, both (chosen)** | **true** | **yes** | **yes** | **none** | **same, kept** |
| Headed reference, window not yet active | false | varies: in 1 of 4 runs the window gained focus about 110 ms after the first script; in 3 it stayed unfocused until the first click | only once the window has focus | yes, when the window gains focus | as before the navigation |
| **Headed reference, brought to front** | **true** | **yes** | **yes** | **none** | **normal** |

The chosen mode matches the headed reference brought to the front, event for event, and was identical in every run. Focus emulation alone also behaved identically. `:focus-visible` after Tab and `document.visibilityState` (`visible`) were the same in every mode.

## Decision

`Session::attach` presents the tab as a person's foreground tab before anything loads (`foreground` in `src/browser/session.rs`):

1. `Page.bringToFront` makes it the browser's active tab, the state a person's visible tab is in.
2. `Emulation.setFocusEmulationEnabled` keeps the page focused regardless of operating-system window focus, which a headless browser cannot hold. It is per target and persists across navigations, including cross-site ones that swap the renderer process.

Both are required. A browser that lacks either fails attach with `engine_incompatible`, and a new capability check, `foreground_focus`, confirms that the blank start page reports `document.hasFocus()` as true. Schlub never falls back silently to the unfocused behaviour.

## Background tabs and windows (S4)

The approved implementation covers one tab. For S4b the goal is one focused foreground tab across windows. Background targets have emulation off and should report `document.hasFocus()` false with the appropriate element and window blur events. Headless Chrome can keep background tabs `visible`. Measure visibility separately before promising `hidden`.

**S4b planning clarification.** The original proposal was to bring the new tab to the front, enable its emulation, then disable the old target’s emulation. The single-tab probe cannot establish that this order prevents two focused tabs during a switch. The commands are separate and the old target may retain focus. Before selecting an order, add a two-tab regression that records both targets’ focus and blur events and compares them with a headed reference. Include a switch back, popup, navigation and closure during the transition. Serialize the switch, block agent input until exclusive foreground ownership is confirmed and stop on uncertainty. See the [target lifecycle gate](../roadmap.md#s4b--target-lifecycle).

**S4b implementation (2026-12-23, awaiting review).** The two-tab regression came first ([experiments/tabs-probe](../../experiments/tabs-probe/results.txt), headed Chrome 159 with and without a window manager, and headless). The chosen order is the old tab first, then the new tab. The old tab has emulation turned off, and its window is minimized when the new tab is in another window. The new tab then has its window restored and is brought to the front. Its page must report the visibility change, and only then is emulation turned on. Both tabs are then confirmed with `document.hasFocus()`. The old tab's blur always comes before the new tab's focus. The full headed order held in 47 of 50 sequential switches and 194 of 200 with four browsers at once. Where a visibility event falls among the focus events cannot be ordered by any command, because one bring-to-front causes both tabs' focus and visibility changes ([transition order](../s4b.md#transition-order)). Background tabs in the same window are `hidden`. Headless Chrome keeps each window's own focus, so a background window is minimized and its pages see `hidden`, like a minimized window on a desktop. A tab a page opens is attached paused and placed before its first script, so it starts with the focus a person's browser gives it. Switches are serialized, and input is refused (`foreground_required`) until the result is confirmed. A switch that cannot be confirmed leaves the foreground uncertain until the agent focuses a tab. A popup's `opener.focus()` and a background tab's timer `window.focus()` were measured to change nothing. Details are in the [S4b record](../s4b.md#transition-table).

## Alternatives considered

- **Focus emulation only.** The page behaves correctly, but the browser's own idea of the active tab is not set, which S4 needs for popups and tab switching. Its cost is one extra command at attach.
- **`Page.bringToFront` only.** Racy: in half the runs the first document started unfocused and got a spurious `window` `focus` event a few milliseconds later, so a page that checks focus in its first script might see an unfocused tab.
- **A headed browser on a virtual display.** This is closer to a desktop, but needs a display server. The result depends on the window manager: without one, the reference window also started unfocused. In 3 of 4 runs it held focus events back exactly as headless did. It does not change focus semantics beyond what the chosen mode gives, and D5 keeps full headless as the default.
- **A synthetic first click to wake focus.** Rejected: it delivers input the agent never asked for to the page.

## Consequences

- Page focus handlers run when Schlub focuses an element, as in a person's browser: before a `select` applies its choice, before `fill` inserts text, and on `blur` when focus moves on. Pages that format on `blur` now format between Schlub's fills, as they would for a person.
- Pages that use `document.hasFocus()` or `window` `blur` to detect an absent user see an active one.
- Pages can now pass the focus requirement of clipboard writes. Permission prompts stay denied (`--deny-permission-prompts`). Schlub starts the headless browser with a cleared environment (no `DISPLAY`, Wayland or D-Bus address, `src/engine/launch.rs`), so it cannot reach the operator's desktop clipboard.
- **Cost.** About 7 ms at launch for the two commands, measured with the same build with and without them, alternated (first call p50 211 → 218.5 ms, p95 297 → 299 ms, 80 runs each). Task wall time, CPU and memory showed no difference ([focus evidence](../../evidence/s3/focus/README.md)).

## Evidence

- Probe and results: [`experiments/focus-probe/`](../../experiments/focus-probe/).
- Regression test `pages_see_a_focused_foreground_tab` (`tests/s3_loop.rs`, fixture page `focus`): the page's exact focus event sequence across `focus`, `fill`, `click` and a new document. It fails without the change. The page then starts unfocused, loses the `autofocus` and `focus` events and gets a late `window focus`.
- Capability check `foreground_focus` (`src/compat/probe.rs`), run by `schlub doctor`.
- Gates on the change: [`evidence/s3/focus/`](../../evidence/s3/focus/README.md).

## Revisit when

- S4 adds tabs, popups or windows.
- A Chrome release changes focus emulation or headless window focus (the capability check fails).
- A headed mode is added (D7).

# Actionability matrix (S3, updated for S4a)

What Schlub checks before each `act` kind sends input, how it sends it, and what the answer can prove. The implementation is `src/browser/act.rs`; the reasoning is in [D11](decisions/D11-observation-loop.md). The browser tests that exercise each row are in `tests/s3_loop.rs`, and the gate repeats them against the [fixture pack](fixtures-s3.md).

## The loop

Every action that needs a target repeats these checks until they pass or the deadline is reached. Each pass starts again from a fresh read of the page, so a check never relies on an earlier answer.

1. **Resolve** the target strictly in a fresh page index. A semantic target that does not exist yet is waited for. A ref whose element was replaced, or whose surroundings changed, fails at once with `stale_ref`. Several matches fail at once with `ambiguous` and up to five candidates.
2. **State**: attached, not disabled and not inside `inert` (hover skips this), and editable where text goes in.
3. **Scroll** the element into view, then compare its box across an animation frame. A box that moves is waited for.
4. **Hit test** the centre of the box's visible part: the topmost element there must be the target, inside it, or a label for it. When something else is on top, the target is centred once (sticky headers and footers) and checked again. A dialog that covers the target continuously for one second is reported at once as `occluded`, with the dialog's ref, instead of being waited out.
5. **Bracket**: a page activity counter, kept in Schlub's isolated world, is read before and after these checks. If the page changed in between, the target is resolved again and must still have the same fingerprint and box.
6. **Guard**: immediately before input, listeners are armed in the isolated world (see below). A target whose text or surroundings no longer match what step 2 read sends nothing and goes back to step 1.

The answer to an action that ran out of time names the last reason it was waiting for: `not_found`, `not_actionable` (disabled, read-only, invisible, moving or changing) or `occluded`.

## By action

"Guard" means the [dispatch guard](#the-dispatch-guard) is armed for the listed events. "Proof" is what the action checks after input. `effect: verified` needs either this proof or a caller's `expect` that went from false to true.

| `kind` | Checks before input | Input | Guard | Proof without `expect` |
| --- | --- | --- | --- | --- |
| `click`, `doubleClick` | Enabled, visible, stable, receives the pointer | Mouse move, press, release at the visible centre; `doubleClick` is one two-click sequence; optional `button`, `modifiers` | Pointer and mouse events | None: `dispatched` |
| `tap` | As click | Touch start and end | Touch events | None |
| `hover` | Visible, stable, receives the pointer (disabled allowed) | Mouse move | Target checked again just before | None |
| `focus` | Enabled, visible | Focus through the protocol | Target checked again just before | The element has focus |
| `fill`, `clear` | Enabled, visible, editable text field (`input` of type text, search, email, url, tel or number, `textarea`, contenteditable); not read-only | Focus, select all, insert text (`clear`: delete) | Keyboard events must reach the focused target | Reads the value back. A field that reformats or rejects input answers with the value it now holds (at most 256 bytes, marked as page content), a `value_changed` warning and `effect: dispatched` |
| `type` | As fill | Focus, caret to the end, one key event per character (characters without a key are inserted as text) | Keyboard events | Reads the value back and compares the appended text |
| `check` | A checkbox or radio input, or an element with `aria-checked`/`aria-pressed`; enabled, visible, receives the pointer | Nothing if already in the wanted state; otherwise a click | Pointer events | Reads the checked state. Unchecking a radio is refused (`not_actionable`) |
| `select` | Native `<select>`: options exist, are unique and enabled. ARIA `listbox`: exactly one value | Native: sets the options and fires `input`/`change` as a person's choice would. Listbox: clicks the option named exactly | Native: target checked again just before, and each value matched again to the options as they are at that moment (by value, else label, never by an earlier position). A value that no longer matches selects nothing and fails with `stale_ref`, phase `dispatch`. Listbox: pointer events | Reads the selection back against the current options (`value_changed` if the page changed it) |
| `key` | With a target: enabled and visible, then focused. Without: the focused element | Key down/up, with modifiers; editing commands for chords such as `Control+A` | Keyboard events must reach the focused target | None |
| `pointer` | As click | Up to 32 `down`/`move`/`up` steps at fractions of the target's box, holding the named button | Press and move events | None. A button left held is released if a step fails |
| `scroll` | The target's nearest scrollable container (the target itself if it scrolls), or the page | By `dx`/`dy`, or scroll-to-find `to`: a screen at a time, wrapping once from the top, at most 100 steps. Without a target, the page first, then each panel that hides content. Stops 0.75 s before the deadline with `not_found`. | None (no page input) | Reports how far it moved and whether it reached the end; `to` reports the found target and steps |
| `drag` | Source as click; destination visible and stable, both on screen at once (refused with `not_actionable` if they cannot be) | Press on the source, five moves to the destination, release. An HTML drag the page starts is completed as a drop. The button is never left held and drag interception is always switched off, whatever fails | Press and move events on the source | Evidence `mode: "html"` or `"pointer"`; the outcome needs an `expect` |

Passwords are never typed or filled: `human_required`. Text over 16 KiB (fill) or 2 KiB (type) is refused before anything starts.

Pages see a person's foreground tab in a focused window ([D14](decisions/D14-foreground-focus.md)). When an action focuses an element (`focus`, `fill`, `clear`, `select`, `key` with a target), the page's `focus` and `blur` handlers run at that moment, before the input. A page that formats a field on `blur` or changes a list on `focus` behaves as it would for a person.

## The dispatch guard

Between the last check and the input event there is still a window in which the page can move or re-render. Virtual lists use it all the time: the same DOM node now shows a different row. The guard closes that window inside the page:

- its listeners are installed in Schlub's isolated world, invisible to page scripts, as capture listeners on `window` when each document is created, before any page script runs. Listeners run in registration order, so they see every event before any page listener does. (A document that existed before the session started, the first blank page, gets them when a guard is armed instead.)
- for each trusted event of the guarded kinds, the guard lets the event through only if it is aimed at the target (or inside it, or a label for it) and the target's own text and its row or section still match what the state check read. For pointer input this includes Schlub's own move onto the target point and the boundary events it causes (`pointerover`/`out`, `enter`/`leave` and their mouse twins). Boundary events go to the elements the pointer leaves and enters, so they are judged by what is under Schlub's point: arriving on the target lets them through, anything else stops them. A hover cannot land on the wrong element either. Moves and boundary events the browser makes on its own after the press landed (hover updates after the layout changes under a resting pointer) are left alone.
- a mismatch at arming time means nothing was sent, so the action starts its checks again.
- a mismatch at event time stops the event. If every event Schlub sent was stopped before any page listener, nothing reached the page: the action starts its checks again, as if it had not been sent, and reports how many attempts it took in `evidence.attempts`. This proof needs every event of the input to be judged: it holds for click, double click and tap, not for `pointer` and `drag`, whose moves and release are not aimed at the target. Otherwise (some input already reached the page, the listeners were not installed first, or the input was a `pointer` or `drag` sequence) the action fails with `stale_ref`, phase `dispatch`, effect `unknown`, and is never repeated.
- the guard expires with the action.

After the input, Schlub reads the guard's verdict back. A page busy with the input's own work (laying out thousands of rows, say) cannot answer until it is done. Nor does Chrome answer while a navigation the input started waits for its server. So the read waits until the action's deadline. Until 2027-01-01 it gave up after 500 ms ([issue #28](https://github.com/Cheeks2184/Schlub/issues/28)). The wait ends early when no answer can come: the tab closed or crashed, the document was replaced (its guard went with it), a dialog opened and paused the page, or the request was cancelled.

If there is still no verdict and the document stays, the action fails with `outcome_unknown`: where the input landed is unknown, and it is never sent again. The guard may then still be armed. The next action removes it before it sends anything, within its own deadline. If the page does not answer by then, that action fails with `not_actionable`, effect `none`.

A tab that closes in answer to the input counts as sent ([S5](s5.md)). A browser that goes away does not: every tab is gone with it, so the answer is `session_lost`, effect `unknown`.

A drag reads its guard with the mouse button still down. However the drag ends, cancelled or past its deadline included, Schlub lets the button go and stops intercepting drags before anything later is sent. Before it drops an HTML drag, Schlub asks the documents of both ends, frames included, whether they are still there. If either was replaced, nothing is dropped on the page that came next, and the outcome is unknown. Tests: `tests/busy_pages.rs`.

The section is the nearest heading before the target or a labelled container around it, so a clock or status message next to a button does not trip the guard. A host element of a closed shadow root is accepted as the target's stand-in, since events from inside a closed root reach `window` retargeted to it. Keyboard input is checked by focus identity only.

## Verification

| Evidence | Meaning |
| --- | --- |
| `expect` false before, true after | `effect: verified`. "Before" is sampled immediately before the input, after the action's own scrolling and focusing (S4a); `changedSince` is compared with that sample, so preparation never verifies. Sampled on page activity from the moment of input until the deadline |
| `expect` already true before | `effect: dispatched` with `expectation_already_met`: it proves nothing |
| Already in the wanted state (check, select) | Nothing is sent: `effect: none`, evidence `already: true` |
| `expect` unknown before | `effect: dispatched` with `expectation_unchecked` |
| `expect` not met by the deadline | `ok: false`, `outcome_unknown`, `effect: unknown`. `error.detail` says whether the input was seen arriving (`delivered`), what the condition last saw (`last`, `reason`, `observed`), how long it waited and the action's own read-back ([interface](interface.md#results-added-in-s4a)). Nothing is resent |
| `expect` that can never be decided (a retired or never-issued ref, a revision that is gone, a download that failed) | Refused before any input (pre-S6): the condition's own code (`stale_view`, `stale_ref`, ...), `effect: none`, `detail.permanent: true`. One that becomes undecidable after the input stops at that sample with `outcome_unknown` and `detail.permanent: true`, instead of waiting out the deadline |
| Self-check (fill, type, check, select, focus) | `verified` when it matches; otherwise `effect: dispatched` with the value or state read and, for values, `value_changed` |
| Page still busy when answering | `page_busy` warning, only on an answer that waited for the page to settle ([below](#settling)); the answer does not wait for a page that never settles |

A dispatched action is never sent again automatically, whatever its result.

**Fixed in S4a.** In S3 the initial sample preceded preparatory scrolling, so `changedSince` could verify an action that changed nothing (T8), and a timeout lost the reason, observed value and read-back. Regressions: `preparation_never_verifies_an_action`, `explicit_scrolling_is_still_verified` and `unmet_expectations_say_what_was_observed` in `tests/s4a_recovery.rs`.

**Closed selects.** The option records of a collapsed native select are left out of views (the select lists them as `options`), because a click on one can only wait for an option that is not on screen. Choose with `select`.

## Settling

After input, a page usually keeps reacting for a moment: a status appears, a list re-renders, a button shows up. The page counts as settled when no navigation is pending and its own activity counter (DOM changes, input and focus events in Schlub's isolated world) has reported nothing for 100 ms since the last input, bounded at 1.5 s for pages that never go quiet (clocks, animations, long polling). Quiet is measured from the last input, so a page that has been quiet since then is settled at once.

An answer waits for the page to settle only when something in it depends on that:

| Answer | Settles before answering |
| --- | --- |
| Outcome not verified (no `expect`, or the expectation was already true, unknown or unmet; a self-check that did not match) | Yes. The summary's `changed` and the `page_busy` warning are then the caller's only evidence |
| `return: "delta"` | Yes. A view shows the page after its reactions |
| A navigation is still pending | Yes. Otherwise the summary would name the old page |
| Verified outcome with `return: "summary"` (the default) or `"none"` | No (unless the page's own activity count could not be read for a summary). `changed`, which only a summary carries, comes from that count, read directly, so it is never late |

The `expect` itself never waits for quiet: it is sampled on page activity from the moment of input. When an answer does not wait, the settle is **owed**: the next operation on the page settles first (any step, a batch step's `when`, the next action's before-check of its expectation). A condition, a view or an action therefore never reads the page halfway through reacting to earlier input. Because quiet is measured from that input, the owed settle costs nothing when the next request arrives after the page has gone quiet, which is the usual case for a model choosing its next call. Reading the event log is not delayed.

Actions that settle the page as part of their own check (`check`, `select`, scroll-to) leave the moment their settle was measured from, so the answer's settle is not paid twice.

Until the pre-S6 branch, the activity reports this rule waits on never reached Schlub. Chrome exposes the report binding only to worlds that exist when it is added, and it was added before Schlub's world was created. Settling therefore waited only the 100 ms quiet period from the input, and an unconfirmed answer's `changed` was always false. The binding is now added for each world Schlub creates, and out-of-process frames' reports count toward their tab. Verified answers were not affected: their `changed` reads the page's counter directly. An unconfirmed answer's `changed` means the page changed in any way while it settled, not that the action caused it: on a page with a ticking clock it is always true. With settling working, a page that never goes quiet holds each waiting answer to the 1.5 s bound (with `page_busy`). A settle owed to the next operation therefore takes at most half of that operation's remaining time, so a short timeout still leaves time for the operation itself. An action that settled during its own work (scroll-to) has its answer's settle measured from that moment, so a busy page does not pay the bound twice.

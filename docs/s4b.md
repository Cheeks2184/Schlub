# S4b target lifecycle

**Approved on 2026-12-23, including the documented focus-event ordering deviation ([transition order](#transition-order)); reviewed and fixed in PR #9 ([review fixes](#review-fixes-pr-9)).** The [roadmap](roadmap.md#s4b--target-lifecycle) owns the gate. This page records what was built, how it was checked, and what is still missing. It extends [D14](decisions/D14-foreground-focus.md) from one tab to many. Only controlled synthetic sites were used. No new services, credentials or real accounts. The S4c branch changed one part after approval: a switch now enforces the focus hand-over instead of observing it ([transition order](#transition-order)).

## Assignment

After S4a was approved and merged (PR #8, `34661d0`), the assignment was to finish the S4 benchmark infrastructure first (`c86b9da`, [evaluation plan](benchmarks.md#s4-evaluation-plan), not run), then implement S4b according to the revised roadmap. All existing correctness guarantees, regression gates, resource objectives and architectural boundaries had to hold. Experiments stay off by default. The work goes to a dedicated branch for review, stopping before S4c.

## What was built

| Area | Behaviour | Tests (`tests/s4b_lifecycle.rs`) |
| --- | --- | --- |
| Tab registry and event router | One registry per browser owns every page target. It answers paused requests from the origin policy and passes each tab's events to that tab. Handles `t<n>` and windows `w<n>` are never reused. At most 16 open tabs; a page that opens more has the extra tab closed at once (`tab_limit`). | `tab_count_is_bounded` |
| Explicit tabs and windows | `tab list`, `tab new` (`focus`, `newWindow`, `url`, `until`), `tab focus` and `tab close`. Every page operation names its tab, unless exactly one tab is open. Work never moves to another tab implicitly. | `agent_tabs_and_windows`, `input_goes_only_to_the_tab_in_front` |
| Popups and opened tabs | A tab that a page opens is attached while paused, set up and placed before its first script runs. The click that opened it lists it under `data.newTabs` (opener, `openerAccess`, window) before the answer. | `opened_tabs_are_reported_with_the_click` |
| Foreground (D14) | Exactly one tab is presented in front when stable. Switches are serialized and confirmed with `document.hasFocus()` in both tabs. Input is refused (`foreground_required`) while a switch is unresolved or the foreground is uncertain. | `switching_tabs_matches_the_headed_order`, `pages_cannot_move_the_foreground` |
| Close and crash | A closed, crashed or detached tab answers `tab_closed` with its reason. Its handle never names another target. The tab that was in front is replaced by its opener, or by the tab most recently in front. Input that closes its own tab is answered as sent, with `tabClosed` and a `tab_closed` warning. | `closed_tabs_answer_with_tab_closed`, `a_crashed_tab_does_not_end_the_session` |
| Dialogs | `dialog info`, `accept` (with `text` for prompts) and `dismiss`, each naming the dialog handle `g<n>`. Input a dialog interrupts is answered as sent, with the dialog. A dialog opened later (by a timer) is found by the next operation (`dialog_pending`). Leave-page dialogs (`beforeunload`) are handled for both navigation and `tab close`. | `dialogs_are_answered_by_handle`, `dialogs_from_timers_and_in_a_row`, `leave_page_dialogs` |
| History | `navigate back`, `forward`, `reload` and `stop`. A page restored from the back/forward cache keeps its document handle and field values. `forward` with nothing ahead is refused without effect. | `history_moves_and_restores`, `stop_ends_a_slow_load` |
| Pickers, permissions, media | A file chooser is refused and reported (`file_chooser_refused`). The colour and calendar pickers are refused before input (`unsupported`); a date field takes typed digits instead. Permission prompts (geolocation, notifications, camera, microphone and others) are denied at the browser level. Native media controls are in the view and work. | `pickers_and_permissions_are_refused_honestly` |
| Frames | Nested and out-of-process frames are observed and can be acted in, with frame handles `f<n>` ([below](#frames)). | five frame tests, [trials](#target-mutation-trials) |
| Service workers | A worker is never a tab. Its own requests are under the same browser-wide request policy as pages. A navigation it answers itself is an ordinary document. | `service_workers_stay_under_policy` |
| Adapters | Tabs, frames and dialogs give the same essential answers on JSON-RPC stdio and MCP, and a frame target works in a one-shot CLI batch. | `adapters_agree_on_tabs_frames_and_dialogs` |

The wire additions are listed in the [interface](interface.md#s4b-implemented-subset).

## Transition table

How each target change is handled. "Front" is the D14 foreground tab.

| Transition | What Schlub does | What the caller sees |
| --- | --- | --- |
| **Creation by the agent** (`tab new`) | `Target.createTarget` in the background, then the tab is attached and set up like any other. With `focus` (default true) the tab is brought to the front by a confirmed switch before the answer. A new window opened without `focus` is minimized and confirmed unfocused, like every background window (headless Chrome would otherwise leave it focused). | The new handle and `foreground`. |
| **Creation by a page** (popup, `target=_blank`, `window.open`) | Attached paused (browser-level auto-attach with `waitForDebuggerOnStart`). Setup is pipelined: every setup command is sent before `Runtime.runIfWaitingForDebugger` and awaited after it. A page-opened tab takes the front, as in a headed browser, so its first script sees focus. The old tab is sent to the background first. | `data.newTabs` on the input that opened it, after the tab is placed. `new_tab_unconfirmed` if it was not ready in time (2 s). |
| **Attachment** | Each new page target is attached before its first script. Non-page targets and targets of unknown parents are resumed and released. A tab that cannot be set up is closed, never left running uninstrumented (`not_set_up`). | Nothing extra. |
| **Focus** (`tab focus`, and every switch) | Old tab first: focus emulation off and its window minimized, also when the new tab shares that window, then a wait (at most 1 s) until the old page has seen its blur ([transition order](#transition-order)). Then the new tab: `Page.bringToFront`, its window restored, a wait until its page has seen `visibilitychange`, then focus emulation on. Confirmed by `document.hasFocus()` in both. A tab a page has just opened is still paused: it only gets its commands queued, and its first script sees the final state. A tab with a page dialog open is not brought to the front, and nothing changes. An old tab with a dialog open is not read: the dialog pauses it, and its emulation is already off. | `foreground`. During the switch, input is `foreground_required`. A switch that cannot be confirmed leaves the foreground uncertain until the next `tab focus`. `dialog_pending` naming the dialog when the tab to focus has one. When a dialog in a related tab (an opener or its popup, which share a process) pauses the new tab, the uncertain foreground names that dialog within about 0.4 s. |
| **Replacement** (same tab, new document or process) | The tab keeps its handle and session. The document handle changes, refs are retired, and frame slots of the old document are retired. A cross-process swap of an out-of-process frame detaches its session. The frame keeps its frame ID but gets a new document slot. | `stale_ref` for old refs, never another element. A `frame` event. |
| **Crash** | The tab is marked crashed and its page lost. If it was in front, its opener or the tab most recently in front is restored. A restore does nothing if another switch has already put a tab in front. | `tab_closed` with `reason: "crashed"`. The session and other tabs carry on. |
| **Close** (page, agent or browser) | `tab close` runs `beforeunload`; a dialog it raises is answered with `dialog`, and accepting it finishes the close. A closed tab's handle answers `tab_closed` and is remembered (32 records). A tab that closes while it is being brought to the front fails that switch, and its opener is restored. This also happens when the close is reported only after the switch failed. | `tab_closed`, `list_tabs` as the next step. A `target` event in the opener's log. |

## Transition order

`switching_tabs_matches_the_headed_order` checks ten switches per run against the headed reference recorded in [experiments/tabs-probe](../experiments/tabs-probe/results.txt) (headed Chrome 159 with a window manager). The headed order for a switch from tab A to tab B in one window is: A `focusout`, A `blur`, A `visibility hidden`, B `visibility visible`, B `focus`, B `focusin`.

These are asserted on every switch:

- Each tab sees exactly the reference's events for it.
- Each tab's focus events keep the reference's order: the old tab's `focusout` before its `blur`, the new tab's `focus` before its `focusin`.
- Everything the old tab loses (`focusout`, `blur`) comes before anything the new tab gains (`focus`, `focusin`), so no moment has two focused tabs.

**The hand-over is enforced (S4c branch, `1c6fa25`).** Turning off focus emulation does not take focus from the tab in front: a wait for the old page's `document.hasFocus()` to turn false after that command timed out on 185 of 185 switches. Until `1c6fa25`, one bring-to-front of the new tab therefore caused the old tab's blur and the new tab's focus, delivered to the two renderers separately. That held in every measured switch until the S2 gate on `f24a6a8` (S4c's second regression attempt, under load) recorded `a focusout`, `b window focus`, `a window blur`. So the third property had been observed, not guaranteed.

A switch between running tabs now minimizes the old tab's window first, also when the new tab shares it: minimizing is the one command that takes a page's focus by itself. It then waits until the old page has seen its blur. A window blur counter in Schlub's world (`act::GUARD_PRE`) is the direct evidence. Where the top window had already blurred (focus inside a frame) the counter cannot rise, and two reads in a row that find `hasFocus()` false suffice: Blink changes a page's focus and dispatches its blur in one task, and each read is a task of its own. Only then is the new tab brought forward and its window restored. The wait is bounded (1 s), and a page with a dialog open is not waited for. `finish_switch` still confirms both sides. A switch costs about 3 ms more (median 11 → 14 ms over 30 switches).

**Not controllable: where a visibility event falls.** Headless Chrome 159 delivers a page's focus change and its visibility change by separate routes. So a tab's visibility event can fall anywhere among its own focus events, and the old tab's `hidden` can fall anywhere against the new tab's events. No protocol command orders them. This was found when one switch inside the S3 gate's namespace showed the old tab's `hidden` before its blur. The test then asserted the headed order exactly, and it was relaxed to the properties above. The exact order is still counted, and `--nocapture` prints every sequence that differs.

The enforced hand-over changed which order is usual. Restoring the window delivers the new tab's focus before its `visibilitychange`. During its `focus` handler, `document.visibilityState` still reads `hidden`. A headed browser shows `visible` first. The old tab now usually matches the reference exactly. This is within the deviation approved for S4b (visibility position), but the exact-match rate fell. A hidden placeholder tab per window that takes the front between the two tabs could restore both. It is not built: it needs registry, listing and window bookkeeping for a target no caller may see ([issue #10](https://github.com/Cheeks2184/Schlub/issues/10) tracks it).

| Run (`switching_tabs_matches_the_headed_order`, 10 switches each) | Build | Hand-over held | Exactly the headed order | Old tab exact |
| --- | --- | --- | --- | --- |
| Sequential, five runs | S4b (`0ef8047`) | 50 / 50 | 47 / 50 | not counted |
| Four browsers at once, 20 runs | S4b (`0ef8047`) | 200 / 200 | 194 / 200 | not counted |
| S2 gate on `f24a6a8`, under load | S4c before `1c6fa25` | one switch failed | — | — |
| Sequential, five runs | `1c6fa25` | 50 / 50 | 0 / 50 | 50 / 50 |
| Four browsers at once and six busy cores, 20 runs | `1c6fa25` | 200 / 200 | 10 / 200 | 180 / 200 |

Against the roadmap's acceptance criterion ("match the independently recorded … event sequence"), this is a partial match: the events, the focus order and the hand-over match, but the position of visibility events usually does not.

## Background visibility

A background tab in the same window is `hidden` and unfocused, as in the headed reference. Its first script already sees that (step 2 of the probe). Headless Chrome keeps each window's own focus. A background window is therefore minimized to blur it, and its pages then see `hidden`, like a minimized window on a desktop. A headed browser without a window manager keeps every window "active", and the probe keeps that run only for comparison with D14. Background timers are throttled to about one second, as in a person's browser.

## Pages cannot move the foreground

Only Schlub moves the foreground. Measured on headless Chrome 159, a popup's `opener.focus()` and a background tab's `window.focus()` (from a timer, after the agent switched away) change no focus or visibility anywhere. `pages_cannot_move_the_foreground` fails if an engine starts honouring them, before input could go to a tab the registry thinks is behind.

## Frames

**Model.** Every document in a tab has a slot: slot 0 is the top document, and each frame document gets the next slot. A slot means one frame, session and loader. Slots are never reused. They are retired on navigation, detach, process swap or replacement of the top document. Node keys pack the slot with the browser's node ID, so a ref can never resolve in another document.

**Out-of-process frames.** Each tab and frame session auto-attaches iframe targets paused, like tabs. The child session is set up (page events, the guard script, file chooser interception, nested auto-attach) before it runs. Cross-site and sandboxed frames are out of process; same-site frames are reached through the tab's session. Dialogs from out-of-process frames arrive on the tab session ([probe](../experiments/frames-probe/)). The browser-level request policy covers out-of-process frames and service workers.

**Observation.** The accessibility tree of each frame is spliced under its `<iframe>` record. That record (role `Iframe`, shown as `frame`) carries its handle `holds: fN`, its `origin`, `sandboxed: true` for an opaque origin, or `blocked: true` when the frame's site is not granted. Whether a frame is sandboxed is asked of its document (`self.origin` is `"null"`, read in Schlub's isolated world), because Chrome builds disagree: 159 reports the frame's origin as `"://"`, while 158 reports the site it came from. Records inside a frame carry `frame: fN`. Frame handles are issued in document order, so numbering does not depend on which process attached first. Text and identity context (the surrounding text that tells identical controls apart) never cross a document boundary. Field values inside frames are withheld, because protected fields are detected in the top document only.

**Targets.** A locator searches exactly one document: the top one by default, or the frame named with `frame: "fN"`. A `within` is resolved in the same document. A match that exists only inside frames answers `not_found` with candidates naming their `frame`, and frames are never entered implicitly. The page's own target is still waited for while the page changes: the frame-only answer comes once the page has stayed quiet for 500 ms (or at the deadline). CSS targets are top-document only; with `frame` they are `unsupported`.

**Input.** Coordinates from an out-of-process frame are mapped through each owner `<iframe>`'s content box and scale. The scale compares the box with the frame's `innerWidth` (read in Schlub's world there), which includes the frame's scrollbar. Rotated or skewed frames are refused. The dispatch guard of a frame target is armed and read back in the frame's own document. Events there carry the frame's own coordinates, so the guard is given the press point as a position within the target's box and places it on the box as the frame lays it out. The hit test runs level by level: in each ancestor document the point must land on the `<iframe>` that leads to the target, so something in the embedding page covering the frame (ancestor occlusion) is caught like a cover over the element. The press point is clipped to the frame's box. Revalidation also checks the frame's URL against the policy: `about:srcdoc` and `about:blank` count as the parent's, while `data:` and `blob:` are refused. A frame target always reconfirms the page's activity bracket.

**Pointer barrier.** See [lost presses](#lost-presses-on-pages-with-out-of-process-frames).

**Limits.** 32 frames per tab, depth 8, 32 child sessions, 256 document slots, 512 frame handles. A frame tree that changes while it is read is read again, after a short pause (three reads in all). The last read keeps the frame documents that are still the same document and leaves out the ones that changed, so a frame that never stops reloading does not make the page unreadable. A frame left out (by these bounds or by changing) is not in the view: its `<iframe>` record says `unread: true`. A target naming it is `not_actionable` ("could not be read"), not `not_found`. A handle the tab never issued is `not_found`. Scroll containers inside frames are not marked.

Tests:

- `frames_are_observed_and_never_entered_implicitly`
- `actions_in_frames_reach_their_own_document`
- `covered_frames_and_frame_dialogs` (ancestor occlusion, a dialog from a frame)
- `swapped_frames_retire_their_refs`
- `frames_from_ungranted_sites_stay_blocked`

## Target mutation trials

`target_mutation_trials_never_misroute` runs 100 trials by default (`SCHLUB_TRIALS`) on one browser with two tabs. It cycles through five operations:

1. Swap the cross-site frame to the other site (a process swap), wait until its origin flips, then fill and save inside it.
2. Fill and save in the same-site frame.
3. Fill and save in the nested frame.
4. Focus the second tab, save there, and focus back.
5. Click a ref taken before the last swap (it must be `stale_ref` with effect `none`), then save in the sandboxed frame.

After every trial, the fixture's server ledger must equal exactly the inputs so far, each recorded by the document it was sent to. Every suite run includes these trials, and every run in the [evidence](../evidence/s4b/README.md) had zero misroutes and zero missing inputs.

## Lost presses on pages with out-of-process frames

**Finding.** Under parallel load, the first click on a freshly loaded page with out-of-process frames sometimes lost its press. The page received the pointer move and the release, but no `pointerdown`, `mousedown` or `click` reached any document. In a few cases no event arrived at all. Every frame session was ready before the click, and turning off frame attachment entirely did not remove the loss. Pages without such frames lost nothing in the same loop (0 of 48, one run). Disabling Chrome's paint holding for frames did not help. Waiting 200 ms after the page loaded removed it.

The likely cause is Chrome's browser-side input routing. With out-of-process frames it chooses the target document from hit-test data that each rendered frame brings, and right after load that data can lag. This was not confirmed in Chrome's source.

**Honesty was intact.** Every lost press was answered as `outcome_unknown` with the do-not-repeat message, never as verified. The guard reported `delivered: true` when it saw the release reach the target, because something did arrive.

**Fix.** Pointer input on a tab with out-of-process frames first waits for two rendering frames (`Session::pointer_barrier`, in `act` before the last-moment checks). The second frame ends after one drawn with the current layout. Each frame is bounded at 100 ms. Pages without out-of-process frames skip the wait.

| Four browsers in parallel, 12 fresh loads and clicks each | Lost presses |
| --- | --- |
| No barrier (four runs) | 39 / 192 |
| No barrier, after the debug loggers were removed (three runs) | 35 / 144 |
| One extra frame (four runs) | 3 / 192 |
| Two or three extra frames (eight runs) | 0 / 384 |
| Barrier as shipped (four runs) | 0 / 192 |

Two frames cost about 13 ms at the median. `fresh_frame_pages_take_their_first_click` keeps the loop as a regression. Without the barrier it fails only under load.

## Defects found by the regression gates

The S1–S3 gates run the whole workspace suite inside an offline network namespace, where timing differs from an ordinary run. Three S4b defects showed up only there, and a fourth showed up on CI's older Chrome build. Each was fixed and its gate rerun ([evidence](../evidence/s4b/README.md#gate-attempts)).

1. **A test race.** In `pages_cannot_move_the_foreground`, the page's 400 ms focus request could fire before a slow switch away had finished, which made the check meaningless. The page now asks only once it is hidden (`fd9d000`).
2. **An over-strict order check** ([transition order](#transition-order)). One switch showed the old tab's `hidden` before its blur. That order is not controllable, and the test now asserts what is (`9165611`). A first attempt to enforce the order, waiting for the old page to lose focus before hiding it, proved that the premise was wrong (185 of 185 waits timed out) and was discarded.
3. **A lost restore.** A popup that closes itself while it is being brought to the front could fail its switch before its close was processed. The foreground was then left uncertain and the opener's window minimized, so input stayed refused until the agent ran `tab focus`. That was safe but needlessly stuck. Now a failure that reports the tab closed counts as closed, and a close that arrives after the switch was left uncertain restores the opener (`f07e47d`, 40 of 40 under four parallel browsers).

4. **A build difference (CI).** On Chrome 158, which CI installs, sandboxed frames were shown as ordinary ones, because 158 reports their origin differently. The document is now asked itself (`9ccce41`). The whole workspace passes on 158 and 159.

The S2 gate also showed that the two independent MCP reference clients still expected the ten S3 tools. They now expect the twelve S4b tools (`dda7959`).

## Review fixes (PR #9)

The PR review (high effort, ten findings) was checked against the code. Seven were real defects, and three were smaller issues worth fixing. Each fix has a regression test that fails without it where a test was practical.

| Finding | Fix | Test |
| --- | --- | --- |
| The guard of a frame target was armed in the frame but read back from the top document, so it always read as gone. Proven arrival was never reported, a press stopped inside a frame read as sent, and the guard stayed armed. Its point was also in top coordinates while frame events carry frame coordinates. | Read and disarm in the target's own document and session. The point is passed as a position within the target's box. The retry-safe "nothing arrived" path also requires the point to have been known (`aimed`). | `frame_input_is_judged_in_its_own_document` |
| `tab focus` on a tab with a dialog open used up the 3 s switch budget and left the foreground uncertain. An opener whose popup it is switching to may also have one. | Refused with `dialog_pending` before anything changes. An old tab with its own dialog is not read. A dialog in a related tab that pauses the new tab is named within 0.4 s. A restore to a tab with a dialog leaves no tab in front. | `dialogs_in_background_tabs_do_not_unsettle_the_foreground` |
| Any frame change during a read (a rotating frame, a frame session finishing setup) made two reads fail and the page unreadable. | Three reads with short pauses; the last keeps unchanged frame documents (`unread` on the others). | `a_frame_that_keeps_reloading_leaves_the_page_readable` |
| Waits reported a closed tab as `session_lost`. | `tab_closed` with the tab and reason; `session_lost` only when the browser connection is gone. | `a_tab_closing_mid_navigation_is_tab_closed` |
| A frame's own session detaching (cross-process navigation, removal) was reported as the tab closing. | Treated as the frame document being gone (a stale ref), unless the tab itself is going. | covered by `swapped_frames_retire_their_refs`; the race itself is not reproducible on demand |
| A frame with a classic scrollbar seemed scaled up by its scrollbar's width, so presses near its right edge missed. | Scale from `innerWidth`, falling back to the smaller axis ratio. | `frames_with_scrollbars_are_mapped_at_their_scale` (fails with the old scale: the guard stops the misaimed press) |
| `tab new` with `newWindow` and without `focus` left a focused, visible window next to the foreground tab. | Minimized and confirmed unfocused. | `background_windows_start_in_the_background` |
| A page target rendering late was not waited for when a frame had a match. | Waited for while the page changes; the frame-only answer after 500 ms of quiet. | `a_late_page_target_is_waited_for_despite_frame_matches` |
| `bench/jobs.sh` printed "done" for a job run with only some of its tools. | Says it finished for those tools only, and exits 4. | shell check |
| An empty frame origin was cached as sandboxed for the document's lifetime. | Asked of the document instead; uncertain answers are not cached. | none (timing-dependent) |

## A dialog in the tab in front (issue #23)

`dialogs_in_background_tabs_do_not_unsettle_the_foreground` failed once on 2026-12-25: `tab new` hit its 3-second switch budget. It was recorded as intermittent and is tracked in [issue #23](https://github.com/Cheeks2184/Schlub/issues/23) (owner: the maintainer; expiry: 2027-01-10).

**Cause: a product defect, not fixture timing.** To send the old tab to the background, Schlub turned off its focus emulation and waited for the reply. The page's own process gives that reply, and an open page dialog pauses that process. So with an alert open in the front tab, or opening while the switch ran, every `tab new` and `tab focus` failed after 3 s and left the foreground uncertain. Input was then refused, never misrouted. The test sets a 300 ms alert timer and then opens a tab, so it passed only when the switch won that race.

| `tab new` sent 0–408 ms after the click, one fresh session per offset | Succeeded | Slowest success or failure |
| --- | ---: | ---: |
| Before the fix (`82ff282`) | 10 of 35 | 3,114 ms |
| After the fix | 21 of 21 | 109 ms |

**Fix.** The command is still sent first, in the same place in the tab's queue. When the tab has a dialog open, or opens one meanwhile, Schlub no longer waits for the reply. The paused page runs nothing until the dialog is answered, and then sees its blur, as in a person's browser. The rest of the switch already treated a tab with a dialog this way. A new tab that opens a dialog while it is brought to the front now answers `dialog_pending` at once instead of after 3 s. No budget, retry or existing assertion changed.

**Tests**, both failing without the fix: `a_dialog_in_front_does_not_block_leaving_the_tab` (deterministic: the alert is open before `tab new`, before `tab focus`, and with no tab in front) and `a_dialog_opening_during_a_switch_does_not_break_it` (eight offsets around the alert). The original test is unchanged.

**Checks on `9c9abb4`** (Ubuntu 24.04, Chrome 159.0.8154.112). The original test passed 114 of 114 runs with six copies running at once, without a retry. Workspace tests: 339 passed, 0 failed, 2 ignored. The S1, S2 and S3 gates pass (9 of 9, 9 of 9 and 8 of 8 criteria). Clippy and format are clean. The S5 boundary gate was not run: no host-boundary code changed.

## Remaining gaps

The frame and evidence gaps below are tracked in [issue #10](https://github.com/Cheeks2184/Schlub/issues/10) until each is closed or deliberately kept.

- **Large pages and frames.** Pages too large to read whole (S4a) are refused or read in parts in the top document only. A frame's own document is not read in parts.
- **Values and scrollers in frames.** Field values inside frames are withheld, and scroll containers inside frames are not marked. Both need frame-aware protected-field detection first.
- **Late targets next to frame matches.** A page's own target that appears after more than 500 ms of complete quiet is reported as found only in frames.
- **Transformed frames.** Rotated or skewed frames are refused rather than mapped.
- **Headed comparison.** The headed reference is a recorded probe on one machine and one Chrome build. It should be recorded again when Chrome changes focus emulation (D14).
- **Pointer barrier.** The cause was inferred from measurements, not traced in Chrome's source. The barrier made the loss unmeasurable in this loop but cannot rule it out. A lost press is still reported honestly.
- **Model-driven evaluation.** None of S4b has been measured with a model. The S4 benchmark plan is ready but not run.
- **Issue #3** (independent review of the sandbox check) remains a release prerequisite.

# D11 · S3 observation, identity and action loop

**Decision (2026-12-22, pending S3 review): read the page on demand into one index per call, keep a small cache of filtered revisions for exact deltas, fingerprint refs with their surrounding text, and guard the last moment before input inside the page.** No maintained accessibility tree or DOM subscription. This closes the S3 half of [D11](../decisions.md). The S7 half (visual deltas, maintained state for very large pages) stays open.

## Context

S3 must cut controller turns and tokens without hiding uncertainty ([roadmap](../roadmap.md#s3--reliable-action-and-observation-loop)). D11 asked whether a maintained accessibility (AX) tree or subscriptions would be needed to make incremental views affordable on dynamic pages, and required bounded caches and an explicit fallback when invalidation is uncertain.

The constraints that shaped the answer:

- an agent cannot tell a stale diff from a true one, so a delta that is not exact is worse than none;
- refs must never silently move to another element, including when a virtual list recycles its row nodes for different data;
- the controller is single-threaded and light; a second always-on model of the page doubles the places where state can drift.

## What was decided

1. **One page index per read.** `src/browser/index.rs` builds a pre-order index from a single `Accessibility.getFullAXTree` reply. Observation, strict targeting, predicates and extraction all read from it, so a ref's fingerprint at observation and at dispatch come from the same definition. Probes on Chrome 147–159 showed:
   - the reply is not in document order, so the index re-walks it from the root;
   - shadow content (open and closed) is included, child frames are not (S4);
   - links carry their resolved absolute URL as an AX `url` property, so `href` extraction needs no DOM call.

   Nodes are capped at 50,000 (flagged incomplete beyond), text per node at 512 bytes.
2. **Refs carry context.** A ref is bound to a DOM backend node plus a fingerprint: role, accessible name and a digest of the node's context (`PageIndex::context`):
   - inside an item (a `listitem`, table `row`, `treeitem` or `option`, or any child of a list, table, listbox, menu, ...), the item's text;
   - otherwise, the node's section: the nearest heading before it, or the name of a labelled container around it, up to a page boundary (document, main, dialog, form, region, ...).

   For a "Delete" button in a list row the context is the row. When a virtual list reuses the row for other data, the digest changes and the ref answers `stale_ref` instead of acting on the new item. Two "Edit" buttons in two cards differ by the cards' headings. A detail pane that switches from "Order 17" to "Order 42" retires the refs inside it. A toolbar button next to a list keeps its ref when the list changes, and a clock or status message beside a button does not move it. The rule took three revisions, each driven by evidence:
   - the first digested the nearest ancestor's whole text, so a list's own ref retired whenever a row changed, and scoped deltas on a mutating list failed in the gate;
   - the second used the text of all label-like siblings, so renaming one row retired the page heading and every toolbar button (the agent guide's example showed four removed and four added records for one change);
   - the third used the same siblings minus lists and toolbars, which still took in a ticking clock: the offline gate run failed one `long_polling` seed when the clock beside "Load more" changed between arming the guard and the click.

   Ref numbers are process-wide and never reused (S2).

   Text records (`interactive: false`) that only repeat the name of the control or heading they sit in are left out of views, and a text record's ref acts on its containing element. When several records of one view share a role and name ("Edit", "Edit", "Edit"), each gets `in`: its row's other text or its section's name (`PageIndex::place`). In the model-driven pilot, an agent facing six identical "Edit" buttons spent an extra structure read to find out which card each belonged to; with `in` the semantic view answers that directly. Ambiguity candidates carry the same text as `context`.
3. **Filtered revisions, exact deltas.** Each record view (`semantic`, `structure`) is stored as a revision `rN` with its filter (view kind, text inclusion, scope ref, depth). Up to 16 revisions are kept. `view: "delta"` re-reads with the base's filter and returns removed refs, changed records, added records with their final position `at`, and moved refs with `at`. Moves are the complement of a longest increasing subsequence, so the move list is minimal. Empty lists are omitted. Rules that keep it exact:
   - an evicted, never-issued or other-document base is `stale_view`;
   - a scope that is gone or changed is `stale_view`;
   - a new view that exceeds the stored limit is `stale_view` (no diff from an incomplete view);
   - an oversized delta is `budget_exceeded` with the new revision's cursor, so nothing is lost.

   Reconstruction is checked three ways: 3,000 random unit cases, every gate delta against its stored revision, and on static pages against a fresh full read with an oracle written from the documented rules.
4. **Three-valued conditions.** Predicates return true, false or unknown. `changedSince` compares the stored view without the `focused` state: focus moves with every click, and the pilot showed an agent reading a focus change as proof that a click worked. Absent means false. A target that is ambiguous, or a ref whose element changed, is unknown, and the reason is reported. The ref table remembers why a ref was retired (bounded to 4,096 entries; a forgotten reason reads as unknown): one whose element left the page stays absent on every later check, so a `hidden` wait with `stableMs` can complete (added at PR review, `removed_refs_stay_absent_across_checks`). `wait` and `expect` sample on page activity (at least 30 ms apart, at most 100 ms) and report the last complete check at the deadline. A batch `when` that is unknown stops the batch rather than guessing a branch.
5. **Actionability, then a dispatch guard.** The loop in `src/browser/act.rs` re-reads the index, resolves strictly, checks state, scrolls, waits for a stable box across an animation frame and hit-tests the point. An activity counter in Schlub's isolated world brackets the checks; any change triggers a re-check. Immediately before input, a guard is armed in the isolated world:
   - capture listeners on `window`, installed in Schlub's world when each document is created (`Page.addScriptToEvaluateOnNewDocument` with Schlub's world name), run before every page listener. Probed on Chrome 159: the script and `Page.createIsolatedWorld` share one world, the page cannot see it, and a stopped event never reaches the page's earliest `window` capture listener;
   - they let a trusted input event through only if it reaches the target (or its label), including Schlub's own move onto the target point, and only while the target's own text and its row or section still match what the actionability check saw (`sig_js!`, the DOM counterpart of the context digest). Moves the browser makes by itself after a layout change are not judged;
   - a mismatch at arming time means nothing was sent, so the action re-runs its checks;
   - a mismatch at event time stops the event. When every event Schlub sent was stopped by listeners that ran first, nothing reached the page: the dispatch mark is cleared and the action re-runs its checks, reporting `evidence.attempts`. Otherwise the action fails with `stale_ref` in phase `dispatch` and effect `unknown`, and is not repeated.

   This closes the window between the last check and the event that recycled rows and late re-renders would otherwise use. A first version stopped the event but always failed the action; the `shift` page then failed 2 of about 65 test clicks (under parallel test load) although nothing had reached the page. On the `evasive` fixture (a button that jumps every 120–220 ms over another), 4 of 120 clicks raced a jump, were stopped, re-checked and confirmed; none reached the wrong button. A modal dialog that covers the target for more than one second is reported as `occluded` with its ref instead of being waited out.
6. **Events outside the queue.** `events` reads a 1,024-entry ring of navigation, document, focus, dialog, change and loss events. It long-polls without holding the session's operation slot, so a waiting reader never blocks actions. A cursor older than the ring reports `gap: true`.
7. **Compact MCP schemas.** Fourteen action kinds and a nested predicate language took the tool list to 55 KB in the full schema. The MCP tool list now uses a compact projection: first-sentence descriptions, no numeric bounds and plain `to` objects. The full schema stays available through `describe` and `schlub schema`, and the parser enforces every bound. The list is 10 tools and 14.5 KB. The S2 budget test moved from 12 to 16 KiB ([D10](D10-contract-and-adapters.md)).

8. **What the tree cannot show, read from the page.** The model-driven pilot exposed two gaps that the accessibility tree hides, and an agent could not recover from either:
   - **Scroll state.** A virtual list that renders 14 of 500 rows looks complete in the tree, and the semantic view left the list out. Haiku 5.5 failed T1 3/3 by concluding the row did not exist. Record views now include each container whose content continues beyond its box, with `scroll` listing the directions (`SCROLLERS_FN`, one evaluation plus one lookup per container, at most 16). Scroll-to-find without a container searches the page and then those panels. A scroll aimed at a non-scrolling element moves its nearest scrollable ancestor.
   - **Message text.** An unnamed `status` record showed no words. A `changedSince` after Save could never see "Saved", so the save looked unconfirmed (3/3 T3 runs spent 8–10 s waiting on such an expectation). `status`, `alert` and `tooltip` records now carry their text. `textEquals` on a field compares its value, never a password field's.

   Both are general rules taken from the pilot's failure modes. The partial first run is reported; a full rerun on the final S3 build is pending, as a separate benchmark job ([evidence](../../evidence/s3/README.md#benchmarks)).

9. **Settling is owed, not always paid** (added at S3 review). Every action that sent input used to wait for 100 ms of page quiet before answering, which put 110 ms on every `fill` in the S1 task and up to 1.5 s on pages with a clock. Now the expectation is sampled from the moment of input, and the answer waits only when its content depends on a settled page: an unverified outcome, a requested delta, a pending navigation ([settling](../actionability.md#settling)). Otherwise the settle is owed and the next operation on the page pays it first, measured from the input, so a later request usually pays nothing. The guarantee that matters is unchanged: no condition, view or action reads the page halfway through reacting to earlier input (`unsettled_answers_owe_the_settle_to_the_next_operation`, which fails 3/3 with the owed settle disabled). The summary's `changed` reads the page's activity count directly instead of the 25 ms-throttled reports, so it is not late either.

## Alternatives considered

- **Maintained AX tree via `Accessibility.nodesUpdated`/DOM mutation subscriptions.** It would save one tree read per observation on large pages. It would also need its own invalidation rules for every source of change: layout-only, style, shadow and AX-computed name changes. A missed event would produce a wrong delta that looks right. Rejected for S3. The on-demand read and index build is cheap at fixture scale: a full `structure` observation took 0–3 ms on eleven of the twelve S3 pages and 10–13 ms on the 30-row table, about 250 records (`elapsedMs`, 5 reads each, Chrome 159, release build). Large real pages are not measured yet; revisit at S7 with those measurements.
- **DOMSnapshot as the primary source.** It gives layout and paint order cheaply but no computed roles or names. Kept for later visual work, not identity.
- **Ref identity by backend node only.** Simpler, and wrong for recycled rows: the same button node keeps its identity while its row changes items. The mutation run would act on the wrong item.
- **Context from the nearest ancestor's text or from sibling text.** The first three implementations; see item 2 for why each was replaced.
- **Guard by global DOM quiet.** Refusing input whenever anything on the page changed between the check and dispatch was considered. It fails constantly on pages with clocks, tickers or long polling, which are common. The context check is local to the target.

## Consequences and limits

- Each observation and each actionability pass reads the whole tree. Pages near the 16 MiB protocol frame limit will fail to observe. A scoped DOM read for very large pages is S7 work.
- The context fingerprint can retire a ref when text inside the same row changes for unrelated reasons (a counter or a relative time in the row), or when a section heading changes. That surfaces as `stale_ref` with a recovery hint, never as a wrong action. Semantic selectors re-resolve. Outside rows, controls with no heading or labelled container above them have no context at all and rely on role, name and backend node.
- The dispatch guard runs first only in documents created after the session started. In the initial blank page (or if the document-start script ever failed to run) its listeners are added at arming time, after the page's own; a stopped event is then always reported as `stale_ref` with effect `unknown`, never retried.
- Hover-only CSS effects (`:hover`) cannot be prevented by stopping events; they change no page state that a ledger could see.
- Keyboard input is guarded by focus identity only; the context check applies to pointer and touch input.
- Only click, double click and tap can be proved to have reached nothing: every event they send is judged, including boundary events, which go to the elements the pointer leaves and enters and are therefore judged by a hit test at Schlub's point. `pointer` and `drag` judge only the press, so a stopped press is always an unknown effect. Found in the S3 code review: an earlier version did not judge boundary events and retried a click after the page had seen the pointer leave another element (regression: `evasive?mode=leave`).
- A condition that is true only between two samples can be missed. It is reported as not met or unknown, never as met.
- CSS selectors do not pierce shadow roots; role, label and text selectors do.

## Evidence

- S3 gate report: [evidence/s3](../../evidence/s3/README.md).
- Browser tests: `tests/s3_loop.rs`; fixture contract: [fixtures-s3.md](../fixtures-s3.md).

## S4a amendments (2026-12-23)

- **Verification baseline.** An action's expectation is sampled again immediately before its input, after the action's own scrolling and focusing, and `changedSince` is compared with that sample. The caller's revision still governs waits and deltas. This closes the T8 false verification ([S4a #1](../s4a.md#progress)).
- **Undecidable for good.** A retired or never-issued ref and an unavailable revision are a fourth predicate value internally (`Tri::Never`), reported as unknown with `detail.permanent: true` after one sample.
- **Field values.** Records carry bounded field values and closed-select options; option records of a closed select are withheld; protected fields are marked, never shown. The S3 exact-delta guarantee covers the new fields.
- **Large pages.** The full on-demand read stays the default. A browser answer above 16 MiB fails only its call. A page that cannot be read whole is refused with suggested scopes; a countable scope or `within` is then read alone (`Accessibility.queryAXTree` plus its ancestors), with refs bound to that part and uniqueness counted over the whole document. Reading parts alone on smaller pages (`scoped-reads`) is an experiment because it changes ref identity contexts between part and whole reads. Maintained AX state was not needed and was not built.
- Evidence: `tests/s4a_recovery.rs`, `tests/s4a_scale.rs`, [S4a measurements](../s4a.md#experiments).

## S4b amendments (2026-12-23)

- **Frames.** Each frame's accessibility tree is read on demand and spliced under its `<iframe>` record. Out-of-process frames are read through their own sessions. Node keys carry a document slot, and slots are never reused, so a ref cannot resolve in another document or in a later document of the same frame. Text, identity context and protected-field detection stay within one document, and field values inside frames are withheld. Locators search one document, and frames are never entered implicitly ([S4b frames](../s4b.md#frames)).
- **Guarded input across documents.** The hit test runs level by level through the ancestor documents, which catches ancestor occlusion. On pages with out-of-process frames, pointer input first waits for two rendering frames, because the browser's routing could drop a press right after load ([measurements](../s4b.md#lost-presses-on-pages-with-out-of-process-frames)).
- Evidence: `tests/s4b_lifecycle.rs`.

## S4c amendments (2026-12-23)

- **`downloadComplete`** is a state-only predicate read from the session's transfer store, not from the page. Its value is decided, not undecidable, when a download ends any other way: it stops the wait at once as false for good. In `expect`, the downloads an action started are those that began after a mark taken just before its input.
- **Events.** A `download` event on the tab that started it for each change of state. Nothing else in the observation loop changed: transfers add no records to page views.
- Evidence: `tests/s4c_transfers.rs`.

## Planned: the complete page (D18, not in effect)

[D18](D18-page-interface.md) plans a view that holds all rendered text, counts what every view leaves out, and serves as the one comparison behind an action's answer, `delta` and `changedSince`. It answers a [reproduced fault](https://github.com/Cheeks2184/Schlub/blob/98f2da8/evidence/s13/architecture-review-reproduction/README.md): today's record views omit plain text and still report `omitted: 0`. The [handoff](../s13b.md) holds the requirements. The exact-delta guarantee stays.

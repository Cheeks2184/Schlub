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
2. **Refs carry context.** A ref is bound to a DOM backend node plus a fingerprint: role, accessible name and a digest of the text *around* the node (`PageIndex::context`):
   - walking up from the node, the text of each ancestor's other children, for at most two levels that add text;
   - the walk stops at a collection (list, table, listbox, menu, ...) or a page boundary (document, main, dialog, form, region, ...); these contribute their other children only when nothing nearer did;
   - an unnamed item of a collection (a `listitem` or table `row`) is identified by its own text, since it has no name.

   For a "Delete" button in a list row the context is the row's other text. When a virtual list reuses the row for other data, the digest changes and the ref answers `stale_ref` instead of acting on the new item. The node's own content is deliberately left out, so the ref of a list or region survives rows being added inside it. A first version digested the nearest ancestor's whole text; the gate's scoped deltas on a mutating list showed that this retired the container's ref on every change. Ref numbers are process-wide and never reused (S2).

   Text records (`interactive: false`) that only repeat the name of the control or heading they sit in are left out of views, and a text record's ref acts on its containing element.
3. **Filtered revisions, exact deltas.** Each record view (`semantic`, `structure`) is stored as a revision `rN` with its filter (view kind, text inclusion, scope ref, depth). Up to 16 revisions are kept. `view: "delta"` re-reads with the base's filter and returns removed refs, changed records, added records with their final position `at`, and moved refs with `at`. Moves are the complement of a longest increasing subsequence, so the move list is minimal. Empty lists are omitted. Rules that keep it exact:
   - an evicted, never-issued or other-document base is `stale_view`;
   - a scope that is gone or changed is `stale_view`;
   - a new view that exceeds the stored limit is `stale_view` (no diff from an incomplete view);
   - an oversized delta is `budget_exceeded` with the new revision's cursor, so nothing is lost.

   Reconstruction is checked three ways: 3,000 random unit cases, every gate delta against its stored revision, and on static pages against a fresh full read with an oracle written from the documented rules.
4. **Three-valued conditions.** Predicates return true, false or unknown. Absent means false. A target that is ambiguous, or a ref whose element changed, is unknown, and the reason is reported. `wait` and `expect` sample on page activity (at least 30 ms apart, at most 100 ms) and report the last complete check at the deadline. A batch `when` that is unknown stops the batch rather than guessing a branch.
5. **Actionability, then a dispatch guard.** The loop in `src/browser/act.rs` re-reads the index, resolves strictly, checks state, scrolls, waits for a stable box across an animation frame and hit-tests the point. An activity counter in Schlub's isolated world brackets the checks; any change triggers a re-check. Immediately before input, a guard is armed in the isolated world:
   - capture listeners on `window` let a trusted input event through only if it reaches the target (or its label);
   - they also check that the target's own and surrounding text still match what the actionability check saw (`sig_js!`, the DOM counterpart of the context digest);
   - a mismatch at arming time means nothing was sent, so the action re-runs its checks;
   - a mismatch at event time stops the event before page handlers run, and the action fails with `stale_ref` in phase `dispatch`.

   This closes the window between the last check and the event that recycled rows and late re-renders would otherwise use. Because input was sent, a blocked event is reported with effect `unknown`, never `none`, and the action is not repeated. A modal dialog that covers the target for more than one second is reported as `occluded` with its ref instead of being waited out.
6. **Events outside the queue.** `events` reads a 1,024-entry ring of navigation, document, focus, dialog, change and loss events. It long-polls without holding the session's operation slot, so a waiting reader never blocks actions. A cursor older than the ring reports `gap: true`.
7. **Compact MCP schemas.** Fourteen action kinds and a nested predicate language took the tool list to 55 KB in the full schema. The MCP tool list now uses a compact projection: first-sentence descriptions, no numeric bounds and plain `to` objects. The full schema stays available through `describe` and `schlub schema`, and the parser enforces every bound. The list is 10 tools and 14.5 KB. The S2 budget test moved from 12 to 16 KiB ([D10](D10-contract-and-adapters.md)).

## Alternatives considered

- **Maintained AX tree via `Accessibility.nodesUpdated`/DOM mutation subscriptions.** It would save one tree read per observation on large pages. It would also need its own invalidation rules for every source of change: layout-only, style, shadow and AX-computed name changes. A missed event would produce a wrong delta that looks right. Rejected for S3; the on-demand read costs 5–40 ms on the fixture pages and is bounded. Revisit at S7 with large-page measurements.
- **DOMSnapshot as the primary source.** It gives layout and paint order cheaply but no computed roles or names. Kept for later visual work, not identity.
- **Ref identity by backend node only.** Simpler, and wrong for recycled rows: the same button node keeps its identity while its row changes items. The mutation run would act on the wrong item.
- **Context as the nearest differing ancestor's whole text.** The first implementation. It identified rows well but included every node's own subtree, so any change inside a list or region retired that container's ref and failed scoped deltas. Replaced by the sibling-based context above.
- **Guard by global DOM quiet.** Refusing input whenever anything on the page changed between the check and dispatch was considered. It fails constantly on pages with clocks, tickers or long polling, which are common. The context check is local to the target.

## Consequences and limits

- Each observation and each actionability pass reads the whole tree. Pages near the 16 MiB protocol frame limit will fail to observe. A scoped DOM read for very large pages is S7 work.
- The surrounding-text fingerprint can retire a ref when nearby text changes for unrelated reasons (a counter inside the same row). That surfaces as `stale_ref` with a recovery hint, never as a wrong action. Semantic selectors re-resolve.
- The dispatch guard cannot stop page listeners that were registered on `window` in the capture phase before Schlub's. On such pages the guard still detects the mismatch and reports `stale_ref`, but a page handler may already have run. The outcome is then reported as uncertain, never as success.
- Keyboard input is guarded by focus identity only; the context check applies to pointer and touch input.
- A condition that is true only between two samples can be missed. It is reported as not met or unknown, never as met.
- CSS selectors do not pierce shadow roots; role, label and text selectors do.

## Evidence

- S3 gate report: [evidence/s3](../../evidence/s3/README.md).
- Browser tests: `tests/s3_loop.rs`; fixture contract: [fixtures-s3.md](../fixtures-s3.md).

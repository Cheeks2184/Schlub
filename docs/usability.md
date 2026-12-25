# Agent usability and efficiency pass

Assigned with the pre-S6 approval (2026-12-24, item 3): a dedicated pass on its own branch, `t3/schlub-usability`, from main `62a94b5`. It is **not merged**: it is pushed for the owner's review, and S6 has not started. The pass takes the view of an agent that meets Schlub for the first time. It aims to make correct use, reading results and recovery as cheap as possible, preferring changes that remove a chance to go wrong over longer instructions.

Held fixed throughout:

- The difference between input delivered, page activity seen and an effect verified.
- No certainty is made up, and no retry is encouraged to raise a score.
- `write-delta` and `scoped-reads` stay off. The tool interface stays compact, local and independent of any agent framework.

The held-out evaluation that judges this pass is described [below](#held-out-evaluation).

## What the evidence showed

The sources are the pre-S6 development benchmark (runs 4 and 5, 1,000 sessions in all, [evidence](../evidence/pre-s6/README.md)) and its transcripts. They were read turn by turn for each question in the assignment.

### 43 of 100 successful sessions "reported failure"

In run 5, the server ledger showed the requested write had happened exactly in 94 passing sessions that ended `RESULT: failed`: 43 on the optimization branch and 51 on S5 main. By cause:

| Cause | Sessions | What happened |
| --- | --- | --- |
| Silent page, `outcome_unknown` write | 34 | The page never shows the result by design (T6, T8). The write landed once. Schlub said "report it as unconfirmed" |
| Silent page, write `dispatched` without an expectation | 32 | Same pages; the agent read the page once, saw nothing, said "failed" |
| Visible variant, status read but row still listed | 9 | The L2 and L4 visible variants omit `remove=1`, so a deleted row stays on the page next to its success message |
| Visible variant, status never read | 18 | The agent did not read the page after an unconfirmed write |

The grader and classifier were correct. The main cause was the benchmark's binary vocabulary: `RESULT: done` or `RESULT: failed`, with nothing for "sent, not confirmed". An agent that followed Schlub's advice had no honest way to say "unconfirmed" except "failed". All 72 `outcome_unknown` sessions had landed exactly one write. Playwright MCP agents on the same pages cited the POST's 204 status (from its network list) and said "done".

**Not a defect to fix in Schlub:** reporting an unconfirmed write as unconfirmed is the intended behaviour. Schlub cannot see the server, and a 204 does not prove the write (the S4a `network-hints` experiment records why it stays off). What changed:

- the wording, so that "unconfirmed" is never read as "failed";
- the held-out suite, which allows a third report and grades each report against what actually happened.

### Request status used 4 times in 1,000 sessions

After all 73 uncertain results in run 5, the agents read the page; none retried and none called `schlub_request`. Status would not have helped: a receipt repeats the answer the agent already holds and carries no new evidence about the page. No benchmark session lost its transport, which is the case status exists for. **Low use is correct.** The tool description now says when it helps ("a request whose answer never arrived"). The `next: inspect_receipt` label stays as a documented contract (D10, [optimization](optimization.md#choices-and-alternatives)). The message and `detail.check` carry the actionable step.

### Invented revisions and `stale_view` refusals

112 of 119 `stale_view` refusals were revisions never issued in the session. 106 were in an action's `expect: changedSince` (mostly `r1`) and 6 in `wait`. In every case, the agent had seen no revision. It had read the page only with `find`, which issues none, or its whole-page read was refused as too large. The compact schema described `revision` with no words at all, and the refusal said "never issued or too old", which did not say where revisions come from.

### Ordinary pages and virtual lists cost more

The branch's extra tokens on ordinary pages came from extra requests, not larger answers:

- **T1, the virtual list.** Branch sessions clicked Delete with `expect: hidden` on the row's own ref. The list reuses the row's element for the next item, so the ref changed meaning. The condition was undecidable, and 4 of 5 sessions answered `outcome_unknown` and spent a read finding out what happened.
- **Scroll-to-find.** Large-page sessions averaged 5.6 finds: find, `scrollTo`, find again to get refs inside the row that was found, act. The `scrollTo` answer named only the list item (with an empty name), so a second find was always needed.
- **Silent pages.** `changedSince` expectations wait the full 10 s step deadline on a page that never changes (T6, T8). This is correct but slow; see [limits](#considered-and-not-built).
- **Envelope keys** are 40–50% of an action answer's bytes but about 0.3% of session tokens.

### A defect found on the way: generated request IDs could collide

A tool call without an `id` gets one made up by the MCP adapter (`mcp-1`, `mcp-2`, …). Agents copy the pattern and choose `mcp-N` themselves. The adapter's counter did not check the ledger:

- When the server's next made-up ID matched one an agent had used for a **different** request, the new request was refused as `id_conflict`. That happened 14 times in run 5, and 36 of 38 conflicts across all runs were this.
- When it matched one used for an **identical** request, the new request was answered with the earlier request's recorded result and **never ran**, with only a `replayed` warning. The regression test found this second case, which no benchmark task exercised.

## Changes

Each change has a regression test that fails without it.

| Change | Before | After | Test |
| --- | --- | --- | --- |
| **Made-up IDs skip used ones** (`adapter/mcp.rs`, `Controller::id_used`) | The made-up `mcp-N` could equal an ID the caller chose: refused, or silently replayed | The counter skips every ID the ledger holds | `s2_compat::made_up_ids_never_collide_with_chosen_ones` (fails on main: the second call replays the first's answer) |
| **`id_conflict` names the earlier request** (`ledger.rs`, `controller.rs`) | "This ID was already used for a different request…" | "The ID "x" was already used for an earlier navigate request in this session. Nothing was sent for this one. Send it again with a new ID." A conflict with a request still running also points to `request status` | Same test, golden `id_conflict.json` |
| **Where revisions come from** (`view::unknown_revision`, `observe::stale_view`, schema) | "Revision r1 is not available (never issued or too old)." Compact schema: `revision` undescribed | A revision never issued: "…never issued on this tab. Revisions come only from observe answers (semantic or structure view); find answers have none. To check what an action did, expect what should change instead, such as textEquals, visible or hidden on a target." An evicted one: "too old". Schema: "From an observe answer; find has none." | `large_pages::a_part_revision_is_compared_in_its_part` (message), `s3_loop::stale_bases_refs_and_scopes_fail_explicitly` |
| **What a re-purposed ref holds now** (`predicate::find`) | A ref whose element now holds another item: undecidable, with a hint to name the item by text | Still undecidable, and the answer stays `outcome_unknown`: an element holding other text does not prove the item went away, because a row whose status text changed changes meaning too. `detail.observed` now says what the element holds (`nowHolds`: role, name, item text, as page content), so the likely outcome is readable without another request | `large_pages::an_empty_find_names_the_panels_that_scroll` |
| **Scroll-to-find shows what it found** (`act.rs`, `data.found`) | `data.target` only (often an unnamed list item) | `data.found`: a scoped semantic view of the found element, with text, refs and a revision, at most 24 records and 4 KiB | Same test |
| **Unconfirmed is not failed** (`act::unmet`, MCP instructions) | "…report the result as unconfirmed if nothing on the page shows it." | "…Read detail.observed and send the observe in detail.check. If nothing there shows the result, report the action as sent but unconfirmed, not as failed." The instructions say the same | `s4a_recovery::preparation_never_verifies_an_action` |
| **When request status helps** (`registry.rs`) | "Check or cancel an earlier request by its ID, or list recent requests and their effects." | "Check or cancel a request whose answer never arrived (timeout, lost connection), or list recent ones." | Tool list test |

**Tool list size.** The pre-S6 list was 16,382 bytes with the file group, 2 bytes under its 16 KiB budget. The new words cost about 250 bytes. Shorter `id` and `tab` descriptions, which are repeated on every tool, pay for them: 16,319 bytes with the file group, 14,914 without.

## Considered and not built

- **Treat a re-purposed ref as gone** (so `expect: hidden` on a deleted row's ref verifies). Rejected: the same signal (the element's item text changed) appears when a row's status changes while the row stays on the page. Verifying `hidden` then would be a false verification. The answer reports what the element holds instead.
- **Stop waiting early on a quiet page.** Rejected for now: Schlub does not track network requests in flight (request policy is applied at the request stage only), so a quiet DOM cannot tell "nothing will happen" from "the save is still in flight". Cutting the wait would turn slow saves into false `outcome_unknown`s or, worse, missed results. Kept as a known cost on silent pages.
- **Make `changedSince` succeed more easily.** Rejected: it is weak verification (any change counts), and the refusals were invented revisions, not too-strict comparison.
- **Compact the answer envelope.** Rejected: about 0.3% of session tokens, and it breaks the MCP golden results and existing clients.
- **Rename `next` labels.** Kept, as in the pre-S6 pass: they are a documented contract.
- **A resend guard** (refuse a second identical write to an element whose first write is unconfirmed). Not built: runs 4 and 5 had no repeated writes on any Schlub arm, so there is nothing for it to prevent in the development evidence. It is recommended again only if the held-out run shows resends.
- **Network hints by default.** Kept off, as decided in S4a: a request or its status never proves an application effect, and the route classes still need a privacy review on real sites.

## Held-out evaluation

The held-out suite was designed by an independent agent. It wrote outside this repository, at the same time as the pass, without reading Schlub's source or design documents. Its tasks, pages and wording were not seen by the implementation before evaluation. The harness loads it only with `bench/agent/run.mjs --heldout DIR`, after checking its sealed manifest ([bench README](../bench/README.md#held-out-suite)).

Results: see [evidence/usability](../evidence/usability/README.md).

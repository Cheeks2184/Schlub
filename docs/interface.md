# Agent interface proposal · v1 draft

One typed operation registry drives CLI parsing, library methods, wire schemas, MCP projection, help, policy checks and examples. This is a design contract for future implementation. For working operations use the [S3 subset](#s3-implemented-subset) and its predecessors. The draft below proposes extensions. Unavailable-operation metadata follows the approved roadmap since S4a: tabs and dialogs are planned for S4b, files for S4c, and `record` is not planned for v1 ([D15](decisions/D15-product-scope.md)). Stages implement subsets and advertise only working capabilities.

## Calls and results

The `schlub stdio` subprocess uses newline-delimited JSON-RPC 2.0, one request per line. Use method `schlub.call` with the object below as `params`. The CLI job receives that object directly. The Rust client builds it from a `Call`. The adapter limits each frame before parsing. MCP uses its own negotiated framing and tool projection. A JSON-RPC correlation ID is distinct from the operation ID. A malformed envelope is a protocol error. A valid call returns one typed result, even if an action failed.

```json
{
  "v": 1, "id": "job7.step2", "op": "act", "session": "s1", "tab": "t1",
  "timeoutMs": 8000,
  "args": {
    "kind": "click", "target": {"ref": "e7"},
    "expect": {"kind": "visible", "target": {"role": "heading", "name": "Saved"}},
    "return": "delta", "since": "r12"
  }
}
```

```json
{
  "v": 1, "id": "job7.step2", "ok": true, "session": "s1", "tab": "t1",
  "document": "d3", "revision": "r13", "seq": 42,
  "effect": "verified", "evidence": {"kind": "visible", "before": false, "after": true},
  "data": {"source": "untrusted_page", "base": "r12", "added": [{"ref": "e9", "role": "heading", "name": "Saved"}], "removed": ["e7"], "changed": [], "moved": []},
  "truncated": false, "elapsedMs": 184
}
```

Illustrative values only. “Verified” here means the heading became visible. It does not establish server-side persistence.

- Require `v`, `id`, `op` and a closed `args` object. IDs are caller-chosen ASCII strings, 1–64 characters from letters, digits, dot, underscore and hyphen. Scope them to one client lifetime, including across session close and reopen. Reusing an ID with different arguments is a conflict. Identical repeats return the in-flight status or retained receipt without dispatch. Retain compact receipts after result eviction and refuse new IDs at capacity. Never infer that a new session can replay prior work safely.
- Accept omitted handles only when unambiguous. Bind implicit scope at admission and refuse changed scope at dispatch. With multiple targets require an explicit tab for page operations. No global active tab. A frame defaults to the top document for locators. Refs carry their frame. A supplied conflicting scope fails. Optional `ifRevision` demands a matching refreshed checkpoint. An image-derived point requires its source capture and transform. Handle strings are opaque and principal-bound.
- Proposed defaults are 10 s per call, 30 s for navigation, 60 s maximum job, 256 KiB request, 64 KiB inline JSON result excluding negotiated images, 8 KiB default observation and 100 nodes. Operator caps override requests. Measure UTF-8 bytes, never cut a JSON object or Unicode scalar. Include coverage, omission counts where known, `truncated` and a cursor scoped to a frozen view. If even one item cannot fit, return `budget_exceeded` with narrowing advice. Artifact bytes have separate limits.
- Require `v,id,ok,effect,elapsedMs` and either `data` or `error`. Include relevant scope, sequence and revision when known. `effect` is `none`, `dispatched`, `verified`, `partial` or `unknown`. A requested expectation that failed makes `ok:false`. A click without expectation may succeed as dispatched. Report the evidence type, never claim business success from a toast. Include warnings for incomplete coverage. Treat all site strings, filenames, URLs and pixels as untrusted.
- Strictly validate inputs, discriminators, finite coordinates, bounds and enum cases before work. Reject duplicate JSON keys, unknown input fields and conflicting selectors. Clients tolerate new optional result fields. Unknown major versions fail with supported versions. Schema changes require conformance fixtures and migration notes.

## Operation registry

Notation below uses `?` for optional fields, `|` for alternatives and brackets for arrays. A discriminator selects one closed variant. Defaults are conservative. Each row needs an actual schema, examples, grants, errors and limits before exposure.

| Operation | Arguments and behavior | Main output |
| --- | --- | --- |
| `describe` | `op?, group?` · version, supported operations, grants, limits, capability flags, optional focused schema | Ordered catalog, schema revision and feature reasons |
| `session` | `kind:open\|info\|close`, optional initial viewport | Disposable session and blank tab on open. Closing revokes child handles |
| `tab` | `kind:list\|new\|focus\|close\|frames\|windows`, `window?`, `newWindow?` | Handles, opener, sanitized origin, focus and frame tree. New opens blank |
| `navigate` | `kind:go\|back\|forward\|reload\|stop`, `url` only for go, `until?` defaults to DOM content loaded | Document, final permitted location, redirect summary, HTTP status when known, same-document flag |
| `observe` | `view:semantic\|structure\|text\|delta`, `scope?, interactive?, depth?, maxBytes?, maxNodes?, since?, cursor?` | Ordered records or diff. Default to semantic with actionable controls and relevant context. Delta needs a compatible base |
| `act` | One input variant below, optional `expect?, return:none\|summary\|delta, since?` | Dispatch, evidence, change summary, new tabs or blocking event. Default summary |
| `wait` | `until:predicate, stableMs?` | Matched evidence and elapsed time. On expiry last safe observed state |
| `extract` | `rows:selector, fields:[field], limit?, cursor?` | Ordered values, per-field provenance, nulls and issues |
| `batch` | `steps:[step], return:last\|summary\|all` | Per-step status, first failure, applied prefix, bounded evidence and next safe action |
| `events` | `after:seq, types?, limit?, waitMs?` | Ordered page of changes or gap, next sequence and current revision |
| `dialog` | `kind:info\|accept\|dismiss, dialog, text?` · text only for ordinary prompts | Resolved or pending dialog, affected tab, interrupted request status |
| `file` | `kind:upload\|downloads\|cancel\|collect\|printPdf\|readPdf`, typed handles per mode | Transfer state, sanitized metadata, artifact or page-indexed text with gaps. S4c: [implemented](#s4c-implemented-subset) except `readPdf` (engine coverage) |
| `capture` | `kind:viewport\|page\|region\|element`, geometry or target, `format?, scale?, annotate?, since?` | Immutable image or changed tiles and geometry map |
| `inspect` | `kind:layout\|styles\|compare\|viewport\|diagnostics`, target, artifact pair or one viewport by mode | Bounded properties, applied settings, differences, crops or counts |
| `artifact` | `kind:read\|release, handle, offset?, length?` | Authorized bounded chunk, type and EOF, or deletion receipt |
| `human` | `kind:request\|status\|cancel`, request with `purpose:export\|login\|challenge\|takeover` and optional target, otherwise `ticket` | Non-authorizing handle and coarse state. Only supported purposes are advertised |
| `request` | `kind:status\|cancel\|recent`, request ID for status or cancel | Safe receipt or pending state. Cancellation cannot undo effects |

For [S9 delegation](intervention.md#delegation-after-sign-in), a persistent client must negotiate support for a new authorization generation. Status separates the private step from current access. Only active access admits fresh scoped calls. Discard old handles and queued steps. The host or operator can terminate access independently. A caller can cancel its own work. No agent method signs in, grants, renews or imports a session.

Separate operator launch policy, file grants and [private decisions](intervention.md) from the agent channel. No raw CDP, JS evaluation, cookie access, shell, arbitrary paths, network bodies, recording or secret return types. File transfer handles in S4 support approved collection ([S4c](#s4c-implemented-subset)). General chunked artifact reads arrive with S6. PDF reading depends on demonstrated engine coverage, which Chrome does not provide ([coverage](s4c.md#pdf-coverage)).

## Selectors, inputs and conditions

Keep S3 `within` and `hasText` refinements where supported. The base selector is exactly one of `{ref}`, `{role,name?,frame?}`, `{label,frame?}`, `{text,frame?}` or restricted `{css,frame?}` for developer scopes. Normalize whitespace and use exact case-sensitive matching by default. Child selectors are relative to scope. Ambiguity returns a bounded list with frame and context. Refs are stable under the [identity rules](architecture.md#identity-and-targeting). A point is `{capture,x,y}` in image pixels, mapped to viewport CSS coordinates only after freshness and hit checks. Mark coordinate-only actions lower assurance and disable them for protected decisions.

| `act.kind` | Required intent and checks |
| --- | --- |
| `click`, `doubleClick`, `hover`, `focus`, `tap` | Target, or current point where meaningful. Button and modifiers optional for pointer. Double click is one explicit sequence. |
| `fill`, `type`, `clear` | Editable target, non-secret text for fill/type. Replace versus key sequence is explicit. Check resulting state. Support Unicode, textareas, contenteditable and controlled inputs. Report reformatted or rejected input. |
| `check`, `select` | Target plus desired boolean or array of exact option values. Verify selected state, respect disabled options, radio semantics and multi-select. |
| `key`, `pointer` | Named key/chord or bounded down, move and up sequence with modifiers, button and point. Check focused target for key input. Release stuck state on interruption. No OS shortcuts. |
| `scroll`, `drag` | Target or viewport and CSS deltas or reveal alignment. Drag uses source and destination, bounded movement, auto-scroll and postcondition. Report unsupported custom drops. |

File upload uses `target` plus preapproved opaque `imports`. Downloads require an explicit grant, a transfer handle, byte limit and completed state before collection. Print uses a bounded page range and paper settings. Reading an existing PDF uses an authorized document handle and page range. A scanned or inaccessible page returns a coverage gap or permitted rendered crop. No implicit OCR or silent download.

Predicates include `visible`, `hidden`, `enabled`, `checked`, `textEquals`, `count`, `urlMatches` (parsed origin and path prefix), `documentReady`, `newTab`, `dialog`, `downloadComplete` and `changedSince`. Use exact typed operands, bounded `all` or `any` to depth two and eight leaves. No general regex or script. Missing frames and denied content are unknown, never proof of absence. A wait ends on match, cancellation, invalidation or deadline.

Extraction fields have `key`, relative `selector?`, `read:text|href|checked|selected|accessibleName`, `type:string|url|integer|boolean` and `required?`. Resolve permitted links against document base. Reject invalid conversions instead of guessing units or locale. Missing optional fields yield null plus reason. Missing required fields mark the row invalid. Preserve row order and ref provenance. No recursive crawling, navigation or implicit pagination. A cursor continues the same frozen page.

## Bounded workflows

A one-shot `run` accepts a batch with implicit fresh session and blank tab, closes on completion and returns only inline results unless export was explicitly authorized. An interactive batch obeys the same unambiguous scope rule and stops at a handoff. Each step has `op,args,when?`. Allow navigate, observe, act, wait and extract. Predicates are evaluated at the step boundary. False skips, unknown stops. Disallow nested batches, jumps, arbitrary interpolation and privilege changes. Validate every step before starting, then recheck grants before each effect. Proposed maximum 16 steps within one deadline. A batch is neither atomic nor rollback-capable.

```json
{
  "v": 1, "id": "fixture1", "op": "batch",
  "args": {
    "return": "last",
    "steps": [
      {"op": "navigate", "args": {"kind": "go", "url": "http://127.0.0.1:8400/form"}},
      {"op": "act", "args": {"kind": "fill", "target": {"label": "City"}, "text": "Leeds"}},
      {"op": "act", "args": {"kind": "click", "target": {"role": "button", "name": "Save"}, "expect": {"kind": "visible", "target": {"role": "heading", "name": "Saved"}}}},
      {"op": "observe", "args": {"view": "text", "maxBytes": 1024}}
    ]
  }
}
```

The fixture origin needs an explicit local test grant. S1 supports just this straight-line subset. In an interactive session prefer `observe` → `act` with a specific expectation when observable and a delta when useful → scoped follow-up only if evidence is insufficient. Use `events` for bounded long polling. Event classes include navigation, target, frame, focus, changed, dialog, transfer, human, crash and gap. Consumers resume by sequence, deduplicate, and refresh on gaps. No unsolicited full snapshots.

## Recovery contract

```json
{
  "v": 1, "id": "save3", "ok": false, "effect": "unknown", "elapsedMs": 8000,
  "error": {"code": "outcome_unknown", "phase": "verify", "retryable": false, "next": "inspect_receipt", "message": "The click was sent. Check the order history before trying again."}
}
```

| Codes | Caller response |
| --- | --- |
| `invalid_request`, `unsupported`, `budget_exceeded` | Read the focused schema, request a narrower view or choose an advertised feature. |
| `stale_ref`, `stale_view`, `ambiguous`, `not_found`, `occluded` | Read a fresh neighborhood or crop. Resolve ambiguity explicitly. |
| `deadline`, `busy`, `cancelled` | Respect remaining budget and optional `retryAfterMs`. Retry only if explicitly safe and effect-free. |
| `dialog_pending`, `human_required`, `denied` | Resolve an allowed dialog, request a trusted handoff or stop. No permission probing loop. |
| `session_lost`, `outcome_unknown`, `partial`, `id_conflict` | Inspect the receipt and external state. Never resend the applied prefix or assume failure meant no effect. |
| `engine_missing`, `sandbox_unavailable`, `engine_incompatible`, `internal` | Operator remedy via doctor or safe incident ID. Never include raw protocol errors. |

## S1 implemented subset

`schlub run --json --allow-origin ORIGIN [--allow-origin ORIGIN ...] [--engine PATH]` implements only what the S1 fixture task needs. Every other field from this proposal is recognized and refused with `unsupported` before a browser starts, rather than silently ignored. Unknown fields are `invalid_request`. The [guide](guide.md) shows a full run.

| Part | S1 behavior |
| --- | --- |
| Envelope | `v: 1`, `id`, `op: "batch"`, optional `timeoutMs` (1–60,000, default 60,000). `session`, `tab` and `ifRevision` are `unsupported`. |
| Batch | `steps` (1–16), optional `return: "last" \| "summary"`. A step is `{op, args, timeoutMs?}`. Its timeout may not exceed the job's. `when` is `unsupported`. |
| `navigate` | `kind: "go"`, `url`, optional `until: "domContentLoaded" \| "load"`. The URL must be on a granted origin. It is checked before dispatch, and again for the committed page. |
| `observe` | `view: "text"` with `maxBytes` (64–32,768, default 8,192), or `view: "semantic"` with `maxBytes`, `maxNodes` (1–500, default 100) and `interactive: false` to include static text. Semantic records carry refs for interactive and context roles. They never include input values. |
| `act` | `kind: "click"` or `"fill"` (with `text`, at most 16 KiB), a `target` and an optional `expect`. Fill replaces the value with inserted text and reads it back. Password fields return `human_required`. |
| `wait` | `until` with a predicate. |
| Targets | Exactly one of `{ref}`, `{role, name?}` or `{label}`, resolved strictly in the top document. Names are whitespace-normalized exact matches. Refs (`e1`, `e2`, …) are issued by observations and actions in the same job. They are retired when the document changes, and a replaced element returns `stale_ref`. |
| Predicates | `visible` or `hidden` with a target. An expectation that was already true before the action is not evidence: the step reports `dispatched` with an `expectation_already_met` warning. |
| Result | The fields above, plus `data.steps` (per step: `index`, `op`, `ok`, `effect`, `elapsedMs`, `target` for actions, `evidence`, `error`) and `data.last` for `return: "last"`. Also `warnings`, `timings` (`launchMs`, `stepsMs`, `closeMs`) and `cleanup` (`graceful`, `killed`, `remaining`, `dataRemoved`). |

S1 adds two error codes to the recovery table. Callers should `observe` after `not_actionable`, for a target that can never take the action, such as filling a checkbox. They should `check_site` after `navigation_failed`, for a network-level load failure named by its Chromium net error. Each `error.next` is one of `read_schema`, `narrow_request`, `inspect_receipt`, `observe`, `check_state`, `resolve_dialog`, `list_tabs`, `focus_tab`, `stop`, `list_downloads`, `check_site`, `fix_environment` or `report`. The result schema's enum is built from the same source as each error's value (`ErrorCode::next_values`) and a test checks both ways; until S13 it omitted `resolve_dialog`, `list_tabs`, `focus_tab` and `list_downloads`.

Warnings are advisory and never change `ok`:

- `blocked_requests`: requests to other origins were refused during the job. Gives a count and up to 8 origins.
- `expectation_already_met`: see Predicates above.
- `value_changed`: the field holds a different value than the text sent.
- `result_truncated`: the result would exceed 64 KiB, so `data.last` was dropped.
- `cleanup_incomplete`: something survived cleanup.

## S2 implemented subset

S2 serves the same request and result types through four adapters, all built on one controller (`src/controller.rs`) and one operation registry (`src/protocol/registry.rs`). The registry is the single source for the CLI schema, the MCP tool list and `describe`, so they cannot drift apart. The rationale and measurements are in [D10](decisions/D10-contract-and-adapters.md).

| Adapter | Command | Lifetime | Framing |
| --- | --- | --- | --- |
| CLI | `schlub run --json` | One request, one browser | One request on stdin, one result on stdout, [exit codes](#adapter-conformance) |
| JSON-RPC | `schlub stdio` | One disposable session per process | NDJSON JSON-RPC 2.0, method `schlub.call`, params are the request |
| MCP | `schlub mcp` | One disposable session per process | MCP over stdio, tools `schlub_<op>` |
| Rust | `schlub::client::Client` | One `schlub stdio` child per client | Async `call`, typed helpers, drop-to-cancel |

**Operations.** All of them run on every adapter, except that `session` and `request` need a persistent lifetime and are `unsupported` under `run --json`.

| `op` | S2 behavior |
| --- | --- |
| `navigate`, `observe`, `act`, `wait` | The [S1 subset](#s1-implemented-subset), now usable as top-level requests. The first one opens the session. |
| `batch` | Unchanged from S1: up to 16 steps, stopping at the first failure. |
| `session` | `kind: "open" \| "info" \| "close"`. `info` reports `state`, `session`, `tab`, `operations`, the redacted URL and the browser's compatibility status. |
| `request` | `kind: "status"` with `requestId`: `pending` (with `cancelRequested`), `done` with the receipt, or `unknown`. `kind: "cancel"` with `requestId`. `kind: "recent"` with an optional `limit` (1–32, default 8). |
| `describe` | Without args: operations, limits, granted origins, lifetime, contract revision and the browser's compatibility assessment. With `op`: that operation's schema, defaults and examples. Never includes host paths. |

**Envelope.**

- `v: 1` is the only version. `describe` reports `contract.versions` and `contract.revision`. Any other `v` is `unsupported`.
- `session` and `tab` are optional. When given, they must match the live session (`s1`, `s2`, …) and `t1`. A stale session is `session_lost`; another mismatch is `invalid_request`.
- `timeoutMs` is 1–60,000. Defaults: 30 s for `navigate`, 10 s for other single operations, 60 s for `batch`.
- The contract is closed. Unknown members, duplicate keys and arrays anywhere except `steps` are `invalid_request`. Planned fields such as `ifRevision` and `when`, and planned operations, are `unsupported` before anything reaches the browser.
- Validation messages are plain text without parser positions, so identical mistakes give identical results.

**Ledger.** Each lifetime keeps a ledger of request IDs.

- An identical repeat of a finished request returns the recorded result with a `replayed` warning. Nothing is sent to the page.
- A different request under a used ID is `id_conflict`. A repeat of a running ID is `busy`. A refusal that ran (a target not found, a stale view, a deadline) keeps its ID, so a corrected request needs a new one. In a persistent lifetime, when the caller chose the ID, the refusal's message says so. A request refused at validation is not recorded and may be resent under the same ID.
- The ledger holds 4,096 IDs, with full results for the most recent 32 and a receipt for the rest. Past the budget, new IDs get `budget_exceeded`.
- Invalid requests, `describe` and `request` are not recorded.

**Cancellation and ending.** `request cancel`, MCP `notifications/cancelled`, dropping a Rust call future and a termination signal all stop work at its next safe point. The result reports what was applied, and nothing is undone. Closing stdin ends the lifetime after admitted requests finish; a signal cancels them instead.

**Warnings added in S2.**

- `replayed`: see the ledger.
- `engine_unverified`: the browser passed every capability check but its version has not been tested with this Schlub ([compatibility](compatibility.md)).

**Bounds.**

| Limit | Value |
| --- | --- |
| Request | 256 KiB (stdio frame 260 KiB, checked before parsing) |
| Result | 64 KiB; larger data is dropped with `result_truncated` |
| Operations waiting for the session | 16, then `busy` |
| Request IDs per lifetime | 4,096 |

**MCP specifics.**

- Revisions 2026-07-28 (discovery through `server/discover`, version in `_meta`) and 2025-11-25, 2025-06-18, 2025-03-26 and 2024-11-05 (`initialize`).
- Structured content from 2025-06-18 on, with a compact text copy for older clients.
- An outcome that is not `ok` is a tool result with `isError: true`. Malformed calls are protocol errors.
- When the caller omits `id`, Schlub generates `mcp-<n>` and reports it in the result, so receipts stay addressable.
- The tool list is 8 tools and 8,714 bytes compact, about 2,200 tokens ([comparison](comparison.md#tool-list-cost)).

## S3 implemented subset

S3 adds the observation and action loop on top of the [S2 contract](#s2-implemented-subset). Everything below works on every adapter. The [agent guide](agent-guide.md) shows how to use it, the [actionability matrix](actionability.md) lists what each action checks, and [D11](decisions/D11-observation-loop.md) records the design.

**Targets.** A target (also `scope`, `rows`, `to` and `within`) is exactly one of:

- `{ref}` from an earlier answer;
- `{role, name?, hasText?}`: a role, optionally with an exact accessible name and/or text that its visible text contains (`hasText` is the one substring match, for picking a row by its content);
- `{label}`, `{text}` (exact visible text) or `{css}` (at most 512 bytes; does not pierce shadow roots).

Any of them except `ref` may add `within` (another target, one level). Matching is exact after collapsing whitespace, in the top document, including open and closed shadow roots for the semantic kinds. Several matches are `ambiguous` with up to five candidates, each with its surrounding text. Refs are fingerprinted with role, name and surrounding text: a ref whose element was replaced, recycled for other data or whose document changed is `stale_ref`, never another element.

| `op` | S3 behavior |
| --- | --- |
| `observe` | `view: semantic \| structure \| text \| delta`. Record views take `scope`, `interactive` (false adds static text), `maxNodes` and `maxBytes`; `structure` adds landmarks, lists, tables and rows with `depth`. A panel whose content continues beyond its box is a record in every record view, with `scroll` listing the directions that hold more (`up`, `down`, `left`, `right`), because the accessibility tree alone cannot show that a virtual list has more rows. Each record view answer is a revision `rN`. `delta` takes `since: rN` and returns `removed`, `changed`, `added` (with final position `at`) and `moved` (with `at`), filtered like the base. `cursor: "rN+K"` alone continues a truncated view. |
| `act` | 14 kinds: `click`, `doubleClick`, `hover`, `focus`, `tap`, `fill`, `type`, `clear`, `check`, `select`, `key`, `pointer`, `scroll`, `drag` ([matrix](actionability.md)). Optional `expect` (a predicate) and `return: summary \| delta \| none` with optional `since`. `scroll` moves the target's nearest scrollable container (the page if none), as a wheel would; with `to` it scrolls until that target exists, and without a target it searches the page and then each scrolling panel, answering `not_found` before its deadline if the target never appears. |
| `wait` | `until` with a predicate, optional `stableMs` (the condition must hold that long, up to 10 s). |
| `extract` | `rows` (a target matching every row), `fields` (1–16) and `limit` (1–200, default 50). A field has `key`, optional `selector` (relative to the row), `column` (a table cell under the header with that name: exact, or else the one header equal to it ignoring letter case and surrounding spaces; a name no header has is reported once per field in `unmatched` with the table's header names when every row misses it, and as a per-row `no_column` issue otherwise), `nth` (0–99, with `selector`), `read: text \| href \| checked \| selected \| accessibleName` (default `text`), `type: string \| url \| integer \| boolean` and `required`. `cursor: "xN+K"` alone continues. The row that names a table's columns is not a data row unless every row matched is one; a footer or total row of `th` cells is data. |
| `batch` | Up to 16 steps of `navigate`, `observe`, `act`, `wait`, `extract`, each with an optional `when` predicate checked at the step boundary: true runs the step, false skips it, unknown stops the batch. `return: last \| summary \| all`. |
| `events` | `after` (a sequence number), optional `types` (`navigation`, `document`, `changed`, `focus`, `dialog`, `lost`, `gap`), `limit` (1–200) and `waitMs` (long poll, up to 30 s). Returns events, `next` and `gap: true` when older events were dropped. Runs beside other operations instead of queueing. |

**Predicates.** `visible`, `hidden`, `enabled`, `checked`, `textEquals`, `count` (with `equals`), `urlMatches` (origin and path prefix), `documentReady`, `dialog` and `changedSince` (a revision; true when that view changed, not counting focus moves), combined with `all`/`any` to depth two and eight leaves. `textEquals` on an editable field compares its current value; a password field is never compared (unknown). Each is true, false or unknown. An absent target is definitely not visible, and is neither enabled nor disabled, checked nor unchecked (`enabled` and `checked` are false for either value); an ambiguous one is unknown. A ref whose element left the page (removed, or its document replaced) stays absent on every later check, so `hidden` on it can hold for `stableMs`; a ref whose element changed meaning is unknown. A CSS `count` above 2,000 matches is a lower bound: it decides `min` and a smaller `max`, and is unknown otherwise. Unknown is never treated as false: an `expect` that is unknown is not evidence, a `when` that is unknown stops the batch.

**Fixed in S4a.** The [official analysis](../evidence/s3/bench/analysis-a151d8b.md) found two defects in S3: scrolling a control into view could satisfy `changedSince` before the input, and an unmet expectation dropped its reason and the value seen. Both are fixed; see [results added in S4a](#results-added-in-s4a).

**Results added in S3.**

- `data.revision`, `data.source: "untrusted_page"` and, when cut, `truncated` with a `cursor` on views and extractions.
- Action evidence: `{kind, before, after}` for expectations, `value` for fill and type when the field holds something else, `checked`, `selected`, `focus`, `scroll` and drag `mode`. `attempts` (more than 1) when an attempt was stopped before any input reached the page and the action was checked again ([guard](actionability.md#the-dispatch-guard)).
- Records in a view that share a role and name carry `in`: their row's text without its controls' names, or their section's heading.
- `status`, `alert` and `tooltip` records without a name carry their visible text as `text`, so a message such as "Saved" is part of the semantic view and of its deltas.
- Current-page addresses in results are origin and path only. A withheld query or fragment shows as `?…` or `#…`. Until S5, explicitly extracted links kept their query strings and fragments; since [S5](#s5-implemented-subset) they follow the same rule.
- `data.dialog: true` when a dialog is open after the action.

**Error codes now in use.** `stale_view` (an evicted, never issued, other-document or differently scoped base or cursor, a scope that is gone, or a delta whose new view would be incomplete), `occluded` (with `detail.occludedBy`), `ambiguous` (with `error.candidates`: ref, role, name and surrounding text of up to five matches) and `outcome_unknown` (an action was sent and its expectation did not become true). S3 errors name their `phase`: `resolve`, `actionability`, `dispatch`, `verify`, `when`, `observe`, `wait`, `extract` or `events` (S1 and S2 phases such as `launch`, `navigate` and `queue` are unchanged).

**Warnings added in S3.**

- `expectation_unchecked`: the expectation was unknown before the action, so it proves nothing.
- `target_replaced`: a scroll reached its item, but the page then drew it again and it could not be read, so the target has no `ref`.
- `page_busy`: the answer waited for the page to settle and it was still changing (see [settling](actionability.md#settling): a verified action answers without waiting, and the next operation settles first).
- `view_unavailable`: the action ran but the requested delta could not be produced; the detail says why.

**Bounds.**

| Limit | Value |
| --- | --- |
| Stored revisions per session | 16 of the caller's (older bases are `stale_view`), plus up to 2 more for views Schlub stores on its own (`data.found`), which never evict the caller's |
| Event ring | 1,024 events |
| Extraction matches per request | 2,000 rows |
| Pointer steps / select values / key chord | 32 / 32 / 64 bytes |
| Field value in a record / listed options | 100 bytes / 20 options of 60 bytes |
| Observed value in an unmet expectation | 256 bytes, 8 notes |
| One browser answer | 16 MiB (larger: `budget_exceeded`, the session continues) |
| Request a page sends | No limit of Schlub's own (tested up to 60 MB). The body is never kept or returned. While Chrome prepares a very large one, other answers wait |
| Text for `type` | 2 KiB |
| Scroll-to-find | 100 steps |

### Results added in S4a

No error code, effect or default changed: an action whose expectation never came true is still `outcome_unknown` with effect `unknown` (the [D10 review](decisions/D10-contract-and-adapters.md#s4a-review-delivery-and-unmet-expectations) explains why no `expectation_unmet` code was added). What changed is what the answer says.

- **Verification starts at the input.** The expectation is sampled immediately before the input, after any scrolling or focusing the action did to reach its target, and `changedSince` is compared with that sample. Preparation never verifies an action; explicit `scroll` actions are still verified by what they move.
- **Unmet expectations explain themselves.** `error.detail` on `outcome_unknown` (and on a `deadline` in phase `verify`) carries `delivered` (true when the dispatch guard saw the input arrive at its target; false or absent when only the send is certain), `condition`, `last` (`"true"`, `"false"` or `"unknown"`), `reason` for unknown, `observed` (per leaf: what was found, `text` for `textEquals`, `sameIgnoringFormatting`, `changedAfterInput` for `changedSince`, at most 8 notes, values at most 256 bytes and marked `source: "untrusted_page"`), `waitedMs`, `pageLoading`, `target` and `action` (the action's own read-back: the field `value`, `matches`, `reformatted`). The message names the case: input reached its target, input sent but arrival not certain, or the page still loading. Protected fields never contribute a value.
- **Conditions that can never be decided stop at once.** A `ref` that was retired (its element replaced or recycled for other data) or never issued, or a `changedSince` revision that is gone or was too large to keep, answers within one sample with `detail.permanent: true` and the reason, instead of waiting out the deadline. An ambiguous target, or one still loading, keeps its deadline because it can still resolve.
- **Field values in views.** Semantic and structure records of `textbox`, `searchbox`, `combobox`, `spinbutton` and `slider` carry `value` (at most 100 bytes, `…` when cut). A collapsed `combobox` (a native select) carries `options` (at most 20 names of at most 60 bytes, then `moreOptions: N`), and its option records are left out: they cannot be clicked while the list is closed, so `select` is the way to choose. A protected field (a password input; `autocomplete` naming a password, one-time code or card number; masked text; or a name, id, label or placeholder mentioning a password, passcode, PIN, one-time or security code, social security number, secret or token) carries `protected: true` and never its value, here or in any evidence, error, batch result or replay.
- **Pages too large to read whole.** A browser answer above 16 MiB fails only that call (it used to end the session). An observation of such a page answers `budget_exceeded` with `detail.reason: "page_too_large"`, `limitBytes` and up to 8 suggested `scopes` (labelled landmarks). Observing with a `scope` that names one element (by role and name, css or a ref), or giving a target `within` such an element, then reads just that part: its refs remember the part and keep working. Uniqueness is still counted over the whole document, so a target that matches many elements is `ambiguous` (`12000 elements match`) and never guessed from the part. A target or expectation that is not confined to the part is refused with `budget_exceeded` and effect `none`; when it is the action's `expect` that needs the whole page, the message says that nothing was sent and the action has not happened, and carries `detail.in: "expect"`. A target sought `within` a heading (which holds only its own text) answers `not_found` with the matching elements in the section that heading names as `candidates` (`detail.under: "heading"`), once the page is quiet; nothing is resolved until the caller picks a ref. A part that is itself too large answers `budget_exceeded` with `reason: "scope_too_large"`. The refusal is remembered for the document, so later calls answer at once, until the page shrinks below three quarters of its size at the refusal. A read cut at 50,000 accessibility nodes counts as too large, so no target is resolved from a cut read. If an action makes the page too large to check its expectation, the answer is still `outcome_unknown` (effect `unknown`, `detail.unreadable: true`) with the do-not-repeat message, never a plain `budget_exceeded`. Names are compared after collapsing whitespace both in whole-page reads and in whole-document counts, so `"Billing "` and `"Billing"` are the same name everywhere.
- **Instructions.** The MCP server's `instructions` (under 1 KiB) state the loop, the effects and the rule never to resend an unconfirmed write.

**Experiments.** Operator-only switches change answers for measurement: `--experiment write-delta`, `network-hints` and `scoped-reads` ([S4a](s4a.md#experiments)) are off by default, and `no-quiet-stop` and `no-single-copy` turn off an [S13 default](#s13-correctness-changes). They are refused when misspelled, reported by `session info` as `experiments`, and not part of the contract.

**MCP.** The tool list is 10 tools and about 14.5 KB in a compact projection of the schema; numeric bounds and long descriptions stay in `describe` and `schlub schema` and are enforced by the parser ([D10](decisions/D10-contract-and-adapters.md)).

### S13 correctness changes

[Record](s13.md#correctness-changes). Schema revision `2026-12-28.s13-correctness`. No argument, error code or effect was added or changed.

- **Views say what they leave out of a comparison.** A record view holds controls, headings and status regions, and with `interactive: false` more, but never all of the page's text. So every `delta`, and every unmet `changedSince`, carries a `note` that says what was compared and names the text view. `unchanged: true` means only that those records are the same. No answer says that the page showed nothing. `changed` on an unconfirmed action is separate: it counts changes to the document itself up to the moment of the answer, so `false` does not rule out a later one.
- **A target that is not there stops early.** When no element has matched and nothing has been sent, the wait ends once the page has had no document change and none of its own requests in flight for 2 seconds, instead of at the deadline. The answer is the same `not_found` with effect `none`, and the message says how long it waited and why. An expectation after input always keeps its full deadline, and so does a target sought in a frame that runs in another process, whose requests Schlub does not see. Three cases can look quiet and are not: a control added by a timer longer than 2 seconds with no activity before it, one added when a long-lived stream (a WebSocket or EventSource) speaks, and one the page adds in answer to a frame from another site. Repeat the call there, or use `wait`, which keeps its deadline. If the page starts more requests at once than Schlub can follow, or one larger than 16 MiB (a `data:` URL carries all of its data), nothing is stopped early for the rest of the session. Turn the stop off with `--experiment no-quiet-stop`.
- **Similar elements.** That `not_found` may carry up to five `candidates` with `detail.similar: true`: the same words in another case or spacing, the same name on another kind of control, or a name that contains the wanted words. When it is the target's `within` that matched nothing, the candidates are places like it, with `detail.in: "within"`. They are suggestions. None was used, and none is ever acted on without the caller sending its ref.
- **The text view keeps checkbox state.** A table cell's checkbox, radio or switch reads `[x]`, `[ ]` or `[-]`, which `innerText` leaves blank, on rows Schlub can place without doubt (rendered, two or more cells, a line that occurs once). Other rows are left as they were.
- **Refusals say what did not run.** In a batch, a failed step's message speaks of that step, and when an earlier step already acted on the page it says so first, because sending the whole batch again would repeat that step. A step whose `when` could not be read says that the step did not run, with `detail.in: "when"`.
- **Extraction knows header rows.** A column is looked for in every header row whose cells line up with the row, so the lower names of a two-level header work. The title of a group of rows (one `th` across the table) is data. On a page too large to read whole, a row read on its own is never taken for a header.
- **Extraction reads checkbox cells.** A `column` whose cell holds no text and nothing but one checkbox, radio or switch gives its checked state: `true`/`false` for a boolean field, `"true"`/`"false"` for a string, and a `mixed` issue for a mixed box. Integer and URL fields, cells with text, with several controls or with a named image, and controls inside frames read as before.
- **Scroll-to-find answers with a current ref.** On a list that recycles its rows, the item is read again after it settles, so `data.target` names the row as it is now. If it cannot be read again, `data.target` has no `ref`, and the warning `target_replaced` says to observe first.
- **One copy of each MCP result.** The result is JSON text in `content`, without a second copy in `structuredContent`. No tool declares an `outputSchema`. For a client that reads only `structuredContent`, start Schlub with `--experiment no-single-copy`.

## S4b implemented subset

S4b adds several tabs, windows, frames, dialogs and history on top of S4a. Every adapter supports it. The design, transition table and measurements are in [S4b](s4b.md). The foreground rules extend [D14](decisions/D14-foreground-focus.md).

**Tabs in the envelope.** `tab` names any tab of the session (`t1`, `t2`, …). With exactly one open tab it may be omitted. With more, a page operation without `tab` is `ambiguous`, with the open tabs as candidates. Work never moves to another tab by itself. Reading a background tab (`observe`, `extract`, `events`) is allowed. Input to it is `foreground_required`, with effect `none`, before anything is sent.

| `op` | S4b behavior |
| --- | --- |
| `tab` | `kind: "list"`: `tabs` (each with `tab`, `state` `open \| crashed \| closed`, redacted `url`, `origin`, `openedBy` `start \| agent \| page`, `foreground`, `window`, and when known `opener` and `openerAccess`, `reason` for a closed tab, `dialog: true` when one is open), `windows` (`window`, `minimized`), `foreground` and `refusedTabs`. `kind: "new"` with optional `focus` (default true), `newWindow`, `url` and `until`: opens a blank tab, brings it to the front unless `focus` is false, then loads `url` as `navigate` would. A URL the policy refuses opens no tab. `kind: "focus"` (with `tab`): a confirmed switch, `changed: false` when the tab was already in front. A tab with a page dialog open is not brought to the front: `dialog_pending` naming the dialog, and nothing changes. A new window opened with `focus: false` starts minimized, like every background window. `kind: "close"` (with `tab`): runs the page's leave-page handler. A `beforeunload` dialog makes the answer `dialog_pending`, and accepting it finishes the close. Answers name the tab now in front. |
| `dialog` | `kind: "info"`, or `accept` / `dismiss` with the `dialog` handle (`g1`, `g2`, …) the caller saw. `text` is only for an ordinary prompt. A handle that no longer names the open dialog is `stale_ref`, and with no dialog open it is `not_found`. Answering reports the next dialog under `next` when the page opens another one at once, and `tabClosed: true` when accepting a leave-page dialog closed the tab. |
| `navigate` | Adds `kind: "back" \| "forward" \| "reload" \| "stop"`. Moving where history has no entry is refused with effect `none`. A page restored from the back/forward cache keeps its document handle. `stop` answers `stopped: true` when something was loading. |
| `events` | Adds types `target` (`change`: `opened`, `closed` with `reason`, `refused`, `foreground`, `background`) and `frame` (`change: "navigated"`). |

**Frames in targets.** A target (except `ref`) may add `frame: "fN"` to search that frame's document instead of the top one. `within` inherits it and may not set its own. CSS targets are top-document only (`unsupported` with `frame`). A match that exists only inside frames is `not_found`, with candidates that name their `frame`, once the page has stayed quiet for 500 ms (a page target that is still rendering is waited for). Refs from inside a frame work without `frame`.

**Frames in views.** An `<iframe>` is a `frame` record with `holds: "fN"` and `origin`, plus `sandboxed: true` for an opaque origin or `blocked: true` when its site is not granted. Records inside it carry `frame: "fN"`. An `<iframe>` whose document could not be read (frame limits, or a frame that kept loading new documents while it was read) has `unread: true` and no content. Field values inside frames are withheld.

**Results added in S4b.**

- `data.newTabs` on an input that opened tabs or windows: their summaries as in `tab list`, after they are attached and placed. `data.foreground` when the front moved. `data.refusedTabs` when the page was at the tab limit.
- `data.dialog` is now the dialog itself (`dialog`, `dialogType`, `message`, redacted `url`, `defaultText` for prompts, `meaning` for leave-page dialogs, `source: "untrusted_page"`), so it can be answered in one call. Input a dialog interrupted is answered as `dispatched`.
- `data.tabClosed` and `reason` when the input closed its own tab, answered as `dispatched`, not uncertain.
- `data.fileChooser: {refused: true}` when the page asked to choose a file.

**Error codes added.**

| Code | Meaning | `next` |
| --- | --- | --- |
| `tab_closed` | The tab closed, crashed or detached (`detail.reason`), also during a navigation or other wait. Its handle never names another tab. `session_lost` is only for the browser going away. | `list_tabs` |
| `foreground_required` | Input to a background tab, or while a switch is unresolved. Nothing was sent. `detail.foreground` names the tab in front. | `focus_tab` |
| `dialog_pending` | A dialog blocks the tab. `detail` carries the dialog. | `resolve_dialog` |

The colour and calendar pickers are `unsupported` before anything is sent. Permission prompts are denied at the browser level, so the page sees an ordinary refusal.

**Warnings added in S4b.**

- `dialog_opened`: a dialog interrupted the input, so its result could not be checked.
- `tab_closed`: the tab closed after the input was sent.
- `tab_limit`: the page tried to open a tab beyond the limit; it was closed at once.
- `new_tab_unconfirmed`: a tab the page asked for was not ready before the answer.
- `file_chooser_refused`: the page asked to choose a file and got none.

**Bounds.**

| Limit | Value |
| --- | --- |
| Open tabs per session | 16 (`budget_exceeded` for `tab new`, `tab_limit` for a page) |
| Closed tabs remembered | 32 |
| Frames per tab / depth / child sessions | 32 / 8 / 32 |
| Waiting for tabs an input opened | 2 s |
| One foreground switch | 3 s |

**MCP.** Twelve tools (adding `schlub_tab` and `schlub_dialog`) and a `tab` field on every page tool. The list was 16,299 bytes at S4b, under the 16 KiB budget the adapter tests enforce; S4c consolidated it to 14,829 (below).

## S4c implemented subset

S4c adds transfers under operator file grants fixed at launch ([file grants](file-grants.md)). The design, PDF coverage matrix and tests are in [S4c](s4c.md). `file` is persistent-only, and every kind is refused (`denied`, `detail.reason: "not_granted"`, effect `none`) when the operator granted nothing.

| `file` kind | Arguments | Result |
| --- | --- | --- |
| `upload` | `target` (act's target form, `frame` allowed), `files`: 1–8 grant names, no repeats | `uploaded` (`file`, `fileName`, `bytes` each), `via` (`input` or `chooser`), `inputHolds`. Effect `verified` when the input holds exactly those names and sizes, otherwise `dispatched`. A target that is not a file input is clicked and the chooser it opens is answered; no chooser within 2 s is `not_actionable`. Several files into a single-file input is `invalid_request`; a disabled input is `not_actionable`. Both before anything is chosen. Needs the tab in front. |
| `downloads` | — | `transfers` (each: `handle`, `type` `download \| printedPdf`, `state`, `name`, redacted `url` and `origin`, `tab`; while running `receivedBytes`, `totalBytes`; when finished `bytes`, `sha256`, `content`, `pages` for PDFs; `reason` when it ended badly; `collected` names), `quarantineBytes`, `grants`, `refusedOverLimit` when the record limit cut some off. Effect `none`. |
| `cancel` | `handle` (`dN`) | The transfer. Effect `verified` when the browser confirmed the stop, `none` when it had already ended. |
| `collect` | `handle` (`dN` or `pN`), `name?` (1–200 bytes, made safe) | `collected` (the name in the folder), `bytes`, `sha256`, `renamedFrom` when the name was taken. Effect `verified`. Not finished, or ended badly: `transfer_failed` with the transfer in `detail`. A name whose extension contradicts the content: `denied` when the page named it, `invalid_request` when the caller did. |
| `printPdf` | `pages?` (`1-3,5`), `paper?` (`letter` default, `a4`), `landscape?`, `background?` (default true) | A `printedPdf` transfer (`handle` `pN`, `bytes`, `sha256`, `pages`). Effect `none`. Needs the download folder. Refused (`denied`) while a protected field anywhere on the tab, frames included, holds a value (`reason: "protected_values"`) or a frame cannot be checked (`protected_unchecked`). A range outside the document is `invalid_request`. Over the byte limit or the room left in quarantine: `transfer_failed`, nothing kept. |
| `readPdf` | `handle`, `pages?` | Always `unsupported`, `detail.coverage: "docs/s4c.md#pdf-coverage"`. Not listed in the MCP schema. |

`downloads`, `cancel` and `collect` refuse a `tab` (`invalid_request`). Download names, addresses and `download` events carry `source: "untrusted_page"`.

**States.** `inProgress`, `checking` (finished in the browser; Schlub is reading and hashing it), `completed`, `cancelled` (by `cancel`), `interrupted` (by the page, server or network), `refused` (no folder granted, or grants expired), `tooLarge` (over the per-file limit or the quarantine total; partial file deleted), `failed` (could not be checked). Only `completed` can be collected.

**Predicate.** `{"kind": "downloadComplete", "download?": "dN"}`. With a handle: that download. Without, in `expect`: a download the action started; in `wait`: the tab's newest download. Not yet decidable (no download yet) counts as not met. A download that ends any other way stops the wait at once: `transfer_failed` from `wait`, and from `expect` the S4a answer for an unmet expectation after input (`outcome_unknown`, effect `unknown`) with `detail.last: "false"`, `permanent: true` and the reason.

**Results added.** `data.downloads` on an input that started downloads (`handle`, `name`, `state`). `navigate go` to a URL that downloads (PDFs always do) answers `navigated: false`, `download` (the transfer) and effect `dispatched`; the tab stays on its page. Event type `download` (`download`, `state`, `name`) on each change of state, on the tab that started it. `describe` adds `grants.files`: grant names with `fileName`, `bytes`, `sha256`, and `downloads` (false once expired), `maxBytes`, `expiresInS`, `expired`. Never a host path.

**Error code added.**

| Code | Meaning | `next` |
| --- | --- | --- |
| `transfer_failed` | A transfer ended without completing, could not be kept (name taken up to `(99)`, changed in quarantine, folder error) or was over the limit while printing. | `list_downloads` |

The warning `file_chooser_refused` is no longer given for the chooser an `upload` answers.

**Bounds.**

| Limit | Value |
| --- | --- |
| Upload grants / files per upload | 16 / 8 |
| Bytes per file (`--transfer-max-bytes`) | 64 MiB default, 1 GiB maximum |
| Quarantine per session | 256 MiB, 32 transfers |
| Numbered copies of one name | 99 |
| Copies into the folder per session | 128 files, 2 GiB (`budget_exceeded`) |
| Printed PDF pages counted | up to 32 MiB per PDF |
| Waiting for a chooser after a click / for a download a navigation started | 2 s / 2 s |

**MCP.** `schlub_file` is an opt-in group: listed only when the operator granted files or a folder. The core list stays at twelve tools and 14,829 bytes; with the file group, thirteen tools and 16,250 bytes, both under the 16 KiB budget the adapter tests enforce ([budget](s4c.md#tool-description-budget)).

## S5 implemented subset

S5 adds operator controls and changes no tool's arguments ([S5](s5.md)).

**Launch options** (`run`, `stdio`, `mcp`; the Rust client's builder has the same):

| Option | Effect |
| --- | --- |
| `--allow-origin O` | Page access, as before: a tab may open `O`; it may also be framed and loaded from. |
| `--allow-frame-origin O` | Frame access: `O` may be shown, read and acted in inside another page's frame, never opened as a tab. |
| `--allow-resource-origin O` | Resource access: `O` may serve scripts, styles, images, fonts, fetches and workers, and is never a readable document. |
| `--policy FILE` | Grants from a file, one `page\|frame\|resource ORIGIN` per line, `#` comments. Any other line stops the launch (exit 2) with its line number. |
| `--blocked-report FILE` | At exit, the refused origins with the access each needed, as a policy file with every line commented out. In local mode it also lists refused direct connections (WebSockets and others) as notes, by host and port. Without the flag, the same text goes to standard error when anything was blocked. Refused connections to names that were never granted, which the browser's own services make, are listed in the file only. |
| `--boundary NAME` | Required when any origin is not loopback. Checked before launch ([host boundary](s5.md#host-boundary)). |
| `--transfer-origin O` | A page or frame origin that may take part in file transfers ([decision](s5.md#file-grants-per-site)). |
| `schlub cleanup [--dry-run]` | Operator command: remove proven leftovers of a killed controller ([lifetime](s5.md#lifetime)). |

**Results.**

- A navigation, redirect or popup to an origin with less than page access is `denied`, as an unlisted origin is. A frame from an origin with less than frame access stays blank, and an action targeting it is `denied`.
- `extract` fields that read an `href` (`"read": "href"` with `type` `url` or `string`) return origin and path, with `?…` or `#…` for a withheld query or fragment. Use the row's ref with `within` to follow the link.
- `file` kinds refused for a site outside the bound transfer sites answer `denied` with `detail.reason: "site_not_granted"` and `detail.site` (an origin). A download such a site starts, from a page or a framed page, is `refused`. `printPdf` is also refused while the page holds a framed document from such a site.
- `describe` adds `grants.frameOrigins` and `grants.resourceOrigins` when granted, and `grants.files.sites`.

## Pre-S6 optimization (merged in PR #14)

The [pre-S6 pass](optimization.md) adds one observe argument and no operation. Schema revision `2026-12-24.pre-s6`.

| Change | Behavior |
| --- | --- |
| `observe {find: "text"}` | The places that hold a text, at any page size: a whole-document search (case and whitespace ignored, top document, not frames) of text a person could read: hidden content, script and style text, and text typed into fields (editable content, so a protected value can never be counted) never match, each place as its row or list item (else its smallest element) read on its own. Each match has `ref`, `role`, `name`, `text` (at most 200 bytes around the match), `in` (up to three named containers, nearest first), `nodes` (up to 8 semantic records with refs) and `omitted`. The answer has `view: "find"`, `total` (every match, to 10,000; `totalAtLeast` past it), `matches` (at most 10, within `maxBytes` and `maxNodes`) and `truncated`. Takes `scope` (only that part is searched, and a place never extends above it; a scope too large to read can still be searched); `view` may be left out or be `"find"` or `"semantic"` (other views are refused); `interactive`, `depth`, `since` and `cursor` are refused. Creates no revision. |
| Empty finds and scrolling panels | A find that matches nothing adds `scrollable`: up to three panels that hold more than they show (only the scope itself when one is given), each with `ref`, `role`, `name` and `scroll` directions. A list that draws only the rows in view has not drawn the others' text. A panel whose role names its items (list, table, grid, treegrid, rowgroup, listbox, tree, feed, menu, menubar, tablist, radiogroup) also carries `scrollTo`: the `act` arguments of a `scroll` with `to: {role: <item role>, hasText: <the find text>, within: <the panel>}` on that panel. It scrolls until such an item is drawn, or answers `not_found`, `ambiguous` or a deadline error. `hasText` keeps the text's case and spacing, which `find` ignores. A panel that cannot be read on its own is skipped for the next one, at most six reads. When a panel carries `scrollTo`, the answer also has a one-line `next` that says to send it. An expectation on a ref whose element was reused for other content still cannot be decided; its reason now names the role-and-text form. |
| Refs from parts | A ref issued in a part (by `find`, a scoped observe on a huge page or candidates there) is always resolved in that part, at any page size, as a target, a `within`, a scope or a condition target. Check, select and scroll targets resolve like click and fill, so they also work on huge pages. An element can have one ref from a whole-page view and another from a part. Issuing one never retires the other: a find no longer makes the refs of an earlier view stale. |
| Page activity reports | Fixed, a defect since S3. The binding that carries activity reports from Schlub's isolated world never reached it (Chrome exposes a name-scoped binding only to worlds that exist when it is added), so no report arrived. An unconfirmed answer said `changed: false` after any change, `events` never listed `changed`, and settling waited only its quiet period from the input. The binding is now added for each new world, and out-of-process frames' reports count toward their tab. An unconfirmed answer's `changed` is true after any page activity in its settle window, including activity the action did not cause (a ticking clock). A settle owed to the next operation takes at most half of that operation's time. |
| Text targets on huge pages | On a page too large to read whole, a role with `hasText`, an exact `text`, and a role with an exact name are counted over the whole document, then each candidate is read on its own and matched with the same rules as a whole-page read. They work as targets, `within`, `scope`, `rows` and condition targets. A `count` condition on such a target or a css one, with no `within`, counts over the whole document with the same rules: css exactly, a text form as a lower bound once its search is cut short (then `min` above the bound stays undecided). A text search that was cut short (more than 64 candidate places) and confirmed fewer than two matches answers `budget_exceeded` with `reason: "text_too_common"`, never a guess. Labels still need a whole-page read. |
| Candidates on huge pages | `ambiguous` there carries up to five candidates, each read inside its own row or item, with refs that work on that page and `context`. The message says `More than 5` for css and text forms, which stop counting. |
| Parts compared | `changedSince` on a revision of a part (its scope ref came from a partial read) and `delta` from it compare that part again, at any page size. A part that is gone or replaced has changed. A whole-page revision on a page that has become too large is refused before input, with advice to observe the part. |
| `extract` on huge pages | Rows `within` a part are read in that part. Rows that can be counted over the document are read one by one, at most 50 (then `capped`). A `column` field needs the table's header row, which a row read on its own lacks: it comes back `null` with issue `no_column`. |
| `check` | An `act` that was sent but not verified carries `data.check`; an `outcome_unknown` carries `error.detail.check`. It holds observe arguments: the part the target was found in, on a page read in parts, when that part is larger than the target (a button read on its own is no check); else `{view: "delta", since}` from the newest complete whole-page revision of the document; else `{view: "semantic"}`. Schlub never runs it for you. |
| Budgets | `maxBytes` and `maxNodes` above their maximum are reduced to it instead of refused. Below the minimum is still `invalid_request`. |
| Undecidable expectations | An `act` whose `expect` can never be decided before the input (a revision never issued or gone, a retired ref, a failed download) is refused before any input with that condition's code, `effect: none` and `detail.permanent: true`. It used to be sent and answered `outcome_unknown`. A revision that was never issued is `stale_view` at any page size. |
| Instructions | Name `find`, `check`, and request status for an answer that never arrived (1,005 bytes, budget 1 KiB). The tool list with the file group is 16,382 bytes (budget 16 KiB). |

## Usability pass (approved, merged in PR #17)

The [usability pass](usability.md) changes answers and wording only: no operation, argument or error code is added or removed. Rows marked post-evaluation were made after the held-out run, from its transcripts.

| Change | Behavior |
| --- | --- |
| Made-up request IDs | A tool call without an `id` gets a made-up one that is never an ID already used in the session. Before, the made-up `mcp-N` could equal one the caller had chosen: the new request was refused as `id_conflict`, or, when identical, answered with the earlier result and never run. |
| `id_conflict` | The message names the earlier request's operation and whether it is still running, says nothing was sent, and says to send it again with a new ID. `next` stays `inspect_receipt`. |
| `stale_view` for an unknown revision | A revision never issued on the tab says so, and where revisions come from (semantic and structure observe answers; `find` has none). For an expectation it suggests expecting what should change instead. An evicted revision says it is too old. The compact schema describes `revision`. |
| Re-purposed refs in conditions | Still undecidable (`outcome_unknown` after input, with `detail.permanent`). `detail.observed` adds `{ref, nowHolds: {role, name, item?}, source: "untrusted_page"}`: what the element holds now. |
| `act` scroll-to-find | `data.found`: a semantic observe (with text records) scoped to the found element, at most 24 records and 4 KiB, with its own revision. Left out if it cannot be read. |
| Unconfirmed wording | `outcome_unknown` after delivered input says to read `detail.observed`, send the observe in `detail.check`, and report a result nothing confirms as sent but unconfirmed, not as failed. The MCP instructions say the same. |
| `request` description | "Check or cancel a request whose answer never arrived (timeout, lost connection), or list recent ones." The tool list with the file group is 16,319 bytes. |
| Page behind a modal dialog (post-evaluation) | While a modal dialog covers the page (an open `<dialog>` from `showModal`, or an `aria-modal` dialog while page content is `aria-hidden` or `inert`), a condition target that matches nothing is undecided, not absent: Chrome leaves everything outside the dialog out of the tree. `hidden` is then `outcome_unknown` after input (or `expectation_unchecked` when sampled before it), with the reason "A dialog is open and covers the rest of the page…". A `count` that is met only through `max` is undecided. A target scoped `within` the open dialog is read in full, so its absence and counts decide as usual. A `css` target is matched against the document, which the dialog does not hide, so it decides as usual unless its `within` cannot be found, which may be behind the dialog. A `ref` target names one element, so its count is complete under a dialog. A dialog covers only its own document: a modal opened inside a frame leaves the page around the frame decidable, and the frame's own targets undecided until it closes. Refs behind the dialog stay live and work again once it closes. Before, `hidden` on a row behind a confirmation dialog answered `verified` with nothing removed. |
| `<summary>` sections (post-evaluation) | A `<details>` section's `<summary>` is a `button` (Chrome reports `DisclosureTriangle`, which no view listed), on a page too large to read whole as well. Buttons show `states.expanded` when it is `false` as well as `true`; other false states stay omitted. |
| Number values (post-evaluation) | A field value that Chrome reports as a number and that is exactly a 32-bit float is written at that precision: `51.86`, not `51.86000061035156`. |

## S13b: the page view (experiment, off by default)

`--experiment page-view` adds a view and makes it the default one. **Without the switch nothing changes**: the view is refused as unknown, and tool lists, instructions and answers are the same as before. `session info` reports the switch. [Requirements](s13b.md#requirements), [evidence](../evidence/s13b/page-view/README.md).

`observe {}` or `observe {view: "page"}` returns the page as a person reads it, one line per heading, paragraph, control or table row:

```text
# Order 17
Ordered on 3 May. Questions? See [e1 link "returns" /help?…].
[e2 textbox "Note" = "Leave at the door"]
Item | Price
Lamp | 20 €
[e3 button "Cancel order"]
```

| Part | Behavior |
| --- | --- |
| Text | Everything drawn on the page, in reading order: list numbers, text from stylesheets, `aria-hidden` text, shadow roots and frames included. Also what a box that scrolls does not show at the moment, before and after the place it was scrolled to. What no scrolling leads to, such as text put away for screen readers, a menu parked beside the window or text cut off at a side that does not scroll, is counted in `undrawn`, if that is certain. In a part that is turned, slanted or mirrored it is not, so all content of a box that scrolls is shown there. So a page reads the same wherever its boxes are scrolled to. Only `scrolls up, down, left, right` changes, which names the sides that are left. A frame that scrolls as a whole has such a mark of its own, `[e1 area scrolls down]`, because an action without a target scrolls only the page itself. It has none if the page around it keeps it still (`scrolling="no"`). So has a `<body>` that scrolls in a window that does not. A `scroll` with the handle of such a line moves that box and no other, and only to the sides to which a person can scroll it. It is `stale_ref` once a person can no longer scroll that box. Whether it has enough in it to scroll makes no difference, because that could tell something of a withheld value. With `to` it finds only what stands in that box: an element elsewhere, even one of the same name in plain sight, is `not_found`. If the middle of the element is out of sight, every box around it that a person can scroll brings it there, in the pages around a frame too. Nothing else moves. If it is still out of sight, that is `not_found` as well. The browser says what is in sight, which takes no account of something that lies on top. With the switch, no answer to scrolling a target and no search says how far it went or in how many steps: read the lines. That a field scrolls is not said where its value is withheld, and in a document that draws such a field every box only says `may scroll`, because more would tell how long the value is. A slider or an open list, whose size does not depend on its value, is no reason for that. An open modal dialog comes first, then `[page behind the dialog]` |
| Controls | `[e3 button "Save" disabled]`: ref, role, name, value, states, a link's address as the output policy allows. Also elements without a role that respond to a click (`clickable`), text editors (`editable`) and areas that scroll. An unnamed control is `without a name, perhaps for "…"`, the nearest text before it, which is a guess. A name does not hide what is drawn, unless both are the same words: `[e4 button "Show"] Buy [image "Price 17"]`, `[e5 button "Monthly or yearly" shows "Monthly"]` |
| Labels | A label is left out where it is the field's name, which is read in the same answer. Inside something clickable it is always written, so that a card reads the same on its own and on the whole page |
| No handle | Behind a modal dialog, in a frame marked `its text only`, a field that the page marks `aria-hidden`, and on a page too large for its accessibility tree (then `note` says so). `find` and `scope` still return handles on a large page |
| Fields | The [withholding rules](#results-added-in-s4a) of the other views. The line says `protected` or `value withheld`. So does a button whose caption is masked or that its author marks as a one-time code or card number. Whether to withhold is decided before anything in the field is read. What is typed in a field is its value, to the letter, whatever role the field was given and whatever number the browser makes of it. A number that is not finished, such as `12e`, has no value yet and reads as empty. An open list or an editor of the page's own making is followed by what it holds: all of it, or only its choices and buttons when its value is withheld, without saying which one is chosen. An open `<select>` lists its choices whatever its role. A closed one for several choices says how many are chosen and which. In a frame it does so without saying which is chosen. A choice that is drawn otherwise than it is named says both (`"Window seat" shows "12A"`), and `select` takes the drawn text. A field that is hidden under the page's own drawing and can be used is `not drawn`. A value in a closed shadow root is withheld too, because the search for protected fields cannot look there. A name the browser made with a withheld value in it ("Keep 4111… on file") is written without the value, in the view, its outline and the answer to an action on that handle |
| Frames | `[f1 frame https://pay.example]` … `[end of frame f1]`. One that was refused or not read is named, without text |
| Cuts | The last lines say how many lines and table rows are left, with the cursor that continues, and where each later section begins. `omitted` counts the lines left. Every cursor gives exactly the next lines of the same reading |
| Not seen | `undrawn` counts texts and controls that are laid out and cannot be seen: transparent, clipped, outside the page, for screen readers only. A frame nobody can see counts once if it holds text. Text with no box at all (`display: none`, a closed section) is not counted |
| Far parts | A section the browser has not laid out yet (`content-visibility: auto`) is measured so that its text is there. Its controls exist only once it was scrolled to: `[e6 part further down: scroll to it for its controls]` |
| `scope`, `maxBytes`, `maxNodes` | One element only, read as it stands on the page: hidden text stays hidden, and a part of a field whose value is withheld says so. The budget (8 KB by default). The most lines. `interactive` and `depth` are refused |
| After an action | `check` recommends `{view: "page"}`, or the same scoped to the part the target was found in |
| Record views | `semantic` and `structure` add `leftOut: {texts, see: {view: "page"}}`: how many drawn texts they do not carry. A mark, a symbol or a row of stars counts as a text, the dot before a list item does not. `orMore: true` when a frame or a far part was not read, `behindDialog: true` when a dialog covers the page. This takes the layout snapshot too, only with the switch |
| Handles | As refs everywhere, and refused as `stale_ref` also when the text drawn in the element, its tooltip or the address of a link (without its query or fragment) has changed, if the line tells it by that and not by its name alone. A symbol that gains or loses a tooltip in its line counts as changed. To check it, Schlub writes the line of that element again and compares what it says. Spaces between words count. A tooltip that no line shows does not, nor does a symbol beside a name, such as a tick that comes and goes, nor who gave the name, as long as the line reads the same. What is typed in a field or editor does not count, nor what is chosen in a list or picker, whatever it is made of, nor where anything is scrolled to. Something that is out of sight now but could still be clicked is compared as well. A card is told by the texts, names and addresses in its lines, not by the states, values or choices of the controls in it. Checking this takes one more layout snapshot, only for such a handle |
| Changes | A page view is not a base for `delta` (`stale_view`). Changes after an action are [increment 3](s13b.md#3--what-changed) |

**Page text is told apart from Schlub's own words.** Those stand in square brackets that begin with a handle, a frame, a count (`[+ …`), the kind of a control or a fixed word. All come from one list, and a debug build stops at a mark that is not on it. Page text that would read that way is written with a backslash (`\[e5 …`), as are quotes inside quoted page text, a bar inside a table cell and a leading `#` in any line. Direction overrides and invisible characters are dropped.

**Known limits.** Look-alike letters from other alphabets are not all recognised as the start of a mark. A bar in ordinary text stays as it is, so a paragraph `Basic | EUR 10` reads like a table row: what is a table is the page's to say, and no word of Schlub's is copied. Shown although a person may not see it: text covered by something else, text in the colour of its background, text outside a `clip-path` that leaves some of its element, and text put aside in a turned box that scrolls. Without a handle: elements that listen only for `pointerdown` or `dblclick`, and boxes with both controls and a listener that do not show a pointer. With a needless handle: a section whose listener only counts clicks. New handles without need: for a frame that changes its document's title. Pictures and canvases are named, not read. Not listed: controls of Chrome's own page for a bare JSON or text file ("Pretty-print"), which the layout snapshot does not have.

**Bounds.** 4 MB of text and 20 MB in memory for a page (about 120,000 lines of one word), 2,000 bytes a line (one control with a long name, value and list of choices can take up to about 5,000, and 7,500 if it is full of quotation marks), 2,000 bytes for the choices of one list (the rest is counted), 1,024 bytes for one text inside a mark (then `…`), 200 levels of nesting (deeper text is shown without handles), four stored pages of 24 MB together, 16 MiB for one answer from the browser. Each limit is stated in the answer when it is reached.

## Adapter conformance

- **CLI** emits one result on stdout for `run --json`. Human help and redacted diagnostics use stderr during machine operation. Exit 0 success, 2 invalid input, 3 policy or handoff required, 4 browser/session failure, 5 timeout, cancellation or uncertain effect, 1 other failure (including refused targets such as `not_found` or `stale_ref`). Trust the structured effect field for recovery.
- **Rust** exposes an async `Client::call(Call) -> Result<Outcome, ClientError>` plus typed convenience methods and cancellable event reads. A transport error after send is indeterminate. Dropping a future requests cancellation. No promise of rollback.
- **MCP** uses the negotiated [transport](https://modelcontextprotocol.io/specification/latest/basic/transports) and [tools contract](https://modelcontextprotocol.io/specification/latest/server/tools). Offer stable `schlub_*` names matching operations, small core preset and opt-in file, visual and human groups. Project `op` from the tool name and inject version and unique call ID when omitted. Surface that ID for receipts. Keep schemas deterministic per authorized preset. Send one bounded text representation of each result, with `structuredContent` as an operator option ([S13](#s13-correctness-changes)), and no duplicate large images. Tool failures use `isError`. Protocol errors remain protocol errors. Honor cancellation and capability negotiation. No non-protocol stdout, implicit sampling or secret elicitation through chat.
- **JSON-RPC stdio** keeps one subprocess open for a language-neutral interactive session. Hosts can run it wherever the agent executes. No gateway protocol. Use an explicit operation ID for consequential calls. Losing a response after send requires reconciliation even if the host restarts the tool automatically.

Maintain golden requests, results and the [agent guide](agent-guide.md) with each change. Test date-pinned MCP revisions against real clients before promising compatibility. Count tool definitions, repeated text and image representations in benchmarks. Keep discovery deterministic for a given preset. Report how to request an omitted group without suggesting a policy bypass.

## Planned by D17 (not implemented)

[D17](decisions/D17-replacement-readiness.md) approved these as a plan on 2026-12-25. **None exists in the build, the schema or discovery.** Each is added only when its stage passes, and each agent-facing change must meet the [discoverability requirements](roadmap.md#requirements-for-every-agent-facing-change): a default in an existing answer before an option, an option before a new tool. Names below are working names.

**Amended by [D18](decisions/D18-page-interface.md) on 2026-12-27.** S13 is closed: its first row is done, the other three were not adopted. S13b's rows replace them.

| Stage | Planned change | Notes |
| --- | --- | --- |
| [S13b](roadmap.md#s13b--page-interface), built | A `page` view with all rendered text and a handle on each operable element. Every view says what it left out | Behind an operator switch: [the page view](#s13b-the-page-view-experiment-off-by-default) |
| S13b | The change after an action, or the new page, in the action's answer, `delta` and `changedSince` | Behind an operator switch |
| S13b | A second MCP tool list with a few flat tools and plain-text replies over the same requests. Typed clients are unaffected | Experiment, in the order the [handoff](s13b.md#6--surface-b-only-after-e3-is-accepted) gives |
| [S13](roadmap.md#s13--turn-economy), done | Every `next` value the code can return is listed in the result schema | Fixed: `resolve_dialog`, `list_tabs`, `focus_tab` and `list_downloads` were returned and not listed |
| S13, not adopted | `navigate` answers with an orientation: title, address, counts, heading outline and the first part of the semantic view, within a budget, with a cursor | Adopted only if the forced second read goes away in paired runs |
| S13, not adopted | Sequences as `steps` in `act`, a wait condition as `until` in `observe`, dialog resolution in `act`, and a smaller default tool list over the same registry | Hypotheses. The full list stays as a preset. `batch` and `wait` keep working there. The list never changes during a session |
| S13, not adopted | Server-chosen action answers. An early `outcome_unknown` on a quiet page | Experiments, off by default |
| [S14](roadmap.md#s14--public-web-and-blockers) | Blocker reports by kind in navigation and observation answers. A consent banner is reported with the refs of its controls and is never activated by Schlub | Structural and heuristic signals marked apart |
| S14 | A reader view: the page view with the main content first. `find` enters frames | An option on S13b's view, not a second format |
| S14 | Session mode and public-web limits in `describe`. Whole link and page addresses in a public session with no sign-in | Only after the [security review](security.md#public-web-mode-planned). Absent from discovery until then |
| [S15](roadmap.md#s15--forms-collections-and-page-data) | `extract` with an explicit `across` for one named list, with caps, a stop reason and stated coverage | Amends the rule in the [S3 subset](#s3-implemented-subset) to "no implicit pagination, explicit bounded traversal". Honors `robots.txt` and site restrictions |
| S15 | Field constraints and submit controls in field records, beyond the labels, values and visible errors S13b shows. `select` on ARIA comboboxes. Plain values for native date, time, colour and range inputs | |
| S15 | A page-data view of what the page declares, with typed extraction by path | Labelled as page-declared, never verified |
| [S7a](roadmap.md#s7--layout-diagnostics-and-change-evidence) | Console messages, uncaught errors and failed requests on operator-designated developer sites | Untrusted text. Counts only elsewhere |

Effect states, refusals, typed requests, strict targets and the request ledger do not change in any of these.

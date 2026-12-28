# D10 · S2 contract, schemas and adapters

**Decision (2026-12-22): one hand-written registry and parser, projected unchanged into four interfaces, with a hand-written MCP server that speaks both the 2026-07-28 and the legacy protocol eras.** Each available operation becomes one tool. There are no presets yet, because there is nothing to trim. This closes the S2 half of [D10](../decisions.md). The S12 half stays open: presets for the larger S3–S4 operation set, and the final tool budget.

## Context

S2 must make the S1 contract usable from the CLI, a persistent subprocess, MCP and Rust. All four must behave identically, stay lightweight and keep strict action semantics ([roadmap](../roadmap.md#s2--one-contract-across-clients)). D10's working decision asked us to pin protocol versions, test real clients, count schema size, choose presets and keep a subprocess route.

## What was decided

1. **One registry, the parser as authority.** `src/protocol/registry.rs` lists every operation: available ones, and planned ones with the stage that will deliver them. From that list it derives:
   - the full request schema (`schlub schema`);
   - the result schema (`schlub schema result`);
   - focused per-operation help with examples (`schlub schema act`, the `describe` operation);
   - the MCP tool list.

   `src/protocol/request.rs` stays the only place that decides what is valid. Tests check that every registry example parses, that every planned operation is refused as `unsupported`, and that the registry and parser agree.
2. **Closed contract.**
   - Unknown fields and duplicate keys are `invalid_request`.
   - A JSON array is accepted only as `steps`. serde would otherwise let a list stand in for any object, by position. The framing tests found this.
   - Planned fields and operations are refused as `unsupported` before any browser work.
   - Data-error messages carry no serializer positions, so the same mistake gets the same message through every interface.
3. **Portable tool schema dialect.**
   - Tool input schemas use no `oneOf`, `anyOf`, `allOf`, `$ref` or conditionals.
   - Every object is closed.
   - Enums list only working values.

   Hosts differ widely in how much JSON Schema they accept, and the parser rejects whatever the schema cannot express. The full request schema (2020-12, with per-operation conditionals) is for programs, not tool lists.
4. **One tool per available operation, no presets.**
   - The eight tools are `schlub_navigate`, `schlub_observe`, `schlub_act`, `schlub_wait`, `schlub_batch`, `schlub_session`, `schlub_request` and `schlub_describe`.
   - A tool's input is the operation's `args`, plus optional `id` and `timeoutMs`. Without an `id`, the server generates `mcp-N` and returns it in the result.
   - The whole `tools/list` result is 8,714 bytes compact, roughly 2,200 tokens at 4 bytes per token. Tool sizes in bytes:

     | Tool | Bytes |
     | --- | --- |
     | `schlub_act` | 2,385 |
     | `schlub_wait` | 1,392 |
     | `schlub_batch` | 1,027 |
     | `schlub_observe` | 987 |
     | `schlub_navigate` | 825 |
     | `schlub_request` | 819 |
     | `schlub_session` | 650 |
     | `schlub_describe` | 620 |

   - Planned operations are not tools. They appear only in `describe`.
   - Presets are deferred to S3–S4, when file, visual and human groups arrive. Those groups will be opt-in.
5. **Hand-written MCP rather than rmcp; hand-written CLI rather than clap.** Measured on this host (cold release build of a probe crate with each dependency):

   | Configuration | Crates | Cold build | Peak builder memory | Stripped size |
   | --- | --- | --- | --- | --- |
   | Baseline (S1 dependencies) | 22 | 7.5 s | 383 MiB | 546,448 B |
   | + rmcp 3.17.0 (Apache-2.0) | 73 | 36.7 s | 760 MiB | 2,350,728 B |
   | + clap 4.6.10 | 36 | 8.9 s | 384 MiB | 885,224 B |

   rmcp would add 51 crates, 29 s of cold build and 1.8 MB, and it supports the same protocol versions. Our MCP server is about 400 lines. That covers one tools-only server over stdio:
   - the modern era: no handshake, `server/discover`, per-request `_meta` protocol version, `resultType`, `ttlMs`/`cacheScope`, error -32022 with the supported versions, no `ping`;
   - the four legacy versions through `initialize`, including JSON-RPC batches for 2025-03-26.

   The CLI has five commands and three options, so clap's 14 crates and 0.34 MB buy nothing yet. Both choices are revisited if the protocol surface grows (Streamable HTTP at S10, resources or prompts).
6. **The subprocess route is the base.**
   - `schlub stdio` uses NDJSON JSON-RPC 2.0 with one method, `schlub.call`, whose params are the request object.
   - It caps each frame at 260 KiB before parsing.
   - Its strict envelope rejects unknown members, duplicate keys, `id: null`, batches and non-object params.
   - Calls run concurrently.
   - The Rust client (`src/client.rs`) spawns this subprocess rather than embedding the controller, because the controller must be a child subreaper and handle signals. Those must not leak into the caller's process.
7. **One disposable session per client lifetime.**
   - The first page operation opens the session implicitly; `session open` opens it explicitly.
   - Closing stdin, `session close`, a termination signal or loss of the browser ends it.
   - Closing stdin is an orderly end: requests already admitted run to completion, each within its own deadline, and their responses are written before the browser is removed. A termination signal, or the peer closing its read side of stdout, cancels work in progress at its next safe point instead, because nobody may be left to read a result (`adapter::Stop` in `src/adapter/mod.rs`). Without this distinction, a client that writes a request and closes stdin straight away would see `cancelled` for work it meant to run.
   - The Rust client closes in steps: end of input, then SIGTERM, then SIGKILL, each after the controller's cleanup grace plus 2 s, so a stuck controller can never hang the caller.
   - After a close or loss, page operations return `session_lost` until `session open` starts the next generation (`s2`, `s3`, …).
   - The CLI's `run --json` keeps S1's one-request lifetime.
8. **Per-lifetime request ledger** (`src/ledger.rs`).
   - An identical repeat (same canonical JSON) replays the recorded result with a `replayed` warning and sends nothing to the page.
   - A different request under a used ID is `id_conflict`, and a repeat of a still-running ID is `busy`.
   - The ledger holds up to 4,096 IDs, with full results for the last 32; older entries keep a receipt. Past the ID budget, new requests get `budget_exceeded`.
   - Validation failures, `describe` and `request` are not recorded, so a malformed request never burns an ID.
9. **Cancellation is a request, not a guarantee.**
   - `request cancel`, MCP `notifications/cancelled`, dropping a client future and a CLI termination signal all stop the operation at its next safe point. The operation reports what was applied, and no effect is undone.
   - Status reads `pending` with `cancelRequested: true` until it stops (measured at about 50 ms), then `done` with the receipt.
   - Under MCP the cancelled call gets no response, as the specification requires. Its receipt remains available through `schlub_request`.

## Deviations from the interface proposal

- **`session` and `tab` are optional.** [interface.md](../interface.md) proposed requiring them. With exactly one session and one tab per lifetime, they disambiguate nothing and cost tokens and a round trip. Every result reports them; when supplied, they must match (`s<generation>`, `t1`). A supplied stale session is `session_lost`; any other mismatch is `invalid_request`.

  **Revisit trigger:** once several tabs or sessions can exist (S3–S5), omitting a handle must stay valid only while it is unambiguous. Otherwise it is `invalid_request`.
- **No `ifRevision`, deltas or `stableMs` yet.** These are refused as `unsupported`; S3 work.
- **MCP tools are not grouped into presets** (see point 4).

## Evidence

- **Golden transcripts.** [`tests/s2_adapters.rs`](../../tests/s2_adapters.rs) replays seven cases through the CLI, `stdio`, MCP and the Rust client, and requires the normalized outcomes to equal [`tests/golden/s2/`](../../tests/golden/s2/):
  - success, invalid input, unsupported, timeout and cancellation;
  - for the persistent adapters, also replay and `id_conflict`.

  Framing and negotiation tests cover malformed lines, duplicate keys, oversized frames, notifications, batches, version errors and stdout/stderr cleanliness.
- **Independent clients.** In [`reference/mcp-clients/`](../../reference/mcp-clients/), two official SDKs complete discovery, the task and cancellation: Python `mcp` 2.4.0 over the modern era and Node `@modelcontextprotocol/sdk` 1.32.3 over 2025-11-25.
- **Real hosts.** Claude Code 2.1.353 and Codex 0.179.0 completed the task from a natural-language prompt ([S2 evidence](../../evidence/s2/README.md#host-smoke)). Codex first sent a batch with an `id` inside one step's args. The batch was refused during validation, with effect `none` and the failing step named. The agent recovered with single tools, and the fixture recorded exactly one write.
- **Size.** The stripped controller grew from 1,404,880 B (S1) to 1,929,168 B at the contract milestone, and 1,955,224 B at the final S2 commit (compatibility lab fixes, container-aware doctor). By unstripped symbol size, the largest increases at the milestone were:

  | Component | Increase |
  | --- | --- |
  | Registry and schemas | +82 KB |
  | Core library code | +65 KB |
  | Controller | +53 KB |
  | tokio (`io-std`) | +49 KB |
  | serde_json | +48 KB |
  | Compatibility | +40 KB |
  | Adapters | +37 KB |

  No single dependency dominates.

## S4a review: delivery and unmet expectations

**Question.** [S4a recommendation #3](../s4a.md) asked whether to separate proven delivery, uncertain delivery and an unmet application expectation on the wire, for example with a new `expectation_unmet` code or a `dispatched` effect for actions whose expectation failed.

**Decision (2026-12-23, S4a).** No new error code and no effect change. An action whose expectation did not come true stays `outcome_unknown` with effect `unknown`. The distinction lives in `error.detail`: `delivered` (the dispatch guard saw the input arrive at its target), `last`, `reason`, `observed`, `waitedMs`, `pageLoading`, `target` and the action's own read-back. The message names the case and says not to resend ([interface](../interface.md#results-added-in-s4a)).

**Why.**

- Proof that input reached the page is not proof about the site. A page that sends a write and shows nothing (the S1 stall gate: a request the server never answers; T6 and T8 in the benchmark) and a page that ignored the click look the same to Schlub. Both have unknown site state. A distinct code that reads as "it didn't work" invites a resend, which is exactly the duplicate write the contract exists to prevent.
- The S1 gate `stalled_response_reports_unknown_effect_within_deadline` requires `outcome_unknown` for that stall. During S4a a prototype `expectation_unmet` code broke that gate, and the gate was right.
- Callers already branch on `effect`. Every adapter maps `outcome_unknown` the same way (CLI exit 5, MCP `isError`, `next: inspect_receipt`). Adding detail fields is a compatible change for every adapter, and the S2 golden results changed only by those fields.
- Network evidence could separate some cases later, but S4a's `network-hints` experiment shows requests only as hints: a request and even a 2xx answer cannot prove the intended write.

**Reconsider when** a qualified, independent source of site state exists (for example an operator-approved read of an order history), so that "no effect" can be proven instead of guessed.

## S4b: several tabs, frames and dialogs (2026-12-23)

The trigger below ("several tabs per lifetime") arrived with S4b, and the optional-handle rule was tightened as planned. `tab` may be left out only while exactly one tab is open. With more, a page operation without it is `ambiguous`, with the open tabs as candidates, and work never moves to another tab by itself. Three error codes were added, each with its own `next`: `tab_closed` (`list_tabs`), `foreground_required` (`focus_tab`) and `dialog_pending` (`resolve_dialog`). Two operations were added, `tab` and `dialog`, and `navigate` gained `back`, `forward`, `reload` and `stop`. Targets gained an optional `frame`. Effects keep their meaning. Input a dialog interrupted, or after which the tab closed, is `dispatched` with the reason in `data`, not `unknown`, because the interruption itself is known and nothing was lost in transport. JSON-RPC stdio and MCP give the same essential answers over 13 steps, and a one-shot CLI batch acts on a frame target (`adapters_agree_on_tabs_frames_and_dialogs`). The Rust client drives the rest of the suite. The MCP list grew to 12 tools and 16,299 bytes. Shorter `id` and `timeoutMs` schemas kept it under the 16 KiB budget ([interface](../interface.md#s4b-implemented-subset)).

## S4c: transfers (2026-12-23)

`file` became available with five working kinds and one honest refusal (`readPdf`, [coverage](../s4c.md#pdf-coverage)). One error code was added, `transfer_failed` (`list_downloads`). Refusals reuse `denied` with `detail.reason` (`not_granted`, `expired`, `changed`). Effects keep their meaning: `collect` is `verified` (the copy's digest was checked before it was named), `cancel` is `verified` only when the browser confirmed the stop, `upload` is `verified` only when the input reads back exactly the granted names and sizes, listing and printing are `none`, and a navigation that turned into a download is `dispatched`. An expectation on a download that then fails keeps the S4a answer after input (`outcome_unknown`), with the decided condition in the detail. Grants are launch flags only, so the agent channel gains no host path ([S4c](../s4c.md)).

**Tool budget.** The 16 KiB budget for the default MCP list is kept, not raised. S4b had left it 85 bytes under. S4c first removed repetition without losing meaning (`batch.when` refers to `wait`'s condition, annotations omit MCP's default values, empty `required` lists are dropped): 16,299 → 14,818 bytes. Then `schlub_file` was added as the first opt-in group, listed only when the operator granted files: the core list is 12 tools and 14,829 bytes, and with the group 13 tools and 16,250 bytes. The adapter test enforces the budget for both lists and that the core list has no file tool. No change to the budget is proposed. The next group (S6 capture) must come with its own measurement: either further consolidation or a recorded budget change with the host-context cost it adds.

Stdio (through the Rust client) and MCP ran the mandatory transfer flows five seeded runs each, with the same graded results (`seeded_transfers_across_adapters`). The one-shot CLI refuses grants, because transfers need a session.

## Reconsider when

- A host needs a schema construct the portable dialect lacks, or a client limit forces smaller tool lists. Then introduce presets.
- The MCP surface grows beyond tools over stdio: Streamable HTTP at S10, resources, prompts or elicitation. Then re-measure rmcp.
- Several sessions per lifetime exist (several tabs arrived in S4b, above). Then extend the optional-handle rule to sessions.

## Planned: page surface (D18, not in effect)

[D18](D18-page-interface.md) plans a `page` view in the one registry and, as an experiment, a second MCP projection with a few flat tools and plain-text replies. JSON-RPC, the CLI and the Rust client keep the typed contract. Both sit behind operator switches until their evidence is accepted, and the 16 KiB ceiling applies to each list. Nothing in the current contract changes before that.

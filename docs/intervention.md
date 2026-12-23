# Human intervention and approvals

**Proposed S8–S9 contract, revision 1.** Today a caller can receive `human_required` and must stop. No current command accepts a decision or unlocks a protected browser. This is a Schlub integration contract over existing transports, with separate privileges for requesting and authorizing. Ordinary browsing must work without it.

## Two channels

| Channel | Who can use it | Allowed messages |
| --- | --- | --- |
| Agent | CLI, MCP, JSON-RPC and Rust callers | A typed stop, or on a capable live session, request, bounded status and cancel. Receive a correlation ID and coarse state. No decision, arbitrary prompt, callback URL or secret field. |
| Operator | An independently authorized integration selected at trusted launch | Receive a controller-authored challenge after fencing. Return one bound decision or report completion of a human-led step. Receive a consumption receipt. Never carry password, OTP, cookie, raw browser input or page dumps. |

The reference binding is a separate, private, bidirectional local channel inherited from a trusted launcher. Use newline-delimited UTF-8 JSON objects, one per frame, capped at 16 KiB before parsing. Reject duplicate keys. Use monotonic deadlines. Require a verified peer bound to an operator identity and policy, exclusive descriptor ownership and isolation from the agent, browser and their descendants. An inherited descriptor alone proves none of this. No privileged method on agent stdio, no shared file, command-line token, callback listener or secret in an environment variable. A same-user shell, accessible display, debug path or writable launcher defeats the boundary. Report unavailable unless isolation and the decision source are independently verified.

Negotiate revision, purposes, available decision path and outcome types before offering a capability. Unknown revisions, kinds or fields fail closed. An ordinary host may notify a user by any means with a generic message. It cannot authenticate a decision by forwarding a model response, emoji, message ID, tool confirmation or bearer link. A trusted host component has to authenticate the user, display controller-derived details outside page and agent control, and bind the response to the private challenge. If it cannot, stop. A remote operator route needs its own reviewed end-to-end protection outside Schlub.

## Portable exchange

These examples show the proposed data shapes with synthetic IDs. Agent messages use the [common envelope](interface.md#calls-and-results). The action that led to a stop keeps its own receipt. An automatic stop can return a pending handle directly. Never create another prompt on a repeated ID.

```json
{"v":1,"id":"ask7","op":"human","args":{"kind":"request","purpose":"export","target":"file7"}}
```

```json
{"v":1,"id":"ask7","ok":true,"effect":"none","elapsedMs":3,"data":{"ticket":"h7","state":"pending","expiresInMs":60000}}
```

The agent can use `{"kind":"status","ticket":"h7"}` or `{"kind":"cancel","ticket":"h7"}`. Bind lookups to the requesting lifetime. Handles have no authority. A one-shot invocation cannot leave an orphaned pending request. Return a typed stop with effect and the need for a capable persistent client. Use bounded status reads. A host may wake the caller on a coarse state change without reopening the browser event stream. Rate-limit and coalesce equivalent prompts. No nested human step inside a batch.

**Private exchange only.** Issue an unpredictable challenge ID distinct from the public ticket. It indexes immutable controller state. The private peer must receive the full trusted display fields and echo the revision, challenge, binding and decision on the same authenticated channel. In this example launch policy allows an export only after confirmation, and the operator has already selected a fixed destination. No decision can exceed the launch ceiling. The destination label is for display only.

```json
{"v":1,"kind":"challenge","challenge":"example-private-7","binding":"example-scope-7","requester":"job-4","topOrigin":"https://shop.example","frameOrigin":"https://shop.example","purpose":"export","operation":"release_once","item":"file7","bytes":840,"destination":"Operator inbox","consequence":"Save one file to your inbox","expiresInMs":60000}
```

```json
{"v":1,"kind":"decision","challenge":"example-private-7","binding":"example-scope-7","decision":"allow_once"}
```

```json
{"v":1,"kind":"receipt","challenge":"example-private-7","state":"consumed"}
```

`binding` is an opaque reference to the exact displayed scope, never a client-supplied grant. Bind both IDs to peer and user, controller incarnation, principal, session and policy generation, target, document and frame ancestry, normalized origins, operation, recipient, item digest, destination, release fields and absolute controller deadline. Include account alias and authoritative terms when applicable. A missing required fact makes the action unavailable. Show internationalized and ASCII host names. Separate untrusted site labels. Always offer decline and cancellation. In this example, any changed file or destination voids the decision. A successful export releases only a coarse outcome to the agent.

## State and failure rules

1. **Stop and fence.** Stop admission, advance the policy generation, cancel queued work, preserve prior effect uncertainty and fence every target, worker, input and output path. Invalidate refs, caches, artifacts, pending responses, replayable result bodies and event readers. Keep safe effect receipts and ID tombstones. Require positive acknowledgment before publishing a challenge. If the fence cannot be established, destroy the session. A previously delivered result cannot be recalled.
2. **Pending.** Only status, cancellation, shutdown and the separate operator path remain available. Pin a requested export privately while revoking its public handle. On changed scope, revocation, timeout, loss or decline invalidate the challenge. No input or release on these paths. Silence never approves.
3. **Decide once.** Accept only `deny`, `allow_once` for the displayed operation, or `take_over` for an independently supported human route. Serialize cancellation, validation, consumption and the last dispatch check. Re-read live scope and policy. Consume atomically before the first effect. Reject duplicate, mismatched, competing and late decisions. Consumption acknowledges authority use only. After dispatch cancellation cannot roll back an effect. Lost confirmation produces `unconfirmed` and an honest effect receipt. Never resend. Restart discards all outstanding authority and cannot reconstruct a pending operation.
4. **Human control.** S9 only. Start a clean isolated headed browser at a trusted destination under exclusive human control. A headless page cannot simply be revealed. Never transfer agent-prepared state or copy cookies. The isolated surface handles direct entry and native authentication. The private peer may report `finished` or `aborted` against the consumed takeover once. Finishing cannot authorize any browser operation. Destroy the protected tree and its data. On loss keep the fence until verified destruction.
5. **Finish.** A private denial produces `declined`, an elapsed deadline `expired`, and acknowledged pre-dispatch cancellation `cancelled`. Loss before use or changed scope produces `unavailable`. If an effect was possible and cannot be verified, return `unconfirmed`. Use `completed` only for the named step. Return no page, account details or evidence of a business outcome without an independent authorized check. Close the fenced session. Retain only the bounded terminal receipt for status in the original client lifetime. If the process is lost the caller must treat any outstanding effect as unknown. Any further browsing needs a freshly authorized disposable session with new handles and a new observation base. Never replay the interrupted batch. Signed-in continuation is outside v1.

For example, when a site asks for sign-in and no protected route exists, stop and let the user finish separately. Where S9 is supported, the human may finish the task in isolation. The agent cannot then read the signed-in account. This limits unattended authenticated work even when a host can contact the user.

## Adapter rules

Expose the same state machine through persistent stdio, Rust and MCP. Use the existing error and status path if optional tools are absent. A host may map a stop to its own notification. In negotiated [MCP URL elicitation](https://modelcontextprotocol.io/specification/2025-11-25/client/elicitation), acceptance signals willingness to open an interaction. It cannot prove completion. If used, allow only an operator-configured non-authorizing destination. Never use form elicitation for secrets. MCP support is optional for this exchange. Keep authority off the model transcript, including host logs and tool metadata.

See the [roadmap](roadmap.md) for race and human review gates and the [threat model](security.md) for required isolation.

# Runtime architecture

[S3](interface.md#s3-implemented-subset) implements one local controller and one live page. This page describes the proposed v1 extension of that design. Targets beyond the first page, artifact access and human intervention are future work.

## Ownership and data flow

```text
agent harness on the execution host
  run --json   stdio (also Rust client)   mcp
          |           |                    |
          +---- closed request and budgets-+
                      |
             controller and ledger <---- private operator decisions (S8)
                      |
           ordered browser operations
          /                          \
   scoped observations           policy and dispatch guard
          \                          /
             private CDP pipe
                      |
          disposable sandboxed Chromium
        inside operator resource and network limits
```

The host selects the execution machine, starts the process and controls its lifetime. The agent cannot grant itself access through a request. The controller owns every dispatch, including after a human decision. The [operator path](intervention.md) is unavailable to ordinary callers.

| Object | Scope and invariant |
| --- | --- |
| Principal | One operator-defined trust domain per controller. Derived from launch and any authenticated channel, never page or model input. |
| Lifetime | One client connection, fixed permission ceiling and bounded operation ledger. A new process has no knowledge of old IDs. |
| Session | One disposable browser tree and private storage root, one writer and one bounded queue. Opening after close allocates a new generation. |
| Target | Tab, popup or window mapped to a browser target and attachment generation. Track opener, lifecycle and visibility. Do not select a newly opened target implicitly. |
| Frame/document | Parent chain, target session, security origin and document generation. Cross-process frames may move between targets. |
| Observation | Immutable bounded view at a revision, with filter, provenance and a policy epoch. A revision is a controller checkpoint, never an atomic snapshot of the web. |
| Ref | Short session-local alias tied to a specific target, frame, document and node incarnation. No capability conferred by possession. |
| Artifact | Opaque owner-bound handle, media type, byte count, integrity digest where safe, policy epoch and expiry. Never a host path or global cache key. |

## Execution modes

- **One request** via `run --json`. Include a bounded batch for known steps. Inline results must stand alone after cleanup.
- **Interactive** via `schlub stdio`, `schlub mcp` or the Rust client over stdio. Reuse one browser across turns. A second client launches a separate controller. Keep child reaping and signal handling in the subprocess ([D10](decisions/D10-contract-and-adapters.md)).
- **Remote host** uses exactly the same local modes. The harness arranges placement, authenticated transport if needed, supervision and teardown. A broken bridge after send leaves the result uncertain. Never reconnect and replay a mutation. No native network endpoint, background registry or cross-process profile reuse.

The operator isolates mutually untrusted jobs at OS level. Independent processes under a common user are insufficient. The browser sandbox and exact origin policy complement an independent [network boundary](security.md#policy-enforcement). S1–S3 rely on a fixture runner for outer isolation.

### Target routing from S4

Keep one ordered writer across tabs. The adapter maps each engine event to its attachment generation before touching document state. Arm opener, dialog and transfer observers before input. A new target begins inaccessible until attachment, policy and instrumentation succeed. On detach, origin change, swap, crash or ambiguous event ordering invalidate affected handles and reject late events. Never infer a destination from window focus. Resolve a locator in its explicit document and recheck every ancestor frame before dispatch. Keep event reads and cancellation independent of the page queue.

## Launch and transport

- Resolve a trusted engine path, verify supported build and sandbox readiness. Launch without inherited application secrets or arbitrary user flags. Deny downloads unless explicitly granted and a unique data root. Apply process, memory, disk and network limits before browser work.
- Prefer `--remote-debugging-pipe` on Linux. Pass only the intended descriptor ends, set close-on-exec elsewhere, handle partial reads and writes, and cap NUL-delimited JSON before parsing. Never scan for existing Chrome sessions. [Chrome's debugging changes](https://developer.chrome.com/blog/remote-debugging-port) reinforce the need for a dedicated user data directory.
- Negotiate version and probe required capabilities using a blank page. S2 implements this as a compiled-in compatibility manifest plus capability checks; see [compatibility](compatibility.md). Separate hard startup failures from optional features. Discover existing targets, subscribe before creating new ones and reconcile races. Use [flattened sessions and recursive auto-attach](https://raw.githubusercontent.com/ChromeDevTools/devtools-protocol/master/pdl/domains/Target.pdl) for related targets. Do not leave paused workers stranded. Track service workers for lifecycle and policy without presenting them as tabs.
- One reader demultiplexes responses by connection generation, request ID and expected session. One bounded writer prioritizes control traffic. Register pending calls before send. Remove entries on timeout and discard late responses. Never block the reader on an agent, image encoder or dialog. A transport failure fails pending calls according to dispatch state and invalidates all browser handles.
- Subscribe to Page, Runtime, DOM and lifecycle signals selectively. Enable Network, CSS and deeper inspection only for an active need. Avoid collecting bodies or headers. Release remote object groups after inspection. Protocol access belongs exclusively to reviewed internal operations.

## From a page to an observation

Use accessibility (AX) roles, names, relationships and states for the default view. Join to DOM backend nodes when possible. Preserve headings, frame boundaries, relevant labels, selected options, validation messages and live regions. Collapse irrelevant wrappers and repeated siblings with counts and a continuation. Never drop an ambiguity just to meet a budget. Some AX nodes have no actionable DOM counterpart. Mark them read-only. [AX enablement](https://raw.githubusercontent.com/ChromeDevTools/devtools-protocol/master/pdl/domains/Accessibility.pdl) has a cost. Measure on-demand versus maintained trees.

Keep the S3 structure view on the shared index. For additional layout facts evaluate scoped DOM traversal or [DOMSnapshot](https://raw.githubusercontent.com/ChromeDevTools/devtools-protocol/master/pdl/domains/DOMSnapshot.pdl) with an explicit property list. For text prefer visible rendered text with source boundaries. Mark inferred interactivity separately. Include open shadow roots and slot composition where observable. Indicate missing coverage for closed internals, canvas, virtualized lists and unavailable frames. Offer a crop or scoped read. Never invent invisible rows.

S3 reads the full AX tree on demand and caches filtered revisions. Keep events as hints. Compare canonical records keyed by incarnation, including moves. Never diff an incomplete base. A new document, filter, invalid scope, permission change or expired base requires a fresh read. S4 must allow useful bounded reads before a full reply exceeds transport limits. Measure scoped collection against the existing path. Preserve context needed for strict matches, flag missing coverage and refuse uncertain actions. Add maintained state only if it wins with exact reconstruction under mutation and bounded memory.

## Identity and targeting

Map a compact monotonic ref to the underlying node plus a fingerprint of role, name, key associations and scope. Keep it stable across observations when identity and semantics survive. Do not reuse retired aliases. Retire on detach, relevant semantic change, recycled list content, document replacement, history restoration with uncertain identity, process swap, handoff or lost event integrity. Same-document URL changes trigger revalidation. A changed checked state alone need not retire an input.

Resolve refs within their original frame. Confirm attachment, semantics, origin, geometry and policy immediately before input. If identity is uncertain, stop and return a small fresh neighborhood. No fuzzy retargeting. Semantic locators require exactly one match, except explicit multi-row reads. Cross-origin inspection requires an allowed frame and a supported attachment. A browser protocol's technical reach never implies permission.

## Action algorithm

1. Authenticate, validate schema, reserve quotas and check the request ledger. Serialize mutations per session. Queue time counts against the monotonic deadline.
2. Resolve the target and arm event listeners and the requested postcondition before dispatch. Capture pre-state so an already true condition is distinguishable from a change.
3. Check operation-specific enabled, editable, visible and stable criteria. Scroll nested containers and ancestor frames as needed, recompute transforms, and hit-test through ancestors for occlusion. Use two consecutive stable layout samples for pointer actions where practical. Fall back to bounded resampling for throttled frames. Never force through an overlay.
4. Check exclusive control, policy epoch, document and destination again. Record the dispatch boundary before the first possible side effect. Use browser input events. Always release pressed keys and pointers on termination when safe. Report partial sequences.
5. Observe expected evidence using event wakeups and bounded predicate sampling. Verify input value or selected state where safe. For clicks report dispatch separately from observed navigation, requested condition or application outcome. Network quiet is optional evidence. Long polling or animations cannot hold a wait open indefinitely.
6. Return bounded evidence and a continuation or a typed failure. Re-resolve safe preconditions only within budget. Never automatically repeat a dispatched mutation. A stale result, missed deadline or disconnect after dispatch can mean an unknown outcome.

As built in S3 ([actionability](actionability.md), [D11](decisions/D11-observation-loop.md)): step 3 runs as a bounded loop that re-resolves and resamples until the deadline. Step 4 is enforced in the page by a dispatch guard. Its capture listeners are installed in Schlub's isolated world when each document is created, before page scripts. Coverage varies by action. Keyboard input checks focus, and the initial blank document lacks the same listener ordering. See the linked matrix for limits. A block that provably reached no page code is retried within the deadline. Any other block is reported as an unknown effect and never repeated.

Use the same state machine for batches. Reserve a lane for cancellation, intervention fencing, dialog resolution and shutdown so blocked work cannot deadlock its own remedy. Pause or terminate the original request at a dialog and return its handle. Never allow an unrelated write to race the blocked step.

## Persistence, events and limits

Use an ordered per-session sequence and bounded replay ring. Lifecycle, permission and target loss invalidate dependent caches synchronously. Coalesce high-rate visual and layout events. If continuity breaks, emit a gap and require a refresh. Saturation of the internal control queue invalidates the session instead of dropping a critical event. Backpressure must bound memory before allocation, including base64 expansion and image decompression.

[Current limits](../src/limits.rs) include 16 waiting operations, 1,024 events, 4,096 ledger IDs and 32 full results. Never silently evict ID protection. Report exhaustion early enough to end cleanly. S5 must exercise long sessions and rotation at the limit. Soak tests should include controlled lifetime changes. Budget aggregate bytes as well as object counts across all targets, queued responses, decoded pixels, files and retained views. Reject excess work with safe recovery advice.

On ordinary EOF drain admitted work within deadlines. Signal or lost output cancels outstanding work. Stop the browser, reap owned processes and remove disposable data. After abrupt death the operator may need to reclaim proven leftovers. Never act on a stale PID, guessed directory prefix or caller path. On process loss, treat pending dispatch as unknown. A per-lifetime receipt is useful evidence but cannot establish exactly-once effects across restarts. [Intervention](intervention.md) additionally fences delivery, including cached bodies and event readers, before a human acts.

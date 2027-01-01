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
| Target | Tab, popup or window mapped to a browser target and attachment generation. Track opener, lifecycle and visibility. Do not select a newly opened target implicitly. Only the foreground target gets focus emulation ([D14](decisions/D14-foreground-focus.md)). |
| Frame/document | Parent chain, target session, security origin and document generation. Cross-process frames may move between targets. |
| Observation | Immutable bounded view at a revision, with filter, provenance and a policy epoch. A revision is a controller checkpoint, never an atomic snapshot of the web. |
| Ref | Short session-local alias tied to a specific target, frame, document and node incarnation. No capability conferred by possession. |
| Artifact | Opaque owner-bound handle, media type, byte count, integrity digest where safe, policy epoch and expiry. Never a host path or global cache key. |

## Execution modes

- **One request** via `run --json`. Include a bounded batch for known steps. Inline results must stand alone after cleanup.
- **Interactive** via `schlub stdio`, `schlub mcp` or the Rust client over stdio. Reuse one browser across turns. A second client launches a separate controller. Keep child reaping and signal handling in the subprocess ([D10](decisions/D10-contract-and-adapters.md)).
- **Remote host** uses exactly the same local modes. The harness arranges placement, authenticated transport if needed, supervision and teardown. A broken bridge after send leaves the result uncertain. Never reconnect and replay a mutation. No native network endpoint, background registry or cross-process profile reuse.

The operator isolates mutually untrusted jobs at OS level. Independent processes under a common user are insufficient. The browser sandbox and exact origin policy complement an independent [network boundary](security.md#policy-enforcement). S1–S3 rely on a fixture runner for outer isolation.

### Foreground focus today

[Session attach](../src/browser/session.rs) runs `Page.bringToFront` and enables `Emulation.setFocusEmulationEnabled` on the single headless target before navigation. Both are required. The page sees focus from its first script and focus handlers run when the element is focused, including after renderer replacement. Preserve the [probe and event-order tests](decisions/D14-foreground-focus.md#evidence). Focus handlers can change options or replace a control before input. Revalidate after focus. The [compatibility check](compatibility.md) covers the initial document only.

### Target routing from S4

Extend D14 to one foreground tab across windows. Serialize switches, block input while switching and verify the old and new targets before resuming. Background targets must have emulation off. Treat D14’s proposed command order as a hypothesis to test against a headed reference. Separate protocol commands cannot guarantee an atomic handoff. Check for transient double focus, missing blur, late events and lost targets. Stop on uncertain ownership. Measure visibility separately. A background headless tab may remain visible. Revisit these assumptions for a headed S9 surface.

As built in S4b ([record](s4b.md), [tabs](../src/browser/tabs.rs), [frames](../src/browser/frames.rs)): one tab registry per browser is the single consumer of browser events and owns every page target. New tabs and out-of-process frames are attached paused and set up before their first script. A switch sends the old tab to the background first, then presents the new one. Input is refused until `document.hasFocus()` confirms both. Every document of a tab has a slot that is never reused, and node keys carry it, so a ref cannot resolve in another document. Measured: no transient double focus in any recorded switch. The headed focus order is kept, but where visibility events fall cannot be ordered ([transition order](s4b.md#transition-order)). Background tabs are `hidden`; a background window is minimized to get there.

Keep one ordered writer across tabs. The adapter maps each engine event to its attachment generation before touching document state. Arm opener, dialog and transfer observers before input. A new target begins inaccessible until attachment, policy and instrumentation succeed. On detach, origin change, swap, crash or ambiguous event ordering invalidate affected handles and reject late events. Never infer a destination from window focus. Resolve a locator in its explicit document and recheck every ancestor frame before dispatch. Keep event reads and cancellation independent of the page queue.

## Authenticated task lifetime

**Conditional S9 design.** Reuse the existing controller, private browser pipe and bounded ledger. The [current launcher](../src/engine/launch.rs) runs headless with a cleared environment. An isolated headed launch and a separately trusted user surface require new evidence. Keep this optional so ordinary agents need no display, companion, persistent service or identity store.

Distinguish the browser's live site session from the agent's authorization generation. At the [sign-in boundary](intervention.md#delegation-after-sign-in), replace any agent-prepared browser with a clean human-controlled one. Only a separately approved transition may retain that human-established browser while issuing a fresh agent generation. Use one writer at a time. Close the old tree before starting another. Keep the temporary root private until destruction. No persisted login, raw session transfer or automatic restart.

The controller holds one in-memory grant per delegated generation. Its effective scope is the intersection of the operator ceiling, reviewed workflow, site-enforced permissions and explicit human choice. Bind it to the originating client, trusted peer, task, account, tenant, role, origins, permitted resources, interactions, output classes and recipient, budgets and monotonic expiry. The host supplies trusted facts and isolation. Schlub must be able to verify that they still apply or stop.

For a first deployment prefer a dedicated research workspace where the application fixes the tenant, data set and maximum permissions for the entire session and disallows account switching or privilege elevation. Verify the assignment through a trusted host integration independent of page content. Bind its policy version and validity to the grant. Check that binding before every dispatch and release, and fence on invalidation, expiry or loss of the evidence source. If permissions can change, the site must enforce the bound limits on every request and provide trustworthy current scope evidence. A polling interval alone leaves a race. Where the application cannot uphold that guarantee, decline access. No universal browser signal proves a business role.

- **Before dispatch** check the current generation, live operator connection, remaining time and counters, target, document, frame ancestry, destination and permitted operation. Check at admission and again at use, including each batch step. For the research candidate permit only search, pagination and citation reads. Resolve existing strict actions against a closed set of approved controls and fields in the qualified workspace. Issue scoped refs only for those controls. Never accept an arbitrary URL, locator or key sequence as a substitute. A label alone cannot prove what a control does.
- **Before delivery** restrict observation, extraction, errors and receipts to permitted fields and recheck authorization at the output boundary. Apply cumulative budgets across calls, cursors and replay. Expose only the permitted search controls, bounded result fields and coarse navigation state. No unrestricted observation, alternate selectors, predicate probes, screenshots, raw links, downloads, diagnostics or artifact access. If a response cannot be safely projected, withhold it. Keep login and work origins separate, including popups, workers and identity redirects.
- **On revocation** serialize the fence with dispatch and final delivery. Include the [controller's](../src/controller.rs) independent event reads and ledger replay path, even when no page action is queued. Drop buffered bodies, retain only safe effect receipts and ID tombstones, and terminate the tree. No in-process boundary can retract bytes already handed to a host or undo requests already sent. Closing the browser does not guarantee server logout.

See [D16](decisions/D16-authenticated-browsing.md) for the evidence required from the site. If a site cannot bound the account or a host cannot isolate the agent, only human completion or refusal remains.

## Launch and transport

- Resolve a trusted engine path, verify supported build and sandbox readiness. Launch without inherited application secrets or arbitrary user flags. Deny downloads unless explicitly granted and a unique data root. Apply process, memory, disk and network limits before browser work.
- Prefer `--remote-debugging-pipe` on Linux. Pass only the intended descriptor ends, set close-on-exec elsewhere, handle partial reads and writes, and cap NUL-delimited JSON before parsing. Never scan for existing Chrome sessions. [Chrome's debugging changes](https://developer.chrome.com/blog/remote-debugging-port) reinforce the need for a dedicated user data directory.
- Negotiate version and probe required capabilities using a blank page. S2 implements this as a compiled-in compatibility manifest plus capability checks; see [compatibility](compatibility.md). Separate hard startup failures from optional features. Discover existing targets, subscribe before creating new ones and reconcile races. Use [flattened sessions and recursive auto-attach](https://raw.githubusercontent.com/ChromeDevTools/devtools-protocol/master/pdl/domains/Target.pdl) for related targets. Do not leave paused workers stranded. Track service workers for lifecycle and policy without presenting them as tabs.
- One reader demultiplexes responses by connection generation, request ID and expected session. A reply larger than the frame cap (16 MiB) fails only the call it answers: the reader reads its id from the frame's first bytes and discards the rest without parsing it. A paused request (`Fetch.requestPaused`) is read as it arrives: the reader keeps the six short fields the policy needs and passes over the headers and the body, so a request of any size is decided without collecting its body ([`src/cdp/paused.rs`](../src/cdp/paused.rs)). The quiet stop's request events leave bodies out, except for a form that navigates: Chrome sends that one anyway, within the frame cap. Any other oversized event still ends the connection, because nothing can say what it would have changed, except the request events behind the quiet stop, which are dropped. One bounded writer prioritizes control traffic. Register pending calls before send. Remove entries on timeout and discard late responses. Never block the reader on an agent, image encoder or dialog. A transport failure fails pending calls according to dispatch state and invalidates all browser handles.
- Subscribe to Page, Runtime, DOM and lifecycle signals selectively. Enable Network, CSS and deeper inspection only for an active need. Avoid collecting bodies or headers. Release remote object groups after inspection. Protocol access belongs exclusively to reviewed internal operations.

## From a page to an observation

Use accessibility (AX) roles, names, relationships and states for the default view. Join to DOM backend nodes when possible. Preserve headings, frame boundaries, relevant labels, selected options, validation messages and live regions. Collapse irrelevant wrappers and repeated siblings with counts and a continuation. Never drop an ambiguity just to meet a budget. Some AX nodes have no actionable DOM counterpart. Mark them read-only. [AX enablement](https://raw.githubusercontent.com/ChromeDevTools/devtools-protocol/master/pdl/domains/Accessibility.pdl) has a cost. Measure on-demand versus maintained trees.

Keep the S3 structure view on the shared index. For additional layout facts evaluate scoped DOM traversal or [DOMSnapshot](https://raw.githubusercontent.com/ChromeDevTools/devtools-protocol/master/pdl/domains/DOMSnapshot.pdl) with an explicit property list. For text prefer visible rendered text with source boundaries. Mark inferred interactivity separately. Include open shadow roots and slot composition where observable. Indicate missing coverage for closed internals, canvas, virtualized lists and unavailable frames. Offer a crop or scoped read. Never invent invisible rows.

S3 reads the full AX tree on demand and caches filtered revisions. Keep events as hints. Compare canonical records keyed by incarnation, including moves. Never diff an incomplete base. A new document, filter, invalid scope, permission change or expired base requires a fresh read. Since S4a a reply above the 16 MiB transport limit fails only its call. A page too large to read whole is refused with suggested parts, and a countable scope or `within` is then read on its own (`Accessibility.queryAXTree` under the part's root plus its ancestor chain), while uniqueness is still counted over the whole document. Below the limit a scoped read still filters the full read; reading the part alone is the `scoped-reads` experiment ([measurements](s4a.md#experiments)). Preserve context needed for strict matches, flag missing coverage and refuse uncertain actions. Add maintained state only if it wins with exact reconstruction under mutation and bounded memory.

## Identity and targeting

Map a compact monotonic ref to the underlying node plus a fingerprint of role, name, key associations and scope. Keep it stable across observations when identity and semantics survive. Do not reuse retired aliases. Retire on detach, relevant semantic change, recycled list content, document replacement, history restoration with uncertain identity, process swap, handoff or lost event integrity. Same-document URL changes trigger revalidation. A changed checked state alone need not retire an input.

Resolve refs within their original frame. Confirm attachment, semantics, origin, geometry and policy immediately before input. If identity is uncertain, stop and return a small fresh neighborhood. No fuzzy retargeting. Semantic locators require exactly one match, except explicit multi-row reads. Cross-origin inspection requires an allowed frame and a supported attachment. A browser protocol's technical reach never implies permission.

## Action algorithm

1. Authenticate, validate schema, reserve quotas and check the request ledger. Serialize mutations per session. Queue time counts against the monotonic deadline.
2. Resolve the target and arm event listeners and the requested postcondition before dispatch. Record the initial state and distinguish an already true condition from a later change.
3. Check operation-specific enabled, editable, visible and stable criteria. Scroll nested containers and ancestor frames as needed, recompute transforms, and hit-test through ancestors for occlusion. Use two consecutive stable layout samples for pointer actions where practical. Fall back to bounded resampling for throttled frames. Never force through an overlay.
4. For S4a, re-establish the verification baseline after preparatory scrolling and before the intended input. Keep the original requested revision distinct. If an observed change cannot be separated from preparation, withhold verification. Check exclusive control, policy epoch, document and destination again. Record the dispatch boundary before the first possible side effect. Use browser input events. Always release pressed keys and pointers on termination when safe. Report partial sequences.
5. Observe expected evidence using event wakeups and bounded predicate sampling. Verify input value or selected state where safe. For clicks report dispatch separately from observed navigation, requested condition or application outcome. Network quiet is optional evidence. Long polling or animations cannot hold a wait open indefinitely.
6. Return bounded evidence and a continuation or a typed failure. Re-resolve safe preconditions only within budget. Never automatically repeat a dispatched mutation. A stale result, missed deadline or disconnect after dispatch can mean an unknown outcome.

As built in S3 ([actionability](actionability.md), [D11](decisions/D11-observation-loop.md)): step 3 runs as a bounded loop that re-resolves and resamples until the deadline. The dispatch guard covers input targeting in step 4. Since S4a the expectation is sampled again immediately before input, after preparatory scrolling and focusing, and `changedSince` is rebased to that sample; S3 sampled it before preparation, which caused the [T8 false verification](comparison.md#merged-build-follow-up). Its capture listeners are installed in Schlub's isolated world when each document is created, before page scripts. Coverage varies by action. Keyboard input checks focus, and the initial blank document lacks the same listener ordering. See the linked matrix for limits. A block that provably reached no page code is retried within the deadline. Any other block is reported as an unknown effect and never repeated.

Use the same state machine for batches. Reserve a lane for cancellation, intervention fencing, dialog resolution and shutdown so blocked work cannot deadlock its own remedy. Pause or terminate the original request at a dialog and return its handle. Never allow an unrelated write to race the blocked step.

## Persistence, events and limits

Use an ordered per-session sequence and bounded replay ring. Lifecycle, permission and target loss invalidate dependent caches synchronously. Coalesce high-rate visual and layout events. If continuity breaks, emit a gap and require a refresh. Saturation of the internal control queue invalidates the session instead of dropping a critical event. Backpressure must bound memory before allocation, including base64 expansion and image decompression.

[Current limits](../src/limits.rs) include 16 waiting operations, 1,024 events, 4,096 ledger IDs and 32 full results. Never silently evict ID protection. Report exhaustion early enough to end cleanly. S5 must exercise long sessions and rotation at the limit. Soak tests should include controlled lifetime changes. Budget aggregate bytes as well as object counts across all targets, queued responses, decoded pixels, files and retained views. Reject excess work with safe recovery advice.

On ordinary EOF drain admitted work within deadlines. For protected work, EOF revokes access immediately. Signal or lost output cancels outstanding work. Stop the browser, reap owned processes and remove disposable data. After abrupt death the operator may need to reclaim proven leftovers. Never act on a stale PID, guessed directory prefix or caller path. On process loss, treat pending dispatch as unknown. A per-lifetime receipt is useful evidence but cannot establish exactly-once effects across restarts. [Intervention](intervention.md) additionally fences delivery, including cached bodies and event readers, before a human acts.

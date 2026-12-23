# Runtime architecture

The first build is a disposable local controller. Add a supervisor only when reusable identities are in scope. Preserve the same operations, deadlines, policy decisions and result semantics across lifetimes. Keep the agent-facing path independent of the engine protocol.

## Ownership and data flow

```text
agent / host
  CLI, MCP stdio, Rust client           optional authenticated remote gateway
               \                        /
           typed request boundary and budget checks
                            |
          principal + grants + session router
                            |
           per-session ordered command executor
               |                         |
       observation and evidence      policy check at dispatch
               |                         |
          trusted controller / private CDP adapter
                            |
             sandboxed Chromium process tree
                            |
                operator network boundary

trusted user surface <--> privileged broker <--> exclusive controller lease
                               |
                     keyring / authenticator
```

The diagram shows logical ownership. In protected mode the agent process has access only to the scoped tool interface. It cannot reach broker, controller or browser internals through shared files, debugging or other OS channels. A broker is a separate authenticated service. An extra subcommand under the agent's Unix account cannot establish this boundary. See [security](security.md).

| Object | Scope and invariant |
| --- | --- |
| Principal | Derived from the trusted channel and operator policy. Cannot be supplied by a page or request field. |
| Identity | One owner, storage partition, policy and browser process tree. Disposable by default. Persistent identities have an exclusive data-directory lock. |
| Session | Expiring lease on an identity with one writer and a command queue. Default one session per identity. No implicit sharing between independent agents. |
| Target | Tab, popup or window mapped to a browser target and attachment generation. Track opener, lifecycle and visibility. Do not select a newly opened target implicitly. Exactly one tab is in the foreground: brought to the front with focus emulation on, so its pages see a focused window as in a person's browser; background tabs have focus emulation off ([D14](decisions/D14-foreground-focus.md)). |
| Frame/document | Parent chain, target session, security origin and document generation. Cross-process frames may move between targets. |
| Observation | Immutable bounded view at a revision, with filter, provenance and a policy epoch. A revision is a controller checkpoint, never an atomic snapshot of the web. |
| Ref | Short session-local alias tied to a specific target, frame, document and node incarnation. No capability conferred by possession. |
| Artifact | Opaque owner-bound handle, media type, byte count, integrity digest where safe, policy epoch and expiry. Never a host path or global cache key. |

## Execution modes

1. **One shot.** Open a fresh directory, launch one child tree, execute a job, serialize results and reap on every path. The Rust caller and stdio adapter can hold the disposable session open for several turns. No daemon needed.
2. **Resident.** An explicitly started per-operator service owns the socket, identity registry, admission limits and idle timers. Launch workers lazily. A client reconnects with valid authorization, never by guessing an ID. The service may restore an explicitly selected profile after clean shutdown. It must allocate fresh runtime IDs and report lost ephemeral state.
3. **Managed.** An authenticated gateway forwards typed operations to isolated workers over private channels. Pin a session to its worker, bound each tenant's queue and fail closed on lease loss. No raw CDP, profile mounts or arbitrary reverse proxy. Start single-host. Horizontal scheduling requires proven demand and fenced ownership.

S2 implements one-shot mode for all four adapters: `run --json` (one request), and `schlub stdio`, `schlub mcp` and the Rust client (one disposable session held across turns). There is no daemon. See [D10](decisions/D10-contract-and-adapters.md).

Use process-per-identity first. [Browser contexts](https://playwright.dev/docs/browser-contexts) can separate ordinary storage for test variants under one principal. They share a crash and resource domain. Never pool distinct security principals in one browser. Independent launches still need OS isolation for hostile users.

## Launch and transport

- Resolve a trusted engine path, verify supported build and sandbox readiness. Launch without inherited application secrets or arbitrary user flags. Use an empty download policy and a unique data root. Apply process, memory, disk and network limits before browser work.
- Prefer `--remote-debugging-pipe` on Linux. Pass only the intended descriptor ends, set close-on-exec elsewhere, handle partial reads and writes, and cap NUL-delimited JSON before parsing. Never scan for existing Chrome sessions. [Chrome's debugging changes](https://developer.chrome.com/blog/remote-debugging-port) reinforce the need for a dedicated user data directory.
- Negotiate version and probe required capabilities using a blank page. S2 implements this as a compiled-in compatibility manifest plus capability checks; see [compatibility](compatibility.md). Separate hard startup failures from optional features. Discover existing targets, subscribe before creating new ones and reconcile races. Use [flattened sessions and recursive auto-attach](https://raw.githubusercontent.com/ChromeDevTools/devtools-protocol/master/pdl/domains/Target.pdl) for related targets. Do not leave paused workers stranded. Track service workers for lifecycle and policy without presenting them as tabs.
- One reader demultiplexes responses by connection generation, request ID and expected session. One bounded writer prioritizes control traffic. Register pending calls before send. Remove entries on timeout and discard late responses. Never block the reader on an agent, image encoder or dialog. A transport failure fails pending calls according to dispatch state and invalidates all browser handles.
- Subscribe to Page, Runtime, DOM and lifecycle signals selectively. Enable Network, CSS and deeper inspection only for an active need. Avoid collecting bodies or headers. Release remote object groups after inspection. Protocol access belongs exclusively to reviewed internal operations.

## From a page to an observation

Use accessibility (AX) roles, names, relationships and states for the default view. Join to DOM backend nodes when possible. Preserve headings, frame boundaries, relevant labels, selected options, validation messages and live regions. Collapse irrelevant wrappers and repeated siblings with counts and a continuation. Never drop an ambiguity just to meet a budget. Some AX nodes have no actionable DOM counterpart. Mark them read-only. [AX enablement](https://raw.githubusercontent.com/ChromeDevTools/devtools-protocol/master/pdl/domains/Accessibility.pdl) has a cost. Measure on-demand versus maintained trees.

For structure use scoped DOM traversal or [DOMSnapshot](https://raw.githubusercontent.com/ChromeDevTools/devtools-protocol/master/pdl/domains/DOMSnapshot.pdl) with an explicit property list. For text prefer visible rendered text with source boundaries. Mark inferred interactivity separately. Include open shadow roots and slot composition where observable. Indicate missing coverage for closed internals, canvas, virtualized lists and unavailable frames. Offer a crop or scoped read. Never invent invisible rows.

Maintain a dirty set from frame, DOM, AX, focus, scroll, viewport, layout and navigation signals. Coalesce changes between checkpoints. Events are hints. Re-read relevant state at observation and dispatch. Compare canonical, already-filtered records keyed by incarnation. Emit additions, removals, moves and changed fields. Cache only bounded recent revisions. If filters, permissions, document generations or retained bases differ, request a fresh observation. If mutation races collection, retry once within deadline or mark the result unstable. No diff from an incomplete base without explicit coverage.

## Identity and targeting

Map a compact monotonic ref to the underlying node plus a fingerprint of role, name, key associations and scope. Keep it stable across observations when identity and semantics survive. Do not reuse retired aliases. Retire on detach, relevant semantic change, recycled list content, document replacement, history restoration with uncertain identity, process swap, handoff or lost event integrity. Same-document URL changes trigger revalidation. A changed checked state alone need not retire an input.

Resolve refs within their original frame. Confirm attachment, semantics, origin, geometry and policy immediately before input. If identity is uncertain, stop and return a small fresh neighborhood. No fuzzy retargeting. Semantic locators require exactly one match, except explicit multi-row reads. Cross-origin inspection requires an allowed frame and a supported attachment. A browser protocol's technical reach never implies permission.

## Action algorithm

1. Authenticate, validate schema, reserve quotas and check the request ledger. Serialize mutations per session. Queue time counts against the monotonic deadline.
2. Resolve the target and arm event listeners and the requested postcondition before dispatch. Capture pre-state so an already true condition is distinguishable from a change.
3. Check operation-specific enabled, editable, visible and stable criteria. Scroll nested containers and ancestor frames as needed, recompute transforms, and hit-test through ancestors for occlusion. Use two consecutive stable layout samples for pointer actions where practical. Fall back to bounded resampling for throttled frames. Never force through an overlay.
4. Check the writer lease, policy epoch, document and destination again. Record the dispatch boundary before the first possible side effect. Use browser input events. Always release pressed keys and pointers on termination when safe. Report partial sequences.
5. Observe expected evidence using event wakeups and bounded predicate sampling. Verify input value or selected state where safe. For clicks report dispatch separately from observed navigation, requested condition or application outcome. Network quiet is optional evidence. Long polling or animations cannot hold a wait open indefinitely.
6. Return bounded evidence and a continuation or a typed failure. Re-resolve safe preconditions at most twice within budget. Never automatically repeat a dispatched mutation. A stale result, missed deadline or disconnect after dispatch can mean an unknown outcome.

As built in S3 ([actionability](actionability.md), [D11](decisions/D11-observation-loop.md)): step 3 runs as a bounded loop that re-resolves and resamples until the deadline. Step 4 is enforced in the page by a dispatch guard. Its capture listeners are installed in Schlub's isolated world when each document is created, before page scripts. Armed just before input, the guard stops any trusted input that would land on a different node, or on the same node in a different context. A block that provably reached no page code is retried within the deadline. Any other block is reported as an unknown effect and never repeated.

Use the same state machine for batches. Reserve a lane for cancellation, broker fencing, dialog resolution and shutdown so blocked work cannot deadlock its own remedy. Pause or terminate the original request at a dialog and return its handle. Never allow an unrelated write to race the blocked step.

## Persistence, events and limits

Use an ordered per-session sequence and bounded replay ring. Lifecycle, permission and target loss invalidate dependent caches synchronously. Coalesce high-rate visual and layout events. If continuity breaks, emit a gap and require a refresh. Saturation of the internal control queue invalidates the session instead of dropping a critical event. Backpressure must bound memory before allocation, including base64 expansion and image decompression.

Proposed starting defaults are one active mutation per session, 16 queued operations per session, four browser trees per local service, 15 minutes idle and 1,024 compact events per ring. Calibrate under [load tests](benchmarks.md). Apply fair scheduling across principals, separate CPU and capture limits, and enforce byte, target, artifact, disk and wall-time ceilings. Reject excess work with a retry hint. Reclaim expired artifacts and idle disposable sessions first. Never silently evict active work or downgrade isolation.

On clean close revoke leases, cancel waits, flush safe receipts, close browser, wait a bounded grace period, terminate the owned process group or cgroup, reap and clean disposable storage. On restart reconcile only positively owned resources. Do not kill by stale PID or delete a directory based on a client string. Quarantine uncertain locks and damaged profiles. Keep previous metadata readable through a tested migration or explicit rollback path. Persistent profile upgrades may be one-way. Never open a newer profile with an older engine without a verified recovery procedure.

A service journal records request identity, a private keyed digest of normalized non-secret parameters, dispatch state and safe receipt under a bounded retention policy. Fence restart with a new generation. A pending dispatch at a crash becomes unknown. The journal cannot certify external exactly-once effects. Disposable mode makes no recovery promise after process exit.

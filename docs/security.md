# Security architecture and threat model

This proposal has yet to undergo security review. The first stages are for synthetic data on controlled sites. Protected capabilities remain unavailable until their gates pass. A browser controlled by a model is a powerful deputy even without direct access to credentials.

## Claims and limits

| Mode | Intended assurance | Explicit limits |
| --- | --- | --- |
| Disposable developer | Dedicated profile, sandbox, limited operations and bounded outputs. No intentional secret intake. | A caller with shell access as the controller's OS user can read its files or change its environment. Use synthetic data and isolated networks. |
| Managed agent | Authenticated calls, isolated workers, scoped storage, enforced egress and resource limits. | Authorized page content can be sensitive. A permitted site can change state through apparently harmless interactions. |
| Protected ceremony | A trusted component accepts user input with agent access fenced. Return an allowlisted outcome only. | The receiving site, browser, OS and broker may see the input. No guarantee against a malicious recipient, compromised trusted component, timing inference or subsequent site disclosure. |
| Delegated authenticated task | Separately authorized, narrow, time-limited post-login capability. | Acting through a session can be as powerful as knowing the password. General access can reveal private data or authorize changes. Never promise secret non-disclosure for arbitrary future pages. |

Strongest mode ends the protected browser after the ceremony and releases only a coarse outcome. If a task requires generic control of the same authenticated site, explain the expanded risk to the user and obtain a distinct grant, or retain human control. A policy requiring absolute confidentiality may preclude resumption altogether.

## Adversaries and boundaries

Assume hostile page text, pixels, frames, redirects, workers, files and site scripts. Assume a mistaken or compromised agent, malicious co-tenants and untrusted clients. Protect identity data, credentials, private content, user intent, transaction integrity, host resources, approval devices and audit records. Trust the configured operator, patched host and browser sandbox, isolated controller, broker, user device and authenticators for their roles. The model, tool descriptions supplied by sites, ordinary agent UI, filenames and agent-provided explanations are never authorities.

| Risk | Required control | Residual risk or stop condition |
| --- | --- | --- |
| Page induces an agent to change policy or send data | Tag and delimit every page-derived field, keep site data out of instructions and tool metadata, enforce grants independently at dispatch, limit outbound destinations and cross-task data flows | Labels cannot prevent [indirect prompt injection](https://cheatsheetseries.owasp.org/cheatsheets/LLM_Prompt_Injection_Prevention_Cheat_Sheet.html). The agent may have other tools outside Schlub. Use a host sandbox for those too. |
| Cross-identity access or resource exhaustion | Authenticate before lookup, namespace all handles, separate OS workers and data roots, verify peers, bound queues, processes, memory, disk, captures and network | Shared UID, mounts, display, session bus or debug access can defeat isolation. Refuse protected mode if isolation cannot be demonstrated. |
| Browser reaches host services or unintended destinations | Use an independent network boundary with controlled DNS and connect-time destination checks for all processes, redirects, child frames, workers, WebSockets and alternate transports. Deny private, link-local, metadata and local services by default in managed mode | CDP interception alone cannot enforce this. Block unmediated egress including UDP paths or declare the profile unavailable. Local test servers need a separate exact grant. |
| User intent changes before dispatch | Bind approvals to the current immutable scope and recheck on use. Fence previous writers and expire on changes. | Site state can change after checking. If authoritative action details cannot be bound, require human completion. |
| Data appears in output or diagnostics | Policy-filter before caching, serialization and artifact creation. Suppress entire channels during a ceremony. Use synthetic canaries across all sinks. | Redaction cannot reliably recognize arbitrary secrets, transformed data or pixels. Do not let protected data enter general output paths. |
| Unsafe files and active content | Opaque file grants, separate quarantine, size and MIME limits, no automatic open or execute, isolated parsers and explicit export | A permitted file can still be hazardous. Refuse formats outside the tested boundary. |
| Loss of a controller, device or authorization | Short leases, revocation checks, exclusive ownership, durable spent-ticket state and fail-closed recovery | Cancellation after dispatch cannot retract a transaction. Require reconciliation. |

## Policy enforcement

Derive the principal from authenticated transport. A grant binds principal, identity, session generation, permitted operation, top-level origin, allowed frame origins, destination class, expiry, usage count and data-release scope. Deny by default. Intersect operator policy, user grant and requested scope. Revalidate on every use, redirect, target switch, popup, active stream and artifact read. Close or fence on revocation. Never accept a caller's statement that approval occurred.

Parse origins with browser-compatible normalization. Compare exact scheme, normalized host and effective port, show internationalized names alongside ASCII, and display frame and top-level origins separately. No suffix matching, wildcard future grants or opaque-origin credential release. Require valid HTTPS for secrets. Deny arbitrary file, internal, script and data navigations. Treat inherited and blob origins conservatively. Validate actual committed origin, form destination and frame ancestry. Abort on ambiguity, certificate errors or unexpected redirects. Federated identity flows require an explicit sequence of approved origins or a fully human ceremony.

S1–S4 must run only with operator-controlled fixtures in an isolated environment. Ordinary managed browsing needs the S5 boundary. Do not add a convenience switch that disables the [Chromium Linux sandbox](https://chromium.googlesource.com/chromium/src/+/main/sandbox/linux/). Run unprivileged. Isolate filesystem, temporary storage, IPC, display, D-Bus, process visibility and debugging. Keep the browser's private pipe with the controller. Never attach to a user's daily profile. Default-deny clipboard, camera, microphone, location, USB, notifications, extensions and external handlers. Review explicit, expiring device grants independently.

## Trusted handoff protocol

1. **Request.** Agent supplies a purpose enum and optional target. Controller derives site, identity alias and action details from trusted state. Rate-limit prompts. Return a non-authorizing ticket. A human can also initiate or cancel independently.
2. **Fence.** Increment the policy epoch, stop admission, settle or mark uncertain any in-flight effect, revoke all agent leases, cancel batches and subscriptions, stop recording, invalidate refs, cursors and artifact access, and drain or discard pending output. Cover every tab, popup, worker and reader. The broker must receive positive acknowledgment before any input. If control is uncertain, destroy the session. Already delivered data cannot be recalled.
3. **Separate.** Prefer a clean protected browser under the broker with a trusted start URL and isolated display. Never type into an agent-prepared document by default. For necessary continuity, transfer an exclusive controller lease only after a reviewed transition. If a hidden script, prior modification or background activity cannot be excluded, require a fresh human-led flow. A headless browser cannot simply reveal a native window. Validate an isolated headed path or trusted private interactive stream. Do not copy cookies to bridge modes.
4. **Show and decide.** A desktop surface outside page chrome shows verified requester, exact origins, identity, purpose, data to share, expiry and consequences. Separate site-supplied labels. Require affirmative user action, with deny, timeout and cancel paths. No approvals through agent chat, DOM dialogs, terminal arguments, environment variables or agent-accessible clipboard.
5. **Use once.** Bind a high-entropy single-use ticket to channel, principal, browser generation, document, frame, intended recipient, action digest, expiry and nonce. Check live state again and atomically consume before release. Use trusted input or native authenticator UI. On crash, mismatch or uncertainty do not repeat. Record only a safe outcome.
6. **Finish.** Return one of pending, declined, expired, cancelled, completed, unconfirmed or unavailable. Completion means the ceremony ended. Verify application success separately where supported. Destroy the protected tree by default. For permitted resumption, require a new release decision, fresh lease, new observation base and minimum output. Do not replay queued actions, historical events or sensitive diffs. A timeout or broker loss leaves the agent fenced.

### Credential and challenge handling

Default to one-time human entry. For optional storage use a reviewed encrypted OS keyring backend through a private broker account. [Secret Service](https://specifications.freedesktop.org/secret-service/latest/) describes collections, prompts and lookup attributes. Verify backend encryption, unlock policy and process access separately. Use opaque lookup metadata. Never place secrets in attributes. A locked, missing or unverified backend means one-shot entry or refusal. No plaintext file fallback. Keep buffers short-lived, exclude core dumps, avoid copies and clear where feasible. Memory erasure across browser, swap and device cannot be guaranteed.

Future-use grants are separately visible, revocable and expiring, limited to one exact approved login workflow, identity and origin set. Default once. Require renewed confirmation on changed destinations, fields, policy, device or account. No standing payment approvals, one-time-code reuse or user-verification bypass. Never expose vault enumeration to the agent.

Use native [WebAuthn](https://www.w3.org/TR/webauthn-3/) ceremonies with real relying-party checks, user presence and verification. Passkeys remain with authenticators. A phone approving a Schlub request does not automatically act as a WebAuthn authenticator for a remote browser. Where platform support is missing, transfer to a compatible trusted surface or report unsupported. MFA push, OTP, recovery, CAPTCHA and account consent stay human-led. No reading SMS or mailboxes on the agent's behalf.

### Payments and consequential actions

Show merchant and recipient, currency and amount in exact minor units, item summary, fees, recurrence, destination, account alias and expiry on trusted UI. Bind to authoritative order or transaction ID and terms. Any change invalidates approval. Use a tested merchant integration or supported [Secure Payment Confirmation](https://www.w3.org/TR/secure-payment-confirmation/) flow where applicable. A DOM summary alone cannot bind the actual charge. Otherwise let the human complete checkout in isolation. Do not store card numbers or security codes. Obtain specialist review before accepting payment data. Apply equivalent confirmation to destructive or externally visible actions. A generic click classifier cannot identify every consequential action. Restrict authenticated automation to reviewed workflows when that distinction is necessary.

### Phone and remote operation

Start desktop-only. Later pair through a user-initiated authenticated channel with explicit device verification, short-lived enrollment, protected device keys, revocation and recovery. Use an established reviewed protocol and platform libraries. Never send secrets, privileged URLs or approval authority in notifications. No mandatory vendor relay. Offer a private network route to the broker. Show the complete trusted decision on the phone. Test offline, replay, stale-device and cancellation races. If the device cannot authenticate the broker, decline.

Remote control is disabled by default. Require encrypted transport, authenticated clients, scoped short-lived authorization, audience checks, origin validation, request limits, revocation and separate operator access. Follow [MCP HTTP transport](https://modelcontextprotocol.io/specification/latest/basic/transports/streamable-http), [authorization](https://modelcontextprotocol.io/specification/latest/basic/authorization) and [OAuth security guidance](https://www.rfc-editor.org/rfc/rfc9700.html). No token passthrough, public unauthenticated socket or implicit trust in proxy headers. Keep the user approval channel separate from the agent gateway.

## S1 implementation

The S1 controller (`schlub run --json`) applies these controls. The [S1 gate](../evidence/s1/README.md) and `tests/` check them.

- **Engine and sandbox.** It runs only an explicit `--engine` path or a known system install, never a `$PATH` search, wrapper script or download. No flag disables the sandbox. After launch, the controller requires at least one helper with seccomp mode 2 in a separate network namespace, and refuses to continue otherwise (`sandbox_unavailable`).
- **Process ownership.** The controller becomes a child subreaper. The browser gets its own session and process group, a parent-death signal, fd 3/4 pipes only and close-on-exec on every other descriptor. Cleanup kills the group before reaping the leader, kills adopted orphans and reaps everything within the documented grace. A safety net runs on drop.
- **Environment.** The browser's environment is replaced, not inherited. `HOME`, XDG directories, `TMPDIR` and the profile all point inside a fresh `mkdtemp` data root (mode 0700), which is removed at the end of the job. No display, session bus, proxy, credentials or `LD_*` variables reach it.
  - One deliberate exception: the fontconfig cache is shared under `$XDG_CACHE_HOME/schlub/fontconfig` (mode 0700, ownership checked) to avoid a 230 ms rebuild per launch. It holds metadata about installed fonts only. See [D1](decisions/D1-backend.md#findings-that-changed-the-implementation).
- **Origin policy.** The operator grants exact origins with `--allow-origin`. Jobs cannot widen them. Navigation targets are checked before dispatch. Browser-wide `Fetch` interception refuses every other request, including redirect hops, subresources and frames, before it leaves the browser. Host-resolver rules make every name except the granted hosts unresolvable. Downloads and permission prompts are denied.
  - As the table above says, CDP interception is not a network boundary. S1 therefore runs its gate in a loopback-only network namespace with a packet capture (`scripts/s1-gate.sh`).
- **Output.** Results never carry raw protocol errors, engine stderr or host paths. URLs are reduced to origin plus path. The semantic view never includes input values. Password fields return `human_required`. Results are capped at 64 KiB.

## S2 implementation

S2 keeps every S1 control and adds long-lived adapters (`schlub stdio`, `schlub mcp`, the Rust client). These checks are in `tests/s2_adapters.rs`, `tests/s2_compat.rs` and the [S2 gate](../evidence/s2/README.md).

- **Same policy on every adapter.** All four adapters hand the same typed request to one controller, which applies the same validation, origin grants, deadlines and output caps. No adapter has extra operations or a raw protocol route. MCP tools are generated from the same registry as the CLI schema.
- **Grants are fixed per process.** Origins come only from the operator's command line. No request, tool argument or MCP message can add an origin, choose a browser or change a limit.
- **Disposable session per lifetime.** A persistent adapter holds at most one browser session. It ends with `session close`, loss of the browser, a signal or end of input. A new session after a close starts from a fresh data root; nothing carries over except the font cache.
- **Strict framing.** stdio and MCP refuse an oversized frame before parsing it (260 KiB), and refuse duplicate keys, unknown members, batches where the revision forbids them and non-object params. Stdout carries protocol messages only; diagnostics go to stderr. The adapter tests require every stdout line to be a protocol message, including in the error and framing cases.
- **Bounded memory.** At most 16 operations wait for the session; the ledger holds 4,096 IDs and full results for only the latest 32.
- **No silent browser changes.** Browser compatibility is decided by the manifest compiled into the binary and by capability checks that cannot change page or server state ([compatibility](compatibility.md)). Schlub never downloads, installs, downgrades or switches a browser, and a browser that cannot start its sandbox is refused, whatever its version. An explicit `--engine` choice is never replaced.
- **No host paths to agents.** `describe`, `session info`, warnings and errors identify the browser by product and version only. Paths appear only in `schlub doctor`, which is for operators.
- **Uncertain writes are not repeated.** A repeated request ID replays the recorded result without touching the page. A different request under a used ID is refused.

## Information release and retention

- Suppress input values by default, including accessible names derived from sensitive fields. Minimize URLs, titles, query strings, fragments, request data, console output, errors and file metadata. A protected interval produces no screenshots, recordings, DOM exports, downloads, trace bodies, logs of page state, model prompts or network diagnostics for agents. No preview thumbnails or comparison baselines either.
- Default artifacts to owner-only ephemeral storage, delete on lease end or expiry, and bound disk use. Disable automatic crash uploads and trace collection. For protected workers require appropriate encrypted storage and controlled swap. Deletion does not guarantee physical erasure. Include backups and snapshots in the deployment threat model.
- Audit only coarse time, opaque actor, policy version, decision class and outcome with reviewed retention. Keep the audit path separate and access-controlled. Log neither site text nor bearer handles. Provide operator revocation and deletion controls. Never submit real sensitive traces in bug reports.

Release requires independent review of isolation, broker fencing, output sinks and recovery, with synthetic evidence from [validation](validation.md). Document unsupported combinations explicitly. A passing suite shows behavior for tested cases only.

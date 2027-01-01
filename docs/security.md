# Security architecture and threat model

This proposal has yet to undergo security review. The first stages are for synthetic data on controlled sites. Protected capabilities remain unavailable until their gates pass. A browser controlled by a model is a powerful deputy even without direct access to credentials.

## Claims and limits

| Mode | Intended assurance | Explicit limits |
| --- | --- | --- |
| Disposable developer | Dedicated profile, sandbox, limited operations and bounded outputs. No intentional secret intake. | A caller with shell access as the controller's OS user can read its files or change its environment. Use synthetic data and isolated networks. |
| Constrained local browsing (S5 proposal) | Operator-approved sites and dependencies, verified independent network boundary, one disposable tree per client. | No agent sandbox or protection against a hostile operator. A permitted site may change state through apparently harmless input. |
| Intervention (S8 proposal) | Browser fence, independent decision path and one-use scope. | A notification or accessible tool channel cannot establish authority. Without a trusted integration the browser stops. |
| Human-only browser (S9 conditional) | Clean isolated interaction, outcome only, no delegation. | The recipient, OS, browser and trusted surface may see the input. No guarantee against compromise of those components, timing inference or later site disclosure. |
| Delegated research (S9 conditional) | A further operator decision permits one time-limited task in the human-established disposable browser, under a restricted site role. | The site controls actual privileges. Permitted content reaches the named host and potentially its model. No universal read-only or secrecy guarantee. |

## Adversaries and boundaries

Assume hostile page text, pixels, frames, redirects, workers, files and site scripts. Assume a mistaken or compromised agent, malicious co-tenants and untrusted clients. Protect identity data, credentials, private content, user intent, transaction integrity, host resources, approval devices and audit records. Trust the configured operator, patched host and browser sandbox, isolated controller, authorized operator component, user device and authenticators for their roles. The model, tool descriptions supplied by sites, ordinary agent UI, filenames and agent-provided explanations are never authorities.

| Risk | Required control | Residual risk or stop condition |
| --- | --- | --- |
| Page induces an agent to change policy or send data | Tag and delimit every page-derived field, keep site data out of instructions and tool metadata, enforce grants independently at dispatch, limit outbound destinations and cross-task data flows | Labels cannot prevent [indirect prompt injection](https://cheatsheetseries.owasp.org/cheatsheets/LLM_Prompt_Injection_Prevention_Cheat_Sheet.html). The agent may have other tools outside Schlub. Use a host sandbox for those too. |
| Cross-identity access or resource exhaustion | Authenticate before lookup, namespace all handles, separate OS workers and data roots, verify peers, bound queues, processes, memory, disk, captures and network | Shared UID, mounts, display, session bus or debug access can defeat isolation. Refuse protected mode if isolation cannot be demonstrated. |
| Browser reaches host services or unintended destinations | Use an independent network boundary with controlled DNS and connect-time destination checks for all processes, redirects, child frames, workers, WebSockets and alternate transports. Deny private, link-local, metadata and local services by default for broader browsing | CDP interception alone cannot enforce this. Block unmediated egress including UDP paths or declare the mode unavailable. Local test servers need a separate exact grant. |
| User intent changes before dispatch | Bind approvals to the current immutable scope and recheck on use. Fence previous writers and expire on changes. | Site state can change after checking. If authoritative action details cannot be bound, require human completion. |
| Data appears in output or diagnostics | Policy-filter before caching, serialization and artifact creation. Suppress entire channels during a ceremony. Use synthetic canaries across all sinks. | Redaction cannot reliably recognize arbitrary secrets, transformed data or pixels. Do not let protected data enter general output paths. |
| Unsafe files and active content | Opaque file grants, separate quarantine, size and MIME limits, no automatic open or execute, isolated parsers and explicit export | A permitted file can still be hazardous. Refuse formats outside the tested boundary. |
| Loss of a controller, device or authorization | Short deadlines, revocation checks, exclusive ownership, one-use decisions bound to a live process and fail-closed recovery | Cancellation after dispatch cannot retract a transaction. Require reconciliation. |

## Policy enforcement

Derive the principal from trusted launch and any independently authenticated channel. A grant binds principal, identity, session generation, permitted operation, top-level origin, allowed frame origins, destination class, expiry, usage count and data-release scope. Deny by default. Intersect operator policy, user grant and requested scope. Revalidate on every use, redirect, target switch, popup, active stream and artifact read. Close or fence on revocation. Never accept a caller's statement that approval occurred.

Parse origins with browser-compatible normalization. Compare exact scheme, normalized host and effective port, show internationalized names alongside ASCII, and display frame and top-level origins separately. No suffix matching, wildcard future grants or opaque-origin credential release. Require valid HTTPS for secrets. Deny arbitrary file, internal, script and data navigations. Treat inherited and blob origins conservatively. Validate actual committed origin, form destination and frame ancestry. Abort on ambiguity, certificate errors or unexpected redirects. Federated identity flows require an explicit sequence of approved origins or a fully human ceremony.

S1–S4 use operator-controlled fixtures and isolated networks. S5 must prove at least one reproducible host setup for broader browsing. Keep a low-friction local fixture path with explicit loopback origins. Broader use requires independent OS or infrastructure controls for the whole browser tree, including DNS, connection destinations, alternate protocols and private addresses. The host supplies the controls. Schlub checks the supported launch conditions, applies browser policy and refuses the broader mode if required evidence is absent. A flag asserting safety or a successful blank-page probe is insufficient.

Separate exact grants for top-level navigation, inspectable frames and resource loads. A dependency may serve a script without becoming a navigable site or readable frame. A permitted script can affect the embedding page, so operators must trust that inclusion. Never grant the next origin because a redirect or page asked for it. Report bounded, sanitized blocked-origin summaries for operator review. Relaunch with revised grants only after reconciliation. Keep the [Chromium Linux sandbox](https://chromium.googlesource.com/chromium/src/+/main/sandbox/linux/) enabled. Run unprivileged, use only the controller's private pipe and disposable root, and deny clipboard, devices, location, notifications, extensions and external handlers by default.

### Files and artifacts

An operator preauthorizes a specific import or export at launch, never an agent-selected host path. S8 can add one-use confirmation within that ceiling. Bind byte ceiling, content identity, direction, destination, origin, lifetime and permitted reads. Check again immediately before transfer and release. Reject path traversal, symlink changes, type mismatch, overrun and expired handles. Quarantine downloads outside the browser profile. Expose completion only after final size and digest checks. Cancel and discard incomplete transfers. Do not auto-open or execute downloaded files. Printing or starting a download does not authorize export. Keep rendered PDF and image work under independent decoded-memory caps.

## Trusted handoff protocol

The [intervention contract](intervention.md) defines the two channels, state transitions and race rules. The host supplies communication and an independently trusted operator surface. Schlub enforces the fence, validates the decision against live browser state, consumes it once and limits release. Isolate controller, privileged peer and human browser from agent filesystem, IPC, display, D-Bus, debugging and process access. A separate command under the same unconfined account cannot establish this. No gateway, pairing secret or phone identity is part of the controller.

### Credential and challenge handling

Use direct human entry in isolation only. Password managers and [WebAuthn](https://www.w3.org/TR/webauthn-3/) stay with the platform. Leave MFA, recovery, CAPTCHA and account consent to the human. Never accept passcodes as tool arguments, read messages for codes, broker vault access, export session state or infer that an approval device is an authenticator. A signed-in browser carries authority even without a password. No standing grants. Only the [separate S9 decision](intervention.md#delegation-after-sign-in) may authorize limited interaction in a human-established browser. Never give the agent the login page, unrestricted account or direct session access.

### Limits of authenticated browsing

Treat site access as authority even when every credential is invisible. The [D16 review](decisions/D16-authenticated-browsing.md) explains why a fresh tab, an origin allowlist, network method restrictions and browser sandboxing cannot establish read-only business semantics. Require a restricted site role and evidence that subject, tenant and permitted data remain bounded. Sign-in can involve an identity service with much broader access. Exclude it from agent work. Unsupported transitions or unexpected identity prompts must stop before related output is released. Never rely on recognizing every possible login screen.

A host must isolate the private display, input, accessibility services, clipboard, recording, browser files, process controls and operator channel from the agent and its other tools. Constrain outbound data, including queries the agent can send to permitted sites. Check the human agrees to the named recipient and downstream processing, including model use and retention. A local browser cannot keep data local once a host forwards observations. If isolation, recipient restrictions or output filtering cannot be established, refuse delegation.

Treat the private controller and browser as trusted components handling sensitive material. Prevent collection where possible and suppress logs, crash reports, replay, diagnostic capture and caches during private entry. A user must have a direct stop path independent of agent cooperation. On loss of control revoke immediately, destroy the browser and report uncertain cleanup privately. Local teardown cannot erase site records, revoke a remote session or recall released content. Provide site sign-out and revocation guidance separately.

### Payments and consequential actions

A DOM summary cannot bind an actual charge. Keep checkout and consequential authenticated actions human-led. No payment handling or merchant integration. If the recipient, terms or consequences cannot be established, refuse machine approval. No generic click classifier can discover every consequential action. Use controlled sites or restrict destinations and permissions accordingly. Never promise arbitrary browsing is read-only.

## S1 implementation

The S1 controller (`schlub run --json`) applies these controls. The [S1 gate](../evidence/s1/README.md) and `tests/` check them.

- **Engine and sandbox.** It runs only an explicit `--engine` path or a known system install, never a `$PATH` search or download. Automatic selection uses the real binaries at known install paths, not the distributions' wrapper scripts. An explicit path is the operator's choice and is used as given. No flag disables the sandbox. After launch, the controller requires at least one helper with seccomp mode 2 in a separate network namespace, and refuses to continue otherwise (`sandbox_unavailable`). S2 widened how the namespace is observed, not what is required; see below.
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
- **Sandbox evidence for the setuid helper.** With Chrome's setuid `chrome-sandbox` helper (Chrome for Testing and unpacked channel builds), sandboxed processes are non-dumpable, so their network-namespace link cannot be read without privilege. S1's check therefore refused every such build, even though its sandbox was working. S2 accepts a second kernel-sourced proof (`src/engine/sandbox.rs`): the process is seccomp-filtered, in a nested PID namespace, and descends inside the browser tree from a process that is itself in a nested PID namespace and in a readable, different network namespace. Namespaces are inherited at fork, and leaving one needs privileges a filtered, unprivileged process lacks. An unreadable namespace without such an ancestor never counts. A regression test runs a real browser through a wrapper that adds `--no-sandbox` and requires `sandbox_unavailable` (`tests/s2_compat.rs`). **Independent security review of this change is a prerequisite for any public release.**
- **No silent browser changes.** Browser compatibility is decided by the manifest compiled into the binary and by capability checks that cannot change page or server state ([compatibility](compatibility.md)). Schlub never downloads, installs, downgrades or switches a browser, and a browser that cannot start its sandbox is refused, whatever its version. An explicit `--engine` choice is never replaced.
- **No host paths to agents.** `describe`, `session info`, warnings and errors identify the browser by product and version only. Paths appear only in `schlub doctor`, which is for operators.
- **Uncertain writes are not repeated.** A repeated request ID replays the recorded result without touching the page. A different request under a used ID is refused.

## S3 implementation

S3 adds the observation and action loop ([D11](decisions/D11-observation-loop.md), [actionability](actionability.md)). It keeps every S1 and S2 control and adds no agent capability beyond the documented operations.

- **Isolated world for Schlub's page scripts.** Hit tests, signatures, extraction reads and the dispatch guard run in a named isolated world (`schlub`). Page scripts cannot read or call into it, and Schlub reads page state only through the DOM and accessibility tree, never through page-defined functions. Page text in results stays data. It is never interpreted as an instruction or a selector.
- **Dispatch guard.** When each document is created, `Page.addScriptToEvaluateOnNewDocument` installs one capture listener per guarded input type on `window` in that world (`GUARD_PRE`, `src/browser/act.rs`). The listeners are idle until an action arms them. Listeners on one target run in registration order, so they run before any page listener. When armed, a guard stops trusted input whose first path entry is not the target, or whose target no longer has the identity signature it had at the actionability check. A blocked event reaches no page code. This was verified on Chrome 159 by a probe with an earliest page capture listener. Synthetic page events (`isTrusted` false) are never judged and cannot arm or disarm a guard.
- **Honest effect after a block.** A retry is automatic only when the guard proves that nothing reached the page: it was installed at document creation, the input was one whose every event is judged (click, double click, tap; not `pointer` or `drag`), it blocked every judged event including the pointer's boundary events (`out`/`leave`/`enter`, judged by what is under Schlub's point), none expired, and no event reached the target. Otherwise the result is `stale_ref` with phase `dispatch` and effect `unknown`, and the input is never repeated. Each automatic retry is reported in `evidence.attempts`. A guard expires with its action; if it cannot be read back while its document stays, the result is `outcome_unknown`, and the guard is removed before the next action sends any input, so it can never stop or judge unrelated input later.
- **Limits.** CSS `:hover` is applied by the browser before any listener runs, so a hover on the wrong element can change styles without page script. The key guard checks focus and target identity only. Frames in another renderer process (out-of-process iframes) are not reached by the page-level script. The initial `about:blank` document of a fresh session predates the injection, so a guard there is not first and a block there reports `unknown`.
- **Values and addresses.** Views never include field values. `textEquals` compares a field's value only as true or false, and never compares a password field, which would let repeated guesses recover it. Fill evidence reports the page's value of a field the agent itself filled. Current-page addresses mark a withheld query or fragment with `?…` or `#…`. This does not cover page content. Since S5, [extracted links](../src/browser/extract.rs) follow the same rule ([S5](s5.md#output-policy)); page text and titles remain untrusted page content.
- **Bounded reads.** One accessibility tree read per observation or actionability pass, a 16-revision base cache, a 1,024-event ring, output caps on every view, extraction page and delta, and explicit errors instead of partial answers: `stale_view` for a base that is unknown, evicted or from another document or filter, and `not_found` for a scope that is not rendered.

## S4c implementation

S4c implements the [files and artifacts](#files-and-artifacts) rules for uploads, downloads and printing without any interactive decision ([S4c](s4c.md), [file grants](file-grants.md)).

- **Grants are operator-only.** Every file and the one destination folder are named by launch flags. Requests carry grant names and opaque handles (`d1`, `p1`), never paths, and results never return a host path. With no grant, `file` is refused, the browser denies downloads, and MCP does not list the tool.
- **Upload identity.** At launch each granted file must be a regular file reached without a symlink and within the byte ceiling; its device, inode, size and SHA-256 are recorded. Each upload copies it into the session root and compares the copy with the record before the browser sees it, so an edit or swap after launch is refused and nothing is sent.
- **Destination.** Opened once with `O_DIRECTORY | O_NOFOLLOW`, owned by the operator's user, and held as a descriptor. Writes go into an unnamed `O_TMPFILE` in that directory, are digest-checked, and are named with `linkat`, which never replaces an entry; the folder is then flushed, and a failed flush takes the name back. Renaming or replacing the path, planting a symlink at the next name, or a crash cannot redirect a write, overwrite a file or release a partial one. Names are made safe (no separators, control, bidirectional or zero-width characters, leading dots) and must agree with the sniffed content.
- **Quarantine.** Downloads land under the browser's own GUID in `<data root>/transfers/q` (0700), outside the profile and deleted with the session. Completion is reported only after Schlub read the finished file, checked its size and computed its digest. Over-limit, interrupted, cancelled and expired downloads are cancelled and their partial files deleted. Nothing is opened or executed.
- **PDFs** never open in Chrome's privileged viewer extension (`always_open_pdf_externally`); they become quarantined downloads. Schlub does not parse PDF content, except for a bounded structural page count of PDFs it printed itself.
- **Binary request bodies.** A page posting binary data used to end the session because of how Chrome escapes it in interception events. Such frames are now repaired and parsed; every request still passes the same policy decision ([S4c](s4c.md#found-and-fixed-sessions-lost-to-binary-request-bodies)).
- **Large request bodies.** Chrome puts the whole request, with its body twice, into the event that asks for the policy's decision. A body of a few megabytes used to end the session. The reader now takes only the address, method, kind, frame and IDs from that event, by their exact place in it, and passes over the rest, so a page cannot supply those values through its headers or body. The decision is the same at every size. An event that cannot be read for certain, or that names a field twice, ends the connection, and no request is let through on a guess ([evidence](../evidence/large-requests/README.md)).
- **No export of protected values.** `printPdf` checks every document of the tab, frames included, and refuses while a protected field holds a value or when a frame cannot be checked.
- **Bounded work.** At most 128 copies and 2 GiB per session into the folder; quarantine 256 MiB and 32 records, prints included; at the record limit the browser refuses further downloads.
- **Limits.** No one-use confirmation yet (S8). Grant expiry counts from launch. Shadow roots are not searched for protected values. Until S5, grants applied to every allowed origin of the session; S5 binds them to sites ([below](#s5-implementation)).

## S5 implementation

S5 implements the [policy enforcement](#policy-enforcement) rules for broader browsing on one host ([S5](s5.md)).

- **Separate grants for pages, frames and resources.** The request router classifies each request by what it would become (top-level document, subframe document or load) and checks it at that access. A resource origin can serve a script but cannot be opened or read. An action re-checks its frame immediately before dispatch. A permitted script still runs with its page's authority, so a resource grant is a trust decision about that dependency.
- **No automatic expansion.** Refusals are recorded per origin and access, bounded at 64 entries, and reported at exit as a policy file with every line commented out. Grants change only when a person edits a file and relaunches.
- **Host boundary required beyond loopback.** Schlub refuses to launch with any non-loopback origin unless it runs inside a root-prepared network namespace whose record lists that origin. The namespace firewall limits every process in it to TCP to the recorded addresses and ports. DNS, UDP and QUIC, IPv6, other destinations and private addresses are refused ([evidence](../evidence/s5/boundary/gate.json)). Inside the boundary, names resolve only to recorded addresses. Schlub trusts the record for the firewall's contents, and the gate probes the real firewall.
- **No speculative connections.** Network prediction is off in the profile, so the browser does not preconnect to origins it may not use. Before this change, a frame pointing at a denied origin opened a TCP connection to it in every run.
- **Direct connections are checked in local mode.** Without a boundary, every browser connection goes through a relay in the controller that admits only the exact host and port of a granted loopback origin. This covers WebSockets, which request interception never sees. The relay serves only sockets owned by Schlub's user and never resolves a name. A profile preference keeps WebRTC from sending UDP outside the proxy ([D4](decisions/D4-host-boundary.md), [S5](s5.md#websocket-gap-closed)).
- **Workers are policed.** Dedicated, shared and service workers run, and their requests pass through the same router.
- **File transfers are bound to sites.** Uploads check the receiving document, downloads the document that started them (a framed document by its own site), printing the page and every framed document with a web origin. With several document sites, the operator must name the transfer sites.
- **Addresses in extraction.** Extracted links drop queries, fragments and credentials, like every other address.
- **Cleanup is operator-only.** `schlub cleanup` acts only on roots with an owner record proving that their controller is gone. It is limited to the caller's processes in that browser's session or naming that profile. No agent tool reaches it, and its output contains host paths.
- **Limits.** IPv4 only, addresses pinned when the boundary is set up, one host namespace rather than a VM, and per-site (not per-file) transfer binding. In local mode the connection check depends on the browser honoring its proxy setting. A browser bug or renderer exploit could bypass it, so only the boundary's firewall is independent of the browser ([S5 limits](s5.md#remaining-limits)). The relay is a listening loopback socket. Processes of Schlub's own user can use it, but it reaches only destinations they could reach directly. The relay needs independent review before a public release, alongside issue #3.

## Public-web mode (planned)

**Approved as a plan in [D17](decisions/D17-replacement-readiness.md). Not implemented and not enabled.** Today any origin beyond loopback needs the root-prepared boundary above, and that stays true until [S14](roadmap.md#s14--public-web-and-blockers) passes its gate, an independent security review is recorded and the maintainer accepts it. Nothing in this section describes current behavior.

**Purpose.** Let an operator allow ordinary public browsing with one option at launch, with no root and no list of sites, if adequate isolation can be shown without root. Keep the stronger boundary for operators who want enforcement outside the browser.

**What is trusted and what is not.** Every public page, script and frame is hostile. So is every address a page or the agent supplies. The operator's launch options are trusted. The agent cannot select or widen a mode: it is never a request argument, and a model response or a page never grants it.

**Rules the mode must keep**

- **Every connection through the relay.** The relay in the controller carries every browser connection, as in local mode. It resolves each name itself and connects to the address it checked, so a name that changes its answer between check and connect gains nothing.
- **Public addresses only.** The relay refuses loopback, private, link-local, carrier-grade NAT, cloud metadata, multicast, unspecified, documentation and reserved ranges, in every notation, for IPv4, IPv6 and IPv4-mapped forms. Ports 80 and 443 only.
- **No other path out.** QUIC, WebRTC UDP outside the proxy, browser-side name resolution and network prediction stay off. The relay failing to start stops the launch. There is no direct-connection fallback.
- **No mixing of page scope.** A session's pages are either listed origins or the public web. A public session cannot open a loopback or private page, and a listed-origin session cannot open a public one.
- **No stored state.** A disposable profile, no cookies carried in or out, no sign-in. Sign-in remains S9 under [D16](decisions/D16-authenticated-browsing.md).
- **No disguise.** The stock browser identity. A challenge returns `human_required`.
- **Output.** Whole link and page addresses are returned only in a public session with no sign-in. Everywhere else addresses are reduced as today.

**Public resources for local development.** A separate operator option lets pages on listed origins load subresources (scripts, styles, fonts, images) from public sites through the same relay rule. No public page or frame is opened or read. A permitted script runs with its page's authority and can send that page's data to a public host, so the option is for a developer's own sites and is never implied by another setting.

**The stronger boundary.** A public rule set for the root-prepared network namespace keeps enforcement in the kernel: private ranges refused by the firewall, whatever the browser does. Root is needed once per host, not per site.

**What root-free mode does not stop.** The relay depends on the browser honoring its proxy setting. A browser bug or a renderer exploit that opens a direct socket is not stopped without the boundary. Processes of Schlub's own user can use the relay, which reaches only destinations they could reach directly. A page can ask the agent to navigate to an address carrying what the agent read: the no-mixing rule keeps private pages out of that session, and nothing more.

**Enabling conditions.** The mode and the resource option may be built and gated on stand-in addresses. Until the review is recorded and accepted they sit behind a non-default build option and are absent from discovery, the guide and release packages. The review answers first: is the relay's isolation adequate for ordinary public browsing without root? If not, public-web mode requires the boundary variant. The review also covers the address classifier, name resolution and connect ordering, every bypass path (WebSocket, workers, downloads, redirects, speculative connections), the output policy, and the relay review already owed with issue #3.

### Preparing the review

**Approved in [D18](decisions/D18-page-interface.md) to run beside S13b, and assigned on 2026-12-28. Documents only: no code, no build option, no public connection.** Finding a reviewer takes time and does not depend on the page interface. The package holds:

1. **Threat model:** who attacks, what they can reach, and what root-free mode does not stop, starting from the list above.
2. **Address matrix:** every class, in every notation, with the expected answer.
3. **Connection paths:** each way a browser can open one, how the relay covers it, and the test that would show it.
4. **Test design** on stand-in addresses, with the evidence a reviewer should ask for.
5. **Questions for the reviewer,** the first being whether the relay is adequate without root.
6. **Candidates and scope** for the reviewer, together with issue #3 and the relay review already owed. The maintainer chooses.

A review of this design does not enable the mode. The reviewer must also see the code and gate evidence that S14 produces.

## Information release and retention

- Suppress input values by default, including accessible names derived from sensitive fields. Minimize URLs, titles, query strings, fragments, request data, console output, errors and file metadata. A protected interval produces no screenshots, recordings, DOM exports, downloads, trace bodies, logs of page state, model prompts or network diagnostics for agents. No preview thumbnails or comparison baselines either.
- Default artifacts to owner-only ephemeral storage, delete on session end or expiry, and bound disk use. Disable automatic crash uploads and trace collection. For protected browsers require appropriate encrypted storage and controlled swap. Deletion does not guarantee physical erasure. Include backups and snapshots in the deployment threat model.
- Audit only coarse time, opaque actor, policy version, decision class and outcome with reviewed retention. Keep the audit path separate and access-controlled. Log neither site text nor bearer handles. Provide operator revocation and deletion controls. Never submit real sensitive traces in bug reports.

Release requires independent review of isolation, intervention fencing, output sinks and recovery, with synthetic evidence from [validation](validation.md). Document unsupported combinations explicitly. A passing suite shows behavior for tested cases only.

# D4: The host supplies the network boundary; Schlub checks it

**Status:** closed 2026-12-23 at S5; point 6 added 2026-12-24. Approved with S5 and merged in PR #12 (2026-12-24). Owner stage: S5.

## Context

Through S4, Schlub's origin policy ran inside the browser: navigation checks, request interception and resolver rules. That decides what the browser asks for. It is not a network boundary. A renderer exploit, a browser bug, a speculative connection or a helper process could still reach anything the host can reach. S1–S4 ran only against loopback fixtures and an offline gate namespace, so this did not matter. S5 is the first stage asked to support sites beyond the machine ([roadmap](../roadmap.md#s5--local-operation-and-integration), [security](../security.md#policy-enforcement)).

Constraints: Schlub stays a single unprivileged binary with no daemon, no service and no root at run time ([D15](D15-product-scope.md)). The local fixture path must stay low-friction. A flag that only asserts safety, or a probe that happens to succeed, does not count as evidence.

## Decision

1. **Two modes, decided by the grants.** When every allowed origin is loopback (`127.0.0.0/8`, `[::1]`, `localhost`), no boundary is required. Loopback traffic cannot leave the host. Any other origin requires `--boundary NAME`, and Schlub refuses to launch without it (exit 2, with the remedy). There is no fallback to an unbounded launch.
2. **The boundary is a root-owned Linux network namespace with its own firewall.** [`scripts/boundary.sh`](../../scripts/boundary.sh) (`iproute2`, `nftables`, no other dependency) creates `/run/netns/NAME` and a link to the host. Inside the namespace an nftables table admits only loopback, established flows and new TCP connections to the recorded addresses and ports. DNS, UDP and QUIC, IPv6, other destinations and private addresses are refused or dropped, for every process in the namespace. Root writes `/etc/schlub/boundaries/NAME` in the same step.
3. **Schlub checks, before launching anything:**
   - its own network namespace is `/run/netns/NAME` (device and inode);
   - the record and its folders are root-owned and not writable by others;
   - every non-loopback origin appears in the record.
4. **Inside a boundary, names are pinned.** `--host-resolver-rules` maps each granted name to its recorded address, before `MAP * ~NOTFOUND`, so the browser needs no DNS. Chrome checks `EXCLUDE` rules before `MAP` rules, so pinned names are not excluded. `--disable-quic` keeps traffic on TCP.
5. **The browser makes no speculative connections.** Network prediction is off in the profile (`net.network_prediction_options: 2`). Without it, a frame pointing at a denied origin produced a TCP connection to that origin in 10 of 10 runs; with it, 0 of 10. This reduces what the boundary has to stop. It does not replace the boundary.
6. **In local mode, a connection relay checks every destination** (added after the S5 approval, which made the WebSocket gap a release blocker).
   - **Blocked task.** A granted loopback page could open a WebSocket to any other loopback port, because request interception never sees the handshake. Running untrusted pages in local mode was unsafe on any host with other local services.
   - **Design.** The controller runs a SOCKS5 `CONNECT` relay ([`src/relay.rs`](../../src/relay.rs)) on `127.83.0.1` and starts the browser with `--proxy-server=socks5://…` and `--proxy-bypass-list=<-loopback>`. The relay connects only to the exact host and port pairs of granted origins, never resolves a name, and serves only sockets owned by Schlub's user.
   - **WebRTC.** The profile preference `webrtc.ip_handling_policy: disable_non_proxied_udp` stops WebRTC UDP, which no proxy would see.
   - **Lifetime.** The relay lives and dies with the controller. Under a boundary it is not started, because the firewall already covers every process.
   - **Authority.** It gains nothing for anyone. It admits only destinations the operator granted, and only for the same user, who can already reach them directly.
   - **Failure behavior.** If the relay cannot start, the browser is not launched. If it stops, the browser's connections fail. Refusals go to the blocked report as notes.
   - **Cost.** A 430-line module with its tests, no new dependency, one listening socket and two descriptors per open tunnel (at most 256).

## Evidence

[`scripts/s5-gate.sh`](../../scripts/s5-gate.sh) serves the S5 fixture's three sites and a denied listener on a non-loopback host address. It sets up a boundary that allows the three sites, then runs the multi-origin flow through it ([record](../../evidence/s5/boundary/gate.json)):

- Flow 10/10: page, frame and resource access, a denied frame, redirects through allowed and denied origins, and a worker.
- Probes from inside the namespace, without the browser:
  - refused: the denied port, public HTTPS, host SSH, DNS, UDP and IPv6;
  - reached: an allowed site.
- 0 arrivals at the denied listener, counted by the listener itself.
- Firewall counters: 101 allowed, 4 denied. The four denied are the TCP and UDP probes.
- Each case refused before launch with exit 2: started outside the namespace, started without `--boundary`, an origin missing from the record.

On Chrome 159.0.8154.112, Ubuntu 24.04, kernel 7.0.

For point 6, on the same platform ([S5: WebSocket gap closed](../s5.md#websocket-gap-closed)):

- A WebSocket from a granted page to the denied listener: 0 arrivals, refusal reported (`a_socket_does_not_reach_a_denied_port`, ignored before the relay because it reproduced the gap).
- A WebRTC STUN request to a loopback UDP port: 0 datagrams, and 1 with the preference removed (`webrtc_sends_no_udp`).
- Another user's connection to the relay was reset without a reply. The same user's connection got the SOCKS5 greeting.
- The S1 packet capture classifies relay traffic separately. Every packet in the gate's flows is fixture or relay traffic.

## Alternatives considered

- **Policy in the browser only** (S1–S4). Not a boundary: it relies on the browser it is meant to contain. The preconnect measurement above shows that connections occur without any request to intercept.
- **An HTTP proxy with an allowlist.** Covers only traffic the browser sends to the proxy. It misses QUIC, DNS, WebRTC and any process ignoring proxy settings, and adds a long-running service.
- **Schlub creating the namespace itself** (user namespaces plus `slirp4netns` or `pasta`). It would need an extra user-space network stack and a firewall Schlub configures for itself, so the controlled process would be enforcing its own boundary. A root-prepared namespace puts the boundary outside Schlub's authority, which is the point.
- **A VM per session.** Stronger, but far heavier than one disposable browser per controller, and outside the v1 footprint ([D15](D15-product-scope.md)). It remains an operator choice. Running Schlub inside a VM is compatible with this design.
- **For local mode's WebSocket gap (point 6):**
  - `Network.setBlockedURLs` was unreliable for sockets. One form never blocked them, and the pattern form blocked none, some or all of them in different runs.
  - A PAC script does not work, because Chrome sends loopback directly whatever PAC says.
  - Chromium cannot use a Unix socket as its proxy and does not authenticate to SOCKS5, so a listening loopback socket with an owner check is the narrowest channel available.
  - Requiring a boundary for all local use would add root setup to the zero-setup path.
- **cgroup BPF egress filters.** Equivalent strength, but harder to inspect and to reproduce by hand than nftables in a namespace. The namespace also hides host interfaces from the browser.

## Consequences and limits

- Broader use needs root once per boundary. Local use needs nothing.
- IPv4 only. IPv6 is disabled inside the namespace.
- Local (loopback-only) mode has no firewall. Its connection check (point 6) depends on the browser honoring its proxy setting, which the S1 capture verifies for the gate's flows. A browser bug or renderer exploit could still bypass it, so the boundary, not the browser, remains the enforcement point for untrusted content ([S5 limits](../s5.md#remaining-limits)).
- The relay is a listening loopback socket, which the S1 design otherwise excludes. The S1 grader accepts exactly one such listener, held by the controller itself on `127.83.0.1`, and still fails any other listener in the process tree.
- Addresses are resolved when the boundary is set up, and only the first address of a name is pinned. Sites with rotating addresses need `up` again. CDNs with many addresses work only through the pinned one.
- `--egress` turns on host IPv4 forwarding globally while any boundary needs it, and restores the previous value on `down`. A host firewall (for example Docker's `FORWARD` policy) may still block forwarded traffic. `status` shows the counters for diagnosis.
- Schlub cannot read the namespace's firewall without privileges, so it trusts root's record for what the firewall allows. The gate probes the real firewall.
- The roadmap's VM exercise was not run, because no hypervisor was available. The clean-host check ran in a container with the network off.

## Planned amendment (D17, not in effect)

[D17](D17-replacement-readiness.md) approved a plan on 2026-12-25 for an operator-selected public-web mode enforced by the connection relay, with this boundary kept as the stronger option ([design](../security.md#public-web-mode-planned), [S14](../roadmap.md#s14--public-web-and-blockers)). Nothing here changes until S14 passes its gate, an independent security review is recorded and the maintainer accepts it. Until then every origin beyond loopback needs the boundary, as decided above. The review must say whether relay enforcement is adequate without root. If it is not, public browsing uses a public rule set in this boundary.

## Revisit when

- A supported host cannot use network namespaces (another OS, a locked-down container runtime).
- Sites needing IPv6, or address rotation, become common in qualified tasks.
- S9 needs per-session boundaries with different grants on one host. One boundary per name already allows this, but setup cost may matter then.

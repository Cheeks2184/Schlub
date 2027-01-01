# Public-web mode · Review package

**Prepared 2027-01-01 for an independent security reviewer, who has not been named yet. The mode does not exist.** Nothing here is implemented, enabled or approved for building. This page describes what [S14](roadmap.md#s14--public-web-and-blockers) intends, what today's code already does, what is assumed and what is undecided. The rules it starts from are in [security](security.md#public-web-mode-planned), and [D17](decisions/D17-replacement-readiness.md) and [D18](decisions/D18-page-interface.md) approved the plan.

**The first question for the reviewer:** is a relay in Schlub's own process enough to keep a public page away from private networks, without root? If not, the mode needs the [root-prepared boundary](decisions/D4-host-boundary.md), or one of the [kernel-enforced alternatives](#a-kernel-enforced-option-without-root) below.

Marks used on this page: **Today** is in the code and tested. **Planned** is part of S14's approved design. **Proposed** is new here and needs a decision. **Open** has no answer yet.

## What the mode is

An operator starts Schlub with one option. The agent can then open any public `http` or `https` site. No root and no list of sites. The session has a disposable profile, no stored cookies and no private or loopback pages. The option cannot be set or widened by a request, a page or a model.

A second, separate option lets a developer's own local pages load scripts, styles, fonts and images from public sites. It has a [different risk](#public-resources-for-local-pages) and should be judged on its own.

## Who might attack

| Attacker | Controls | Wants |
| --- | --- | --- |
| A public page, or a script or frame in it | All page content, any address it links to, its own DNS answers | Reach private services, learn about the host, use the agent |
| Someone on the network path | DNS answers, plain `http` traffic | Redirect the browser to a private address |
| A page that breaks out of the renderer | Code in a sandboxed renderer process | Leave the sandbox, open connections past the relay |
| A server that exploits the network or GPU process | Hostile TLS, HTTP or graphics data | Open connections past the relay. Needs no escape from the renderer's sandbox: these processes stay in the machine's network |
| A page that talks to the agent | Text the agent reads | Make the agent carry data out, or act for the page |
| Another process of the same user | Loopback, the user's files | Nothing new if it is unconfined. **A confined one, such as an agent's own shell without network access, would gain a way out** through a relay that serves the public web ([decision 9](#decisions-still-open)) |
| Another user on the machine | Loopback | Borrow the relay or the user's network identity |

The operator, their launch options, the kernel and the installed browser package are trusted. The agent is **not** trusted to widen access, and is assumed to be persuadable by page text.

## What the mode should guarantee

Each guarantee needs a test that fails when it is broken, and a counter outside the browser.

| | Guarantee | Enforced by | State |
| --- | --- | --- | --- |
| G1 | No connection from the session reaches a [refused address](#addresses), whatever name, notation, redirect or DNS answer led there. Not promised: private services on public addresses that nothing marks as such | Relay, at connect time | Planned |
| G2 | The address checked is the address connected to | Relay resolves once and connects to that result | Planned |
| G3 | Only ports 80 and 443 | Relay | Planned |
| G4 | Every TCP connection of the browser goes through the relay. No UDP and no DNS from the browser | Browser settings, checked by packet capture | Today for local mode, and shown there only for the S1 gate's flows and one WebRTC test. To be shown for every path in this mode |
| G5 | No relay, no browser. If the relay stops, connections fail | Launch order, no fallback | Launch order: today for local mode. A relay that dies during a session has no browser test yet |
| G6 | A session holds either listed sites or the public web | Launch options and page policy | Planned |
| G7 | Nothing is carried in or out: no cookies, sign-in, history or cache after the session | Disposable profile, removal at the end | Today, with two exceptions: a killed controller leaves its data until the next cleanup, and a cache of the machine's installed fonts stays by design |
| G8 | Agent, page and model cannot turn the mode on or widen it | Launch option only | Today for all grants |
| G9 | Whole addresses are shown only in this mode. Everywhere else they are shortened as today | Output policy | Planned |
| G10 | Every refused connection is counted, and refused destinations are named for the operator within a limit | Relay and blocked report | Partly today: refused *destinations* are. Clients of another user, connections over the limit and broken handshakes are dropped without a record, and a killed process writes no report. Full counting is proposed |

**What it does not promise.** These need plain words in the operator guide:

- **A hostile browser.** Code that takes over the browser, or only its network process, can connect anywhere the user can. Only a boundary outside the browser stops that.
- **Exfiltration through public sites.** Anything the agent has read can leave in an address, a form or a search. The mode keeps private *pages* out of the session. It cannot know what else the agent knows.
- **Trust that comes from where the machine is.** See the [last rows of the address matrix](#addresses).
- **Anonymity.** Sites see the user's address, and the user's DNS resolver sees every name.
- **Safe content.** Text from public pages may try to steer the agent. It is marked as untrusted, not made harmless.

## What today's code does

For the reviewer to confirm, not to take on trust. Read on main at `465a078`, and compared with `625d576`: the relay, the address policy, the launch settings and the boundary are the same.

| Fact | Where |
| --- | --- |
| In local mode every browser connection goes to a SOCKS5 relay in the controller, on `127.83.0.1` | [`src/relay.rs`](../src/relay.rs), [`src/engine/launch.rs`](../src/engine/launch.rs) |
| The relay admits only the exact host and port of granted loopback origins. It never resolves a name | `Admitted::addresses` |
| It serves only sockets of its own user, read from `/proc/net/tcp` at accept. Anything unreadable is refused | `peer_is_same_user` |
| At most 256 connections, 5 s for the handshake and 5 s to connect to each address of a name. **No idle limit and no byte limit afterwards** | `serve`, `tunnel` |
| `--host-resolver-rules` sends every name to "not found" except grants and the relay's own address | `host_resolver_rules` in [`src/policy.rs`](../src/policy.rs) |
| QUIC is off, network prediction is off, WebRTC may use only proxied connections | `browser_args`, `write_profile_preferences` |
| Every request of a page, frame or worker is meant to pass a check in the browser (`Fetch` interception) before it is sent. **WebSockets and the browser's own background requests do not,** and [some kinds have not been shown to](#every-way-out-of-the-browser) | `policy_decision` in [`src/browser/session.rs`](../src/browser/session.rs), [S5](s5.md#websocket-gap-closed) |
| That check reads six short fields from the browser's message and passes over headers and body, so that a request of any size gets a decision. A message it cannot read for certain ends the session. New in PR #31, so **it needs the same scrutiny as the relay** | [`src/cdp/paused.rs`](../src/cdp/paused.rs), [evidence](../evidence/large-requests/README.md) |
| A page can end its own session with an address longer than 16 MB. Nothing unsafe follows. To be settled before general public browsing | [issue #30](https://github.com/Cheeks2184/Schlub/issues/30) |
| Beyond loopback, Schlub refuses to start without a root-prepared network namespace | [`src/boundary.rs`](../src/boundary.rs) |
| At least **one** sandboxed browser process with its own network namespace is required at launch. Its tests show a GPU process that is filtered but in the machine's network | [`src/engine/sandbox.rs`](../src/engine/sandbox.rs), review owed in [issue #3](https://github.com/Cheeks2184/Schlub/issues/3) |

**What changes in S14.** Today the relay compares against a short fixed list and touches no DNS. In public mode it would resolve untrusted names, judge arbitrary addresses and connect to them. That is new code in the most sensitive place, and a list of exact matches becomes a list of exceptions. The present relay's tests say little about it.

## Assumptions to test

| | Assumption | If it is wrong |
| --- | --- | --- |
| A1 | Chrome sends every TCP connection through the SOCKS5 proxy, its own background requests included | G1 and G4 fail silently. Shown by packet capture for the S1 flows only |
| A2 | With a SOCKS5 proxy, Chrome never resolves names itself. [Its documentation](https://chromium.googlesource.com/chromium/src/+/main/net/docs/proxy.md) says "name resolution is always done proxy side" | Names leak, and a second resolver appears |
| A3 | `<-loopback>` removes every built-in exception to the proxy: loopback, link-local and unspecified addresses | Those addresses are reached directly |
| A4 | The profile preference keeps all WebRTC UDP off, in frames and workers too | UDP to private addresses |
| A5 | The settings mean the same in every supported Chrome version | An update opens a path. They need a check at each version, not once |
| A6 | Only code outside the sandbox can open sockets. Chromium's sandbox for its [network service](https://chromium.googlesource.com/chromium/src/+/main/sandbox/policy/features.cc) is off by default on Linux, and that process reads hostile TLS and HTTP | The relay can be bypassed without leaving the renderer's sandbox |
| A7 | The system resolver is honest or irrelevant, because every answer is judged | Only G1 matters here: a lying resolver can choose among public addresses |
| A8 | The loopback listener is safe to expose to the same user | A confined process of the same user gains a way out through it ([decision 9](#decisions-still-open)) |
| A9 | No policy set on the machine changes the browser. Managed [proxy settings](https://chromeenterprise.google/policies/proxy-settings/) make Chrome ignore proxy options on the command line, and can switch the proxy off. Extensions, DNS and WebRTC have such policies too. **Nothing in Schlub looks for them today** | G1, G4 and G5 fail silently on a managed machine, in local mode as well |
| A10 | `MAP * ~NOTFOUND` can stay on. Chromium's own [advice for SOCKS5](https://www.chromium.org/developers/design-documents/network-stack/socks-proxy/) is to combine the two, so that a lookup that bypasses the proxy fails | The second control behind A2 is missing |

Proposed for A9: refuse to launch this mode when a machine policy is present, and after every launch prove that a probe from the browser arrives at the relay.

## Addresses

Planned rule: refuse every class below, in every notation. **Proposed form: allow only what is known to be public, and refuse the rest.** For IPv6, admit `2000::/3` minus the exceptions, and anything else only as a named addition. A new reserved range is then refused until someone adds it, not admitted until someone notices.

Classes from the [IANA IPv4](https://www.iana.org/assignments/iana-ipv4-special-registry/) and [IPv6](https://www.iana.org/assignments/iana-ipv6-special-registry/) registries, read on 2026-12-28. Verify them again when building.

| Class | IPv4 | IPv6 | Answer |
| --- | --- | --- | --- |
| Unspecified, "this network" | `0.0.0.0/8` | `::/128` | Refuse |
| Loopback | `127.0.0.0/8` | `::1/128` | Refuse |
| Private | `10/8`, `172.16/12`, `192.168/16` | `fc00::/7`, old site-local `fec0::/10` | Refuse |
| Carrier-grade NAT | `100.64.0.0/10` | – | Refuse |
| Link-local | `169.254.0.0/16` | `fe80::/10`, any address with a zone | Refuse |
| Protocol assignments | `192.0.0.0/24` | `2001::/23` | Refuse all, the few public exceptions included |
| Documentation | `192.0.2.0/24`, `198.51.100.0/24`, `203.0.113.0/24` | `2001:db8::/32`, `3fff::/20` | Refuse |
| Benchmarking | `198.18.0.0/15` | `2001:2::/48` | Refuse |
| Multicast | `224.0.0.0/4` | `ff00::/8` | Refuse |
| Reserved, broadcast | `240.0.0.0/4` | `100::/64`, `100:0:0:1::/64`, `5f00::/16` | Refuse |
| Old transition anycast | `192.88.99.0/24` | – | Refuse, proposed |
| Special but globally reachable (AS112, AMT) | `192.31.196.0/24`, `192.52.193.0/24`, `192.175.48.0/24` | `2620:4f:8000::/48` | Refuse, proposed. No website lives there |
| **IPv4 inside IPv6** | – | `::ffff:0:0/96`, `::/96`, `64:ff9b::/96`, `2002::/16`, `2001::/32`, `64:ff9b:1::/48` | Refuse mapped, compatible, 6to4, Teredo and local NAT64. `64:ff9b::/96` (public NAT64) lies outside `2000::/3`, so it is refused unless added by name and judged by the IPv4 address inside: [decision 4](#decisions-still-open) |
| **A network's own NAT64 prefix** | – | Any prefix, also inside `2000::/3` | It hides an IPv4 address from every range rule. It can be found by looking up `ipv4only.arpa`. Proposed: refuse addresses in a prefix found that way |
| **Neighbours on global addresses** | A server's own public subnet, public ranges reached through a VPN | Printers, routers and servers of an IPv6 network usually have global addresses | **Refuse by route, proposed:** any destination on a local link, or reached by a route narrower than the default one, asked of the kernel at connect time. A page would otherwise reach them from behind the router's firewall. **Exception needed:** some VPNs replace the default route by two halves, `0.0.0.0/1` and `128.0.0.0/1`. The plain rule would then refuse the whole web. Treat routes that together cover everything as the default. Which narrower VPN routes lead to the public web cannot be known: [decision 16](#decisions-still-open) |
| **Cloud services at special addresses** | `169.254.169.254` and others in link-local, `100.100.100.200` in carrier-grade NAT, `192.0.0.192` | `fd00:ec2::254` | Refused by the classes above. Only the `169.254.169.254` and `fd00:ec2::254` pair was [checked](https://docs.aws.amazon.com/AWSEC2/latest/UserGuide/instancedata-data-retrieval.html) for this page |
| **Azure's host service** | `168.63.129.16` | – | **Refuse by name, proposed.** Microsoft calls it a ["virtual public IP address"](https://learn.microsoft.com/en-us/azure/virtual-network/what-is-ip-address-168-63-129-16) and it answers on port 80, so no class catches it. [`scripts/boundary.sh`](../scripts/boundary.sh) does not refuse it today either |
| **This machine's own public addresses** | Any address on a local interface | The same | Proposed: refuse. Otherwise a page reaches services on a server's own public address, from inside |
| **The network's own public address** | The router's outside address, public ranges inside a company that are reached by the default route | The same | **Cannot be recognised.** Document it. An operator list of further refusals would help |
| **Sites that trust the user's address** | Services that admit an office or VPN address without sign-in | The same | **Cannot be recognised.** Document it |

**Notations** that must lead to the same answer: dotted, one to four parts, decimal, octal, hexadecimal, leading zeros, trailing dot, percent-encoded and full-width characters, IPv4 written inside IPv6, upper and lower case, zones. The browser normalises most of them first. The relay must not depend on that, and must judge the parsed address, never text.

**Names.**

- Refuse without a lookup: `localhost` and everything under it, names without a dot, `.local`, `.internal`, `.home.arpa`, `.onion`. Proposed.
- Look up the name as absolute. Otherwise the system's search domains turn `intranet` or `a.b` into a company's own names. Proposed.
- `/etc/hosts` and other local name sources can answer too. The class check covers private results. A public result from them is trusted like DNS.
- If any answer is refused, refuse the name. One rule is easier to get right than a choice between answers. Proposed.
- Give the page the same reply, at the same speed as far as possible, for "refused" and "not found". Otherwise a page learns which internal names exist. Proposed.
- Bound the lookup: time, number of answers, lookups at once, and one total limit for connecting to all answers. The system call blocks a thread. Proposed.
- Check again after connecting that the peer is the address that was judged. Proposed.

## Every way out of the browser

What covers each path, and what is missing. "Relay" means the connection is judged by address and port only.

| Path | Request check | Relay | What to show |
| --- | --- | --- | --- |
| Page, frame, script, image, fetch | yes | yes | Zero arrivals at private listeners |
| Redirect to a private address | yes, each hop | yes, new connection | The same |
| DNS that answers public, then private | no | yes | 100 trials with a resolver that alternates |
| WebSocket | **no** | yes | A socket to a private name, by IP and by rebinding |
| Dedicated, shared and service workers | yes | yes | Tested today for local mode only |
| WebRTC over UDP | no | **no** | Nothing leaves. Capture, with a control where the setting is off |
| WebRTC over TCP | no | yes | Public port 443 would be admitted: [decision 6](#decisions-still-open) |
| QUIC, WebTransport | no | **no** | Off. WebTransport was never tested |
| Preconnect, DNS hints, prefetch, speculation rules | partly | yes | Hints tested today. Speculation rules not |
| Downloads, `ping`, beacons, reports, CSP and network-error reports | to be shown | yes | Each kind once |
| CORS preflights, and certificates fetched from an address inside another certificate | to be shown | yes | Each kind once. A hostile certificate can name any address |
| Push messages, background fetch and background sync | to be shown | yes | Off, or each kind once |
| Local discovery: mDNS for WebRTC names, casting | no | **no** | Nothing leaves. Capture |
| Local sockets of the machine, such as the system bus or printing | no | **no** | No network control covers them. Show which ones the browser can open |
| DNS from the browser, secure DNS included | no | **no** | Zero lookups in a capture |
| Other schemes (`mailto:`, app links) | refused as navigation | – | No outside program starts |
| **Chrome's own background requests** | **no** | yes | See below |
| Processes other than the browser | no | no | The controller itself opens only the relay's connections, and sends lookups only to the configured resolver. **Those are UDP,** so a capture must tell them from the browser's |

**Chrome's own requests change character.** In local mode the relay refuses all of them, because they are not granted. In public mode their hosts are public and port 443 is open, so they would pass. **Launch options do not silence them:** sign-in and update services [try a few names in every run](s5.md) today, and only the relay stops them. The list in the operator's blocked report is the place to start. Proposed: compare the relay's destinations with the requests Schlub's own check saw, and treat every unexplained destination in the gate as a failure.

## Public resources for local pages

A developer's local page may need a public script or font. The planned option admits public addresses to a session that also reaches loopback. Three points differ from the main mode:

- **The relay cannot tell a script from a frame.** It sees a host and a port. "No public page or frame" rests on the check inside the browser alone.
- **WebSockets are outside that check.** A local page could open one to any public host.
- **A permitted script has the page's authority.** It can read the local page and send it out. That is inherent, and why the option is only for the developer's own sites.

The reviewer may well accept one option and not the other.

## A kernel-enforced option without root

[D4](decisions/D4-host-boundary.md) rejected a namespace that Schlub sets up for itself, because it would need its own network stack and would enforce its own rules. A smaller form avoids the first objection and may deserve another look. **Proposed for the reviewer's opinion. Not designed, not built.**

- **Empty network namespace.** The browser runs in a namespace with nothing but loopback. The relay's listening socket is opened inside it and served by the controller outside. A direct connection then has nowhere to go, whatever the browser or a taken-over renderer does.
  - *Limit:* it needs unprivileged user namespaces. On this Ubuntu 24.04 host `unshare -Urn` is refused by AppArmor (`kernel.apparmor_restrict_unprivileged_userns = 1`), so it would need a profile installed once, by root. Its effect on Chrome's own sandbox and on Schlub's sandbox check is unknown.
- **Landlock.** The kernel can limit a process to connecting to one TCP port, without root. [Its documentation](https://docs.kernel.org/userspace-api/landlock.html) dates network rules to version 4 of the interface for TCP and 10 for UDP. A browser limited to the relay's port could not reach port 80 or 443 anywhere.
  - *Limit:* it normally needs `no_new_privs`, which disables the setuid sandbox helper that some supported browser builds rely on. Rules name ports, not addresses, so any host listening on the relay's port stays reachable. UDP needs a recent kernel. The effect on Chrome's sandbox is unknown.

Either could be required, used when available and reported, or left out. A mode whose strength depends on the host must say which strength it has.

## Decisions still open

For the maintainer, with the reviewer's advice. None is settled by this page.

| | Question | Suggested starting point |
| --- | --- | --- |
| 1 | Is the relay alone enough for the default? | The reviewer's answer decides |
| 2 | Use kernel limits where the host offers them? | Yes if they do not weaken Chrome's sandbox. Say in the session's answer which are active |
| 3 | Allow-list or refuse-list for addresses | Allow-list |
| 4 | IPv6 and NAT64 | IPv4 first. Then global IPv6. NAT64 only by judging the address inside |
| 5 | Mixed DNS answers, one good and one bad | Refuse the name |
| 6 | WebRTC | Off entirely in this mode, if Chrome allows it |
| 7 | Plain `http` | Allow, and show the agent that the page is not protected. Certificate errors always refuse |
| 8 | How old a Chrome may be | Refuse beyond a stated age. An old browser on the open web is a larger risk than most of this page |
| 9 | Other processes of the same user using the relay | Accept and document. Or a check that the client belongs to the browser's process tree |
| 10 | One-time codes, card fields and raw key input. Filling a password field is refused today with `human_required` | Refuse input to all protected fields in this mode, by any action. "No sign-in" is otherwise only a promise |
| 11 | File uploads and downloads | Off unless granted, as today. Decide whether an upload grant may be combined with this mode at all |
| 12 | Forms that change something on a public site | A policy question more than an isolation one. The mode should not be described as read-only |
| 13 | Limits on time, bytes and idle connections | Set them. Today a page can hold 256 connections for as long as the session lives |
| 14 | Machines that reach the web only through a company proxy | Not supported at first. Fail at launch with a clear reason |
| 15 | Machines with a browser policy (A9) | Refuse to launch this mode |
| 16 | Destinations that are not on the default route, and how a VPN that splits it is recognised | Refuse, treat a split default route as one, and say at launch which routes are refused. Let the operator list further ranges. Other clouds may have service addresses like Azure's |
| 17 | What the operator's record holds | Refused destinations by name. Whether to record admitted ones is a privacy choice |

## Tests that need no public connection

Everything runs in two connected network namespaces with no way out. Schlub and the browser run in the first. The second stands for the internet: it holds public-looking addresses with listeners the tests own, and is reached only through the first one's default route. Addresses inside the first would be local, and the rules above refuse those. A resolver under the test's control answers names. No packet leaves the machine.

- **Matrix:** every class, notation and name rule above, on the parser alone and through a real browser.
- **Rebinding:** 100 trials with a resolver that changes its answer between lookups, and names with mixed answers.
- **Paths:** each row of the table above, with a listener on a private address counting arrivals. Zero is required.
- **Controls:** the same page with the check disabled in a test build must arrive. Without that, zero proves nothing.
- **Capture:** all traffic in the namespace for the whole run. Browser connections only to the relay, relay connections only to judged addresses, no UDP and no DNS from the browser's processes, lookups of the controller only to the test's resolver. The capture must be shown to cover the run.
- **Policy and route:** a machine policy that changes the proxy, a neighbour on a global address, a narrower route, and a default route split in two, which must still work.
- **Failure:** relay cannot start, relay dies mid-page, resolver hangs, 256 connections held, slow and endless answers.
- **Mode:** mixed launch options refused, no request or page can turn it on, a default build contains no way to do so.
- **Versions:** the settings the guarantees rest on, checked at every supported Chrome version.

## What the independent review needs

Approved already: the review comes before enabling, its first question, its scope in [security](security.md#public-web-mode-planned), and the maintainer's acceptance. **Proposed here, for the maintainer to confirm:** the two parts, who counts as independent, when a review lapses, and the list of conditions at the end.

**Who.** Someone who wrote neither the relay, the boundary, the S14 code nor this page, and who takes no part in the project's other reviews of this design. A different model from the same family does not count as independent for this purpose: the maintainer names a person or a firm. Experience wanted: browser networking or proxies, attacks through server-side requests and DNS rebinding, Linux sandboxing.

**Candidates.** None are named here. [Security](security.md#preparing-the-review) asks this package for them, and that part is **still owed.** The maintainer will assign a reviewer separately. A candidate should be asked for earlier published work in one of these fields, and for any tie to the project.

**Two parts.**

1. **Design, best before building.** D17 allows building behind an off switch before any review. An early opinion is cheaper than a rebuilt relay. This page, D4, D16, D17, the relay and the launch settings. Outcome: an answer to the first question, changes to the design, and which open decisions must be settled before code.
2. **Code and evidence, before enabling,** once S14 has been assigned and built. S14's code, tests, captures and gate record, on a frozen commit, with a build the reviewer makes themselves.

Part 1 does not enable anything, and part 2 cannot be skipped because part 1 went well. Issue #3 (the sandbox check) and the relay review owed since S5 belong to the same assignment.

**What the reviewer gets.** The source, build and test instructions, the namespace test setup, the raw captures and direct contact with the maintainer. Freedom to attack a test build in an isolated setup. No real accounts and no sealed benchmark material.

**What the reviewer delivers.** A written record with the commit reviewed, the method, what was not covered, findings by severity, and a plain answer: *adequate without root*, *adequate with named changes*, *needs the boundary*, or *not adequate*. Findings go through the private channel in [SECURITY.md](../SECURITY.md) until fixed.

**When it lapses.** The record names one commit. Changes to the relay, the address rules, name resolution, launch settings, the request check and its message reader, or the sandbox check need a further look before the next release. So does a Chrome version in which a setting the guarantees rest on changed.

**What enabling takes.** All of: S14's gate passed, part 2 recorded, no open finding the reviewer calls blocking, the open decisions settled, and the maintainer's written decision. Until then the mode, if built, would sit behind a build option that is off, and appear in no tool list, guide or package.

### Questions for the reviewer

1. Is relay enforcement adequate for ordinary public browsing without root? For which hosts would you say no?
2. Which paths out of Chrome are missing from the table?
3. Is it sound to rely on launch options and a profile preference for UDP and DNS? What would you check at each Chrome version?
4. Is the address rule complete? What would you add beyond the registries and `168.63.129.16`?
5. Is the order "resolve, judge, connect to that address, confirm the peer" right, and is anything between the steps?
6. Does either kernel option add real protection, and does it weaken Chrome's own sandbox?
7. Is the check of who may use the relay sound, given that it reads `/proc/net/tcp` at accept?
8. Does the option for local pages belong in the same product at all?
9. Does the sandbox evidence of issue #3 hold, and is it enough for hostile public content?
10. What should an operator be told that this page does not say?

## Limits of this page

It was written by an AI agent that has worked on this project's plans, from the code and the public sources linked above. No test was run for it except the namespace check on this host. It is preparation, not a security review. A second agent of the same model family checked it against the code and corrected it. That is not the independent review described above. Lines about today's code should be read against the code.

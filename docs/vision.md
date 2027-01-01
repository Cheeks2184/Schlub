# Product and scope

Schlub is a Linux-first browser for existing agents. Install a native controller beside a supported Chromium, give it a bounded task or keep its standard streams open, and get evidence the caller can use to decide the next step. The same contract should work in a terminal, a coding agent, a test harness and a VM with no desktop. No Schlub account, hosted service, model, telemetry or background setup.

This is the approved v1 scope. [Current capabilities](interface.md#s3-implemented-subset) cover controlled sites in a disposable, single-page session. [D15](decisions/D15-product-scope.md) accounts for the changes since the original plan. [D17](decisions/D17-replacement-readiness.md) adds public reading, turn economy, forms and collections to it, and makes replacement the measure: an unfamiliar agent given Schlub in place of its usual browser tools should finish more tasks with fewer blockers, workarounds and model calls and less total inference. [D18](decisions/D18-page-interface.md) puts first what the architecture review found missing: the agent sees the page a person would read, and what its actions changed.

## What success looks like

- An agent is asked about a public page. Its operator has allowed public browsing with one option. The navigation answer says what the page is and what is in the way, a reader view returns the main content with its links, and private networks stay unreachable. A consent banner is reported with its controls and the agent decides. Planned in [D17](decisions/D17-replacement-readiness.md).
- A text-only agent follows a result into a new tab, extracts rows with source refs and missing-value reasons, and closes the tab. A long or virtualized list makes its coverage clear.
- An agent chooses a size inside a frame. One call scrolls the right panel, checks that the item still matches, selects it and returns the changed total. If submission has no observable confirmation, the agent can stop with a receipt.
- A coding agent checks a failing width. It gets a clipped box, computed styles and one legible crop. Its harness chooses other widths and writes the report.
- A challenge interrupts a task. Schlub stops access and says what kind of help is needed. A trusted operator can decline. A host without an independent approval path can still use ordinary browsing and report the stop.
- An operator launches the same executable on a laptop or beside an agent on a server. A missing browser, incompatible build, blocked destination or unavailable protection comes with a specific remedy.

## Authenticated work

A researcher should be able to sign in privately, authorize a limited search and receive citations without sharing login material with a model. This is a [conditional v1 objective](decisions/D16-authenticated-browsing.md). The site must independently limit the account. The user chooses the scope, recipient and duration and can stop the task. A new challenge ends access. Resuming requires fresh authorization and a safe checkpoint.

Keep the browser alive for that task only. No saved login is required. Broader work such as editing draft listings or preparing an administrative change remains a post-v1 goal where a site can constrain the work. The human controls publication and other consequential execution. If trustworthy isolation is unavailable, stop and explain the limitation.

## Who owns what

| Owner | Responsibility |
| --- | --- |
| Agent and harness | Goals, model and prompts, semantic judgment, planning, retries after reconciliation, schedules, parallel jobs, machine placement, notifications and conversation |
| Schlub | Browser process and cleanup, policy at every browser operation, targeting, input, synchronization, scoped reads, bounded deterministic batches, evidence, uncertainty and handoff fencing |
| Operator and host infrastructure | Trusted launch configuration, user identity, isolation between principals, network and resource limits outside the process, retention and the independently authenticated path for protected decisions |
| User, site and native authenticator | Consent, secrets, challenges, transaction terms and authoritative application outcomes |

An agent host can play several roles only when their permissions are actually separate. A model with shell access as the operator can change how a process starts. The browser tool alone cannot confine that model. See [security](security.md).

## What earns a place

Protect users and prevent wrong or repeated effects first. Then maximize independently verified completions. Compare successful tasks by total model requests, tokens including retries and images, elapsed time and whole-browser resources. Fewer bytes on one turn can cost another round trip. Measure setup and maintenance as well.

A capability that an unfamiliar agent does not find or use has earned nothing. Judge every agent-facing change by how often it is selected, and prefer a sensible default or deterministic browser-side work over another tool or more guidance. Tool count and description size are measured outcomes, not goals.

Keep operations that require live browser state or reliably remove a round trip without deciding user intent. A bounded wait for a named change belongs here. So does walking one list the agent names, within caps and the site's published restrictions. Choosing the next product, crawling a site and deciding whether to buy belong outside. Prefer semantic evidence, then measured geometry, then the smallest useful image. Keep discoverable alternatives for inaccessible widgets. Report uncertainty and unsupported surfaces explicitly.

Support a stock browser and public protocols. Exclude engine forks, stealth, CAPTCHA solving, account farming, raw session export, arbitrary code execution, a general workflow language, a daily-driver UI, fleet services and credential custody. Do not promise every site, accessibility certification or safe autonomous use of arbitrary signed-in accounts. Reconsider scope with a reproducible task, an external alternative and a measurable benefit under the same safety constraints.

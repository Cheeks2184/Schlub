# D16 · Delegating work after private sign-in

**Approved S9 direction, proposed 2026-12-23.** Authenticated interaction is a product objective. Target one opt-in, short-lived literature search in v1, conditional on the [S9 gate](../roadmap.md#s9--authenticated-browsing). Start with a synthetic site. A fixture alone cannot establish support for a real database. If the required separation cannot be demonstrated, carry the same positive goal and tests forward after v1. No authenticated capability exists in S3.

## Five separate decisions

| Question | Owner and boundary |
| --- | --- |
| Who holds the credential? | The user, password manager or platform authenticator. No entry through tools or chat. Schlub never offers credential storage, lookup or autofill. The browser and site necessarily handle their part of authentication. |
| Is the user signed in? | The site establishes a session through direct human interaction. A completed prompt, URL, page label or passkey ceremony cannot establish which permissions the agent should get. |
| How long does state last? | One dedicated, disposable Chromium tree for the task. Keep its native state live. Temporary files may exist. No profile reopening, serialization or cross-process state transfer. |
| Who authorizes work? | The user makes a second decision on the private operator channel within the launch policy. That decision activates a bounded grant once. The grant can cover many permitted interactions. It cannot renew itself. |
| What may the agent do and learn? | The site limits account powers. Schlub further limits browser actions and outputs. The harness controls other tools and where released data goes. Each boundary needs independent evidence. |

## Existing mechanisms and tradeoffs

- [Playwright browser contexts](https://playwright.dev/docs/api/class-browsercontext) can be nonpersistent and [hold several pages](https://playwright.dev/docs/pages). Use the existing disposable process as the isolation unit. Keep the signed-in browser live while switching who may interact. No additional automation runtime, daemon or profile service is needed. A shared browser process would introduce a common failure domain.
- [Playwright authentication state](https://playwright.dev/docs/auth) is sensitive enough to impersonate an account. [Dedicated persistent directories](https://playwright.dev/docs/api/class-browsertype#browser-type-launch-persistent-context) add exclusive ownership and recovery obligations. [Chrome's debugging policy](https://developer.chrome.com/blog/remote-debugging-port) reinforces the choice to avoid everyday profiles. Reconsider dedicated persistence separately only with demonstrated repeat-login cost, private storage, locking, deletion, crash and upgrade tests. Reopening could never restore delegation.
- [Browser takeover in ChatGPT agent](https://openai.com/index/introducing-chatgpt-agent/) illustrates private user interaction. [Chromium headless](https://developer.chrome.com/docs/chromium/headless) does not display its windows. For a protected task use a headed browser from the start of the human phase on a trusted host surface. Do not add screen streaming or mobile infrastructure. [WebAuthn](https://www.w3.org/TR/webauthn-3/) keeps key operations with the authenticator. A browser login does not grant Schlub independent authority.
- A fresh task tab without an opener can leave the login page behind. [Tab-scoped state](https://developer.mozilla.org/en-US/docs/Web/API/Window/sessionStorage) may then be unavailable. [Service workers](https://developer.mozilla.org/en-US/docs/Web/API/Service_Worker_API/Using_Service_Workers) and other site state may still span pages. A fresh tab changes what the agent sees, without providing a new security boundary. Refuse unsupported continuity instead of copying state.
- Prefer a site-enforced restricted role or dedicated workspace. [OWASP authorization guidance](https://cheatsheetseries.owasp.org/cheatsheets/Authorization_Cheat_Sheet.html) calls for checking permissions on each request. Where a service offers a narrower [scoped API](https://www.rfc-editor.org/rfc/rfc9700.html#section-2.3), the harness may have a better option for high-impact tasks. API permissions do not narrow a browser login. Schlub should not become an OAuth client library or site integration catalog.

## What can actually be promised

Schlub can deny tools, revoke handles, bind work to a particular browser generation, limit reachable origins with host enforcement and restrict what leaves the controller. It cannot turn a powerful session into a limited site role. Even [HttpOnly cookies](https://developer.mozilla.org/en-US/docs/Web/HTTP/Reference/Headers/Set-Cookie#httponly) can accompany requests without being visible to page JavaScript. A click, navigation, search or background script can write state. A page may surface sensitive text in an allowed field. Blocking some verbs, labeling a task read-only or hiding the password does not prevent these effects.

Treat the entire effective site role and permitted output as potential exposure. Qualify only environments where that exposure is acceptable and bounded independently. Require trusted evidence of account, tenant and effective role from the application or a dedicated deployment with enforced isolation. Require a [continuing enforcement mechanism](../architecture.md#authenticated-task-lifetime) that survives concurrent role changes or stops access. A mutable account badge or a one-time check is insufficient. If reliable scoping requires a bespoke site driver, defer that route. Do not add per-site scripts to core.

The first candidate assumes a trusted site that enforces its role and limits data made available in the research workspace. Page content remains untrusted, including imported documents and instructions. No guarantee covers a malicious service deliberately encoding secrets into permitted output, a compromised host, or downstream reuse by the harness. If those risks are unacceptable, do not delegate.

## Workflows and stopping points

| Workflow | Useful agent work | Authority and human boundary |
| --- | --- | --- |
| Literature search, v1 candidate | Search a selected collection, page through results and return approved citations and abstracts with stable source identifiers. | Dedicated search role, explicit data recipient and limits. Disclose ordinary query logging. No saved searches, full-text downloads, export of account details or changes to subscriptions. Respect site and institutional terms. |
| Product listings, post-v1 | Prepare or update drafts for named products in an isolated draft workspace. | Require site-enforced draft-only access and object scope. A [Shopify product editing permission](https://help.shopify.com/en/manual/your-account/users/roles/permissions/store-permissions#products) can include publishing and archiving. Such a role alone fails this test. Use a separate human review and publish step. |
| Administration, post-v1 | Review one tenant's inventory or stage a bounded change request. | Dedicated role and test ledger per operation. No general administrator session. Access changes, deletion, billing, invitations and final execution stay human-led. |
| Mid-task challenge | Stop at the last safe checkpoint. After private authentication and fresh permission, re-observe the authorized work and continue only from confirmed facts. | Resume the task, never the queued input. If the site requires entering secrets on the agent-prepared page, or a prior effect is unresolved, leave that step to the user. |

Draft saves, autosave and review submissions can themselves cause external effects. Before enabling a write, require independent proof of destination, object, version, allowed fields, permitted side effects and server outcome. Bind any human confirmation to the actual terms at execution, as in [OWASP transaction guidance](https://cheatsheetseries.owasp.org/cheatsheets/Transaction_Authorization_Cheat_Sheet.html). If the site cannot enforce the distinction, provide a proposed change outside the live account for human application. No payment automation.

## Review and fallback

Use the [intervention state transitions](../intervention.md#delegation-after-sign-in) and [validation matrix](../validation.md#authenticated-workflows). A positive decision applies only to the tested workflow, site configuration, browser build, host isolation and output classes. Requalify on material change. Keep ordinary tasks free of protected-mode dependencies. No decision here approves implementation, real-account tests or a release.

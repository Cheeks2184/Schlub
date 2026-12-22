# Product and scope

Schlub gives software agents a real browser with a small, predictable control surface. A human may grant access, complete a challenge or take over briefly. Ordinary browsing belongs to the agent. The project will not build a daily-driver browser UI.

## What success looks like

- **Research.** An inexpensive text-only agent follows a result into a new tab, finds a table, extracts rows with source references and reports missing values. It never needs a full HTML dump.
- **A difficult form.** An agent selects a shipping method inside a frame. Schlub scrolls the right container, waits out a transition, checks the selection and returns the updated total. If a confirmation times out after dispatch, the agent can reconcile it without submitting twice.
- **Frontend work.** A coding agent checks three widths against a local fixture. It receives two small crops and the affected elements' computed styles. A designer can reproduce the captures with the same environment and interaction sequence.
- **Private tasks.** An agent requests sign-in and loses browser access during the ceremony. A user approves on a trusted surface. Resumption may allow a narrowly scoped task, require a new session or end with only an outcome. Some pages cannot safely return to an agent.
- **Operations.** A developer runs one short-lived command. A team runs isolated, quota-limited workers on its own hosts. Both can integrate without an LLM inside Schlub or a Schlub account.

## Priorities

First protect the user and the integrity of actions. Next maximize verified completion across modern sites. Among equally safe and reliable approaches, minimize total task time, inference calls, tokens and machine resources. Include retries, images, setup, approval time and failed attempts in that accounting. A smaller observation that causes another model turn may cost more.

Put deterministic work close to the browser. The agent owns intent, semantic judgments and planning. Schlub owns grounded observations, action mechanics, bounded control flow and evidence. The operator owns permissions, trust and retention. Never infer consent from page content or a model's assertion.

## Boundaries

Linux first. Support stock Chromium and test a lighter shell for well-defined workloads. Keep the core usable offline against local sites. Ordinary access to the web and the controlling agent's own model traffic are separate concerns. Distribute a native controller where practical. Chromium, fonts, platform services and optional trusted UI have their own lifecycles.

Aim for human browser coverage across accessible sites, rich applications, canvas, media controls, files, printing and responsive inspection. Track gaps such as DRM, native pickers, extensions, device prompts, inaccessible widgets, federated sign-in and hardware authentication explicitly. No promise of universal access, perfect visual equivalence, semantic understanding, automatic accessibility certification or safe delegation of arbitrary authenticated activity.

Exclude anti-bot circumvention, CAPTCHA solving, account farming, raw session export, covert operation, a hosted fleet, an embedded planner and an engine fork. Follow site rules and user authorization. Do not turn the batch language into a scripting runtime. Reconsider features through measured user tasks and the [decision log](decisions.md).

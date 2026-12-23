# Open decisions and risk register

The plan accepts MIT, Rust, Linux first, Chromium first, self-hosting, no embedded inference requirement and equal CLI/MCP/library semantics. Favor a single controller distribution and upstream browser builds. The choices below remain reversible. IDs are stable references for evidence and handoffs.

| ID and due stage | Working decision and main risk | Evidence that resolves or changes it |
| --- | --- | --- |
| D1 · S1 | **Closed 2026-12-22: minimal direct pipe adapter** ([record](decisions/D1-backend.md)). No candidate library passed the hard gates without a fork. The direct path built in half the time with 63 crates and passed the S1 gate. Risk: maintaining our own protocol client. | Revisit if the client's scope outgrows a maintained library that passes the hard gates, or if repeated protocol changes break action contracts faster than we can track them. |
| D2 · S5 | One disposable tree per controller, one writer. Separate jobs launch independent processes. | Four-process load, overload and soak. Browser memory dominates. No sharing across principals. |
| D3 · S5 | Keep a session across turns via existing subprocesses. No service or profile store in v1. | Test shell-only friction, lifetime exhaustion, crash cleanup and rotation. See [D15](decisions/D15-product-scope.md) for independent reconsideration triggers. |
| D4 · S5 | Host supplies isolation and network limits. Schlub enforces exact grants, including separate dependency scope. | Verify an independent Linux boundary and denied destinations across the whole tree. Without evidence restrict use to controlled fixtures. |
| D5 · S6 | Full Chromium, headless for ordinary use. Defer shell. S9 separately qualifies a private headed launch. | Reopen for material repeatable gains with a matching build and no coverage losses in the claimed subset. |
| D6 · S6–S7 | Native clips, clean PNG and measured incremental delivery. | Compare latency, reconstruction, target accuracy, legibility and actual host charges. Default to simpler delivery where deltas lose. |
| D7 · S8–S9a | Independent operator channel. Private sign-in requires a fresh isolated human browser. | Review fencing, direct human input, failure and output suppression. No same-page takeover. Without fresh authority the task ends here. |
| D8 · S9b | A separate decision may allow one live research task. All consequential execution stays human-led. | Prove site role, operation and release limits, stop and fresh authorization after challenge. Defer unsupported paths with evidence and no discovery. |
| D9 · S5 and S8 | Retire S10/S11. Host manages placement and messaging. | Test host loss, operator identity, revocation and decision races. Revisit separate connectors only with a demonstrated placement gap. |
| D10 · S4–S12 | [S2 contract approved](decisions/D10-contract-and-adapters.md). Ten tools at S3, 14,779 bytes in the recorded compact list. | Correct obsolete planning hints, keep the default below 16 KiB and measure optional groups, cancellation, actual host context and SDK upkeep. Freeze at S12. |
| D11 · S4 and S7 | [S3 loop approved](decisions/D11-observation-loop.md). On-demand AX, filtered revisions and guarded input. Move large-page work to S4a. | Measure scoped reads, identity under truncation and mutation, cache bytes and exact reconstruction. Revisit maintained state only with evidence. S7 evaluates pixel changes separately. |
| D12 · S4–S12 | [Comparisons](comparison.md#merged-build-follow-up) show low scripted cost and inconclusive agent advantage. | Correct T8 verification and prioritize T3 and T6 recovery. Measure model turns and timeout cost. Publish comparable failures, cost per success, user setup and engine upkeep. Reduce scope or reuse existing tools where the benefit disappears. |
| D13 · S4 and S12 | Extend the [build manifest](compatibility.md) for supported native surfaces. | Test PDFs, media, frames, file handling and actual hosts. Advertise only verified combinations. |
| D14 · S3 follow-up | [Foreground focus](https://github.com/Cheeks2184/Schlub/blob/45a84bd323dd0b5d6136f15e816c42e6c19a8e31/docs/decisions/D14-foreground-focus.md) on a separate branch. | Reserved for that implementation record. Reconcile at integration. No runtime changes imported here. |
| D15 · scope | [v1 boundary and implementation assessment](decisions/D15-product-scope.md). | S4–S8 priorities and S10/S11 retirements approved. Moved from [the review branch’s original D14](https://github.com/Cheeks2184/Schlub/blob/32db2e15ebde048c6e9f1c86f1f85df62134eb30/docs/decisions/D14-product-scope.md) to avoid a collision. |
| D16 · S9 | [Delegating work after private sign-in](decisions/D16-authenticated-browsing.md). | Proposed for review. Qualify research first. Keep drafts and administration as post-v1 objectives. No implementation authorized. |

## How to close a decision

Record context, constraints, alternatives, pinned evidence, negative results, accepted tradeoffs, operational fallback, reviewer and revisit trigger. Append or link a dated decision record and update the owning document and [status](../STATUS.md). Keep superseded reasoning discoverable. Where evidence is inconclusive retain the narrower, safer default. Flag decisions that change public behavior for maintainer review.

## Watch throughout

Watch for rising browser memory relative to controller gains, task success lost to aggressive filtering, repeated stale-target recovery, model-dependent cost shifts, treatment of inferred intent as authorization, accidental collection of personal data, approval fatigue, obscure platform dependencies and unowned security updates. Review risks at each gate. A positive benchmark never cancels a safety failure.

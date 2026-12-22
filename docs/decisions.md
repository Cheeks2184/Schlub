# Open decisions and risk register

The plan accepts MIT, Rust, Linux first, Chromium first, self-hosting, no embedded inference requirement and equal CLI/MCP/library semantics. Favor a single controller distribution and upstream browser builds. The choices below remain reversible. IDs are stable references for evidence and handoffs.

| ID and due stage | Working decision and main risk | Evidence that resolves or changes it |
| --- | --- | --- |
| D1 · S1 | **Closed 2026-12-22: minimal direct pipe adapter** ([record](decisions/D1-backend.md)). No candidate library passed the hard gates without a fork. The direct path built in half the time with 63 crates and passed the S1 gate. Risk: maintaining our own protocol client. | Revisit if the client's scope outgrows a maintained library that passes the hard gates, or if repeated protocol changes break action contracts faster than we can track them. |
| D2 · S5 | Use one browser tree per identity. Density may be limited by Chromium. | Measure memory and latency by concurrency. Admit contexts only for same-owner ephemeral variants with equivalent fixture results. Never merge independent trust boundaries to hit a density target. |
| D3 · S5 | Use explicit local service startup and an exclusive profile lock. Profile format changes may block downgrade. | Exercise contention, unclean exit and cross-version recovery. Choose file-only metadata or SQLite based on transaction and recovery needs. Document unsupported rollback paths. |
| D4 · S5 | Managed mode requires OS separation and enforceable egress. Host installations vary. | Demonstrate peer identity, process and filesystem boundaries, network mediation and quota enforcement on each supported deployment. If absent offer controlled developer mode only. |
| D5 · S6 | Keep full headless Chromium as default. Shell may improve density but change rendering and capabilities. | Match engine revisions and compare coverage, pixel quality and resource use. Offer a named opt-in subset only for a reproducible gain with no failures in its stated scope. |
| D6 · S6–S7 | Use native clips, clean PNG and optional deltas. Encoding, tiling or annotations may cost more than they save. | Publish latency, exact reconstruction, legibility, task success and actual image cost curves. Select thresholds by client and workload. |
| D7 · S8–S9 | Prefer a clean protected browser. Continuity and passkeys may require an interactive desktop. | Verify isolated headed mode, trusted input, authenticators and fencing on real supported Linux setups. If continuity cannot be secured, require a new ceremony and end with outcome only. |
| D8 · S9 | Limit reusable access to reviewed workflows. Generic sites may never provide binding order details. | Require authoritative transaction evidence, revocation and merchant test results. Keep unsupported actions human-led. Review privacy and payment obligations before real use. |
| D9 · S10–S11 | Private authenticated gateway and optional phone companion. Pairing and revocation add operational cost. | Compare existing identity infrastructure, private network availability and paired-device options. Require independent protocol review and recovery tests. No compulsory centralized identity or push service. |
| D10 · S2 and S12 | A small typed core plus optional tools may reduce schema overhead. Clients implement different MCP revisions and limits. | Pin working protocol versions, test actual clients, count schema and duplicate output tokens and choose presets. Preserve a subprocess route. |
| D11 · S3 and S7 | Maintained AX state and incremental views may get expensive on large dynamic pages. | Benchmark on-demand snapshots versus subscriptions with mutation bursts. Bound caches and fall back to scoped refresh when invalidation is uncertain. |
| D12 · S2, S5 and S12 | Independent project maintenance must earn its cost. The nearest competitor may already satisfy most tasks. | Publish comparable baseline coverage, failure modes and ongoing engine maintenance burden. Narrow scope, integrate upstream components or propose upstream work if advantages are unproven. |
| D13 · S4 and S12 | PDFs, media, native dialogs, accessibility and hardware vary by build. Single-file packaging may conflict with isolated helpers. | Track each capability by engine and platform. Evaluate reviewed external parsers or packaged helpers only for justified gaps. Never silently switch engines or claim untested coverage. |

## How to close a decision

Record context, constraints, alternatives, pinned evidence, negative results, accepted tradeoffs, operational fallback, reviewer and revisit trigger. Append or link a dated decision record and update the owning document and [status](../STATUS.md). Keep superseded reasoning discoverable. Where evidence is inconclusive retain the narrower, safer default. Flag decisions that change public behavior for maintainer review.

## Watch throughout

Watch for rising browser memory relative to controller gains, task success lost to aggressive filtering, repeated stale-target recovery, model-dependent cost shifts, treatment of inferred intent as authorization, accidental collection of personal data, approval fatigue, obscure platform dependencies and unowned security updates. Review risks at each gate. A positive benchmark never cancels a safety failure.

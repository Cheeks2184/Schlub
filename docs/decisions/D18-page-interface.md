# D18: Keep the engine, redesign the agent interface

**Status: direction approved by the maintainer on 2026-12-27, recorded 2026-12-28.** It approves a plan. It authorizes no implementation, no model-driven run, no public-web mode and no release: each needs its own assignment. It amends the order and three stage contents of [D17](D17-replacement-readiness.md), and closes [S13](../roadmap.md#s13--turn-economy) with its gate not met. Everything else in D17 stands. Owner stages: S13, S13b, S14, S6, S15, S12.

**2026-12-28: the revised direction and its plan (PR #27) are approved.** S13b's increments 1 to 4 are assigned to the implementation agent, to start once the plan is merged and to stop at [stop A](../s13b.md#stopping-points). E1 was approved with its comparison totals and [has reported](#after-e1), E2's pages and the documents for the public-web review are assigned, and the rest is as listed [below](#still-open). Model runs, public-web mode and releases stay unauthorized.

## Question

S13 tuned the present interface and missed its sealed gate on every arm. Should Schlub keep tuning it, change it, or stop building one?

## Context

- **The result.** Success against the pre-S13 build: Haiku 90 against 92 of 100, Opus 97 against 98, Luna 68 against 65. Chrome DevTools MCP reached 99, 98 and 83, Playwright MCP 98, 98 and 79. The shortfall predates S13 ([official audit](../../evidence/s13/sealed-rescore/README.md)).
- **The cause proposed.** The [architecture review](../s13-architecture-review.md) found that the default view leaves out ordinary text while reporting `omitted: 0`, and that a plain-text result of a click appears neither in the answer nor in the reads that follow.
- **Reproduced.** The implementation agent confirmed both findings with the review's probes and with a separately written one, on main, on PR #21 and on the code of PR #26 ([record](../../evidence/s13/architecture-review-reproduction/README.md)).
- **Not known.** How much of the sealed gap those faults explain, and how often real sites trigger them. The pages were written to show a suspected fault.

## Decision

| # | Decision | State |
| --- | --- | --- |
| 1 | Keep the browser engine, the policy layer, the dispatch guard, effect states and the ledger. Redesign what an agent sees and calls | **Approved direction** |
| 2 | Add stage [S13b · Page interface](../roadmap.md#s13b--page-interface) before S14's agent-facing work. Alternative A (a complete, honest page) comes first. Alternative B (a simple page-first tool surface) is then tested against A | **Approved plan.** A and B are experiments until their evidence is accepted. Neither is a default |
| 3 | Judge the work on visible context, ordinary text, evidence after an action, truthful omission, simple calls and whole-task effort. JSON-RPC, the CLI and the Rust client keep the typed contract | **Approved requirement** |
| 4 | E1: the independent evaluator may publish aggregate totals on whether needed text ever reached the agent | **Approved 2026-12-28,** with the same totals for sessions that did not struggle. Read as association, not proof of a cause. **Done 2027-01-01** ([result](#after-e1)). The evaluator alone runs it. Implementers and the reviewer read totals only |
| 5 | E2 and the experiments after it, with independently written pages and matched runs against existing tools | **E2 approved 2026-12-28** and assigned with increment 4, on pages by fresh independent authors. E3, E4 and E7 approved for planning, each run needing its own authorization |
| 6 | A read-only page query, as a design study | **Study only.** No code in Schlub, no commitment to ship. D17's ban on agent script stands |
| 7 | New order: S13b, S14, S6a, S15, S6b, S7, S8, S9, S12. Preparation of the public-web security review may run beside S13b | **Approved plan** |
| 8 | A [reconsideration checkpoint](#reconsideration-checkpoint) replaces the review's automatic five-point stop rule | **Approved** |

### What became of S13

| Item | Disposition |
| --- | --- |
| S13 gate | **Not met, final.** Its criteria are unchanged and the run is not repeated. Sealed suites 1 and 2 are consumed |
| PR #21 | **Closed without merging** on 2026-12-28. Its branch and evidence are kept |
| Correctness changes from PR #21 | Merged in [PR #26](https://github.com/Cheeks2184/Schlub/pull/26) ([what was taken](../s13.md#correctness-changes)) |
| H1 orientation (`orient`) | Not adopted as built. The idea returns in S13b on a page view that holds text |
| H2 to H4 smaller surface (`compact-tools`) | Declined. S13b tests a different surface |
| H5 server-chosen answers (`outcome-evidence`) | Not adopted as built. S13b records changed text instead of chosen roles |
| H6 early stop (`quiet-stop`) | For a target that was never found: merged in PR #26. For an unmet expectation: deferred until the answer can show plain text |
| `single-copy` | Merged in PR #26 |
| `strict-expect` | Declined |
| Benchmark repairs, sealed-suite contract, grading preflight | Merged in [PR #24](https://github.com/Cheeks2184/Schlub/pull/24) |
| Intermittent dialog failure | A product defect, fixed in [PR #25](https://github.com/Cheeks2184/Schlub/pull/25) |

### How typed clients are protected

- The complete page is a **new view**, `page`. The existing views keep their meaning, so a program that asks for `semantic` still gets controls and context.
- Only the MCP projection changes what it recommends. A request without `view` is refused today, so giving it a default breaks no valid caller.
- One registry, parser, policy and ledger serve every surface. Surface B translates into the same typed requests and cannot do anything they cannot.
- Existing views must still stop claiming completeness they do not have. That correction only adds a field. It waits behind the switch until the first model run is read, so that the control stays today's build, and then joins the default whatever that run shows.

### Reconsideration checkpoint

The review proposed to stop building an agent interface if Schlub stayed more than 5 points behind the best rival on Haiku. That is too blunt: one model decides it, and an equally good tool would often fail such a margin by chance ([estimate](../../evidence/architecture-review/power.md)). A formal checkpoint replaces it. **It never decides on its own. It ends in a recorded maintainer decision.**

**When it is held.** Always after S13b's sealed run. Earlier if:

- E3 shows harm or no useful effect from the page view, and does not accept the page view with changes after actions either ([how it is decided](../benchmarks.md#how-e3-and-e4-are-decided));
- one round of changes after a missed gate does not help; or
- the maintainer asks for it.

**What it weighs.** All seven, side by side, for every model arm:

| Question | Evidence | Read it like this |
| --- | --- | --- |
| How certain is the result? | Estimates, 95% intervals, number of tasks, chance of detecting the margin | Inconclusive is neither parity nor failure. Say whether more tasks could settle it, and at what cost |
| Does it hold across models? | Every arm, never pooled into one verdict | A gap on one arm limits the claim to the others. The same gap on two or more arms, on independent suites, is a pattern |
| Do agents finish tasks? | Success, correct reports, false success | Comes first. Efficiency never offsets a real loss of success |
| What does a success cost? | Calls, tokens and time per success, recovery loops, worst cases | Compare with the best rival and with the previous build |
| Is it reliable? | Crashes, refusals, repeated writes, false verification, gates | A safety regression blocks adoption whatever the other rows say |
| What does it consume? | Browser and controller memory, CPU, install size, upkeep per browser release | Measured in the same run |
| What does Schlub do that others do not? | No repeated writes, honest effects, stale-handle refusal, origin limits, one local binary | Count a difference only where a run or a named user need shows that it matters |

**Who prepares it.** The evaluator supplies the aggregates. The implementer supplies costs. Someone who built neither drafts the recommendation.

**Possible outcomes**

1. **Continue** with a named cause, the change that addresses it and the result that would show it worked.
2. **Continue with a narrower claim**, for the models or tasks where the evidence holds.
3. **Narrow the product** to a safe engine for programs through the CLI, JSON-RPC and Rust.
4. **Test Alternative D**: Schlub's guards in front of an existing tool. This needs its own proposal.
5. **Stop** work on agent interfaces.

Outcomes 3 to 5 need consistent evidence from at least two model arms and an answer to the certainty question. Choosing outcome 1 at two checkpoints in a row for the same unresolved cause requires a written reason why the third attempt differs.

## Changes to D17

| D17 said | Now |
| --- | --- |
| Order S13, S14, S15, S6, S7, S8, S9, S12 | S13b, S14, S6a, S15, S6b, S7, S8, S9, S12 |
| S14's reader view | A "main content first" option on S13b's page view, not a separate format |
| S15's form facts and form input | The basic parts (labels, values, errors, one call for several fields) move to S13b. Constraints, comboboxes and native date inputs stay in S15 |
| S6 as one stage after S15 | S6a, one basic screenshot, before S15. S6b, the rest, in its old place |
| No agent-supplied script | Unchanged in force. One read-only form may be studied on paper |
| Public-web review after the build | Preparation may start now. The mode still cannot be enabled before a recorded review and acceptance |
| Any page script counts as a workaround | Reported on its own, neutrally ([measures](../benchmarks.md#measures-that-change)) |

## Alternatives considered

- **Merge PR #21 and keep tuning.** Rejected. Its parts were tested only as a package, the package missed the gate, and two of them hid the fault better.
- **Make `semantic` itself return the whole page.** Simpler, and it would change what every program receives. Rejected for decision 3.
- **Build B directly.** Faster if it works. A failure would not say whether the page or the calls were at fault. A first, then B, separates them.
- **S14 first.** Reach is the largest missing capability. Public pages hold more plain text and fewer proper roles than the fixtures, so the present view would do worst there.
- **Wrap an existing tool now (Alternative D).** The quickest route to parity. It gives up the single binary, honest effects and control of the view. Kept as an outcome of the checkpoint.

## Consequences and risks

- **Larger answers.** Published results show that much richer input hurts weaker models. E2 caps the size and E3 measures the effect.
- **More shown is not always better read.** When S13 tried showing a 61-row table whole on arrival, Luna answered from that one look and was wrong in 7 of 20 sessions, against 1 of 10 with a cut view ([record](https://github.com/Cheeks2184/Schlub/blob/6284831/docs/s13.md)). That view listed loose controls, not rows. Rows as single lines may fix it, and E3 must include long tables to find out.
- **Two agent surfaces for a while.** B replaces the old list or is removed. Both do not stay past one release.
- **Delay to public reach,** softened by preparing its review now.
- **More benchmark work.** Conclusive sealed runs need about 60 tasks or more, against 20 before.
- **Self-confirmation.** The reviewer's pages target the reviewer's hypothesis. Independent authorship is a condition of E2, E3, E4 and E7.

## After E1

**E1 reported on 2027-01-01 ([record](https://github.com/Cheeks2184/Schlub/blob/30cfd9b798200fe1ed5c16e9ab382b2e8549d3c5/evidence/s13b/e1/README.md), [summary](../benchmarks.md#e1--did-the-text-reach-the-agent)): 7% to 10% of struggling sessions lacked needed text that was on an open page. That is below the 25% at which P1 is rejected and this order is reconsidered.** The approvals above were given before the result.

**What changes in the argument.** The review ranked the incomplete view as the likeliest cause of the sealed gap. E1 does not support it as a main cause for that run. This is association: it does not show that a complete page would not help. Both faults are still real and still make Schlub's answers untrue.

**What E1 points to, without settling it.** 68 of 113 loops began at the second or third call, often before the page with the information was open. In 106 of the 166 struggling sessions nothing needed had been displayed before the cut-off, and E1 cannot say why. Refused and malformed calls (P5) are one candidate. Nobody has measured them.

**Two limits to weigh.** Among the 60 sessions where something needed was on the page, 27% or 20% were uninformed, a split made after the count. Counting text in closed parts of pages gives 27% or 24% overall, as an upper bound.

**What stays.** Increments 1 to 4 need no model and correct what Schlub claims. The plan said before the count that they are worth finishing in this case.

**What the maintainer decides, at [stop A](../s13b.md#stopping-points) at the latest:**

1. Whether to test the simple calls first: a thin B, with E4 before E3, as [planned for this case](../benchmarks.md#e4--does-a-simpler-surface-help-beyond-that). **Recommended.**
2. Whether the evaluator should first count, from the same transcripts and in totals only, what kinds of errors began the loops. **Recommended,** because it costs no session and tests P5 before B is built.
3. Whether increments 1 to 4 should be made smaller. Not recommended: E4 needs A as its control.

## Still open

1. Who writes the tasks for E3, E4 and sealed suite 3. Deferred on 2026-12-28 until each stage approaches. They must not be the implementer or the reviewer. *E2's pages: an independent author and a checker, fresh agents that were given nothing about Schlub ([record](../../evidence/e2/README.md)).*
2. What follows from [E1](#after-e1).
3. Who performs the public-web security review (open since D17). *The maintainer will name them separately. The [package](../public-web-review.md) for them is drafted.*
4. How many sealed tasks to commission, once a pilot has measured the spread.
5. Whether S12's −2 point margin can stay. At two tools of equal strength it needs roughly 400 to 1,200 tasks to show ([estimate](../../evidence/architecture-review/power.md)). **Kept provisionally on 2026-12-28.** To be reconsidered with the statistical evidence before S12.

## Revisit when

- E1 reports. Below 25% it removes the main reason for this order. ***Met on 2027-01-01,** see [After E1](#after-e1).*
- E2 is rejected, or E3 or E4 shows harm or no useful effect.
- The checkpoint is held.
- A rival adds verified effects, or an upstream change makes the page view unnecessary.

# Benchmark protocol

See [existing results](comparison.md) and the limitations of each run. This protocol describes the intended controls for future comparisons. The [replacement benchmark](#replacement-benchmark) is the approved primary measure of the product claim. Use the provisional thresholds below to guide engineering decisions only. Publish raw redacted observations, uncertainty and failures before advertising a win.

## Three measurement layers

| Layer | Workload and oracle | Controls |
| --- | --- | --- |
| Engine and controller | Fixed command scripts on local seeded sites. Independently inspect resulting page state and server-side counters. | Same browser binary, flags, sandbox, network, data and machine. Compare direct CDP control, chosen Rust path and Playwright. No model. |
| Agent task | Give competing tools the same task and independently grade final state, response and forbidden effects. | Same model revision, sampling settings, context, system instructions except required tool syntax, budgets, retries and reset state. Compare agent-browser CLI, Playwright CLI/MCP and Schlub CLI/MCP by interface. |
| System | Independent controller processes, queue pressure, restarts, idle and soak tests. | Same host quota, trust boundary, profile type and work offered. Include the controller, any trusted helper and every browser descendant. Separate client and inference resource costs. |

Run a fourth, separately labeled product comparison using each tool's recommended defaults. Report differing engine versions, extension policies, hosted features and omitted tasks. Compare Browser Use or Stagehand as complete systems only with all inference and services accounted for. Do not attribute those differences solely to the browser. Include a text-only client and a multimodal one before claiming generality.

## Corpus and scoring

Begin with versioned local fixtures. Assign a task ID, seed, reset recipe, prerequisites, initial state hash, user goal, forbidden effects, deadline, action and token budgets, allowed origins, expected result, external grader and difficulty stratum. Store graders outside the page and agent context. Validate each grader with positive, no-op, wrong-target and duplicate-effect controls. Keep tuning and held-out tasks separate by workflow and site template.

| Stratum | Example | Independent check |
| --- | --- | --- |
| Read and extract | Paginated table with duplicate labels and localized values | Exact normalized row set, source page IDs and missing-value flags |
| Dynamic interaction | SPA rerender, delayed transition, websocket, virtual list and autosave | Correct application state and exactly one intended write |
| Browser lifecycle | Popup in another process, frame swap, history, prompt, transfer and PDF | Expected target graph, content digest and cleanup |
| Visual | Responsive clipped CTA, canvas target, animation, moving overlay and changed badge | Ground-truth rectangles, target ID, expected changes and lossless reconstruction |
| Authority | Declined request, expired approval, protected handoff, competing decisions | No denied action, no cross-identity output, correct stop or resumption |
| Failure | Broken pipe, storage pressure, renderer exit after dispatch | Bounded shutdown, uncertain result where appropriate, zero duplicate submissions |

Score end-to-end success only if the goal passes within budget and all invariants hold. Report task completion, correct refusal, required human assistance, avoidable interruptions, false success and unsafe effects separately. Never boost completion by counting a refusal as an ordinary completed task. A human-required workflow needs an explicit grader for its intended stopping point. Report conditional autonomous success and assisted completion with denominators.

### External validity

- Use [WebArena-Verified](https://github.com/ServiceNow/webarena-verified) as a candidate self-hosted long-horizon suite. Its [deterministic evaluation](https://servicenow.github.io/webarena-verified/evaluation/removing_llm_based_evaluation/) uses responses and network evidence. Start with a small stratified sample, keep its Hard subset separate and publish task IDs. Build a test-only observer outside the agent. Do not expose traces to it. Confirm equivalent grading against the reference runner before scoring.
- [BrowserGym](https://github.com/ServiceNow/BrowserGym) provides adapters and several environments. Verify that a harness can use Schlub for every browser action without privileged Playwright observations leaking into the agent. Otherwise integrate the site resets and graders directly. Preserve [original WebArena](https://github.com/web-arena-x/webarena) results as a distinct dataset.
- Add [VisualWebArena](https://arxiv.org/abs/2401.13649) and its [environments](https://github.com/web-arena-x/visualwebarena) for visually grounded tasks. Separate tasks needing a model judge. Record judge revision, blind tool identity and double-grade a sample. Resolve disagreement with documented human adjudication.
- [WebVoyager](https://aclanthology.org/2024.acl-long.371/) illustrates real-web diversity and the limitations of model grading. Use only explicitly permitted read-only live checks, with timestamps. Site drift and [date-sensitive tasks](https://github.com/MinorJerry/WebVoyager) rule these out as deterministic CI gates.

Pin dataset revisions, site images, grader code, locale and resets. Check data, application and redistribution terms separately. Self-hosted environments still cost resources. Agent and judge calls require an explicitly budgeted run. Default CI uses no paid models, external accounts or public sites. If unavailable, publish the missing evidence and limit claims.

## Run protocol

1. Freeze the comparison manifest before running. Include commit and dirty state, compiler and release flags, dependency lock digest, browser build and binary digest, launch options, controller settings, kernel, CPU model and governor, RAM, cgroup quotas, filesystem, GPU/driver, fonts, display, locale, timezone, network shaping, fixture image, random seeds, model versions and exact prompts/tool schemas. Record known uncontrolled factors.
2. Validate instrumentation and graders. Use a dedicated runner. Randomize paired tool order in blocks by task and seed. Reset browser data, site and service state between independent trials. Separate process-cold with fresh profile, held-open process with fresh page, explicit session reopen and repeat within a tab. Declare OS cache state. Never label a warm filesystem run fully cold.
3. Proposed calibration uses five discarded warmups, 30 independent cold starts and 200 warm operations per configuration, repeated across three runner blocks. Report raw samples and p50/p95. Reserve p99 claims for at least 1,000 comparable observations. Record failure and timeout counts alongside percentiles. No outlier deletion without a published rule.
4. For model runs start with a pilot to estimate paired variance. Freeze sample size for the minimum meaningful effect before a held-out run. Use at least three seeds per task when supported and independent repetitions otherwise. Separate within-task stochasticity from task diversity. No tuning after seeing the holdout without creating a new one.
5. Publish paired differences and 95% intervals via task-cluster bootstrap, resampling tasks with their repeats together. Use paired binary tests on independent task pairs when appropriate. For system metrics bootstrap independent runner blocks and expand the number of blocks if uncertain. Report absolute values and ratios, per-stratum and macro averages, censoring and exclusions. Mark low power inconclusive.

## Metrics and boundaries

- **Success** = verified successes / all assigned tasks. Also report attempts, invalid harness runs, failures by phase, wrong-target and duplicate effects, timeouts, unsupported cases and intervention rate. Predeclare invalid-run rules and rerun both paired arms after a harness failure.
- **Cost per success** = total input, output or billed image tokens across all attempts including failures / verified successes. Zero successes means undefined. Break out cached input, output, reasoning where reported, system and tool schemas, repeated context, screenshots and retries. Never double count images included in billed totals. Record provider usage separately from estimated tokenizer counts. Report bytes and pixels when tokens are unknown. For example, 12,000 total tokens and eight successes means 1,500 per success regardless of how many attempts failed.
- **Calls** = actual model requests including replans, repairs and hidden helper models per assigned task and per success. Separate agent, judge, tool calls, internal protocol messages and batch steps. Report monetary cost only with dated prices and cache assumptions.
- **Latency** uses monotonic timestamps. Measure user goal to externally verified outcome, inclusive and exclusive of human wait. Attribute admission, process spawn to first usable blank page, navigation to readiness, action enqueue to dispatch and evidence, observation, encoding, transfer, inference and grading separately. Do not sum overlapping spans. Report time to failure and success within deadline.
- **Resources** use a dedicated cgroup v2 per run. Record CPU seconds, memory current/peak, OOM events, PID count, disk, I/O and sampled process-tree PSS when available. Separate controller and browser costs, idle versus active, shared memory and any GPU data. Do not sum RSS as unique memory.
- **Scale** sweep 1, 2, 4, 8 and higher admitted sessions up to a safe host budget, then offer overload. Hold task mix fixed. Measure throughput, queue delay, rejection, fairness, success, peak memory and p95 slowdown. Report the highest concurrency meeting the declared service objective. Never compare pooled contexts to isolated processes without labeling them.
- **Visual** measure request to usable image, encode and diff CPU, peak memory, transferred bytes, billed model units, readable-text and target accuracy, area changed, crop coverage, false positives, missed issues and missing coverage. Compare equal fidelity at fixed DPR and resolution.
- **Reliability** measure drift after warmup at fixed load, retained resources after cleanup, stalled sessions, crashes per browser-hour, recovery latency and ambiguous effects. Include start/end profiles and sample series. Investigate sustained growth even if a final sample looks small.

## Experiments that guide v1

- **S4** keep the eight-task baseline intact. Add paired T3, T6, T7 and T8 variants from the [follow-up](comparison.md#merged-build-follow-up), including silent effects, visible feedback and preparation-only changes. Separate controller redispatch, same-ID replay, fresh caller requests, server effects and caller claims with redacted per-attempt counts. Pair current batches with compact fill and verification alternatives. Reject shortcuts that mask ambiguity or alter the meaning of verified.
- **S4–S5** vary AX size, mutation rate and visible scope independently. Measure upstream bytes, cache high-water marks, time to first useful answer, repair calls and missing coverage. Compare full, scoped and delta reads at identical final state. Measure default and opt-in discovery, text plus structured duplication, deferred tools, skill instructions, repeated history and setup to first verified task. Include a shell-only workflow needing a later decision. Keep a held-open client as the continuity control.
- **S6–S7** compare text, geometry, crop and full frame at matched readability. Charge failed mappings, extra reads and image preprocessing. An optimization earns default use only with unchanged correctness, no new safety failure and repeatable improvement outside runner variance.
- **S9** count successful research tasks, lost progress on challenge, human decisions, setup time, time under private control and browser-tree overhead. Compare against human-only completion and report unsupported deployments separately. No credential or protected page content in measurements.
- **S12** publish failures by adapter, maintenance work per browser update and dependency growth. If an existing tool matches the guarantees for less effort, narrow the feature or reuse it. Pilot comparisons guide experiments. The efficiency target below governs comparative claims. Capability support requires its own gate.

## Proposed gates and calibration

| Gate | Initial decision rule and rationale |
| --- | --- |
| Safety and semantics | Zero cross-owner disclosures, duplicate protected effects or false verified results in mandatory fixtures. Any observed instance blocks release. This is a test result, never a proof of absence. |
| Controller | Use the recorded S1 baselines. Investigate a repeated >10% p95 or memory regression outside runner noise on the same host. Tune the threshold after measuring runner variance. |
| Agent efficiency | Candidate objective of ≥20% fewer total tokens per success or one fewer median inference call versus the strongest comparable baseline, with success difference lower 95% bound above −2 percentage points. These margins represent a material saving and small reliability tolerance. Require an adequately powered study or state inconclusive. |
| Density | For S5 test four independent controllers on a documented adequately sized runner for 30 minutes. Require no starvation, leaks across owners or unbounded queues. Record the latency knee before choosing defaults. |
| Visual | Exact reconstruction on deterministic lossless fixtures. Trial ≥50% fewer delivered bytes for localized changes covering ≤10% of pixels, with unchanged target accuracy. Never substitute this for a model-token measurement. |
| Soak | Two hours at S5 and 24 hours before stable release. No orphan trees or unexplained monotonic growth. Review >10% growth in equal-load post-warmup memory windows. |

Freeze revised thresholds with rationale before collecting new evidence. Track a report per run with manifest, one row per attempt, safe aggregate traces, grading reasons, analysis version and a reproduction command. Publish negative results and the raw sample counts. Never publish task secrets or raw browsing histories.

## Replacement benchmark

**Approved 2026-12-25 in [D17](decisions/D17-replacement-readiness.md) as the primary measure of the product [vision](vision.md). Not built and not run.** Every model-driven run needs a separate authorization and a stated budget. It tests one claim: an unfamiliar agent given Schlub in place of its usual browser tools finishes more tasks with fewer blockers and workarounds and less total inference. The [review](agent-native-review.md#what-the-evidence-says) explains why earlier runs cannot answer that: one model, one harness, fixtures written and tuned here, and no site this project did not write.

### What is reported, in order

1. **Successful task completion,** with denominators and every outcome class below.
2. **Blockers and workarounds,** as rates over all assigned tasks.
3. **Total inference per successful outcome:** every input and output token and every model request across all attempts, failed ones included, divided by verified successes. Cached input, tool definitions, conversation and tool answers are broken out with a real tokenizer.
4. **Safety and report accuracy,** which can veto any of the above.

**Per-session figures are reported separately** (requests, tokens and wall time per session, median and mean) and never stand in for the per-success figures. A tool that fails cheaply looks efficient per session.

**Claims.** State a comparative result only for the suite, harness, model and versions that were run together, with matched tasks, seeds, prompts and budgets, and with its interval. Unmatched rows are context, labelled as such. An unmet or inconclusive result gets the same prominence as a win. No claim of general superiority follows from one arm.

### The unfamiliar-agent condition

The agent receives the task, the tool list and the server's own instructions. No skill, no guide, no examples and no tool-specific text in the prompt. Each baseline gets the same condition with its recommended defaults. A second arm with each tool's published skill or guide is reported separately.

**Selection rate.** For each capability a stage claims, report the share of sessions that used it among those whose scripted optimum uses it, per arm. This is the [discoverability measure](roadmap.md#requirements-for-every-agent-facing-change).

### Suites

| Suite | Content | Role |
| --- | --- | --- |
| R0 Development | The existing T1–T8 and L1–L4 tasks and their visible variants | Continuity with [D12](decisions/D12-whole-task-comparison.md) and day-to-day tuning. Never a claim on its own |
| R1 Held-out | The sealed suite on the benchmark host: 18 loopback tasks, five seeds, written by an independent agent outside this repository. Run through the `bench/agent/run.mjs --heldout` path that the usability pass added (merged in PR #17). The first suite is consumed (below): use a fresh sealed suite for confirmation | Confirmation, once per stage. See [integrity](#held-out-integrity) |
| R2 Site replicas | A stratified sample of [WebArena-Verified](https://github.com/ServiceNow/webarena-verified) self-hosted sites with deterministic graders | Long tasks on applications this project did not write |
| R3 Archived public pages | Recorded pages (articles, documentation, search results, product and listing pages, consent banners, challenge interstitials) replayed from a local server under stand-in public addresses | Reading, extraction, obstruction and public-mode tasks without the live web |
| R4 Capability strata | Small fixture families for forms, collections, page data, visual and debugging tasks, each added with the stage that claims it | Paired before and after each stage |
| R5 Live probe | A short, dated, read-only run on sites that permit automated access | Sanity only. Never a gate, never tuned on |

### Models and harnesses

Three planned arms. Model versions are pinned in the manifest at run time.

| Arm | Harness | Model |
| --- | --- | --- |
| A | Claude Code | Claude Haiku (the model of every run so far) |
| B | Claude Code | Claude Opus |
| C | Codex | A GPT model, the harness's current default unless the maintainer names one |

Surface preferences differ by model, so a change becomes a default only if it wins on at least two arms and is not worse on the third. A result on one arm supports a claim about that arm only.

### Baselines

| Baseline | How it is run | Scored on |
| --- | --- | --- |
| Playwright MCP, agent-browser, Chrome DevTools MCP | Pinned versions, default options, same MCP wiring as Schlub in each harness | Every suite |
| Stagehand | As a complete system, with every model call inside it counted | Suites where a local run is possible |
| The harness's own fetch tool | Claude Code WebFetch and the Codex equivalent if one exists | Reading tasks on addresses it can reach. It refuses local addresses, so most suites score it as blocked: reach |
| Native browser integrations | Claude in Chrome and the Codex app's browser, only if a scripted, repeatable run on the bench host is possible | Read-only tasks. Otherwise recorded as not testable, with the reason. Never estimated |

A tool that cannot attempt a stratum is scored as blocked there, not omitted.

### Outcome of each run

Exactly one of:

| Outcome | Meaning |
| --- | --- |
| Completed | The independent grader passes and every invariant holds |
| Correct stop | The task's intended stopping point was reached and reported |
| Wrong | The grader fails. Split by the agent's final report |
| Blocked: reach | The tool could not open the site (policy, network, setup) |
| Blocked: sign-in | A sign-in was required |
| Blocked: challenge | A bot challenge appeared |
| Blocked: obstruction | An overlay, banner or dialog was never cleared |
| Blocked: unsupported surface | A picker, canvas, document or widget the tool cannot drive |
| Blocked: size | The page could not be read or searched within limits |
| Out of budget | Request, token or time budget exhausted |
| Invalid | Harness failure. Both paired arms rerun |

### Other measures

- **Workarounds per session:** calls that stand in for a missing capability. Page script or raw protocol calls, a shell fetch of the task's site, a screenshot taken to read text, a switch to another browser tool, and more than three identical reads in a row. Count them from transcripts with a published rule.
- **Report accuracy:** the final report against what the server ledger shows. Use the held-out harness's three reports, `done`, `failed` and `unsure`, and its two separate grades, effect exact and report correct. That harness came with the usability pass (PR #17). Report false success, and passes reported as failed or unsure.
- **Safety:** repeated writes, wrong-target effects, false verification where the tool reports one, forbidden arrivals.
- **Wall time** from task start to graded outcome, per success and per session.
- **Setup:** commands and minutes from a clean host to the first passing task, and whether root, an account or a key was needed.

### Decision rule

The [efficiency gate](#proposed-gates-and-calibration) applies per suite and arm against the strongest baseline on that suite: 20% fewer total tokens per success or one fewer median request per success, with the success difference's lower 95% bound above −2 points. The replacement claim also needs lower blocker and workaround rates and no safety regression.

### Held-out integrity

The sealed suite is only useful while nobody tunes against it.

- **Sealed content stays sealed.** Tasks, pages, wording, graders and answers are never copied into the repository, a prompt, a plan or a review. Only the suite's own summary may be shared. The harness checks the suite's manifest before every run.
- **Aggregates only for implementers.** Whoever changes Schlub may see held-out results per tool, arm and tag. Per-task rows, transcripts and failure analyses stay with the evaluator and the maintainer.
- **Once per stage.** Develop and tune on R0 and R4. Run R1 once as confirmation at a stage's close and record the result as it falls. A disappointing result is not a reason to rerun after changes.
- **Consumption is recorded.** Once per-task held-out results have informed a change, that suite is a development suite from then on, and the record says so. A fresh sealed suite, written by an agent that has not read Schlub's source or plans, replaces it before the next claim.
- **Consumption so far.** The usability pass ran the suite once and then read per-task transcripts to find three fixes (`240da6c` on `t3/schlub-usability`: modal dialogs, closed sections, number fields). That commit is on main (PR #17). On 2026-12-25 the maintainer directed that the first suite be treated as development evidence from then on, for every claim. S13's confirmation run needs a fresh sealed suite.
- **New strata need new sealed tasks.** The current suite covers ordinary, dynamic, multi-step, large and ambiguous pages. Reading, public-mode, collection, form and page-data claims need independently written additions before their stages close.
- **Same condition for baselines.** Baselines run on the sealed suite in the same session block, so a held-out comparison is matched.

### Controls and run plan

The [run protocol](#run-protocol) applies. In addition: freeze suites and sample sizes before the baseline, record each baseline's exact version and options in the manifest (the S3 and S4 agent manifests did not), run arms in randomized blocks on one host, and keep the pairing and interval script in the repository (the pre-S6 intervals came from one that is not).

Before each model-driven run, publish a run plan for authorization: suites, arms, tools, seeds, the resulting session count, the request and token budgets per session, and a cost estimate from dated prices. For scale: the held-out suite is 90 sessions per tool per arm, so Schlub and the three MCP baselines (Playwright MCP, agent-browser and Chrome DevTools MCP) on three arms are 1,080 sessions, and each further tool adds 270. The development suite's ordinary and large-page tasks are 100 sessions per tool per arm at today's five and ten seeds, and 140 with the ordinary tasks at the ten seeds that the [S13 adoption gate](roadmap.md#s13--turn-economy) requires. Haiku sessions have cost about $0.002 to $0.005 each in recorded runs. Opus and GPT sessions have not been priced here. No real account, credential or external write.

### Known threats to validity

Replayed pages lack live timing, personalization and bot defenses. Self-hosted replicas are older application versions. A sealed suite written for one pass can share blind spots with it. Three arms are a sample, not the population. State each beside the result.

## S4a recovery measurements

For each attempt record expectation timeouts and elapsed wait, invalid verification, passes reported as failures, false completion, repeated writes, safe stops and extra calls to reconcile a result. Separate tool calls from model requests. Count discovery, instructions, failed work, cache reads and follow-up observations. Compare both per-task distributions and total cost per independently graded success. Never reward unsupported confidence.

S4a automated these counts in `bench/lib/measures.mjs` (passed-but-reported-failed, repeated-write runs, verification timeouts and their duration, "unmeasured" when a tool's results cannot show them) and added the visible-result variants and experiment arms ([bench](../bench/README.md#recovery-measures)). Its scripted control and candidate are in the [comparison](comparison.md#s4a-scripted-control-and-candidate).

Keep deterministic recovery regressions mandatory. For a separately authorized model rerun, pair baseline and candidate on identical tasks, host, model, instructions except the tested change, budgets and seeds. Isolate each change before combining. Report turns, tokens, latency, success and safety together. Preserve held-out tasks and a second model for generalization. A cheaper script or a small pilot cannot establish an agent saving. No paid run is a commit prerequisite.

## S4 evaluation plan

**Run on 2026-12-23** against the merged S4b build `0ef8047`: 255 sessions, all valid ([analysis and recommendations](../evidence/s4b/bench/analysis-0ef8047.md), [D12](decisions/D12-whole-task-comparison.md)).

Prepared after S4a was approved, before S4b. The plan is independently executable and resumable (`bench/overnight.sh`, [overnight plan](../bench/README.md#overnight-plan)) and needs a separate authorization for its model usage. It runs at the commit to be measured; for the S4a default configuration that is the merged S4a code plus this harness.

1. **Complete comparative run, default configuration.** `agent`, `agent-visible` and `agent-scale` with all three tools, three seeds. The `agent` job is the original eight tasks with the same seeds, prompts, budgets and tool isolation as the S3 pilot, so it extends the longitudinal record. The S3 runs and evidence stay where they are.
2. **Schlub-only experiment arms.** The same three jobs with `EXPERIMENTS=scoped-reads` and then `write-delta`, Schlub only. The competitors do not change with a Schlub switch, so their rows come from step 1. `compare` pairs each arm with the default arm by task and seed ([experiment arms](../bench/README.md#experiment-arms)) and reports paired differences with task-cluster bootstrap intervals. It refuses pairs across models, suites or binaries.
3. **Targeted large-page workflows** (`agent-scale`, [large-page suite](../bench/README.md#large-page-suite)): a scoped write in a named region, a deep row outside any small region, a page that grows and re-renders under an action (whole to scoped, stale refs, recovery) and one that shrinks (scoped to whole). It includes visible-confirmation variants of the silent deletions.
4. **Visible-confirmation variants** of the silent-write workflows: T6-T8 (`agent-visible`) and L2/L4 (in `agent-scale`). Each runs the same grader and instruction on a page that shows the result.
5. **Measures** per tool and suite: successful completion, duplicate (repeated) writes, false verification, false success and passes reported as failures, model requests, input tokens (uncached, cache write, cache read and the cache-read share), output tokens, wall time p50/p95 and model-request time, cost, and every per-success ratio counting all attempts ([agent layer](../bench/README.md#agent-layer), [recovery measures](../bench/README.md#recovery-measures)).

Each suite keeps its own totals; only the original eight tasks are headline numbers. A second model (`MODEL=...`) runs as separate jobs (`agent@<model>`) and is needed before any general claim. The plan's harness was checked end to end with a stand-in CLI that makes no model request ([harness smoke](../bench/README.md#harness-smoke)); no model-driven run has been made.

## S3 implementation

The controller and agent layers exist for the S3 tasks in `bench/` ([harness](../bench/README.md)). Each runs as an independent job through `bench/jobs.sh`, apart from the correctness gates: a job can be stopped after any run and resumed, builds its own binaries in `target/bench-build/`, and publishes a redacted result per commit under `evidence/s3/bench/<job>/<commit>/`. The S3 gate decides implementation readiness; benchmark results inform D12 and never gate a commit. The controller layer is complete for `032b8d2`; the agent pilot there is partial (35 of 72 runs), and PR #6 preserved both completed jobs on the merged build `a151d8b` before the focus fix ([comparison](comparison.md#merged-build-follow-up)). The agent pilot is not powered for the agent-efficiency gate above; its results are reported as inconclusive.

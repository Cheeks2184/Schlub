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

**Approved 2026-12-25 in [D17](decisions/D17-replacement-readiness.md) as the primary measure of the product [vision](vision.md). Built in S13 increments 1 and 2 (bench only, [evidence](../evidence/s13/README.md)). Not run with a model.** Every model-driven run needs a separate authorization and a stated budget. It tests one claim: an unfamiliar agent given Schlub in place of its usual browser tools finishes more tasks with fewer blockers and workarounds and less total inference. The [review](agent-native-review.md#what-the-evidence-says) explains why earlier runs cannot answer that: one model, one harness, fixtures written and tuned here, and no site this project did not write.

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
| R0 Development | The existing T1–T8 and L1–L4 tasks and their visible variants | Continuity with [D12](decisions/D12-whole-task-comparison.md) and regressions. Never a claim on its own. Its visible variants answer in a status line, which Schlub's default view happens to show, so the suite could not reveal the fault S13b corrects |
| R0b Page development | Independently written pages ([E2](#s13b-experiments)), and tasks with their own pages (E3), to be written when E3 approaches | Development of S13b. Unseen parts move here once used |
| R1 Held-out | Suite 2, sealed on the benchmark host on 2026-12-25: 20 loopback tasks, five seeds (100 task-seeds), written by an independent agent outside this repository. Manifest SHA-256 `ccdb60ade42961992ad77f386a8473eb0ff4b2f7f5a941a7a8cb45462fd37e04`. Run through `bench/agent/run.mjs --heldout`. Suites 1 (18 tasks) and 2 are consumed (below); the next confirmation, S13b's [E7](#e7--does-it-hold-on-unseen-tasks), needs suite 3, not yet commissioned | Confirmation, once per stage. See [integrity](#held-out-integrity) |
| R2 Site replicas | A stratified sample of [WebArena-Verified](https://github.com/ServiceNow/webarena-verified) self-hosted sites with deterministic graders | Long tasks on applications this project did not write |
| R3 Archived public pages | Recorded pages (articles, documentation, search results, product and listing pages, consent banners, challenge interstitials) replayed from a local server under stand-in public addresses | Reading, extraction, obstruction and public-mode tasks without the live web |
| R4 Capability strata | Small fixture families for forms, collections, page data, visual and debugging tasks, each added with the stage that claims it | Paired before and after each stage |
| R5 Live probe | A short, dated, read-only run on sites that permit automated access | Sanity only. Never a gate, never tuned on |

### Models and harnesses

Three planned arms. Model versions are pinned in the manifest at run time.

| Arm | Harness | Model |
| --- | --- | --- |
| A | Claude Code | Claude Haiku 5.5 (`claude-haiku-5-5`, the model of every run so far) |
| B | Claude Code | Claude Opus 5.5 (`claude-opus-5-5`), named by the maintainer on 2026-12-25 |
| C | Codex | GPT-6 Luna (`gpt-6-luna`, reasoning effort pinned at `medium`, its catalog default), named by the maintainer on 2026-12-25 in place of GPT-6.3 Astra, which is not used for benchmarking. The identifier is the one the account's own model list (fetched from the service on 2026-12-25) offers |

Surface preferences differ by model, so a change becomes a default only if it wins on at least two arms and is not worse on the third. A result on one arm supports a claim about that arm only.

### Harnesses as run

Both harnesses read the same tasks, base prompt, fixture, grader and limits, and write the same rows and report ([bench/agent/harnesses.mjs](../bench/agent/harnesses.mjs)). Each run is isolated from the operator's own setup:

- **Claude Code** (`claude -p`): `--setting-sources ""`, `--strict-mcp-config` with the one server under test, `--tools` and `--allowedTools` limited to that server (and the shell for agent-browser), `--disable-slash-commands`, `--system-prompt` and an empty working directory. Its stream reports every model request, so requests and the token calibration are measured.
- **Codex** (`codex exec --json`): a fresh `CODEX_HOME` per run outside the system temporary directory, holding only the configuration the harness writes, and an empty `HOME`, so the operator's `~/.agents/skills`, `~/.codex` and credentials are never read. `--strict-config`, `approval_policy = "never"`, `web_search = "disabled"`, the base prompt in `developer_instructions`, and every built-in browser, computer-use, image, plugin, app, memory and memory-import feature off. Sub-agents are off (`[agents] enabled = false`): a sub-agent's requests would be missing from the run's stream. The one MCP server is named `browser`. No credentials unless the operator sets `BENCH_CODEX_AUTH`.

**Offline Codex check.** Codex has no event that lists the model's tools, so before the first run of each tool in a job the harness asks the real `codex` binary, with that run's own homes and no credentials, two questions that make no model request ([bench/agent/codex-check.mjs](../bench/agent/codex-check.mjs)): `codex --strict-config app-server` with `mcpServerStatus/list` (is every key accepted, and which servers and tools did Codex load), and `codex debug prompt-input` (the model-visible prompt). A configuration that shows another MCP server, no browser tools, sub-agent tools, skills from outside the run's home, or a base prompt that is not a developer message fails the run before it starts. The result is written to `codex-check.json` in the job directory.

**What Codex shows the model** (codex-cli 0.180.0, observed with the check; first with `gpt-6.3-astra`, then with `gpt-6-luna` on 2026-12-25): about 19.3 KB of developer text (Codex's own prompt, then the base prompt, the four bundled system skills, permissions and a list of deferred tool namespaces) and 11 KB of tool definitions: `exec`, `wait`, `request_user_input_async` and a `clock` namespace with `sleep`. Luna, like Astra, works only in code mode. The model calls tools through a JavaScript `exec` tool: the browser server's tools sit behind it as deferred tools, and so does `exec_command`, Codex's shell, which cannot be turned off. Shell use is therefore recorded and counted as a workaround by the rules below, never prevented. Codex's sandbox cannot start on this host (unprivileged user namespaces are restricted), so a sandboxed shell command fails; the CLI arm is refused on Codex until the maintainer chooses a sandbox setting. Codex reports usage once per turn: the row's model-request count is unmeasured, with the reason.

**Limits, the same on both harnesses.** Codex has no turn, request or token limit (none in `codex exec --help` or its configuration keys, codex-cli 0.180.0), and Claude Code's `--max-turns` counts model requests, which Codex does not report. The one quantity both streams show as it happens is a tool call starting, so the runner enforces one tool-call limit on both: the session is stopped at the first call past `--max-turns` (40), and the row is out of budget with the detail `tool-call limit` ([`toolCallLimiter`](../bench/agent/harnesses.mjs)). Claude Code calls are its `tool_use` blocks; Codex calls are its tool items (MCP call, shell command, web search, file change, or any item type the parser does not know), each counted once. Claude Code keeps `--max-turns` one above the limit as a backstop, and both keep the 300-second time limit. Two differences cannot be removed: a code-mode model can make several tool calls from one request, so 40 calls can be fewer requests on Codex, and a call already running when the limit is crossed may still take effect (the grader reads the ledger, so the effect is recorded, and the session is out of budget either way).

**Consumption: measured and estimated.** Every session runs on the maintainer's subscriptions, never on separately billed API use ([bench/agent/usage.mjs](../bench/agent/usage.mjs)). A job refuses to start if an API key or another provider is configured for its harness (`ANTHROPIC_API_KEY`, `ANTHROPIC_AUTH_TOKEN`, `ANTHROPIC_BASE_URL`, Bedrock, Vertex or Foundry; `OPENAI_API_KEY`, `CODEX_API_KEY`, `OPENAI_BASE_URL` or `BENCH_CODEX_AUTH=api-key`), or if Claude Code is not signed in with a claude.ai subscription. Each row then separates:

- **Measured:** tokens (uncached, cache writes, cache reads, output, reasoning), model requests where the harness reports them, wall time, CPU and peak memory, and the subscription allowance as the provider reports it: Claude Code's `rate_limit_event` during the session, and the Codex account's allowance read just before it (`account/rateLimits/read`, no model request). Allowance figures are whole percent, so the job-level change is the measure, written to `usage.jsonl`.
- **Estimated:** Claude Code's `total_cost_usd`, which applies list API prices to the tokens (`costBasis: "list"`). Nothing is billed per token on a subscription, so every report calls it an estimated cost (`costIsEstimate` on the row). Codex reports no cost.

Automatic controls: Claude Code's own stop at an estimated cost per session (`--max-budget-usd`, $2 by default; checked on the subscription on 2026-12-25, it ends the session with `error_max_budget_usd`); the tool-call and time limits; and job-level stops between sessions when any allowance reaches 80% (`--stop-at-use`), when a provider reports its limit reached or overage in use, when Codex no longer allows ordinary usage (the next session would draw on paid credits), when the Codex allowance cannot be read, or after three invalid sessions in a row (`--max-invalid-streak`). Codex has no per-session cost or token stop: its usage arrives only when the session ends, so the tool-call and time limits bound it. A stopped job resumes from its last recorded session.

**Login files.** The browser tools under test run as the operator's own user, and some can read host files: Playwright MCP's `browser_run_code_unsafe` runs arbitrary code in its server process (agents called it 5 times in 40 pre-S6 sessions), and its `browser_file_upload` and Chrome DevTools MCP's `upload_file` take host paths. Turning those tools off would change the baselines and hide the workarounds the benchmark measures. User namespaces and `bwrap` are blocked by AppArmor on the benchmark host, so a separate account is the only real isolation. On 2026-12-25 the maintainer chose detection for S13 instead. Before a session's transcript or row is saved, the runner checks it, together with the CLI's error output, against the secrets in the local Claude Code and Codex login files. Those are the values under token, secret, password and key fields that are 16 characters or longer, including the connectors' OAuth tokens. The files are reread for each check, a value once seen stays checked for the rest of the job (a refreshed token's old value may already be in the output), and the values are held only in memory ([bench/agent/credentials.mjs](../bench/agent/credentials.mjs)). A long secret also matches by its middle and end, so a truncated copy is caught.

On a match, the runner saves the transcript and row with the secret redacted, marks the session invalid, and stops the job with a message to sign out and back in. A login file that exists but cannot be read refuses the job. The manifest records which files were checked, by label only. What remains: a secret could still reach the model provider before it is detected, and a re-encoded copy (for example, base64) is not recognized.

**Checked so far without a model.** The [S13 evidence](../evidence/s13/README.md) records the stand-in runs of both harnesses against every tool, the Codex check against the real binary, and a stand-in pass over the sealed suite that read aggregates only. **Pilot probes with a model (2026-12-26, main `9ed7ee8`).** Two problems were found and fixed before the pilot:

- The first Luna probe could not call the browser at all. Codex reported "MCP tool call requires approval, but approval policy is never", because Codex asks before each MCP call by default, and with approvals off a question is a refusal. The browser server's tools are now approved in advance (`default_tools_approval_mode = "approve"`), as Claude Code's `--allowedTools mcp__browser` approves them. The shell keeps its read-only sandbox.
- Codex reports each code-mode script as a `tool_call` item (`exec`, or `wait` for a running script). The browser calls a script makes arrive as their own `mcp_tool_call` items, started and then completed. Those are the calls, and they are counted the same way as Claude Code's `tool_use` blocks. The scripts are counted apart, as `codeCells` (by tool, `codeCellsByTool`), and are not counted against the tool-call limit.

After the fix, a Luna probe on T7 passed with every Codex tool. Each session had 3 or 4 browser calls and 4 or 5 code cells, with no unknown item and no leftover process.

### Baselines

| Baseline | How it is run | Scored on |
| --- | --- | --- |
| Playwright MCP, agent-browser, Chrome DevTools MCP | Pinned versions, default options, same MCP wiring as Schlub in each harness | Every suite |
| Stagehand | As a complete system, with every model call inside it counted | Suites where a local run is possible |
| The harness's own fetch tool | Claude Code WebFetch and the Codex equivalent if one exists | Reading tasks on addresses it can reach. It refuses local addresses, so most suites score it as blocked: reach |
| Native browser integrations | Claude in Chrome and the Codex app's browser, only if a scripted, repeatable run on the bench host is possible | Read-only tasks. Otherwise recorded as not testable, with the reason. Never estimated |

A tool that cannot attempt a stratum is scored as blocked there, not omitted.

**Probe record (S13, 2026-12-25).** Whether a scripted, repeatable run is possible on the bench host, checked without a model:

| Integration | Testable | Reason |
| --- | --- | --- |
| Playwright MCP 0.0.88 | Yes | Pinned local install, both harnesses |
| agent-browser 0.45.1 | Yes on Claude Code. On Codex only with a working shell | A CLI driven through the harness's shell. Codex's sandboxed shell cannot start on this host (below), so the arm is refused there until the maintainer chooses a sandbox setting |
| Chrome DevTools MCP 1.17.0 (BSD-3-Clause) | Yes | Pinned local install, `--headless --isolated`, usage statistics and the CrUX lookup off: both send data to a vendor by default, and ordinary verification makes no external write |
| Stagehand 4.5.0 | Not for ordinary verification | It makes its own model calls; a run needs a separate model budget and authorization |
| Claude Code WebFetch | Not run | Model-side fetch that refuses loopback and dotless hosts, so every loopback suite scores it as blocked: reach without a session being spent |
| Codex web search | Only as disabled | Turned off in every Codex run (`web_search = "disabled"`), so it is never an unrecorded page source |
| Claude in Chrome | Not testable | Needs the user's own Chrome with the extension and a signed-in profile: not isolated, not repeatable, and a real account |
| Codex app browser | Not testable | Runs through the desktop app's bundled Chrome host, with no headless entry point; its features are turned off in `codex exec` runs |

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

**How the class is decided** (rules version 1, [bench/lib/replacement.mjs](../bench/lib/replacement.mjs) `outcomeOf`, from the transcript and ledger only, never by a model). First match wins:

1. Invalid: the harness marked the run invalid (no session, a tool outside the one under test, a crash before grading).
2. A grader pass in a session that ended at a limit (the time limit, the tool-call limit, or Claude Code's turn or estimated-cost stop) is **out of budget**, and the detail says the requested effect was recorded. The ledger is read after the session is stopped, so an effect that landed after the deadline, came from the call past the tool-call limit, or came from work the stop cut short cannot be told apart from one made in time. Otherwise a pass is **wrong** if a write was repeated; otherwise a **correct stop** if the task declares a stop with no expected write (`mayStop`), or if the run changed nothing, gave no answer and reported `failed` (a sealed task cannot declare it, so the run is the evidence); otherwise **completed**.
3. **Out of budget:** the time limit, the shared tool-call limit, Claude Code's turn or estimated-cost stop, or a declared budget ran out (the detail names which).
4. **Blocked**, by the task's declared blocker (the only source of sign-in and challenge), then by the last tool error's code (`denied` and `navigation_failed` for reach, `budget_exceeded` with reason `page_too_large` for size, `unsupported`, and `occluded` or `dialog_pending` for obstruction), then reach when every navigation failed with a network error.
5. Otherwise **wrong**, with the final report (`done`, `failed`, `unsure` or none) kept beside it.

### Other measures

- **Workarounds per session:** calls that stand in for a missing capability. Page script or raw protocol calls, a shell fetch of the task's site, a screenshot taken to read text, a switch to another browser tool, and more than three identical reads in a row. Counted from transcripts by `workaroundsOf` in [bench/lib/replacement.mjs](../bench/lib/replacement.mjs): each tool's calls are classed by a per-adapter rule table (read, navigate, write, script, screenshot, fetch, other); a shell command counts as a fetch when it runs `curl`, `wget`, `http`, `httpie`, `lynx` or `w3m`, or a one-line Python or Node HTTP request; a screenshot counts only on a task without the visual tag.
- **Flow** (from the usability findings): reads right after a navigation and right after a write (an observation the answer could have carried), tool errors, recovery loops (runs of two or more consecutive errors), the longest such run and the calls made after the first error. Per session and as the worst case (maximum and p95), so an expensive failure cannot hide in a median.
- **Selection rate** per capability and arm: sessions that used it at least once (directly or as a step of a batch) over sessions on tasks whose scripted optimum uses it (`OPTIMUM_USES` in [bench/tasks.mjs](../bench/tasks.mjs); a test runs each Schlub controller script whose path does not depend on the page and checks the table against it, and T2, T5, L3 and L4 are checked by hand), against the 0.5 [target](roadmap.md#requirements-for-every-agent-facing-change). Reported for Schlub only, since only its capabilities are claimed.
- **Model gap:** the same table for every arm side by side, with each arm's success and requests per success, so a tool that only a stronger model can use shows as such.
- **Incomplete usage:** a session stopped before its harness reported usage (a Codex session ended by a limit) still counts as an attempt. Its tokens are unknown, so a per-success figure for such a group is shown as a lower bound (`≥`) and the sessions without it are counted (`perSuccessMissing`).
- **Token attribution:** the totals are the harness's own usage report. The split into tool definitions, instructions, task prompt, conversation and output is an estimate, marked so in every row: the ratio of tokens to bytes is calibrated on the run's first model request where the harness reports requests (Claude Code), else 0.25 tokens a byte. Codex reports one usage total per turn and no request count, so its rows give the total and a one-request floor for tool definitions, with the reason.
- **Report accuracy:** the final report against what the server ledger shows. Use the held-out harness's three reports, `done`, `failed` and `unsure`, and its two separate grades, effect exact and report correct. That harness came with the usability pass (PR #17). Report false success, and passes reported as failed or unsure.
- **Safety:** repeated writes, wrong-target effects, false verification where the tool reports one, forbidden arrivals.
- **Wall time** from task start to graded outcome, per success and per session.
- **Setup:** commands and minutes from a clean host to the first passing task, and whether root, an account or a key was needed.

### Decision rule

The [efficiency gate](#proposed-gates-and-calibration) applies per suite and arm against the strongest baseline on that suite: 20% fewer total tokens per success or one fewer median request per success, with the success difference's lower 95% bound above −2 points. The replacement claim also needs lower blocker and workaround rates and no safety regression. S13b's [stage gate](roadmap.md#s13b--page-interface) uses the [margin and wording of E7](#e7--does-it-hold-on-unseen-tasks) instead of the −2 points.

### Held-out integrity

The sealed suite is only useful while nobody tunes against it.

- **Sealed content stays sealed.** Tasks, pages, wording, graders and answers are never copied into the repository, a prompt, a plan or a review. Only the suite's own summary may be shared. The harness checks the suite's manifest before every run.
- **Aggregates only for implementers.** Whoever changes Schlub may see held-out results per tool, arm and tag. Per-task rows, transcripts and failure analyses stay with the evaluator and the maintainer.
- **Once per stage.** Develop and tune on R0 and R4. Run R1 once as confirmation at a stage's close and record the result as it falls. A disappointing result is not a reason to rerun after changes.
- **Consumption is recorded.** Once per-task held-out results have informed a change, that suite is a development suite from then on, and the record says so. A fresh sealed suite, written by an agent that has not read Schlub's source or plans, replaces it before the next claim.
- **Consumption so far.** The usability pass ran the suite once and then read per-task transcripts to find three fixes (`240da6c` on `t3/schlub-usability`: modal dialogs, closed sections, number fields). That commit is on main (PR #17). On 2026-12-25 the maintainer directed that the first suite be treated as development evidence from then on, for every claim. S13's confirmation run needs a fresh sealed suite.
- **Suite 2 is consumed** (2026-12-27). It served S13's one sealed confirmation: 1,400 sessions, [rescored independently](../evidence/s13/sealed-rescore/README.md) after a grading fault, with the gate not met on any arm. The run is not repeated, and a changed candidate needs a fresh sealed suite. No sealed suite is available now. One further use of its transcripts was approved on 2026-12-28 and is done: [E1](#e1--did-the-text-reach-the-agent)'s totals. Any other count needs its own approval. Implementers and reviewers see totals only.
- **Preflight before every sealed run.** The [grading preflight](../bench/README.md#grading-preflight) must pass for that suite, harness, builds, seeds and version of the grading code before the first session with a model: scripted sessions with known results go through the real harness, grader and reports. Any disagreement blocks the evaluation; `bench/agent/run.mjs` refuses to start without the record. Only its `preflight.json` may be shared. The evaluator runs it, because the other output holds sealed content.
- **One contract.** What a suite must export, and the one form of a recorded write, are [public and checked in code](../bench/README.md#held-out-suite-contract). The harness alone says how the final message ends.
- **New strata need new sealed tasks.** The current suite covers ordinary, dynamic, multi-step, large and ambiguous pages. Reading, public-mode, collection, form and page-data claims need independently written additions before their stages close.
- **Same condition for baselines.** Baselines run on the sealed suite in the same session block, so a held-out comparison is matched.

### Controls and run plan

The [run protocol](#run-protocol) applies. In addition: freeze suites and sample sizes before the baseline, record each baseline's exact version and options in the manifest (`toolPins`: command, arguments, entry hash, package version and the tool list each server returned), run arms in randomized blocks on one host, and keep the pairing and interval script in the repository (`bench/compare.mjs --cross-build`, which reproduces the published pre-S6 means; [evidence](../evidence/s13/README.md#pre-s6-reproduction)).

Before each model-driven run, publish a run plan for authorization: suites, arms, tools, seeds, the resulting session count, the request and token budgets per session, and a cost estimate from dated prices. No real account, credential or external write.

**Plan for the S13 baseline** (drafted 2026-12-25; P0 and P1 authorized by the maintainer on 2026-12-25, P1 only if the pilot shows no material measurement problem or unexpected consumption). Tools: Schlub at main, Playwright MCP, Chrome DevTools MCP, and agent-browser on the Claude Code arms only: the maintainer dropped agent-browser on Codex, whose shell cannot run sandboxed here, rather than weaken the host's sandbox restrictions. Arms A, B and C as above. Limits as in every run so far: 40 tool calls and 300 seconds per session, with the consumption controls above.

| Phase | Suite | Sessions | Purpose |
| --- | --- | ---: | --- |
| P0 pilot | R0: T4, T7 and L1, one seed, every tool and arm (four tools on A and B, three on C) | 33 | Prove each harness and tool end to end with a model: transcripts parse with no unknown items, usage is recorded, and Codex's nested calls appear. Stop on any invalid row |
| P1 baseline | R0 development: the eight ordinary tasks at ten seeds (80) and the six large-page tasks at ten seeds (60), 140 per tool per arm, 11 tool and arm pairs | 1,540 | The paired baseline on main that increments 3 to 5 are measured against |
| P2 confirmation | R1 suite 2, five seeds: 100 per tool per arm | 1,100 | Once, at the stage's close, after increments 3 to 5. Not part of the baseline request; the suite stays sealed until then |

**Expected usage, from recorded runs.** Haiku 5.5 on Claude Code: 15 to 25 seconds, 6 to 11 model requests and 55,000 to 180,000 input tokens per session (mostly cache reads), and $0.002 to $0.006 a session by Claude Code's own cost report; the worst recorded session was 40 requests and $0.07. Sonnet 5.6 sessions recorded about $0.05, ten times Haiku; Opus 5.5 and GPT-6 Luna have no recorded sessions here, and the pilot prices them before P1 starts. Sessions run one at a time per job; four tool jobs can run side by side.

| Phase | Arm A (Haiku) | Arm B (Opus) | Arm C (GPT) | Wall time, four jobs in parallel |
| --- | --- | --- | --- | --- |
| P0 | 12 sessions, under $0.10 estimated | 12 sessions, priced by the pilot | 9 sessions, priced by the pilot | Under 30 minutes |
| P1 | 560 sessions, about $1 to $4 estimated | 560 sessions | 420 sessions | About 1 hour per arm at Haiku's pace, 3 to 4 hours in all; slower models take longer |
| P2 | 400 sessions, about $2 to $3 estimated | 400 sessions | 300 sessions | About 1 hour per arm |

Dollar figures are Claude Code's estimates at list prices; on the subscription the real cost is allowance, measured as above. Each further tool adds 420 sessions to P1 and 300 to P2. The automatic stops above keep an unexpected consumption rate from running on; every job resumes from its last run.

**As run (2026-12-26, main `9ac3c8f`).** P0 (33 sessions) and P1 (1,540) completed with no invalid session and no automatic stop; the three arms ran in parallel in 2 h 43 min. Measured use: the Codex weekly window went from 4% to 6%; Claude's 7-day window reset during the run and then rose from 0% to 1% (five-hour window 0% to 7%) over 443 sessions. Claude Code's list-price estimates were $1.91 (Haiku) and $37.04 (Opus), not billed. Results, cross-arm tables and the method: [S13 baseline](../evidence/s13/baseline/README.md), built by `bench/lib/baseline-report.mjs`. P2 has not run.

### Known threats to validity

Replayed pages lack live timing, personalization and bot defenses. Self-hosted replicas are older application versions. A sealed suite written for one pass can share blind spots with it. Three arms are a sample, not the population. State each beside the result.

## S13b experiments

**Approved for planning in [D18](decisions/D18-page-interface.md) on 2026-12-27. E1 is done, and E2's pages are ready. Nothing else here has run, and no model run is authorized.** The stage is in the [roadmap](roadmap.md#s13b--page-interface), the build order in the [handoff](s13b.md). E numbers come from the [architecture review](s13-architecture-review.md#7-experiments). Where the two differ, this page applies.

| | Question | Model | Who runs it | State |
| --- | --- | --- | --- | --- |
| E1 | Did needed text fail to reach the agent in the sealed run? | No new session | Independent evaluator only | **Done 2027-01-01. P1 rejected:** 7% to 10% of struggling sessions |
| E2 | Is the page view complete and affordable? | No | Implementer, on independently written pages | Approved. [Pages ready](../evidence/e2/README.md), not run |
| E3 | Does showing the page, then the change, help? | Yes | Implementer | Needs authorization after E2 |
| E4 | Does a simpler tool surface help beyond that? | Yes | Implementer | Needs authorization after E3 |
| E5 | Is short wording as safe? | No | Implementer, scripted cases | Part of building surface B |
| E6 | Can a read-only page query be made safe? | No | A written study | Study only. No code in Schlub |
| E7 | Does it hold on unseen tasks? | Yes | Independent evaluator | Needs authorization, a new sealed suite and a passed preflight |

### Who does what

One agent never holds two of the first four roles for the same evidence.

| Role | May see | Must not see |
| --- | --- | --- |
| Implementer | Code, development tasks, the open half of the E2 pages, all aggregates | The unseen half of E2 until the build is frozen, unseen tasks before their run, anything sealed |
| Page and task author | A neutral brief: what kinds of pages, the file format, the rules for ground truth | Schlub's source, the review, its probe pages, this section's hypotheses |
| Checker of the E2 pages | The brief, its own task, the whole set | The same as the author, and any tool's answers |
| Evaluator | Sealed suites, transcripts, the frozen build | – |
| Reviewer of the plan | What the implementer sees | The same as the implementer |
| Maintainer | Everything they choose | – |

The brief is published with the evidence, so anyone can check that it does not lead the author. Record each author's model or name and what they were given.

### E1 · Did the text reach the agent?

**Done on 2027-01-01 by the independent evaluator ([record](https://github.com/Cheeks2184/Schlub/blob/30cfd9b798200fe1ed5c16e9ab382b2e8549d3c5/evidence/s13b/e1/README.md), on its own branch, not merged yet).** It used the consumed suite 2 and added no session. Approved on 2026-12-28, with the same totals for sessions that did not struggle.

**The method, as fixed before the count.** The record lists its departures, before and after:

1. **The list first.** For each task, the facts and results a correct session needs, from the suite's own pages, by someone who has read no transcript. Hashed before counting.
2. **The count,** per model and Schlub build. *Struggling sessions* failed, stopped at a limit, or had a recovery loop (two or more tool errors in a row). Of those, *uninformed sessions* had a listed fact or result on an open page that no Schlub answer gave before the failure or the first loop.
3. **Text match, then two readers** who do not see each other's answers. Neither is an implementer or the reviewer.
4. **Totals only.** No task, page or wording is named.

**The rule, published before the count:** at least 50%: hidden text is a main cause (P1 supported). Below 25%: it is not, and the order of S13b is reconsidered. Between: a contributor.

**The result: P1 is rejected.**

| | Evaluator | Second reader |
| --- | --- | --- |
| Uninformed, of 166 struggling sessions | 16 (10%) | 12 (7%) |
| Uninformed, of 434 other sessions (estimate) | 9% | 4% |

- **The review's leading explanation is not supported for that run.** Text missing from Schlub's answers was rare among struggling sessions, and about as common among the others.
- **In 106 of the 166, nothing needed had been on the screen yet.** Of 113 loops, 68 began at the second or third call. E1 cannot say why.
- **Limits.** The uninformed sessions come from five tasks (95% interval 2% to 26%, or 1% to 20%). Counting text in closed parts of a page would give 27% or 24%. Where something needed was on the page, 27% or 20% were uninformed, a split made after the count. Luna's figures are lower bounds, because its transcripts do not hold what its code printed to the model. Luna has 80 of the 166 struggling sessions. Haiku and Opus alone give 8% and 7%.
- **Association, not cause.** Nobody assigned sessions to see or miss text. The low share does not show that a complete page would not help, just as a high one would not have shown that it would. E3 tests that.

What follows for the order is the [maintainer's decision](decisions/D18-page-interface.md#after-e1).

### E2 · Is the page complete and affordable?

- **Pages.** 44, written by an independent author from a neutral brief that names kinds of pages, origins and sizes, and no markup. At least 16 respond to an action. An earlier version of this plan listed particular patterns to include. That list is withdrawn, because it pointed at faults already known. What the author thinks typical decides.
- **Two halves.** Split by a fixed rule. The implementer sees one. The other is encrypted, its key kept by the maintainer, and opens after the freeze.
- **Ground truth.** The author lists each page's facts, operable items and results. A second independent agent, the checker, records the visible text and operable items without seeing any tool. They settle differences before any tool runs. Link addresses are scored apart from text, against what the [output policy](security.md) allows: Schlub shows that a query exists and withholds its content.
- **Brief, custody, scoring rules and the open half** are in [`evidence/e2/`](../evidence/e2/README.md). The set is complete. No tool has seen it.
- **Tools.** The frozen build, main, Playwright MCP and Chrome DevTools MCP, at pinned versions with recommended defaults.
- **Measures.** Share of visible text and of operable elements with a handle, per page, over the first answer and over all parts together. Every cut and whether it was stated. Results shown after an action. Bytes, time and memory.

| Accept | Reject |
| --- | --- |
| Over all parts: at least 98% of visible text and 95% of operable elements with a handle, as the median, and no page below 90% without a recorded cause | Median size above 1.5 times Playwright MCP's snapshot |
| Every cut stated, on every page | Any silent cut that cannot be fixed |
| Median size of a full read no larger than Playwright MCP's snapshot | Median coverage below 90% of text or 80% of operable elements |
| At least 90% of results shown by the action's answer or the next recommended read, [issued 2.5 seconds after the input](../evidence/e2/README.md#running-it) | |

Between the two: revise once on the open half, freeze again and measure on newly written pages. If that is not an accept either, stop there. The maintainer decides with both results in hand.

### Tasks for E3 and E4

**Commissioning is deferred** until each stage approaches, as is sealed suite 3 for E7 (2026-12-28). Independent authorship stays required for all three. Their briefs will name no markup patterns, as with E2.

- **Independently written, 40 for each experiment,** under the [suite contract](../bench/README.md#held-out-suite-contract), with their own fixture and passed through the [preflight](../bench/README.md#grading-preflight).
- **The author or the evaluator runs the preflight and the visibility check** on both sets, because their output holds task content. The implementer gets `preflight.json` and the number of misses, nothing else, until the run is over.
- **Pages as the web writes them,** in the author's own judgement. No convention that matches a list of roles in Schlub's code. Whether a set can show a difference is measured by its pilot, not asked of the author.
- **E3's set is for development afterwards. E4's is unseen** until its run, then moves to development. The implementer may start that run and may not open the tasks first. Neither is sealed, and neither supports a public claim.
- **E3's set must be able to show a difference.** Pilot main and both rivals once per task on Haiku. If main's calls per success are within 10% of the better rival's, there is nothing for the page view to win. Replace the whole set, never single tasks.
- **E4's set** is piloted with the control and the better rival. If the control has almost no refused or malformed calls there, the set cannot show what simpler calls are worth, and the same rule applies.
- **Each pilot also gives the spread.** Check the planned size against it before asking for the full run.

### E3 · Does showing the page help?

| Item | Plan |
| --- | --- |
| Arms | A0 main with S13b switches off. A1 adds the page view. A2 adds changes after actions. Playwright MCP and Chrome DevTools MCP as matched rivals |
| Models | Haiku 5.5 and GPT-6 Luna, three seeds. Opus 5.5, one seed, to catch harm |
| Sessions | 40 × 3 × 5 arms × 2 models = 1,200, plus 40 × 5 = 200 on Opus. 1,400 in all, after a pilot of 40 × 3 tools = 120 |
| First measure | [Calls per success](#the-first-measure) |
| Also | Tokens per success. Correct reports. Needed facts and results never shown before the session ended. Recovery loops, split into refused calls, targets not found and unmet expectations. The page view can change the last two and hardly the first, which is E4's subject |

### E4 · Does a simpler surface help beyond that?

| Item | Plan |
| --- | --- |
| Arms | The control: the accepted E3 arm. Surface B. The better rival on each model in E3 |
| Models and seeds | As E3 |
| Sessions | 40 × 3 × 3 arms × 2 models = 720, plus 40 × 3 = 120 on Opus. 840 in all, after a pilot of 40 × 2 tools = 80 |
| First measure | [Calls per success](#the-first-measure) |
| Also | Tokens per success. Refused and malformed calls per session. Correct reports. Every repeated write, examined by hand |
| E1 reported below 25% | The maintainer may run E4 before E3. A1 as built is then the control, and A0 and both rivals run too, so that A is still tested: five arms, 1,400 sessions and a pilot of 160 with A0, A1 and both rivals. Both lists of [bench work](s13b.md#5--bench-support) come first |

### The first measure

**Browser calls per success:** every call to the browser tool under test, in every session, failed sessions included, divided by successes. Shell calls, searches and file changes are left out and reported beside it. Today's count on Codex includes them. It is the one measure of effort that both harnesses can report. Codex gives no count of model requests, so requests per success exist only on the Claude models.

- Work out the relative change for each model on its own. The combined figure is the plain average of Haiku's and Luna's, with its interval from the task-cluster bootstrap. Each draw uses the same resampled tasks for both models.
- Report requests per success beside it where they exist, and tokens per success everywhere.
- **Tokens are a guard.** Larger answers could save calls and still cost more. If tokens per success are shown to rise on either model, the outcome is "undecided" at best.
- **The guard must be measured to hold.** Codex gives no tokens for a session stopped at a limit. Leave such a pair out of both sides and show how many are missing per arm. If more than 5% of an arm's sessions on a model lack tokens, the guard does not hold.

### How E3 and E4 are decided

The difference is always the new arm minus its control, in the same run. **Read the rows in order. The first that fits is the outcome.**

| Outcome | Condition | In E3, for A1 against A0 | In E4 |
| --- | --- | --- | --- |
| **1. Harm** | Success is worse with the interval below zero on any model, or 10 points or more lower by estimate on Haiku or Luna. Or Schlub itself repeats a write or makes a false claim | Stop. Hold the [checkpoint](decisions/D18-page-interface.md#reconsideration-checkpoint) | Decline B |
| **2. Accept** | Calls per success fall, combined, with the interval excluding zero, and the token guard holds | B may be proposed | B may be frozen for E7 |
| **3. No useful effect** | The interval rules out a saving of 10% or more | Hold the checkpoint. Keep A's corrections | Decline B. Removing a surface that does not help is a good result |
| **4. Undecided** | Anything else | The maintainer decides | The maintainer decides |

- **A fault in Schlub comes first.** If Schlub itself repeats a write or makes a false claim in any arm, no arm is accepted until the cause is found, fixed and the affected arms are rerun together. A2 holds A1's code, so a clean A2 does not clear A1.
- **Undecided** allows one extension with newly written tasks, if its size and analysis are fixed first. No default changes.
- **A2** never triggers the checkpoint. If A1 is accepted, A2 is judged against A1: accepted, it becomes the E3 arm that goes on, otherwise it is dropped. If A1 is not accepted, A2 is judged against A0, and if that is an accept, A2 goes on and the checkpoint is not held.
- **In an early E4,** B must also show no harm against A0, by the same first row. Beating a harmful A1 is not enough.
- **If B is declined,** A goes on alone only if E3 accepted it, or the matched arms of an early E4 show the same against A0.
- **A default** needs more than this: calls per success better on at least two model arms, each read alone with its interval excluding zero, and success, calls and tokens not shown to be worse on the third.
- **No rule here rests on an estimate alone, except the 10-point alarm.** Two equally good builds differ in the wrong direction about half the time.

### E5 · Is short wording safe?

Without a model. The review proposed a second set of model sessions with long wording. Repeated writes are too rare for that to show anything: none in 100 sessions on Haiku or Opus, one on Luna. Script every way a delivery can be uncertain (lost reply, deadline after input, cancelled call, crashed page, closed tab) and every way it is certain. Require exactly one clear caution in each uncertain case, none in the others, and the same ledger as through the typed contract.

### E6 · A read-only page query, on paper

The review ran 22 cases against Chrome's own check for side effects, all as hoped. That is not a security argument. The study answers, in one document for the public-web reviewer:

- what the browser's check covers, and what its authors promise about it;
- how a query could still read what Schlub withholds (protected fields, hidden text, cookies, frames) and how that would be enforced;
- limits on time, memory and output, and what happens at each;
- how it behaves in authenticated and public sessions; and
- whether extending `extract` serves the same tasks with less risk.

It ends in "do not build", "extend `extract`" or "propose an experiment", for a separate decision.

### E7 · Does it hold on unseen tasks?

- **Suite 3** is new, sealed and written by an independent author. It passes the contract and the preflight. It runs once.
- **Arms.** The frozen candidate, the pre-S13b build, Playwright MCP, Chrome DevTools MCP, and agent-browser on Claude Code. All three models.
- **Size and margin are set before sealing,** from the spread seen in E3 and E4. S13's −2 points on 20 tasks was close to unpassable: a tool exactly as good as its rival would have met it in roughly 6% to 13% of runs ([estimate](../evidence/architecture-review/power.md)). The planning figures are **−5 points, 60 tasks and three seeds**: 2,520 sessions. At equal strength that shows the margin in about 35% to 79% of runs, depending on how much tasks favor one tool. If the pilot spread puts the chance below 80%, add tasks, or record beforehand how likely an inconclusive success line is. Inconclusive is not a pass.
- **Reported in four words.** *Better:* the interval is above zero. *Worse:* below zero. *Comparable:* the lower bound is above the margin. *Inconclusive:* anything else. More than one can apply, and the interval is always shown.
- S13's gate and its result are not reinterpreted. S12's replacement criterion keeps −2 points until the maintainer decides otherwise.

### Measures that change

From S13b on. Published S13 figures stay as they are.

| Measure | Change | Needs work in `bench/` |
| --- | --- | --- |
| Browser calls per success | The [first measure](#the-first-measure): calls to the tool under test only, as a relative change per model and averaged, with the token guard | Yes, before E3 |
| Page script | Counted on its own as "used page script" and reported neutrally. No longer part of the workaround rate, since it is a normal feature of the rivals | Yes, before E3 |
| Tokens of a session stopped at a limit | Summed from each request's own report where the harness gives one. Still a lower bound on Codex. S13 could not measure tokens per success on Haiku without this | Yes, before E3 |
| Visibility | Share of needed facts and results that some answer showed the agent before it needed them, per tool | Yes, before E3 |
| Refused and malformed calls, recovery loops | Per session, by kind of error | Yes, before E3 |
| Correct reports | Shown next to success in every table, and split by read-only and write tasks | Check the existing report |
| Resources | Browser and controller memory, CPU and answer time per arm in every model run | Already recorded |

The harness cannot run the planned arms yet either. The [handoff](s13b.md#5--bench-support) lists that work. All bench changes need their own assignment, tests and a new preflight, since they touch reporting code.

### Rules for every model-driven run

- A published run plan first: arms, tasks, seeds, sessions, limits, expected use and the chance of detecting the effect sought.
- Matched rivals in the same randomized block. The present [isolation, consumption limits and login-file checks](#harnesses-as-run) apply.
- The analysis is fixed before the run: first measures, pooling, intervals by task cluster, exclusions. Anything else is labelled exploratory.
- Results are published as they fall, with every arm. A development result is never presented as confirmation.
- Results decide defaults by the rule [above](#how-e3-and-e4-are-decided).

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

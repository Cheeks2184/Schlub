# Comparison with the closest existing tools (S2 to S13)

This is the S2 inventory the [research page](research.md) asks for, followed by the [S3 task benchmarks](#s3-task-benchmarks) and the [model-driven results since S4a](#model-driven-results-since-s4a), per successful outcome first. It states only what was measured or read from pinned upstream releases on 2026-12-22. The inventory measures discovery cost. S3 measures tasks under the [benchmark protocol](benchmarks.md) with the deviations below. Treat each row as true for the named version only. Later model-driven runs are in [D12](decisions/D12-whole-task-comparison.md) and the [pre-S6 evidence](../evidence/pre-s6/README.md); a capability survey of the wider field is in the [competitive analysis](competitive-analysis.md).

## Tool-list cost

A host that includes every tool definition on every turn incurs repeated context cost. Deferred loading, filtering and caching vary across hosts. Each server was started over stdio with the options shown, sent `initialize` (2025-06-18), `notifications/initialized` and `tools/list`, and stopped. No tool was called and no browser started. Bytes are the compact JSON of the `tools` array; tokens are estimated at four bytes each. Three runs per configuration returned identical lists.

| Server | Options | Tools | Bytes | ≈ Tokens | Largest tools (bytes) | Median time to tool list |
| --- | --- | ---: | ---: | ---: | --- | ---: |
| Schlub 0.2.0 at S13 start (`941eb71`, 2026-12-25) | `mcp --allow-origin …` | 12 | 14,914 | 3,728 | act 3,459 · extract 2,233 · observe 1,844 | 2 ms |
| Schlub 0.2.0 at S13 start, with a file grant | the same plus `--upload NAME=PATH` | 13 | 16,319 | 4,080 | (adds `schlub_file`) | — |
| Schlub 0.2.0 at S2 (historical) | `mcp --allow-origin …` | 8 | 8,714 | 2,178 | act 2,385 · wait 1,392 · batch 1,027 | 2 ms |
| @playwright/mcp 0.0.88 | default | 25 | 21,857 | 5,464 | take_screenshot 1,981 · find 1,345 · evaluate 1,254 | 184 ms |
| @playwright/mcp 0.0.88 | `--caps=vision,pdf,devtools,config,network,storage,testing` | 72 | 48,807 | 12,202 | route 2,209 · take_screenshot 1,981 · video_show_actions 1,682 | 184 ms |
| chrome-devtools-mcp 1.17.0 | `--no-usage-statistics --no-performance-crux` | 38 | 38,292 | 9,573 | emulate 2,482 · set_logpoints 2,196 · get_css_styles 2,169 | 134 ms |
| chrome-devtools-mcp 1.17.0 | the same plus `--slim` | 3 | 1,201 | 300 | screenshot 459 · evaluate 397 · navigate 341 | 128 ms |

The S13-start rows were measured on 2026-12-25 with the same script, on the same pinned competitor versions, which returned the same bytes as at S2. The with-files row came from a `tools/list` on a server holding one upload grant. Both match the figures the 16 KiB ceiling test in `src/adapter/mcp.rs` serializes from the same `tools()` list the server sends. At S2, Schlub's list was about 40% of Playwright MCP's default and 23% of chrome-devtools-mcp's default. At S13 start it is 68% and 39%. chrome-devtools-mcp's `--slim` mode is far smaller, at the price of three generic tools (screenshot, script evaluation, navigation) with no observation contract or effect reporting. The startup gap is mostly Node start-up against a native binary; it is paid once per session.

Caveats: experimental tool groups that are off by default, and tools a page registers at run time, were not counted. No real tokenizer was used. Summary data: [`evidence/s2/comparison/tool-list-cost.json`](../evidence/s2/comparison/tool-list-cost.json). Reproduce with [`scripts/measure-tool-cost.py`](../scripts/measure-tool-cost.py); its header gives the setup.

## Task wall time

The S1 timing compares the same fixture task, the same Chrome 159 and host, 30 runs each.

| | Schlub | Playwright reference (library) |
| --- | --- | --- |
| Wall time p50 / p95 | 841 / 904 ms | 1,343 / 1,441 ms |
| Controller memory | 1.6 MiB | 82 MiB |
| Peak tree memory | 409 MiB | 417 MiB |

The reference is a script driving the Playwright library, not Playwright MCP, so it excludes model turns and MCP overhead ([S1 evidence](../evidence/s1/README.md)). Browser memory dominates both; the browser is the same.

## Defaults and boundaries

Read from each project's source and documentation at the pinned version (agent-browser at tag v0.45.1, browser-use at tag 1.0.12, the two npm packages as installed). These are static readings of code paths. Sandbox fallbacks and background fetches were not observed at run time. "Default" means what happens with no options.

| | Schlub 0.2.0 | @playwright/mcp 0.0.88 | chrome-devtools-mcp 1.17.0 | agent-browser 0.45.1 | browser-use 1.0.12 |
| --- | --- | --- | --- | --- | --- |
| License | MIT | Apache-2.0 | BSD-3-Clause | Apache-2.0 | MIT |
| Language, runtime | Rust, one native binary | TypeScript, Node ≥ 20 | TypeScript, Node ≥ 20.19 | Rust binary (npm launcher available) | Python ≥ 3.11 |
| Interfaces | CLI, JSON-RPC stdio, MCP, Rust | MCP, Node API; separate CLI project | MCP, `chrome-devtools` CLI | CLI with a daemon per session, stdio MCP, chat, dashboard | Python library and agent, CLI, one-tool MCP server, hosted API |
| Default browser | Installed Chrome or Chromium, by explicit choice or fixed order, checked against a manifest | Installed Google Chrome; `--browser` selects Playwright-managed Chromium, Firefox or WebKit | Installed Chrome (stable channel) | Chrome for Testing; Firefox, Lightpanda and attaching to a running browser are options | A Browser Use Cloud browser (needs an account key); local Chrome, Chromium or Edge on request |
| Default profile | Fresh, deleted after every session | Persistent, under `~/.cache/ms-playwright-mcp`; `--isolated` for in-memory | Persistent, under `~/.cache/chrome-devtools-mcp`; `--isolated` available | Fresh temporary profile; named and encrypted saved profiles on request | Fresh temporary profile (local); persistent profiles on request |
| Browser sandbox | Always on; a browser that cannot start it is refused | On for installed Chrome; off with `--browser chromium` on Linux; `--no-sandbox` switch | On; can be disabled through a pass-through browser argument or environment variable | On for ordinary users; turned off automatically as root, in containers or when `CI` is set | Turned off automatically as root or in containers; after a sandbox start failure it relaunches without one, with a warning |
| Network scope | Exact grants at browser interception, with an independent network boundary in the gate | All origins; `--allowed-origins` and `--blocked-origins`, documented as not a security boundary | All origins; URL allow and block patterns | All origins; `--allowed-domains` | All origins; allowed and prohibited domain lists, IP blocking |
| Network use by default, beyond the pages | None | None found | Usage statistics, CrUX field-data lookups and an npm update check, each with an opt-out | Chrome release-feed version check, with an opt-out | Cloud browser and hosted model, anonymous telemetry and a PyPI update check, each with an opt-out |
| Script evaluation | None | `browser_evaluate`, `browser_run_code_unsafe` | `evaluate_script` | `eval` | The agent runs Python over the raw protocol |
| Effect reporting | `none`, `dispatched`, `verified`, `partial` or `unknown` on every result; uncertain writes never repeated | Text and a page snapshot | Text | Per-command JSON (for example `clicked`, `dispatched`) | Agent history and per-action results |
| Request-ID replay | Yes, within one persistent client lifetime | No | No | No | No |

## Where the others are ahead

Schlub S2 is deliberately narrow, and the other tools cover far more today:

- **Coverage.** Between them they handle frames, tabs and popups, file upload and download, dialogs, screenshots, PDFs, network inspection and performance tracing. S2 reached the top document with click, fill, wait and two views. S3 expanded input and observation. Frames, transfers and visual evidence remain planned.
- **Engines.** Playwright drives Chromium, Firefox and WebKit, and agent-browser offers Firefox and Lightpanda. Schlub is Chromium only by design ([decisions D5, D13](decisions.md)).
- **Persistence and logins.** Playwright MCP and chrome-devtools-mcp keep a profile by default, and agent-browser and browser-use can keep one on request. Schlub keeps state only within a disposable session. Cross-launch profile reuse is deferred.
- **Platforms and deployment.** All four are built for more than one operating system, and agent-browser and browser-use can use hosted browsers. Schlub is tested on one Linux host.
- **Maturity.** Each has a public release history. Schlub has no release.

## What this means for D12

The measurable advantages at S2 are a smaller fixed per-turn cost than the default tool sets of the two MCP baselines, and a native start-up. The design differences are stricter defaults:

- a fresh profile on every session;
- a sandbox that is never dropped (the Rust and Python tools turn it off automatically in containers, as root or in CI);
- origin checks at browser interception, subject to the [network boundary](security.md#policy-enforcement);
- no script evaluation;
- no network use beyond the pages themselves.

The contract adds honest effect states and replay protection. None of this yet shows better task success. See the S3 results below for the narrower comparison. The question stays open under [D12](decisions.md).

## S3 task benchmarks

S3 added the eight-task benchmark the S2 inventory lacked ([harness](../bench/README.md), [protocol](benchmarks.md)). Every run is graded from the fixture's server-side ledger, never from a tool's own success flag. All three tools used the same packaged Chrome 159 with its sandbox on.

**Completed: controller layer at `032b8d2`** ([summary](../evidence/s3/bench/controller/032b8d2/summary.md)). Fixed scripts, 8 tasks × 5 seeds per tool, plus 2 diagnostic tasks. No model.

| Tool | Pass | Mean calls | Mean response bytes | Wall p50 / p95 (ms) | Mean CPU (ms) | Mean peak (MiB) | Fixed context |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Schlub 0.2.0 | 40/40 | 2.9 | 1,717 | 661 / 1,418 | 710 | 193 | tools/list 14,776 B + instructions 481 B |
| @playwright/mcp 0.0.88 | 40/40 | 3.7 | 3,662 | 1,537 / 2,063 | 1,005 | 246 | tools/list 21,867 B |
| agent-browser 0.45.1 | 40/40 | 4.0 | 2,221 | 703 / 855 | 1,110 | 246 | core skill 20,439 B |

All 30 diagnostic runs passed too. Unfavorable to Schlub: agent-browser returned fewer response bytes on 5 of the 8 tasks (its terse CLI output) and has the lower wall p95; Playwright's form fill took one call fewer on T3. The scripts are hand-written, so these numbers measure a competent script's cost, not planning ([asymmetries](../bench/README.md#known-asymmetries)).

**Partial: model-driven pilot at `032b8d2`** ([summary](../evidence/s3/bench/agent/032b8d2/summary.md)). 35 of 72 runs (T1–T4 only) with Claude Haiku 5.5 choosing its own calls. Schlub passed 8/11, Playwright MCP 11/12 and agent-browser 12/12, with no false success from any tool. Schlub failed all three T1 runs: its semantic view did not show the scroll container holding the list, so the model concluded the row did not exist. It also needed 9.7 model requests on T3 against Playwright's 3.7. Subsequent fixes addressed these cases (scroll containers and panel search, field values in `textEquals`, message text; see [S3 evidence](../evidence/s3/README.md#benchmarks)). The pilot was stopped there. T3 recovery remained costly in the merged build below.

## Merged-build follow-up

**Official S3 baseline.** PR #6 preserved the [script results](../evidence/s3/bench/controller/a151d8b/summary.md), [agent results](../evidence/s3/bench/agent/a151d8b/summary.md), [attempts](../evidence/s3/bench/agent/a151d8b/runs.jsonl) and [analysis](../evidence/s3/bench/analysis-a151d8b.md) for `a151d8b`, before D14. Both manifests identify the same Schlub binary. The agent manifest flags only untracked controller results. Keep the earlier partial pilot separate.

Scripted controller costs across the eight tasks, excluding warm-ups and diagnostics.

| Tool | Pass | Mean calls | Mean response bytes | Wall p50 / p95 (ms) | Mean CPU (ms) | Mean peak (MiB) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Schlub | 40/40 | 2.9 | 1,713 | 674 / 1,236 | 730 | 193.5 |
| Playwright MCP | 40/40 | 3.7 | 3,662 | 1,558 / 2,086 | 1,019 | 245.2 |
| agent-browser | 40/40 | 4.0 | 2,221 | 729 / 884 | 1,152 | 246.4 |

The 72-run Claude Haiku 5.5 pilot counted failed attempts in cost per success.

| Tool | Pass | Requests per success | Input tokens per success | Wall p50 (s) | Passed but reported failed | Runs with a repeated write |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Schlub | 21/24 | 7.76 | 77,296 | 17.0 | 7 | 2 |
| Playwright MCP | 20/24 | 5.90 | 62,018 | 8.6 | 2 | 1 |
| agent-browser | 18/24 | 10.61 | 129,085 | 10.9 | 1 | 6 |

Schlub's fixed scripts used fewer calls and response bytes on average. Agent-browser had lower tail latency. Playwright MCP used fewer model requests and input tokens per success than Schlub in this pilot. All three had zero reported false successes, yet all three had duplicate writes in some failed agent trials. One model and host, eight tasks, three agent seeds each, different launch arguments and a shell with skill text versus MCP prevent broad conclusions. Inputs include cache reads. These figures do not establish superiority or meet the powered efficiency criterion.

- **T6, seeds 1 and 2.** Two cancellations of order 2 in each Schlub ledger. The final reports describe clicking twice. The [SPA fixture](../fixture/src/s3.rs) records the click without updating the visible page. The [script](../bench/controller/drivers/schlub.mjs) sends one click and the [grader](../bench/tasks.mjs) checks the ledger. The model cannot see that ledger. A correct dispatch can be unconfirmed to the caller. These rows alone cannot establish who retried.
- **T3, seed 1.** No save. The final report describes repeated attempts to confirm the phone field, which reformats input. Compare value evidence and safe normalization against another model turn. Never equate a formatting difference with successful validation.

Only Schlub completed all six T1 and T8 trials. Preserve panel discovery and nested scrolling. T3 took 11 model requests per run versus Playwright’s 3.7. Two T4 attempts wasted ten seconds each on closed options. Runs without a verification timeout had a 6.9 s median, a selected subset rather than a measured fix.

The [transcript analysis](../evidence/s3/bench/analysis-a151d8b.md) attributes the repeated T6 cancels to new model clicks. It reports **19 expectation timeouts across 10 Schlub runs, costing 190 seconds**. Seven of 21 successful runs were reported as failures. In all three T8 runs, preparatory scrolling alone satisfied `changedSince`. The server recorded the writes, yet Schlub’s verification evidence was invalid. Graded task success, caller confidence and valid action verification are separate measurements. These diagnoses come from the published analysis. Private transcripts were not re-reviewed here. The later foreground focus change is outside this baseline.

Keep the original tasks unchanged. Add separately scored variants for visible delayed confirmation, silent success, no effect and formatted input. Grade server effect and honest caller report separately. A safe stop can prevent a duplicate without completing the task. The [D14 measurements](../evidence/s3/focus/README.md) isolate attach cost. They do not update these agent results. Follow the [S4a handoff](s4a.md). D12 remains open.

## S4a scripted control and candidate

S4a added a matched post-focus control at `bae7415` (the merged build with D14) and ran the same scripted matrix on the S4a code ([evidence](../evidence/s4a/README.md#scripted-benchmarks)). Scripts only; the model-driven rerun is prepared but not authorized.

| Schlub build | Pass | Mean calls | Mean response bytes | Wall p50 / p95 (ms) | Mean CPU (ms) |
| --- | ---: | ---: | ---: | ---: | ---: |
| `a151d8b` official pre-focus baseline | 40/40 | 2.9 | 1,713 | 674 / 1,236 | 730 |
| `bae7415` matched post-focus control | 40/40 | 2.9 | 1,713 | 663 / 1,269 | 769 |
| S4a | 40/40 | 2.9 | 1,715 | 656 / 1,222 | 723 |

Playwright MCP and agent-browser are unchanged (40/40; 3.7 and 4.0 calls). The visible-result variants T6-, T7- and T8-visible pass 15/15 for every tool. Scripted cost was not the target: the fixed scripts already make the cheapest correct calls. S4a changes what an agent sees when something goes wrong (unmet expectations with observed values, early stops, field values, large-page refusals with parts to read), which only a model-driven run can price. Until then, no agent saving is claimed.

## Model-driven results since S4a

Claude Haiku 5.5 through Claude Code, on this project's loopback fixtures, graded by the fixture server's ledger. **Per successful outcome** is the total over every session, failed ones included, divided by the sessions that passed. It is the measure the [replacement benchmark](benchmarks.md#replacement-benchmark) leads with. Per-session means are in a separate table and never stand in for it. A row pair is **matched** only when both rows come from the same run, with the same tasks, seeds, prompts and budgets.

### Per successful outcome

| Run | Tool | Matched? | Passed | Requests per success | Input tokens per success | Wall per success | Repeated writes |
| --- | --- | --- | ---: | ---: | ---: | ---: | ---: |
| S4b `0ef8047`, headline T1–T8, 3 seeds ([D12](decisions/D12-whole-task-comparison.md)) | Schlub | Matched within the run | 24/24 | 5.42 | 53,168 | p50 8.6 s | 0 |
| | Playwright MCP 0.0.88 | Matched within the run | 21/24 | 5.76 | 60,159 | — | — |
| | agent-browser 0.45.1 | Matched within the run | 19/24 | 10.16 | 120,973 | — | — |
| Pre-S6 run 5, headline, 5 seeds ([evidence](../evidence/pre-s6/README.md)) | Schlub main `ddb3013` | Matched with the next row only | 40/40 | 5.33 | 52,346 | 14.2 s | 0 |
| | Schlub with the pre-S6 changes | Matched with the row above only | 40/40 | 5.78 | 56,685 | 17.2 s | 0 |
| Pre-S6 run 1, headline | Playwright MCP 0.0.88 | **Unmatched** (different run) | 33/40 | 6.10 | 65,216 | 12.4 s | 3 |
| Pre-S6 run 5, large pages, 10 seeds | Schlub main | Matched with the next row only | 55/60 | 14.07 | 171,148 | 33.9 s | 0 |
| | Schlub with the pre-S6 changes | Matched with the row above only | 60/60 | 7.83 | 81,039 | 21.8 s | 0 |
| Pre-S6 run 1, large pages | Playwright MCP 0.0.88 | **Unmatched** (different run) | 40/60 | 11.15 | 141,947 | 32.7 s | 20 |

The S4b requests and tokens per success are from its [analysis](../evidence/s4b/bench/analysis-0ef8047.md). The pre-S6 rows are derived from the published per-session means and pass counts, as the [agent-native review](agent-native-review.md#what-the-evidence-says) did. The pre-S6 changes were tuned on these tasks and seeds.

### Per session, reported separately

| Run | Tool | Requests per session | Input tokens per session | Wall per session |
| --- | --- | ---: | ---: | ---: |
| Pre-S6 run 5, headline | Schlub main `ddb3013` | 5.33 | 52,346 | 14.2 s |
| | Schlub with the pre-S6 changes | 5.78 | 56,685 | 17.2 s |
| Pre-S6 run 1, headline (unmatched) | Playwright MCP 0.0.88 | 5.03 | 53,803 | 10.2 s |
| Pre-S6 run 5, large pages | Schlub main | 12.90 | 156,886 | 31.1 s |
| | Schlub with the pre-S6 changes | 7.83 | 81,039 | 21.8 s |
| Pre-S6 run 1, large pages (unmatched) | Playwright MCP 0.0.88 | 7.43 | 94,631 | 21.8 s |

Per session, Playwright MCP used fewer requests and less wall time than Schlub on the headline tasks. Schlub's per-success lead comes from failing less. The paired pre-S6 intervals (branch minus main) are in the [pre-S6 evidence](../evidence/pre-s6/README.md). From S13 on, `bench/compare.mjs --cross-build` reproduces them from the recorded runs.

### Held-out evaluation (now development evidence)

The usability pass ran a sealed suite of 18 tasks × 5 seeds once, on Claude Haiku 5.5, all arms in one session block ([usability](usability.md#held-out-evaluation)). Exact effects, then correct reports, out of 90 sessions: Schlub usability build 67 / 64, Schlub main 66 / 65, Playwright MCP 82 / 82, agent-browser 72 / 72. Repeated writes: 0, 0, 2 and 5. Per-task results then informed three fixes, so on 2026-12-25 the maintainer directed that this suite be treated as development evidence for every later claim ([held-out integrity](benchmarks.md#held-out-integrity)). After the fixes, Schlub scored 72 / 73 with no false verification. That figure is post-evaluation and not held-out. No claim of superiority follows from any row on this page. S13's replacement benchmark is the measure that can support one.

**S13 development results (2026-12-26).** The [baseline](../evidence/s13/baseline/README.md) and the [increments 3 to 5 comparison](../evidence/s13/increments/README.md#against-the-strongest-other-tool) measure Schlub against Playwright MCP, Chrome DevTools MCP and agent-browser. They use 14 development tasks at ten seeds, on Haiku 5.5, Opus 5.5 and GPT-6 Luna. With the recommended candidate (operator experiments, not defaults), Schlub meets the efficiency gate against the strongest other tool on Haiku (both suites) and Opus (headline). It does not meet it on Opus's large pages or on Luna. These are development suites, so they support no claim until the sealed confirmation run. After the refinement pass, the proposed default (final matched run, `435bc0a`) meets that comparison on Haiku (both suites) and Opus (headline) again. It still does not meet it on Opus's large pages (−7.8% tokens against Playwright MCP, interval across zero) or on Luna (one false success on each suite) ([evidence](../evidence/s13/increments/README.md#final-matched-run-435bc0a)).

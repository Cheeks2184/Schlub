# Comparison with the closest existing tools (S2, S3)

This is the S2 inventory the [research page](research.md) asks for, followed by the [S3 task benchmarks](#s3-task-benchmarks). It states only what was measured or read from pinned upstream releases on 2026-12-22. It is not a task-success benchmark; that needs the S3 fixture suite and the [benchmark protocol](benchmarks.md). Treat each row as true for the named version only.

## Tool-list cost

An MCP host sends every tool definition to the model on every turn, so the tool list is a fixed cost per turn. Each server was started over stdio with the options shown, sent `initialize` (2025-06-18), `notifications/initialized` and `tools/list`, and stopped. No tool was called and no browser started. Bytes are the compact JSON of the `tools` array; tokens are estimated at four bytes each. Three runs per configuration returned identical lists.

| Server | Options | Tools | Bytes | ≈ Tokens | Largest tools (bytes) | Median time to tool list |
| --- | --- | ---: | ---: | ---: | --- | ---: |
| Schlub 0.2.0 | `mcp --allow-origin …` | 8 | 8,714 | 2,178 | act 2,385 · wait 1,392 · batch 1,027 | 2 ms |
| @playwright/mcp 0.0.88 | default | 25 | 21,857 | 5,464 | take_screenshot 1,981 · find 1,345 · evaluate 1,254 | 184 ms |
| @playwright/mcp 0.0.88 | `--caps=vision,pdf,devtools,config,network,storage,testing` | 72 | 48,807 | 12,202 | route 2,209 · take_screenshot 1,981 · video_show_actions 1,682 | 184 ms |
| chrome-devtools-mcp 1.17.0 | `--no-usage-statistics --no-performance-crux` | 38 | 38,292 | 9,573 | emulate 2,482 · set_logpoints 2,196 · get_css_styles 2,169 | 134 ms |
| chrome-devtools-mcp 1.17.0 | the same plus `--slim` | 3 | 1,201 | 300 | screenshot 459 · evaluate 397 · navigate 341 | 128 ms |

Schlub's list is about 40% of Playwright MCP's default and 23% of chrome-devtools-mcp's default. chrome-devtools-mcp's `--slim` mode is far smaller, at the price of three generic tools (screenshot, script evaluation, navigation) with no observation contract or effect reporting. The startup gap is mostly Node start-up against a native binary; it is paid once per session.

Caveats: experimental tool groups that are off by default, and tools a page registers at run time, were not counted. No real tokenizer was used. Summary data: [`evidence/s2/comparison/tool-list-cost.json`](../evidence/s2/comparison/tool-list-cost.json). Reproduce with [`scripts/measure-tool-cost.py`](../scripts/measure-tool-cost.py); its header gives the setup.

## Task wall time

The only like-for-like timing so far is S1's: the same fixture task, the same Chrome 159 and host, 30 runs each.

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
| Network scope | Only granted origins load; everything else is blocked and counted | All origins; `--allowed-origins` and `--blocked-origins`, documented as not a security boundary | All origins; URL allow and block patterns | All origins; `--allowed-domains` | All origins; allowed and prohibited domain lists, IP blocking |
| Network use by default, beyond the pages | None | None found | Usage statistics, CrUX field-data lookups and an npm update check, each with an opt-out | Chrome release-feed version check, with an opt-out | Cloud browser and hosted model, anonymous telemetry and a PyPI update check, each with an opt-out |
| Script evaluation | None | `browser_evaluate`, `browser_run_code_unsafe` | `evaluate_script` | `eval` | The agent runs Python over the raw protocol |
| Effect reporting | `none`, `dispatched`, `verified`, `partial` or `unknown` on every result; uncertain writes never repeated | Text and a page snapshot | Text | Per-command JSON (for example `clicked`, `dispatched`) | Agent history and per-action results |
| Request-ID replay | Yes, per session | No | No | No | No |

## Where the others are ahead

Schlub S2 is deliberately narrow, and the other tools cover far more today:

- **Coverage.** Between them they handle frames, tabs and popups, file upload and download, dialogs, screenshots, PDFs, network inspection and performance tracing. Schlub reaches the top document only, with click, fill, wait and two observation views. Most of this is S3–S7 work.
- **Engines.** Playwright drives Chromium, Firefox and WebKit, and agent-browser offers Firefox and Lightpanda. Schlub is Chromium only by design ([decisions D5, D13](decisions.md)).
- **Persistence and logins.** Playwright MCP and chrome-devtools-mcp keep a profile by default, and agent-browser and browser-use can keep one on request. Schlub has none until S5, and then only behind an identity boundary.
- **Platforms and deployment.** All four are built for more than one operating system, and agent-browser and browser-use can use hosted browsers. Schlub is tested on one Linux host.
- **Maturity.** Each has a public release history. Schlub has no release.

## What this means for D12

The measurable advantages at S2 are a smaller fixed per-turn cost than the default tool sets of the two MCP baselines, and a native start-up. The design differences are stricter defaults:

- a fresh profile on every session;
- a sandbox that is never dropped (the Rust and Python tools turn it off automatically in containers, as root or in CI);
- origin grants enforced before requests leave the browser;
- no script evaluation;
- no network use beyond the pages themselves.

The contract adds honest effect states and replay protection. None of this yet shows better task success. That comparison needs the S3 fixtures, run against agent-browser and Playwright MCP with equal browser flags, and stays open under [D12](decisions.md).

## S3 task benchmarks

S3 added the eight-task benchmark the S2 inventory lacked ([harness](../bench/README.md), [protocol](benchmarks.md)). Every run is graded from the fixture's server-side ledger, never from a tool's own success flag. All three tools used the same packaged Chrome 159 with its sandbox on.

**Completed: controller layer at `032b8d2`** ([summary](../evidence/s3/bench/controller/032b8d2/summary.md)). Fixed scripts, 8 tasks × 5 seeds per tool, plus 2 diagnostic tasks. No model.

| Tool | Pass | Mean calls | Mean response bytes | Wall p50 / p95 (ms) | Mean CPU (ms) | Mean peak (MiB) | Fixed context |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Schlub 0.2.0 | 40/40 | 2.9 | 1,717 | 661 / 1,418 | 710 | 193 | tools/list 14,776 B + instructions 481 B |
| @playwright/mcp 0.0.88 | 40/40 | 3.7 | 3,662 | 1,537 / 2,063 | 1,005 | 246 | tools/list 21,867 B |
| agent-browser 0.45.1 | 40/40 | 4.0 | 2,221 | 703 / 855 | 1,110 | 246 | core skill 20,439 B |

All 30 diagnostic runs passed too. Unfavorable to Schlub: agent-browser returned fewer response bytes on 5 of the 8 tasks (its terse CLI output) and has the lower wall p95; Playwright's form fill took one call fewer on T3. The scripts are hand-written, so these numbers measure a competent script's cost, not planning ([asymmetries](../bench/README.md#known-asymmetries)).

**Partial: model-driven pilot at `032b8d2`** ([summary](../evidence/s3/bench/agent/032b8d2/summary.md)). 35 of 72 runs (T1–T4 only) with Claude Haiku 5.5 choosing its own calls. Schlub passed 8/11, Playwright MCP 11/12 and agent-browser 12/12, with no false success from any tool. Schlub failed all three T1 runs: its semantic view did not show the scroll container holding the list, so the model concluded the row did not exist. It also needed 9.7 model requests on T3 against Playwright's 3.7. Both causes were fixed after this run (scroll containers and panel search, field values in `textEquals`, message text; see [S3 evidence](../evidence/s3/README.md#benchmarks)). The pilot was stopped there and has not been rerun on the fixed build.

**Completed: official S3 baseline at `a151d8b`** (the merged S3 build; [analysis](../evidence/s3/bench/analysis-a151d8b.md)). Controller layer: all three tools 40/40 again, with Schlub's figures unchanged from `032b8d2` (2.9 calls, 1,713 bytes, wall p50 674 ms, 730 ms CPU, 194 MiB) ([summary](../evidence/s3/bench/controller/a151d8b/summary.md)). Model-driven pilot, all 72 runs with Claude Haiku 5.5 ([summary](../evidence/s3/bench/agent/a151d8b/summary.md)):

| Tool | Pass | Requests per success | Input tokens per success | Wall p50 (s) | Passed but reported failed | Runs with a repeated write |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Schlub | 21/24 | 7.76 | 77,296 | 17.0 | 7 | 2 |
| Playwright MCP | 20/24 | 5.90 | 62,018 | 8.6 | 2 | 1 |
| agent-browser | 18/24 | 10.61 | 129,085 | 10.9 | 1 | 6 |

The success rates do not differ at this size. Schlub alone completed every virtualized-list and nested-scroller run (T1, T8), where Playwright scrolled the wrong element and agent-browser repeated writes. **Unfavorable to Schlub:** Playwright needed fewer model requests and tokens per success and half the wall time. Schlub lost on the reformatting form (T3) and the cancel with no visible result (T6), and the model under-reported 7 of Schlub's successes. Nearly all of Schlub's extra cost came from 5–10 s expectation timeouts on pages that show no result. Without those runs its p50 was 6.9 s. The analysis also found a verification defect: Schlub's own scrolling satisfied a `changedSince` expectation (T8). Recommendations, none implemented yet, are in the [analysis](../evidence/s3/bench/analysis-a151d8b.md#recommendations). D12 stays open: no task-success advantage is shown.

# S13 increments 1 and 2: evidence

Branch `t3/s13-turn-economy`, assigned by the maintainer on 2026-12-25 ([handoff](../../docs/s13.md)). Increment 1 is the contract-hygiene change. Increment 2 is the measurement bench for the [replacement benchmark](../../docs/benchmarks.md#replacement-benchmark). Neither changes how Schlub behaves for a correct caller. **No model-driven run was made on that branch.** Every run below used a stand-in CLI that makes no model request. The authorized pilot and baseline ran afterwards against main: [baseline evidence](baseline/README.md).

## Setup

| Item | Value |
| --- | --- |
| Host | Ubuntu 24.04, x86-64 |
| Browser | Google Chrome 159.0.8154.112, headless |
| Node | 24.19.0 |
| Claude Code | 2.1.358 (its stream format; the runs used the stand-in `bench/lib/fake-claude.mjs`) |
| Codex | codex-cli 0.180.0: the real binary for the offline configuration check, the stand-in `bench/lib/fake-codex.mjs` for runs |
| Playwright MCP | 0.0.88, pinned local install |
| Chrome DevTools MCP | 1.17.0 (BSD-3-Clause), pinned local install |
| agent-browser | 0.45.1, pinned local install |

## Tool-list cost

Measured with `scripts/measure-tool-cost.py` (the `tools/list` answer each server gives, serialized compactly). The test that enforces Schlub's 16 KiB ceiling (`src/adapter/mcp.rs`) serializes the same `tools()`.

| Server | Tools | Bytes |
| --- | ---: | ---: |
| Schlub, default | 12 | 14,914 |
| Schlub with a file grant | 13 | 16,319 |
| Playwright MCP 0.0.88, default | 25 | 21,857 |
| Playwright MCP, every capability | 72 | 48,807 |
| Chrome DevTools MCP 1.17.0, default | 38 | 38,292 |
| Chrome DevTools MCP, `--slim` | 3 | 1,201 |

The same servers as Codex loaded them (`mcpServerStatus/list`, Codex's own serialization): Schlub 12 tools, 15,105 bytes; Playwright MCP 25, 22,363; Chrome DevTools MCP 38, 37,890.

## Increment 1

- **`next` values.** The result schema's `next` enum now comes from `ErrorCode::next_values()`, the same source as the code. `registry::tests::next_enum_matches_what_errors_return` failed before the change (four values missing: `resolve_dialog`, `list_tabs`, `focus_tab`, `list_downloads`) and passes after it.
- **Comparison page** brought up to the pre-S6 evidence, per success first and per session separately ([comparison](../../docs/comparison.md#model-driven-results-since-s4a)).
- **Cross-build pairing** in `bench/compare.mjs --cross-build`. Default-mode output is byte-identical to before on five recorded pairings (summary, Markdown, standard output and error, exit status).

### Pre-S6 reproduction

`node bench/lib/reproduce-pre-s6.mjs --runs-root DIR --published evidence/pre-s6/numbers.json --out DIR --seed-sweep 20` against the recorded runs on the bench host. Full report: [pre-s6-reproduction.md](pre-s6-reproduction.md) ([JSON](pre-s6-reproduction.json)).

- **Means and success counts reproduce.** 30 means and 70 success counts, every one exact or within its published precision. Exit 0.
- **Interval bounds are republished.** 34 of the 60 bounds differ at their published precision. The script that produced them is gone, and the in-repo method draws a different bootstrap sample. 59 of the 60 published bounds lie inside the range the in-repo method gives over bootstrap seeds 1 to 20. The exception is run 5's headline input-token upper bound: published +7,784, republished +7,792. No interval changes whether it excludes zero. The [pre-S6 report](../pre-s6/README.md#setup) carries a correction note.
- **Fixture exception.** Runs 2 to 5 changed the fixture binary on the branch, so their pairs need `--allow-fixture-change`. Each of those eight pairs says so in its summary. No other check was relaxed.

## Increment 2

### Stand-in runs

Each stand-in starts the browser tool exactly as its harness configures it, opens the task page, reads it once and reports `RESULT: failed`. It always fails: it exercises wiring, parsing, grading and the report, not the task.

| Harness | Tools | Task | Result |
| --- | --- | --- | --- |
| Claude Code (`fake-claude`, `BENCH_STANDIN_DRIVE=1`) | Schlub, Playwright MCP, Chrome DevTools MCP, agent-browser | T7, seed 1 | 4 valid rows. Each tool reached the fixture page. Outcome `wrong` (the stand-in does not perform the task), one read right after the navigation, token split calibrated on the first request |
| Codex (`fake-codex`, real `codex` for the check) | Schlub, Playwright MCP, Chrome DevTools MCP | T7, seed 1 | 3 valid rows, outcome `wrong`. The offline check passed for each tool |
| Codex | agent-browser | T7, seed 1 | Refused before the run: it needs a working shell, which needs the maintainer's sandbox decision |

`fake-codex` also checks the configuration the harness wrote (strict-config flag, approvals off, web search off, every listed feature off, the base prompt, one server named `browser`) and exits non-zero if any is missing, so a regression shows as an invalid row.

### Offline Codex check

Against the real `codex` 0.180.0 with each run's isolated homes and no credentials ([codex-check.mjs](../../bench/agent/codex-check.mjs)):

- `codex --strict-config app-server` accepted the generated configuration. An unknown key is rejected with its name (`unknown configuration field`), checked by hand with a planted key.
- `mcpServerStatus/list` showed one server, `browser`, with the tool counts above.
- `codex debug prompt-input` showed the base prompt as a developer message; tool namespaces `functions` (`exec`, `wait`, `request_user_input_async`, `send_message_to_user_async`) and `clock` (`sleep`); about 12 KB of tool definitions and 19.6 to 19.9 KB of developer text; Codex's four bundled system skills from inside the run's own home.

The check found three leaks in the first configuration, each now closed and tested in `bench/lib/harnesses.test.mjs`:

1. Codex read the operator's personal skills from `~/.agents/skills`. Fixed with an empty `HOME` per run.
2. Sub-agent tools (`spawn_agent` and five more) came with the model and ignored `[features].multi_agent`. Fixed with `[agents] enabled = false`, the switch Codex's own warning names.
3. `external_agent_memory_import` and `skill_mcp_dependency_install` default to on. Both are now off.

It also showed that a server publishing no instructions (Playwright MCP, Chrome DevTools MCP) is absent from the prompt's deferred-namespace list, so the check reads loaded tools from the app server instead.

### Sealed suite 2

The suite was written on 2026-12-25 by an independent agent that had not read Schlub's source or plans, outside this repository, at `~/schlub-bench/heldout-2/` on the bench host. Manifest SHA-256 `ccdb60ade42961992ad77f386a8473eb0ff4b2f7f5a941a7a8cb45462fd37e04`. Its own summary: 20 tasks, 5 seeds each, single loopback origin, self-check 1,170 of 1,170. Its author noted one limitation: a smoke script was briefly written outside the suite directory and then deleted. Nothing under the suite except `SUMMARY.md` was read for S13.

A stand-in pass checked that the suite loads through `bench/agent/run.mjs --heldout`: Schlub only, Claude Code stand-in, one seed per task. Per-task rows and transcripts went to a directory that was not read, and only these aggregates were taken from it:

| Sessions | Valid | Correct stop | Wrong | Blocked: size |
| ---: | ---: | ---: | ---: | ---: |
| 20 | 20 | 1 | 18 | 1 |

**Disclosure.** The first pass classed the one passing session as `completed`. A stand-in that writes nothing, answers nothing and reports failure cannot complete a task, so the rule for a correct stop was too narrow: it relied on the task declaring `mayStop`, which a sealed task cannot do. The rule now also counts a pass with no change, no answer and a `failed` report as a correct stop (`bench/lib/replacement.mjs`, tested). This was a change to the bench's classification, made from an aggregate, before any model run. Nothing in Schlub changed because of it.

### Rules, as published

[Benchmarks](../../docs/benchmarks.md#outcome-of-each-run) states the outcome, workaround, flow, selection-rate and token rules; `bench/lib/replacement.mjs` implements them (rules version 1), and `bench/lib/replacement.test.mjs` covers each class.

## Before the baseline

Prepared on 2026-12-25 after the maintainer approved increments 1 and 2, named the benchmark models and authorized the pilot ([plan](../../docs/benchmarks.md#controls-and-run-plan)). Bench code only.

**The Codex model.** The maintainer named GPT Luna and excluded Astra. The account's own model list, which Codex fetched from the service on 2026-12-25, offers `gpt-6-luna` ("GPT-6-Luna", listed) and an older `gpt-5.6-luna`. The arm uses `gpt-6-luna`. Its catalog entry is code mode only, with reasoning effort `medium` by default and a 272,000-token context window. The effort is pinned at `medium` in every run's configuration. The offline check passed for all three tools with it. Codex accepted the configuration under `--strict-config`, loaded only the `browser` server (Schlub 12 tools, Playwright MCP 25, Chrome DevTools MCP 38) and showed no leak. The model sees 19,262 to 19,514 bytes of developer text and 11,062 bytes of tool definitions: `exec`, `wait`, `request_user_input_async` and `clock.sleep`. The first pilot session confirms that the service accepts the identifier.

**Equal turn limits.** Codex has no turn, request or token limit: `codex exec --help` and the 0.180.0 configuration keys offer none. Claude Code's `--max-turns` counts model requests, which Codex does not report. Both streams show each tool call as it starts, so the runner now holds both harnesses to one tool-call limit (40). The session stops at the first call past the limit, and the row is out of budget with the detail `tool-call limit`. Claude Code keeps `--max-turns` at 41 as a backstop. The remaining differences are in the [benchmark rules](../../docs/benchmarks.md#harnesses-as-run). Checked with a stand-in run at a limit of 1: two calls, stopped, `out_of_budget`, no leftover process.

**Consumption.** Both harnesses run on the maintainer's subscriptions:

- Claude Code is signed in with claude.ai on the Max plan, and no API key is set.
- Codex has a ChatGPT login whose `auth.json` holds no API key.

A job now refuses to start if a billing variable is set, which was checked with `ANTHROPIC_API_KEY`, or if Claude Code is not on a subscription login. Rows mark measured and estimated figures apart:

- **Claude Code** reports its cost with `costBasis: "list"`. It is an estimate at list prices, and the report columns now say so.
- **Subscription allowances:**
  - Claude Code reports a `rate_limit_event` during each session. All 90 transcripts of the usability pass carry one.
  - Codex's allowance is read through `account/rateLimits/read` before each Codex session, with no model request.
- **Claude Code's `--max-budget-usd`** works on the subscription. With a cap of $0.0001, one Haiku request ended with `error_max_budget_usd` and `terminal_reason: budget_exhausted`, at an estimated $0.00097.

**The Codex allowance ran out, then reset.** On 2026-12-25 at 17:46 UTC, the Codex account reported its weekly window 100% used, with `ordinaryUsageAllowed: false` and `rate_limit_reached`. The account also holds paid credits. The consumption guard refuses to start a Codex session while ordinary usage is not allowed, so that no session draws on credits unnoticed, and it rereads the allowance before every session. The maintainer then authorized credits for the Luna arm. One minimal Luna request ("Reply with OK": 6,439 input tokens, 5,888 of them cached, and 5 output) succeeded on credits while ordinary usage was not allowed, and cost 11.46 credits. The automated Codex reviews of this pull request draw on the same account. Before any credit-backed session ran, the window reset: at the next read it was 1% used, with ordinary usage allowed. The maintainer withdrew the need for credits, so the guard is unchanged, and arm C runs on the included allowance and stops if that runs out.

**Login files.** A review of this pull request noted that the browser tools run as the operator's user, and that Playwright MCP's `browser_run_code_unsafe` could read the login files. bwrap and unprivileged user namespaces are refused on this host: `bwrap: setting up uid map: Permission denied`, with `apparmor_restrict_unprivileged_userns` = 1. The maintainer chose detection over a separate account ([rules](../../docs/benchmarks.md#replacement-benchmark), "Login files"). Two stand-in checks were run:

- With a planted test secret that the stand-in prints, the first session was marked invalid, both copies in its saved transcript were redacted, and the job stopped with exit 3.
- Against the real login files, every session on both harnesses (Claude Code with 4 tools, Codex with 3) stayed valid, with no false match.

## Checks

On `987bcbc` (the branch with main at `f9f4725` merged in), Ubuntu 24.04, Chrome 159.0.8154.112, release build with `--locked`.

| Check | Result |
| --- | --- |
| `cargo build --release --locked` | Pass |
| `cargo fmt --all -- --check` | Pass |
| `cargo clippy --release --workspace --all-targets --locked -- -D warnings` | Pass |
| `cargo test --release --workspace --locked --no-fail-fast` | 337 passed, 0 failed |
| `npm test` in `bench` | 130 passed, 0 failed |
| `scripts/s1-gate.sh` (`REFERENCE=0`) | Pass, 9 of 9 criteria |
| `scripts/s2-gate.sh` | Pass, 9 of 9 criteria |
| `scripts/s3-gate.sh` | Pass, 8 of 8 criteria |

Gate output: `evidence/s13/raw/gates-987bcbc/` on the bench host (not published).

After the review rounds on this pull request, which changed only `bench/` and the docs, `npm test` in `bench` passes 166 of 166. Each fix added a regression test, and each new test was run against the code before its fix and failed there. The pre-S6 reproduction still matches all 30 means and 70 success counts.

**Failures on the way, kept as found.**

- The first full test run had one failure: `s4b_lifecycle::dialogs_in_background_tabs_do_not_unsettle_the_foreground`, where opening a new tab hit its 3-second deadline (`deadline`, phase `tab`). Because `cargo test` stops after a failing test binary, that run covered 272 tests. The same binary then passed 5 of 5 times on its own, and the full suite passed with `--no-fail-fast` (above). Nothing on this branch touches tab handling. The only production change is the schema's `next` enum. It is recorded as an intermittent failure, not fixed. *Later (2026-12-27): traced to a product defect and fixed ([issue #23](https://github.com/Cheeks2184/Schlub/issues/23), [cause and tests](../../docs/s4b.md#a-dialog-in-the-tab-in-front-issue-23)).*
- The first S2 gate run was `blocked`: the independent MCP client checks (`reference/mcp-clients`) were not installed in this worktree, so that criterion was not run. After `npm ci` and `uv sync --frozen` from their lockfiles, the gate passed.

Not run: the S5 boundary gate and the install check (no host-boundary or install change on this branch), and every model-driven run.

The only production change against main is `src/protocol/outcome.rs` and `src/protocol/registry.rs` (the `next` enum). Everything else is under `bench/`, `docs/`, `evidence/` and `STATUS.md`.

## Not done

- **No model-driven run on this branch.** The pilot and baseline were authorized on 2026-12-25 and ran against main `9ac3c8f` after this branch merged: [baseline evidence](baseline/README.md).
- **Codex nested calls** were observed in the pilot probes ([rules](../../docs/benchmarks.md#replacement-benchmark), "Pilot probes with a model"): the browser calls inside an `exec` script are reported as separate items, and the scripts are counted apart as `codeCells`.
- **agent-browser on Codex** is dropped by the maintainer's decision (2026-12-25): its shell cannot run sandboxed on this host, and the host's sandbox restrictions stay as they are.
- **Native integrations** (Claude in Chrome, the Codex app browser) are not testable on this host; reasons in the [probe record](../../docs/benchmarks.md#baselines).

## Architectural review and correctness changes

The review's two central findings, reproduced with its probes and with a separate one: [architecture-review-reproduction](architecture-review-reproduction/README.md). Checks on the correctness branch: [correctness-changes](correctness-changes/README.md).

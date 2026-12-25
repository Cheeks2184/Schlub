# S13 increments 1 and 2: evidence

Branch `t3/s13-turn-economy`, assigned by the maintainer on 2026-12-25 ([handoff](../../docs/s13.md)). Increment 1 is the contract-hygiene change. Increment 2 is the measurement bench for the [replacement benchmark](../../docs/benchmarks.md#replacement-benchmark). Neither changes how Schlub behaves for a correct caller. **No model-driven run was made.** Every run below used a stand-in CLI that makes no model request.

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

## Checks

| Check | Result |
| --- | --- |
| `npm test` in `bench` | 130 of 130 pass |
| Workspace build, tests, fmt, clippy | See [Checks on the final commit](#checks-on-the-final-commit) |
| S1, S2, S3 gates | See [Checks on the final commit](#checks-on-the-final-commit) |

### Checks on the final commit

Recorded at the end of the pass, below.

## Not done

- **No model-driven run.** The baseline needs the maintainer's authorization ([run plan](../../docs/benchmarks.md#controls-and-run-plan)). The model-driven gate stays blocked.
- **Codex nested calls are not observed.** With `gpt-6.3-astra`, Codex calls tools through a JavaScript `exec` tool. Whether `codex exec --json` reports the browser calls made inside it as separate items needs a model run; the pilot checks it first.
- **agent-browser on Codex** waits for the maintainer's sandbox decision.
- **Native integrations** (Claude in Chrome, the Codex app browser) are not testable on this host; reasons in the [probe record](../../docs/benchmarks.md#baselines).

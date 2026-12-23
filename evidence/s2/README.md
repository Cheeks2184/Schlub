# S2 evidence

**Status: gate passes** at commit `983f377` on 2026-12-22, pending maintainer review. [`gate.json`](gate.json) is the machine-readable gate report and [`runs.jsonl`](runs.jsonl) has every graded run with its full result. Reproduce with `scripts/s2-gate.sh` ([guide](../../docs/guide.md#gates-and-compatibility-lab)). The packet capture, logs and raw MCP client reports stay local in `raw/`, which git ignores.

| Evidence | Where |
| --- | --- |
| S2 gate | [`gate.json`](gate.json), [`runs.jsonl`](runs.jsonl) |
| S1 gate rerun on the S2 build | [`s1-regression/`](s1-regression/) |
| Compatibility lab: 11 Chrome builds | [`compat/`](compat/README.md) |
| Tool-list cost against the closest tools | [`comparison/`](comparison/tool-list-cost.json), [comparison](../../docs/comparison.md) |
| Golden transcripts | [`tests/golden/s2/`](../../tests/golden/s2/) |

## Environment

| | |
| --- | --- |
| Host | Ubuntu 24.04.5 LTS, kernel 7.0.0-44-generic, x86-64, AMD Ryzen AI 7 445 (12 logical CPUs), 15 GiB RAM, AppArmor restricting unprivileged user namespaces |
| Engine | Google Chrome 159.0.8154.112, packaged, `/opt/google/chrome/chrome`, sha256 `7df67a50…85c7` |
| Controller | `schlub 0.2.0`, release build with `-p schlub`, 1,955,224 bytes, Rust 1.95.0 |
| MCP clients | Python `mcp` 2.4.0 (uv-locked), Node `@modelcontextprotocol/sdk` 1.32.3 (npm-locked) |
| Network | A fresh network namespace with only `lo` and no routes; a header-only capture on `lo` for the graded runs |

Another project's browser tests shared the host during this work. A first gate run under a load average of 10 passed with p50 wall times about 13% higher; the figures below come from a rerun once the load had fallen, and the load rose again toward its end. Treat differences under about 10% as noise.

## Gate criteria ([roadmap S2](../../docs/roadmap.md#s2--one-contract-across-clients))

| Criterion | Result |
| --- | --- |
| Golden outcomes match after normalization | All seven cases match through all four adapters (`tests/s2_adapters.rs`, 8 tests) |
| Each adapter completes the S1 task in 10 consecutive independent runs | CLI, stdio, MCP and Rust client: 10/10 each, every run a fresh process and browser, graded by the fixture's server-side ledger |
| Two independent MCP clients pass discovery, tool call and cancellation | Python SDK over 2026-07-28 and Node SDK over 2025-11-25: 3/3 each. Cancellation: status `pending` with `cancelRequested`, then `done` about 53 ms later, no late response, nothing on stderr |
| Codex, Claude Code and T3 Code smoke evidence, or labelled unverified | Claude Code, Codex and T3 Code passed ([below](#host-smoke)) |
| No hidden service or network dependency | The graded runs, golden replay, all 118 workspace tests and both MCP clients ran with no network route. 1,584 packets captured, all fixture TCP on loopback; the only 40 connections to the denied port were the grader's own probes |

## Per-adapter results (10 runs each, p50 / p95)

| | CLI | stdio | MCP | Rust client |
| --- | --- | --- | --- | --- |
| Wall, spawn to exit | 793 / 980 ms | 846 / 917 ms | 778 / 911 ms | 753 / 873 ms |
| Launch | 138 / 244 ms | 139 / 195 ms | 121 / 177 ms | 128 / 186 ms |
| Steps | 549 / 597 ms | 543 / 605 ms | 550 / 583 ms | 541 / 584 ms |
| Peak tree PSS | 376 / 395 MiB | 376 / 377 MiB | 377 / 378 MiB | 377 / 378 MiB |
| Caller process PSS | 2.1 MiB | 2.2 MiB | 2.1 MiB | 1.0 MiB |
| Surviving processes, temp entries | 0, 0 | 0, 0 | 0, 0 | 0, 0 |

"Caller process" is `schlub` itself for CLI, stdio and MCP. For the Rust client it is the calling program (`examples/client_run.rs`); its `schlub stdio` child is inside the tree figure.

## S1 baseline on the S2 build

`OUT=evidence/s2/s1-regression scripts/s1-gate.sh`: every S1 criterion passes again, including all 14 negative and boundary cases.

| p50 / p95 | S1 build (`1a67186`) | S2 build (`983f377`) |
| --- | --- | --- |
| Wall | 841 / 904 ms | 811 / 909 ms |
| Launch | 130 / 191 ms | 125 / 209 ms |
| Steps | 569 / 620 ms | 560 / 601 ms |
| Close | 123 / 166 ms | 118 / 148 ms |
| Peak tree PSS | 409 / 410 MiB | 409 / 415 MiB |
| Controller PSS / peak RSS | 1.6 / 3.4 MiB | 2.1 / 3.9 MiB |
| Binary | 1,404,880 B | 1,955,224 B |

**Regression investigated: controller memory +0.5 MiB.** It matches the binary's growth of 0.55 MB, which is mapped code: the operation registry and schemas, the persistent controller, the adapters and the compatibility module ([D10](../../docs/decisions/D10-contract-and-adapters.md#evidence)). Nothing grows per request; the ledger and queues are bounded. Everything else is unchanged or within noise.

## Host smoke

Each host got Schlub as an MCP server (`--allow-origin` for the fixture) and the prompt: open the form, save the city "Lisbon", and confirm. Raw transcripts are kept locally because they contain local paths.

- **Claude Code 2.1.353, Claude Haiku 5.5** (`claude -p --mcp-config … --strict-mcp-config`): passed. It called navigate, observe (semantic), fill, click with an expectation, then observe (text). Every action was `verified`; the fixture ledger recorded exactly `["Lisbon"]`. Cost $0.0125.
- **Codex 0.179.0, gpt-6-luna** (`codex exec`, server configured with `-c mcp_servers.schlub.*`, read-only sandbox): passed. Codex also loaded the operator's other configured MCP servers, but every tool call went to Schlub; each `exec` item in its transcript wraps one of those calls. Its first call was a batch with an `id` inside one step's args; validation refused it with effect `none` and named the step. The agent switched to single tools and finished; the ledger recorded exactly `["Lisbon"]`.
- **T3 Code 0.1.17-nightly.20261219, Claude Haiku 5.5** (delegated task; Schlub added at project scope through T3 Code's own MCP settings tool, then removed): passed, with the city "Porto". T3 Code deferred the tools, so the agent first searched for them. It called navigate, observe (semantic), fill (`verified`), click with no expectation (`dispatched`), observe (text) before the confirmation had rendered, then observe (semantic), which showed "City saved: Porto". The fixture ledger recorded exactly `["Porto"]`, with no denied arrivals. The two extra observations show the cost of an unverified click; S3's automatic outcome checks target this. The operator's settings were restored afterwards; T3 Code left an empty per-project entry behind.

## Clean-host install

A worker followed the [guide](../../docs/guide.md#install-on-a-clean-host) literally in a fresh `ubuntu:24.04` container from a `git archive` of commit `64069b6`. It installed Chrome from Google's repository, Rust 1.95.0 through rustup, built and installed Schlub (1,946,760 B at that commit), and ran doctor, the CLI example and the stdio example. It found eleven gaps, all fixed in `a63bfae`:

- missing prerequisites on a minimal image, the C linker, the rustup command, `~/.local/bin` and `PATH`;
- the fixture's random ports in the examples, a stdio example that could not be run as written, and the meaning of `cleanup.killed`;
- `doctor --no-launch` reading as "ready";
- Docker's default seccomp filter blocking the sandbox, with a remedy that pointed at the browser.

With default Docker options doctor fails its launch check (`sandbox_unavailable`), as designed. With `--security-opt seccomp=unconfined` doctor passes and both examples complete. The guide now has a [Containers](../../docs/guide.md#containers) section. Containers and images were removed afterward.

## Compatibility lab

`scripts/compat-lab.sh` ran doctor and the S1 task three times on each of 11 builds ([report](compat/README.md)). The final run, at `983f377` with manifest revision 2, met every expectation with no deviations:

- packaged stable 159 and Chrome for Testing 132, 140, 150, 155, 158 and 159: `tested`, 3/3;
- beta 161, dev 162 and canary 162 (unpacked, setuid helper): `unverified`, remedy `update_schlub`, 3/3 with an `engine_unverified` warning;
- Chrome for Testing 125: `too_old`, remedy `update_browser`, refused with effect `none`.

Three earlier runs are kept in [`compat/archive/`](compat/archive/). Each led to a fix:

1. Every setuid-helper build was refused with `sandbox_unavailable` although its sandbox worked. Fixed by a second, kernel-sourced sandbox proof, with a `--no-sandbox` negative control as a regression test ([security](../../docs/security.md#s2-implementation)).
2. The expectations still assumed manifest revision 1. They are now derived from the manifest.
3. One launch in 33 failed with `internal`: Chrome for Testing 150 answered protocol calls before its first page existed. Attach now waits for the page within its deadline; this race was latent in S1.

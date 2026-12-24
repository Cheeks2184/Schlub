# S5 evidence

The checks for [S5 local operation and integration](../../docs/s5.md), on branch `t3/schlub-s5-local-operation`. Platform: Ubuntu 24.04.5, kernel 7.0.0-44, x86-64, 12 cores, 14 GB, packaged Google Chrome 159.0.8154.112 (headless), Rust 1.95.0. Only controlled synthetic sites were used, with no real account and no external write. Model use was limited to the two host smokes, which cost under $0.02 in total. Raw logs (`raw/`) stay local and are git-ignored.

While S5 was developed, the authorized S4 benchmark ran on six reserved cores (0–5) until 18:23. S5 measurements before then used the other six cores (6–11) at lower priority.

## Gate checks

| Roadmap requirement | Record | Result |
| --- | --- | --- |
| Clean host, documented binary, policy and client configuration; offline first task 10/10; multi-origin flow 10/10 | [`install/check.json`](install/check.json) (`scripts/s5-install-check.sh`, at `24ab326`) | Pass. Fresh `ubuntu:24.04` container with the network off. Doctor ok, first task 10/10 (10 saves), flow 10/10, 0 denied arrivals, stdio 4/4, MCP 12 tools, 0 roots left |
| Zero forbidden arrivals with independent counters and traffic evidence; missing isolation blocks the broader mode | [`boundary/gate.json`](boundary/gate.json) (`scripts/s5-gate.sh`, at `340bf25`) | Pass. Flow 10/10 through a host boundary. Denied port, public HTTPS, host SSH, DNS, UDP and IPv6 refused from inside; the allowed site reached; 0 denied-listener arrivals; firewall counters 101 allowed and 4 denied (the probes); three launch refusals with exit 2 |
| Two independent MCP clients: discovery, action, cancellation, loss and cleanup | [Node](../../reference/mcp-clients/node/README.md), [Python](../../reference/mcp-clients/python/README.md) | Pass, 2 of 2 runs each |
| Versioned host smokes or unverified status | [`clients/hosts.json`](clients/hosts.json) | Claude Code 2.1.353 and Codex 0.179.0 pass. T3 Code and OpenClaw unverified |
| Resources: CPU, disk, PIDs, memory, cold and warm times, queue | [`resources.json`](resources.json) (`bench/s5/resources.mjs`) | One-shot 1,087 ms and 0.60 s CPU per task; held-open 650 ms and 0.12 s; warm call 15 ms (p50); 8 concurrent requests all answered |
| Four processes for 30 minutes | [`soak/plain-4x40.json`](soak/plain-4x40.json) | Pass, all eight criteria, over 40 minutes ([below](#soaks)) |
| Two-hour mixed soak | [`soak/mixed-4x120.json`](soak/mixed-4x120.json) | Pass, all eight criteria, on an idle host ([below](#soaks)). The first run, on a shared host, failed the growth criterion ([`mixed-4x120-shared-host.json`](soak/mixed-4x120-shared-host.json)) |

## Regression gates

Each gate ran in a fresh output directory inside the offline namespace, on cores 0–5 after the benchmark had finished.

| Gate | Commit | Result |
| --- | --- | --- |
| S3 ([`regression/s3/gate.json`](regression/s3/gate.json)) | `5f02479` | **Pass**, 8/8. 16 workflows × 10 seeds. Mutation run: 100 seeds, 0 wrong-node actions (89 `ok`, 11 `stale_ref`). Deltas 160/160 exact. `tests/s3_loop.rs` 25/25. Workspace 292/292 |
| S1 ([`regression/s1/gate.json`](regression/s1/gate.json)) | `cbc755c` | **Pass**, 8/8. 30/30 runs, negative cases, 1,060 packets with 0 non-fixture |
| S2 ([`regression/s2/gate.json`](regression/s2/gate.json)) | `cbc755c` | **Pass**, 9/9. Four adapters 10/10 each, golden replay, workspace 292/292, both MCP SDKs. 1,440 packets with 0 non-fixture |

**First S3 attempt failed**, on `52199d3`: `table_extraction` 0/10. Its grader compared extracted links with the full truth address. S5 deliberately withholds queries in extracted links, so the grader was updated: the expected value is now derived independently (`withheld` in `fixture/src/bin/s3-gate.rs`, with a unit test), the same change `tests/s3_loop.rs` had received. Everything else in that attempt passed.

## Final gates

On the final code, `a0aba5c`, every gate was rerun from a separate checkout of that commit, with its own build directory, on cores 0–5. The mixed soak kept its binary on cores 6–11. Records are under [`final/`](final/).

| Gate | Result |
| --- | --- |
| S3 ([`final/s3/gate.json`](final/s3/gate.json)) | **Pass**, 8/8. 16 workflows × 10 seeds. Mutation run 0 wrong-node actions (89 `ok`, 11 `stale_ref`). Deltas 160/160 exact. `tests/s3_loop.rs` 25/25. Workspace 295/295 |
| S1 ([`final/s1/gate.json`](final/s1/gate.json)) | **Pass**, 8/8. 30/30 runs, 14/14 negative cases, 1,064 packets with 0 non-fixture |
| S2, first attempt ([`final/s2/gate.json`](final/s2/gate.json)) | **Fail**, 8/9: `independent_mcp_clients` not run. The fresh checkout lacked the reference clients' installed dependencies (`node_modules`, the Python environment), which are not in git. Every other criterion passed: four adapters 10/10 each, golden replay, workspace 295/295, 1,440 packets with 0 non-fixture |
| S2, after `npm ci` and `uv sync` ([`final/s2-r2/gate.json`](final/s2-r2/gate.json)) | **Pass**, 9/9. MCP clients 3/3 each (Python SDK, Node SDK) |
| Host boundary ([`final/boundary/gate.json`](final/boundary/gate.json)) | **Pass**, with the reworked `boundary.sh`. Flow 10/10. Denied port, public HTTPS, host SSH, DNS, UDP and IPv6 refused from inside; firewall counters 101 allowed, 5 denied; three launch refusals |
| Clean-host install ([`final/install/check.json`](final/install/check.json)) | **Pass**. Doctor ok, first task 10/10, flow 10/10, 0 denied arrivals, stdio 4/4, MCP 12 tools, 0 roots left |

The earlier gate records above stay as they were run.

**Confirming soak on the final build** ([`soak/final-mixed-4x120.json`](soak/final-mixed-4x120.json)). The soaks below used the build from before the review fixes. This two-hour mixed soak ran the final build (`e4517b74…`, identical to the gate checkout's build) with the same tool, criteria and configuration, cores 6–11, 23:41–01:41, with nothing else running a browser. **Pass**, all eight criteria:

- 63,946 tasks (15,922–16,050 per lane, minimum-to-median 0.996), 0 failed, 0 transport errors. 30,715 writes, each exactly once; 28 values refused at admission, none written.
- 44 rotations, 11 per lane, all clean; each refusal came at ID 4,097. Close p50 120 ms, max 279 ms. 48 controllers and 996 sessions, no orphan, no leftover root, 0 denied arrivals, no cross-session result.
- Per tree at generation starts and ends: 242–308 MB PSS with 19–22 processes. Controller 9.0–10.9 MB and 13 file descriptors. Data root 2.3–2.8 MB.
- Drift across generations in browser-tree PSS: −11.1 to +12.7 MB per hour against limits of 27.3–27.5. Every other measure passed its drift limit.

## After approval: connection relay and CI fixes

After S5 was approved subject to further work, the local-mode WebSocket gap was closed with a connection relay ([S5](../../docs/s5.md#websocket-gap-closed), [D4](../../docs/decisions/D4-host-boundary.md) point 6). Three intermittent test failures and a cleanup defect were also fixed at their causes ([S5](../../docs/s5.md#intermittent-test-failures-after-the-s4c-merge)). Every gate was rerun on `0344af2`, in fresh output directories, on an otherwise idle host. Records are under [`relay/`](relay/).

| Gate | Result |
| --- | --- |
| S1 ([`relay/s1/gate.json`](relay/s1/gate.json)) | **Pass**, 8/8. 30/30 runs, 14/14 negative cases, 3,931 packets with 0 non-fixture. 2,861 packets were on the browser's hop to the relay. The relay listener was present in every Schlub run and no other listener was |
| S2 ([`relay/s2/gate.json`](relay/s2/gate.json)) | **Pass**, 9/9. Four adapters 10/10 each, golden replay, workspace 308/308, MCP clients 3/3 each. 4,006 packets with 0 non-fixture |
| S3 ([`relay/s3/gate.json`](relay/s3/gate.json)) | **Pass**, 8/8. 16 workflows × 10 seeds. Mutation run 0 wrong-node actions (89 `ok`, 11 `stale_ref`). Deltas 160/160 exact. `tests/s3_loop.rs` 25/25. Workspace 308/308 |
| Host boundary ([`relay/boundary/gate.json`](relay/boundary/gate.json)) | **Pass**. Flow 10/10. Denied port, public HTTPS, host SSH, DNS, UDP and IPv6 refused from inside; firewall counters 101 allowed, 4 denied |
| Clean-host install ([`relay/install/check.json`](relay/install/check.json)) | **Pass**. Doctor ok, first task 10/10, flow 10/10, 0 denied arrivals, stdio 4/4, MCP 12 tools, 0 roots left |

Two earlier attempts in this pass were stopped or failed, and their records were discarded before the rerun. The first, on `e655dbf`, was stopped after S1 passed, because a CI failure needed a fix to the S1 gate's cancellation case. The second, on `4538fa3`, passed S1 and failed S2 on two points. `adapter_client` scored 0/10, because the grader accepted the relay only from the root process, and the Rust client's root is the client. `workspace_tests` had one failure, the self-closing tab race. Both are fixed in `0344af2`.

No soak was rerun. The relay adds one listener and two descriptors per open tunnel to the controller. Its tunnels are bounded and end with their connections. The final soak's descriptor and memory figures predate it.

## Soaks

The soak tool and its criteria are in [`bench/s5`](../../bench/s5/README.md). Each lane is a held-open `schlub stdio` controller with its own browser and private `TMPDIR`. A lane rotates to a new controller when the 4,096-ID lifetime refuses a call. Both soaks below used the release build with sha256 `3085a49e…`, built from the sources of `cbc755c`. A release build at 19:40 replaced that file for about 25 seconds; it was restored from a running controller's image before any lane started a new controller, and every controller in the records has that checksum.

**Four processes, 40 minutes** ([`soak/plain-4x40.json`](soak/plain-4x40.json)), cores 0–5, 19:33–20:13. The S1 form in a loop. The mixed soak ran on the other six cores at the same time. **Pass**, all eight criteria:

- 14,804 tasks (3,699–3,703 per lane). 14,812 values submitted, each written exactly once.
- 12 rotations, 3 per lane, all clean. Close p50 140 ms, max 276 ms. Root and processes verified gone within 8–31 ms.
- Per tree: 186–205 MB PSS, 16–17 processes. Controller 5.6–8.1 MB RSS and 13 file descriptors. Data root 2.6–18 MB.
- No drift across generations on any measure; no cross-session result, starvation, orphan, leftover root or denied arrival.

**Two hours, mixed, first run** ([`soak/mixed-4x120-shared-host.json`](soak/mixed-4x120-shared-host.json)), cores 6–11, 19:32–21:32. Form, multi-origin page, tab open and close, a cancelled wait and table extraction, with a new session every 25 tasks. **Fail** on one criterion:

- Passed: 63,647 tasks (15,896–15,932 per lane); 30,571 writes, each exactly once; 28 values refused at admission, none written; 44 rotations, all clean; 48 controllers and 994 sessions with no orphan; no leftover root; 0 denied arrivals; no cross-session result.
- **Failed: `unboundedGrowth`, lane `s2`, browser-tree PSS.** Its end-of-generation levels rose 26,458 kB per hour against a limit of 26,026 (10% of the lane's median per hour). The other lanes rose 11,417–20,937 kB per hour, under the limit. Controller memory, processes, descriptors and disk did not drift.

**Why PSS rose** ([`soak/pss-sharing.json`](soak/pss-sharing.json), [`bench/s5/pss-sharing.mjs`](../../bench/s5/pss-sharing.mjs)). PSS divides each shared page, such as Chrome's own code, among every process that maps it. For its first hour the mixed soak shared the host with the plain soak (about 70 Chrome processes until 20:13) and then the final gates (until 20:31). After that it ran alone. Each generation starts a new browser, so a real leak cannot carry from one generation to the next. A controlled run on the idle host confirmed the effect. One idle tree on the S5 page measured **441 MB** PSS alone, **223 MB** while eight other browsers ran, and **411 MB** after they closed. The S2 gate showed the same thing: 220 MiB per run while the soak ran and 411 MiB on an idle host. The growth criterion was not changed. The mixed soak was rerun with nothing else on the host, and passed.

**Two hours, mixed, rerun on an idle host** (build `3085a49e…`, before the review fixes) ([`soak/mixed-4x120.json`](soak/mixed-4x120.json)), cores 6–11, 21:38–23:38, nothing else running a browser. The same tool, criteria and binary as the first run. **Pass**, all eight criteria:

- 63,768 tasks (15,908–15,968 per lane). 30,630 writes, each exactly once; 28 values refused at admission, none written.
- 44 rotations, 11 per lane, all clean. Close p50 140 ms, max 257 ms. 48 controllers and 991 sessions, no orphan, no leftover root, 0 denied arrivals, no cross-session result.
- Per tree: 238–318 MB PSS with 19–22 processes (tabs, frames and three sites). Controller 9.0–10.9 MB and 13 file descriptors. Data root 2.3–2.8 MB.
- Drift across generations in browser-tree PSS: −8.1 to +7.1 MB per hour against limits of 27.3–27.7. Every other measure was flat or falling.

## Commit hashes

Before the first push, the 25 unpushed commits of the S4c and S5 branches were re-authored with the account's GitHub no-reply address, because the account's email privacy refused commits with a private address. Only the author and committer addresses changed: every commit's tree is identical, which was checked one by one, so each result recorded against an old hash holds for the new one. The records above were re-pointed to the new hashes, including the `commit` fields of `regression/s1/gate.json` and `final/s1/gate.json`. Earlier conversation and log output may still show the old hashes.

| Old | New | Commit |
| --- | --- | --- |
| `35574ff` | `0a5baf3` | CI: run the S4c suite on every Chrome channel |
| `ba2be6e` | `146a474` | S4c: record approval subject to PR review |
| `a417982` | `0f0ec89` | S5: page, frame and resource origins; blocked-origin report; files bound to sites |
| `300cc0c` | `9a8a0ea` | S5: workers run; no preconnect to denied origins; replica covers workers and redirected loads |
| `32a0c9f` | `07fe911` | S5: output policy: extracted links withhold queries and fragments |
| `2a4ec96` | `b5eef53` | S5: owner records, `schlub cleanup`, doctor leftovers; dropped clients end cleanly |
| `0f4d892` | `10f6051` | S5: host boundary for sites beyond loopback; lifetime and limits tests |
| `c8b3d2d` | `340bf25` | S5: host-boundary gate script and first passing record |
| `3344463` | `24ab326` | S5: install candidate and clean-host check |
| `5cad323` | `ed858a2` | S5: MCP reference clients check loss and cleanup |
| `08ca45c` | `29992e6` | S5: test that cleanup stops a leftover browser tree and nothing else |
| `261851a` | `31bdf6e` | S5 docs: record, origin policy, boundary, lifetime, output policy, D4 |
| `eed18ad` | `5390378` | S5: resource and soak harness (bench/s5) |
| `c6e9f40` | `5cc8da5` | Name what works when changedSince cannot be checked on a huge page |
| `a12b451` | `7d240c4` | S4 benchmark results (0ef8047, 255 sessions) and D12 |
| `8951291` | `52199d3` | S5: host smokes, client results and resource measurements |
| `7af4478` | `5f02479` | S3 gate grades extracted links under the S5 output policy; D3 record |
| `d58bf25` | `cbc755c` | Bound the browser's disk cache in the data root (64 MiB) |
| `b8bfe60` | `0829a17` | S5 soak: rotate controllers at the 4,096-ID lifetime; growth across generations |
| `8e3bbdc` | `908f682` | S5 regression gates: S1, S2 and S3 pass |
| `c9db0b0` | `02b5939` | S5 review fixes: frame-site transfers, top-level classification, boundary script, cleanup start time |
| `2d73abe` | `a0aba5c` | S5 docs: D3 row, frame-site transfer wording; correct the resources CPU label |
| `4b7391b` | `d261a5b` | S5 evidence: final gates, plain soak, first mixed soak and the PSS finding; D2 record |
| `c517629` | `f3bd3d2` | STATUS and README: S5 record, benchmark summary, S4c and S5 push blocked on the workflow permission |
| `30eeb79` | `b05787d` | S5: two-hour mixed soak passes on an idle host; confirming soak on the final build started |

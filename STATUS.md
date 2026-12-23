# Development state

**S2 gate passes, pending review (2026-12-22).** One versioned contract now runs through a CLI, a JSON-RPC stdio server, an MCP server and an async Rust client, with browser compatibility management and `schlub doctor` ([evidence](evidence/s2/README.md)). The work is on branch `t3/schlub-s2-contracts` and has not been merged. **S3 has not started** and waits for review of S2.

S1 was approved by the maintainer on 2026-12-22 and merged in PR #2. The D1 direct-adapter decision and the documented S1 deviations were accepted, and the S1 limitations below remain on record.

| Stage | State | Evidence |
| --- | --- | --- |
| S1 Local browser | **Passed and approved** at `1a67186`, merged in PR #2 | [Gate report](evidence/s1/README.md), [D1](docs/decisions/D1-backend.md) |
| S2 Contracts and clients | **Gate passes** at `983f377`; awaiting review | [Gate report](evidence/s2/README.md), [D10](docs/decisions/D10-contract-and-adapters.md), [compatibility](docs/compatibility.md) |
| S3 Reliable actions and observation | Not started; needs S2 review | — |
| S4 Browser surfaces and files | Pending | — |
| S5 Service and identities | Pending | — |
| S6 Visual capture | Pending | — |
| S7 Visual analysis | Pending | — |
| S8 Protected desktop handoff | Pending | — |
| S9 Scoped authorization | Pending | — |
| S10 Remote deployment | Pending | — |
| S11 Paired phone | Pending | — |
| S12 Stable release | Pending | — |

No release exists or is authorized. **Release prerequisite:** independent security review of the S2 sandbox-evidence check (`src/engine/sandbox.rs`, see [security](docs/security.md#s2-implementation)).

## S2 record

**Tested revision.** Commit `983f377` on branch `t3/schlub-s2-contracts`. Same host and browser as S1: Ubuntu 24.04.5, kernel 7.0.0-44, x86-64, packaged Google Chrome 159.0.8154.112. Rust 1.95.0. The compatibility lab also covered ten other Chrome builds.

**Work completed.**

- **One contract, four adapters.** `schlub run --json`, `schlub stdio` (NDJSON JSON-RPC), `schlub mcp` (five MCP revisions from 2024-11-05 to 2026-07-28) and `schlub::client` all drive one controller. One operation registry generates the request schema, `describe` and the MCP tool list ([interface](docs/interface.md#s2-implemented-subset), [D10](docs/decisions/D10-contract-and-adapters.md)).
- **Contract features.** Closed versioned requests; capability discovery (`describe`, `schlub schema`); effect receipts and a per-lifetime ledger with replay and `id_conflict`; cancellation through every adapter; bounded results and queues; one disposable session per client lifetime. Closing stdin lets admitted requests finish; a signal cancels them.
- **Browser compatibility management.** A versioned manifest compiled into the binary (`compat/chromium.json`, revision 2), version detection, capability checks on a blank page, and statuses `tested`, `supported`, `unverified`, `too_old` and `incompatible`, with remedies `update_browser`, `update_schlub` or `select_browser`. Explicit browser selection by ID or path; nothing is ever downloaded, installed, downgraded or switched. `schlub doctor` reports all of this, and the same structured diagnosis reaches every adapter ([compatibility](docs/compatibility.md)).
- **Automated compatibility testing.** CI on every push (`.github/workflows/ci.yml`). A scheduled matrix over Chrome stable, beta, dev and canary (`compat.yml`). A local lab over pinned builds (`scripts/compat-lab.sh`). The maintenance process is in [compatibility](docs/compatibility.md#maintenance-process).
- **Deliverables.** Golden transcripts (`tests/golden/s2/`), focused schema and help, client examples (`examples/`, `reference/mcp-clients/`), clean-host install and host recipes ([guide](docs/guide.md)), a host compatibility table and supported-version policy ([compatibility](docs/compatibility.md#agent-hosts)), and a comparison with the closest tools ([comparison](docs/comparison.md)).

**Reproduce.**

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked                   # 118 tests; needs a supported Chrome
scripts/s2-gate.sh                                # passwordless sudo for unshare/ip/tcpdump
OUT=evidence/s2/s1-regression scripts/s1-gate.sh  # the S1 gate on this build
scripts/compat-lab.sh                             # installs builds under /opt/schlub-lab (sudo)
```

**Results.**

- **S2 gate.** All four adapters completed the S1 task 10/10. Golden replay matches across adapters. Two independent MCP SDKs passed discovery, tool call and cancellation 3/3. All 118 workspace tests pass with no network route. Zero non-fixture packets.
- **Agent hosts.** Claude Code 2.1.353, Codex 0.179.0 and T3 Code 0.1.17-nightly completed the task through MCP.
- **S1 baseline preserved.** The S1 gate passes on the S2 build. Wall p50 / p95 is 811 / 909 ms, against 841 / 904 ms. Peak tree memory is unchanged at 409 MiB.
- **Compatibility lab.** 11 builds met every expectation: Chrome for Testing 125 (refused, too old), 132, 140, 150, 155, 158 and 159 (tested), beta 161, dev 162 and canary 162 (unverified, run with a warning), and packaged stable 159.
- **Context cost.** The MCP tool list is 8 tools, 8,714 bytes, about 2,200 tokens. That is about 40% of Playwright MCP's default and 23% of chrome-devtools-mcp's.

**Deviations from the plan, with reasons.**

- **`session` and `tab` are optional** in requests, because there is one of each per lifetime ([D10](docs/decisions/D10-contract-and-adapters.md#deviations-from-the-interface-proposal)).
- **No MCP tool presets yet.** Eight tools are cheap enough.
- **Hand-written MCP server and CLI parser.** rmcp would have added 51 crates and 1.8 MB, and clap 14 crates, for no gain at this size (D10).
- **The sandbox check gained a second proof.** Builds that use the setuid `chrome-sandbox` helper hide their namespaces from an unprivileged reader. S2 now accepts an inherited-namespace proof with the same requirement, checked by a `--no-sandbox` negative control ([security](docs/security.md#s2-implementation)).
- **`doctor` is container-aware.** In a container whose seccomp filter blocks the sandbox, doctor names the filter instead of the browser.

**Defects found and fixed during S2.**

- An attach race, latent since S1: a browser could answer before its first page existed. It was seen once in 33 lab launches.
- End of input cancelled admitted work. It now drains.
- serde accepted arrays for objects.
- An oversized NDJSON line arriving whole was not caught.
- A non-Chromium binary produced `internal`.
- Blocking version probes ran on the async executor.
- Agent-facing errors echoed the configured browser path.
- Found by automated review of the pull request, and fixed with regression tests:
  - Ref numbers restarted after `session close` and `open`, so a ref kept from the earlier browser could name an unrelated element. Ref numbers are now unique for the whole process.
  - An MCP cancellation in the same input buffer as its call could be read before the call was registered, and was then ignored.
  - A Rust client call made after the controller had exited could wait forever.
  - The client built its cancellation ID by extending the operation ID, so a 58–64 character ID produced an invalid cancellation.

**Remaining risks and limitations.**

- **Sandbox proof needs review.** The inherited-namespace proof for the setuid helper is new security-relevant logic. Independent review of it is a **prerequisite for any public release** (tracked in [security](docs/security.md#s2-implementation) and the [release lane](docs/validation.md)).
- **Thin independent coverage of legacy MCP revisions.** Revisions 2025-06-18, 2025-03-26 and 2024-11-05 are checked only by Schlub's own tests. Two SDKs cover 2026-07-28 and 2025-11-25.
- **Scheduled compatibility job not yet run.** The scheduled `compat` workflow has not run on GitHub yet. Its beta, dev and canary install paths match the packages the lab unpacked. The lab covered those channels only as unpacked builds with the setuid helper, not as packaged installs with their own AppArmor profiles.
- **Untested majors.** Majors between the tested builds (for example 133–139) run only after their capability checks pass, with a warning.
- **Container sandbox remedy untested.** A custom seccomp profile allowing user namespaces is documented but untested. Only `seccomp=unconfined` was verified.
- **Slow sandbox refusal.** A browser running without its sandbox is refused only after the 15 s launch budget, because the verifier waits for evidence until then.
- **Controller memory.** The controller grew from 1.6 to 2.1 MiB PSS, tracking the binary's growth from 1.40 to 1.96 MB.
- **Shared host during measurements.** Another project's tests ran on the host during the gate runs. Differences under about 10% are noise.
- **Not merged or reviewed.** The S2 branch has no maintainer review yet and is not merged. No release exists or is authorized.
- **S1 limitations carried forward.** All S1 limitations below still apply, except where noted there.

**Open decisions.** D10's S2 part is decided and awaits review. D12 has comparison evidence but no task-success comparison yet; that needs S3 fixtures. D13 gained the per-build manifest.

**Next smallest unblocked task (after S2 review).** Start S3 with the frame-aware observation fixture. Extend locators past the top document behind the same strictness rules, and add the S3 fixture suite. Run that suite against agent-browser and Playwright MCP with equal browser flags, to give D12 a task-success comparison.

## S1 record

**Tested revision.** Commit `1a67186` on branch `t3/implement-schlub-phase-one`. Ubuntu 24.04.5, kernel 7.0.0-44, x86-64. Google Chrome 159.0.8154.112 with its setuid sandbox. Rust 1.95.0. The full environment manifest is in [`evidence/s1/gate.json`](evidence/s1/gate.json).

**Work completed.**

- Controller (`src/`). Covers launch and supervision, the pipe protocol client, origin policy, strict locators and refs, actionability and revalidation, honest effect reporting, cancellation and cleanup. See the [guide](docs/guide.md) and the [S1 interface subset](docs/interface.md#s1-implemented-subset).
- Fixture, grader, black-box runner and gate runner (`fixture/`). The gate runs in an isolated network namespace (`scripts/s1-gate.sh`). There is also a Playwright reference (`reference/playwright/`).
- Backend comparison closed as D1: direct adapter. The fluxwright-cdp spike is in `experiments/d1-fluxwright/`.

**Reproduce.**

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked          # 72 tests; needs a supported Chrome
scripts/s1-gate.sh                       # needs passwordless sudo for unshare/ip/tcpdump
```

**Results.**

- 30/30 fresh runs and 14/14 negative and boundary cases passed.
- 0 arrivals at the denied origin. 2,311 captured packets, all fixture traffic.
- 0 surviving processes, data roots or listeners.
- All workspace tests also pass inside the namespace.
- Baseline (p50 / p95):

  | Measure | Schlub | Playwright reference |
  | --- | --- | --- |
  | Wall time | 841 / 904 ms | 1,343 / 1,441 ms |
  | Launch | 130 / 191 ms | — |
  | Close | 123 / 166 ms | — |
  | Peak tree memory | 409 MiB | 417 MiB |
  | Controller memory | 1.6 MiB | 82 MiB |

  The fixture's own delay accounts for about 400 ms of each run.

**Deviations from the plan, with reasons.**

- **Shared font cache.** Schlub shares the fontconfig cache across jobs, under `$XDG_CACHE_HOME/schlub/fontconfig`. A per-job cache cost about 230 ms per launch. The cache holds no job data ([D1](docs/decisions/D1-backend.md#findings-that-changed-the-implementation), [security](docs/security.md#s1-implementation)).
- **No per-port firewall inside the namespace.** The per-port restriction is enforced by Schlub's policy and checked by packet capture. A separate firewall does not enforce it ([validation](docs/validation.md#first-fixture-and-grader)).
- **Two added error codes.** `not_actionable` and `navigation_failed`.
- **Exit code 5 covers cancellation.**
- **Hand-written CLI parsing.** clap is deferred to S2.

**Remaining risks and limitations.**

- **One host.** Only Chrome 159 on one Ubuntu host has been tested. The engine floor (132) is an untested assumption. Runner variance has not been measured, so treat differences below about 10% as noise. *S2: the floor now has evidence (Chrome for Testing 132 passes in the lab). The single host and the unmeasured variance remain.*
- **Sandbox requirement.** Chrome for Testing and Playwright-downloaded browsers cannot start their sandbox under Ubuntu's AppArmor user-namespace restriction. Schlub refuses them. *S2: with a root-owned setuid `chrome-sandbox` helper installed, they start sandboxed and Schlub accepts them (pending security review). Without a helper they are still refused.*
- **Font cache trust.** The shared font cache is the only state that outlives a job. It must stay free of page influence.
- **Large pages.** Semantic observation reads the full accessibility tree on each call, limited by the 16 MiB frame cap. Large pages need D11 work at S3.
- **Top document only.** Locators resolve only in the top document. Frames, popups, dialogs beyond detection, downloads and files are S3/S4 work.
- **SIGKILL leftovers.** If the controller is killed with SIGKILL, the browser dies, but the data root can remain in `$TMPDIR`.
- **Isolation in tests only.** The S1 network boundary comes from the test runner. Ordinary browsing still needs the S5 boundary ([security](docs/security.md#policy-enforcement)).
- **Review.** No maintainer has reviewed D1 or the implementation yet. *Resolved 2026-12-22: S1 and D1 approved.*

**Approval.** The maintainer approved S1 on 2026-12-22 and accepted D1 and the deviations above. PR #2 merged it.

**Open decisions.** D1 is closed. D10 (S2 schema and MCP presets) and D12 (maintenance cost) are next to inform.

**Next smallest unblocked task (at S1 close; done in S2).** Start S2 by deriving the CLI parser and a machine-readable schema from one typed operation registry. The current `src/protocol/request.rs` types are the starting point. First publish golden request and result fixtures for the S1 subset, including error cases and the `target`/`evidence` split, so later adapters are checked against them.

## Updating the record

Keep one active integration stage. For each pass add the tested revision, work completed, exact reproduction commands, environment, evidence links, remaining failures, open decision IDs and the next smallest unblocked task. Mark blocked work explicitly. Advance only after the [stage gate](docs/roadmap.md) passes. Distinguish passed, failed, skipped and unsupported. Preserve failed trials. Link immutable evidence or a checked-in redacted summary, never a secret-bearing trace. Record release availability independently of stage completion.

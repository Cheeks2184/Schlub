# Development state

**S1 passed on 2026-12-22.** `schlub run --json` completes the fixture task end to end in a fresh, sandboxed, disposable Chromium, and the S1 gate passes in an isolated network namespace ([evidence](evidence/s1/README.md)). S2 is next. It has not started and needs its own assignment.

| Stage | State | Evidence |
| --- | --- | --- |
| S1 Local browser | **Passed** at `1a67186` | [Gate report](evidence/s1/README.md), [D1](docs/decisions/D1-backend.md) |
| S2 Contracts and clients | Next | — |
| S3 Reliable actions and observation | Pending | — |
| S4 Browser surfaces and files | Pending | — |
| S5 Service and identities | Pending | — |
| S6 Visual capture | Pending | — |
| S7 Visual analysis | Pending | — |
| S8 Protected desktop handoff | Pending | — |
| S9 Scoped authorization | Pending | — |
| S10 Remote deployment | Pending | — |
| S11 Paired phone | Pending | — |
| S12 Stable release | Pending | — |

No release exists or is authorized.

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

- **One host.** Only Chrome 159 on one Ubuntu host has been tested. The engine floor (132) is an untested assumption. Runner variance has not been measured, so treat differences below about 10% as noise.
- **Sandbox requirement.** Chrome for Testing and Playwright-downloaded browsers cannot start their sandbox under Ubuntu's AppArmor user-namespace restriction. Schlub refuses them.
- **Font cache trust.** The shared font cache is the only state that outlives a job. It must stay free of page influence.
- **Large pages.** Semantic observation reads the full accessibility tree on each call, limited by the 16 MiB frame cap. Large pages need D11 work at S3.
- **Top document only.** Locators resolve only in the top document. Frames, popups, dialogs beyond detection, downloads and files are S3/S4 work.
- **SIGKILL leftovers.** If the controller is killed with SIGKILL, the browser dies, but the data root can remain in `$TMPDIR`.
- **Isolation in tests only.** The S1 network boundary comes from the test runner. Ordinary browsing still needs the S5 boundary ([security](docs/security.md#policy-enforcement)).
- **Review.** No maintainer has reviewed D1 or the implementation yet.

**Open decisions.** D1 is closed. D10 (S2 schema and MCP presets) and D12 (maintenance cost) are next to inform.

**Next smallest unblocked task.** Start S2 by deriving the CLI parser and a machine-readable schema from one typed operation registry. The current `src/protocol/request.rs` types are the starting point. First publish golden request and result fixtures for the S1 subset, including error cases and the `target`/`evidence` split, so later adapters are checked against them.

## Updating the record

Keep one active integration stage. For each pass add the tested revision, work completed, exact reproduction commands, environment, evidence links, remaining failures, open decision IDs and the next smallest unblocked task. Mark blocked work explicitly. Advance only after the [stage gate](docs/roadmap.md) passes. Distinguish passed, failed, skipped and unsupported. Preserve failed trials. Link immutable evidence or a checked-in redacted summary, never a secret-bearing trace. Record release availability independently of stage completion.

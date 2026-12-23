# Technology and distribution decisions

The table gives the long-term direction. What is actually used is pinned in `Cargo.toml`: through S3 that is tokio, serde, serde_json, url and libc, each reviewed in [D1](decisions/D1-backend.md) and [D10](decisions/D10-contract-and-adapters.md). S4c adds sha2 for transfer digests ([D1](decisions/D1-backend.md#s4c-dependency-sha2-2026-12-23)). Keep the binary and Rust client in one package. Split processes wherever privilege or failure containment requires it, even if one signed executable supplies multiple entry points.

## Decision table

| Layer | Default direction | Cost and alternatives |
| --- | --- | --- |
| Platform | Stable Rust, Linux x86-64 GNU first, release lockfile, documented minimum Rust and glibc versions measured in CI | Avoid assuming static linking removes browser and OS dependencies. Add native arm64 after verifying engine availability and CI on hardware. |
| Async and IPC | Tokio with required features only, bounded channels, private pipes, Rust standard process APIs plus narrowly reviewed rustix/nix where needed | One active event reader per process connection. Keep CPU-heavy image encoding off the executor. No runtime dependency on Node, Python or Docker for local control. |
| Browser | Full Chromium, headless by default, dedicated data directory, sandbox enabled, CDP via inherited pipe | Keep engine IDs and generated types private. See [alternatives](research.md). S1 chose the direct adapter ([D1](decisions/D1-backend.md)). |
| Wire types | Serde and serde_json, small typed enums, schemars or hand-reviewed generated JSON Schema, url for parsed origins | Define an explicit schema dialect and test representable subsets against clients. Avoid schema drift, general expression evaluation and unsafe URL string matching. |
| CLI and observability | Hand-written CLI, structured error codes, tracing with an allowlist of safe fields, monotonic clocks | Logs disabled or minimal by default. Suppress raw errors, request bodies and browser stderr. No analytics dependency. The CLI parser is hand-written: S2 measured clap at 14 extra crates and 0.34 MB for five commands and three options, and deferred it ([D10](decisions/D10-contract-and-adapters.md)). |
| MCP | Hand-written stdio server for tools (S2). Re-measure the official [Rust SDK rmcp](https://github.com/modelcontextprotocol/rust-sdk) if protocol upkeep grows or compatibility slips | S2 measured rmcp at 51 extra crates, 29 s of cold build and 1.8 MB for the same protocol revisions, and chose a 400-line adapter ([D10](decisions/D10-contract-and-adapters.md)). Test exact spec revisions and host compatibility. A thin adapter must preserve cancellation, result bounds and the shared policy path. |
| Persistence | Disposable Chromium data root, in-memory receipts and expiring artifacts | No service database, profile registry or crash replay. Never edit Chromium storage. The shared font cache holds no job state. |
| Images | Pass through Chromium PNG/JPEG when possible. Evaluate png, image with restricted codecs, and a bounded CPU worker pool | Measure encoder cost. Keep encoding for video outside v1. Avoid GPU or computer vision dependencies by default. |
| Human intervention | Private operator channel for bound decisions only, unavailable without independent isolation | The host owns the trusted surface and authenticators. No secrets API, embedded vault, pairing stack or remote listener. |
| Test only | Rust integration tests, property tests, local HTTP(S) fixtures, pinned Playwright reference runner, isolated benchmark tooling | Development dependencies must stay outside the release artifact. Use benchmark agents only by explicit opt-in. |

## S1 backend selection procedure

Compare one maintained, license-compatible pipe library (first inspect fluxwright-cdp and chromist) with a minimal direct adapter. Reject candidates requiring public debugging, insecure launch defaults that cannot be removed, unbounded queues under a slow reader, lost control events, unauditable log output or a long-lived fork. Check a fresh build with network disabled after dependency fetch. Check safe descriptor inheritance, malformed and split messages, attach, navigation, cancellation, browser exit and descendant cleanup. If no candidate clears review, record the exclusion and test the direct path against a Playwright behavioral control.

Record dependency graph, unsafe boundaries, cold compile time, peak builder memory, stripped size, startup, command percentiles and implementation burden on the same host. The S1 outcome and measurements are in the [D1 record](decisions/D1-backend.md). Prefer reuse when hard gates pass and differences fit measured noise. If the direct path wins, implement just the methods needed for each stage. Check in a protocol revision and generation provenance if using generated bindings. Tolerate unknown response fields, reject missing required ones and gate experimental domains by capability probes. No live schema download at build or startup.

Only the [conditional S9 path](decisions/D16-authenticated-browsing.md) needs a headed launch on an independently isolated host display. Evaluate the same Chromium build and private pipe first. Prove private input, authenticator compatibility and cleanup there. No new display stack or credential dependency in the ordinary install.

## Intended developer experience

`schlub run --json`, `schlub stdio`, `schlub mcp`, `schlub doctor`, `schlub schema` and the Rust client exist as of S2 (see the [guide](guide.md)). Signed releases remain future work. Target a signed, versioned archive with checksums, a locked source build and a maintained package where practical. Use an installed, sandboxed browser. Detect it with doctor and provide precise remedies without downloading, switching or modifying the system. Never run remote installer code implicitly.

## Configuration and integration

Keep trusted launch configuration small. Use a known executable, exact operator-approved origins and a disposable lifetime. Requests may narrow limits only. No implicit project policy, credentials or profile discovery. Use the [current host paths](guide.md#what-it-touches-on-the-host) and private ephemeral storage. Broader operation requires the [S5 boundary](security.md#policy-enforcement).

Choose `run --json` for one known job, `stdio` for programs in any language, `mcp` for tool hosts or the Rust client for typed subprocess access. A new shell command cannot recover the previous page. Prefer holding the child open when later steps depend on observations. On a VM, install both browser and controller there and configure that environment's agent. No network listener, external account or desktop is needed for ordinary work. A host that cannot preserve stdio can still run bounded one-shot jobs.

| Host | Intended integration and check |
| --- | --- |
| [Codex](https://developers.openai.com/codex/mcp/) | Register a local stdio command with absolute executable path and argument `mcp`. Open a fresh session and verify tool discovery, successful result and cancellation. |
| [Claude Code](https://code.claude.com/docs/en/mcp) | Use a user-scoped stdio server with the same argv. Verify host approval behavior and result size. Never place credentials in a shared project file. |
| [T3 Code](https://github.com/pingdotgg/t3code/blob/main/docs/user/tools.md) | Register the command in the target environment's MCP settings. Test a new agent session on each claimed provider. Avoid duplicate registration from inherited configs. |
| [OpenClaw](https://docs.openclaw.ai/tools/mcp) | Use its local stdio command and arguments on the execution host. Check server lifetime, reset and cancellation. Integration unverified in this repository. |
| Other clients | Provide an explicit stdio command, argument array, protocol versions, CLI JSON example and schema discovery. Offer text alternatives when images or structured outputs are unavailable. |

S2 recorded which hosts and SDK versions have actually been checked in the [host compatibility table](compatibility.md#agent-hosts). The [guide](guide.md#connect-an-agent-host-mcp) has the configuration for each.

At release test clean install, a local task with network disabled, upgrades, rollback and uninstall. Record the exact host version and available features. A single binary is a distribution goal for the controller. Browser, fonts, OS policy and any optional trusted human surface have separate owners.

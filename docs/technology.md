# Technology and distribution decisions

The table gives the long-term direction. What is actually used is pinned in `Cargo.toml`: through S2 that is tokio, serde, serde_json, url and libc, each reviewed in [D1](decisions/D1-backend.md) and [D10](decisions/D10-contract-and-adapters.md). Keep the first prototype in one Rust package with internal modules. Split out a library when there are real external consumers. Split processes wherever privilege or failure containment requires it, even if one signed executable supplies multiple entry points.

## Decision table

| Layer | Default direction | Cost and alternatives |
| --- | --- | --- |
| Platform | Stable Rust, Linux x86-64 GNU first, release lockfile, documented minimum Rust and glibc versions measured in CI | Avoid assuming static linking removes browser and OS dependencies. Add native arm64 after verifying engine availability and CI on hardware. |
| Async and IPC | Tokio with required features only, bounded channels, Unix sockets, Rust standard process APIs plus narrowly reviewed rustix/nix where needed | One active event reader per process connection. Keep CPU-heavy image encoding off the executor. No runtime dependency on Node, Python or Docker for local control. |
| Browser | Full headless Chromium, dedicated data directory, sandbox enabled, CDP via inherited pipe | Compare a pipe-capable library with direct messages in S1. Keep engine IDs and generated types private. See [alternatives](research.md). S1 chose the direct adapter ([D1](decisions/D1-backend.md)). |
| Wire types | Serde and serde_json, small typed enums, schemars or hand-reviewed generated JSON Schema, url for parsed origins | Define an explicit schema dialect and test representable subsets against clients. Avoid schema drift, general expression evaluation and unsafe URL string matching. |
| CLI and observability | clap, structured error codes, tracing with an allowlist of safe fields, monotonic clocks | Logs disabled or minimal by default. Suppress raw errors, request bodies and browser stderr. No analytics dependency. The CLI parser is hand-written: S2 measured clap at 14 extra crates and 0.34 MB for five commands and three options, and deferred it ([D10](decisions/D10-contract-and-adapters.md)). |
| MCP | Hand-written stdio server for tools (S2). Re-measure the official [Rust SDK rmcp](https://github.com/modelcontextprotocol/rust-sdk) for Streamable HTTP, resources or prompts | S2 measured rmcp at 51 extra crates, 29 s of cold build and 1.8 MB for the same protocol revisions, and chose a 400-line adapter ([D10](decisions/D10-contract-and-adapters.md)). Test exact spec revisions and host compatibility. A thin adapter must preserve cancellation, result bounds and the shared policy path. |
| Persistence | Filesystem ownership and leases first. Consider SQLite for transactional metadata, migrations and crash recovery at S5 | Chromium owns browser data. Never edit its cookie database. Keep artifacts and privileged keys separate. No database service in the local path. |
| Images | Pass through Chromium PNG/JPEG when possible. Evaluate png, image with restricted codecs, and a bounded CPU worker pool | Measure encoder cost. Optional recording export via separately installed encoder only after format, license and resource review. Avoid GPU or computer vision dependencies by default. |
| Secrets and remote | Linux Secret Service adapter, established OS authentication, audited platform crypto and rustls-compatible TLS stack | Optional components. No homemade key derivation, remote pairing protocol or plaintext fallback. Use established identity gateways or mTLS for managed access. |
| Test only | Rust integration tests, property tests, local HTTP(S) fixtures, pinned Playwright reference runner, isolated benchmark tooling | Development dependencies must stay outside the release artifact. Use benchmark agents only by explicit opt-in. |

## S1 backend selection procedure

Compare one maintained, license-compatible pipe library (first inspect fluxwright-cdp and chromist) with a minimal direct adapter. Reject candidates requiring public debugging, insecure launch defaults that cannot be removed, unbounded queues under a slow reader, lost control events, unauditable log output or a long-lived fork. Check a fresh build with network disabled after dependency fetch. Check safe descriptor inheritance, malformed and split messages, attach, navigation, cancellation, browser exit and descendant cleanup. If no candidate clears review, record the exclusion and test the direct path against a Playwright behavioral control.

Record dependency graph, unsafe boundaries, cold compile time, peak builder memory, stripped size, startup, command percentiles and implementation burden on the same host. The S1 outcome and measurements are in the [D1 record](decisions/D1-backend.md). Prefer reuse when hard gates pass and differences fit measured noise. If the direct path wins, implement just the methods needed for each stage. Check in a protocol revision and generation provenance if using generated bindings. Tolerate unknown response fields, reject missing required ones and gate experimental domains by capability probes. No live schema download at build or startup.

## Intended developer experience

`schlub run --json`, `schlub stdio`, `schlub mcp`, `schlub doctor`, `schlub schema` and the Rust client exist as of S2 (see the [guide](guide.md)). `schlub serve`, `schlub call`, signed releases and any browser fetch are future work.

- Target a signed, versioned release archive with checksums and a one-command package-manager install where a maintained package exists. Provide a source build with a locked dependency graph. No shell pipeline that runs remote code.
- With a supported browser installed, `schlub doctor` checks architecture, engine build, library/font availability, writable private runtime space, sandbox and pipe readiness without visiting a site. Report redacted diagnostics and an exact remedy. Detect explicit operator path first, then supported system binaries. Missing engine returns instructions. A future opt-in fetch verifies provenance and permissions. No silent download, root requirement or automated system mutation.
- `schlub run --json` takes one bounded job on stdin and cleans up. `schlub mcp` owns a private stdio lifetime by default. `schlub serve` explicitly enables reuse via a private socket. `schlub call --json` addresses that service. Startup and shutdown are idempotent where state permits. A second server cannot steal an existing socket.
- Rust callers use the same request and result types over an in-process disposable controller or a scoped service client. Other languages can keep a `schlub stdio` subprocess open or speak the local protocol. Publish minimal examples before generating multiple SDKs.

## Configuration and integration

Use trusted user configuration under `$XDG_CONFIG_HOME/schlub`, private transient sockets under `$XDG_RUNTIME_DIR/schlub`, persistent profiles under `$XDG_DATA_HOME/schlub` and evictable test binaries under the cache root. Follow [XDG defaults](https://specifications.freedesktop.org/basedir/latest/) where defined. Reject unsafe runtime ownership or use an unpredictable private temporary directory for disposable operation. No implicit repository configuration or filesystem discovery of secrets.

Operator policy sets the ceiling. Client requests can only narrow it. Resolve non-sensitive preferences in the order explicit option, operator-approved environment, user file, built-in default. Ignore untrusted environment values for executable selection, policy, credentials and trust roots in service mode. Validate configuration up front, reject unknown security fields, show effective settings with sensitive data omitted. Default to disposable, one writer, bounded waits, no remote listener, no persistent artifacts and no account access.

| Host | Intended integration and check |
| --- | --- |
| [Codex](https://developers.openai.com/codex/mcp/) | Register a local stdio command with absolute executable path and argument `mcp`. Open a fresh session and verify tool discovery, successful result and cancellation. |
| [Claude Code](https://code.claude.com/docs/en/mcp) | Use a user-scoped stdio server with the same argv. Verify host approval behavior and result size. Never place credentials in a shared project file. |
| [T3 Code](https://github.com/pingdotgg/t3code/blob/main/docs/user/tools.md) | Register the command in the target environment's MCP settings. Test a new agent session on each claimed provider. Avoid duplicate registration from inherited configs. |
| Other clients | Provide an explicit stdio command, argument array, protocol versions, CLI JSON example and schema discovery. Offer text alternatives when images or structured outputs are unavailable. |

S2 recorded which hosts and SDK versions have actually been checked in the [host compatibility table](compatibility.md#agent-hosts). The [guide](guide.md#connect-an-agent-host-mcp) has the configuration for each.

At release, test exact installation instructions on clean hosts and document host versions, caveats, upgrades, rollback, data export policy and complete uninstall. Distinguish deleting a controller from removing a profile. The latter requires deliberate operator action. A one-file controller is a packaging goal. Browser assets, a trusted desktop surface, system sandbox configuration and phone components may require separate installation.

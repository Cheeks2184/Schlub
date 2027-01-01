# Schlub

A Linux-native web browser for AI agents. Written in Rust, powered by Chromium, self-hosted under the [MIT license](LICENSE).

**Early development.** S1–S3 and S4a–S4c (several tabs, frames, dialogs and history; uploads, downloads and printing under operator [file grants](docs/file-grants.md)) are approved and merged. S5 (separate page, frame and resource access, a [host boundary](docs/s5.md#host-boundary) for sites beyond the machine, and cleanup) and the pre-S6 optimization pass are approved and merged. In local mode it checks every browser connection, WebSockets included, against the granted origins. Use only controlled sites and synthetic data. Schlub drives a fresh, sandboxed, disposable Chrome or Chromium through one strict contract, available as a CLI (`schlub run --json`), a JSON-RPC stdio server (`schlub stdio`), an MCP server for agent hosts (`schlub mcp`) and an async Rust client. `schlub doctor` checks the host and the browser, and says what to update when versions do not match. There is no release or package yet. Build it from source with the [guide](docs/guide.md), and see [project status](STATUS.md) before starting work.

A good browser turn should let an agent ask “Which size options are available?”, select one, and learn what changed. The browser can handle scrolling, synchronization, target validation and checking the selection. The agent decides which size to choose. A user retains control of identity, secrets and consequential decisions.

Run Schlub locally beside the agent. When a harness places an agent on a VM, it can launch the same command there. Schlub provides no remote endpoint. Use one JSON job for a known sequence or keep stdio open for an interactive session. The harness chooses tasks and manages machines and communication. Schlub handles browser operations, limits and evidence. The [v1 roadmap](docs/roadmap.md) plans fewer model turns, operator-enabled public browsing, forms and collections, bounded visual evidence and a trusted intervention path, in that order. None of these exists yet. It requires no shared service, phone app or credential store. [Authenticated research](docs/decisions/D16-authenticated-browsing.md) is an approved conditional S9 objective. Current builds are for controlled sites with synthetic data only.

## Design record

| To understand | Read |
| --- | --- |
| Product goals and responsibilities | [Vision](docs/vision.md) |
| Approved v1 scope and review of S1–S3 | [Architecture review](docs/decisions/D15-product-scope.md) |
| Using the current observation and action loop | [Agent guide](docs/agent-guide.md) |
| Alternatives, prior art and sources | [Research](docs/research.md) |
| Process model, state, scheduling and recovery | [Architecture](docs/architecture.md) |
| Dependencies, packaging, integrations and tradeoffs | [Technology](docs/technology.md) |
| Proposed CLI, MCP and API contract | [Agent interface](docs/interface.md) |
| Trust boundaries, human control and limitations | [Security](docs/security.md) |
| Planned public-web mode, prepared for a security reviewer. Not built | [Review package](docs/public-web-review.md) |
| Human intervention and authority | [Proposed contract](docs/intervention.md) |
| Capture, inspection and comparisons | [Visual workflows](docs/visual.md) |
| Cost, success and performance experiments | [Benchmarks](docs/benchmarks.md) |
| Correctness, compatibility and releases | [Validation](docs/validation.md) |
| Build, run and test the current stage | [Guide](docs/guide.md) |
| Which browsers and agent hosts work, and how that is kept current | [Compatibility](docs/compatibility.md) |
| How Schlub compares with the closest existing tools | [Comparison](docs/comparison.md) |
| What competing tools actually do, and where Schlub stands | [Competitive analysis](docs/competitive-analysis.md) |
| Whether Schlub can replace an agent's browser tools, and the plan approved from it | [Agent-native review](docs/agent-native-review.md), [D17](docs/decisions/D17-replacement-readiness.md) |
| Why the agent interface is being redesigned, and the plan | [Architecture review](docs/s13-architecture-review.md), [D18](docs/decisions/D18-page-interface.md), [S13b handoff](docs/s13b.md) |
| Ordered delivery and evidence required to advance | [Roadmap](docs/roadmap.md) |
| Decisions that still need evidence | [Open questions](docs/decisions.md) |

Contributors and coding agents should start with [AGENTS.md](AGENTS.md). These documents mostly describe proposed behavior. The [guide](docs/guide.md) and the [implemented interface through S3](docs/interface.md#s3-implemented-subset) describe what exists today. Every numerical product target is provisional until measured. No account, hosted service, telemetry, model download or inference key should be required for the browser.

Please keep real credentials, browsing data, recordings and private URLs out of public issues. See the [reporting policy](SECURITY.md).

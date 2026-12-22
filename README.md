# Schlub

A Linux-native web browser for AI agents. Written in Rust, powered by Chromium, self-hosted under the [MIT license](LICENSE).

**Early development.** Stage S1 works. `schlub run --json` runs one bounded job in a fresh, sandboxed, disposable Chromium and returns one JSON result. Its measurements are in the [S1 evidence](evidence/s1/README.md). There is no release, package, MCP server or stable API yet. Build it from source with the [guide](docs/guide.md), and see [project status](STATUS.md) before starting work.

A good browser turn should let an agent ask “Which size options are available?”, select one, and learn what changed. The browser can handle scrolling, synchronization, target validation and checking the selection. The agent decides which size to choose. A user retains control of identity, secrets and consequential decisions.

## Design record

| To understand | Read |
| --- | --- |
| Product goals, boundaries and examples | [Vision](docs/vision.md) |
| Alternatives, prior art and sources | [Research](docs/research.md) |
| Process model, state, scheduling and recovery | [Architecture](docs/architecture.md) |
| Dependencies, packaging, integrations and tradeoffs | [Technology](docs/technology.md) |
| Proposed CLI, MCP and API contract | [Agent interface](docs/interface.md) |
| Trust boundaries, human control and limitations | [Security](docs/security.md) |
| Capture, inspection, comparisons and recording | [Visual workflows](docs/visual.md) |
| Cost, success and performance experiments | [Benchmarks](docs/benchmarks.md) |
| Correctness, compatibility and releases | [Validation](docs/validation.md) |
| Build, run and test the current stage | [Guide](docs/guide.md) |
| Ordered delivery and evidence required to advance | [Roadmap](docs/roadmap.md) |
| Decisions that still need evidence | [Open questions](docs/decisions.md) |

Contributors and coding agents should start with [AGENTS.md](AGENTS.md). These documents mostly describe proposed behavior. The [guide](docs/guide.md) and the [S1 interface subset](docs/interface.md#s1-implemented-subset) describe what exists today. Every numerical product target is provisional until measured. No account, hosted service, telemetry, model download or inference key should be required for the browser.

Please keep real credentials, browsing data, recordings and private URLs out of public issues. See the [reporting policy](SECURITY.md).

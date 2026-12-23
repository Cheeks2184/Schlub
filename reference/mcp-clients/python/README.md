# Python MCP client check

An independent client check of Schlub's MCP server (`schlub mcp`), written with the official Python SDK, [`mcp`](https://pypi.org/project/mcp/). It is a test harness, not part of the Rust build. It exercises the server only through the public MCP protocol and the fixture's admin ledger.

## Pinned versions

| Component | Version | Where it is pinned |
| --- | --- | --- |
| `mcp` (official Python SDK) | **2.4.0** (exact) | `pyproject.toml`, resolved in `uv.lock`. The latest release on PyPI when this was written (2026-12-22). |
| Python | `>=3.11` (run on CPython 3.12.3) | `pyproject.toml` `requires-python` |
| uv | 0.12.10 | used to lock and run |

Protocol negotiated by this SDK against Schlub: **2026-07-28** (the modern protocol, through `server/discover`). The SDK's default `mode="auto"` probes `server/discover` first. The summary's `protocolVersion` field records what was negotiated on each run.

## Run

From the repository root:

```bash
uv run reference/mcp-clients/python/client.py [SCHLUB_BIN] [FIXTURE_BIN]
```

- The arguments are optional. The defaults are `target/release/schlub` and `target/release/schlub-fixture`, relative to the repository root. The check does not build Schlub. Build the binaries first, or pass their paths.
- uv finds the project from the script's own directory, so the command above works from the repository root with no extra flags. `uv run --project reference/mcp-clients/python ...` is an equivalent form.
- `uv.lock` pins the full dependency tree. The virtual environment is `reference/mcp-clients/python/.venv` and is git-ignored.

Output is one JSON summary line on stdout. Diagnostics go to stderr. Exit status: `0` if every assertion passed, `1` if any failed or the run errored, `2` for a usage error.

## What each run checks

One `schlub-fixture` and one `schlub mcp --allow-origin <allowed>` process are started per run. The fixture's stdin is held open and closed at the end, which makes it exit. The browser is only ever pointed at the allowed origin. The admin origin is read only for the ledger.

1. **Discovery.** The SDK negotiates a protocol version. The tool list must be exactly the eight `schlub_*` tools, each with `inputSchema.type == "object"`. `schlub_describe({})` must return `ok`.
2. **Task.** `schlub_batch` navigates to `/form?v=default`, fills **City** with `Lisbon`, clicks **Save**, waits for the **Saved** heading, and observes the page text. The outcome must be `ok: true`, `effect: "verified"`, and its text must contain `City saved: Lisbon`. The fixture's `GET /state` must list `Lisbon` in `writes`.
3. **Cancellation.** `schlub_wait` is called with `id: "cancel-me"` on a heading that never appears. The client abandons the call after 500 ms, which makes the SDK send `notifications/cancelled`. The check then polls `schlub_request {kind: "status", requestId: "cancel-me"}` until the request is `done`. The receipt must have `error: "cancelled"`, `effect: "none"`, `ok: false` and `op: "wait"`. Assertions: the status call returns within 1 s, `done` is reached within 5 s of the cancel, and `cancelRequested` is `true` while the request is still pending.

## Deviation from the original brief

The brief expected `done` on the **first** status call after the cancel. The server does not guarantee that. On the first call it returns `state: "pending"` with `cancelRequested: true`. `docs/interface.md` lists `pending` as a valid status for `request`, and `src/ledger.rs` keeps the entry pending until the runner calls `finish`. In the measured runs the runner finished about 50 ms after the cancel. So the check polls for `done` and records the first observed state in `cancel.firstStatusState`. A strict "first call must be `done`" variant fails on every run. Decide whether that variant is the contract before tightening it.

## Other limits

- The SDK does not expose the wire, so the "no response to a cancelled call" check is done only in the Node client. Here the server-side `cancelRequested: true` is the evidence that the notification arrived.
- Negative control: `client.py /nonexistent/schlub <fixture>` exits `1` with an `error` field. The fixture is not started in that case.

## Last verified

2026-12-22, linux x86_64. Google Chrome 159.0.8154.112 (stable), Schlub server `0.2.0`. The binaries were prebuilt and supplied by the requester. The source worktree was at HEAD `2082346` with uncommitted edits in `src/compat/mod.rs` and `src/engine/mod.rs`.

| Run | Result | Protocol | Task effect | Cancel first state | Done after cancel | stderr bytes |
| --- | --- | --- | --- | --- | --- | --- |
| 1 | pass, exit 0 | 2026-07-28 | verified | pending | 53.6 ms | 0 |
| 2 | pass, exit 0 | 2026-07-28 | verified | pending | 53.7 ms | 0 |
| 3 | pass, exit 0 | 2026-07-28 | verified | pending | 53.9 ms | 0 |

Plus the negative control above, which exits `1`. Its `error` field is `FileNotFoundError`.

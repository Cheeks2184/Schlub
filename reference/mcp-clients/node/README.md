# Node MCP client check

An independent client check of Schlub's MCP server (`schlub mcp`), written with the official TypeScript SDK, [`@modelcontextprotocol/sdk`](https://www.npmjs.com/package/@modelcontextprotocol/sdk). It is a test harness, not part of the Rust build. It exercises the server only through the public MCP protocol and the fixture's admin ledger.

## Pinned versions

| Component | Version | Where it is pinned |
| --- | --- | --- |
| `@modelcontextprotocol/sdk` | **1.32.3** (exact, no range) | `package.json`, resolved in `package-lock.json`. The `latest` dist-tag on npm when this was written (2026-12-22). |
| Node.js | v24.19.0 (`engines`: `>=20`) | local runtime used for the runs |
| npm | 9.2.0 | local runtime used to install |

Protocol negotiated by this SDK against Schlub: **2025-11-25**, through `initialize`. This SDK version does not speak the 2026-07-28 modern protocol. Its `LATEST_PROTOCOL_VERSION` is 2025-11-25. The Python client covers the modern path.

## Run

From the repository root:

```bash
(cd reference/mcp-clients/node && npm ci)
node reference/mcp-clients/node/client.mjs [SCHLUB_BIN] [FIXTURE_BIN]
```

- The arguments are optional. The defaults are `target/release/schlub` and `target/release/schlub-fixture`, relative to the repository root. The check does not build Schlub. Build the binaries first, or pass their paths.
- `node_modules` is in `reference/mcp-clients/node/node_modules` and is git-ignored. Run `npm ci` again after any change to `package-lock.json`.

Output is one JSON summary line on stdout. Diagnostics go to stderr. Exit status: `0` if every assertion passed, `1` if any failed or the run errored, `2` for a usage error.

## What each run checks

One `schlub-fixture` and one `schlub mcp --allow-origin <allowed>` process are started per run. The fixture's stdin is held open and closed at the end, which makes it exit. The browser is only ever pointed at the allowed origin. The admin origin is read only for the ledger.

A transport hook wraps the SDK's stdio transport and records every JSON-RPC message in and out with a timestamp. It does not change what the SDK sees. The hook supplies the negotiated protocol version and the wire evidence for cancellation. The server's stderr is piped, not inherited, so the check can assert it is empty.

1. **Discovery.** The SDK negotiates `initialize`. The tool list must be exactly the eight `schlub_*` tools, each with `inputSchema.type == "object"`. `schlub_describe({})` must return `ok`.
2. **Task.** `schlub_batch` navigates to `/form?v=default`, fills **City** with `Lisbon`, clicks **Save**, waits for the **Saved** heading, and observes the page text. The outcome must be `ok: true`, `effect: "verified"`, and its text must contain `City saved: Lisbon`. The fixture's `GET /state` must list `Lisbon` in `writes`.
3. **Cancellation.** `schlub_wait` is called with `id: "cancel-me"` on a heading that never appears. An `AbortSignal` abandons the call after 500 ms. The check then confirms, on the wire, that the SDK sent `notifications/cancelled` with the `schlub_wait` JSON-RPC id. It then polls `schlub_request {kind: "status", requestId: "cancel-me"}` until the request is `done`. The receipt must have `error: "cancelled"`, `effect: "none"`, `ok: false` and `op: "wait"`. Assertions: the status call returns within 1 s, `done` is reached within 5 s of the cancel, and `cancelRequested` is `true` while the request is still pending. After a 200 ms grace period, no response to the cancelled call may appear on the wire.

## Deviation from the original brief

The brief expected `done` on the **first** status call after the cancel. The server does not guarantee that. On the first call it returns `state: "pending"` with `cancelRequested: true`. `docs/interface.md` lists `pending` as a valid status for `request`, and `src/ledger.rs` keeps the entry pending until the runner calls `finish`. In the measured runs the runner finished about 50 ms after the cancel. So the check polls for `done` and records the first observed state in `cancel.firstStatusState`. A strict "first call must be `done`" variant fails on every run. Decide whether that variant is the contract before tightening it.

## Other limits

- The no-response check is a bounded observation. A late response that arrives after the 200 ms grace period would not be seen.
- Negative control: `client.mjs /nonexistent/schlub <fixture>` exits `1` with an `error` field. The fixture is not started in that case.

## Last verified

2026-12-22, linux x86_64. Google Chrome 159.0.8154.112 (stable), Schlub server `0.2.0`. The binaries were prebuilt and supplied by the requester. The source worktree was at HEAD `2082346` with uncommitted edits in `src/compat/mod.rs` and `src/engine/mod.rs`.

| Run | Result | Protocol | Task effect | Cancel first state | Done after cancel | stderr bytes |
| --- | --- | --- | --- | --- | --- | --- |
| 1 | pass, exit 0 | 2025-11-25 | verified | pending | 52.7 ms | 0 |
| 2 | pass, exit 0 | 2025-11-25 | verified | pending | 52.4 ms | 0 |
| 3 | pass, exit 0 | 2025-11-25 | verified | pending | 53.0 ms | 0 |

The `notifications/cancelled` notification was sent for `schlub_wait` JSON-RPC id 4. No response to it arrived. Plus the negative control above, which exits `1`.

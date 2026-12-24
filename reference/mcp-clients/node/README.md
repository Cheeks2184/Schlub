# Node MCP client check

An independent client check of Schlub's MCP server (`schlub mcp`), written with the official TypeScript SDK, [`@modelcontextprotocol/sdk`](https://www.npmjs.com/package/@modelcontextprotocol/sdk). It is a test harness, not part of the Rust build. It exercises the server only through the public MCP protocol, the fixture's admin ledger, and the `schlub cleanup` command on a private folder it creates.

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

- The arguments are optional. The defaults are `target/release/schlub` and `target/release/schlub-fixture`, relative to the repository root. The check does not build Schlub. Build the binaries first, or pass their paths. The last verification used the debug build: `cargo build --locked -p schlub -p schlub-fixture`, then `node reference/mcp-clients/node/client.mjs target/debug/schlub target/debug/schlub-fixture`.
- `node_modules` is in `reference/mcp-clients/node/node_modules` and is git-ignored. Run `npm ci` again after any change to `package-lock.json`.
- The check makes private folders named `mcp-check-XXXXXX` under the system temporary directory, passes each as that schlub process's `TMPDIR`, and removes them before it exits. It never touches any other folder.

Output is one JSON summary line on stdout. Diagnostics go to stderr. The `checks` field maps each named check (`discovery`, `task`, `cancel`, `loss`, `cleanup`) to `pass` or `fail`. A check that did not run is a failure. Exit status: `0` if every assertion passed, `1` if any failed or the run errored, `2` for a usage error.

## What each run checks

One `schlub-fixture` serves the whole run. Three `schlub mcp` processes then run, each over stdio, and each check is named after what it proves:

1. **discovery.** The SDK negotiates `initialize`. The tool list must be exactly the twelve `schlub_*` tools, each with `inputSchema.type == "object"`. `schlub_describe({})` must return `ok`.
2. **task.** `schlub_batch` navigates to `/form?v=default`, fills **City** with `Lisbon`, clicks **Save**, waits for the **Saved** heading, and observes the page text. The outcome must be `ok: true`, `effect: "verified"`, and its text must contain `City saved: Lisbon`. The fixture's `GET /state` must list `Lisbon` in `writes`.
3. **cancel.** `schlub_wait` is called with `id: "cancel-me"` on a heading that never appears. An `AbortSignal` abandons the call after 500 ms. The check then confirms, on the wire, that the SDK sent `notifications/cancelled` with the `schlub_wait` JSON-RPC id. It then polls `schlub_request {kind: "status", requestId: "cancel-me"}` until the request is `done`. The receipt must have `error: "cancelled"`, `effect: "none"`, `ok: false` and `op: "wait"`. Assertions: the status call returns within 1 s, `done` is reached within 5 s of the cancel, and `cancelRequested` is `true` while the request is still pending. After a 200 ms grace period, no response to the cancelled call may appear on the wire.
4. **loss.** This check runs in its own private `TMPDIR`. A session starts with a navigate. The client then starts `schlub_wait` on a heading that never appears (`timeoutMs: 5000`), waits until the server reports it `pending`, and sends `SIGKILL` to the schlub controller. The pid comes from the SDK's spawned child and must match the owner record the controller wrote. It must be a child of this client, and a browser must be running at the moment of the kill. Assertions:
   - The in-flight call fails with a connection error within 15 s. It must not succeed and must not hang.
   - A later call (`schlub_describe`) also fails as closed, within 15 s.
   - The controller exits, and the kill leaves exactly one data root in the folder.

   The check proves that a dead controller surfaces as a connection error to the caller, promptly, and that a dead session stays closed. It does not clean up. The folder is kept for check 5. The check also records the orphaned browser processes at 0, 50, 100, 200 and 500 ms after the kill (`loss.orphanTimeline`).
5. **cleanup.** Two parts, both under this check's name.
   - **Normal close.** A session is opened with a navigate in its own private `TMPDIR`, and its browser processes are counted. The client is then closed with `client.close()`. Within 10 s the schlub process must have exited, the folder must contain no `schlub-*` data root, and no process may still have an argument naming the folder. Before the close, at least one such process must exist, so the check cannot pass vacuously.
   - **After the loss.** `schlub cleanup` runs with `TMPDIR` set to the loss folder from check 4. It must exit `0`, print a line starting with `removed`, and leave no `schlub-*` root and no process naming that folder.

The stderr of every `schlub mcp` process must be empty. Each run also records the SDK version, the negotiated protocol, and the wire and timing evidence above in the summary.

## Deviation from the original brief

The brief expected `done` on the **first** status call after the cancel. The server does not guarantee that. On the first call it returns `state: "pending"` with `cancelRequested: true`. `docs/interface.md` lists `pending` as a valid status for `request`, and `src/ledger.rs` keeps the entry pending until the runner calls `finish`. In the measured runs the runner finished about 50 ms after the cancel. So the check polls for `done` and records the first observed state in `cancel.firstStatusState`. A strict "first call must be `done`" variant fails on every run. Decide whether that variant is the contract before tightening it.

## Other limits

- The no-response check is a bounded observation. A late response that arrives after the 200 ms grace period would not be seen.
- Negative control: `client.mjs /nonexistent/schlub <fixture>` exits `1` with an `error` field. The fixture is not started in that case.
- The orphans from the kill are not cleaned up by the loss check. In every measured run they had exited on their own by the time `schlub cleanup` ran (see the timeline above; across the runs they were 2 to 13 processes at 0 ms and 0 by 500 ms). `schlub cleanup` therefore only removed the data root, and its process-stopping path (`stopped N process(es)` with N > 0) was not exercised by this check. Rust coverage of abrupt death is in `tests/s5_lifetime.rs`; this client check did not run it.
- Error shapes differ by SDK. The in-flight call gets `McpError` with code `-32000` (`MCP error -32000: Connection closed`). A call made after the loss gets a plain `Error` with no code (`Not connected`). Both count as connection errors under the check's rule: an `McpError` with code `-32000`, or a message that says the connection closed or is not connected.

## Last verified

Final runs on 2026-12-23, linux x86_64. Google Chrome 159.0.8154.112 (stable). Schlub `0.2.0` built with `cargo build --locked -p schlub -p schlub-fixture` at HEAD `3344463` with one uncommitted doc-comment edit in `src/boundary.rs` (not part of the run). `target/debug/schlub` sha256 `16a03474…`. Node v24.19.0, `@modelcontextprotocol/sdk` 1.32.3. Each run is one `node` process; each `schlub mcp` process had stderr length 0.

| Run | Result | Protocol | Task effect | Cancel first state / done after cancel | Loss: in-flight call | Loss: later call | Cleanup: clean after close | Post-loss `schlub cleanup` | Orphans at 0 / 500 ms |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 1 | pass, exit 0 | 2025-11-25 | verified | pending / 53.4 ms | rejected in 2.7 ms, `McpError` -32000 | rejected in 2.9 ms, `Error` "Not connected" | 184.1 ms | `removed`, stopped 0 | 10 / 0 |
| 2 | pass, exit 0 | 2025-11-25 | verified | pending / 53.1 ms | rejected in 1.1 ms, `McpError` -32000 | rejected in 4.5 ms, `Error` "Not connected" | 219.2 ms | `removed`, stopped 0 | 2 / 0 |

Earlier runs on 2026-12-23 at the same binary lineage (before the orphan timeline was added) also passed all five checks. Those runs are superseded by the table above. Before this change, the checks were discovery, task and cancel, run on 2026-12-22 at HEAD `2082346`, where all three runs passed.

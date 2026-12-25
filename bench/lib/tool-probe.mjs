// What a browser tool sends a model before any call (S13 increment 2; test-only, never shipped).
//
// For each MCP tool in a job, the runner starts the server exactly as the harness will, sends
// `initialize`, `notifications/initialized` and `tools/list` (following nextCursor), and stops
// it. No tool is called, so no browser starts. The result goes into the job manifest: the
// pinned server name and version, the tool names, the compact JSON bytes of the tool list and
// of the server's instructions (the fixed per-request prefix the token split needs, see
// replacement.mjs tokenAttribution) and a hash of the list, so two jobs can show they offered
// the model the same definitions.

import { createHash } from "node:crypto";
import { McpStdioClient } from "./mcp-client.mjs";

/** Probe one MCP server. `argv` is the full command line, `env` the extra environment. */
export async function probeMcp({ argv, env = {}, cwd, name = "probe", timeoutMs = 30000 }) {
  const client = new McpStdioClient({ argv, env: { ...process.env, ...env }, name, cwd });
  client.start();
  try {
    const init = await withTimeout(client.initialize(), timeoutMs, `${name}: initialize`);
    const tools = [];
    let cursor;
    for (let page = 0; page < 20; page++) {
      const r = await withTimeout(client.request("tools/list", cursor ? { cursor } : {}, timeoutMs), timeoutMs, `${name}: tools/list`);
      if (r.error) throw new Error(`${name}: tools/list failed: ${JSON.stringify(r.error)}`);
      tools.push(...(r.result?.tools ?? []));
      cursor = r.result?.nextCursor;
      if (!cursor) break;
    }
    const json = JSON.stringify(tools);
    const instructions = typeof init?.instructions === "string" ? init.instructions : "";
    return {
      serverInfo: init?.serverInfo ?? null,
      protocolVersion: init?.protocolVersion ?? null,
      toolNames: tools.map((t) => t.name),
      toolCount: tools.length,
      toolDefinitionBytes: Buffer.byteLength(json),
      toolListSha256: createHash("sha256").update(json).digest("hex"),
      instructionsBytes: Buffer.byteLength(instructions),
    };
  } finally {
    await client.close();
  }
}

function withTimeout(p, ms, what) {
  let t;
  return Promise.race([p, new Promise((_, rej) => (t = setTimeout(() => rej(new Error(`${what} timed out after ${ms} ms`)), ms)))]).finally(() => clearTimeout(t));
}

// Per-run measurement recorder (test-only, never shipped).
//
// Every tool invocation a driver makes goes through this recorder, so the
// accounting is identical for all three tools:
//   - calls: tools/call invocations (MCP) or CLI invocations (agent-browser);
//   - requestBytes: UTF-8 bytes of the JSON arguments or of the CLI argv;
//   - responseBytes: UTF-8 bytes of the text a model reads (MCP content[].text,
//     or CLI stdout + stderr). structuredBytes is reported separately.
// Driver-level retries (for example rejecting a late banner and repeating a click)
// are counted as calls by the invocation itself and separately as `retries`.
//
// callLog holds one tuple per call: [name, status, responseBytes, elapsedMs, errorCode,
// waitedMs, effect, role]. The first four fields are the original shape. errorCode, waitedMs and
// effect are null unless the MCP result was a Schlub envelope. role is "commit", "prep" or null
// from the call's own arguments (callRoleOf in lib/measures.mjs).

import { spawn } from "node:child_process";
import { wrap } from "./cgroup.mjs";
import { callRoleOf, parseEnvelope } from "./measures.mjs";

const hr = () => Number(process.hrtime.bigint()) / 1e6;

export class Recorder {
  constructor({ runId }) {
    this.runId = runId;
    this.calls = 0;
    this.requestBytes = 0;
    this.responseBytes = 0;
    this.structuredBytes = 0;
    this.toolErrors = 0;
    this.retries = 0;
    this.firstCallAtMs = null;
    this.callLog = [];
    this.notes = [];
  }

  markStart() {
    if (this.firstCallAtMs === null) this.firstCallAtMs = hr();
  }

  /** One MCP tools/call through the given client. */
  async mcp(client, name, args, timeoutMs) {
    this.markStart();
    const r = await client.callTool(name, args, timeoutMs);
    this.calls += 1;
    this.requestBytes += r.requestBytes;
    this.responseBytes += r.responseBytes;
    this.structuredBytes += r.structuredBytes;
    if (!r.ok) this.toolErrors += 1;
    // The error code and detail.waitedMs come from Schlub's response envelope. Plain-text
    // results (Playwright) have neither; lib/measures.mjs reports that as unmeasured.
    const env = parseEnvelope(r.text);
    this.callLog.push([
      name,
      r.ok ? "ok" : r.protocolError ? "protocol_error" : "error",
      r.responseBytes,
      Math.round(r.ms),
      env.code,
      env.waitedMs,
      env.effect,
      callRoleOf(name, args),
    ]);
    return r;
  }

  /**
   * One CLI invocation, wrapped in the run slice. argv[0] is the executable.
   * Resolves with {code, stdout, stderr, ms}. A non-zero exit is a normal result
   * (the driver decides), not an exception.
   */
  async cli(argv, { env, cwd, timeoutMs = 90000 } = {}) {
    this.markStart();
    const reqBytes = Buffer.byteLength(argv.join(" "));
    const t0 = hr();
    const out = await new Promise((resolve) => {
      const full = wrap(this.runId, argv);
      const child = spawn(full[0], full.slice(1), {
        env,
        cwd,
        stdio: ["ignore", "pipe", "pipe"],
      });
      let stdout = "";
      let stderr = "";
      child.stdout.setEncoding("utf8");
      child.stderr.setEncoding("utf8");
      child.stdout.on("data", (c) => (stdout += c));
      child.stderr.on("data", (c) => (stderr += c));
      const timer = setTimeout(() => child.kill("SIGKILL"), timeoutMs);
      child.on("close", (code) => {
        clearTimeout(timer);
        resolve({ code, stdout, stderr, timedOut: false });
      });
      child.on("error", (e) => {
        clearTimeout(timer);
        resolve({ code: -1, stdout, stderr: stderr + String(e.message), timedOut: false });
      });
    });
    const ms = hr() - t0;
    const respBytes = Buffer.byteLength(out.stdout) + Buffer.byteLength(out.stderr);
    this.calls += 1;
    this.requestBytes += reqBytes;
    this.responseBytes += respBytes;
    if (out.code !== 0) this.toolErrors += 1;
    // CLI output is not a Schlub envelope, so no error code or waitedMs is recorded.
    this.callLog.push([argv.slice(1, 3).join(" "), out.code === 0 ? "ok" : `exit_${out.code}`, respBytes, Math.round(ms), null, null, null, null]);
    return { ...out, ms };
  }

  retry(reason) {
    this.retries += 1;
    this.notes.push(`retry: ${reason}`);
  }

  note(text) {
    this.notes.push(text);
  }

  /** Milliseconds since the first tool invocation of this run (null if none). */
  elapsedSinceFirstCallMs() {
    return this.firstCallAtMs === null ? null : hr() - this.firstCallAtMs;
  }
}

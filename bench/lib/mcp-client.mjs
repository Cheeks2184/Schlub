// Minimal MCP stdio client for the benchmark harness (test-only, never shipped).
//
// Newline-delimited JSON-RPC 2.0 over the child's stdin/stdout, as MCP stdio
// specifies. It is deliberately independent of every tool's own client code so
// that all three tools are measured through the same framing. Byte accounting
// is done by the caller-facing `callTool`, which reports exactly what a model
// would see: the UTF-8 bytes of every `content[].text` block, plus the size of
// `structuredContent` reported separately.

import { spawn } from "node:child_process";

const MAX_STDERR = 64 * 1024;

export class McpStdioClient {
  /**
   * @param {{argv: string[], env?: object, name: string}} opts
   *   argv is the full command line (already wrapped by systemd-run when measured).
   */
  constructor({ argv, env, name, cwd }) {
    this.name = name;
    this.argv = argv;
    this.env = env;
    this.cwd = cwd;
    this.nextId = 1;
    this.pending = new Map();
    this.stderr = "";
    this.closed = false;
    this.exitInfo = null;
    this.buf = "";
  }

  start() {
    const [cmd, ...args] = this.argv;
    this.child = spawn(cmd, args, {
      stdio: ["pipe", "pipe", "pipe"],
      env: this.env,
      cwd: this.cwd,
    });
    this.child.stdout.setEncoding("utf8");
    this.child.stdout.on("data", (chunk) => this.onData(chunk));
    this.child.stderr.setEncoding("utf8");
    this.child.stderr.on("data", (chunk) => {
      if (this.stderr.length < MAX_STDERR) this.stderr += chunk.slice(0, MAX_STDERR - this.stderr.length);
    });
    this.child.on("exit", (code, signal) => {
      this.exitInfo = { code, signal };
      this.closed = true;
      for (const [, p] of this.pending) p.reject(new Error(`${this.name} exited (${code ?? signal}) with a call pending`));
      this.pending.clear();
    });
    this.child.on("error", (err) => {
      this.closed = true;
      for (const [, p] of this.pending) p.reject(err);
      this.pending.clear();
    });
    return this;
  }

  onData(chunk) {
    this.buf += chunk;
    let nl;
    while ((nl = this.buf.indexOf("\n")) >= 0) {
      const line = this.buf.slice(0, nl).replace(/\r$/, "");
      this.buf = this.buf.slice(nl + 1);
      if (!line.trim()) continue;
      let msg;
      try {
        msg = JSON.parse(line);
      } catch {
        // Non-JSON stdout is a protocol violation by the server. Record it as a
        // pending-call failure rather than silently skipping it.
        this.stdoutViolation = (this.stdoutViolation || "") + line.slice(0, 200) + "\n";
        continue;
      }
      if (msg.id !== undefined && (msg.result !== undefined || msg.error !== undefined) && this.pending.has(msg.id)) {
        const p = this.pending.get(msg.id);
        this.pending.delete(msg.id);
        p.resolve(msg);
      } else if (msg.method === "ping" && msg.id !== undefined) {
        this.send({ jsonrpc: "2.0", id: msg.id, result: {} });
      }
      // Other server notifications (logging, progress) are ignored by design.
    }
  }

  send(obj) {
    this.child.stdin.write(JSON.stringify(obj) + "\n");
  }

  /** JSON-RPC request. Resolves with the full response object (result or error). */
  request(method, params, timeoutMs = 60000) {
    const id = this.nextId++;
    return new Promise((resolve, reject) => {
      if (this.closed) return reject(new Error(`${this.name} is not running`));
      const timer = setTimeout(() => {
        this.pending.delete(id);
        reject(new Error(`${this.name} ${method} timed out after ${timeoutMs} ms`));
      }, timeoutMs);
      this.pending.set(id, {
        resolve: (m) => {
          clearTimeout(timer);
          resolve(m);
        },
        reject: (e) => {
          clearTimeout(timer);
          reject(e);
        },
      });
      this.send({ jsonrpc: "2.0", id, method, params });
    });
  }

  notify(method, params) {
    this.send({ jsonrpc: "2.0", method, ...(params === undefined ? {} : { params }) });
  }

  /** MCP initialize handshake. Returns { response, serverInfo, protocolVersion }. */
  async initialize(protocolVersion = "2025-06-18") {
    const r = await this.request(
      "initialize",
      {
        protocolVersion,
        capabilities: {},
        clientInfo: { name: "schlub-bench-controller", version: "1" },
      },
      60000,
    );
    if (r.error) throw new Error(`${this.name} initialize failed: ${JSON.stringify(r.error)}`);
    this.notify("notifications/initialized");
    return r.result;
  }

  async listTools() {
    const r = await this.request("tools/list", {}, 30000);
    if (r.error) throw new Error(`${this.name} tools/list failed: ${JSON.stringify(r.error)}`);
    return r.result;
  }

  /**
   * tools/call with byte accounting.
   * Returns { ok, isError, text, structured, requestBytes, responseBytes, structuredBytes, ms, raw }.
   * `text` is the concatenation of every content[].text block (what a model reads).
   * Non-text content (images) is counted separately as `otherContentBytes` and is
   * not included in responseBytes because it is not text the controller tests read.
   */
  async callTool(name, args, timeoutMs = 90000) {
    const argsJson = JSON.stringify(args ?? {});
    const t0 = process.hrtime.bigint();
    const r = await this.request("tools/call", { name, arguments: args ?? {} }, timeoutMs);
    const ms = Number(process.hrtime.bigint() - t0) / 1e6;
    if (r.error) {
      // Protocol-level error (not a tool failure). Keep it visible as a failure.
      const text = JSON.stringify(r.error);
      return {
        ok: false,
        protocolError: true,
        isError: true,
        text,
        structured: null,
        requestBytes: Buffer.byteLength(argsJson),
        responseBytes: Buffer.byteLength(text),
        structuredBytes: 0,
        otherContentBytes: 0,
        ms,
        raw: r,
      };
    }
    const res = r.result ?? {};
    const content = Array.isArray(res.content) ? res.content : [];
    let text = "";
    let other = 0;
    for (const c of content) {
      if (c && c.type === "text" && typeof c.text === "string") text += c.text;
      else other += Buffer.byteLength(JSON.stringify(c));
    }
    const responseBytes = Buffer.byteLength(text);
    const structured = res.structuredContent ?? null;
    const structuredBytes = structured === null ? 0 : Buffer.byteLength(JSON.stringify(structured));
    return {
      ok: !res.isError,
      protocolError: false,
      isError: !!res.isError,
      text,
      structured,
      requestBytes: Buffer.byteLength(argsJson),
      responseBytes,
      structuredBytes,
      otherContentBytes: other,
      ms,
      raw: res,
    };
  }

  /** Close stdin, wait briefly for a clean exit, then kill. Returns exit info. */
  async close(graceMs = 3000) {
    if (!this.child || this.closed) return this.exitInfo;
    try {
      this.child.stdin.end();
    } catch {
      // stdin may already be gone if the child exited.
    }
    const exited = await new Promise((resolve) => {
      const t = setTimeout(() => resolve(false), graceMs);
      this.child.once("exit", () => {
        clearTimeout(t);
        resolve(true);
      });
    });
    if (!exited) this.child.kill("SIGKILL");
    return { ...(this.exitInfo || {}), graceful: exited };
  }
}

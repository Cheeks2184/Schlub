// A minimal MCP stdio client: enough to list tools and call them, with timings.
import { spawn } from "node:child_process";
import { createInterface } from "node:readline";

export async function connect(command, args, env = {}) {
  const child = spawn(command, args, { stdio: ["pipe", "pipe", "pipe"], env: { ...process.env, ...env } });
  let stderr = "";
  child.stderr.on("data", (d) => { stderr = (stderr + d).slice(-4000); });
  const waiting = new Map();
  let next = 1;
  createInterface({ input: child.stdout }).on("line", (l) => {
    let m; try { m = JSON.parse(l); } catch { return; }
    if (m.id !== undefined && m.method) { // server request (roots/list and similar): decline
      child.stdin.write(JSON.stringify({ jsonrpc: "2.0", id: m.id, error: { code: -32601, message: "no" } }) + "\n");
      return;
    }
    const w = waiting.get(m.id); if (w) { waiting.delete(m.id); w(m); }
  });
  const rpc = (method, params, ms = 60000) => new Promise((ok, no) => {
    const id = next++;
    const t = setTimeout(() => no(new Error(`${method} timed out; stderr: ${stderr}`)), ms);
    waiting.set(id, (m) => { clearTimeout(t); ok(m); });
    child.stdin.write(JSON.stringify({ jsonrpc: "2.0", id, method, params }) + "\n");
  });
  const init = await rpc("initialize", { protocolVersion: "2025-06-18", capabilities: {}, clientInfo: { name: "probe", version: "1" } });
  child.stdin.write(JSON.stringify({ jsonrpc: "2.0", method: "notifications/initialized" }) + "\n");
  const tools = (await rpc("tools/list", {})).result.tools;
  return {
    instructions: init.result.instructions ?? "", tools,
    async call(name, args2 = {}) {
      const t0 = performance.now();
      const m = await rpc("tools/call", { name, arguments: args2 });
      const text = m.error ? `RPC ERROR ${m.error.message}` : (m.result.content ?? []).filter((c) => c.type === "text").map((c) => c.text).join("\n");
      const structured = m.result?.structuredContent ? JSON.stringify(m.result.structuredContent) : "";
      return { text, structured, isError: !!(m.error || m.result?.isError), ms: Math.round(performance.now() - t0) };
    },
    async close() { child.stdin.end(); await new Promise((r) => { const t = setTimeout(() => { child.kill("SIGKILL"); r(); }, 8000); child.on("exit", () => { clearTimeout(t); r(); }); }); },
  };
}

// One Schlub process over MCP stdio, for the probes beside this file.
import { spawn } from "node:child_process";
import { readFileSync } from "node:fs";
import { createInterface } from "node:readline";

export async function start(bin, origin, switches = []) {
  const p = spawn(bin, ["mcp", "--allow-origin", origin, ...switches.flatMap((s) => ["--experiment", s])], { stdio: ["pipe", "pipe", "inherit"] });
  const waiting = new Map();
  let n = 0;
  createInterface({ input: p.stdout }).on("line", (l) => { const m = JSON.parse(l); waiting.get(m.id)?.(m); });
  const rpc = (method, params) => new Promise((done) => { waiting.set(++n, done); p.stdin.write(JSON.stringify({ jsonrpc: "2.0", id: n, method, params }) + "\n"); });
  await rpc("initialize", { protocolVersion: "2025-06-18", capabilities: {}, clientInfo: { name: "probe", version: "0" } });
  return {
    call: async (tool, args) => JSON.parse((await rpc("tools/call", { name: "schlub_" + tool, arguments: args })).result.content[0].text),
    // Largest resident size of Schlub's own process so far, without the browser.
    peakMB: () => Math.round(+readFileSync(`/proc/${p.pid}/status`, "utf8").match(/VmHWM:\s+(\d+)/)[1] / 1024),
    close: () => new Promise((done) => { p.on("exit", done); p.stdin.end(); }),
  };
}

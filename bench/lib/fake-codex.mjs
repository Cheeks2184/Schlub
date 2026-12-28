#!/usr/bin/env node
// A stand-in for the `codex` CLI (S13 increment 2; test-only, never shipped). It makes no model
// request. Use it as BENCH_CODEX=bench/lib/fake-codex.mjs with agent/run.mjs --harness codex.
//
// It reads the config.toml the harness wrote into $CODEX_HOME (agent/harnesses.mjs
// codexConfig) and checks the parts the benchmark relies on: one MCP server named `browser`,
// approvals off, web search off, every feature in CODEX_FEATURES_OFF set to false and the base
// prompt in developer_instructions. A config that breaks any of these exits non-zero, as the
// real CLI's --strict-config would on an unknown key, so the run is recorded invalid.
//
// Default: it prints the minimal `codex exec --json` stream (thread, turn, a final message,
// turn.completed with zero usage). BENCH_STANDIN_DRIVE=1: it drives the configured MCP server
// (lib/standin.mjs) and prints each call as an mcp_tool_call item, as Codex does. Usage is
// synthetic. It always reports failure: it never performs the task. BENCH_STANDIN_DRIVE=script: the
// calls and the final message come from the session scripted for this prompt (lib/standin.mjs).

import { readFileSync } from "node:fs";
import { join } from "node:path";
import { driveMcp, scriptedSession, taskUrl, STANDIN_FINAL } from "./standin.mjs";
import { CODEX_FEATURES_OFF, parseCodexConfig as parseConfig } from "../agent/harnesses.mjs";

const argv = process.argv.slice(2);
if (argv.includes("--version")) {
  console.log("codex-cli 0.0.0 (fake-codex, harness smoke only)");
  process.exit(0);
}
const out = (o) => process.stdout.write(JSON.stringify(o) + "\n");
const fail = (msg) => {
  process.stderr.write(`fake-codex: ${msg}\n`);
  process.exit(2);
};

const home = process.env.CODEX_HOME;
if (!home) fail("CODEX_HOME is not set: the harness must isolate every run");
let cfg;
try {
  cfg = parseConfig(readFileSync(join(home, "config.toml"), "utf8"));
} catch (e) {
  fail(`config.toml: ${e.message}`);
}
if (!argv.includes("--strict-config")) fail("the harness must pass --strict-config");
if (cfg.approval_policy !== "never") fail("approval_policy must be never");
// With approvals off, the browser server's tools must be approved in advance, or every call is
// refused (the first pilot probe, 2026-12-26).
if (cfg.mcp_servers?.browser && cfg.mcp_servers.browser.default_tools_approval_mode !== "approve") fail("mcp_servers.browser.default_tools_approval_mode must be approve");
if (cfg.web_search !== "disabled") fail("web_search must be disabled");
if (typeof cfg.developer_instructions !== "string" || !cfg.developer_instructions.includes("RESULT:")) fail("developer_instructions must hold the base prompt");
for (const f of CODEX_FEATURES_OFF) if (cfg.features?.[f] !== false) fail(`feature ${f} must be false`);
const servers = Object.keys(cfg.mcp_servers ?? {});
if (servers.length > 1 || (servers.length === 1 && servers[0] !== "browser")) fail(`exactly one MCP server named browser expected, got ${servers.join(", ")}`);

const usage = { input_tokens: 0, cached_input_tokens: 0, output_tokens: 0, reasoning_output_tokens: 0 };
out({ type: "thread.started", thread_id: "standin" });
out({ type: "turn.started" });
let final = STANDIN_FINAL;
if (["1", "script"].includes(process.env.BENCH_STANDIN_DRIVE)) {
  const server = cfg.mcp_servers?.browser;
  if (!server) fail("drive mode needs an MCP server (CLI arms are not driven on Codex)");
  try {
    const prompt = argv[argv.length - 1];
    const session = scriptedSession(prompt);
    final = session?.final ?? final;
    const k = session?.tokens ?? 1;
    const run = await driveMcp({ argv: [server.command, ...(server.args ?? [])], env: server.env ?? {}, url: taskUrl(prompt), session });
    // The layout codex-cli 0.180.0 emits for a code-mode model (seen in the pilot probe): one
    // exec cell (`tool_call`) that starts, the browser calls it makes, each started and then
    // completed, and the cell's completion.
    out({ type: "item.started", item: { id: "cell_0", type: "tool_call", tool: "exec" } });
    run.steps.forEach((s, i) => {
      const item = { id: `item_${i}`, type: "mcp_tool_call", server: "browser", tool: s.name, arguments: s.args };
      out({ type: "item.started", item: { ...item, result: null, error: null, status: "in_progress" } });
      out({
        type: "item.completed",
        item: { ...item, result: { content: [{ type: "text", text: s.text }], is_error: s.isError }, status: s.isError ? "failed" : "completed" },
      });
    });
    out({ type: "item.completed", item: { id: "cell_0", type: "tool_call", tool: "exec" } });
    Object.assign(usage, { input_tokens: 8000 * run.steps.length * k, cached_input_tokens: 4000 * run.steps.length * k, output_tokens: 40 * k });
  } catch (e) {
    fail(`stand-in drive failed: ${e.stack ?? e}`);
  }
}
out({ type: "item.completed", item: { id: "item_final", type: "agent_message", text: final } });
out({ type: "turn.completed", usage, standin: true });

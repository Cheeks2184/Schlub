#!/usr/bin/env node
// A stand-in for the `claude` CLI (test-only, never shipped). It makes no model request.
//
// Default: it never touches the browser. It prints a minimal, well-formed stream-json
// transcript for the tool set it was given, then a final result that reports failure. Used by
// the harness smoke (`BENCH_CLAUDE=bench/lib/fake-claude.mjs`, bench/README.md#harness-smoke)
// to exercise the agent jobs end to end (suites, resume, experiment arms, compare, publish)
// without model usage. Every run it drives is graded as a failure, because nothing is written.
//
// BENCH_STANDIN_DRIVE=1 (S13): it drives the real tool instead (lib/standin.mjs). It reads the
// MCP config the harness wrote (--mcp-config), starts that server, lists its tools for the
// init event, opens the task's address and reads the page, and prints those calls and results
// as Claude Code would. For the CLI arm (--tools Bash) it runs agent-browser through a shell.
// Usage figures are synthetic. It still reports failure: it never performs the task.
//
// BENCH_STANDIN_DRIVE=script: the same, but the calls and the final message come from the session
// scripted for this prompt (lib/standin.mjs), which may do the task, rightly or wrongly.

import { readFileSync } from "node:fs";
import { driveMcp, driveCli, scriptedSession, taskUrl, STANDIN_FINAL } from "./standin.mjs";

const argv = process.argv.slice(2);
const at = (flag) => {
  const i = argv.indexOf(flag);
  return i >= 0 ? argv[i + 1] : null;
};
if (argv.includes("--version")) {
  console.log("0.0.0 (fake-claude, harness smoke only)");
  process.exit(0);
}
// The job's billing preflight (agent/usage.mjs claudeAuth): a stand-in makes no model request
// and needs no login, and says so.
if (argv[0] === "auth" && argv[1] === "status") {
  console.log(JSON.stringify({ loggedIn: false, standIn: true }));
  process.exit(0);
}
const builtin = at("--tools") ?? "";
const out = (o) => process.stdout.write(JSON.stringify(o) + "\n");

async function drive() {
  // The prompt is the last argument (agent/harnesses.mjs).
  const prompt = argv[argv.length - 1];
  const url = taskUrl(prompt);
  const session = scriptedSession(prompt);
  const final = session?.final ?? STANDIN_FINAL;
  const k = session?.tokens ?? 1;
  const usage = (n) => ({ input_tokens: 10 * n * k, cache_creation_input_tokens: 4000 * k, cache_read_input_tokens: 4000 * (n - 1) * k, output_tokens: 20 * k });
  let run;
  if (builtin === "Bash") run = await driveCli({ url, session });
  else {
    const cfg = JSON.parse(readFileSync(at("--mcp-config"), "utf8"));
    const [name, spec] = Object.entries(cfg.mcpServers)[0];
    run = await driveMcp({ argv: [spec.command, ...(spec.args ?? [])], env: spec.env ?? {}, url, session });
    run.toolNames = run.toolNames.map((t) => `mcp__${name}__${t}`);
  }
  const tools = builtin === "Bash" ? ["Bash"] : run.toolNames;
  out({ type: "system", subtype: "init", tools, model: at("--model"), standin: true });
  run.steps.forEach((s, i) => {
    const id = `toolu_standin_${i}`;
    const name = builtin === "Bash" ? "Bash" : tools.find((t) => t.endsWith(`__${s.name}`));
    out({ type: "assistant", message: { id: `msg_standin_${i}`, usage: usage(i + 1), content: [{ type: "tool_use", id, name, input: s.args }] } });
    out({ type: "user", message: { content: [{ type: "tool_result", tool_use_id: id, is_error: s.isError, content: [{ type: "text", text: s.text }] }] } });
  });
  const n = run.steps.length + 1;
  out({ type: "assistant", message: { id: `msg_standin_${n}`, usage: usage(n), content: [{ type: "text", text: final }] } });
  const total = Array.from({ length: n }, (_, i) => usage(i + 1));
  out({
    type: "result",
    subtype: "success",
    result: final,
    usage: {
      input_tokens: total.reduce((s, u) => s + u.input_tokens, 0),
      cache_creation_input_tokens: total.reduce((s, u) => s + u.cache_creation_input_tokens, 0),
      cache_read_input_tokens: total.reduce((s, u) => s + u.cache_read_input_tokens, 0),
      output_tokens: total.reduce((s, u) => s + u.output_tokens, 0),
    },
    total_cost_usd: 0,
    num_turns: n,
    duration_ms: 1,
    duration_api_ms: 0,
    standin: true,
  });
}

if (["1", "script"].includes(process.env.BENCH_STANDIN_DRIVE)) {
  drive().catch((e) => {
    process.stderr.write(`fake-claude stand-in failed: ${e.stack ?? e}\n`);
    process.exit(1);
  });
} else {
  const tools = builtin === "Bash" ? ["Bash"] : ["mcp__browser__schlub_observe"];
  out({ type: "system", subtype: "init", tools, model: at("--model") });
  out({ type: "assistant", message: { id: "msg_fake_1", content: [{ type: "text", text: "Harness smoke: no model was called.\nRESULT: failed" }] } });
  out({
    type: "result",
    subtype: "success",
    result: "Harness smoke: no model was called.\nRESULT: failed",
    usage: { input_tokens: 0, cache_creation_input_tokens: 0, cache_read_input_tokens: 0, output_tokens: 0 },
    total_cost_usd: 0,
    num_turns: 1,
    duration_ms: 1,
    duration_api_ms: 0,
  });
}

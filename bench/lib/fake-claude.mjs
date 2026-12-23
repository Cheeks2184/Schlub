#!/usr/bin/env node
// A stand-in for the `claude` CLI (test-only, never shipped). It makes no model request and
// never touches the browser: it prints a minimal, well-formed stream-json transcript for the
// tool set it was given, then a final result that reports failure. Used by the harness smoke
// (`BENCH_CLAUDE=bench/lib/fake-claude.mjs`, bench/README.md#harness-smoke) to exercise the agent
// jobs end to end (suites, resume, experiment arms, compare, publish) without model usage.
// Every run it drives is graded as a failure, because nothing is written; that is expected.

const argv = process.argv.slice(2);
const at = (flag) => {
  const i = argv.indexOf(flag);
  return i >= 0 ? argv[i + 1] : null;
};
if (argv.includes("--version")) {
  console.log("0.0.0 (fake-claude, harness smoke only)");
  process.exit(0);
}
const builtin = at("--tools") ?? "";
const tools = builtin === "Bash" ? ["Bash"] : ["mcp__browser__schlub_observe"];
const out = (o) => process.stdout.write(JSON.stringify(o) + "\n");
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

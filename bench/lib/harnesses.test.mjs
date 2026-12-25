// Tests for the S13 harness code: the Codex configuration and transcript reader, the offline
// configuration check's readers, the stand-in plans and the optimum-use table. No model, no
// browser and no codex binary: each reader gets a synthetic input of the shape observed with
// codex-cli 0.180.0 (docs/benchmarks.md#codex-harness).

import test from "node:test";
import assert from "node:assert/strict";
import { mkdtempSync, rmSync } from "node:fs";
import { join } from "node:path";
import { tmpdir } from "node:os";
import { codexConfig, parseCodexConfig, parseCodex, CODEX_FEATURES_OFF, HARNESSES } from "../agent/harnesses.mjs";
import { readPromptInput, promptProblems } from "../agent/codex-check.mjs";
import { planFor, selectedPageId, taskUrl } from "./standin.mjs";
import { tokenAttribution } from "./replacement.mjs";
import { TASKS, VISIBLE_TASKS, optimumUsesOf, taskById } from "../tasks.mjs";

const PROMPT = 'Line one with "quotes" and a back\\slash.\nEnd with RESULT: done or RESULT: failed.';

test("the Codex config round-trips and turns every extra off", () => {
  const text = codexConfig({ model: "gpt-6.3-astra", systemPrompt: PROMPT, server: { command: "/opt/x", args: ["mcp", "--allow", "http://127.0.0.1:1"], env: { A: "1" } }, sandbox: "read-only" });
  const c = parseCodexConfig(text);
  assert.equal(c.model, "gpt-6.3-astra");
  assert.equal(c.approval_policy, "never");
  assert.equal(c.web_search, "disabled");
  assert.equal(c.developer_instructions, PROMPT);
  for (const f of CODEX_FEATURES_OFF) assert.equal(c.features[f], false, f);
  assert.equal(c.agents.enabled, false);
  assert.deepEqual(Object.keys(c.mcp_servers), ["browser"]);
  assert.deepEqual(c.mcp_servers.browser.args, ["mcp", "--allow", "http://127.0.0.1:1"]);
  assert.deepEqual(c.mcp_servers.browser.env, { A: "1" });
  // A CLI arm: no MCP server at all.
  assert.equal(parseCodexConfig(codexConfig({ model: "m", systemPrompt: PROMPT, server: null, sandbox: "read-only" })).mcp_servers, undefined);
});

test("Codex JSONL becomes the same calls and usage, with unknown items counted", () => {
  const ok = JSON.stringify({ v: 1, ok: true, effect: "none", data: {} });
  const refused = JSON.stringify({ v: 1, ok: false, error: { code: "target_not_found", detail: { reason: "no match" } } });
  const lines = [
    { type: "thread.started", thread_id: "t" },
    { type: "turn.started" },
    { type: "item.completed", item: { id: "1", type: "mcp_tool_call", server: "browser", tool: "schlub_observe", arguments: '{"view":"semantic"}', result: { content: [{ type: "text", text: ok }] }, status: "completed" } },
    // The same item again (Codex can repeat a completed item): counted once.
    { type: "item.completed", item: { id: "1", type: "mcp_tool_call", server: "browser", tool: "schlub_observe", arguments: "{}", result: null, status: "completed" } },
    { type: "item.completed", item: { id: "2", type: "mcp_tool_call", server: "browser", tool: "schlub_act", arguments: {}, result: { content: [{ type: "text", text: refused }] }, status: "completed" } },
    { type: "item.completed", item: { id: "3", type: "command_execution", command: "curl -s http://x", aggregated_output: "", exit_code: 7, status: "failed" } },
    { type: "item.completed", item: { id: "4", type: "collab_tool_call" } },
    { type: "item.completed", item: { id: "5", type: "agent_message", text: "RESULT: failed" } },
    { type: "turn.completed", usage: { input_tokens: 9000, cached_input_tokens: 6000, output_tokens: 120, reasoning_output_tokens: 80 } },
  ].map((o) => JSON.stringify(o));
  const p = parseCodex(["not json", ...lines]);
  assert.equal(p.started, true);
  assert.deepEqual(p.calls.map((c) => c.tool), ["schlub_observe", "schlub_act", "shell"]);
  assert.deepEqual(p.calls[0].args, { view: "semantic" });
  assert.equal(p.calls[1].isError, true);
  assert.equal(p.calls[1].code, "target_not_found");
  assert.equal(p.calls[1].reason, "no match");
  assert.equal(p.calls[2].isError, true);
  assert.equal(p.unknownItems, 1);
  assert.deepEqual(p.unknownItemTypes, ["collab_tool_call"]);
  assert.equal(p.metrics.inputTokens, 3000);
  assert.equal(p.metrics.cacheReadTokens, 6000);
  assert.equal(p.metrics.totalInputTokens, 9000);
  assert.equal(p.metrics.modelRequests, null);
  assert.equal(p.metrics.finalText, "RESULT: failed");
  // No request count: the token split is not made, and the reason says why.
  const t = tokenAttribution(p.usage, { toolDefinitionBytes: 4000 });
  assert.equal(t.method, "unmeasured");
  assert.match(t.reason, /per turn/);
  assert.equal(t.reported.input, 9000);
  assert.equal(t.toolDefinitionsFloor, 1000);
});

test("a Codex run is invalid when a call goes to another MCP server or no thread starts", () => {
  const call = (server) => JSON.stringify({ type: "item.completed", item: { id: server, type: "mcp_tool_call", server, tool: "x", arguments: {}, result: null, status: "completed" } });
  const started = JSON.stringify({ type: "thread.started" });
  assert.equal(HARNESSES.codex.parse([started, call("browser")]).valid, true);
  const foreign = HARNESSES.codex.parse([started, call("other")]);
  assert.equal(foreign.valid, false);
  assert.match(foreign.invalidReason, /other/);
  assert.match(HARNESSES.codex.parse([call("browser")]).invalidReason, /did not start/);
});

test("a CLI arm on Codex is refused without an explicit sandbox mode", async () => {
  const work = mkdtempSync(join(tmpdir(), "sbench-test-"));
  try {
    await assert.rejects(
      HARNESSES.codex.prepare({ tool: { mcp: () => ({}) }, toolId: "agent-browser", fx: {}, work, a: { model: "m" }, systemPrompt: PROMPT, prompt: "p", cfg: { codexSandbox: null, codexHomeRoot: work } }),
      /BENCH_CODEX_SANDBOX/,
    );
  } finally {
    rmSync(work, { recursive: true, force: true });
  }
});

/** A prompt-input rendering of the observed shape. */
function rendering({ base = PROMPT, skillRoot = "/h/codex/skills/.system", deferred = ["mcp__browser", "message_user"], collaboration = false } = {}) {
  const tools = [
    { type: "namespace", name: "functions", tools: [{ name: "exec" }, { name: "wait" }] },
    { type: "namespace", name: "clock", tools: [{ name: "sleep" }] },
  ];
  if (collaboration) tools.push({ type: "namespace", name: "collaboration", tools: [{ name: "spawn_agent" }] });
  return [
    { type: "additional_tools", role: "developer", tools },
    { type: "message", role: "developer", content: [{ type: "input_text", text: "You are Codex." }] },
    {
      type: "message",
      role: "developer",
      content: [
        { type: "input_text", text: base },
        { type: "input_text", text: `<skills_instructions>\n## Skills\n### Skill roots\n- \`r0\` = \`${skillRoot}\`\n### Available skills\n- imagegen: (file: r0/imagegen/SKILL.md)\n</skills_instructions>` },
        { type: "input_text", text: `<tools>\nDeferred tool namespaces:\n${deferred.map((d) => `- ${d}: about it`).join("\n")}\n</tools>` },
      ],
    },
    { type: "message", role: "user", content: [{ type: "input_text", text: "Configuration check." }] },
  ];
}

test("the prompt check reads Codex's rendering and refuses leaks", () => {
  const r = readPromptInput(rendering());
  assert.deepEqual(r.namespaces, { functions: ["exec", "wait"], clock: ["sleep"] });
  assert.deepEqual(r.deferred, ["mcp__browser", "message_user"]);
  assert.deepEqual(r.skills, ["imagegen"]);
  assert.deepEqual(r.skillRoots, ["/h/codex/skills/.system"]);
  assert.ok(r.toolDefinitionBytes > 0);
  assert.deepEqual(promptProblems(r, { systemPrompt: PROMPT, codexHome: "/h/codex" }), []);
  const bad = readPromptInput(rendering({ base: "something else", skillRoot: "/home/you/.agents/skills", deferred: ["mcp__browser", "mcp__other"], collaboration: true }));
  const problems = promptProblems(bad, { systemPrompt: PROMPT, codexHome: "/h/codex" });
  assert.equal(problems.length, 4, problems.join("\n"));
  assert.ok(problems.some((p) => /developer_instructions/.test(p)));
  assert.ok(problems.some((p) => /mcp__other/.test(p)));
  assert.ok(problems.some((p) => /sub-agent/.test(p)));
  assert.ok(problems.some((p) => /outside the run's CODEX_HOME/.test(p)));
  assert.throws(() => readPromptInput({}), /not a JSON list/);
});

test("the stand-in plans open the task page and read it with each tool's own calls", () => {
  const url = taskUrl("Open http://127.0.0.1:4000/s3/dupes?seed=1. Then edit Gamma.");
  assert.equal(url, "http://127.0.0.1:4000/s3/dupes?seed=1");
  assert.deepEqual(planFor(["schlub_act", "schlub_navigate", "schlub_observe"], url).map((s) => s.name), ["schlub_navigate", "schlub_observe"]);
  assert.deepEqual(planFor(["browser_navigate", "browser_snapshot"], url).map((s) => s.name), ["browser_navigate", "browser_snapshot"]);
  const cdt = planFor(["new_page", "take_snapshot"], url);
  assert.equal(cdt[1].needsPageId, true);
  assert.throws(() => planFor(["something"], url), /no plan/);
  assert.equal(selectedPageId("## Pages\n1: about:blank\n2: http://127.0.0.1:4000/ [selected]"), 2);
  assert.equal(selectedPageId("1: about:blank"), null);
});

test("every task names its optimum operations, and status-text variants add expect", () => {
  for (const t of TASKS) assert.ok(Array.isArray(optimumUsesOf(t)), t.id);
  assert.deepEqual(optimumUsesOf(taskById("T8")), []);
  for (const v of VISIBLE_TASKS) assert.ok(optimumUsesOf(v).includes("expect"), v.id);
  assert.deepEqual(optimumUsesOf({ id: "X", optimumUses: ["find"] }), ["find"]);
});

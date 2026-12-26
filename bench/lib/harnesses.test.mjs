// Tests for the S13 harness code: the Codex configuration and transcript reader, the offline
// configuration check's readers, the stand-in plans and the optimum-use table. No model, no
// browser and no codex binary: each reader gets a synthetic input of the shape observed with
// codex-cli 0.180.0 (docs/benchmarks.md#codex-harness).

import test from "node:test";
import assert from "node:assert/strict";
import { mkdtempSync, rmSync } from "node:fs";
import { join } from "node:path";
import { tmpdir } from "node:os";
import { codexConfig, parseCodexConfig, parseCodex, CODEX_FEATURES_OFF, HARNESSES, toolCallLimiter } from "../agent/harnesses.mjs";
import { readPromptInput, promptProblems } from "../agent/codex-check.mjs";
import { planFor, selectedPageId, taskUrl } from "./standin.mjs";
import { tokenAttribution, workaroundsOf } from "./replacement.mjs";
import { TASKS, VISIBLE_TASKS, optimumUsesOf, taskById } from "../tasks.mjs";

const PROMPT = 'Line one with "quotes" and a back\\slash.\nEnd with RESULT: done or RESULT: failed.';

test("the Codex config round-trips and turns every extra off", () => {
  const text = codexConfig({ model: "gpt-6-luna", systemPrompt: PROMPT, server: { command: "/opt/x", args: ["mcp", "--allow", "http://127.0.0.1:1"], env: { A: "1" } }, sandbox: "read-only" });
  const c = parseCodexConfig(text);
  assert.equal(c.model, "gpt-6-luna");
  assert.equal(c.model_reasoning_effort, "medium");
  assert.equal(c.approval_policy, "never");
  assert.equal(c.web_search, "disabled");
  assert.equal(c.developer_instructions, PROMPT);
  for (const f of CODEX_FEATURES_OFF) assert.equal(c.features[f], false, f);
  assert.equal(c.agents.enabled, false);
  assert.deepEqual(Object.keys(c.mcp_servers), ["browser"]);
  assert.deepEqual(c.mcp_servers.browser.args, ["mcp", "--allow", "http://127.0.0.1:1"]);
  assert.deepEqual(c.mcp_servers.browser.env, { A: "1" });
  // The server under test is approved in advance (approval_policy "never" refuses any question).
  assert.equal(c.mcp_servers.browser.default_tools_approval_mode, "approve");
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

test("the tool-call limit counts calls the same way on both harnesses", () => {
  const J = (o) => JSON.stringify(o);
  // Claude Code: tool_use blocks of assistant messages, once each by ID (a message can be
  // streamed more than once), two calls in one message count two.
  const claude = toolCallLimiter("claude-code", 2);
  assert.equal(claude(J({ type: "system", subtype: "init", tools: ["mcp__browser__read"] })), false);
  assert.equal(claude(J({ type: "assistant", message: { id: "m1", content: [{ type: "text", text: "tool_use" }, { type: "tool_use", id: "a" }] } })), false);
  assert.equal(claude(J({ type: "assistant", message: { id: "m1", content: [{ type: "tool_use", id: "a" }] } })), false, "a repeated block is one call");
  assert.equal(claude(J({ type: "assistant", message: { id: "m2", content: [{ type: "tool_use", id: "b" }] } })), false, "at the limit, not past it");
  assert.equal(claude(J({ type: "assistant", message: { id: "m3", content: [{ type: "tool_use", id: "c" }, { type: "tool_use", id: "d" }] } })), true);
  assert.equal(claude("not json"), true, "stays over once passed");
  // Codex: tool items (started or completed, once by ID), unknown item types too; messages,
  // reasoning, plans and errors are not calls.
  const codex = toolCallLimiter("codex", 2);
  assert.equal(codex(J({ type: "item.completed", item: { id: "r", type: "reasoning", text: "" } })), false);
  assert.equal(codex(J({ type: "item.completed", item: { id: "m", type: "agent_message", text: "" } })), false);
  assert.equal(codex(J({ type: "item.started", item: { id: "1", type: "mcp_tool_call" } })), false);
  assert.equal(codex(J({ type: "item.completed", item: { id: "1", type: "mcp_tool_call" } })), false, "started then completed is one call");
  assert.equal(codex(J({ type: "item.started", item: { id: "2", type: "command_execution" } })), false);
  assert.equal(codex(J({ type: "item.started", item: { id: "3", type: "something_new" } })), true, "an unknown item type counts");
});

test("Claude Code stops one turn after the shared limit and carries its estimated-cost stop", () => {
  const work = mkdtempSync(join(tmpdir(), "harness-test-"));
  try {
    const tool = { mcp: () => ({}), builtin: "", allowed: ["mcp__browser"] };
    const cfg = { claudeBin: "claude" };
    const { argv } = HARNESSES["claude-code"].prepare({ tool, fx: {}, work, a: { model: "claude-haiku-5-5", maxTurns: 40, maxBudgetUsd: 2 }, systemPrompt: "p", prompt: "q", cfg });
    assert.equal(argv[argv.indexOf("--max-turns") + 1], "41");
    assert.equal(argv[argv.indexOf("--max-budget-usd") + 1], "2");
    assert.ok(!argv.includes("--bare"), "--bare would force API-key billing");
    const off = HARNESSES["claude-code"].prepare({ tool, fx: {}, work, a: { model: "m", maxTurns: 5, maxBudgetUsd: 0 }, systemPrompt: "p", prompt: "q", cfg }).argv;
    assert.ok(!off.includes("--max-budget-usd"));
  } finally {
    rmSync(work, { recursive: true, force: true });
  }
});

test("Codex tool results keep the verification evidence the recovery measures read", async () => {
  const { recoveryFields } = await import("./measures.mjs");
  const verified = JSON.stringify({ v: 1, ok: true, effect: "verified", data: {} });
  const timeout = JSON.stringify({ v: 1, ok: false, error: { code: "outcome_unknown", detail: { waitedMs: 2500 } } });
  const lines = [
    { type: "thread.started", thread_id: "t" },
    { type: "item.completed", item: { id: "1", type: "mcp_tool_call", server: "browser", tool: "schlub_act", arguments: '{"kind":"fill","target":{"ref":"e1"},"text":"x"}', result: { content: [{ type: "text", text: verified }] }, status: "completed" } },
    { type: "item.completed", item: { id: "2", type: "mcp_tool_call", server: "browser", tool: "schlub_act", arguments: { kind: "click", target: { ref: "e2" } }, result: { content: [{ type: "text", text: timeout }] }, status: "completed" } },
    { type: "item.completed", item: { id: "3", type: "mcp_tool_call", server: "browser", tool: "schlub_act", arguments: { kind: "click", target: { ref: "e2" } }, result: { content: [{ type: "text", text: verified }] }, status: "completed" } },
    { type: "turn.completed", usage: { input_tokens: 10, cached_input_tokens: 0, output_tokens: 1 } },
  ].map((o) => JSON.stringify(o));
  const r = parseCodex(lines).metrics.toolResults;
  assert.deepEqual(r.map((x) => [x.effect, x.role]), [["verified", "prep"], [null, "commit"], ["verified", "commit"]]);
  assert.equal(r[1].waitedMs, 2500);
  // The committing click answered verified, but the server recorded nothing: detected.
  const f = recoveryFields({ pass: false, ledger: [], expected: [["edit", "Gamma"]], finalFailed: false, results: r, structured: true });
  assert.equal(f.falseVerification, true);
  assert.equal(f.verificationTimeouts, 1);
  assert.equal(f.verificationTimeoutMs, 2500);
});

test("a Codex call that starts and never completes is kept, with an unknown result", () => {
  const ok = JSON.stringify({ v: 1, ok: true, effect: "none", data: {} });
  const lines = [
    { type: "thread.started", thread_id: "t" },
    { type: "item.started", item: { id: "1", type: "mcp_tool_call", server: "browser", tool: "schlub_observe", arguments: "{}", status: "in_progress" } },
    { type: "item.started", item: { id: "2", type: "mcp_tool_call", server: "browser", tool: "schlub_act", arguments: '{"kind":"click","target":{"ref":"e1"}}', status: "in_progress" } },
    // The first call completes after the second starts: it stays first, replaced in place.
    { type: "item.completed", item: { id: "1", type: "mcp_tool_call", server: "browser", tool: "schlub_observe", arguments: "{}", result: { content: [{ type: "text", text: ok }] }, status: "completed" } },
    { type: "item.started", item: { id: "3", type: "command_execution", command: "curl -s http://x", status: "in_progress" } },
  ].map((o) => JSON.stringify(o));
  const p = parseCodex(lines);
  assert.deepEqual(p.calls.map((c) => [c.tool, c.unfinished === true]), [["schlub_observe", false], ["schlub_act", true], ["shell", true]]);
  assert.equal(p.metrics.toolCalls, 3);
  assert.equal(p.unfinishedCalls, 2);
  assert.equal(p.calls[1].isError, null, "unknown, not a failure");
  assert.deepEqual(p.calls[1].args, { kind: "click", target: { ref: "e1" } });
  assert.equal(p.metrics.toolResults[1].role, "commit");
  assert.equal(p.metrics.toolResults[1].effect, null);
});

test("a Codex file change is a call outside the browser tool, counted as the limiter counts it", () => {
  const lines = [
    { type: "thread.started", thread_id: "t" },
    { type: "item.started", item: { id: "1", type: "file_change", changes: [{ path: "/w/a.txt", kind: "add" }], status: "in_progress" } },
    { type: "item.completed", item: { id: "1", type: "file_change", changes: [{ path: "/w/a.txt", kind: "add" }], status: "completed" } },
    // One that never completes is kept with an unknown result, like any other call.
    { type: "item.started", item: { id: "2", type: "file_change", changes: [{ path: "/w/b.txt", kind: "update" }, { path: "/w/c.txt", kind: "delete" }], status: "in_progress" } },
  ].map((o) => JSON.stringify(o));
  const p = parseCodex(lines);
  assert.deepEqual(p.calls.map((c) => [c.tool, c.unfinished === true, c.isError]), [["file_change", false, false], ["file_change", true, null]]);
  assert.deepEqual(p.calls[1].args, { files: 2, kinds: ["delete", "update"] }, "counts and kinds, no paths");
  assert.equal(p.metrics.toolCalls, 2);
  assert.equal(p.unknownItems ?? p.metrics.unknownItems ?? 0, 0);
  // The limiter sees the same two calls.
  const limit = toolCallLimiter("codex", 1);
  assert.equal(lines.map(limit).at(-1), true);
  // A tool switch in every browser arm.
  assert.equal(workaroundsOf(p.calls, "schlub", { tags: [] }).switchTool, 2);
  assert.equal(workaroundsOf(p.calls, "playwright", { tags: [] }).switchTool, 2);
});

test("a failed Codex turn is an invalid session unless the runner stopped it", () => {
  const lines = [{ type: "thread.started", thread_id: "t" }, { type: "turn.started" }, { type: "turn.failed", error: { message: "401 Unauthorized" } }].map((o) => JSON.stringify(o));
  const tool = {};
  const failed = HARNESSES.codex.parse(lines, tool, "schlub");
  assert.equal(failed.valid, false);
  assert.match(failed.invalidReason, /codex turn failed: 401 Unauthorized/);
  const stopped = HARNESSES.codex.parse(lines, tool, "schlub", { stoppedByRunner: true });
  assert.equal(stopped.valid, true, "a time or tool-call limit keeps its out-of-budget outcome");
  const fine = HARNESSES.codex.parse(lines.slice(0, 2), tool, "schlub");
  assert.equal(fine.valid, true);
});

test("a code-mode session as codex-cli 0.180.0 reports it: cells apart, nested browser calls counted", () => {
  // The event sequence of the first pilot probe (2026-12-26, gpt-6-luna, Schlub, T7), with the
  // texts shortened: two exec cells, the second making one browser call.
  const lines = [
    { type: "thread.started", thread_id: "t" },
    { type: "turn.started" },
    { type: "item.completed", item: { id: "item_0", type: "agent_message", text: "I'll open the page.", phase: "commentary" } },
    { type: "item.started", item: { id: "item_1", type: "tool_call", tool: "exec" } },
    { type: "item.completed", item: { id: "item_1", type: "tool_call", tool: "exec" } },
    { type: "item.started", item: { id: "item_2", type: "tool_call", tool: "exec" } },
    { type: "item.started", item: { id: "item_3", type: "mcp_tool_call", server: "browser", tool: "schlub_navigate", arguments: { kind: "go", url: "http://127.0.0.1:9/s3/dupes?seed=1" }, result: null, error: null, status: "in_progress" } },
    { type: "item.completed", item: { id: "item_3", type: "mcp_tool_call", server: "browser", tool: "schlub_navigate", arguments: { kind: "go", url: "http://127.0.0.1:9/s3/dupes?seed=1" }, result: null, error: { message: "MCP tool call requires approval, but approval policy is never" }, status: "failed" } },
    { type: "item.completed", item: { id: "item_2", type: "tool_call", tool: "exec" } },
    { type: "item.completed", item: { id: "item_4", type: "agent_message", text: "Could not open it.\n\nRESULT: failed", phase: "final_answer" } },
    { type: "turn.completed", usage: { input_tokens: 32774, cached_input_tokens: 25506, output_tokens: 151, reasoning_output_tokens: 0 } },
  ].map((o) => JSON.stringify(o));
  const p = parseCodex(lines);
  assert.equal(p.unknownItems, 0, "tool_call is understood");
  assert.equal(p.codeCells, 2);
  assert.deepEqual(p.codeCellsByTool, { exec: 2 });
  assert.deepEqual(p.calls.map((c) => [c.tool, c.isError]), [["schlub_navigate", true]]);
  assert.equal(p.metrics.toolCalls, 1);
  // The limiter counts the same one call, not the cells around it.
  const limit = toolCallLimiter("codex", 1);
  assert.equal(lines.map(limit).some(Boolean), false);
  const tight = toolCallLimiter("codex", 0);
  assert.equal(lines.map(tight).some(Boolean), true);
  // The row carries the cells.
  const parsed = HARNESSES.codex.parse(lines, {}, "schlub");
  assert.equal(parsed.extra.codeCells, 2);
});

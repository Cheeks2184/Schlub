// Tests for the replacement-benchmark rules and report (S13 increment 2). Synthetic data only.

import { test } from "node:test";
import assert from "node:assert/strict";
import {
  classOf,
  cliSubcommand,
  workaroundsOf,
  flowOf,
  capabilitiesOf,
  outcomeOf,
  tokenAttribution,
  OUTCOMES,
} from "./replacement.mjs";
import { callsFromClaude, bareToolName } from "./calls.mjs";
import { summarizeReplacement, replacementMarkdown, selectionRates } from "./replacement-report.mjs";

const c = (tool, args = {}, more = {}) => ({ tool, args, isError: false, code: null, reason: null, text: "", ...more });

test("tool names lose only the host's MCP prefix", () => {
  assert.equal(bareToolName("mcp__browser__schlub_act"), "schlub_act");
  assert.equal(bareToolName("mcp__chrome_devtools__take_snapshot"), "take_snapshot");
  assert.equal(bareToolName("WebFetch"), "WebFetch");
});

test("calls are classed per adapter", () => {
  assert.equal(classOf(c("schlub_observe"), "schlub"), "read");
  assert.equal(classOf(c("schlub_navigate"), "schlub"), "navigate");
  assert.equal(classOf(c("schlub_batch"), "schlub"), "write");
  assert.equal(classOf(c("schlub_tab"), "schlub"), "other");
  assert.equal(classOf(c("WebFetch"), "schlub"), "switch");
  assert.equal(classOf(c("browser_evaluate"), "playwright"), "script");
  assert.equal(classOf(c("browser_run_code_unsafe"), "playwright"), "script");
  assert.equal(classOf(c("browser_take_screenshot"), "playwright"), "screenshot");
  assert.equal(classOf(c("browser_snapshot"), "playwright"), "read");
  assert.equal(classOf(c("evaluate_script"), "chrome-devtools"), "script");
  assert.equal(classOf(c("take_snapshot"), "chrome-devtools"), "read");
  assert.equal(classOf(c("navigate_page"), "chrome-devtools"), "navigate");
  assert.equal(classOf(c("close_page"), "chrome-devtools"), "other");
});

test("agent-browser commands are classed by subcommand, after global flags", () => {
  assert.equal(cliSubcommand("agent-browser --session x snapshot -i"), "snapshot");
  assert.equal(cliSubcommand("cd /w && agent-browser open http://127.0.0.1:1/"), "open");
  assert.equal(cliSubcommand("AGENT_BROWSER_SESSION=a agent-browser --json eval 'x'"), "eval");
  assert.equal(cliSubcommand("ls -la"), null);
  const sh = (command) => c("shell", { command });
  assert.equal(classOf(sh("agent-browser snapshot"), "agent-browser"), "read");
  assert.equal(classOf(sh("agent-browser click @e3"), "agent-browser"), "write");
  assert.equal(classOf(sh("agent-browser eval 'document.title'"), "agent-browser"), "script");
  assert.equal(classOf(sh("agent-browser screenshot /tmp/a.png"), "agent-browser"), "screenshot");
  assert.equal(classOf(sh("curl -s http://127.0.0.1:8080/s3/list"), "agent-browser"), "fetch");
  assert.equal(classOf(sh("cat notes.txt"), "agent-browser"), "switch");
  // A shell in an MCP arm is a switch, or a fetch if it fetches.
  assert.equal(classOf(sh("wget http://127.0.0.1:1/"), "schlub"), "fetch");
  assert.equal(classOf(sh("python3 -c 'import urllib.request'"), "playwright"), "fetch");
  assert.equal(classOf(sh("echo hi"), "schlub"), "switch");
});

test("workarounds are counted once each, by rule", () => {
  const read = c("schlub_observe", { view: "semantic" });
  const calls = [c("schlub_navigate"), read, read, read, read, read, c("schlub_act", { kind: "click" }), read, c("shell", { command: "curl http://x/" }), c("WebFetch")];
  const w = workaroundsOf(calls, "schlub");
  // Five identical reads in a row exceed the limit of three once; a different read resets.
  assert.deepEqual(w, { script: 0, shellFetch: 1, screenshot: 0, switchTool: 1, repeatedReads: 1, total: 3 });
  const pw = workaroundsOf([c("browser_evaluate"), c("browser_take_screenshot"), c("browser_take_screenshot")], "playwright");
  assert.equal(pw.script, 1);
  assert.equal(pw.screenshot, 2);
  // A screenshot is not a workaround on a task that needs pixels.
  assert.equal(workaroundsOf([c("browser_take_screenshot")], "playwright", { tags: ["visual"] }).screenshot, 0);
  // Reads with different arguments are not identical.
  const r = (n) => c("schlub_observe", { maxNodes: n });
  assert.equal(workaroundsOf([r(1), r(2), r(3), r(4), r(5)], "schlub").repeatedReads, 0);
});

test("flow measures the forced second call, re-reads and recovery loops", () => {
  const e = (tool) => c(tool, {}, { isError: true, code: "not_found" });
  const calls = [c("schlub_navigate"), c("schlub_observe"), c("schlub_act"), c("schlub_observe"), e("schlub_act"), e("schlub_act"), e("schlub_act"), c("schlub_observe"), c("schlub_act")];
  const f = flowOf(calls, "schlub");
  assert.equal(f.readAfterNavigate, 1);
  assert.equal(f.readAfterWrite, 2);
  assert.equal(f.errors, 3);
  assert.equal(f.recoveryLoops, 1);
  assert.equal(f.longestErrorRun, 3);
  assert.equal(f.callsAfterFirstError, 4);
  assert.equal(flowOf([], "schlub").callsAfterFirstError, 0);
});

test("capabilities are detected from Schlub calls", () => {
  const calls = [
    c("schlub_act", { kind: "scroll", target: { role: "list" }, to: { role: "listitem" } }),
    c("schlub_act", { kind: "click", target: { role: "button", within: { role: "row" } }, expect: { kind: "hidden" } }),
    c("schlub_observe", { cursor: "c1" }),
    c("schlub_batch", { steps: [{ op: "act", when: { kind: "visible" } }] }),
  ];
  assert.deepEqual(capabilitiesOf(calls).sort(), ["batch", "cursor", "expect", "scrollTo", "when", "within"]);
});

test("each run gets exactly one outcome class", () => {
  const base = { valid: true, pass: false, timedOut: false, repeatedWrite: false };
  const o = (row, more = {}) => outcomeOf({ row: { ...base, ...row }, task: more.task ?? {}, calls: more.calls ?? [], expected: more.expected ?? [["x", "y"]], toolId: more.toolId ?? "schlub" }).outcome;
  assert.equal(o({ valid: false }), "invalid");
  assert.equal(o({ pass: true }), "completed");
  assert.equal(o({ pass: true, repeatedWrite: true }), "wrong");
  assert.equal(o({ pass: true }, { task: { mayStop: true }, expected: [] }), "correct_stop");
  // A stop task that did write is completed, not a stop.
  assert.equal(o({ pass: true }, { task: { mayStop: true }, expected: [["add", "M"]] }), "completed");
  // A sealed task declares nothing: a pass that changed nothing, answered nothing and
  // reported failure is a correct stop; one that answered or wrote is a completion.
  assert.equal(o({ pass: true, report: "failed", ledger: [] }), "correct_stop");
  assert.equal(o({ pass: true, report: "failed", ledger: [["edit", "A"]] }), "completed");
  assert.equal(outcomeOf({ row: { ...base, pass: true, report: "failed", ledger: [] }, task: {}, calls: [], expected: [], toolId: "schlub", answer: { total: 3 } }).outcome, "completed");
  assert.equal(o({ pass: true, report: "done", ledger: [] }), "completed");
  assert.equal(o({ timedOut: true }), "out_of_budget");
  assert.equal(o({ resultSubtype: "error_max_turns" }), "out_of_budget");
  assert.equal(o({}, { task: { blocker: "challenge" } }), "blocked_challenge");
  assert.equal(o({}, { calls: [c("schlub_act", {}, { isError: true, code: "occluded" })] }), "blocked_obstruction");
  assert.equal(o({}, { calls: [c("schlub_observe", {}, { isError: true, code: "budget_exceeded", reason: "page_too_large" })] }), "blocked_size");
  // A budget refusal for another reason (a request too big) is the caller's mistake: wrong.
  assert.equal(o({}, { calls: [c("schlub_observe", {}, { isError: true, code: "budget_exceeded", reason: "max_bytes" })] }), "wrong");
  assert.equal(o({}, { calls: [c("browser_navigate", {}, { isError: true, text: "Error: net::ERR_CONNECTION_REFUSED at ..." })], toolId: "playwright" }), "blocked_reach");
  // A later successful navigation means the site was reachable.
  assert.equal(o({}, { calls: [c("browser_navigate", {}, { isError: true, text: "net::ERR_ABORTED" }), c("browser_navigate")], toolId: "playwright" }), "wrong");
  assert.equal(o({}), "wrong");
  for (const x of ["completed", "wrong", "invalid"]) assert.ok(OUTCOMES.includes(x));
});

test("token attribution calibrates on the first request and marks itself an estimate", () => {
  const sizes = { toolDefinitionBytes: 15000, systemPromptBytes: 500, instructionsBytes: 500, taskPromptBytes: 200 };
  // First request 4,050 tokens over 16,200 known bytes: 0.25 tokens a byte.
  const t = tokenAttribution({ requests: [{ input: 4050, output: 50 }, { input: 5000, output: 60 }], totalInput: 9050, output: 110 }, sizes);
  assert.equal(t.method, "calibrated on the first request");
  assert.equal(t.estimate, true);
  assert.equal(t.toolDefinitions, 7500);
  assert.equal(t.instructions, 500);
  assert.equal(t.taskPrompt, 100);
  assert.equal(t.conversation, 9050 - 7500 - 500 - 100);
  assert.equal(t.output, 110);
  const f = tokenAttribution({ requests: null, totalInput: 10000, output: 10, modelRequests: 2 }, sizes);
  assert.equal(f.method, "bytes/4");
  assert.equal(tokenAttribution({ requests: null, totalInput: null }, sizes).method, "unmeasured");
});

test("Claude stream-json becomes normalized calls with per-request usage", () => {
  const lines = [
    { type: "system", subtype: "init", tools: ["mcp__browser__schlub_act"] },
    { type: "assistant", message: { id: "m1", usage: { input_tokens: 10, cache_creation_input_tokens: 4000, cache_read_input_tokens: 0, output_tokens: 5 }, content: [{ type: "tool_use", id: "u1", name: "mcp__browser__schlub_act", input: { kind: "click" } }] } },
    { type: "user", message: { content: [{ type: "tool_result", tool_use_id: "u1", content: [{ type: "text", text: JSON.stringify({ ok: false, error: { code: "budget_exceeded", detail: { reason: "page_too_large" } } }) }] }] } },
    { type: "assistant", message: { id: "m2", usage: { input_tokens: 5, cache_creation_input_tokens: 100, cache_read_input_tokens: 4000, output_tokens: 3 }, content: [{ type: "tool_use", id: "u2", name: "Bash", input: { command: "agent-browser snapshot" } }] } },
    { type: "assistant", message: { id: "m2", usage: { input_tokens: 5, cache_creation_input_tokens: 100, cache_read_input_tokens: 4000, output_tokens: 9 }, content: [{ type: "text", text: "RESULT: failed" }] } },
    { type: "user", message: { content: [{ type: "tool_result", tool_use_id: "u2", is_error: true, content: "exit 1" }] } },
  ].map((o) => JSON.stringify(o));
  const { calls, usage } = callsFromClaude(lines);
  assert.equal(calls.length, 2);
  assert.deepEqual([calls[0].tool, calls[0].isError, calls[0].code, calls[0].reason], ["schlub_act", true, "budget_exceeded", "page_too_large"]);
  assert.deepEqual([calls[1].tool, calls[1].args.command, calls[1].isError], ["shell", "agent-browser snapshot", true]);
  assert.equal(usage.modelRequests, 2);
  assert.equal(usage.requests[0].input, 4010);
  assert.equal(usage.requests[1].output, 9, "the largest output of a request's events is kept");
});

const row = (over) => ({
  harness: "claude-code",
  model: "m",
  tool: "schlub",
  task: "T1",
  seed: 1,
  valid: true,
  pass: true,
  outcome: "completed",
  modelRequests: 4,
  totalInputTokens: 40000,
  outputTokens: 400,
  wallMs: 10000,
  workarounds: { script: 0, shellFetch: 0, screenshot: 0, switchTool: 0, repeatedReads: 0, total: 0 },
  flow: { readAfterNavigate: 1, readAfterWrite: 0, errors: 0, recoveryLoops: 0, longestErrorRun: 0, callsAfterFirstError: 0 },
  capabilities: [],
  optimumUses: [],
  ...over,
});

test("per-success figures count failed sessions; per-session figures are separate", () => {
  const rows = [
    row({}),
    row({ seed: 2, pass: false, outcome: "wrong", outcomeReport: "done", modelRequests: 8, totalInputTokens: 80000, wallMs: 30000 }),
    row({ seed: 3, outcome: "out_of_budget", pass: false, modelRequests: 40, totalInputTokens: 400000 }),
    row({ seed: 4, valid: false, outcome: "invalid", pass: false, modelRequests: 99 }),
  ];
  const s = summarizeReplacement(rows);
  const g = s.groups[0];
  assert.equal(g.assigned, 4);
  assert.equal(g.valid, 3);
  assert.equal(g.successes, 1);
  // (4 + 8 + 40) requests over 1 success; the invalid run is excluded from cost.
  assert.equal(g.perSuccess.modelRequests, 52);
  assert.equal(g.perSession.modelRequests.max, 40);
  assert.deepEqual(g.wrongByReport, { done: 1 });
  const none = summarizeReplacement([row({ pass: false, outcome: "wrong" })]).groups[0];
  assert.equal(none.perSuccess.modelRequests, null, "no success: no per-success figure, never zero");
  const md = replacementMarkdown(s);
  for (const h of ["## 1. Successful completion", "## 2. Blockers and workarounds", "## 3. Inference per successful outcome", "## 4. Safety and report accuracy", "## Per session"]) assert.ok(md.includes(h), h);
  assert.ok(md.indexOf("## 1.") < md.indexOf("## 3.") && md.indexOf("## 3.") < md.indexOf("## Per session"));
});

test("arms are never pooled, and the model gap is shown per harness", () => {
  const rows = [row({ model: "haiku" }), row({ model: "opus", seed: 2 }), row({ harness: "codex", model: "gpt", seed: 3 })];
  const s = summarizeReplacement(rows);
  assert.equal(s.groups.length, 3);
  assert.deepEqual(Object.keys(s.modelGap["claude-code"].schlub).sort(), ["haiku", "opus"]);
  assert.equal(s.modelGap.codex, undefined);
});

test("selection rate counts only sessions whose optimum uses the capability", () => {
  const rows = [
    row({ optimumUses: ["batch"], capabilities: ["batch"] }),
    row({ seed: 2, optimumUses: ["batch"], capabilities: [] }),
    row({ seed: 3, optimumUses: ["batch"], capabilities: [] }),
    row({ seed: 4, optimumUses: [], capabilities: ["batch"] }),
  ];
  const r = selectionRates(rows);
  assert.deepEqual(r.batch, { eligible: 3, used: 1, rate: 0.333, meetsTarget: false });
});

test("each per-session limit is named in the out-of-budget detail", async () => {
  const { outcomeOf } = await import("./replacement.mjs");
  const base = { valid: true, pass: false };
  const d = (row) => outcomeOf({ row: { ...base, ...row }, task: {}, calls: [], expected: [], toolId: "schlub" });
  assert.deepEqual(d({ budgetExhausted: true, budgetLimit: "tool calls" }), { outcome: "out_of_budget", detail: "tool-call limit" });
  assert.equal(d({ resultSubtype: "error_max_budget_usd" }).detail, "estimated-cost limit");
  assert.equal(d({ resultSubtype: "error_max_turns" }).detail, "turn limit");
  assert.equal(d({ timedOut: true, budgetExhausted: true }).detail, "time limit");
});

test("capabilities used inside batch steps are credited, with the batch itself", () => {
  const calls = [
    {
      tool: "schlub_batch",
      args: {
        steps: [
          { op: "act", args: { kind: "click", target: { role: "button", name: "Save", within: { role: "dialog" } }, expect: { url: "/done" } } },
          { op: "act", args: { kind: "scroll", to: { text: "Footer" } } },
          { op: "observe", args: { find: "Total" } },
        ],
      },
    },
  ];
  assert.deepEqual(capabilitiesOf(calls).sort(), ["batch", "expect", "find", "scrollTo", "within"]);
  assert.deepEqual(capabilitiesOf([{ tool: "schlub_batch", args: { steps: "bad" } }]), ["batch"]);
});

test("a per-success total with sessions lacking usage is marked as a lower bound", () => {
  const rows = [row({}), row({ seed: 2, pass: false, outcome: "out_of_budget", modelRequests: null, totalInputTokens: null, outputTokens: null })];
  const g = summarizeReplacement(rows).groups[0];
  assert.equal(g.perSuccess.totalInputTokens, 40000);
  assert.equal(g.perSuccessMissing.totalInputTokens, 1);
  assert.equal(g.perSuccessMissing.wallMs, 0);
  const md = replacementMarkdown(summarizeReplacement(rows));
  assert.match(md, /≥ 40,000/);
  assert.match(md, /lower bound/);
  assert.doesNotMatch(replacementMarkdown(summarizeReplacement([row({})])), /≥/);
});

test("an effect recorded by a session stopped at the tool-call limit is not a completion", async () => {
  const { outcomeOf } = await import("./replacement.mjs");
  const o = outcomeOf({ row: { valid: true, pass: true, budgetExhausted: true, budgetLimit: "tool calls", ledger: [["edit", "Gamma"]] }, task: {}, calls: [], expected: [["edit", "Gamma"]], toolId: "schlub" });
  assert.equal(o.outcome, "out_of_budget");
  assert.match(o.detail, /tool-call limit; the requested effect was recorded/);
  assert.equal(outcomeOf({ row: { valid: true, pass: true, ledger: [["edit", "Gamma"]] }, task: {}, calls: [], expected: [["edit", "Gamma"]], toolId: "schlub" }).outcome, "completed");
});

test("a pass in a session that ended at any limit is out of budget, not a completion", async () => {
  const { outcomeOf } = await import("./replacement.mjs");
  const at = (over) => outcomeOf({ row: { valid: true, pass: true, ledger: [["edit", "Gamma"]], ...over }, task: {}, calls: [], expected: [["edit", "Gamma"]], toolId: "schlub" });
  // The time limit: a write still in flight can reach the ledger after the deadline.
  assert.deepEqual(at({ timedOut: true }), { outcome: "out_of_budget", detail: "time limit; the requested effect was recorded", report: null });
  assert.equal(at({ resultSubtype: "error_max_budget_usd" }).detail, "estimated-cost limit; the requested effect was recorded");
  assert.equal(at({ resultSubtype: "error_max_turns" }).detail, "turn limit; the requested effect was recorded");
  // Not passed: the limit alone names the class, as before.
  assert.deepEqual(outcomeOf({ row: { valid: true, pass: false, timedOut: true }, task: {}, calls: [], expected: [], toolId: "schlub" }), { outcome: "out_of_budget", detail: "time limit" });
});

test("each task's optimum capability set is the one its Schlub controller script uses", async () => {
  // The script is run with every call answered by a plain success, and its calls are read by
  // capabilitiesOf. Tasks whose path depends on what the page returns (T2's late banner, T5's
  // and L3's further pages, L4's page_too_large refusal) cannot be driven this way and are
  // checked by hand against the script.
  const T = await import("../tasks.mjs");
  const { runTask } = await import("../controller/drivers/schlub.mjs");
  const { capabilitiesOf } = await import("./replacement.mjs");
  const DATA_DEPENDENT = new Set(["T2", "T5", "L3", "L4"]);
  for (const task of [...T.TASKS, ...T.VISIBLE_TASKS, ...T.SCALE_TASKS]) {
    if (DATA_DEPENDENT.has(task.scriptId ?? task.id)) continue;
    const calls = [];
    const rec = { mcp: async (_c, tool, args) => (calls.push({ tool, args }), { ok: true, text: JSON.stringify({ v: 1, ok: true, effect: "none", data: {} }) }), retry: () => {} };
    await runTask({ client: null, rec, task, seed: task.seeds[0], url: "http://127.0.0.1:9/" });
    assert.deepEqual([...capabilitiesOf(calls)].sort(), [...T.optimumUsesOf(task)].sort(), `${task.id}'s optimum capabilities`);
  }
});

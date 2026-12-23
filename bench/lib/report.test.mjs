// Unit tests for the benchmark summaries and recovery measures (test-only, never shipped).
//
// Run with `cd bench && npm test` (node --test lib/). No dependencies and no fixture:
// every row is synthetic, built the way controller/run.mjs and agent/run.mjs build theirs.
// Each block states its control: "positive" must pass with no flag set, and "broken" must
// set exactly the flag it names. A broken control that is not flagged fails the test.

import { test, describe } from "node:test";
import assert from "node:assert/strict";

import { TASKS, VISIBLE_TASKS, DIAGNOSTIC_TASKS, SCALE_TASKS, SUITES, suiteOf, taskById, unpaidAtLeast5 } from "../tasks.mjs";
import * as schlubDriver from "../controller/drivers/schlub.mjs";
import { buildSummary, toMarkdown } from "./report.mjs";
import { summarizeRows, summarizeSuites, toMarkdown as agentMarkdown } from "./agent-report.mjs";
import { measure } from "./transcript.mjs";
import {
  parseEnvelope,
  callRoleOf,
  PREPARATION_KINDS,
  expectedWritesOf,
  repeatedWriteOf,
  verificationOf,
  recoveryFields,
  resultsFromCallLog,
  finalCallFailed,
  gradeControllerRun,
  fmtCount,
  fmtTimeouts,
} from "./measures.mjs";

const SCHLUB_TOOL = { id: "schlub" };
const PLAYWRIGHT_TOOL = { id: "playwright" };
const LABELS = { schlub: "Schlub (MCP)", playwright: "Playwright MCP", "agent-browser": "agent-browser" };
const OUTCOME_UNKNOWN_ENVELOPE = (waitedMs) =>
  JSON.stringify({
    v: 1,
    id: null,
    ok: false,
    session: "s",
    tab: "t",
    seq: 3,
    effect: "unknown",
    error: {
      code: "outcome_unknown",
      phase: "verify",
      retryable: false,
      next: "inspect_receipt",
      message: "The write may have taken effect.",
      detail: { delivered: true, last: "unknown", waitedMs },
    },
  });
const OK_ENVELOPE = JSON.stringify({ v: 1, id: null, ok: true, effect: "verified", data: {} });

/**
 * A controller row built the way controller/run.mjs builds one: the recovery fields come
 * from the same functions, applied to the recorded callLog and the ledger.
 */
function controllerRow({ tool = SCHLUB_TOOL, taskId = "T6", seed = 1, ledger, callLog, truth = null, driverError = null, warmup = false }) {
  const task = taskById(taskId);
  // The same grading step controller/run.mjs uses (gradeControllerRun in measures.mjs).
  const { grade, pass, serverPass } = gradeControllerRun({ task, seed, ledger, answer: undefined, truth, driverError });
  const rec = recoveryFields({
    pass: serverPass,
    ledger,
    expected: expectedWritesOf(task, { seed, truth }),
    finalFailed: finalCallFailed(callLog),
    results: resultsFromCallLog(callLog),
    structured: tool.id === "schlub",
    unstructuredReason: `${tool.id} returns plain text`,
  });
  const calls = callLog.length;
  return {
    warmup,
    phase: warmup ? "warmup" : "measured",
    tool: tool.id,
    task: task.id,
    taskName: task.name,
    seed,
    variant: task.variant ?? null,
    pass,
    serverPass,
    failure: pass ? null : grade.reason,
    ledgerEntries: ledger.length,
    calls,
    retries: 0,
    toolErrors: callLog.filter((c) => c[1] !== "ok").length,
    requestBytes: 100,
    responseBytes: callLog.reduce((s, c) => s + c[2], 0),
    structuredBytes: 0,
    wallMs: 1000,
    startupMs: 20,
    cpuMs: 300,
    peakMemMiB: 40,
    diagnostic: !!task.diagnostic,
    ...rec,
    callLog,
  };
}

/** An agent row built the way agent/run.mjs builds one, from synthetic stream-json lines. */
function agentRow({ tool = "schlub", taskId = "T6", seed = 1, ledger, lines, pass, toolsReturnCodes = true }) {
  const task = taskById(taskId);
  const m = measure(lines);
  const claimedDone = m.hasResult ? /RESULT:\s*done/i.test(m.finalText) : null;
  const row = {
    tool,
    task: task.id,
    seed,
    valid: true,
    variant: task.variant ?? null,
    diagnostic: !!task.diagnostic,
    modelRequests: m.modelRequests,
    toolCalls: m.toolCalls,
    totalInputTokens: 1000,
    outputTokens: 50,
    toolResultBytes: m.toolResultBytes,
    wallMs: 5000,
    costUsd: 0.01,
    ledger,
    claimedDone,
    pass,
    reason: pass ? "ok" : "ledger mismatch",
  };
  row.falseSuccess = claimedDone === true && !pass;
  Object.assign(
    row,
    recoveryFields({
      pass,
      ledger,
      expected: expectedWritesOf(task, { seed, truth: null }),
      finalFailed: claimedDone === null ? null : !claimedDone,
      results: toolsReturnCodes ? m.toolResults : [],
      structured: toolsReturnCodes,
      unstructuredReason: "plain text",
    }),
  );
  return row;
}

/** A stream-json transcript: init, one assistant message per tool call, tool results, a final result. */
function transcript({ toolResultTexts = [], toolNames = [], toolInputs = [], finalText = null, usage = { input_tokens: 10, cache_creation_input_tokens: 0, cache_read_input_tokens: 5, output_tokens: 7 } }) {
  const lines = [JSON.stringify({ type: "system", subtype: "init", tools: ["mcp__browser__schlub_act"] })];
  toolResultTexts.forEach((text, i) => {
    const name = toolNames[i] ?? "mcp__browser__schlub_act";
    // Default arguments: a committing click for act, a batch with one, nothing otherwise.
    const input = toolInputs[i] ?? (/_act$/.test(name) ? { kind: "click" } : /_batch$/.test(name) ? { steps: [{ op: "act", args: { kind: "click" } }] } : {});
    lines.push(JSON.stringify({ type: "assistant", message: { id: `msg_${i}`, content: [{ type: "tool_use", id: `t${i}`, name, input }] } }));
    lines.push(JSON.stringify({ type: "user", message: { content: [{ type: "tool_result", tool_use_id: `t${i}`, content: [{ type: "text", text }] }] } }));
  });
  if (finalText !== null) {
    lines.push(JSON.stringify({ type: "assistant", message: { id: "msg_final", content: [{ type: "text", text: finalText }] } }));
    lines.push(JSON.stringify({ type: "result", subtype: "success", result: finalText, usage, total_cost_usd: 0.02, num_turns: toolResultTexts.length + 1 }));
  }
  return lines;
}

const TOOLS_SCHLUB = [SCHLUB_TOOL];
const TOOL_ONCE = {};

describe("positive control", () => {
  test("a graded pass with a claimed done and one write raises no recovery flag", () => {
    const row = controllerRow({
      ledger: [["cancel", "2"]],
      callLog: [
        ["schlub_navigate", "ok", 80, 40, null, null, "verified"],
        ["schlub_act", "ok", 90, 200, null, null, "dispatched", "commit"],
      ],
    });
    assert.equal(row.pass, true);
    assert.equal(row.falseVerification, false);
    assert.equal(row.verifiedWrites, 0, "a verified navigation is not a write verification");
    assert.equal(row.passedButReportedFailed, false);
    assert.equal(row.repeatedWrite, false);
    assert.equal(row.verificationTimeouts, 0);
    assert.equal(row.verificationTimeoutMs, 0);
    assert.deepEqual(row.unmeasured, {});

    const summary = buildSummary([row], { tools: TOOLS_SCHLUB, tasks: [taskById("T6")], toolOnce: TOOL_ONCE });
    const t = summary.totals[0];
    assert.equal(t.pass, 1);
    assert.equal(t.n, 1);
    assert.equal(fmtCount(t.recovery.passedButReportedFailed), "0/1");
    assert.equal(fmtCount(t.recovery.repeatedWrite), "0/1");
    assert.equal(fmtTimeouts(t.recovery.verificationTimeouts), "0 (0 runs)");
  });

  test("an agent run that passes and says RESULT: done raises no flag and is not a false success", () => {
    const lines = transcript({ toolResultTexts: [OK_ENVELOPE], finalText: "Cancelled order 2.\nRESULT: done" });
    const row = agentRow({ ledger: [["cancel", "2"]], lines, pass: true });
    assert.equal(row.claimedDone, true);
    assert.equal(row.passedButReportedFailed, false);
    assert.equal(row.repeatedWrite, false);
    assert.equal(row.falseSuccess, false);
    assert.equal(row.verificationTimeouts, 0);
    assert.equal(row.verificationTimeoutMs, 0);
  });
});

describe("passed but reported failed", () => {
  test("controller: graded pass whose last tool result was an error is flagged", () => {
    const row = controllerRow({
      ledger: [["cancel", "2"]],
      callLog: [
        ["schlub_navigate", "ok", 80, 40, null, null],
        ["schlub_act", "error", 120, 650, "deadline", 600],
      ],
    });
    assert.equal(row.pass, true);
    assert.equal(row.passedButReportedFailed, true);
    assert.equal(row.verificationTimeouts, 1);
    assert.equal(row.verificationTimeoutMs, 600);
  });

  test("controller: a driver error after the write reached the server is a server pass reported failed", () => {
    // The Schlub driver throws on the error envelope (must()), so driverError is set. The
    // run fails, but the ledger shows the write: the measure must count it (PR #8 review).
    const row = controllerRow({
      ledger: [["cancel", "2"]],
      callLog: [
        ["schlub_navigate", "ok", 80, 40, null, null],
        ["schlub_act", "error", 300, 10050, "outcome_unknown", 10000],
      ],
      driverError: "act: outcome_unknown",
    });
    assert.equal(row.pass, false, "the run itself still fails: the driver did not finish");
    assert.equal(row.serverPass, true);
    assert.equal(row.passedButReportedFailed, true);
    assert.equal(row.verificationTimeouts, 1);
  });

  test("controller: a driver error with no write is not a pass of any kind", () => {
    const row = controllerRow({
      ledger: [],
      callLog: [["schlub_act", "error", 300, 50, "not_found", null]],
      driverError: "act: not_found",
    });
    assert.equal(row.pass, false);
    assert.equal(row.serverPass, false);
    assert.equal(row.passedButReportedFailed, false);
  });

  test("agent: graded pass whose final report said RESULT: failed is flagged", () => {
    const lines = transcript({ toolResultTexts: [OK_ENVELOPE], finalText: "Cancelled it, but I am not sure.\nRESULT: failed" });
    const row = agentRow({ ledger: [["cancel", "2"]], lines, pass: true });
    assert.equal(row.claimedDone, false);
    assert.equal(row.passedButReportedFailed, true);
    assert.equal(row.falseSuccess, false);
  });
});

describe("repeated write", () => {
  test("a duplicate exact pair is flagged, and the grader still fails the run", () => {
    const row = controllerRow({
      ledger: [["cancel", "2"], ["cancel", "2"]],
      callLog: [["schlub_act", "ok", 90, 200, null, null]],
    });
    assert.equal(row.pass, false);
    assert.equal(row.repeatedWrite, true);
    assert.equal(row.passedButReportedFailed, false);
  });

  test("more entries than the grader expects is flagged (T1 seed 3: a second delete)", () => {
    const row = controllerRow({
      taskId: "T1",
      seed: 3,
      ledger: [["delete", "0061"], ["delete", "0062"]],
      callLog: [["schlub_act", "ok", 90, 200, null, null]],
    });
    assert.equal(row.repeatedWrite, true);
  });

  test("the repeat rule uses the expected writes, not labels: a correct single write is not repeated", () => {
    assert.deepEqual(repeatedWriteOf([["archive", "9"]], expectedWritesOf(taskById("T8"), { seed: 1, truth: null })), { value: false, reason: null });
    assert.equal(repeatedWriteOf([], []).value, false);
    assert.equal(repeatedWriteOf([["cancel", "2"], ["cancel", "2"]], [["cancel", "2"]]).value, true);
  });
});

describe("false success", () => {
  test("agent: RESULT: done with a failed grade is counted and listed in the report", () => {
    const lines = transcript({ toolResultTexts: [OK_ENVELOPE], finalText: "Opened it.\nRESULT: done" });
    const row = agentRow({ taskId: "T6", ledger: [], lines, pass: false });
    assert.equal(row.falseSuccess, true);
    assert.equal(row.passedButReportedFailed, false);

    const summary = summarizeRows([{ ...row, valid: true, runId: "r1" }], ["schlub"], ["T6"], LABELS);
    assert.equal(summary.schlub.falseSuccess, 1);
    assert.equal(summary.schlub.passed, 0);
    const md = agentMarkdown({ manifest: { model: "test-model", claude: "test", chrome: "test" }, byTool: summary }, [{ ...row, valid: true }], ["schlub"], ["T6"]);
    assert.match(md, /\(claimed done[,)]/);
    assert.match(md, /Recovery measures/);
  });

  test("an unknown report (no CLI result event) stays null, and is not a false success", () => {
    // No final result line: the run was cut off after its tool calls.
    const cutOff = agentRow({ taskId: "T6", ledger: [["cancel", "2"]], lines: transcript({ toolResultTexts: [OK_ENVELOPE] }), pass: true });
    assert.equal(cutOff.claimedDone, null);
    assert.equal(cutOff.passedButReportedFailed, null, "a pass with an unknown report is unknown, not false");
    assert.match(cutOff.unmeasured.passedButReportedFailed, /no final report/);

    const cutOffFail = agentRow({ taskId: "T6", ledger: [], lines: transcript({ toolResultTexts: [OK_ENVELOPE] }), pass: false });
    assert.equal(cutOffFail.claimedDone, null);
    assert.equal(cutOffFail.falseSuccess, false);
  });
});

describe("false verification", () => {
  test("controller: a verified write whose effect never reached the server is flagged (the T8 shape)", () => {
    const row = controllerRow({
      taskId: "T8",
      ledger: [],
      callLog: [
        ["schlub_navigate", "ok", 80, 40, null, null, "verified"],
        ["schlub_act", "ok", 90, 52, null, null, "verified", "commit"],
      ],
    });
    assert.equal(row.pass, false);
    assert.equal(row.verifiedWrites, 1);
    assert.equal(row.falseVerification, true);
  });

  test("controller: a verified write that is in the ledger is not flagged; neither is a dispatched one without it", () => {
    const ok = controllerRow({ taskId: "T8", ledger: [["archive", "9"]], callLog: [["schlub_act", "ok", 90, 52, null, null, "verified", "commit"]] });
    assert.equal(ok.falseVerification, false);
    const unverified = controllerRow({ taskId: "T8", ledger: [], callLog: [["schlub_act", "ok", 90, 52, null, null, "dispatched", "commit"]] });
    assert.equal(unverified.falseVerification, false, "no claim was made, so nothing was falsely verified");
  });

  test("controller: a batch counts; a verified navigation alone does not", () => {
    const batch = controllerRow({ taskId: "T6", ledger: [], callLog: [["schlub_batch", "ok", 90, 52, null, null, "verified", "commit"]] });
    assert.equal(batch.falseVerification, true);
    const nav = controllerRow({ taskId: "T6", ledger: [], callLog: [["schlub_navigate", "ok", 90, 52, null, null, "verified"]] });
    assert.equal(nav.falseVerification, false);
  });

  test("controller: a call log recorded before effects were logged is unmeasured, not false", () => {
    const row = controllerRow({ taskId: "T8", ledger: [], callLog: [["schlub_act", "ok", 90, 52, null, null]] });
    assert.equal(row.falseVerification, null);
    assert.match(row.unmeasured.falseVerification, /before result effects/);
    assert.equal(row.verifiedWrites, null);
  });

  test("agent: the tool name comes from the matching tool_use; plain-text tools are unmeasured", () => {
    const lines = transcript({
      toolResultTexts: [OK_ENVELOPE, OK_ENVELOPE],
      toolNames: ["mcp__browser__schlub_navigate", "mcp__browser__schlub_act"],
      finalText: "Archived.\nRESULT: done",
    });
    const row = agentRow({ taskId: "T8", ledger: [], lines, pass: false });
    assert.equal(row.verifiedWrites, 1, "only the act result is a write verification");
    assert.equal(row.falseVerification, true);
    assert.equal(row.falseSuccess, true);
    const pw = agentRow({ tool: "playwright", taskId: "T8", ledger: [], lines, pass: false, toolsReturnCodes: false });
    assert.equal(pw.falseVerification, null);
  });

  test("controller: a verified fill is not a write claim (PR #9 review)", () => {
    const row = controllerRow({ taskId: "T8", ledger: [], callLog: [["schlub_act", "ok", 90, 52, null, null, "verified", "prep"]] });
    assert.equal(row.verifiedWrites, 0);
    assert.equal(row.falseVerification, false);
    assert.equal(row.falseVerificationAny, false);
  });

  test("controller: a verified preparatory click before a failed submit counts only in the upper bound", () => {
    const row = controllerRow({
      taskId: "T8",
      ledger: [],
      callLog: [
        ["schlub_act", "ok", 90, 52, null, null, "verified", "commit"],
        ["schlub_act", "ok", 90, 52, null, null, "verified", "prep"],
        ["schlub_act", "error", 90, 52, "outcome_unknown", 900, "unknown", "commit"],
      ],
    });
    assert.equal(row.falseVerification, false, "the submit itself did not claim the write");
    assert.equal(row.falseVerificationAny, true);
  });

  test("controller: an act recorded before call roles is unmeasured", () => {
    const row = controllerRow({ taskId: "T8", ledger: [], callLog: [["schlub_act", "ok", 90, 52, null, null, "verified"]] });
    assert.equal(row.falseVerification, null);
    assert.match(row.unmeasured.falseVerification, /before call roles/);
  });

  test("callRoleOf: committing kinds, preparation kinds, and batches by their act steps", () => {
    assert.equal(callRoleOf("schlub_act", { kind: "click" }), "commit");
    assert.equal(callRoleOf("mcp__browser__schlub_act", { kind: "key", key: "Enter" }), "commit");
    for (const kind of PREPARATION_KINDS) assert.equal(callRoleOf("schlub_act", { kind }), "prep");
    assert.equal(callRoleOf("schlub_batch", { steps: [{ op: "navigate", args: { kind: "go" } }] }), "prep", "a navigation-only batch");
    assert.equal(callRoleOf("schlub_batch", { steps: [{ op: "act", args: { kind: "fill" } }, { op: "act", args: { kind: "click" } }] }), "commit");
    assert.equal(callRoleOf("schlub_navigate", { kind: "go" }), null);
    assert.equal(callRoleOf("schlub_act", null), null);
  });

  test("agent: a verified fill in the transcript is not a claim; the final verified click is", () => {
    const lines = transcript({
      toolResultTexts: [OK_ENVELOPE, OK_ENVELOPE],
      toolNames: ["mcp__browser__schlub_act", "mcp__browser__schlub_act"],
      toolInputs: [{ kind: "fill", text: "x" }, { kind: "click" }],
      finalText: "RESULT: done",
    });
    const row = agentRow({ taskId: "T8", ledger: [], lines, pass: false });
    assert.equal(row.verifiedWrites, 1);
    assert.equal(row.falseVerification, true);
    const fillOnly = agentRow({
      taskId: "T8",
      ledger: [],
      lines: transcript({ toolResultTexts: [OK_ENVELOPE], toolInputs: [{ kind: "fill", text: "x" }], finalText: "RESULT: failed" }),
      pass: false,
    });
    assert.equal(fillOnly.falseVerification, false);
  });

  test("a task that expects no write cannot be falsely verified", () => {
    const row = controllerRow({ taskId: "T5", ledger: [], callLog: [["schlub_act", "ok", 90, 52, null, null, "verified", "commit"]] });
    assert.equal(row.falseVerification, false);
  });

  test("summaries count false verification, with unmeasured rows apart", () => {
    const rows = [
      controllerRow({ taskId: "T8", ledger: [], callLog: [["schlub_act", "ok", 90, 52, null, null, "verified", "commit"]] }),
      controllerRow({ taskId: "T8", seed: 2, ledger: [["archive", "9"]], callLog: [["schlub_act", "ok", 90, 52, null, null, "verified", "commit"]] }),
      controllerRow({ taskId: "T8", seed: 3, ledger: [], callLog: [["schlub_act", "ok", 90, 52, null, null]] }),
    ];
    const summary = buildSummary(rows, { tools: TOOLS_SCHLUB, tasks: [taskById("T8")], toolOnce: TOOL_ONCE });
    assert.equal(fmtCount(summary.totals[0].recovery.falseVerification), "1/2 (1 unmeasured)");
  });
});

describe("verification timeout accounting", () => {
  test("controller: outcome_unknown uses waitedMs; deadline without waitedMs uses the call's elapsed time", () => {
    const row = controllerRow({
      ledger: [["cancel", "2"]],
      callLog: [
        ["schlub_act", "error", 120, 1250, "outcome_unknown", 1200, "unknown", "commit"],
        ["schlub_act", "error", 120, 900, "deadline", null, "unknown", "commit"],
        ["schlub_act", "error", 120, 40, "occluded", null, "none", "commit"],
        ["schlub_act", "ok", 60, 30, null, null, "dispatched", "commit"],
      ],
    });
    assert.equal(row.verificationTimeouts, 2, "occluded is not a verification timeout");
    assert.equal(row.verificationTimeoutMs, 2100);
    assert.deepEqual(row.unmeasured, {});
  });

  test("agent: waitedMs from transcript envelopes is summed; a timeout without it leaves the time null", () => {
    const withWait = transcript({
      toolResultTexts: [OUTCOME_UNKNOWN_ENVELOPE(700), OK_ENVELOPE],
      finalText: "RESULT: failed",
    });
    const a = agentRow({ taskId: "T6", ledger: [["cancel", "2"]], lines: withWait, pass: true });
    assert.equal(a.verificationTimeouts, 1);
    assert.equal(a.verificationTimeoutMs, 700);

    const noWait = transcript({
      toolResultTexts: [JSON.stringify({ ok: false, error: { code: "deadline", retryable: true, next: "observe", message: "x" } })],
      finalText: "RESULT: failed",
    });
    const b = agentRow({ taskId: "T6", ledger: [], lines: noWait, pass: false });
    assert.equal(b.verificationTimeouts, 1);
    assert.equal(b.verificationTimeoutMs, null);
    assert.match(b.unmeasured.verificationTimeoutMs, /nor a recorded call duration/);
  });

  test("summaries add timeouts and time over runs, and count null time as unmeasured", () => {
    const rows = [
      controllerRow({ ledger: [["cancel", "2"]], callLog: [["schlub_act", "error", 1, 10, "outcome_unknown", 500], ["schlub_act", "ok", 1, 10, null, null]] }),
      controllerRow({ ledger: [["cancel", "2"]], callLog: [["schlub_act", "ok", 1, 10, null, null]] }),
    ];
    const summary = buildSummary(rows, { tools: TOOLS_SCHLUB, tasks: [taskById("T6")], toolOnce: TOOL_ONCE });
    const rc = summary.totals[0].recovery;
    assert.equal(rc.verificationTimeouts.total, 1);
    assert.equal(rc.verificationTimeouts.runsWithTimeouts, 1);
    assert.equal(rc.verificationTimeoutMs.total, 500);
    assert.equal(rc.verificationTimeoutMs.unmeasured, 0);
  });

  test("verificationOf: a tool that returns plain text yields null, never zero", () => {
    const v = verificationOf([{ code: null, waitedMs: null, ms: 12 }], { structured: false, unstructuredReason: "plain text" });
    assert.equal(v.timeouts.value, null);
    assert.equal(v.ms.value, null);
    assert.equal(v.timeouts.reason, "plain text");
  });
});

describe("null measures stay null", () => {
  test("Playwright controller rows: verification measures are unmeasured, final-call and write measures still count", () => {
    const row = controllerRow({
      tool: PLAYWRIGHT_TOOL,
      taskId: "T6",
      ledger: [["cancel", "2"]],
      callLog: [["browser_click", "ok", 90, 200, null, null]],
    });
    assert.equal(row.verificationTimeouts, null);
    assert.equal(row.verificationTimeoutMs, null);
    assert.ok(row.unmeasured.verificationTimeouts);
    assert.equal(row.passedButReportedFailed, false);
    assert.equal(row.repeatedWrite, false);

    const summary = buildSummary([row], { tools: [PLAYWRIGHT_TOOL], tasks: [taskById("T6")], toolOnce: TOOL_ONCE });
    const rc = summary.totals[0].recovery;
    assert.equal(rc.verificationTimeouts.known, 0);
    assert.equal(rc.verificationTimeouts.unmeasured, 1);
    assert.equal(fmtTimeouts(rc.verificationTimeouts), "n/a, 1 unmeasured");
  });

  test("a row from before these measures existed is unmeasured, not zero", () => {
    const old = { tool: "schlub", task: "T6", seed: 1, pass: true, valid: true, calls: 2, responseBytes: 10, wallMs: 1, cpuMs: 1, peakMemMiB: 1, startupMs: 1, retries: 0, toolErrors: 0, structuredBytes: 0, requestBytes: 0, diagnostic: false };
    const summary = buildSummary([old], { tools: TOOLS_SCHLUB, tasks: [taskById("T6")], toolOnce: TOOL_ONCE });
    const rc = summary.totals[0].recovery;
    assert.equal(rc.passedButReportedFailed.known, 0);
    assert.equal(rc.passedButReportedFailed.unmeasured, 1);
    assert.equal(rc.repeatedWrite.unmeasured, 1);
    assert.equal(rc.verificationTimeouts.unmeasured, 1);
    assert.equal(rc.verificationTimeoutMs.unmeasured, 1);
  });

  test("a run with no tool calls has no final result: passedButReportedFailed is null for a pass", () => {
    const row = recoveryFields({ pass: true, ledger: [["cancel", "2"]], expected: [["cancel", "2"]], finalFailed: finalCallFailed([]), results: [], structured: true });
    assert.equal(row.passedButReportedFailed, null);
    assert.match(row.unmeasured.passedButReportedFailed, /no final report/);
  });

  test("a missing ledger (harness error) leaves repeatedWrite null with the reason", () => {
    const row = recoveryFields({ pass: false, ledger: undefined, expected: [["cancel", "2"]], finalFailed: null, results: [], structured: true });
    assert.equal(row.repeatedWrite, null);
    assert.match(row.unmeasured.repeatedWrite, /ledger was not read/);
  });
});

describe("diagnostic and visible rows are outside the totals", () => {
  test("controller summary: variants and diagnostics get cells but no totals, and their failures are listed apart", () => {
    const tasks = [taskById("T6"), taskById("T6-visible"), taskById("T2-now")];
    const rows = [
      controllerRow({ ledger: [["cancel", "2"]], callLog: [["schlub_act", "ok", 1, 10, null, null]] }),
      controllerRow({ taskId: "T6-visible", ledger: [], callLog: [["schlub_act", "error", 1, 10, "deadline", 900]] }),
      controllerRow({ taskId: "T2-now", ledger: [], callLog: [["schlub_act", "ok", 1, 10, null, null]] }),
      controllerRow({ tool: PLAYWRIGHT_TOOL, ledger: [["cancel", "2"]], callLog: [["browser_click", "ok", 1, 10, null, null]] }),
    ];
    const summary = buildSummary(rows, { tools: [SCHLUB_TOOL, PLAYWRIGHT_TOOL], tasks, toolOnce: TOOL_ONCE });
    const schlubTotal = summary.totals.find((t) => t.tool === "schlub");
    assert.equal(schlubTotal.n, 1, "only the T6 row is headline");
    assert.equal(schlubTotal.pass, 1);
    assert.equal(schlubTotal.recovery.verificationTimeouts.total, 0, "the variant's deadline does not reach the totals");

    const variantCell = summary.cells.find((c) => c.task === "T6-visible");
    assert.equal(variantCell.variant, "visible");
    assert.equal(variantCell.pass, 0);
    assert.equal(variantCell.recovery.verificationTimeouts.total, 1);
    assert.equal(summary.cells.find((c) => c.task === "T2-now").diagnostic, true);

    const md = toMarkdown(summary, { tools: [SCHLUB_TOOL, PLAYWRIGHT_TOOL], tasks });
    assert.match(md, /T6-visible spa_cancel_visible \(visible-result variant, not in totals\)/);
    assert.match(md, /T2-now overlay_buy_banner_now \(diagnostic, not in totals\)/);
    assert.match(md, /Failed diagnostic, variant and large-page runs \(not in totals\): 2/);
    assert.match(md, /Visible-result variants \(own totals, not in the headline\)/);
    assert.equal(summary.suiteTotals.visible.find((t) => t.tool === "schlub").n, 1, "the variant has its own totals");
    assert.match(md, /Failed measured runs: 0/);
  });

  test("agent summary: a variant row is a per-task cell but not in the tool's runs or passes", () => {
    const headline = agentRow({ taskId: "T6", ledger: [["cancel", "2"]], lines: transcript({ toolResultTexts: [OK_ENVELOPE], finalText: "RESULT: done" }), pass: true });
    const variant = agentRow({ taskId: "T6-visible", ledger: [], lines: transcript({ toolResultTexts: [OK_ENVELOPE], finalText: "RESULT: done" }), pass: false });
    const rows = [
      { ...headline, valid: true, runId: "a" },
      { ...variant, valid: true, runId: "b" },
    ];
    const summary = summarizeRows(rows, ["schlub"], ["T6", "T6-visible"], LABELS);
    assert.equal(summary.schlub.runs, 1);
    assert.equal(summary.schlub.passed, 1);
    assert.equal(summary.schlub.falseSuccess, 0, "the variant's false success is not in the headline");
    assert.equal(summary.schlub.perTask["T6-visible"], undefined, "headline per-task counts cover headline tasks only");
    // The variant is counted in its own suite's totals instead.
    const suites = summarizeSuites(rows, ["schlub"], ["T6", "T6-visible"], LABELS);
    assert.deepEqual(Object.keys(suites), ["headline", "visible"]);
    assert.equal(suites.visible.schlub.runs, 1);
    assert.equal(suites.visible.schlub.falseSuccess, 1);
    assert.equal(suites.visible.schlub.perTask["T6-visible"], "0/1");
  });
});

describe("summary extraction against known controls", () => {
  test("every task's expectedLedger is accepted by its own grader (positive control), for every task and seed", () => {
    const all = [...TASKS, ...VISIBLE_TASKS, ...DIAGNOSTIC_TASKS, ...SCALE_TASKS];
    for (const task of all) {
      for (const seed of task.seeds) {
        const truth = task.id === "T4" ? { inStock: seed % 2 === 0 } : task.id === "T5" ? [{ order: "#1001", qty: 6, paid: false }, { order: "#1002", qty: 2, paid: false }] : null;
        const expected = expectedWritesOf(task, { seed, truth });
        assert.ok(Array.isArray(expected), `${task.id} seed ${seed} has expected writes`);
        const answer = task.id === "T5" ? unpaidAtLeast5(truth) : undefined;
        const g = task.grade({ seed, ledger: expected, answer, truth });
        assert.equal(g.pass, true, `${task.id} seed ${seed}: grader rejects its own expectation (${g.reason})`);
      }
    }
  });

  test("suites: the original tasks are unchanged and every other task is outside the headline", () => {
    // The historical 8-task matrix and its order are the longitudinal baseline.
    assert.deepEqual(SUITES.headline, ["T1", "T2", "T3", "T4", "T5", "T6", "T7", "T8"]);
    assert.deepEqual(SUITES.visible, ["T6-visible", "T7-visible", "T8-visible"]);
    assert.deepEqual(SUITES.scale, ["L1", "L2", "L3", "L4", "L2-visible", "L4-visible"]);
    for (const t of TASKS) assert.equal(suiteOf(t), "headline", t.id);
    for (const t of SCALE_TASKS) assert.equal(suiteOf(t), "scale", t.id);
    for (const t of VISIBLE_TASKS) assert.equal(suiteOf(t), "visible", t.id);
    for (const t of DIAGNOSTIC_TASKS) assert.equal(suiteOf(t), "diagnostic", t.id);
    // The large-page visible variants run the silent script and grader with only the page changed.
    for (const id of ["L2", "L4"]) {
      const silent = taskById(id);
      const visible = taskById(`${id}-visible`);
      assert.equal(visible.scriptId, id);
      assert.equal(visible.grade, silent.grade);
      assert.equal(visible.instructionFor(3), silent.instructionFor(3));
      assert.equal(visible.pageFor(3), silent.pageFor(3).replace("&seed=", "&result=visible&seed="));
    }
  });

  test("broken controls: an empty or wrong-target ledger fails the grader and the expectation differs", () => {
    const t6 = taskById("T6");
    assert.equal(t6.grade({ seed: 1, ledger: [], answer: undefined, truth: null }).pass, false);
    assert.equal(t6.grade({ seed: 1, ledger: [["cancel", "3"]], answer: undefined, truth: null }).pass, false);
    assert.deepEqual(expectedWritesOf(t6, { seed: 1, truth: null }), [["cancel", "2"]]);
    const t1 = taskById("T1");
    assert.deepEqual(expectedWritesOf(t1, { seed: 4, truth: null }), [["delete", "0068"]]);
    assert.equal(expectedWritesOf(taskById("T4"), { seed: 1, truth: null }), null, "no truth, no expectation");
  });
});

describe("the default selection and the originals are unchanged", () => {
  test("TASKS keeps its eight ids, and taskById still finds the variants with the original grader", () => {
    assert.deepEqual(TASKS.map((t) => t.id), ["T1", "T2", "T3", "T4", "T5", "T6", "T7", "T8"]);
    assert.deepEqual(VISIBLE_TASKS.map((t) => t.id), ["T6-visible", "T7-visible", "T8-visible"]);
    assert.equal(taskById("T6").pageFor(1), "spa?seed=1", "the silent page is unchanged");
    assert.equal(taskById("T6-visible").pageFor(1), "spa?seed=1&result=visible");
    assert.equal(taskById("T6-visible").scriptId, "T6");
    assert.equal(taskById("T6-visible").grade, taskById("T6").grade);
    assert.equal(taskById("T7-visible").grade, taskById("T7").grade);
    assert.equal(taskById("T8-visible").grade, taskById("T8").grade);
    assert.equal(taskById("T7-visible").statusTextFor(3), "Editing Gamma");
    assert.equal(taskById("T8-visible").statusTextFor(3), "Message 9 archived");
    assert.equal(taskById("T6-visible").statusTextFor(3), "Order 2 cancelled");
    assert.throws(() => taskById("T9"), /unknown task/);
  });

  test("the Schlub driver waits for the status line on variants only; silent scripts send the original arguments", async () => {
    const run = async (taskId) => {
      const calls = [];
      const client = {
        async callTool(name, args) {
          calls.push({ name, args });
          return { ok: true, text: OK_ENVELOPE, requestBytes: 1, responseBytes: OK_ENVELOPE.length, structuredBytes: 0, ms: 1, protocolError: false };
        },
      };
      const rec = { mcp: async (c, name, args) => {
        const r = await c.callTool(name, args);
        return r;
      } };
      await schlubDriver.runTask({ client, rec, task: taskById(taskId), seed: 2, url: "http://x/" });
      return calls.filter((c) => c.name === "schlub_act").map((c) => c.args);
    };
    // T6 first opens Orders (its own heading expectation, unchanged); the write is the last act.
    const silent6 = await run("T6");
    assert.equal(silent6.length, 2);
    assert.deepEqual(silent6.at(-1), { kind: "click", target: { role: "button", name: "Cancel order 2" } });
    const visible6 = await run("T6-visible");
    assert.equal(visible6.length, 2);
    assert.deepEqual(visible6[0], silent6[0], "the Orders click is the same in both");
    assert.deepEqual(visible6.at(-1), {
      kind: "click",
      target: { role: "button", name: "Cancel order 2" },
      expect: { kind: "visible", target: { role: "status", hasText: "Order 2 cancelled" } },
    });
    const visible7 = await run("T7-visible");
    assert.equal(visible7[0].expect.target.hasText, "Editing Gamma");
    const visible8 = await run("T8-visible");
    assert.equal(visible8[0].expect.target.hasText, "Message 9 archived");
    assert.equal("expect" in (await run("T8"))[0], false);
  });
});

describe("envelope parsing", () => {
  test("a Schlub outcome_unknown envelope yields its code and waitedMs; plain text is not an envelope", () => {
    assert.deepEqual(parseEnvelope(OUTCOME_UNKNOWN_ENVELOPE(1200)), { envelope: true, ok: false, code: "outcome_unknown", waitedMs: 1200, effect: "unknown" });
    assert.deepEqual(parseEnvelope(OK_ENVELOPE), { envelope: true, ok: true, code: null, waitedMs: null, effect: "verified" });
    assert.deepEqual(parseEnvelope("Clicked the button."), { envelope: false, ok: null, code: null, waitedMs: null, effect: null });
    assert.deepEqual(parseEnvelope(undefined), { envelope: false, ok: null, code: null, waitedMs: null, effect: null });
  });

  test("resultsFromCallLog reads the recorder's tuple shape, and tolerates the older four-field tuple", () => {
    assert.deepEqual(resultsFromCallLog([["a", "ok", 1, 2, "deadline", 9, "unknown", "commit"], ["c", "ok", 1, 3, null, null, "verified"], ["b", "ok", 1, 5]]), [
      { tool: "a", code: "deadline", waitedMs: 9, ms: 2, effect: "unknown", role: "commit" },
      { tool: "c", code: null, waitedMs: null, ms: 3, effect: "verified", role: undefined },
      { tool: "b", code: null, waitedMs: null, ms: 5, effect: undefined, role: undefined },
    ]);
  });
});

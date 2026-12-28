// Tests for the S13 hypothesis measures (test-only, never shipped). Synthetic job directories
// only, written under os.tmpdir() at runtime and removed afterwards: no model, browser, fixture or
// sealed suite is read, and nothing under ~/schlub-bench is touched.

import { test, after } from "node:test";
import assert from "node:assert/strict";
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import {
  PAIRED_MEASURES,
  capabilityUses,
  invalidRequestCount,
  jobMeasures,
  parseArgs,
  s13Markdown,
  s13Measures,
  silentTaskIds,
  verifiedToUnknown,
} from "./s13-measures.mjs";
import { BaselineError, claudeCalls, loadJob } from "./baseline-report.mjs";
import { TASKS } from "../tasks.mjs";

const ROOT = mkdtempSync(join(tmpdir(), "s13-measures-test-"));
after(() => rmSync(ROOT, { recursive: true, force: true }));

let counter = 0;
/** A valid Schlub row with every figure the measures read; `extra` overrides any field. */
function row(task, seed, extra = {}) {
  return {
    tool: "schlub",
    harness: "claude-code",
    model: "claude-haiku-5-5",
    runId: `r${++counter}`,
    task,
    seed,
    suite: "headline",
    valid: true,
    pass: true,
    outcome: "completed",
    modelRequests: 4,
    toolCalls: 4,
    totalInputTokens: 1000,
    inputTokens: 10,
    outputTokens: 100,
    wallMs: 5000,
    verifiedWrites: 0,
    falseSuccess: false,
    falseVerification: false,
    falseVerificationAny: false,
    repeatedWrite: false,
    workarounds: { total: 0 },
    flow: { readAfterNavigate: 1, readAfterWrite: 0, errors: 0, recoveryLoops: 0, longestErrorRun: 0, callsAfterFirstError: 0 },
    ...extra,
  };
}

/** A synthetic job directory: manifest.json, runs.jsonl and transcripts/ (optional per-file lines). */
function makeJob(name, { experiments = [], rows = [], transcripts = {}, sha = "s1", commit = "c0ffee" } = {}) {
  const dir = join(ROOT, name);
  mkdirSync(join(dir, "transcripts"), { recursive: true });
  writeFileSync(
    join(dir, "manifest.json"),
    JSON.stringify({
      harness: "claude-code",
      model: "claude-haiku-5-5",
      suite: "headline",
      schlubExperiments: experiments,
      repo: { commit, dirty: false },
      binaries: { schlub: { sha256: sha }, fixture: { sha256: "f1" } },
    }),
  );
  writeFileSync(join(dir, "runs.jsonl"), rows.map((r) => JSON.stringify(r)).join("\n") + "\n");
  for (const [file, lines] of Object.entries(transcripts)) {
    writeFileSync(join(dir, "transcripts", file), lines.map((l) => JSON.stringify(l)).join("\n") + "\n");
  }
  return dir;
}

const toolUse = (id, name, input) => ({ type: "assistant", message: { id: `m-${id}`, content: [{ type: "tool_use", id, name, input }] } });
const toolResult = (id, content) => ({ type: "user", message: { role: "user", content: [{ type: "tool_result", tool_use_id: id, content }] } });
/** Transcript lines are JSON text, as a transcript file holds them. */
const asText = (objects) => objects.map((o) => JSON.stringify(o));

test("pairs by task and seed, leaves out invalid rows, and takes the arm minus control mean", () => {
  const base = makeJob("pair-base", {
    rows: [row("T1", 1, { modelRequests: 4 }), row("T1", 2, { modelRequests: 4 }), row("T2", 1, { modelRequests: 5 })],
  });
  const arm = makeJob("pair-arm", {
    experiments: ["orient"],
    rows: [
      row("T1", 1, { modelRequests: 2 }),
      row("T1", 2, { modelRequests: 3 }),
      row("T2", 1, { modelRequests: 5 }),
      // Invalid rows never pair: this one would otherwise change the T1 seed 2 difference.
      row("T1", 2, { valid: false, modelRequests: 99 }),
      // Arm row with no control row: counted as unpaired, never dropped silently.
      row("T3", 1, { modelRequests: 1 }),
    ],
  });
  const report = s13Measures(loadJob(base), [loadJob(arm)]);
  const a = report.arms[0];
  assert.equal(a.pairs, 3);
  assert.equal(a.unpairedArm, 1);
  assert.equal(a.unpairedBase, 0);
  assert.equal(a.tasks, 2);
  const d = a.differences.modelRequests;
  // Differences -2, -1 and 0: mean -1 over three pairs in two tasks.
  assert.equal(d.mean, -1);
  assert.equal(d.pairs, 3);
  assert.equal(d.tasks, 2);
  assert.ok(d.lo <= d.hi);
  // Success is 0 or 1 per row, scaled to points: both sides succeed on every pair, so no change.
  assert.equal(a.differences.success.mean, 0);
  assert.deepEqual(PAIRED_MEASURES.map((m) => m.key).slice(0, 2), ["success", "modelRequests"]);
});

test("per-success figures count failed attempts over the successes, as the gate does", () => {
  const job = makeJob("per-success", {
    rows: [row("T1", 1, { totalInputTokens: 3000 }), row("T1", 2, { totalInputTokens: 1000, pass: false, outcome: "wrong" })],
  });
  const m = jobMeasures(loadJob(job));
  assert.equal(m.sessions, 2);
  assert.equal(m.successes, 1);
  // (3000 + 1000) tokens over one success.
  assert.equal(m.inputTokensPerSuccess, 4000);
  assert.equal(m.requestsWorst, 4);
  assert.equal(m.requestsP90, 4);
});

test("the control must have no experiment, the arm must have one, and the binaries must match", () => {
  const plain = makeJob("refuse-plain", { rows: [row("T1", 1)] });
  const plainArm = makeJob("refuse-plain-arm", { rows: [row("T1", 1)] });
  const orient = makeJob("refuse-orient", { experiments: ["orient"], rows: [row("T1", 1)] });
  const other = makeJob("refuse-other-build", { experiments: ["orient"], rows: [row("T1", 1)], sha: "s2" });
  assert.throws(() => s13Measures(loadJob(orient), [loadJob(plain)]), (e) => e instanceof BaselineError && /experiment arm/.test(e.message));
  assert.throws(() => s13Measures(loadJob(plain), [loadJob(plainArm)]), (e) => e instanceof BaselineError && /no Schlub experiment/.test(e.message));
  assert.throws(() => s13Measures(loadJob(plain), [loadJob(other)]), (e) => e instanceof BaselineError && /Schlub binar/.test(e.message));
});

test("H6 takes wall time only from silent-result tasks, and their medians per side", () => {
  const silent = silentTaskIds();
  assert.ok(silent.has("T6"));
  assert.ok(!silent.has("T1"));
  assert.ok(!silent.has("L2-visible"));
  const base = makeJob("h6-base", { rows: [row("T1", 1, { wallMs: 1000 }), row("T6", 1, { wallMs: 10000 }), row("T6", 2, { wallMs: 20000 })] });
  const arm = makeJob("h6-arm", {
    experiments: ["orient"],
    rows: [row("T1", 1, { wallMs: 9000 }), row("T6", 1, { wallMs: 9000 }), row("T6", 2, { wallMs: 17000 })],
  });
  const h6 = s13Measures(loadJob(base), [loadJob(arm)]).arms[0].h6;
  // T1's +8000 ms is outside H6. T6 differences: -1000 and -3000, mean -2000 over two pairs.
  assert.equal(h6.pairs, 2);
  assert.equal(h6.tasks, 1);
  assert.equal(h6.wallDifferenceMs.mean, -2000);
  assert.equal(h6.medianWallMs.base, 15000);
  assert.equal(h6.medianWallMs.arm, 13000);
});

test("verified to unknown lists pairs where the control had more verified writes", () => {
  const pair = (task, seed, b, a) => ({ task, seed, base: { verifiedWrites: b }, arm: { verifiedWrites: a } });
  const v = verifiedToUnknown([pair("T1", 1, 1, 0), pair("T1", 2, 0, 1), pair("T6", 1, null, 0), pair("T7", 1, 2, 2)]);
  assert.equal(v.count, 1);
  assert.equal(v.measuredPairs, 3);
  assert.equal(v.unmeasuredPairs, 1);
  assert.deepEqual(v.pairs, [{ task: "T1", seed: 1, baseVerifiedWrites: 1, armVerifiedWrites: 0 }]);
});

test("then and until are read from a Claude transcript's tool inputs, not from navigate's until", () => {
  const lines = [
    toolUse("a", "mcp__browser__schlub_act", { kind: "click", then: [{ kind: "click" }] }),
    toolResult("a", '{"ok":true}'),
    toolUse("b", "mcp__browser__schlub_act", { kind: "click", then: [] }),
    toolResult("b", '{"ok":true}'),
    toolUse("c", "mcp__browser__schlub_observe", { until: { changed: true } }),
    toolResult("c", '{"ok":true}'),
    toolUse("d", "mcp__browser__schlub_navigate", { kind: "go", url: "x", until: "DOMContentLoaded" }),
    toolResult("d", '{"ok":true}'),
  ];
  const used = capabilityUses(claudeCalls(asText(lines)));
  assert.ok(used.has("then"));
  assert.ok(used.has("until"));
  // Only the navigate carries its own until, so an empty then does not count and a navigate until is not the observe one.
  const navOnly = capabilityUses(claudeCalls(asText(lines.slice(6))));
  assert.ok(!navOnly.has("until"));
  assert.ok(!navOnly.has("then"));
  const emptyThen = capabilityUses(claudeCalls(asText(lines.slice(2, 4))));
  assert.ok(!emptyThen.has("then"));
});

test("then and until are counted per session in a job, Claude and Codex alike", () => {
  const claudeLines = [toolUse("a", "mcp__browser__schlub_act", { kind: "click", then: [{ kind: "click" }] }), toolResult("a", '{"ok":true}')];
  const codexLines = [
    { type: "item.started", item: { id: "i1", type: "mcp_tool_call", server: "browser", tool: "schlub_observe", arguments: { until: "idle" }, result: null, status: "in_progress" } },
    { type: "item.completed", item: { id: "i1", type: "mcp_tool_call", server: "browser", tool: "schlub_observe", arguments: { until: "idle" }, result: { content: [{ type: "text", text: '{"ok":true}' }] }, status: "completed" } },
  ];
  const job = makeJob("compact-job", {
    experiments: ["compact-tools"],
    rows: [row("T1", 1), row("T2", 1), row("T3", 1, { harness: "codex" })],
    transcripts: { "schlub-T1-s1.jsonl": claudeLines, "codex-schlub-T3-s1.jsonl": codexLines },
  });
  const m = jobMeasures(loadJob(job));
  assert.equal(m.transcripts.readable, 2);
  assert.equal(m.transcripts.unreadable, 1);
  assert.equal(m.transcripts.capabilities.then, 1);
  // The Codex session's observe carries an until: it is a compact observe in the Codex transcript too.
  assert.equal(m.transcripts.capabilities.until, 1);
});

test("invalid_request results: Schlub results only, each counted once, Claude and Codex", () => {
  const lines = [
    toolUse("a", "mcp__browser__schlub_act", { kind: "click" }),
    toolResult("a", '{"ok":false,"error":{"code":"invalid_request"}}'),
    toolUse("b", "Bash", { command: "ls" }),
    toolResult("b", "invalid_request appears in shell output"),
    toolUse("c", "mcp__browser__schlub_observe", {}),
    toolResult("c", [{ type: "text", text: '{"ok":false,"error":{"code":"invalid_request"}}' }]),
    toolUse("d", "mcp__browser__schlub_act", { kind: "click" }),
    toolResult("d", '{"ok":true}'),
  ];
  assert.equal(invalidRequestCount(asText(lines), "claude-code"), 2);
  const codex = [
    { type: "item.completed", item: { id: "x", type: "mcp_tool_call", server: "browser", tool: "schlub_act", result: { content: [{ type: "text", text: "invalid_request" }] } } },
    { type: "item.completed", item: { id: "x", type: "mcp_tool_call", server: "browser", tool: "schlub_act", result: { content: [{ type: "text", text: "invalid_request" }] } } },
    { type: "item.completed", item: { id: "y", type: "mcp_tool_call", server: "other", tool: "search", result: { content: [{ type: "text", text: "invalid_request" }] } } },
  ].map((l) => JSON.stringify(l));
  assert.equal(invalidRequestCount(codex, "codex"), 1);
});

test("the Markdown tables have one column count per table, and the summary holds no full paths", () => {
  const base = makeJob("md-base", { rows: [row("T1", 1), row("T6", 1), row("T6", 2, { outcome: "wrong", pass: false, verifiedWrites: 1 })] });
  const arm = makeJob("md-arm", { experiments: ["orient"], rows: [row("T1", 1, { verifiedWrites: 0 }), row("T6", 1), row("T6", 2, { verifiedWrites: 0, wallMs: 4000 })] });
  const report = s13Measures(loadJob(base), [loadJob(arm)]);
  const md = s13Markdown(report);
  const lines = md.split("\n");
  let table = null;
  for (let i = 0; i < lines.length; i++) {
    const line = lines[i];
    if (!line.startsWith("|")) {
      table = null;
      continue;
    }
    const cols = (line.match(/\|/g) ?? []).length;
    if (!table) table = cols;
    else assert.equal(cols, table, `table row ${i + 1} has ${cols} pipes, header has ${table}: ${line}`);
  }
  // Job labels are the last three path components, so the arm is matched by its label suffix.
  assert.match(md, /## Paired differences: \S*md-arm \(orient\) minus control/);
  assert.match(md, /## H6: silent-result tasks/);
  assert.match(md, /- \S*md-arm \(orient\): 1 of 3 measured pairs/);
  assert.ok(!JSON.stringify(report).includes(ROOT));
  assert.ok(!md.includes(ROOT));
});

test("the command line: all options given once, a value each; usage errors exit 2", () => {
  const a = parseArgs(["--base", "/x/control", "--arm", "/x/orient", "--arm", "/x/compact", "--out", "/x/out"]);
  assert.deepEqual(a, { base: "/x/control", arms: ["/x/orient", "/x/compact"], out: "/x/out" });
  const usage = (argv) => {
    try {
      parseArgs(argv);
    } catch (e) {
      return e;
    }
    return null;
  };
  for (const argv of [
    ["--base", "/x/control", "--out", "/x/out"],
    ["--arm", "/x/orient", "--out", "/x/out"],
    ["--base", "/x/c", "--arm", "/x/o"],
    ["--base", "/x/c", "--base", "/x/d", "--arm", "/x/o", "--out", "/x/out"],
    ["--base", "/x/c", "--arm", "--out", "/x/out"],
    ["--base", "/x/c", "--arm", "/x/o", "--out", "/x/out", "--bogus"],
  ]) {
    const e = usage(argv);
    assert.ok(e instanceof BaselineError, `expected a usage error for ${argv.join(" ")}`);
    assert.equal(e.exitCode, 2);
  }
});

test("the H6 task set is exactly the silentResult tasks of tasks.mjs (the headline ones)", () => {
  const fromTasks = TASKS.filter((t) => t.silentResult === true).map((t) => t.id).sort();
  assert.deepEqual(fromTasks, ["T6", "T7", "T8"]);
  for (const id of fromTasks) assert.ok(silentTaskIds().has(id));
  assert.ok(silentTaskIds().has("L2") && silentTaskIds().has("L4"));
  assert.ok(!silentTaskIds().has("L2-visible") && !silentTaskIds().has("L4-visible"));
});

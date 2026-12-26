// Tests for the cross-arm baseline report (S13). Synthetic jobs and transcripts only: every job
// is written to a temporary directory, and nothing real is read.

import { test, before, after } from "node:test";
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync, readdirSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import {
  BaselineError,
  buildReport,
  checkJobs,
  claudeCalls,
  clip,
  codexCalls,
  collectSessions,
  isSilentTask,
  loadJob,
  replyOf,
  scrub,
  scriptedOptimum,
  sessionFacts,
  writeReport,
} from "./baseline-report.mjs";

const HERE = dirname(fileURLToPath(import.meta.url));
const CLI = join(HERE, "baseline-report.mjs");
const COMMIT = "9ac3c8faba72c98557022f848ee7fb9cf87e82c3";
const SCHLUB_SHA = "99c2dddc26a5d2455248ce6777c099695b949fa835d5bbf2b8ff988d64b25f74";
const FIXTURE_SHA = "bfcb6d3510cc653476c0d0cd824d3f86e6ea168f55efc4af984406712b2f3aab";
const HAIKU = "claude-code · claude-haiku-5-5";

let root;
let seq = 0;
before(() => {
  root = mkdtempSync(join(tmpdir(), "baseline-report-test-"));
});
after(() => {
  rmSync(root, { recursive: true, force: true });
});

/** A valid row of a Claude Code Schlub session; override any field. */
function row(over = {}) {
  seq++;
  return {
    runId: `run-${seq}`,
    tool: "schlub",
    harness: "claude-code",
    model: "claude-haiku-5-5",
    task: "T4",
    seed: 1,
    rulesVersion: 1,
    valid: true,
    pass: true,
    outcome: "completed",
    outcomeDetail: null,
    outcomeReport: null,
    claimedDone: true,
    reason: "ok",
    suite: "headline",
    wallMs: 10000,
    apiMs: 6000,
    cpuMs: 1000,
    peakMemMiB: 200,
    leftoverProcesses: 0,
    modelRequests: 4,
    toolCalls: 4,
    totalInputTokens: 100000,
    outputTokens: 1000,
    optimumUses: ["batch", "when", "expect"],
    capabilities: [],
    workarounds: { script: 0, shellFetch: 0, screenshot: 0, switchTool: 0, repeatedReads: 0, total: 0 },
    flow: { readAfterNavigate: 0, readAfterWrite: 0, errors: 0, recoveryLoops: 0, longestErrorRun: 0, callsAfterFirstError: 0 },
    repeatedWrite: false,
    falseSuccess: false,
    passedButReportedFailed: false,
    ...over,
  };
}

/** A job directory: manifest, runs and (optionally) transcripts. Returns its path. */
function makeJob(name, { rows = [], manifest = {}, transcripts = {} } = {}) {
  const dir = join(root, name);
  mkdirSync(join(dir, "transcripts"), { recursive: true });
  const base = {
    repo: { commit: COMMIT, branch: "HEAD", dirty: false },
    binaries: { schlub: { sha256: SCHLUB_SHA }, fixture: { sha256: FIXTURE_SHA } },
    harness: "claude-code",
    harnessVersion: "2.1.358 (Claude Code)",
    model: "claude-haiku-5-5",
    chrome: "Google Chrome 159.0.8154.112",
    toolPins: { schlub: { version: "schlub 0.2.0" } },
    schlubExperiments: [],
    startedAt: "2026-12-26T01:00:00.000Z",
  };
  writeFileSync(join(dir, "manifest.json"), JSON.stringify({ ...base, ...manifest }, null, 2));
  writeFileSync(join(dir, "runs.jsonl"), rows.map((r) => JSON.stringify(r)).join("\n") + (rows.length ? "\n" : ""));
  for (const [file, lines] of Object.entries(transcripts)) writeFileSync(join(dir, "transcripts", file), lines.join("\n") + "\n");
  return dir;
}

/** The CLI, run as a process: its exit status and output. */
function cli(args) {
  try {
    const out = execFileSync(process.execPath, [CLI, ...args], { encoding: "utf8", stdio: ["ignore", "pipe", "pipe"] });
    return { status: 0, out, err: "" };
  } catch (e) {
    return { status: e.status, out: e.stdout ?? "", err: e.stderr ?? "" };
  }
}

// Claude Code stream-json lines.
const toolUse = (id, name, input = {}) => JSON.stringify({ type: "assistant", message: { id: `msg-${id}`, content: [{ type: "tool_use", id, name, input }] } });
const toolResult = (id, text, isError = false) => JSON.stringify({ type: "user", message: { content: [{ type: "tool_result", tool_use_id: id, is_error: isError, content: text }] } });
const env = (fields) => JSON.stringify({ v: 1, ...fields });

// Codex `exec --json` lines.
const itemStart = (id, server, tool, args = {}) => JSON.stringify({ type: "item.started", item: { id, type: "mcp_tool_call", server, tool, arguments: args, result: null, error: null, status: "in_progress" } });
const itemDone = (id, server, tool, text, status = "completed") =>
  JSON.stringify({ type: "item.completed", item: { id, type: "mcp_tool_call", server, tool, arguments: {}, result: { content: [{ type: "text", text }] }, error: null, status } });
const codeCell = (id) => JSON.stringify({ type: "item.completed", item: { id, type: "tool_call", tool: "exec" } });

test("per-success figures count a failed session, and a missing measure is a lower bound", async () => {
  const dir = makeJob("per-success", {
    rows: [
      row({ modelRequests: 4, totalInputTokens: 100000, outputTokens: 1000, wallMs: 10000 }),
      row({ seed: 2, pass: false, outcome: "wrong", claimedDone: true, reason: "ledger differs", modelRequests: 8, totalInputTokens: 300000, outputTokens: 3000, wallMs: 30000 }),
    ],
  });
  const report = await buildReport([loadJob(dir)], { optimum: async () => ({ measured: true, scriptId: "T4", calls: 2 }) });
  const arm = report.json.sections["2"].all.schlub.arms.find((a) => a.arm === HAIKU);
  assert.equal(arm.successes, 1);
  assert.equal(arm.valid, 2);
  assert.equal(arm.successRate, 0.5);
  assert.equal(arm.requestsPerSuccess, 12, "(4 + 8) requests over one success");
  assert.equal(arm.inputTokensPerSuccess, 400000);
  assert.equal(arm.outputTokensPerSuccess, 4000);
  assert.equal(arm.wallSecondsPerSuccess, 40);
  assert.equal(arm.requestsPartial, false);
  assert.equal(arm.reference, true, "the only arm is its tool's reference");

  // A valid session without a request count makes the requests figure a lower bound.
  const partialDir = makeJob("per-success-partial", {
    rows: [row({ modelRequests: 4, totalInputTokens: 100000 }), row({ seed: 2, pass: false, outcome: "out_of_budget", modelRequests: null, totalInputTokens: 50000 })],
  });
  const partial = await buildReport([loadJob(partialDir)], { optimum: async () => ({ measured: true, scriptId: "T4", calls: 2 }) });
  const p = partial.json.sections["2"].all.schlub.arms[0];
  assert.equal(p.requestsPartial, true);
  assert.equal(p.requestsPerSuccess, 4);
  assert.equal(p.inputTokensPerSuccess, 150000);
  assert.match(partial.markdown, /≥ 4\.00/);
});

test("jobs with different commits, binaries, rules versions or run IDs are refused", () => {
  const a = makeJob("refuse-a", { rows: [row()] });
  const b = makeJob("refuse-b", { rows: [row()], manifest: { repo: { commit: "0000000000000000000000000000000000000000", dirty: false } } });
  const commit = cli(["--out", join(root, "out-1"), a, b]);
  assert.equal(commit.status, 1);
  assert.match(commit.err, /repo commit/);
  assert.match(commit.err, /refuse-b/, "the refusal names the job by its basename");
  assert.equal(commit.err.includes(root), false, "no full path in the message");

  const c = makeJob("refuse-c", { rows: [row()], manifest: { binaries: { schlub: { sha256: "0".repeat(64) }, fixture: { sha256: FIXTURE_SHA } } } });
  const binary = cli(["--out", join(root, "out-2"), a, c]);
  assert.equal(binary.status, 1);
  assert.match(binary.err, /Schlub binary/);

  const noRuns = join(root, "no-runs");
  mkdirSync(noRuns);
  writeFileSync(join(noRuns, "manifest.json"), "{}");
  const missing = cli(["--out", join(root, "out-3"), noRuns]);
  assert.equal(missing.status, 1);
  assert.match(missing.err, /no-runs has no runs\.jsonl/);

  const again = makeJob("refuse-d", { rows: [{ ...row(), runId: "shared" }] });
  const other = makeJob("refuse-e", { rows: [{ ...row(), runId: "shared" }] });
  assert.throws(() => checkJobs([loadJob(again), loadJob(other)]), /run ID shared/);

  const mixed = makeJob("refuse-f", { rows: [row({ rulesVersion: 2 })] });
  assert.throws(() => checkJobs([loadJob(mixed), loadJob(a)]), /mix rules versions/);

  const twoArms = makeJob("refuse-g", { rows: [row(), row({ harness: "codex", model: "gpt-6-luna" })] });
  assert.throws(() => checkJobs([loadJob(twoArms)]), /one job holds one arm/);

  assert.equal(cli(["--out", join(root, "out-4")]).status, 2, "no job directory is a usage error");
  assert.throws(() => checkJobs([]), BaselineError);
  // The compatible pair still reports.
  assert.equal(cli(["--out", join(root, "out-5"), a]).status, 0);
});

test("Schlub errors are read from a Claude Code transcript and a Codex transcript", () => {
  const claude = [
    toolUse("c1", "mcp__browser__schlub_act", { kind: "click" }),
    toolResult("c1", env({ ok: false, effect: "unknown", elapsedMs: 10004, error: { code: "outcome_unknown", phase: "verify", retryable: false, next: "inspect_receipt", message: "the page said nothing" } }), true),
    toolUse("c2", "mcp__browser__schlub_observe", { view: "semantic" }),
    toolResult("c2", env({ ok: true, effect: "none", elapsedMs: 6, data: {} })),
    toolUse("c3", "mcp__browser__schlub_act", { kind: "click" }),
    toolResult("c3", env({ ok: false, effect: "none", elapsedMs: 9986, error: { code: "not_found", phase: "resolve", retryable: false, next: "observe", message: "no such button" } }), true),
  ];
  const calls = claudeCalls(claude);
  assert.deepEqual(calls.map((c) => c.tool), ["schlub_act", "schlub_observe", "schlub_act"]);
  const facts = sessionFacts(calls, { harness: "claude-code" });
  assert.deepEqual(
    facts.errors.map((e) => ({ code: e.code, phase: e.phase, elapsedMs: e.elapsedMs, nextTool: e.nextTool, after: e.after })),
    [
      { code: "outcome_unknown", phase: "verify", elapsedMs: 10004, nextTool: "schlub_observe", after: "read" },
      { code: "not_found", phase: "resolve", elapsedMs: 9986, nextTool: null, after: "ended" },
    ],
  );
  assert.equal(facts.replyMs, 10004 + 6 + 9986, "every Schlub reply's elapsedMs, failed or not");
  assert.equal(facts.failed, 2, "is_error results on Claude Code");

  const codex = [
    itemStart("x1", "browser", "schlub_act", { kind: "click" }),
    itemDone("x1", "browser", "schlub_act", env({ ok: false, effect: "none", elapsedMs: 120, error: { code: "occluded", phase: "resolve" } }), "failed"),
    itemStart("x2", "browser", "schlub_act", { kind: "click" }),
    itemDone("x2", "browser", "schlub_act", env({ ok: true, effect: "verified", elapsedMs: 40 })),
    codeCell("cell-1"),
    itemStart("x3", "browser", "browser_click", {}),
    itemDone("x3", "browser", "browser_click", "Error: element not found", "failed"),
    itemStart("x4", "browser", "schlub_observe", { view: "semantic" }),
  ];
  const cx = codexCalls(codex);
  assert.deepEqual(cx.map((c) => c.tool), ["schlub_act", "schlub_act", "browser_click", "schlub_observe"], "the code cell is not a call");
  assert.equal(cx[3].isError, null, "a call that never completed has an unknown result");
  const cf = sessionFacts(cx, { harness: "codex" });
  assert.deepEqual(
    cf.errors.map((e) => ({ code: e.code, phase: e.phase, elapsedMs: e.elapsedMs, after: e.after })),
    [{ code: "occluded", phase: "resolve", elapsedMs: 120, after: "retry" }],
    "the same tool again is a retry",
  );
  assert.equal(cf.failed, 2, "the failed Schlub call and the failed browser call");
  assert.equal(replyOf("not an envelope"), null);
});

test("error counts reach the report through transcripts named as the runner names them", async () => {
  // One job per arm: a job holds one arm (checkJobs).
  const claudeJob = makeJob("errors-claude", {
    rows: [row({ task: "T7", seed: 1, outcome: "completed" })],
    transcripts: {
      "schlub-T7-s1.jsonl": [
        toolUse("c1", "mcp__browser__schlub_act", {}),
        toolResult("c1", env({ ok: false, effect: "none", elapsedMs: 9986, error: { code: "not_found", phase: "resolve" } }), true),
      ],
    },
  });
  const codexJob = makeJob("errors-codex", {
    rows: [row({ harness: "codex", model: "gpt-6-luna", task: "T4", seed: 1 })],
    manifest: { harness: "codex", model: "gpt-6-luna", harnessVersion: "codex-cli 0.180.0", claude: null },
    transcripts: {
      "codex-schlub-T4-s1.jsonl": [
        itemStart("x1", "browser", "schlub_act", {}),
        itemDone("x1", "browser", "schlub_act", env({ ok: false, effect: "unknown", elapsedMs: 10004, error: { code: "outcome_unknown", phase: "verify" } }), "failed"),
        itemStart("x2", "browser", "schlub_observe", { view: "semantic" }),
        itemDone("x2", "browser", "schlub_observe", env({ ok: true, effect: "none", elapsedMs: 3 })),
      ],
    },
  });
  const jobs = [loadJob(claudeJob), loadJob(codexJob)];
  const sessions = collectSessions(jobs);
  assert.ok(sessions.every((s) => s.facts !== null), "both transcripts were found");
  const report = await buildReport(jobs, { optimum: async () => ({ measured: true, scriptId: "T4", calls: 2 }) });
  const codes = report.json.sections["4"].schlubByCode;
  const notFound = codes.find((c) => c.code === "not_found");
  assert.equal(notFound.errors, 1);
  assert.equal(notFound.deadlineWaits, 1, "9,986 ms is a deadline wait");
  assert.equal(notFound.after.ended, 1);
  const outcome = codes.find((c) => c.code === "outcome_unknown");
  assert.equal(outcome.after.read, 1, "the call after it was schlub_observe");
  assert.deepEqual(outcome.next, { schlub_observe: 1 });
  assert.equal(report.json.sections["4"].schlubTotals.find((t) => t.arm.startsWith("codex")).errors, 1);
});

test("the optimum is the script's call count; data-dependent scripts are unmeasured and excluded", async () => {
  assert.deepEqual(await scriptedOptimum("T4"), { measured: true, scriptId: "T4", calls: 2, reason: null }, "navigate, then one batch");
  assert.equal((await scriptedOptimum("T7")).calls, 2);
  assert.equal((await scriptedOptimum("L1")).calls, 3);
  assert.equal((await scriptedOptimum("L2-visible")).calls, 2, "a visible variant runs its original script");
  for (const id of ["T2-now", "T5", "L3", "L4-visible"]) {
    const o = await scriptedOptimum(id);
    assert.equal(o.measured, false, id);
    assert.match(o.reason, /page/, id);
  }
  assert.equal((await scriptedOptimum("held-out-9")).measured, false, "an unknown task is unmeasured");

  const dir = makeJob("optimum", {
    rows: [
      row({ task: "T4", toolCalls: 3 }),
      row({ task: "T2-now", seed: 1, toolCalls: 9, suite: "diagnostic" }),
    ],
  });
  const report = await buildReport([loadJob(dir)]);
  const s3 = report.json.sections["3"];
  assert.equal(s3.excludedSuccessfulSessions, 1);
  assert.deepEqual(s3.unmeasuredTasks.map((t) => t.task), ["T2-now"]);
  const measuredRow = s3.byArmTool.find((x) => x.tool === "schlub" && x.suite === "all");
  assert.equal(measuredRow.sessions, 1, "only the measured task counts");
  assert.equal(measuredRow.meanCalls, 3);
  assert.equal(measuredRow.meanOptimum, 2);
  assert.equal(measuredRow.meanExcess, 1);
  assert.equal(measuredRow.atOrBelowOptimumPlusOneShare, 1, "3 calls is within optimum + 1");
  assert.match(report.markdown, /Excluded successful sessions \(unmeasured tasks\): 1/);
});

test("discovery counts uses outside the optimum", async () => {
  const dir = makeJob("discovery", {
    rows: [
      row({ task: "T4", capabilities: ["batch", "find"], optimumUses: ["batch", "when", "expect"] }),
      row({ task: "T4", seed: 2, capabilities: [], optimumUses: ["batch", "when", "expect"] }),
    ],
  });
  const report = await buildReport([loadJob(dir)], { optimum: async () => ({ measured: true, scriptId: "T4", calls: 2 }) });
  const arm = report.json.sections["7"][HAIKU];
  const batch = arm.capabilities.find((c) => c.capability === "batch");
  assert.deepEqual([batch.eligible, batch.used, batch.rate], [2, 1, 0.5]);
  assert.equal(arm.capabilities.find((c) => c.capability === "find").usedWithoutOptimum, 1);
  assert.equal(arm.sessionsWithUnlistedCapability, 1);
});

test("outputs carry no path, address or token, and a failure reason is cut to 160 characters", async () => {
  const leaky = "grader saw /home/tester/private/notes.txt and /tmp/run-42/out and tester@example.com with sk-abcdefghijklmnop1234";
  const dir = makeJob("scrub", {
    rows: [
      row({ valid: false, outcome: "invalid", pass: false, invalidReason: `harness: ${leaky}`, outcomeDetail: `harness: ${leaky}`, reason: null }),
      row({ seed: 2, pass: false, outcome: "wrong", reason: `${"long text ".repeat(40)} ${leaky}`, claimedDone: false }),
    ],
  });
  const report = await buildReport([loadJob(dir)], { optimum: async () => ({ measured: true, scriptId: "T4", calls: 2 }) });
  for (const text of [report.markdown, JSON.stringify(report.json)]) {
    assert.equal(text.includes("/home/"), false);
    assert.equal(text.includes("/tmp/"), false);
    assert.equal(text.includes("@"), false);
    assert.equal(text.includes("tester"), false);
    assert.equal(text.includes("sk-abcdefghijklmnop1234"), false);
  }
  for (const r of report.json.sections["8"].rows) assert.ok(r.reason.length <= 160, `reason ${r.reason.length} chars`);
  assert.equal(scrub("a /home/x/y b /tmp/z c d@e.fr"), "a <home path> b <temp path> c <email>");
  assert.equal(clip("x".repeat(300)).length, 160);
  assert.equal(clip("line one\nline two").includes("\n"), false);
});

test("a job still being written: an unfinished last line is left out with a note; a bad middle line refuses", async () => {
  const live = makeJob("live", { rows: [row()] });
  writeFileSync(join(live, "runs.jsonl"), JSON.stringify(row()) + "\n" + '{"runId":"half');
  const job = loadJob(live);
  assert.equal(job.rows.length, 1);
  assert.equal(job.skippedPartialLine, true);
  const report = await buildReport([job], { optimum: async () => ({ measured: true, scriptId: "T4", calls: 2 }) });
  assert.ok(report.json.warnings.some((w) => /still being written/.test(w)));

  const broken = makeJob("broken", { rows: [row()] });
  writeFileSync(join(broken, "runs.jsonl"), '{"runId":"half\n' + JSON.stringify(row()) + "\n");
  assert.throws(() => loadJob(broken), /line 1 does not parse/);
});

test("the CLI writes both files into --out, names jobs by basename, and writes nothing into a job", () => {
  const a = makeJob("cli-a", { rows: [row()] });
  const b = makeJob("cli-b", { rows: [row({ task: "T7", seed: 1, model: "claude-opus-5-5" })], manifest: { model: "claude-opus-5-5" } });
  const before = readdirSync(a).sort().join(",");
  const out = join(root, "cli-out");
  const res = cli(["--out", out, a, b]);
  assert.equal(res.status, 0, res.err);
  assert.match(res.out, /wrote baseline-report\.md and baseline-report\.json: 2 sessions in 2 jobs/);
  const md = readFileSync(join(out, "baseline-report.md"), "utf8");
  const json = JSON.parse(readFileSync(join(out, "baseline-report.json"), "utf8"));
  assert.deepEqual(json.jobs.map((j) => j.job), ["cli-a", "cli-b"]);
  assert.deepEqual(Object.keys(json.counts).filter((k) => k !== "total").sort(), [HAIKU, "claude-code · claude-opus-5-5"].sort());
  assert.equal(json.commit, COMMIT);
  assert.equal(json.jobs[0].chrome, "Google Chrome 159.0.8154.112");
  assert.equal(json.jobs[0].harnessVersion, "2.1.358 (Claude Code)");
  for (const section of ["1", "2", "3", "4", "5", "6", "7", "8", "9"]) assert.ok(json.sections[section], `section ${section}`);
  assert.match(md, /^# S13 baseline report/);
  for (const heading of ["## 1. Replacement tables", "## 2. Model gap by tool", "## 3. Excess calls", "## 4. Errors and their cost", "## 5. Where time goes", "## 6. Resources", "## 7. Discovery", "## 8. Failures", "## 9. Stale references"]) {
    assert.ok(md.includes(heading), heading);
  }
  assert.equal(readdirSync(a).sort().join(","), before, "the job directory is unchanged");
});

test("writeReport writes exactly the two named files", () => {
  const dir = join(root, "write-only");
  const built = { markdown: "# x\n", json: { a: 1 } };
  assert.deepEqual(writeReport(built, dir), ["baseline-report.md", "baseline-report.json"]);
  assert.deepEqual(readdirSync(dir).sort(), ["baseline-report.json", "baseline-report.md"]);
});

test("replyOf keeps an error's message, the field its detail names, and a success's refs", () => {
  const invalid = replyOf(env({ ok: false, effect: "none", error: { code: "invalid_request", phase: "validate", message: "m", detail: { field: "dy" } } }));
  assert.equal(invalid.message, "m");
  assert.equal(invalid.field, "dy");
  assert.equal(replyOf(env({ ok: false, error: { code: "invalid_request", phase: "validate", message: "m", detail: null } })).field, null);
  assert.deepEqual(replyOf(env({ ok: true, data: { nodes: [{ ref: "e1" }, { inner: { ref: "e2" } }] } })).refs, ["e1", "e2"], "refs at any depth");
  assert.equal(replyOf(env({ ok: true, data: {} })).message, null, "a success has no message");
});

test("Section 4 gives up to two distinct example messages, cut to 140 characters, and counts invalid requests by field or message start", async () => {
  const longMessage = `Ref lookup failed: ${"the element list changed while the page was reloading ".repeat(5)}`;
  const scroll = "`scroll` needs either `to` (scroll until found) or a non-zero `dx`/`dy`, not both.";
  const fail = (id, code, phase, message, detail = null) => toolResult(id, env({ ok: false, effect: "none", elapsedMs: 2, error: { code, phase, message, detail } }), true);
  const dir = makeJob("examples", {
    rows: [row({ task: "T7", seed: 1 })],
    transcripts: {
      "schlub-T7-s1.jsonl": [
        toolUse("e1", "mcp__browser__schlub_act", {}),
        toolResult("e1", env({ ok: false, effect: "none", elapsedMs: 5, error: { code: "not_found", phase: "resolve", message: longMessage } }), true),
        toolUse("e2", "mcp__browser__schlub_act", {}),
        toolResult("e2", env({ ok: false, effect: "none", elapsedMs: 5, error: { code: "not_found", phase: "resolve", message: longMessage } }), true),
        toolUse("e3", "mcp__browser__schlub_act", {}),
        toolResult("e3", env({ ok: false, effect: "none", elapsedMs: 5, error: { code: "not_found", phase: "resolve", message: "no such button" } }), true),
        toolUse("e4", "mcp__browser__schlub_act", {}),
        fail("e4", "invalid_request", "validate", scroll),
        toolUse("e5", "mcp__browser__schlub_act", {}),
        fail("e5", "invalid_request", "validate", scroll, { field: "dy" }),
        toolUse("e6", "mcp__browser__schlub_act", {}),
        fail("e6", "invalid_request", "validate", "a different complaint"),
      ],
    },
  });
  const report = await buildReport([loadJob(dir)], { optimum: async () => ({ measured: true, scriptId: "T7", calls: 2 }) });
  const group = report.json.sections["4"].schlubByCode.find((g) => g.code === "not_found");
  assert.equal(group.errors, 3);
  assert.equal(group.examples.length, 2, "the repeated long message is shown once");
  assert.equal(group.examples[0].length, 140);
  assert.ok(group.examples[0].endsWith("…"));
  assert.equal(group.examples[1], "no such button");
  assert.equal(clip(longMessage, 140), group.examples[0]);
  assert.ok(report.markdown.includes('"no such button"'));
  assert.match(report.markdown, /Next call \(tool: count\) \| Examples \|/);

  const inv = report.json.sections["4"].invalidRequests;
  assert.equal(inv.length, 3);
  assert.deepEqual(inv.find((i) => i.keyKind === "field"), { arm: HAIKU, keyKind: "field", key: "dy", errors: 1, sessions: 1 }, "a named field");
  assert.equal(inv.find((i) => i.key === scroll.slice(0, 60)).errors, 1, "no field: the first 60 characters of the message");
  assert.equal(inv.find((i) => i.key === "a different complaint").keyKind, "message");
  assert.match(report.markdown, /Invalid requests: Schlub replies with invalid_request/);
});

test("Sections 2 and 3 split by suite, with a pooled row labelled all", async () => {
  const dir = makeJob("suites", {
    rows: [
      row({ task: "T4", seed: 1, suite: "headline", toolCalls: 2 }),
      row({ task: "T4", seed: 2, suite: "scale", toolCalls: 4, modelRequests: 8, totalInputTokens: 200000 }),
    ],
  });
  const report = await buildReport([loadJob(dir)], { optimum: async () => ({ measured: true, scriptId: "T4", calls: 2 }) });
  const s2 = report.json.sections["2"];
  assert.deepEqual(Object.keys(s2), ["headline", "scale", "all"]);
  assert.equal(s2.headline.schlub.arms[0].successes, 1);
  assert.equal(s2.scale.schlub.arms[0].successes, 1);
  assert.equal(s2.all.schlub.arms[0].successes, 2, "the pooled row counts both suites");
  assert.equal(s2.all.schlub.arms[0].requestsPerSuccess, 6, "(4 + 8) requests over two successes");
  assert.equal(s2.scale.schlub.arms[0].requestsPerSuccess, 8, "each suite is its own figure");
  assert.match(report.markdown, /\| scale \| Schlub \(MCP\) \| claude-code · claude-haiku-5-5 \| yes \| 1\/1 \(100\.0%\)/);

  const byArm = report.json.sections["3"].byArmTool;
  assert.deepEqual(byArm.map((x) => x.suite), ["headline", "scale", "all"]);
  assert.equal(byArm.find((x) => x.suite === "headline").meanExcess, 0);
  assert.equal(byArm.find((x) => x.suite === "scale").meanExcess, 2);
  assert.equal(byArm.find((x) => x.suite === "all").meanExcess, 1);
  assert.match(report.markdown, /\| scale \| claude-code · claude-haiku-5-5 \| Schlub \(MCP\) \| 1 \|/);
});

test("Section 5 counts sessions whose model time exceeds wall time, and says why wall minus model time is no overhead figure", async () => {
  const dir = makeJob("api", { rows: [row({ wallMs: 5000, apiMs: 8000 }), row({ seed: 2, wallMs: 9000, apiMs: 6000 })] });
  const report = await buildReport([loadJob(dir)], { optimum: async () => ({ measured: true, scriptId: "T4", calls: 2 }) });
  const entry = report.json.sections["5"].find((x) => x.tool === "schlub");
  assert.equal(entry.apiAboveWall, 1, "only the first session's model time is above its wall time");
  assert.match(report.markdown, /Sessions where apiMs > wallMs/);
  assert.match(report.markdown, /duration_api_ms \(apiMs\) can exceed the session's wall time/);
  assert.match(report.markdown, /server-measured tool time/);
});

test("stale references: the previous call, the calls since the ref was issued, and unknown when no issuing reply is found", async () => {
  const observed = env({ ok: true, effect: "none", elapsedMs: 4, data: { nodes: [{ ref: "e5", role: "button" }, { ref: "e6", role: "link" }] } });
  const stale = (ref, phase = "resolve") =>
    env({ ok: false, effect: "none", elapsedMs: 3, error: { code: "stale_ref", phase, retryable: true, next: "observe", message: `Ref ${ref} no longer points at the element it was issued for (the page changed). Observe again.` } });
  const dir = makeJob("stale", {
    rows: [row({ task: "T1", seed: 1 })],
    transcripts: {
      "schlub-T1-s1.jsonl": [
        toolUse("s1", "mcp__browser__schlub_observe", { view: "semantic" }),
        toolResult("s1", observed),
        toolUse("s2", "Bash", { command: "ls" }),
        toolResult("s2", "listing"),
        toolUse("s3", "mcp__browser__schlub_act", { target: { ref: "e6" }, kind: "click" }),
        toolResult("s3", env({ ok: true, effect: "verified", elapsedMs: 20, data: {} })),
        toolUse("s4", "mcp__browser__schlub_act", { target: { ref: "e5" }, kind: "click" }),
        toolResult("s4", stale("e5"), true),
        toolUse("s5", "mcp__browser__schlub_act", { target: { ref: "e99" }, kind: "click" }),
        toolResult("s5", stale("e99"), true),
        toolUse("s6", "mcp__browser__schlub_navigate", { url: "http://127.0.0.1:9/" }),
        toolResult("s6", env({ ok: true, effect: "verified", elapsedMs: 300, data: {} })),
        toolUse("s7", "mcp__browser__schlub_observe", { scope: { ref: "e6" } }),
        toolResult("s7", stale("e6", "observe"), true),
      ],
    },
  });
  const report = await buildReport([loadJob(dir)], { optimum: async () => ({ measured: true, scriptId: "T4", calls: 2 }) });
  const s9 = report.json.sections["9"];
  assert.equal(s9.errors, 3);
  assert.deepEqual(
    s9.perError.map((e) => [e.phase, e.previous, e.previousTool, e.callsBetween]),
    [
      ["resolve", "write", "schlub_act", 2],
      ["resolve", "write", "schlub_act", null],
      ["observe", "navigation", "schlub_navigate", 5],
    ],
    "e5 was issued by the observation two calls back; e99 by nothing; e6 by the observation five calls back",
  );
  const resolve = s9.byArmPhase.find((g) => g.phase === "resolve");
  assert.deepEqual([resolve.errors, resolve.previous.write, resolve.issuingCallFound, resolve.unknown], [2, 2, 1, 1]);
  assert.equal(resolve.meanCallsBetween, 2);
  assert.match(report.markdown, /write \(schlub_act\) \| unknown/);
  assert.match(report.markdown, /## 9\. Stale references/);
  assert.equal(report.json.sections["4"].schlubByCode.find((g) => g.code === "stale_ref" && g.phase === "resolve").errors, 2, "also counted in Section 4");
});

test("a stale ref in a Codex transcript: the ref comes from the arguments, the issuing reply is the observation", () => {
  const cx = codexCalls([
    itemStart("y1", "browser", "schlub_observe", { view: "semantic" }),
    itemDone("y1", "browser", "schlub_observe", env({ ok: true, effect: "none", elapsedMs: 3, data: { nodes: [{ ref: "e2" }] } })),
    itemStart("y2", "browser", "schlub_act", { target: { ref: "e2" }, kind: "click" }),
    itemDone("y2", "browser", "schlub_act", env({ ok: false, effect: "none", elapsedMs: 4, error: { code: "stale_ref", phase: "resolve", message: "The element this ref named has changed." } }), "failed"),
  ]);
  const facts = sessionFacts(cx, { harness: "codex" });
  assert.equal(facts.errors.length, 1);
  assert.deepEqual([facts.errors[0].previous, facts.errors[0].callsBetween], ["other", 0], "the observation was the call before; nothing between");
});

test("silent tasks are the ones with a visible-result variant; the variants and other tasks are not", () => {
  for (const t of ["T6", "T7", "T8", "L2", "L4"]) assert.equal(isSilentTask(t), true, t);
  for (const t of ["T1", "T4", "L1", "L3", "T6-visible", "L2-visible", "L4-visible", "nope"]) assert.equal(isSilentTask(t), false, t);
});

test("Section 10 sums outcome_unknown waits by page feedback, task and condition; Section 11 splits final reports", async () => {
  // elapsedMs is the whole call; waitedMs the expectation's own wait (absent in the last reply).
  const unknown = (ms, condition, waitedMs) =>
    env({ ok: false, effect: "unknown", elapsedMs: ms, error: { code: "outcome_unknown", phase: "verify", detail: { condition, delivered: true, ...(waitedMs === undefined ? {} : { waitedMs }) } } });
  const dir = makeJob("unconfirmed", {
    rows: [
      row({ task: "T6", seed: 1, claimedDone: false }),
      row({ task: "T6-visible", seed: 1, suite: "visible", claimedDone: true }),
      row({ task: "T6", seed: 2, tool: "playwright", claimedDone: true }),
    ],
    transcripts: {
      "schlub-T6-s1.jsonl": [
        toolUse("a1", "mcp__browser__schlub_act", {}),
        toolResult("a1", unknown(10001, "changedSince", 9800), true),
        toolUse("a2", "mcp__browser__schlub_act", {}),
        toolResult("a2", unknown(9999, "changedSince", 9700), true),
      ],
      "schlub-T6-visible-s1.jsonl": [toolUse("b1", "mcp__browser__schlub_act", {}), toolResult("b1", unknown(10000, "hidden"), true)],
    },
  });
  const report = await buildReport([loadJob(dir)], { optimum: async () => ({ measured: true, scriptId: "T6", calls: 3 }) });
  const s10 = report.json.sections["10"];
  assert.equal(s10.replies, 3);
  const silent = s10.byArm.find((g) => g.feedback === "silent");
  assert.deepEqual([silent.replies, silent.sessions, silent.waitMs, silent.waitUnmeasured, silent.callMs], [2, 1, 19500, 0, 20000], "the wait is waitedMs, not the call's elapsedMs");
  const shown = s10.byArm.find((g) => g.feedback === "shown");
  assert.deepEqual([shown.replies, shown.sessions, shown.waitMs, shown.waitUnmeasured, shown.callMs], [1, 1, 0, 1, 10000], "a reply without waitedMs is unmeasured, not the call's duration");
  assert.deepEqual(s10.byTask.map((g) => [g.task, g.condition, g.replies]), [["T6", "changedSince", 2], ["T6-visible", "hidden", 1]]);
  const s11 = report.json.sections["11"].rows;
  const schlubSilent = s11.find((r) => r.tool === "schlub" && r.feedback === "silent");
  assert.deepEqual([schlubSilent.successes, schlubSilent.done, schlubSilent["not done"]], [1, 0, 1]);
  const pwSilent = s11.find((r) => r.tool === "playwright" && r.feedback === "silent");
  assert.deepEqual([pwSilent.successes, pwSilent.done], [1, 1]);
  assert.match(report.markdown, /## 10\. Unconfirmed results/);
  assert.match(report.markdown, /## 11\. Final reports by page feedback/);
});

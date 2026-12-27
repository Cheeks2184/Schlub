// Tests for the S13 efficiency gate report (test-only, never shipped). Synthetic rows and jobs
// only: no job directory, transcript or model is read. The "/nonexistent" directories make the
// transcript readers report missing files, which the report counts as unreadable.

import { test } from "node:test";
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { pairedDifference } from "./compare.mjs";
import { BaselineError } from "./baseline-report.mjs";
import {
  GATE,
  STATS,
  baselineGate,
  baselineMarkdown,
  behaviourOf,
  candidateGate,
  candidateMarkdown,
  clusterBootstrap,
  evaluateGate,
  isSuccess,
  isWholePageRead,
  parseArgs,
  planCandidate,
  planSchlubFrom,
  requestsOf,
  runGate,
  selectionOf,
  sessionBehaviour,
  strongestOf,
  summarizeTool,
} from "./gate-report.mjs";
import { BOOTSTRAP_DEFAULTS } from "./compare.mjs";

const GATE_CLI = fileURLToPath(new URL("./gate-report.mjs", import.meta.url));

// ---- builders -------------------------------------------------------------------------------

/** A valid Schlub-like row with every field the report reads; override any field. */
const row = (o = {}) => ({
  valid: true,
  tool: "schlub",
  harness: "claude-code",
  model: "claude-test",
  task: "T1",
  seed: 1,
  suite: "headline",
  outcome: "completed",
  totalInputTokens: 900,
  outputTokens: 100,
  modelRequests: 5,
  codeCells: null,
  wallMs: 1000,
  falseVerification: false,
  falseVerificationAny: false,
  falseSuccess: false,
  repeatedWrite: false,
  flow: { recoveryLoops: 0, longestErrorRun: 0, callsAfterFirstError: 0, readAfterNavigate: 0, readAfterWrite: 0, errors: 0 },
  optimumUses: [],
  capabilities: [],
  ...o,
});

const TASKS = ["T1", "T2", "T3", "T4", "T5", "T6", "T7", "T8"];
const SEEDS = [1, 2, 3];
const seedsByTask = Object.fromEntries(TASKS.map((t) => [t, SEEDS]));

/** A job with a manifest that compatibility() accepts unless a test overrides it. */
const job = (name, rows, manifest = {}) => ({
  name,
  dir: `/nonexistent/${name}`,
  rows,
  manifest: {
    harness: "claude-code",
    model: "claude-test",
    suite: "headline",
    repo: { commit: "aaaaaaaaaaaa1111", dirty: false },
    binaries: { schlub: { sha256: "schlub-1" }, fixture: { sha256: "fixture-1" } },
    tasks: TASKS,
    seedsByTask,
    schlubExperiments: [],
    limits: { toolCalls: 40, timeoutMs: 300000 },
    ...manifest,
  },
});

/** Every task and seed, for one tool, with the given row overrides (function of task and seed). */
const grid = (tool, f = () => ({})) => TASKS.flatMap((t) => SEEDS.map((s) => row({ tool, task: t, seed: s, ...f(t, s) })));

/** Pairs of two row sets, as pairRows makes them, for direct statistics tests. */
const pairsOf = (armRows, baseRows) => armRows.map((a, i) => ({ task: a.task, seed: a.seed, arm: a, base: baseRows[i] }));

const ok = { falseVerification: { yes: 0, known: 80, unmeasured: 0 }, falseSuccess: { yes: 0, known: 80, unmeasured: 0 } };
const good = {
  tasks: 8,
  tokens: { point: -0.3, lo: -0.4, hi: -0.2 },
  requests: { point: 0, lo: -0.5, hi: 0.5 },
  success: { point: 0.05, lo: 0, hi: 0.1 },
  safety: ok,
  repeated: { candidate: { yes: 0, known: 80, unmeasured: 0 }, comparator: { yes: 2, known: 80, unmeasured: 0 } },
  largePage: null,
};
const statusOf = (v, id) => v.criteria.find((c) => c.id === id).status;

// ---- bootstrap ------------------------------------------------------------------------------

test("the interval excludes zero when the arm wins in six tasks of eight and loses in none", () => {
  // Six tasks the arm wins outright (3 seeds each), two where both succeed: the difference never goes below zero.
  const armRows = TASKS.flatMap((t) => SEEDS.map((s) => row({ task: t, seed: s, outcome: "completed" })));
  const baseRows = TASKS.flatMap((t) => SEEDS.map((s) => row({ tool: "playwright", task: t, seed: s, outcome: ["T7", "T8"].includes(t) ? "completed" : "wrong" })));
  const b = clusterBootstrap(pairsOf(armRows, baseRows), STATS.success);
  assert.equal(b.point, 18 / 24);
  assert.ok(b.lo > 0, `lower bound ${b.lo} should be above zero`);
  assert.ok(b.hi >= b.point);
});

test("the interval straddles zero when the tasks disagree evenly", () => {
  // Even tasks: the arm wins; odd tasks: the base wins. The mean difference is exactly zero.
  const armRows = TASKS.flatMap((t, i) => SEEDS.map((s) => row({ task: t, seed: s, outcome: i % 2 ? "wrong" : "completed" })));
  const baseRows = TASKS.flatMap((t, i) => SEEDS.map((s) => row({ tool: "playwright", task: t, seed: s, outcome: i % 2 ? "completed" : "wrong" })));
  const b = clusterBootstrap(pairsOf(armRows, baseRows), STATS.success);
  assert.equal(b.point, 0);
  assert.ok(b.lo < 0 && b.hi > 0, `interval [${b.lo}, ${b.hi}] should include zero`);
});

test("the bootstrap matches compare.mjs pairedDifference exactly on the same pairs", () => {
  const armRows = TASKS.flatMap((t, i) => SEEDS.map((s, j) => row({ task: t, seed: s, outcome: (i + j) % 3 ? "completed" : "wrong" })));
  const baseRows = TASKS.flatMap((t, i) => SEEDS.map((s, j) => row({ tool: "playwright", task: t, seed: s, outcome: (i * j) % 4 ? "wrong" : "completed" })));
  const pairs = pairsOf(armRows, baseRows);
  const ref = pairedDifference(pairs, { key: "pass", fromRow: (r) => (isSuccess(r) ? 1 : 0) }, BOOTSTRAP_DEFAULTS);
  const mine = clusterBootstrap(pairs, STATS.success, BOOTSTRAP_DEFAULTS);
  assert.equal(mine.point, ref.mean);
  assert.equal(mine.lo, ref.lo);
  assert.equal(mine.hi, ref.hi);
  assert.equal(mine.tasks, ref.tasks);
});

test("the same rows give the same intervals, and the seed is the one compare.mjs uses", () => {
  const armRows = TASKS.flatMap((t, i) => SEEDS.map((s) => row({ task: t, seed: s, totalInputTokens: 500 + 37 * i + s })));
  const baseRows = TASKS.flatMap((t, i) => SEEDS.map((s) => row({ tool: "playwright", task: t, seed: s, totalInputTokens: 800 + 11 * i * s })));
  const pairs = pairsOf(armRows, baseRows);
  const a = clusterBootstrap(pairs, STATS.tokens);
  const b = clusterBootstrap(pairs, STATS.tokens);
  assert.deepEqual(a, b);
  assert.equal(BOOTSTRAP_DEFAULTS.seed, 20261223);
  assert.equal(BOOTSTRAP_DEFAULTS.resamples, 2000);
});

test("a statistic that is undefined in too many draws withholds the interval", () => {
  // No successes on the base side at all: the per-success ratio is undefined for every draw.
  const armRows = TASKS.flatMap((t) => SEEDS.map((s) => row({ task: t, seed: s })));
  const baseRows = TASKS.flatMap((t) => SEEDS.map((s) => row({ tool: "playwright", task: t, seed: s, outcome: "wrong" })));
  const b = clusterBootstrap(pairsOf(armRows, baseRows), STATS.tokens);
  assert.equal(b.point, null);
  assert.equal(b.lo, null);
  assert.equal(b.hi, null);
});

// ---- row measures ---------------------------------------------------------------------------

test("a Codex session's requests are its code cells; a Claude Code session's are model requests", () => {
  assert.equal(requestsOf(row({ harness: "codex", modelRequests: null, codeCells: 9 })), 9);
  assert.equal(requestsOf(row({ harness: "claude-code", modelRequests: 4, codeCells: null })), 4);
  assert.equal(requestsOf(row({ harness: "codex", codeCells: null })), null);
});

test("per-success figures count failed attempts and take medians over successes only", () => {
  const rows = [
    row({ outcome: "completed", totalInputTokens: 900, outputTokens: 100, modelRequests: 5 }),
    row({ outcome: "correct_stop", totalInputTokens: 900, outputTokens: 100, modelRequests: 7, task: "T2" }),
    row({ outcome: "completed", totalInputTokens: 900, outputTokens: 100, modelRequests: 9, task: "T3" }),
    row({ outcome: "wrong", totalInputTokens: 900, outputTokens: 100, modelRequests: 100, task: "T4" }),
  ];
  const s = summarizeTool(rows, "model requests");
  assert.equal(s.successes, 3);
  assert.equal(s.sessions, 4);
  assert.equal(s.tokensPerSuccess, 4000 / 3);
  assert.equal(s.requestsPerSuccess, (5 + 7 + 9 + 100) / 3);
  assert.equal(s.medianRequestsPerSuccess, 7);
  assert.equal(s.wallSecondsPerSuccess, 4 / 3);
});

test("an unmeasured session makes the per-success figure null and is counted, never summed as zero", () => {
  const rows = [row({ outcome: "completed" }), row({ outcome: "completed", totalInputTokens: null, task: "T2" })];
  const s = summarizeTool(rows, "model requests");
  assert.equal(s.tokensMissing, 1);
  assert.equal(s.tokensPerSuccess, null);
  assert.equal(s.successes, 2);
});

test("recovery means are null, not zero, when a session lacks the figure", () => {
  const rows = [row({ flow: { recoveryLoops: null, longestErrorRun: 0, callsAfterFirstError: 0 } })];
  assert.equal(summarizeTool(rows, "model requests").recovery.loopsPerSession, null);
  assert.equal(summarizeTool([row({ flow: { recoveryLoops: 2, longestErrorRun: 3, callsAfterFirstError: 4 } })], "model requests").recovery.loopsPerSession, 2);
});

test("the strongest other tool: highest success rate, then fewer tokens per success, then name", () => {
  const e = (tool, successRate, tokensPerSuccess) => ({ tool, summary: { successRate, tokensPerSuccess } });
  assert.equal(strongestOf([e("a", 0.9, 100), e("b", 0.95, 500)]).tool, "b");
  assert.equal(strongestOf([e("a", 0.9, 100), e("b", 0.9, 50)]).tool, "b");
  assert.equal(strongestOf([e("chrome", 0.9, 50), e("agent", 0.9, 50)]).tool, "agent");
  assert.equal(strongestOf([]), null);
  // A missing figure goes last; a figure under another name is an error, never a tie.
  assert.equal(strongestOf([e("a", 0.9, null), e("b", 0.9, 50)]).tool, "b");
  assert.throws(() => strongestOf([{ tool: "a", summary: { successRate: 0.9, perSuccess: { tokens: 5 } } }]), /no tokensPerSuccess/);
});

test("sessionBehaviour: the first call after navigate, and whole-page reads after writes", () => {
  const observe = (args = {}) => ({ tool: "schlub_observe", args, isError: false });
  const calls = [
    { tool: "schlub_navigate", args: { kind: "go", url: "u" }, isError: false },
    observe({ view: "semantic" }),
    { tool: "schlub_act", args: { kind: "click", target: "x" }, isError: false },
    observe({ scope: { within: "Billing" } }),
    { tool: "schlub_act", args: { kind: "click", target: "y" }, isError: false },
    observe({ view: "semantic" }),
  ];
  const s = sessionBehaviour(calls);
  assert.deepEqual(s.firstAfterNavigate, { wholePage: true });
  assert.deepEqual(s.afterWrite, { of: 2, wholePage: 1 });
  const none = sessionBehaviour([{ tool: "schlub_observe", args: {}, isError: false }]);
  assert.equal(none.firstAfterNavigate, null);
});

test("a whole-page read has no scope, find or cursor; other arguments do not make it partial", () => {
  assert.equal(isWholePageRead({ tool: "schlub_observe", args: { view: "semantic" } }), true);
  assert.equal(isWholePageRead({ tool: "schlub_observe", args: { find: "Save" } }), false);
  assert.equal(isWholePageRead({ tool: "schlub_observe", args: { cursor: "c1" } }), false);
  assert.equal(isWholePageRead({ tool: "schlub_observe", args: { scope: {} } }), false);
  assert.equal(isWholePageRead({ tool: "schlub_observe", args: { until: {} } }), true);
  assert.equal(isWholePageRead({ tool: "schlub_extract", args: {} }), false);
});

test("selection rate counts only tasks whose scripted optimum uses the capability", () => {
  const rows = [
    row({ optimumUses: ["batch", "when"], capabilities: ["batch"] }),
    row({ optimumUses: ["batch"], capabilities: [] }),
    row({ optimumUses: [], capabilities: ["within"] }),
  ];
  const s = selectionOf(rows);
  assert.deepEqual(s.batch, { used: 1, of: 2 });
  assert.deepEqual(s.when, { used: 0, of: 1 });
  assert.deepEqual(s.within, { used: 0, of: 0 });
});

// ---- verdicts -------------------------------------------------------------------------------

test("the verdict passes when every criterion is met", () => {
  const v = evaluateGate(good);
  assert.equal(v.verdict, "pass");
  assert.deepEqual(
    v.criteria.map((c) => c.id),
    ["efficiency", "success", "falseVerification", "falseSuccess", "repeatedWrites", "largePage"],
  );
});

test("efficiency is met by requests alone when tokens do not move", () => {
  const v = evaluateGate({ ...good, tokens: { point: -0.05, lo: -0.1, hi: 0 }, requests: { point: -1, lo: -2, hi: -0.5 } });
  assert.equal(statusOf(v, "efficiency"), "met");
});

test("efficiency is inconclusive when the threshold is reached but the interval includes zero", () => {
  const v = evaluateGate({ ...good, tokens: { point: -0.3, lo: -0.5, hi: 0.1 } });
  assert.equal(statusOf(v, "efficiency"), "inconclusive");
  assert.equal(v.verdict, "inconclusive");
});

test("efficiency is not met when neither point estimate reaches its threshold", () => {
  const v = evaluateGate({ ...good, tokens: { point: -0.1, lo: -0.3, hi: 0.1 }, requests: { point: -0.5, lo: -1, hi: 0 } });
  assert.equal(statusOf(v, "efficiency"), "not met");
  assert.equal(v.verdict, "fail");
});

test("efficiency is inconclusive when a figure is unmeasured", () => {
  const v = evaluateGate({ ...good, tokens: { point: null, lo: null, hi: null } });
  assert.equal(statusOf(v, "efficiency"), "inconclusive");
});

test("the success guard is met only when its lower bound is strictly above -2 points", () => {
  assert.equal(statusOf(evaluateGate({ ...good, success: { point: 0, lo: -0.019, hi: 0.03 } }), "success"), "met");
  assert.equal(statusOf(evaluateGate({ ...good, success: { point: 0, lo: -0.02, hi: 0.03 } }), "success"), "not met");
  assert.equal(evaluateGate({ ...good, success: { point: -0.05, lo: -0.1, hi: 0 } }).verdict, "fail");
});

test("any false verification or false success vetoes the gate", () => {
  const fv = evaluateGate({ ...good, safety: { ...ok, falseVerification: { yes: 1, known: 80, unmeasured: 0 } } });
  assert.equal(statusOf(fv, "falseVerification"), "not met");
  assert.equal(fv.verdict, "fail");
  const fs = evaluateGate({ ...good, safety: { ...ok, falseSuccess: { yes: 1, known: 80, unmeasured: 0 } } });
  assert.equal(statusOf(fs, "falseSuccess"), "not met");
  assert.equal(fs.verdict, "fail");
});

test("unmeasured or unknown safety counts are inconclusive, never zero", () => {
  const unmeasured = evaluateGate({ ...good, safety: { ...ok, falseVerification: { yes: 0, known: 0, unmeasured: 80 } } });
  assert.equal(statusOf(unmeasured, "falseVerification"), "inconclusive");
  const partly = evaluateGate({ ...good, safety: { ...ok, falseSuccess: { yes: 0, known: 70, unmeasured: 10 } } });
  assert.equal(statusOf(partly, "falseSuccess"), "inconclusive");
  assert.equal(partly.verdict, "inconclusive");
});

test("repeated writes are met when the candidate has no more than the comparison", () => {
  const more = evaluateGate({ ...good, repeated: { candidate: { yes: 3, known: 80, unmeasured: 0 }, comparator: { yes: 2, known: 80, unmeasured: 0 } } });
  assert.equal(statusOf(more, "repeatedWrites"), "not met");
  const equal = evaluateGate({ ...good, repeated: { candidate: { yes: 2, known: 80, unmeasured: 0 }, comparator: { yes: 2, known: 80, unmeasured: 0 } } });
  assert.equal(statusOf(equal, "repeatedWrites"), "met");
});

test("large-page success must not be lower; it is not applicable when absent", () => {
  assert.equal(statusOf(evaluateGate({ ...good, largePage: { point: -0.01 } }), "largePage"), "not met");
  assert.equal(statusOf(evaluateGate({ ...good, largePage: { point: 0 } }), "largePage"), "met");
  assert.equal(statusOf(evaluateGate({ ...good, largePage: { point: null } }), "largePage"), "inconclusive");
  assert.equal(statusOf(evaluateGate(good), "largePage"), "not applicable");
});

test("fewer tasks than the claim needs make the interval criteria inconclusive, even with good numbers", () => {
  const v = evaluateGate({ ...good, tasks: 4 });
  assert.equal(statusOf(v, "efficiency"), "inconclusive");
  assert.equal(statusOf(v, "success"), "inconclusive");
  assert.equal(v.verdict, "inconclusive");
});

// ---- candidate mode and refusals ------------------------------------------------------------

test("a candidate against itself gives zero differences and does not pass the efficiency criterion", () => {
  const rows = grid("schlub");
  const report = candidateGate([job("cand", rows)], [job("base", rows)]);
  assert.equal(report.cells.length, 1);
  const c = report.cells[0];
  assert.equal(c.comparison.tokens.point, 0);
  assert.equal(c.comparison.requestMedian.point, 0);
  assert.equal(c.comparison.success.point, 0);
  assert.equal(c.verdict.verdict, "fail");
  assert.equal(statusOf(c.verdict, "efficiency"), "not met");
  // Transcripts are missing for these synthetic jobs: counted, not assumed.
  assert.equal(c.behaviour.candidate.unreadable, c.candidateSummary.sessions);
});

test("candidate mode applies the large-page criterion to the scale suite only", () => {
  const base = job("base", grid("schlub").map((r) => ({ ...r, suite: "scale" })), { suite: "scale" });
  const cand = job("cand", base.rows.map((r, i) => ({ ...r, outcome: i === 0 ? "wrong" : "completed" })), { suite: "scale" });
  const report = candidateGate([cand], [base]);
  assert.equal(report.cells[0].suite, "scale");
  assert.equal(statusOf(report.cells[0].verdict, "largePage"), "not met");
  assert.equal(report.cells[0].verdict.verdict, "fail");
});

test("the baseline mode gives one cell per suite and arm, naming the strongest other tool", () => {
  const jobs = [
    job("A", [...grid("schlub"), ...grid("playwright", () => ({ outcome: "wrong" }))], { harness: "claude-code", model: "m-a" }),
    job("B", grid("schlub"), { harness: "claude-code", model: "m-b" }),
  ];
  const a = baselineGate(jobs);
  assert.equal(a.cells.length, 2);
  // Playwright has no successes, so it has no per-success figure: the efficiency criterion is
  // inconclusive, not failed. Schlub's success and safety criteria are met.
  const cell = a.cells.find((c) => c.job === "A");
  assert.equal(cell.strongest, "playwright");
  assert.equal(cell.verdict.verdict, "inconclusive");
  assert.equal(statusOf(cell.verdict, "efficiency"), "inconclusive");
  assert.equal(statusOf(cell.verdict, "success"), "met");
  assert.equal(a.bootstrap.seed, BOOTSTRAP_DEFAULTS.seed);
});

test("the report is deterministic: the same jobs give the same report", () => {
  const jobs = () => [
    job("A", [...grid("schlub", (t, s) => ({ totalInputTokens: 800 + 13 * s + t.length })), ...grid("playwright", (t, s) => ({ totalInputTokens: 1200 + 7 * s, outcome: s === 2 ? "wrong" : "completed" }))]),
  ];
  assert.deepEqual(baselineGate(jobs()), baselineGate(jobs()));
});

test("planCandidate refuses a candidate whose arm has no base of the same model", () => {
  const rows = grid("schlub");
  assert.throws(
    () => planCandidate([job("cand", rows, { model: "claude-opus" })], [job("base", rows, { model: "claude-haiku" })]),
    (e) => e instanceof BaselineError && e.exitCode === 1 && e.message.startsWith("not compared:") && !e.message.includes("\n"),
  );
});

test("planCandidate refuses when the task sets differ, the fixture changed, or the candidate is dirty", () => {
  const rows = grid("schlub");
  assert.throws(() => planCandidate([job("cand", rows, { tasks: TASKS.slice(1) })], [job("base", rows)]), /the task set differs/);
  assert.throws(
    () => planCandidate([job("cand", rows, { binaries: { schlub: { sha256: "s2" }, fixture: { sha256: "f2" } } })], [job("base", rows)]),
    /fixture binaries differ/,
  );
  assert.throws(() => planCandidate([job("cand", rows, { repo: { commit: "bbbb", dirty: true } })], [job("base", rows)]), /dirty tree/);
});

test("candidate and --schlub-from comparisons refuse a three-way job against a binary one (PR #21 review)", () => {
  const rows = grid("schlub");
  assert.throws(() => planCandidate([job("cand", rows, { reportMode: "three-way" })], [job("base", rows)]), /report mode differs/);
  assert.throws(() => planCandidate([job("cand", rows, { reportMode: "three-way" })], [job("base", rows)], { candidateExperiments: true, allowFixtureChange: true }), /report mode differs/);
});

test("planCandidate refuses when no task and seed is shared in a suite", () => {
  const cand = job("cand", grid("schlub", () => ({ seed: 2 })).map((r) => ({ ...r, seed: 2 })));
  const base = job("base", grid("schlub").map((r) => ({ ...r, seed: 3 })));
  assert.throws(() => planCandidate([cand], [base]), /no task and seed in common in the headline suite/);
});

test("planCandidate accepts a candidate and base that differ only in commit and Schlub binary", () => {
  const rows = grid("schlub");
  const arms = planCandidate([job("cand", rows, { repo: { commit: "bbbbbbbbbbbb", dirty: false }, binaries: { schlub: { sha256: "s2" }, fixture: { sha256: "fixture-1" } } })], [job("base", rows)]);
  assert.equal(arms.length, 1);
  assert.equal(arms[0].candidate.name, "cand");
});

// ---- command line ---------------------------------------------------------------------------

test("parseArgs accepts each mode and rejects the wrong combinations with exit code 2", () => {
  assert.deepEqual(parseArgs(["--baseline", "a", "b", "--out", "o"]).baseline, ["a", "b"]);
  const c = parseArgs(["--candidate", "c", "--base", "b", "--out", "o"]);
  assert.equal(c.mode, "candidate");
  assert.deepEqual(c.base, ["b"]);
  const bad = [
    ["--baseline", "a"],
    ["--baseline", "a", "--base", "b", "--out", "o"],
    ["--candidate", "c", "--out", "o"],
    ["--baseline", "a", "--candidate", "c", "--out", "o"],
    ["--baseline", "a", "--bogus", "--out", "o"],
    ["x", "--out", "o"],
    ["--baseline", "a", "--out"],
  ];
  for (const argv of bad) assert.throws(() => parseArgs(argv), (e) => e instanceof BaselineError && e.exitCode === 2, argv.join(" "));
});

test("the Codex arm is labelled as code cells in the markdown", () => {
  const jobs = [job("C", grid("schlub"), { harness: "codex", model: "gpt-test" })];
  const md = baselineMarkdown(baselineGate(jobs));
  assert.match(md, /Requests: code cells\./);
});

test("GATE holds the thresholds of docs/benchmarks.md", () => {
  assert.equal(GATE.tokenFall, 0.2);
  assert.equal(GATE.requestFall, 1);
  assert.equal(GATE.successFloor, -0.02);
});

// ---- cross-build options: --candidate-experiments and --allow-fixture-change ----------------

const EXP = ["orient"];
/** A candidate job whose Schlub runs the given experiments (the arm's manifest says so). */
const expJob = (name, rows = grid("schlub"), manifest = {}) => job(name, rows, { schlubExperiments: EXP, ...manifest });

test("a candidate with Schlub experiments is refused unless --candidate-experiments is given, and its base must run none", () => {
  const rows = grid("schlub");
  assert.throws(() => planCandidate([expJob("cand", rows)], [job("base", rows)]), /the arm's Schlub experiments \(orient\) differ/);
  assert.equal(planCandidate([expJob("cand", rows)], [job("base", rows)], { candidateExperiments: true }).length, 1);
  assert.throws(
    () => planCandidate([expJob("cand", rows)], [expJob("base", rows)], { candidateExperiments: true }),
    /the base is itself an experiment arm \(orient\)/,
  );
});

test("--candidate-experiments lifts only the experiment check: model, seeds, fixture and a dirty tree are still refused", () => {
  const rows = grid("schlub");
  const o = { candidateExperiments: true };
  // Arms are matched by model and harness first, so another model has no base job of its arm.
  assert.throws(() => planCandidate([expJob("cand", rows, { model: "other" })], [job("base", rows)], o), /has no base job of the same model and harness/);
  const seeds = Object.fromEntries(TASKS.map((t) => [t, [1, 2]]));
  assert.throws(() => planCandidate([expJob("cand", rows, { seedsByTask: seeds })], [job("base", rows)], o), /the seed values differ/);
  assert.throws(
    () => planCandidate([expJob("cand", rows, { binaries: { schlub: { sha256: "s2" }, fixture: { sha256: "f2" } } })], [job("base", rows)], o),
    /fixture binaries differ/,
  );
  assert.throws(() => planCandidate([expJob("cand", rows, { repo: { commit: "bbbb", dirty: true } })], [job("base", rows)], o), /dirty tree/);
});

test("--allow-fixture-change accepts a changed fixture, and the report records the option and names the arm", () => {
  const rows = grid("schlub");
  const cand = job("cand", rows, { binaries: { schlub: { sha256: "s2" }, fixture: { sha256: "f2" } } });
  assert.throws(() => candidateGate([cand], [job("base", rows)]), /fixture binaries differ/);
  const report = candidateGate([cand], [job("base", rows)], undefined, { allowFixtureChange: true });
  assert.deepEqual(report.options, { candidateExperiments: false, allowFixtureChange: true });
  assert.equal(report.fixtureChanges.length, 1);
  assert.equal(report.fixtureChanges[0].candidateFixtureSha256, "f2");
  assert.equal(report.experimentDifference, undefined, "no experiment difference without experiments");
  assert.match(candidateMarkdown(report), /\*\*Fixture changed between builds \(allowed by --allow-fixture-change\)\.\*\*/);
});

test("a candidate report with --candidate-experiments states that the difference is the build plus the experiments, per arm, before the tables", () => {
  const rows = grid("schlub");
  const report = candidateGate([expJob("cand", rows)], [job("base", rows)], undefined, { candidateExperiments: true });
  assert.deepEqual(report.options, { candidateExperiments: true, allowFixtureChange: false });
  assert.deepEqual(report.experimentDifference.arms, [
    { arm: "claude-code · claude-test", candidate: "cand", experiments: EXP, base: "base", baseExperiments: [] },
  ]);
  assert.deepEqual(report.builds.candidate[0].experiments, EXP);
  const md = candidateMarkdown(report);
  assert.match(md, /\*\*The difference is the build plus experiments\.\*\*/);
  assert.match(md, /- claude-code · claude-test: candidate cand runs orient; base base runs none\./);
  assert.match(md, /Cross-build options in use: --candidate-experiments\./);
  assert.ok(md.indexOf("The difference is the build plus experiments") < md.indexOf("| Role |"), "stated before the builds table");
});

test("a default candidate report has none of the option fields and no option text, as before the options existed", () => {
  const rows = grid("schlub");
  const report = candidateGate([job("cand", rows)], [job("base", rows)]);
  for (const k of ["options", "experimentDifference", "fixtureChanges"]) assert.equal(k in report, false, k);
  assert.equal(report.builds.candidate[0].experiments, undefined);
  const md = candidateMarkdown(report);
  assert.doesNotMatch(md, /Cross-build options|build plus experiments|Experiments \|/);
  assert.match(md, /\| Role \| Job \| Arm \| Commit \| Schlub SHA-256 \| Fixture SHA-256 \|\n/);
});

// ---- --schlub-from (baseline mode) ----------------------------------------------------------

const CAND_BUILD = { repo: { commit: "bbbbbbbbbbbb", dirty: false }, binaries: { schlub: { sha256: "s2" }, fixture: { sha256: "fixture-1" } } };

test("--schlub-from: each arm's Schlub rows come from the given job of that arm; the other tools stay on the base build", () => {
  const base = job("A", [...grid("schlub", () => ({ outcome: "wrong" })), ...grid("playwright")], { model: "m-a" });
  const cand = job("A-cand", grid("schlub", () => ({ outcome: "completed" })), { model: "m-a", ...CAND_BUILD });
  const report = baselineGate([base], undefined, { schlubFrom: [cand] });
  const cell = report.cells[0];
  assert.equal(cell.job, "A");
  assert.equal(cell.schlubFrom, "A-cand");
  assert.equal(cell.tools.schlub.successes, 24, "Schlub's successes are the candidate's");
  assert.equal(cell.tools.schlub.sessions, 24, "the base's own Schlub rows are not added");
  assert.equal(cell.tools.playwright.sessions, 24, "the other tools are the base's");
  assert.equal(report.jobs[0].commit, "aaaaaaaaaaaa1111", "the base build is named for the other tools");
  assert.equal(report.schlubFrom[0].job, "A-cand");
  assert.equal(report.schlubFrom[0].commit, "bbbbbbbbbbbb");
  assert.equal(report.schlubFrom[0].base, "A");
  assert.equal("options" in report, false, "no option was given");
  const md = baselineMarkdown(report);
  assert.match(md, /\| Base build: other tools' rows \| A \|/);
  assert.match(md, /\| Schlub rows \| A-cand \|/);
  assert.match(md, /Schlub rows from A-cand; other tools from the base build\./);
  assert.doesNotMatch(md, /^Jobs:$/m, "a substituted report has the two-role table, not the plain jobs table");
});

test("a default baseline report keeps its plain jobs table and has no substitution fields", () => {
  const report = baselineGate([job("A", [...grid("schlub"), ...grid("playwright")])]);
  assert.equal("schlubFrom" in report, false);
  assert.equal("schlubFrom" in report.cells[0], false);
  assert.match(baselineMarkdown(report), /^Jobs:$/m);
});

test("--schlub-from refuses a candidate without --candidate-experiments, a base that runs experiments, and an unmatched or duplicate arm", () => {
  const rows = grid("schlub");
  const base = job("A", [...rows, ...grid("playwright")], { model: "m-a" });
  const exp = expJob("A-exp", rows, { model: "m-a" });
  assert.throws(
    () => planSchlubFrom([base], [exp]),
    (e) => e instanceof BaselineError && e.exitCode === 1 && /the arm's Schlub experiments \(orient\) differ/.test(e.message),
  );
  assert.equal(planSchlubFrom([base], [exp], { candidateExperiments: true }).length, 1);
  assert.throws(() => planSchlubFrom([expJob("A", rows, { model: "m-a" })], [exp], { candidateExperiments: true }), /the base is itself an experiment arm/);
  // A candidate of another model has no base job of its arm, and the base has no candidate of its own arm.
  const otherModel = job("B-cand", rows, { model: "m-b" });
  assert.throws(() => planSchlubFrom([base], [otherModel]), /--schlub-from B-cand \(claude-code · m-b\) has no base job of the same model and harness/);
  assert.throws(() => planSchlubFrom([base], [otherModel]), /base A \(claude-code · m-a\) has no --schlub-from job of the same model and harness/);
  // Two given jobs for one arm are ambiguous.
  const twin = job("A-cand-2", rows, { model: "m-a" });
  assert.throws(() => planSchlubFrom([base], [job("A-cand", rows, { model: "m-a" }), twin]), /two --schlub-from jobs have the same arm/);
  // The given job's seeds must be the base's seeds.
  const seeds = Object.fromEntries(TASKS.map((t) => [t, [1, 2]]));
  assert.throws(() => planSchlubFrom([base], [job("A-cand", rows, { model: "m-a", seedsByTask: seeds })]), /the seed values differ/);
  // A dirty candidate build is refused as in --candidate.
  assert.throws(() => planSchlubFrom([base], [job("A-cand", rows, { model: "m-a", repo: { commit: "bbbb", dirty: true } })]), /dirty tree/);
});

test("--schlub-from with --allow-fixture-change accepts a changed fixture and names it per arm", () => {
  const base = job("A", [...grid("schlub"), ...grid("playwright")], { model: "m-a" });
  const cand = job("A-cand", grid("schlub"), { model: "m-a", binaries: { schlub: { sha256: "s2" }, fixture: { sha256: "f2" } } });
  assert.throws(() => baselineGate([base], undefined, { schlubFrom: [cand] }), /fixture binaries differ/);
  const report = baselineGate([base], undefined, { schlubFrom: [cand], allowFixtureChange: true });
  assert.deepEqual(report.options, { candidateExperiments: false, allowFixtureChange: true });
  assert.equal(report.fixtureChanges[0].job, "A-cand");
  assert.match(baselineMarkdown(report), /Fixture changed between builds/);
});

test("a substituted Schlub row reads its transcript from the job it came from, not the base's directory", () => {
  const src = mkdtempSync(join(tmpdir(), "gate-src-"));
  try {
    mkdirSync(join(src, "transcripts"));
    writeFileSync(join(src, "transcripts", "schlub-T1-s1.jsonl"), "");
    const b = behaviourOf({ dir: "/nonexistent/base" }, [row({ task: "T1", seed: 1, sourceDir: src })]);
    assert.equal(b.sessions, 1);
    assert.equal(b.unreadable, 0);
    const missing = behaviourOf({ dir: "/nonexistent/base" }, [row({ task: "T1", seed: 1 })]);
    assert.equal(missing.unreadable, 1, "a row with no source directory uses the job's, which has no transcript here");
  } finally {
    rmSync(src, { recursive: true, force: true });
  }
});

// ---- command line and job directories -------------------------------------------------------

test("parseArgs takes the cross-build options with their modes and refuses them elsewhere, with exit code 2", () => {
  const c = parseArgs(["--candidate", "c", "--base", "b", "--out", "o", "--candidate-experiments", "--allow-fixture-change"]);
  assert.equal(c.candidateExperiments, true);
  assert.equal(c.allowFixtureChange, true);
  const s = parseArgs(["--baseline", "a", "--schlub-from", "s1", "s2", "--out", "o", "--candidate-experiments"]);
  assert.deepEqual(s.schlubFrom, ["s1", "s2"]);
  assert.equal(s.candidateExperiments, true);
  assert.equal(parseArgs(["--candidate", "c", "--base", "b", "--out", "o"]).candidateExperiments, false, "off by default");
  const bad = [
    ["--baseline", "a", "--candidate-experiments", "--out", "o"],
    ["--baseline", "a", "--allow-fixture-change", "--out", "o"],
    ["--candidate", "c", "--base", "b", "--schlub-from", "s", "--out", "o"],
    ["--baseline", "a", "--schlub-from", "--out", "o"],
    ["--candidate", "c", "--base", "b", "--out", "o", "--schlub-from"],
    ["--baseline", "a", "--schlub-from", "s", "--base", "b", "--out", "o"],
  ];
  for (const argv of bad) assert.throws(() => parseArgs(argv), (e) => e instanceof BaselineError && e.exitCode === 2, argv.join(" "));
});

/** Writes a synthetic job directory (runs.jsonl and manifest.json) from a job() object. */
function writeJobDir(root, j) {
  const dir = join(root, j.name);
  mkdirSync(dir, { recursive: true });
  writeFileSync(join(dir, "runs.jsonl"), j.rows.map((r) => JSON.stringify(r)).join("\n") + "\n");
  writeFileSync(join(dir, "manifest.json"), JSON.stringify(j.manifest, null, 2) + "\n");
  return dir;
}

test("the command line refuses an experiment arm without the flag, writing nothing, and accepts it with the flag", () => {
  const root = mkdtempSync(join(tmpdir(), "gate-cli-"));
  try {
    const rows = grid("schlub");
    const base = writeJobDir(root, job("base", [...rows, ...grid("playwright")]));
    const cand = writeJobDir(root, expJob("cand", rows));
    const out = join(root, "out");
    const refused = spawnSync(process.execPath, [GATE_CLI, "--candidate", cand, "--base", base, "--out", out], { encoding: "utf8" });
    assert.equal(refused.status, 1);
    assert.match(refused.stderr, /^not compared: cand against base: the arm's Schlub experiments \(orient\) differ/);
    assert.equal(existsSync(out), false, "nothing written on refusal");

    const accepted = spawnSync(process.execPath, [GATE_CLI, "--candidate", cand, "--base", base, "--candidate-experiments", "--out", out], { encoding: "utf8" });
    assert.equal(accepted.status, 0, accepted.stderr);
    const json = JSON.parse(readFileSync(join(out, "gate-report.json"), "utf8"));
    assert.equal(json.experimentDifference.arms[0].candidate, "cand");
    assert.match(readFileSync(join(out, "gate-report.md"), "utf8"), /\*\*The difference is the build plus experiments\.\*\*/);
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});

test("runGate reads --schlub-from job directories and substitutes their Schlub rows", () => {
  const root = mkdtempSync(join(tmpdir(), "gate-run-"));
  try {
    const base = writeJobDir(root, job("A", [...grid("schlub", () => ({ outcome: "wrong" })), ...grid("playwright")], { model: "m-a" }));
    const cand = writeJobDir(root, job("A-cand", grid("schlub"), { model: "m-a", ...CAND_BUILD }));
    const report = runGate(parseArgs(["--baseline", base, "--schlub-from", cand, "--out", join(root, "out")]));
    assert.equal(report.cells[0].tools.schlub.successes, 24);
    assert.equal(report.cells[0].schlubFrom, "A-cand");
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});

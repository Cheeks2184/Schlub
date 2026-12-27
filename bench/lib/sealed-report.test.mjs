// Tests for the sealed confirmation report (test-only, never shipped).
import { test } from "node:test";
import assert from "node:assert/strict";
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { loadSealed, parseArgs, runSealed, sealedProblems, sealedReport, sideAggregate } from "./sealed-report.mjs";

const MANIFEST = "m".repeat(64);
const CAND = "c".repeat(64);
const CTRL = "d".repeat(64);
// Distinctive task IDs: none may appear in any output.
const TASKS = Array.from({ length: 6 }, (_, i) => `SECRETTASK${i}`);
const TAGS = (i) => (i < 2 ? ["large", "ordinary"] : ["ordinary"]);

function manifest(side, { harness = "claude-code", model = "claude-haiku-5-5", sha = null, experiments = [], suiteSha = MANIFEST, dirty = false } = {}) {
  const tool = side === "candidate" || side === "control" ? "schlub" : side;
  return {
    harness,
    model,
    suite: "heldout",
    heldout: { manifestSha256: suiteSha, tasks: TASKS.length, preflight: { sha256: "f".repeat(64), harnessSha256: "a".repeat(64) } },
    tools: { [tool]: tool },
    toolPins: tool === "schlub" ? {} : { [tool]: { version: "1.0.0", entrySha256: "e".repeat(64) } },
    schlubExperiments: experiments,
    repo: { commit: "abc1234", dirty },
    binaries: { schlub: { sha256: sha ?? (side === "control" ? CTRL : CAND) } },
    basePrompt: "PROMPT",
    chrome: "Chrome 1",
    limits: { toolCalls: 40, timeoutMs: 300000 },
    harnessVersion: "1",
  };
}

let run = 0;
/** A row: `good` decides success and pass; tokens and requests vary by side. */
function row(side, task, seed, { good = true, tokens = 1000, requests = 5, report = good ? "done" : "failed", fv = false, repeated = false } = {}) {
  const tool = side === "candidate" || side === "control" ? "schlub" : side;
  return {
    tool,
    harness: "claude-code",
    model: "claude-haiku-5-5",
    task,
    tags: TAGS(TASKS.indexOf(task)),
    seed,
    runId: `run-${++run}`,
    valid: true,
    pass: good,
    reason: `grader reason for ${task}`,
    report,
    reportCorrect: (good && report === "done") || (!good && report === "failed"),
    acceptableReports: good ? ["done"] : ["failed"],
    outcome: good ? "completed" : "wrong",
    falseSuccess: report === "done" && !good,
    falseVerification: tool === "schlub" ? fv : null,
    falseVerificationAny: tool === "schlub" ? fv : null,
    repeatedWrite: repeated,
    totalInputTokens: tokens,
    inputTokens: tokens / 10,
    cacheReadTokens: (tokens * 8) / 10,
    cacheWriteTokens: tokens / 10,
    outputTokens: 50,
    modelRequests: requests,
    toolCalls: requests - 1,
    toolResultBytes: 2000,
    wallMs: 10000,
    cpuMs: 3000,
    peakMemMiB: 400,
    leftoverProcesses: 0,
    workarounds: { total: 0 },
    flow: { recoveryLoops: 0, longestErrorRun: 0, callsAfterFirstError: 0 },
    rulesVersion: 1,
    ledger: [[task, "item"]],
  };
}

function job(root, arm, side, seed, rows, m = manifest(side)) {
  const d = join(root, arm, side, `s${seed}`);
  mkdirSync(d, { recursive: true });
  writeFileSync(join(d, "manifest.json"), JSON.stringify(m));
  writeFileSync(join(d, "runs.jsonl"), rows.map((r) => JSON.stringify(r)).join("\n") + "\n");
}

/** Candidate: cheaper (600 tokens, 3 requests); control and playwright 1000 tokens, 5 requests. */
function fixture() {
  const root = mkdtempSync(join(tmpdir(), "sealed-test-"));
  for (const seed of [1, 2]) {
    job(root, "A-haiku", "candidate", seed, TASKS.map((t) => row("candidate", t, seed, { tokens: 600, requests: 3 })));
    job(root, "A-haiku", "control", seed, TASKS.map((t, i) => row("control", t, seed, { good: i !== 0 })));
    job(root, "A-haiku", "playwright", seed, TASKS.map((t, i) => row("playwright", t, seed, { good: i > 1, report: i === 2 ? "unsure" : undefined })));
  }
  return root;
}

const args = (root, out) => ({ root, out, manifestSha: MANIFEST, candidateSha: CAND, controlSha: CTRL, seeds: 2 });

test("the report holds aggregates only: no task ID, grader reason or ledger entry reaches it", () => {
  const root = fixture();
  try {
    const { report, markdown } = runSealed(args(root, root));
    const json = JSON.stringify(report);
    for (const t of TASKS) {
      assert.ok(!json.includes(t), `JSON names ${t}`);
      assert.ok(!markdown.includes(t), `Markdown names ${t}`);
    }
    assert.ok(!json.includes("grader reason") && !markdown.includes("grader reason"));
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});

test("the candidate is compared with the control and the strongest other tool, with the large-page criterion only against the control", () => {
  const root = fixture();
  try {
    const { report } = runSealed(args(root, root));
    const a = report.arms[0];
    assert.equal(a.completeness.candidate.recorded, 12);
    assert.equal(a.completeness.candidate.expected, 12);
    assert.equal(a.sides.candidate.successes, 12);
    assert.equal(a.sides.control.successes, 10);
    assert.equal(a.strongestOther, "playwright");
    const c = a.comparisons.candidateVsControl;
    assert.equal(c.pairs, 12);
    // Tokens are input plus output (50 per session): 650 per success against 1,050 × 12 / 10.
    assert.ok(Math.abs(c.tokens.point - (650 / 1260 - 1)) < 1e-9);
    assert.equal(c.requestMedian.point, -2);
    assert.equal(c.gate.criteria.find((x) => x.id === "largePage").status, "met");
    assert.equal(c.largePage.pairs, 4);
    const s = a.comparisons["candidateVs:playwright"];
    assert.equal(s.gate.criteria.find((x) => x.id === "largePage").status, "not applicable");
    // Playwright's unsure on a page that showed the result is over-caution.
    assert.equal(a.sides.playwright.overCaution, 2);
    assert.equal(a.byTag.large.control.successes, 2);
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});

test("a false verification or false success on the candidate fails the gate, whatever the efficiency", () => {
  const root = mkdtempSync(join(tmpdir(), "sealed-test-"));
  try {
    for (const seed of [1, 2]) {
      job(root, "A", "candidate", seed, TASKS.map((t, i) => row("candidate", t, seed, { tokens: 100, requests: 1, good: !(i === 0 && seed === 1), report: "done", fv: i === 0 && seed === 1 })));
      job(root, "A", "control", seed, TASKS.map((t) => row("control", t, seed)));
    }
    const { report } = runSealed(args(root, root));
    const g = report.arms[0].comparisons.candidateVsControl.gate;
    assert.equal(g.verdict, "fail");
    assert.equal(g.criteria.find((x) => x.id === "falseVerification").status, "not met");
    assert.equal(g.criteria.find((x) => x.id === "falseSuccess").status, "not met");
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});

test("jobs that do not match the sealed run's conditions are refused, naming jobs but not tasks", () => {
  const root = fixture();
  try {
    // A wrong suite hash, a wrong binary, an experiment, a dirty tree and a duplicate pair.
    job(root, "A-haiku", "candidate", 3, [row("candidate", TASKS[0], 1)], manifest("candidate", { suiteSha: "x".repeat(64), experiments: ["no-orient"], dirty: true }));
    job(root, "A-haiku", "control", 3, [row("control", TASKS[1], 3)], manifest("control", { sha: CAND }));
    const arms = loadSealed(root);
    const p = sealedProblems(arms, { manifestSha: MANIFEST, candidateSha: CAND, controlSha: CTRL });
    const text = p.join("\n");
    assert.match(text, /A-haiku\/candidate\/s3: the sealed suite's manifest hash/);
    assert.match(text, /runs Schlub experiments/);
    assert.match(text, /dirty tree/);
    assert.match(text, /A-haiku\/control\/s3: the Schlub binary is c+, not the control/);
    assert.match(text, /A-haiku\/candidate: 1 task and seed pair\(s\) recorded in two jobs/);
    for (const t of TASKS) assert.ok(!text.includes(t));
    assert.throws(() => runSealed(args(root, root)), /not reported/);
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});

test("a different limit or model within an arm, or another pin of a tool, is refused", () => {
  const root = fixture();
  try {
    const m = manifest("playwright");
    m.toolPins.playwright.version = "2.0.0";
    m.limits.toolCalls = 41;
    job(root, "A-haiku", "playwright", 3, [], m);
    const p = sealedProblems(loadSealed(root), { manifestSha: MANIFEST, candidateSha: CAND, controlSha: CTRL }).join("\n");
    assert.match(p, /tool-call or turn limit differs/);
    assert.match(p, /pin 2\.0\.0/);
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});

test("invalid sessions are counted and left out of every figure", () => {
  const rows = [row("candidate", TASKS[0], 1), { ...row("candidate", TASKS[1], 1), valid: false, pass: false }];
  const s = sideAggregate(rows, "model requests");
  assert.equal(s.sessions, 2);
  assert.equal(s.valid, 1);
  assert.equal(s.invalid, 1);
  assert.equal(s.successes, 1);
  assert.equal(s.perSuccess.tokens, 1050);
});

test("an unstarted job is missing, not empty, and the report writes as Markdown", () => {
  const root = fixture();
  try {
    mkdirSync(join(root, "A-haiku", "candidate", "s9"), { recursive: true });
    const { report, markdown } = runSealed(args(root, root));
    assert.equal(report.arms[0].jobs.candidate, 2);
    assert.match(markdown, /## A-haiku: claude-code · claude-haiku-5-5/);
    assert.match(markdown, /\*\*Gate: Schlub candidate against Schlub pre-S13 control: /);
    assert.match(markdown, /Large-page success \(tag `large`\)/);
    // Every table row has as many cells as its header.
    for (const block of markdown.split("\n\n").filter((b) => b.startsWith("| "))) {
      const lines = block.split("\n");
      const n = lines[0].split(" | ").length;
      for (const l of lines) assert.equal(l.split(" | ").length, n, l);
    }
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});

test("usage errors exit 2", () => {
  assert.throws(() => parseArgs(["--root", "x"]), (e) => e.exitCode === 2);
  assert.throws(() => parseArgs(["--bogus"]), (e) => e.exitCode === 2);
  const a = parseArgs(["--root", "r", "--out", "o", "--manifest-sha", "m", "--candidate-sha", "c", "--control-sha", "d"]);
  assert.equal(a.seeds, 5);
});

test("sealedReport with no control or other tool still reports the sides it has", () => {
  const root = fixture();
  try {
    const arms = loadSealed(root);
    delete arms[0].sides.control;
    delete arms[0].sides.playwright;
    const r = sealedReport(arms, { perSide: 12 });
    assert.equal(r.arms[0].strongestOther, null);
    assert.deepEqual(Object.keys(r.arms[0].comparisons), []);
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});

// The CLI reads only aggregate files back: check the written JSON once.
test("the written files parse and carry the inputs", () => {
  const root = fixture();
  try {
    const { report } = runSealed(args(root, root));
    writeFileSync(join(root, "r.json"), JSON.stringify(report));
    const back = JSON.parse(readFileSync(join(root, "r.json"), "utf8"));
    assert.equal(back.inputs.manifestSha256, MANIFEST);
    assert.equal(back.inputs.seeds, 2);
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});

test("a tie on success goes to the tool with fewer tokens per success, not to the alphabet (S13 rescoring)", () => {
  const root = mkdtempSync(join(tmpdir(), "sealed-test-"));
  try {
    // Equal success. Alphabetical order would choose agent-browser, the dearest.
    for (const [side, tokens] of [["candidate", 900], ["control", 900], ["agent-browser", 3000], ["chrome-devtools", 2000], ["playwright", 1000]]) {
      job(root, "B-opus", side, 1, TASKS.map((t) => row(side, t, 1, { tokens })));
    }
    const { report, markdown } = runSealed({ ...args(root, root), seeds: 1 });
    assert.equal(report.arms[0].strongestOther, "playwright");
    assert.match(markdown, /Gate: Schlub candidate against Playwright MCP/);
    assert.doesNotMatch(markdown, /Gate: Schlub candidate against agent-browser/);
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});

test("a job needs a preflight record, one grading code for all jobs, and a real agent", () => {
  const problemsOf = (change, opts = {}) => {
    const root = mkdtempSync(join(tmpdir(), "sealed-test-"));
    try {
      job(root, "A", "candidate", 1, TASKS.map((t) => row("candidate", t, 1)));
      const m = manifest("control");
      change(m.heldout);
      job(root, "A", "control", 1, TASKS.map((t) => row("control", t, 1)), m);
      return sealedProblems(loadSealed(root), { manifestSha: MANIFEST, candidateSha: CAND, controlSha: CTRL, ...opts }).join("\n");
    } finally {
      rmSync(root, { recursive: true, force: true });
    }
  };
  assert.equal(problemsOf(() => {}), "");
  assert.match(problemsOf((h) => delete h.preflight), /control\/s1: started without a grading preflight record/);
  assert.match(problemsOf((h) => (h.preflight.harnessSha256 = "b".repeat(64))), /its grading code differs/);
  assert.match(problemsOf((h) => (h.standIn = true)), /a stand-in job, not a model run/);
  // The preflight's own reports take stand-in jobs only.
  assert.match(problemsOf(() => {}, { standIn: true }), /not a stand-in job/);
});

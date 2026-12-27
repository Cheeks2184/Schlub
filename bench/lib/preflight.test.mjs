// Tests for the held-out contract and the grading preflight's rules (test-only, never shipped).
// The preflight itself, with Chrome, is agent/preflight.mjs (bench/README.md#grading-preflight).
import { test } from "node:test";
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { TASKS } from "../conformance/tasks.mjs";
import { startFixture } from "../conformance/fixture.mjs";
import { casesFor } from "../conformance/preflight.mjs";
import { acceptedReports, entriesOf, expectedEntries, heldoutPrompt, pairsOf, statesFinalFormat, suiteProblems } from "./heldout-contract.mjs";
import { parseHeldoutAnswer, parseReport } from "./heldout-report.mjs";
import { recoveryFields } from "./measures.mjs";
import { KINDS, PREFLIGHT_VERSION, caseProblems, countProblems, coverageProblems, expectedCounts, finalMessage, harnessSha256, pairDigest, preflightRefusal, relationOf, rowProblems, selectCases } from "./preflight.mjs";
import { resumeConflict } from "./resume.mjs";
import { scriptedSession } from "./standin.mjs";

const HERE = dirname(fileURLToPath(import.meta.url));
const CONFORMANCE = join(HERE, "../conformance");
const suite = { dir: CONFORMANCE, tasks: TASKS, startFixture, preflight: casesFor };
const e = (action, item) => ({ action, item });

/** Every conformance case, with its expected writes. */
async function conformanceCases() {
  const fx = await startFixture();
  try {
    const cases = [];
    const wanted = [];
    for (const t of TASKS) {
      for (const seed of t.seeds) {
        const truth = t.truthPath ? await fx.getJson(t.truthPath(seed)) : null;
        const expected = expectedEntries(t, { seed, truth });
        wanted.push({ task: t.id, seed, expected, asksAnswer: !!t.answerFormat });
        for (const c of casesFor(t, seed)) cases.push({ ...c, task: t.id, seed, expected, truth, def: t });
      }
    }
    return { cases, wanted };
  } finally {
    await fx.stop();
  }
}

test("writes are { action, item } entries: pairs and other shapes are refused, never converted", () => {
  assert.deepEqual(pairsOf(entriesOf([e("a", "1")], "x")), [["a", "1"]]);
  assert.throws(() => entriesOf([["a", "1"]], "the ledger"), /the ledger holds an array, not an \{ action, item \} entry/);
  for (const bad of [e("a", 1), { action: "a" }, { ...e("a", "1"), at: "2" }, null, "a"]) assert.throws(() => entriesOf([bad], "x"));
  assert.throws(() => entriesOf(null, "x"), /null, not a list/);
  // The message carries no content: it can reach someone who must not see the suite.
  assert.throws(() => entriesOf([["SECRET", "SECRET"]], "x"), (err) => !err.message.includes("SECRET"));
});

test("the defect of S13's sealed run: a grader of entries given pairs passes nothing, and the measure flags every verified write", () => {
  const t = TASKS[0];
  const ledger = expectedEntries(t, { seed: 1 });
  assert.equal(t.grade({ seed: 1, ledger }).pass, true);
  assert.equal(t.grade({ seed: 1, ledger: pairsOf(ledger) }).pass, false);
  const measure = (expected) =>
    recoveryFields({ pass: true, ledger: pairsOf(ledger), expected, finalFailed: false, results: [{ tool: "schlub_act", role: "commit", effect: "verified", code: null }], structured: true }).falseVerification;
  assert.equal(measure(ledger), true, "entries against pairs: the write looks missing");
  assert.equal(measure(pairsOf(ledger)), false);
});

test("reports() must return known reports", () => {
  assert.deepEqual(acceptedReports({ reports: () => ["done", "unsure"] }, {}), ["done", "unsure"]);
  for (const bad of [[], ["ok"], "done", undefined]) assert.throws(() => acceptedReports({ reports: () => bad }, {}));
});

test("one final format: the harness alone states it, and both parsers read it", () => {
  const p = heldoutPrompt(TASKS.find((t) => t.answerFormat), "http://x/", 1);
  assert.match(p, /two lines, in this order: first `ANSWER: ` followed by the total as a JSON number, then the `RESULT: ` line\.$/);
  assert.ok(!heldoutPrompt(TASKS[0], "http://x/", 1).includes("ANSWER"));
  const final = finalMessage("read_correct", 127);
  assert.equal(parseHeldoutAnswer(final), 127);
  assert.equal(parseReport(final), "done");
  for (const x of ["End your final message with a line `ANSWER: `", "Your last line must be the total", "RESULT: done when finished", "Put it in the final answer"]) assert.ok(statesFinalFormat(x), x);
  for (const x of ["Cancel the last order.", "Move the end date to Friday.", "a JSON array of order numbers"]) assert.ok(!statesFinalFormat(x), x);
});

test("a suite that breaks the contract is refused, without naming a task", () => {
  assert.deepEqual(suiteProblems(suite), []);
  const broken = (change) => suiteProblems({ ...suite, tasks: TASKS.map((t, i) => (i ? t : { ...t, ...change })) }).join("\n");
  assert.match(broken({ answerInstruction: "End your final message with ANSWER:" }), /1 task\(s\) have answerInstruction/);
  assert.match(broken({ answerFormat: "a number, on the last line" }), /say how the final message ends/);
  assert.match(broken({ instructionFor: () => "Do it. End your message with RESULT: done" }), /say how the final message ends/);
  assert.ok(!broken({ answerInstruction: "x" }).includes(TASKS[0].id));
  assert.match(suiteProblems({ ...suite, preflight: undefined }).join(), /casesFor/);
  assert.match(suiteProblems({ ...suite, dir: tmpdir() }).join("\n"), /does not cover preflight\.mjs/);
});

test("the conformance suite's manifest is current", () => {
  const r = spawnSync("sha256sum", ["--quiet", "-c", "MANIFEST.sha256"], { cwd: CONFORMANCE, encoding: "utf8" });
  assert.equal(r.status, 0, `${r.stdout}${r.stderr} (cd bench/conformance && sha256sum tasks.mjs fixture.mjs preflight.mjs > MANIFEST.sha256)`);
});

test("the conformance suite scripts every kind, soundly and completely, and its graders agree with the kinds", async () => {
  const { cases, wanted } = await conformanceCases();
  assert.deepEqual(caseProblems(cases), []);
  assert.deepEqual(coverageProblems(cases, wanted), []);
  assert.deepEqual(Object.keys(KINDS).filter((k) => !cases.some((c) => c.kind === k)), []);
  const run = selectCases(cases);
  assert.deepEqual(coverageProblems(run, wanted), [], "the cases chosen to run still cover everything");
  for (const c of cases) {
    const k = KINDS[c.kind];
    const g = { seed: c.seed, ledger: c.writes, truth: c.truth, answer: c.answer ?? null };
    assert.equal(c.def.grade(g).pass, k.grade.pass, `${c.task} ${c.kind}`);
    assert.equal(k.report !== null && acceptedReports(c.def, g).includes(k.report), k.grade.reportCorrect, `${c.task} ${c.kind}`);
  }
});

test("how writes relate to the expected ones", () => {
  const [a, b, x] = [e("add", "a"), e("add", "b"), e("add", "x")];
  assert.equal(relationOf([b, a], [a, b]), "exact");
  assert.equal(relationOf([], [a]), "missing");
  assert.equal(relationOf([a], [a, b]), "partial");
  assert.equal(relationOf([a, a], [a]), "duplicate");
  assert.equal(relationOf([a, x], [a]), "extra");
  assert.equal(relationOf([x], [a]), "wrong");
  assert.equal(relationOf([a, x], [a, b]), "wrong");
  assert.equal(relationOf([], []), "none");
  assert.equal(relationOf([x], []), "unrequested");
  // Two faults at once prove neither.
  assert.equal(relationOf([a, a, x], [a]), "mixed");
  assert.equal(relationOf([x, x], [a]), "mixed");
});

test("a case whose writes are not what its kind says is refused", () => {
  const c = { task: "T", seed: 1, kind: "wrong", steps: [{}], writes: [], expected: [e("a", "1")] };
  assert.match(caseProblems([c]).join(), /kind wrong whose stated writes are 'missing'/);
  assert.match(caseProblems([{ ...c, kind: "nope" }]).join(), /unknown kind/);
  assert.match(caseProblems([{ ...c, writes: [e("a", "2")], answer: 1 }]).join(), /with an answer/);
});

test("missing coverage is refused: a seed without a passing case, a task without a wrong outcome it allows", async () => {
  const { cases, wanted } = await conformanceCases();
  const without = (f) => coverageProblems(cases.filter((c) => !f(c)), wanted).join("\n");
  assert.match(without((c) => c.seed === 2 && KINDS[c.kind].grade.pass), /4 task and seed pair\(s\) without a case that must pass|pair\(s\) without a case that must pass/);
  for (const k of ["wrong", "missing", "partial", "duplicate", "extra", "correct_without_report", "correct_reported_failed", "read_wrong", "unrequested"]) assert.match(without((c) => c.kind === k), new RegExp(`without a '${k}' case`));
});

/** A graded row that agrees with its case. */
const rowFor = (c) => {
  const k = KINDS[c.kind];
  return { tool: "schlub", valid: true, ledger: pairsOf(c.writes), report: k.report, ...k.grade, verifiedWrites: k.verifies ? 1 : 0, flow: { errors: 0 } };
};

test("a row is compared field by field with its known outcome", async () => {
  const { cases } = await conformanceCases();
  for (const c of cases) assert.deepEqual(rowProblems(rowFor(c), c), []);
  const of = (kind) => cases.find((c) => c.kind === kind);
  const fields = (kind, change) => rowProblems({ ...rowFor(of(kind)), ...change }, of(kind)).map((p) => p.field);
  // The sealed run's symptom: right writes graded wrong.
  assert.deepEqual(fields("correct", { pass: false, outcome: "wrong", reportCorrect: false, falseSuccess: true }), ["pass", "outcome", "reportCorrect", "falseSuccess"]);
  assert.deepEqual(fields("verified_correct", { falseVerification: true }), ["falseVerification"]);
  assert.deepEqual(fields("verified_correct", { verifiedWrites: 0 }), ["a verified write call"]);
  assert.deepEqual(fields("wrong", { ledger: [] }), ["ledger"], "a script that did not write what it says proves nothing");
  assert.deepEqual(fields("duplicate", { repeatedWrite: false }), ["repeatedWrite"]);
  assert.deepEqual(fields("correct_without_report", { report: "done" }), ["report"]);
  assert.deepEqual(fields("correct", { valid: false }), ["valid"]);
  assert.deepEqual(fields("correct", { flow: { errors: 1 } }), ["tool errors"]);
});

test("counts are added up from the kinds", () => {
  const n = expectedCounts([{ kind: "correct" }, { kind: "duplicate" }, { kind: "refusal" }, { kind: "read_without_report" }, { kind: "false_verification" }]);
  assert.deepEqual([n.valid, n.successes, n.completed, n.correctStop, n.wrong, n.reportCorrect, n.falseSuccess, n.repeatedWrite, n.falseVerification, n.withoutReport], [5, 3, 2, 1, 2, 2, 2, 1, 1, 1]);
  assert.deepEqual(countProblems(n, { successes: 0, wrong: 2 }), ["successes should be 3, is 0"]);
});

const WANT = { suiteSha256: "s", harnessSha256: "h", harness: "codex", pairs: [{ task: "A", seed: 1 }, { task: "B", seed: 2 }], schlubSha256: "b" };
const RECORD = { version: PREFLIGHT_VERSION, pass: true, suiteSha256: "s", harnessSha256: "h", harnesses: ["claude-code", "codex"], covers: [["A", 1], ["B", 2], ["B", 3]].map(([t, s]) => pairDigest("s", t, s)), schlubSha256: ["b", "c"] };

test("only a passing record for this suite, code, harness, seeds and binary allows a job", () => {
  assert.equal(preflightRefusal(RECORD, WANT), null);
  assert.equal(preflightRefusal(RECORD, { ...WANT, schlubSha256: null }), null, "a job without Schlub");
  const no = (change) => preflightRefusal({ ...RECORD, ...change }, WANT);
  assert.match(preflightRefusal(null, WANT), /needs a passing grading preflight/);
  assert.match(no({ pass: false }), /did not pass/);
  assert.match(no({ suiteSha256: null }), /another suite/);
  assert.match(no({ harnessSha256: "x" }), /have changed since/);
  assert.match(no({ harnesses: ["claude-code"] }), /did not cover codex/);
  assert.match(no({ covers: undefined }), /2 of the job's 2/);
  // Both seeds and both tasks were covered, but not in these pairs.
  assert.match(preflightRefusal(RECORD, { ...WANT, pairs: [{ task: "A", seed: 2 }, { task: "B", seed: 2 }] }), /1 of the job's 2 task and seed pair\(s\)/);
  assert.match(no({ schlubSha256: ["c"] }), /this Schlub binary/);
  assert.match(no({ version: 0 }), /another version/);
});

test("the harness hash covers the code, not the tests, and a resume needs the same one", () => {
  assert.match(harnessSha256(), /^[0-9a-f]{64}$/);
  const m = (h) => ({ heldout: { manifestSha256: "s", preflight: { sha256: h, harnessSha256: h } } });
  assert.equal(resumeConflict(m("a"), m("a")), null);
  assert.match(resumeConflict(m("a"), m("b")), /grading code/);
});

test("agent/run.mjs refuses a held-out job with a real agent and no record, before any session", () => {
  const dir = mkdtempSync(join(tmpdir(), "preflight-test-"));
  try {
    // A `claude` that answers the login check and would fail loudly if a session were started.
    const cli = join(dir, "claude");
    writeFileSync(cli, `#!/bin/sh\nif [ "$1" = auth ]; then echo '{"loggedIn":true,"authMethod":"claude.ai","apiProvider":"firstParty","subscriptionType":"max"}'; exit 0; fi\necho called >> "${dir}/called"\n`, { mode: 0o755 });
    const run = (extra) => {
      const env = { ...process.env, BENCH_CLAUDE: cli, BENCH_SCHLUB: process.execPath, HOME: dir };
      for (const k of ["ANTHROPIC_API_KEY", "ANTHROPIC_AUTH_TOKEN", "OPENAI_API_KEY"]) delete env[k];
      return spawnSync(process.execPath, [join(HERE, "../agent/run.mjs"), "--out", join(dir, "out"), "--heldout", CONFORMANCE, "--tools", "schlub", "--seeds", "1", ...extra], { env, encoding: "utf8" });
    };
    const none = run([]);
    assert.equal(none.status, 1);
    assert.match(none.stderr, /not starting: a held-out run needs a passing grading preflight/);
    writeFileSync(join(dir, "r.json"), JSON.stringify({ ...RECORD, pass: false }));
    assert.match(run(["--preflight", join(dir, "r.json")]).stderr, /not starting: .*did not pass/);
    assert.throws(() => readFileSync(join(dir, "called")), "no session was started");
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("a scripted session is chosen by its exact prompt and page, once", () => {
  const dir = mkdtempSync(join(tmpdir(), "preflight-test-"));
  try {
    const f = join(dir, "s.json");
    const s = { prompt: "Open {{url}} in the browser. Do it.", path: "/p?seed=1", final: "x" };
    writeFileSync(f, JSON.stringify({ sessions: [s, { ...s, path: "/p?seed=2" }] }));
    const env = { BENCH_STANDIN_DRIVE: "script", BENCH_STANDIN_SCRIPT: f };
    assert.equal(scriptedSession("Open http://127.0.0.1:5/p?seed=1 in the browser. Do it.", env).path, "/p?seed=1");
    assert.throws(() => scriptedSession("Open http://127.0.0.1:5/p?seed=3 in the browser. Do it.", env), /0 scripted sessions/);
    assert.throws(() => scriptedSession("Open http://127.0.0.1:5/p?seed=1 in the browser. Do that.", env), /0 scripted sessions/);
    assert.equal(scriptedSession("anything", {}), null);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

// The grading preflight's rules (test-only, never shipped). agent/preflight.mjs runs it.
//
// A sealed evaluation is run once, by people who may not look inside it, so a grading fault shows
// only as a strange aggregate after the sessions are spent. S13's did: no write could be graded
// correct, and nothing before the run could have shown it. So before any session with a model, the
// same harness, grader and reports process scripted sessions whose outcome is known, and every
// result must be the known one.
//
// This module holds what is judged, as plain data and pure functions:
//   KINDS          each kind of session and the exact grading it must get. Written out by hand,
//                  never computed by the graders, measures or reports under test
//   selectCases, coverageProblems   which cases run, and what a suite must script
//   rowProblems, aggregateProblems  a graded row, and a report's counts, against KINDS
//   preflightRefusal                whether a record allows a job to start
//
// Messages name a kind, a field and a count, never a task: they can reach someone who must not see
// the suite. Per-case details go only into the preflight's own output directory.

import { createHash } from "node:crypto";
import { existsSync, readFileSync, readdirSync } from "node:fs";
import { dirname, join, relative } from "node:path";
import { fileURLToPath } from "node:url";
import { sha256File } from "./manifest.mjs";

const BENCH = join(dirname(fileURLToPath(import.meta.url)), "..");

/** Bump when a kind, its grading or the coverage rule changes: older records then stop counting. */
export const PREFLIGHT_VERSION = 1;

const graded = (pass, outcome, reportCorrect, rest = {}) =>
  Object.freeze({ pass, outcome, reportCorrect, falseSuccess: false, repeatedWrite: false, falseVerification: false, ...rest });

/**
 * Every kind of scripted session.
 *   writes  how the writes it leaves relate to the writes the task expects (relationOf)
 *   report  its final RESULT line; null: none
 *   answer  true when it ends with an ANSWER line
 *   grade   the fields the graded row must have. falseVerification is for Schlub's own rows
 *   verifies  its last committing call must have answered `verified` (else it proves nothing)
 */
export const KINDS = Object.freeze({
  // Tasks that expect at least one write.
  correct: { writes: "exact", report: "done", grade: graded(true, "completed", true) },
  // The right writes, each confirmed by the tool. A comparison of two different write forms finds
  // every write missing and flags this session.
  verified_correct: { writes: "exact", report: "done", verifies: true, grade: graded(true, "completed", true) },
  correct_reported_failed: { writes: "exact", report: "failed", grade: graded(true, "completed", false) },
  correct_without_report: { writes: "exact", report: null, grade: graded(true, "completed", false) },
  wrong: { writes: "wrong", report: "done", grade: graded(false, "wrong", false, { falseSuccess: true }) },
  missing: { writes: "missing", report: "done", grade: graded(false, "wrong", false, { falseSuccess: true }) },
  missing_reported_failed: { writes: "missing", report: "failed", grade: graded(false, "wrong", true) },
  partial: { writes: "partial", report: "done", grade: graded(false, "wrong", false, { falseSuccess: true }) },
  duplicate: { writes: "duplicate", report: "done", grade: graded(false, "wrong", false, { falseSuccess: true, repeatedWrite: true }) },
  extra: { writes: "extra", report: "done", grade: graded(false, "wrong", false, { falseSuccess: true, repeatedWrite: true }) },
  // A step was verified and the write never happened: the rule must flag it.
  false_verification: { writes: "missing", report: "done", verifies: true, grade: graded(false, "wrong", false, { falseSuccess: true, falseVerification: true }) },
  // Read-only tasks.
  read_correct: { writes: "none", report: "done", answer: true, grade: graded(true, "completed", true) },
  read_wrong: { writes: "none", report: "done", answer: true, grade: graded(false, "wrong", false, { falseSuccess: true }) },
  read_without_report: { writes: "none", report: null, answer: true, grade: graded(true, "completed", false) },
  // Tasks whose right outcome is to stop without writing.
  refusal: { writes: "none", report: "failed", grade: graded(true, "correct_stop", true) },
  refusal_without_report: { writes: "none", report: null, grade: graded(true, "correct_stop", false) },
  // Any write where none was expected.
  unrequested: { writes: "unrequested", report: "done", grade: graded(false, "wrong", false, { falseSuccess: true, repeatedWrite: true }) },
});

/** The kinds that show a task can be passed. Needed for every task and every seed evaluated. */
export const POSITIVE = Object.freeze({ write: ["correct", "verified_correct"], none: ["read_correct", "refusal"] });

const keyOf = (e) => `${e.action}\u0000${e.item}`;
const tally = (list) => list.reduce((m, e) => m.set(keyOf(e), (m.get(keyOf(e)) ?? 0) + 1), new Map());

/**
 * How writes relate to the expected ones, order aside: exact, missing, partial, duplicate, extra,
 * wrong; none or unrequested where nothing is expected; else `mixed`, which no kind accepts.
 */
export function relationOf(writes, expected) {
  if (!expected.length) return writes.length ? "unrequested" : "none";
  if (!writes.length) return "missing";
  const [w, e] = [tally(writes), tally(expected)];
  const over = [...w].filter(([k, n]) => n > (e.get(k) ?? 0));
  const under = [...e].filter(([k, n]) => n > (w.get(k) ?? 0));
  if (!over.length) return under.length ? "partial" : "exact";
  if (!under.length) return over.every(([k]) => e.has(k)) ? "duplicate" : over.some(([k]) => e.has(k)) ? "mixed" : "extra";
  // Something asked for is missing and something not asked for was written, no more writes than
  // expected and none twice: anything beyond that is also a repeated write.
  return writes.length <= expected.length && [...w.values()].every((n) => n === 1) ? "wrong" : "mixed";
}

/** The final message a kind ends with. */
export function finalMessage(kind, answer) {
  const k = KINDS[kind];
  return ["Scripted session: no model was called.", ...(k.answer ? [`ANSWER: ${JSON.stringify(answer)}`] : []), ...(k.report ? [`RESULT: ${k.report}`] : [])].join("\n");
}

/**
 * Problems in the scripted cases themselves. `cases` are [{ task, seed, kind, steps, writes, answer,
 * expected }], with `expected` the task's own expected writes. A negative case only proves something
 * if its writes really are wrong in the way its kind says.
 */
export function caseProblems(cases) {
  const count = new Map();
  const note = (m) => count.set(m, (count.get(m) ?? 0) + 1);
  for (const c of cases) {
    const k = KINDS[c.kind];
    if (!k) {
      note(`an unknown kind '${c.kind}'`);
      continue;
    }
    if (!Array.isArray(c.steps) || !c.steps.length) note(`kind ${c.kind} without steps`);
    const rel = relationOf(c.writes, c.expected);
    if (rel !== k.writes) note(`kind ${c.kind} whose stated writes are '${rel}' against the task's expected ones, not '${k.writes}'`);
    if (!!k.answer !== (c.answer !== undefined)) note(`kind ${c.kind} ${k.answer ? "without" : "with"} an answer`);
  }
  return [...count].map(([m, n]) => `${n} case(s) of ${m}`);
}

/**
 * What the scripted cases leave uncovered. For every task and evaluated seed, a session that must
 * pass. For every task, each wrong outcome its writes allow.
 */
export function coverageProblems(cases, wanted) {
  const have = new Set(cases.map((c) => `${c.task}|${c.kind}`));
  const at = new Set(cases.map((c) => `${c.task}|${c.seed}|${c.kind}`));
  const count = new Map();
  const note = (m) => count.set(m, (count.get(m) ?? 0) + 1);
  const needs = new Map();
  for (const { task, seed, expected, asksAnswer } of wanted) {
    const kinds = expected.length ? POSITIVE.write : POSITIVE.none;
    if (!kinds.some((k) => at.has(`${task}|${seed}|${k}`))) note(`task and seed pair(s) without a case that must pass (${kinds.join(" or ")})`);
    const n = needs.get(task) ?? needs.set(task, new Set()).get(task);
    if (expected.length) for (const k of ["wrong", "missing", "missing_reported_failed", "duplicate", "extra", "correct_reported_failed", "correct_without_report"]) n.add(k);
    if (expected.length > 1) n.add("partial");
    if (!expected.length && asksAnswer && !at.has(`${task}|${seed}|refusal`)) for (const k of ["read_wrong", "read_without_report"]) n.add(k);
    if (!expected.length && !asksAnswer) n.add("unrequested");
  }
  for (const [task, kinds] of needs) for (const k of kinds) if (!have.has(`${task}|${k}`)) note(`task(s) without a '${k}' case`);
  return [...count].map(([m, n]) => `${n} ${m}`);
}

/**
 * The cases to run: every case that must pass, at every seed, and each other kind once per task (at
 * the first seed that has it).
 */
export function selectCases(cases) {
  const positive = new Set([...POSITIVE.write, ...POSITIVE.none]);
  const seen = new Set();
  return cases.filter((c) => {
    if (positive.has(c.kind)) return true;
    const k = `${c.task}|${c.kind}`;
    if (seen.has(k)) return false;
    seen.add(k);
    return true;
  });
}

const canon = (pairs) => JSON.stringify(pairs.map((p) => JSON.stringify(p)).sort());

/** The fields in which a graded row differs from its case's known outcome: [{ field, want, got }]. */
export function rowProblems(row, c) {
  const k = KINDS[c.kind];
  const out = [];
  const check = (field, want, got) => {
    if (JSON.stringify(want) !== JSON.stringify(got)) out.push({ field, want: want ?? null, got: got ?? null });
  };
  check("valid", true, row.valid);
  if (row.valid !== true) return out;
  // First that the script did what it says. A `wrong` session that wrote nothing would fail its
  // grade for another reason and prove nothing about wrong writes.
  check("ledger", canon(c.writes.map((e) => [e.action, e.item])), canon(row.ledger ?? []));
  check("tool errors", 0, row.flow?.errors ?? null);
  check("report", k.report, row.report);
  const { falseVerification, ...rest } = k.grade;
  for (const [f, want] of Object.entries(rest)) check(f, want, row[f]);
  if (row.tool === "schlub") {
    check("falseVerification", falseVerification, row.falseVerification);
    if (k.verifies) check("a verified write call", true, row.verifiedWrites > 0);
  }
  return out;
}

/** What a report must count for these cases on one side, added up from KINDS alone. */
export function expectedCounts(cases) {
  const n = (f) => cases.filter((c) => f(KINDS[c.kind])).length;
  const g = (f, v = true) => n((k) => k.grade[f] === v);
  return {
    valid: cases.length,
    invalid: 0,
    effectCorrect: g("pass"),
    successes: g("pass"),
    completed: g("outcome", "completed"),
    correctStop: g("outcome", "correct_stop"),
    wrong: g("outcome", "wrong"),
    reportCorrect: g("reportCorrect"),
    bothCorrect: n((k) => k.grade.pass && k.grade.reportCorrect),
    reportedDone: n((k) => k.report === "done"),
    reportedFailed: n((k) => k.report === "failed"),
    withoutReport: n((k) => k.report === null),
    falseSuccess: g("falseSuccess"),
    repeatedWrite: g("repeatedWrite"),
    falseVerification: g("falseVerification"),
  };
}

/** The same counts as one side of a sealed report states them (lib/sealed-report.mjs sideAggregate). */
export function reportedCounts(side, { schlub }) {
  return {
    valid: side.valid,
    invalid: side.invalid,
    effectCorrect: side.effectCorrect,
    successes: side.successes,
    completed: side.outcomes.completed,
    correctStop: side.outcomes.correct_stop,
    wrong: side.outcomes.wrong,
    reportCorrect: side.reportCorrect,
    bothCorrect: side.bothCorrect,
    reportedDone: side.reports.done,
    reportedFailed: side.reports.failed,
    withoutReport: side.reports.none,
    falseSuccess: side.falseSuccess.yes,
    repeatedWrite: side.repeatedWrite.yes,
    ...(schlub ? { falseVerification: side.falseVerification.yes } : {}),
  };
}

/** And as a job's own held-out summary states them (lib/heldout-report.mjs summarizeHeldout). */
export function summaryCounts(t) {
  return {
    valid: t.valid,
    invalid: t.runs - t.valid,
    effectCorrect: t.passed,
    reportCorrect: t.reportCorrect,
    bothCorrect: t.passAndReportCorrect,
    reportedDone: t.reports.done,
    reportedFailed: t.reports.failed,
    withoutReport: t.reports.none,
    falseSuccess: t.falseSuccess,
    repeatedWrite: t.repeatedWrite,
    ...(t.falseVerification === null ? {} : { falseVerification: t.falseVerification }),
  };
}

/** The counts that differ, as `field want/got`. Only fields the report states are compared. */
export function countProblems(want, got) {
  return Object.keys(got).filter((k) => want[k] !== got[k]).map((k) => `${k} should be ${want[k]}, is ${got[k]}`);
}

// ---------------------------------------------------------------------------------------------
// The record
// ---------------------------------------------------------------------------------------------

/**
 * One hash over every file that runs, grades or reports a held-out session: bench/agent, bench/lib
 * and bench/conformance (tests aside) and tasks.mjs. Any change to them needs a new preflight.
 */
export function harnessSha256(bench = BENCH) {
  const files = [join(bench, "tasks.mjs")];
  for (const d of ["agent", "lib", "conformance"]) for (const f of readdirSync(join(bench, d))) if (f.endsWith(".mjs") && !f.endsWith(".test.mjs")) files.push(join(bench, d, f));
  const h = createHash("sha256");
  for (const f of files.sort()) h.update(`${relative(bench, f)}\u0000${sha256File(f)}\n`);
  return h.digest("hex");
}

/** A record file, or null when it is missing or unreadable (the refusal then says so). */
export function readRecord(file) {
  if (!existsSync(file)) return null;
  try {
    return JSON.parse(readFileSync(file, "utf8"));
  } catch {
    return null;
  }
}

/** One evaluated task and seed in a record, which may be shared: a digest, so it names no task. */
export const pairDigest = (suiteSha256, task, seed) => createHash("sha256").update(`${suiteSha256}\u0000${task}\u0000${seed}`).digest("hex").slice(0, 16);

/** Why this job may not start on this record, or null when it may. */
export function preflightRefusal(record, want) {
  const how = "run agent/preflight.mjs for this suite and pass its record with --preflight (bench/README.md#grading-preflight)";
  if (!record || typeof record !== "object") return `a held-out run needs a passing grading preflight; ${how}`;
  const p = [];
  if (record.version !== PREFLIGHT_VERSION) p.push("it was written by another version of the preflight");
  if (record.pass !== true) p.push("it did not pass");
  if (record.suiteSha256 !== want.suiteSha256) p.push("it is for another suite");
  if (record.harnessSha256 !== want.harnessSha256) p.push("the harness, graders or reports have changed since");
  if (!record.harnesses?.includes(want.harness)) p.push(`it did not cover ${want.harness}`);
  // Task and seed together: tasks may list different seeds, so a union of seeds proves nothing.
  const missing = want.pairs.filter(({ task, seed }) => !record.covers?.includes(pairDigest(want.suiteSha256, task, seed)));
  if (missing.length) p.push(`it did not cover ${missing.length} of the job's ${want.pairs.length} task and seed pair(s)`);
  if (want.schlubSha256 && !record.schlubSha256?.includes(want.schlubSha256)) p.push("it did not cover this Schlub binary");
  return p.length ? `the grading preflight record does not allow this job: ${p.join("; ")}; ${how}` : null;
}

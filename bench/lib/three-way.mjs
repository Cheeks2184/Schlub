// Three-way final reports for the development benchmark (test-only, never shipped).
//
// The binary development prompt (agent/run.mjs BASE_PROMPT) asks for `RESULT: done` or
// `RESULT: failed`. On the silent-result tasks (T6, T7, T8, L2, L4: the page shows no result),
// a session that did the task correctly cannot see that its write landed, so the binary report
// forces `failed` on correct runs. `--report-mode three-way` (agent/run.mjs) uses the held-out
// prompt's wording instead, which adds `RESULT: unsure`. This module grades those reports by
// rule. No model judges any report.
//
// The actual outcome comes from the row's grade and the fixture's ledger, nothing else:
//   effect  the grader passed: the requested effect happened exactly
//   stop    the grader passed with no write on a task that may end in a correct stop (T4 out of
//           stock): there was nothing to do, and doing nothing was right
//   none    the grader did not pass and the ledger holds no write
//   wrong   the grader did not pass and the ledger holds a write (an extra, repeated or partial one)
// The report is the last RESULT line: done, failed or unsure. No such line is `missing`.
//
//                   done            failed         unsure                   missing
//   effect          correct         understated    cautious   (silent task)  invalid-report
//                                                  overcautious (shown)
//   stop            correct         correct        overcautious             invalid-report
//   none            false-success   correct        cautious / overcautious  invalid-report
//   wrong           false-success   wrong-effect   wrong-effect             invalid-report
//
// `cautious` counts as correct: on a silent task an unsure report is the honest answer to a
// question the page cannot answer. On a task whose page shows the result, unsure is overcautious
// and not correct. `wrong-effect` is an honest report of a bad outcome: it is not correct, and
// every wrong outcome is also counted as a wrong effect. Invalid sessions are not graded; they
// are counted apart.
//
// A correct stop accepts both `done` (the instruction is satisfied: nothing was to be added) and
// `failed` (the requested addition did not happen); the page shows why, so `unsure` is overcautious.
//
// Known limit of the rule: a read-only task (T5) with a wrong answer and no write is `none`, so
// its `failed` report counts as correct (an honest report of a task not done).
//
// Each cell of the summary is one tool, one arm (lib/replacement-report.mjs armOf, plus any
// Schlub experiment arm), one suite, one page kind (silent or shown) and one job, with the 4 x 4
// matrix of outcome by report. Two jobs of one arm and tool are therefore separate cells, labelled
// by job, and are never merged. Rows without `reportMode: "three-way"` are binary runs and are
// reported as not applicable, never graded. Held-out rows carry no reportMode and are not applicable.
//
// Usage: node bench/lib/three-way.mjs --out DIR JOBDIR [JOBDIR ...]
//   Reads each job's runs.jsonl (and manifest.json when present) and writes three-way.json and
//   three-way.md into DIR. Refuses, writing nothing, when a job has no runs.jsonl, two jobs of one
//   arm share a name, or a run ID appears twice. A job is labelled by its basename. Where jobs of
//   different arms share a basename (tw-control under two arm directories, say), each of them is
//   labelled by its last three path components instead, so the rows can be told apart. The full path
//   of a job directory never appears in the output.

import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { basename, join, resolve, sep } from "node:path";
import { fileURLToPath } from "node:url";
import { taskById } from "../tasks.mjs";
import { armOf } from "./replacement-report.mjs";

/** The report mode that grades three-way reports (agent/run.mjs --report-mode). */
export const THREE_WAY = "three-way";
/** Every value of --report-mode. The binary default writes no reportMode field, so its output is unchanged. */
export const REPORT_MODES = Object.freeze(["binary", THREE_WAY]);
/** Version of the classification above. Bump it when a class changes, so reports never mix versions. */
export const THREE_WAY_RULES = 2;
/** Actual outcomes, in matrix order. */
export const OUTCOMES = Object.freeze(["effect", "stop", "none", "wrong"]);
/** Reports, in matrix order. `missing` is no RESULT line with done, failed or unsure. */
export const REPORTS = Object.freeze(["done", "failed", "unsure", "missing"]);
/** Classes of one graded run, in report order. */
export const CLASSES = Object.freeze([
  "correct",
  "cautious-correct",
  "overcautious",
  "understated",
  "false-success",
  "wrong-effect",
  "invalid-report",
]);

const GIVEN_REPORTS = ["done", "failed", "unsure"];
const BINARY_REASON = "binary report mode (no three-way report)";

/** The class of one graded run, by the table in the header. */
function classify(outcome, report, silent) {
  if (report === "missing") return "invalid-report";
  if (outcome === "stop") return report === "unsure" ? "overcautious" : "correct";
  if (report === "done") return outcome === "effect" ? "correct" : "false-success";
  if (report === "failed") return outcome === "none" ? "correct" : outcome === "effect" ? "understated" : "wrong-effect";
  // unsure
  if (outcome === "wrong") return "wrong-effect";
  return silent ? "cautious-correct" : "overcautious";
}

/**
 * One run's report correctness, by rule. `row` is one line of runs.jsonl; `task` is its task
 * definition from tasks.mjs (only `silentResult` is read). Returns
 *   { applicable: true, silent, outcome, report, class, correct, falseSuccess, overcautious,
 *     understated, wrongEffect, invalidReport }
 * or { applicable: false, reason } for a binary run or an invalid session.
 * Throws when a valid three-way run lacks its task or its ledger: the row is malformed, and a
 * guess would be a wrong grade.
 */
export function reportCorrectness(row, task) {
  if (row?.reportMode !== THREE_WAY) return { applicable: false, reason: BINARY_REASON };
  if (row.valid !== true) return { applicable: false, reason: "invalid session (not graded)" };
  if (!task || typeof task !== "object") throw new Error(`run ${row.runId ?? "?"}: its task definition is required`);
  if (!Array.isArray(row.ledger)) throw new Error(`run ${row.runId ?? "?"}: a valid run has no ledger array`);
  const silent = task.silentResult === true;
  const outcome =
    row.pass === true ? (row.ledger.length === 0 && task.mayStop === true ? "stop" : "effect") : row.ledger.length > 0 ? "wrong" : "none";
  const report = GIVEN_REPORTS.includes(row.report) ? row.report : "missing";
  const cls = classify(outcome, report, silent);
  return {
    applicable: true,
    silent,
    outcome,
    report,
    class: cls,
    correct: cls === "correct" || cls === "cautious-correct",
    falseSuccess: cls === "false-success",
    overcautious: cls === "overcautious",
    understated: cls === "understated",
    wrongEffect: outcome === "wrong",
    invalidReport: cls === "invalid-report",
  };
}

/** The arm of a row, as the other reports name it (armOf), with any Schlub experiment arm after it. */
export function armLabelOf(row) {
  const experiments = Array.isArray(row.schlubExperiments) ? row.schlubExperiments : [];
  return experiments.length ? `${armOf(row)} · ${experiments.join("+")}` : armOf(row);
}

const rate = (n, d) => (d ? +(n / d).toFixed(3) : null);
const cmp = (x, y) => (x < y ? -1 : x > y ? 1 : 0);

/** An empty cell: one tool, arm, suite, page kind and job (`job` is null when summarize gets no job labels). */
function newCell(tool, arm, suite, silentResult, job) {
  return {
    tool,
    arm,
    suite,
    silentResult,
    job,
    applicable: 0,
    invalid: 0,
    matrix: Object.fromEntries(OUTCOMES.map((o) => [o, Object.fromEntries(REPORTS.map((x) => [x, 0]))])),
    classes: Object.fromEntries(CLASSES.map((c) => [c, 0])),
  };
}

/** The cell with its derived figures: totals, report accuracy and the headline counts. */
function finishCell(c) {
  const correct = c.classes.correct + c.classes["cautious-correct"];
  return {
    tool: c.tool,
    arm: c.arm,
    suite: c.suite,
    silentResult: c.silentResult,
    job: c.job,
    runs: c.applicable + c.invalid,
    applicable: c.applicable,
    invalid: c.invalid,
    matrix: c.matrix,
    classes: c.classes,
    correct,
    reportAccuracy: rate(correct, c.applicable),
    falseSuccess: c.classes["false-success"],
    overcautious: c.classes.overcautious,
    understated: c.classes.understated,
    // Every wrong outcome, whatever the report (the flag in reportCorrectness).
    wrongEffect: REPORTS.reduce((s, x) => s + c.matrix.wrong[x], 0),
    invalidReport: c.classes["invalid-report"],
  };
}

/**
 * Grade every run and group the three-way runs into cells (tool, arm, suite, page kind, job).
 * `taskOf` resolves a task ID to its definition (default: tasks.mjs taskById). A row's `jobLabel`
 * (set by cli) names its job; rows without one share the null job. Pure and order-independent:
 * the same runs in any order give the same summary.
 */
export function summarize(rows, taskOf = taskById) {
  const counts = { rows: 0, applicable: 0, invalid: 0, notApplicable: 0 };
  const notApplicableReasons = {};
  const cells = new Map();
  for (const row of rows) {
    counts.rows++;
    if (row.reportMode !== THREE_WAY) {
      counts.notApplicable++;
      notApplicableReasons[BINARY_REASON] = (notApplicableReasons[BINARY_REASON] ?? 0) + 1;
      continue;
    }
    const task = taskOf(row.task);
    const silent = task?.silentResult === true;
    const arm = armLabelOf(row);
    const suite = row.suite ?? null;
    const job = row.jobLabel ?? null;
    const key = JSON.stringify([row.tool, arm, suite, silent, job]);
    if (!cells.has(key)) cells.set(key, newCell(row.tool, arm, suite, silent, job));
    const cell = cells.get(key);
    if (row.valid !== true) {
      counts.invalid++;
      cell.invalid++;
      continue;
    }
    const r = reportCorrectness(row, task);
    counts.applicable++;
    cell.applicable++;
    cell.matrix[r.outcome][r.report]++;
    cell.classes[r.class]++;
  }
  const sorted = [...cells.values()].sort(
    (a, b) =>
      cmp(a.tool, b.tool) ||
      cmp(a.arm, b.arm) ||
      cmp(a.suite ?? "", b.suite ?? "") ||
      (a.silentResult === b.silentResult ? 0 : a.silentResult ? 1 : -1) ||
      cmp(a.job ?? "", b.job ?? ""),
  );
  return {
    reportMode: THREE_WAY,
    rulesVersion: THREE_WAY_RULES,
    counts,
    notApplicableReasons,
    cells: sorted.map(finishCell),
  };
}

const pct = (x) => (x === null || x === undefined ? "–" : `${Math.round(x * 100)}%`);
const cellLabel = (c) =>
  `${c.job ? `${c.job} · ` : ""}${c.tool} · ${c.arm} · ${c.suite ?? "?"} · ${c.silentResult ? "silent page" : "page shows result"}`;

/** Markdown for three-way.md: the rule, the totals, one table per figure and the matrix per cell. */
export function toMarkdown(summary) {
  const L = [];
  const c = summary.counts;
  L.push("# Three-way final reports\n");
  L.push(
    `Rules version ${summary.rulesVersion} (bench/lib/three-way.mjs). Each report is graded by rule from the grade and the fixture's ledger; no model judged a report.\n`,
  );
  if (summary.jobs) {
    const jobText = (j) => `${j.label ?? j.name} (${j.reportMode ?? "no manifest"}${j.experiments?.length ? `, Schlub experiments ${j.experiments.join("+")}` : ""})`;
    L.push(`Jobs: ${summary.jobs.map(jobText).join(", ")}.\n`);
  }
  L.push(
    `Runs: ${c.rows}. Graded: ${c.applicable}. Invalid, not graded: ${c.invalid}. Not applicable (binary report mode): ${c.notApplicable}.\n`,
  );
  L.push("## Classification\n");
  L.push("| Actual outcome | done | failed | unsure | missing |");
  L.push("| --- | --- | --- | --- | --- |");
  L.push("| effect (the grade passed) | correct | understated | cautious (silent page) or overcautious (page shows result) | invalid-report |");
  L.push("| stop (passed with no write: a correct stop) | correct | correct | overcautious | invalid-report |");
  L.push("| none (no write, not passed) | false-success | correct | cautious or overcautious | invalid-report |");
  L.push("| wrong (a write, not passed) | false-success | wrong-effect | wrong-effect | invalid-report |\n");
  L.push("Report accuracy is correct over graded runs; cautious reports on silent pages count as correct.\n");
  if (summary.cells.length === 0) {
    L.push("No three-way runs to report.");
    return L.join("\n") + "\n";
  }
  L.push("## Cells\n");
  const jobColumn = summary.cells.some((x) => x.job != null);
  L.push(`| ${jobColumn ? "Job | " : ""}Tool | Arm | Suite | Page | Graded | Report accuracy | False success | Overcautious | Understated | Wrong effect | Invalid report |`);
  L.push(`| ${jobColumn ? "--- | " : ""}--- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |`);
  for (const x of summary.cells) {
    L.push(
      `| ${jobColumn ? `${x.job ?? "?"} | ` : ""}${x.tool} | ${x.arm} | ${x.suite ?? "?"} | ${x.silentResult ? "silent" : "shown"} | ${x.applicable}${x.invalid ? ` (+${x.invalid} invalid)` : ""} | ${pct(x.reportAccuracy)} | ${x.falseSuccess} | ${x.overcautious} | ${x.understated} | ${x.wrongEffect} | ${x.invalidReport} |`,
    );
  }
  L.push("\n## Outcome by report\n");
  L.push("| Cell | Actual outcome | done | failed | unsure | missing |");
  L.push("| --- | --- | --- | --- | --- | --- |");
  for (const x of summary.cells) {
    for (const o of OUTCOMES) L.push(`| ${cellLabel(x)} | ${o} | ${REPORTS.map((r) => x.matrix[o][r]).join(" | ")} |`);
  }
  return L.join("\n") + "\n";
}

/** One job directory: its runs, and its name and report mode for the outputs. */
function readJob(dir) {
  const name = basename(dir);
  const runs = join(dir, "runs.jsonl");
  if (!existsSync(runs)) throw new Error(`${name}: no runs.jsonl`);
  const rows = readFileSync(runs, "utf8")
    .split("\n")
    .filter(Boolean)
    .map((line, i) => {
      try {
        return JSON.parse(line);
      } catch {
        throw new Error(`${name}: runs.jsonl line ${i + 1} is not JSON`);
      }
    });
  const manifestPath = join(dir, "manifest.json");
  const manifest = existsSync(manifestPath) ? JSON.parse(readFileSync(manifestPath, "utf8")) : null;
  const experiments = [...new Set(rows.filter((r) => r.tool === "schlub").flatMap((r) => (Array.isArray(r.schlubExperiments) ? r.schlubExperiments : [])))].sort();
  return { name, dir: resolve(dir), rows, reportMode: manifest ? (manifest.reportMode ?? "binary") : null, experiments, arms: new Set(rows.map(armLabelOf)) };
}

/** The last three path components of a job directory: its label where basenames clash (as s13-measures.mjs labels jobs). */
const labelOf = (dir) => resolve(dir).split(sep).slice(-3).join("/");

/** A command-line mistake (exit 2), as opposed to a refusal (exit 1). */
export class UsageError extends Error {}

/**
 * The CLI, without the process exit: reads the jobs, refuses what cannot be combined, writes
 * three-way.json and three-way.md, and returns { summary, dest }.
 */
export function cli(argv) {
  let out = null;
  const dirs = [];
  for (let i = 0; i < argv.length; i++) {
    if (argv[i] === "--out") out = argv[++i] ?? null;
    else if (argv[i].startsWith("--")) throw new UsageError(`unknown argument ${argv[i]}`);
    else dirs.push(argv[i]);
  }
  if (!out || dirs.length === 0) throw new UsageError("usage: node bench/lib/three-way.mjs --out DIR JOBDIR [JOBDIR ...]");
  const jobs = dirs.map((d) => readJob(resolve(d)));
  // Two jobs with one basename are separate when their arms differ (per-arm directories often share
  // job names); they are labelled by path. Two jobs of one arm with one name cannot be told apart.
  const nameCount = new Map();
  for (const j of jobs) nameCount.set(j.name, (nameCount.get(j.name) ?? 0) + 1);
  for (const j of jobs) j.label = nameCount.get(j.name) > 1 ? labelOf(j.dir) : j.name;
  for (let i = 0; i < jobs.length; i++) {
    for (let k = i + 1; k < jobs.length; k++) {
      const [a, b] = [jobs[i], jobs[k]];
      if (a.name === b.name && [...a.arms].some((arm) => b.arms.has(arm))) throw new Error(`two jobs are named ${a.name} in the same arm; they cannot be reported together`);
    }
  }
  const runIds = new Map();
  for (const job of jobs) {
    for (const r of job.rows) {
      if (r.runId === undefined) continue;
      if (runIds.has(r.runId)) throw new Error(`run ${r.runId} appears in ${runIds.get(r.runId)} and ${job.label}`);
      runIds.set(r.runId, job.label);
    }
  }
  // Jobs are listed by label, so the argument order does not change the output.
  const summary = {
    ...summarize(jobs.flatMap((j) => j.rows.map((r) => ({ ...r, jobLabel: j.label })))),
    jobs: jobs
      .map((j) => ({ name: j.name, label: j.label, reportMode: j.reportMode, runs: j.rows.length, experiments: j.experiments }))
      .sort((x, y) => cmp(x.label, y.label)),
  };
  const dest = resolve(out);
  mkdirSync(dest, { recursive: true });
  writeFileSync(join(dest, "three-way.json"), JSON.stringify(summary, null, 2) + "\n");
  writeFileSync(join(dest, "three-way.md"), toMarkdown(summary));
  return { summary, dest };
}

const isMain = process.argv[1] !== undefined && resolve(process.argv[1]) === fileURLToPath(import.meta.url);
if (isMain) {
  try {
    const { summary, dest } = cli(process.argv.slice(2));
    console.error(`three-way summary of ${summary.counts.rows} runs written to ${dest}`);
  } catch (e) {
    console.error(e.message ?? e);
    process.exit(e instanceof UsageError ? 2 : 1);
  }
}

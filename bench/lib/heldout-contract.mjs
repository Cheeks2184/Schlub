// The held-out suite contract, as code (test-only, never shipped).
//
// A held-out suite is written outside this repository by someone who does not change Schlub, and
// agent/run.mjs loads it without its author and the harness's author ever comparing notes. S13's
// sealed run (2026-12-27) showed what an unstated interface costs: the suite described a write as
// `{action, item}`, the harness passed `[action, item]`, and no write in 1,400 sessions could be
// graded correct (evidence/s13/sealed-rescore). Suite and harness also each asked for a different
// last line, and one model then left its report out of 119 of 120 read-only sessions.
//
// So the interface is stated here once, checked when a suite is loaded, and proved end to end by
// agent/preflight.mjs before any model session. bench/README.md#held-out-suite describes it for
// suite authors; bench/conformance is a complete public example.
//
// Two forms of a write exist and only this module converts between them:
//   entry  { action, item }   what a suite's fixture records and what every suite function gets
//   pair   [action, item]     what saved rows and lib/measures.mjs use

import { existsSync, readFileSync } from "node:fs";
import { join } from "node:path";

export class ContractError extends Error {}

/** What every held-out task must define. `answerFormat` only when the task asks for an answer. */
export const TASK_FIELDS = Object.freeze(["id", "pageFor", "instructionFor", "grade", "reports", "expectedLedger"]);
/** The files a suite must seal: all are named in its MANIFEST.sha256. */
export const SUITE_FILES = Object.freeze(["tasks.mjs", "fixture.mjs", "preflight.mjs"]);
export const REPORTS = Object.freeze(["done", "failed", "unsure"]);

const show = (v) => (v === null ? "null" : Array.isArray(v) ? "an array" : `a ${typeof v}`);

/**
 * A list of writes in the suite's form, checked and copied: `{ action, item }`, both strings and
 * nothing else. Anything else throws. It is never coerced: a silent conversion is how the sealed
 * run's grading failed. The message names the source and the form, never the content.
 */
export function entriesOf(list, what) {
  if (!Array.isArray(list)) throw new ContractError(`${what} is ${show(list)}, not a list of { action, item } entries`);
  return list.map((e) => {
    if (e === null || typeof e !== "object" || Array.isArray(e)) throw new ContractError(`${what} holds ${show(e)}, not an { action, item } entry`);
    const keys = Object.keys(e).sort();
    if (keys.join() !== "action,item" || typeof e.action !== "string" || typeof e.item !== "string") {
      throw new ContractError(`${what} holds an entry that is not exactly { action, item } with two strings`);
    }
    return Object.freeze({ action: e.action, item: e.item });
  });
}

/** Entries as the [action, item] pairs that rows and lib/measures.mjs use. */
export const pairsOf = (entries) => entries.map((e) => [e.action, e.item]);

/** The writes a held-out task expects for this seed, as checked entries. */
export const expectedEntries = (task, { seed, truth }) => entriesOf(task.expectedLedger({ seed, truth }), "expectedLedger()");

/**
 * The final reports the suite accepts for what happened, checked. `answer` is passed because the
 * ledger alone cannot show that a read-only task's answer was wrong.
 */
export function acceptedReports(task, { seed, ledger, truth, answer = null }) {
  const ok = task.reports({ seed, ledger, truth, answer });
  if (!Array.isArray(ok) || !ok.length || ok.some((r) => !REPORTS.includes(r))) throw new ContractError("reports() must return a non-empty list of done, failed or unsure");
  return ok;
}

/**
 * Words that would make a suite's own text compete with the harness over how the final message
 * ends. The harness alone states the final format (heldoutPrompt).
 */
const FINAL_FORMAT = /\b(RESULT|ANSWER)\s*:|\b(final|last|closing)\s+(message|answer|line|reply|response)\b|\bend\s+(your|the)\s+(message|answer|reply|response)\b/i;

/** True when a suite text says how the final message should look. */
export const statesFinalFormat = (text) => FINAL_FORMAT.test(String(text ?? ""));

/**
 * The user message of a held-out session. The harness's system prompt asks for a last line
 * `RESULT: ...`. For a task with an answer, this adds one line and says where it goes in relation
 * to that one, so there is a single final format.
 */
export function heldoutPrompt(task, url, seed) {
  const p = `Open ${url} in the browser. ${task.instructionFor(seed)}`;
  if (!task.answerFormat) return p;
  return `${p} Finish your final message with two lines, in this order: first \`ANSWER: \` followed by ${task.answerFormat}, then the \`RESULT: \` line.`;
}

/**
 * Everything wrong with a suite's shape, as messages that name no task: they can reach the console
 * of someone who must not see the suite.
 */
export function suiteProblems({ dir, tasks, startFixture, preflight }) {
  const problems = [];
  if (!Array.isArray(tasks) || !tasks.length || typeof startFixture !== "function") return ["it does not export TASKS and startFixture"];
  if (typeof preflight !== "function") problems.push("preflight.mjs does not export casesFor(task, seed): every suite scripts its own grading checks (bench/README.md#grading-preflight)");
  const count = new Map();
  const note = (m) => count.set(m, (count.get(m) ?? 0) + 1);
  if (new Set(tasks.map((t) => t.id)).size !== tasks.length) problems.push("two tasks share an ID");
  for (const t of tasks) {
    const missing = TASK_FIELDS.filter((k) => !(k in t));
    for (const k of missing) note(`lack ${k}`);
    if (missing.length) continue;
    if (!Array.isArray(t.seeds) || !t.seeds.length) note("list no seeds");
    if ("answerInstruction" in t) note("have answerInstruction; give answerFormat (what the answer is, not where it goes), and the harness states the final format");
    if (t.answerFormat !== undefined && (typeof t.answerFormat !== "string" || !t.answerFormat)) note("have an answerFormat that is not text");
    if (statesFinalFormat(t.answerFormat) || (t.seeds ?? []).some((s) => statesFinalFormat(t.instructionFor(s)))) note("say how the final message ends, which only the harness may do");
  }
  for (const [m, n] of count) problems.push(`${n} task(s) ${m}`);
  // Every file the grading depends on is sealed with the suite.
  const manifest = join(dir, "MANIFEST.sha256");
  const sealed = existsSync(manifest) ? readFileSync(manifest, "utf8").split("\n").map((l) => l.replace(/^\S+\s+\*?(\.\/)?/, "").trim()) : [];
  for (const f of SUITE_FILES) if (!sealed.includes(f)) problems.push(`its MANIFEST.sha256 does not cover ${f}`);
  return problems;
}

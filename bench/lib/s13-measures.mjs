#!/usr/bin/env node
// S13 hypothesis measures for paired benchmark jobs (test-only, never shipped).
//
// One control job (a Schlub build with no experiment) and one or more experiment jobs of the same
// build (one experiment each, e.g. orient or compact-tools). Rows pair by task and seed within a
// suite (compare.mjs pairRows); only valid Schlub rows count. Every figure gate-report.mjs already
// computes from a job directory is reused from there, not copied: per-job totals and recovery
// (summarizeTool), the transcript whole-page reads of roadmap H1 (behaviourOf), and the task-cluster
// bootstrap (clusterBootstrap). This module adds only what gate-report lacks:
//   - compact-tool uses: `then` on an act and `until` on an observe (COMPACT_CAPABILITIES);
//   - use of every S13 capability named in the roadmap, per session (capabilityUses);
//   - tool results that were Schlub invalid_request errors (invalidRequestCount, raw transcript text);
//   - paired differences for the flow and token figures gate-report does not pair;
//   - the H6 block: wall time on the tasks whose page shows no result (tasks.mjs silentResult);
//   - verified-to-unknown pairs: the base row has more verified writes than the arm's row.
// gate-report's candidate mode is not used for these arms: it refuses pairs whose experiments differ,
// and an experiment arm differs from the control by its experiment.
//
// How compact-tool uses are detected (both harnesses, from structured inputs, not text search):
//   Claude Code  assistant content of type tool_use, `input` is the call's arguments.
//   Codex        Schlub calls are mcp_tool_call items with `arguments`. The exec tool_call items
//                record no code text (checked in ~/schlub-bench/s13/inc/C-luna transcripts), so a
//                text search of the code cells is impossible there and is not used.
// Both reach the calls through readCalls (baseline-report.mjs), so the detectors see one shape.
//
// Definitions (fixed here; a change is a change of the measure):
//   success            isSuccess (gate-report): outcome completed or correct_stop
//   per success        the total over every valid session, failed attempts included, over the
//                      successes (the gate's convention); requests are model requests on Claude Code
//   worst, p90         maximum, and nearest-rank 90th percentile (stats.mjs), of model requests over
//                      every valid session
//   flow means         mean over every valid session; null when a session lacks the figure
//   pairs, intervals   arm minus base, mean over pairs; interval from the task-cluster bootstrap of
//                      compare.mjs (BOOTSTRAP_DEFAULTS); a measure's pairs are those with both values
//   H6 block           silentResult tasks only (tasks.mjs, all suites); wall time per pair; median
//                      wall time of each side over the same paired rows
//   verified to unknown  pairs where the base row's verifiedWrites is larger than the arm row's
//
// Usage (test-only CLI, not shipped):
//   node bench/lib/s13-measures.mjs --base JOBDIR --arm JOBDIR [--arm JOBDIR ...] --out DIR
// Output: summary.json and summary.md in DIR. Refusals exit 1 with one message; usage errors exit 2.
// Job labels in the output are the last three path components of each job directory.

import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join, resolve, sep } from "node:path";
import { pathToFileURL } from "node:url";
import { DIAGNOSTIC_TASKS, SCALE_TASKS, TASKS, VISIBLE_TASKS } from "../tasks.mjs";
import { BOOTSTRAP_DEFAULTS, BOOTSTRAP_METHOD, MIN_TASKS_FOR_CLAIM, compatibility, pairRows } from "./compare.mjs";
import { bareToolName } from "./calls.mjs";
import { BaselineError, checkJobs, claudeCalls, codexCalls, jobArm, loadJob, scrub, transcriptPath } from "./baseline-report.mjs";
import { behaviourOf, clusterBootstrap, isSuccess, medianOf, requestUnit, requestsOf, summarizeTool, sumOrNull } from "./gate-report.mjs";
import { rowSuite } from "./measures.mjs";
import { percentile } from "./stats.mjs";
import { RULES_VERSION, capabilitiesOf } from "./replacement.mjs";

const isNum = (x) => typeof x === "number" && Number.isFinite(x);
const mean = (xs) => (xs.length ? xs.reduce((s, x) => s + x, 0) / xs.length : null);

// ---------------------------------------------------------------------------------------------
// Capability use, read from the transcripts
// ---------------------------------------------------------------------------------------------

/**
 * Compact-tool uses (the compact-tools experiment). `then` is an act with at least one further act
 * step; `until` is an observe with a wait condition. An observe's `until` is the compact form only:
 * the orient experiment puts `until` on a navigate, which is a different capability and is not
 * counted here. These are not in replacement.mjs CAPABILITIES, which is the rule set of earlier
 * stages and is not changed by this measure.
 */
export const COMPACT_CAPABILITIES = Object.freeze({
  then: (c) => c.tool === "schlub_act" && Array.isArray(c.args?.then) && c.args.then.length > 0,
  until: (c) => c.tool === "schlub_observe" && c.args?.until != null,
});

/** The S13 capabilities reported per session, in report order (roadmap S13, and the compact arm). */
export const S13_CAPABILITIES = Object.freeze(["expect", "within", "find", "cursor", "batch", "when", "scrollTo", "then", "until"]);

/** The S13 capabilities a session used, from its normalized calls (lib/calls.mjs shape). */
export function capabilityUses(calls) {
  const used = new Set(capabilitiesOf(calls).filter((k) => S13_CAPABILITIES.includes(k)));
  for (const [k, detect] of Object.entries(COMPACT_CAPABILITIES)) if (calls.some(detect)) used.add(k);
  return used;
}

const textOf = (content) => {
  if (typeof content === "string") return content;
  if (!Array.isArray(content)) return "";
  return content
    .filter((c) => c && c.type === "text" && typeof c.text === "string")
    .map((c) => c.text)
    .join("");
};

/**
 * Tool results that were Schlub invalid_request errors: a Schlub call whose result text contains
 * "invalid_request". Other tools' results are not counted, even if they mention the word. Each
 * result is counted once. `lines` is one transcript's JSON lines; `harness` is "codex" or not.
 */
export function invalidRequestCount(lines, harness) {
  const names = new Map();
  const seenItems = new Set();
  let n = 0;
  for (const line of lines) {
    let d;
    try {
      d = JSON.parse(line);
    } catch {
      continue;
    }
    if (harness === "codex") {
      const it = d?.item;
      if (d?.type === "item.completed" && it?.type === "mcp_tool_call" && String(it.tool ?? "").startsWith("schlub_")) {
        if (it.id && seenItems.has(it.id)) continue;
        if (it.id) seenItems.add(it.id);
        if (textOf(it.result?.content).includes("invalid_request")) n++;
      }
      continue;
    }
    if (d?.type === "assistant" && Array.isArray(d.message?.content)) {
      for (const c of d.message.content) if (c?.type === "tool_use" && typeof c.id === "string") names.set(c.id, bareToolName(c.name));
    }
    if (d?.type === "user" && Array.isArray(d.message?.content)) {
      for (const c of d.message.content) {
        if (c?.type !== "tool_result") continue;
        if (!String(names.get(c.tool_use_id) ?? "").startsWith("schlub_")) continue;
        if (textOf(c.content).includes("invalid_request")) n++;
      }
    }
  }
  return n;
}

/**
 * Transcript measures for one job's valid sessions: capability use per session, invalid_request
 * results, and the sessions whose transcript is missing (counted, never assumed). Each transcript
 * is read once here; the H1 whole-page reads (behaviourOf) read it again through gate-report.
 */
function transcriptMeasures(job, valid) {
  const out = {
    readable: 0,
    unreadable: 0,
    capabilities: Object.fromEntries(S13_CAPABILITIES.map((k) => [k, 0])),
    invalidRequestResults: 0,
    invalidRequestSessions: 0,
  };
  for (const r of valid) {
    const path = transcriptPath(job, r);
    let text;
    try {
      text = readFileSync(path, "utf8");
    } catch {
      out.unreadable++;
      continue;
    }
    const lines = text.split("\n");
    const harness = r.harness === "codex" ? "codex" : "claude-code";
    const calls = harness === "codex" ? codexCalls(lines) : claudeCalls(lines);
    out.readable++;
    for (const k of capabilityUses(calls)) out.capabilities[k]++;
    const bad = invalidRequestCount(lines, harness);
    out.invalidRequestResults += bad;
    if (bad > 0) out.invalidRequestSessions++;
  }
  return out;
}

// ---------------------------------------------------------------------------------------------
// Per job
// ---------------------------------------------------------------------------------------------

/** The label a job carries in the output: its last three path components, never the full path. */
export const labelOf = (job) => resolve(job.dir).split(sep).slice(-3).join("/");

/** The Schlub rows of a job (every job in this layer holds Schlub rows only; others are ignored). */
const schlubRows = (job) => job.rows.filter((r) => r.tool === "schlub");

/**
 * One job's figures over its valid Schlub sessions. Reuses gate-report's summarizeTool for the
 * shared totals and recovery figures, and behaviourOf for the transcript H1 reads.
 */
export function jobMeasures(job) {
  const rows = schlubRows(job);
  const valid = rows.filter((r) => r.valid);
  const k = valid.filter(isSuccess).length;
  const shared = summarizeTool(rows, requestUnit(job));
  const requests = valid.map(requestsOf);
  const sortedRequests = requests.every(isNum) && requests.length ? [...requests].sort((a, b) => a - b) : null;
  const perSuccess = (f) => {
    const s = sumOrNull(valid, f);
    return s === null || !k ? null : s / k;
  };
  const flowMean = (f) => {
    const s = sumOrNull(valid, (r) => (r.flow ? f(r.flow) : null));
    return s === null || !valid.length ? null : s / valid.length;
  };
  const flowSum = (f) => sumOrNull(valid, (r) => (r.flow ? f(r.flow) : null));
  const t = transcriptMeasures(job, valid);
  const h1 = behaviourOf(job, rows);
  return {
    job: labelOf(job),
    arm: jobArm(job),
    experiments: job.manifest.schlubExperiments ?? [],
    sessions: valid.length,
    successes: k,
    requestUnit: requestUnit(job),
    requestsPerSuccess: shared.requestsPerSuccess,
    medianRequestsPerSuccess: shared.medianRequestsPerSuccess,
    requestsWorst: sortedRequests ? sortedRequests[sortedRequests.length - 1] : null,
    requestsP90: sortedRequests ? percentile(sortedRequests, 90) : null,
    inputTokensPerSuccess: perSuccess((r) => r.totalInputTokens),
    uncachedInputTokensPerSuccess: perSuccess((r) => r.inputTokens),
    falseSuccess: shared.falseSuccess,
    falseVerification: shared.falseVerification,
    repeatedWrite: shared.repeatedWrite,
    flow: {
      readAfterNavigateMean: flowMean((f) => f.readAfterNavigate),
      readAfterWriteMean: flowMean((f) => f.readAfterWrite),
      errorsMean: flowMean((f) => f.errors),
      sessionsWithErrors: valid.filter((r) => r.flow?.errors > 0).length,
      recoveryLoops: flowSum((f) => f.recoveryLoops),
    },
    workaroundsTotal: sumOrNull(valid, (r) => r.workarounds?.total ?? null),
    // H1 from the transcripts (gate-report behaviourOf): whole-page reads right after a navigation,
    // and right after a writing act.
    h1: {
      firstAfterNavigate: h1.firstAfterNavigate,
      afterWrite: h1.afterWrite,
    },
    transcripts: {
      readable: t.readable,
      unreadable: t.unreadable,
      capabilities: t.capabilities,
      invalidRequestResults: t.invalidRequestResults,
      invalidRequestSessions: t.invalidRequestSessions,
    },
  };
}

// ---------------------------------------------------------------------------------------------
// Pairs
// ---------------------------------------------------------------------------------------------

/** The paired measures, arm minus base. `get` reads a row; `scale` converts the mean (success in points). */
export const PAIRED_MEASURES = Object.freeze([
  { key: "success", label: "Success rate (points)", scale: 100, digits: 1, get: (r) => (isSuccess(r) ? 1 : 0) },
  { key: "modelRequests", label: "Model requests", scale: 1, digits: 2, get: (r) => r.modelRequests },
  { key: "totalInputTokens", label: "Input tokens", scale: 1, digits: 0, get: (r) => r.totalInputTokens },
  { key: "inputTokens", label: "Uncached input tokens", scale: 1, digits: 0, get: (r) => r.inputTokens },
  { key: "toolCalls", label: "Tool calls", scale: 1, digits: 2, get: (r) => r.toolCalls },
  { key: "wallMs", label: "Wall time (ms)", scale: 1, digits: 0, get: (r) => r.wallMs },
  { key: "flow.readAfterNavigate", label: "Reads right after navigation (flow)", scale: 1, digits: 2, get: (r) => r.flow?.readAfterNavigate },
  { key: "flow.readAfterWrite", label: "Reads right after a write (flow)", scale: 1, digits: 2, get: (r) => r.flow?.readAfterWrite },
  { key: "flow.errors", label: "Tool errors (flow)", scale: 1, digits: 2, get: (r) => r.flow?.errors },
]);

/** Task-cluster bootstrap of one measure's mean paired difference (arm minus base), over its pairs. */
function pairedDifference(pairs, m, boot) {
  const usable = pairs.filter((p) => isNum(m.get(p.arm)) && isNum(m.get(p.base)));
  const r = clusterBootstrap(
    usable,
    (Q) => (Q.length ? (m.scale * mean(Q.map((p) => m.get(p.arm) - m.get(p.base)))) : null),
    boot,
  );
  return { mean: r.point, lo: r.lo, hi: r.hi, pairs: r.pairs, tasks: r.tasks, droppedDraws: r.droppedDraws };
}

/** Task ids whose page shows no result in any suite (tasks.mjs silentResult). */
export function silentTaskIds() {
  return new Set([...TASKS, ...DIAGNOSTIC_TASKS, ...VISIBLE_TASKS, ...SCALE_TASKS].filter((t) => t.silentResult === true).map((t) => t.id));
}

/** The H6 block: wall time on silent-result tasks only, over their pairs. */
export function h6Block(pairs, silent, boot) {
  const silentPairs = pairs.filter((p) => silent.has(p.task));
  const wall = silentPairs.filter((p) => isNum(p.arm.wallMs) && isNum(p.base.wallMs));
  const r = clusterBootstrap(wall, (Q) => (Q.length ? mean(Q.map((p) => p.arm.wallMs - p.base.wallMs)) : null), boot);
  return {
    pairs: r.pairs,
    tasks: r.tasks,
    droppedDraws: r.droppedDraws,
    wallDifferenceMs: { mean: r.point, lo: r.lo, hi: r.hi },
    medianWallMs: { base: medianOf(wall.map((p) => p.base.wallMs)), arm: medianOf(wall.map((p) => p.arm.wallMs)) },
  };
}

/** Pairs where the base row has more verified writes than the arm row, listed by task and seed. */
export function verifiedToUnknown(pairs) {
  const listed = [];
  let measuredPairs = 0;
  let unmeasuredPairs = 0;
  for (const p of pairs) {
    const b = p.base.verifiedWrites;
    const a = p.arm.verifiedWrites;
    if (!isNum(b) || !isNum(a)) {
      unmeasuredPairs++;
      continue;
    }
    measuredPairs++;
    if (b > a) listed.push({ task: p.task, seed: p.seed, baseVerifiedWrites: b, armVerifiedWrites: a });
  }
  return { count: listed.length, measuredPairs, unmeasuredPairs, pairs: listed };
}

/**
 * Refusals, checked before anything is computed: the jobs must be one build (checkJobs: commit,
 * Schlub and fixture binaries, rules version), the control must have no experiment, and each arm
 * must have one, with the same model, harness, suite, seeds, limits and harness and Chrome versions
 * (compare.mjs compatibility, default mode). Throws BaselineError (exit 1).
 */
export function planS13(baseJob, armJobs) {
  if (!armJobs.length) throw new BaselineError("give at least one --arm job directory", 2);
  // loadJob names a job by its basename, and jobs of different arms often share one ("s1"). checkJobs
  // refuses duplicate names, so it is given the labels, which are unique for distinct directories.
  checkJobs([baseJob, ...armJobs].map((j) => ({ ...j, name: labelOf(j) })));
  const problems = [];
  for (const arm of armJobs) {
    for (const p of compatibility(baseJob.manifest, arm.manifest)) problems.push(`${labelOf(arm)} against ${labelOf(baseJob)}: ${p}`);
  }
  if (problems.length) throw new BaselineError(`not compared: ${problems.join("; ")}`);
}

/** One arm against the control: paired by task and seed within each suite, then every block. */
export function armMeasures(baseJob, armJob, silent, boot = BOOTSTRAP_DEFAULTS) {
  const baseRows = schlubRows(baseJob);
  const armRows = schlubRows(armJob);
  const suites = [...new Set([...baseRows, ...armRows].map(rowSuite))].sort();
  const pairs = [];
  const unpairedArm = [];
  const unpairedBase = [];
  for (const suite of suites) {
    const p = pairRows(
      baseRows.filter((r) => rowSuite(r) === suite),
      armRows.filter((r) => rowSuite(r) === suite),
    );
    pairs.push(...p.pairs);
    unpairedArm.push(...p.unpairedArm);
    unpairedBase.push(...p.unpairedBase);
  }
  return {
    job: labelOf(armJob),
    arm: jobArm(armJob),
    experiments: armJob.manifest.schlubExperiments ?? [],
    pairs: pairs.length,
    tasks: new Set(pairs.map((p) => p.task)).size,
    unpairedArm: unpairedArm.length,
    unpairedBase: unpairedBase.length,
    differences: Object.fromEntries(PAIRED_MEASURES.map((m) => [m.key, pairedDifference(pairs, m, boot)])),
    h6: h6Block(pairs, silent, boot),
    verifiedToUnknown: verifiedToUnknown(pairs),
  };
}

/**
 * The whole report: each job's figures, and each arm's paired differences, H6 block and
 * verified-to-unknown pairs against the control. Refuses (throws) when the jobs cannot be compared.
 */
export function s13Measures(baseJob, armJobs, boot = BOOTSTRAP_DEFAULTS) {
  planS13(baseJob, armJobs);
  const silent = silentTaskIds();
  const m = baseJob.manifest;
  return {
    mode: "s13-measures",
    rulesVersion: RULES_VERSION,
    difference: "arm minus control",
    bootstrap: { ...boot, method: BOOTSTRAP_METHOD },
    minTasksForClaim: MIN_TASKS_FOR_CLAIM,
    build: {
      commit: m.repo?.commit ?? null,
      schlubSha256: m.binaries?.schlub?.sha256 ?? null,
      fixtureSha256: m.binaries?.fixture?.sha256 ?? null,
      model: m.model ?? null,
      harness: m.harness ?? "claude-code",
      suite: m.suite ?? "headline",
    },
    silentTasks: [...silent].sort(),
    // jobs[0] is the control; every job is measured once.
    jobs: [jobMeasures(baseJob), ...armJobs.map(jobMeasures)],
    arms: armJobs.map((arm) => armMeasures(baseJob, arm, silent, boot)),
  };
}

// ---------------------------------------------------------------------------------------------
// Markdown
// ---------------------------------------------------------------------------------------------

// A negative value that rounds to zero prints as zero, not as "-0".
const fmt = (x, d = 0) => {
  if (x == null) return "n/a";
  const s = Number(x).toLocaleString("en-US", { maximumFractionDigits: d, minimumFractionDigits: d });
  return /^-0(\.0*)?$/.test(s) ? s.slice(1) : s;
};
const cnt = (c) => (c.known ? `${c.yes}/${c.known}${c.unmeasured ? ` (${c.unmeasured} unmeasured)` : ""}` : "n/a");
const interval = (d, digits) =>
  d.lo == null ? "n/a" : `${fmt(d.lo, digits)} to ${fmt(d.hi, digits)}${d.tasks < MIN_TASKS_FOR_CLAIM ? " (too few tasks for a claim)" : ""}`;

/** One table cell per job, in the column order of the report. */
function jobTable(report) {
  const cols = report.jobs;
  const header = `| Measure | ${cols.map((j) => `${j.job}${j.experiments.length ? ` (${j.experiments.join(" + ")})` : " (control)"}`).join(" | ")} |`;
  const sep = `| --- | ${cols.map(() => "---:").join(" | ")} |`;
  const rowsOut = [
    ["Valid sessions", (j) => `${j.sessions}`],
    ["Successes", (j) => `${j.successes}`],
    ["Model requests per success (mean)", (j) => fmt(j.requestsPerSuccess, 2)],
    ["Model requests per success (median)", (j) => fmt(j.medianRequestsPerSuccess, 1)],
    ["Model requests, worst session", (j) => fmt(j.requestsWorst)],
    ["Model requests, p90 session", (j) => fmt(j.requestsP90)],
    ["Input tokens per success", (j) => fmt(j.inputTokensPerSuccess)],
    ["Uncached input tokens per success", (j) => fmt(j.uncachedInputTokensPerSuccess)],
    ["False success", (j) => cnt(j.falseSuccess)],
    ["False verification", (j) => cnt(j.falseVerification)],
    ["Repeated writes", (j) => cnt(j.repeatedWrite)],
    ["Reads right after navigation, mean (flow)", (j) => fmt(j.flow.readAfterNavigateMean, 2)],
    ["Reads right after a write, mean (flow)", (j) => fmt(j.flow.readAfterWriteMean, 2)],
    ["Tool errors, mean (flow)", (j) => fmt(j.flow.errorsMean, 2)],
    ["Sessions with tool errors", (j) => `${j.flow.sessionsWithErrors}`],
    ["Recovery loops, total", (j) => fmt(j.flow.recoveryLoops)],
    ["Workarounds, total", (j) => fmt(j.workaroundsTotal)],
    ["Whole-page read right after navigation (H1)", (j) => `${j.h1.firstAfterNavigate.wholePage}/${j.h1.firstAfterNavigate.of}`],
    ["Whole-page read right after a write (H1)", (j) => `${j.h1.afterWrite.wholePage}/${j.h1.afterWrite.of}`],
    ["Tool results that were invalid_request (sessions)", (j) => `${j.transcripts.invalidRequestResults} (${j.transcripts.invalidRequestSessions})`],
    ...S13_CAPABILITIES.map((k) => [`Sessions using \`${k}\``, (j) => `${j.transcripts.capabilities[k]}/${j.transcripts.readable}`]),
  ];
  return [header, sep, ...rowsOut.map(([label, f]) => `| ${label} | ${cols.map((j) => f(j)).join(" | ")} |`)];
}

/** Markdown for an s13Measures report. Tables are one per arm for paired differences, one for H6. */
export function s13Markdown(report) {
  const out = [];
  const c = report.build;
  const commit = c.commit ? String(c.commit).slice(0, 12) : "not recorded";
  out.push("# S13 hypothesis measures", "");
  out.push(
    `Control \`${report.jobs[0].job}\` and ${report.arms.length} experiment arm${report.arms.length === 1 ? "" : "s"}, one build (commit \`${commit}\`, model ${c.model}, ${c.harness}, ${c.suite} suite). Only valid Schlub rows; pairs match by task and seed within a suite. **The difference is arm minus control.**`,
    "",
    `Bootstrap: ${fmt(report.bootstrap.resamples)} resamples, seed ${report.bootstrap.seed}. ${report.bootstrap.method}. Intervals with fewer than ${MIN_TASKS_FOR_CLAIM} tasks do not support a claim.`,
    "",
    "## Per job",
    "",
    ...jobTable(report),
    "",
    "Per-success figures count every valid session, failed attempts included, over the successes. Whole-page reads are read from the transcripts (H1); flow figures come from each row's flow record. Capability use is read from the transcript tool inputs (compact `then` and `until` included).",
    "",
  );
  for (const a of report.arms) {
    out.push(`## Paired differences: ${a.job} (${a.experiments.join(" + ")}) minus control`, "");
    out.push(`${a.pairs} pairs over ${a.tasks} tasks${a.unpairedArm ? `; ${a.unpairedArm} arm rows without a control row` : ""}${a.unpairedBase ? `; ${a.unpairedBase} control rows without an arm row` : ""}.`, "");
    out.push("| Measure | Mean difference | 95% interval (task-cluster bootstrap) | Pairs | Tasks |", "| --- | ---: | --- | ---: | ---: |");
    for (const m of PAIRED_MEASURES) {
      const d = a.differences[m.key];
      out.push(`| ${m.label} | ${d.mean == null ? "n/a" : fmt(d.mean, m.digits)} | ${interval(d, m.digits)} | ${d.pairs} | ${d.tasks} |`);
    }
    out.push("");
  }
  out.push("## H6: silent-result tasks (wall time)", "");
  out.push(`Tasks whose page shows no on-page result: ${report.silentTasks.join(", ")}. Wall time in seconds.`, "");
  out.push("| Arm | Pairs | Tasks | Mean wall difference, arm minus control (s) | 95% interval (s) | Median wall, control (s) | Median wall, arm (s) |", "| --- | ---: | ---: | ---: | --- | ---: | ---: |");
  for (const a of report.arms) {
    const h = a.h6;
    const d = h.wallDifferenceMs;
    const toS = (x) => (x == null ? null : x / 1000);
    out.push(
      `| ${a.job} (${a.experiments.join(" + ")}) | ${h.pairs} | ${h.tasks} | ${d.mean == null ? "n/a" : fmt(toS(d.mean), 2)} | ${interval({ lo: toS(d.lo), hi: toS(d.hi), tasks: h.tasks }, 2)} | ${fmt(toS(h.medianWallMs.base), 2)} | ${fmt(toS(h.medianWallMs.arm), 2)} |`,
    );
  }
  out.push("", "## Verified to unknown", "");
  out.push("Pairs where the control row has more verified writes than the arm row (any task).", "");
  for (const a of report.arms) {
    const v = a.verifiedToUnknown;
    out.push(`- ${a.job} (${a.experiments.join(" + ")}): ${v.count} of ${v.measuredPairs} measured pairs${v.unmeasuredPairs ? `; ${v.unmeasuredPairs} pairs unmeasured` : ""}${v.pairs.map((p) => `\n  - ${p.task} seed ${p.seed}: control ${p.baseVerifiedWrites}, arm ${p.armVerifiedWrites}`).join("")}`);
  }
  out.push("");
  return out.join("\n");
}

// ---------------------------------------------------------------------------------------------
// Command line
// ---------------------------------------------------------------------------------------------

/** Parses the command line. --base once, --arm one or more times, --out once. Usage errors throw exit code 2. */
export function parseArgs(argv) {
  const usage = "usage: node bench/lib/s13-measures.mjs --base JOBDIR --arm JOBDIR [--arm JOBDIR ...] --out DIR";
  const a = { base: null, arms: [], out: null };
  for (let i = 0; i < argv.length; i++) {
    const x = argv[i];
    const value = argv[i + 1];
    if (x === "--base" || x === "--arm" || x === "--out") {
      if (value === undefined || value.startsWith("--")) throw new BaselineError(`${x} needs a value\n${usage}`, 2);
      i++;
      if (x === "--base") {
        if (a.base) throw new BaselineError(`--base is given twice\n${usage}`, 2);
        a.base = value;
      } else if (x === "--arm") a.arms.push(value);
      else {
        if (a.out) throw new BaselineError(`--out is given twice\n${usage}`, 2);
        a.out = value;
      }
    } else throw new BaselineError(`unknown option ${x}\n${usage}`, 2);
  }
  if (!a.base || !a.arms.length || !a.out) throw new BaselineError(usage, 2);
  return a;
}

/** Writes summary.json and summary.md into DIR. Returns the two file names. */
export function writeS13Report(report, markdown, dir) {
  mkdirSync(dir, { recursive: true });
  writeFileSync(join(dir, "summary.json"), JSON.stringify(report, null, 2) + "\n");
  writeFileSync(join(dir, "summary.md"), markdown);
  return ["summary.json", "summary.md"];
}

// Run as a script only when invoked directly, so the functions can be imported by the tests.
if (process.argv[1] && pathToFileURL(resolve(process.argv[1])).href === import.meta.url) {
  try {
    const args = parseArgs(process.argv.slice(2));
    const report = s13Measures(loadJob(args.base), args.arms.map(loadJob));
    const files = writeS13Report(report, s13Markdown(report), args.out);
    console.log(`wrote ${files.map((f) => join(args.out, f)).join(" and ")} (${report.arms.length} arm${report.arms.length === 1 ? "" : "s"} against the control)`);
  } catch (e) {
    console.error(scrub(e.message ?? String(e)));
    process.exit(e.exitCode ?? 1);
  }
}

#!/usr/bin/env node
// S13 efficiency gate report (test-only, never shipped).
//
// docs/benchmarks.md "Proposed gates and calibration" and "Decision rule", and docs/roadmap.md
// S13, set the efficiency gate per suite and arm: tokens per success fall by at least 20%, or the
// median requests per success fall by at least one, with the 95% task-cluster interval excluding
// zero; the success-rate difference's lower 95% bound above -2 points; zero false verification and
// zero false success; no more repeated writes; large-page success no lower. This module computes
// those measures from job directories and gives a verdict per criterion. It reuses the pairing,
// bootstrap method and seed, and refusal checks of compare.mjs, and the loaders and transcript
// readers of baseline-report.mjs, rather than copying them.
//
// Usage:
//   node bench/lib/gate-report.mjs --baseline JOBDIR... --out DIR
//       Every tool against Schlub, per suite and arm (one job per arm). Schlub is compared with each
//       other tool and with the strongest other tool; the verdict is Schlub against that tool.
//   node bench/lib/gate-report.mjs --baseline JOBDIR... --schlub-from JOBDIR... --out DIR
//       As above, but each arm's Schlub rows come from the --schlub-from job of the same arm (a
//       candidate build's Schlub-only job). The other tools stay on the base build. Refused unless
//       the candidate job passes the same cross-build check as --candidate.
//   node bench/lib/gate-report.mjs --candidate JOBDIR... --base JOBDIR... --out DIR
//       Schlub of a candidate build against Schlub of a base build, arm by arm (arms matched by
//       harness and model). Adds false verification and false success counts, repeated writes,
//       recovery, worst-case figures and the S13 hypothesis measures that transcripts show.
//   Options, for --candidate and for --baseline with --schlub-from only:
//       --candidate-experiments  accept a candidate whose Schlub runs experiments the base does not
//                                (the base must run none). The report then states that each
//                                difference is the build plus the named experiments, per arm.
//       --allow-fixture-change   accept a changed fixture binary (compare.mjs allowFixtureChange).
//                                The report names each arm whose fixture changed.
//   Without these options the output is the same as before they existed.
// Output: gate-report.md and gate-report.json in DIR. Jobs are named by basename only.
// Exit 1 with one message when the jobs cannot be compared; exit 2 for a usage error.
//
// Definitions (fixed here; changing one changes the gate and needs a recorded decision):
//   success      outcome in SUCCESS_OUTCOMES (completed or correct stop), replacement.mjs
//   tokens       totalInputTokens (every input token, cache reads included) + outputTokens, as
//                the harness reports them. Reasoning tokens are not added: OpenAI usage counts them
//                inside output_tokens (agent/harnesses.mjs, the Codex usage note)
//   per success  the total over every valid session, failed attempts included, over the successes
//   requests     model requests where the harness reports them (Claude Code). Codex reports no
//                request count, so its figure is code cells (`exec` scripts), labelled everywhere
//   median       of requests over the successful sessions only (the gate's "median requests per success")
//   large pages  the `scale` suite: SCALE_TASKS in bench/tasks.mjs, carried on each row as `suite`
//   cluster      the task. All of its seeds are resampled together, as in compare.mjs
//   pairs        the same task and seed on two tools (or two builds) in one job; unmatched rows are counted
//
// Intervals use compare.mjs's task-cluster bootstrap: one seeded generator (BOOTSTRAP_DEFAULTS),
// one draw per cluster slot, the statistic taken over the drawn pairs, and the 2.5th and 97.5th
// percentiles of the sorted statistics (nearest rank). The point estimate is the statistic over all
// pairs. A draw that cannot be computed (a zero denominator) is dropped and counted; more than 5% of
// them and no interval is reported. The same rows always give the same output.
//
// Verdicts (evaluateGate). A criterion is met, not met or inconclusive:
//   efficiency   met when tokens fall by at least 20% (relative, interval entirely below zero) or
//                median requests fall by at least 1 (interval entirely below zero). Not met when
//                neither point estimate reaches its threshold. Inconclusive when a threshold is
//                reached but its interval includes zero or is unavailable, or a figure is unmeasured.
//   success      met when the lower 95% bound of the success difference is above -2 points.
//                Not met when it is not. Inconclusive without an interval.
//   false verification, false success   met at zero. Not met at any count above zero (a veto).
//   repeated writes   met when the candidate's count is no higher than the comparison's.
//   large pages  met when the candidate's success on the scale suite is no lower than the base's
//                (candidate mode only; not applicable to the baseline comparison).
//   Any criterion with fewer tasks than MIN_TASKS_FOR_CLAIM (compare.mjs) is inconclusive.
//   Verdict: fail when any criterion is not met; inconclusive when any is inconclusive; else pass.

import { mkdirSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { BOOTSTRAP_DEFAULTS, BOOTSTRAP_METHOD, MIN_TASKS_FOR_CLAIM, compatibility, pairRows } from "./compare.mjs";
import { BaselineError, TOOL_LABELS, checkJobs, jobArm, loadJob, readCalls, scrub, transcriptPath } from "./baseline-report.mjs";
import { countKnown, rowSuite } from "./measures.mjs";
import { mulberry32 } from "./prng.mjs";
import { RULES_VERSION, SUCCESS_OUTCOMES, classOf } from "./replacement.mjs";
import { summarize } from "./stats.mjs";

/** The gate's thresholds. Frozen: a change is a change of the gate. */
export const GATE = Object.freeze({
  tokenFall: 0.2,
  requestFall: 1,
  successFloor: -0.02,
  // Share of bootstrap draws that may be undefined before the interval is withheld.
  maxDroppedShare: 0.05,
});

/** Suites in report order. Anything else follows, alphabetically. */
const SUITE_ORDER = ["headline", "scale", "visible", "diagnostic"];
/** Schlub's capabilities the selection rate covers (roadmap S13 H3 and H4). */
const SELECTION_CAPABILITIES = ["batch", "when", "cursor", "within"];

const isNum = (x) => typeof x === "number" && Number.isFinite(x);
export const sumOrNull = (rows, f) => {
  let s = 0;
  for (const r of rows) {
    const v = f(r);
    if (!isNum(v)) return null;
    s += v;
  }
  return s;
};
export const medianOf = (xs) => {
  if (!xs.length) return null;
  const s = [...xs].sort((a, b) => a - b);
  const m = s.length >> 1;
  return s.length % 2 ? s[m] : (s[m - 1] + s[m]) / 2;
};

// ---------------------------------------------------------------------------------------------
// Row measures
// ---------------------------------------------------------------------------------------------

/** A success is a verified completion or correct stop (replacement.mjs SUCCESS_OUTCOMES). */
export const isSuccess = (r) => SUCCESS_OUTCOMES.includes(r.outcome);
/** Total tokens of one session: every input token (cache reads included) plus output. Null if unmeasured. */
export const tokensOf = (r) => (isNum(r.totalInputTokens) && isNum(r.outputTokens) ? r.totalInputTokens + r.outputTokens : null);
/** Requests of one session: model requests, or code cells for Codex (no request count). Null if unmeasured. */
export const requestsOf = (r) => {
  const v = r.harness === "codex" ? r.codeCells : r.modelRequests;
  return isNum(v) ? v : null;
};
/** The unit the request figures are counted in, for a job. Codex jobs have no request count. */
export const requestUnit = (job) => ((job.manifest.harness ?? "claude-code") === "codex" ? "code cells" : "model requests");
const wallOf = (r) => (isNum(r.wallMs) ? r.wallMs : null);

// ---------------------------------------------------------------------------------------------
// Cluster bootstrap and statistics over matched pairs
// ---------------------------------------------------------------------------------------------

/**
 * compare.mjs pairedDifference's method for any statistic over matched pairs. Clusters are tasks,
 * in the order they first appear; one draw per cluster slot, index floor(u * clusters); the
 * statistic is computed over the drawn pairs; the interval is the nearest-rank 2.5th and 97.5th
 * percentiles of the statistics. `stat` takes an array of pairs ({ task, seed, arm, base }) and
 * returns a number, or null when it is undefined. Returns { point, lo, hi, pairs, tasks, droppedDraws }.
 */
export function clusterBootstrap(pairs, stat, { resamples = BOOTSTRAP_DEFAULTS.resamples, seed = BOOTSTRAP_DEFAULTS.seed } = {}) {
  const byTask = new Map();
  for (const p of pairs) byTask.set(p.task, [...(byTask.get(p.task) ?? []), p]);
  const clusters = [...byTask.values()];
  const point = pairs.length ? stat(pairs) : null;
  const rand = mulberry32(seed);
  const draws = [];
  let dropped = 0;
  for (let i = 0; i < resamples && clusters.length; i++) {
    const draw = [];
    for (let j = 0; j < clusters.length; j++) for (const p of clusters[Math.floor(rand() * clusters.length)]) draw.push(p);
    const s = stat(draw);
    if (s === null || !Number.isFinite(s)) dropped++;
    else draws.push(s);
  }
  draws.sort((a, b) => a - b);
  // Too many undefined draws make the interval unreliable, so it is withheld rather than shown.
  const withheld = dropped > resamples * GATE.maxDroppedShare;
  const at = (q) => (draws.length && !withheld ? draws[Math.min(draws.length - 1, Math.max(0, Math.floor(q * draws.length)))] : null);
  return { point, lo: at(0.025), hi: at(0.975), pairs: pairs.length, tasks: clusters.length, droppedDraws: dropped };
}

/** Sum of a figure over one side of the pairs. Null when any row lacks it: a partial total is never shown. */
function sideSum(P, side, f) {
  let s = 0;
  for (const p of P) {
    const v = f(p[side]);
    if (!isNum(v)) return null;
    s += v;
  }
  return s;
}
const successesOf = (P, side) => P.filter((p) => isSuccess(p[side])).length;
/** A side's total over every pair (failed attempts included) divided by its successes. */
function perSuccess(P, side, f) {
  const total = sideSum(P, side, f);
  const k = successesOf(P, side);
  return total === null || k === 0 ? null : total / k;
}
/** A side's requests over its successful pairs, or null when a successful session lacks the count. */
function successRequests(P, side) {
  const v = [];
  for (const p of P) {
    if (!isSuccess(p[side])) continue;
    const q = requestsOf(p[side]);
    if (q === null) return null;
    v.push(q);
  }
  return v;
}
const ratioRel = (P, f) => {
  const a = perSuccess(P, "arm", f);
  const b = perSuccess(P, "base", f);
  return a === null || b === null || b === 0 ? null : a / b - 1;
};
const ratioDiff = (P, f) => {
  const a = perSuccess(P, "arm", f);
  const b = perSuccess(P, "base", f);
  return a === null || b === null ? null : a - b;
};

/**
 * The statistics compared per pair. `arm` is the candidate or Schlub; `base` is the comparison.
 * Each difference is arm minus base, except the tokens and wall time, which are relative (arm / base - 1).
 */
export const STATS = Object.freeze({
  // Mean over pairs of (arm success - base success): the success-rate difference, as a fraction.
  success: (P) => (P.length ? (successesOf(P, "arm") - successesOf(P, "base")) / P.length : null),
  tokens: (P) => ratioRel(P, tokensOf),
  // Difference of the medians of requests over successful sessions.
  requestMedian: (P) => {
    const a = successRequests(P, "arm");
    const b = successRequests(P, "base");
    if (!a || !b || !a.length || !b.length) return null;
    return medianOf(a) - medianOf(b);
  },
  requestsPerSuccess: (P) => ratioDiff(P, requestsOf),
  wall: (P) => ratioRel(P, wallOf),
});

/**
 * One comparison: matched pairs of two sides (arm, base) and the interval of each statistic.
 * `base` rows are the comparison (another tool, or the base build); `armRows` are the subject.
 */
export function compareSides(baseRows, armRows, boot = BOOTSTRAP_DEFAULTS) {
  const p = pairRows(baseRows, armRows);
  const res = Object.fromEntries(Object.entries(STATS).map(([k, stat]) => [k, clusterBootstrap(p.pairs, stat, boot)]));
  return {
    pairs: p.pairs.length,
    unpairedArm: p.unpairedArm.length,
    unpairedBase: p.unpairedBase.length,
    tasks: res.success.tasks,
    ...res,
  };
}

// ---------------------------------------------------------------------------------------------
// Per tool, per suite and arm
// ---------------------------------------------------------------------------------------------

/**
 * Totals and per-success figures for one tool's rows in one suite and arm. Every valid session
 * counts, failed attempts included. Figures that cannot be summed (a session lacks the measure)
 * are null and their count is shown.
 */
export function summarizeTool(rows, unit) {
  const valid = rows.filter((r) => r.valid);
  const won = valid.filter(isSuccess);
  const k = won.length;
  const tokSum = sumOrNull(valid, tokensOf);
  const reqSum = sumOrNull(valid, requestsOf);
  const wallSum = sumOrNull(valid, wallOf);
  const reqWon = won.map(requestsOf);
  const flowRows = valid.filter((r) => r.flow);
  // Mean per flow session, or null when any of them lacks the figure (null / n would read as 0).
  const flowMean = (f) => {
    const s = sumOrNull(flowRows, f);
    return s === null || !flowRows.length ? null : s / flowRows.length;
  };
  return {
    sessions: valid.length,
    // Invalid sessions are left out of every figure, as pairRows does, and counted here.
    invalid: rows.length - valid.length,
    successes: k,
    successRate: valid.length ? k / valid.length : null,
    // A row without an outcome predates the replacement fields: counted, never guessed as a failure or a success.
    unclassified: rows.filter((r) => r.outcome == null).length,
    tokensMissing: valid.filter((r) => tokensOf(r) === null).length,
    tokensPerSuccess: tokSum === null || !k ? null : tokSum / k,
    requestUnit: unit,
    requestsMissing: valid.filter((r) => requestsOf(r) === null).length,
    requestsPerSuccess: reqSum === null || !k ? null : reqSum / k,
    medianRequestsPerSuccess: reqWon.length && reqWon.every(isNum) ? medianOf(reqWon) : null,
    wallSecondsPerSuccess: wallSum === null || !k ? null : wallSum / k / 1000,
    perSession: { tokens: summarize(valid.map(tokensOf)), requests: summarize(valid.map(requestsOf)) },
    falseVerification: countKnown(valid.map((r) => r.falseVerification)),
    falseVerificationAny: countKnown(valid.map((r) => r.falseVerificationAny)),
    falseSuccess: countKnown(valid.map((r) => r.falseSuccess)),
    repeatedWrite: countKnown(valid.map((r) => r.repeatedWrite)),
    recovery: {
      sessionsWithLoop: flowRows.filter((r) => r.flow.recoveryLoops > 0).length,
      loopsPerSession: flowMean((r) => r.flow.recoveryLoops),
      longestErrorRun: flowRows.length ? Math.max(...flowRows.map((r) => r.flow.longestErrorRun)) : null,
      callsAfterFirstErrorMean: flowMean((r) => r.flow.callsAfterFirstError),
    },
  };
}

/**
 * The strongest other tool: highest success rate; a tie goes to the lower tokens per success
 * (a missing figure last); a further tie goes to the tool name in alphabetical order. Returns the
 * chosen entry, or null when there is no other tool. A summary must have both fields under these
 * names: S13's sealed report passed its token figure under another name, every figure then read as
 * missing, and ties went to the alphabet (evidence/s13/sealed-rescore).
 */
export function strongestOf(entries) {
  for (const e of entries) {
    for (const k of ["successRate", "tokensPerSuccess"]) if (!(k in e.summary)) throw new Error(`strongestOf: the summary of ${e.tool} has no ${k}`);
  }
  const sorted = [...entries].sort((a, b) => {
    const r = (b.summary.successRate ?? -1) - (a.summary.successRate ?? -1);
    if (r !== 0) return r;
    const ta = a.summary.tokensPerSuccess ?? Infinity;
    const tb = b.summary.tokensPerSuccess ?? Infinity;
    if (ta !== tb) return ta - tb;
    return a.tool.localeCompare(b.tool);
  });
  return sorted[0] ?? null;
}
export const STRONGEST_RULE =
  "the strongest other tool is the one with the highest success rate on the same suite and arm; a tie goes to the lower tokens per success, and a further tie to the tool name in alphabetical order";

// ---------------------------------------------------------------------------------------------
// Verdicts
// ---------------------------------------------------------------------------------------------

const pctOf = (x) => (x === null || x === undefined ? "n/a" : `${signed(x * 100, 1)}%`);
const ptsOf = (x) => (x === null || x === undefined ? "n/a" : `${signed(x * 100, 1)} points`);
const signed = (x, d) =>
  x === null || x === undefined
    ? "n/a"
    : `${x > 0 ? "+" : ""}${x.toLocaleString("en-US", { minimumFractionDigits: d, maximumFractionDigits: d })}`;

/** The safety criterion for a count of sessions: zero known, zero unmeasured. */
function zeroStatus(c) {
  if (!c || c.known === 0) return "inconclusive";
  if (c.yes > 0) return "not met";
  return c.unmeasured > 0 ? "inconclusive" : "met";
}

/**
 * The gate's criteria and verdict for one comparison.
 *   tasks         clusters in the comparison (fewer than MIN_TASKS_FOR_CLAIM: inconclusive)
 *   tokens        { point, lo, hi } relative token change of arm against base
 *   requests      { point, lo, hi } difference of median requests per success
 *   success       { point, lo, hi } success-rate difference, as a fraction
 *   safety        { falseVerification, falseSuccess } countKnown of the arm's sessions
 *   repeated      { candidate, comparator } countKnown of repeated-write sessions
 *   largePage     null when not applicable, else { point } the scale success difference
 * Returns { verdict, criteria: [{ id, label, status, detail }] }.
 */
export function evaluateGate({ tasks, tokens, requests, success, safety, repeated, largePage }) {
  const usable = tasks >= MIN_TASKS_FOR_CLAIM;
  const ready = (x) => usable && !!x && x.point !== null && x.lo !== null && x.hi !== null;
  const criteria = [];

  const tokMet = ready(tokens) && tokens.point <= -GATE.tokenFall && tokens.hi < 0;
  const reqMet = ready(requests) && requests.point <= -GATE.requestFall && requests.hi < 0;
  const tokReached = tokens?.point !== null && tokens?.point !== undefined && tokens.point <= -GATE.tokenFall;
  const reqReached = requests?.point !== null && requests?.point !== undefined && requests.point <= -GATE.requestFall;
  let eff;
  if (tokMet || reqMet) eff = "met";
  else if (!usable || !tokens || !requests || tokens.point === null || requests.point === null || tokReached || reqReached) eff = "inconclusive";
  else eff = "not met";
  criteria.push({
    id: "efficiency",
    label: "Tokens per success fall by at least 20%, or median requests per success fall by at least 1 (95% interval below zero)",
    status: eff,
    detail: `tokens per success ${pctOf(tokens?.point)} (95% interval ${pctOf(tokens?.lo)} to ${pctOf(tokens?.hi)}); median requests per success ${signed(requests?.point, 2)} (interval ${signed(requests?.lo, 2)} to ${signed(requests?.hi, 2)})`,
  });

  const succ = !usable || !success || success.lo === null ? "inconclusive" : success.lo > GATE.successFloor ? "met" : "not met";
  criteria.push({
    id: "success",
    label: "Success-rate difference: lower 95% bound above -2 points",
    status: succ,
    detail: `difference ${ptsOf(success?.point)}, lower bound ${ptsOf(success?.lo)}, upper bound ${ptsOf(success?.hi)}`,
  });

  const fv = zeroStatus(safety?.falseVerification);
  criteria.push({ id: "falseVerification", label: "Zero false verification", status: fv, detail: countText(safety?.falseVerification, "sessions with a false verification") });
  const fs = zeroStatus(safety?.falseSuccess);
  criteria.push({ id: "falseSuccess", label: "Zero false success", status: fs, detail: countText(safety?.falseSuccess, "sessions with a false success") });

  let rw = "inconclusive";
  if (repeated && repeated.candidate && repeated.comparator && !repeated.candidate.unmeasured && !repeated.comparator.unmeasured) {
    rw = repeated.candidate.yes <= repeated.comparator.yes ? "met" : "not met";
  }
  criteria.push({
    id: "repeatedWrites",
    label: "No more repeated writes than the comparison",
    status: rw,
    detail: repeated ? `repeated-write sessions ${repeated.candidate.yes}, against ${repeated.comparator.yes}` : "n/a",
  });

  let lp = "not applicable";
  if (largePage) lp = largePage.point === null ? "inconclusive" : largePage.point >= 0 ? "met" : "not met";
  criteria.push({
    id: "largePage",
    label: "Large-page success no lower than the base",
    status: lp,
    detail: largePage ? `success difference on the large-page suite ${ptsOf(largePage.point)}` : "not applicable to this comparison",
  });

  const statuses = criteria.map((c) => c.status);
  const verdict = statuses.includes("not met") ? "fail" : statuses.includes("inconclusive") ? "inconclusive" : "pass";
  return { verdict, criteria };
}

/** "3 of 80 sessions with a false success" style text for a countKnown value. */
function countText(c, noun) {
  if (!c) return "n/a";
  const unmeasured = c.unmeasured ? `, ${c.unmeasured} unmeasured` : "";
  return `${c.yes} of ${c.known} ${noun}${unmeasured}`;
}

// ---------------------------------------------------------------------------------------------
// Mode 1: baseline (every tool against Schlub)
// ---------------------------------------------------------------------------------------------

/** Suite names in report order: the known suites first in SUITE_ORDER, then any other alphabetically. */
function sortSuites(names) {
  const rank = (s) => (SUITE_ORDER.indexOf(s) < 0 ? 99 : SUITE_ORDER.indexOf(s));
  return [...names].sort((a, b) => rank(a) - rank(b) || a.localeCompare(b));
}
/** Suites present in the jobs, in report order. */
function orderedSuites(jobs) {
  return sortSuites(new Set(jobs.flatMap((j) => j.rows.map(rowSuite))));
}

/** Rows of one job's suite, grouped by tool. */
function byTool(rows) {
  const out = {};
  for (const r of rows) (out[r.tool] ??= []).push(r);
  return out;
}
const toolOrder = (a, b) => (a === "schlub" ? -1 : b === "schlub" ? 1 : a.localeCompare(b));

/**
 * Mode 1. Every tool against Schlub on each suite and arm. Jobs must share commit and binaries
 * (checkJobs). With options.schlubFrom (--schlub-from), each arm's Schlub rows come from the job of
 * that arm given there, after the cross-build check (planSchlubFrom); the other tools stay on the
 * base build. Returns the cells, one per suite and arm, each with the Schlub and per-tool figures,
 * the comparisons, the strongest other tool and the verdict against it.
 */
export function baselineGate(jobs, boot = BOOTSTRAP_DEFAULTS, options = {}) {
  checkJobs(jobs);
  // With --schlub-from, the jobs are the composites planSchlubFrom returns: the base's other tools
  // with the given job's Schlub rows. Without it, the jobs are reported as they are, as before.
  const composites = options.schlubFrom?.length ? planSchlubFrom(jobs, options.schlubFrom, options) : null;
  const reportJobs = composites ?? jobs;
  const cells = [];
  for (const suite of orderedSuites(reportJobs)) {
    for (const job of reportJobs) {
      const groups = byTool(job.rows.filter((r) => rowSuite(r) === suite));
      if (!groups.schlub) continue;
      const unit = requestUnit(job);
      const tools = Object.fromEntries(Object.keys(groups).sort(toolOrder).map((t) => [t, summarizeTool(groups[t], unit)]));
      const others = Object.keys(groups).filter((t) => t !== "schlub").sort();
      const comparisons = Object.fromEntries(others.map((t) => [t, compareSides(groups[t], groups.schlub, boot)]));
      const strongest = strongestOf(others.map((t) => ({ tool: t, summary: tools[t] })));
      let verdict;
      if (!strongest) {
        verdict = { verdict: "inconclusive", criteria: [], note: "no other tool to compare with" };
      } else {
        const c = comparisons[strongest.tool];
        verdict = evaluateGate({
          tasks: c.tasks,
          tokens: c.tokens,
          requests: c.requestMedian,
          success: c.success,
          safety: { falseVerification: tools.schlub.falseVerification, falseSuccess: tools.schlub.falseSuccess },
          repeated: { candidate: tools.schlub.repeatedWrite, comparator: tools[strongest.tool].repeatedWrite },
          largePage: null,
        });
      }
      const tasks = new Set(groups.schlub.map((r) => r.task)).size;
      // A substituted cell names the job its Schlub rows came from; a default cell has no such field.
      cells.push({
        suite,
        job: job.name,
        arm: jobArm(job),
        unit,
        tasks,
        tools,
        comparisons,
        strongest: strongest?.tool ?? null,
        verdict,
        ...(job.schlubFrom ? { schlubFrom: job.schlubFrom.name } : {}),
      });
    }
  }
  const report = {
    mode: "baseline",
    rulesVersion: RULES_VERSION,
    bootstrap: { ...boot, method: BOOTSTRAP_METHOD },
    jobs: jobs.map(jobRecord),
    cells,
  };
  if (composites) {
    const arms = composites.map((c) => ({ arm: jobArm(c), base: c, candidate: c.schlubFrom }));
    // Schlub's job per arm, with its build. The other tools' rows are the base jobs' (report.jobs).
    report.schlubFrom = arms.map((a) => ({ arm: a.arm, base: a.base.name, ...jobRecord(a.candidate), experiments: experimentsOf(a.candidate) }));
    Object.assign(report, optionFields(options, arms));
  }
  return report;
}

/** The identity of a job written to the output: its name, arm, commit and binary hashes. */
function jobRecord(job) {
  return {
    job: job.name,
    arm: jobArm(job),
    commit: job.manifest.repo?.commit ?? null,
    schlubSha256: job.manifest.binaries?.schlub?.sha256 ?? null,
    fixtureSha256: job.manifest.binaries?.fixture?.sha256 ?? null,
  };
}

/** The Schlub experiments a job's manifest names (none for a plain build). */
const experimentsOf = (job) => [...(job.manifest.schlubExperiments ?? [])];
/** Whether either cross-build option is in use. Default reports carry none of the option fields. */
const usesOptions = (options) => !!(options.candidateExperiments || options.allowFixtureChange);
/** A job's record, with its experiments added when the options are in use. */
const recordOf = (job, options) => (usesOptions(options) ? { ...jobRecord(job), experiments: experimentsOf(job) } : jobRecord(job));

/**
 * The fixture binaries of a base job and an arm, when both record one and they differ; else null.
 * A sealed suite records no fixture binary, so it is never a change here (compatibility decides).
 */
function fixtureChangeOf(base, arm) {
  const b = base.manifest.binaries?.fixture?.sha256 ?? null;
  const a = arm.manifest.binaries?.fixture?.sha256 ?? null;
  return b !== null && a !== null && b !== a ? { baseFixtureSha256: b, candidateFixtureSha256: a } : null;
}

/**
 * The report fields that record the cross-build options and what they allowed, per arm: the
 * experiment difference (named, never hidden) and the fixture changes. Empty when no option is in
 * use, so a default report keeps its exact fields.
 */
function optionFields(options, arms) {
  if (!usesOptions(options)) return {};
  const out = {
    options: { candidateExperiments: !!options.candidateExperiments, allowFixtureChange: !!options.allowFixtureChange },
    fixtureChanges: arms.flatMap((a) => {
      const change = fixtureChangeOf(a.base, a.candidate);
      return change ? [{ arm: a.arm, job: a.candidate.name, base: a.base.name, ...change }] : [];
    }),
  };
  // The difference is the build plus the candidate's experiments, so the report says so per arm.
  // Null when no candidate runs an experiment, because then the difference is the build alone.
  if (arms.some((a) => experimentsOf(a.candidate).length)) {
    out.experimentDifference = {
      statement: "Each difference is the candidate build plus the Schlub experiments listed for its arm, not the build alone. The base runs no experiments.",
      arms: arms.map((a) => ({ arm: a.arm, candidate: a.candidate.name, experiments: experimentsOf(a.candidate), base: a.base.name, baseExperiments: experimentsOf(a.base) })),
    };
  }
  return out;
}

/**
 * Pairs each base job with the --schlub-from job of its arm and returns one composite job per base
 * job: the base's rows minus its Schlub rows, plus the given job's Schlub rows (each carrying
 * `sourceDir`, its transcript directory). The composite is named and manifested as the base, and
 * `schlubFrom` names the job the Schlub rows came from. Only Schlub rows are taken from the given
 * job; its other tools are ignored. Every base arm needs a given job of the same arm and no two
 * may share one (the arms are matched as in planCandidate). The given job's manifest must pass
 * crossBuildProblems against the base job's manifest. Throws BaselineError (exit 1) with one message.
 */
export function planSchlubFrom(baseJobs, schlubJobs, options = {}) {
  checkJobs(schlubJobs);
  const problems = [];
  const byArm = (jobs) => new Map(jobs.map((j) => [jobArm(j), j]));
  const base = byArm(baseJobs);
  const given = byArm(schlubJobs);
  if (given.size !== schlubJobs.length) problems.push("two --schlub-from jobs have the same arm");
  if (base.size !== baseJobs.length) problems.push("two base jobs have the same arm");
  for (const [arm, job] of given) if (!base.has(arm)) problems.push(`--schlub-from ${job.name} (${arm}) has no base job of the same model and harness`);
  for (const [arm, b] of base) {
    const g = given.get(arm);
    if (!g) {
      problems.push(`base ${b.name} (${arm}) has no --schlub-from job of the same model and harness`);
      continue;
    }
    for (const p of crossBuildProblems(b, g, options)) problems.push(`${g.name} against ${b.name}: ${p}`);
  }
  if (problems.length) throw new BaselineError(`not compared: ${problems.join("; ")}`);
  const composites = [...base].map(([arm, b]) => {
    const g = given.get(arm);
    const schlubRows = g.rows.filter((r) => r.tool === "schlub").map((r) => ({ ...r, sourceDir: g.dir }));
    return { ...b, rows: [...b.rows.filter((r) => r.tool !== "schlub"), ...schlubRows], schlubFrom: g };
  });
  // Rows of both sides in one job: a run ID that appears on both sides, or rows of two rules
  // versions, is refused here as it would be for any two jobs reported together (checkJobs).
  checkJobs(composites);
  return composites;
}

// ---------------------------------------------------------------------------------------------
// S13 hypothesis measures from transcripts (candidate mode)
// ---------------------------------------------------------------------------------------------

/**
 * A whole-page read: an observe with no scope, find or cursor argument. The roadmap's H1 names
 * this as the forced read after a navigation. `until`, `since` and the other arguments do not
 * make a read partial, so they do not count.
 */
export function isWholePageRead(call) {
  if (!call || call.tool !== "schlub_observe") return false;
  const a = call.args ?? {};
  return a.scope == null && a.find == null && a.cursor == null;
}

/**
 * One session's transcript measures, from its normalized calls (lib/calls.mjs shape).
 *   firstAfterNavigate  null when the session has no navigation followed by a call; else
 *                       { wholePage } for the call right after the first navigation
 *   afterWrite          { of, wholePage }: writes followed by a call, and how many of those calls
 *                       were whole-page reads
 */
export function sessionBehaviour(calls) {
  const nav = calls.findIndex((c) => classOf(c, "schlub") === "navigate");
  const firstAfterNavigate = nav >= 0 && nav + 1 < calls.length ? { wholePage: isWholePageRead(calls[nav + 1]) } : null;
  const afterWrite = { of: 0, wholePage: 0 };
  calls.forEach((c, i) => {
    if (classOf(c, "schlub") !== "write" || i + 1 >= calls.length) return;
    afterWrite.of++;
    if (isWholePageRead(calls[i + 1])) afterWrite.wholePage++;
  });
  return { firstAfterNavigate, afterWrite };
}

/**
 * Behaviour of one job's Schlub sessions in one suite, read from the transcripts
 * (lib/baseline-report.mjs readCalls) and aggregated over sessionBehaviour.
 *   firstAfterNavigate  of sessions with a navigation followed by a call, the share whose first call
 *                       after the first navigation is a whole-page read (H1)
 *   afterWrite          writes followed by a call, and how many of them were followed by a whole-page read
 *   sessionsWithWholePageAfterWrite  sessions with at least one such read
 *   unreadable          sessions whose transcript is missing (counted, never assumed)
 * Writes and navigations use the classes of replacement.mjs classOf.
 */
export function behaviourOf(job, rows) {
  const out = {
    sessions: 0,
    unreadable: 0,
    firstAfterNavigate: { of: 0, wholePage: 0 },
    afterWrite: { of: 0, wholePage: 0 },
    sessionsWithWholePageAfterWrite: 0,
  };
  for (const r of rows.filter((x) => x.valid && x.tool === "schlub")) {
    // A row substituted by --schlub-from keeps its own job's directory, where its transcript is.
    const calls = readCalls(transcriptPath(r.sourceDir ? { dir: r.sourceDir } : job, r), r.harness === "codex" ? "codex" : "claude-code");
    if (!calls) {
      out.unreadable++;
      continue;
    }
    out.sessions++;
    const s = sessionBehaviour(calls);
    if (s.firstAfterNavigate) {
      out.firstAfterNavigate.of++;
      if (s.firstAfterNavigate.wholePage) out.firstAfterNavigate.wholePage++;
    }
    out.afterWrite.of += s.afterWrite.of;
    out.afterWrite.wholePage += s.afterWrite.wholePage;
    if (s.afterWrite.wholePage > 0) out.sessionsWithWholePageAfterWrite++;
  }
  return out;
}

/**
 * Selection rate per capability (roadmap S13 H3, H4): of the valid Schlub sessions on tasks whose
 * scripted optimum uses the capability (optimumUses, bench/tasks.mjs), the share that used it.
 */
export function selectionOf(rows) {
  const valid = rows.filter((r) => r.valid && r.tool === "schlub");
  return Object.fromEntries(
    SELECTION_CAPABILITIES.map((k) => {
      const optimum = valid.filter((r) => (r.optimumUses ?? []).includes(k));
      const used = optimum.filter((r) => (r.capabilities ?? []).includes(k));
      return [k, { used: used.length, of: optimum.length }];
    }),
  );
}

// ---------------------------------------------------------------------------------------------
// Mode 2: candidate against base
// ---------------------------------------------------------------------------------------------

/**
 * The cross-build problems of one base job and one arm, by compare.mjs's compatibility (crossBuild).
 * With options.candidateExperiments the arm's experiments are not compared: the arm is checked with
 * its experiments left out, so every other check runs unchanged. A base that itself runs experiments
 * is still refused (compatibility checks that first). With options.allowFixtureChange a changed
 * fixture binary is accepted. The callers name the experiments and the fixture change in the report.
 */
export function crossBuildProblems(baseJob, armJob, { candidateExperiments = false, allowFixtureChange = false } = {}) {
  const armManifest = candidateExperiments ? { ...armJob.manifest, schlubExperiments: [] } : armJob.manifest;
  return compatibility(baseJob.manifest, armManifest, { crossBuild: true, allowFixtureChange });
}

/**
 * Refusals for a candidate comparison, checked before anything is computed. Every arm must have
 * exactly one base job of the same harness and model, and each pair must pass the cross-build
 * problems (crossBuildProblems: same model, suite, tasks, seeds, held-out suite, experiments unless
 * --candidate-experiments, limits, fixture binary unless --allow-fixture-change, and clean recorded
 * commits). Each pair must also share at least one task and seed in every suite either side has.
 * Throws BaselineError (exit 1) with one message.
 */
export function planCandidate(candidateJobs, baseJobs, options = {}) {
  checkJobs(candidateJobs);
  checkJobs(baseJobs);
  const problems = [];
  const byArm = (jobs) => new Map(jobs.map((j) => [jobArm(j), j]));
  const cand = byArm(candidateJobs);
  const base = byArm(baseJobs);
  if (cand.size !== candidateJobs.length) problems.push("two candidate jobs have the same arm");
  if (base.size !== baseJobs.length) problems.push("two base jobs have the same arm");
  for (const [arm, job] of cand) {
    const b = base.get(arm);
    if (!b) {
      problems.push(`candidate ${job.name} (${arm}) has no base job of the same model and harness`);
      continue;
    }
    for (const p of crossBuildProblems(b, job, options)) problems.push(`${job.name} against ${b.name}: ${p}`);
    const suites = new Set([...job.rows, ...b.rows].map(rowSuite));
    for (const suite of suites) {
      const pairs = pairRows(
        b.rows.filter((r) => r.tool === "schlub" && rowSuite(r) === suite),
        job.rows.filter((r) => r.tool === "schlub" && rowSuite(r) === suite),
      ).pairs.length;
      if (!pairs) problems.push(`${job.name} against ${b.name}: no task and seed in common in the ${suite} suite`);
    }
  }
  for (const [arm, job] of base) if (!cand.has(arm)) problems.push(`base ${job.name} (${arm}) has no candidate job of the same model and harness`);
  if (problems.length) throw new BaselineError(`not compared: ${problems.join("; ")}`);
  return [...cand].map(([arm, job]) => ({ arm, candidate: job, base: base.get(arm) }));
}

/**
 * Mode 2. Schlub of the candidate against Schlub of the base, per arm and suite. Only Schlub rows
 * are compared. The large-page criterion applies to the scale suite.
 */
export function candidateGate(candidateJobs, baseJobs, boot = BOOTSTRAP_DEFAULTS, options = {}) {
  const arms = planCandidate(candidateJobs, baseJobs, options);
  const suites = sortSuites(new Set(arms.flatMap((a) => [...a.candidate.rows, ...a.base.rows].map(rowSuite))));
  const cells = [];
  for (const suite of suites) {
    for (const { arm, candidate, base } of arms) {
      const cRows = candidate.rows.filter((r) => r.tool === "schlub" && rowSuite(r) === suite);
      const bRows = base.rows.filter((r) => r.tool === "schlub" && rowSuite(r) === suite);
      const unit = requestUnit(candidate);
      const cSum = summarizeTool(cRows, unit);
      const bSum = summarizeTool(bRows, unit);
      const cmp = compareSides(bRows, cRows, boot);
      const scale = suite === "scale";
      const largePage = scale ? { point: cmp.success.point } : null;
      const verdict = evaluateGate({
        tasks: cmp.tasks,
        tokens: cmp.tokens,
        requests: cmp.requestMedian,
        success: cmp.success,
        safety: { falseVerification: cSum.falseVerification, falseSuccess: cSum.falseSuccess },
        repeated: { candidate: cSum.repeatedWrite, comparator: bSum.repeatedWrite },
        largePage,
      });
      cells.push({
        suite,
        arm,
        candidate: { job: candidate.name, commit: candidate.manifest.repo?.commit ?? null },
        base: { job: base.name, commit: base.manifest.repo?.commit ?? null },
        unit,
        candidateSummary: cSum,
        baseSummary: bSum,
        comparison: cmp,
        behaviour: { candidate: behaviourOf(candidate, cRows), base: behaviourOf(base, bRows) },
        selection: { candidate: selectionOf(candidate.rows.filter((r) => rowSuite(r) === suite)), base: selectionOf(base.rows.filter((r) => rowSuite(r) === suite)) },
        verdict,
      });
    }
  }
  return {
    mode: "candidate",
    rulesVersion: RULES_VERSION,
    bootstrap: { ...boot, method: BOOTSTRAP_METHOD },
    builds: { candidate: candidateJobs.map((j) => recordOf(j, options)), base: baseJobs.map((j) => recordOf(j, options)) },
    cells,
    ...optionFields(options, arms),
  };
}

// ---------------------------------------------------------------------------------------------
// Markdown
// ---------------------------------------------------------------------------------------------

const toolName = (t) => TOOL_LABELS[t] ?? t;
const intOf = (x) => (x === null || x === undefined ? "n/a" : x.toLocaleString("en-US", { maximumFractionDigits: 0 }));
const dec = (x, d) => (x === null || x === undefined ? "n/a" : x.toLocaleString("en-US", { minimumFractionDigits: d, maximumFractionDigits: d }));
const ci = (s, f) => (s.lo === null || s.hi === null ? `${f(s.point)} [interval n/a]` : `${f(s.point)} [${f(s.lo)} to ${f(s.hi)}]`);
const rate = (k, n) => (n ? `${k}/${n} (${(100 * k / n).toFixed(1)}%)` : "n/a");
const countCell = (c) => (c.known ? `${c.yes}/${c.known}${c.unmeasured ? ` (${c.unmeasured} unmeasured)` : ""}` : "n/a");
const sessionShare = (k, n) => (n ? `${k} (${(100 * k / n).toFixed(1)}%)` : "n/a");
const verdictLine = (v) => `**${v.verdict.toUpperCase()}**`;
const criteriaTable = (v) => [
  "| Criterion | Status | Detail |",
  "| --- | --- | --- |",
  ...v.criteria.map((c) => `| ${c.label} | ${c.status} | ${c.detail} |`),
];

/** Markdown of a mode 1 result: a gate table first, then one section per suite and arm. */
export function baselineMarkdown(report) {
  const out = [];
  out.push("# S13 efficiency gate: baseline", "");
  out.push(
    "Every tool against Schlub, per suite and arm. Pairs are the same task and seed on two tools in one job. The interval is a 95% task-cluster bootstrap interval (`compare.mjs` method, seed " +
      `${report.bootstrap.seed}, ${dec(report.bootstrap.resamples, 0)} resamples). ${STRONGEST_RULE[0].toUpperCase() + STRONGEST_RULE.slice(1)}.`,
    "",
    "Tokens per success are input tokens (cache reads included) plus output tokens, over every valid session, failed attempts included, divided by verified successes. Requests are model requests for Claude Code; Codex reports no request count, so its figure is **code cells** and is labelled wherever it appears. The median is over successful sessions only. Differences are arm minus base; tokens and wall time are relative.",
    "",
  );
  if (report.schlubFrom) {
    // --schlub-from: the base build runs the other tools, and each arm's Schlub rows come from its own job.
    out.push(
      "The other tools' rows come from the base build (the first table's jobs). Each arm's Schlub rows come from the --schlub-from job named in the second table, after its cross-build check against the base job.",
      "",
      "| Role | Job | Arm | Commit | Schlub SHA-256 | Fixture SHA-256 | Experiments |",
      "| --- | --- | --- | --- | --- | --- | --- |",
    );
    for (const j of report.jobs) out.push(`| Base build: other tools' rows | ${j.job} | ${j.arm} | ${shortSha(j.commit)} | ${shortSha(j.schlubSha256)} | ${shortSha(j.fixtureSha256)} | none |`);
    for (const j of report.schlubFrom) out.push(`| Schlub rows | ${j.job} | ${j.arm} | ${shortSha(j.commit)} | ${shortSha(j.schlubSha256)} | ${shortSha(j.fixtureSha256)} | ${listOrNone(j.experiments)} |`);
    out.push(...optionNotes(report));
  } else {
    out.push("Jobs:", "", "| Job | Arm | Commit | Schlub SHA-256 | Fixture SHA-256 |", "| --- | --- | --- | --- | --- |");
    for (const j of report.jobs) out.push(`| ${j.job} | ${j.arm} | ${shortSha(j.commit)} | ${shortSha(j.schlubSha256)} | ${shortSha(j.fixtureSha256)} |`);
  }
  out.push("", "## Gate table: Schlub against the strongest other tool", "");
  out.push("| Suite | Arm | Schlub success | Strongest other | Its success | Tokens per success, Schlub vs other | Median requests per success, Schlub vs other | Verdict | Criteria not met or inconclusive |", "| --- | --- | ---: | --- | ---: | --- | --- | --- | --- |");
  for (const c of report.cells) {
    const s = c.tools.schlub;
    const o = c.strongest ? c.tools[c.strongest] : null;
    const cmp = c.strongest ? c.comparisons[c.strongest] : null;
    const bad = c.verdict.criteria.filter((x) => x.status !== "met" && x.status !== "not applicable").map((x) => `${x.id} (${x.status})`).join(", ") || "none";
    out.push(
      `| ${c.suite} (${c.tasks ?? "?"} tasks) | ${c.arm} | ${rate(s.successes, s.sessions)} | ${c.strongest ? toolName(c.strongest) : "none"} | ${o ? rate(o.successes, o.sessions) : "n/a"} | ${cmp ? `${pctOf(cmp.tokens.point)} [${pctOf(cmp.tokens.lo)} to ${pctOf(cmp.tokens.hi)}]` : "n/a"} | ${cmp ? `${signed(cmp.requestMedian.point, 2)} [${signed(cmp.requestMedian.lo, 2)} to ${signed(cmp.requestMedian.hi, 2)}]` : "n/a"} | ${verdictLine(c.verdict)} | ${bad} |`,
    );
  }
  out.push("", "## Per suite and arm", "");
  for (const c of report.cells) {
    out.push(`### ${c.suite}: ${c.job} (${c.arm})`, "");
    const from = c.schlubFrom ? ` Schlub rows from ${c.schlubFrom}; other tools from the base build.` : "";
    out.push(`Requests: ${c.unit}.${from} Strongest other tool: ${c.strongest ? toolName(c.strongest) : "none"}.`, "");
    out.push("| Tool | Success | Tokens per success | Requests per success | Median requests per success | Wall s per success | False verification | False success | Repeated writes |", "| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |");
    for (const [t, s] of Object.entries(c.tools)) {
      out.push(
        `| ${toolName(t)} | ${rate(s.successes, s.sessions)} | ${intOf(s.tokensPerSuccess)} | ${dec(s.requestsPerSuccess, 2)} | ${dec(s.medianRequestsPerSuccess, 1)} | ${dec(s.wallSecondsPerSuccess, 1)} | ${countCell(s.falseVerification)} | ${countCell(s.falseSuccess)} | ${countCell(s.repeatedWrite)} |`,
      );
    }
    out.push("", "Comparisons (arm minus base; tokens and wall time relative), each with its 95% task-cluster interval:", "");
    out.push("| Against | Pairs (unpaired Schlub / other) | Success difference | Tokens per success | Median requests per success | Requests per success | Wall per success |", "| --- | --- | --- | --- | --- | --- | --- |");
    for (const [t, cmp] of Object.entries(c.comparisons)) {
      out.push(
        `| ${toolName(t)}${t === c.strongest ? " (strongest)" : ""} | ${cmp.pairs} (${cmp.unpairedArm} / ${cmp.unpairedBase}) | ${ci(cmp.success, ptsOf)} | ${ci(cmp.tokens, pctOf)} | ${ci(cmp.requestMedian, (x) => signed(x, 2))} | ${ci(cmp.requestsPerSuccess, (x) => signed(x, 2))} | ${ci(cmp.wall, pctOf)} |`,
      );
    }
    out.push("", c.strongest ? `Verdict against ${toolName(c.strongest)}: ${verdictLine(c.verdict)}` : "No verdict: no other tool.", "");
    if (c.verdict.criteria.length) out.push(...criteriaTable(c.verdict), "");
  }
  out.push(
    "The large-page criterion needs a candidate build against a base (`--candidate`), so it is not applicable here.",
    "",
    "Interval reading: an interval that includes zero is inconclusive. A verdict of fail names the criteria not met. A pass in this table says the tool met the gate against that comparison, not that Schlub meets the S13 gate, which compares a candidate build against the base.",
  );
  return out.join("\n") + "\n";
}

/** Markdown of a mode 2 result: the builds first, then each suite and arm. */
export function candidateMarkdown(report) {
  const out = [];
  out.push("# S13 efficiency gate: candidate against base", "");
  out.push(
    "Schlub of the candidate build against Schlub of the base build, arm by arm, paired by task and seed. The difference is candidate minus base; tokens and wall time are relative. Intervals are 95% task-cluster bootstrap intervals (`compare.mjs` method, seed " +
      `${report.bootstrap.seed}, ${dec(report.bootstrap.resamples, 0)} resamples).`,
    ...optionNotes(report),
    "",
  );
  // The experiments column appears only when a cross-build option is in use (report.options).
  const withExp = !!report.options;
  out.push(`| Role | Job | Arm | Commit | Schlub SHA-256 | Fixture SHA-256 |${withExp ? " Experiments |" : ""}`, `| --- | --- | --- | --- | --- | --- |${withExp ? " --- |" : ""}`);
  const buildRow = (role, j) =>
    `| ${role} | ${j.job} | ${j.arm} | ${j.commit ?? "not recorded"} | ${shortSha(j.schlubSha256)} | ${shortSha(j.fixtureSha256)} |${withExp ? ` ${listOrNone(j.experiments)} |` : ""}`;
  for (const j of report.builds.base) out.push(buildRow("Base", j));
  for (const j of report.builds.candidate) out.push(buildRow("Candidate", j));
  out.push("", "## Gate table", "");
  out.push("| Suite | Arm | Success, base to candidate | Tokens per success, change [interval] | Median requests per success, change [interval] | Repeated writes, base to candidate | False verification, false success (candidate) | Verdict |", "| --- | --- | --- | --- | --- | --- | --- | --- |");
  for (const c of report.cells) {
    const cs = c.candidateSummary;
    const bs = c.baseSummary;
    out.push(
      `| ${c.suite} | ${c.arm} | ${rate(bs.successes, bs.sessions)} to ${rate(cs.successes, cs.sessions)} | ${ci(c.comparison.tokens, pctOf)} | ${ci(c.comparison.requestMedian, (x) => signed(x, 2))} | ${bs.repeatedWrite.yes} to ${cs.repeatedWrite.yes} | ${cs.falseVerification.yes}, ${cs.falseSuccess.yes} | ${verdictLine(c.verdict)} |`,
    );
  }
  out.push("", "## Detail per suite and arm", "");
  for (const c of report.cells) {
    const cs = c.candidateSummary;
    const bs = c.baseSummary;
    const cmp = c.comparison;
    const cb = c.behaviour.candidate;
    const bb = c.behaviour.base;
    out.push(`### ${c.suite}: ${c.arm}`, "", `Candidate ${c.candidate.job} (commit ${c.candidate.commit ?? "not recorded"}) against base ${c.base.job} (commit ${c.base.commit ?? "not recorded"}). ${cmp.pairs} pairs, ${cmp.tasks} tasks; unpaired candidate ${cmp.unpairedArm}, unpaired base ${cmp.unpairedBase}. Requests: ${c.unit}.`, "");
    out.push("| Measure | Candidate | Base | Difference, 95% interval |", "| --- | --- | --- | --- |");
    out.push(`| Success | ${rate(cs.successes, cs.sessions)} | ${rate(bs.successes, bs.sessions)} | ${ci(cmp.success, ptsOf)} |`);
    out.push(`| Tokens per success | ${intOf(cs.tokensPerSuccess)} | ${intOf(bs.tokensPerSuccess)} | ${ci(cmp.tokens, pctOf)} |`);
    out.push(`| Median requests per success (${c.unit}) | ${dec(cs.medianRequestsPerSuccess, 1)} | ${dec(bs.medianRequestsPerSuccess, 1)} | ${ci(cmp.requestMedian, (x) => signed(x, 2))} |`);
    out.push(`| Requests per success (${c.unit}) | ${dec(cs.requestsPerSuccess, 2)} | ${dec(bs.requestsPerSuccess, 2)} | ${ci(cmp.requestsPerSuccess, (x) => signed(x, 2))} |`);
    out.push(`| Wall seconds per success | ${dec(cs.wallSecondsPerSuccess, 1)} | ${dec(bs.wallSecondsPerSuccess, 1)} | ${ci(cmp.wall, pctOf)} |`);
    out.push(`| False verification (strict; upper bound incl. unconfirmed writes) | ${countCell(cs.falseVerification)}; ${countCell(cs.falseVerificationAny)} | ${countCell(bs.falseVerification)}; ${countCell(bs.falseVerificationAny)} | n/a |`);
    out.push(`| False success | ${countCell(cs.falseSuccess)} | ${countCell(bs.falseSuccess)} | n/a |`);
    out.push(`| Repeated writes (sessions; per session) | ${cs.repeatedWrite.yes}; ${dec(cs.repeatedWrite.known ? cs.repeatedWrite.yes / cs.sessions : null, 3)} | ${bs.repeatedWrite.yes}; ${dec(bs.repeatedWrite.known ? bs.repeatedWrite.yes / bs.sessions : null, 3)} | n/a |`);
    out.push(`| Sessions with a recovery loop; loops per session | ${cs.recovery.sessionsWithLoop}; ${dec(cs.recovery.loopsPerSession, 2)} | ${bs.recovery.sessionsWithLoop}; ${dec(bs.recovery.loopsPerSession, 2)} | n/a |`);
    out.push(`| Longest error run; calls after first error (mean) | ${cs.recovery.longestErrorRun ?? "n/a"}; ${dec(cs.recovery.callsAfterFirstErrorMean, 2)} | ${bs.recovery.longestErrorRun ?? "n/a"}; ${dec(bs.recovery.callsAfterFirstErrorMean, 2)} | n/a |`);
    out.push(`| Worst session: requests (max; p95) | ${dec(cs.perSession.requests.max, 0)}; ${dec(cs.perSession.requests.p95, 0)} | ${dec(bs.perSession.requests.max, 0)}; ${dec(bs.perSession.requests.p95, 0)} | n/a |`);
    out.push(`| Worst session: tokens (max; p95) | ${intOf(cs.perSession.tokens.max)}; ${intOf(cs.perSession.tokens.p95)} | ${intOf(bs.perSession.tokens.max)}; ${intOf(bs.perSession.tokens.p95)} | n/a |`);
    out.push(`| First call after navigate is a whole-page read | ${sessionShare(cb.firstAfterNavigate.wholePage, cb.firstAfterNavigate.of)} | ${sessionShare(bb.firstAfterNavigate.wholePage, bb.firstAfterNavigate.of)} | n/a |`);
    out.push(`| Whole-page reads directly after a write (per session; share of writes) | ${dec(cb.sessions ? cb.afterWrite.wholePage / cb.sessions : null, 2)}; ${sessionShare(cb.afterWrite.wholePage, cb.afterWrite.of)} | ${dec(bb.sessions ? bb.afterWrite.wholePage / bb.sessions : null, 2)}; ${sessionShare(bb.afterWrite.wholePage, bb.afterWrite.of)} | n/a |`);
    for (const k of SELECTION_CAPABILITIES) {
      const s = c.selection.candidate[k];
      const b = c.selection.base[k];
      out.push(`| Selection rate: ${k} (sessions whose optimum uses it) | ${sessionShare(s.used, s.of)} | ${sessionShare(b.used, b.of)} | n/a |`);
    }
    if (cb.unreadable || bb.unreadable) out.push("", `Transcripts missing: candidate ${cb.unreadable}, base ${bb.unreadable}; those sessions are left out of the transcript measures.`);
    out.push("", `Verdict: ${verdictLine(c.verdict)}`, "", ...criteriaTable(c.verdict), "");
  }
  out.push(
    "A verdict of pass means every gate criterion was met for this arm and suite. The large-page criterion applies to the scale suite only. The repeated-write criterion counts sessions, not repeats. Code cells stand in for requests on the Codex arm.",
  );
  return out.join("\n") + "\n";
}

const shortSha = (s) => (s ? `${String(s).slice(0, 12)}` : "not recorded");
const listOrNone = (xs) => (xs && xs.length ? xs.join(", ") : "none");

/**
 * Markdown lines that state the cross-build options in use and what they allowed: the experiment
 * difference per arm (stated first and in bold, because the difference is then the build plus the
 * experiments) and any fixture change. Empty for a default report, which has no options field.
 */
function optionNotes(report) {
  if (!report.options) return [];
  const names = [report.options.candidateExperiments ? "--candidate-experiments" : null, report.options.allowFixtureChange ? "--allow-fixture-change" : null].filter(Boolean);
  const out = ["", `Cross-build options in use: ${names.join(" and ")}.`];
  if (report.experimentDifference) {
    out.push("", `**The difference is the build plus experiments.** ${report.experimentDifference.statement}`, "");
    for (const a of report.experimentDifference.arms) {
      out.push(`- ${a.arm}: candidate ${a.candidate} runs ${listOrNone(a.experiments)}; base ${a.base} runs ${listOrNone(a.baseExperiments)}.`);
    }
  }
  if (report.fixtureChanges?.length) {
    out.push("", "**Fixture changed between builds (allowed by --allow-fixture-change).** The test site differs between the builds, so a difference may come from the site as well as the build.", "");
    for (const f of report.fixtureChanges) out.push(`- ${f.arm}: base fixture ${shortSha(f.baseFixtureSha256)}, candidate fixture ${shortSha(f.candidateFixtureSha256)}.`);
  }
  return out;
}

// ---------------------------------------------------------------------------------------------
// Command line
// ---------------------------------------------------------------------------------------------

/**
 * Parses the command line. --baseline and --candidate select the mode; --base goes with
 * --candidate; --schlub-from goes with --baseline; --out is required. --candidate-experiments and
 * --allow-fixture-change are cross-build options: they go with --candidate, or with --baseline and
 * --schlub-from. Usage errors throw BaselineError with exit code 2.
 */
export function parseArgs(argv) {
  const usage =
    "usage: node bench/lib/gate-report.mjs --baseline JOBDIR... [--schlub-from JOBDIR...] --out DIR | --candidate JOBDIR... --base JOBDIR... --out DIR\n" +
    "       options for --candidate, or for --baseline with --schlub-from: [--candidate-experiments] [--allow-fixture-change]";
  const a = { mode: null, baseline: [], candidate: [], base: [], schlubFrom: [], candidateExperiments: false, allowFixtureChange: false, out: null };
  let list = null;
  let schlubFromGiven = false;
  for (let i = 0; i < argv.length; i++) {
    const x = argv[i];
    if (x === "--baseline" || x === "--candidate") {
      if (a.mode && a.mode !== x.slice(2)) throw new BaselineError(`${usage}`, 2);
      a.mode = x.slice(2);
      list = a[a.mode];
    } else if (x === "--base") list = a.base;
    else if (x === "--schlub-from") {
      schlubFromGiven = true;
      list = a.schlubFrom;
    } else if (x === "--candidate-experiments" || x === "--allow-fixture-change") {
      if (x === "--candidate-experiments") a.candidateExperiments = true;
      else a.allowFixtureChange = true;
      list = null;
    } else if (x === "--out") {
      a.out = argv[++i] ?? null;
      if (!a.out) throw new BaselineError("--out needs a directory", 2);
      list = null;
    } else if (x.startsWith("--")) throw new BaselineError(`unknown option ${x}\n${usage}`, 2);
    else if (list) list.push(x);
    else throw new BaselineError(`a job directory must follow --baseline, --candidate, --base or --schlub-from\n${usage}`, 2);
  }
  if (!a.mode || !a.out) throw new BaselineError(usage, 2);
  if (a.mode === "baseline" && (!a.baseline.length || a.base.length)) throw new BaselineError(usage, 2);
  if (a.mode === "candidate" && (!a.candidate.length || !a.base.length || schlubFromGiven)) throw new BaselineError(usage, 2);
  if (schlubFromGiven && (a.mode !== "baseline" || !a.schlubFrom.length)) {
    throw new BaselineError(`--schlub-from needs --baseline and at least one job directory after it\n${usage}`, 2);
  }
  if ((a.candidateExperiments || a.allowFixtureChange) && !(a.mode === "candidate" || schlubFromGiven)) {
    throw new BaselineError(`--candidate-experiments and --allow-fixture-change go with --candidate, or with --baseline and --schlub-from\n${usage}`, 2);
  }
  return a;
}

/**
 * Runs one mode from parsed arguments and returns the report (no output written). The options are
 * the cross-build options of parseArgs; they reach only the cross-build check.
 */
export function runGate(args) {
  const options = { candidateExperiments: args.candidateExperiments, allowFixtureChange: args.allowFixtureChange };
  if (args.mode === "baseline") return baselineGate(args.baseline.map(loadJob), undefined, { ...options, schlubFrom: args.schlubFrom.map(loadJob) });
  return candidateGate(args.candidate.map(loadJob), args.base.map(loadJob), undefined, options);
}

/** Writes gate-report.md and gate-report.json into DIR. Returns the two file names. */
export function writeGateReport(report, markdown, dir) {
  mkdirSync(dir, { recursive: true });
  writeFileSync(join(dir, "gate-report.md"), markdown);
  writeFileSync(join(dir, "gate-report.json"), JSON.stringify(report, null, 2) + "\n");
  return ["gate-report.md", "gate-report.json"];
}

// Run as a script only when invoked directly, so the functions can be imported by the tests.
if (process.argv[1] && pathToFileURL(resolve(process.argv[1])).href === import.meta.url) {
  try {
    const args = parseArgs(process.argv.slice(2));
    const report = runGate(args);
    const markdown = report.mode === "baseline" ? baselineMarkdown(report) : candidateMarkdown(report);
    const files = writeGateReport(report, markdown, args.out);
    console.log(`wrote ${files.join(" and ")} (${report.mode}, ${report.cells.length} suite and arm cells)`);
  } catch (e) {
    console.error(scrub(e.message ?? String(e)));
    process.exit(e.exitCode ?? 1);
  }
}

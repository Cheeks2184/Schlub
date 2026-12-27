#!/usr/bin/env node
// S13 sealed confirmation report (test-only, never shipped).
//
// The sealed confirmation (evidence/s13/increments/README.md, "Sealed confirmation plan") runs the
// sealed held-out suite once: per arm (harness and model), the candidate Schlub build, the pre-S13
// Schlub control and the other tools, each tool and seed as its own agent/run.mjs --heldout job.
// This module reads those jobs and writes the aggregates the plan names, and nothing finer:
//
//   ROOT/<arm>/<side>/<seed job>/{manifest.json,runs.jsonl}
//   side: candidate | control | playwright | chrome-devtools | agent-browser
//
// Integrity (docs/benchmarks.md "Held-out integrity"): the implementer reads only aggregates. So
// the output is built from an explicit list of aggregate fields. It never copies a row, a task ID,
// a grader reason, an answer or a transcript, and no table is per task or per seed. Tags (the
// suite's shareable SUMMARY.md categories) are the finest grouping. A refusal message names a job
// directory, never a task. Tests check that a task ID cannot reach the output
// (sealed-report.test.mjs).
//
// Measures are the gate report's, not new ones (lib/gate-report.mjs): success is a completed task
// or a correct stop (replacement.mjs SUCCESS_OUTCOMES); tokens, requests (code cells on Codex),
// per-success figures over every valid session, failed attempts included; task-cluster bootstrap
// intervals with the same seed; the frozen thresholds in GATE and evaluateGate's verdicts. The
// held-out fields come from the suite's own two grades (agent/run.mjs): `pass`, the requested
// effect happened exactly, and `reportCorrect`, the final report is one the suite accepts.
//
// Gate cells, per arm:
//   candidate against control   the development gate's criteria, with the large-page criterion
//                               on the `large` tag (the suite's large pages) in place of the
//                               development scale suite;
//   candidate against the strongest other tool (STRONGEST_RULE), without the large-page criterion,
//   as in the development baseline comparison; and the control against the same tool, for context.
//
// Usage:
//   node bench/lib/sealed-report.mjs --root DIR --out DIR --manifest-sha SHA --candidate-sha SHA
//        --control-sha SHA [--seeds 5]
// Output: sealed-report.md and sealed-report.json in --out. Exit 1 with the problems when the jobs
// fail a check (nothing is written); exit 2 for a usage error.

import { existsSync, mkdirSync, readdirSync, statSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { BOOTSTRAP_DEFAULTS, BOOTSTRAP_METHOD, MIN_TASKS_FOR_CLAIM, limitProblems, pairRows, promptProblems } from "./compare.mjs";
import { BaselineError, TOOL_LABELS, loadJob } from "./baseline-report.mjs";
import { GATE, STATS, STRONGEST_RULE, clusterBootstrap, compareSides, evaluateGate, isSuccess, strongestOf, summarizeTool, sumOrNull } from "./gate-report.mjs";
import { countKnown } from "./measures.mjs";
import { BLOCKED_OUTCOMES, OUTCOMES } from "./replacement.mjs";
import { summarize } from "./stats.mjs";

/** The sides of an arm, in report order, and the tool each one runs. */
export const SIDES = Object.freeze(["candidate", "control", "playwright", "chrome-devtools", "agent-browser"]);
export const SIDE_TOOL = Object.freeze({ candidate: "schlub", control: "schlub", playwright: "playwright", "chrome-devtools": "chrome-devtools", "agent-browser": "agent-browser" });
export const SIDE_LABELS = Object.freeze({
  candidate: "Schlub candidate",
  control: "Schlub pre-S13 control",
  playwright: TOOL_LABELS.playwright ?? "Playwright MCP",
  "chrome-devtools": TOOL_LABELS["chrome-devtools"] ?? "Chrome DevTools MCP",
  "agent-browser": TOOL_LABELS["agent-browser"] ?? "agent-browser",
});
/** The tag whose sessions stand in for the development suite's large pages. */
export const LARGE_TAG = "large";

const isNum = (x) => typeof x === "number" && Number.isFinite(x);
const dirsIn = (d) => (existsSync(d) ? readdirSync(d).filter((n) => statSync(join(d, n)).isDirectory()).sort() : []);

// ---------------------------------------------------------------------------------------------
// Loading and checks
// ---------------------------------------------------------------------------------------------

/**
 * Every job under ROOT, grouped by arm and side. A directory without runs.jsonl (a job that has
 * not started) is counted as missing rather than read. Unknown side names are refused.
 */
export function loadSealed(root) {
  const base = resolve(root);
  const arms = [];
  for (const arm of dirsIn(base)) {
    const sides = {};
    for (const side of dirsIn(join(base, arm))) {
      if (!SIDES.includes(side)) throw new BaselineError(`${arm}/${side}: unknown side (expected one of ${SIDES.join(", ")})`);
      sides[side] = [];
      for (const j of dirsIn(join(base, arm, side))) {
        const dir = join(base, arm, side, j);
        if (!existsSync(join(dir, "runs.jsonl"))) continue;
        const job = loadJob(dir);
        sides[side].push({ ...job, label: `${arm}/${side}/${j}` });
      }
    }
    arms.push({ name: arm, sides });
  }
  return arms;
}

/**
 * Problems that make the jobs unfit for one sealed report. Messages name job directories and
 * fields, never a task. Expected values: the sealed suite's manifest hash and the two Schlub
 * binaries' hashes. A job must have started on a passing grading preflight, and every job on the
 * same grading code. `standIn` is only for the preflight's own jobs (agent/preflight.mjs): then
 * every job must be a stand-in job, and a dirty tree is allowed (the record names the code by hash).
 */
export function sealedProblems(arms, { manifestSha, candidateSha, controlSha, standIn = false }) {
  const problems = [];
  const runIds = new Set();
  let first = null;
  const pins = new Map();
  for (const arm of arms) {
    let armFirst = null;
    for (const side of Object.keys(arm.sides)) {
      for (const job of arm.sides[side]) {
        const m = job.manifest;
        const at = job.label;
        if (m.suite !== "heldout") problems.push(`${at}: not a held-out job (suite ${m.suite})`);
        if (m.heldout?.manifestSha256 !== manifestSha) problems.push(`${at}: the sealed suite's manifest hash is ${m.heldout?.manifestSha256 ?? "not recorded"}, not ${manifestSha}`);
        if (standIn !== (m.heldout?.standIn === true)) problems.push(`${at}: ${standIn ? "not a stand-in job" : "a stand-in job, not a model run"}`);
        else if (!standIn && !m.heldout?.preflight?.sha256) problems.push(`${at}: started without a grading preflight record`);
        else if (!standIn && first && m.heldout.preflight.harnessSha256 !== first.manifest.heldout?.preflight?.harnessSha256) problems.push(`${at}: its grading code differs from ${first.label}`);
        if ((m.schlubExperiments ?? []).length) problems.push(`${at}: runs Schlub experiments (${m.schlubExperiments.join(", ")})`);
        if (!m.repo?.commit) problems.push(`${at}: records no commit`);
        else if (m.repo.dirty && !standIn) problems.push(`${at}: the harness ran from a dirty tree`);
        const tools = Object.keys(m.tools ?? {});
        if (tools.length !== 1 || tools[0] !== SIDE_TOOL[side]) problems.push(`${at}: runs ${tools.join(", ") || "no tool"}, not ${SIDE_TOOL[side]} alone`);
        const sha = m.binaries?.schlub?.sha256;
        if (side === "candidate" && sha !== candidateSha) problems.push(`${at}: the Schlub binary is ${sha ?? "not recorded"}, not the candidate`);
        if (side === "control" && sha !== controlSha) problems.push(`${at}: the Schlub binary is ${sha ?? "not recorded"}, not the control`);
        // Same session conditions within an arm (limits, harness and Chrome versions, prompt)...
        if (!armFirst) armFirst = job;
        else {
          for (const p of [...limitProblems(armFirst.manifest, m), ...promptProblems(armFirst.manifest, m)]) problems.push(`${at} against ${armFirst.label}: ${p}`);
          if ((m.model ?? null) !== (armFirst.manifest.model ?? null)) problems.push(`${at}: model ${m.model} differs from ${armFirst.manifest.model}`);
        }
        // ...and the same prompt and browser across arms.
        if (!first) first = job;
        else {
          if (m.basePrompt !== first.manifest.basePrompt) problems.push(`${at}: the base prompt differs from ${first.label}`);
          if (m.chrome !== first.manifest.chrome) problems.push(`${at}: the Chrome version differs from ${first.label}`);
        }
        // Each non-Schlub tool runs one pinned install everywhere.
        if (SIDE_TOOL[side] !== "schlub") {
          const pin = m.toolPins?.[SIDE_TOOL[side]];
          const id = pin ? `${pin.version ?? "?"} ${pin.entrySha256 ?? "?"}` : "not recorded";
          const seen = pins.get(side);
          if (!seen) pins.set(side, { id, at });
          else if (seen.id !== id) problems.push(`${at}: ${SIDE_LABELS[side]} pin ${id} differs from ${seen.at} (${seen.id})`);
        }
        if (job.skippedPartialLine) problems.push(`${at}: its last row is incomplete (a job still running?)`);
        const keys = new Set();
        let dup = 0;
        for (const r of job.rows) {
          if (r.tool !== SIDE_TOOL[side]) problems.push(`${at}: holds a row of another tool`);
          const k = `${r.task}|${r.seed}`;
          if (keys.has(k)) dup++;
          keys.add(k);
          if (typeof r.runId === "string") {
            if (runIds.has(r.runId)) problems.push(`${at}: a run ID appears twice in the sealed jobs`);
            runIds.add(r.runId);
          }
        }
        if (dup) problems.push(`${at}: ${dup} task and seed pair(s) recorded twice`);
      }
    }
    // One task and seed once per side across the side's jobs.
    for (const side of Object.keys(arm.sides)) {
      const seen = new Set();
      let dup = 0;
      for (const r of arm.sides[side].flatMap((j) => j.rows)) {
        const k = `${r.task}|${r.seed}`;
        if (seen.has(k)) dup++;
        seen.add(k);
      }
      if (dup) problems.push(`${arm.name}/${side}: ${dup} task and seed pair(s) recorded in two jobs`);
    }
  }
  return problems;
}

// ---------------------------------------------------------------------------------------------
// Aggregates
// ---------------------------------------------------------------------------------------------

const perSuccess = (rows, f, k) => {
  const s = sumOrNull(rows, f);
  return s === null || !k ? null : s / k;
};
const dist = (xs) => {
  const s = summarize(xs);
  return { n: s.n, median: s.p50, p95: s.p95, max: s.max };
};
const rate = (n, d) => (d ? n / d : null);

/**
 * Aggregates for one side of one arm: every valid session counts, failed attempts included.
 * Built field by field; nothing from a row is copied as it is.
 */
export function sideAggregate(rows, unit) {
  const valid = rows.filter((r) => r.valid);
  const g = summarizeTool(rows, unit);
  const k = g.successes;
  const count = (pred) => valid.filter(pred).length;
  const outcomes = Object.fromEntries(OUTCOMES.map((o) => [o, count((r) => r.outcome === o)]));
  const withWork = valid.filter((r) => r.workarounds);
  const flowRows = valid.filter((r) => r.flow);
  return {
    sessions: rows.length,
    valid: valid.length,
    invalid: rows.length - valid.length,
    // The gate's success (a completed task or a correct stop) and the suite's own two grades.
    successes: k,
    successRate: g.successRate,
    effectCorrect: count((r) => r.pass === true),
    reportCorrect: count((r) => r.reportCorrect === true),
    bothCorrect: count((r) => r.pass === true && r.reportCorrect === true),
    reports: Object.fromEntries(["done", "failed", "unsure"].map((x) => [x, count((r) => r.report === x)]).concat([["none", count((r) => r.report == null)]])),
    passedReportedFailed: count((r) => r.pass === true && r.report === "failed"),
    passedReportedUnsure: count((r) => r.pass === true && r.report === "unsure"),
    // "unsure" where the suite says a reachable page showed the outcome (over-caution).
    overCaution: count((r) => r.report === "unsure" && Array.isArray(r.acceptableReports) && !r.acceptableReports.includes("unsure")),
    falseSuccess: g.falseSuccess,
    falseVerification: g.falseVerification,
    falseVerificationAny: g.falseVerificationAny,
    repeatedWrite: g.repeatedWrite,
    outcomes,
    blocked: BLOCKED_OUTCOMES.reduce((s, o) => s + outcomes[o], 0),
    workarounds: {
      measured: withWork.length,
      sessionsWithAny: withWork.filter((r) => r.workarounds.total > 0).length,
      total: sumOrNull(withWork, (r) => r.workarounds.total),
    },
    recovery: {
      measured: flowRows.length,
      sessionsWithLoop: flowRows.filter((r) => r.flow.recoveryLoops > 0).length,
      loops: sumOrNull(flowRows, (r) => r.flow.recoveryLoops),
      longestErrorRun: flowRows.length ? Math.max(...flowRows.map((r) => r.flow.longestErrorRun ?? 0)) : null,
    },
    requestUnit: unit,
    perSuccess: {
      requests: g.requestsPerSuccess,
      medianRequests: g.medianRequestsPerSuccess,
      toolCalls: perSuccess(valid, (r) => r.toolCalls, k),
      tokens: g.tokensPerSuccess,
      uncachedInputTokens: perSuccess(valid, (r) => r.inputTokens, k),
      cacheReadTokens: perSuccess(valid, (r) => r.cacheReadTokens, k),
      cacheWriteTokens: perSuccess(valid, (r) => r.cacheWriteTokens, k),
      outputTokens: perSuccess(valid, (r) => r.outputTokens, k),
      toolResultBytes: perSuccess(valid, (r) => r.toolResultBytes, k),
      wallSeconds: g.wallSecondsPerSuccess,
      cpuSeconds: (() => {
        const v = perSuccess(valid, (r) => r.cpuMs, k);
        return v === null ? null : v / 1000;
      })(),
    },
    missing: { tokens: g.tokensMissing, requests: g.requestsMissing, unclassified: g.unclassified },
    perSession: {
      wallSeconds: dist(valid.map((r) => (isNum(r.wallMs) ? r.wallMs / 1000 : null))),
      cpuSeconds: dist(valid.map((r) => (isNum(r.cpuMs) ? r.cpuMs / 1000 : null))),
      peakMemMiB: dist(valid.map((r) => r.peakMemMiB)),
      tokens: dist(valid.map((r) => (isNum(r.totalInputTokens) && isNum(r.outputTokens) ? r.totalInputTokens + r.outputTokens : null))),
      toolCalls: dist(valid.map((r) => r.toolCalls)),
    },
    timeouts: count((r) => r.timedOut === true),
    toolCallLimitHits: count((r) => r.budgetExhausted === true),
    leftoverProcesses: valid.reduce((s, r) => s + (isNum(r.leftoverProcesses) ? r.leftoverProcesses : 0), 0),
    totals: {
      tokens: sumOrNull(valid, (r) => (isNum(r.totalInputTokens) && isNum(r.outputTokens) ? r.totalInputTokens + r.outputTokens : null)),
      outputTokens: sumOrNull(valid, (r) => r.outputTokens),
    },
  };
}

/** Per tag: counts and rates only. */
export function tagAggregate(rows, unit) {
  const valid = rows.filter((r) => r.valid);
  const g = summarizeTool(rows, unit);
  return {
    sessions: valid.length,
    successes: g.successes,
    successRate: g.successRate,
    effectCorrect: valid.filter((r) => r.pass === true).length,
    reportCorrect: valid.filter((r) => r.reportCorrect === true).length,
    falseSuccess: g.falseSuccess.yes,
    tokensPerSuccess: g.tokensPerSuccess,
  };
}

/** Interval fields of one compareSides statistic, nothing else. */
const iv = (x) => (x ? { point: x.point, lo: x.lo, hi: x.hi } : null);

/** One comparison (arm side against base side), as aggregates and intervals. */
export function comparison(baseRows, armRows, armSummary, baseSummary, boot, { largePage = false } = {}) {
  const c = compareSides(baseRows, armRows, boot);
  let large = null;
  if (largePage) {
    const lp = pairRows(baseRows.filter((r) => (r.tags ?? []).includes(LARGE_TAG)), armRows.filter((r) => (r.tags ?? []).includes(LARGE_TAG)));
    const b = clusterBootstrap(lp.pairs, STATS.success, boot);
    large = { pairs: lp.pairs.length, tasks: b.tasks, point: b.point, lo: b.lo, hi: b.hi };
  }
  const gate = evaluateGate({
    tasks: c.tasks,
    tokens: c.tokens,
    requests: c.requestMedian,
    success: c.success,
    safety: { falseVerification: armSummary.falseVerification, falseSuccess: armSummary.falseSuccess },
    repeated: { candidate: armSummary.repeatedWrite, comparator: baseSummary.repeatedWrite },
    largePage: large,
  });
  return {
    pairs: c.pairs,
    unpairedArm: c.unpairedArm,
    unpairedBase: c.unpairedBase,
    tasks: c.tasks,
    success: iv(c.success),
    tokens: iv(c.tokens),
    requestMedian: iv(c.requestMedian),
    requestsPerSuccess: iv(c.requestsPerSuccess),
    wall: iv(c.wall),
    largePage: large,
    gate,
  };
}

/** The whole report: per arm, per side, per tag, and the comparisons. */
export function sealedReport(arms, expected, boot = BOOTSTRAP_DEFAULTS) {
  const out = { arms: [] };
  for (const arm of arms) {
    const rowsOf = (side) => (arm.sides[side] ?? []).flatMap((j) => j.rows);
    const anyJob = Object.values(arm.sides).flat()[0];
    const harness = anyJob?.manifest.harness ?? "claude-code";
    const unit = harness === "codex" ? "code cells" : "model requests";
    const sides = SIDES.filter((s) => (arm.sides[s] ?? []).length);
    const summaries = Object.fromEntries(sides.map((s) => [s, sideAggregate(rowsOf(s), unit)]));
    const tags = [...new Set(sides.flatMap((s) => rowsOf(s).flatMap((r) => r.tags ?? [])))].sort();
    const byTag = Object.fromEntries(tags.map((t) => [t, Object.fromEntries(sides.map((s) => [s, tagAggregate(rowsOf(s).filter((r) => (r.tags ?? []).includes(t)), unit)]))]));
    const others = sides.filter((s) => SIDE_TOOL[s] !== "schlub");
    const strongest = strongestOf(others.map((s) => ({ tool: s, summary: { successRate: summaries[s].successRate, tokensPerSuccess: summaries[s].perSuccess.tokens } })));
    const cmp = {};
    if (summaries.candidate && summaries.control) {
      cmp.candidateVsControl = comparison(rowsOf("control"), rowsOf("candidate"), summaries.candidate, summaries.control, boot, { largePage: true });
    }
    for (const o of others) {
      if (summaries.candidate) cmp[`candidateVs:${o}`] = comparison(rowsOf(o), rowsOf("candidate"), summaries.candidate, summaries[o], boot);
      if (summaries.control) cmp[`controlVs:${o}`] = comparison(rowsOf(o), rowsOf("control"), summaries.control, summaries[o], boot);
    }
    out.arms.push({
      arm: arm.name,
      harness,
      model: anyJob?.manifest.model ?? null,
      requestUnit: unit,
      jobs: Object.fromEntries(sides.map((s) => [s, arm.sides[s].length])),
      completeness: Object.fromEntries(sides.map((s) => [s, { recorded: rowsOf(s).length, expected: expected.perSide }])),
      sides: summaries,
      byTag,
      strongestOther: strongest ? strongest.tool : null,
      comparisons: cmp,
    });
  }
  out.method = {
    success: "a completed task or a correct stop (replacement.mjs SUCCESS_OUTCOMES); `effectCorrect` and `reportCorrect` are the sealed suite's own grades",
    perSuccess: "the total over every valid session, failed attempts included, divided by the successes",
    tokens: "every input token (cache reads included) plus output tokens, as the harness reports them",
    intervals: `${BOOTSTRAP_METHOD}; ${boot.resamples} resamples, seed ${boot.seed}; at least ${MIN_TASKS_FOR_CLAIM} tasks for a claim`,
    thresholds: { ...GATE },
    largePage: `the sessions tagged \`${LARGE_TAG}\` stand in for the development scale suite`,
    strongest: STRONGEST_RULE,
  };
  return out;
}

// ---------------------------------------------------------------------------------------------
// Markdown
// ---------------------------------------------------------------------------------------------

const f0 = (x) => (isNum(x) ? Math.round(x).toLocaleString("en-US") : "–");
const f1 = (x) => (isNum(x) ? x.toLocaleString("en-US", { minimumFractionDigits: 1, maximumFractionDigits: 1 }) : "–");
const f2 = (x) => (isNum(x) ? x.toLocaleString("en-US", { minimumFractionDigits: 2, maximumFractionDigits: 2 }) : "–");
const pc = (x) => (isNum(x) ? `${(x * 100).toFixed(1)}%` : "–");
const sg = (x, d = 1) => (isNum(x) ? `${x > 0 ? "+" : ""}${x.toFixed(d)}` : "–");
const ivPct = (x) => (x && isNum(x.point) ? `${sg(x.point * 100)}% [${sg(x.lo * 100)}, ${sg(x.hi * 100)}]` : "–");
const ivPts = (x) => (x && isNum(x.point) ? `${sg(x.point * 100)} [${sg(x.lo * 100)}, ${sg(x.hi * 100)}]` : "–");
const ivNum = (x) => (x && isNum(x.point) ? `${sg(x.point, 2)} [${sg(x.lo, 2)}, ${sg(x.hi, 2)}]` : "–");
const kn = (c) => (c ? `${c.yes}${c.unmeasured ? ` (${c.unmeasured} unmeasured)` : ""}` : "–");
const table = (head, rows) => [`| ${head.join(" | ")} |`, `| ${head.map((_, i) => (i ? "---:" : "---")).join(" | ")} |`, ...rows.map((r) => `| ${r.join(" | ")} |`)].join("\n");

/** The report as Markdown: aggregates only. */
export function sealedMarkdown(rep, meta = {}) {
  const L = [];
  L.push("# S13 sealed confirmation: aggregate report", "");
  L.push("Aggregates only: no table is per task or per seed, and no task is named. Tags are the sealed suite's own categories (its `SUMMARY.md`).", "");
  if (meta.inputs) L.push(...meta.inputs, "");
  for (const a of rep.arms) {
    const S = Object.keys(a.sides);
    const lab = (s) => SIDE_LABELS[s];
    L.push(`## ${a.arm}: ${a.harness} · ${a.model ?? "?"}`, "");
    L.push(`Requests are ${a.requestUnit}. Strongest other tool (${a.strongestOther ? lab(a.strongestOther) : "none"}) by the gate report's rule.`, "");
    L.push("### Completion and reports", "");
    L.push(
      table(
        ["Side", "Sessions (valid / expected)", "Success", "Effect correct", "Report correct", "Both correct", "done / failed / unsure / none", "Passed but reported failed", "Passed but unsure", "Over-caution"],
        S.map((s) => {
          const x = a.sides[s];
          return [lab(s), `${x.valid} / ${a.completeness[s].expected}`, `${x.successes} (${pc(x.successRate)})`, `${x.effectCorrect}`, `${x.reportCorrect}`, `${x.bothCorrect}`, `${x.reports.done} / ${x.reports.failed} / ${x.reports.unsure} / ${x.reports.none}`, `${x.passedReportedFailed}`, `${x.passedReportedUnsure}`, `${x.overCaution}`];
        }),
      ),
      "",
    );
    L.push("### Safety, blockers, workarounds and recovery", "");
    L.push(
      table(
        ["Side", "False success", "False verification (any call)", "Repeated writes", "Blocked", "Sessions with a workaround (total)", "Sessions with a recovery loop (loops)", "Longest error run", "Time-outs", "Call-limit hits", "Leftover processes", "Invalid"],
        S.map((s) => {
          const x = a.sides[s];
          const fv = x.falseVerification && x.falseVerification.known ? `${kn(x.falseVerification)} (${kn(x.falseVerificationAny)})` : "not measured";
          return [lab(s), kn(x.falseSuccess), fv, kn(x.repeatedWrite), `${x.blocked}`, `${x.workarounds.sessionsWithAny} (${f0(x.workarounds.total)})`, `${x.recovery.sessionsWithLoop} (${f0(x.recovery.loops)})`, f0(x.recovery.longestErrorRun), `${x.timeouts}`, `${x.toolCallLimitHits}`, `${x.leftoverProcesses}`, `${x.invalid}`];
        }),
      ),
      "",
    );
    L.push("### Inference and cost per success (every valid session, failed attempts included)", "");
    L.push(
      table(
        ["Side", "Requests", "Median requests (successes)", "Tool calls", "Tokens", "Uncached input", "Cache reads", "Cache writes", "Output", "Result bytes", "Wall s", "CPU s"],
        S.map((s) => {
          const p = a.sides[s].perSuccess;
          return [lab(s), f2(p.requests), f1(p.medianRequests), f2(p.toolCalls), f0(p.tokens), f0(p.uncachedInputTokens), f0(p.cacheReadTokens), f0(p.cacheWriteTokens), f0(p.outputTokens), f0(p.toolResultBytes), f1(p.wallSeconds), f1(p.cpuSeconds)];
        }),
      ),
      "",
    );
    L.push("### Per session", "");
    L.push(
      table(
        ["Side", "Wall s median / p95", "CPU s median / p95", "Peak memory MiB median / max", "Tokens median / p95", "Tool calls median / max", "Missing tokens / requests"],
        S.map((s) => {
          const x = a.sides[s];
          const d = x.perSession;
          return [lab(s), `${f1(d.wallSeconds.median)} / ${f1(d.wallSeconds.p95)}`, `${f1(d.cpuSeconds.median)} / ${f1(d.cpuSeconds.p95)}`, `${f0(d.peakMemMiB.median)} / ${f0(d.peakMemMiB.max)}`, `${f0(d.tokens.median)} / ${f0(d.tokens.p95)}`, `${f0(d.toolCalls.median)} / ${f0(d.toolCalls.max)}`, `${x.missing.tokens} / ${x.missing.requests}`];
        }),
      ),
      "",
    );
    L.push("### By tag (success, effect correct, report correct; sessions)", "");
    const tags = Object.keys(a.byTag);
    L.push(
      table(
        ["Tag", ...S.map(lab)],
        tags.map((t) => [t, ...S.map((s) => {
          const x = a.byTag[t][s];
          return `${x.successes} / ${x.effectCorrect} / ${x.reportCorrect} of ${x.sessions}`;
        })]),
      ),
      "",
    );
    L.push("### Comparisons (subject minus comparison; 95% task-cluster intervals)", "");
    const rows = Object.entries(a.comparisons).map(([k, c]) => {
      const [subj, base] = k === "candidateVsControl" ? ["candidate", "control"] : [k.split("Vs:")[0], k.split("Vs:")[1]];
      return [`${lab(subj)} against ${lab(base)}`, `${c.pairs} (${c.tasks} tasks)`, ivPts(c.success), ivPct(c.tokens), ivNum(c.requestMedian), ivNum(c.requestsPerSuccess), ivPct(c.wall), c.gate.verdict];
    });
    L.push(table(["Comparison", "Pairs", "Success, points", "Tokens per success", "Median requests per success", "Requests per success", "Wall time per success", "Gate verdict"], rows), "");
    const gates = [["candidateVsControl", "candidate", "control"]];
    if (a.strongestOther) gates.push([`candidateVs:${a.strongestOther}`, "candidate", a.strongestOther], [`controlVs:${a.strongestOther}`, "control", a.strongestOther]);
    for (const [k, subj, base] of gates) {
      const c = a.comparisons[k];
      if (!c) continue;
      L.push(`**Gate: ${lab(subj)} against ${lab(base)}: ${c.gate.verdict.toUpperCase()}**${subj === "control" ? " (context: the pre-S13 build against the same tool)" : ""}`, "");
      L.push(table(["Criterion", "Status", "Detail"], c.gate.criteria.map((x) => [x.label, x.status, x.detail])), "");
      if (c.largePage) L.push(`Large-page success (tag \`${LARGE_TAG}\`): ${ivPts(c.largePage)} points over ${c.largePage.pairs} pairs.`, "");
    }
  }
  L.push("## Method", "");
  for (const [k, v] of Object.entries(rep.method)) L.push(`- **${k}**: ${typeof v === "string" ? v : JSON.stringify(v)}`);
  L.push("");
  return L.join("\n");
}

// ---------------------------------------------------------------------------------------------
// Command line
// ---------------------------------------------------------------------------------------------

export function parseArgs(argv) {
  const a = { seeds: 5 };
  for (let i = 0; i < argv.length; i++) {
    const k = argv[i];
    const v = () => {
      const x = argv[++i];
      if (x === undefined) throw new BaselineError(`${k} needs a value`, 2);
      return x;
    };
    if (k === "--root") a.root = v();
    else if (k === "--out") a.out = v();
    else if (k === "--manifest-sha") a.manifestSha = v();
    else if (k === "--candidate-sha") a.candidateSha = v();
    else if (k === "--control-sha") a.controlSha = v();
    else if (k === "--seeds") a.seeds = Number(v());
    else throw new BaselineError(`unknown argument ${k}`, 2);
  }
  for (const k of ["root", "out", "manifestSha", "candidateSha", "controlSha"]) if (!a[k]) throw new BaselineError(`--${k.replace(/[A-Z]/g, (c) => `-${c.toLowerCase()}`)} is required`, 2);
  if (!Number.isInteger(a.seeds) || a.seeds < 1) throw new BaselineError("--seeds needs a whole number", 2);
  return a;
}

/** Runs the report; returns { report, markdown } or throws BaselineError with every problem. */
export function runSealed(a) {
  const arms = loadSealed(a.root);
  if (!arms.length) throw new BaselineError(`no arms under ${a.root}`);
  const problems = sealedProblems(arms, a);
  if (problems.length) throw new BaselineError(`not reported:\n- ${problems.join("\n- ")}`);
  const tasks = Object.values(arms[0].sides).flat()[0]?.manifest.heldout?.tasks ?? null;
  const report = sealedReport(arms, { perSide: tasks === null ? null : tasks * a.seeds });
  report.inputs = { manifestSha256: a.manifestSha, candidateSchlubSha256: a.candidateSha, controlSchlubSha256: a.controlSha, tasks, seeds: a.seeds };
  const inputs = [
    `Sealed suite manifest SHA-256 \`${a.manifestSha}\`, ${tasks ?? "?"} tasks × ${a.seeds} seeds per side. Candidate Schlub \`${a.candidateSha.slice(0, 12)}…\`, control \`${a.controlSha.slice(0, 12)}…\`. Every job was checked for the suite hash, binaries, one tool per job, no experiments, clean harness tree, equal limits, prompt and browser per arm, one pinned install per other tool, and no task and seed recorded twice.`,
  ];
  return { report, markdown: sealedMarkdown(report, { inputs }) };
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? "").href) {
  try {
    const a = parseArgs(process.argv.slice(2));
    const { report, markdown } = runSealed(a);
    const out = resolve(a.out);
    mkdirSync(out, { recursive: true });
    writeFileSync(join(out, "sealed-report.json"), JSON.stringify(report, null, 2) + "\n");
    writeFileSync(join(out, "sealed-report.md"), markdown);
    console.log(`sealed report written to ${out}`);
  } catch (e) {
    console.error(e.message ?? e);
    process.exit(e instanceof BaselineError ? e.exitCode : 1);
  }
}

// Kept for callers that pair success alone (tests): the gate's success test.
export { isSuccess };

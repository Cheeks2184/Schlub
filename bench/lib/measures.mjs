// Recovery measures for both benchmark layers (test-only, never shipped).
//
// Pure functions shared by the controller runner (controller/run.mjs), the agent
// runner (agent/run.mjs through lib/transcript.mjs) and both report generators
// (lib/report.mjs, lib/agent-report.mjs). They implement the S4a recovery measures in
// docs/benchmarks.md ("S4a recovery measurements").
//
// Every measure is a boolean or a number, or null with a reason. Null means the measure
// cannot be derived from what was recorded. It is never counted as 0 or false, and the
// summaries count null rows as "unmeasured".
//
//   passedButReportedFailed  graded pass, but the final report (agent) or the last tool
//                            result (controller) said failure. Null when no final report exists.
//   repeatedWrite            the ledger holds more entries than the grader expects, or an exact
//                            [action, item] pair occurs twice. The grader still decides pass;
//                            this only says the write count went beyond what was expected.
//   verificationTimeouts     tool results whose error code is outcome_unknown or deadline.
//   verificationTimeoutMs    sum of those results' detail.waitedMs; the call's own elapsed time
//                            when waitedMs is absent. Null if any such result has neither.

import { summarize } from "./stats.mjs";

/** Error codes that mean "the tool could not confirm the expected effect in time". */
export const VERIFICATION_CODES = Object.freeze(["outcome_unknown", "deadline"]);

const isNum = (x) => typeof x === "number" && Number.isFinite(x);

/**
 * Parse one tool result body. Schlub returns a JSON envelope ({ok, error: {code, detail}});
 * other tools return plain text, which is reported as `envelope: false`.
 */
export function parseEnvelope(text) {
  const none = { envelope: false, ok: null, code: null, waitedMs: null };
  let v;
  try {
    v = JSON.parse(text);
  } catch {
    return none;
  }
  if (!v || typeof v !== "object" || typeof v.ok !== "boolean") return none;
  const w = v.error?.detail?.waitedMs;
  return {
    envelope: true,
    ok: v.ok,
    code: !v.ok && typeof v.error?.code === "string" ? v.error.code : null,
    waitedMs: isNum(w) ? w : null,
  };
}

/**
 * The writes a task's grader expects, from its `expectedLedger` (see tasks.mjs). Returns null
 * when the task has no such expectation or it cannot be computed (for example, missing truth).
 */
export function expectedWritesOf(task, { seed, truth }) {
  if (typeof task.expectedLedger !== "function") return null;
  try {
    const e = task.expectedLedger({ seed, truth });
    return Array.isArray(e) ? e : null;
  } catch {
    return null;
  }
}

/** { value, reason }: whether the ledger holds more entries than expected, or repeats an exact pair. */
export function repeatedWriteOf(ledger, expected) {
  if (!Array.isArray(ledger)) return { value: null, reason: "the ledger was not read (harness error before grading)" };
  if (!Array.isArray(expected)) return { value: null, reason: "the expected writes are not available for this task" };
  const seen = new Set();
  let duplicate = false;
  for (const entry of ledger) {
    const k = JSON.stringify(entry);
    if (seen.has(k)) duplicate = true;
    seen.add(k);
  }
  return { value: ledger.length > expected.length || duplicate, reason: null };
}

/**
 * { value, reason }: the run was graded as a pass but its final report said failure.
 * `finalFailed` is true (failure reported), false (not reported as failure) or null (no final report).
 */
export function passedButReportedFailedOf(pass, finalFailed) {
  if (!pass) return { value: false, reason: null };
  if (finalFailed !== true && finalFailed !== false) return { value: null, reason: "no final report or tool result was recorded" };
  return { value: finalFailed, reason: null };
}

/**
 * Counts verification timeouts from tool results ({code, waitedMs, ms}, in call order).
 * Tools that do not return Schlub envelopes get null for both measures, with the reason.
 */
export function verificationOf(results, { structured, unstructuredReason }) {
  if (!structured) {
    return { timeouts: { value: null, reason: unstructuredReason }, ms: { value: null, reason: unstructuredReason } };
  }
  const hits = results.filter((r) => VERIFICATION_CODES.includes(r.code));
  let total = 0;
  let missing = false;
  for (const h of hits) {
    if (isNum(h.waitedMs)) total += h.waitedMs;
    else if (isNum(h.ms)) total += h.ms;
    else missing = true;
  }
  return {
    timeouts: { value: hits.length, reason: null },
    ms: missing
      ? { value: null, reason: "a timeout result has neither detail.waitedMs nor a recorded call duration" }
      : { value: total, reason: null },
  };
}

/**
 * All recovery fields for one run. `finalFailed` follows passedButReportedFailedOf. `results`
 * follows verificationOf. Returns the row fields plus `unmeasured` (measure name -> reason).
 */
export function recoveryFields({ pass, ledger, expected, finalFailed, results, structured, unstructuredReason }) {
  const pbf = passedButReportedFailedOf(pass, finalFailed);
  const rw = repeatedWriteOf(ledger, expected);
  const v = verificationOf(results ?? [], { structured, unstructuredReason });
  const unmeasured = {};
  if (pbf.reason) unmeasured.passedButReportedFailed = pbf.reason;
  if (rw.reason) unmeasured.repeatedWrite = rw.reason;
  if (v.timeouts.reason) unmeasured.verificationTimeouts = v.timeouts.reason;
  if (v.ms.reason) unmeasured.verificationTimeoutMs = v.ms.reason;
  return {
    passedButReportedFailed: pbf.value,
    repeatedWrite: rw.value,
    verificationTimeouts: v.timeouts.value,
    verificationTimeoutMs: v.ms.value,
    unmeasured,
  };
}

/**
 * Grades one controller run. The server-side grade (`serverPass`) comes only from the ledger,
 * truth and answer, and is computed even when the driver failed: a write can reach the server
 * while the tool's last answer is an error, which is the case passedButReportedFailed exists
 * to count (PR #8 review). The run's `pass` also requires the driver to have finished, so the
 * headline totals keep their meaning; the recovery measures use `serverPass`.
 */
export function gradeControllerRun({ task, seed, ledger, answer, truth, driverError }) {
  const serverGrade = task.grade({ seed, ledger, answer, truth });
  const grade = driverError ? { pass: false, reason: `driver error: ${driverError}` } : serverGrade;
  return { grade, pass: !!grade.pass && !driverError, serverPass: !!serverGrade.pass };
}

/** Converts a controller Recorder callLog into verification input: [name, status, bytes, ms, code, waitedMs]. */
export function resultsFromCallLog(callLog) {
  return callLog.map(([, , , ms, code = null, waitedMs = null]) => ({ code, waitedMs, ms }));
}

/** Whether the final controller tool result failed: true, false, or null when no call was made. */
export function finalCallFailed(callLog) {
  const last = callLog.at(-1);
  return last ? last[1] !== "ok" : null;
}

/** Counts boolean measure values over rows: { yes, known, unmeasured }. */
export function countKnown(values) {
  let yes = 0;
  let known = 0;
  for (const v of values) {
    if (typeof v === "boolean") {
      known += 1;
      if (v) yes += 1;
    }
  }
  return { yes, known, unmeasured: values.length - known };
}

/** Recovery summary for a group of headline rows (one tool, or one cell). */
export function recoverySummary(rows) {
  const vt = rows.map((r) => r.verificationTimeouts).filter(isNum);
  const vm = rows.map((r) => r.verificationTimeoutMs).filter(isNum);
  return {
    n: rows.length,
    passedButReportedFailed: countKnown(rows.map((r) => r.passedButReportedFailed)),
    repeatedWrite: countKnown(rows.map((r) => r.repeatedWrite)),
    verificationTimeouts: {
      total: vt.reduce((s, x) => s + x, 0),
      runsWithTimeouts: vt.filter((x) => x > 0).length,
      known: vt.length,
      unmeasured: rows.length - vt.length,
    },
    verificationTimeoutMs: {
      total: vm.reduce((s, x) => s + x, 0),
      perRun: summarize(vm),
      known: vm.length,
      unmeasured: rows.length - vm.length,
    },
  };
}

/** "3/5" for a count, with the unmeasured rows named when there are any. */
export function fmtCount(c) {
  const base = c.known ? `${c.yes}/${c.known}` : "n/a";
  return c.unmeasured ? `${base} (${c.unmeasured} unmeasured)` : base;
}

/** "total (runs with one)" for verification timeouts. */
export function fmtTimeouts(t) {
  const base = t.known ? `${t.total} (${t.runsWithTimeouts} runs)` : "n/a";
  return t.unmeasured ? `${base}, ${t.unmeasured} unmeasured` : base;
}

/** Timeout time as a total, with unmeasured rows named. */
export function fmtTimeoutMs(t) {
  const base = t.known ? `${Math.round(t.total).toLocaleString("en-US")}` : "n/a";
  return t.unmeasured ? `${base} (${t.unmeasured} unmeasured)` : base;
}

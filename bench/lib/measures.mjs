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
//
// The write-delta measures (writingActs, deltasDelivered, observeAfterWrite) are a separate
// group at the end of this file. They are Schlub-only and come from the agent transcript.

import { summarize } from "./stats.mjs";

/** Error codes that mean "the tool could not confirm the expected effect in time". */
export const VERIFICATION_CODES = Object.freeze(["outcome_unknown", "deadline"]);

const isNum = (x) => typeof x === "number" && Number.isFinite(x);

/**
 * Parse one tool result body. Schlub returns a JSON envelope ({ok, error: {code, detail}});
 * other tools return plain text, which is reported as `envelope: false`.
 */
export function parseEnvelope(text) {
  const none = { envelope: false, ok: null, code: null, waitedMs: null, effect: null };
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
    // `verified` means the tool checked an expectation after its input (docs/interface.md).
    effect: typeof v.effect === "string" ? v.effect : null,
  };
}

/**
 * Act kinds that only prepare a form: they change a field's own state, focus or scroll
 * position. A verified answer to one of them says the field reads back as intended, not
 * that the task's write reached the server (PR #9 review).
 */
export const PREPARATION_KINDS = Object.freeze(["fill", "type", "clear", "focus", "hover", "scroll", "check", "select"]);

/**
 * The role of one call, from its tool name and arguments: "commit" for an act that can
 * submit (any kind outside PREPARATION_KINDS, such as click or key) or a batch with such an
 * act step; "prep" for any other act or batch (fills, navigation-only batches); null for
 * other tools or when the arguments are unknown. `tool` is the MCP tool name as the caller
 * saw it (schlub_act, or mcp__browser__schlub_act in a transcript).
 */
export function callRoleOf(tool, args) {
  if (typeof tool !== "string" || !args || typeof args !== "object") return null;
  const commits = (a) => !!a && typeof a === "object" && typeof a.kind === "string" && !PREPARATION_KINDS.includes(a.kind);
  if (/(^|_)act$/.test(tool)) return commits(args) ? "commit" : "prep";
  if (/(^|_)batch$/.test(tool)) {
    const steps = Array.isArray(args.steps) ? args.steps : [];
    return steps.some((s) => s && s.op === "act" && commits(s.args)) ? "commit" : "prep";
  }
  return null;
}

const ACT_OR_BATCH = /(^|_)(act|batch)$/;

/**
 * Whether a tool result is a verification claim about a write: a committing act or batch
 * (callRoleOf) that answered `effect: "verified"`. A verified navigation or fill is not.
 */
export function isWriteVerification(r) {
  return r.effect === "verified" && r.role === "commit";
}

/** Multiset containment: every expected [action, item] pair occurs in the ledger at least as often. */
function containsAll(ledger, expected) {
  const counts = new Map();
  for (const e of ledger) counts.set(JSON.stringify(e), (counts.get(JSON.stringify(e)) ?? 0) + 1);
  for (const e of expected) {
    const k = JSON.stringify(e);
    const n = counts.get(k) ?? 0;
    if (n === 0) return false;
    counts.set(k, n - 1);
  }
  return true;
}

/**
 * { value, any, reason }: false verification, the failure S3's T8 showed, while the ledger
 * lacks a write the grader expects.
 *
 *   value  the run's last committing call (callRoleOf) answered `verified`: the tool's final
 *          word on the submitting action claimed an effect the server never recorded.
 *   any    upper bound: any committing call answered `verified`. It also counts a verified
 *          preparatory click (opening a form) in a run that later failed to submit, so it can
 *          overcount; `value` can undercount a false claim the agent later retried. Both are
 *          reported so the safety measure is bounded on both sides.
 *
 * A wrong extra write with the right one present is a repeated write, not this. Tasks that
 * expect no write cannot be falsely verified. Tools without envelopes are unmeasured, and so
 * are act and batch results recorded before call roles were logged.
 */
export function falseVerificationOf(results, ledger, expected, { structured, unstructuredReason }) {
  const none = (reason) => ({ value: null, any: null, reason });
  if (!structured) return none(unstructuredReason);
  if (!Array.isArray(ledger)) return none("the ledger was not read (harness error before grading)");
  if (!Array.isArray(expected)) return none("the expected writes are not available for this task");
  const rs = results ?? [];
  if (rs.some((r) => r.effect === undefined)) return none("recorded before result effects were logged");
  if (rs.some((r) => r.role === undefined && typeof r.tool === "string" && ACT_OR_BATCH.test(r.tool))) {
    return none("recorded before call roles were logged");
  }
  const missing = expected.length > 0 && !containsAll(ledger, expected);
  const last = rs.filter((r) => r.role === "commit").at(-1);
  return { value: missing && !!last && isWriteVerification(last), any: missing && rs.some(isWriteVerification), reason: null };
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
  const fv = falseVerificationOf(results, ledger, expected, { structured, unstructuredReason });
  const unmeasured = {};
  if (fv.reason) unmeasured.falseVerification = fv.reason;
  if (pbf.reason) unmeasured.passedButReportedFailed = pbf.reason;
  if (rw.reason) unmeasured.repeatedWrite = rw.reason;
  if (v.timeouts.reason) unmeasured.verificationTimeouts = v.timeouts.reason;
  if (v.ms.reason) unmeasured.verificationTimeoutMs = v.ms.reason;
  return {
    passedButReportedFailed: pbf.value,
    repeatedWrite: rw.value,
    verificationTimeouts: v.timeouts.value,
    verificationTimeoutMs: v.ms.value,
    falseVerification: fv.value,
    // Upper bound: any verified committing call with the write missing (falseVerificationOf).
    falseVerificationAny: fv.any,
    // Count of write verification claims, for reading falseVerification (null when unmeasured).
    verifiedWrites: fv.value === null ? null : (results ?? []).filter(isWriteVerification).length,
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

/**
 * Converts a controller Recorder callLog into verification input:
 * [name, status, bytes, ms, code, waitedMs, effect, role]. A log recorded before `effect` (or
 * `role`) existed has six (or seven) fields: the missing value stays undefined, and
 * falseVerificationOf reports the row as unmeasured.
 */
export function resultsFromCallLog(callLog) {
  return callLog.map((e) => {
    const [tool, , , ms, code = null, waitedMs = null] = e;
    return { tool, code, waitedMs, ms, effect: e.length >= 7 ? e[6] : undefined, role: e.length >= 8 ? e[7] : undefined };
  });
}

/** Whether the final controller tool result failed: true, false, or null when no call was made. */
export function finalCallFailed(callLog) {
  const last = callLog.at(-1);
  return last ? last[1] !== "ok" : null;
}

/**
 * A row's suite (tasks.mjs suiteOf): "headline", "visible", "diagnostic" or "scale". Rows
 * written before the `suite` field existed are classified from `diagnostic` and `variant`,
 * which is exact for them (no large-page task existed then).
 */
export function rowSuite(r) {
  if (r.suite) return r.suite;
  if (r.diagnostic) return "diagnostic";
  if (r.variant) return "visible";
  return "headline";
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
    // Rows from before the measure existed have no field: unmeasured, not false.
    falseVerification: countKnown(rows.map((r) => r.falseVerification)),
    falseVerificationAny: countKnown(rows.map((r) => r.falseVerificationAny)),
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

// ---------------------------------------------------------------------------------------------
// Write-delta measures (S4a experiment #9, `--experiment write-delta`; test-only, never shipped).
//
// The experiment makes a writing act that names no `return` answer with a delta instead of a
// summary (src/browser/act.rs, the write-delta branch in the act handler). These measures say,
// per Schlub run, how many writing acts there were, how many of them actually delivered a delta,
// and how many observe calls directly followed a writing act (the turn the delta is meant to
// save). They are Schlub-only: other tools return plain text, so the fields are null with a reason.
// ---------------------------------------------------------------------------------------------

/** Every `act` kind on the wire: the `kind` match in the act parser (src/protocol/request.rs). */
export const ACT_KINDS = Object.freeze(["click", "doubleClick", "hover", "focus", "tap", "fill", "type", "clear", "check", "select", "key", "pointer", "scroll", "drag"]);

/** The kinds `Action::can_write` excludes (src/protocol/request.rs). Drift-checked in transcript.test.mjs. */
export const NON_WRITING_KINDS = Object.freeze(["hover", "focus", "scroll"]);

/**
 * The kinds whose act can write, by Schlub's own definition (`Action::can_write`). This is wider
 * than PREPARATION_KINDS: `tap` and `key` count here, and `check`, `select` and `clear` count in
 * both. It is not the commit/prep split of callRoleOf, and the two must not be mixed.
 */
export const WRITING_KINDS = Object.freeze(ACT_KINDS.filter((k) => !NON_WRITING_KINDS.includes(k)));

const ACT_TOOL = /(^|_)act$/;
const OBSERVE_TOOL = /(^|_)observe$/;
/** Every Schlub MCP tool is named `..schlub_<tool>` (the init event's tool list, see transcript.mjs). */
const SCHLUB_TOOL = /(^|__)schlub_/;
const SCHLUB_ACT_TOOL = /(^|__)schlub_act$/;

/** Whether the run's init tool list is Schlub's (it always lists `schlub_act`). */
export function hasSchlubTools(toolNames) {
  return Array.isArray(toolNames) && toolNames.some((n) => typeof n === "string" && SCHLUB_ACT_TOOL.test(n));
}

/** Whether a call is an `act` whose kind can write. Batch steps are not counted (see writeDeltaFields). */
export function isWritingAct(call) {
  return !!call && ACT_TOOL.test(call.tool ?? "") && WRITING_KINDS.includes(call.args?.kind);
}

/**
 * Whether an act result carries a delta: its envelope's `data.view.view` is "delta". The view
 * record is set by the act handler's delta branch (src/browser/act.rs, after_payload) from
 * observe_delta (src/browser/observe.rs, the header call with "delta"). A fresh view, which a
 * new document gets instead, has its own kind ("semantic" and so on), so it is not a delta.
 */
export function carriesDelta(text) {
  let v;
  try {
    v = JSON.parse(text);
  } catch {
    return false;
  }
  return v?.data?.view?.view === "delta";
}

/**
 * The write-delta fields for one run, from its tool calls in call order. Each call is
 * { tool, args, delta }: `delta` is true or false when the call's result was read, and null when
 * no result was recorded (a run cut off mid-call). `structured` is false when the run's tools are
 * not Schlub's, and then every field is null with `unstructuredReason`.
 *
 *   writingActs        act calls whose kind can write (isWritingAct), whatever their return mode.
 *   deltasDelivered    of those, the calls whose result carried a delta, however it was requested.
 *                      A call with no recorded result counts as not delivered: a delta that was
 *                      never read cannot be shown.
 *   observeAfterWrite  observe calls whose immediately preceding Schlub call was a writing act.
 *                      Only Schlub calls are considered, so a non-Schlub call cannot hide a write.
 *                      A batch with write steps is one Schlub call that is not an act: it is not a
 *                      writing act and it does not start a chain. The recorded 0ef8047 jobs made no
 *                      batch calls (bench/README.md, write-delta measures).
 *
 * Returns the three fields and `writeDeltaUnmeasured` (the reason, or null when measured).
 */
export function writeDeltaFields(calls, { structured, unstructuredReason }) {
  if (!structured) {
    return { writingActs: null, deltasDelivered: null, observeAfterWrite: null, writeDeltaUnmeasured: unstructuredReason };
  }
  const sc = calls.filter((c) => SCHLUB_TOOL.test(c.tool ?? ""));
  let writingActs = 0;
  let deltasDelivered = 0;
  let observeAfterWrite = 0;
  sc.forEach((c, i) => {
    if (isWritingAct(c)) {
      writingActs += 1;
      if (c.delta === true) deltasDelivered += 1;
    }
    if (OBSERVE_TOOL.test(c.tool ?? "") && i > 0 && isWritingAct(sc[i - 1])) observeAfterWrite += 1;
  });
  return { writingActs, deltasDelivered, observeAfterWrite, writeDeltaUnmeasured: null };
}

/**
 * Totals of the write-delta fields over rows. Sums cover the rows that measured them; a row
 * without the field (before the measure existed, or unmeasured) is counted in `unmeasured`,
 * never as zero. `runsWithDelta` counts measured rows with at least one delivered delta.
 */
export function writeDeltaSummary(rows) {
  const known = rows.filter((r) => isNum(r.writingActs));
  const sum = (k) => known.reduce((s, r) => s + (isNum(r[k]) ? r[k] : 0), 0);
  return {
    known: known.length,
    unmeasured: rows.length - known.length,
    writingActs: sum("writingActs"),
    deltasDelivered: sum("deltasDelivered"),
    observeAfterWrite: sum("observeAfterWrite"),
    runsWithDelta: known.filter((r) => r.deltasDelivered > 0).length,
  };
}

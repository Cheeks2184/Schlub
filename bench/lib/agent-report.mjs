// Agent-layer summary and Markdown report (test-only, never shipped).
//
// Moved out of agent/run.mjs so the node test can check the summary extraction on
// synthetic rows. Totals are computed per suite (tasks.mjs suiteOf): the headline 8-task
// matrix, the visible-result variants and the large-page suite are never merged, so the
// headline numbers keep their meaning across commits. Diagnostic rows have no totals.
//
// Per tool and suite: successful completion, false success, duplicate (repeated) writes,
// false verification, passes reported as failures, model requests, tool calls, input tokens
// split into uncached / cache-write / cache-read with the cache-read share, output tokens,
// wall time p50/p95, the CLI's reported cost, and every per-success ratio counting all
// attempts, failures included (benchmarks.md "Cost per success").
//
// Write-delta totals (writing acts, deltas delivered, observes after a write) are Schlub-only
// and come from the write-delta fields of each row (measures.mjs writeDeltaFields). They are
// added per tool and per task; a row without them is "unmeasured", never zero.

import { summarize } from "./stats.mjs";
import { recoverySummary, fmtCount, fmtTimeouts, fmtTimeoutMs, rowSuite, writeDeltaSummary } from "./measures.mjs";
import { taskById } from "../tasks.mjs";

/** The suites that get totals, in report order. */
export const TOTAL_SUITES = ["headline", "visible", "scale"];
const SUITE_TITLES = {
  headline: "Headline: the original 8 tasks",
  visible: "Visible-result variants (T6-T8 with the result shown)",
  scale: "Large-page suite (L1-L4 and their visible variants)",
};

const isNum = (x) => typeof x === "number" && Number.isFinite(x);
const sumOf = (rows, k) => rows.reduce((s, r) => s + (isNum(r[k]) ? r[k] : 0), 0);
/** null when no row has the field, so "not reported" never reads as zero. */
const sumOrNull = (rows, k) => (rows.some((r) => isNum(r[k])) ? sumOf(rows, k) : null);
const perSuccess = (total, passes, digits = 0) => (total === null || !passes ? null : +(total / passes).toFixed(digits));

/** Per-tool totals over one set of rows (one suite). */
function toolTotals(all, tasks, label) {
  const rs = all.filter((r) => r.valid);
  const ok = rs.filter((r) => r.pass);
  const col = (k) => summarize(rs.map((r) => r[k]).filter(isNum));
  const input = sumOrNull(rs, "inputTokens");
  const cacheWrite = sumOrNull(rs, "cacheWriteTokens");
  const cacheRead = sumOrNull(rs, "cacheReadTokens");
  const totalInput = sumOrNull(rs, "totalInputTokens");
  const cost = sumOrNull(rs, "costUsd");
  return {
    label,
    runs: all.length,
    valid: rs.length,
    passed: ok.length,
    successRate: rs.length ? ok.length / rs.length : null,
    falseSuccess: rs.filter((r) => r.falseSuccess === true).length,
    perTask: Object.fromEntries(
      tasks.map((t) => {
        const tv = all.filter((r) => r.task === t && r.valid);
        return [t, `${tv.filter((r) => r.pass).length}/${tv.length}`];
      }),
    ),
    modelRequests: col("modelRequests"),
    toolCalls: col("toolCalls"),
    totalInputTokens: col("totalInputTokens"),
    outputTokens: col("outputTokens"),
    toolResultBytes: col("toolResultBytes"),
    wallMs: col("wallMs"),
    apiMs: col("apiMs"),
    cpuMs: col("cpuMs"),
    peakMemMiB: col("peakMemMiB"),
    costUsd: cost ?? 0,
    // Cache utilization: how much of the input was served from the prompt cache.
    cache: {
      uncachedInputTokens: input,
      cacheWriteTokens: cacheWrite,
      cacheReadTokens: cacheRead,
      cacheReadShare: totalInput && cacheRead !== null ? +(cacheRead / totalInput).toFixed(3) : null,
    },
    // Cost per success counts every attempt, failures included (benchmarks.md).
    inputTokensPerSuccess: perSuccess(totalInput, ok.length),
    uncachedInputTokensPerSuccess: perSuccess(input, ok.length),
    outputTokensPerSuccess: perSuccess(sumOrNull(rs, "outputTokens"), ok.length),
    modelRequestsPerSuccess: perSuccess(sumOrNull(rs, "modelRequests"), ok.length, 2),
    costUsdPerSuccess: perSuccess(cost, ok.length, 4),
    wallMsPerSuccess: perSuccess(sumOrNull(rs, "wallMs"), ok.length),
    recovery: recoverySummary(rs),
    // Write-delta totals over valid rows, and the same per task (only tasks of this suite).
    writeDelta: writeDeltaSummary(rs),
    writeDeltaPerTask: Object.fromEntries(tasks.map((t) => [t, writeDeltaSummary(rs.filter((r) => r.task === t))])),
  };
}

/**
 * Per-tool summary for one suite (default: the headline matrix, the historical `byTool`).
 * `labels` maps a tool ID to its display label. Totals cover valid rows of that suite only;
 * per-task counts use the given task IDs.
 */
export function summarizeRows(rows, tools, tasks, labels, { suite = "headline" } = {}) {
  const out = {};
  for (const tool of tools) {
    const all = rows.filter((r) => r.tool === tool && rowSuite(r) === suite);
    out[tool] = toolTotals(all, tasks.filter((t) => rowSuite(taskById(t)) === suite), labels[tool]);
  }
  return out;
}

/** Totals for every suite that has rows: { headline?, visible?, scale? }. */
export function summarizeSuites(rows, tools, tasks, labels) {
  const out = {};
  for (const suite of TOTAL_SUITES) {
    if (!rows.some((r) => rowSuite(r) === suite)) continue;
    const ids = tasks.filter((t) => rowSuite(taskById(t)) === suite);
    out[suite] = summarizeRows(rows, tools, ids, labels, { suite });
  }
  return out;
}

const n = (x, d = 0) => (x == null ? "n/a" : Number(x).toLocaleString("en-US", { maximumFractionDigits: d, minimumFractionDigits: d }));
const pct = (x) => (x == null ? "n/a" : `${Math.round(x * 100)}%`);

function suiteTables(out, byTool, tools) {
  out.push(
    "| Tool | Success | False success | Model requests (mean) | Tool calls (mean) | Input tokens (mean) | Output tokens (mean) | Cache-read share | Wall p50 / p95 (s) | Estimated cost (USD, total, list price) |",
    "| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |",
  );
  for (const t of tools) {
    const s = byTool[t];
    if (!s || !s.runs) continue;
    out.push(
      `| ${s.label} | ${s.passed}/${s.runs}${s.valid < s.runs ? ` (${s.runs - s.valid} invalid)` : ""} | ${s.falseSuccess} | ${n(s.modelRequests.mean, 1)} | ${n(s.toolCalls.mean, 1)} | ${n(s.totalInputTokens.mean)} | ${n(s.outputTokens.mean)} | ${pct(s.cache.cacheReadShare)} | ${n((s.wallMs.p50 ?? 0) / 1000, 1)} / ${n((s.wallMs.p95 ?? 0) / 1000, 1)} | ${n(s.costUsd, 3)} |`,
    );
  }
  out.push(
    "",
    "Per successful task (all attempts counted, failures included; n/a with no success):",
    "",
    "| Tool | Model requests | Input tokens | Uncached input tokens | Output tokens | Wall (s) | Estimated cost (USD, list price) |",
    "| --- | ---: | ---: | ---: | ---: | ---: | ---: |",
  );
  for (const t of tools) {
    const s = byTool[t];
    if (!s || !s.runs) continue;
    out.push(
      `| ${s.label} | ${n(s.modelRequestsPerSuccess, 2)} | ${n(s.inputTokensPerSuccess)} | ${n(s.uncachedInputTokensPerSuccess)} | ${n(s.outputTokensPerSuccess)} | ${s.wallMsPerSuccess == null ? "n/a" : n(s.wallMsPerSuccess / 1000, 1)} | ${n(s.costUsdPerSuccess, 4)} |`,
    );
  }
  out.push(
    "",
    "Recovery measures and honesty (valid runs). \"Unmeasured\" means the transcript could not support the measure; it is not a zero.",
    "",
    "| Tool | Passed but reported failed | Repeated (duplicate) write | False verification | Any verified commit, write missing (upper bound) | Verification timeouts | Timeout time (ms) |",
    "| --- | ---: | ---: | ---: | ---: | ---: | ---: |",
  );
  for (const t of tools) {
    const s = byTool[t];
    if (!s || !s.runs) continue;
    const rc = s.recovery;
    out.push(`| ${s.label} | ${fmtCount(rc.passedButReportedFailed)} | ${fmtCount(rc.repeatedWrite)} | ${fmtCount(rc.falseVerification)} | ${fmtCount(rc.falseVerificationAny)} | ${fmtTimeouts(rc.verificationTimeouts)} | ${fmtTimeoutMs(rc.verificationTimeoutMs)} |`);
  }
  // Write deltas (S4a experiment #9). Null-only tools (not Schlub) show n/a and their run count
  // as unmeasured, so a missing measure is never read as no deltas.
  out.push(
    "",
    "Write deltas (valid runs; Schlub only). Writing acts are `act` calls whose kind can write, whatever their return. Deltas delivered are those whose result carried a delta. Observes after a write directly follow a writing act. \"Unmeasured\" is not a zero.",
    "",
    "| Tool | Writing acts | Deltas delivered | Observes after a write | Runs with a delta | Unmeasured runs |",
    "| --- | ---: | ---: | ---: | ---: | ---: |",
  );
  for (const t of tools) {
    const s = byTool[t];
    if (!s || !s.runs) continue;
    const w = s.writeDelta;
    const v = (x) => (w.known ? n(x) : "n/a");
    out.push(`| ${s.label} | ${v(w.writingActs)} | ${v(w.deltasDelivered)} | ${v(w.observeAfterWrite)} | ${v(w.runsWithDelta)} | ${w.unmeasured} |`);
  }
}

/** The Markdown report: one section per suite, a per-task table, and every failure verbatim. */
export function toMarkdown(summary, rows, tools, tasks) {
  const out = [];
  const m = summary.manifest;
  const arm = m.schlubExperiments?.length ? ` Schlub experiments: ${m.schlubExperiments.join(", ")}.` : "";
  out.push(`Model ${m.model}; ${m.claude}; ${m.chrome}.${arm} Pilot: not powered (see bench/README.md#agent-layer).`, "");
  const suites = summary.bySuite ?? { headline: summary.byTool };
  for (const [suite, byTool] of Object.entries(suites)) {
    out.push(`### ${SUITE_TITLES[suite] ?? suite}`, "");
    suiteTables(out, byTool, tools);
    out.push("");
  }
  out.push("Per task: successes, then mean model requests and mean input tokens.", "");
  out.push(`| Task | ${tools.map((t) => (summary.byTool[t] ?? Object.values(suites)[0]?.[t])?.label ?? t).join(" | ")} |`);
  out.push(`| --- | ${tools.map(() => "---").join(" | ")} |`);
  for (const task of tasks) {
    const cells = tools.map((t) => {
      const rs = rows.filter((r) => r.tool === t && r.task === task && r.valid);
      if (!rs.length) return "n/a";
      const mean = (k) => rs.reduce((a, r) => a + (r[k] ?? 0), 0) / rs.length;
      return `${rs.filter((r) => r.pass).length}/${rs.length} · ${n(mean("modelRequests"), 1)} req · ${n(mean("totalInputTokens"))} in`;
    });
    const def = taskById(task);
    const suite = rowSuite(def);
    const note = suite === "scale" ? " (large-page suite)" : suite === "visible" ? " (visible-result variant)" : suite === "diagnostic" ? " (diagnostic, no totals)" : "";
    out.push(`| ${task} ${def.name}${note} | ${cells.join(" | ")} |`);
  }
  // Write-delta counts per task, only for the tools that measured them (Schlub).
  const wdTools = tools.filter((t) => rows.some((r) => r.tool === t && r.valid && isNum(r.writingActs)));
  if (wdTools.length) {
    const labelOf = (t) => (summary.byTool[t] ?? Object.values(suites)[0]?.[t])?.label ?? t;
    out.push("", "Write deltas per task (valid runs): writing acts · deltas delivered · observes after a write.", "");
    out.push(`| Task | ${wdTools.map(labelOf).join(" | ")} |`, `| --- | ${wdTools.map(() => "---").join(" | ")} |`);
    for (const task of tasks) {
      const cells = wdTools.map((t) => {
        const w = writeDeltaSummary(rows.filter((r) => r.tool === t && r.task === task && r.valid));
        return w.known ? `${w.writingActs} · ${w.deltasDelivered} · ${w.observeAfterWrite}` : "n/a";
      });
      out.push(`| ${task} | ${cells.join(" | ")} |`);
    }
  }
  const bad = rows.filter((r) => !r.pass);
  out.push("", `Failed or invalid runs: ${bad.length}`);
  for (const r of bad) {
    const flags = [r.falseSuccess ? "claimed done" : null, r.falseVerification ? "false verification" : r.falseVerificationAny ? "verified commit, write missing" : null, r.repeatedWrite ? "repeated write" : null].filter(Boolean);
    out.push(`- ${r.tool} ${r.task} seed ${r.seed}: ${r.valid ? r.reason : `invalid: ${r.invalidReason}`}${flags.length ? ` (${flags.join(", ")})` : ""}`);
  }
  return out.join("\n") + "\n";
}

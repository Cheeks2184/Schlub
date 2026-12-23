// Agent-layer summary and Markdown report (test-only, never shipped).
//
// Moved out of agent/run.mjs so the node test can check the summary extraction on
// synthetic rows. The numbers are unchanged; what is new is the per-tool recovery
// measures (lib/measures.mjs) and the variant/diagnostic exclusion from the headline totals,
// the same rule lib/report.mjs uses for the controller layer.

import { summarize } from "./stats.mjs";
import { recoverySummary, fmtCount, fmtTimeouts, fmtTimeoutMs } from "./measures.mjs";
import { taskById } from "../tasks.mjs";

/** Headline rows are the 8-task matrix: not a diagnostic and not a visible-result variant. */
const isHeadline = (r) => !r.variant && !r.diagnostic;

/**
 * Per-tool summary. `labels` maps a tool ID to its display label. Totals cover valid headline
 * rows only; per-task counts include variant rows under their own task ID.
 */
export function summarizeRows(rows, tools, tasks, labels) {
  const out = {};
  for (const tool of tools) {
    const all = rows.filter((r) => r.tool === tool);
    const headline = all.filter(isHeadline);
    const rs = headline.filter((r) => r.valid);
    const ok = rs.filter((r) => r.pass);
    const col = (k, set = rs) => summarize(set.map((r) => r[k]).filter((x) => typeof x === "number"));
    const sum = (k, set = rs) => set.reduce((s, r) => s + (typeof r[k] === "number" ? r[k] : 0), 0);
    out[tool] = {
      label: labels[tool],
      runs: headline.length,
      valid: rs.length,
      passed: ok.length,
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
      cpuMs: col("cpuMs"),
      peakMemMiB: col("peakMemMiB"),
      costUsd: sum("costUsd"),
      // Cost per success counts every attempt, failures included (benchmarks.md).
      inputTokensPerSuccess: ok.length ? Math.round(sum("totalInputTokens") / ok.length) : null,
      outputTokensPerSuccess: ok.length ? Math.round(sum("outputTokens") / ok.length) : null,
      modelRequestsPerSuccess: ok.length ? +(sum("modelRequests") / ok.length).toFixed(2) : null,
      recovery: recoverySummary(rs),
    };
  }
  return out;
}

/** The Markdown report: totals, recovery measures, a per-task table, and every failure verbatim. */
export function toMarkdown(summary, rows, tools, tasks) {
  const n = (x, d = 0) => (x == null ? "n/a" : Number(x).toLocaleString("en-US", { maximumFractionDigits: d, minimumFractionDigits: d }));
  const out = [];
  out.push(`Model ${summary.manifest.model}; ${summary.manifest.claude}; ${summary.manifest.chrome}. Pilot: not powered (see bench/README.md#agent-layer).`, "");
  out.push("| Tool | Pass | False success | Model requests (mean) | Tool calls (mean) | Input tokens (mean) | Output tokens (mean) | Tool result bytes (mean) | Wall p50 (s) | Input tokens per success | Model requests per success | Cost (USD, total) |");
  out.push("| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |");
  for (const t of tools) {
    const s = summary.byTool[t];
    out.push(`| ${s.label} | ${s.passed}/${s.runs}${s.valid < s.runs ? ` (${s.runs - s.valid} invalid)` : ""} | ${s.falseSuccess} | ${n(s.modelRequests.mean, 1)} | ${n(s.toolCalls.mean, 1)} | ${n(s.totalInputTokens.mean)} | ${n(s.outputTokens.mean)} | ${n(s.toolResultBytes.mean)} | ${n((s.wallMs.p50 ?? 0) / 1000, 1)} | ${n(s.inputTokensPerSuccess)} | ${n(s.modelRequestsPerSuccess, 2)} | ${n(s.costUsd, 3)} |`);
  }
  out.push(
    "",
    "Recovery measures (automated, valid headline runs; see bench/README.md#recovery-measures). \"Unmeasured\" means the transcript could not support the measure; it is not a zero.",
    "",
    "| Tool | Passed but reported failed | Repeated write | Verification timeouts | Timeout time (ms) |",
    "| --- | ---: | ---: | ---: | ---: |",
  );
  for (const t of tools) {
    const s = summary.byTool[t];
    const rc = s.recovery;
    out.push(`| ${s.label} | ${fmtCount(rc.passedButReportedFailed)} | ${fmtCount(rc.repeatedWrite)} | ${fmtTimeouts(rc.verificationTimeouts)} | ${fmtTimeoutMs(rc.verificationTimeoutMs)} |`);
  }
  out.push("", "Per task: passes, then mean model requests and mean input tokens.", "");
  out.push(`| Task | ${tools.map((t) => summary.byTool[t].label).join(" | ")} |`);
  out.push(`| --- | ${tools.map(() => "---").join(" | ")} |`);
  for (const task of tasks) {
    const cells = tools.map((t) => {
      const rs = rows.filter((r) => r.tool === t && r.task === task && r.valid);
      if (!rs.length) return "n/a";
      const mean = (k) => rs.reduce((a, r) => a + (r[k] ?? 0), 0) / rs.length;
      return `${rs.filter((r) => r.pass).length}/${rs.length} · ${n(mean("modelRequests"), 1)} req · ${n(mean("totalInputTokens"))} in`;
    });
    const def = taskById(task);
    const note = def.variant ? " (visible-result variant, not in totals)" : def.diagnostic ? " (diagnostic, not in totals)" : "";
    out.push(`| ${task} ${def.name}${note} | ${cells.join(" | ")} |`);
  }
  const bad = rows.filter((r) => !r.pass && isHeadline(r));
  out.push("", `Failed or invalid runs: ${bad.length}`);
  for (const r of bad) out.push(`- ${r.tool} ${r.task} seed ${r.seed}: ${r.valid ? r.reason : `invalid: ${r.invalidReason}`}${r.falseSuccess ? " (claimed done)" : ""}`);
  const other = rows.filter((r) => !r.pass && !isHeadline(r));
  if (other.length) {
    out.push(`Failed or invalid variant and diagnostic runs (not in totals): ${other.length}`);
    for (const r of other) out.push(`- ${r.tool} ${r.task} seed ${r.seed}: ${r.valid ? r.reason : `invalid: ${r.invalidReason}`}`);
  }
  return out.join("\n") + "\n";
}

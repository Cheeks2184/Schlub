// Summary and Markdown report generation (test-only, never shipped).
//
// Warm-up rows (warmup: true) are excluded from every statistic and counted only
// in the manifest. Pass counts use the graded `pass` field of measured rows.
// Failures are listed verbatim; they are never removed from the denominators.
// Diagnostic rows (diagnostic: true, from DIAGNOSTIC_TASKS), visible-result variant rows
// (variant: "visible", from VISIBLE_TASKS) and large-page rows (suite: "scale", SCALE_TASKS)
// get their own cells but are excluded from the per-tool totals, so the headline numbers cover
// the 8-task matrix only. The visible and scale suites get separate totals (suiteTotals).
// Recovery measures (S4a, lib/measures.mjs) are summarized per cell and per tool; a null
// measure is counted as unmeasured, never as zero.

import { summarize } from "./stats.mjs";
import { recoverySummary, fmtCount, fmtTimeouts, fmtTimeoutMs, rowSuite } from "./measures.mjs";

const r1 = (x) => (x === null || x === undefined ? "n/a" : Number(x).toFixed(1));
const r0 = (x) => (x === null || x === undefined ? "n/a" : Math.round(x).toLocaleString("en-US"));

/** Headline rows: the 8-task matrix. Diagnostic, variant and large-page rows are excluded. */
const isHeadline = (r) => rowSuite(r) === "headline";

/** Per-tool totals over one group of measured rows (the headline matrix, or one other suite). */
function totalsOf(rows, tools, toolOnce) {
  return tools.map((tool) => {
    const rs = rows.filter((r) => r.tool === tool.id);
    const passed = rs.filter((r) => r.pass).length;
    return {
      tool: tool.id,
      n: rs.length,
      pass: passed,
      passRate: rs.length ? passed / rs.length : null,
      meanCalls: summarize(rs.map((r) => r.calls)).mean,
      meanResponseBytes: summarize(rs.map((r) => r.responseBytes)).mean,
      sumResponseBytes: rs.reduce((s, r) => s + r.responseBytes, 0),
      wallMs: summarize(rs.map((r) => r.wallMs)),
      cpuMs: summarize(rs.map((r) => r.cpuMs)),
      peakMemMiB: summarize(rs.map((r) => r.peakMemMiB)),
      startupMs: summarize(rs.map((r) => r.startupMs)),
      failures: rs.filter((r) => !r.pass).length,
      recovery: recoverySummary(rs),
      once: toolOnce[tool.id] ?? null,
    };
  });
}

export function buildSummary(rows, { tools, tasks, toolOnce }) {
  const measured = rows.filter((r) => !r.warmup);
  const matrix = measured.filter(isHeadline);
  const cells = [];
  for (const tool of tools) {
    for (const task of tasks) {
      const rs = measured.filter((r) => r.tool === tool.id && r.task === task.id);
      if (rs.length === 0) continue;
      cells.push({
        tool: tool.id,
        task: task.id,
        taskName: task.name,
        diagnostic: !!task.diagnostic,
        variant: task.variant ?? null,
        suite: task.suite ?? null,
        n: rs.length,
        pass: rs.filter((r) => r.pass).length,
        failures: rs.filter((r) => !r.pass).map((r) => ({ seed: r.seed, reason: r.failure })),
        calls: summarize(rs.map((r) => r.calls)),
        responseBytes: summarize(rs.map((r) => r.responseBytes)),
        structuredBytes: summarize(rs.map((r) => r.structuredBytes)),
        requestBytes: summarize(rs.map((r) => r.requestBytes)),
        wallMs: summarize(rs.map((r) => r.wallMs)),
        startupMs: summarize(rs.map((r) => r.startupMs)),
        cpuMs: summarize(rs.map((r) => r.cpuMs)),
        peakMemMiB: summarize(rs.map((r) => r.peakMemMiB)),
        retries: summarize(rs.map((r) => r.retries)),
        toolErrors: summarize(rs.map((r) => r.toolErrors)),
        recovery: recoverySummary(rs),
      });
    }
  }
  const totals = totalsOf(matrix, tools, toolOnce);
  // Totals for the other suites (visible-result variants, large-page tasks), each on its own,
  // so a job that runs only one of them still has a summary row. Never merged into `totals`.
  const suiteTotals = {};
  for (const suite of ["visible", "scale"]) {
    const rs = measured.filter((r) => rowSuite(r) === suite);
    if (rs.length) suiteTotals[suite] = totalsOf(rs, tools, toolOnce);
  }
  return { cells, totals, suiteTotals, warmups: rows.filter((r) => r.warmup).map((r) => ({ tool: r.tool, pass: r.pass, failure: r.failure, wallMs: r.wallMs })) };
}

/** Cell label: diagnostic and variant cells say they are outside the totals. */
function cellLabel(c) {
  if (c.suite === "scale") return `${c.task} ${c.taskName} (large-page suite, not in totals)`;
  if (c.variant) return `${c.task} ${c.taskName} (${c.variant}-result variant, not in totals)`;
  if (c.diagnostic) return `${c.task} ${c.taskName} (diagnostic, not in totals)`;
  return `${c.task} ${c.taskName}`;
}

export function toMarkdown(summary, { tools, tasks }) {
  const lines = [];
  lines.push("| Tool | Task | Pass | Mean calls | Mean response bytes | Wall p50 / p95 (ms) | Mean CPU (ms) | Mean peak (MiB) |");
  lines.push("| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |");
  for (const c of summary.cells) {
    lines.push(
      `| ${c.tool} | ${cellLabel(c)} | ${c.pass}/${c.n} | ${r1(c.calls.mean)} | ${r0(c.responseBytes.mean)} | ${r0(c.wallMs.p50)} / ${r0(c.wallMs.p95)} | ${r0(c.cpuMs.mean)} | ${r1(c.peakMemMiB.mean)} |`,
    );
  }
  lines.push("");
  lines.push("| Tool | Pass | Mean calls per run | Mean response bytes | Total response bytes | Wall p50 / p95 (ms) | Mean CPU (ms) | Mean peak (MiB) | Startup p50 (ms) | tools/list bytes | Instructions |");
  lines.push("| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |");
  for (const t of summary.totals) {
    // A job that ran only another suite (controller-scale) has no headline rows to show.
    if (!t.n && Object.keys(summary.suiteTotals ?? {}).length) continue;
    const once = t.once ?? {};
    lines.push(
      `| ${t.tool} | ${t.pass}/${t.n} | ${r1(t.meanCalls)} | ${r0(t.meanResponseBytes)} | ${r0(t.sumResponseBytes)} | ${r0(t.wallMs.p50)} / ${r0(t.wallMs.p95)} | ${r0(t.cpuMs.mean)} | ${r1(t.peakMemMiB.mean)} | ${r0(t.startupMs.p50)} | ${once.toolListBytes ?? "n/a"} | ${once.instructionBytes ?? once.skillBytes ?? "n/a"} |`,
    );
  }
  // Recovery measures (S4a). Per tool, over headline runs; per cell below. "unmeasured" is not a zero.
  lines.push("");
  lines.push("Recovery measures (automated; see bench/README.md#recovery-measures). \"Unmeasured\" means the result did not allow the measure; it is not a zero.");
  lines.push("");
  lines.push("| Tool | Passed but reported failed | Repeated write | False verification | Verification timeouts | Timeout time (ms) |");
  lines.push("| --- | ---: | ---: | ---: | ---: | ---: |");
  for (const t of summary.totals) {
    if (!t.n && Object.keys(summary.suiteTotals ?? {}).length) continue;
    const rc = t.recovery;
    lines.push(`| ${t.tool} | ${fmtCount(rc.passedButReportedFailed)} | ${fmtCount(rc.repeatedWrite)} | ${fmtCount(rc.falseVerification)} | ${fmtTimeouts(rc.verificationTimeouts)} | ${fmtTimeoutMs(rc.verificationTimeoutMs)} |`);
  }
  // Each other suite present gets its own totals, labelled, outside the headline numbers.
  for (const [suite, totals] of Object.entries(summary.suiteTotals ?? {})) {
    const label = suite === "scale" ? "Large-page suite" : "Visible-result variants";
    lines.push("", `${label} (own totals, not in the headline):`, "");
    lines.push("| Tool | Pass | Mean calls | Mean response bytes | Wall p50 / p95 (ms) | Mean peak (MiB) | Passed but reported failed | Repeated write | False verification | Verification timeouts |");
    lines.push("| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |");
    for (const t of totals) {
      if (!t.n) continue;
      const rc = t.recovery;
      lines.push(
        `| ${t.tool} | ${t.pass}/${t.n} | ${r1(t.meanCalls)} | ${r0(t.meanResponseBytes)} | ${r0(t.wallMs.p50)} / ${r0(t.wallMs.p95)} | ${r1(t.peakMemMiB.mean)} | ${fmtCount(rc.passedButReportedFailed)} | ${fmtCount(rc.repeatedWrite)} | ${fmtCount(rc.falseVerification)} | ${fmtTimeouts(rc.verificationTimeouts)} |`,
      );
    }
  }
  lines.push("");
  lines.push("| Tool | Task | Passed but reported failed | Repeated write | False verification | Verification timeouts | Timeout time (ms) |");
  lines.push("| --- | --- | ---: | ---: | ---: | ---: | ---: |");
  for (const c of summary.cells) {
    const rc = c.recovery;
    lines.push(`| ${c.tool} | ${cellLabel(c)} | ${fmtCount(rc.passedButReportedFailed)} | ${fmtCount(rc.repeatedWrite)} | ${fmtCount(rc.falseVerification)} | ${fmtTimeouts(rc.verificationTimeouts)} | ${fmtTimeoutMs(rc.verificationTimeoutMs)} |`);
  }
  const isOther = (c) => c.diagnostic || c.variant || c.suite === "scale";
  const fails = summary.cells.filter((c) => !isOther(c)).flatMap((c) => c.failures.map((f) => ({ ...f, tool: c.tool, task: c.task })));
  const otherFails = summary.cells.filter(isOther).flatMap((c) => c.failures.map((f) => ({ ...f, tool: c.tool, task: c.task })));
  lines.push("");
  lines.push(fails.length ? `Failed measured runs: ${fails.length}` : "Failed measured runs: 0");
  for (const f of fails) lines.push(`- ${f.tool} ${f.task} seed ${f.seed}: ${f.reason}`);
  if (otherFails.length) {
    lines.push(`Failed diagnostic, variant and large-page runs (not in totals): ${otherFails.length}`);
    for (const f of otherFails) lines.push(`- ${f.tool} ${f.task} seed ${f.seed}: ${f.reason}`);
  }
  return lines.join("\n");
}

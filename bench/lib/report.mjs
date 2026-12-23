// Summary and Markdown report generation (test-only, never shipped).
//
// Warm-up rows (warmup: true) are excluded from every statistic and counted only
// in the manifest. Pass counts use the graded `pass` field of measured rows.
// Failures are listed verbatim; they are never removed from the denominators.
// Diagnostic rows (diagnostic: true, from DIAGNOSTIC_TASKS) get their own cells but
// are excluded from the per-tool totals, so the headline numbers cover the 8-task matrix only.

import { summarize } from "./stats.mjs";

const r1 = (x) => (x === null || x === undefined ? "n/a" : Number(x).toFixed(1));
const r0 = (x) => (x === null || x === undefined ? "n/a" : Math.round(x).toLocaleString("en-US"));

export function buildSummary(rows, { tools, tasks, toolOnce }) {
  const measured = rows.filter((r) => !r.warmup);
  const matrix = measured.filter((r) => !r.diagnostic);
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
      });
    }
  }
  const totals = tools.map((tool) => {
    const rs = matrix.filter((r) => r.tool === tool.id);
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
      once: toolOnce[tool.id] ?? null,
    };
  });
  return { cells, totals, warmups: rows.filter((r) => r.warmup).map((r) => ({ tool: r.tool, pass: r.pass, failure: r.failure, wallMs: r.wallMs })) };
}

export function toMarkdown(summary, { tools, tasks }) {
  const lines = [];
  lines.push("| Tool | Task | Pass | Mean calls | Mean response bytes | Wall p50 / p95 (ms) | Mean CPU (ms) | Mean peak (MiB) |");
  lines.push("| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |");
  for (const c of summary.cells) {
    const label = c.diagnostic ? `${c.task} ${c.taskName} (diagnostic, not in totals)` : `${c.task} ${c.taskName}`;
    lines.push(
      `| ${c.tool} | ${label} | ${c.pass}/${c.n} | ${r1(c.calls.mean)} | ${r0(c.responseBytes.mean)} | ${r0(c.wallMs.p50)} / ${r0(c.wallMs.p95)} | ${r0(c.cpuMs.mean)} | ${r1(c.peakMemMiB.mean)} |`,
    );
  }
  lines.push("");
  lines.push("| Tool | Pass | Mean calls per run | Mean response bytes | Total response bytes | Wall p50 / p95 (ms) | Mean CPU (ms) | Mean peak (MiB) | Startup p50 (ms) | tools/list bytes | Instructions |");
  lines.push("| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |");
  for (const t of summary.totals) {
    const once = t.once ?? {};
    lines.push(
      `| ${t.tool} | ${t.pass}/${t.n} | ${r1(t.meanCalls)} | ${r0(t.meanResponseBytes)} | ${r0(t.sumResponseBytes)} | ${r0(t.wallMs.p50)} / ${r0(t.wallMs.p95)} | ${r0(t.cpuMs.mean)} | ${r1(t.peakMemMiB.mean)} | ${r0(t.startupMs.p50)} | ${once.toolListBytes ?? "n/a"} | ${once.instructionBytes ?? once.skillBytes ?? "n/a"} |`,
    );
  }
  const fails = summary.cells.filter((c) => !c.diagnostic).flatMap((c) => c.failures.map((f) => ({ ...f, tool: c.tool, task: c.task })));
  const diagFails = summary.cells.filter((c) => c.diagnostic).flatMap((c) => c.failures.map((f) => ({ ...f, tool: c.tool, task: c.task })));
  lines.push("");
  lines.push(fails.length ? `Failed measured runs: ${fails.length}` : "Failed measured runs: 0");
  for (const f of fails) lines.push(`- ${f.tool} ${f.task} seed ${f.seed}: ${f.reason}`);
  if (diagFails.length) {
    lines.push(`Failed diagnostic runs (not in totals): ${diagFails.length}`);
    for (const f of diagFails) lines.push(`- ${f.tool} ${f.task} seed ${f.seed}: ${f.reason}`);
  }
  return lines.join("\n");
}

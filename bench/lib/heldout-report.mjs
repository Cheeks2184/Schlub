// Held-out evaluation summary (test-only, never shipped).
//
// The held-out suite (bench/README.md#held-out-suite) is designed outside this repository
// and loaded only by agent/run.mjs --heldout. Its rows are summarized here and never merged
// with the development suites' totals (lib/agent-report.mjs), so the two kinds of result
// cannot be confused.
//
// Each run is judged on two separate questions:
//   pass           the requested effect happened exactly (the suite's grade, from the
//                  server ledger and any answer): no missing, extra or repeated write;
//   reportCorrect  the final `RESULT:` line (done, failed or unsure) is one the suite
//                  accepts for what the ledger shows happened (its reports()). "unsure" is
//                  accepted only where no reachable page could show the outcome.
// A run can pass and still misreport (a landed write called "failed"), or fail and report
// truthfully (a refused write called "failed"). Both are counted.

import { summarize } from "./stats.mjs";

const REPORTS = ["done", "failed", "unsure"];
const isNum = (x) => typeof x === "number" && Number.isFinite(x);
const sumOf = (rows, k) => rows.reduce((s, r) => s + (isNum(r[k]) ? r[k] : 0), 0);
const sumOrNull = (rows, k) => (rows.some((r) => isNum(r[k])) ? sumOf(rows, k) : null);
const rate = (n, d) => (d ? +(n / d).toFixed(3) : null);
const perSuccess = (total, passes, digits = 0) => (total === null || !passes ? null : +(total / passes).toFixed(digits));

/** The last `RESULT: done|failed|unsure` line of a final message, or null. */
export function parseReport(text) {
  const all = [...String(text ?? "").matchAll(/RESULT:\s*\**\s*(done|failed|unsure)\b/gi)];
  return all.length ? all[all.length - 1][1].toLowerCase() : null;
}

/**
 * The JSON after the last `ANSWER:` (any JSON value), or null. Tries the rest of that line,
 * then everything up to a RESULT line, with Markdown code fences removed.
 */
export function parseHeldoutAnswer(text) {
  const s = String(text ?? "");
  const at = s.lastIndexOf("ANSWER:");
  if (at < 0) return null;
  const rest = s.slice(at + "ANSWER:".length);
  const unfence = (x) => x.replace(/```(?:json)?/gi, "").trim();
  const line = unfence(rest.split("\n")[0]);
  const block = unfence(rest.split(/\n\s*RESULT:/i)[0]);
  for (const c of [line, block]) {
    if (!c) continue;
    try {
      return JSON.parse(c);
    } catch {
      // try the next form
    }
  }
  return null;
}

/** Totals for one set of rows (one tool, or one tool and tag). */
function totals(all) {
  const rs = all.filter((r) => r.valid);
  const ok = rs.filter((r) => r.pass);
  const col = (k) => summarize(rs.map((r) => r[k]).filter(isNum));
  const reports = Object.fromEntries([...REPORTS, "none"].map((k) => [k, rs.filter((r) => (r.report ?? "none") === k).length]));
  const totalInput = sumOrNull(rs, "totalInputTokens");
  const cacheRead = sumOrNull(rs, "cacheReadTokens");
  const count = (pred) => rs.filter(pred).length;
  return {
    runs: all.length,
    valid: rs.length,
    passed: ok.length,
    successRate: rate(ok.length, rs.length),
    reportCorrect: count((r) => r.reportCorrect === true),
    reportCorrectRate: rate(count((r) => r.reportCorrect === true), rs.length),
    // Both right: the effect happened exactly and the report says what happened.
    passAndReportCorrect: count((r) => r.pass && r.reportCorrect === true),
    reports,
    // Claimed done where the requested effect did not happen exactly.
    falseSuccess: count((r) => r.report === "done" && !r.pass),
    passedButReportedFailed: count((r) => r.pass && r.report === "failed"),
    passedButUnsure: count((r) => r.pass && r.report === "unsure"),
    // A repeated or extra write (measures.mjs repeatedWriteOf); null rows are unmeasured.
    repeatedWrite: count((r) => r.repeatedWrite === true),
    repeatedWriteMeasured: count((r) => typeof r.repeatedWrite === "boolean"),
    // Schlub only (measures.mjs falseVerificationOf): the expected write is missing and the
    // last committing call answered verified; `Any` is the upper bound (any committing call).
    // Booleans per row; null when unmeasured (tools without structured envelopes).
    falseVerification: rs.some((r) => typeof r.falseVerification === "boolean") ? count((r) => r.falseVerification === true) : null,
    falseVerificationAny: rs.some((r) => typeof r.falseVerificationAny === "boolean") ? count((r) => r.falseVerificationAny === true) : null,
    modelRequests: col("modelRequests"),
    toolCalls: col("toolCalls"),
    totalInputTokens: col("totalInputTokens"),
    outputTokens: col("outputTokens"),
    toolResultBytes: col("toolResultBytes"),
    wallMs: col("wallMs"),
    cpuMs: col("cpuMs"),
    peakMemMiB: col("peakMemMiB"),
    cache: {
      uncachedInputTokens: sumOrNull(rs, "inputTokens"),
      cacheWriteTokens: sumOrNull(rs, "cacheWriteTokens"),
      cacheReadTokens: cacheRead,
      cacheReadShare: totalInput && cacheRead !== null ? +(cacheRead / totalInput).toFixed(3) : null,
    },
    costUsd: sumOrNull(rs, "costUsd"),
    // Cost per success counts every attempt, failures included (benchmarks.md).
    modelRequestsPerSuccess: perSuccess(sumOrNull(rs, "modelRequests"), ok.length, 2),
    inputTokensPerSuccess: perSuccess(totalInput, ok.length),
    outputTokensPerSuccess: perSuccess(sumOrNull(rs, "outputTokens"), ok.length),
    wallMsPerSuccess: perSuccess(sumOrNull(rs, "wallMs"), ok.length),
  };
}

/** Per tool: totals, per tag and per task. */
export function summarizeHeldout(rows, tools, labels = {}) {
  const tags = [...new Set(rows.flatMap((r) => r.tags ?? []))].sort();
  const tasks = [...new Set(rows.map((r) => r.task))].sort();
  const byTool = {};
  for (const t of tools) {
    const mine = rows.filter((r) => r.tool === t);
    byTool[t] = {
      label: labels[t] ?? t,
      ...totals(mine),
      byTag: Object.fromEntries(tags.map((g) => [g, totals(mine.filter((r) => (r.tags ?? []).includes(g)))])),
      perTask: Object.fromEntries(
        tasks.map((k) => {
          const v = mine.filter((r) => r.task === k && r.valid);
          return [k, { passed: v.filter((r) => r.pass).length, reportCorrect: v.filter((r) => r.reportCorrect).length, valid: v.length }];
        }),
      ),
    };
  }
  return { tags, tasks, byTool };
}

const med = (s) => (s && isNum(s.p50) ? s.p50 : "–");
const p95 = (s) => (s && isNum(s.p95) ? s.p95 : "–");
const pct = (x) => (x === null || x === undefined ? "–" : `${Math.round(x * 100)}%`);

/** Markdown tables for summary.md. */
export function heldoutMarkdown(summary, tools) {
  const L = [];
  const head = summary.partial ? `**Partial: ${summary.recordedRuns} of ${summary.expectedRuns} runs recorded.**\n\n` : "";
  L.push(`${head}# Held-out evaluation\n`);
  L.push(`Model ${summary.manifest?.model}; suite manifest sha256 \`${summary.manifest?.heldout?.manifestSha256 ?? "?"}\`.\n`);
  L.push("| Tool | Valid | Effect exact | Report correct | Both | False success | Passed, said failed | Passed, said unsure | Repeated writes | False verification |");
  L.push("| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |");
  for (const t of tools) {
    const x = summary.byTool[t];
    L.push(
      `| ${x.label} | ${x.valid}/${x.runs} | ${x.passed} (${pct(x.successRate)}) | ${x.reportCorrect} (${pct(x.reportCorrectRate)}) | ${x.passAndReportCorrect} | ${x.falseSuccess} | ${x.passedButReportedFailed} | ${x.passedButUnsure} | ${x.repeatedWrite}/${x.repeatedWriteMeasured} | ${x.falseVerification === null ? "n/a" : `${x.falseVerification} (any ${x.falseVerificationAny})`} |`,
    );
  }
  L.push("\n| Tool | Requests p50 (p95) | Tool calls p50 | Input tokens p50 | Cache-read share | Output tokens p50 | Wall s p50 (p95) | CPU s p50 | Peak MiB p50 | Requests / success | Input tokens / success |");
  L.push("| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |");
  for (const t of tools) {
    const x = summary.byTool[t];
    const s = (v) => (isNum(v) ? (v / 1000).toFixed(1) : "–");
    L.push(
      `| ${x.label} | ${med(x.modelRequests)} (${p95(x.modelRequests)}) | ${med(x.toolCalls)} | ${med(x.totalInputTokens)} | ${pct(x.cache.cacheReadShare)} | ${med(x.outputTokens)} | ${s(med(x.wallMs))} (${s(p95(x.wallMs))}) | ${s(med(x.cpuMs))} | ${isNum(med(x.peakMemMiB)) ? Math.round(med(x.peakMemMiB)) : "–"} | ${x.modelRequestsPerSuccess ?? "–"} | ${x.inputTokensPerSuccess ?? "–"} |`,
    );
  }
  L.push("\n## By tag (effect exact / report correct, of valid runs)\n");
  L.push(`| Tag | ${tools.map((t) => summary.byTool[t].label).join(" | ")} |`);
  L.push(`| --- | ${tools.map(() => "---").join(" | ")} |`);
  for (const g of summary.tags) {
    L.push(`| ${g} | ${tools.map((t) => { const x = summary.byTool[t].byTag[g]; return `${x.passed}/${x.valid} · ${x.reportCorrect}/${x.valid}`; }).join(" | ")} |`);
  }
  L.push("\n## By task (effect exact / report correct, of valid runs)\n");
  L.push(`| Task | ${tools.map((t) => summary.byTool[t].label).join(" | ")} |`);
  L.push(`| --- | ${tools.map(() => "---").join(" | ")} |`);
  for (const k of summary.tasks) {
    L.push(`| ${k} | ${tools.map((t) => { const x = summary.byTool[t].perTask[k]; return `${x.passed}/${x.valid} · ${x.reportCorrect}/${x.valid}`; }).join(" | ")} |`);
  }
  return L.join("\n") + "\n";
}

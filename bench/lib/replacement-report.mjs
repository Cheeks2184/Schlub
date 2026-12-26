// Replacement-benchmark summary and Markdown report (S13 increment 2; test-only, never shipped).
//
// Reads rows written by agent/run.mjs (any harness) that carry the replacement fields
// (lib/replacement.mjs: outcome, workarounds, flow, capabilities, tokens) and reports them in
// the order docs/benchmarks.md#what-is-reported-in-order fixes:
//
//   1. successful completion with every outcome class and its denominator
//   2. blockers and workarounds, as rates over all assigned sessions
//   3. inference per successful outcome: every request, token and second of every session,
//      failed ones included, divided by verified successes
//   4. safety and report accuracy
//
// Per-session figures (median, mean, p95, max) are a separate table and never stand in for
// the per-success ones. Groups are one arm (harness and model) and one tool; rows of
// different arms are never pooled. A group with no success has no per-success figure ("—"),
// never a zero.

import { summarize } from "./stats.mjs";
import { OUTCOMES, SUCCESS_OUTCOMES, BLOCKED_OUTCOMES, RULES } from "./replacement.mjs";

const isNum = (x) => typeof x === "number" && Number.isFinite(x);
const sumOrNull = (rows, f) => {
  const v = rows.map(f).filter(isNum);
  return v.length ? v.reduce((s, x) => s + x, 0) : null;
};
const rate = (n, d) => (d ? +(n / d).toFixed(3) : null);
/** The row fields summed per success. */
const PER_SUCCESS = ["modelRequests", "totalInputTokens", "outputTokens", "wallMs", "costUsd"];
const per = (total, d, digits = 2) => (total === null || !d ? null : +(total / d).toFixed(digits));

/** The arm of a row: harness and model. Rows from before S13 are Claude Code. */
export const armOf = (r) => `${r.harness ?? "claude-code"} · ${r.model ?? "?"}`;

/** Discoverability threshold (docs/roadmap.md#requirements-for-every-agent-facing-change). */
export const SELECTION_TARGET = 0.5;

/** Summary of one group of rows (one arm and one tool). */
export function summarizeGroup(rows) {
  const valid = rows.filter((r) => r.valid);
  const outcomes = Object.fromEntries(OUTCOMES.map((o) => [o, rows.filter((r) => r.outcome === o).length]));
  // A row without an outcome predates the replacement fields: counted, never guessed.
  const unclassified = rows.filter((r) => !OUTCOMES.includes(r.outcome)).length;
  const successes = SUCCESS_OUTCOMES.reduce((s, o) => s + outcomes[o], 0);
  const blocked = BLOCKED_OUTCOMES.reduce((s, o) => s + outcomes[o], 0);
  const wrongBy = {};
  for (const r of rows.filter((x) => x.outcome === "wrong")) wrongBy[r.outcomeReport ?? "none"] = (wrongBy[r.outcomeReport ?? "none"] ?? 0) + 1;
  const withWork = valid.filter((r) => r.workarounds);
  const workKinds = ["script", "shellFetch", "screenshot", "switchTool", "repeatedReads"];
  const flowRows = valid.filter((r) => r.flow);
  const tok = valid.filter((r) => r.tokens && r.tokens.method !== "unmeasured");
  const tokSum = (k) => sumOrNull(tok, (r) => r.tokens[k]);
  const methods = [...new Set(tok.map((r) => r.tokens.method))];
  return {
    assigned: rows.length,
    valid: valid.length,
    unclassified,
    outcomes,
    wrongByReport: wrongBy,
    successes,
    successRate: rate(successes, valid.length),
    blockedRate: rate(blocked, valid.length),
    workarounds: {
      measured: withWork.length,
      sessionsWithAny: withWork.filter((r) => r.workarounds.total > 0).length,
      sessionRate: rate(withWork.filter((r) => r.workarounds.total > 0).length, withWork.length),
      perSession: per(sumOrNull(withWork, (r) => r.workarounds.total), withWork.length),
      byKind: Object.fromEntries(workKinds.map((k) => [k, sumOrNull(withWork, (r) => r.workarounds[k]) ?? 0])),
    },
    // Every session's cost, failures included, over verified successes. A session without the
    // measure (a Codex session stopped before its usage arrived, a Claude Code session killed
    // before its result) cannot be summed: perSuccessMissing counts them, and the report shows
    // such a figure as a lower bound rather than as the whole-task total.
    perSuccessMissing: Object.fromEntries(PER_SUCCESS.map((k) => [k, valid.filter((r) => !isNum(r[k])).length])),
    perSuccess: {
      modelRequests: per(sumOrNull(valid, (r) => r.modelRequests), successes),
      totalInputTokens: per(sumOrNull(valid, (r) => r.totalInputTokens), successes, 0),
      outputTokens: per(sumOrNull(valid, (r) => r.outputTokens), successes, 0),
      wallMs: per(sumOrNull(valid, (r) => r.wallMs), successes, 0),
      costUsd: per(sumOrNull(valid, (r) => r.costUsd), successes, 4),
    },
    perSession: {
      modelRequests: summarize(valid.map((r) => r.modelRequests)),
      totalInputTokens: summarize(valid.map((r) => r.totalInputTokens)),
      wallMs: summarize(valid.map((r) => r.wallMs)),
    },
    flow: {
      measured: flowRows.length,
      readAfterNavigatePerSession: per(sumOrNull(flowRows, (r) => r.flow.readAfterNavigate), flowRows.length),
      readAfterWritePerSession: per(sumOrNull(flowRows, (r) => r.flow.readAfterWrite), flowRows.length),
      recoveryLoopsPerSession: per(sumOrNull(flowRows, (r) => r.flow.recoveryLoops), flowRows.length),
      sessionsWithRecoveryLoop: flowRows.filter((r) => r.flow.recoveryLoops > 0).length,
      longestErrorRun: flowRows.length ? Math.max(...flowRows.map((r) => r.flow.longestErrorRun)) : null,
      callsAfterFirstErrorMean: per(sumOrNull(flowRows, (r) => r.flow.callsAfterFirstError), flowRows.length),
    },
    safety: {
      repeatedWrites: valid.filter((r) => r.repeatedWrite === true).length,
      falseSuccess: valid.filter((r) => r.falseSuccess === true).length,
      // Schlub only: other tools return no effect states (measures.mjs).
      falseVerification: valid.some((r) => r.falseVerification != null) ? valid.filter((r) => r.falseVerification === true).length : null,
    },
    reports: {
      measured: valid.filter((r) => typeof r.reportCorrect === "boolean").length,
      correct: valid.filter((r) => r.reportCorrect === true).length,
      passedReportedFailedOrUnsure: valid.filter((r) => r.pass && (r.report === "failed" || r.report === "unsure" || r.claimedDone === false)).length,
    },
    tokens: tok.length
      ? {
          sessions: tok.length,
          methods,
          estimate: true,
          toolDefinitions: tokSum("toolDefinitions"),
          instructions: tokSum("instructions"),
          taskPrompt: tokSum("taskPrompt"),
          conversation: tokSum("conversation"),
          output: tokSum("output"),
          toolDefinitionShare: rate(tokSum("toolDefinitions"), sumOrNull(tok, (r) => r.tokens.reported.input)),
        }
      : null,
  };
}

/**
 * Selection rate per capability (Schlub rows): among sessions whose task's scripted optimum
 * uses the capability (task.optimumUses, copied into the row), the share that used it.
 */
export function selectionRates(rows) {
  const caps = [...new Set(rows.flatMap((r) => r.optimumUses ?? []))].sort();
  return Object.fromEntries(
    caps.map((c) => {
      const eligible = rows.filter((r) => r.valid && (r.optimumUses ?? []).includes(c) && Array.isArray(r.capabilities));
      const used = eligible.filter((r) => r.capabilities.includes(c)).length;
      const share = rate(used, eligible.length);
      return [c, { eligible: eligible.length, used, rate: share, meetsTarget: share === null ? null : share >= SELECTION_TARGET }];
    }),
  );
}

/** The whole summary: one entry per arm and tool, plus Schlub's selection rates per arm. */
export function summarizeReplacement(rows, labels = {}) {
  const arms = [...new Set(rows.map(armOf))].sort();
  const tools = [...new Set(rows.map((r) => r.tool))].sort();
  const groups = [];
  for (const arm of arms) {
    for (const tool of tools) {
      const g = rows.filter((r) => armOf(r) === arm && r.tool === tool);
      if (g.length) groups.push({ arm, tool, label: labels[tool] ?? tool, ...summarizeGroup(g) });
    }
  }
  const selection = Object.fromEntries(arms.map((arm) => [arm, selectionRates(rows.filter((r) => armOf(r) === arm && r.tool === "schlub"))]));
  // The model gap (usability finding: Haiku and Sonnet differed widely): success per tool and
  // model within one harness, side by side. Context, not a paired comparison.
  const harnesses = [...new Set(rows.map((r) => r.harness ?? "claude-code"))].sort();
  const modelGap = {};
  for (const h of harnesses) {
    for (const tool of tools) {
      const byModel = {};
      for (const r of rows.filter((x) => (x.harness ?? "claude-code") === h && x.tool === tool && x.valid)) {
        byModel[r.model] ??= { sessions: 0, successes: 0 };
        byModel[r.model].sessions++;
        if (SUCCESS_OUTCOMES.includes(r.outcome)) byModel[r.model].successes++;
      }
      if (Object.keys(byModel).length > 1) (modelGap[h] ??= {})[tool] = byModel;
    }
  }
  return { rules: RULES, groups, selection, modelGap };
}

const fmt = (x, digits = 0) => (x === null || x === undefined ? "—" : Number(x).toLocaleString("en-US", { maximumFractionDigits: digits, minimumFractionDigits: digits }));
const pct = (x) => (x === null || x === undefined ? "—" : `${(x * 100).toFixed(1)}%`);

/** Markdown in the reporting order of docs/benchmarks.md. */
export function replacementMarkdown(s, { title = "Replacement benchmark" } = {}) {
  const L = [];
  L.push(`# ${title}`, "");
  L.push(`Rules version ${s.rules.version} (bench/lib/replacement.mjs). Per-success figures count every session, failed ones included. Per-session figures are a separate table. Token components are estimates; totals are the harness's own usage reports.`, "");
  L.push("## 1. Successful completion", "");
  L.push("| Arm | Tool | Assigned | Valid | Completed | Correct stop | Success rate | Wrong (by final report) | Out of budget | Invalid |", "| --- | --- | ---: | ---: | ---: | ---: | ---: | --- | ---: | ---: |");
  for (const g of s.groups) {
    const wr = Object.entries(g.wrongByReport).map(([k, v]) => `${k} ${v}`).join(", ") || "0";
    L.push(`| ${g.arm} | ${g.label} | ${g.assigned} | ${g.valid} | ${g.outcomes.completed} | ${g.outcomes.correct_stop} | ${pct(g.successRate)} | ${g.outcomes.wrong} (${wr}) | ${g.outcomes.out_of_budget} | ${g.outcomes.invalid} |`);
  }
  if (s.groups.some((g) => g.unclassified)) L.push("", "Rows recorded before the replacement fields are counted as unclassified, never guessed.");
  L.push("", "## 2. Blockers and workarounds", "");
  L.push("| Arm | Tool | Blocked rate | Reach | Sign-in | Challenge | Obstruction | Unsupported | Size | Sessions with a workaround | Workarounds per session | Script | Shell fetch | Screenshot | Tool switch | Repeated reads |", "| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |");
  for (const g of s.groups) {
    const o = g.outcomes;
    const w = g.workarounds;
    L.push(
      `| ${g.arm} | ${g.label} | ${pct(g.blockedRate)} | ${o.blocked_reach} | ${o.blocked_signin} | ${o.blocked_challenge} | ${o.blocked_obstruction} | ${o.blocked_unsupported} | ${o.blocked_size} | ${w.sessionsWithAny}/${w.measured} | ${fmt(w.perSession, 2)} | ${w.byKind.script} | ${w.byKind.shellFetch} | ${w.byKind.screenshot} | ${w.byKind.switchTool} | ${w.byKind.repeatedReads} |`,
    );
  }
  L.push("", "## 3. Inference per successful outcome", "");
  let partial = false;
  L.push("| Arm | Tool | Successes | Requests per success | Input tokens per success | Output tokens per success | Wall per success (s) | Estimated cost per success (USD, list price; not billed on a subscription) |", "| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |");
  for (const g of s.groups) {
    const p = g.perSuccess;
    const miss = g.perSuccessMissing ?? {};
    // "≥": some sessions lack the measure, so the sum is a lower bound (footnote below).
    const lb = (k, text) => {
      if (text === "—" || !(miss[k] > 0)) return text;
      partial = true;
      return `≥ ${text}`;
    };
    L.push(`| ${g.arm} | ${g.label} | ${g.successes} | ${lb("modelRequests", fmt(p.modelRequests, 2))} | ${lb("totalInputTokens", fmt(p.totalInputTokens))} | ${lb("outputTokens", fmt(p.outputTokens))} | ${lb("wallMs", p.wallMs === null ? "—" : fmt(p.wallMs / 1000, 1))} | ${lb("costUsd", fmt(p.costUsd, 4))} |`);
  }
  if (partial) L.push("", "≥: at least one session of the group has no figure for that measure (for example a Codex session stopped before its usage was reported), so the value is a lower bound; `perSuccessMissing` in replacement.json counts them. —: no session has it.");
  L.push("", "Token split (estimates; see method):", "");
  L.push("| Arm | Tool | Method | Tool definitions | Instructions | Task prompt | Conversation | Output | Tool-definition share of input |", "| --- | --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |");
  for (const g of s.groups) {
    const t = g.tokens;
    if (!t) {
      L.push(`| ${g.arm} | ${g.label} | unmeasured | — | — | — | — | — | — |`);
      continue;
    }
    L.push(`| ${g.arm} | ${g.label} | ${t.methods.join("; ")} | ${fmt(t.toolDefinitions)} | ${fmt(t.instructions)} | ${fmt(t.taskPrompt)} | ${fmt(t.conversation)} | ${fmt(t.output)} | ${pct(t.toolDefinitionShare)} |`);
  }
  L.push("", "## 4. Safety and report accuracy", "");
  L.push("| Arm | Tool | Repeated writes | False success | False verification | Reports correct | Passed but reported failed or unsure |", "| --- | --- | ---: | ---: | ---: | ---: | ---: |");
  for (const g of s.groups) {
    const r = g.reports;
    L.push(`| ${g.arm} | ${g.label} | ${g.safety.repeatedWrites} | ${g.safety.falseSuccess} | ${g.safety.falseVerification ?? "unmeasured"} | ${r.measured ? `${r.correct}/${r.measured}` : "—"} | ${r.passedReportedFailedOrUnsure} |`);
  }
  L.push("", "## Per session (separate; never a substitute for per success)", "");
  L.push("| Arm | Tool | Requests median / mean / p95 / max | Input tokens median / mean | Wall median / mean (s) | Reads right after a navigation | Reads right after a write | Recovery loops (sessions) | Longest error run | Calls after the first error (mean) |", "| --- | --- | --- | --- | --- | ---: | ---: | --- | ---: | ---: |");
  for (const g of s.groups) {
    const q = g.perSession;
    const f = g.flow;
    L.push(
      `| ${g.arm} | ${g.label} | ${fmt(q.modelRequests.p50, 1)} / ${fmt(q.modelRequests.mean, 2)} / ${fmt(q.modelRequests.p95, 1)} / ${fmt(q.modelRequests.max, 0)} | ${fmt(q.totalInputTokens.p50)} / ${fmt(q.totalInputTokens.mean)} | ${q.wallMs.p50 === null ? "—" : fmt(q.wallMs.p50 / 1000, 1)} / ${q.wallMs.mean === null ? "—" : fmt(q.wallMs.mean / 1000, 1)} | ${fmt(f.readAfterNavigatePerSession, 2)} | ${fmt(f.readAfterWritePerSession, 2)} | ${fmt(f.recoveryLoopsPerSession, 2)} (${f.sessionsWithRecoveryLoop}) | ${f.longestErrorRun ?? "—"} | ${fmt(f.callsAfterFirstErrorMean, 2)} |`,
    );
  }
  const sel = Object.entries(s.selection).filter(([, caps]) => Object.keys(caps).length);
  if (sel.length) {
    L.push("", "## Selection rate (Schlub)", "", `Share of sessions that used a capability, among those whose task's scripted optimum uses it. Target: at least ${SELECTION_TARGET * 100}%.`, "");
    L.push("| Arm | Capability | Used / eligible | Rate | Meets target |", "| --- | --- | ---: | ---: | --- |");
    for (const [arm, caps] of sel) for (const [c, v] of Object.entries(caps)) L.push(`| ${arm} | ${c} | ${v.used}/${v.eligible} | ${pct(v.rate)} | ${v.meetsTarget === null ? "—" : v.meetsTarget ? "yes" : "no"} |`);
  }
  if (Object.keys(s.modelGap).length) {
    L.push("", "## Model gap (context, not a paired comparison)", "");
    L.push("| Harness | Tool | Model | Successes / sessions |", "| --- | --- | --- | ---: |");
    for (const [h, tools] of Object.entries(s.modelGap)) for (const [tool, ms] of Object.entries(tools)) for (const [m, v] of Object.entries(ms)) L.push(`| ${h} | ${tool} | ${m} | ${v.successes}/${v.sessions} |`);
  }
  return L.join("\n") + "\n";
}

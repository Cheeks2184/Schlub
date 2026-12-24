// Paired comparison of agent-layer arms (test-only, never shipped).
//
// An experiment arm (EXPERIMENTS=scoped-reads, ...) runs Schlub only: the other tools do not
// change with a Schlub switch, so rerunning them would spend model usage for no information.
// This module pairs each arm's Schlub rows with the default arm's Schlub rows of the same
// commit, by (task, seed), and reports the paired differences. The competitors' rows are taken
// from the default arm unchanged and shown as reference context, never as paired data.
//
// Statistics follow docs/benchmarks.md ("Run protocol" 5): the 95% interval of a mean paired
// difference comes from a task-cluster bootstrap (tasks are resampled with all their seeds
// together, because seeds of one task are not independent). The generator is seeded, so the
// same rows give the same interval. With few tasks the interval is wide; the report says when
// it is too small to support a claim instead of hiding that.

import { mulberry32 } from "./prng.mjs";
import { summarize } from "./stats.mjs";
import { countKnown, rowSuite } from "./measures.mjs";

/** Measures compared per pair. `pass` is 0/1, so its mean difference is the success-rate change. */
export const PAIRED_MEASURES = [
  { key: "pass", label: "Success (rate change, points)", scale: 100, digits: 1, fromRow: (r) => (r.pass ? 1 : 0) },
  { key: "modelRequests", label: "Model requests", digits: 2 },
  { key: "totalInputTokens", label: "Input tokens", digits: 0 },
  { key: "inputTokens", label: "Uncached input tokens", digits: 0 },
  { key: "outputTokens", label: "Output tokens", digits: 0 },
  { key: "toolCalls", label: "Tool calls", digits: 2 },
  { key: "wallMs", label: "Wall time (ms)", digits: 0 },
  { key: "costUsd", label: "Cost (USD)", digits: 4 },
  // Write-delta counts (measures.mjs writeDeltaFields). They are per-run counts, not costs: an arm
  // that delivers deltas should show a positive difference in deltas delivered, and a negative one
  // in observes after a write is the saved turn. Reading them as savings would be wrong.
  { key: "writingActs", label: "Writing acts (count per run)", digits: 2 },
  { key: "deltasDelivered", label: "Deltas delivered (count per run)", digits: 2 },
  { key: "observeAfterWrite", label: "Observes right after a write (count per run)", digits: 2 },
];

const BOOTSTRAP_RESAMPLES = 2000;
const BOOTSTRAP_SEED = 20261223;
/** Fewer distinct tasks than this and the interval is reported as not supporting a claim. */
export const MIN_TASKS_FOR_CLAIM = 5;

const key = (r) => `${r.task}|${r.seed}`;
const isNum = (x) => typeof x === "number" && Number.isFinite(x);

/**
 * Pairs arm rows with base rows (both Schlub, both valid) by task and seed. Unpaired rows on
 * either side are counted, never silently dropped from the report.
 */
export function pairRows(baseRows, armRows) {
  const base = new Map(baseRows.filter((r) => r.valid).map((r) => [key(r), r]));
  const pairs = [];
  const unpairedArm = [];
  for (const r of armRows.filter((x) => x.valid)) {
    const b = base.get(key(r));
    if (b) pairs.push({ task: r.task, seed: r.seed, base: b, arm: r });
    else unpairedArm.push(key(r));
  }
  const armKeys = new Set(pairs.map((p) => key(p)));
  const unpairedBase = [...base.keys()].filter((k) => !armKeys.has(k));
  return { pairs, unpairedArm, unpairedBase };
}

/** Mean paired difference (arm - base) with a task-cluster bootstrap 95% interval. */
export function pairedDifference(pairs, measure, { resamples = BOOTSTRAP_RESAMPLES, seed = BOOTSTRAP_SEED } = {}) {
  const get = measure.fromRow ?? ((r) => r[measure.key]);
  const diffs = pairs
    .map((p) => ({ task: p.task, d: isNum(get(p.arm)) && isNum(get(p.base)) ? get(p.arm) - get(p.base) : null }))
    .filter((x) => x.d !== null);
  if (!diffs.length) return { n: 0, tasks: 0, mean: null, lo: null, hi: null };
  const byTask = new Map();
  for (const x of diffs) byTask.set(x.task, [...(byTask.get(x.task) ?? []), x.d]);
  const clusters = [...byTask.values()];
  const meanOf = (groups) => {
    let s = 0;
    let k = 0;
    for (const g of groups) for (const d of g) (s += d), (k += 1);
    return s / k;
  };
  const mean = meanOf(clusters);
  const rand = mulberry32(seed);
  const stats = [];
  for (let i = 0; i < resamples; i++) {
    const draw = [];
    for (let j = 0; j < clusters.length; j++) draw.push(clusters[Math.floor(rand() * clusters.length)]);
    stats.push(meanOf(draw));
  }
  stats.sort((a, b) => a - b);
  const at = (q) => stats[Math.min(stats.length - 1, Math.max(0, Math.floor(q * stats.length)))];
  return { n: diffs.length, tasks: clusters.length, mean, lo: at(0.025), hi: at(0.975) };
}

/** Totals for one set of Schlub rows: successes and per-success cost, counting every attempt. */
function armTotals(rows) {
  const rs = rows.filter((r) => r.valid);
  const ok = rs.filter((r) => r.pass).length;
  const sum = (k) => (rs.some((r) => isNum(r[k])) ? rs.reduce((s, r) => s + (isNum(r[k]) ? r[k] : 0), 0) : null);
  const per = (k, d = 0) => (sum(k) === null || !ok ? null : +(sum(k) / ok).toFixed(d));
  const totalIn = sum("totalInputTokens");
  const cacheRead = sum("cacheReadTokens");
  return {
    runs: rs.length,
    passed: ok,
    modelRequestsPerSuccess: per("modelRequests", 2),
    inputTokensPerSuccess: per("totalInputTokens"),
    outputTokensPerSuccess: per("outputTokens"),
    costUsdPerSuccess: per("costUsd", 4),
    cacheReadShare: totalIn && cacheRead !== null ? +(cacheRead / totalIn).toFixed(3) : null,
    wallMs: summarize(rs.map((r) => r.wallMs).filter(isNum)),
    falseSuccess: rs.filter((r) => r.falseSuccess === true).length,
    falseVerification: countKnown(rs.map((r) => r.falseVerification)),
    falseVerificationAny: countKnown(rs.map((r) => r.falseVerificationAny)),
    repeatedWrite: countKnown(rs.map((r) => r.repeatedWrite)),
    passedButReportedFailed: countKnown(rs.map((r) => r.passedButReportedFailed)),
  };
}

/**
 * Checks that an arm may be paired with the base: same model, and the arm's Schlub rows are
 * the only thing that differs. Returns a list of problems; a non-empty list refuses the pairing.
 */
export function compatibility(baseManifest, armManifest) {
  const problems = [];
  if (baseManifest.model !== armManifest.model) problems.push(`model ${armManifest.model} differs from the base's ${baseManifest.model}`);
  if ((baseManifest.schlubExperiments ?? []).length) problems.push(`the base is itself an experiment arm (${baseManifest.schlubExperiments.join(", ")})`);
  if (!(armManifest.schlubExperiments ?? []).length) problems.push("the arm has no Schlub experiment, so there is nothing to compare");
  const b = baseManifest.binaries ?? {};
  const a = armManifest.binaries ?? {};
  if (b.schlub?.sha256 && a.schlub?.sha256 && b.schlub.sha256 !== a.schlub.sha256) problems.push("the Schlub binaries differ (another commit or build): compare arms of one build only");
  if (b.fixture?.sha256 && a.fixture?.sha256 && b.fixture.sha256 !== a.fixture.sha256) problems.push("the fixture binaries differ");
  if ((baseManifest.suite ?? "headline") !== (armManifest.suite ?? "headline")) problems.push(`suite ${armManifest.suite} differs from the base's ${baseManifest.suite}`);
  return problems;
}

/**
 * The comparison: per arm, the paired differences against the base's Schlub rows, both arms'
 * totals, and the base's other tools as unchanged reference rows.
 */
export function compareArms({ base, arms }) {
  const baseSchlub = base.rows.filter((r) => r.tool === "schlub");
  const reference = {};
  for (const r of base.rows.filter((x) => x.tool !== "schlub" && x.valid)) (reference[r.tool] ??= []).push(r);
  const out = {
    base: { dir: base.label, manifest: base.manifest, schlub: armTotals(baseSchlub) },
    reference: Object.fromEntries(Object.entries(reference).map(([t, rs]) => [t, armTotals(rs)])),
    arms: [],
  };
  for (const arm of arms) {
    const problems = compatibility(base.manifest, arm.manifest);
    const schlub = arm.rows.filter((r) => r.tool === "schlub");
    const entry = { dir: arm.label, experiments: arm.manifest.schlubExperiments ?? [], problems, schlub: armTotals(schlub) };
    if (!problems.length) {
      const p = pairRows(baseSchlub, schlub);
      entry.pairs = p.pairs.length;
      entry.unpairedArm = p.unpairedArm;
      entry.unpairedBase = p.unpairedBase;
      entry.suites = [...new Set(p.pairs.map((x) => rowSuite(x.arm)))];
      entry.differences = Object.fromEntries(PAIRED_MEASURES.map((m) => [m.key, pairedDifference(p.pairs, m)]));
    }
    out.arms.push(entry);
  }
  return out;
}

const fmt = (x, d = 0) => (x == null ? "n/a" : Number(x).toLocaleString("en-US", { maximumFractionDigits: d, minimumFractionDigits: d }));
const pct = (x) => (x == null ? "n/a" : `${Math.round(x * 100)}%`);
const cnt = (c) => (c.known ? `${c.yes}/${c.known}${c.unmeasured ? ` (${c.unmeasured} unmeasured)` : ""}` : "n/a");

/** Markdown for compareArms output. */
export function compareMarkdown(c) {
  const out = [];
  const m = c.base.manifest;
  out.push(`Paired comparison of Schlub experiment arms against the default arm (\`${c.base.dir}\`). Model ${m.model}. Pilot: not powered; see bench/README.md#experiment-arms.`, "");
  out.push("| Arm | Runs | Success | Model requests per success | Input tokens per success | Output tokens per success | Cost per success (USD) | Cache-read share | Wall p50 / p95 (s) | False success | False verification | Any verified commit, write missing | Repeated write | Passed but reported failed |");
  out.push("| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |");
  const row = (label, t) =>
    `| ${label} | ${t.runs} | ${t.passed}/${t.runs} | ${fmt(t.modelRequestsPerSuccess, 2)} | ${fmt(t.inputTokensPerSuccess)} | ${fmt(t.outputTokensPerSuccess)} | ${fmt(t.costUsdPerSuccess, 4)} | ${pct(t.cacheReadShare)} | ${fmt((t.wallMs.p50 ?? 0) / 1000, 1)} / ${fmt((t.wallMs.p95 ?? 0) / 1000, 1)} | ${t.falseSuccess} | ${cnt(t.falseVerification)} | ${cnt(t.falseVerificationAny)} | ${cnt(t.repeatedWrite)} | ${cnt(t.passedButReportedFailed)} |`;
  out.push(row("Schlub, default", c.base.schlub));
  for (const a of c.arms) out.push(row(`Schlub + ${a.experiments.join(" + ") || "?"}`, a.schlub));
  for (const [tool, t] of Object.entries(c.reference)) out.push(row(`${tool} (reference, from the default arm; not rerun)`, t));
  for (const a of c.arms) {
    out.push("", `#### Schlub + ${a.experiments.join(" + ")} minus Schlub default (paired by task and seed)`, "");
    if (a.problems.length) {
      out.push(`Not compared: ${a.problems.join("; ")}.`);
      continue;
    }
    out.push(`${a.pairs} pairs${a.unpairedArm.length ? `; arm runs without a base run: ${a.unpairedArm.join(", ")}` : ""}${a.unpairedBase.length ? `; base runs without an arm run: ${a.unpairedBase.length}` : ""}.`, "");
    out.push("| Measure | Mean difference | 95% interval (task-cluster bootstrap) | Pairs | Tasks |", "| --- | ---: | --- | ---: | ---: |");
    for (const meas of PAIRED_MEASURES) {
      const d = a.differences[meas.key];
      const s = meas.scale ?? 1;
      const interval = d.lo == null ? "n/a" : `${fmt(d.lo * s, meas.digits)} to ${fmt(d.hi * s, meas.digits)}${d.tasks < MIN_TASKS_FOR_CLAIM ? " (too few tasks for a claim)" : ""}`;
      out.push(`| ${meas.label} | ${d.mean == null ? "n/a" : fmt(d.mean * s, meas.digits)} | ${interval} | ${d.n} | ${d.tasks} |`);
    }
  }
  out.push("", "Negative differences are savings for the arm. An interval that includes zero is inconclusive. Adoption also needs no new safety failure (docs/benchmarks.md, Experiments that guide v1).");
  out.push("The write-delta rows are counts, not savings: a write-delta arm should show more deltas delivered than the default, and fewer observes right after a write.");
  return out.join("\n") + "\n";
}

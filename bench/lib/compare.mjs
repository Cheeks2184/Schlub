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
//
// Cross-build mode (compare.mjs --cross-build) pairs two builds of Schlub instead of an arm
// with its default. The base and the arm may then have different commits and Schlub binaries,
// which is the point of the comparison. Everything else must still match: model, suite, seed
// values, task set, held-out suite, fixture binary, and the same Schlub experiments on both
// sides (none, for a plain build comparison). Both builds must record a clean commit and a
// Schlub binary hash, so the output can name what was compared. The difference is always
// arm minus base. Default mode is unchanged: same refusals, same output bytes.

import { readFileSync, existsSync } from "node:fs";
import { basename, join, resolve } from "node:path";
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

// Default bootstrap settings. The defaults are fixed so that default-mode output never changes.
// Cross-build runs can pass other values (compare.mjs --resamples, --bootstrap-seed); the values
// used are always written to the output in that case.
const BOOTSTRAP_RESAMPLES = 2000;
const BOOTSTRAP_SEED = 20261223;
export const BOOTSTRAP_DEFAULTS = Object.freeze({ resamples: BOOTSTRAP_RESAMPLES, seed: BOOTSTRAP_SEED });
/** Written to the output next to every interval that was computed with the bootstrap below. */
export const BOOTSTRAP_METHOD =
  "task-cluster bootstrap: tasks resampled with all their seeds; statistic = pair-weighted mean of the resampled draw; interval = 2.5th and 97.5th percentiles of the resampled means";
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

/**
 * Mean paired difference (arm - base) with a task-cluster bootstrap 95% interval.
 *
 * Method, checked against evidence/pre-s6/numbers.json ("statistics"):
 *   - each task is one cluster holding all of its paired differences (all its seeds);
 *   - one resample draws as many clusters as there are tasks, with replacement, using the
 *     seeded generator in order (one draw per cluster slot, index = floor(u * tasks));
 *   - the statistic is the pair-weighted mean of the drawn clusters: the sum of every drawn
 *     difference divided by the number of drawn differences (not the mean of task means);
 *   - the interval takes the entries at floor(0.025 * resamples) and floor(0.975 * resamples)
 *     of the sorted resampled means (nearest rank; no interpolation).
 * The point estimates match numbers.json at its published precision. The published interval
 * bounds do not all match this method at that precision (see bench/lib/reproduce-pre-s6.mjs).
 */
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
 *
 * With { crossBuild: true } the rules are those of a build comparison (see the header): the
 * commit and Schlub binary may differ, the arm needs no experiment, and the other checks are
 * stricter (seed values, task set, held-out suite, clean recorded commits). Default mode is
 * the original check below, plus the equal-limits check both modes share (limitProblems).
 */
export function compatibility(baseManifest, armManifest, { crossBuild = false, allowFixtureChange = false } = {}) {
  if (crossBuild) return crossBuildCompatibility(baseManifest, armManifest, { allowFixtureChange });
  const problems = [];
  if (baseManifest.model !== armManifest.model) problems.push(`model ${armManifest.model} differs from the base's ${baseManifest.model}`);
  if ((baseManifest.schlubExperiments ?? []).length) problems.push(`the base is itself an experiment arm (${baseManifest.schlubExperiments.join(", ")})`);
  if (!(armManifest.schlubExperiments ?? []).length) problems.push("the arm has no Schlub experiment, so there is nothing to compare");
  const b = baseManifest.binaries ?? {};
  const a = armManifest.binaries ?? {};
  if (b.schlub?.sha256 && a.schlub?.sha256 && b.schlub.sha256 !== a.schlub.sha256) problems.push("the Schlub binaries differ (another commit or build): compare arms of one build only");
  if (b.fixture?.sha256 && a.fixture?.sha256 && b.fixture.sha256 !== a.fixture.sha256) problems.push("the fixture binaries differ");
  if ((baseManifest.suite ?? "headline") !== (armManifest.suite ?? "headline")) problems.push(`suite ${armManifest.suite} differs from the base's ${baseManifest.suite}`);
  // Added in S13: equal session limits (refuses only pairs whose limits differ).
  problems.push(...limitProblems(baseManifest, armManifest));
  problems.push(...promptProblems(baseManifest, armManifest));
  return problems;
}

/**
 * Whether two jobs ran the same seeds. Since S13 a manifest records the seeds of each task
 * (seedsByTask), whichever option chose them; older manifests record seedValues only when
 * --seed-values replaced the tasks' own lists. Each side is read by the best record both have.
 * Neither record on either side means the seeds cannot be shown to match: refused, not assumed.
 */
function seedProblem(b, a) {
  if (b.seedsByTask && a.seedsByTask) {
    const tb = Object.keys(b.seedsByTask);
    if (!sameMembers(tb, Object.keys(a.seedsByTask)) || tb.some((t) => !sameMembers(b.seedsByTask[t], a.seedsByTask[t]))) return "the seed values differ";
    return null;
  }
  if (b.seedValues || a.seedValues) return sameMembers(b.seedValues, a.seedValues) ? null : "the seed values differ";
  return "the seeds each job ran are not recorded (a job from before S13 needs --seed-values)";
}

/** Two lists with the same members, in any order. A missing list is never the same. */
function sameMembers(x, y) {
  if (!Array.isArray(x) || !Array.isArray(y) || x.length !== y.length) return false;
  const a = x.map(String).sort();
  const b = y.map(String).sort();
  return a.every((v, i) => v === b[i]);
}

/**
 * Cross-build refusals: what must match between two builds, and what must be recorded.
 * The fixture binary is the one check --allow-fixture-change can relax. It is the test site, so
 * a changed fixture is accepted only on request, and the output then says so (crossBuildRecord).
 */
function crossBuildCompatibility(b, a, { allowFixtureChange = false } = {}) {
  const problems = [];
  // Each build must name its commit and Schlub binary, and must not be a dirty checkout whose
  // binary could come from uncommitted code.
  for (const [side, m] of [["base", b], ["arm", a]]) {
    if (!m.repo?.commit) problems.push(`the ${side} build records no commit`);
    else if (m.repo.dirty) problems.push(`the ${side} build (${m.repo.commit.slice(0, 8)}) was built from a dirty tree, so its binary cannot be tied to one commit`);
    if (!m.binaries?.schlub?.sha256) problems.push(`the ${side} build records no Schlub binary hash`);
  }
  if (b.model !== a.model) problems.push(`model ${a.model} differs from the base's ${b.model}`);
  if ((b.suite ?? "headline") !== (a.suite ?? "headline")) problems.push(`suite ${a.suite} differs from the base's ${b.suite}`);
  if (!sameMembers(b.tasks, a.tasks)) problems.push("the task set differs");
  const seeds = seedProblem(b, a);
  if (seeds) problems.push(seeds);
  if (JSON.stringify(b.heldout ?? null) !== JSON.stringify(a.heldout ?? null)) problems.push("the held-out suite differs");
  // A build comparison has no experiment on the base. Both sides must run the same experiments,
  // so the difference shown is the build's and not an experiment's.
  if ((b.schlubExperiments ?? []).length) problems.push(`the base is itself an experiment arm (${b.schlubExperiments.join(", ")})`);
  const experiments = (m) => [...(m.schlubExperiments ?? [])].sort().join(" + ") || "none";
  if (experiments(b) !== experiments(a)) problems.push(`the arm's Schlub experiments (${experiments(a)}) differ from the base's (${experiments(b)}): a build comparison needs the same experiments on both builds`);
  // The fixture is the test site. A different fixture binary may serve different pages, so the
  // tasks would not be the same environment. This check is the same as in default mode.
  // A sealed suite brings its own in-process fixture and records no fixture binary
  // (agent/run.mjs); its manifest hash, already required to match above, is the fixture's
  // identity. Development suites need the binary hash.
  const fb = b.binaries?.fixture?.sha256;
  const fa = a.binaries?.fixture?.sha256;
  const sealed = !!b.heldout?.manifestSha256 && b.heldout.manifestSha256 === a.heldout?.manifestSha256;
  if (sealed && !fb && !fa) {
    // the sealed suite's manifest identifies the test site
  } else if (!fb || !fa) problems.push("a fixture binary hash is not recorded");
  else if (fb !== fa && !allowFixtureChange) problems.push("the fixture binaries differ (the test site changed between the builds)");
  problems.push(...limitProblems(b, a));
  problems.push(...promptProblems(b, a));
  return problems;
}

/**
 * The session limits two jobs ran under must be the same, or a difference in success or cost
 * could come from the limits rather than the build or experiment. A field a manifest predates
 * reads as null, so two older jobs still pair, but an older job does not pair with one that ran
 * under a limit it lacked.
 */
/**
 * Added after the S13 review (PR #21): both jobs must ask for the same kind of final report and
 * send the same base prompt. The three-way mode tells the agent it may answer `unsure` and grades
 * reports differently, so a binary job and a three-way job differ in more than the build or the
 * experiment. A manifest without reportMode is a binary job (agent/run.mjs writes the field only in
 * three-way mode). The base prompt is compared only when both manifests record it (since S13).
 */
export function promptProblems(b, a) {
  const problems = [];
  const mode = (m) => m.reportMode ?? "binary";
  if (mode(b) !== mode(a)) problems.push(`the report mode differs (${mode(a)} against the base's ${mode(b)}): the agents were asked for different final reports`);
  else if (typeof b.basePrompt === "string" && typeof a.basePrompt === "string" && b.basePrompt !== a.basePrompt) problems.push("the base prompt differs");
  return problems;
}

export function limitProblems(b, a) {
  const of = (m) => ({
    harness: m.harness ?? "claude-code",
    "tool-call or turn limit": m.limits?.toolCalls ?? m.maxTurns ?? null,
    "time limit": m.limits?.timeoutMs ?? m.timeoutMs ?? null,
    "estimated-cost limit": m.limits?.claudeMaxBudgetUsdEstimate ?? null,
    "Codex reasoning effort": m.codexEffort ?? null,
    "Codex sandbox": m.codex?.sandbox ?? null,
    // The agent harness and the browser engine: a change in either would confound a build
    // comparison (or an arm's), so recorded versions must match. Manifests before S13 record
    // the Claude Code version as `claude`.
    "harness version": m.harnessVersion ?? m.claude ?? null,
    "Chrome version": m.chrome ?? null,
  });
  const x = of(b);
  const y = of(a);
  return Object.keys(x).filter((k) => x[k] !== y[k]).map((k) => `the ${k} differs (${JSON.stringify(y[k])} against the base's ${JSON.stringify(x[k])})`);
}

/**
 * Bootstrap settings for one comparison. `bootstrap` is undefined for default-mode runs with no
 * explicit options; those keep the constants and write nothing new to the output.
 */
function resolveBootstrap(bootstrap) {
  const resamples = bootstrap?.resamples ?? BOOTSTRAP_RESAMPLES;
  const seed = bootstrap?.seed ?? BOOTSTRAP_SEED;
  return { resamples, seed };
}

/** The build identity written to the output in cross-build mode: commit and binary hashes. */
function buildRecord(job) {
  return {
    dir: job.label,
    commit: job.manifest.repo?.commit ?? null,
    schlubSha256: job.manifest.binaries?.schlub?.sha256 ?? null,
    fixtureSha256: job.manifest.binaries?.fixture?.sha256 ?? null,
  };
}

/**
 * The cross-build record: both builds' identities, whether each arm's fixture differs from the
 * base's, and, for each changed fixture, the notice the output must show. The notice names both
 * fixture hashes and both commits. It is written only when the fixture differs, and it states only
 * the fixture decision: an arm refused for another reason keeps the notice and lists that reason
 * in its own problems.
 */
function crossBuildRecord(base, arms, allowFixtureChange) {
  const baseRecord = buildRecord(base);
  const armRecords = arms.map((job) => {
    const b = baseRecord.fixtureSha256;
    const f = job.manifest.binaries?.fixture?.sha256 ?? null;
    const changed = b !== null && f !== null && b !== f;
    const rec = { ...buildRecord(job), fixtureChanged: changed };
    if (changed) {
      rec.fixtureNotice = {
        title: "Fixture changed between builds",
        detail:
          `Base fixture SHA-256 ${b} (commit ${baseRecord.commit ?? "not recorded"}); ` +
          `arm ${job.label} fixture SHA-256 ${f} (commit ${rec.commit ?? "not recorded"}). ` +
          "The test site differs, so the tasks may not be the same environment. " +
          // The notice states only the fixture decision. Any other reason an arm is refused is listed
          // in that arm's own problems, so the notice never claims a comparison that did not happen.
          (allowFixtureChange ? "Accepted because --allow-fixture-change was given." : "Not compared: the fixture binaries differ (no --allow-fixture-change)."),
      };
    }
    return rec;
  });
  return {
    difference: "arm minus base",
    allowFixtureChange,
    fixtureChanged: armRecords.some((x) => x.fixtureChanged),
    base: baseRecord,
    arms: armRecords,
  };
}

/**
 * The comparison: per arm, the paired differences against the base's Schlub rows, both arms'
 * totals, and the base's other tools as unchanged reference rows.
 *
 * Options (all optional; omitting them gives the original output exactly):
 *   crossBuild  compare builds instead of an arm with its default (see the header); adds a
 *               `crossBuild` record naming both commits and Schlub binary hashes.
 *   bootstrap   { resamples, seed } for the interval; when given, or in cross-build mode, the
 *               values are recorded in the output as `bootstrap`.
 *   allowFixtureChange  cross-build only: accept a differing fixture binary. The output then
 *               carries a "Fixture changed between builds" notice with both hashes and commits.
 */
export function compareArms({ base, arms }, { crossBuild = false, bootstrap, allowFixtureChange = false } = {}) {
  const boot = resolveBootstrap(bootstrap);
  const baseSchlub = base.rows.filter((r) => r.tool === "schlub");
  const reference = {};
  for (const r of base.rows.filter((x) => x.tool !== "schlub" && x.valid)) (reference[r.tool] ??= []).push(r);
  const out = {
    ...(crossBuild ? { crossBuild: crossBuildRecord(base, arms, allowFixtureChange) } : {}),
    ...(crossBuild || bootstrap !== undefined ? { bootstrap: { ...boot, method: BOOTSTRAP_METHOD } } : {}),
    base: { dir: base.label, manifest: base.manifest, schlub: armTotals(baseSchlub) },
    reference: Object.fromEntries(Object.entries(reference).map(([t, rs]) => [t, armTotals(rs)])),
    arms: [],
  };
  for (const arm of arms) {
    const problems = compatibility(base.manifest, arm.manifest, { crossBuild, allowFixtureChange });
    const schlub = arm.rows.filter((r) => r.tool === "schlub");
    const entry = { dir: arm.label, experiments: arm.manifest.schlubExperiments ?? [], problems, schlub: armTotals(schlub) };
    if (!problems.length) {
      const p = pairRows(baseSchlub, schlub);
      entry.pairs = p.pairs.length;
      entry.unpairedArm = p.unpairedArm;
      entry.unpairedBase = p.unpairedBase;
      entry.suites = [...new Set(p.pairs.map((x) => rowSuite(x.arm)))];
      entry.differences = Object.fromEntries(PAIRED_MEASURES.map((m) => [m.key, pairedDifference(p.pairs, m, boot)]));
    }
    out.arms.push(entry);
  }
  return out;
}

/**
 * Reads one agent job directory (runs.jsonl and manifest.json). A missing file is an error, so
 * a wrong path is refused rather than compared as an empty arm.
 */
export function loadJob(dir) {
  const d = resolve(dir);
  for (const f of ["runs.jsonl", "manifest.json"]) if (!existsSync(join(d, f))) throw new Error(`${d} has no ${f}: not an agent job directory`);
  return {
    label: basename(d),
    manifest: JSON.parse(readFileSync(join(d, "manifest.json"), "utf8")),
    rows: readFileSync(join(d, "runs.jsonl"), "utf8").split("\n").filter(Boolean).map((l) => JSON.parse(l)),
  };
}

/** A whole number from `min` to `max`, or an error that names the flag. */
function intArg(flag, value, min, max) {
  const n = Number(value);
  if (value === undefined || value === "" || !Number.isInteger(n) || n < min || n > max) {
    throw new Error(`${flag} needs a whole number from ${min} to ${max}, got ${value ?? "nothing"}`);
  }
  return n;
}

/**
 * Parses compare.mjs arguments. Unknown arguments throw, as before. The bootstrap options are
 * checked here so that a mistyped value cannot silently produce a degenerate interval.
 */
export function parseCompareArgs(argv) {
  const a = { base: null, arms: [], out: null, crossBuild: false, allowFixtureChange: false, bootstrap: undefined };
  const boot = {};
  for (let i = 0; i < argv.length; i++) {
    if (argv[i] === "--base") a.base = argv[++i];
    else if (argv[i] === "--arm") a.arms.push(argv[++i]);
    else if (argv[i] === "--out") a.out = argv[++i];
    else if (argv[i] === "--cross-build") a.crossBuild = true;
    else if (argv[i] === "--allow-fixture-change") a.allowFixtureChange = true;
    else if (argv[i] === "--resamples") boot.resamples = intArg("--resamples", argv[++i], 1, 1_000_000);
    else if (argv[i] === "--bootstrap-seed") boot.seed = intArg("--bootstrap-seed", argv[++i], 0, 4294967295);
    else throw new Error(`unknown argument ${argv[i]}`);
  }
  if (!a.base || !a.arms.length || !a.out) throw new Error("usage: node compare.mjs --base DIR --arm DIR [--arm DIR ...] --out DIR");
  // The fixture exception is a cross-build decision. Given alone it would do nothing, so refuse it.
  if (a.allowFixtureChange && !a.crossBuild) throw new Error("--allow-fixture-change applies only with --cross-build");
  if (Object.keys(boot).length) a.bootstrap = boot;
  return a;
}

const fmt = (x, d = 0) => (x == null ? "n/a" : Number(x).toLocaleString("en-US", { maximumFractionDigits: d, minimumFractionDigits: d }));
const pct = (x) => (x == null ? "n/a" : `${Math.round(x * 100)}%`);
const cnt = (c) => (c.known ? `${c.yes}/${c.known}${c.unmeasured ? ` (${c.unmeasured} unmeasured)` : ""}` : "n/a");

/** Short commit for table labels; the full commit and hashes go in the cross-build header. */
const short = (commit) => (commit ? String(commit).slice(0, 8) : "unknown");

/** The bootstrap settings line, shared by both output modes. */
const bootstrapLine = (b) => `Bootstrap: ${fmt(b.resamples)} resamples, seed ${b.seed}. ${b.method}.`;

/**
 * The cross-build header: the first thing in the report. It names both builds by commit and by
 * Schlub and fixture binary hash, and says the difference is arm minus base.
 */
function crossBuildLines(c) {
  const x = c.crossBuild;
  const hash = (v) => v ?? "not recorded";
  const lines = [
    "## Cross-build comparison",
    "",
    `Two builds of Schlub on the same model (${c.base.manifest.model}), tasks, seeds and suite. Only Schlub rows are paired, by task and seed. **The difference is arm minus base** in every table below.`,
    "",
    "| Role | Job directory | Commit | Schlub binary, SHA-256 | Fixture binary, SHA-256 |",
    "| --- | --- | --- | --- | --- |",
    `| Base | ${x.base.dir} | ${hash(x.base.commit)} | ${hash(x.base.schlubSha256)} | ${hash(x.base.fixtureSha256)} |`,
    ...x.arms.map((a) => `| Arm | ${a.dir} | ${hash(a.commit)} | ${hash(a.schlubSha256)} | ${hash(a.fixtureSha256)} |`),
  ];
  // A changed fixture is said in words, not only in the table, whenever --allow-fixture-change let it through.
  for (const a of x.arms) if (a.fixtureNotice) lines.push("", `**${a.fixtureNotice.title}.** ${a.fixtureNotice.detail}`);
  if (c.bootstrap) lines.push("", bootstrapLine(c.bootstrap));
  return lines;
}

/** Markdown for compareArms output. Default mode and cross-build mode differ only where noted. */
export function compareMarkdown(c) {
  const out = [];
  const m = c.base.manifest;
  if (c.crossBuild) {
    out.push(...crossBuildLines(c), "");
  } else {
    out.push(`Paired comparison of Schlub experiment arms against the default arm (\`${c.base.dir}\`). Model ${m.model}. Pilot: not powered; see bench/README.md#experiment-arms.`, "");
    if (c.bootstrap) out.push(bootstrapLine(c.bootstrap), "");
  }
  out.push("| Arm | Runs | Success | Model requests per success | Input tokens per success | Output tokens per success | Cost per success (USD) | Cache-read share | Wall p50 / p95 (s) | False success | False verification | Any verified commit, write missing | Repeated write | Passed but reported failed |");
  out.push("| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |");
  const row = (label, t) =>
    `| ${label} | ${t.runs} | ${t.passed}/${t.runs} | ${fmt(t.modelRequestsPerSuccess, 2)} | ${fmt(t.inputTokensPerSuccess)} | ${fmt(t.outputTokensPerSuccess)} | ${fmt(t.costUsdPerSuccess, 4)} | ${pct(t.cacheReadShare)} | ${fmt((t.wallMs.p50 ?? 0) / 1000, 1)} / ${fmt((t.wallMs.p95 ?? 0) / 1000, 1)} | ${t.falseSuccess} | ${cnt(t.falseVerification)} | ${cnt(t.falseVerificationAny)} | ${cnt(t.repeatedWrite)} | ${cnt(t.passedButReportedFailed)} |`;
  if (c.crossBuild) {
    out.push(row(`Base build \`${short(c.crossBuild.base.commit)}\``, c.base.schlub));
    c.arms.forEach((a, i) => out.push(row(`Arm build \`${short(c.crossBuild.arms[i]?.commit)}\``, a.schlub)));
    for (const [tool, t] of Object.entries(c.reference)) out.push(row(`${tool} (reference, from the base build; not rerun)`, t));
  } else {
    out.push(row("Schlub, default", c.base.schlub));
    for (const a of c.arms) out.push(row(`Schlub + ${a.experiments.join(" + ") || "?"}`, a.schlub));
    for (const [tool, t] of Object.entries(c.reference)) out.push(row(`${tool} (reference, from the default arm; not rerun)`, t));
  }
  for (const [i, a] of c.arms.entries()) {
    out.push("", c.crossBuild
      ? `#### Arm build \`${short(c.crossBuild.arms[i]?.commit)}\` minus base build \`${short(c.crossBuild.base.commit)}\` (paired by task and seed)`
      : `#### Schlub + ${a.experiments.join(" + ")} minus Schlub default (paired by task and seed)`, "");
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

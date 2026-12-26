#!/usr/bin/env node
// Reproduces the pre-S6 paired comparison (evidence/pre-s6/numbers.json) from the raw agent job
// directories on this host (test-only, never shipped). Uses the library functions of
// lib/compare.mjs directly; it runs nothing and uses no model.
//
// For each run (1 to 5) and suite (headline, large-page), it finds the main build (ddb3013) and
// the branch build of that run by their manifests (commit, suite and start time), checks them
// against numbers.json (start time, commits, binary hashes, session counts), and runs the
// cross-build comparison with 10,000 resamples and seed 20261224.
//
// The verdict has two levels:
//   1. Means and success counts must match numbers.json exactly or within its published
//      precision. Any mismatch, refusal or input mismatch fails the run (exit 1).
//   2. Interval bounds are republished: the in-repo method's bounds are printed next to the
//      published ones. The published bounds came from a resampling run whose random stream the
//      repository does not reproduce (the original script is gone), so bounds that differ are
//      reported, not failed. With --seed-sweep N, each published bound is also checked against
//      the range of the in-repo method across seeds 1 to N ("inside" or "outside").
//
// The pairs run through the cross-build path. Where numbers.json records a different fixture
// binary for the branch (runs 2 to 5), --allow-fixture-change is used for that pair and the
// report says so. Nothing else is relaxed.
//
// Usage: node bench/lib/reproduce-pre-s6.mjs --runs-root DIR --published FILE --out DIR [--seed-sweep N]
//   DIR is the host directory of raw jobs (~/schlub-bench/pre-s6). Writes reproduction.md,
//   reproduction.json and one run<N>-<suite>/summary.{md,json} per pair into --out.

import { readdirSync, readFileSync, existsSync, mkdirSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { PAIRED_MEASURES, compareArms, compareMarkdown, loadJob, pairRows, pairedDifference } from "./compare.mjs";

/** The reproduction settings. Fixed, so the check is about the published numbers only. */
export const REPRODUCTION = Object.freeze({ resamples: 10000, seed: 20261224 });
/** Upper limit for --seed-sweep; each seed costs one full bootstrap per measure and pair. */
export const MAX_SEED_SWEEP = 1000;

/** The published suites and their names in the job directories' manifests. */
const SUITES = ["headline", "scale"];

/** Shortest decimal form of a number, without exponent notation (e.g. "1.5e-7" -> "0.00000015"). */
function plainDecimal(s) {
  const m = /^(-?)(\d+)(?:\.(\d+))?e([+-]\d+)$/.exec(s);
  if (!m) return s;
  const [, sign, int, frac = "", e] = m;
  const digits = int + frac;
  const point = int.length + Number(e);
  if (point <= 0) return `${sign}0.${"0".repeat(-point)}${digits}`;
  if (point >= digits.length) return `${sign}${digits}${"0".repeat(point - digits.length)}`;
  return `${sign}${digits.slice(0, point)}.${digits.slice(point)}`;
}

/**
 * Rounds to `digits` decimal places the way the published numbers were rounded: half-up on the
 * shortest decimal representation of the value. Ties go away from zero, so -0.225 gives -0.23,
 * as numbers.json does. Binary floating-point rounding (toFixed) is not used, because 0.285 is
 * stored just below 0.285 and would round down.
 */
export function roundHalfUp(x, digits) {
  if (!Number.isFinite(x)) return x;
  const s = plainDecimal(String(x));
  const neg = s.startsWith("-");
  const [int, frac = ""] = (neg ? s.slice(1) : s).split(".");
  const padded = frac.padEnd(digits + 1, "0");
  let units = BigInt(int + padded.slice(0, digits)); // the value times 10^digits, truncated
  if (padded[digits] >= "5") units += 1n; // the next digit decides: 5 or more rounds away from zero
  const t = units.toString().padStart(digits + 1, "0");
  const text = digits ? `${t.slice(0, t.length - digits)}.${t.slice(t.length - digits)}` : t;
  const value = Number(text);
  return neg && value !== 0 ? -value : value;
}

/**
 * How one reproduced number compares with its published value at the published precision:
 * "exact", "rounding", or "MISMATCH". `digits` is the published precision.
 */
export function verdict(reproduced, published, digits) {
  if (!Number.isFinite(reproduced) || !Number.isFinite(published)) return "MISMATCH";
  if (Math.abs(reproduced - published) < 1e-9) return "exact";
  if (roundHalfUp(reproduced, digits) === published) return "rounding";
  return "MISMATCH";
}

/** Bound verdict: "exact" or "rounding" when it matches at published precision, else "differs". */
export function boundVerdict(reproduced, published, digits) {
  const v = verdict(reproduced, published, digits);
  return v === "MISMATCH" ? "differs" : v;
}

/** The seeds of the optional sweep: 1 to n. */
export function sweepSeeds(n) {
  return Array.from({ length: n }, (_, i) => i + 1);
}

/**
 * Whether a published bound lies inside the range that the in-repo method gives across seeds.
 * A published value is known only to `digits` places, so it covers +-0.5 units there. The check
 * is inside when that span overlaps [min, max] of the method's values.
 */
export function withinSeedRange(published, values, digits) {
  const min = Math.min(...values);
  const max = Math.max(...values);
  const tol = 0.5 * 10 ** -digits;
  return { inside: published + tol >= min - 1e-9 && published - tol <= max + 1e-9, min, max };
}

/**
 * The one candidate job whose manifest records this commit, suite and start time, and which ran
 * Schlub only. Start time is the key that separates the five replicate runs of one commit.
 * Zero or several matches are errors: the reproduction never guesses which directory to use.
 */
export function selectJob(candidates, { commit, suite, startedAt }) {
  const hits = candidates.filter(
    (c) =>
      c.manifest.repo?.commit === commit &&
      (c.manifest.suite ?? "headline") === suite &&
      c.manifest.startedAt === startedAt &&
      Object.keys(c.manifest.tools ?? {}).join(",") === "schlub",
  );
  if (hits.length !== 1) {
    throw new Error(`expected one ${suite} job of ${commit.slice(0, 8)} started ${startedAt}, found ${hits.length}${hits.length ? `: ${hits.map((h) => h.dir).join(", ")}` : ""}`);
  }
  return hits[0];
}

/**
 * Job directories two levels below the root (group/job) that hold manifest.json and runs.jsonl.
 * Deeper directories, such as evidence trees inside a checkout, are not job directories.
 */
export function findJobCandidates(root) {
  const found = [];
  for (const g of readdirSync(root, { withFileTypes: true })) {
    if (!g.isDirectory()) continue;
    for (const j of readdirSync(join(root, g.name), { withFileTypes: true })) {
      const dir = join(root, g.name, j.name);
      if (!j.isDirectory() || !existsSync(join(dir, "manifest.json")) || !existsSync(join(dir, "runs.jsonl"))) continue;
      found.push({ dir, manifest: JSON.parse(readFileSync(join(dir, "manifest.json"), "utf8")) });
    }
  }
  return found;
}

/** The validation record numbers.json holds for one arm (role main or branch, suite, run). */
function publishedArm(pub, run, role, suite) {
  const hit = pub.validation.arms.find((a) => a.run === run && a.role === role && a.suite === suite && a.tools === "schlub");
  if (!hit) throw new Error(`numbers.json has no ${role} validation record for run ${run} ${suite}`);
  return hit;
}

/** Input checks: the chosen directories must agree with what numbers.json recorded about them. */
function inputRecord(job, pubArm, role, run, suite) {
  const rows = job.rows.filter((r) => r.tool === "schlub");
  const record = {
    run,
    suite,
    role,
    dir: job.label,
    commit: job.manifest.repo?.commit,
    startedAt: job.manifest.startedAt,
    schlubSha256: job.manifest.binaries?.schlub?.sha256,
    fixtureSha256: job.manifest.binaries?.fixture?.sha256,
    sessions: rows.length,
    valid: rows.filter((r) => r.valid).length,
    invalid: rows.filter((r) => !r.valid).length,
    passed: rows.filter((r) => r.valid && r.pass).length,
  };
  record.checks = {
    sessions: record.sessions === pubArm.sessions,
    valid: record.valid === pubArm.valid,
    invalid: record.invalid === pubArm.invalid,
    passed: record.passed === pubArm.passed,
    schlubSha256: record.schlubSha256 === pubArm.schlubSha256,
    fixtureSha256: record.fixtureSha256 === pubArm.fixtureSha256,
  };
  record.ok = Object.values(record.checks).every(Boolean);
  return record;
}

/** Success counts on the matched pairs: the same definitions numbers.json uses. */
function successCounts(pairs) {
  const bp = (x) => x.base.pass === true;
  const ap = (x) => x.arm.pass === true;
  return {
    pairs: pairs.length,
    branchPassed: pairs.filter(ap).length,
    mainPassed: pairs.filter(bp).length,
    branchOnly: pairs.filter((x) => ap(x) && !bp(x)).length,
    mainOnly: pairs.filter((x) => bp(x) && !ap(x)).length,
    bothPassed: pairs.filter((x) => ap(x) && bp(x)).length,
    neitherPassed: pairs.filter((x) => !ap(x) && !bp(x)).length,
  };
}

/**
 * The interval measures compared with numbers.json: the published key, the library's key in
 * PAIRED_MEASURES, and the precision the value was published at.
 */
const INTERVAL_MEASURES = [
  { label: "Model requests (difference)", published: "requests", library: "modelRequests", digits: 2 },
  { label: "Input tokens (difference)", published: "totalInputTokens", library: "totalInputTokens", digits: 0 },
  { label: "Wall time, ms (difference)", published: "wallMs", library: "wallMs", digits: 0 },
];
const COUNT_KEYS = ["pairs", "branchPassed", "mainPassed", "branchOnly", "mainOnly", "bothPassed", "neitherPassed"];
const PASS = new Set(["exact", "rounding"]);

/**
 * The two-level verdict. Means and success counts decide the exit status: all must be exact or
 * within published precision, with no refused pair and no input mismatch. Bounds are counted and
 * reported, and never fail the run.
 */
export function summarizeReproduction(rows, inputsOk) {
  const means = rows.filter((r) => r.kind === "mean" && !r.refused);
  const counts = rows.filter((r) => r.kind === "counts" && !r.refused);
  const bounds = rows.filter((r) => r.kind === "bounds" && !r.refused);
  const refusedPairs = new Set(rows.filter((r) => r.refused).map((r) => `${r.run}|${r.suite}`)).size;
  const meanValues = means.map((r) => r.verdict);
  const countValues = counts.flatMap((r) => Object.values(r.verdicts));
  const meansAndCountsOk = refusedPairs === 0 && meanValues.length > 0 && [...meanValues, ...countValues].every((v) => PASS.has(v));
  const boundValues = bounds.flatMap((r) => [
    { v: r.verdicts.lo, inside: r.seedRange?.lo.inside },
    { v: r.verdicts.hi, inside: r.seedRange?.hi.inside },
  ]);
  const boundsMatch = boundValues.filter((x) => PASS.has(x.v)).length;
  return {
    meansAndCountsOk,
    meanValues: meanValues.length,
    countValues: countValues.length,
    meanAndCountFailures: [...meanValues, ...countValues].filter((v) => !PASS.has(v)).length,
    boundValues: boundValues.length,
    boundsMatch,
    boundsDiffer: boundValues.length - boundsMatch,
    boundsInsideSeedRange: boundValues.filter((x) => x.inside === true).length,
    boundsOutsideSeedRange: boundValues.filter((x) => x.inside === false).length,
    seedSweepRun: boundValues.some((x) => x.inside !== undefined),
    refusedPairs,
    inputsOk,
    exitOk: meansAndCountsOk && inputsOk,
  };
}

/**
 * Runs the whole reproduction. Returns the rows, the input records, the pair flags and the
 * two-level summary. Writes per-pair summaries into outDir.
 *
 * `seedSweep` is 0 (off, the default) or N: the in-repo bounds are computed for seeds 1 to N and
 * each published bound is placed inside or outside that range.
 */
export function reproducePreS6({ runsRoot, published, outDir, seedSweep = 0 }) {
  const pub = published;
  const candidates = findJobCandidates(runsRoot);
  const seeds = seedSweep > 0 ? sweepSeeds(seedSweep) : null;
  const inputs = [];
  const flags = [];
  const rows = [];
  for (const run of [1, 2, 3, 4, 5]) {
    for (const suite of SUITES) {
      const mainArm = publishedArm(pub, run, "main", suite);
      const branchArm = publishedArm(pub, run, "branch", suite);
      const mainJob = selectJob(candidates, { commit: pub.builds.main.commit, suite, startedAt: mainArm.startedAtUtc });
      const branchJob = selectJob(candidates, { commit: pub.builds.branch[run].commit, suite, startedAt: branchArm.startedAtUtc });
      const base = loadJob(mainJob.dir);
      const arm = loadJob(branchJob.dir);
      inputs.push(inputRecord(base, mainArm, "main", run, suite), inputRecord(arm, branchArm, "branch", run, suite));

      // The fixture exception is used exactly where numbers.json records a different fixture
      // binary for the branch (runs 2 to 5). Every other check stays strict.
      const fixtureChanged = mainArm.fixtureSha256 !== branchArm.fixtureSha256;
      const c = compareArms({ base, arms: [arm] }, { crossBuild: true, bootstrap: REPRODUCTION, allowFixtureChange: fixtureChanged });
      const entry = c.arms[0];
      const name = `run${run}-${suite}`;
      mkdirSync(join(outDir, name), { recursive: true });
      writeFileSync(join(outDir, name, "summary.json"), JSON.stringify(c, null, 2) + "\n");
      writeFileSync(join(outDir, name, "summary.md"), compareMarkdown(c));
      flags.push({ run, suite, fixtureChanged, allowFixtureChange: fixtureChanged, compared: !entry.problems.length, reasons: entry.problems });

      const pubPaired = pub.runs[run].suites[suite].paired;
      if (entry.problems.length) {
        const reason = entry.problems.join("; ");
        for (const m of INTERVAL_MEASURES) {
          rows.push({ kind: "mean", run, suite, measure: m.label, refused: reason, verdict: "REFUSED" });
          rows.push({ kind: "bounds", run, suite, measure: m.label, refused: reason, verdicts: { lo: "REFUSED", hi: "REFUSED" }, seedRange: null });
        }
        rows.push({ kind: "counts", run, suite, refused: reason, verdicts: Object.fromEntries(COUNT_KEYS.map((k) => [k, "REFUSED"])) });
        continue;
      }

      const pairs = pairRows(base.rows.filter((r) => r.tool === "schlub"), arm.rows.filter((r) => r.tool === "schlub")).pairs;
      for (const m of INTERVAL_MEASURES) {
        const d = entry.differences[m.library];
        const pm = pubPaired[m.published];
        rows.push({ kind: "mean", run, suite, measure: m.label, digits: m.digits, published: pm.mean, reproduced: d.mean, verdict: verdict(d.mean, pm.mean, m.digits) });
        let seedRange = null;
        if (seeds) {
          // The in-repo method for each seed: the same pairs and the same bootstrap, another seed.
          const measure = PAIRED_MEASURES.find((x) => x.key === m.library);
          const perSeed = seeds.map((seed) => pairedDifference(pairs, measure, { resamples: REPRODUCTION.resamples, seed }));
          seedRange = {
            seeds: seeds.length,
            lo: withinSeedRange(pm.lo, perSeed.map((x) => x.lo), m.digits),
            hi: withinSeedRange(pm.hi, perSeed.map((x) => x.hi), m.digits),
          };
        }
        rows.push({
          kind: "bounds",
          run,
          suite,
          measure: m.label,
          digits: m.digits,
          published: { lo: pm.lo, hi: pm.hi },
          republished: { lo: d.lo, hi: d.hi },
          verdicts: { lo: boundVerdict(d.lo, pm.lo, m.digits), hi: boundVerdict(d.hi, pm.hi, m.digits) },
          seedRange,
        });
      }
      const counts = successCounts(pairs);
      const pubCounts = pubPaired.success;
      rows.push({
        kind: "counts",
        run,
        suite,
        digits: 0,
        published: Object.fromEntries(COUNT_KEYS.map((k) => [k, pubCounts[k]])),
        reproduced: counts,
        verdicts: Object.fromEntries(COUNT_KEYS.map((k) => [k, (pubCounts[k]) === counts[k] ? "exact" : "MISMATCH"])),
      });
    }
  }
  const summary = summarizeReproduction(rows, inputs.every((i) => i.ok));
  return { summary, inputs, flags, rows, seeds };
}

/** The verdict sentences that open the report and go to stderr. */
export function verdictLines(s) {
  const lines = [];
  lines.push(
    s.meansAndCountsOk
      ? `Means and success counts: REPRODUCED. ${s.meanValues} means and ${s.countValues} success counts checked; all exact or within the published precision.`
      : `Means and success counts: NOT REPRODUCED. ${s.meanAndCountFailures} of ${s.meanValues + s.countValues} values differ, and ${s.refusedPairs} pair(s) are refused.`,
  );
  if (s.boundsDiffer > 0) {
    let seedPart = "The seed-range check was not run (--seed-sweep off).";
    if (s.seedSweepRun) seedPart = `Against the in-repo method's range across seeds: ${s.boundsInsideSeedRange} of ${s.boundValues} published bounds inside, ${s.boundsOutsideSeedRange} outside.`;
    lines.push(
      `Interval bounds: ${s.boundsDiffer} of ${s.boundValues} published bounds differ from the in-repo method at published precision (republished values are in the report). ${seedPart}`,
      "Why they differ: the published bounds came from a resampling run whose random stream the repository does not reproduce (the original script is gone). The in-repo method uses the same statistic and percentiles with seed 20261224, so its bounds are a different draw of the same bootstrap.",
    );
  } else {
    lines.push(`Interval bounds: all ${s.boundValues} published bounds match the in-repo method at published precision.`);
  }
  lines.push(`Exit status: ${s.exitOk ? "0" : "1"}${s.exitOk ? " (every mean and success count matches; bounds are reported, not failed)" : " (a mean, success count, refusal or input check fails)"}.`);
  return lines;
}

/** The report in Markdown: verdict, inputs, the three comparison tables, and refusals. */
export function reproductionMarkdown(r) {
  const out = [];
  const dp = (x, digits) => (x === null || x === undefined || !Number.isFinite(x) ? "n/a" : roundHalfUp(x, digits).toFixed(digits));
  const pair = (lo, hi, digits) => `[${dp(lo, digits)}, ${dp(hi, digits)}]`;
  const seedCell = (sr) => (sr ? `${sr.inside ? "inside" : "outside"} (${dp(sr.min, 2)} to ${dp(sr.max, 2)})` : "not run");
  out.push("# Reproduction of the pre-S6 paired comparison", "", "## Verdict", "");
  for (const l of verdictLines(r.summary)) out.push(`- ${l}`);
  out.push(
    "",
    `Method: lib/compare.mjs cross-build comparison, arm (branch) minus base (main), paired by task and seed, Schlub rows only. Task-cluster bootstrap with ${REPRODUCTION.resamples.toLocaleString("en-US")} resamples and seed ${REPRODUCTION.seed}. Published values are read from numbers.json. Means and success counts are compared at published precision; bounds are republished values from the same method, shown next to the published ones.`,
    "",
    `Fixture exception: --allow-fixture-change is used for ${r.flags.filter((f) => f.allowFixtureChange).length} pairs whose published fixture binary differs from main's (${r.flags.filter((f) => f.allowFixtureChange).map((f) => `run ${f.run} ${f.suite}`).join(", ") || "none"}). Each such pair's summary states "Fixture changed between builds". No other check is relaxed.`,
  );
  if (r.seeds) out.push(`Seed sweep: the in-repo bounds were computed for seeds 1 to ${r.seeds.length}; "inside" means the published bound lies within the range those seeds give, allowing for the published rounding.`);
  out.push("", "## Inputs", "", "| Run | Suite | Role | Job directory | Commit | Started (UTC) | Sessions | Valid | Passed | Schlub SHA-256 | Fixture SHA-256 | Checks |", "| --- | --- | --- | --- | --- | --- | ---: | ---: | ---: | --- | --- | --- |");
  for (const i of r.inputs) {
    out.push(`| ${i.run} | ${i.suite} | ${i.role} | ${i.dir} | ${i.commit} | ${i.startedAt} | ${i.sessions} | ${i.valid} | ${i.passed} | ${i.schlubSha256} | ${i.fixtureSha256} | ${i.ok ? "match" : "MISMATCH"} |`);
  }
  out.push("", "## Means: published vs reproduced", "", "| Run | Suite | Measure | Published | Reproduced | Verdict |", "| --- | --- | --- | ---: | ---: | --- |");
  for (const row of r.rows.filter((x) => x.kind === "mean")) {
    if (row.refused) out.push(`| ${row.run} | ${row.suite} | ${row.measure} | n/a | REFUSED | REFUSED |`);
    else out.push(`| ${row.run} | ${row.suite} | ${row.measure} | ${dp(row.published, row.digits)} | ${dp(row.reproduced, row.digits)} | ${row.verdict} |`);
  }
  out.push("", "## Interval bounds: published vs republished", "", "Republished = the in-repo method at seed 20261224. A bound matches when it equals the published value at published precision.", "", "| Run | Suite | Measure | Published [lo, hi] | Republished [lo, hi] | Lo | Hi | Published lo in seed range | Published hi in seed range |", "| --- | --- | --- | --- | --- | --- | --- | --- | --- |");
  for (const row of r.rows.filter((x) => x.kind === "bounds")) {
    if (row.refused) out.push(`| ${row.run} | ${row.suite} | ${row.measure} | n/a | REFUSED | REFUSED | REFUSED | REFUSED | REFUSED |`);
    else out.push(`| ${row.run} | ${row.suite} | ${row.measure} | ${pair(row.published.lo, row.published.hi, row.digits)} | ${pair(row.republished.lo, row.republished.hi, row.digits)} | ${row.verdicts.lo} | ${row.verdicts.hi} | ${seedCell(row.seedRange?.lo)} | ${seedCell(row.seedRange?.hi)} |`);
  }
  out.push("", "## Success counts: published vs reproduced", "", "| Run | Suite | Pairs | Branch passed | Main passed | Branch only | Main only | Both | Neither | Verdict |", "| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |");
  for (const row of r.rows.filter((x) => x.kind === "counts")) {
    if (row.refused) out.push(`| ${row.run} | ${row.suite} | REFUSED | | | | | | | REFUSED |`);
    else {
      const q = row.reproduced;
      const bad = Object.entries(row.verdicts).filter(([, v]) => v !== "exact").map(([k]) => k);
      out.push(`| ${row.run} | ${row.suite} | ${q.pairs} | ${q.branchPassed} | ${q.mainPassed} | ${q.branchOnly} | ${q.mainOnly} | ${q.bothPassed} | ${q.neitherPassed} | ${bad.length ? `MISMATCH (${bad.join(", ")})` : "exact"} |`);
    }
  }
  const refused = r.rows.filter((x) => x.refused && x.kind === "mean");
  if (refused.length) {
    out.push("", "## Refused pairs", "");
    for (const f of r.flags.filter((x) => !x.compared)) out.push(`- Run ${f.run} ${f.suite}: ${f.reasons.join("; ")}.`);
  }
  return out.join("\n") + "\n";
}

// Command line. Importing this module (as the tests do) runs nothing.
if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const args = { runsRoot: null, published: null, out: null, seedSweep: 0 };
  const argv = process.argv.slice(2);
  for (let i = 0; i < argv.length; i++) {
    if (argv[i] === "--runs-root") args.runsRoot = argv[++i];
    else if (argv[i] === "--published") args.published = argv[++i];
    else if (argv[i] === "--out") args.out = argv[++i];
    else if (argv[i] === "--seed-sweep") {
      const n = Number(argv[++i]);
      if (!Number.isInteger(n) || n < 1 || n > MAX_SEED_SWEEP) throw new Error(`--seed-sweep needs a whole number from 1 to ${MAX_SEED_SWEEP}`);
      args.seedSweep = n;
    } else throw new Error(`unknown argument ${argv[i]}`);
  }
  if (!args.runsRoot || !args.published || !args.out) throw new Error("usage: node reproduce-pre-s6.mjs --runs-root DIR --published FILE --out DIR [--seed-sweep N]");
  const published = JSON.parse(readFileSync(resolve(args.published), "utf8"));
  const outDir = resolve(args.out);
  mkdirSync(outDir, { recursive: true });
  const r = reproducePreS6({ runsRoot: resolve(args.runsRoot), published, outDir, seedSweep: args.seedSweep });
  const md = reproductionMarkdown(r);
  writeFileSync(join(outDir, "reproduction.md"), md);
  writeFileSync(
    join(outDir, "reproduction.json"),
    JSON.stringify({ exitOk: r.summary.exitOk, summary: r.summary, method: { ...REPRODUCTION, allowFixtureChangeFor: "pairs whose published fixture binary differs from main's" }, seedSweep: r.seeds ? { seeds: r.seeds } : null, flags: r.flags, inputs: r.inputs, rows: r.rows }, null, 2) + "\n",
  );
  process.stdout.write(md);
  for (const l of verdictLines(r.summary)) console.error(l);
  console.error(`report: ${join(outDir, "reproduction.md")}`);
  process.exit(r.summary.exitOk ? 0 : 1);
}

#!/usr/bin/env node
// Compare Schlub experiment arms with the default arm of the same build (test-only, never
// shipped). Reads finished or partial agent job directories; runs nothing and uses no model.
// See lib/compare.mjs for the pairing and statistics, and bench/README.md#experiment-arms.
//
// Cross-build mode: --cross-build compares two builds of Schlub (different commits and Schlub
// binaries) instead of an experiment arm with its default. The difference is arm minus base,
// and the output names both commits and binary hashes. Everything else must still match, or the
// pair is refused. See lib/compare.mjs (header and compatibility).
//
// --allow-fixture-change (cross-build only) accepts a differing fixture binary, the test site.
// Without it such a pair is refused. With it, the output states "Fixture changed between builds"
// with both fixture hashes and both commits.
//
// --resamples N and --bootstrap-seed S set the bootstrap (defaults: 2000 resamples, seed
// 20261223 in default mode). Values given here are written to the output; in cross-build mode
// the values in use are always written.
//
// Usage: node compare.mjs [--cross-build [--allow-fixture-change]] [--resamples N] [--bootstrap-seed S] --base DIR --arm DIR [--arm DIR ...] --out DIR
//   DIR is an agent job directory holding runs.jsonl and manifest.json, such as
//   target/bench/<commit>/agent and target/bench/<commit>/agent+scoped-reads.

import { writeFileSync, mkdirSync } from "node:fs";
import { join, resolve } from "node:path";
import { compareArms, compareMarkdown, loadJob, parseCompareArgs } from "./lib/compare.mjs";

const a = parseCompareArgs(process.argv.slice(2));
const c = compareArms({ base: loadJob(a.base), arms: a.arms.map(loadJob) }, { crossBuild: a.crossBuild, bootstrap: a.bootstrap, allowFixtureChange: a.allowFixtureChange });
mkdirSync(a.out, { recursive: true });
writeFileSync(join(a.out, "summary.json"), JSON.stringify(c, null, 2) + "\n");
writeFileSync(join(a.out, "summary.md"), compareMarkdown(c));
const refused = c.arms.filter((x) => x.problems.length);
for (const x of refused) console.error(`${x.dir}: not compared: ${x.problems.join("; ")}`);
console.error(`${a.crossBuild ? "cross-build comparison (arm minus base)" : "comparison"} of ${c.arms.length - refused.length} arm(s) written to ${resolve(a.out)}`);
process.exit(refused.length ? 1 : 0);

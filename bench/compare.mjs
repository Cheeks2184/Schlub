#!/usr/bin/env node
// Compare Schlub experiment arms with the default arm of the same build (test-only, never
// shipped). Reads finished or partial agent job directories; runs nothing and uses no model.
// See lib/compare.mjs for the pairing and statistics, and bench/README.md#experiment-arms.
//
// Usage: node compare.mjs --base DIR --arm DIR [--arm DIR ...] --out DIR
//   DIR is an agent job directory holding runs.jsonl and manifest.json, such as
//   target/bench/<commit>/agent and target/bench/<commit>/agent+scoped-reads.

import { readFileSync, writeFileSync, mkdirSync, existsSync } from "node:fs";
import { basename, join, resolve } from "node:path";
import { compareArms, compareMarkdown } from "./lib/compare.mjs";

function load(dir) {
  const d = resolve(dir);
  for (const f of ["runs.jsonl", "manifest.json"]) if (!existsSync(join(d, f))) throw new Error(`${d} has no ${f}: not an agent job directory`);
  return {
    label: basename(d),
    manifest: JSON.parse(readFileSync(join(d, "manifest.json"), "utf8")),
    rows: readFileSync(join(d, "runs.jsonl"), "utf8").split("\n").filter(Boolean).map((l) => JSON.parse(l)),
  };
}

const a = { base: null, arms: [], out: null };
const argv = process.argv.slice(2);
for (let i = 0; i < argv.length; i++) {
  if (argv[i] === "--base") a.base = argv[++i];
  else if (argv[i] === "--arm") a.arms.push(argv[++i]);
  else if (argv[i] === "--out") a.out = argv[++i];
  else throw new Error(`unknown argument ${argv[i]}`);
}
if (!a.base || !a.arms.length || !a.out) throw new Error("usage: node compare.mjs --base DIR --arm DIR [--arm DIR ...] --out DIR");
const c = compareArms({ base: load(a.base), arms: a.arms.map(load) });
mkdirSync(a.out, { recursive: true });
writeFileSync(join(a.out, "summary.json"), JSON.stringify(c, null, 2) + "\n");
writeFileSync(join(a.out, "summary.md"), compareMarkdown(c));
const refused = c.arms.filter((x) => x.problems.length);
for (const x of refused) console.error(`${x.dir}: not compared: ${x.problems.join("; ")}`);
console.error(`comparison of ${c.arms.length - refused.length} arm(s) written to ${resolve(a.out)}`);
process.exit(refused.length ? 1 : 0);

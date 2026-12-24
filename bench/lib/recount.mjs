#!/usr/bin/env node
// Recounts the write-delta fields (measures.mjs writeDeltaFields) from an existing agent job
// directory (test-only, never shipped).
//
// Runs the same transcript reader the agent runner uses (transcript.mjs measure) over each
// valid row's transcript in transcripts/, and totals the result per tool and task the way
// agent-report.mjs does. It reads runs.jsonl, manifest.json and transcripts/ and writes nothing:
// the job directory is left byte-for-byte as it was. Use it for jobs recorded before the
// write-delta fields existed, or to check a stored row against its transcript.
//
// Usage: node bench/lib/recount.mjs JOB_DIR [JOB_DIR ...]
// Prints one JSON array: per job, one entry per (tool, task) with its valid runs, and the job's
// totals. Invalid rows are counted and skipped, as in the summaries. A row whose transcript file is
// missing is counted as `transcriptMissing` and skipped, never guessed at.

import { existsSync, readFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { measure } from "./transcript.mjs";
import { writeDeltaSummary } from "./measures.mjs";

/** Recount one job directory. Pure reads; returns the JSON-ready summary. */
export function recountJob(dirArg) {
  const dir = resolve(dirArg);
  const manifest = JSON.parse(readFileSync(join(dir, "manifest.json"), "utf8"));
  const rows = readFileSync(join(dir, "runs.jsonl"), "utf8")
    .split("\n")
    .filter(Boolean)
    .map((l) => JSON.parse(l));
  let invalidRuns = 0;
  let transcriptMissing = 0;
  // Keyed by tool then task, in the order the runs were recorded.
  const groups = new Map();
  const measured = [];
  for (const r of rows) {
    if (!r.valid) {
      invalidRuns += 1;
      continue;
    }
    const path = join(dir, "transcripts", `${r.tool}-${r.task}-s${r.seed}.jsonl`);
    if (!existsSync(path)) {
      transcriptMissing += 1;
      continue;
    }
    const m = measure(readFileSync(path, "utf8").split("\n"));
    const key = `${r.tool}|${r.task}`;
    if (!groups.has(key)) groups.set(key, { tool: r.tool, task: r.task, rows: [] });
    groups.get(key).rows.push(m);
    measured.push(m);
  }
  const perTask = [...groups.values()].map((g) => ({ tool: g.tool, task: g.task, validRuns: g.rows.length, ...writeDeltaSummary(g.rows) }));
  return {
    dir,
    commit: manifest.repo?.commit ?? null,
    model: manifest.model ?? null,
    suite: manifest.suite ?? null,
    schlubExperiments: manifest.schlubExperiments ?? [],
    invalidRuns,
    transcriptMissing,
    tasks: perTask,
    totals: { validRuns: measured.length, ...writeDeltaSummary(measured) },
  };
}

// Run as a script only when invoked directly, so the function can be imported by the tests.
if (process.argv[1] && pathToFileURL(resolve(process.argv[1])).href === import.meta.url) {
  const dirs = process.argv.slice(2);
  if (!dirs.length) {
    console.error("usage: node bench/lib/recount.mjs JOB_DIR [JOB_DIR ...]");
    process.exit(2);
  }
  try {
    console.log(JSON.stringify(dirs.map(recountJob), null, 2));
  } catch (e) {
    console.error(e.message ?? e);
    process.exit(1);
  }
}


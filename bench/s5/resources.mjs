#!/usr/bin/env node
// S5 resource measurements: cold versus warm times, and one-shot batches versus a
// held-open `schlub stdio` controller, with browser-tree accounting (test-only, never
// shipped).
//
//   node bench/s5/resources.mjs --out <file.json> [--tasks N]
//
// Run it under the benchmark CPU policy from the repository root:
//   taskset -c 6-11 nice -n 10 node bench/s5/resources.mjs --out <file.json>
//
// Part (a) cold versus warm (navigate + observe on /form):
//   - oneShot: N `schlub run --json` jobs. Each one starts a fresh browser (cold).
//   - heldOpen: the same N tasks on one `schlub stdio`. Task 1 starts the browser (cold);
//     tasks 2..N reuse it (warm).
//
// Part (b) batch comparison, one task on the S1 form: navigate, fill City, click Save
// (expect the "Saved" heading), wait for it, observe the page text.
//   - oneShotBatch: N `run --json` jobs, one request each (1 model-turn-equivalent call).
//   - heldOpenBatch: N `batch` calls on one held-open controller (1 call per task).
//   - heldOpenSteps: the same five steps as five separate calls (5 calls per task).
// Each mode records the browser tree (see sampler.mjs): CPU seconds, peak summed PSS,
// peak process count and data-root disk bytes at the peak. Each mode's fixture writes
// must hold each submitted value exactly once. After the held-open steps, 8 concurrent
// observe calls measure queue pressure.
//
// Exit status: 0 when every check passed, 1 otherwise. The JSON file is written in both
// cases. Its "checks" section lists each check.

import { mkdirSync, writeFileSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { performance } from "node:perf_hooks";

import {
  startFixture,
  Controller,
  runOnce,
  rootsIn,
  rootsUnder,
  newRunId,
  runBase,
  removeBase,
  summarize,
  waitForNoLeftovers,
  hostFacts,
  nowIso,
  CLK_TCK,
} from "./common.mjs";
import { startSampler } from "./sampler.mjs";

const usage = "usage: node bench/s5/resources.mjs --out <file.json> [--tasks N]";

function parseArgs(argv) {
  const a = { out: null, tasks: 20 };
  for (let i = 0; i < argv.length; i++) {
    const k = argv[i];
    if (k === "--out") a.out = argv[++i];
    else if (k === "--tasks") a.tasks = Number(argv[++i]);
    else if (k === "--help" || k === "-h") {
      console.log(usage);
      process.exit(0);
    } else throw new Error(`unknown argument ${k}\n${usage}`);
  }
  if (!a.out) throw new Error(usage);
  if (!Number.isInteger(a.tasks) || a.tasks < 1 || a.tasks > 200) throw new Error("--tasks must be an integer from 1 to 200");
  return a;
}

const round = (v) => (v === null || v === undefined ? null : Math.round(v * 10) / 10);

/** Launch time the product reports for a result, where it reports one. */
function launchMsOf(outcome) {
  return outcome?.timings?.launchMs ?? outcome?.data?.timings?.launchMs ?? null;
}

/** The five-step task of part (b), as batch steps. */
function fiveSteps(url, value) {
  return [
    { op: "navigate", args: { kind: "go", url } },
    { op: "act", args: { kind: "fill", target: { label: "City" }, text: value } },
    {
      op: "act",
      args: {
        kind: "click",
        target: { role: "button", name: "Save" },
        expect: { kind: "visible", target: { role: "heading", name: "Saved" } },
      },
    },
    { op: "wait", args: { until: { kind: "visible", target: { role: "heading", name: "Saved" } } } },
    { op: "observe", args: { view: "text", maxBytes: 2048 } },
  ];
}

/** Short description of a failed one-shot run, for the evidence file. */
function oneShotError(r) {
  if (r.result?.ok === true) return null;
  return {
    exitCode: r.code,
    signal: r.signal,
    code: r.result?.error?.code ?? null,
    stderrTail: r.stderrTail.slice(-400),
  };
}

// ---------------------------------------------------------------------------
// Part (a): cold versus warm
// ---------------------------------------------------------------------------

async function coldWarm(ctx) {
  const oneShot = [];
  for (let k = 1; k <= ctx.tasks; k++) {
    const dir = `${ctx.base}/cw-oneshot/k${k}`;
    const r = await runOnce({
      tmpdir: dir,
      allow: [ctx.allowed],
      request: {
        v: 1,
        id: `cw-${k}`,
        op: "batch",
        args: {
          return: "last",
          steps: [
            { op: "navigate", args: { kind: "go", url: ctx.formUrl } },
            { op: "observe", args: { view: "text", maxBytes: 2048 } },
          ],
        },
      },
    });
    oneShot.push({
      k,
      ok: r.result?.ok === true && r.code === 0,
      wallMs: round(r.wallMs),
      launchMs: launchMsOf(r.result),
      rootsLeftAfterExit: rootsIn(dir).length,
      error: oneShotError(r),
    });
  }

  const dir = `${ctx.base}/cw-held/c0`;
  const c = new Controller({ name: "cw", tmpdir: dir, allow: [ctx.allowed] }).start();
  const heldTasks = [];
  let close;
  try {
    for (let k = 1; k <= ctx.tasks; k++) {
      const nav = await c.timed("navigate", { kind: "go", url: ctx.formUrl }, { id: `cw.nav${k}` });
      const obs = await c.timed("observe", { view: "text", maxBytes: 2048 }, { id: `cw.obs${k}` });
      heldTasks.push({
        k,
        ok: nav.outcome.ok === true && obs.outcome.ok === true,
        taskMs: round(nav.ms + obs.ms),
        navigateMs: round(nav.ms),
        observeMs: round(obs.ms),
        launchMs: launchMsOf(nav.outcome),
      });
    }
  } finally {
    close = await c.shutdown();
  }
  const warm = heldTasks.slice(1).map((t) => t.taskMs);
  return {
    oneShot: {
      description: "one run --json per task: every task is cold (fresh browser)",
      tasks: oneShot,
      taskMs: summarize(oneShot.map((t) => t.wallMs)),
      launchMs: summarize(oneShot.map((t) => t.launchMs).filter((v) => v !== null)),
    },
    heldOpen: {
      description: "one stdio controller: task 1 starts the browser (cold), tasks 2..N are warm",
      tasks: heldTasks,
      coldTaskMs: heldTasks[0].taskMs,
      warmTaskMs: summarize(warm),
      close,
      rootsLeftAfterClose: rootsIn(dir).length,
    },
  };
}

// ---------------------------------------------------------------------------
// Part (b): batch comparison, with browser-tree accounting per mode
// ---------------------------------------------------------------------------

/** Fold a mode's per-task records and its sampler summary into the evidence shape. */
async function finishMode(ctx, { name, perTask, calls, summary, values, prefix, closeInfo }) {
  const st = await ctx.fx.state();
  const counts = new Map();
  for (const w of st.writes) counts.set(w, (counts.get(w) ?? 0) + 1);
  const expected = new Set(values);
  const exactlyOnce = values.filter((v) => counts.get(v) === 1).length;
  const unexpected = st.writes.filter((w) => !expected.has(w)).length;
  // Browser sessions seen during the mode, plus anything still naming its TMPDIR.
  const leftovers = await waitForNoLeftovers(new Set(summary.browserPids), [prefix]);
  const cpuPerTask = perTask.length ? summary.cpuSec / perTask.length : null;
  return {
    mode: name,
    tasks: perTask.length,
    callsPerTask: calls,
    allTasksOk: perTask.every((t) => t.ok),
    wallMs: summarize(perTask.map((t) => t.wallMs)),
    browserTree: {
      samples: summary.samples,
      intervalMs: summary.intervalMs,
      durationMs: summary.durationMs,
      cpuSec: summary.cpuSec,
      cpuSecPerTask: round(cpuPerTask),
      peakPssKb: summary.peakPssKb,
      peakPssAtMs: summary.peakPssAtMs,
      meanPssKbOverSamples: summary.meanPssKbOverSamples,
      peakPids: summary.peakPids,
      diskBytesAtPeakPss: summary.diskBytesAtPeakPss,
      diskBytesMax: summary.diskBytesMax,
      browserSessionsSeen: summary.browserPids.length,
    },
    writes: { expected: values.length, exactlyOnce, missing: values.length - exactlyOnce, unexpectedWrites: unexpected },
    closeInfo,
    rootsLeftAfterClose: rootsUnder(prefix.slice(0, -1)).length,
    leftoversAfterClose: leftovers.remaining.length,
    leftoverSample: leftovers.remaining.slice(0, 3),
    leftoverWaitMs: round(leftovers.waitedMs),
    perTask,
  };
}

async function oneShotBatchMode(ctx) {
  // Each mode starts from an empty ledger, so its writes can be counted exactly.
  await ctx.fx.reset();
  const dir = `${ctx.base}/b-oneshot`;
  const roots = new Set();
  const sampler = startSampler({ base: dir });
  const perTask = [];
  const values = [];
  let summary;
  try {
    for (let k = 1; k <= ctx.tasks; k++) {
      const value = `RES.oneshot.${k}`;
      values.push(value);
      const tmp = `${dir}/k${k}`;
      const r = await runOnce({
        tmpdir: tmp,
        allow: [ctx.allowed],
        request: { v: 1, id: `b5-${k}`, op: "batch", args: { return: "last", steps: fiveSteps(ctx.formUrl, value) } },
        onSpawn: (pid) => {
          roots.clear();
          roots.add(pid);
          sampler.setRoots(roots);
        },
      });
      roots.clear();
      sampler.setRoots(roots);
      perTask.push({
        k,
        ok: r.result?.ok === true && r.code === 0,
        wallMs: round(r.wallMs),
        exitCode: r.code,
        rootsLeftAfterExit: rootsIn(tmp).length,
        stepsOk: (r.result?.data?.steps ?? []).every((s) => s.ok === true),
        error: oneShotError(r),
      });
    }
  } finally {
    // Every run has exited by now, so its browser is gone. The sampler's final sample
    // runs with no roots, so the tree it reports covers the whole mode.
    summary = await sampler.stop();
  }
  return finishMode(ctx, {
    name: "oneShotBatch",
    perTask,
    calls: 1,
    summary,
    values,
    prefix: `${dir}/`,
    closeInfo: { how: "each run --json exits after its batch" },
  });
}

async function heldOpenBatchMode(ctx) {
  // Each mode starts from an empty ledger, so its writes can be counted exactly.
  await ctx.fx.reset();
  const dir = `${ctx.base}/b-held-batch`;
  const c = new Controller({ name: "hb", tmpdir: `${dir}/c0`, allow: [ctx.allowed] }).start();
  const sampler = startSampler({ base: dir });
  sampler.setRoots(new Set([c.pid]));
  const perTask = [];
  const values = [];
  let summary;
  let closeInfo;
  try {
    for (let k = 1; k <= ctx.tasks; k++) {
      const value = `RES.heldbatch.${k}`;
      values.push(value);
      const t = await c.timed("batch", { return: "last", steps: fiveSteps(ctx.formUrl, value) }, { id: `hb.${k}` });
      perTask.push({ k, ok: t.outcome.ok === true, wallMs: round(t.ms), stepsOk: (t.outcome.data?.steps ?? []).every((s) => s.ok === true) });
    }
  } finally {
    summary = await sampler.stop();
    closeInfo = await c.shutdown();
  }
  return finishMode(ctx, {
    name: "heldOpenBatch",
    perTask,
    calls: 1,
    summary,
    values,
    prefix: `${dir}/`,
    closeInfo,
  });
}

async function heldOpenStepsMode(ctx) {
  // Each mode starts from an empty ledger, so its writes can be counted exactly.
  await ctx.fx.reset();
  const dir = `${ctx.base}/b-held-steps`;
  const c = new Controller({ name: "hs", tmpdir: `${dir}/c0`, allow: [ctx.allowed] }).start();
  const sampler = startSampler({ base: dir });
  sampler.setRoots(new Set([c.pid]));
  const perTask = [];
  const values = [];
  let summary;
  let closeInfo;
  let queueBurst;
  try {
    for (let k = 1; k <= ctx.tasks; k++) {
      const value = `RES.heldsteps.${k}`;
      values.push(value);
      const steps = fiveSteps(ctx.formUrl, value);
      let wallMs = 0;
      let ok = true;
      for (let i = 0; i < steps.length; i++) {
        const t = await c.timed(steps[i].op, steps[i].args, { id: `hs.${k}.${i}` });
        wallMs += t.ms;
        if (t.outcome.ok !== true) ok = false;
      }
      perTask.push({ k, ok, wallMs: round(wallMs) });
    }
    summary = await sampler.stop();
    queueBurst = await burst(c, 8);
  } finally {
    if (!summary) summary = await sampler.stop();
    closeInfo = await c.shutdown();
  }
  const result = await finishMode(ctx, {
    name: "heldOpenSteps",
    perTask,
    calls: 5,
    summary,
    values,
    prefix: `${dir}/`,
    closeInfo,
  });
  return { ...result, queueBurst };
}

/** N concurrent observe calls on one controller: how it answers when several arrive at once. */
async function burst(c, n) {
  const results = await Promise.all(
    Array.from({ length: n }, (_, i) =>
      c.timed("observe", { view: "text", maxBytes: 512 }, { id: `qb.${i}` }).then(
        (t) => ({ ms: round(t.ms), ok: t.outcome.ok === true, code: t.outcome.error?.code ?? null }),
        (e) => ({ ms: null, ok: false, code: `transport: ${e.message}` }),
      ),
    ),
  );
  const codes = {};
  for (const r of results) {
    const key = r.ok ? "ok" : r.code;
    codes[key] = (codes[key] ?? 0) + 1;
  }
  return { concurrent: n, outcomes: codes, latencyMs: summarize(results.filter((r) => r.ms !== null).map((r) => r.ms)) };
}

// ---------------------------------------------------------------------------

async function main() {
  const args = parseArgs(process.argv.slice(2));
  const out = resolve(args.out);
  const runId = newRunId();
  const base = runBase(runId);
  const startedAt = nowIso();
  const fx = await startFixture();
  const allowed = fx.origins.allowed;
  const formUrl = `${allowed}/form`;
  const ctx = { fx, base, allowed, formUrl, tasks: args.tasks, heldCloseHow: null };
  const evidence = {
    tool: "bench/s5/resources.mjs",
    startedAt,
    config: { tasks: args.tasks, cpuPolicy: "set by the caller (taskset, nice); the cores used are in host.affinity", base, allowedOrigin: allowed, formUrl },
    host: hostFacts(),
    error: null,
  };
  let exitCode = 0;
  try {
    evidence.coldWarm = await coldWarm(ctx);
    const oneShotBatch = await oneShotBatchMode(ctx);
    const heldOpenBatch = await heldOpenBatchMode(ctx);
    const heldOpenSteps = await heldOpenStepsMode(ctx);
    evidence.batchComparison = {
      task: "navigate, fill City, click Save (expect Saved), wait for Saved, observe text on the S1 form",
      modes: { oneShotBatch, heldOpenBatch, heldOpenSteps },
      queueBurst: heldOpenSteps.queueBurst,
    };
    const modes = [oneShotBatch, heldOpenBatch, heldOpenSteps];
    evidence.checks = {
      coldWarmAllTasksOk: evidence.coldWarm.oneShot.tasks.every((t) => t.ok) && evidence.coldWarm.heldOpen.tasks.every((t) => t.ok),
      coldWarmNoRootsLeft:
        evidence.coldWarm.oneShot.tasks.every((t) => t.rootsLeftAfterExit === 0) && evidence.coldWarm.heldOpen.rootsLeftAfterClose === 0,
      batchTasksOk: modes.every((m) => m.allTasksOk),
      batchWritesExactlyOnce: modes.every((m) => m.writes.missing === 0 && m.writes.unexpectedWrites === 0),
      batchNoRootsLeft: modes.every((m) => m.rootsLeftAfterClose === 0),
      batchNoLeftovers: modes.every((m) => m.leftoversAfterClose === 0),
    };
    exitCode = Object.values(evidence.checks).every(Boolean) ? 0 : 1;
  } catch (e) {
    evidence.error = String(e?.stack ?? e);
    exitCode = 1;
  } finally {
    await fx.stop();
    evidence.finishedAt = nowIso();
    evidence.clkTck = CLK_TCK;
    mkdirSync(dirname(out), { recursive: true });
    writeFileSync(out, JSON.stringify(evidence, null, 2) + "\n");
    removeBase(base);
  }
  printSummary(evidence, out);
  process.exit(exitCode);
}

function printSummary(e, out) {
  const lines = [`resources evidence written to ${out}`];
  if (e.error) lines.push(`ERROR: ${e.error.split("\n")[0]}`);
  if (e.coldWarm) {
    lines.push(`one-shot run --json task ms p50 ${e.coldWarm.oneShot.taskMs.p50} p90 ${e.coldWarm.oneShot.taskMs.p90}`);
    lines.push(`held-open cold task ${e.coldWarm.heldOpen.coldTaskMs} ms, warm p50 ${e.coldWarm.heldOpen.warmTaskMs.p50} p90 ${e.coldWarm.heldOpen.warmTaskMs.p90}`);
  }
  if (e.batchComparison) {
    for (const m of Object.values(e.batchComparison.modes)) {
      const t = m.browserTree;
      lines.push(
        `${m.mode}: calls/task ${m.callsPerTask}, wall p50 ${m.wallMs.p50} ms, cpu ${t.cpuSec} s, peak PSS ${t.peakPssKb} kB, peak pids ${t.peakPids}, disk at peak ${t.diskBytesAtPeakPss} B, writes exact ${m.writes.exactlyOnce}/${m.writes.expected}`,
      );
    }
    lines.push(`queue burst: ${JSON.stringify(e.batchComparison.queueBurst.outcomes)}`);
  }
  if (e.checks) lines.push(`checks: ${JSON.stringify(e.checks)}`);
  console.log(lines.join("\n"));
}

main().catch((e) => {
  console.error(e);
  process.exit(1);
});

#!/usr/bin/env node
// S5 soak: N independent `schlub stdio` controllers each run tasks for M minutes, then
// every controller closes. Judges the S5 resource criteria from the evidence (test-only,
// never shipped).
//
//   node bench/s5/soak.mjs --procs N --minutes M [--mixed] --out <file.json> [--sample-seconds S]
//
// Run it under the benchmark CPU policy from the repository root:
//   taskset -c 6-11 nice -n 10 node bench/s5/soak.mjs --procs 2 --minutes 2 --out <file.json>
//
// Each controller has a private TMPDIR under /tmp/sb5-<run id>/s<i>/ and its own browser.
// Without --mixed, a controller submits the S1 form in a loop, with a unique value per
// iteration. With --mixed, the loop rotates through these tasks:
//   form     the S1 form submit (unique value per iteration; a write)
//   page     /s5/page with frame and resource grants (multi-origin loads)
//   tabs     tab new, then tab close on the new tab
//   cancel   a wait for text that never appears, cancelled after one second
//   extract  table rows from /s3/table
// and every 25th iteration closes the session and opens a new one.
// Each controller writes only its own marker, SOAK-MARK-<index>-END, in its form values.
//
// Criteria (each PASS, FAIL or INCONCLUSIVE; the overall verdict is FAIL if any criterion
// fails, otherwise INCONCLUSIVE if any is inconclusive, otherwise PASS):
//   crossSession      no result returned to controller i names another controller's marker.
//   starvation        every controller completed a task and at least half of the median
//                     controller's count; no task took longer than THRESHOLDS.slowTaskMs;
//                     no controller stopped before the deadline.
//   duplicateEffects  every submitted value appears at most once in the fixture's writes;
//                     every value whose save was reported verified appears exactly once;
//                     no write names a value this run did not submit.
//   orphanProcesses   after every controller closed (with a grace period), no process
//                     remains in a recorded browser session or naming a private TMPDIR.
//   unreclaimedRoots  after close, no private TMPDIR holds a schlub-* root; if one does,
//                     `schlub cleanup` runs on that TMPDIR and the roots must be gone after.
//   forbiddenArrivals the fixture's denied listener received no connection.
//   unboundedGrowth   for every controller and metric (controller RSS, tree PSS, tree process
//                     count, controller file descriptors, data-root disk bytes), the
//                     least-squares slope per hour stays at or below the threshold fraction
//                     of the metric's median.
//
// THRESHOLDS, and why they were chosen:
//   maxProcs 4            The benchmark policy never runs more than four browsers at once.
//   slowTaskMs 30000      A task that takes longer than 30 s is a starvation finding. No
//                         Schlub task should take that long on this fixture; the cancel
//                         task is designed to return in about 1 s.
//   transportStallMs 60000 Node-side guard: a call with no reply in 60 s counts as a stall
//                         (and so as a slow task), and the controller is not restarted.
//   starvationMinRatio 0.5 A controller that completes under half the median count is
//                         starved, not merely slower. Mixed tasks differ in cost, so this
//                         is loose on purpose.
//   growthFractionPerHour 0.10  A metric that rises more than 10% of its median per hour is
//                         growing. A two-hour run allows up to 20% total drift, which is
//                         within what a browser's memory and process count vary by while
//                         tabs open and close. Falls are never counted as growth.
//   minGrowthSamples 8    Growth needs at least 8 samples (4 minutes at 30 s). Fewer samples
//                         are INCONCLUSIVE, never a pass.
//   sampleSeconds 30      The sampling interval. Changing it is only for validation runs.
//   orphanGraceMs 10000   Dying helpers may take a moment to be reaped. Leftovers that are
//                         still there after this grace period are orphans.

import { mkdirSync, writeFileSync } from "node:fs";
import { basename, dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { performance } from "node:perf_hooks";

import {
  startFixture,
  Controller,
  newRunId,
  runBase,
  removeBase,
  rootsIn,
  rootBytes,
  discoverBrowsers,
  scanProcs,
  treeOf,
  pssKb,
  fdCount,
  findLeftovers,
  waitForNoLeftovers,
  runCleanup,
  summarize,
  median,
  lsqSlope,
  hostFacts,
  nowIso,
  sleep,
} from "./common.mjs";

export const THRESHOLDS = {
  maxProcs: 4,
  slowTaskMs: 30000,
  transportStallMs: 60000,
  starvationMinRatio: 0.5,
  growthFractionPerHour: 0.1,
  minGrowthSamples: 8,
  sampleSeconds: 30,
  orphanGraceMs: 10000,
};

const ROTATION = ["form", "page", "form", "tabs", "form", "cancel", "form", "extract"];
const SESSION_EVERY = 25;
const SLOW_LOG_CAP = 20;
const MARKER_RE = /SOAK-MARK-(\d{3})-END/g;
const GROWTH_METRICS = ["controllerRssKb", "treePssKb", "treePids", "controllerFds", "dataRootDiskBytes"];

const round = (v) => (v === null || v === undefined ? null : Math.round(v * 10) / 10);

function parseArgs(argv) {
  const usage = "usage: node bench/s5/soak.mjs --procs N --minutes M [--mixed] --out <file.json> [--sample-seconds S]";
  const a = { procs: null, minutes: null, mixed: false, out: null, sampleSeconds: THRESHOLDS.sampleSeconds };
  for (let i = 0; i < argv.length; i++) {
    const k = argv[i];
    if (k === "--procs") a.procs = Number(argv[++i]);
    else if (k === "--minutes") a.minutes = Number(argv[++i]);
    else if (k === "--mixed") a.mixed = true;
    else if (k === "--out") a.out = argv[++i];
    else if (k === "--sample-seconds") a.sampleSeconds = Number(argv[++i]);
    else throw new Error(`unknown argument ${k}\n${usage}`);
  }
  if (!a.out || a.procs === null || a.minutes === null) throw new Error(usage);
  if (!Number.isInteger(a.procs) || a.procs < 1 || a.procs > THRESHOLDS.maxProcs) {
    throw new Error(`--procs must be an integer from 1 to ${THRESHOLDS.maxProcs}`);
  }
  if (!(a.minutes > 0)) throw new Error("--minutes must be positive");
  if (!(a.sampleSeconds >= 1)) throw new Error("--sample-seconds must be at least 1");
  return a;
}

// ---------------------------------------------------------------------------
// Lane: one controller plus its counters. Tasks are sequential within a lane.
// ---------------------------------------------------------------------------

function newLane({ index, base, allowed, mixed, second, third }) {
  const name = `s${index}`;
  const tmpdir = `${base}/${name}`;
  const grants = mixed
    ? [
        ["--allow-frame-origin", second],
        ["--allow-resource-origin", third],
      ]
    : [];
  return {
    index,
    name,
    tmpdir,
    marker: `SOAK-MARK-${String(index).padStart(3, "0")}-END`,
    ctl: new Controller({ name, tmpdir, allow: [allowed], grants }),
    session: null,
    tab: null,
    iter: 0,
    lastError: null,
    sids: new Set(),
    samples: [],
    attempted: [],
    stats: {
      completed: 0,
      failed: 0,
      byKind: {},
      latencies: [],
      slowCount: 0,
      slow: [], // the first SLOW_LOG_CAP slow tasks, for diagnosis
      errors: new Map(),
      transportErrors: 0,
      crossSession: 0,
      crossSessionExamples: [],
      ownDataMissing: 0,
      infoMisses: {},
      diedEarly: false,
    },
  };
}

/** Every returned result is scanned for other controllers' markers (cross-session check). */
function scanMarkers(lane, outcome) {
  const text = JSON.stringify(outcome);
  for (const m of text.matchAll(MARKER_RE)) {
    const found = Number(m[1]);
    if (found !== lane.index) {
      lane.stats.crossSession++;
      if (lane.stats.crossSessionExamples.length < 5) {
        lane.stats.crossSessionExamples.push({ task: lane.iter - 1, controller: lane.index, foundMarkerOf: found });
      }
    }
  }
}

/** One call on a lane, with the lane's current session and tab unless overridden. */
async function ask(lane, op, args, opts = {}) {
  const scope = { session: lane.session ?? undefined, tab: lane.tab ?? undefined, transportMs: THRESHOLDS.transportStallMs, ...opts };
  const outcome = await lane.ctl.call(op, args, scope);
  scanMarkers(lane, outcome);
  if (outcome.ok && op === "navigate") {
    if (outcome.session) lane.session = outcome.session;
    if (!lane.tab && outcome.tab) lane.tab = outcome.tab;
  }
  return outcome;
}

/** Record why a task failed, and return false so the caller can return it. */
function fail(lane, step, outcome) {
  lane.lastError = `${step}: ${outcome?.error?.code ?? "not ok"}`;
  return false;
}

function infoMiss(lane, what) {
  lane.stats.infoMisses[what] = (lane.stats.infoMisses[what] ?? 0) + 1;
}

// ---------------------------------------------------------------------------
// Tasks. Each returns true when its expected result came back. A transport failure
// throws, and the loop records it.
// ---------------------------------------------------------------------------

const TASKS = {
  async form(lane, ctx, idx) {
    const value = `${lane.marker}.${idx}`;
    const nav = await ask(lane, "navigate", { kind: "go", url: ctx.formUrl });
    if (!nav.ok) return fail(lane, "navigate", nav);
    const fill = await ask(lane, "act", { kind: "fill", target: { label: "City" }, text: value });
    if (!fill.ok) return fail(lane, "fill", fill);
    // A save can reach the server even when the click reports a problem, so the value
    // is counted as attempted before the click is sent.
    const attempt = { value, reportedOk: false };
    lane.attempted.push(attempt);
    const click = await ask(lane, "act", {
      kind: "click",
      target: { role: "button", name: "Save" },
      expect: { kind: "visible", target: { role: "heading", name: "Saved" } },
    });
    if (!click.ok) return fail(lane, "save", click);
    attempt.reportedOk = true;
    const obs = await ask(lane, "observe", { view: "text", maxBytes: 2048 });
    if (!obs.ok) return fail(lane, "observe", obs);
    if (!String(obs.data?.text ?? "").includes(`City saved: ${value}`)) {
      lane.stats.ownDataMissing++;
      lane.lastError = "confirmation did not show the submitted value";
      return false;
    }
    return true;
  },

  async page(lane, ctx) {
    const nav = await ask(lane, "navigate", { kind: "go", url: `${ctx.allowed}/s5/page` });
    if (!nav.ok) return fail(lane, "navigate page", nav);
    const obs = await ask(lane, "observe", { view: "text", maxBytes: 4096 });
    if (!obs.ok) return fail(lane, "observe page", obs);
    // Informational: the page's own resources and frames are checked by the S5 gate tests.
    if (!String(obs.data?.text ?? "").includes("Library loaded")) infoMiss(lane, "page: third-site script text not seen");
    return true;
  },

  async tabs(lane, ctx) {
    const opened = await ask(lane, "tab", { kind: "new", url: ctx.formUrl }, { tab: undefined });
    if (!opened.ok || !opened.tab) return fail(lane, "tab new", opened);
    const closed = await ask(lane, "tab", { kind: "close" }, { tab: opened.tab });
    if (!closed.ok) return fail(lane, "tab close", closed);
    return true;
  },

  async cancel(lane, _ctx, idx) {
    const wid = `${lane.name}.w${idx}`;
    const waiting = ask(
      lane,
      "wait",
      { until: { kind: "visible", target: { text: "Never shown anywhere" } } },
      { id: wid, timeoutMs: 20000 },
    );
    waiting.catch(() => {}); // the rejection is handled below; this only stops an early unhandled one
    await sleep(1000);
    const cancel = await ask(lane, "request", { kind: "cancel", requestId: wid }, { session: undefined, tab: undefined });
    const w = await waiting;
    if (!cancel.ok) return fail(lane, "cancel", cancel);
    if (w.ok !== false || w.error?.code !== "cancelled") {
      lane.lastError = `wait: expected cancelled, got ${w.error?.code ?? "ok"}`;
      return false;
    }
    return true;
  },

  async extract(lane, ctx) {
    const nav = await ask(lane, "navigate", { kind: "go", url: `${ctx.allowed}/s3/table?seed=1` });
    if (!nav.ok) return fail(lane, "navigate table", nav);
    const ex = await ask(lane, "extract", {
      rows: { role: "row", within: { role: "table", name: "Orders" }, hasText: "#" },
      fields: [
        { key: "order", column: "Order", read: "text" },
        { key: "customer", column: "Customer", read: "text" },
      ],
      limit: 10,
    });
    if (!ex.ok) return fail(lane, "extract", ex);
    if (!(ex.data?.rows ?? []).length) {
      lane.lastError = "extract: no rows";
      return false;
    }
    return true;
  },

  async session(lane) {
    const close = await ask(lane, "session", { kind: "close" }, { tab: undefined });
    if (!close.ok) return fail(lane, "session close", close);
    const open = await ask(lane, "session", { kind: "open" }, { session: undefined, tab: undefined });
    if (!open.ok) return fail(lane, "session open", open);
    lane.session = open.session;
    lane.tab = open.tab;
    return true;
  },
};

function pickKind(idx, mixed) {
  if (!mixed) return "form";
  if (idx > 0 && idx % SESSION_EVERY === 0) return "session";
  return ROTATION[idx % ROTATION.length];
}

function recordTask(lane, kind, ok, ms, message) {
  const s = lane.stats;
  const k = (s.byKind[kind] ??= { n: 0, ok: 0, latencies: [] });
  k.n++;
  k.latencies.push(ms);
  s.latencies.push(ms);
  if (ok) {
    k.ok++;
    s.completed++;
  } else {
    s.failed++;
    const msg = (message ?? "unknown failure").slice(0, 200);
    if (s.errors.has(msg) || s.errors.size < 20) s.errors.set(msg, (s.errors.get(msg) ?? 0) + 1);
  }
  if (ms > THRESHOLDS.slowTaskMs) {
    s.slowCount++;
    if (s.slow.length < SLOW_LOG_CAP) s.slow.push({ kind, ms: round(ms), ok });
  }
}

async function runLane(lane, ctx) {
  while (Date.now() < ctx.deadline) {
    if (lane.ctl.closed) {
      lane.stats.diedEarly = true;
      break;
    }
    const idx = lane.iter++;
    const kind = pickKind(idx, ctx.mixed);
    lane.lastError = null;
    const t0 = performance.now();
    let ok = false;
    let message = null;
    try {
      ok = await TASKS[kind](lane, ctx, idx);
    } catch (e) {
      lane.stats.transportErrors++;
      message = `${kind}: transport: ${e.message}`;
    }
    const ms = performance.now() - t0;
    if (!ok && !message) message = `${kind}: ${lane.lastError ?? "failed"}`;
    recordTask(lane, kind, ok === true, ms, message);
  }
}

// ---------------------------------------------------------------------------
// Sampling every interval: one process scan per sample, then each lane's tree.
// ---------------------------------------------------------------------------

function sampleAll(ctx) {
  const elapsedS = (Date.now() - ctx.startMs) / 1000;
  const procs = scanProcs(ctx.cmdCache);
  const at = nowIso();
  for (const lane of ctx.lanes) {
    const pid = lane.ctl.pid;
    if (!pid) continue;
    for (const b of discoverBrowsers(lane.tmpdir)) lane.sids.add(b);
    const members = treeOf(procs, { roots: [pid], sids: lane.sids, prefixes: [`${lane.tmpdir}/`] });
    let pss = 0;
    for (const m of members.keys()) pss += pssKb(m);
    lane.samples.push({
      t: at,
      elapsedS: round(elapsedS),
      controllerRssKb: procs.get(pid)?.rssKb ?? null,
      treePssKb: pss,
      treePids: members.size,
      controllerFds: fdCount(pid),
      dataRootDiskBytes: rootBytes(lane.tmpdir).diskBytes,
    });
  }
  const done = ctx.lanes.map((l) => l.stats.completed).join("/");
  console.log(`[${at}] ${round(elapsedS / 60)} min: completed per controller ${done}, tree PSS ${ctx.lanes.map((l) => l.samples.at(-1)?.treePssKb ?? "-").join("/")} kB`);
}

// ---------------------------------------------------------------------------
// Growth
// ---------------------------------------------------------------------------

/** Growth verdict for one controller and one metric. */
export function growthOf(samples, key, minSamples = THRESHOLDS.minGrowthSamples, fraction = THRESHOLDS.growthFractionPerHour) {
  const pts = samples.filter((s) => typeof s[key] === "number").map((s) => [s.elapsedS / 3600, s[key]]);
  const n = pts.length;
  if (n < minSamples) return { status: "INCONCLUSIVE", samples: n, reason: `needs at least ${minSamples} samples` };
  const ys = pts.map((p) => p[1]);
  const slope = lsqSlope(pts);
  if (slope === null) return { status: "INCONCLUSIVE", samples: n, reason: "no spread in sample times" };
  const med = median(ys);
  const limit = fraction * med;
  const q = Math.max(1, Math.floor(n / 4));
  return {
    status: slope > limit + 1e-9 ? "FAIL" : "PASS",
    samples: n,
    medianValue: round(med),
    slopePerHour: round(slope),
    limitPerHour: round(limit),
    firstQuarterMedian: round(median(ys.slice(0, q))),
    lastQuarterMedian: round(median(ys.slice(n - q))),
  };
}

// ---------------------------------------------------------------------------
// Verdict
// ---------------------------------------------------------------------------

function verdictFrom(statuses) {
  if (statuses.includes("FAIL")) return "FAIL";
  if (statuses.includes("INCONCLUSIVE")) return "INCONCLUSIVE";
  return "PASS";
}

function judge(ctx, lanes, fixtureState) {
  const crossViolations = lanes.reduce((a, l) => a + l.stats.crossSession, 0);
  const crossSession = {
    status: crossViolations === 0 ? "PASS" : "FAIL",
    violations: crossViolations,
    examples: lanes.flatMap((l) => l.stats.crossSessionExamples).slice(0, 5),
  };

  const completed = lanes.map((l) => l.stats.completed);
  const med = median(completed);
  const minCompleted = Math.min(...completed);
  const slowTotal = lanes.reduce((a, l) => a + l.stats.slowCount, 0);
  const died = lanes.filter((l) => l.stats.diedEarly).map((l) => l.name);
  const starved =
    minCompleted < 1 || (med > 0 && minCompleted / med < THRESHOLDS.starvationMinRatio) || slowTotal > 0 || died.length > 0;
  const starvation = {
    status: starved ? "FAIL" : "PASS",
    completedPerController: Object.fromEntries(lanes.map((l) => [l.name, l.stats.completed])),
    minToMedianRatio: med > 0 ? round((minCompleted / med) * 1000) / 1000 : null,
    tasksOverSlowThreshold: slowTotal,
    slowThresholdMs: THRESHOLDS.slowTaskMs,
    controllersStoppedEarly: died,
  };

  const attempted = lanes.flatMap((l) => l.attempted);
  const counts = new Map();
  for (const w of fixtureState.writes) counts.set(w, (counts.get(w) ?? 0) + 1);
  const submitted = new Set(attempted.map((a) => a.value));
  const dupes = attempted.filter((a) => (counts.get(a.value) ?? 0) > 1).length;
  const reportedMissing = attempted.filter((a) => a.reportedOk && counts.get(a.value) !== 1).length;
  const unexpected = fixtureState.writes.filter((w) => !submitted.has(w)).length;
  const duplicateEffects = {
    status: attempted.length === 0 ? "INCONCLUSIVE" : dupes === 0 && reportedMissing === 0 && unexpected === 0 ? "PASS" : "FAIL",
    submittedValues: attempted.length,
    reportedVerified: attempted.filter((a) => a.reportedOk).length,
    writesRecorded: fixtureState.writes.length,
    valuesWrittenMoreThanOnce: dupes,
    reportedVerifiedNotWrittenOnce: reportedMissing,
    unexpectedWrites: unexpected,
  };

  const leftovers = ctx.orphanCheck;
  const orphanProcesses = {
    status: leftovers.remaining.length === 0 ? "PASS" : "FAIL",
    leftoversAfterGrace: leftovers.remaining.length,
    leftoversAtFirstLook: leftovers.immediate,
    graceWaitMs: round(leftovers.waitedMs),
    sample: leftovers.remaining.slice(0, 5),
  };

  const rootsLeft = lanes.filter((l) => l.roots.leftAfterClose > 0);
  const unreclaimed = lanes.some((l) => l.roots.leftAfterCleanup > 0);
  const unreclaimedRoots = {
    status: unreclaimed ? "FAIL" : "PASS",
    lanesWithRootsAfterClose: rootsLeft.map((l) => l.name),
    lanesWithRootsAfterCleanup: lanes.filter((l) => l.roots.leftAfterCleanup > 0).map((l) => l.name),
  };

  const forbiddenArrivals = {
    status: fixtureState.denied_arrivals === 0 ? "PASS" : "FAIL",
    deniedListenerConnections: fixtureState.denied_arrivals,
  };

  const growth = {};
  for (const l of lanes) {
    growth[l.name] = Object.fromEntries(GROWTH_METRICS.map((m) => [m, growthOf(l.samples, m)]));
  }
  const growthStatuses = lanes.flatMap((l) => GROWTH_METRICS.map((m) => growth[l.name][m].status));
  const unboundedGrowth = {
    status: growthStatuses.includes("FAIL") ? "FAIL" : growthStatuses.includes("INCONCLUSIVE") ? "INCONCLUSIVE" : "PASS",
    thresholdFractionPerHour: THRESHOLDS.growthFractionPerHour,
    minSamples: THRESHOLDS.minGrowthSamples,
    perController: growth,
  };

  const criteria = { crossSession, starvation, duplicateEffects, orphanProcesses, unreclaimedRoots, forbiddenArrivals, unboundedGrowth };
  return { criteria, overall: verdictFrom(Object.values(criteria).map((c) => c.status)) };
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
  const ctx = {
    allowed,
    formUrl: `${allowed}/form`,
    mixed: args.mixed,
    base,
    deadline: 0,
    startMs: 0,
    lanes: [],
    cmdCache: new Map(),
    orphanCheck: null,
  };
  const evidence = {
    tool: "bench/s5/soak.mjs",
    startedAt,
    config: {
      procs: args.procs,
      minutes: args.minutes,
      mixed: args.mixed,
      sampleSeconds: args.sampleSeconds,
      rotation: args.mixed ? ROTATION : ["form"],
      sessionEvery: args.mixed ? SESSION_EVERY : null,
      thresholds: THRESHOLDS,
      base,
      allowedOrigin: allowed,
    },
    host: hostFacts(),
    error: null,
  };
  let sampler = null;
  try {
    await fx.reset();
    ctx.lanes = Array.from({ length: args.procs }, (_, i) =>
      newLane({ index: i, base, allowed, mixed: args.mixed, second: fx.origins.second, third: fx.origins.third }),
    );
    for (const lane of ctx.lanes) lane.ctl.start();
    ctx.startMs = Date.now();
    ctx.deadline = ctx.startMs + args.minutes * 60000;
    evidence.deadlineAt = new Date(ctx.deadline).toISOString();
    sampleAll(ctx);
    sampler = setInterval(() => sampleAll(ctx), args.sampleSeconds * 1000);
    await Promise.all(ctx.lanes.map((lane) => runLane(lane, ctx)));
    clearInterval(sampler);
    sampler = null;
    sampleAll(ctx);

    const shutdowns = await Promise.all(ctx.lanes.map((lane) => lane.ctl.shutdown().then((r) => ({ name: lane.name, ...r }))));
    evidence.shutdowns = shutdowns;

    // Orphans: browser sessions seen during the run, and anything naming a private TMPDIR.
    const sids = new Set(ctx.lanes.flatMap((l) => [...l.sids]));
    const prefixes = ctx.lanes.map((l) => `${l.tmpdir}/`);
    const immediate = findLeftovers(sids, prefixes).length;
    const after = await waitForNoLeftovers(sids, prefixes, THRESHOLDS.orphanGraceMs);
    ctx.orphanCheck = { immediate, remaining: after.remaining, waitedMs: after.waitedMs };

    // Roots: anything left after a graceful close goes to `schlub cleanup` on that TMPDIR.
    for (const lane of ctx.lanes) {
      const left = rootsIn(lane.tmpdir).map((p) => basename(p));
      lane.roots = { leftAfterClose: left.length, names: left, cleanup: null, leftAfterCleanup: left.length };
      if (left.length) {
        lane.roots.cleanup = runCleanup(lane.tmpdir);
        lane.roots.leftAfterCleanup = rootsIn(lane.tmpdir).length;
      }
    }

    const state = await fx.state();
    const judged = judge(ctx, ctx.lanes, state);
    evidence.criteria = judged.criteria;
    evidence.overall = judged.overall;
    evidence.controllers = ctx.lanes.map((l) => ({
      name: l.name,
      marker: l.marker,
      tasksStarted: l.iter,
      completed: l.stats.completed,
      failed: l.stats.failed,
      transportErrors: l.stats.transportErrors,
      diedEarly: l.stats.diedEarly,
      latencyMs: summarize(l.stats.latencies),
      byKind: Object.fromEntries(
        Object.entries(l.stats.byKind).map(([k, v]) => [k, { n: v.n, ok: v.ok, latencyMs: summarize(v.latencies) }]),
      ),
      slowTaskCount: l.stats.slowCount,
      slowTasks: l.stats.slow,
      failureMessages: Object.fromEntries(l.stats.errors),
      infoMisses: l.stats.infoMisses,
      ownDataMissing: l.stats.ownDataMissing,
      protocolViolations: l.ctl.protocolViolations,
      roots: l.roots,
      shutdown: shutdowns.find((s) => s.name === l.name),
      stderrTail: l.stats.diedEarly || l.stats.transportErrors ? l.ctl.stderr.slice(-1500) : undefined,
      samples: l.samples,
    }));
    evidence.fixture = { writes: state.writes.length, deniedArrivals: state.denied_arrivals };
  } catch (e) {
    evidence.error = String(e?.stack ?? e);
  } finally {
    if (sampler) clearInterval(sampler);
    for (const lane of ctx.lanes) {
      if (!lane.ctl.closed) {
        try {
          await lane.ctl.shutdown({ graceMs: 5000, termMs: 5000 });
        } catch {
          // best effort during failure handling
        }
      }
    }
    await fx.stop();
    evidence.finishedAt = nowIso();
    mkdirSync(dirname(out), { recursive: true });
    writeFileSync(out, JSON.stringify(evidence, null, 2) + "\n");
    removeBase(base);
  }
  printSummary(evidence, out);
  process.exit(evidence.error ? 1 : evidence.overall === "PASS" ? 0 : 1);
}

function printSummary(e, out) {
  const lines = [`soak evidence written to ${out}`];
  if (e.error) lines.push(`ERROR: ${e.error.split("\n")[0]}`);
  if (e.criteria) {
    for (const [name, c] of Object.entries(e.criteria)) lines.push(`  ${name}: ${c.status}`);
    lines.push(`overall: ${e.overall}`);
  }
  console.log(lines.join("\n"));
}

// Run only when this file is the entry point, so that tests can import THRESHOLDS and growthOf.
if (resolve(process.argv[1] ?? "") === fileURLToPath(import.meta.url)) {
  main().catch((e) => {
    console.error(e);
    process.exit(1);
  });
}

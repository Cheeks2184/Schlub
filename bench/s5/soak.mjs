#!/usr/bin/env node
// S5 soak: N independent `schlub stdio` lanes each run tasks for M minutes, then every
// controller closes. Judges the S5 resource criteria from the evidence (test-only, never
// shipped).
//
//   node bench/s5/soak.mjs --procs N --minutes M [--mixed] --out <file.json> [--sample-seconds S]
//
// Run it under the benchmark CPU policy from the repository root:
//   taskset -c 6-11 nice -n 10 node bench/s5/soak.mjs --procs 2 --minutes 14 --out <file.json>
//
// A lane has one private TMPDIR, /tmp/sb5-<run id>/s<i>/, and one controller at a time. Each
// controller has its own browser. Without --mixed, a lane submits the S1 form in a loop, with
// a unique value per iteration (four ledger IDs per task). With --mixed, the loop rotates
// through these tasks, and every 25th iteration closes the session and opens a new one:
//   form     the S1 form submit (a write)
//   page     /s5/page with frame and resource grants (multi-origin loads)
//   tabs     tab new, then tab close on the new tab
//   cancel   a wait for text that never appears, cancelled after one second
//   extract  table rows from /s3/table
//
// LIFETIME ROTATION. A held-open process admits at most LEDGER_LIMIT (4,096) new request IDs
// (docs/s5.md#lifetime). The next new ID is refused with budget_exceeded, phase admit, and
// nothing runs. A long-lived client must start a new process. The soak does not rotate early:
// it waits for the refusal, because the refusal is the behaviour under test. When a lane sees
// it, the lane:
//   1. records the refused call (it executed nothing) and the ID count at that point;
//   2. closes the old controller by EOF, then checks within rotationVerifyMs that its data root
//      is gone from the lane TMPDIR and that no process remains in its browser sessions or
//      naming its root (`schlub cleanup` runs only if either check fails, and is recorded);
//   3. starts a new controller in the same TMPDIR and opens a session;
//   4. redoes the interrupted task from scratch with a NEW index, so a new value and new IDs.
//      A save refused at admit was never sent; its value must never appear in the writes.
// A lane keeps the browser session ids of every controller it ever had, so the final orphan
// check covers all of them.
//
// Criteria (each PASS, FAIL or INCONCLUSIVE; the overall verdict is FAIL if any criterion
// fails, otherwise INCONCLUSIVE if any is inconclusive, otherwise PASS):
//   crossSession      no result returned to lane i names another lane's marker.
//   starvation        every lane completed a task and at least half of the median lane's count;
//                     no task took longer than THRESHOLDS.slowTaskMs; no lane stopped before the
//                     deadline (a controller that died without a budget refusal counts here).
//                     Refused-at-admit attempts are not tasks and are not counted.
//   duplicateEffects  every submitted (not refused) value appears at most once in the fixture's
//                     writes; every value whose save was reported verified appears exactly once;
//                     no write names a value this run did not submit; no value refused at
//                     admit was written.
//   orphanProcesses   after every controller closed (with a grace period), no process remains
//                     in a browser session of any controller the lane had, or naming a private
//                     TMPDIR.
//   unreclaimedRoots  after close, no private TMPDIR holds a schlub-* root; if one does,
//                     `schlub cleanup` runs on that TMPDIR and the roots must be gone after.
//   forbiddenArrivals the fixture's denied listener received no connection.
//   lifetimeRotation  every rotation is clean (root removed and no leftover processes within
//                     rotationVerifyMs of close), every refusal arrives at exactly the
//                     LEDGER_LIMIT+1 th new ID with exactly LEDGER_LIMIT admitted before it, and no
//                     controller reached that ID without a refusal. FAIL on any violation.
//                     INCONCLUSIVE when no lane reached the limit (nothing to check yet).
//   unboundedGrowth   cross-generation drift per lane (see "Growth method" below).
//
// Growth method (cross-generation drift). A generation is one controller's life in one lane.
// Its samples are taken after its browser is up. A generation is capped at LEDGER_LIMIT IDs, so
// it is too short to give a meaningful per-hour rate on its own. The gate is drift across
// generations instead:
//   full generation   one that rotated out (closed by the request-ID limit) and has at least
//                     minGrowthSamples samples.
//   levels            each full generation has a start level (median of its first 3 samples)
//                     and an end level (median of its last 3), both placed at the generation's
//                     midpoint time.
//   verdict           per lane and metric, the least-squares slope per hour of the start levels
//                     and of the end levels is compared with growthFractionPerHour of the metric's
//                     median over all of the lane's samples. A rise above that limit is growth;
//                     a fall never is. No slope crosses a generation boundary, so a rotation's
//                     reset (the sawtooth) is never growth.
//   lanes             a lane needs minFullGenerations full generations, or it is INCONCLUSIVE.
//                     unboundedGrowth is PASS only when every lane is PASS, and FAIL when any
//                     lane FAILs.
// Within a generation, each metric's slope and each generation's start and end levels are
// reported under withinGeneration for information only. That ramp is bounded: the ledger keeps a
// receipt for each admitted ID, up to LEDGER_LIMIT per process, so controller RSS rises across a
// generation and resets at rotation; the browser data root levels off, and its HTTP disk cache is
// capped (BROWSER_DISK_CACHE_BYTES, 64 MiB). See the README, "Growth".
//
// THRESHOLDS, and why they were chosen:
//   maxProcs 4            The benchmark policy never runs more than four browsers at once.
//   slowTaskMs 30000      A task that takes longer than 30 s is a starvation finding. No task on
//                         this fixture should take that long; the cancel task returns in about 1 s.
//   transportStallMs 60000 Node-side guard: a call with no reply in 60 s counts as a stall (and so
//                         as a slow task).
//   starvationMinRatio 0.5 A lane that completes under half the median count is starved, not
//                         merely slower. Mixed tasks differ in cost, so this is loose on purpose.
//   growthFractionPerHour 0.10  A rise of more than 10% of the metric's lane median per hour is
//                         growth. Falls are never growth.
//   minGrowthSamples 8    A generation needs at least 8 samples (4 minutes at 30 s) to be full.
//                         A generation that did not rotate out is never full.
//   minFullGenerations 3  A lane needs at least 3 full generations, or its growth is INCONCLUSIVE.
//   maxRotationsPerLane 20 A lane that keeps rotating is stopped and reported, never looped on.
//   rotationVerifyMs 10000 Time allowed for the old controller's root and processes to be gone.
//   sampleSeconds 30      The sampling interval the work order sets.
//   orphanGraceMs 10000   Dying helpers may take a moment to be reaped.

import { mkdirSync, writeFileSync } from "node:fs";
import { basename, dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { performance } from "node:perf_hooks";

import {
  startFixture,
  Controller,
  LEDGER_LIMIT,
  isLifetimeRefusal,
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
  starvationMinRatio: 0.5, // a lane under half the median completed count is starved
  growthFractionPerHour: 0.1,
  minGrowthSamples: 8,
  minFullGenerations: 3,
  maxRotationsPerLane: 20,
  rotationVerifyMs: 10000,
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

/** Thrown by ask() when a call is refused at the ID budget. The refused call executed nothing. */
class LifetimeRefusal extends Error {
  constructor(op, outcome) {
    super(`${op} refused at the request-ID budget`);
    this.op = op;
    this.outcome = outcome;
  }
}

// ---------------------------------------------------------------------------
// Lane: one lane TMPDIR, the controller currently serving it, and its history.
// ---------------------------------------------------------------------------

function newLane({ index, base, allowed, mixed, second, third }) {
  const name = `s${index}`;
  return {
    index,
    name,
    tmpdir: `${base}/${name}`,
    marker: `SOAK-MARK-${String(index).padStart(3, "0")}-END`,
    allow: [allowed],
    grants: mixed
      ? [
          ["--allow-frame-origin", second],
          ["--allow-resource-origin", third],
        ]
      : [],
    gen: 0, // controller generation in this lane; 1 is the first
    ctl: null,
    session: null,
    tab: null,
    ready: false, // the current generation has a browser up; samples are taken only then
    iter: 0, // task indexes handed out (a refused attempt also takes one)
    lastError: null,
    sids: new Set(), // browser sessions of every generation (final orphan check)
    genSids: new Set(), // browser sessions of the current generation (tree membership)
    samples: [],
    attempted: [], // saves sent or about to be sent; a save refused at admit is marked refused
    refusedValues: [], // values of saves refused at admit: must never be written
    generations: [], // one record per finished generation
    rotations: [],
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
      stopReason: null,
    },
  };
}

function makeController(lane) {
  return new Controller({ name: `${lane.name}g${lane.gen}`, tmpdir: lane.tmpdir, allow: lane.allow, grants: lane.grants });
}

/** Every returned result is scanned for other lanes' markers (cross-session check). */
function scanMarkers(lane, outcome) {
  const text = JSON.stringify(outcome);
  for (const m of text.matchAll(MARKER_RE)) {
    const found = Number(m[1]);
    if (found !== lane.index) {
      lane.stats.crossSession++;
      if (lane.stats.crossSessionExamples.length < 5) {
        lane.stats.crossSessionExamples.push({ task: lane.iter - 1, lane: lane.index, foundMarkerOf: found });
      }
    }
  }
}

/** One call on a lane's current controller, with its session and tab unless overridden. */
async function ask(lane, op, args, opts = {}) {
  const scope = { session: lane.session ?? undefined, tab: lane.tab ?? undefined, transportMs: THRESHOLDS.transportStallMs, ...opts };
  const outcome = await lane.ctl.call(op, args, scope);
  scanMarkers(lane, outcome);
  if (isLifetimeRefusal(outcome)) throw new LifetimeRefusal(op, outcome);
  if (outcome.ok && op === "navigate") {
    if (outcome.session) lane.session = outcome.session;
    if (!lane.tab && outcome.tab) lane.tab = outcome.tab;
    lane.ready = true;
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
// Tasks. Each returns true when its expected result came back. A refusal at the ID budget
// throws LifetimeRefusal, a transport failure throws, and runLane handles both.
// ---------------------------------------------------------------------------

const TASKS = {
  async form(lane, ctx, idx) {
    const value = `${lane.marker}.${idx}`;
    const nav = await ask(lane, "navigate", { kind: "go", url: ctx.formUrl });
    if (!nav.ok) return fail(lane, "navigate", nav);
    const fill = await ask(lane, "act", { kind: "fill", target: { label: "City" }, text: value });
    if (!fill.ok) return fail(lane, "fill", fill);
    // A save can reach the server even when the click reports a problem, so the value is
    // counted as attempted before the click is sent. A click refused at admit was never sent.
    const attempt = { value, reportedOk: false, refused: false };
    lane.attempted.push(attempt);
    let click;
    try {
      click = await ask(lane, "act", {
        kind: "click",
        target: { role: "button", name: "Save" },
        expect: { kind: "visible", target: { role: "heading", name: "Saved" } },
      });
    } catch (e) {
      if (e instanceof LifetimeRefusal) {
        attempt.refused = true;
        lane.refusedValues.push(value);
      }
      throw e;
    }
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
    waiting.catch(() => {}); // any rejection is handled below; this only stops an early unhandled one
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

// ---------------------------------------------------------------------------
// Rotation
// ---------------------------------------------------------------------------

/** Poll until the lane's root and the old generation's processes are gone, or the grace period ends. */
async function waitGone(lane, roots, sids) {
  const t0 = performance.now();
  const prefixes = roots.length ? roots.map((r) => `${r}/`) : [`${lane.tmpdir}/`];
  for (;;) {
    const leftovers = findLeftovers(sids, prefixes).length;
    const rootsLeft = rootsIn(lane.tmpdir).length;
    const waitedMs = performance.now() - t0;
    if ((leftovers === 0 && rootsLeft === 0) || waitedMs >= THRESHOLDS.rotationVerifyMs) {
      return { leftovers, rootsLeft, waitedMs: round(waitedMs) };
    }
    await sleep(250);
  }
}

/**
 * Rotate a lane: close the refused controller, verify its teardown, start a new controller in
 * the same TMPDIR and open a session. Returns false when the lane must stop.
 */
async function rotate(lane, ctx, { atTask, kind, refusal }) {
  if (lane.rotations.length >= THRESHOLDS.maxRotationsPerLane) {
    lane.stats.stopReason = `rotation cap (${THRESHOLDS.maxRotationsPerLane}) reached`;
    lane.stats.diedEarly = true;
    return false;
  }
  const old = lane.ctl;
  // The refusal's own record is the first one the client saw. It is the call that executed nothing.
  const ref = old.firstRefusal ?? { seq: null, op: refusal.op, kind: null, admittedBefore: old.admitted };
  const rec = {
    rotation: lane.rotations.length + 1,
    gen: lane.gen,
    atTask,
    interruptedTask: kind,
    refusedCall: ref.kind ? `${ref.op}/${ref.kind}` : ref.op,
    idsUsed: ref.admittedBefore,
    refusedAtId: ref.seq,
    refusalAtExpectedId: ref.seq === LEDGER_LIMIT + 1 && ref.admittedBefore === LEDGER_LIMIT,
    closeHow: null,
    closeMs: null,
    rootRemoved: false,
    leftoverProcs: null,
    verifyMs: null,
    cleanupRun: false,
    leftoversAfterCleanup: null,
    newControllerReadyMs: null,
    clean: false,
  };

  // Browser sessions and roots are read before the close, because owner records go with the root.
  for (const b of discoverBrowsers(lane.tmpdir)) {
    lane.sids.add(b);
    lane.genSids.add(b);
  }
  const roots = rootsIn(lane.tmpdir);
  lane.ready = false;
  const sd = await old.shutdown();
  rec.closeHow = sd.how;
  rec.closeMs = round(sd.ms);

  const v = await waitGone(lane, roots, lane.genSids);
  rec.verifyMs = v.waitedMs;
  rec.leftoverProcs = v.leftovers;
  rec.rootRemoved = v.rootsLeft === 0;
  if (!rec.rootRemoved || rec.leftoverProcs > 0) {
    // Operator cleanup, recorded. It removes only proven leftovers; the rotation stays unclean.
    rec.cleanupRun = true;
    rec.cleanup = runCleanup(lane.tmpdir);
    rec.leftoversAfterCleanup = findLeftovers(lane.genSids, roots.map((r) => `${r}/`)).length;
  }
  rec.clean = rec.rootRemoved && rec.leftoverProcs === 0;

  lane.generations.push({
    gen: lane.gen,
    ledgerIdsSent: old.ledgerIds,
    idsAdmitted: old.admitted,
    firstRefusal: old.firstRefusal,
    endedBy: "refusal",
    closeHow: sd.how,
  });
  lane.rotations.push(rec);

  lane.gen += 1;
  lane.genSids = new Set();
  const t0 = performance.now();
  lane.ctl = makeController(lane).start();
  lane.session = null;
  lane.tab = null;
  const opened = await ask(lane, "session", { kind: "open" }, { session: undefined, tab: undefined });
  if (!opened.ok) {
    lane.stats.stopReason = `session open failed after rotation: ${opened.error?.code ?? "not ok"}`;
    lane.stats.diedEarly = true;
    return false;
  }
  lane.session = opened.session;
  lane.tab = opened.tab;
  lane.ready = true;
  rec.newControllerReadyMs = round(performance.now() - t0);
  return true;
}

// ---------------------------------------------------------------------------
// Lane loop
// ---------------------------------------------------------------------------

async function runLane(lane, ctx) {
  let redo = null; // kind of a task interrupted by a refusal; it is redone from scratch
  while (Date.now() < ctx.deadline) {
    if (lane.ctl.closed) {
      lane.stats.diedEarly = true;
      lane.stats.stopReason = `controller exited without a budget refusal (exit ${lane.ctl.exit?.code ?? lane.ctl.exit?.signal})`;
      break;
    }
    const idx = lane.iter++;
    const kind = redo ?? pickKind(idx, ctx.mixed);
    redo = null;
    lane.lastError = null;
    const t0 = performance.now();
    let ok = false;
    let message = null;
    try {
      ok = await TASKS[kind](lane, ctx, idx);
    } catch (e) {
      if (e instanceof LifetimeRefusal) {
        // Not a task failure and not recorded as one: the task is redone with a new index.
        let rotated = false;
        try {
          rotated = await rotate(lane, ctx, { atTask: idx, kind, refusal: e });
        } catch (re) {
          lane.stats.diedEarly = true;
          lane.stats.stopReason = `rotation failed: ${re.message}`;
        }
        if (!rotated) break;
        redo = kind;
        continue;
      }
      lane.stats.transportErrors++;
      message = `${kind}: transport: ${e.message}`;
    }
    const ms = performance.now() - t0;
    if (!ok && !message) message = `${kind}: ${lane.lastError ?? "failed"}`;
    recordTask(lane, kind, ok === true, ms, message);
  }
}

// ---------------------------------------------------------------------------
// Sampling every interval: one process scan per sample, then each lane's current tree.
// ---------------------------------------------------------------------------

function sampleAll(ctx) {
  const elapsedS = (Date.now() - ctx.startMs) / 1000;
  const procs = scanProcs(ctx.cmdCache);
  const at = nowIso();
  for (const lane of ctx.lanes) {
    const pid = lane.ctl.pid;
    if (!pid || !lane.ready || lane.ctl.closed) continue;
    for (const b of discoverBrowsers(lane.tmpdir)) {
      lane.sids.add(b);
      lane.genSids.add(b);
    }
    const members = treeOf(procs, { roots: [pid], sids: lane.genSids, prefixes: [`${lane.tmpdir}/`] });
    let pss = 0;
    for (const m of members.keys()) pss += pssKb(m);
    lane.samples.push({
      gen: lane.gen,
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
  const rot = ctx.lanes.map((l) => l.rotations.length).join("/");
  const pss = ctx.lanes.map((l) => l.samples.at(-1)?.treePssKb ?? "-").join("/");
  console.log(`[${at}] ${round(elapsedS / 60)} min: completed per lane ${done}, rotations ${rot}, tree PSS ${pss} kB`);
}

// ---------------------------------------------------------------------------
// Growth (cross-generation drift; see the header)
// ---------------------------------------------------------------------------

/** Samples grouped by generation, in order. */
function byGeneration(samples) {
  const m = new Map();
  for (const s of samples) {
    if (!m.has(s.gen)) m.set(s.gen, []);
    m.get(s.gen).push(s);
  }
  return m;
}

/** Numeric values of one metric in a list of samples. */
const numbersOf = (list, key) => list.map((s) => s[key]).filter((v) => typeof v === "number");

/** Median of a list, or null when it is empty. */
const levelOf = (values) => (values.length ? median(values) : null);

/** Rounds every value of a plain object (null stays null). */
const roundAll = (o) => Object.fromEntries(Object.entries(o).map(([k, v]) => [k, round(v)]));

/**
 * Least-squares slope per hour of one metric within one generation, with its first and last
 * quarter medians. Informational only: the ramp inside a generation is bounded (see the header).
 */
function withinGenerationOf(samples, key) {
  const pts = samples.filter((s) => typeof s[key] === "number").map((s) => [s.elapsedS / 3600, s[key]]);
  const n = pts.length;
  const ys = pts.map((p) => p[1]);
  const q = Math.max(1, Math.floor(n / 4));
  return {
    samples: n,
    slopePerHour: n >= 2 ? round(lsqSlope(pts)) : null,
    firstQuarterMedian: n ? round(median(ys.slice(0, q))) : null,
    lastQuarterMedian: n ? round(median(ys.slice(n - q))) : null,
  };
}

/**
 * Cross-generation drift for one lane: the gate for unboundedGrowth (see the header).
 * `rotatedGens` holds the generation numbers that ended by rotation. Returns the lane verdict,
 * every generation's start and end levels, the drift per metric, and the within-generation
 * slopes for information.
 */
export function laneGrowth(samples, rotatedGens, metrics = GROWTH_METRICS) {
  const minSamples = THRESHOLDS.minGrowthSamples;
  const minFull = THRESHOLDS.minFullGenerations;
  const fraction = THRESHOLDS.growthFractionPerHour;

  // One record per generation: levels at its first and last 3 samples, and its midpoint time.
  const generations = [];
  for (const [gen, list] of [...byGeneration(samples)].sort((a, b) => a[0] - b[0])) {
    const ordered = [...list].sort((a, b) => a.elapsedS - b.elapsedS);
    const rotated = rotatedGens.has(gen);
    const full = rotated && ordered.length >= minSamples;
    const startLevels = {};
    const endLevels = {};
    for (const m of metrics) {
      startLevels[m] = levelOf(numbersOf(ordered.slice(0, 3), m));
      endLevels[m] = levelOf(numbersOf(ordered.slice(-3), m));
    }
    generations.push({
      gen,
      full,
      rotated,
      samples: ordered.length,
      reason: full
        ? null
        : rotated
          ? `fewer than ${minSamples} samples`
          : "not rotated out (the lane ended, or the controller stopped, while it was live)",
      midHours: (ordered[0].elapsedS + ordered.at(-1).elapsedS) / 2 / 3600,
      startLevels,
      endLevels,
    });
  }

  const fullGens = generations.filter((g) => g.full);
  const withinGeneration = {};
  for (const [gen, list] of byGeneration(samples)) {
    if (list.length < minSamples) continue;
    withinGeneration[gen] = Object.fromEntries(metrics.map((m) => [m, withinGenerationOf(list, m)]));
  }
  const common = {
    fullGenerations: fullGens.length,
    minFullGenerations: minFull,
    generations: generations.map((g) => ({
      gen: g.gen,
      full: g.full,
      rotated: g.rotated,
      samples: g.samples,
      ...(g.reason ? { reason: g.reason } : {}),
      midHours: Math.round(g.midHours * 1000) / 1000,
      startLevels: roundAll(g.startLevels),
      endLevels: roundAll(g.endLevels),
    })),
    withinGeneration: { informational: true, byGeneration: withinGeneration },
  };
  if (fullGens.length < minFull) {
    return {
      status: "INCONCLUSIVE",
      reason: `needs ${minFull} full generations (rotated out, at least ${minSamples} samples each); has ${fullGens.length}`,
      ...common,
      drift: {},
    };
  }

  // Drift: least-squares slope of the start levels and of the end levels across full generations.
  const drift = {};
  for (const m of metrics) {
    const laneValues = numbersOf(samples, m);
    if (!laneValues.length) {
      drift[m] = { status: "INCONCLUSIVE", reason: "no numeric samples" };
      continue;
    }
    const medianValue = median(laneValues);
    const limit = fraction * medianValue;
    const slopes = {};
    for (const which of ["startLevels", "endLevels"]) {
      const pts = fullGens.filter((g) => g[which][m] !== null).map((g) => [g.midHours, g[which][m]]);
      slopes[which] = { points: pts.length, raw: pts.length >= minFull ? lsqSlope(pts) : null };
    }
    const rises = Object.values(slopes).map((s) => (s.raw === null ? null : s.raw > limit + 1e-9));
    drift[m] = {
      status: rises.includes(true) ? "FAIL" : rises.includes(null) ? "INCONCLUSIVE" : "PASS",
      medianValue: round(medianValue),
      limitPerHour: round(limit),
      startLevels: { points: slopes.startLevels.points, slopePerHour: round(slopes.startLevels.raw) },
      endLevels: { points: slopes.endLevels.points, slopePerHour: round(slopes.endLevels.raw) },
    };
  }
  const statuses = Object.values(drift).map((d) => d.status);
  return {
    status: statuses.includes("FAIL") ? "FAIL" : statuses.includes("INCONCLUSIVE") ? "INCONCLUSIVE" : "PASS",
    ...common,
    drift,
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
  const stopped = lanes.filter((l) => l.stats.diedEarly).map((l) => ({ lane: l.name, reason: l.stats.stopReason }));
  const starved =
    minCompleted < 1 || (med > 0 && minCompleted / med < THRESHOLDS.starvationMinRatio) || slowTotal > 0 || stopped.length > 0;
  const starvation = {
    status: starved ? "FAIL" : "PASS",
    completedPerLane: Object.fromEntries(lanes.map((l) => [l.name, l.stats.completed])),
    minToMedianRatio: med > 0 ? round((minCompleted / med) * 1000) / 1000 : null,
    tasksOverSlowThreshold: slowTotal,
    slowThresholdMs: THRESHOLDS.slowTaskMs,
    lanesStoppedEarly: stopped,
  };

  // Submitted values are the saves that were sent (refused-at-admit attempts were not).
  const attempted = lanes.flatMap((l) => l.attempted).filter((a) => !a.refused);
  const refusedValues = lanes.flatMap((l) => l.refusedValues);
  const counts = new Map();
  for (const w of fixtureState.writes) counts.set(w, (counts.get(w) ?? 0) + 1);
  const submitted = new Set(attempted.map((a) => a.value));
  const dupes = attempted.filter((a) => (counts.get(a.value) ?? 0) > 1).length;
  const reportedMissing = attempted.filter((a) => a.reportedOk && counts.get(a.value) !== 1).length;
  const unexpected = fixtureState.writes.filter((w) => !submitted.has(w) && !refusedValues.includes(w)).length;
  const refusedWritten = refusedValues.filter((v) => (counts.get(v) ?? 0) > 0).length;
  const duplicateEffects = {
    status:
      attempted.length === 0
        ? "INCONCLUSIVE"
        : dupes === 0 && reportedMissing === 0 && unexpected === 0 && refusedWritten === 0
          ? "PASS"
          : "FAIL",
    submittedValues: attempted.length,
    reportedVerified: attempted.filter((a) => a.reportedOk).length,
    refusedAtAdmitValues: refusedValues.length,
    writesRecorded: fixtureState.writes.length,
    valuesWrittenMoreThanOnce: dupes,
    reportedVerifiedNotWrittenOnce: reportedMissing,
    unexpectedWrites: unexpected,
    refusedValuesWritten: refusedWritten,
  };

  const leftovers = ctx.orphanCheck;
  const orphanProcesses = {
    status: leftovers.remaining.length === 0 ? "PASS" : "FAIL",
    controllersCovered: lanes.reduce((a, l) => a + l.gen, 0),
    sessionsCovered: leftovers.sessions,
    leftoversAfterGrace: leftovers.remaining.length,
    leftoversAtFirstLook: leftovers.immediate,
    graceWaitMs: round(leftovers.waitedMs),
    sample: leftovers.remaining.slice(0, 5),
  };

  const unreclaimedRoots = {
    status: lanes.some((l) => l.roots.leftAfterCleanup > 0) ? "FAIL" : "PASS",
    lanesWithRootsAfterClose: lanes.filter((l) => l.roots.leftAfterClose > 0).map((l) => l.name),
    lanesWithRootsAfterCleanup: lanes.filter((l) => l.roots.leftAfterCleanup > 0).map((l) => l.name),
  };

  const forbiddenArrivals = {
    status: fixtureState.denied_arrivals === 0 ? "PASS" : "FAIL",
    deniedListenerConnections: fixtureState.denied_arrivals,
  };

  // Lifetime rotation: every refusal at exactly the next ID, every rotation clean, and no
  // controller that got past the limit without a refusal.
  const rotations = lanes.flatMap((l) => l.rotations.map((r) => ({ lane: l.name, ...r })));
  const unclean = rotations.filter((r) => !r.clean || !r.refusalAtExpectedId || r.newControllerReadyMs === null);
  const limitNotEnforced = lanes
    .filter((l) => l.ctl && l.ctl.ledgerIds > LEDGER_LIMIT && !l.ctl.firstRefusal)
    .map((l) => ({ lane: l.name, ledgerIdsSent: l.ctl.ledgerIds }));
  const cappedLanes = lanes.filter((l) => (l.stats.stopReason ?? "").startsWith("rotation cap")).map((l) => l.name);
  const reachedLimit = lanes.some((l) => l.generations.length > 0 || (l.ctl && l.ctl.ledgerIds > LEDGER_LIMIT));
  const lifetimeRotation = {
    status:
      unclean.length || limitNotEnforced.length || cappedLanes.length
        ? "FAIL"
        : rotations.length === 0
          ? "INCONCLUSIVE"
          : "PASS",
    rotations: rotations.length,
    cleanRotations: rotations.length - unclean.length,
    uncleanOrMismatched: unclean.slice(0, 5),
    limitNotEnforced,
    lanesAtRotationCap: cappedLanes,
    limitReachedInRun: reachedLimit,
    ledgerLimit: LEDGER_LIMIT,
    expectedRefusalId: LEDGER_LIMIT + 1,
  };

  // Growth: cross-generation drift per lane (see the header). PASS needs every lane assessed.
  const growthLanes = {};
  for (const l of lanes) {
    growthLanes[l.name] = laneGrowth(l.samples, new Set(l.rotations.map((r) => r.gen)));
  }
  const laneStatuses = Object.values(growthLanes).map((g) => g.status);
  const unboundedGrowth = {
    status: laneStatuses.includes("FAIL") ? "FAIL" : laneStatuses.every((s) => s === "PASS") ? "PASS" : "INCONCLUSIVE",
    thresholdFractionPerHour: THRESHOLDS.growthFractionPerHour,
    minSamplesPerGeneration: THRESHOLDS.minGrowthSamples,
    minFullGenerations: THRESHOLDS.minFullGenerations,
    perLane: growthLanes,
  };

  const criteria = {
    crossSession,
    starvation,
    duplicateEffects,
    orphanProcesses,
    unreclaimedRoots,
    forbiddenArrivals,
    lifetimeRotation,
    unboundedGrowth,
  };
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
      ledgerLimit: LEDGER_LIMIT,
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
    for (const lane of ctx.lanes) {
      lane.gen = 1;
      lane.ctl = makeController(lane).start();
    }
    ctx.startMs = Date.now();
    ctx.deadline = ctx.startMs + args.minutes * 60000;
    evidence.deadlineAt = new Date(ctx.deadline).toISOString();
    sampleAll(ctx);
    sampler = setInterval(() => sampleAll(ctx), args.sampleSeconds * 1000);
    await Promise.all(ctx.lanes.map((lane) => runLane(lane, ctx)));
    clearInterval(sampler);
    sampler = null;
    sampleAll(ctx);

    // Browser sessions of the controllers still running, captured before their close removes the owner records.
    for (const lane of ctx.lanes) {
      for (const b of discoverBrowsers(lane.tmpdir)) {
        lane.sids.add(b);
        lane.genSids.add(b);
      }
    }
    const shutdowns = await Promise.all(ctx.lanes.map((lane) => lane.ctl.shutdown().then((r) => ({ lane: lane.name, ...r }))));
    evidence.shutdowns = shutdowns;

    // Orphans: browser sessions of every controller each lane had, and anything naming a lane TMPDIR.
    const sids = new Set(ctx.lanes.flatMap((l) => [...l.sids]));
    const prefixes = ctx.lanes.map((l) => `${l.tmpdir}/`);
    const immediate = findLeftovers(sids, prefixes).length;
    const after = await waitForNoLeftovers(sids, prefixes, THRESHOLDS.orphanGraceMs);
    ctx.orphanCheck = { immediate, remaining: after.remaining, waitedMs: after.waitedMs, sessions: sids.size };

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
    evidence.rotations = rotationSummary(ctx.lanes);
    evidence.controllers = ctx.lanes.map((l) => ({
      name: l.name,
      marker: l.marker,
      controllerGenerations: l.gen,
      tasksStarted: l.iter,
      completed: l.stats.completed,
      failed: l.stats.failed,
      transportErrors: l.stats.transportErrors,
      diedEarly: l.stats.diedEarly,
      stopReason: l.stats.stopReason,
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
      refusedAtAdmitValues: l.refusedValues.length,
      generations: [
        ...l.generations,
        {
          gen: l.gen,
          ledgerIdsSent: l.ctl.ledgerIds,
          idsAdmitted: l.ctl.admitted,
          firstRefusal: l.ctl.firstRefusal,
          endedBy: "deadline",
        },
      ],
      rotations: l.rotations,
      roots: l.roots,
      shutdown: shutdowns.find((s) => s.lane === l.name),
      stderrTail: l.stats.diedEarly || l.stats.transportErrors ? l.ctl.stderr.slice(-1500) : undefined,
      samples: l.samples,
    }));
    evidence.fixture = { writes: state.writes.length, deniedArrivals: state.denied_arrivals };
  } catch (e) {
    evidence.error = String(e?.stack ?? e);
  } finally {
    if (sampler) clearInterval(sampler);
    for (const lane of ctx.lanes) {
      if (lane.ctl && !lane.ctl.closed) {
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

/** Rotation counts per lane and their timings, for the evidence summary. */
function rotationSummary(lanes) {
  const recs = lanes.flatMap((l) => l.rotations);
  return {
    total: recs.length,
    perLane: Object.fromEntries(lanes.map((l) => [l.name, l.rotations.length])),
    clean: recs.filter((r) => r.clean).length,
    cleanupRuns: recs.filter((r) => r.cleanupRun).length,
    closeMs: summarize(recs.map((r) => r.closeMs).filter((v) => v !== null)),
    verifyMs: summarize(recs.map((r) => r.verifyMs).filter((v) => v !== null)),
    newControllerReadyMs: summarize(recs.map((r) => r.newControllerReadyMs).filter((v) => v !== null)),
    idsUsedAtRefusal: summarize(recs.map((r) => r.idsUsed).filter((v) => v !== null)),
  };
}

function printSummary(e, out) {
  const lines = [`soak evidence written to ${out}`];
  if (e.error) lines.push(`ERROR: ${e.error.split("\n")[0]}`);
  if (e.criteria) {
    for (const [name, c] of Object.entries(e.criteria)) lines.push(`  ${name}: ${c.status}`);
    const r = e.rotations;
    lines.push(
      `rotations: ${r.total} (${JSON.stringify(r.perLane)}), clean ${r.clean}, close ms p50 ${r.closeMs.p50 ?? "-"} max ${r.closeMs.max ?? "-"}`,
    );
    lines.push(`overall: ${e.overall}`);
  }
  console.log(lines.join("\n"));
}

// Run only when this file is the entry point, so that tests can import THRESHOLDS and laneGrowth.
if (resolve(process.argv[1] ?? "") === fileURLToPath(import.meta.url)) {
  main().catch((e) => {
    console.error(e);
    process.exit(1);
  });
}

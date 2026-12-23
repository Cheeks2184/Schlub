#!/usr/bin/env node
// Controller-layer benchmark runner (test-only, never shipped).
//
// Runs the same 8 browser tasks with three tools (Schlub MCP, Playwright MCP 0.0.88,
// agent-browser 0.45.1), each through its own driver, graded from the fixture's
// server-side ledger. Every run gets a fresh tool process, a fresh browser and a
// reset ledger, inside its own systemd slice for CPU and memory accounting.
//
//   node controller/run.mjs --out <dir> [--tools schlub,playwright,agent-browser]
//                           [--tasks T1,T2,...] [--master-seed N] [--no-warmup]
//
// Visible-result variants (T6-visible, T7-visible, T8-visible) run only when named in
// --tasks; they are outside the default matrix and the headline totals (see tasks.mjs).
//
// Outputs in <dir>: manifest.json, schedule.json, rows.jsonl (one row per run),
// summary.json and summary.md. The Markdown table is also printed to stdout.
// Each row carries the S4a recovery measures (passedButReportedFailed, repeatedWrite,
// verificationTimeouts, verificationTimeoutMs, unmeasured), derived in lib/measures.mjs.

import { mkdirSync, appendFileSync, writeFileSync, rmSync, existsSync, readdirSync, copyFileSync } from "node:fs";
import { join, resolve, dirname, basename } from "node:path";
import { fileURLToPath } from "node:url";
import { performance } from "node:perf_hooks";
import { spawnSync } from "node:child_process";

import { TASKS, WARMUP, taskById, suiteOf } from "../tasks.mjs";
import { shuffle, deriveSeed } from "../lib/prng.mjs";
import { startFixture } from "../lib/fixture.mjs";
import { McpStdioClient } from "../lib/mcp-client.mjs";
import { Recorder } from "../lib/recorder.mjs";
import { newRunId, wrap, readStats, listProcesses, stopSlice, sliceDir } from "../lib/cgroup.mjs";
import { stopper, STOPPED_EXIT } from "../lib/stop.mjs";
import { repoFacts, hostFacts, chromeFacts, browserMainArgv, assertNoSandboxFlag, sha256File } from "../lib/manifest.mjs";
import { parseExperiments } from "../lib/experiments.mjs";
import { buildSummary, toMarkdown } from "../lib/report.mjs";
import { expectedWritesOf, recoveryFields, resultsFromCallLog, finalCallFailed, gradeControllerRun } from "../lib/measures.mjs";

import * as schlubDriver from "./drivers/schlub.mjs";
import * as playwrightDriver from "./drivers/playwright.mjs";
import * as agentBrowserDriver from "./drivers/agent-browser.mjs";

const HERE = dirname(fileURLToPath(import.meta.url));
const REPO = resolve(HERE, "..", "..");
const MASTER_SEED_DEFAULT = 20261222;
const RUN_TIMEOUT_MS = 150000;
const SETTLE_MS = 250; // same settle the S3 gate uses before reading the ledger

/** Tool paths. Environment overrides exist so the harness can run on another machine. */
const CFG = {
  repo: REPO,
  // Binaries are copied into <out>/bin at start (see main), so a rebuild elsewhere in the
  // workspace cannot change them mid-run. BENCH_SCHLUB_BIN / BENCH_FIXTURE_BIN select the source.
  schlubBin: process.env.BENCH_SCHLUB_BIN ?? join(REPO, "target/release/schlub"),
  fixtureBin: process.env.BENCH_FIXTURE_BIN ?? join(REPO, "target/release/schlub-fixture"),
  // Experiment arms for Schlub only (bench/lib/experiments.mjs); empty is the default arm.
  schlubExperiments: parseExperiments(process.env.BENCH_SCHLUB_EXPERIMENTS),
  chrome: "/usr/bin/google-chrome",
  nodeBin: process.execPath,
  // No defaults: these are installed per machine (see bench/README.md). Preflight fails
  // with a clear message when a selected tool's path is unset.
  playwrightCli: process.env.BENCH_PLAYWRIGHT_CLI ?? null,
  agentBrowserBin: process.env.BENCH_AGENT_BROWSER ?? null,
};

const DRIVERS = {
  schlub: schlubDriver,
  playwright: playwrightDriver,
  "agent-browser": agentBrowserDriver,
};

function parseArgs(argv) {
  const a = { tools: null, tasks: null, masterSeed: MASTER_SEED_DEFAULT, warmup: true, out: null };
  for (let i = 0; i < argv.length; i++) {
    const k = argv[i];
    if (k === "--out") a.out = argv[++i];
    else if (k === "--tools") a.tools = argv[++i].split(",");
    else if (k === "--tasks") a.tasks = argv[++i].split(",");
    else if (k === "--master-seed") a.masterSeed = Number(argv[++i]);
    else if (k === "--no-warmup") a.warmup = false;
    else throw new Error(`unknown argument ${k}`);
  }
  if (!a.out) throw new Error("usage: node controller/run.mjs --out <dir> [--tools ...] [--tasks ...] [--master-seed N] [--no-warmup]");
  return a;
}

function withTimeout(promise, ms, label) {
  let t;
  promise.catch(() => {}); // a late rejection after the timeout must not be unhandled
  return Promise.race([
    promise.finally(() => clearTimeout(t)),
    new Promise((_, reject) => {
      t = setTimeout(() => reject(new Error(label)), ms);
    }),
  ]);
}

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

/**
 * Count browser profile directories left in /tmp. Taken before and after the whole
 * benchmark: a tool that leaves profiles behind shows up here as growth.
 */
function profileDirCensus() {
  const out = {};
  for (const [label, re] of [
    ["schlub", /^schlub-/],
    ["playwright", /^playwright_chromiumdev_profile-/],
    ["agent-browser", /^agent-browser-chrome-/],
  ]) {
    out[label] = readdirSync("/tmp").filter((n) => re.test(n)).length;
  }
  return out;
}
const nowMs = () => performance.now();

/** Pre-flight: every binary exists and the per-run cgroup accounting works here. */
function preflight(toolIds) {
  const need = [CFG.fixtureBin, CFG.chrome];
  if (toolIds.includes("schlub")) need.push(CFG.schlubBin);
  if (toolIds.includes("playwright")) need.push(CFG.playwrightCli);
  if (toolIds.includes("agent-browser")) need.push(CFG.agentBrowserBin);
  if (toolIds.includes("playwright") && !CFG.playwrightCli) throw new Error("set BENCH_PLAYWRIGHT_CLI to @playwright/mcp's cli.js");
  if (toolIds.includes("agent-browser") && !CFG.agentBrowserBin) throw new Error("set BENCH_AGENT_BROWSER to the agent-browser binary");
  for (const p of need) if (!existsSync(p)) throw new Error(`missing required binary: ${p}`);
  const rid = newRunId();
  const probe = spawnSync("systemd-run", ["--user", "--scope", "-q", `--slice=sbench-${rid}.slice`, "--", "sh", "-c", "sleep 0.05"], { stdio: "ignore" });
  if (probe.status !== 0) throw new Error("systemd-run --user --scope failed: per-run accounting unavailable");
  const stats = (() => {
    try {
      return readStats(rid);
    } catch {
      return null;
    }
  })();
  stopSlice(rid);
  if (!stats) throw new Error("cgroup stats unreadable for the probe slice");
}

/** Once-per-tool facts: MCP tools/list and initialize instructions, or the CLI's skill text. */
async function measureOnce(tool, fx, out) {
  const drv = DRIVERS[tool];
  if (drv.kind === "cli") return drv.measureOnce({ cfg: CFG });
  const rid = newRunId();
  const argv = drv.serverArgv({ cfg: CFG, allowedOrigin: fx.allowed, runId: rid });
  const work = join(out, "work", rid);
  mkdirSync(work, { recursive: true });
  const env = drv.runEnv ? drv.runEnv({ runId: rid, cfg: CFG }) : { ...process.env };
  const c = new McpStdioClient({ argv: wrap(rid, argv), env, name: tool, cwd: work }).start();
  try {
    const init = await withTimeout(c.initialize(drv.PROTOCOL_VERSION), 60000, "initialize timeout");
    const tl = await withTimeout(c.listTools(), 30000, "tools/list timeout");
    return {
      serverInfo: init.serverInfo,
      toolCount: tl.tools.length,
      toolListBytes: Buffer.byteLength(JSON.stringify(tl)),
      instructionBytes: Buffer.byteLength(init.instructions ?? ""),
      version: drv.versionOf ? drv.versionOf({ serverInfo: init.serverInfo, cfg: CFG }) : `${init.serverInfo?.name} ${init.serverInfo?.version}`,
    };
  } finally {
    await c.close(2000);
    stopSlice(rid);
    rmSync(work, { recursive: true, force: true });
  }
}

function buildSchedule(toolIds, taskIds, masterSeed, withWarmup) {
  const sched = [];
  if (withWarmup) {
    for (const tool of shuffle(toolIds, deriveSeed(masterSeed, "warmup-order"))) {
      sched.push({ phase: "warmup", tool, task: WARMUP.task, seed: WARMUP.seed, block: 0 });
    }
  }
  const taskOrderBlocks = {};
  for (let b = 1; b <= 5; b++) {
    const tasks = shuffle(taskIds, deriveSeed(masterSeed, "block-order", b));
    taskOrderBlocks[b] = tasks;
    for (const tid of tasks) {
      const task = taskById(tid);
      const seed = task.seeds[b - 1];
      const order = shuffle(toolIds, deriveSeed(masterSeed, "tool-order", b, tid));
      for (const tool of order) sched.push({ phase: "measured", tool, task: tid, seed, block: b });
    }
  }
  return { entries: sched, taskOrderBlocks };
}

async function main() {
  const args = parseArgs(process.argv.slice(2));
  const out = resolve(args.out);
  mkdirSync(join(out, "work"), { recursive: true });
  const rowsPath = join(out, "rows.jsonl");
  writeFileSync(rowsPath, "");

  const toolIds = args.tools ?? Object.keys(DRIVERS);
  for (const t of toolIds) if (!DRIVERS[t]) throw new Error(`unknown tool ${t}`);
  const taskIds = args.tasks ?? TASKS.map((t) => t.id);
  preflight(toolIds);

  const startedAt = new Date().toISOString();
  const t0 = nowMs();
  const manifest = {
    startedAt,
    masterSeed: args.masterSeed,
    repo: repoFacts(REPO),
    host: hostFacts(),
    chrome: chromeFacts(CFG.chrome),
    tools: {},
    protocol: {
      warmups: args.warmup ? "one per tool, task T7 seed 99, discarded" : "disabled (--no-warmup)",
      order: "per seed block: task order and tool order from seeded mulberry32 (see schedule.json)",
      settleMs: SETTLE_MS,
      runTimeoutMs: RUN_TIMEOUT_MS,
    },
    commandLine: process.argv.slice(2),
    profileDirsBefore: profileDirCensus(),
  };
  for (const t of toolIds) manifest.tools[t] = { argvTemplate: null, browserArgv: null, noSandboxFlagAbsent: null, headless: null, version: null, once: null };

  // Snapshot the binaries used by this run and record their digests.
  const binDir = join(out, "bin");
  mkdirSync(binDir, { recursive: true });
  const srcSchlub = CFG.schlubBin;
  const srcFixture = CFG.fixtureBin;
  CFG.schlubBin = join(binDir, "schlub");
  CFG.fixtureBin = join(binDir, "schlub-fixture");
  copyFileSync(srcSchlub, CFG.schlubBin);
  copyFileSync(srcFixture, CFG.fixtureBin);
  manifest.binaries = {
    buildRevision: process.env.BENCH_BUILD_REVISION ?? "not provided (BENCH_BUILD_REVISION unset)",
    schlub: { source: srcSchlub, sha256: sha256File(CFG.schlubBin) },
    fixture: { source: srcFixture, sha256: sha256File(CFG.fixtureBin) },
  };
  manifest.schlubBinarySha256 = manifest.binaries.schlub.sha256;
  manifest.schlubExperiments = CFG.schlubExperiments;
  manifest.fixtureBinarySha256 = manifest.binaries.fixture.sha256;

  const fx = await startFixture(CFG.fixtureBin);
  const { entries, taskOrderBlocks } = buildSchedule(toolIds, taskIds, args.masterSeed, args.warmup);
  writeFileSync(join(out, "schedule.json"), JSON.stringify({ masterSeed: args.masterSeed, blockTaskOrder: taskOrderBlocks, runs: entries }, null, 2));

  // Once per tool: tools/list bytes and instruction bytes (MCP), or skill text bytes (CLI).
  for (const t of toolIds) {
    manifest.tools[t].once = await measureOnce(t, fx, out);
  }
  writeFileSync(join(out, "manifest.json"), JSON.stringify(manifest, null, 2));

  const rows = [];
  let runNo = 0;
  const shouldStop = stopper(out);
  let stopped = null;
  try {
    for (const entry of entries) {
      // Stop only between runs: every completed row is already in rows.jsonl.
      stopped = shouldStop();
      if (stopped) break;
      runNo += 1;
      const row = await runOne(entry, { fx, out, manifest, args, runNo });
      rows.push(row);
      appendFileSync(rowsPath, JSON.stringify(row) + "\n");
      const tag = row.warmup ? "warmup" : `block ${row.block}`;
      process.stderr.write(
        `[${runNo}/${entries.length}] ${tag} ${row.tool} ${row.task} seed ${row.seed}: ${row.pass ? "PASS" : "FAIL"}` +
          `${row.pass ? "" : ` (${row.failure})`} calls=${row.calls} bytes=${row.responseBytes} wall=${Math.round(row.wallMs)}ms\n`,
      );
    }
  } finally {
    await fx.stop();
  }
  if (stopped) {
    // A partial matrix has no summary: its statistics would mix incomplete blocks.
    manifest.stoppedAt = new Date().toISOString();
    manifest.stoppedBy = stopped;
    manifest.completedRuns = rows.length;
    writeFileSync(join(out, "manifest.json"), JSON.stringify(manifest, null, 2));
    rmSync(join(out, "work"), { recursive: true, force: true });
    process.stderr.write(`stopped (${stopped}) after ${rows.length} of ${entries.length} runs; rows kept in ${rowsPath}\n`);
    process.exit(STOPPED_EXIT);
  }

  manifest.profileDirsAfter = profileDirCensus();
  manifest.finishedAt = new Date().toISOString();
  manifest.totalWallMs = Math.round(nowMs() - t0);
  writeFileSync(join(out, "manifest.json"), JSON.stringify(manifest, null, 2));

  const tools = toolIds.map((id) => ({ id }));
  // Built from the requested IDs (not TASKS) so diagnostic tasks, which live in
  // DIAGNOSTIC_TASKS, get their own cells. report.mjs keeps them out of the totals.
  const tasks = taskIds.map((id) => taskById(id));
  const onceByTool = Object.fromEntries(toolIds.map((t) => [t, manifest.tools[t].once]));
  const summary = buildSummary(rows, { tools, tasks, toolOnce: onceByTool });
  summary.masterSeed = args.masterSeed;
  summary.totalWallMs = manifest.totalWallMs;
  summary.runs = rows.length;
  summary.measuredRuns = rows.filter((r) => !r.warmup).length;
  writeFileSync(join(out, "summary.json"), JSON.stringify(summary, null, 2));
  const md = toMarkdown(summary, { tools, tasks });
  writeFileSync(join(out, "summary.md"), md + "\n");
  rmSync(join(out, "work"), { recursive: true, force: true });
  process.stdout.write(md + `\n\nTotal wall time: ${(manifest.totalWallMs / 1000).toFixed(1)} s for ${rows.length} runs (${summary.measuredRuns} measured + ${rows.length - summary.measuredRuns} warm-up).\n`);
}

async function runOne(entry, { fx, out, manifest, args, runNo }) {
  const drv = DRIVERS[entry.tool];
  const task = taskById(entry.task);
  const runId = newRunId();
  const work = join(out, "work", runId);
  mkdirSync(work, { recursive: true });
  await fx.reset();

  const rec = new Recorder({ runId });
  const url = fx.s3Url(task.pageFor(entry.seed));
  const env = drv.runEnv ? drv.runEnv({ runId, cfg: CFG }) : { ...process.env };
  let client = null;
  let startupMs = null;
  let serverInfo = null;
  let answer;
  let driverError = null;
  let survivorsBeforeKill = null;
  let sliceRemoved = null;

  try {
    if (drv.kind === "mcp") {
      const argv = drv.serverArgv({ cfg: CFG, allowedOrigin: fx.allowed, runId });
      if (!manifest.tools[entry.tool].argvTemplate) manifest.tools[entry.tool].argvTemplate = argv;
      client = new McpStdioClient({ argv: wrap(runId, argv), env, name: entry.tool, cwd: work }).start();
      const s0 = nowMs();
      const init = await withTimeout(client.initialize(drv.PROTOCOL_VERSION), 60000, "initialize timeout");
      startupMs = nowMs() - s0;
      serverInfo = init.serverInfo;
    } else {
      // CLI tools have no persistent handshake. Their startup is one no-browser invocation.
      const s0 = nowMs();
      await drv.startup({ cfg: CFG, runId, env, cwd: work });
      startupMs = nowMs() - s0;
    }
    const p = drv.runTask({ client, rec, task, seed: entry.seed, url, cfg: CFG, env, cwd: work, runId, allowedOrigin: fx.allowed });
    const res = await withTimeout(p, RUN_TIMEOUT_MS, `run exceeded ${RUN_TIMEOUT_MS} ms`);
    answer = res?.answer;
  } catch (e) {
    driverError = String(e && e.message ? e.message : e).split("\n")[0];
  }

  // Settle, then read the ledger and the truth endpoint. Neither is visible to a driver.
  await sleep(SETTLE_MS);
  const state = await fx.state();
  const ledger = state.s3.map((e) => [e.action, e.item]);
  const truth = task.truthPath ? await fx.getJson(`/s3/${task.truthPath(entry.seed)}`) : null;
  // The server-side grade is computed even after a driver error: a write can reach the
  // server while the tool's last answer is an error (for example outcome_unknown on a silent
  // page), and that is exactly the case passedButReportedFailed measures (PR #8 review). The
  // run's own pass still requires the driver to finish, as before, so headline totals keep
  // their meaning; `serverPass` records the independent grade on its own.
  const { grade, pass, serverPass } = gradeControllerRun({ task, seed: entry.seed, ledger, answer, truth, driverError });
  const wallMs = rec.elapsedSinceFirstCallMs();

  // Read the run's resources before the tool is closed, as the protocol requires.
  let cpuMs = null;
  let peakMemMiB = null;
  let browserArgv = null;
  try {
    const st = readStats(runId);
    cpuMs = st.cpuMs;
    peakMemMiB = st.peakMemMiB;
    browserArgv = browserMainArgv(listProcesses(runId));
  } catch (e) {
    rec.note(`stats unavailable: ${e.message}`);
  }
  if (browserArgv && manifest.tools[entry.tool].browserArgv === null) {
    manifest.tools[entry.tool].browserArgv = browserArgv;
    manifest.tools[entry.tool].noSandboxFlagAbsent = assertNoSandboxFlag(browserArgv);
    manifest.tools[entry.tool].headless = browserArgv.some((a) => a === "--headless" || a.startsWith("--headless="));
    if (!assertNoSandboxFlag(browserArgv)) throw new Error(`${entry.tool} launched Chrome with --no-sandbox; refusing to measure`);
  }

  // Close the tool and make sure nothing survives into the next run.
  if (client) {
    const alive = listProcesses(runId).length;
    await client.close(3000);
    survivorsBeforeKill = Math.max(0, listProcesses(runId).length);
    rec.note(`processes in slice at close: ${alive}`);
  }
  if (drv.teardown) await drv.teardown({ runId, env, cfg: CFG, cwd: work });
  sliceRemoved = stopSlice(runId);
  rmSync(work, { recursive: true, force: true });

  // Profile evidence: the browser's --user-data-dir must be gone once the tool has closed.
  // If the tool left it, the harness removes it and records that the tool did not.
  const udd = browserArgv?.find((a) => a.startsWith("--user-data-dir="))?.slice("--user-data-dir=".length) ?? null;
  const profileRoot = udd ? (basename(udd) === "profile" ? dirname(udd) : udd) : null;
  let profileLeftByTool = null;
  let profileRemovedByHarness = false;
  if (profileRoot && profileRoot.startsWith("/tmp/")) {
    profileLeftByTool = existsSync(profileRoot);
    if (profileLeftByTool) {
      rmSync(profileRoot, { recursive: true, force: true });
      profileRemovedByHarness = true;
    }
  }

  const version = drv.versionOf
    ? drv.versionOf({ serverInfo, cfg: CFG, manifestTool: manifest.tools[entry.tool] })
    : serverInfo
      ? `${serverInfo.name} ${serverInfo.version}`
      : null;
  if (version && !manifest.tools[entry.tool].version) manifest.tools[entry.tool].version = version;

  // Recovery measures (S4a). Verification fields are derived only for tools that return
  // Schlub envelopes; the others are null with the reason. The final-result measure uses the
  // last recorded call's status.
  const recovery = recoveryFields({
    pass: serverPass,
    ledger,
    expected: expectedWritesOf(task, { seed: entry.seed, truth }),
    finalFailed: finalCallFailed(rec.callLog),
    results: resultsFromCallLog(rec.callLog),
    structured: drv.REPORTS_ERROR_CODES === true,
    unstructuredReason: `${drv.TOOL_LABEL} returns plain text, not Schlub error envelopes`,
  });

  return {
    runNo,
    phase: entry.phase,
    warmup: entry.phase === "warmup",
    block: entry.block || null,
    tool: entry.tool,
    task: task.id,
    taskName: task.name,
    seed: entry.seed,
    variant: task.variant ?? null,
    suite: suiteOf(task),
    pass,
    serverPass,
    failure: pass ? null : grade.reason,
    ledgerEntries: ledger.length,
    calls: rec.calls,
    retries: rec.retries,
    toolErrors: rec.toolErrors,
    requestBytes: rec.requestBytes,
    responseBytes: rec.responseBytes,
    structuredBytes: rec.structuredBytes,
    wallMs: wallMs,
    startupMs,
    cpuMs,
    peakMemMiB,
    toolVersion: version,
    survivorsBeforeKill,
    sliceRemoved,
    profileRoot,
    profileLeftByTool,
    profileRemovedByHarness,
    diagnostic: !!task.diagnostic,
    ...recovery,
    callLog: rec.callLog,
    notes: rec.notes,
    runId,
  };
}

main().catch((e) => {
  process.stderr.write(`benchmark aborted: ${e.stack || e.message}\n`);
  process.exit(1);
});

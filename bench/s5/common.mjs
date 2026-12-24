// Shared helpers for the S5 measurement scripts (test-only, never shipped).
//
// What lives here:
// - the standalone fixture process (all five origins plus the admin ledger);
// - a `schlub stdio` client that speaks the product's JSON-RPC framing;
// - one-shot `schlub run --json` invocations;
// - /proc accounting for one controller's browser tree (membership, PSS, CPU ticks,
//   file descriptors, data roots on disk) and the orphan search;
// - small statistics (median, percentiles, least-squares slope).
//
// Browser-tree membership follows the rule the S5 lifetime tests use
// (tests/s5_lifetime.rs). A process belongs to a controller's tree when
//   1. it is the controller or one of its descendants (ppid chain);
//   2. its session id is the pid of a browser named by an owner record under the
//      controller's private TMPDIR (the browser calls setsid, so its session id is
//      its own pid, and Linux does not reuse that pid while the session lives); or
//   3. its command line names that private TMPDIR (Chrome's profile lives under the
//      data root, so the browser and some helpers match here too).
// Zombies and dead processes never count. Rule 2 catches helpers that were
// re-parented after the browser died; rule 3 catches helpers that left the session.
//
// Every private TMPDIR used by these scripts lives under /tmp/sb5-<run id>/ so that
// it never collides with a real `schlub-*` folder elsewhere in /tmp.

import { spawn, spawnSync, execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { createInterface } from "node:readline";
import { mkdirSync, readFileSync, readdirSync, lstatSync, rmSync } from "node:fs";
import { join, dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { performance } from "node:perf_hooks";
import os from "node:os";

export const HERE = dirname(fileURLToPath(import.meta.url));
export const REPO = resolve(HERE, "..", "..");
export const SCHLUB_BIN = process.env.BENCH_SCHLUB_BIN ?? join(REPO, "target/release/schlub");
export const FIXTURE_BIN = process.env.BENCH_FIXTURE_BIN ?? join(REPO, "target/release/schlub-fixture");
// Same Chrome the controller benchmark uses. Override with BENCH_CHROME.
export const CHROME = process.env.BENCH_CHROME ?? "/usr/bin/google-chrome";

export const CLK_TCK = Number(execFileSync("getconf", ["CLK_TCK"]).toString().trim());
export const PAGE_KB = Number(execFileSync("getconf", ["PAGESIZE"]).toString().trim()) / 1024;
if (!(CLK_TCK > 0) || !(PAGE_KB > 0)) throw new Error("getconf CLK_TCK / PAGESIZE did not return positive numbers");

export const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
export const nowIso = () => new Date().toISOString();

/**
 * The per-client request-ID budget (src/limits.rs MAX_LEDGER_IDS). In a held-open
 * process, each new operation ID that the ledger admits counts toward it. The next new ID
 * is refused with budget_exceeded, phase "admit", and nothing runs. A new process starts
 * with an empty ledger. `describe` and `request` bypass admission (src/controller.rs,
 * the Persistent arm of `call`), so they never count.
 */
export const LEDGER_LIMIT = 4096;
const UNMETERED_OPS = new Set(["describe", "request"]);

/** True for the admit-phase refusal at the ID budget. Matches the code and phase, never the message. */
export function isLifetimeRefusal(outcome) {
  return outcome?.ok === false && outcome.error?.code === "budget_exceeded" && outcome.error?.phase === "admit";
}

/** Letters and digits only, unique per process and per start. Safe in a path. */
export function newRunId() {
  return `${process.pid.toString(36)}${Date.now().toString(36)}`;
}

/** Root for every private TMPDIR of one script run. Removed by the script at the end. */
export function runBase(runId) {
  return `/tmp/sb5-${runId}`;
}

// ---------------------------------------------------------------------------
// Fixture (standalone schlub-fixture binary; the admin listener is the grader's
// channel and is never given to the browser).
// ---------------------------------------------------------------------------

export async function startFixture() {
  const child = spawn(FIXTURE_BIN, [], { stdio: ["pipe", "pipe", "pipe"] });
  let stderr = "";
  child.stderr.setEncoding("utf8");
  child.stderr.on("data", (c) => {
    if (stderr.length < 16384) stderr += c;
  });
  const origins = await new Promise((resolveP, rejectP) => {
    const rl = createInterface({ input: child.stdout });
    const timer = setTimeout(() => rejectP(new Error("fixture did not print its origins within 15 s")), 15000);
    rl.once("line", (line) => {
      clearTimeout(timer);
      rl.close();
      try {
        resolveP(JSON.parse(line));
      } catch (e) {
        rejectP(e);
      }
    });
    child.once("exit", (code) => rejectP(new Error(`fixture exited early (${code}): ${stderr}`)));
  });
  // Keep draining stdout so the fixture never blocks on a full pipe.
  child.stdout.resume();
  return {
    origins, // { allowed, denied, second, third, admin }
    /** Full ledger snapshot: writes, denied_arrivals, site_paths, ... */
    async state() {
      const r = await fetch(`${origins.admin}/state`);
      if (!r.ok) throw new Error(`admin /state HTTP ${r.status}`);
      return r.json();
    },
    /** Clear the ledger and check that the write list is empty. */
    async reset() {
      const r = await fetch(`${origins.admin}/reset`, { method: "POST" });
      if (!r.ok) throw new Error(`admin /reset HTTP ${r.status}`);
      const s = await this.state();
      if (s.writes.length !== 0 || s.denied_arrivals !== 0) throw new Error("fixture reset did not clear the ledger");
    },
    async stop() {
      try {
        child.stdin.end();
      } catch {
        // already closed
      }
      await new Promise((resolveP) => {
        const t = setTimeout(() => {
          child.kill("SIGKILL");
          resolveP();
        }, 5000);
        child.once("exit", () => {
          clearTimeout(t);
          resolveP();
        });
      });
    },
  };
}

// ---------------------------------------------------------------------------
// Held-open controller: `schlub stdio`, newline-delimited JSON-RPC, method schlub.call.
// ---------------------------------------------------------------------------

/**
 * One `schlub stdio` process with its own private TMPDIR. Calls may run concurrently;
 * replies are matched by the JSON-RPC id. The Outcome is returned even when ok is false
 * (a failed action is still an answer). Transport failures reject: the controller
 * exited, or no reply came within transportMs.
 */
export class Controller {
  constructor({ name, tmpdir, allow, grants = [], engine = CHROME }) {
    this.name = name;
    this.tmpdir = tmpdir;
    this.allow = allow;
    this.grants = grants; // [flag, origin] pairs, e.g. ["--allow-frame-origin", url]
    this.engine = engine;
    this.pid = null;
    this.child = null;
    this.rpc = 0;
    this.pending = new Map();
    this.buf = "";
    this.stderr = "";
    this.closed = false;
    this.exit = null;
    this.spawnError = null;
    this.protocolViolations = 0;
    // Request-ID accounting (the lifetime budget). ledgerIds counts every metered call sent,
    // so the call that would be the next new ID has number ledgerIds. admitted counts metered
    // responses that were not refused at admit. firstRefusal records the first such refusal.
    this.ledgerIds = 0;
    this.admitted = 0;
    this.firstRefusal = null;
  }

  start() {
    mkdirSync(this.tmpdir, { recursive: true });
    const args = ["stdio"];
    for (const o of this.allow) args.push("--allow-origin", o);
    for (const [flag, origin] of this.grants) args.push(flag, origin);
    if (this.engine) args.push("--engine", this.engine);
    this.child = spawn(SCHLUB_BIN, args, { env: { ...process.env, TMPDIR: this.tmpdir }, stdio: ["pipe", "pipe", "pipe"] });
    this.pid = this.child.pid;
    this.exited = new Promise((resolveP) => {
      this.child.once("exit", (code, signal) => {
        this.closed = true;
        this.exit = { code, signal, at: performance.now() };
        for (const [, p] of this.pending) p.reject(new Error(`${this.name} exited (${code ?? signal}) with a call pending`));
        this.pending.clear();
        resolveP(this.exit);
      });
    });
    this.child.on("error", (e) => {
      this.spawnError = e;
    });
    this.child.stdout.setEncoding("utf8");
    this.child.stdout.on("data", (chunk) => this.#onData(chunk));
    this.child.stderr.setEncoding("utf8");
    this.child.stderr.on("data", (chunk) => {
      if (this.stderr.length < 65536) this.stderr += chunk.slice(0, 65536 - this.stderr.length);
    });
    // A write after the controller exits is reported through the pending call instead.
    this.child.stdin.on("error", () => {});
    return this;
  }

  #onData(chunk) {
    this.buf += chunk;
    let nl;
    while ((nl = this.buf.indexOf("\n")) >= 0) {
      const line = this.buf.slice(0, nl);
      this.buf = this.buf.slice(nl + 1);
      if (!line.trim()) continue;
      let msg;
      try {
        msg = JSON.parse(line);
      } catch {
        this.protocolViolations++;
        continue;
      }
      const p = this.pending.get(msg.id);
      if (!p) continue;
      this.pending.delete(msg.id);
      if (p.meter) {
        if (isLifetimeRefusal(msg.result)) {
          if (!this.firstRefusal) this.firstRefusal = { seq: p.seq, op: p.op, kind: p.kind, admittedBefore: this.admitted };
        } else {
          this.admitted++;
        }
      }
      if (msg.error) p.reject(new Error(`protocol error: ${JSON.stringify(msg.error).slice(0, 200)}`));
      else p.resolve(msg.result);
    }
  }

  /**
   * One request. Options: id (caller-chosen, 1-64 ASCII from [A-Za-z0-9._-]), session,
   * tab, timeoutMs (the operation's own deadline), transportMs (node-side stall guard).
   */
  call(op, args = {}, { id, session, tab, timeoutMs, transportMs = 60000 } = {}) {
    if (this.closed) return Promise.reject(new Error(`${this.name} is not running`));
    const rpc = ++this.rpc;
    const meter = !UNMETERED_OPS.has(op);
    const seq = meter ? ++this.ledgerIds : null;
    const params = { v: 1, id: id ?? `${this.name}.${rpc}`, op, args };
    if (timeoutMs !== undefined) params.timeoutMs = timeoutMs;
    if (session) params.session = session;
    if (tab) params.tab = tab;
    return new Promise((resolveP, rejectP) => {
      const timer = setTimeout(() => {
        this.pending.delete(rpc);
        rejectP(new Error(`no reply to ${op} within ${transportMs} ms`));
      }, transportMs);
      this.pending.set(rpc, {
        meter,
        seq,
        op,
        kind: args?.kind ?? null,
        resolve: (r) => {
          clearTimeout(timer);
          resolveP(r);
        },
        reject: (e) => {
          clearTimeout(timer);
          rejectP(e);
        },
      });
      this.child.stdin.write(JSON.stringify({ jsonrpc: "2.0", id: rpc, method: "schlub.call", params }) + "\n");
    });
  }

  /** Like call, plus the wall time the caller waited, in ms. */
  async timed(op, args, opts) {
    const t0 = performance.now();
    const outcome = await this.call(op, args, opts);
    return { outcome, ms: performance.now() - t0 };
  }

  /**
   * End the lifetime the documented way: close input (EOF), then escalate only if the
   * process does not exit in time. Returns how it ended and how long that took.
   */
  async shutdown({ graceMs = 20000, termMs = 10000 } = {}) {
    if (this.closed) return { how: "already-exited", code: this.exit.code, signal: this.exit.signal, ms: 0 };
    const t0 = performance.now();
    this.child.stdin.end();
    let how = "eof";
    let exit = await Promise.race([this.exited, sleep(graceMs).then(() => null)]);
    if (!exit) {
      how = "sigterm";
      this.child.kill("SIGTERM");
      exit = await Promise.race([this.exited, sleep(termMs).then(() => null)]);
    }
    if (!exit) {
      how = "sigkill";
      this.child.kill("SIGKILL");
      exit = await this.exited;
    }
    return { how, code: exit.code, signal: exit.signal, ms: exit.at - t0 };
  }
}

// ---------------------------------------------------------------------------
// One-shot: `schlub run --json`, one request on stdin, one JSON result on stdout.
// Every run is a fresh browser. The caller gives it a private TMPDIR.
// ---------------------------------------------------------------------------

export function runOnce({ tmpdir, allow, request, engine = CHROME, onSpawn, timeoutMs = 120000 }) {
  mkdirSync(tmpdir, { recursive: true });
  const args = ["run", "--json"];
  for (const o of allow) args.push("--allow-origin", o);
  if (engine) args.push("--engine", engine);
  return new Promise((resolveP) => {
    const t0 = performance.now();
    const child = spawn(SCHLUB_BIN, args, { env: { ...process.env, TMPDIR: tmpdir }, stdio: ["pipe", "pipe", "pipe"] });
    if (onSpawn) onSpawn(child.pid);
    let out = "";
    let err = "";
    child.stdout.setEncoding("utf8");
    child.stdout.on("data", (c) => (out += c));
    child.stderr.setEncoding("utf8");
    child.stderr.on("data", (c) => {
      if (err.length < 16384) err += c;
    });
    child.stdin.on("error", () => {});
    const timer = setTimeout(() => child.kill("SIGKILL"), timeoutMs);
    child.on("close", (code, signal) => {
      clearTimeout(timer);
      let result = null;
      try {
        result = JSON.parse(out);
      } catch {
        result = null;
      }
      resolveP({ wallMs: performance.now() - t0, code, signal, result, stderrTail: err.slice(-1000) });
    });
    child.stdin.end(JSON.stringify(request));
  });
}

// ---------------------------------------------------------------------------
// /proc accounting
// ---------------------------------------------------------------------------

const isDigits = (s) => /^\d+$/.test(s);

/**
 * Every process: pid, ppid, session id, state, CPU ticks (utime+stime), start time,
 * RSS pages and command line. The command line is cached per (pid, start time), since
 * it does not change for a live process.
 */
export function scanProcs(cmdCache) {
  const procs = new Map();
  for (const name of readdirSync("/proc")) {
    if (!isDigits(name)) continue;
    const pid = Number(name);
    let raw;
    try {
      raw = readFileSync(`/proc/${pid}/stat`, "utf8");
    } catch {
      continue; // exited during the scan
    }
    // The command name (field 2) is in parentheses and may contain spaces. Fields after
    // it start at field 3, so index f[k] is field k+3.
    const f = raw.slice(raw.lastIndexOf(")") + 2).split(" ");
    const start = Number(f[19]);
    const key = `${pid}:${start}`;
    let cmd = cmdCache.get(key);
    if (cmd === undefined) {
      try {
        cmd = readFileSync(`/proc/${pid}/cmdline`, "utf8").replace(/\0/g, " ");
      } catch {
        cmd = "";
      }
      cmdCache.set(key, cmd);
    }
    procs.set(pid, {
      pid,
      state: f[0],
      ppid: Number(f[1]),
      sid: Number(f[3]),
      ticks: Number(f[11]) + Number(f[12]),
      start,
      rssKb: Number(f[21]) * PAGE_KB,
      cmd,
    });
  }
  for (const key of cmdCache.keys()) {
    if (!procs.has(Number(key.slice(0, key.indexOf(":"))))) cmdCache.delete(key);
  }
  return procs;
}

const isDead = (p) => p.state === "Z" || p.state === "X";

/**
 * Members of one controller's tree: Map pid -> reason ("controller", "child",
 * "session" or "tmpdir"). roots are controller pids; sids are browser pids;
 * prefixes are private TMPDIR paths ending in "/".
 */
export function treeOf(procs, { roots = [], sids = new Set(), prefixes = [] }) {
  const children = new Map();
  for (const p of procs.values()) {
    if (!children.has(p.ppid)) children.set(p.ppid, []);
    children.get(p.ppid).push(p.pid);
  }
  const members = new Map();
  const queue = [];
  for (const r of roots) {
    if (procs.has(r) && !isDead(procs.get(r))) {
      members.set(r, "controller");
      queue.push(r);
    }
  }
  while (queue.length) {
    const pid = queue.pop();
    for (const c of children.get(pid) ?? []) {
      if (!members.has(c)) {
        members.set(c, "child");
        queue.push(c);
      }
    }
  }
  for (const p of procs.values()) {
    if (members.has(p.pid) || isDead(p)) continue;
    if (p.sid > 0 && sids.has(p.sid)) members.set(p.pid, "session");
    else if (prefixes.length && prefixes.some((x) => p.cmd.includes(x))) members.set(p.pid, "tmpdir");
  }
  return members;
}

/** Sum of Pss (kB) for a process, from smaps_rollup. 0 if it has already gone. */
export function pssKb(pid) {
  try {
    const m = readFileSync(`/proc/${pid}/smaps_rollup`, "utf8").match(/^Pss:\s+(\d+) kB/m);
    return m ? Number(m[1]) : 0;
  } catch {
    return 0;
  }
}

/** Open file descriptors of a process, or null when it is unreadable. */
export function fdCount(pid) {
  try {
    return readdirSync(`/proc/${pid}/fd`).length;
  } catch {
    return null;
  }
}

/**
 * Processes that still belong to a finished run: session in sids, or command line naming
 * one of prefixes. Dead processes are ignored. Used after every controller has closed.
 */
export function findLeftovers(sids, prefixes) {
  const out = [];
  for (const p of scanProcs(new Map()).values()) {
    if (isDead(p)) continue;
    if ((p.sid > 0 && sids.has(p.sid)) || prefixes.some((x) => p.cmd.includes(x))) {
      out.push({ pid: p.pid, state: p.state, sid: p.sid, cmd: p.cmd.slice(0, 160) });
    }
  }
  return out;
}

/**
 * Poll findLeftovers until none remain or the grace period ends. Returns the first
 * empty result, or the leftovers still present at the deadline and how long it took.
 */
export async function waitForNoLeftovers(sids, prefixes, graceMs = 10000) {
  const t0 = performance.now();
  for (;;) {
    const left = findLeftovers(sids, prefixes);
    if (left.length === 0 || performance.now() - t0 >= graceMs) {
      return { remaining: left, waitedMs: performance.now() - t0 };
    }
    await sleep(250);
  }
}

/** Entries of a directory that are real directories (not links). */
function realDirs(dir) {
  const out = [];
  let names;
  try {
    names = readdirSync(dir);
  } catch {
    return out;
  }
  for (const n of names) {
    const p = join(dir, n);
    try {
      if (lstatSync(p).isDirectory()) out.push(p);
    } catch {
      // vanished
    }
  }
  return out;
}

/** Schlub data roots (`schlub-XXXXXX`) directly inside a private TMPDIR. */
export function rootsIn(tmpdir) {
  return realDirs(tmpdir).filter((p) => p.slice(p.lastIndexOf("/") + 1).startsWith("schlub-"));
}

/**
 * Roots under a run base: the base's own roots plus those in each private TMPDIR that
 * is a child of the base.
 */
export function rootsUnder(base) {
  const out = rootsIn(base);
  for (const d of realDirs(base)) out.push(...rootsIn(d));
  return out;
}

/** Browser pids named by owner records of the roots under base. */
export function discoverBrowsers(base) {
  const pids = [];
  for (const root of rootsUnder(base)) {
    let text;
    try {
      text = readFileSync(join(root, "owner"), "utf8");
    } catch {
      continue; // no owner record yet, or removed
    }
    const m = text.match(/^browser (\d+)(?: \d+)?$/m);
    if (m) pids.push(Number(m[1]));
  }
  return pids;
}

/** Disk bytes (as du counts them) and apparent bytes of a tree, plus file count. */
export function treeBytes(dir) {
  let disk = 0;
  let apparent = 0;
  let files = 0;
  const stack = [dir];
  while (stack.length) {
    const d = stack.pop();
    let names;
    try {
      names = readdirSync(d);
    } catch {
      continue;
    }
    for (const n of names) {
      const p = join(d, n);
      let st;
      try {
        st = lstatSync(p);
      } catch {
        continue;
      }
      if (st.isDirectory()) stack.push(p);
      else {
        disk += st.blocks * 512;
        apparent += st.size;
        files++;
      }
    }
  }
  return { diskBytes: disk, apparentBytes: apparent, files };
}

/** Disk and apparent bytes of every root under base. */
export function rootBytes(base) {
  let diskBytes = 0;
  let apparentBytes = 0;
  const roots = rootsUnder(base);
  for (const r of roots) {
    const b = treeBytes(r);
    diskBytes += b.diskBytes;
    apparentBytes += b.apparentBytes;
  }
  return { diskBytes, apparentBytes, roots: roots.length };
}

/** `schlub cleanup` with TMPDIR set to tmpdir. Operator command: removes proven leftovers only. */
export function runCleanup(tmpdir) {
  const r = spawnSync(SCHLUB_BIN, ["cleanup"], { env: { ...process.env, TMPDIR: tmpdir }, encoding: "utf8", timeout: 60000 });
  return { status: r.status, stdout: (r.stdout ?? "").slice(0, 4000), stderr: (r.stderr ?? "").slice(0, 2000) };
}

// ---------------------------------------------------------------------------
// Statistics
// ---------------------------------------------------------------------------

export function median(xs) {
  if (!xs.length) return null;
  const s = [...xs].sort((a, b) => a - b);
  const m = s.length >> 1;
  return s.length % 2 ? s[m] : (s[m - 1] + s[m]) / 2;
}

/** Nearest-rank percentile, p in (0, 100]. */
export function percentile(xs, p) {
  if (!xs.length) return null;
  const s = [...xs].sort((a, b) => a - b);
  const i = Math.min(s.length - 1, Math.max(0, Math.ceil((p / 100) * s.length) - 1));
  return s[i];
}

export function summarize(xs) {
  if (!xs.length) return { n: 0 };
  const r = (v) => Math.round(v * 10) / 10;
  return {
    n: xs.length,
    min: r(Math.min(...xs)),
    p50: r(percentile(xs, 50)),
    p90: r(percentile(xs, 90)),
    p99: r(percentile(xs, 99)),
    max: r(Math.max(...xs)),
    mean: r(xs.reduce((a, b) => a + b, 0) / xs.length),
  };
}

/** Least-squares slope of y on x. null when there is no spread in x. */
export function lsqSlope(points) {
  const n = points.length;
  if (n < 2) return null;
  const mx = points.reduce((a, [x]) => a + x, 0) / n;
  const my = points.reduce((a, [, y]) => a + y, 0) / n;
  let num = 0;
  let den = 0;
  for (const [x, y] of points) {
    num += (x - mx) * (y - my);
    den += (x - mx) ** 2;
  }
  return den === 0 ? null : num / den;
}

// ---------------------------------------------------------------------------
// Host and binary facts for the evidence files
// ---------------------------------------------------------------------------

function sha256(path) {
  return createHash("sha256").update(readFileSync(path)).digest("hex");
}

export function hostFacts() {
  const status = readFileSync("/proc/self/status", "utf8");
  return {
    node: process.version,
    kernel: os.release(),
    cpus: os.cpus().length,
    affinity: (status.match(/^Cpus_allowed_list:\s*(.*)$/m) ?? [])[1] ?? null,
    clkTck: CLK_TCK,
    pageKb: PAGE_KB,
    schlubVersion: execFileSync(SCHLUB_BIN, ["--version"]).toString().trim(),
    schlubSha256: sha256(SCHLUB_BIN),
    fixtureSha256: sha256(FIXTURE_BIN),
    chrome: CHROME,
    chromeVersion: execFileSync(CHROME, ["--version"]).toString().trim(),
  };
}

/** Remove the run base. Only ever called with a path made by runBase(). */
export function removeBase(base) {
  if (!base.startsWith("/tmp/sb5-")) throw new Error(`refusing to remove ${base}`);
  rmSync(base, { recursive: true, force: true });
}

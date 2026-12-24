// Background sampler for resources.mjs (test-only, never shipped).
//
// Samples one controller's browser tree every 200 ms and keeps: CPU ticks (summed per
// process, counted from the first sample that sees each process), the peak of the tree's
// summed PSS, the peak process count and the data-root disk bytes read at the peak.
//
// It runs in a worker thread. The /proc scans take a few milliseconds each, and on the
// main thread they would delay replies from the held-open controller that the benchmark
// is timing. The main thread tells it which pids are the controller (setRoots) and then
// calls stop(), which returns the summary.
//
// Known limits, stated in the evidence file as well:
// - a process that exits between two samples loses the CPU it used after its last
//   sample (at most one interval of its work);
// - disk bytes are read once per second, so the disk figure at the peak can be up to one
//   second old;
// - the sampler's own CPU and the reads it makes are not part of the browser tree.

import { Worker, isMainThread, parentPort, workerData } from "node:worker_threads";
import { fileURLToPath } from "node:url";
import { scanProcs, treeOf, pssKb, discoverBrowsers, rootBytes, CLK_TCK } from "./common.mjs";

/**
 * Start sampling. base is the run base whose private TMPDIR children hold the roots;
 * it is used for owner records, disk bytes and command-line matching ("<base>/").
 */
export function startSampler({ base, intervalMs = 200, diskEveryMs = 1000 }) {
  const worker = new Worker(fileURLToPath(import.meta.url), { workerData: { base, intervalMs, diskEveryMs } });
  const done = new Promise((resolve, reject) => {
    worker.on("message", (m) => {
      if (m.type === "final") resolve(m.summary);
    });
    worker.on("error", reject);
    worker.on("exit", (code) => {
      if (code !== 0) reject(new Error(`sampler worker exited with ${code}`));
    });
  });
  return {
    /** Replace the set of controller pids whose trees are measured. */
    setRoots(pids) {
      worker.postMessage({ type: "roots", pids: [...pids] });
    },
    /** Take a final sample, stop, and return the summary. */
    async stop() {
      worker.postMessage({ type: "stop" });
      return done;
    },
  };
}

// Worker entry: runs only when this file is loaded as a worker thread.
if (!isMainThread && workerData && workerData.base) runWorker(workerData);

function runWorker({ base, intervalMs, diskEveryMs }) {
  let roots = [];
  let stopped = false;
  const cmdCache = new Map();
  const sessions = new Set(); // browser pids seen in owner records
  let ledger = new Map(); // "pid:start" -> ticks at the previous sample (members only)
  const prefixes = [`${base}/`];
  const t0 = Date.now();
  const st = {
    samples: 0,
    cpuTicks: 0,
    peakPssKb: 0,
    peakPssAtMs: 0,
    peakPids: 0,
    pssSumKb: 0,
    diskBytesAtPeakPss: 0,
    diskBytesMax: 0,
    lastDisk: 0,
    lastDiskAt: -Infinity,
  };

  function tick() {
    const now = Date.now();
    const procs = scanProcs(cmdCache);
    for (const pid of discoverBrowsers(base)) sessions.add(pid);
    const members = treeOf(procs, { roots, sids: sessions, prefixes });
    const next = new Map();
    let pss = 0;
    for (const pid of members.keys()) {
      const p = procs.get(pid);
      const key = `${pid}:${p.start}`;
      const prev = ledger.get(key);
      st.cpuTicks += prev === undefined ? p.ticks : Math.max(0, p.ticks - prev);
      next.set(key, p.ticks);
      pss += pssKb(pid);
    }
    ledger = next;
    if (now - st.lastDiskAt >= diskEveryMs) {
      st.lastDisk = rootBytes(base).diskBytes;
      st.lastDiskAt = now;
      st.diskBytesMax = Math.max(st.diskBytesMax, st.lastDisk);
    }
    st.samples++;
    st.pssSumKb += pss;
    st.peakPids = Math.max(st.peakPids, members.size);
    if (pss > st.peakPssKb) {
      st.peakPssKb = pss;
      st.peakPssAtMs = now - t0;
      st.diskBytesAtPeakPss = st.lastDisk;
    }
  }

  const timer = setInterval(() => {
    if (!stopped) tick();
  }, intervalMs);

  parentPort.on("message", (m) => {
    if (m.type === "roots") roots = m.pids;
    if (m.type === "stop" && !stopped) {
      stopped = true;
      clearInterval(timer);
      tick();
      st.lastDisk = rootBytes(base).diskBytes;
      st.diskBytesMax = Math.max(st.diskBytesMax, st.lastDisk);
      parentPort.postMessage({
        type: "final",
        summary: {
          samples: st.samples,
          intervalMs,
          durationMs: Date.now() - t0,
          cpuSec: Math.round((st.cpuTicks / CLK_TCK) * 1000) / 1000,
          peakPssKb: st.peakPssKb,
          peakPssAtMs: st.peakPssAtMs,
          peakPids: st.peakPids,
          meanPssKbOverSamples: st.samples ? Math.round(st.pssSumKb / st.samples) : 0,
          diskBytesAtPeakPss: st.diskBytesAtPeakPss,
          diskBytesMax: st.diskBytesMax,
          browserPids: [...sessions],
        },
      });
      parentPort.close();
    }
  });
}

// Per-run resource accounting through systemd user slices (test-only, never shipped).
//
// Every process of one benchmark run (the tool process, its browser, daemons and
// short-lived CLI clients) is started inside `sbench-<runId>.slice`. The slice's
// cgroup v2 files then aggregate the whole run: `cpu.stat` usage_usec and
// `memory.peak`. Stopping the slice after the stats are read kills any survivor,
// so a run cannot leak processes into the next one.
//
// Run ids must be ASCII letters and digits only: systemd treats '-' in a slice
// name as a hierarchy separator and would nest the slice under a different parent.

import { execFileSync, spawnSync } from "node:child_process";
import { existsSync, readFileSync, readdirSync } from "node:fs";

let parent = null;
/** Found on first use: importing this module must work without a systemd user session (unit tests). */
function sliceParent() {
  if (parent) return parent;
  // Our own cgroup path looks like
  // /user.slice/user-1000.slice/user@1000.service/<...>. Keep everything up to
  // user@<uid>.service and attach sbench.slice there.
  const line = readFileSync("/proc/self/cgroup", "utf8").split("\n").find((l) => l.startsWith("0::"));
  const path = line ? line.slice(3) : "";
  const m = path.match(/^(.*\/user@\d+\.service)\b/);
  if (!m) throw new Error(`cannot locate user@<uid>.service in cgroup path: ${path}`);
  return (parent = `/sys/fs/cgroup${m[1]}/sbench.slice`);
}

let counter = 0;

/** Alphanumeric, unique per process and per call. */
export function newRunId() {
  counter += 1;
  return `r${Date.now().toString(36)}${process.pid.toString(36)}${counter.toString(36)}${Math.floor(Math.random() * 1e6).toString(36)}`;
}

export function sliceUnit(runId) {
  if (!/^[A-Za-z0-9]+$/.test(runId)) throw new Error(`run id must be alphanumeric: ${runId}`);
  return `sbench-${runId}.slice`;
}

export function sliceDir(runId) {
  return `${sliceParent()}/${sliceUnit(runId)}`;
}

/**
 * argv that runs `argv` inside the run's slice. stdio and signals pass through the scope.
 *
 * DBUS_SESSION_BUS_ADDRESS is removed from the measured command's environment for
 * every tool alike. Without it, Google Chrome (GNOME desktop session) asks systemd
 * over the session bus to move its browser process into its own
 * `app-com.google.Chrome-<pid>.scope`, which would take the browser out of the run
 * slice and under-count its CPU and memory. Probed: with the variable removed, the
 * browser and its helpers stay in the slice. systemd-run itself still gets the
 * variable, so it can reach the user manager.
 */
export const MEASURED_ENV_UNSET = ["DBUS_SESSION_BUS_ADDRESS"];

export function wrap(runId, argv) {
  return [
    "systemd-run", "--user", "--scope", "-q", `--slice=${sliceUnit(runId)}`, "--",
    "env", ...MEASURED_ENV_UNSET.flatMap((k) => ["-u", k]), ...argv,
  ];
}

/** Cumulative CPU (ms) and peak memory (MiB) of the whole run slice. Throws if unavailable. */
export function readStats(runId) {
  const dir = sliceDir(runId);
  const cpu = readFileSync(`${dir}/cpu.stat`, "utf8");
  const m = cpu.match(/^usage_usec (\d+)/m);
  if (!m) throw new Error(`no usage_usec in ${dir}/cpu.stat`);
  const peak = Number(readFileSync(`${dir}/memory.peak`, "utf8").trim());
  if (!Number.isFinite(peak)) throw new Error(`bad memory.peak in ${dir}`);
  return { cpuMs: Number(m[1]) / 1000, peakMemMiB: peak / (1024 * 1024) };
}

/**
 * Processes anywhere under the run slice (the slice holds scope units, so its own
 * cgroup.procs is usually empty): [{pid, argv}]. Walks the cgroup tree.
 */
export function listProcesses(runId) {
  const root = sliceDir(runId);
  if (!existsSync(root)) return [];
  const pids = [];
  // Scopes can be removed while we walk (their last process exited). A vanished entry
  // simply contributes nothing; any other error is a real failure and propagates.
  const gone = (e) => e && (e.code === "ENOENT" || e.code === "ESRCH");
  const walk = (dir) => {
    const procs = `${dir}/cgroup.procs`;
    try {
      for (const l of readFileSync(procs, "utf8").split("\n")) if (l) pids.push(Number(l));
    } catch (e) {
      if (!gone(e)) throw e;
    }
    let entries = [];
    try {
      entries = readdirSync(dir, { withFileTypes: true });
    } catch (e) {
      if (gone(e)) return;
      throw e;
    }
    for (const e of entries) {
      if (e.isDirectory()) walk(`${dir}/${e.name}`);
    }
  };
  walk(root);
  return pids.map((pid) => {
    let argv = [];
    try {
      argv = readFileSync(`/proc/${pid}/cmdline`, "utf8").split("\0").filter(Boolean);
    } catch {
      argv = [];
    }
    return { pid, argv };
  });
}

/** Stop every unit in the run slice (kills survivors). Waits for the slice to disappear. */
export function stopSlice(runId) {
  spawnSync("systemctl", ["--user", "stop", sliceUnit(runId)], { stdio: "ignore", timeout: 30000 });
  for (let i = 0; i < 100; i++) {
    if (!existsSync(sliceDir(runId))) return true;
    // Units may linger briefly after stop; poll with a short sleep.
    spawnSync("sleep", ["0.05"]);
  }
  return !existsSync(sliceDir(runId));
}

/** Every process of the slice must be gone: returns the number still alive. */
export function liveProcessCount(runId) {
  return listProcesses(runId).length;
}

/** Best-effort version string for a command (first line of stdout). */
export function versionOf(argv) {
  try {
    return execFileSync(argv[0], argv.slice(1), { encoding: "utf8", timeout: 15000, stdio: ["ignore", "pipe", "pipe"] })
      .split("\n")[0]
      .trim();
  } catch (e) {
    return `unavailable: ${String(e.message).split("\n")[0]}`;
  }
}


// Run manifest capture (test-only, never shipped).
//
// Records what a reader needs to reproduce or distrust a result: repository
// revision and dirty state, browser and tool versions, binary digests, kernel,
// CPU, memory, cgroup and systemd facts, the exact launch argv of each tool, and
// the browser process argv observed during the first run of each tool.

import { createHash } from "node:crypto";
import { execFileSync } from "node:child_process";
import { readFileSync, existsSync, statSync } from "node:fs";
import { versionOf } from "./cgroup.mjs";

function sh(cmd, args, cwd) {
  try {
    return execFileSync(cmd, args, { cwd, encoding: "utf8", timeout: 30000, stdio: ["ignore", "pipe", "pipe"] }).trim();
  } catch (e) {
    return `unavailable: ${String(e.message).split("\n")[0]}`;
  }
}

export function sha256File(path) {
  if (!existsSync(path)) return null;
  const h = createHash("sha256");
  h.update(readFileSync(path));
  return h.digest("hex");
}

export function cpuModel() {
  const m = readFileSync("/proc/cpuinfo", "utf8").match(/^model name\s*:\s*(.*)$/m);
  return m ? m[1].trim() : "unknown";
}

export function memTotalMiB() {
  const m = readFileSync("/proc/meminfo", "utf8").match(/^MemTotal:\s+(\d+) kB/m);
  return m ? Math.round(Number(m[1]) / 1024) : null;
}

/** Repository facts. `repoDir` is the worktree root. */
export function repoFacts(repoDir) {
  const sha = sh("git", ["rev-parse", "HEAD"], repoDir);
  const branch = sh("git", ["rev-parse", "--abbrev-ref", "HEAD"], repoDir);
  const porcelain = sh("git", ["status", "--porcelain"], repoDir);
  const dirtyPaths = porcelain && !porcelain.startsWith("unavailable") ? porcelain.split("\n").filter(Boolean) : [];
  return {
    commit: sha,
    branch,
    dirty: dirtyPaths.length > 0,
    dirtyPathCount: dirtyPaths.length,
    dirtyPaths: dirtyPaths.slice(0, 40),
    note: "Dirty paths include the untracked bench/ directory of this benchmark; see README.",
  };
}

export function hostFacts() {
  return {
    node: process.version,
    nodeExec: process.execPath,
    kernel: sh("uname", ["-sr"]),
    cpuModel: cpuModel(),
    logicalCpus: sh("nproc", []),
    memTotalMiB: memTotalMiB(),
    cgroupVersion: existsSync("/sys/fs/cgroup/cgroup.controllers") ? "v2 (unified)" : "not v2",
    systemd: sh("systemctl", ["--version"]).split("\n")[0],
    desktopSession: `${process.env.XDG_SESSION_TYPE ?? "unset"} / ${process.env.XDG_CURRENT_DESKTOP ?? "unset"}`,
    timezone: process.env.TZ ?? "system default",
  };
}

export function chromeFacts(chromePath) {
  const real = existsSync(chromePath) ? sh("readlink", ["-f", chromePath], "/") : null;
  return {
    launcher: chromePath,
    resolved: real,
    version: versionOf([chromePath, "--version"]),
    binarySha256: real && existsSync(real) && statSync(real).size < 400 * 1024 * 1024 ? sha256File(real) : "skipped (too large or missing)",
  };
}

/** Pick the browser main process from a list of processes: a chrome binary without --type=. */
export function browserMainArgv(procs) {
  for (const p of procs) {
    const exe = p.argv[0] ?? "";
    if (!/chrome/.test(exe)) continue;
    if (/crashpad/.test(exe)) continue;
    if (p.argv.some((a) => a.startsWith("--type="))) continue;
    return p.argv;
  }
  return null;
}

export function assertNoSandboxFlag(argv) {
  if (!argv) return true;
  return !argv.some((a) => a === "--no-sandbox" || a.startsWith("--no-sandbox="));
}

// Standalone S3 fixture process for the benchmark (test-only, never shipped).
//
// Starts `schlub-fixture`, which prints one JSON line with the allowed, denied
// and admin origins and then serves until its stdin closes. The admin origin is
// the grader's channel (ledger snapshot and reset); the browser is only ever
// pointed at the allowed origin. Truth endpoints (cart.json, table.json) are read
// through the allowed origin by the grader, never by a driver.

import { spawn } from "node:child_process";
import { createInterface } from "node:readline";

export async function startFixture(exePath) {
  const child = spawn(exePath, [], { stdio: ["pipe", "pipe", "pipe"] });
  let stderr = "";
  child.stderr.setEncoding("utf8");
  child.stderr.on("data", (c) => {
    if (stderr.length < 16384) stderr += c;
  });
  const first = await new Promise((resolve, reject) => {
    const rl = createInterface({ input: child.stdout });
    const timer = setTimeout(() => reject(new Error("fixture did not print its origins within 15 s")), 15000);
    rl.once("line", (line) => {
      clearTimeout(timer);
      rl.close();
      resolve(line);
    });
    child.once("exit", (code) => reject(new Error(`fixture exited early (${code}): ${stderr}`)));
  });
  const origins = JSON.parse(first);
  // Keep draining stdout so the child never blocks on a full pipe.
  child.stdout.resume();
  const fx = {
    allowed: origins.allowed,
    denied: origins.denied,
    admin: origins.admin,
    child,
    stderr: () => stderr,
    /** Full ledger snapshot from the admin channel. */
    async state() {
      const r = await fetch(`${origins.admin}/state`);
      if (!r.ok) throw new Error(`admin /state HTTP ${r.status}`);
      return r.json();
    },
    /** Clear the ledger and verify it is empty. Throws if the reset did not take effect. */
    async reset() {
      await fetch(`${origins.admin}/reset`, { method: "POST" });
      const s = await fx.state();
      if (s.s3.length !== 0) throw new Error(`ledger reset failed: ${s.s3.length} entries remain`);
    },
    /** GET a truth endpoint on the allowed origin (grader use only). */
    async getJson(pathAndQuery) {
      const r = await fetch(`${origins.allowed}${pathAndQuery}`);
      if (!r.ok) throw new Error(`${pathAndQuery} HTTP ${r.status}`);
      return r.json();
    },
    s3Url(pathAndQuery) {
      return `${origins.allowed}/s3/${pathAndQuery}`;
    },
    async stop() {
      try {
        child.stdin.end();
      } catch {
        // already closed
      }
      await new Promise((resolve) => {
        const t = setTimeout(() => {
          child.kill("SIGKILL");
          resolve();
        }, 5000);
        child.once("exit", () => {
          clearTimeout(t);
          resolve();
        });
      });
    },
  };
  return fx;
}

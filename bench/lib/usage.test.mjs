// Tests for the consumption controls (agent/usage.mjs): billing refusal, the allowance readers
// and the job guard. Synthetic inputs of the shapes observed with Claude Code 2.1.358 and
// codex-cli 0.180.0; no CLI, no login, no model request.

import test from "node:test";
import assert from "node:assert/strict";
import { billingVarsSet, claudeLimits, highestUse, codexAllowance, allowanceStop, UsageGuard, codexAccount } from "../agent/usage.mjs";
import { mkdtempSync, writeFileSync, chmodSync, readFileSync, readdirSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

const rateEvent = (utilization, extra = {}) =>
  JSON.stringify({
    type: "rate_limit_event",
    rate_limit_info: {
      status: "allowed",
      rateLimitType: "seven_day",
      overageStatus: "rejected",
      isUsingOverage: false,
      unifiedWindows: { seven_day: { utilization, resetsAt: 1798538400, status: "allowed" } },
      usageScopes: { others: { "264d05e766ec": { utilization: 0.08, resets_at: 1798538400, at_limit: false } } },
      ...extra,
    },
  });

test("a billing variable refuses the job; empty or unrelated ones do not", () => {
  assert.deepEqual(billingVarsSet("claude-code", { ANTHROPIC_API_KEY: "x", OPENAI_API_KEY: "y" }), ["ANTHROPIC_API_KEY"]);
  assert.deepEqual(billingVarsSet("claude-code", { ANTHROPIC_API_KEY: "", CLAUDE_CODE_USE_BEDROCK: "1" }), ["CLAUDE_CODE_USE_BEDROCK"]);
  assert.deepEqual(billingVarsSet("codex", { CODEX_API_KEY: "k", ANTHROPIC_API_KEY: "x" }), ["CODEX_API_KEY"]);
  assert.deepEqual(billingVarsSet("codex", {}), []);
});

test("Claude Code's allowance comes from the last rate_limit_event, figures only", () => {
  const s = claudeLimits(["{}", rateEvent(0.19), "not json", rateEvent(0.21)]);
  assert.equal(s.windows.seven_day.utilization, 0.21);
  assert.deepEqual(s.scopes, [{ utilization: 0.08, atLimit: false }]);
  assert.ok(!JSON.stringify(s).includes("264d05e766ec"), "opaque scope IDs are dropped");
  assert.equal(highestUse(s), 0.21);
  assert.equal(claudeLimits(['{"type":"result"}']), null);
});

test("the Codex allowance keeps figures, never balances or IDs", () => {
  const r = {
    ordinaryUsageAllowed: false,
    rateLimitsByLimitId: { codex: { primary: { usedPercent: 100, windowDurationMins: 10080, resetsAt: 1798322027 }, secondary: null, credits: { hasCredits: true, balance: "123.4" }, spendControlReached: false, planType: "prolite", rateLimitReachedType: "rate_limit_reached" } },
    accountId: "acct-1",
  };
  const a = codexAllowance({ type: "chatgpt", email: "x@example.com" }, r);
  assert.equal(a.usedPercent, 100);
  assert.equal(a.ordinaryUsageAllowed, false);
  assert.equal(a.hasCredits, true);
  const text = JSON.stringify(a);
  for (const leak of ["123.4", "acct-1", "example.com"]) assert.ok(!text.includes(leak), leak);
  assert.match(allowanceStop(a, 0.8), /used up.*paid credits.*resets 2026-12-26/);
});

test("the guard stops on a high allowance, a limit, overage, or a run of invalid sessions", async () => {
  assert.equal(allowanceStop(claudeLimits([rateEvent(0.5)]), 0.8), null);
  assert.match(allowanceStop(claudeLimits([rateEvent(0.8)]), 0.8), /80% used/);
  assert.match(allowanceStop(claudeLimits([rateEvent(0.1, { isUsingOverage: true })]), 0.8), /overage/);
  assert.match(allowanceStop(claudeLimits([rateEvent(0.1, { status: "rejected" })]), 0.8), /status is rejected/);
  const codexOk = codexAllowance({ type: "chatgpt" }, { ordinaryUsageAllowed: true, rateLimits: { primary: { usedPercent: 79 } } });
  assert.equal(allowanceStop(codexOk, 0.8), null);
  assert.match(allowanceStop({ ...codexOk, usedPercent: 85 }, 0.8), /85% used/);
  assert.match(allowanceStop({ ...codexOk, authType: "apiKey" }, 0.8), /not a ChatGPT subscription/);

  const g = new UsageGuard({ harness: "claude-code", stopAt: 0.8, maxInvalidStreak: 2 });
  assert.equal((await g.before()).stop, null, "no snapshot yet: the first session runs");
  g.after({ valid: true, subscription: claudeLimits([rateEvent(0.3)]) });
  g.after({ valid: false });
  assert.equal((await g.before()).stop, null);
  g.after({ valid: false });
  assert.match((await g.before()).stop, /2 invalid sessions in a row/);
  g.after({ valid: true, subscription: claudeLimits([rateEvent(0.9)]) });
  assert.match((await g.before()).stop, /90% used/);
  assert.equal(g.summary().highestUseChange, 0.6);

  let reads = 0;
  const cg = new UsageGuard({ harness: "codex", readCodex: async () => (++reads === 1 ? { ok: true, ...codexOk } : { ok: false, problem: "deadline" }) });
  assert.equal((await cg.before()).stop, null);
  assert.match((await cg.before()).stop, /cannot read the Codex allowance: deadline/, "an unreadable allowance fails closed");
});

test("the job's last Codex snapshot is read after its last session", async () => {
  const at = (usedPercent) => ({ ok: true, ...codexAllowance({ type: "chatgpt" }, { ordinaryUsageAllowed: true, rateLimits: { primary: { usedPercent } } }) });
  const reads = [at(10), at(12)];
  const g = new UsageGuard({ harness: "codex", readCodex: async () => reads.shift() ?? { ok: false, problem: "deadline" } });
  await g.before();
  g.after({ valid: true });
  await g.refresh();
  assert.equal(g.summary().latest.usedPercent, 12);
  assert.equal(g.summary().highestUseChange, 0.02);
  await g.refresh();
  assert.equal(g.summary().latest.usedPercent, 12);
  assert.equal(g.summary().latestIsBeforeLastSession, "deadline", "a failed final read is named, not hidden");
  const c = new UsageGuard({ harness: "claude-code" });
  await c.refresh();
  assert.equal(c.summary().latest, null);
});

test("the Codex allowance read has stopped its server, helpers and home before it answers", async () => {
  // A stand-in app server: it answers the three requests, starts a helper in its own process
  // group, and is slow to stop on SIGTERM. A caller that exits right after the answer (run.mjs
  // on a stop) must leave nothing behind.
  const dir = mkdtempSync(join(tmpdir(), "usage-probe-"));
  try {
    const pidFile = join(dir, "helper.pid");
    const bin = join(dir, "codex");
    writeFileSync(bin, `#!/usr/bin/env node
const { spawn } = require("node:child_process");
const fs = require("node:fs");
const helper = spawn("sleep", ["60"], { stdio: "ignore" });
fs.writeFileSync(${JSON.stringify(pidFile)}, String(helper.pid));
process.on("SIGTERM", () => setTimeout(() => process.exit(0), 300));
let buf = "";
process.stdin.on("data", (c) => {
  buf += c;
  let i;
  while ((i = buf.indexOf("\\n")) >= 0) {
    const m = JSON.parse(buf.slice(0, i));
    buf = buf.slice(i + 1);
    const reply = (result) => process.stdout.write(JSON.stringify({ jsonrpc: "2.0", id: m.id, result }) + "\\n");
    if (m.id === 1) reply({});
    if (m.id === 2) reply({ account: { type: "chatgpt", planType: "plus" } });
    if (m.id === 3) reply({ rateLimitsByLimitId: { codex: { primary: { usedPercent: 5, windowDurationMins: 10080, resetsAt: 1 }, ordinaryUsageAllowed: true } } });
  }
});
setInterval(() => {}, 1000);
`);
    chmodSync(bin, 0o755);
    const auth = join(dir, "auth.json");
    writeFileSync(auth, "{}");
    const homeRoot = join(dir, "homes");
    const res = await codexAccount({ codexBin: bin, homeRoot, authFile: auth, timeoutMs: 20000 });
    assert.equal(res.ok, true);
    assert.deepEqual(readdirSync(homeRoot), [], "the probe home, with its login link, is removed");
    const helper = Number(readFileSync(pidFile, "utf8"));
    // Stopped: gone, or a zombie its new parent has not yet reaped (state Z).
    let state = null;
    try {
      state = readFileSync(`/proc/${helper}/stat`, "utf8").split(") ")[1]?.[0] ?? null;
    } catch {}
    assert.ok(state === null || state === "Z", `the helper in the server's group is stopped (state ${state})`);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("Codex's highest use is the higher of its primary and secondary windows", () => {
  const snap = (p, sec) => ({ source: "codex account", usedPercent: p, secondaryUsedPercent: sec });
  assert.equal(highestUse(snap(10, 70)), 0.7);
  assert.equal(highestUse(snap(80, 20)), 0.8);
  assert.equal(highestUse(snap(null, 30)), 0.3);
  assert.equal(highestUse(snap(null, null)), null);
  // The change reported in usage.jsonl follows the busier window.
  const g = new UsageGuard({ harness: "codex" });
  g.first = snap(10, 70);
  g.latest = snap(11, 73);
  assert.equal(g.summary().highestUseChange, 0.03);
});

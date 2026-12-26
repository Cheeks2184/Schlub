// Consumption controls for model-driven jobs (S13, before the development baseline;
// test-only, never shipped).
//
// The benchmark runs on the operator's own subscriptions, never on separately billed API use:
//   Claude Code  the claude.ai login (`claude auth status`: authMethod claude.ai, a
//                subscription type). An API key or a third-party provider in the environment
//                would switch Claude Code to per-token billing, so the job refuses to start.
//   Codex        the ChatGPT login (auth.json linked into each isolated CODEX_HOME). An
//                OPENAI_API_KEY would bill per token; the harness blanks it unless the operator
//                chose api-key, which this module also refuses.
//
// What is measured and what is estimated, per session:
//   measured   tokens and request counts from the transcript; the subscription allowance used,
//              as each provider reports it (Claude Code's `rate_limit_event`, Codex's
//              `account/rateLimits/read`), in whole percent
//   estimated  Claude Code's `total_cost_usd`: list API prices applied to the tokens
//              (`costBasis: "list"`). On a subscription nothing is billed per token, so every
//              report labels it an estimate. Codex reports no cost at all.
//
// Automatic controls (all fail closed, and stop the job only between sessions, so a session in
// progress is never cut off by the guard; see run.mjs for per-session limits):
//   - refuse to start without a subscription login, or with a billing variable set;
//   - stop before a session when an allowance is at or above the stop threshold, when a
//     provider reports the limit reached or overage in use, or (Codex) when ordinary usage is no
//     longer allowed, which would make the next session draw on paid credits;
//   - stop after a run of consecutive invalid sessions, a sign the measurement is broken.

import { spawn, spawnSync } from "node:child_process";
import { mkdirSync, mkdtempSync, rmSync, symlinkSync, existsSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { homedir } from "node:os";

/**
 * Environment variables that would move a harness off the subscription login onto billed use
 * (or onto another provider's account). Any one set and non-empty refuses the job.
 */
export const BILLING_VARS = Object.freeze({
  "claude-code": ["ANTHROPIC_API_KEY", "ANTHROPIC_AUTH_TOKEN", "ANTHROPIC_BASE_URL", "CLAUDE_CODE_USE_BEDROCK", "CLAUDE_CODE_USE_VERTEX", "CLAUDE_CODE_USE_FOUNDRY"],
  codex: ["OPENAI_API_KEY", "CODEX_API_KEY", "OPENAI_BASE_URL"],
});

/** The billing variables set in `env` for `harness` (names only, never values). */
export function billingVarsSet(harness, env) {
  return (BILLING_VARS[harness] ?? []).filter((k) => typeof env[k] === "string" && env[k] !== "");
}

/**
 * `claude auth status --json`, reduced to the fields that say how it bills. Never the email,
 * organization or directories. A stand-in CLI (lib/fake-claude.mjs) says so and makes no model
 * request, so it needs no login.
 */
export function claudeAuth(bin) {
  const r = spawnSync(bin, ["auth", "status", "--json"], { encoding: "utf8", timeout: 30000 });
  let j = null;
  try {
    j = JSON.parse(r.stdout);
  } catch {
    return { ok: false, problem: `claude auth status gave no JSON (exit ${r.status}): ${String(r.stderr ?? "").trim().slice(0, 200)}` };
  }
  const facts = { loggedIn: j.loggedIn === true, authMethod: j.authMethod ?? null, apiProvider: j.apiProvider ?? null, subscriptionType: j.subscriptionType ?? null, planTier: j.planTier ?? null, standIn: j.standIn === true };
  if (facts.standIn) return { ok: true, ...facts };
  const ok = facts.loggedIn && facts.authMethod === "claude.ai" && facts.apiProvider === "firstParty" && !!facts.subscriptionType;
  return { ok, ...facts, problem: ok ? null : `not a claude.ai subscription login (authMethod ${facts.authMethod}, provider ${facts.apiProvider}, subscription ${facts.subscriptionType})` };
}

/**
 * The last `rate_limit_event` of a Claude Code stream-json transcript: the subscription's
 * allowance as the service reported it during the session. Utilization is 0..1 with two
 * decimals, so one short session rarely moves it; the job-level delta is the measure.
 */
export function claudeLimits(lines) {
  let info = null;
  for (const line of lines) {
    if (!line.includes('"rate_limit_event"')) continue;
    try {
      const d = JSON.parse(line);
      if (d.type === "rate_limit_event" && d.rate_limit_info) info = d.rate_limit_info;
    } catch {
      // not JSON: ignored, as the transcript reader does
    }
  }
  if (!info) return null;
  const windows = Object.fromEntries(Object.entries(info.unifiedWindows ?? {}).map(([k, w]) => [k, { utilization: num(w?.utilization), resetsAt: num(w?.resetsAt), status: w?.status ?? null }]));
  // Per-model or per-feature scopes are keyed by an opaque ID; only their figures are kept.
  const scopes = Object.values(info.usageScopes ?? {}).flatMap((g) => Object.values(g ?? {})).map((s) => ({ utilization: num(s?.utilization), atLimit: s?.at_limit === true }));
  return { source: "claude rate_limit_event", status: info.status ?? null, overageStatus: info.overageStatus ?? null, isUsingOverage: info.isUsingOverage === true, windows, scopes };
}

const num = (v) => (typeof v === "number" && Number.isFinite(v) ? v : null);

/** The highest allowance fraction (0..1) in a snapshot, or null if it has none. */
export function highestUse(snap) {
  if (!snap) return null;
  if (snap.source === "codex account") {
    // Both windows Codex reports (primary, and secondary when present); the higher decides.
    const pct = [snap.usedPercent, snap.secondaryUsedPercent].filter((v) => v !== null && v !== undefined);
    return pct.length ? Math.max(...pct) / 100 : null;
  }
  const all = [...Object.values(snap.windows ?? {}).map((w) => w.utilization), ...(snap.scopes ?? []).map((s) => s.utilization)].filter((v) => v !== null);
  return all.length ? Math.max(...all) : null;
}

/**
 * The Codex account's allowance, read through the app server with an isolated CODEX_HOME that
 * holds only a link to the operator's login. No model request; nothing is written but the
 * login refresh Codex itself may do. Returns the figures only (no email, IDs or balances).
 */
export function codexAccount({ codexBin, homeRoot, authFile = join(homedir(), ".codex", "auth.json"), timeoutMs = 60000 }) {
  if (!existsSync(authFile)) return Promise.resolve({ ok: false, problem: `${authFile} does not exist` });
  mkdirSync(homeRoot, { recursive: true });
  const home = mkdtempSync(join(homeRoot, "usage-"));
  mkdirSync(join(home, "home"));
  symlinkSync(authFile, join(home, "auth.json"));
  writeFileSync(join(home, "config.toml"), "");
  const env = { ...process.env, CODEX_HOME: home, HOME: join(home, "home"), OPENAI_API_KEY: "", CODEX_API_KEY: "" };
  return new Promise((resolve) => {
    // Its own process group, stopped as a whole (the app server starts helpers).
    const child = spawn(codexBin, ["app-server"], { env, stdio: ["pipe", "pipe", "pipe"], detached: true });
    let out = "";
    let account = null;
    let done = false;
    // Cleanup finishes before the answer is returned: a caller may exit the process right
    // after (run.mjs does on a stop), and timers left behind would never run, leaving the
    // server and its home, with the login link, in place. The group gets SIGTERM, then SIGKILL
    // if the leader has not exited within 3 s; SIGKILL again once it has, for helpers that
    // outlived it; then the home is removed.
    const exited = new Promise((r) => child.once("exit", r));
    const finish = (res) => {
      if (done) return;
      done = true;
      clearTimeout(timer);
      try {
        child.stdin.end();
      } catch {}
      const group = (sig) => {
        try {
          process.kill(-child.pid, sig);
        } catch {}
      };
      const gone = child.pid === undefined || child.exitCode !== null || child.signalCode !== null;
      if (!gone) group("SIGTERM");
      const hard = setTimeout(() => group("SIGKILL"), 3000);
      const stopped = gone ? Promise.resolve() : Promise.race([exited, new Promise((r) => setTimeout(r, 5000))]);
      stopped.then(() => {
        clearTimeout(hard);
        if (child.pid !== undefined) group("SIGKILL");
        try {
          rmSync(home, { recursive: true, force: true });
        } catch {}
        resolve(res);
      });
    };
    const timer = setTimeout(() => finish({ ok: false, problem: "codex app-server gave no allowance before the deadline" }), timeoutMs);
    const send = (o) => child.stdin.write(JSON.stringify(o) + "\n");
    child.on("error", (e) => finish({ ok: false, problem: `codex app-server: ${e.message}` }));
    child.on("exit", (code) => finish({ ok: false, problem: `codex app-server exited (${code}) before answering` }));
    child.stderr.resume();
    child.stdout.setEncoding("utf8");
    child.stdout.on("data", (c) => {
      out += c;
      let i;
      while ((i = out.indexOf("\n")) >= 0) {
        const line = out.slice(0, i).trim();
        out = out.slice(i + 1);
        let m;
        try {
          m = JSON.parse(line);
        } catch {
          continue;
        }
        if (m.id === 1) {
          send({ jsonrpc: "2.0", method: "initialized", params: {} });
          send({ jsonrpc: "2.0", id: 2, method: "account/read", params: {} });
          send({ jsonrpc: "2.0", id: 3, method: "account/rateLimits/read", params: null });
        } else if (m.id === 2) account = m.result?.account ?? null;
        else if (m.id === 3) {
          if (!m.result) return finish({ ok: false, problem: `account/rateLimits/read: ${JSON.stringify(m.error ?? null).slice(0, 200)}` });
          finish({ ok: true, ...codexAllowance(account, m.result) });
        }
      }
    });
    send({ jsonrpc: "2.0", id: 1, method: "initialize", params: { clientInfo: { name: "schlub-bench-usage", title: null, version: "1" }, capabilities: null } });
  });
}

/** The figures of an `account/rateLimits/read` answer (exported for the tests). */
export function codexAllowance(account, result) {
  const rl = result?.rateLimitsByLimitId?.codex ?? result?.rateLimits ?? {};
  const p = rl.primary ?? {};
  return {
    source: "codex account",
    authType: account?.type ?? null,
    planType: rl.planType ?? account?.planType ?? null,
    ordinaryUsageAllowed: result?.ordinaryUsageAllowed !== false,
    usedPercent: num(p.usedPercent),
    windowMins: num(p.windowDurationMins),
    resetsAt: num(p.resetsAt),
    secondaryUsedPercent: num(rl.secondary?.usedPercent),
    limitReached: rl.rateLimitReachedType ?? null,
    spendControlReached: rl.spendControlReached === true,
    hasCredits: rl.credits?.hasCredits === true,
  };
}

/**
 * Why a job must not start another session, from the latest allowance snapshot, or null.
 * `stopAt` is a fraction (0.8: stop once 80% of any window is used).
 */
export function allowanceStop(snap, stopAt) {
  if (!snap) return null;
  if (snap.source === "codex account") {
    if (snap.authType && snap.authType !== "chatgpt") return `Codex is signed in with ${snap.authType}, not a ChatGPT subscription`;
    if (!snap.ordinaryUsageAllowed || snap.limitReached) return `the Codex allowance is used up (${snap.limitReached ?? "ordinary usage not allowed"}); a session now would draw on paid credits${snap.resetsAt ? `; it resets ${new Date(snap.resetsAt * 1000).toISOString()}` : ""}`;
    if (snap.spendControlReached) return "the Codex spend control is reached";
    const sec = snap.secondaryUsedPercent;
    if (sec !== null && sec / 100 >= stopAt) return `the Codex secondary allowance is ${sec}% used (stop at ${Math.round(stopAt * 100)}%)`;
  } else {
    if (snap.isUsingOverage) return "Claude usage is being billed as overage";
    if (snap.status && snap.status !== "allowed" && snap.status !== "allowed_warning") return `the Claude allowance status is ${snap.status}`;
    if (snap.scopes?.some((s) => s.atLimit)) return "a Claude usage scope is at its limit";
  }
  const h = highestUse(snap);
  if (h !== null && h >= stopAt) return `an allowance is ${Math.round(h * 100)}% used (stop at ${Math.round(stopAt * 100)}%)`;
  return null;
}

/**
 * The job's consumption guard. `before()` is asked before every session; `after(row)` is told
 * every recorded row. Holds the first and latest snapshot, for the manifest and report.
 */
export class UsageGuard {
  constructor({ harness, stopAt = 0.8, maxInvalidStreak = 3, readCodex = null }) {
    this.harness = harness;
    this.stopAt = stopAt;
    this.maxInvalidStreak = maxInvalidStreak;
    this.readCodex = readCodex;
    this.first = null;
    this.latest = null;
    this.invalidStreak = 0;
  }
  note(snap) {
    if (!snap) return;
    this.first ??= snap;
    this.latest = snap;
  }
  /** Returns { stop: reason|null, snapshot } before a session. */
  async before() {
    if (this.invalidStreak >= this.maxInvalidStreak) return { stop: `${this.invalidStreak} invalid sessions in a row: the measurement may be broken`, snapshot: this.latest };
    if (this.readCodex) {
      const s = await this.readCodex();
      if (!s.ok) return { stop: `cannot read the Codex allowance: ${s.problem}`, snapshot: this.latest };
      const { ok: _ok, ...snap } = s;
      this.note(snap);
    }
    return { stop: allowanceStop(this.latest, this.stopAt), snapshot: this.latest };
  }
  /**
   * Read the Codex allowance once more after the last session, so the job's latest snapshot
   * includes that session (before() reads only ahead of a session). Claude Code's snapshot
   * already comes from the last session's own report. A failed read is kept as the reason.
   */
  async refresh() {
    if (!this.readCodex) return;
    const s = await this.readCodex();
    if (!s.ok) {
      this.finalReadProblem = s.problem;
      return;
    }
    const { ok: _ok, ...snap } = s;
    this.note(snap);
    this.finalReadProblem = null;
  }
  after(row) {
    this.invalidStreak = row.valid ? 0 : this.invalidStreak + 1;
    if (row.subscription && row.subscription.source !== "codex account") this.note(row.subscription);
  }
  /** First and latest snapshot and the change between them, for the manifest. */
  summary() {
    const a = highestUse(this.first);
    const b = highestUse(this.latest);
    return {
      stopAt: this.stopAt,
      first: this.first,
      latest: this.latest,
      highestUseChange: a === null || b === null ? null : Math.round((b - a) * 100) / 100,
      ...(this.finalReadProblem ? { latestIsBeforeLastSession: this.finalReadProblem } : {}),
    };
  }
}

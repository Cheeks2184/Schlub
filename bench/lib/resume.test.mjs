// Tests for the resume check (lib/resume.mjs).
import test from "node:test";
import assert from "node:assert/strict";
import { resumeConflict } from "./resume.mjs";

const manifest = (over = {}) => ({
  model: "gpt-6-luna",
  harness: "codex",
  toolPins: { schlub: { version: "1", toolList: { toolListSha256: "t" } } },
  schlubExperiments: [],
  suite: "headline",
  binaries: { schlub: { sha256: "s" }, fixture: { sha256: "f" } },
  maxTurns: 40,
  timeoutMs: 300000,
  limits: { toolCalls: 40, timeoutMs: 300000, claudeMaxBudgetUsdEstimate: null, stopAtAllowanceUse: 0.8, maxInvalidStreak: 3 },
  codexEffort: "medium",
  ...over,
});

test("a resume under the same conditions is accepted, and job-level stops may change", () => {
  assert.equal(resumeConflict(manifest(), manifest()), null);
  assert.equal(resumeConflict(manifest(), manifest({ limits: { ...manifest().limits, stopAtAllowanceUse: 0.9, maxInvalidStreak: 5 } })), null);
});

test("a resume that changes how sessions run is refused", () => {
  assert.match(resumeConflict(manifest(), manifest({ codexEffort: "high" })), /Codex reasoning effort was "medium", this run's is "high"/);
  assert.match(resumeConflict(manifest(), manifest({ maxTurns: 10 })), /tool-call limit/);
  assert.match(resumeConflict(manifest(), manifest({ timeoutMs: 1000 })), /time limit/);
  const claude = manifest({ harness: "claude-code", codexEffort: undefined, limits: { ...manifest().limits, claudeMaxBudgetUsdEstimate: 2 } });
  assert.match(resumeConflict(claude, { ...claude, limits: { ...claude.limits, claudeMaxBudgetUsdEstimate: null } }), /estimated-cost limit/);
  assert.match(resumeConflict(manifest(), manifest({ model: "other" })), /model/);
});

test("a field the first manifest predates is not a conflict", () => {
  const { limits: _l, codexEffort: _e, maxTurns: _m, ...old } = manifest();
  assert.equal(resumeConflict(old, manifest()), null);
});

test("a resume that changes the Codex sandbox, credentials or features is refused", () => {
  const codex = manifest({ codex: { sandbox: "read-only", auth: "chatgpt-login", featuresOff: ["shell_tool"] } });
  assert.equal(resumeConflict(codex, codex), null);
  assert.match(resumeConflict(codex, { ...codex, codex: { ...codex.codex, sandbox: "workspace-write" } }), /Codex sandbox was "read-only"/);
  assert.match(resumeConflict(codex, { ...codex, codex: { ...codex.codex, auth: "none" } }), /Codex credentials/);
  assert.match(resumeConflict(codex, { ...codex, codex: { ...codex.codex, featuresOff: [] } }), /Codex features off/);
});

test("a resume with an upgraded tool is refused even when its tool list is unchanged", () => {
  const pin = { version: "0.0.88", entrySha256: "e1", command: "node", args: ["cli.js", "--headless"], env: {}, toolList: { toolListSha256: "t" } };
  const m = manifest({ toolPins: { playwright: pin } });
  assert.equal(resumeConflict(m, m), null);
  assert.match(resumeConflict(m, manifest({ toolPins: { playwright: { ...pin, version: "0.0.89", entrySha256: "e2" } } })), /playwright version was "0.0.88"/);
  assert.match(resumeConflict(m, manifest({ toolPins: { playwright: { ...pin, entrySha256: "e2" } } })), /playwright entry hash/);
  assert.match(resumeConflict(m, manifest({ toolPins: { playwright: { ...pin, args: ["cli.js"] } } })), /playwright arguments/);
  assert.match(resumeConflict(m, manifest({ toolPins: { playwright: pin, schlub: pin } })), /tools was/);
  // An older pin with a version only still resumes into a fuller one.
  assert.equal(resumeConflict(manifest({ toolPins: { playwright: { version: "0.0.88" } } }), m), null);
});

test("a resume after upgrading the agent harness or Chrome is refused", () => {
  const first = manifest({ harnessVersion: "codex-cli 0.180.0", chrome: "Google Chrome 159.0.8154.112" });
  assert.equal(resumeConflict(first, { ...first }), null);
  assert.match(resumeConflict(first, { ...first, harnessVersion: "codex-cli 0.181.0" }), /harness version was "codex-cli 0.180.0", this run's is "codex-cli 0.181.0"/);
  assert.match(resumeConflict(first, { ...first, chrome: "Google Chrome 160.0.1.1" }), /Chrome version/);
  // A manifest before S13 names the Claude Code version `claude`; a resume reads it the same way.
  const older = manifest({ harness: "claude-code", claude: "2.1.358 (Claude Code)" });
  assert.equal(resumeConflict(older, manifest({ harness: "claude-code", harnessVersion: "2.1.358 (Claude Code)" })), null);
  assert.match(resumeConflict(older, manifest({ harness: "claude-code", harnessVersion: "2.1.400 (Claude Code)" })), /harness version/);
});

// Unit tests for the experiment-arm comparison (test-only, never shipped). Synthetic rows only.

import { test, describe } from "node:test";
import assert from "node:assert/strict";
import { pairRows, pairedDifference, compareArms, compareMarkdown, compatibility, PAIRED_MEASURES } from "./compare.mjs";

const manifest = (experiments = [], over = {}) => ({
  model: "m",
  suite: "headline",
  schlubExperiments: experiments,
  binaries: { schlub: { sha256: "s" }, fixture: { sha256: "f" } },
  ...over,
});
const row = (task, seed, over = {}) => ({
  tool: "schlub",
  task,
  seed,
  valid: true,
  pass: true,
  modelRequests: 4,
  totalInputTokens: 10000,
  inputTokens: 1000,
  cacheReadTokens: 9000,
  outputTokens: 300,
  toolCalls: 3,
  wallMs: 20000,
  costUsd: 0.01,
  falseVerification: false,
  repeatedWrite: false,
  passedButReportedFailed: false,
  ...over,
});
const measure = (k) => PAIRED_MEASURES.find((m) => m.key === k);

describe("pairing", () => {
  test("rows pair by task and seed; invalid and unmatched rows are reported, not dropped silently", () => {
    const base = [row("T1", 1), row("T1", 2), row("T2", 1, { valid: false })];
    const arm = [row("T1", 1), row("T2", 1), row("T3", 1)];
    const p = pairRows(base, arm);
    assert.equal(p.pairs.length, 1);
    assert.deepEqual(p.unpairedArm.sort(), ["T2|1", "T3|1"]);
    assert.deepEqual(p.unpairedBase, ["T1|2"]);
  });
});

describe("paired difference", () => {
  test("a constant saving has that mean and a zero-width interval", () => {
    const pairs = ["T1", "T2", "T3", "T4", "T5"].flatMap((t) => [1, 2].map((s) => ({ task: t, seed: s, base: row(t, s), arm: row(t, s, { modelRequests: 3 }) })));
    const d = pairedDifference(pairs, measure("modelRequests"));
    assert.equal(d.mean, -1);
    assert.equal(d.lo, -1);
    assert.equal(d.hi, -1);
    assert.equal(d.tasks, 5);
  });

  test("the bootstrap is seeded (same rows, same interval) and resamples tasks, not runs", () => {
    const pairs = ["T1", "T2", "T3"].flatMap((t, i) => [1, 2, 3].map((s) => ({ task: t, seed: s, base: row(t, s), arm: row(t, s, { modelRequests: 4 + i - 1 }) })));
    const a = pairedDifference(pairs, measure("modelRequests"));
    const b = pairedDifference(pairs, measure("modelRequests"));
    assert.deepEqual(a, b);
    assert.equal(a.mean, 0);
    assert.ok(a.lo <= -0.5 && a.hi >= 0.5, `an interval across task differences: ${a.lo}..${a.hi}`);
  });

  test("success is compared as a rate; a missing measure is excluded rather than counted as zero", () => {
    const pairs = [
      { task: "T1", seed: 1, base: row("T1", 1, { pass: false }), arm: row("T1", 1) },
      { task: "T2", seed: 1, base: row("T2", 1), arm: row("T2", 1, { costUsd: null }) },
    ];
    assert.equal(pairedDifference(pairs, measure("pass")).mean, 0.5);
    assert.equal(pairedDifference(pairs, measure("costUsd")).n, 1);
  });
});

describe("arm compatibility", () => {
  test("another model, binary, suite or a base that is itself an arm refuses the pairing", () => {
    assert.deepEqual(compatibility(manifest(), manifest(["scoped-reads"])), []);
    assert.match(compatibility(manifest(), manifest(["scoped-reads"], { model: "other" })).join(), /model/);
    assert.match(compatibility(manifest(), manifest(["scoped-reads"], { binaries: { schlub: { sha256: "x" } } })).join(), /Schlub binaries differ/);
    assert.match(compatibility(manifest(), manifest(["scoped-reads"], { suite: "scale" })).join(), /suite/);
    assert.match(compatibility(manifest(["write-delta"]), manifest(["scoped-reads"])).join(), /base is itself an experiment arm/);
    assert.match(compatibility(manifest(), manifest()).join(), /nothing to compare/);
  });
});

describe("report", () => {
  test("competitors come from the base as reference rows; the arm is paired with Schlub only", () => {
    const tasks = ["T1", "T2", "T3", "T4", "T5"];
    const base = { label: "agent", manifest: manifest(), rows: [...tasks.map((t) => row(t, 1)), ...tasks.map((t) => row(t, 1, { tool: "playwright", modelRequests: 9 }))] };
    const arm = { label: "agent+scoped-reads", manifest: manifest(["scoped-reads"]), rows: tasks.map((t) => row(t, 1, { modelRequests: 3, totalInputTokens: 8000 })) };
    const c = compareArms({ base, arms: [arm] });
    assert.equal(c.arms[0].pairs, 5);
    assert.equal(c.arms[0].differences.modelRequests.mean, -1);
    assert.equal(c.reference.playwright.runs, 5);
    assert.equal(c.base.schlub.cacheReadShare, 0.9);
    const md = compareMarkdown(c);
    assert.match(md, /playwright \(reference, from the default arm; not rerun\)/);
    assert.match(md, /Schlub \+ scoped-reads minus Schlub default/);
    assert.match(md, /\| Model requests \| -1\.00 \| -1\.00 to -1\.00 \| 5 \| 5 \|/);
  });

  test("fewer than five tasks is marked as too few for a claim", () => {
    const base = { label: "agent", manifest: manifest(), rows: [row("T1", 1), row("T1", 2)] };
    const arm = { label: "a", manifest: manifest(["write-delta"]), rows: [row("T1", 1, { modelRequests: 3 }), row("T1", 2, { modelRequests: 3 })] };
    assert.match(compareMarkdown(compareArms({ base, arms: [arm] })), /too few tasks for a claim/);
  });

  test("a refused arm says why and gets no differences", () => {
    const base = { label: "agent", manifest: manifest(), rows: [row("T1", 1)] };
    const arm = { label: "a", manifest: manifest(["write-delta"], { model: "other" }), rows: [row("T1", 1)] };
    const c = compareArms({ base, arms: [arm] });
    assert.equal(c.arms[0].differences, undefined);
    assert.match(compareMarkdown(c), /Not compared: model other differs/);
  });
});

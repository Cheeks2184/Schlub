// Unit tests for the experiment-arm comparison (test-only, never shipped). Synthetic rows only.

import { test, describe } from "node:test";
import assert from "node:assert/strict";
import { pairRows, pairedDifference, compareArms, compareMarkdown, compatibility, PAIRED_MEASURES, parseCompareArgs, loadJob, BOOTSTRAP_DEFAULTS } from "./compare.mjs";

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

// Cross-build mode: two builds of Schlub (different commits and Schlub binaries) on the same
// model, tasks, seeds and suite. Synthetic manifests and rows only.
describe("cross-build mode", () => {
  const COMMIT_BASE = "1".repeat(40);
  const COMMIT_ARM = "2".repeat(40);
  const SHA_BASE = "a".repeat(64);
  const SHA_ARM = "b".repeat(64);
  const TASKS = ["T1", "T2", "T3", "T4", "T5"];
  const build = (commit, sha, over = {}) => ({
    model: "m",
    suite: "headline",
    schlubExperiments: [],
    tasks: TASKS,
    seedValues: [1, 2],
    repo: { commit, dirty: false },
    binaries: { schlub: { sha256: sha }, fixture: { sha256: "f" } },
    ...over,
  });
  const grid = (over = () => ({})) => TASKS.flatMap((t) => [1, 2].map((s) => row(t, s, over(t, s))));
  const job = (label, manifest, rows) => ({ label, manifest, rows });

  test("pairs rows across different binaries and commits; the difference is arm minus base", () => {
    const base = job("headline-main", build(COMMIT_BASE, SHA_BASE), grid());
    const arm = job("headline-new", build(COMMIT_ARM, SHA_ARM), grid(() => ({ modelRequests: 3 })));
    const c = compareArms({ base, arms: [arm] }, { crossBuild: true });
    assert.deepEqual(c.arms[0].problems, []);
    assert.equal(c.arms[0].pairs, 10);
    assert.equal(c.arms[0].differences.modelRequests.mean, -1);
    assert.equal(c.crossBuild.difference, "arm minus base");
  });

  test("default mode still refuses the same two builds, and writes no cross-build or bootstrap fields", () => {
    const base = job("headline-main", build(COMMIT_BASE, SHA_BASE), grid());
    const arm = job("headline-new", build(COMMIT_ARM, SHA_ARM, { schlubExperiments: ["scoped-reads"] }), grid());
    assert.match(compatibility(base.manifest, arm.manifest).join(), /Schlub binaries differ/);
    const c = compareArms({ base, arms: [arm] });
    assert.equal(c.arms[0].differences, undefined);
    assert.equal("crossBuild" in c, false);
    assert.equal("bootstrap" in c, false);
    assert.match(compareMarkdown(c), /Not compared: the Schlub binaries differ/);
  });

  test("cross-build refuses a model or suite mismatch", () => {
    const base = build(COMMIT_BASE, SHA_BASE);
    assert.match(compatibility(base, build(COMMIT_ARM, SHA_ARM, { model: "other" }), { crossBuild: true }).join(), /model other differs/);
    assert.match(compatibility(base, build(COMMIT_ARM, SHA_ARM, { suite: "scale" }), { crossBuild: true }).join(), /suite scale differs/);
    assert.deepEqual(compatibility(base, build(COMMIT_ARM, SHA_ARM), { crossBuild: true }), []);
  });

  test("cross-build also refuses a changed task set, seed values, held-out suite or fixture binary", () => {
    const base = build(COMMIT_BASE, SHA_BASE);
    const armWith = (over) => build(COMMIT_ARM, SHA_ARM, over);
    assert.match(compatibility(base, armWith({ tasks: ["T1", "T2"] }), { crossBuild: true }).join(), /task set differs/);
    assert.match(compatibility(base, armWith({ seedValues: [1, 3] }), { crossBuild: true }).join(), /seed values differ/);
    assert.match(compatibility(base, armWith({ heldout: { manifestSha256: "x", tasks: 3 } }), { crossBuild: true }).join(), /held-out suite differs/);
    assert.match(compatibility(base, armWith({ binaries: { schlub: { sha256: SHA_ARM }, fixture: { sha256: "g" } } }), { crossBuild: true }).join(), /fixture binaries differ/);
  });

  test("two default-seed jobs pair by the seeds each task ran; a different seed or no record refuses", () => {
    const bySeeds = (commit, sha, seedsByTask) => build(commit, sha, { seedValues: undefined, seedsByTask });
    const ran = Object.fromEntries(TASKS.map((t) => [t, [1, 2]]));
    assert.deepEqual(compatibility(bySeeds(COMMIT_BASE, SHA_BASE, ran), bySeeds(COMMIT_ARM, SHA_ARM, { ...ran, T3: [2, 1] }), { crossBuild: true }), []);
    assert.match(compatibility(bySeeds(COMMIT_BASE, SHA_BASE, ran), bySeeds(COMMIT_ARM, SHA_ARM, { ...ran, T3: [1, 3] }), { crossBuild: true }).join(), /seed values differ/);
    const { T5: _, ...fewer } = ran;
    assert.match(compatibility(bySeeds(COMMIT_BASE, SHA_BASE, ran), bySeeds(COMMIT_ARM, SHA_ARM, fewer), { crossBuild: true }).join(), /seed values differ/);
    // Older manifests with neither record cannot be shown to match.
    assert.match(compatibility(bySeeds(COMMIT_BASE, SHA_BASE, undefined), bySeeds(COMMIT_ARM, SHA_ARM, undefined), { crossBuild: true }).join(), /seeds each job ran are not recorded/);
  });

  test("a sealed suite's matching manifest stands for the fixture binary it does not have", () => {
    const sealed = { heldout: { manifestSha256: "m1", tasks: 20 }, suite: "heldout", seedValues: [1, 2] };
    const noFixture = (commit, sha) => build(commit, sha, { ...sealed, binaries: { schlub: { sha256: sha } } });
    assert.deepEqual(compatibility(noFixture(COMMIT_BASE, SHA_BASE), noFixture(COMMIT_ARM, SHA_ARM), { crossBuild: true }), []);
    // A different sealed suite, or a development job without a fixture hash, still refuses.
    const other = build(COMMIT_ARM, SHA_ARM, { ...sealed, heldout: { manifestSha256: "m2", tasks: 20 }, binaries: { schlub: { sha256: SHA_ARM } } });
    assert.match(compatibility(noFixture(COMMIT_BASE, SHA_BASE), other, { crossBuild: true }).join(), /held-out suite differs.*fixture binary hash is not recorded/);
    assert.match(compatibility(build(COMMIT_BASE, SHA_BASE), build(COMMIT_ARM, SHA_ARM, { binaries: { schlub: { sha256: SHA_ARM } } }), { crossBuild: true }).join(), /fixture binary hash is not recorded/);
  });

  test("jobs run under different session limits do not pair, in either mode", () => {
    const base = build(COMMIT_BASE, SHA_BASE, { maxTurns: 40, timeoutMs: 300000 });
    const armWith = (over) => build(COMMIT_ARM, SHA_ARM, { maxTurns: 40, timeoutMs: 300000, ...over });
    assert.deepEqual(compatibility(base, armWith({}), { crossBuild: true }), []);
    assert.match(compatibility(base, armWith({ maxTurns: 1, timeoutMs: 1000 }), { crossBuild: true }).join(), /tool-call or turn limit differs.*time limit differs/);
    assert.match(compatibility(base, armWith({ limits: { toolCalls: 40, timeoutMs: 300000, claudeMaxBudgetUsdEstimate: 2 } }), { crossBuild: true }).join(), /estimated-cost limit differs/);
    assert.match(compatibility(base, armWith({ harness: "codex", codexEffort: "medium" }), { crossBuild: true }).join(), /harness differs/);
    const sameBuild = (over) => ({ model: "m", suite: "headline", maxTurns: 40, timeoutMs: 300000, binaries: {}, ...over });
    assert.deepEqual(compatibility(sameBuild({}), sameBuild({ schlubExperiments: ["scoped-reads"] })), []);
    assert.match(compatibility(sameBuild({}), sameBuild({ schlubExperiments: ["scoped-reads"], timeoutMs: 60000 })).join(), /time limit differs/);
  });

  test("jobs asked for different final reports, or sent different base prompts, do not pair, in either mode (PR #21 review)", () => {
    const base = build(COMMIT_BASE, SHA_BASE, { basePrompt: "P" });
    const armWith = (over) => build(COMMIT_ARM, SHA_ARM, { basePrompt: "P", ...over });
    // No reportMode is a binary job; an explicit "binary" reads the same.
    assert.deepEqual(compatibility(base, armWith({}), { crossBuild: true }), []);
    assert.deepEqual(compatibility(base, armWith({ reportMode: "binary" }), { crossBuild: true }), []);
    assert.match(compatibility(base, armWith({ reportMode: "three-way", basePrompt: "Q" }), { crossBuild: true }).join(), /report mode differs \(three-way against the base's binary\)/);
    assert.match(compatibility(base, armWith({ basePrompt: "Q" }), { crossBuild: true }).join(), /base prompt differs/);
    // A manifest that records no prompt (before S13) is not refused for it.
    const { basePrompt: _, ...older } = armWith({});
    assert.deepEqual(compatibility(base, older, { crossBuild: true }), []);
    const sameBuild = (over) => ({ model: "m", suite: "headline", maxTurns: 40, timeoutMs: 300000, binaries: {}, ...over });
    assert.match(compatibility(sameBuild({ reportMode: "three-way" }), sameBuild({ schlubExperiments: ["scoped-reads"] })).join(), /report mode differs/);
    assert.deepEqual(compatibility(sameBuild({ reportMode: "three-way" }), sameBuild({ reportMode: "three-way", schlubExperiments: ["scoped-reads"] })), []);
  });

  test("a changed agent harness or Chrome version does not pair, in either mode", () => {
    const base = build(COMMIT_BASE, SHA_BASE, { harnessVersion: "2.1.358 (Claude Code)", chrome: "Google Chrome 159.0.8154.112" });
    const armWith = (over) => build(COMMIT_ARM, SHA_ARM, { harnessVersion: "2.1.358 (Claude Code)", chrome: "Google Chrome 159.0.8154.112", ...over });
    assert.deepEqual(compatibility(base, armWith({}), { crossBuild: true }), []);
    assert.match(compatibility(base, armWith({ harnessVersion: "2.1.400 (Claude Code)" }), { crossBuild: true }).join(), /harness version differs/);
    assert.match(compatibility(base, armWith({ chrome: "Google Chrome 160.0.1.1" }), { crossBuild: true }).join(), /Chrome version differs/);
    // A manifest from before S13 records the Claude Code version as `claude`; it reads the same.
    const { harnessVersion: _, ...older } = armWith({ claude: "2.1.358 (Claude Code)" });
    assert.deepEqual(compatibility(base, older, { crossBuild: true }), []);
    const sameBuild = (over) => ({ model: "m", suite: "headline", maxTurns: 40, timeoutMs: 300000, binaries: {}, chrome: "Google Chrome 159.0.8154.112", ...over });
    assert.match(compatibility(sameBuild({}), sameBuild({ schlubExperiments: ["scoped-reads"], chrome: "Google Chrome 160.0.1.1" })).join(), /Chrome version differs/);
  });

  test("cross-build needs the same experiments on both builds, and a clean recorded commit and binary hash", () => {
    const base = build(COMMIT_BASE, SHA_BASE);
    assert.match(compatibility(base, build(COMMIT_ARM, SHA_ARM, { schlubExperiments: ["scoped-reads"] }), { crossBuild: true }).join(), /experiments \(scoped-reads\) differ/);
    assert.match(compatibility(base, build(COMMIT_ARM, SHA_ARM, { repo: { commit: COMMIT_ARM, dirty: true } }), { crossBuild: true }).join(), /dirty tree/);
    assert.match(compatibility(base, build(COMMIT_ARM, SHA_ARM, { repo: undefined }), { crossBuild: true }).join(), /records no commit/);
    assert.match(compatibility(base, build(COMMIT_ARM, SHA_ARM, { binaries: { fixture: { sha256: "f" } } }), { crossBuild: true }).join(), /no Schlub binary hash/);
    assert.match(compatibility(build(COMMIT_BASE, SHA_BASE, { schlubExperiments: ["write-delta"] }), build(COMMIT_ARM, SHA_ARM), { crossBuild: true }).join(), /base is itself an experiment arm/);
  });

  test("the output names both commits and both Schlub binary hashes, and states that the difference is arm minus base", () => {
    const base = job("headline-main", build(COMMIT_BASE, SHA_BASE), grid());
    const arm = job("headline-new", build(COMMIT_ARM, SHA_ARM), grid(() => ({ modelRequests: 3 })));
    const c = compareArms({ base, arms: [arm] }, { crossBuild: true });
    const md = compareMarkdown(c);
    assert.equal(md.split("\n")[0], "## Cross-build comparison");
    for (const s of [COMMIT_BASE, COMMIT_ARM, SHA_BASE, SHA_ARM]) assert.ok(md.includes(s), `markdown names ${s.slice(0, 8)}`);
    assert.match(md, /\*\*The difference is arm minus base\*\*/);
    assert.equal(c.crossBuild.base.commit, COMMIT_BASE);
    assert.equal(c.crossBuild.base.schlubSha256, SHA_BASE);
    assert.equal(c.crossBuild.arms[0].commit, COMMIT_ARM);
    assert.equal(c.crossBuild.arms[0].schlubSha256, SHA_ARM);
    assert.equal(c.crossBuild.difference, "arm minus base");
  });

  test("a fixed synthetic dataset gives a stable interval for a given seed and resample count", () => {
    // Diffs by task: T1 [1,2], T2 [0,1], T3 [3,3], T4 [-1,0], T5 [2,4]. Expected values come from an
    // independent implementation of the documented method (same resampling order, nearest-rank
    // percentiles), not from this module.
    const diffs = { T1: [1, 2], T2: [0, 1], T3: [3, 3], T4: [-1, 0], T5: [2, 4] };
    const pairs = Object.entries(diffs).flatMap(([t, ds]) => ds.map((d, i) => ({ task: t, seed: i + 1, base: row(t, i + 1, { modelRequests: 5 }), arm: row(t, i + 1, { modelRequests: 5 + d }) })));
    const d = pairedDifference(pairs, measure("modelRequests"), { resamples: 500, seed: 7 });
    assert.equal(d.n, 10);
    assert.equal(d.tasks, 5);
    assert.equal(d.mean, 1.5);
    assert.equal(d.lo, 0.1);
    assert.equal(d.hi, 2.7);
    assert.deepEqual(pairedDifference(pairs, measure("modelRequests"), { resamples: 500, seed: 7 }), d);
    // The defaults are the constants of default mode, and an explicit default gives the same interval.
    assert.deepEqual(BOOTSTRAP_DEFAULTS, { resamples: 2000, seed: 20261223 });
    assert.deepEqual(pairedDifference(pairs, measure("modelRequests")), pairedDifference(pairs, measure("modelRequests"), BOOTSTRAP_DEFAULTS));
  });

  test("the resample count and seed are honoured, recorded in the output and printed in the report", () => {
    // Arm minus base per task (seeds 1 and 2): T1 [1,2], T2 [0,1], T3 [3,3], T4 [-1,0], T5 [2,4].
    // With these differences the 50-resample interval and the default one differ, so the test can
    // tell whether the options were used.
    const armDiffs = { T1: [1, 2], T2: [0, 1], T3: [3, 3], T4: [-1, 0], T5: [2, 4] };
    const base = job("headline-main", build(COMMIT_BASE, SHA_BASE), grid(() => ({ modelRequests: 5 })));
    const arm = job("headline-new", build(COMMIT_ARM, SHA_ARM), grid((t, s) => ({ modelRequests: 5 + armDiffs[t][s - 1] })));
    const wide = compareArms({ base, arms: [arm] }, { crossBuild: true, bootstrap: { resamples: 50, seed: 1 } });
    const dflt = compareArms({ base, arms: [arm] }, { crossBuild: true });
    assert.equal(wide.bootstrap.resamples, 50);
    assert.equal(wide.bootstrap.seed, 1);
    assert.equal(dflt.bootstrap.resamples, 2000);
    assert.equal(dflt.bootstrap.seed, 20261223);
    assert.deepEqual(wide.arms[0].differences.modelRequests, pairedDifference(pairRows(base.rows, arm.rows).pairs, measure("modelRequests"), { resamples: 50, seed: 1 }));
    assert.notDeepEqual(wide.arms[0].differences.modelRequests, dflt.arms[0].differences.modelRequests);
    assert.match(compareMarkdown(wide), /Bootstrap: 50 resamples, seed 1\./);
  });

  test("bootstrap options from the command line are parsed and checked", () => {
    const a = parseCompareArgs(["--cross-build", "--base", "b", "--arm", "a", "--out", "o", "--resamples", "50", "--bootstrap-seed", "0"]);
    assert.equal(a.crossBuild, true);
    assert.deepEqual(a.bootstrap, { resamples: 50, seed: 0 });
    assert.deepEqual(a.arms, ["a"]);
    const plain = parseCompareArgs(["--base", "b", "--arm", "a", "--out", "o"]);
    assert.equal(plain.crossBuild, false);
    assert.equal(plain.bootstrap, undefined);
    for (const bad of [["--resamples", "0"], ["--resamples", "1.5"], ["--resamples", "2000000"], ["--bootstrap-seed", "-1"], ["--bootstrap-seed", "4294967296"], ["--resamples"]]) {
      assert.throws(() => parseCompareArgs(["--base", "b", "--arm", "a", "--out", "o", ...bad]), /needs a whole number/);
    }
    assert.throws(() => parseCompareArgs(["--base", "b", "--arm", "a", "--out", "o", "--unknown"]), /unknown argument --unknown/);
    assert.throws(() => parseCompareArgs(["--base", "b"]), /usage: node compare.mjs/);
  });

  // The fixture is the test site. Default cross-build refuses a changed fixture; --allow-fixture-change
  // accepts it and says so. These tests use full-length hashes, so the output can be checked for them.
  describe("--allow-fixture-change", () => {
    const FIX_BASE = "c".repeat(64);
    const FIX_ARM = "d".repeat(64);
    const withFixture = (sha, over = {}) => ({ schlub: { sha256: over.schlubSha ?? SHA_BASE }, fixture: { sha256: sha } });
    const changedPair = () => ({
      base: build(COMMIT_BASE, SHA_BASE, { binaries: withFixture(FIX_BASE) }),
      arm: build(COMMIT_ARM, SHA_ARM, { binaries: withFixture(FIX_ARM, { schlubSha: SHA_ARM }) }),
    });

    test("without the flag, a changed fixture is refused, and the output says it was not compared", () => {
      const { base: bm, arm: am } = changedPair();
      assert.deepEqual(compatibility(bm, am, { crossBuild: true }), ["the fixture binaries differ (the test site changed between the builds)"]);
      const c = compareArms({ base: job("headline-main", bm, grid()), arms: [job("headline-new", am, grid())] }, { crossBuild: true });
      assert.equal(c.arms[0].differences, undefined);
      assert.equal(c.crossBuild.allowFixtureChange, false);
      assert.equal(c.crossBuild.fixtureChanged, true);
      assert.equal(c.crossBuild.arms[0].fixtureNotice.title, "Fixture changed between builds");
      assert.match(c.crossBuild.arms[0].fixtureNotice.detail, /Not compared: the fixture binaries differ \(no --allow-fixture-change\)\./);
    });

    test("with the flag, a changed fixture is accepted, and JSON and Markdown state both fixture hashes and both commits", () => {
      const { base: bm, arm: am } = changedPair();
      assert.deepEqual(compatibility(bm, am, { crossBuild: true, allowFixtureChange: true }), []);
      const c = compareArms(
        { base: job("headline-main", bm, grid()), arms: [job("headline-new", am, grid(() => ({ modelRequests: 3 })))] },
        { crossBuild: true, allowFixtureChange: true },
      );
      assert.deepEqual(c.arms[0].problems, []);
      assert.equal(c.arms[0].pairs, 10);
      assert.equal(c.arms[0].differences.modelRequests.mean, -1);
      assert.equal(c.crossBuild.allowFixtureChange, true);
      assert.equal(c.crossBuild.fixtureChanged, true);
      assert.equal(c.crossBuild.base.fixtureSha256, FIX_BASE);
      assert.equal(c.crossBuild.arms[0].fixtureSha256, FIX_ARM);
      assert.equal(c.crossBuild.arms[0].fixtureChanged, true);
      assert.equal(c.crossBuild.arms[0].fixtureNotice.title, "Fixture changed between builds");
      assert.match(c.crossBuild.arms[0].fixtureNotice.detail, /Accepted because --allow-fixture-change was given\./);
      const md = compareMarkdown(c);
      assert.equal(md.split("\n")[0], "## Cross-build comparison");
      assert.match(md, /\*\*Fixture changed between builds\.\*\*/);
      for (const s of [FIX_BASE, FIX_ARM, COMMIT_BASE, COMMIT_ARM]) assert.ok(md.includes(s), `markdown names ${s.slice(0, 8)}`);
      assert.match(md, /\*\*The difference is arm minus base\*\*/);
    });

    test("the flag relaxes only the fixture check: model, task set, experiments, dirty tree and missing fixture hash still refuse", () => {
      const base = build(COMMIT_BASE, SHA_BASE, { binaries: withFixture(FIX_BASE) });
      const armWith = (over) => build(COMMIT_ARM, SHA_ARM, { binaries: withFixture(FIX_ARM, { schlubSha: SHA_ARM }), ...over });
      const flag = { crossBuild: true, allowFixtureChange: true };
      assert.match(compatibility(base, armWith({ model: "other" }), flag).join(), /model other differs/);
      assert.match(compatibility(base, armWith({ tasks: ["T1", "T2"] }), flag).join(), /task set differs/);
      assert.match(compatibility(base, armWith({ schlubExperiments: ["scoped-reads"] }), flag).join(), /experiments \(scoped-reads\) differ/);
      assert.match(compatibility(base, armWith({ repo: { commit: COMMIT_ARM, dirty: true } }), flag).join(), /dirty tree/);
      assert.match(compatibility(base, armWith({ binaries: { schlub: { sha256: SHA_ARM } } }), flag).join(), /fixture binary hash is not recorded/);
    });

    test("with the flag but identical fixtures, nothing is marked as changed and no notice is written", () => {
      const base = job("headline-main", build(COMMIT_BASE, SHA_BASE, { binaries: withFixture(FIX_BASE) }), grid());
      const arm = job("headline-new", build(COMMIT_ARM, SHA_ARM, { binaries: withFixture(FIX_BASE, { schlubSha: SHA_ARM }) }), grid(() => ({ modelRequests: 3 })));
      const c = compareArms({ base, arms: [arm] }, { crossBuild: true, allowFixtureChange: true });
      assert.deepEqual(c.arms[0].problems, []);
      assert.equal(c.crossBuild.fixtureChanged, false);
      assert.equal(c.crossBuild.arms[0].fixtureChanged, false);
      assert.equal("fixtureNotice" in c.crossBuild.arms[0], false);
      assert.doesNotMatch(compareMarkdown(c), /Fixture changed between builds/);
    });

    test("the command line accepts the flag only with --cross-build", () => {
      const a = parseCompareArgs(["--cross-build", "--allow-fixture-change", "--base", "b", "--arm", "a", "--out", "o"]);
      assert.equal(a.allowFixtureChange, true);
      assert.equal(parseCompareArgs(["--cross-build", "--base", "b", "--arm", "a", "--out", "o"]).allowFixtureChange, false);
      assert.throws(() => parseCompareArgs(["--allow-fixture-change", "--base", "b", "--arm", "a", "--out", "o"]), /applies only with --cross-build/);
    });
  });

  test("a directory that is not a job directory is refused, not read as an empty arm", () => {
    assert.throws(() => loadJob("/nonexistent/schlub-job-dir"), /not an agent job directory/);
  });
});

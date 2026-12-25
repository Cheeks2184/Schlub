// Unit tests for the pre-S6 reproduction helpers (test-only, never shipped). Pure functions only:
// the host data (~/schlub-bench/pre-s6) is not needed and is never read here.

import { test, describe } from "node:test";
import assert from "node:assert/strict";
import { roundHalfUp, verdict, selectJob, sweepSeeds, withinSeedRange, summarizeReproduction, verdictLines } from "./reproduce-pre-s6.mjs";

describe("rounding as numbers.json does it", () => {
  test("half-up on the shortest decimal representation, ties away from zero", () => {
    assert.equal(roundHalfUp(0.375, 2), 0.38);
    assert.equal(roundHalfUp(-0.225, 2), -0.23); // published as -0.23, not -0.22
    assert.equal(roundHalfUp(0.285, 2), 0.29); // binary floating point stores 0.285 just below
    assert.equal(roundHalfUp(17629.375, 0), 17629);
    assert.equal(roundHalfUp(17629.5, 0), 17630);
    assert.equal(roundHalfUp(-17629.5, 0), -17630);
    assert.equal(roundHalfUp(0.0749999, 2), 0.07);
    assert.equal(roundHalfUp(0.075, 2), 0.08);
  });

  test("no exponent notation in the input is needed, and a rounded zero has no sign", () => {
    assert.equal(roundHalfUp(1.5e-7, 2), 0);
    assert.equal(roundHalfUp(-0.001, 2), 0);
    assert.equal(roundHalfUp(0.00000015, 7), 0.0000002);
    assert.equal(roundHalfUp(2.5, 0), 3);
  });
});

describe("verdict for one published value", () => {
  test("exact, within rounding, or mismatch", () => {
    assert.equal(verdict(1.3500000000000001, 1.35, 2), "exact");
    assert.equal(verdict(17629.375, 17629, 0), "rounding");
    assert.equal(verdict(4202.05, 4220, 0), "MISMATCH");
    assert.equal(verdict(-0.225, -0.23, 2), "rounding");
    assert.equal(verdict(NaN, 1, 2), "MISMATCH");
  });
});

describe("job selection", () => {
  const job = (dir, over = {}) => ({
    dir,
    manifest: { repo: { commit: "c".repeat(40) }, suite: "headline", startedAt: "2026-12-24T17:54:57.710Z", tools: { schlub: "Schlub (MCP)" }, ...over },
  });

  test("picks the one job with the commit, suite and start time; the start time separates replicates", () => {
    const candidates = [job("out/headline-main"), job("out2/headline-main", { startedAt: "2026-12-24T18:59:23.341Z" })];
    assert.equal(selectJob(candidates, { commit: "c".repeat(40), suite: "headline", startedAt: "2026-12-24T18:59:23.341Z" }).dir, "out2/headline-main");
  });

  test("zero or several matches are errors, never a guess", () => {
    const one = job("out/headline-main");
    assert.throws(() => selectJob([one], { commit: "d".repeat(40), suite: "headline", startedAt: "x" }), /found 0/);
    assert.throws(() => selectJob([one, job("out9/headline-main")], { commit: "c".repeat(40), suite: "headline", startedAt: "2026-12-24T17:54:57.710Z" }), /found 2/);
  });

  test("a playwright job, or a job of another suite, is not a Schlub job of this suite", () => {
    const pw = job("out/headline-pw", { tools: { playwright: "Playwright MCP" } });
    const scale = job("out/scale-main", { suite: "scale" });
    assert.throws(() => selectJob([pw, scale], { commit: "c".repeat(40), suite: "headline", startedAt: "2026-12-24T17:54:57.710Z" }), /found 0/);
  });
});

// The two-level verdict. Row shapes match reproducePreS6: a mean row, a counts row and a bounds
// row per pair and measure. Means and success counts decide the exit status; bounds are reported.
describe("two-level verdict", () => {
  const meanOk = { kind: "mean", run: 1, suite: "headline", verdict: "exact" };
  const countsOk = { kind: "counts", run: 1, suite: "headline", verdicts: { pairs: "exact", branchPassed: "exact", mainOnly: "rounding" } };
  const boundsDiffer = (seedRange) => ({ kind: "bounds", run: 1, suite: "headline", verdicts: { lo: "MISMATCH", hi: "MISMATCH" }, seedRange });

  test("bounds that all differ still pass when every mean and success count matches, and the report says the bounds differ", () => {
    const s = summarizeReproduction([meanOk, countsOk, boundsDiffer({ lo: { inside: true }, hi: { inside: false } })], true);
    assert.equal(s.meansAndCountsOk, true);
    assert.equal(s.exitOk, true);
    assert.equal(s.meanAndCountFailures, 0);
    assert.equal(s.boundValues, 2);
    assert.equal(s.boundsMatch, 0);
    assert.equal(s.boundsDiffer, 2);
    assert.equal(s.seedSweepRun, true);
    assert.equal(s.boundsInsideSeedRange, 1);
    assert.equal(s.boundsOutsideSeedRange, 1);
    const lines = verdictLines(s);
    assert.match(lines[1], /2 of 2 published bounds differ/);
    assert.match(lines[1], /1 of 2 published bounds inside, 1 outside/);
    assert.match(lines[2], /Why they differ/);
    assert.match(lines[3], /^Exit status: 0/);
  });

  test("a mean that differs beyond rounding fails the run, even if every bound matches", () => {
    const badMean = { ...meanOk, verdict: "MISMATCH" };
    const matched = { kind: "bounds", run: 1, suite: "headline", verdicts: { lo: "exact", hi: "rounding" }, seedRange: null };
    const s = summarizeReproduction([badMean, countsOk, matched], true);
    assert.equal(s.meansAndCountsOk, false);
    assert.equal(s.exitOk, false);
    assert.equal(s.meanAndCountFailures, 1);
    assert.equal(s.boundsDiffer, 0);
    assert.match(verdictLines(s)[0], /NOT REPRODUCED/);
  });

  test("a success count that differs fails the run", () => {
    const badCount = { kind: "counts", run: 1, suite: "headline", verdicts: { pairs: "exact", branchPassed: "MISMATCH" } };
    const s = summarizeReproduction([meanOk, badCount], true);
    assert.equal(s.exitOk, false);
    assert.equal(s.meanAndCountFailures, 1);
  });

  test("a refused pair fails the run, and is counted once per run and suite", () => {
    const refused = [
      { kind: "mean", run: 2, suite: "scale", refused: "fixture", verdict: "REFUSED" },
      { kind: "mean", run: 2, suite: "scale", refused: "fixture", verdict: "REFUSED" },
      { kind: "counts", run: 2, suite: "scale", refused: "fixture", verdicts: { pairs: "REFUSED" } },
    ];
    const s = summarizeReproduction([meanOk, countsOk, ...refused], true);
    assert.equal(s.refusedPairs, 1);
    assert.equal(s.meansAndCountsOk, false);
    assert.equal(s.exitOk, false);
  });

  test("a failed input check fails the run even when every value matches", () => {
    const s = summarizeReproduction([meanOk, countsOk], false);
    assert.equal(s.meansAndCountsOk, true);
    assert.equal(s.inputsOk, false);
    assert.equal(s.exitOk, false);
  });

  test("no means checked is not a pass", () => {
    assert.equal(summarizeReproduction([], true).exitOk, false);
  });

  test("without the seed sweep, no bound is placed in the seed range and the report says so", () => {
    const s = summarizeReproduction([meanOk, countsOk, boundsDiffer(null)], true);
    assert.equal(s.seedSweepRun, false);
    assert.equal(s.boundsInsideSeedRange, 0);
    assert.equal(s.boundsOutsideSeedRange, 0);
    assert.match(verdictLines(s)[1], /seed-range check was not run \(--seed-sweep off\)/);
  });

  test("when every bound matches, the verdict line says so and does not claim a seed range", () => {
    const matched = { kind: "bounds", run: 1, suite: "headline", verdicts: { lo: "exact", hi: "rounding" }, seedRange: null };
    const lines = verdictLines(summarizeReproduction([meanOk, countsOk, matched], true));
    assert.match(lines[1], /all 2 published bounds match/);
    assert.equal(lines.length, 3);
  });
});

describe("seed range for a published bound", () => {
  test("the seed sweep is seeds 1 to n, and zero means off", () => {
    assert.deepEqual(sweepSeeds(3), [1, 2, 3]);
    assert.deepEqual(sweepSeeds(0), []);
  });

  test("inside when the published value falls within the method's range across seeds", () => {
    const inside = withinSeedRange(15, [10, 20, 18], 0);
    assert.equal(inside.inside, true);
    assert.deepEqual([inside.min, inside.max], [10, 20]);
    assert.equal(withinSeedRange(30, [10, 20, 18], 0).inside, false);
  });

  test("a published value covers half a unit of its last published place, so a value just outside by rounding is inside", () => {
    // Published 20 (digits 0) covers 19.5 to 20.5, which overlaps a range starting at 20.2.
    assert.equal(withinSeedRange(20, [20.2, 30], 0).inside, true);
    assert.equal(withinSeedRange(19.8, [20.2, 30], 0).inside, true);
    assert.equal(withinSeedRange(19.4, [20.2, 30], 0).inside, false);
  });
});

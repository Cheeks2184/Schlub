#!/usr/bin/env node
// Self-test for the S5 growth gate (test-only, never shipped). It runs laneGrowth from soak.mjs on
// synthetic series and prints each case's verdict. It exits 1 if any case gets the wrong verdict.
// It starts no browser and writes no file.
//
//   node bench/s5/growth-selftest.mjs
//
// Cases:
//   flat-sawtooth-4   four rotated generations. Each ramps from 1000 to 1300 and resets at the
//                     next generation. Start and end levels are flat, so PASS. The
//                     within-generation slope is large, and is reported only.
//   end-rise-4        four rotated generations. The start level is flat at 1000 and the end level
//                     rises 30% per hour across generations, so FAIL (the end series is the one
//                     that rises).
//   two-generations   two rotated generations, flat: INCONCLUSIVE (fewer than 3 full generations).
//   open-generation   three rotated generations, flat, then an unrotated final generation whose
//                     level jumps to 5000. PASS: the open generation is not full, so it is not
//                     judged.

import { laneGrowth, THRESHOLDS } from "./soak.mjs";

const GEN_SECONDS = 720; // one generation plus its restart, in run time
const SAMPLE_SECONDS = 30;
const PER_GEN = 20; // 10 minutes of samples per generation, above minGrowthSamples

/**
 * Builds a lane's samples. `levels(k)` returns [start, end] for generation k: the metric under
 * test ramps linearly from start to end across the generation. Other metrics are constant.
 */
function syntheticLane(gens, levels) {
  const samples = [];
  for (let k = 0; k < gens; k += 1) {
    const [start, end] = levels(k);
    for (let i = 0; i < PER_GEN; i += 1) {
      const frac = i / (PER_GEN - 1);
      samples.push({
        gen: k,
        elapsedS: k * GEN_SECONDS + (i + 1) * SAMPLE_SECONDS,
        controllerRssKb: start + (end - start) * frac,
        treePssKb: 250000,
        treePids: 17,
        controllerFds: 13,
        dataRootDiskBytes: 18000000,
      });
    }
  }
  return samples;
}

const rotatedAll = (n) => new Set(Array.from({ length: n }, (_, k) => k));

const cases = [
  {
    name: "flat-sawtooth-4",
    expect: "PASS",
    build: () => ({ samples: syntheticLane(4, () => [1000, 1300]), rotated: rotatedAll(4) }),
  },
  {
    name: "end-rise-4",
    expect: "FAIL",
    build: () => {
      // The end level of generation k is 1300 * (1 + 0.3 * midHours), so it rises 30% per hour.
      const mid = (k) => (k * GEN_SECONDS + (1 + PER_GEN / 2) * SAMPLE_SECONDS) / 3600;
      return { samples: syntheticLane(4, (k) => [1000, 1300 * (1 + 0.3 * mid(k))]), rotated: rotatedAll(4) };
    },
  },
  {
    name: "two-generations",
    expect: "INCONCLUSIVE",
    build: () => ({ samples: syntheticLane(2, () => [1000, 1300]), rotated: rotatedAll(2) }),
  },
  {
    name: "open-generation",
    expect: "PASS",
    build: () => ({
      samples: syntheticLane(4, (k) => (k === 3 ? [5000, 5000] : [1000, 1300])),
      rotated: rotatedAll(3), // generation 3 never rotated out
    }),
  },
];

let mismatches = 0;
for (const c of cases) {
  const { samples, rotated } = c.build();
  const lane = laneGrowth(samples, rotated);
  const ok = lane.status === c.expect;
  if (!ok) mismatches += 1;
  const rss = lane.drift.controllerRssKb ?? {};
  const within = lane.withinGeneration?.byGeneration ?? {};
  const firstGen = Object.values(within)[0]?.controllerRssKb?.slopePerHour ?? null;
  console.log(
    `${c.name.padEnd(18)} expect ${c.expect.padEnd(12)} got ${lane.status.padEnd(12)} ` +
      `full=${lane.fullGenerations} ` +
      `controllerRssKb start=${rss.startLevels?.slopePerHour ?? "-"}/h end=${rss.endLevels?.slopePerHour ?? "-"}/h ` +
      `limit=${rss.limitPerHour ?? "-"}/h ` +
      `withinGen(info)=${firstGen ?? "-"}/h ` +
      (ok ? "ok" : "MISMATCH"),
  );
  if (lane.reason) console.log(`${"".padEnd(18)} reason: ${lane.reason}`);
  if (c.name === "end-rise-4") {
    console.log(
      `${"".padEnd(18)} drift per metric: ${Object.entries(lane.drift)
        .map(([m, d]) => `${m}=${d.status}`)
        .join(" ")}`,
    );
  }
}
console.log(`thresholds: growthFractionPerHour=${THRESHOLDS.growthFractionPerHour} minFullGenerations=${THRESHOLDS.minFullGenerations} minGrowthSamples=${THRESHOLDS.minGrowthSamples}`);
console.log(mismatches === 0 ? "growth self-test: PASS" : `growth self-test: FAIL (${mismatches} mismatched)`);
process.exit(mismatches === 0 ? 0 : 1);

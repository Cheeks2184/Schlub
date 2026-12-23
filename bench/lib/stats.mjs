// Summary statistics for the benchmark report (test-only, never shipped).
//
// Percentiles use the nearest-rank method on the sorted sample: p(k) is the
// ceil(k/100 * n)-th smallest value. With five runs per cell, p95 therefore equals
// the maximum. The raw rows are published next to the summary so readers can
// recompute anything differently.

export function percentile(sorted, p) {
  if (sorted.length === 0) return null;
  const k = Math.min(sorted.length, Math.max(1, Math.ceil((p / 100) * sorted.length)));
  return sorted[k - 1];
}

export function summarize(values) {
  const v = values.filter((x) => typeof x === "number" && Number.isFinite(x));
  if (v.length === 0) return { n: 0, mean: null, p50: null, p95: null, min: null, max: null };
  const sorted = v.slice().sort((a, b) => a - b);
  const mean = v.reduce((s, x) => s + x, 0) / v.length;
  return {
    n: v.length,
    mean,
    p50: percentile(sorted, 50),
    p95: percentile(sorted, 95),
    min: sorted[0],
    max: sorted[sorted.length - 1],
  };
}

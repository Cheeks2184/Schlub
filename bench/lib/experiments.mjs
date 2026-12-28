// Schlub experiment arms for the benchmark runners (test-only, never shipped).
//
// BENCH_SCHLUB_EXPERIMENTS is a comma-separated list of the operator-only switches
// documented in docs/s4a.md#experiments. Each becomes `--experiment NAME` on the
// Schlub command line and is recorded in the run manifest, so an arm is always
// labelled. Other tools are unaffected. The binary refuses unknown names too.

// The names any recorded build accepts. Builds before the S13 adoption take outcome-evidence,
// quiet-stop, orient and single-copy as experiments; later builds have them on by default, refuse
// those names, and take no-outcome-evidence, no-quiet-stop, no-orient and no-single-copy to turn
// them off. The binary under test is the final check of what it accepts.
export const KNOWN = [
  "write-delta",
  "network-hints",
  "scoped-reads",
  "outcome-evidence",
  "quiet-stop",
  "strict-expect",
  "orient",
  "compact-tools",
  "single-copy",
  "no-outcome-evidence",
  "no-quiet-stop",
  "no-orient",
  "no-single-copy",
];

/** Parse the environment value; throws on an unknown name. */
export function parseExperiments(value) {
  const names = (value ?? "").split(",").map((s) => s.trim()).filter(Boolean);
  for (const n of names) {
    if (!KNOWN.includes(n)) throw new Error(`unknown Schlub experiment '${n}' (known: ${KNOWN.join(", ")})`);
  }
  return [...new Set(names)];
}

/** Command-line arguments for the names. */
export function experimentArgs(names) {
  return names.flatMap((n) => ["--experiment", n]);
}

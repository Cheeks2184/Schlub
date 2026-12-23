// Graceful stop for long benchmark jobs (test-only, never shipped).
//
// A job checks `shouldStop()` between runs, never inside one: a run in flight
// always finishes and its row is written, so stopping loses nothing that was
// measured. A stop is requested by SIGINT/SIGTERM (bench/jobs.sh forwards its
// own) or by creating a file named STOP in the job's output directory, which
// works from another shell without knowing any process ID.

import { existsSync } from "node:fs";
import { join } from "node:path";

/** Exit code of a job that stopped on request with its results intact. */
export const STOPPED_EXIT = 3;

let signalled = null;

/** Start listening; returns `shouldStop()` for the given output directory. */
export function stopper(outDir) {
  for (const sig of ["SIGINT", "SIGTERM"]) {
    process.on(sig, () => {
      if (signalled) return;
      signalled = sig;
      process.stderr.write(`\n${sig} received: finishing the current run, then stopping. Completed runs are kept.\n`);
    });
  }
  const file = join(outDir, "STOP");
  return () => {
    if (signalled) return `signal ${signalled}`;
    if (existsSync(file)) return `stop file ${file}`;
    return null;
  };
}

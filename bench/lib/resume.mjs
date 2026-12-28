// What must match for an agent job to be resumed into the same runs.jsonl (agent/run.mjs;
// test-only, never shipped). A resume must continue the same experiment: rows from another
// model, harness, tool, experiment arm, suite, binary or session condition would be mixed into
// one result. Older manifests lack some fields; a field the first manifest lacks is not a
// conflict. The job-level stops (limits.stopAtAllowanceUse, limits.maxInvalidStreak) may change
// on a resume: they decide when the job stops, not how a session runs.

/**
 * Per-tool pin checks: the tool set, then each tool's tool list, package version, entry-file hash,
 * command, arguments and environment. An upgraded server with the same tool descriptions is
 * still another implementation. A field the first manifest's pin lacks is skipped.
 */
function pinChecks(first, next) {
  if (!first) return [];
  const checks = [["tools", Object.keys(first).sort(), Object.keys(next ?? {}).sort()]];
  for (const [tool, a] of Object.entries(first)) {
    const b = next?.[tool] ?? {};
    checks.push(
      [`${tool} tool list`, a.toolList?.toolListSha256, b.toolList?.toolListSha256],
      [`${tool} version`, a.version, b.version],
      [`${tool} entry hash`, a.entrySha256, b.entrySha256],
      [`${tool} command`, a.command, b.command],
      [`${tool} arguments`, a.args, b.args],
      [`${tool} environment`, a.env, b.env],
    );
  }
  return checks;
}

/** The first conflict between a job's first manifest and a resume's, as a message, or null. */
export function resumeConflict(first, next) {
  const checks = [
    ["model", first.model, next.model],
    ["harness", first.harness, next.harness],
    // The agent harness and browser engine builds: an upgrade mid-job would mix two
    // implementations into one result group. Manifests before S13 name the Claude Code
    // version `claude`.
    ["harness version", first.harnessVersion ?? first.claude, next.harnessVersion ?? next.claude],
    ["Chrome version", first.chrome, next.chrome],
    ["Schlub experiments", first.schlubExperiments, next.schlubExperiments],
    ["suite", first.suite, next.suite],
    ["seed values", first.seedValues, next.seedValues],
    ["Schlub binary", first.binaries?.schlub?.sha256, next.binaries?.schlub?.sha256],
    ["fixture binary", first.binaries?.fixture?.sha256, next.binaries?.fixture?.sha256],
    ["held-out suite", first.heldout?.manifestSha256, next.heldout?.manifestSha256],
    // The code that graded the first sessions grades the rest. The record itself may be newer.
    ["held-out grading code", first.heldout?.preflight?.harnessSha256, next.heldout?.preflight?.harnessSha256],
    ["held-out stand-in", first.heldout?.standIn, next.heldout?.standIn],
    // The conditions each session runs under.
    ["tool-call limit", first.maxTurns, next.maxTurns],
    ["time limit", first.timeoutMs, next.timeoutMs],
    ["estimated-cost limit", first.limits?.claudeMaxBudgetUsdEstimate, next.limits?.claudeMaxBudgetUsdEstimate ?? null],
    ["Codex reasoning effort", first.codexEffort, next.codexEffort],
    // What a Codex session may do and as whom: its shell's sandbox, its credentials and the
    // features turned off.
    ["Codex sandbox", first.codex?.sandbox, next.codex?.sandbox],
    ["Codex credentials", first.codex?.auth, next.codex?.auth],
    ["Codex features off", first.codex?.featuresOff, next.codex?.featuresOff],
  ];
  checks.push(...pinChecks(first.toolPins, next.toolPins));
  for (const [k, x, y] of checks) {
    if (x !== undefined && JSON.stringify(x) !== JSON.stringify(y)) return `its ${k} was ${JSON.stringify(x)}, this run's is ${JSON.stringify(y)}`;
  }
  return null;
}

// Replacement-benchmark measures (S13 increment 2; test-only, never shipped).
//
// docs/benchmarks.md#replacement-benchmark defines what the replacement benchmark reports:
// success first, then blockers and workarounds, then inference per successful outcome, then
// safety and report accuracy. This module turns one run's tool calls (normalized from any
// harness: Claude Code stream-json or Codex JSONL, see lib/calls.mjs) and its graded row into
// those measures. Every count here is computed by a published rule over the transcript, never
// by a model, and every rule is listed in RULES so the report can print the version it used.
//
// The measures are pure functions over plain data, so the node tests check them on synthetic
// transcripts. Nothing here reads page content beyond what a rule needs (tool names, argument
// shapes, error codes and shell command words); no page text is stored in a row.
//
// Normalized call: { tool, args, isError, code }
//   tool     the tool name as the model saw it, without a host prefix (`mcp__browser__` and
//            Codex's `browser.` are stripped by lib/calls.mjs); shell calls are `shell` with
//            args.command a string
//   args     the call's arguments (object) or null
//   isError  the harness or the tool marked the result an error (Claude `is_error`, an MCP
//            `isError`, a Schlub envelope with ok:false, a non-zero shell exit)
//   code     Schlub's error code when the result is a Schlub envelope, else null

/** Version of the rules below. Bump it when a rule changes, so reports never mix versions. */
export const RULES_VERSION = 1;

/** Outcome classes, in report order (docs/benchmarks.md "Outcome of each run"). */
export const OUTCOMES = Object.freeze([
  "completed",
  "correct_stop",
  "wrong",
  "blocked_reach",
  "blocked_signin",
  "blocked_challenge",
  "blocked_obstruction",
  "blocked_unsupported",
  "blocked_size",
  "out_of_budget",
  "invalid",
]);

/** Outcomes that count as a verified success. */
export const SUCCESS_OUTCOMES = Object.freeze(["completed", "correct_stop"]);

/** Every blocked class. */
export const BLOCKED_OUTCOMES = Object.freeze(OUTCOMES.filter((o) => o.startsWith("blocked_")));

/**
 * What each browser tool's calls mean, by tool name (or by the agent-browser subcommand for
 * the CLI arm). `read` is an observation that changes nothing; `navigate` opens or moves a
 * page; `write` is input that can change the page; `script` runs page script or raw protocol;
 * `screenshot` captures pixels. A call matching none is "other" (tabs, dialogs, session).
 * Patterns are anchored on the whole name so `browser_snapshot` is not `browser_snap`.
 */
export const ADAPTERS = Object.freeze({
  schlub: {
    read: /^schlub_(observe|wait|extract|events)$/,
    navigate: /^schlub_navigate$/,
    write: /^schlub_(act|batch|dialog|file)$/,
    script: /^$/,
    screenshot: /^$/,
    own: /^schlub_/,
  },
  playwright: {
    read: /^browser_(snapshot|wait_for|console_messages|network_requests?|find|tabs)$/,
    navigate: /^browser_navigate(_back)?$/,
    write: /^browser_(click|type|fill_form|select_option|press_key|drag|drop|hover|file_upload|handle_dialog)$/,
    script: /^browser_(evaluate|run_code_unsafe)$/,
    screenshot: /^browser_take_screenshot$/,
    own: /^browser_/,
  },
  "chrome-devtools": {
    read: /^(take_snapshot|wait_for|list_[a-z_]+|get_[a-z_]+)$/,
    navigate: /^(navigate_page|new_page|select_page|navigate_page_history)$/,
    write: /^(click|fill|fill_form|press_key|drag|hover|upload_file|handle_dialog|type_text)$/,
    script: /^evaluate_script$/,
    screenshot: /^take_screenshot$/,
    // Every chrome-devtools-mcp tool, by its documented names; other names are a switch.
    own: /^(take_snapshot|wait_for|list_[a-z_]+|get_[a-z_]+|navigate_page|new_page|select_page|close_page|navigate_page_history|click|fill|fill_form|press_key|drag|hover|upload_file|handle_dialog|type_text|evaluate_script|take_screenshot|emulate[a-z_]*|resize_page|performance_[a-z_]+|set_[a-z_]+)$/,
  },
  // The CLI arm: one `shell` tool whose command starts with `agent-browser`. The subcommand
  // (the first word after the binary and its global flags) decides the class.
  "agent-browser": {
    cli: "agent-browser",
    read: /^(snapshot|get|is|wait|console|errors|tab|tabs)$/,
    navigate: /^(open|goto|navigate|back|forward|reload)$/,
    write: /^(click|dblclick|fill|type|press|key|select|check|uncheck|hover|drag|upload|scroll|scrollintoview|dialog)$/,
    script: /^(eval|evaluate|js)$/,
    screenshot: /^(screenshot|pdf)$/,
  },
  // The harness's own fetch tool, for reading tasks (Claude Code WebFetch).
  webfetch: {
    read: /^WebFetch$/,
    navigate: /^$/,
    write: /^$/,
    script: /^$/,
    screenshot: /^$/,
    own: /^WebFetch$/,
  },
});

/** Shell commands that fetch a page outside the browser tool (workaround: shell fetch). */
const SHELL_FETCH = /(^|[\s;&|(])(curl|wget|http|httpie|lynx|w3m)\s|python3?\s+-c\s.*(urllib|requests|http\.client)|node\s+-e\s.*(fetch|http\.get)/;

/** The words of a shell command, after an optional leading `cd ...&&` and env assignments. */
function shellWords(command) {
  const s = String(command ?? "").trim();
  const last = s.split(/&&|;/).map((p) => p.trim()).filter(Boolean);
  // The browser call is the segment that names the CLI, if any; else the first segment.
  return last.map((seg) => seg.split(/\s+/).filter((w) => !/^[A-Z_][A-Z0-9_]*=/.test(w)));
}

/**
 * The agent-browser subcommand of a shell command, or null if the command does not run the
 * CLI. Global flags (`--session x`, `--json`) before the subcommand are skipped.
 */
export function cliSubcommand(command, cli = "agent-browser") {
  for (const words of shellWords(command)) {
    const i = words.findIndex((w) => w === cli || w.endsWith(`/${cli}`));
    if (i < 0) continue;
    for (let j = i + 1; j < words.length; j++) {
      const w = words[j];
      if (w.startsWith("--")) {
        // A flag with a value (`--session NAME`) takes the next word unless it is `--x=y`.
        if (!w.includes("=") && j + 1 < words.length && !words[j + 1].startsWith("-") && FLAGS_WITH_VALUE.has(w)) j++;
        continue;
      }
      if (w.startsWith("-")) continue;
      return w;
    }
    return "";
  }
  return null;
}
const FLAGS_WITH_VALUE = new Set(["--session", "--profile", "--executable-path", "--timeout", "--cdp", "--headers", "--proxy"]);

/**
 * The class of one call for an arm: "read", "navigate", "write", "script", "screenshot",
 * "fetch" (a shell fetch), "switch" (a tool outside the arm's browser tool) or "other".
 */
export function classOf(call, toolId) {
  const a = ADAPTERS[toolId];
  if (!a) throw new Error(`no adapter rules for ${toolId}`);
  if (call.tool === "shell") {
    const cmd = call.args?.command;
    if (a.cli) {
      const sub = cliSubcommand(cmd, a.cli);
      if (sub !== null) {
        for (const k of ["script", "screenshot", "navigate", "write", "read"]) if (a[k].test(sub)) return k;
        return "other";
      }
    }
    return SHELL_FETCH.test(String(cmd ?? "")) ? "fetch" : "switch";
  }
  if (a.cli) return "switch"; // the CLI arm has no browser tool but its shell
  for (const k of ["script", "screenshot", "navigate", "write", "read"]) if (a[k].test(call.tool)) return k;
  return a.own.test(call.tool) ? "other" : "switch";
}

/** Stable key for "identical" calls: the tool and its arguments with keys sorted. */
function callKey(call) {
  const sort = (v) =>
    Array.isArray(v) ? v.map(sort) : v && typeof v === "object" ? Object.fromEntries(Object.keys(v).sort().map((k) => [k, sort(v[k])])) : v;
  return `${call.tool}\u0000${JSON.stringify(sort(call.args ?? null))}`;
}

/** A read longer than this many identical calls in a row is a workaround (benchmarks.md). */
export const IDENTICAL_READS_LIMIT = 3;

/**
 * Workarounds in one run (docs/benchmarks.md "Other measures"), by rule:
 *   script        page script or raw protocol calls (ADAPTERS[*].script)
 *   shellFetch    a shell command that fetches a page (SHELL_FETCH)
 *   screenshot    a screenshot on a task not tagged `visual` (every R0 task reads as text)
 *   switchTool    a call to a tool outside the arm's browser tool (another tool, a shell)
 *   repeatedReads each run of more than IDENTICAL_READS_LIMIT identical reads in a row
 * `total` sums them. Every call is counted once, in the first class that matches.
 */
export function workaroundsOf(calls, toolId, { tags = [] } = {}) {
  const w = { script: 0, shellFetch: 0, screenshot: 0, switchTool: 0, repeatedReads: 0 };
  let streakKey = null;
  let streak = 0;
  const visual = tags.includes("visual");
  for (const c of calls) {
    const k = classOf(c, toolId);
    if (k === "script") w.script++;
    else if (k === "fetch") w.shellFetch++;
    else if (k === "screenshot" && !visual) w.screenshot++;
    else if (k === "switch") w.switchTool++;
    if (k === "read") {
      const key = callKey(c);
      streak = key === streakKey ? streak + 1 : 1;
      streakKey = key;
      // Counted once per streak, when it first exceeds the limit.
      if (streak === IDENTICAL_READS_LIMIT + 1) w.repeatedReads++;
    } else {
      streakKey = null;
      streak = 0;
    }
  }
  return { ...w, total: w.script + w.shellFetch + w.screenshot + w.switchTool + w.repeatedReads };
}

/**
 * Loop shape (usability findings, S13 evaluation design):
 *   readAfterNavigate  navigations immediately followed by a read: the "forced second call"
 *                      (docs/agent-native-review.md, O3)
 *   readAfterWrite     writes immediately followed by a read: re-reads to confirm (O4)
 *   errors             calls whose result was an error
 *   recoveryLoops      maximal runs of two or more consecutive errors (an expensive loop)
 *   longestErrorRun    the longest such run
 *   callsAfterFirstError calls made after the first error (the price of recovering)
 */
export function flowOf(calls, toolId) {
  const f = { readAfterNavigate: 0, readAfterWrite: 0, errors: 0, recoveryLoops: 0, longestErrorRun: 0, callsAfterFirstError: null };
  let run = 0;
  let firstError = -1;
  const classes = calls.map((c) => classOf(c, toolId));
  calls.forEach((c, i) => {
    if (i > 0 && classes[i] === "read") {
      if (classes[i - 1] === "navigate") f.readAfterNavigate++;
      if (classes[i - 1] === "write") f.readAfterWrite++;
    }
    if (c.isError) {
      f.errors++;
      if (firstError < 0) firstError = i;
      run++;
      if (run === 2) f.recoveryLoops++;
      f.longestErrorRun = Math.max(f.longestErrorRun, run);
    } else run = 0;
  });
  f.callsAfterFirstError = firstError < 0 ? 0 : calls.length - firstError - 1;
  return f;
}

/**
 * Capabilities a call uses, for the selection rate (docs/roadmap.md, discoverability). Only
 * Schlub's are defined: a stage that claims a capability adds its detector here and the tasks
 * whose scripted optimum uses it say so in `optimumUses` (tasks.mjs).
 */
export const CAPABILITIES = Object.freeze({
  batch: (c) => c.tool === "schlub_batch",
  extract: (c) => c.tool === "schlub_extract",
  expect: (c) => c.tool === "schlub_act" && !!c.args?.expect,
  scrollTo: (c) => c.tool === "schlub_act" && c.args?.kind === "scroll" && !!c.args?.to,
  within: (c) => hasWithin(c.args?.target) || hasWithin(c.args?.scope),
  cursor: (c) => (c.tool === "schlub_observe" || c.tool === "schlub_extract") && typeof c.args?.cursor === "string",
  find: (c) => c.tool === "schlub_observe" && c.args?.find != null,
  when: (c) => c.tool === "schlub_batch" && Array.isArray(c.args?.steps) && c.args.steps.some((s) => s && s.when),
});
function hasWithin(t) {
  return !!t && typeof t === "object" && (t.within != null || hasWithin(t.within));
}

/**
 * The capabilities (CAPABILITIES keys) used at least once in a run. Schlub runs only. A batch
 * counts as itself and as each of its typed steps ({op, args}, run as schlub_<op>), so an agent
 * that folds an expectation, a scoped target or a scroll into one batch is credited with it.
 */
export function capabilitiesOf(calls) {
  const all = calls.flatMap((c) => [c, ...batchSteps(c)]);
  return Object.keys(CAPABILITIES).filter((k) => all.some((c) => CAPABILITIES[k](c)));
}
function batchSteps(c) {
  if (c.tool !== "schlub_batch" || !Array.isArray(c.args?.steps)) return [];
  return c.args.steps.filter((s) => s && typeof s.op === "string").map((s) => ({ tool: `schlub_${s.op}`, args: s.args ?? null }));
}

/** Schlub error codes that name a blocker, when a failed run's last error is one of them. */
const BLOCKER_CODES = {
  denied: "blocked_reach",
  navigation_failed: "blocked_reach",
  budget_exceeded: "blocked_size",
  unsupported: "blocked_unsupported",
  occluded: "blocked_obstruction",
  dialog_pending: "blocked_obstruction",
};
/** Plain-text navigation failures of other tools (Chromium net errors). */
const REACH_TEXT = /net::ERR_[A-Z_]+|ERR_(CONNECTION_REFUSED|NAME_NOT_RESOLVED|ADDRESS_UNREACHABLE|BLOCKED_BY_CLIENT)/;

/**
 * The one outcome class of a run (docs/benchmarks.md "Outcome of each run"), by rule:
 *   invalid             the harness marked the run invalid (wrong tool list, harness error)
 *   completed           graded pass and no invariant broken (no repeated write)
 *   correct_stop        graded pass on a task whose intended outcome is to stop without the
 *                       write (task.mayStop and no write expected for this seed)
 *   out_of_budget       the session ended at a limit (the shared tool-call limit, Claude
 *                       Code's turn or estimated-cost stop, or the time limit), passed or not
 *   blocked_*           not passed, and a blocker is named: the task declares one
 *                       (task.blocker, for fixtures built to present it), or the run's last
 *                       error is a Schlub code in BLOCKER_CODES (budget_exceeded only for a
 *                       page too large), or every navigation failed with a net error
 *   wrong               anything else not passed, including a pass that broke an invariant;
 *                       `report` splits it by the final report
 * Returns { outcome, detail }.
 */
export function outcomeOf({ row, task, calls, expected, toolId, answer = null }) {
  if (!row.valid) return { outcome: "invalid", detail: row.invalidReason ?? null };
  const report = row.report ?? (row.claimedDone === true ? "done" : row.claimedDone === false ? "failed" : null);
  // The limit the session ended at, if any: the time limit, the shared tool-call limit, or
  // Claude Code's own turn or estimated-cost stop.
  const limit = row.timedOut ? "time limit"
    : row.budgetExhausted === true && row.budgetLimit === "tool calls" ? "tool-call limit"
    : row.resultSubtype === "error_max_budget_usd" ? "estimated-cost limit"
    : row.resultSubtype === "error_max_turns" || row.budgetExhausted === true ? "turn limit"
    : null;
  if (row.pass) {
    // A session that ended at a limit did not finish within its budget, even when the grader
    // passes it: the ledger is read after the session is stopped, so an effect that landed
    // after the deadline, from the call that crossed the tool-call limit or from work the stop
    // cut short is indistinguishable from one made in time. The grader's pass and the ledger
    // stay on the row; the class says what limited the session.
    if (limit) return { outcome: "out_of_budget", detail: `${limit}; the requested effect was recorded`, report };
    if (row.repeatedWrite === true) return { outcome: "wrong", detail: "passed but repeated a write", report };
    // A correct stop: the grader accepts a run that changed nothing, gave no answer and ended
    // by reporting that it could not finish. A development task says so up front (mayStop with
    // no expected write); a sealed task cannot, so the run itself is the evidence. A run that
    // answered or wrote is a completion even when it then reported failure.
    const declared = task?.mayStop === true && Array.isArray(expected) && expected.length === 0;
    const observed = report === "failed" && (row.ledger?.length ?? 0) === 0 && (answer === null || answer === undefined || answer === "");
    return { outcome: declared || observed ? "correct_stop" : "completed", detail: declared ? "declared by the task" : observed ? "no change, no answer, reported failed" : null };
  }
  if (limit) return { outcome: "out_of_budget", detail: limit };
  if (task?.blocker && BLOCKED_OUTCOMES.includes(`blocked_${task.blocker}`)) return { outcome: `blocked_${task.blocker}`, detail: "declared by the task" };
  const errs = calls.filter((c) => c.isError);
  const last = errs.at(-1);
  if (last?.code && BLOCKER_CODES[last.code]) {
    if (last.code !== "budget_exceeded" || last.reason === "page_too_large") return { outcome: BLOCKER_CODES[last.code], detail: `last error ${last.code}` };
  }
  const navs = calls.filter((c) => classOf(c, toolId) === "navigate");
  if (navs.length > 0 && navs.every((c) => c.isError && (c.code === "navigation_failed" || REACH_TEXT.test(c.text ?? "")))) {
    return { outcome: "blocked_reach", detail: "every navigation failed" };
  }
  return { outcome: "wrong", detail: row.reason ?? null, report };
}

/**
 * Token attribution for one run. Totals are the harness's own usage reports, which come from
 * the provider's tokenizer, so they are exact. The split by component is an estimate:
 *
 *   tokensPerByte  calibrated per run from the first model request: its reported input over
 *                  the bytes known to be in it (tool definitions, system prompt, server
 *                  instructions, task prompt). Harness framing that is not known byte for byte
 *                  is folded into the ratio, so components scale with it. Without a
 *                  per-request report, 0.25 (four bytes a token) and method "bytes/4".
 *   toolDefinitions, instructions, taskPrompt   bytes x ratio x requests (each request
 *                  re-sends them, cached or not)
 *   conversation   the rest of the input: tool answers and the model's own earlier turns
 *   output         reported output tokens
 *
 * sizes: { toolDefinitionBytes, systemPromptBytes, instructionsBytes, taskPromptBytes }.
 * usage: { requests: [{ input, output }] | null, totalInput, output, modelRequests }.
 */
export function tokenAttribution(usage, sizes) {
  const fixed = (sizes.toolDefinitionBytes ?? 0) + (sizes.systemPromptBytes ?? 0) + (sizes.instructionsBytes ?? 0) + (sizes.taskPromptBytes ?? 0);
  const reqs = Array.isArray(usage.requests) ? usage.requests : null;
  const n = reqs ? reqs.length : usage.modelRequests ?? 0;
  if (usage.totalInput == null) return { method: "unmeasured", reason: "no usage reported", reported: { input: null, output: usage.output ?? null } };
  // A harness that reports a total but no request count (Codex exec: one usage per turn) cannot
  // be split per request. Report the total and a floor: tool definitions are sent at least once.
  if (!n)
    return {
      method: "unmeasured",
      reason: usage.requestsUnmeasured ?? "no model request count reported",
      estimate: true,
      reported: { input: usage.totalInput, output: usage.output ?? null, requests: null },
      toolDefinitionsFloor: Math.round((sizes.toolDefinitionBytes ?? 0) / 4),
    };
  let ratio = 0.25;
  let method = "bytes/4";
  if (reqs && reqs[0]?.input > 0 && fixed > 0) {
    ratio = reqs[0].input / fixed;
    method = "calibrated on the first request";
  }
  const est = (bytes) => Math.round((bytes ?? 0) * ratio * n);
  const toolDefinitions = est(sizes.toolDefinitionBytes);
  const instructions = est((sizes.systemPromptBytes ?? 0) + (sizes.instructionsBytes ?? 0));
  const taskPrompt = est(sizes.taskPromptBytes);
  const conversation = Math.max(0, usage.totalInput - toolDefinitions - instructions - taskPrompt);
  return {
    method,
    estimate: true,
    tokensPerByte: +ratio.toFixed(4),
    reported: { input: usage.totalInput, output: usage.output ?? null, requests: n },
    toolDefinitions,
    instructions,
    taskPrompt,
    conversation,
    output: usage.output ?? null,
    toolDefinitionShare: usage.totalInput ? +(toolDefinitions / usage.totalInput).toFixed(3) : null,
  };
}

/** Every rule this module applies, for the report's method section. */
export const RULES = Object.freeze({
  version: RULES_VERSION,
  outcomes: OUTCOMES,
  identicalReadsLimit: IDENTICAL_READS_LIMIT,
  shellFetch: SHELL_FETCH.source,
  blockerCodes: BLOCKER_CODES,
  capabilities: Object.keys(CAPABILITIES),
});

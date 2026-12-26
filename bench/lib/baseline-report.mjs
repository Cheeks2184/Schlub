#!/usr/bin/env node
// Cross-arm baseline report for S13 (test-only, never shipped).
//
// Combines several agent job directories, one per model arm (for example A-haiku, B-opus,
// C-luna), into one report: baseline-report.md for reading and baseline-report.json with the
// data of every table. Each job is read from its manifest.json, runs.jsonl and transcripts/.
// Nothing is written into a job.
//
// Usage: node bench/lib/baseline-report.mjs --out DIR JOBDIR [JOBDIR ...]
//
// The report refuses (exit 1, one message, nothing written) rather than compare what cannot be
// compared: a job without runs.jsonl or manifest.json; jobs whose repo commit, Schlub binary or
// fixture binary differ; rows of two rules versions (lib/replacement.mjs RULES_VERSION); a run ID
// that appears twice; a job whose rows are of more than one arm. Exit 2 is a usage error.
//
// Outputs name a job by its basename only and carry no path, credential, account identifier or
// page text beyond a failed session's own grader reason and Schlub's own error messages (scrub()
// and clip() below).
//
// Sections, in report order:
//   1 Replacement tables: lib/replacement-report.mjs summarizeReplacement and replacementMarkdown
//     over every row of every job. Their tables are not reimplemented here.
//   2 Model gap by tool: per suite (row.suite), tool and arm, success and per-success figures, each
//     as a multiple of the reference arm (the best success rate on that tool within that suite).
//     The row labelled all pools every suite.
//   3 Excess calls over the scripted optimum: per suite, successful valid sessions of measured
//     tasks, against the number of calls the Schlub controller script makes for the task
//     (scriptedOptimum). Tasks whose script path depends on page data are unmeasured and excluded.
//   4 Errors and their cost: every Schlub reply with ok:false, read from the transcripts, with the
//     call that followed it and up to two example messages per code and phase; the invalid requests
//     by the field they name (or the start of their message); and the failed calls of the other
//     tools, per arm and tool.
//   5 Where time goes: wall time, model time (apiMs, Claude Code only), non-model time and Schlub
//     reply time, per arm and tool, with the sessions whose model time exceeds their wall time.
//   6 Resources: CPU, peak memory and leftover processes, per arm and tool.
//   7 Discovery (Schlub): for each capability, the sessions whose optimum uses it and that used it,
//     and the sessions that used it although the optimum does not.
//   8 Failures: every valid session that is not a verified success, and every invalid session.
//   9 Stale references: every stale_ref reply by phase and arm, with the kind of the previous Schlub
//     call and the number of calls between the observation that issued the ref and its use.
//  10 Unconfirmed results: every outcome_unknown reply by arm, task and the condition it waited
//     for, with the expectation's own wait (detail.waitedMs; replies without it are counted as
//     unmeasured, never filled from the call's duration) beside the whole call's time, split into silent tasks (the page shows no result; the
//     task has a -visible variant in tasks.mjs) and tasks whose page shows one.
//  11 Final reports by page feedback: per arm and tool, the successful sessions' final reports on
//     silent tasks and on the others. The development prompt allows only `done` or `failed`, so
//     an action Schlub reports as sent but unconfirmed can only be reported as one of the two.
//
// Transcript reading: Claude Code stream-json and `codex exec --json` are read here with their own
// small walkers, because the outcome rules need what the shared readers drop (a Schlub reply's
// phase, elapsedMs, error message, invalid-request field and refs, and each call's arguments). The
// Codex walker follows parseCodex (agent/harnesses.mjs) for which items are calls and in what
// order; code cells are not calls and are counted by the rows (codeCells).

import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { basename, join, resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { bareToolName } from "./calls.mjs";
import { CAPABILITIES, RULES_VERSION, SUCCESS_OUTCOMES } from "./replacement.mjs";
import { SELECTION_TARGET, armOf, replacementMarkdown, summarizeReplacement } from "./replacement-report.mjs";
import { taskById } from "../tasks.mjs";
import { runTask } from "../controller/drivers/schlub.mjs";

/** A refusal or usage error: its message is the whole report to the user. */
export class BaselineError extends Error {
  constructor(message, exitCode = 1) {
    super(message);
    this.exitCode = exitCode;
  }
}

/** Tool labels as the agent runner names them (agent/run.mjs TOOLS). */
export const TOOL_LABELS = Object.freeze({
  schlub: "Schlub (MCP)",
  playwright: "Playwright MCP",
  "chrome-devtools": "Chrome DevTools MCP",
  "agent-browser": "agent-browser (CLI via Bash)",
});

/** Schlub's read calls: the call a model makes after an error to see what happened. */
const READ_TOOLS = new Set(["schlub_observe", "schlub_extract"]);
/** Schlub's write calls and its navigation call, for Section 9's "previous call" category. */
const WRITE_TOOLS = new Set(["schlub_act", "schlub_batch"]);
const NAVIGATE_TOOLS = new Set(["schlub_navigate"]);
/** A failed call that took this long or longer is a deadline wait (Schlub's own waits run to about 10 s). */
export const DEADLINE_MS = 9000;
/** Scripts whose path depends on what the page returns; their optimum is not measured. */
export const DATA_DEPENDENT_SCRIPTS = Object.freeze(new Set(["T2", "T5", "L3", "L4"]));
/** Codex item types that are tool calls (agent/harnesses.mjs CODEX_CALL_ITEMS). */
const CODEX_CALL_ITEMS = new Set(["mcp_tool_call", "command_execution", "web_search", "file_change"]);
/** Longest reason or detail text a report row shows. */
const TEXT_CHARS = 160;
/** Section 4 shows at most this many distinct messages per error group, each cut to this length. */
const EXAMPLES_PER_GROUP = 2;
const EXAMPLE_CHARS = 140;
/** An invalid request with no field in its detail is named by the first characters of its message. */
const INVALID_KEY_CHARS = 60;
/**
 * The keys an invalid_request's detail may give its field path under, in order. None were observed
 * in the S13 baseline (Schlub's invalid_request replies carry detail: null); the check is kept so a
 * detail that names a field is grouped by it rather than by its message.
 */
const DETAIL_FIELDS = Object.freeze(["field", "path", "pointer", "param"]);

const isNum = (x) => typeof x === "number" && Number.isFinite(x);
const isSchlub = (tool) => typeof tool === "string" && tool.startsWith("schlub_");
const suiteOf = (row) => row.suite ?? "unlabelled";
const parseJson = (text) => {
  try {
    return JSON.parse(text);
  } catch {
    return null;
  }
};

// ---------------------------------------------------------------------------------------------
// Reading jobs
// ---------------------------------------------------------------------------------------------

/**
 * Read one job directory: its manifest and its rows. The directory is named by its basename in
 * every message and output; the full path stays in memory to find transcripts.
 */
export function loadJob(dir) {
  const full = resolve(dir);
  const name = basename(full);
  if (!existsSync(join(full, "runs.jsonl"))) throw new BaselineError(`job ${name} has no runs.jsonl`);
  if (!existsSync(join(full, "manifest.json"))) throw new BaselineError(`job ${name} has no manifest.json`);
  let manifest;
  try {
    manifest = JSON.parse(readFileSync(join(full, "manifest.json"), "utf8"));
  } catch {
    throw new BaselineError(`job ${name}: manifest.json does not parse`);
  }
  // A job still running may be part way through appending its last row. An unterminated last
  // line that does not parse is left out (and the report says so); any other bad line refuses.
  const text = readFileSync(join(full, "runs.jsonl"), "utf8");
  const lines = text.split("\n");
  const unfinishedLastLine = !text.endsWith("\n") && lines.length > 0 && lines[lines.length - 1].trim() !== "";
  const rows = [];
  let skippedPartialLine = false;
  lines.forEach((line, i) => {
    if (!line.trim()) return;
    const row = parseJson(line);
    if (row && typeof row === "object") {
      rows.push(row);
      return;
    }
    if (unfinishedLastLine && i === lines.length - 1) {
      skippedPartialLine = true;
      return;
    }
    throw new BaselineError(`job ${name}: runs.jsonl line ${i + 1} does not parse`);
  });
  return { name, dir: full, manifest, rows, skippedPartialLine };
}

/** The arm a job's manifest names, in the same form as armOf(row). */
export const jobArm = (job) => `${job.manifest.harness ?? "claude-code"} · ${job.manifest.model ?? "?"}`;

/** Refuse when one value is not shared by every job (a missing value counts as a difference). */
function refuseIfDiffers(label, entries) {
  const distinct = new Set(entries.map((e) => e.value));
  if (distinct.size === 1 && !distinct.has(null)) return;
  const detail = entries.map((e) => `${e.job} ${e.value ?? "none"}`).join("; ");
  throw new BaselineError(`the jobs do not share one ${label} (${detail}); they cannot be compared in one report`);
}

/** Check that the jobs can be reported together. Throws BaselineError on the first problem. */
export function checkJobs(jobs) {
  if (!jobs.length) throw new BaselineError("give at least one job directory", 2);
  const names = jobs.map((j) => j.name);
  const twice = names.find((n, i) => names.indexOf(n) !== i);
  if (twice) throw new BaselineError(`job ${twice} is given twice`);
  refuseIfDiffers("repo commit", jobs.map((j) => ({ job: j.name, value: j.manifest.repo?.commit ?? null })));
  refuseIfDiffers("Schlub binary (SHA-256)", jobs.map((j) => ({ job: j.name, value: j.manifest.binaries?.schlub?.sha256 ?? null })));
  refuseIfDiffers("fixture binary (SHA-256)", jobs.map((j) => ({ job: j.name, value: j.manifest.binaries?.fixture?.sha256 ?? null })));
  const versions = new Set(jobs.flatMap((j) => j.rows.map((r) => r.rulesVersion ?? null)));
  if (versions.size > 1) {
    throw new BaselineError(`the rows mix rules versions (${[...versions].map((v) => v ?? "none").join(", ")}); rerun the jobs on one version`);
  }
  const runs = new Map();
  for (const job of jobs) {
    for (const row of job.rows) {
      if (typeof row.runId !== "string") continue;
      if (runs.has(row.runId)) throw new BaselineError(`run ID ${row.runId} appears in job ${runs.get(row.runId)} and job ${job.name}`);
      runs.set(row.runId, job.name);
    }
  }
  for (const job of jobs) {
    const arms = new Set(job.rows.map(armOf));
    if (arms.size > 1) throw new BaselineError(`job ${job.name} has rows of ${arms.size} arms; one job holds one arm`);
  }
}

// ---------------------------------------------------------------------------------------------
// Scripted optimum
// ---------------------------------------------------------------------------------------------

/**
 * The scripted optimum of a task: the number of tool calls its Schlub controller script makes
 * when every call answers with a plain success (the stub of replacement.test.mjs). The script is
 * the same for every tool, so the figure is the task's, not a tool's. Unmeasured when the task
 * is not one of the bench's, when its script path depends on page data (DATA_DEPENDENT_SCRIPTS),
 * or when the script does not run to its end under the stub.
 */
export async function scriptedOptimum(taskId) {
  let task;
  try {
    task = taskById(taskId);
  } catch {
    return { measured: false, scriptId: null, reason: "not a task of the bench's suites" };
  }
  const scriptId = task.scriptId ?? task.id;
  if (DATA_DEPENDENT_SCRIPTS.has(scriptId)) {
    return { measured: false, scriptId, reason: "the script's path depends on what the page returns" };
  }
  const called = [];
  const rec = {
    mcp: async (_client, name) => {
      called.push(name);
      return { ok: true, text: JSON.stringify({ v: 1, ok: true, effect: "none", data: {} }) };
    },
    retry: () => {},
  };
  try {
    await runTask({ client: null, rec, task, seed: (task.seeds ?? [1])[0], url: "http://127.0.0.1:9/" });
  } catch (e) {
    return { measured: false, scriptId, reason: `the script did not run to its end under the stub: ${String(e.message ?? e).slice(0, 80)}` };
  }
  return { measured: true, scriptId, calls: called.length, reason: null };
}

// ---------------------------------------------------------------------------------------------
// Transcripts
// ---------------------------------------------------------------------------------------------

/** The transcript file of a row, named as agent/run.mjs names it (Codex runs carry a `codex-` prefix). */
export function transcriptPath(job, row) {
  const prefix = row.harness && row.harness !== "claude-code" ? `${row.harness}-` : "";
  return join(job.dir, "transcripts", `${prefix}${row.tool}-${row.task}-s${row.seed}.jsonl`);
}

/** Every string under a `ref` key at any depth: the refs a reply issues, or a call names. */
function refsDeep(v, out = []) {
  if (Array.isArray(v)) {
    for (const x of v) refsDeep(x, out);
  } else if (v && typeof v === "object") {
    for (const [k, x] of Object.entries(v)) {
      if (k === "ref" && typeof x === "string") out.push(x);
      else refsDeep(x, out);
    }
  }
  return out;
}

/** The field an invalid_request's detail names, if any (DETAIL_FIELDS); null otherwise. */
function detailField(detail) {
  if (!detail || typeof detail !== "object") return null;
  for (const k of DETAIL_FIELDS) if (typeof detail[k] === "string" && detail[k]) return detail[k];
  return null;
}

/**
 * A tool result's Schlub envelope, from its text: ok, the error code, phase, message and detail
 * field, elapsedMs, and (for a successful reply) every ref it carries. Null for any other text (a
 * browser tool's plain-text reply).
 */
export function replyOf(text) {
  const v = parseJson(text);
  if (!v || typeof v !== "object" || typeof v.ok !== "boolean") return null;
  return {
    ok: v.ok,
    code: !v.ok && typeof v.error?.code === "string" ? v.error.code : null,
    phase: !v.ok && typeof v.error?.phase === "string" ? v.error.phase : null,
    elapsedMs: isNum(v.elapsedMs) ? v.elapsedMs : null,
    message: !v.ok && typeof v.error?.message === "string" ? v.error.message : null,
    field: !v.ok ? detailField(v.error?.detail) : null,
    // The condition an outcome_unknown waited for (changedSince, hidden, textEquals, ...).
    condition: !v.ok && typeof v.error?.detail?.condition === "string" ? v.error.detail.condition : null,
    // How long the expectation itself was waited for (the predicate layer's detail.waitedMs). The
    // reply's elapsedMs also covers resolving and dispatching the target, so it overstates the wait.
    waitedMs: !v.ok && isNum(v.error?.detail?.waitedMs) ? v.error.detail.waitedMs : null,
    refs: v.ok ? refsDeep(v) : [],
  };
}

/** The text of a tool_result: a string, or the text items of a content array. */
function resultText(content) {
  if (typeof content === "string") return content;
  if (!Array.isArray(content)) return "";
  return content.filter((c) => c && c.type === "text" && typeof c.text === "string").map((c) => c.text).join("");
}

/**
 * Claude Code stream-json: every tool_use in call order, with its result and arguments. `tool` is
 * the name the model saw without the MCP prefix, and Bash is `shell` (as in calls.mjs). `isError`
 * is the result's is_error flag or a Schlub envelope with ok:false; null while the call has no
 * result. `args` is the call's input, read for a stale ref's name only.
 */
export function claudeCalls(lines) {
  const calls = [];
  const byId = new Map();
  for (const line of lines) {
    const d = parseJson(line);
    if (!d) continue;
    if (d.type === "assistant" && Array.isArray(d.message?.content)) {
      for (const c of d.message.content) {
        if (c.type !== "tool_use") continue;
        const tool = c.name === "Bash" ? "shell" : bareToolName(c.name);
        const call = { tool, kind: tool === "shell" ? "shell" : "tool", isError: null, reply: null, args: c.input ?? null };
        calls.push(call);
        if (typeof c.id === "string") byId.set(c.id, call);
      }
    }
    if (d.type === "user" && Array.isArray(d.message?.content)) {
      for (const c of d.message.content) {
        if (c.type !== "tool_result") continue;
        const call = byId.get(c.tool_use_id);
        if (!call) continue;
        const reply = replyOf(resultText(c.content));
        call.reply = reply;
        call.isError = c.is_error === true || reply?.ok === false;
      }
    }
  }
  return calls;
}

/** The identity of a Codex item as a call: its tool name and kind (parseCodex's naming). */
function codexIdentity(it) {
  if (it.type === "mcp_tool_call") return { tool: it.server === "browser" ? it.tool : `${it.server}.${it.tool}`, kind: "mcp" };
  if (it.type === "command_execution") return { tool: "shell", kind: "shell" };
  return { tool: it.type, kind: "other" };
}

/** A completed Codex item's result: its failure flag and, for an MCP call, its Schlub reply. */
function codexOutcome(it) {
  if (it.type === "mcp_tool_call") {
    const content = Array.isArray(it.result?.content) ? it.result.content : [];
    const reply = replyOf(content.filter((c) => c && c.type === "text" && typeof c.text === "string").map((c) => c.text).join(""));
    const isError = it.status === "failed" || !!it.error || it.result?.is_error === true || it.result?.isError === true || reply?.ok === false;
    return { isError, reply };
  }
  if (it.type === "command_execution") return { isError: it.status === "failed" || (isNum(it.exit_code) && it.exit_code !== 0), reply: null };
  return { isError: it.status === "failed", reply: null };
}

/**
 * `codex exec --json`: the tool calls in start order, as parseCodex orders them. A call that
 * started and never completed keeps isError null. A completed item is counted once, by its ID.
 * `args` is the item's arguments (an MCP call's), read for a stale ref's name only.
 */
export function codexCalls(lines) {
  const calls = [];
  const seen = new Set();
  const open = new Map();
  for (const line of lines) {
    const d = parseJson(line);
    if (!d) continue;
    const it = d.item;
    if (d.type === "item.started" && it && CODEX_CALL_ITEMS.has(it.type) && it.id && !seen.has(it.id) && !open.has(it.id)) {
      open.set(it.id, calls.length);
      calls.push({ ...codexIdentity(it), args: it.arguments ?? null, isError: null, reply: null });
      continue;
    }
    if (d.type !== "item.completed" || !it) continue;
    if (it.id && seen.has(it.id)) continue;
    if (it.id) seen.add(it.id);
    const slot = it.id && open.has(it.id) ? open.get(it.id) : null;
    if (slot !== null) open.delete(it.id);
    if (!CODEX_CALL_ITEMS.has(it.type)) continue;
    // The arguments are the ones the call started with; a completed item may repeat them empty.
    const prior = slot !== null ? calls[slot] : null;
    const call = { ...codexIdentity(it), ...codexOutcome(it), args: prior?.args ?? it.arguments ?? null };
    if (slot === null) calls.push(call);
    else calls[slot] = call;
  }
  return calls;
}

/** The calls of one transcript, or null when the file is missing. */
export function readCalls(path, harness) {
  if (!existsSync(path)) return null;
  const lines = readFileSync(path, "utf8").split("\n");
  return harness === "codex" ? codexCalls(lines) : claudeCalls(lines);
}

/** The nearest call before index i that is a Schlub call, or null. Other tools are skipped. */
function previousSchlub(calls, i) {
  for (let j = i - 1; j >= 0; j--) if (isSchlub(calls[j].tool)) return calls[j];
  return null;
}

/** Section 9's category of the previous Schlub call: write, navigation, other, or none. */
function categoryOf(call) {
  if (!call) return "none";
  if (WRITE_TOOLS.has(call.tool)) return "write";
  if (NAVIGATE_TOOLS.has(call.tool)) return "navigation";
  return "other";
}

/**
 * For a failed call that reports a stale ref: the number of tool calls strictly between the
 * latest earlier successful reply that carries the ref (the call that issued it) and this call.
 * The ref is the one the error message names ("Ref eN ..."), else the first `ref` in the call's
 * arguments. Null when no ref is found or no earlier successful reply carries it.
 */
function callsSinceIssue(calls, i) {
  const failed = calls[i];
  const named = /\bRef (e\d+)\b/.exec(failed.reply?.message ?? "");
  const ref = named ? named[1] : refsDeep(failed.args)[0] ?? null;
  if (!ref) return null;
  for (let j = i - 1; j >= 0; j--) {
    const r = calls[j].reply;
    if (r?.ok === true && r.refs.includes(ref)) return i - j - 1;
  }
  return null;
}

/**
 * What one session's calls say. `errors` lists every Schlub reply with ok:false, with the call
 * after it: `after` is "read" (schlub_observe or schlub_extract), "retry" (the same tool), "other"
 * or "ended". Each error also carries its message, the invalid-request field it names, the previous
 * Schlub call's category (Section 9) and, for a stale ref, the calls since the ref was issued.
 * `failed` counts the failed calls the report shows for the other tools: every tool result marked
 * is_error on Claude Code (its shell calls included, as agent-browser's are the only browser path
 * of that arm), and every failed MCP call on Codex.
 */
export function sessionFacts(calls, row) {
  const replies = calls.filter((c) => isSchlub(c.tool) && c.reply).map((c) => c.reply);
  const errors = [];
  calls.forEach((c, i) => {
    if (!isSchlub(c.tool) || c.reply?.ok !== false) return;
    const next = calls[i + 1] ?? null;
    const previous = previousSchlub(calls, i);
    errors.push({
      tool: c.tool,
      code: c.reply.code ?? "unknown",
      phase: c.reply.phase ?? "unknown",
      elapsedMs: c.reply.elapsedMs,
      message: c.reply.message,
      field: c.reply.field,
      condition: c.reply.condition ?? null,
      waitedMs: c.reply.waitedMs ?? null,
      nextTool: next?.tool ?? null,
      after: !next ? "ended" : READ_TOOLS.has(next.tool) ? "read" : next.tool === c.tool ? "retry" : "other",
      previousTool: previous?.tool ?? null,
      previous: categoryOf(previous),
      callsBetween: c.reply.code === "stale_ref" ? callsSinceIssue(calls, i) : null,
    });
  });
  const countable = (c) => (row.harness === "codex" ? c.kind === "mcp" : true);
  return {
    calls: calls.length,
    replies: replies.length,
    replyMs: replies.reduce((s, r) => s + (isNum(r.elapsedMs) ? r.elapsedMs : 0), 0),
    errors,
    unreadableErrors: calls.filter((c) => isSchlub(c.tool) && c.isError === true && !c.reply).length,
    failed: calls.filter((c) => c.isError === true && countable(c)).length,
  };
}

// ---------------------------------------------------------------------------------------------
// Scrubbing and text
// ---------------------------------------------------------------------------------------------

/**
 * Remove what the outputs must not carry: home and temp paths, e-mail addresses, and token-shaped
 * strings. Any other "@" is replaced too, so the outputs contain none.
 */
export function scrub(text) {
  return String(text ?? "")
    .replace(/\/home\/[^\s"'`<>|)\]]*/g, "<home path>")
    .replace(/\/tmp\/[^\s"'`<>|)\]]*/g, "<temp path>")
    .replace(/[\w.+-]+@[\w-]+(?:\.[\w-]+)+/g, "<email>")
    .replace(/(?:sk|ghp|xox[bp])[-_][A-Za-z0-9_-]{8,}/g, "<redacted>")
    .replace(/eyJ[A-Za-z0-9_-]{10,}\.[A-Za-z0-9_-]+\.[A-Za-z0-9_-]+/g, "<redacted>")
    .replace(/@/g, "(at)");
}

/** A single-line text of at most `limit` characters (TEXT_CHARS by default), scrubbed. */
export function clip(text, limit = TEXT_CHARS) {
  const t = scrub(text).replace(/\s+/g, " ").trim();
  return t.length > limit ? `${t.slice(0, limit - 1)}…` : t;
}

/** Deep copy of a JSON value with every string scrubbed. */
function scrubDeep(v) {
  if (typeof v === "string") return scrub(v);
  if (Array.isArray(v)) return v.map(scrubDeep);
  if (v && typeof v === "object") return Object.fromEntries(Object.entries(v).map(([k, x]) => [k, scrubDeep(x)]));
  return v;
}

const num = (x, d = 0) => (isNum(x) ? x.toLocaleString("en-US", { minimumFractionDigits: d, maximumFractionDigits: d }) : "—");
const pct = (x) => (isNum(x) ? `${(x * 100).toFixed(1)}%` : "—");
const sec = (ms, d = 1) => (isNum(ms) ? num(ms / 1000, d) : "—");
const mean = (xs) => {
  const v = xs.filter(isNum);
  return v.length ? v.reduce((s, x) => s + x, 0) / v.length : null;
};
const sumOf = (xs) => {
  const v = xs.filter(isNum);
  return v.length ? v.reduce((s, x) => s + x, 0) : null;
};
/** A figure with its lower-bound mark ("≥") and, optionally, its multiple of the reference arm. */
function figure(value, partial, text, ratio = null) {
  if (value === null || value === undefined) return "—";
  return `${partial ? "≥ " : ""}${text}${ratio === null ? "" : ` (×${ratio.toFixed(2)})`}`;
}
const ratioOf = (value, ref) => (isNum(value) && isNum(ref) && ref > 0 ? value / ref : null);

/** A Markdown table. `align` gives one letter per column: l (text) or r (numbers). */
function mdTable(headers, rows, align) {
  // A column without an alignment letter (or the reverse) would render as a broken table.
  if (align.length !== headers.length || rows.some((r) => r.length !== headers.length)) {
    throw new Error(`report table has ${headers.length} headers, ${align.length} alignments and ${rows.find((r) => r.length !== headers.length)?.length ?? headers.length} cells`);
  }
  const esc = (x) => String(x ?? "—").replace(/\|/g, "\\|").replace(/\r?\n/g, " ");
  const rule = [...align].map((a) => (a === "r" ? "---:" : "---"));
  return [`| ${headers.join(" | ")} |`, `| ${rule.join(" | ")} |`, ...rows.map((r) => `| ${r.map(esc).join(" | ")} |`)];
}

/** The final report of a session, as the grader and the transcript give it. */
export function finalReport(row) {
  if (row.outcomeReport) return row.outcomeReport;
  if (row.report) return row.report;
  if (row.claimedDone === true) return "done";
  if (row.claimedDone === false) return "not done";
  return "none";
}

// ---------------------------------------------------------------------------------------------
// Sessions
// ---------------------------------------------------------------------------------------------

/** Every row of every job, with its arm, suite, validity, success and transcript facts (null when missing). */
export function collectSessions(jobs) {
  const out = [];
  for (const job of jobs) {
    for (const row of job.rows) {
      const calls = readCalls(transcriptPath(job, row), row.harness);
      out.push({
        id: out.length,
        job: job.name,
        arm: armOf(row),
        tool: row.tool,
        task: row.task,
        seed: row.seed,
        suite: suiteOf(row),
        row,
        valid: row.valid === true,
        success: row.valid === true && SUCCESS_OUTCOMES.includes(row.outcome),
        facts: calls ? sessionFacts(calls, row) : null,
      });
    }
  }
  return out;
}

// ---------------------------------------------------------------------------------------------
// Sections
// ---------------------------------------------------------------------------------------------

/** Section 1: the replacement tables, from lib/replacement-report.mjs, with headings demoted. */
function section1(s, rows) {
  const suites = {};
  for (const r of rows) suites[suiteOf(r)] = (suites[suiteOf(r)] ?? 0) + 1;
  const embedded = replacementMarkdown(s, { title: "Replacement benchmark" })
    .split("\n")
    .slice(2)
    .join("\n")
    .replace(/^## \d\. /gm, "### ")
    .replace(/^## /gm, "### ");
  const md = [
    "## 1. Replacement tables",
    "",
    `Every row of every job, through lib/replacement-report.mjs. Rows by suite: ${Object.entries(suites).map(([k, v]) => `${k} ${v}`).join(", ") || "none"}. These tables pool every suite the jobs hold, although tasks.mjs keeps headline totals to the headline suite: read the suite counts before quoting a figure from them. Sections 2 and 3 split the figures by suite.`,
    "",
    embedded.trim(),
  ];
  return { data: { rulesVersion: s.rules.version, rowsBySuite: suites, replacement: s }, md };
}

/**
 * Section 2: per suite, tool and arm, the success and per-success figures, with the reference
 * arm's multiple. `scopes` holds one entry per suite and a last one, "all", that pools every suite;
 * each scope carries its replacement summary (`s`) and its sessions.
 */
function section2(scopes, tools, arms) {
  const data = {};
  const rows = [];
  for (const scope of scopes) {
    data[scope.suite] = {};
    for (const tool of tools) {
      const entries = [];
      for (const arm of arms) {
        const g = scope.s.groups.find((x) => x.arm === arm && x.tool === tool);
        if (!g) continue;
        const valid = scope.sessions.filter((x) => x.arm === arm && x.tool === tool && x.valid);
        const codex = valid.some((x) => isNum(x.row.codeCells));
        const cells = sumOf(valid.map((x) => x.row.codeCells));
        const cellsMissing = valid.filter((x) => !isNum(x.row.codeCells)).length;
        entries.push({
          arm,
          valid: g.valid,
          successes: g.successes,
          successRate: g.successRate,
          requestsPerSuccess: g.perSuccess.modelRequests,
          requestsPartial: g.perSuccessMissing.modelRequests > 0,
          codeCellsPerSuccess: codex && cells !== null && g.successes ? +(cells / g.successes).toFixed(2) : null,
          codeCellsPartial: codex && cellsMissing > 0,
          inputTokensPerSuccess: g.perSuccess.totalInputTokens,
          inputPartial: g.perSuccessMissing.totalInputTokens > 0,
          outputTokensPerSuccess: g.perSuccess.outputTokens,
          outputPartial: g.perSuccessMissing.outputTokens > 0,
          wallSecondsPerSuccess: isNum(g.perSuccess.wallMs) ? +(g.perSuccess.wallMs / 1000).toFixed(1) : null,
          wallPartial: g.perSuccessMissing.wallMs > 0,
        });
      }
      if (!entries.length) continue;
      // Reference: the highest success rate; ties go to the lower input tokens per success, then the arm's name.
      const asc = (x) => (isNum(x) ? x : Infinity);
      const ranked = [...entries].sort(
        (a, b) =>
          (b.successRate ?? -1) - (a.successRate ?? -1) ||
          (asc(a.inputTokensPerSuccess) < asc(b.inputTokensPerSuccess) ? -1 : asc(a.inputTokensPerSuccess) > asc(b.inputTokensPerSuccess) ? 1 : 0) ||
          a.arm.localeCompare(b.arm),
      );
      const ref = ranked[0];
      const withRatios = entries.map((e) => ({
        ...e,
        ratios: {
          requests: ratioOf(e.requestsPerSuccess, ref.requestsPerSuccess),
          codeCells: ratioOf(e.codeCellsPerSuccess, ref.codeCellsPerSuccess),
          input: ratioOf(e.inputTokensPerSuccess, ref.inputTokensPerSuccess),
          output: ratioOf(e.outputTokensPerSuccess, ref.outputTokensPerSuccess),
          wall: ratioOf(e.wallSecondsPerSuccess, ref.wallSecondsPerSuccess),
        },
        reference: e.arm === ref.arm,
      }));
      data[scope.suite][tool] = { reference: ref.arm, arms: withRatios };
      for (const e of withRatios) {
        const r = e.ratios;
        rows.push([
          scope.suite,
          TOOL_LABELS[tool] ?? tool,
          e.arm,
          e.reference ? "yes" : "—",
          `${e.successes}/${e.valid}${isNum(e.successRate) ? ` (${pct(e.successRate)})` : ""}`,
          figure(e.requestsPerSuccess, e.requestsPartial, num(e.requestsPerSuccess, 2), r.requests),
          figure(e.codeCellsPerSuccess, e.codeCellsPartial, num(e.codeCellsPerSuccess, 2), r.codeCells),
          figure(e.inputTokensPerSuccess, e.inputPartial, num(e.inputTokensPerSuccess), r.input),
          figure(e.outputTokensPerSuccess, e.outputPartial, num(e.outputTokensPerSuccess), r.output),
          figure(e.wallSecondsPerSuccess, e.wallPartial, num(e.wallSecondsPerSuccess, 1), r.wall),
        ]);
      }
    }
  }
  const md = [
    "## 2. Model gap by tool",
    "",
    "Valid sessions, split by suite (row.suite); the row labelled all pools every suite. Success is a verified completion or correct stop. Per-success figures sum every valid session, failed ones included, over the successes (replacement-report's rule). The multiple in brackets is the arm's figure over the reference arm's, where the reference is the arm with the highest success rate on that tool within that suite (ties: the lower input tokens per success). Requests are Claude Code only; Codex sessions have no request count, so their code cells per success are shown. ≥ marks a figure that has a session without the measure.",
    "",
    ...mdTable(["Suite", "Tool", "Arm", "Reference", "Successes / valid", "Requests per success", "Code cells per success", "Input tokens per success", "Output tokens per success", "Wall seconds per success"], rows, "lllllrrrrr"),
  ];
  return { data, md };
}

/** The optimum table and its unmeasured tasks, for Section 3. */
function optimumTable(optimum, rows) {
  const tasks = [...new Set(rows.map((r) => r.task))].sort();
  return tasks.map((t) => {
    const o = optimum.get(t);
    return { task: t, scriptId: o?.scriptId ?? null, measured: o?.measured === true, calls: o?.measured ? o.calls : null, reason: o?.measured ? null : o?.reason ?? "unknown task" };
  });
}

/** Section 3: calls of successful measured sessions against the scripted optimum, per suite and pooled. */
function section3(sessions, scopes, optimumMap, arms, tools) {
  const measured = (x) => optimumMap.get(x.task)?.measured === true;
  const data = { tasks: optimumTable(optimumMap, sessions.map((x) => x.row)), byArmTool: [], excludedSuccessfulSessions: 0, excludedBySuite: {} };
  data.excludedSuccessfulSessions = sessions.filter((x) => x.success && !measured(x)).length;
  for (const scope of scopes) {
    if (scope.suite !== "all") data.excludedBySuite[scope.suite] = scope.sessions.filter((x) => x.success && !measured(x)).length;
  }
  data.unmeasuredTasks = data.tasks.filter((t) => !t.measured).map((t) => ({ task: t.task, scriptId: t.scriptId, reason: t.reason }));
  const rows = [];
  for (const scope of scopes) {
    for (const arm of arms) {
      for (const tool of tools) {
        const g = scope.sessions.filter((x) => x.arm === arm && x.tool === tool && x.success && measured(x));
        if (!g.length) continue;
        const calls = g.map((x) => x.row.toolCalls);
        const opt = g.map((x) => optimumMap.get(x.task).calls);
        const excess = g.map((x, i) => calls[i] - opt[i]);
        const atOrBelow = g.filter((x, i) => calls[i] <= opt[i] + 1).length;
        const entry = { suite: scope.suite, arm, tool, sessions: g.length, meanCalls: mean(calls), meanOptimum: mean(opt), meanExcess: mean(excess), atOrBelowOptimumPlusOneShare: atOrBelow / g.length };
        data.byArmTool.push(entry);
        rows.push([
          scope.suite,
          arm,
          TOOL_LABELS[tool] ?? tool,
          entry.sessions,
          num(entry.meanCalls, 2),
          num(entry.meanOptimum, 2),
          num(entry.meanExcess, 2),
          pct(entry.atOrBelowOptimumPlusOneShare),
        ]);
      }
    }
  }
  const taskRows = data.tasks.map((t) => [t.task, t.scriptId ?? "—", t.measured ? num(t.calls) : "unmeasured", t.measured ? "—" : clip(t.reason)]);
  const bySuite = Object.entries(data.excludedBySuite).map(([k, v]) => `${k} ${v}`).join(", ");
  const md = [
    "## 3. Excess calls over the scripted optimum",
    "",
    "Successful valid sessions of measured tasks, split by suite; the row labelled all pools every suite. The optimum of a task is the number of tool calls its Schlub controller script makes when every call succeeds; it is a property of the task, so every tool is compared with the same figure. Excess is calls minus optimum. Tasks whose script path depends on page data are unmeasured and excluded, as listed below.",
    "",
    ...mdTable(["Task", "Script", "Optimum (calls)", "Note"], taskRows, "llrl"),
    "",
    ...mdTable(["Suite", "Arm", "Tool", "Successful sessions", "Mean calls", "Mean optimum", "Mean excess", "At or below optimum + 1"], rows, "lllrrrrr"),
    "",
    `Excluded successful sessions (unmeasured tasks): ${data.excludedSuccessfulSessions}${bySuite ? ` (${bySuite})` : ""}.`,
  ];
  return { data, md };
}

/** What an invalid_request names: the field its detail gives, else the start of its message. */
function invalidKey(e) {
  if (e.field) return { kind: "field", text: clip(e.field) };
  return { kind: "message", text: scrub(e.message ?? "").replace(/\s+/g, " ").trim().slice(0, INVALID_KEY_CHARS) || "(no message)" };
}

/** Section 4: Schlub replies with ok:false, by arm, code and phase; invalid requests; other tools' failed calls. */
function section4(sessions, arms, tools) {
  const schlub = sessions.filter((x) => x.row.tool === "schlub");
  const readable = schlub.filter((x) => x.facts);
  const groups = new Map();
  const invalid = new Map();
  for (const x of readable) {
    for (const e of x.facts.errors) {
      const key = `${x.arm}\u0000${e.code}\u0000${e.phase}`;
      if (!groups.has(key)) {
        groups.set(key, { arm: x.arm, code: e.code, phase: e.phase, errors: 0, sessions: new Set(), deadlineWaits: 0, elapsed: [], after: { read: 0, retry: 0, other: 0, ended: 0 }, next: {}, examples: [] });
      }
      const g = groups.get(key);
      g.errors++;
      g.sessions.add(x.id);
      if (isNum(e.elapsedMs) && e.elapsedMs >= DEADLINE_MS) g.deadlineWaits++;
      if (isNum(e.elapsedMs)) g.elapsed.push(e.elapsedMs);
      g.after[e.after]++;
      if (e.nextTool) g.next[e.nextTool] = (g.next[e.nextTool] ?? 0) + 1;
      // Examples: the first distinct messages, as shown (cut to EXAMPLE_CHARS), so no two look alike.
      if (e.message && g.examples.length < EXAMPLES_PER_GROUP) {
        const shown = clip(e.message, EXAMPLE_CHARS);
        if (!g.examples.includes(shown)) g.examples.push(shown);
      }
      if (e.code === "invalid_request") {
        const k = invalidKey(e);
        const ikey = `${x.arm}\u0000${k.kind}\u0000${k.text}`;
        if (!invalid.has(ikey)) invalid.set(ikey, { arm: x.arm, kind: k.kind, text: k.text, errors: 0, sessions: new Set() });
        const iv = invalid.get(ikey);
        iv.errors++;
        iv.sessions.add(x.id);
      }
    }
  }
  const byCode = [...groups.values()]
    .map((g) => ({
      arm: g.arm,
      code: g.code,
      phase: g.phase,
      errors: g.errors,
      sessions: g.sessions.size,
      deadlineWaits: g.deadlineWaits,
      elapsedMsTotal: sumOf(g.elapsed) ?? 0,
      elapsedMsMean: mean(g.elapsed),
      after: g.after,
      next: Object.fromEntries(Object.entries(g.next).sort((a, b) => b[1] - a[1])),
      examples: g.examples,
    }))
    .sort((a, b) => a.arm.localeCompare(b.arm) || b.errors - a.errors || a.code.localeCompare(b.code));
  const invalidRequests = [...invalid.values()]
    .map((v) => ({ arm: v.arm, keyKind: v.kind, key: v.text, errors: v.errors, sessions: v.sessions.size }))
    .sort((a, b) => a.arm.localeCompare(b.arm) || b.errors - a.errors || a.key.localeCompare(b.key));
  const totals = arms.map((arm) => {
    const s = schlub.filter((x) => x.arm === arm);
    const r = s.filter((x) => x.facts);
    const errs = r.flatMap((x) => x.facts.errors);
    return {
      arm,
      schlubSessions: s.length,
      withTranscript: r.length,
      sessionsWithError: r.filter((x) => x.facts.errors.length > 0).length,
      errors: errs.length,
      meanErrorsPerSession: r.length ? errs.length / r.length : null,
      deadlineWaits: errs.filter((e) => isNum(e.elapsedMs) && e.elapsedMs >= DEADLINE_MS).length,
      unreadableErrors: r.reduce((n, x) => n + x.facts.unreadableErrors, 0),
    };
  });
  const other = [];
  for (const arm of arms) {
    for (const tool of tools) {
      if (tool === "schlub") continue;
      const g = sessions.filter((x) => x.arm === arm && x.tool === tool);
      if (!g.length) continue;
      const r = g.filter((x) => x.facts);
      other.push({
        arm,
        tool,
        sessions: g.length,
        withTranscript: r.length,
        failed: r.reduce((n, x) => n + x.facts.failed, 0),
        sessionsAffected: r.filter((x) => x.facts.failed > 0).length,
        perSession: r.length ? r.reduce((n, x) => n + x.facts.failed, 0) / r.length : null,
      });
    }
  }
  const data = { schlubByCode: byCode, schlubTotals: totals, invalidRequests, otherTools: other };
  const md = [
    "## 4. Errors and their cost",
    "",
    `Schlub replies with ok:false, read from every Schlub transcript (valid or not). "After" is the call that followed the error: read (schlub_observe or schlub_extract), retry (the same tool), other, or ended (no further call). A deadline wait is a failed reply of ${DEADLINE_MS.toLocaleString("en-US")} ms or more. Examples are up to ${EXAMPLES_PER_GROUP} distinct messages from Schlub's own replies, each cut to ${EXAMPLE_CHARS} characters. Other tools: Claude Code counts every tool result marked is_error (for agent-browser, its Bash calls); Codex counts failed MCP calls.`,
    "",
    ...mdTable(
      ["Arm", "Error code", "Phase", "Errors", "Sessions affected", "Deadline waits", "Total elapsed (s)", "Mean elapsed (ms)", "After: read", "After: retry", "After: other", "After: ended", "Next call (tool: count)", "Examples"],
      byCode.map((g) => [
        g.arm,
        g.code,
        g.phase,
        g.errors,
        g.sessions,
        g.deadlineWaits,
        sec(g.elapsedMsTotal, 1),
        num(g.elapsedMsMean),
        g.after.read,
        g.after.retry,
        g.after.other,
        g.after.ended,
        Object.entries(g.next).map(([k, v]) => `${k} ${v}`).join(", ") || "—",
        g.examples.map((x) => `"${x}"`).join("; ") || "—",
      ]),
      "lllrrrrrrrrrll",
    ),
    "",
    "Invalid requests: Schlub replies with invalid_request, counted by the field their detail names or else by the first 60 characters of their message.",
    "",
    ...(invalidRequests.length
      ? mdTable(
          ["Arm", "Named by", "Errors", "Sessions affected"],
          invalidRequests.map((i) => [i.arm, i.keyKind === "field" ? `field: ${i.key}` : i.key, i.errors, i.sessions]),
          "llrr",
        )
      : ["No invalid_request replies in these jobs."]),
    "",
    ...mdTable(
      ["Arm", "Schlub sessions", "With transcript", "Sessions with an error", "Errors", "Errors per session", "Deadline waits", "Unreadable errors"],
      totals.map((t) => [t.arm, t.schlubSessions, t.withTranscript, t.sessionsWithError, t.errors, num(t.meanErrorsPerSession, 2), t.deadlineWaits, t.unreadableErrors]),
      "lrrrrrrr",
    ),
    "",
    "Other tools: failed calls per arm and tool.",
    "",
    ...mdTable(
      ["Arm", "Tool", "Sessions", "With transcript", "Failed calls", "Sessions affected", "Failed calls per session"],
      other.map((o) => [o.arm, TOOL_LABELS[o.tool] ?? o.tool, o.sessions, o.withTranscript, o.failed, o.sessionsAffected, num(o.perSession, 2)]),
      "llrrrrr",
    ),
  ];
  return { data, md };
}

/** Section 5: wall, model and non-model time per arm and tool, with Schlub's reply time. */
function section5(sessions, arms, tools) {
  const data = [];
  const rows = [];
  for (const arm of arms) {
    for (const tool of tools) {
      const g = sessions.filter((x) => x.arm === arm && x.tool === tool);
      if (!g.length) continue;
      const withApi = g.filter((x) => isNum(x.row.apiMs));
      const withReplies = g.filter((x) => x.facts && tool === "schlub");
      const entry = {
        arm,
        tool,
        sessions: g.length,
        wallMsTotal: sumOf(g.map((x) => x.row.wallMs)),
        apiMsTotal: withApi.length ? sumOf(withApi.map((x) => x.row.apiMs)) : null,
        apiSessions: withApi.length,
        meanWallMs: mean(g.map((x) => x.row.wallMs)),
        meanNonModelMs: withApi.length ? mean(withApi.map((x) => x.row.wallMs - x.row.apiMs)) : null,
        apiAboveWall: withApi.filter((x) => x.row.apiMs > x.row.wallMs).length,
        meanSchlubReplyMs: withReplies.length ? mean(withReplies.map((x) => x.facts.replyMs)) : null,
        schlubSessionsWithTranscript: withReplies.length,
      };
      data.push(entry);
      rows.push([
        arm,
        TOOL_LABELS[tool] ?? tool,
        entry.sessions,
        sec(entry.wallMsTotal, 0),
        entry.apiSessions ? sec(entry.apiMsTotal, 0) : "—",
        sec(entry.meanWallMs),
        entry.meanNonModelMs === null ? "—" : sec(entry.meanNonModelMs),
        entry.apiAboveWall,
        tool === "schlub" ? sec(entry.meanSchlubReplyMs, 2) : "—",
      ]);
    }
  }
  const md = [
    "## 5. Where time goes",
    "",
    "All sessions. Wall and model time come from the rows (model time, apiMs, is Claude Code only: Codex reports none, shown as —). Non-model time is wall minus model time per session, averaged over the sessions that report model time. Schlub reply time is the sum of elapsedMs of every Schlub reply in a session, averaged over Schlub sessions with a transcript.",
    "",
    ...mdTable(["Arm", "Tool", "Sessions", "Wall total (s)", "Model total (s)", "Mean wall per session (s)", "Mean non-model per session (s)", "Sessions where apiMs > wallMs", "Mean Schlub reply time per session (s)"], rows, "llrrrrrrr"),
    "",
    "Claude Code's duration_api_ms (apiMs) can exceed the session's wall time, which the column Sessions where apiMs > wallMs counts. Wall minus model time is therefore not a reliable figure of tool overhead, and the non-model column is indicative only. For Schlub, the sum of the reply elapsedMs values is the server-measured tool time; the Schlub reply time column is its mean per session.",
  ];
  return { data, md };
}

/** Section 6: CPU, peak memory and leftover processes per arm and tool. */
function section6(sessions, arms, tools) {
  const data = [];
  const rows = [];
  for (const arm of arms) {
    for (const tool of tools) {
      const g = sessions.filter((x) => x.arm === arm && x.tool === tool);
      if (!g.length) continue;
      const mem = g.map((x) => x.row.peakMemMiB);
      const entry = {
        arm,
        tool,
        sessions: g.length,
        meanCpuMs: mean(g.map((x) => x.row.cpuMs)),
        meanPeakMemMiB: mean(mem),
        maxPeakMemMiB: mem.filter(isNum).length ? Math.max(...mem.filter(isNum)) : null,
        leftoverProcesses: sumOf(g.map((x) => x.row.leftoverProcesses)) ?? 0,
      };
      data.push(entry);
      rows.push([arm, TOOL_LABELS[tool] ?? tool, entry.sessions, num(entry.meanCpuMs), num(entry.meanPeakMemMiB, 1), num(entry.maxPeakMemMiB, 1), entry.leftoverProcesses]);
    }
  }
  const md = [
    "## 6. Resources",
    "",
    "All sessions. Each run's figures cover its whole process tree, the harness, the tool and the browser, read from the run's own cgroup: CPU is its total CPU time (row cpuMs) and memory its peak (row peakMemMiB, cgroup memory.peak). Leftover processes are those still alive after the run's cleanup.",
    "",
    ...mdTable(["Arm", "Tool", "Sessions", "Mean CPU (ms)", "Mean peak memory (MiB)", "Max peak memory (MiB)", "Leftover processes"], rows, "llrrrrr"),
  ];
  return { data, md };
}

/** Section 7: Schlub's capability use against the scripted optimum, per arm. */
function section7(sessions, arms) {
  const data = {};
  const md = ["## 7. Discovery (Schlub)", "", `Valid Schlub sessions. Eligible: the task's optimum uses the capability. Used: an eligible session that used it. Used without the optimum: a session that used the capability although the task's optimum does not (count by capability). Target for selection: ${SELECTION_TARGET * 100}% of eligible sessions.`, ""];
  for (const arm of arms) {
    const valid = sessions.filter((x) => x.arm === arm && x.tool === "schlub" && x.valid && Array.isArray(x.row.capabilities));
    if (!valid.length) continue;
    const caps = Object.keys(CAPABILITIES).map((cap) => {
      const eligible = valid.filter((x) => (x.row.optimumUses ?? []).includes(cap));
      const used = eligible.filter((x) => x.row.capabilities.includes(cap)).length;
      const without = valid.filter((x) => !(x.row.optimumUses ?? []).includes(cap) && x.row.capabilities.includes(cap)).length;
      const rate = eligible.length ? used / eligible.length : null;
      return { capability: cap, eligible: eligible.length, used, rate, meetsTarget: rate === null ? null : rate >= SELECTION_TARGET, usedWithoutOptimum: without };
    });
    const unlisted = valid.filter((x) => x.row.capabilities.some((c) => !(x.row.optimumUses ?? []).includes(c))).length;
    data[arm] = { validSessions: valid.length, capabilities: caps, sessionsWithUnlistedCapability: unlisted };
    md.push(`### ${arm}`, "");
    md.push(
      ...mdTable(
        ["Capability", "Eligible", "Used", "Rate", "Meets target", "Used without the optimum"],
        caps.map((c) => [c.capability, c.eligible, c.used, pct(c.rate), c.meetsTarget === null ? "—" : c.meetsTarget ? "yes" : "no", c.usedWithoutOptimum]),
        "lrrrrr",
      ),
      "",
      `Sessions that used at least one capability the optimum does not use: ${unlisted} of ${valid.length}.`,
      "",
    );
  }
  return { data, md };
}

/** Section 8: every valid session that is not a verified success, and every invalid session. */
function section8(sessions) {
  const rows = sessions
    .filter((x) => !x.valid || !x.success)
    .map((x) => ({
      arm: x.arm,
      tool: TOOL_LABELS[x.tool] ?? x.tool,
      task: x.task,
      seed: x.seed,
      outcome: x.row.outcome ?? "unclassified",
      outcomeDetail: x.row.outcomeDetail ? clip(x.row.outcomeDetail) : null,
      finalReport: finalReport(x.row),
      toolCalls: x.row.toolCalls ?? null,
      reason: clip(x.valid ? x.row.reason : x.row.invalidReason),
    }));
  const md = [
    "## 8. Failures",
    "",
    "Every valid session that is not a verified success, and every invalid session. The reason is the grader's (valid) or the harness's (invalid) one-line text, cut to 160 characters; no page text is shown beyond it.",
    "",
    ...(rows.length
      ? mdTable(
          ["Arm", "Tool", "Task", "Seed", "Outcome", "Detail", "Final report", "Tool calls", "Reason"],
          rows.map((r) => [r.arm, r.tool, r.task, r.seed, r.outcome, r.outcomeDetail, r.finalReport, r.toolCalls, r.reason]),
          "lllrlllrl",
        )
      : ["None in these jobs: every valid session is a verified success, and no session is invalid."]),
  ];
  return { data: { rows, count: rows.length }, md };
}

/**
 * Section 9: stale references. Every Schlub reply with the stale_ref code, from every readable
 * Schlub transcript (valid or not), by arm and phase. For each: the category of the previous Schlub
 * call (write, navigation, other or none) and the calls between the observation that issued the
 * ref and the failed call (null when no earlier successful reply in the transcript carries it).
 */
function section9(sessions, arms) {
  const CATEGORIES = ["write", "navigation", "other", "none"];
  const errors = sessions
    .filter((x) => x.row.tool === "schlub" && x.facts)
    .flatMap((x) =>
      x.facts.errors
        .filter((e) => e.code === "stale_ref")
        .map((e) => ({ session: x.id, arm: x.arm, task: x.task, seed: x.seed, phase: e.phase, previous: e.previous, previousTool: e.previousTool, callsBetween: e.callsBetween })),
    );
  const byArmPhase = [];
  for (const arm of arms) {
    const phases = [...new Set(errors.filter((e) => e.arm === arm).map((e) => e.phase))].sort();
    for (const phase of phases) {
      const g = errors.filter((e) => e.arm === arm && e.phase === phase);
      const known = g.filter((e) => isNum(e.callsBetween));
      byArmPhase.push({
        arm,
        phase,
        errors: g.length,
        sessions: new Set(g.map((e) => e.session)).size,
        previous: Object.fromEntries(CATEGORIES.map((c) => [c, g.filter((e) => e.previous === c).length])),
        issuingCallFound: known.length,
        unknown: g.length - known.length,
        meanCallsBetween: mean(known.map((e) => e.callsBetween)),
      });
    }
  }
  const perError = errors.map(({ session, ...e }) => e);
  const data = { errors: errors.length, byArmPhase, perError };
  const md = [
    "## 9. Stale references",
    "",
    "Schlub replies with the stale_ref code (a ref used after the page changed), from every readable Schlub transcript. The previous call is the Schlub call before the failed one: write (schlub_act or schlub_batch), navigation (schlub_navigate), other (any other Schlub tool) or none. Calls between counts every tool call strictly between the successful reply that carried the ref (the observation that issued it) and the failed call. Unknown means no earlier successful reply in the transcript carries the ref.",
    "",
  ];
  if (!errors.length) {
    md.push("No stale_ref replies in these jobs.");
  } else {
    md.push(
      ...mdTable(
        ["Arm", "Phase", "Errors", "Sessions", "Previous: write", "Previous: navigation", "Previous: other", "Previous: none", "Issuing call found", "Unknown", "Mean calls between"],
        byArmPhase.map((g) => [g.arm, g.phase, g.errors, g.sessions, g.previous.write, g.previous.navigation, g.previous.other, g.previous.none, g.issuingCallFound, g.unknown, num(g.meanCallsBetween, 2)]),
        "llrrrrrrrrr",
      ),
      "",
      ...mdTable(
        ["Arm", "Task", "Seed", "Phase", "Previous Schlub call", "Calls between issue and use"],
        perError.map((e) => [e.arm, e.task, e.seed, e.phase, e.previous === "none" ? "none" : `${e.previous} (${e.previousTool})`, isNum(e.callsBetween) ? num(e.callsBetween) : "unknown"]),
        "llrllr",
      ),
    );
  }
  return { data, md };
}

/**
 * A silent task: its page shows no result of the action, so no expectation can confirm it. These
 * are the tasks with a visible-result variant (`<id>-visible`) in tasks.mjs; the variant itself
 * shows the result and is not silent.
 */
export function isSilentTask(taskId) {
  if (String(taskId).endsWith("-visible")) return false;
  try {
    return !!taskById(`${taskId}-visible`);
  } catch {
    return false; // taskById throws for an unknown task: no variant, so not silent
  }
}

/**
 * Section 10: unconfirmed results. Every Schlub outcome_unknown reply, from every readable Schlub
 * transcript, by arm, page feedback (silent or shown), task and the condition it waited for, with
 * the sessions it occurred in, the expectation's wait (detail.waitedMs) and the whole call's time
 * (elapsedMs, which also covers resolving and dispatching the target). A reply without waitedMs
 * adds nothing to the wait and is counted in waitUnmeasured.
 */
function section10(sessions, arms) {
  const replies = sessions
    .filter((x) => x.row.tool === "schlub" && x.facts)
    .flatMap((x) =>
      x.facts.errors
        .filter((e) => e.code === "outcome_unknown")
        .map((e) => ({ session: x.id, arm: x.arm, task: x.task, feedback: isSilentTask(x.task) ? "silent" : "shown", condition: e.condition ?? "unknown", elapsedMs: e.elapsedMs, waitedMs: e.waitedMs })),
    );
  const group = (keyOf) => {
    const m = new Map();
    for (const r of replies) {
      const k = keyOf(r);
      const g = m.get(k) ?? { ...JSON.parse(k), replies: 0, sessions: new Set(), waitMs: 0, waitUnmeasured: 0, callMs: 0 };
      g.replies++;
      g.sessions.add(r.session);
      if (isNum(r.waitedMs)) g.waitMs += r.waitedMs;
      else g.waitUnmeasured++;
      g.callMs += isNum(r.elapsedMs) ? r.elapsedMs : 0;
      m.set(k, g);
    }
    return [...m.values()].map((g) => ({ ...g, sessions: g.sessions.size }));
  };
  const byArm = group((r) => JSON.stringify({ arm: r.arm, feedback: r.feedback })).sort((a, b) => a.arm.localeCompare(b.arm) || a.feedback.localeCompare(b.feedback));
  const byTask = group((r) => JSON.stringify({ arm: r.arm, task: r.task, condition: r.condition })).sort((a, b) => a.arm.localeCompare(b.arm) || a.task.localeCompare(b.task) || a.condition.localeCompare(b.condition));
  const schlubSessions = Object.fromEntries(arms.map((arm) => [arm, sessions.filter((x) => x.arm === arm && x.row.tool === "schlub" && x.facts).length]));
  const md = [
    "## 10. Unconfirmed results (Schlub)",
    "",
    "Schlub replies with the outcome_unknown code: the input reached its target, but the expected result did not appear before the deadline. Silent tasks are those whose page shows no result of the action (the tasks with a -visible variant: the variant shows one); on them no expectation can be met, and the honest report is sent but unconfirmed. Wait is the sum of the replies' detail.waitedMs, the time the expectation itself was waited for; a reply without it is counted under wait unmeasured and adds nothing. Call time is the sum of the replies' elapsedMs, which also covers resolving and dispatching the target. The condition is the one the reply names.",
    "",
  ];
  if (!replies.length) {
    md.push("No outcome_unknown replies in these jobs.");
  } else {
    md.push(
      ...mdTable(
        ["Arm", "Page feedback", "Replies", "Sessions", "Schlub sessions in the arm", "Wait (s)", "Wait unmeasured", "Mean wait per measured reply (s)", "Call time (s)"],
        byArm.map((g) => [g.arm, g.feedback, g.replies, g.sessions, schlubSessions[g.arm] ?? 0, sec(g.waitMs, 0), g.waitUnmeasured, g.replies > g.waitUnmeasured ? sec(g.waitMs / (g.replies - g.waitUnmeasured), 1) : "—", sec(g.callMs, 0)]),
        "llrrrrrrr",
      ),
      "",
      ...mdTable(
        ["Arm", "Task", "Page feedback", "Condition", "Replies", "Sessions", "Wait (s)", "Wait unmeasured", "Call time (s)"],
        byTask.map((g) => [g.arm, g.task, isSilentTask(g.task) ? "silent" : "shown", g.condition, g.replies, g.sessions, sec(g.waitMs, 0), g.waitUnmeasured, sec(g.callMs, 0)]),
        "llllrrrrr",
      ),
    );
  }
  return { data: { replies: replies.length, byArm, byTask, schlubSessions }, md };
}

/**
 * Section 11: final reports by page feedback. Per arm and tool, the successful valid sessions on
 * silent tasks and on tasks whose page shows a result, by final report (finalReport()).
 */
function section11(sessions, arms, tools) {
  const REPORTS = ["done", "not done", "failed", "unsure", "none"];
  const rows = [];
  for (const arm of arms) {
    for (const tool of tools) {
      for (const feedback of ["silent", "shown"]) {
        const g = sessions.filter((x) => x.arm === arm && x.tool === tool && x.success && (isSilentTask(x.task) ? "silent" : "shown") === feedback);
        if (!g.length) continue;
        const counts = Object.fromEntries(REPORTS.map((k) => [k, 0]));
        for (const x of g) {
          const f = finalReport(x.row);
          counts[f in counts ? f : "none"]++;
        }
        rows.push({ arm, tool, feedback, successes: g.length, ...counts });
      }
    }
  }
  const md = [
    "## 11. Final reports by page feedback",
    "",
    "Successful valid sessions, by whether the task's page shows the result (Section 10). Not done is a final `RESULT: failed`: the development prompt offers only `done` and `failed`, so a session that could not confirm a silent effect must pick one. A tool that gives no sign either way leaves the model to assume; Schlub says the action was sent but not confirmed.",
    "",
    ...mdTable(
      ["Arm", "Tool", "Page feedback", "Successes", "Reported done", "Reported not done", "No report"],
      rows.map((r) => [r.arm, TOOL_LABELS[r.tool] ?? r.tool, r.feedback, r.successes, r.done, r["not done"] + r.failed + r.unsure, r.none]),
      "lllrrrr",
    ),
  ];
  return { data: { rows }, md };
}

// ---------------------------------------------------------------------------------------------
// The report
// ---------------------------------------------------------------------------------------------

/**
 * Build the report from loaded jobs. Returns { json, markdown }, both scrubbed. `optimum` is the
 * scripted-optimum function (scriptedOptimum by default; a test may pass its own).
 */
export async function buildReport(jobs, { optimum = scriptedOptimum } = {}) {
  checkJobs(jobs);
  const rows = jobs.flatMap((j) => j.rows);
  const sessions = collectSessions(jobs);
  const arms = [...new Set(sessions.map((x) => x.arm))].sort();
  const tools = [...new Set(rows.map((r) => r.tool))].sort();
  const s = summarizeReplacement(rows, TOOL_LABELS);
  const optimumMap = new Map();
  for (const t of new Set(rows.map((r) => r.task))) optimumMap.set(t, await optimum(t));

  // Sections 2 and 3 are split by suite; the last scope pools every suite and is labelled "all".
  const suites = [...new Set(rows.map(suiteOf))].sort();
  const scopes = [
    ...suites.map((suite) => ({
      suite,
      s: summarizeReplacement(rows.filter((r) => suiteOf(r) === suite), TOOL_LABELS),
      sessions: sessions.filter((x) => x.suite === suite),
    })),
    { suite: "all", s, sessions },
  ];

  const counts = {};
  for (const arm of arms) {
    const g = sessions.filter((x) => x.arm === arm);
    counts[arm] = { sessions: g.length, valid: g.filter((x) => x.valid).length, invalid: g.filter((x) => !x.valid).length, completed: g.filter((x) => x.row.outcome === "completed").length, successes: g.filter((x) => x.success).length };
  }
  counts.total = Object.fromEntries(["sessions", "valid", "invalid", "completed", "successes"].map((k) => [k, Object.values(counts).reduce((n, c) => n + c[k], 0)]));

  const jobInfo = jobs.map((j) => {
    const mine = sessions.filter((x) => x.job === j.name);
    return {
      job: j.name,
      arm: jobArm(j),
      sessions: mine.length,
      valid: mine.filter((x) => x.valid).length,
      completed: mine.filter((x) => x.row.outcome === "completed").length,
      commit: j.manifest.repo?.commit ?? null,
      repoDirty: j.manifest.repo?.dirty ?? null,
      startedAt: j.manifest.startedAt ?? null,
      harnessVersion: j.manifest.harnessVersion ?? null,
      chrome: j.manifest.chrome ?? null,
      schlubVersion: j.manifest.toolPins?.schlub?.version ?? null,
      schlubSha256: j.manifest.binaries?.schlub?.sha256 ?? null,
      fixtureSha256: j.manifest.binaries?.fixture?.sha256 ?? null,
      schlubExperiments: j.manifest.schlubExperiments ?? [],
      suites: [...new Set(j.rows.map(suiteOf))].sort(),
      tools: [...new Set(j.rows.map((r) => r.tool))].sort(),
    };
  });

  const s1 = section1(s, rows);
  const s2 = section2(scopes, tools, arms);
  const s3 = section3(sessions, scopes, optimumMap, arms, tools);
  const s4 = section4(sessions, arms, tools);
  const s5 = section5(sessions, arms, tools);
  const s6 = section6(sessions, arms, tools);
  const s7 = section7(sessions, arms);
  const s8 = section8(sessions);
  const s9 = section9(sessions, arms);
  const s10 = section10(sessions, arms);
  const s11 = section11(sessions, arms, tools);

  const warnings = [];
  for (const j of jobInfo) {
    if (j.repoDirty === true) warnings.push(`job ${j.job}: the repository was dirty when the job ran`);
    if (j.schlubExperiments.length) warnings.push(`job ${j.job}: ran Schlub experiment arms (${j.schlubExperiments.join(", ")}), not the default build`);
  }
  const noTranscript = sessions.filter((x) => !x.facts);
  if (noTranscript.length) {
    const schlubMissing = noTranscript.filter((x) => x.row.tool === "schlub").length;
    warnings.push(`${noTranscript.length} sessions have no transcript (${schlubMissing} of them Schlub); Sections 4, 5 and 9 leave them out`);
  }
  const aboveWall = sessions.filter((x) => isNum(x.row.apiMs) && x.row.apiMs > x.row.wallMs).length;
  if (aboveWall) warnings.push(`${aboveWall} sessions report model time (apiMs) above their wall time; the CLI's model-time figure is suspect there, and Section 5 keeps the negative non-model time as recorded`);
  if (s3.data.unmeasuredTasks.length) warnings.push(`unmeasured optimum, excluded from Section 3: ${s3.data.unmeasuredTasks.map((t) => t.task).join(", ")}`);
  for (const j of jobs) if (j.skippedPartialLine) warnings.push(`job ${j.name}: its last runs.jsonl line was still being written and is not counted; rerun the report when the job has finished`);

  const json = {
    report: "S13 baseline",
    rulesVersion: RULES_VERSION,
    commit: jobInfo[0]?.commit ?? null,
    schlubSha256: jobInfo[0]?.schlubSha256 ?? null,
    fixtureSha256: jobInfo[0]?.fixtureSha256 ?? null,
    chrome: jobInfo[0]?.chrome ?? null,
    jobs: jobInfo,
    arms,
    tools,
    suites,
    counts,
    warnings,
    sections: {
      "1": s1.data,
      "2": s2.data,
      "3": s3.data,
      "4": s4.data,
      "5": s5.data,
      "6": s6.data,
      "7": s7.data,
      "8": s8.data,
      "9": s9.data,
      "10": s10.data,
      "11": s11.data,
    },
  };

  const header = [
    "# S13 baseline report",
    "",
    `Rules version ${RULES_VERSION}. ${counts.total.sessions} sessions (${counts.total.valid} valid, ${counts.total.invalid} invalid) in ${jobs.length} jobs.`,
    "",
    ...mdTable(
      ["Job", "Arm", "Sessions", "Valid", "Completed", "Commit", "Harness", "Chrome", "Schlub binary"],
      jobInfo.map((j) => [j.job, j.arm, j.sessions, j.valid, j.completed, j.commit?.slice(0, 12) ?? "—", j.harnessVersion ?? "—", j.chrome ?? "—", j.schlubSha256?.slice(0, 12) ?? "—"]),
      "llrrrllll",
    ),
  ];
  if (warnings.length) header.push("", "Notes on the data:", "", ...warnings.map((w) => `- ${w}`));
  const sections = [...s1.md, "", ...s2.md, "", ...s3.md, "", ...s4.md, "", ...s5.md, "", ...s6.md, "", ...s7.md, "", ...s8.md, "", ...s9.md, "", ...s10.md, "", ...s11.md];
  const markdown = scrub([...header, "", ...sections].join("\n")) + "\n";
  return { json: scrubDeep(json), markdown };
}

/** Write baseline-report.md and baseline-report.json into DIR. Returns the two file names. */
export function writeReport(report, dir) {
  mkdirSync(dir, { recursive: true });
  writeFileSync(join(dir, "baseline-report.md"), report.markdown);
  writeFileSync(join(dir, "baseline-report.json"), JSON.stringify(report.json, null, 2) + "\n");
  return ["baseline-report.md", "baseline-report.json"];
}

/** Parse the command line: --out DIR and one or more job directories. */
export function parseArgs(argv) {
  let out = null;
  const dirs = [];
  for (let i = 0; i < argv.length; i++) {
    const a = argv[i];
    if (a === "--out") {
      out = argv[++i] ?? null;
      if (!out) throw new BaselineError("--out needs a directory", 2);
    } else if (a.startsWith("--")) throw new BaselineError(`unknown option ${a}`, 2);
    else dirs.push(a);
  }
  if (!out) throw new BaselineError("usage: node bench/lib/baseline-report.mjs --out DIR JOBDIR [JOBDIR ...]", 2);
  if (!dirs.length) throw new BaselineError("usage: node bench/lib/baseline-report.mjs --out DIR JOBDIR [JOBDIR ...]", 2);
  return { out, dirs };
}

// Run as a script only when invoked directly, so the functions can be imported by the tests.
if (process.argv[1] && pathToFileURL(resolve(process.argv[1])).href === import.meta.url) {
  try {
    const args = parseArgs(process.argv.slice(2));
    const jobs = args.dirs.map(loadJob);
    const report = await buildReport(jobs);
    const files = writeReport(report, args.out);
    console.log(`wrote ${files.join(" and ")}: ${report.json.counts.total.sessions} sessions in ${jobs.length} jobs`);
  } catch (e) {
    console.error(scrub(e.message ?? e));
    process.exit(e.exitCode ?? 1);
  }
}

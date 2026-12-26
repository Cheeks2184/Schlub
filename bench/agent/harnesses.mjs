// Agent harnesses for the model-driven benchmark (S13 increment 2; test-only, never shipped).
//
// One harness = one agent CLI driven headless: Claude Code (`claude -p`, the harness of every
// run before S13) or Codex (`codex exec --json`). agent/run.mjs gives each the same task text,
// base prompt, browser tool, fixture, grader and limits, and reads its transcript back into the
// same row through `parse`. What differs is only how the tool is wired in and how the
// transcript is read.
//
// Both are isolated from the user's own setup:
//   Claude Code  --setting-sources "", --strict-mcp-config, --tools, --disable-slash-commands,
//                --system-prompt, an empty working directory (agent/run.mjs header)
//   Codex        a fresh CODEX_HOME per run holding only the config written here (no user
//                config, plugins, memories or credentials unless the operator opts in),
//                `--strict-config` so an unknown key fails instead of being ignored, every
//                built-in browser, computer-use, web-search, image and plugin feature off, and
//                the one MCP server under test named `browser`
//
// Codex keeps one tool that cannot be turned off: `exec_command`, its shell (S13 discovery,
// codex-cli 0.180.0). Its calls are recorded and counted as workarounds by the published rules
// (lib/replacement.mjs), never hidden. On this bench host Codex's own sandbox cannot start
// (unprivileged user namespaces are restricted), so a sandboxed shell command fails; that is
// recorded in the manifest. Arms that need a working shell (agent-browser) are refused on
// Codex unless the operator names a sandbox mode explicitly (BENCH_CODEX_SANDBOX).

import { mkdirSync, mkdtempSync, writeFileSync, symlinkSync, existsSync, rmSync } from "node:fs";
import { join } from "node:path";
import { homedir } from "node:os";
import { spawnSync } from "node:child_process";
import { measure } from "../lib/transcript.mjs";
import { callsFromClaude } from "../lib/calls.mjs";
import { parseEnvelope, callRoleOf } from "../lib/measures.mjs";
import { codexCheck } from "./codex-check.mjs";
import { claudeLimits } from "./usage.mjs";

/** Offline configuration checks already made in this job, by tool: one per tool (codex-check.mjs). */
const CODEX_CHECKS = new Map();
/** The checks made so far, for the job's manifest. */
export const codexChecks = () => Object.fromEntries(CODEX_CHECKS);

const TEXT_CAP = 300;

/** A TOML string literal (basic string with escapes). */
const tomlStr = (s) => JSON.stringify(String(s));
const tomlArr = (a) => `[${a.map(tomlStr).join(", ")}]`;

/**
 * Codex features turned off for every run: anything that would give the agent a browser or a
 * page source other than the tool under test, or carry state between runs. Each key was
 * checked against `codex --strict-config` and `codex features list` (S13 discovery).
 */
export const CODEX_FEATURES_OFF = Object.freeze([
  "shell_tool",
  "view_image",
  "browser_use",
  "browser_use_external",
  "browser_use_full_cdp_access",
  "in_app_browser",
  "computer_use",
  "image_generation",
  "plugins",
  "apps",
  "memories",
  // Without this a refused connection is retried forever instead of failing the turn.
  "unbounded_connection_retries",
  // Both default on in 0.180.0: one imports memories from other agents installed on the host,
  // the other offers to install MCP servers a skill depends on.
  "external_agent_memory_import",
  "skill_mcp_dependency_install",
]);

/**
 * The config.toml for one Codex run. `server` is { command, args, env } or null (a tool with
 * no MCP server, such as the agent-browser CLI through the shell).
 */
export function codexConfig({ model, systemPrompt, server, sandbox, effort = "medium" }) {
  const L = [];
  L.push(`model = ${tomlStr(model)}`);
  // Pinned, not left to the model catalog's default (which a later catalog may change).
  L.push(`model_reasoning_effort = ${tomlStr(effort)}`);
  L.push(`approval_policy = "never"`);
  L.push(`sandbox_mode = ${tomlStr(sandbox)}`);
  L.push(`web_search = "disabled"`);
  // The base prompt, as Claude Code receives it through --system-prompt.
  L.push(`developer_instructions = ${tomlStr(systemPrompt)}`);
  L.push("", "[features]");
  for (const f of CODEX_FEATURES_OFF) L.push(`${f} = false`);
  if (server) {
    L.push("", "[mcp_servers.browser]");
    L.push(`command = ${tomlStr(server.command)}`);
    L.push(`args = ${tomlArr(server.args ?? [])}`);
    L.push("startup_timeout_sec = 60", "tool_timeout_sec = 180");
    // The tools of the server under test run without asking, as Claude Code's
    // `--allowedTools mcp__browser` approves them in advance. Codex's default asks per call,
    // and with approval_policy "never" a question is a refusal: the first pilot probe
    // (2026-12-26) failed with "MCP tool call requires approval, but approval policy is never".
    // Only this server's tools; the shell keeps its read-only sandbox.
    L.push(`default_tools_approval_mode = "approve"`);
    const env = Object.entries(server.env ?? {});
    if (env.length) {
      L.push("", "[mcp_servers.browser.env]");
      for (const [k, v] of env) L.push(`${k} = ${tomlStr(v)}`);
    }
  }
  // Sub-agent tools (spawn_agent and the rest) come with the model in 0.180.0 and ignore
  // `[features].multi_agent`; this is the switch Codex names for them. A sub-agent's requests
  // would not appear in the run's transcript.
  L.push("", "[agents]", "enabled = false");
  return L.join("\n") + "\n";
}

/**
 * Parse the subset of TOML codexConfig writes (for fake-codex and the tests; the real CLI uses
 * its own parser): `[table]` headers and `key = value` lines whose
 * values are JSON-compatible strings, arrays of strings, numbers or booleans.
 */
export function parseCodexConfig(text) {
  const root = {};
  let cur = root;
  for (const raw of text.split("\n")) {
    const line = raw.trim();
    if (!line || line.startsWith("#")) continue;
    const h = /^\[([^\]]+)\]$/.exec(line);
    if (h) {
      cur = root;
      for (const k of h[1].split(".")) cur = cur[k] ??= {};
      continue;
    }
    const kv = /^([A-Za-z0-9_]+)\s*=\s*(.+)$/.exec(line);
    if (!kv) throw new Error(`unparsed config line: ${line}`);
    cur[kv[1]] = JSON.parse(kv[2]);
  }
  return root;
}

/** A tool_result-like text from a Codex MCP result: its text content items joined. */
function codexResultText(result) {
  if (!result) return "";
  if (typeof result === "string") return result;
  const content = Array.isArray(result.content) ? result.content : [];
  return content.filter((c) => c && c.type === "text" && typeof c.text === "string").map((c) => c.text).join("");
}

/** Item types that are tool calls, kept from their start (parseCodex). */
const CODEX_CALL_ITEMS = new Set(["mcp_tool_call", "command_execution", "web_search", "file_change"]);

/** MCP call arguments, which Codex gives as an object or a JSON string. */
function codexArgs(raw) {
  if (typeof raw !== "string") return raw ?? null;
  try {
    return JSON.parse(raw);
  } catch {
    return { raw };
  }
}

/**
 * A call that started and has not completed: its tool and arguments, with an unknown result
 * (isError null, no envelope, effect null). `unfinished` marks it in the row's count.
 */
function unfinishedCall(it) {
  const base = { isError: null, code: null, reason: null, text: "", unfinished: true };
  if (it.type === "mcp_tool_call") {
    const tool = it.server === "browser" ? it.tool : `${it.server}.${it.tool}`;
    const args = codexArgs(it.arguments);
    return { ...base, tool, server: it.server ?? null, args, evidence: { tool, code: null, waitedMs: null, ms: null, effect: null, role: callRoleOf(tool, args) } };
  }
  if (it.type === "command_execution") return { ...base, tool: "shell", args: { command: Array.isArray(it.command) ? it.command.join(" ") : String(it.command ?? "") } };
  if (it.type === "file_change") return { ...base, tool: "file_change", args: fileChangeArgs(it) };
  return { ...base, tool: "web_search", args: { query: it.query ?? null } };
}

/** A file change's arguments: how many files and of what kinds (no paths; rows never store them). */
function fileChangeArgs(it) {
  const changes = Array.isArray(it.changes) ? it.changes : [];
  return { files: changes.length, kinds: [...new Set(changes.map((c) => String(c?.kind ?? "unknown")))].sort() };
}

/** Item types the parser understands. Anything else is counted, so a live run shows a gap. */
const CODEX_KNOWN_ITEMS = new Set(["agent_message", "reasoning", "mcp_tool_call", "command_execution", "web_search", "error", "todo_list", "file_change", "tool_call"]);

/**
 * A code-mode cell: gpt-6-luna calls its tools through a JavaScript `exec` tool (and `wait`
 * for a running cell), which codex-cli 0.180.0 reports as a `tool_call` item with only the
 * tool's name. The browser calls a cell makes arrive as their own `mcp_tool_call` items, so a
 * cell is not itself a call: it is counted apart (codeCells), as the number of scripts the
 * model wrote. Seen first in the pilot probe on 2026-12-26.
 */
const CODEX_CODE_CELL = "tool_call";

/**
 * Read a `codex exec --json` stream into the same measures as a Claude Code transcript.
 * Events: thread.started, turn.started, item.started/updated/completed, turn.completed (with
 * usage), turn.failed, error. Only completed items are counted, once each by item id.
 *
 * Codex reports usage per turn, not per model request, and reports no request count: the
 * row's modelRequests is null with that reason, and the token split falls back to bytes/4.
 * OpenAI usage counts cached input inside input_tokens, and reasoning inside output_tokens.
 */
export function parseCodex(lines) {
  const calls = [];
  const seen = new Set();
  let started = false;
  let usage = null;
  let failed = null;
  let finalText = "";
  let unknownItems = 0;
  let toolResultBytes = 0;
  const unknownTypes = new Set();
  // Code-mode cells by tool name (exec, wait), each counted once on completion or, if it never
  // completes, from its start.
  const cells = new Map();
  // Calls that started and have not completed, by item ID, at their place in `calls`. A session
  // stopped by its time or tool-call limit can end with one running; it is kept, with an unknown
  // result, as Claude Code's reader keeps a call from its invocation (its write, if any, is in
  // the ledger either way).
  const open = new Map();
  for (const line of lines) {
    let d;
    try {
      d = JSON.parse(line);
    } catch {
      continue;
    }
    if (d.type === "thread.started") started = true;
    if (d.type === "turn.completed") usage = d.usage ?? usage;
    if (d.type === "turn.failed") failed = d.error?.message ?? "turn failed";
    if (d.type === "item.started" && d.item && CODEX_CALL_ITEMS.has(d.item.type) && d.item.id && !seen.has(d.item.id) && !open.has(d.item.id)) {
      open.set(d.item.id, calls.length);
      calls.push(unfinishedCall(d.item));
      continue;
    }
    if ((d.type === "item.started" || d.type === "item.completed") && d.item?.type === CODEX_CODE_CELL && d.item.id && !cells.has(d.item.id)) {
      cells.set(d.item.id, String(d.item.tool ?? "unknown"));
    }
    if (d.type !== "item.completed" || !d.item) continue;
    const it = d.item;
    if (it.id && seen.has(it.id)) continue;
    if (it.id) seen.add(it.id);
    // A completed call replaces its placeholder in place, so call order is start order.
    const slot = it.id && open.has(it.id) ? open.get(it.id) : null;
    if (slot !== null) open.delete(it.id);
    const push = (c) => (slot === null ? calls.push(c) : (calls[slot] = c));
    if (!CODEX_KNOWN_ITEMS.has(it.type)) {
      unknownItems++;
      unknownTypes.add(String(it.type));
      continue;
    }
    if (it.type === "agent_message" && typeof it.text === "string") finalText = it.text;
    if (it.type === "mcp_tool_call") {
      const args = codexArgs(it.arguments);
      const text = codexResultText(it.result);
      toolResultBytes += Buffer.byteLength(text);
      const env = parseEnvelope(text);
      let reason = null;
      if (env.envelope) {
        try {
          reason = JSON.parse(text)?.error?.detail?.reason ?? null;
        } catch {
          reason = null;
        }
      }
      const tool = it.server === "browser" ? it.tool : `${it.server}.${it.tool}`;
      push({
        tool,
        server: it.server ?? null,
        args,
        isError: it.status === "failed" || !!it.error || it.result?.is_error === true || it.result?.isError === true || env.ok === false,
        code: env.code,
        reason: typeof reason === "string" ? reason : null,
        text: text.slice(0, TEXT_CAP),
        // The verification evidence the recovery measures read, as the Claude Code reader
        // keeps it (lib/transcript.mjs): the envelope's effect and waitedMs, and the call's
        // role (commit or prep) from its arguments. Not stored in rows.
        evidence: { tool, code: env.code, waitedMs: env.waitedMs, ms: typeof it.duration_ms === "number" ? it.duration_ms : null, effect: env.effect, role: callRoleOf(tool, args) },
      });
    }
    if (it.type === "command_execution") {
      const out = String(it.aggregated_output ?? "");
      toolResultBytes += Buffer.byteLength(out);
      const command = Array.isArray(it.command) ? it.command.join(" ") : String(it.command ?? "");
      push({ tool: "shell", args: { command }, isError: it.status === "failed" || (typeof it.exit_code === "number" && it.exit_code !== 0), code: null, reason: null, text: out.slice(0, TEXT_CAP) });
    }
    if (it.type === "web_search") push({ tool: "web_search", args: { query: it.query ?? null }, isError: false, code: null, reason: null, text: "" });
    // A file change is an operation outside the browser tool, counted like a shell call (the
    // tool-call limiter counts it too): a tool switch in the workaround measures.
    if (it.type === "file_change") push({ tool: "file_change", args: fileChangeArgs(it), isError: it.status === "failed", code: null, reason: null, text: "" });
  }
  const input = usage?.input_tokens ?? null;
  const cached = usage?.cached_input_tokens ?? 0;
  return {
    started,
    calls,
    unknownItems,
    unknownItemTypes: [...unknownTypes].sort(),
    unfinishedCalls: calls.filter((c) => c.unfinished).length,
    failed,
    codeCells: cells.size,
    codeCellsByTool: Object.fromEntries([...cells.values()].reduce((m, t) => m.set(t, (m.get(t) ?? 0) + 1), new Map())),
    usage: { requests: null, totalInput: input, output: usage?.output_tokens ?? null, modelRequests: null, requestsUnmeasured: "codex exec reports usage per turn and no model request count" },
    metrics: {
      modelRequests: null,
      toolCalls: calls.length,
      toolResultBytes,
      inputTokens: input === null ? null : input - cached,
      cacheWriteTokens: null,
      cacheReadTokens: input === null ? null : cached,
      outputTokens: usage?.output_tokens ?? null,
      reasoningTokens: usage?.reasoning_output_tokens ?? null,
      totalInputTokens: input,
      costUsd: null,
      numTurns: null,
      durationMs: null,
      apiMs: null,
      resultSubtype: failed ? "error" : usage ? "success" : null,
      hasResult: usage !== null || failed !== null,
      finalText: finalText.slice(-2000),
      toolResults: calls.map((c) => c.evidence ?? { tool: c.tool, code: c.code, waitedMs: null, ms: null, effect: null, role: null }),
    },
    unmeasured: { modelRequests: "codex exec reports usage per turn and no model request count" },
  };
}

/**
 * The per-session tool-call limit, enforced the same way on both harnesses (S13, before the
 * development baseline). Claude Code's `--max-turns` counts model requests; Codex has no turn,
 * request or token limit at all (codex-cli 0.180.0: none in `codex exec --help` or its
 * configuration keys). The one quantity both transcripts show as it happens is a tool call
 * starting, so the runner stops a session at the first call past the limit, and both
 * harnesses are held to the same number. `--max-turns` stays on Claude Code as a backstop: a
 * Claude Code request without a tool call ends the session, so it cannot bind first.
 *
 * Counted, once each by ID:
 *   Claude Code  every `tool_use` block of an assistant message
 *   Codex        every item that is a tool call (MCP call, shell command, web search, file
 *                change) or of a type this parser does not know; messages, reasoning, plans,
 *                errors and code-mode cells (`tool_call`, the exec script whose calls are
 *                counted themselves) are not calls
 * Unavoidable difference: a Codex model in code mode (gpt-6-luna) writes a script that may make
 * several tool calls in one request. Each call it surfaces is counted, so one request can spend
 * several calls; on Claude Code several calls in one request are counted the same way.
 *
 * Returns a function given each transcript line; it returns true once the limit is passed.
 */
export function toolCallLimiter(harness, maxCalls) {
  const seen = new Set();
  // A code-mode cell (tool_call) is not a call: the calls it makes are counted themselves.
  const NOT_CALLS = new Set(["agent_message", "reasoning", "error", "todo_list", "tool_call"]);
  return (line) => {
    if (seen.size > maxCalls) return true;
    if (!line.includes(harness === "codex" ? '"item.' : '"tool_use"')) return false;
    let d;
    try {
      d = JSON.parse(line);
    } catch {
      return false;
    }
    if (harness === "codex") {
      const it = d.item;
      if ((d.type === "item.started" || d.type === "item.completed") && it && !NOT_CALLS.has(it.type)) seen.add(it.id ?? `${d.type}:${seen.size}`);
    } else if (d.type === "assistant") {
      for (const c of d.message?.content ?? []) if (c?.type === "tool_use") seen.add(c.id ?? `anon:${seen.size}`);
    }
    return seen.size > maxCalls;
  };
}

/**
 * The harnesses. Each has:
 *   label, version(cfg)
 *   prepare({ tool, toolId, fx, work, a, systemPrompt, prompt, cfg }) -> { argv, env, cleanup? }
 *   parse(lines, tool) -> { metrics, calls, usage, valid, invalidReason, extra }
 */
export const HARNESSES = {
  "claude-code": {
    label: "Claude Code",
    version: (cfg) => versionLine([cfg.claudeBin, "--version"]),
    prepare({ tool, fx, work, a, systemPrompt, prompt, cfg }) {
      const mcpConfig = join(work, "mcp.json");
      writeFileSync(mcpConfig, JSON.stringify({ mcpServers: tool.mcp(fx) }));
      const argv = [
        cfg.claudeBin, "-p",
        "--model", a.model,
        "--setting-sources", "",
        "--strict-mcp-config", "--mcp-config", mcpConfig,
        "--tools", tool.builtin,
        "--allowedTools", ...tool.allowed,
        "--disable-slash-commands",
        "--no-session-persistence",
        // One more than the shared tool-call limit, so that limit binds first on both harnesses.
        "--max-turns", String(a.maxTurns + 1),
        // Claude Code's own stop on its estimated cost (list API prices; nothing is billed per
        // token on a subscription). A backstop against a runaway session; the tool-call limit
        // (toolCallLimiter) is the limit shared with Codex.
        ...(a.maxBudgetUsd ? ["--max-budget-usd", String(a.maxBudgetUsd)] : []),
        "--output-format", "stream-json", "--verbose",
        "--system-prompt", systemPrompt,
        prompt,
      ];
      return { argv, env: {} };
    },
    parse(lines, tool) {
      const m = measure(lines);
      const { calls, usage } = callsFromClaude(lines);
      const toolsSeen = m.init?.tools ?? [];
      const { init: _init, ...metrics } = m;
      const valid = tool.expectTools(toolsSeen) && !!m.init;
      return {
        metrics,
        calls,
        usage: { ...usage, totalInput: m.totalInputTokens, output: m.outputTokens },
        valid,
        invalidReason: valid ? null : `tool list ${JSON.stringify(toolsSeen)}`,
        // The subscription allowance as reported during the session (agent/usage.mjs).
        extra: { toolsSeen: toolsSeen.length, subscription: claudeLimits(lines) },
      };
    },
  },
  codex: {
    label: "Codex",
    version: (cfg) => versionLine([cfg.codexBin, "--version"]),
    async prepare({ tool, toolId, fx, work, a, systemPrompt, prompt, cfg }) {
      const servers = tool.mcp(fx);
      const names = Object.keys(servers);
      if (names.length > 1) throw new Error(`${toolId}: a Codex run takes one MCP server, got ${names.join(", ")}`);
      const server = names.length ? servers[names[0]] : null;
      if (!server && !cfg.codexSandbox) {
        // A CLI arm needs Codex's shell, which cannot run sandboxed on this host.
        throw new Error(`${toolId} on Codex needs a working shell: set BENCH_CODEX_SANDBOX (an operator decision; docs/benchmarks.md#controls-and-run-plan)`);
      }
      // A fresh CODEX_HOME per run, outside the system temporary directory: under /tmp Codex
      // cannot create the helper binaries its tools use, and warns. HOME is an empty
      // directory inside it, so nothing under the user's own home (~/.agents/skills,
      // ~/.codex) is read.
      mkdirSync(cfg.codexHomeRoot, { recursive: true });
      const home = mkdtempSync(join(cfg.codexHomeRoot, "run-"));
      const userHome = join(home, "home");
      mkdirSync(userHome);
      writeFileSync(join(home, "config.toml"), codexConfig({ model: a.model, systemPrompt, server, sandbox: cfg.codexSandbox ?? "read-only", effort: cfg.codexEffort }));
      const env = { CODEX_HOME: home, HOME: userHome };
      if (cfg.codexAuth !== "api-key") {
        env.OPENAI_API_KEY = "";
        env.CODEX_API_KEY = "";
      }
      // Ask the real binary, offline, whether it accepts this configuration and what the model
      // would see, once per tool (codex-check.mjs). The check never has credentials. A failed
      // check fails the run before any model request.
      if (!CODEX_CHECKS.has(toolId)) {
        const checkEnv = { ...env, OPENAI_API_KEY: "", CODEX_API_KEY: "" };
        const result = await codexCheck({ codexBin: cfg.codexCheckBin ?? cfg.codexBin, env: checkEnv, cwd: work, systemPrompt, expectServer: !!server, codexHome: home });
        CODEX_CHECKS.set(toolId, result);
      }
      const check = CODEX_CHECKS.get(toolId);
      if (!check.ok) {
        rmSync(home, { recursive: true, force: true });
        throw new Error(`${toolId} on Codex: configuration check failed: ${check.problems.join("; ")}`);
      }
      // Credentials only on the operator's explicit choice, never for a smoke run or the check.
      if (cfg.codexAuth === "chatgpt-login") {
        const src = join(homedir(), ".codex", "auth.json");
        if (!existsSync(src)) {
          rmSync(home, { recursive: true, force: true });
          throw new Error(`BENCH_CODEX_AUTH=chatgpt-login but ${src} does not exist`);
        }
        symlinkSync(src, join(home, "auth.json"));
      }
      const argv = [
        cfg.codexBin, "--strict-config", "exec",
        "--json",
        "--ephemeral",
        "--skip-git-repo-check",
        "-C", work,
        "-m", a.model,
        prompt,
      ];
      return { argv, env, stdin: "ignore", cleanup: () => rmSync(home, { recursive: true, force: true }) };
    },
    parse(lines, _tool, _toolId, { stoppedByRunner = false } = {}) {
      const p = parseCodex(lines);
      // Valid: the thread started, every MCP call went to the server under test, and no turn
      // failed. Codex has no event listing the model's tools; the job's manifest records what
      // Codex loaded (agent/codex-check.mjs, codexChecks() in the manifest), and shell calls are
      // counted, not invalidating. A failed turn (sign-in, the service's connection, a provider
      // error) is the harness failing, not the agent: invalid, so it neither lowers the tool's
      // success rate nor resets the job's invalid-session stop. A turn the runner itself stopped
      // (time or tool-call limit) keeps its out-of-budget outcome instead.
      const foreign = p.calls.filter((c) => c.server && c.server !== "browser");
      const turnFailed = p.failed !== null && !stoppedByRunner;
      const valid = p.started && foreign.length === 0 && !turnFailed;
      const invalidReason = valid
        ? null
        : !p.started
          ? "codex did not start a thread"
          : foreign.length
            ? `calls to other MCP servers: ${[...new Set(foreign.map((c) => c.server))].join(", ")}`
            : `codex turn failed: ${String(p.failed).slice(0, 300)}`;
      return {
        metrics: p.metrics,
        calls: p.calls,
        usage: p.usage,
        valid,
        invalidReason,
        extra: { unknownItems: p.unknownItems, unknownItemTypes: p.unknownItemTypes, unfinishedCalls: p.unfinishedCalls, codeCells: p.codeCells, codeCellsByTool: p.codeCellsByTool, unmeasured: p.unmeasured },
      };
    },
  },
};

function versionLine(argv) {
  const r = spawnSync(argv[0], argv.slice(1), { encoding: "utf8", timeout: 30000 });
  return r.status === 0 ? r.stdout.trim().split("\n")[0] : `unavailable (${(r.stderr || r.error?.message || "").trim().slice(0, 200)})`;
}

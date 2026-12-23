// Reads one agent run's stream-json transcript into the measured quantities (test-only,
// never shipped). Moved out of agent/run.mjs unchanged, so the node test can run it on
// synthetic transcripts. New here: `hasResult` (whether the CLI reported a final result;
// without one, the final report is unknown) and `toolResults` (error codes and waitedMs
// from every tool result, for the verification measures in lib/measures.mjs).

import { callRoleOf, parseEnvelope } from "./measures.mjs";

/** The text of a tool_result block: a string, or the text items of a content array. */
function resultText(content) {
  if (typeof content === "string") return content;
  if (!Array.isArray(content)) return "";
  return content
    .filter((c) => c && c.type === "text" && typeof c.text === "string")
    .map((c) => c.text)
    .join("");
}

/** Read the stream-json transcript (one JSON object per line) into the measured quantities. */
export function measure(lines) {
  const ids = new Set();
  let toolCalls = 0;
  let toolResultBytes = 0;
  let init = null;
  let result = null;
  let lastText = "";
  const toolResults = [];
  // tool_use id -> tool name and arguments, so each result can say which call produced it (a
  // verification claim counts only for a committing act or batch, see measures.mjs callRoleOf).
  const toolNames = new Map();
  const toolInputs = new Map();
  for (const line of lines) {
    let d;
    try {
      d = JSON.parse(line);
    } catch {
      continue;
    }
    if (d.type === "system" && d.subtype === "init") init = d;
    if (d.type === "assistant" && d.message) {
      if (d.message.id) ids.add(d.message.id);
      for (const c of d.message.content ?? []) {
        if (c.type === "tool_use") {
          toolCalls += 1;
          if (typeof c.id === "string") {
            toolNames.set(c.id, c.name ?? null);
            toolInputs.set(c.id, c.input ?? null);
          }
        }
        if (c.type === "text") lastText = c.text;
      }
    }
    if (d.type === "user" && d.message && Array.isArray(d.message.content)) {
      for (const c of d.message.content) {
        if (c.type !== "tool_result") continue;
        const body = typeof c.content === "string" ? c.content : JSON.stringify(c.content ?? "");
        toolResultBytes += Buffer.byteLength(body, "utf8");
        // The reader keeps no per-call duration, so ms is null here.
        const env = parseEnvelope(resultText(c.content));
        const tool = toolNames.get(c.tool_use_id) ?? null;
        const role = callRoleOf(tool, toolInputs.get(c.tool_use_id));
        toolResults.push({ tool, code: env.code, waitedMs: env.waitedMs, ms: null, effect: env.effect, role });
      }
    }
    if (d.type === "result") result = d;
  }
  const u = result?.usage ?? {};
  return {
    init,
    modelRequests: ids.size,
    toolCalls,
    toolResultBytes,
    inputTokens: u.input_tokens ?? null,
    cacheWriteTokens: u.cache_creation_input_tokens ?? null,
    cacheReadTokens: u.cache_read_input_tokens ?? null,
    outputTokens: u.output_tokens ?? null,
    totalInputTokens: u.input_tokens == null ? null : u.input_tokens + (u.cache_creation_input_tokens ?? 0) + (u.cache_read_input_tokens ?? 0),
    costUsd: result?.total_cost_usd ?? null,
    numTurns: result?.num_turns ?? null,
    durationMs: result?.duration_ms ?? null,
    // Time the CLI spent waiting on model requests (its own report), apart from tool time.
    apiMs: result?.duration_api_ms ?? null,
    resultSubtype: result?.subtype ?? null,
    hasResult: result !== null,
    finalText: (result?.result ?? lastText ?? "").slice(-2000),
    toolResults,
  };
}

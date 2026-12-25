// Normalized tool calls and per-request usage from a harness transcript (S13 increment 2;
// test-only, never shipped). lib/replacement.mjs measures runs from this one shape, so the
// Claude Code and Codex harnesses are measured by the same rules.
//
// A call: { tool, args, isError, code, reason, text }
//   tool    the name the model saw, without the host's prefix for the MCP server under test
//           (`mcp__browser__schlub_act` -> `schlub_act`); a shell call is `shell` with
//           args.command a string (Claude Code's Bash tool, Codex's command execution)
//   isError the result was an error (the host's flag, an MCP isError, a Schlub envelope with
//           ok:false, or a non-zero shell exit)
//   code    Schlub's error code, reason its detail.reason, when the result is an envelope
//   text    at most TEXT_CAP characters of the result, kept in memory for the outcome rules
//           (net errors); never written to a row
//
// Usage: { requests: [{ id, input, output }] | null, totalInput, output, modelRequests }
// The per-request figures calibrate the token split (replacement.mjs tokenAttribution). The
// run's totals come from the harness's final report where it has one (transcript.mjs), which
// the runner passes in place of these sums.

import { parseEnvelope } from "./measures.mjs";

const TEXT_CAP = 300;

/** The text of a tool_result block: a string, or the text items of a content array. */
function resultText(content) {
  if (typeof content === "string") return content;
  if (!Array.isArray(content)) return "";
  return content
    .filter((c) => c && c.type === "text" && typeof c.text === "string")
    .map((c) => c.text)
    .join("");
}

/** Strip the host's prefix for an MCP tool: `mcp__<server>__<tool>` -> `<tool>`. */
export function bareToolName(name) {
  if (typeof name !== "string") return null;
  const m = /^mcp__[^_]+(?:_[^_]+)*?__(.+)$/.exec(name);
  return m ? m[1] : name;
}

/** Envelope details a rule needs, from a result's text. */
function envelopeFacts(text) {
  const env = parseEnvelope(text);
  if (!env.envelope) return { envelope: false, ok: null, code: null, reason: null };
  let reason = null;
  try {
    reason = JSON.parse(text)?.error?.detail?.reason ?? null;
  } catch {
    reason = null;
  }
  return { envelope: true, ok: env.ok, code: env.code, reason: typeof reason === "string" ? reason : null };
}

/**
 * Claude Code stream-json (`--output-format stream-json --verbose`) to calls and usage.
 * Each assistant event carries one content block of one model request, with that request's
 * usage repeated; requests are counted once by message ID.
 */
export function callsFromClaude(lines) {
  const calls = [];
  const byId = new Map();
  const requests = new Map();
  for (const line of lines) {
    let d;
    try {
      d = JSON.parse(line);
    } catch {
      continue;
    }
    if (d.type === "assistant" && d.message) {
      const id = d.message.id;
      const u = d.message.usage;
      if (id && u) {
        // One request's blocks arrive as separate events with its usage repeated; the
        // output count can grow across them, so the largest value is kept.
        const input = (u.input_tokens ?? 0) + (u.cache_creation_input_tokens ?? 0) + (u.cache_read_input_tokens ?? 0);
        const prev = requests.get(id);
        requests.set(id, { id, input: Math.max(prev?.input ?? 0, input), output: Math.max(prev?.output ?? 0, u.output_tokens ?? 0) });
      }
      for (const c of d.message.content ?? []) {
        if (c.type !== "tool_use") continue;
        const tool = c.name === "Bash" ? "shell" : bareToolName(c.name);
        const call = { tool, args: c.input ?? null, isError: false, code: null, reason: null, text: "" };
        calls.push(call);
        if (typeof c.id === "string") byId.set(c.id, call);
      }
    }
    if (d.type === "user" && d.message && Array.isArray(d.message.content)) {
      for (const c of d.message.content) {
        if (c.type !== "tool_result") continue;
        const call = byId.get(c.tool_use_id);
        if (!call) continue;
        const text = resultText(c.content);
        const env = envelopeFacts(text);
        call.isError = c.is_error === true || env.ok === false;
        call.code = env.code;
        call.reason = env.reason;
        call.text = text.slice(0, TEXT_CAP);
      }
    }
  }
  const reqs = [...requests.values()];
  return {
    calls,
    usage: {
      // Per-request usage is present in every Claude Code version this bench has run.
      requests: reqs.length ? reqs : null,
      totalInput: reqs.length ? reqs.reduce((s, r) => s + r.input, 0) : null,
      output: reqs.length ? reqs.reduce((s, r) => s + r.output, 0) : null,
      modelRequests: reqs.length,
    },
  };
}

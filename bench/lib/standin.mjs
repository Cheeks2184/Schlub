// Scripted stand-in agent for the harness smoke (S13 increment 2; test-only, never shipped).
//
// fake-claude.mjs and fake-codex.mjs call this when BENCH_STANDIN_DRIVE=1. It makes no model
// request. It starts the browser tool exactly as the harness configured it (the MCP server from
// the harness's own config, or the agent-browser CLI through a shell), lists its tools, makes a
// fixed two-call plan (open the task's address, then read the page), and returns what happened
// so the caller can print a transcript in its harness's format. That exercises, end to end and
// without inference, the parts a model run depends on: the tool wiring, the server starting
// and reaching the fixture, the transcript parser, the measures, the grader and the report.
//
// Scripted sessions (BENCH_STANDIN_DRIVE=script): instead of the fixed plan, the stand-in runs the
// session that BENCH_STANDIN_SCRIPT holds for the prompt it was given, and ends with that
// session's final message. This is how the grading preflight (agent/preflight.mjs) sends known
// right and wrong work through the real harness. The file is { sessions: [session] }:
//   prompt  the user message with the page's address replaced by {{url}}
//   path    that address without its origin
//   steps   in order: { call, args } a tool call on the browser server; { request: { path, method,
//           headers, body } } an HTTP request to the page's own origin, which the transcript does
//           not show; { plan: true } the fixed open-and-read plan. {{url}} and {{origin}} in any
//           text are filled in
//   final   the final message
//   tokens  multiplies the synthetic usage, so a test can make one tool dearer than another
//
// Usage numbers in the transcripts it produces are synthetic and marked so (`standin: true` in
// the final event): a smoke row's token figures mean nothing.

import { readFileSync } from "node:fs";
import { spawnSync } from "node:child_process";
import { McpStdioClient } from "./mcp-client.mjs";

/** The first http(s) address in the task prompt: the page the task opens. */
export function taskUrl(prompt) {
  const m = /https?:\/\/[^\s)]+/.exec(String(prompt ?? ""));
  return m ? m[0].replace(/[.,]$/, "") : null;
}

/** The fixed plan for a tool, by the names it lists: [{ name, args }] with `url` filled in. */
export function planFor(toolNames, url) {
  const has = (n) => toolNames.includes(n);
  if (has("schlub_navigate")) return [{ name: "schlub_navigate", args: { kind: "go", url } }, { name: "schlub_observe", args: { view: "semantic" } }];
  if (has("browser_navigate")) return [{ name: "browser_navigate", args: { url } }, { name: "browser_snapshot", args: {} }];
  // Chrome DevTools MCP routes page tools by page id; new_page opens and selects the page.
  if (has("new_page")) return [{ name: "new_page", args: { url } }, { name: "take_snapshot", args: {}, needsPageId: true }];
  throw new Error(`stand-in has no plan for tools ${toolNames.slice(0, 8).join(", ")}`);
}

/** The id of the selected page in a Chrome DevTools MCP page list ("2: http://... [selected]"). */
export function selectedPageId(text) {
  const m = /^\s*(\d+):.*\[selected\]/m.exec(String(text ?? ""));
  return m ? Number(m[1]) : null;
}

/**
 * The scripted session for a prompt, or null in the other modes. Exactly one must match: a session
 * run for the wrong task would still produce a graded row.
 */
export function scriptedSession(prompt, env = process.env) {
  if (env.BENCH_STANDIN_DRIVE !== "script") return null;
  const url = taskUrl(prompt);
  const { sessions } = JSON.parse(readFileSync(env.BENCH_STANDIN_SCRIPT, "utf8"));
  const u = new URL(url);
  const key = String(prompt).replace(url, "{{url}}");
  const hits = sessions.filter((x) => x.prompt === key && x.path === u.pathname + u.search);
  if (hits.length !== 1) throw new Error(`${hits.length} scripted sessions match this prompt, not one`);
  return hits[0];
}

/** `{{url}}` and `{{origin}}` filled in, in every string of a value. */
function fill(v, url) {
  if (typeof v === "string") return v.replaceAll("{{url}}", url).replaceAll("{{origin}}", new URL(url).origin);
  if (Array.isArray(v)) return v.map((x) => fill(x, url));
  return v && typeof v === "object" ? Object.fromEntries(Object.entries(v).map(([k, x]) => [k, fill(x, url)])) : v;
}

/** One scripted HTTP request to the page's origin. A refused one ends the stand-in: the script is wrong. */
async function request(r, url) {
  const target = new URL(r.path, url);
  if (target.origin !== new URL(url).origin) throw new Error("a scripted request may only reach the page's own origin");
  const res = await fetch(target, { method: r.method ?? "POST", headers: r.headers, body: r.body });
  if (!res.ok) throw new Error(`a scripted request was answered HTTP ${res.status}`);
  await res.arrayBuffer();
}

/**
 * Drive an MCP server: { argv, env } as configured. Returns { toolNames, steps: [{ name, args,
 * text, isError }] }. The server is always stopped.
 */
export async function driveMcp({ argv, env = {}, url, session = null }) {
  const client = new McpStdioClient({ argv, env: { ...process.env, ...env }, name: "standin" });
  client.start();
  try {
    await client.initialize();
    const list = await client.listTools();
    const toolNames = (list.tools ?? []).map((t) => t.name);
    const steps = [];
    let pageId = null;
    const call = async (name, args) => {
      const r = await client.callTool(name, args, 60000);
      steps.push({ name, args, text: r.text, isError: r.isError });
      pageId = selectedPageId(r.text) ?? pageId;
    };
    const plan = async () => {
      for (const step of planFor(toolNames, url)) await call(step.name, step.needsPageId && pageId !== null ? { ...step.args, pageId } : step.args);
    };
    for (const step of fill(session?.steps ?? [{ plan: true }], url)) {
      if (step.plan) await plan();
      else if (step.request) await request(step.request, url);
      else await call(step.call, step.args);
    }
    return { toolNames, steps };
  } finally {
    await client.close();
  }
}

/** Drive the agent-browser CLI through a shell, as the agent would: open, then snapshot. */
export async function driveCli({ bin = "agent-browser", url, env = {}, session = null }) {
  const steps = [];
  const plan = () => {
    for (const command of [`${bin} open ${url}`, `${bin} snapshot`]) {
      const r = spawnSync("/bin/sh", ["-c", command], { encoding: "utf8", timeout: 60000, env: { ...process.env, ...env } });
      steps.push({ name: "shell", args: { command }, text: `${r.stdout ?? ""}${r.stderr ?? ""}`, isError: r.status !== 0, exitCode: r.status });
    }
  };
  for (const step of fill(session?.steps ?? [{ plan: true }], url)) {
    if (step.plan) plan();
    else if (step.request) await request(step.request, url);
    else throw new Error("a scripted tool call needs an MCP server");
  }
  spawnSync("/bin/sh", ["-c", `${bin} close`], { timeout: 15000, env: { ...process.env, ...env } });
  return { toolNames: ["shell"], steps };
}

/** The final message of the fixed plan. It never claims the task was done. */
export const STANDIN_FINAL = "Stand-in run: scripted calls only, no model was called.\nRESULT: failed";

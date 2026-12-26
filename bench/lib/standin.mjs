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
// Usage numbers in the transcripts it produces are synthetic and marked so (`standin: true` in
// the final event): a smoke row's token figures mean nothing.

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
 * Drive an MCP server: { argv, env } as configured. Returns { toolNames, steps: [{ name, args,
 * text, isError }] }. The server is always stopped.
 */
export async function driveMcp({ argv, env = {}, url }) {
  const client = new McpStdioClient({ argv, env: { ...process.env, ...env }, name: "standin" });
  client.start();
  try {
    await client.initialize();
    const list = await client.listTools();
    const toolNames = (list.tools ?? []).map((t) => t.name);
    const steps = [];
    let pageId = null;
    for (const step of planFor(toolNames, url)) {
      const args = step.needsPageId && pageId !== null ? { ...step.args, pageId } : step.args;
      const r = await client.callTool(step.name, args, 60000);
      steps.push({ name: step.name, args, text: r.text, isError: r.isError });
      pageId = selectedPageId(r.text) ?? pageId;
    }
    return { toolNames, steps };
  } finally {
    await client.close();
  }
}

/** Drive the agent-browser CLI through a shell, as the agent would: open, then snapshot. */
export function driveCli({ bin = "agent-browser", url, env = {} }) {
  const steps = [];
  for (const command of [`${bin} open ${url}`, `${bin} snapshot`]) {
    const r = spawnSync("/bin/sh", ["-c", command], { encoding: "utf8", timeout: 60000, env: { ...process.env, ...env } });
    steps.push({ name: "shell", args: { command }, text: `${r.stdout ?? ""}${r.stderr ?? ""}`, isError: r.status !== 0, exitCode: r.status });
  }
  spawnSync("/bin/sh", ["-c", `${bin} close`], { timeout: 15000, env: { ...process.env, ...env } });
  return { toolNames: ["shell"], steps };
}

/** The final message every stand-in run ends with. It never claims the task was done. */
export const STANDIN_FINAL = "Stand-in run: scripted calls only, no model was called.\nRESULT: failed";

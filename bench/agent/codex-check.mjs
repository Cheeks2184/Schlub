// Offline check of a Codex run's configuration (S13 increment 2; test-only, never shipped).
//
// Codex exec has no event that lists the tools the model was given, so before the first run
// of each browser tool in a job the harness asks the real `codex` binary, with that run's own
// isolated CODEX_HOME and HOME, two questions that need no credentials and make no model
// request:
//
//   1. `codex --strict-config app-server`: does Codex accept every key the harness wrote?
//      (`--strict-config` is refused by `codex debug` and `codex mcp`; the app server takes it
//      and names any unknown field.) Then `mcpServerStatus/list`: which MCP servers Codex
//      started and the tools each gave it. This is the only place a server that publishes no
//      instructions (Playwright MCP, Chrome DevTools MCP) can be seen loaded.
//   2. `codex debug prompt-input`: the model-visible prompt as JSON, built exactly as a turn
//      would build it: the built-in tools, the base prompt, skills and the deferred namespaces.
//
// From (2) it records what the model would see and refuses a configuration that leaks
// anything the benchmark must control:
//   - the base prompt must appear verbatim as a developer message (developer_instructions);
//   - the only MCP server must be `browser`, with at least one tool (none, for a CLI arm);
//   - no sub-agent tools (`[agents] enabled = false`): a sub-agent's requests would not be
//     in the run's transcript;
//   - every skill root must sit inside the run's CODEX_HOME: Codex also reads the user's
//     `~/.agents/skills`, which an isolated HOME removes.
//
// Facts this rests on were observed with codex-cli 0.180.0, first with gpt-6.3-astra and then
// with gpt-6-luna, the benchmark's Codex model (S13, docs/benchmarks.md#harnesses-as-run). A later CLI may render differently; the
// check then fails closed and names what it could not find.

import { spawn, spawnSync } from "node:child_process";
import { createHash } from "node:crypto";

const INIT = { jsonrpc: "2.0", id: 1, method: "initialize", params: { clientInfo: { name: "schlub-bench-check", title: null, version: "1" }, capabilities: null } };

/** Strip ANSI colour codes from a log line. */
const plain = (s) => String(s ?? "").replace(/\x1b\[[0-9;]*m/g, "");

/**
 * Read a `codex debug prompt-input` rendering: tool namespaces and their tools, the deferred
 * namespaces named in the `<tools>` section, skill roots, developer texts and sizes.
 */
export function readPromptInput(items) {
  if (!Array.isArray(items)) throw new Error("prompt-input is not a JSON list");
  const extra = items.find((i) => i && i.type === "additional_tools");
  const namespaces = {};
  for (const ns of extra?.tools ?? []) namespaces[ns.name] = (ns.tools ?? []).map((t) => t.name);
  const texts = (role) => items.filter((i) => i && i.role === role && Array.isArray(i.content)).flatMap((i) => i.content.map((c) => String(c.text ?? "")));
  const developer = texts("developer");
  const toolsSection = developer.find((t) => t.startsWith("<tools>")) ?? "";
  const deferred = [...toolsSection.matchAll(/^- ([A-Za-z0-9_]+):/gm)].map((m) => m[1]);
  const skillsSection = developer.find((t) => t.startsWith("<skills_instructions>")) ?? "";
  const skillRoots = [...skillsSection.matchAll(/^- `r\d+` = `([^`]+)`/gm)].map((m) => m[1]);
  const skills = [...skillsSection.matchAll(/^- ([A-Za-z0-9_.-]+): \(file:/gm)].map((m) => m[1]);
  const toolBytes = extra ? Buffer.byteLength(JSON.stringify(extra.tools ?? [])) : 0;
  return {
    namespaces,
    deferred,
    skillRoots,
    skills,
    developer,
    sections: developer.map((t) => (/^<([a-z_ ]+)>/.exec(t)?.[1] ?? "text")),
    toolDefinitionBytes: toolBytes,
    developerBytes: developer.reduce((n, t) => n + Buffer.byteLength(t), 0),
    toolsSha256: createHash("sha256").update(JSON.stringify(extra?.tools ?? [])).digest("hex"),
  };
}

/** The problems with a rendering, by the rules in the header. Empty when it passes. */
export function promptProblems(r, { systemPrompt, codexHome }) {
  const p = [];
  if (!r.developer.includes(systemPrompt)) p.push("the base prompt is not a developer message (developer_instructions was not applied)");
  const mcp = r.deferred.filter((n) => n.startsWith("mcp__")).concat(Object.keys(r.namespaces).filter((n) => n.startsWith("mcp__")));
  const others = [...new Set(mcp.filter((n) => n !== "mcp__browser"))];
  if (others.length) p.push(`other MCP servers are visible: ${others.join(", ")}`);
  if (r.namespaces.collaboration) p.push(`sub-agent tools are visible: ${r.namespaces.collaboration.join(", ")}`);
  const outside = r.skillRoots.filter((root) => !root.startsWith(codexHome));
  if (outside.length) p.push(`skills are read from outside the run's CODEX_HOME: ${outside.length} root(s)`);
  return p;
}

/**
 * The app server, held open for one `initialize` and one `mcpServerStatus/list`. Returns
 * { answered, status, signal, error, servers: [{ name, tools: [names], toolDefinitionBytes,
 * error }] }. It is stopped as soon as the list arrives, or at the deadline.
 */
export function appServerStatus({ codexBin, env, cwd, timeoutMs = 120000 }) {
  return new Promise((resolve) => {
    // Its own process group: the app server starts the MCP server (and that a browser), and
    // stopping only the app server would leave them running.
    const child = spawn(codexBin, ["--strict-config", "app-server"], { env, cwd, stdio: ["pipe", "pipe", "pipe"], detached: true });
    let out = "";
    let err = "";
    let list = null;
    let initOk = false;
    let done = false;
    const finish = (status, signal) => {
      if (done) return;
      done = true;
      clearTimeout(timer);
      const group = (sig) => {
        try {
          process.kill(-child.pid, sig);
        } catch {}
      };
      try {
        child.stdin.end();
      } catch {}
      group("SIGTERM");
      setTimeout(() => group("SIGKILL"), 3000).unref();
      const errLines = plain(err).split("\n").filter((l) => /^Error:|unknown configuration field/.test(l.trim()));
      const servers = (list?.result?.data ?? list?.result?.servers ?? []).map((sv) => {
        const tools = sv.tools ?? {};
        const names = Array.isArray(tools) ? tools.map((t) => t.name) : Object.keys(tools);
        return { name: sv.name, tools: names.sort(), toolDefinitionBytes: Buffer.byteLength(JSON.stringify(tools)), error: sv.toolsError ? JSON.stringify(sv.toolsError).slice(0, 300) : null };
      });
      resolve({ answered: initOk && !!list?.result, status, signal, error: errLines.join(" ").slice(0, 500) || (list?.error ? JSON.stringify(list.error).slice(0, 300) : null), servers });
    };
    const timer = setTimeout(() => finish(null, "deadline"), timeoutMs);
    const send = (o) => child.stdin.write(JSON.stringify(o) + "\n");
    child.on("error", (e) => {
      err += `\nError: ${e.message}`;
      finish(null, null);
    });
    child.on("exit", (code, signal) => finish(code, signal));
    child.stderr.setEncoding("utf8");
    child.stderr.on("data", (c) => (err = (err + c).slice(-8000)));
    child.stdout.setEncoding("utf8");
    child.stdout.on("data", (c) => {
      out += c;
      let i;
      while ((i = out.indexOf("\n")) >= 0) {
        const line = out.slice(0, i).trim();
        out = out.slice(i + 1);
        let m;
        try {
          m = JSON.parse(line);
        } catch {
          continue;
        }
        if (m.id === 1) {
          initOk = !!m.result;
          if (!initOk) return finish(null, null);
          send({ jsonrpc: "2.0", method: "initialized", params: {} });
          send({ jsonrpc: "2.0", id: 2, method: "mcpServerStatus/list", params: { detail: "full" } });
        } else if (m.id === 2) {
          list = m;
          finish(0, null);
        }
      }
    });
    send(INIT);
  });
}

/**
 * Run both checks with the run's environment. Returns { ok, problems, strict, servers,
 * prompt } where `prompt` is what the model would see, without the developer texts (they
 * hold the base prompt). Once per tool per job, from the Codex harness's prepare().
 */
export async function codexCheck({ codexBin, env, cwd, systemPrompt, expectServer, codexHome, timeoutMs = 120000 }) {
  const problems = [];
  const fullEnv = { ...process.env, ...env };
  const st = await appServerStatus({ codexBin, env: fullEnv, cwd, timeoutMs });
  const strict = { ok: st.answered && !st.error, status: st.status, signal: st.signal, error: st.error };
  if (!strict.ok) problems.push(`codex --strict-config app-server did not accept the configuration: ${st.error ?? `exit ${st.status} ${st.signal ?? ""}`.trim()}`);
  else {
    const others = st.servers.filter((sv) => sv.name !== "browser").map((sv) => sv.name);
    if (others.length) problems.push(`other MCP servers are loaded: ${others.join(", ")}`);
    const browser = st.servers.find((sv) => sv.name === "browser");
    if (expectServer && !browser?.tools.length) problems.push(`the browser server gave Codex no tools${browser?.error ? `: ${browser.error}` : ""}`);
    if (!expectServer && browser) problems.push("an MCP server is loaded on a CLI arm");
  }

  const r = spawnSync(codexBin, ["debug", "prompt-input", "Configuration check."], { env: fullEnv, cwd, timeout: timeoutMs, encoding: "utf8", maxBuffer: 16 << 20 });
  let prompt = null;
  if (r.status !== 0) {
    problems.push(`codex debug prompt-input failed: ${plain(r.stderr).trim().split("\n").slice(-2).join(" ").slice(0, 400) || `exit ${r.status} ${r.signal ?? ""}`}`);
  } else {
    try {
      const read = readPromptInput(JSON.parse(r.stdout));
      problems.push(...promptProblems(read, { systemPrompt, codexHome }));
      const { developer, ...rest } = read;
      prompt = rest;
    } catch (e) {
      problems.push(`codex debug prompt-input output unreadable: ${e.message}`);
    }
  }
  return { ok: problems.length === 0, problems, strict, servers: st.servers, prompt };
}

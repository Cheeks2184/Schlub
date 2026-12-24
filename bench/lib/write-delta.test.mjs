// Unit tests for the write-delta measures (test-only, never shipped). Synthetic transcripts only.
//
// The measures (measures.mjs writeDeltaFields, transcript.mjs measure) count, per Schlub run, the
// writing acts, the acts whose result carried a delta, and the observes right after a write. Each
// block states its control: "positive" is an arm excerpt with a delivered delta and must count it;
// "negative" is a default run, an explicit `return`, or a non-writing act, and must not count one.
// The transcript shapes below were checked against a real job's stream-json (0ef8047, agent+write-delta,
// T1 seed 1): the act's input carries `kind` and an optional `return`, and the delta sits at
// tool_result -> data.view.view === "delta".
//
// Run with `cd bench && npm test`.

import { test, describe } from "node:test";
import assert from "node:assert/strict";
import { readFileSync, mkdtempSync, mkdirSync, writeFileSync, rmSync, readdirSync } from "node:fs";
import { join, dirname } from "node:path";
import { tmpdir } from "node:os";
import { fileURLToPath } from "node:url";

import { measure } from "./transcript.mjs";
import { summarizeRows, toMarkdown } from "./agent-report.mjs";
import { compareArms, compareMarkdown } from "./compare.mjs";
import { recountJob } from "./recount.mjs";
import {
  ACT_KINDS,
  WRITING_KINDS,
  NON_WRITING_KINDS,
  carriesDelta,
  isWritingAct,
  writeDeltaFields,
  writeDeltaSummary,
  hasSchlubTools,
} from "./measures.mjs";

const HERE = dirname(fileURLToPath(import.meta.url));
const REQUEST_RS = join(HERE, "..", "..", "src", "protocol", "request.rs");

const ACT = "mcp__browser__schlub_act";
const OBSERVE = "mcp__browser__schlub_observe";
const NAVIGATE = "mcp__browser__schlub_navigate";
const SCHLUB_INIT = { type: "system", subtype: "init", tools: [ACT, OBSERVE, NAVIGATE, "mcp__browser__schlub_batch"] };

// Envelopes shaped like Schlub's (docs/interface.md; src/browser/act.rs after_payload).
const SUMMARY_ACT = JSON.stringify({
  v: 1, id: "a", ok: true, session: "s1", tab: "t1", seq: 3, effect: "dispatched", elapsedMs: 90,
  data: { changed: true, document: "d1", navigated: false, target: { name: "Delete", ref: "e64", role: "button", source: "untrusted_page" }, url: "http://127.0.0.1/s3/list" },
  warnings: [],
});
const DELTA_ACT = JSON.stringify({
  v: 1, id: "a", ok: true, session: "s1", tab: "t1", seq: 4, effect: "verified", elapsedMs: 120,
  data: {
    target: { name: "Delete", ref: "e64", role: "button", source: "untrusted_page" },
    view: { source: "untrusted_page", view: "delta", url: "http://127.0.0.1/s3/list", document: "d1", base: "r4", revision: "r5", unchanged: false, added: [{ at: 5, in: "Item 0048", name: "Delete", ref: "e89", role: "button" }], removed: [], changed: [] },
  },
  warnings: [],
});
// A fresh view (a new document, or no earlier view) is a view of its own kind, not a delta.
const FRESH_VIEW_ACT = JSON.stringify({ v: 1, id: "a", ok: true, effect: "dispatched", data: { view: { source: "untrusted_page", view: "semantic", revision: "r1" } }, warnings: [] });
const FAILED_ACT = JSON.stringify({
  v: 1, id: "a", ok: false, session: "s1", tab: "t1", seq: 5, effect: "none", elapsedMs: 9996,
  error: { code: "not_found", phase: "resolve", retryable: false, next: "observe", message: "No element was found." },
});
const OBSERVE_RESULT = JSON.stringify({ v: 1, id: "o", ok: true, effect: "none", data: { view: { source: "untrusted_page", view: "semantic", revision: "r6" } } });
const NAVIGATE_RESULT = JSON.stringify({ v: 1, id: "n", ok: true, effect: "verified", data: { navigated: true } });

/**
 * Stream-json lines for a sequence of tool calls, in call order. Each step is { name, input,
 * result, blocks }: `result` is the tool result text (omitted: no result recorded), and `blocks`
 * sends it as a content array instead of a string (both shapes occur).
 */
function run(steps, { init = SCHLUB_INIT } = {}) {
  const lines = init ? [JSON.stringify(init)] : [];
  steps.forEach((s, i) => {
    const id = `u${i}`;
    lines.push(JSON.stringify({ type: "assistant", message: { id: `m${i}`, content: [{ type: "tool_use", id, name: s.name, input: s.input ?? {} }] } }));
    if (s.result !== undefined) {
      const content = s.blocks ? [{ type: "text", text: s.result }] : s.result;
      lines.push(JSON.stringify({ type: "user", message: { content: [{ type: "tool_result", tool_use_id: id, content }] } }));
    }
  });
  lines.push(JSON.stringify({ type: "result", subtype: "success", result: "RESULT: done", usage: { input_tokens: 1, output_tokens: 1 } }));
  return lines;
}

const pick = (m) => ({
  writingActs: m.writingActs,
  deltasDelivered: m.deltasDelivered,
  observeAfterWrite: m.observeAfterWrite,
  writeDeltaUnmeasured: m.writeDeltaUnmeasured,
});

describe("positive control", () => {
  test("an arm excerpt with a delivered delta: the write is counted, its delta is counted, the observe after it is counted, the observe after navigation is not", () => {
    const lines = run([
      { name: ACT, input: { kind: "click", target: { ref: "e64" } }, result: DELTA_ACT, blocks: true },
      { name: OBSERVE, input: { view: "semantic" }, result: OBSERVE_RESULT },
      { name: ACT, input: { kind: "fill", target: { ref: "e3" }, text: "x" }, result: DELTA_ACT },
      { name: NAVIGATE, input: { url: "http://127.0.0.1/s3" }, result: NAVIGATE_RESULT },
      { name: OBSERVE, input: { view: "semantic" }, result: OBSERVE_RESULT },
    ]);
    const m = measure(lines);
    assert.equal(m.writingActs, 2);
    assert.equal(m.deltasDelivered, 2);
    assert.equal(m.observeAfterWrite, 1);
    assert.equal(m.writeDeltaUnmeasured, null);
    // The existing measures are unchanged by the new fields.
    assert.equal(m.toolCalls, 5);
    assert.equal(m.toolResults.length, 5);
  });

  test("carriesDelta is true only for a view whose kind is delta", () => {
    assert.equal(carriesDelta(DELTA_ACT), true);
    assert.equal(carriesDelta(SUMMARY_ACT), false);
    assert.equal(carriesDelta(FRESH_VIEW_ACT), false, "a fresh view is not a delta");
    assert.equal(carriesDelta("Clicked the button."), false, "plain text carries no delta");
    assert.equal(carriesDelta(undefined), false);
  });
});

describe("negative control", () => {
  test("a default run: a writing act answered with a summary delivers no delta, and the observe after it is still counted", () => {
    const m = measure(
      run([
        { name: ACT, input: { kind: "click", target: { ref: "e64" } }, result: SUMMARY_ACT },
        { name: OBSERVE, input: { view: "semantic" }, result: OBSERVE_RESULT },
      ]),
    );
    assert.equal(m.writingActs, 1);
    assert.equal(m.deltasDelivered, 0);
    assert.equal(m.observeAfterWrite, 1);
  });

  test("an explicit `return: summary` gets a summary even in the arm, so it is a write without a delivered delta", () => {
    const m = measure(run([{ name: ACT, input: { kind: "click", target: { ref: "e64" }, return: "summary" }, result: SUMMARY_ACT }]));
    assert.equal(m.writingActs, 1);
    assert.equal(m.deltasDelivered, 0);
  });

  test("an explicit `return: delta` that carries a delta is a delivered delta, however it was requested", () => {
    const m = measure(run([{ name: ACT, input: { kind: "click", target: { ref: "e64" }, return: "delta" }, result: DELTA_ACT }]));
    assert.equal(m.writingActs, 1);
    assert.equal(m.deltasDelivered, 1);
  });

  test("hover, focus and scroll are not writing acts, even when their result carries a delta", () => {
    const m = measure(
      run([
        { name: ACT, input: { kind: "hover", target: { ref: "e1" } }, result: DELTA_ACT },
        { name: ACT, input: { kind: "focus", target: { ref: "e1" } }, result: DELTA_ACT },
        { name: ACT, input: { kind: "scroll", target: { ref: "e2" }, dy: 300 }, result: DELTA_ACT },
        { name: OBSERVE, input: { view: "semantic" }, result: OBSERVE_RESULT },
      ]),
    );
    assert.equal(m.writingActs, 0);
    assert.equal(m.deltasDelivered, 0);
    assert.equal(m.observeAfterWrite, 0, "an observe after a non-writing act is not an observe after a write");
  });

  test("a writing act whose result is a failure is still a writing act, and delivered no delta", () => {
    const m = measure(run([{ name: ACT, input: { kind: "click", target: { ref: "e9" } }, result: FAILED_ACT }, { name: OBSERVE, input: {}, result: OBSERVE_RESULT }]));
    assert.equal(m.writingActs, 1);
    assert.equal(m.deltasDelivered, 0);
    assert.equal(m.observeAfterWrite, 1);
  });

  test("a writing act with no recorded result (the run was cut off) counts as not delivered", () => {
    const m = measure(run([{ name: ACT, input: { kind: "fill", target: { ref: "e3" }, text: "x" } }]));
    assert.equal(m.writingActs, 1);
    assert.equal(m.deltasDelivered, 0);
  });

  test("a fresh view on a new document is not a delivered delta", () => {
    const m = measure(run([{ name: ACT, input: { kind: "click", target: { ref: "e1" } }, result: FRESH_VIEW_ACT }]));
    assert.equal(m.writingActs, 1);
    assert.equal(m.deltasDelivered, 0);
  });

  test("the chain only counts the immediately preceding Schlub call: an observe after an observe, or first in the run, is not counted", () => {
    const m = measure(
      run([
        { name: OBSERVE, input: {}, result: OBSERVE_RESULT },
        { name: ACT, input: { kind: "click", target: { ref: "e1" } }, result: DELTA_ACT },
        { name: OBSERVE, input: {}, result: OBSERVE_RESULT },
        { name: OBSERVE, input: {}, result: OBSERVE_RESULT },
      ]),
    );
    assert.equal(m.observeAfterWrite, 1, "only the first observe after the click");
  });

  test("a non-Schlub call between a write and an observe does not hide the write: the chain is over Schlub calls", () => {
    const m = measure(
      run([
        { name: ACT, input: { kind: "click", target: { ref: "e1" } }, result: DELTA_ACT },
        { name: "Bash", input: { command: "true" }, result: "" },
        { name: OBSERVE, input: {}, result: OBSERVE_RESULT },
      ]),
    );
    assert.equal(m.observeAfterWrite, 1);
    assert.equal(m.writingActs, 1, "the Bash call is not an act");
  });

  test("every writing kind is counted and every other kind is not", () => {
    for (const kind of WRITING_KINDS) {
      const input = { kind, target: { ref: "e1" } };
      assert.equal(measure(run([{ name: ACT, input, result: DELTA_ACT }])).writingActs, 1, `${kind} is a writing act`);
    }
    for (const kind of NON_WRITING_KINDS) {
      assert.equal(measure(run([{ name: ACT, input: { kind }, result: DELTA_ACT }])).writingActs, 0, `${kind} is not`);
    }
  });
});

describe("unmeasured controls", () => {
  test("a Playwright run (plain text, no Schlub tool) is unmeasured with a reason, never zero", () => {
    const init = { type: "system", subtype: "init", tools: ["mcp__browser__browser_navigate", "mcp__browser__browser_click"] };
    const m = measure(run([{ name: "mcp__browser__browser_click", input: { ref: "e1" }, result: "Clicked the button." }], { init }));
    assert.equal(m.writingActs, null);
    assert.equal(m.deltasDelivered, null);
    assert.equal(m.observeAfterWrite, null);
    assert.match(m.writeDeltaUnmeasured, /not Schlub's/);
  });

  test("an agent-browser run (Bash only) is unmeasured", () => {
    const init = { type: "system", subtype: "init", tools: ["Bash"] };
    const m = measure(run([{ name: "Bash", input: { command: "agent-browser click @e1" }, result: "ok" }], { init }));
    assert.equal(m.writingActs, null);
    assert.equal(hasSchlubTools(["Bash"]), false);
  });

  test("a transcript with no init event is unmeasured, with the reason saying so", () => {
    const m = measure(run([{ name: ACT, input: { kind: "click" }, result: DELTA_ACT }], { init: null }));
    assert.equal(m.writingActs, null);
    assert.match(m.writeDeltaUnmeasured, /no init event/);
  });

  test("a row from before the fields existed is unmeasured in the totals, not zero", () => {
    const old = { writingActs: undefined };
    const s = writeDeltaSummary([{ writingActs: 2, deltasDelivered: 1, observeAfterWrite: 1 }, old]);
    assert.deepEqual(s, { known: 1, unmeasured: 1, writingActs: 2, deltasDelivered: 1, observeAfterWrite: 1, runsWithDelta: 1 });
  });
});

describe("kind set drift guard", () => {
  test("the wire kinds and Action::can_write in src/protocol/request.rs are the ones the measures use", () => {
    const src = readFileSync(REQUEST_RS, "utf8");
    // The kind arms of the act parser: `"click" => ...`, `"fill" | "type" => ...`, up to its closing `};`.
    const start = src.indexOf("let allowed: &[&str] = match kind {");
    assert.ok(start >= 0, "the act parser's kind match is where this test expects it");
    const end = src.indexOf("};", start);
    const parsed = [...src.slice(start, end).matchAll(/^\s+((?:"[A-Za-z]+"\s*\|?\s*)+)=>/gm)].flatMap((m) => [...m[1].matchAll(/"([A-Za-z]+)"/g)].map((x) => x[1]));
    assert.deepEqual([...parsed].sort(), [...ACT_KINDS].sort());
    assert.equal(ACT_KINDS.length, 14, "the documented act kinds (docs/interface.md) are 14");

    // `!matches!(self, Action::Hover | Action::Focus | Action::Scroll { .. })`, variant names in lowerCamel.
    const fn = /pub fn can_write\(&self\) -> bool \{\s*!matches!\(self, ([^)]*)\)/.exec(src);
    assert.ok(fn, "can_write has the expected form");
    const excluded = [...fn[1].matchAll(/Action::(\w+)/g)].map((m) => m[1][0].toLowerCase() + m[1].slice(1));
    assert.deepEqual([...excluded].sort(), [...NON_WRITING_KINDS].sort());
  });

  test("the writing set is exactly the eleven kinds Schlub's can_write allows", () => {
    assert.deepEqual([...WRITING_KINDS], ["click", "doubleClick", "tap", "fill", "type", "clear", "check", "select", "key", "pointer", "drag"]);
    assert.equal(isWritingAct({ tool: ACT, args: { kind: "hover" } }), false);
    assert.equal(isWritingAct({ tool: OBSERVE, args: { kind: "click" } }), false, "only act calls count");
  });
});

describe("summaries", () => {
  const LABELS = { schlub: "Schlub (MCP)", playwright: "Playwright MCP" };
  const schlubRow = (task, lines, seed = 1) => ({ tool: "schlub", task, seed, valid: true, pass: true, ...pick(measure(lines)) });

  test("totals and the per-task table show the write-delta counts, and unmeasured rows are named as such", () => {
    const armLines = run([
      { name: ACT, input: { kind: "click", target: { ref: "e1" } }, result: DELTA_ACT },
      { name: OBSERVE, input: {}, result: OBSERVE_RESULT },
    ]);
    const defaultLines = run([
      { name: ACT, input: { kind: "click", target: { ref: "e1" } }, result: SUMMARY_ACT },
      { name: OBSERVE, input: {}, result: OBSERVE_RESULT },
    ]);
    const playwrightInit = { type: "system", subtype: "init", tools: ["mcp__browser__browser_click"] };
    const rows = [
      schlubRow("T6", armLines, 1),
      schlubRow("T6", defaultLines, 2),
      { tool: "schlub", task: "T6", seed: 3, valid: true, pass: true }, // a row from before the fields existed
      { tool: "playwright", task: "T6", seed: 1, valid: true, pass: true, ...pick(measure(run([{ name: "mcp__browser__browser_click", input: {}, result: "ok" }], { init: playwrightInit }))) },
    ];
    const byTool = summarizeRows(rows, ["schlub", "playwright"], ["T6"], LABELS);
    assert.deepEqual(
      { ...byTool.schlub.writeDelta },
      { known: 2, unmeasured: 1, writingActs: 2, deltasDelivered: 1, observeAfterWrite: 2, runsWithDelta: 1 },
    );
    assert.equal(byTool.playwright.writeDelta.known, 0);
    assert.equal(byTool.playwright.writeDelta.unmeasured, 1);
    assert.deepEqual(byTool.schlub.writeDeltaPerTask.T6, byTool.schlub.writeDelta);

    const md = toMarkdown({ manifest: { model: "m", claude: "c", chrome: "h" }, byTool }, rows, ["schlub", "playwright"], ["T6"]);
    assert.match(md, /Write deltas \(valid runs; Schlub only\)/);
    assert.match(md, /\| Schlub \(MCP\) \| 2 \| 1 \| 2 \| 1 \| 1 \|/, "totals row: counts, runs with a delta, unmeasured");
    assert.match(md, /\| Playwright MCP \| n\/a \| n\/a \| n\/a \| n\/a \| 1 \|/, "a non-Schlub tool is n/a, not zero");
    assert.match(md, /\| T6 \| 2 · 1 · 2 \|/, "per-task cell: writing acts · delivered · observes after a write");
  });

  test("recount of a job directory: same numbers as the rows, invalid and missing transcripts counted apart, nothing written", () => {
    const dir = mkdtempSync(join(tmpdir(), "wd-recount-"));
    try {
      mkdirSync(join(dir, "transcripts"));
      writeFileSync(join(dir, "manifest.json"), JSON.stringify({ model: "m", suite: "headline", schlubExperiments: ["write-delta"], repo: { commit: "abc" } }));
      const rowsOut = [
        { tool: "schlub", task: "T6", seed: 1, valid: true },
        { tool: "schlub", task: "T6", seed: 2, valid: false },
        { tool: "schlub", task: "T7", seed: 1, valid: true },
      ];
      writeFileSync(join(dir, "runs.jsonl"), rowsOut.map((r) => JSON.stringify(r)).join("\n") + "\n");
      writeFileSync(
        join(dir, "transcripts", "schlub-T6-s1.jsonl"),
        run([{ name: ACT, input: { kind: "click", target: { ref: "e1" } }, result: DELTA_ACT }, { name: OBSERVE, input: {}, result: OBSERVE_RESULT }]).join("\n") + "\n",
      );
      const before = snapshot(dir);
      const r = recountJob(dir);
      assert.equal(r.invalidRuns, 1);
      assert.equal(r.transcriptMissing, 1, "T7 has no transcript file");
      assert.deepEqual(r.tasks, [{ tool: "schlub", task: "T6", validRuns: 1, known: 1, unmeasured: 0, writingActs: 1, deltasDelivered: 1, observeAfterWrite: 1, runsWithDelta: 1 }]);
      assert.equal(r.totals.writingActs, 1);
      assert.equal(r.commit, "abc");
      assert.deepEqual(snapshot(dir), before, "the job directory is not modified");
    } finally {
      rmSync(dir, { recursive: true, force: true });
    }
  });

  function snapshot(dir) {
    const out = {};
    const walk = (d) => {
      for (const f of readdirSync(d, { withFileTypes: true })) {
        const p = join(d, f.name);
        if (f.isDirectory()) walk(p);
        else out[p] = readFileSync(p, "utf8");
      }
    };
    walk(dir);
    return out;
  }
});

describe("paired comparison", () => {
  const manifest = (experiments = [], over = {}) => ({ model: "m", suite: "headline", schlubExperiments: experiments, binaries: { schlub: { sha256: "s" }, fixture: { sha256: "f" } }, ...over });
  const cmp = (seed, over) => ({ tool: "schlub", task: "T1", seed, valid: true, pass: true, modelRequests: 4, totalInputTokens: 100, outputTokens: 5, toolCalls: 2, wallMs: 1000, costUsd: 0.01, ...over });

  test("an arm that delivers deltas shows a positive difference in deltas delivered; fewer observes after a write is the saving", () => {
    const base = { label: "default", manifest: manifest(), rows: [cmp(1, { writingActs: 3, deltasDelivered: 0, observeAfterWrite: 2 }), cmp(2, { writingActs: 3, deltasDelivered: 0, observeAfterWrite: 2 })] };
    const arm = { label: "write-delta", manifest: manifest(["write-delta"]), rows: [cmp(1, { writingActs: 3, deltasDelivered: 3, observeAfterWrite: 0 }), cmp(2, { writingActs: 3, deltasDelivered: 2, observeAfterWrite: 1 })] };
    const c = compareArms({ base, arms: [arm] });
    assert.equal(c.arms[0].differences.deltasDelivered.mean, 2.5);
    assert.equal(c.arms[0].differences.observeAfterWrite.mean, -1.5);
    const md = compareMarkdown(c);
    assert.match(md, /\| Deltas delivered \(count per run\) \| 2\.50 \|/);
    assert.match(md, /The write-delta rows are counts, not savings/);
  });
});

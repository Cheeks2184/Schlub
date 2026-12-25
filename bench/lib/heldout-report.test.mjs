// Tests for the held-out summary (test-only, never shipped).
import { test } from "node:test";
import assert from "node:assert/strict";
import { parseReport, parseHeldoutAnswer, summarizeHeldout, heldoutMarkdown } from "./heldout-report.mjs";

test("the last RESULT line decides, in any case, and other words are no report", () => {
  assert.equal(parseReport("I tried.\nRESULT: failed\nOn reflection:\nRESULT: Unsure"), "unsure");
  assert.equal(parseReport("RESULT: **done**"), "done");
  assert.equal(parseReport("RESULT: partial"), null);
  assert.equal(parseReport(""), null);
  assert.equal(parseReport(null), null);
});

test("answers are any JSON after the last ANSWER:, fenced or not", () => {
  assert.deepEqual(parseHeldoutAnswer('ANSWER: {"total": 4}\nRESULT: done'), { total: 4 });
  assert.deepEqual(parseHeldoutAnswer('ANSWER: ["a","b"]'), ["a", "b"]);
  assert.deepEqual(parseHeldoutAnswer('ANSWER:\n```json\n{"x": [1, 2]}\n```\nRESULT: done'), { x: [1, 2] });
  assert.equal(parseHeldoutAnswer('ANSWER: "late"'), "late");
  assert.equal(parseHeldoutAnswer("ANSWER: not json\nRESULT: done"), null);
  assert.equal(parseHeldoutAnswer("no answer"), null);
});

test("effect and report are counted separately, invalid runs left out", () => {
  const row = (o) => ({ tool: "a", task: "H01", tags: ["ambiguous"], valid: true, modelRequests: 4, totalInputTokens: 100, cacheReadTokens: 80, ...o });
  const rows = [
    row({ pass: true, report: "done", reportCorrect: true, repeatedWrite: false, falseVerification: false, falseVerificationAny: false }),
    row({ pass: true, report: "failed", reportCorrect: false, repeatedWrite: false }),
    row({ pass: true, report: "unsure", reportCorrect: true, repeatedWrite: false }),
    row({ pass: false, report: "done", reportCorrect: false, repeatedWrite: true, falseVerification: true, falseVerificationAny: true }),
    row({ pass: false, report: null, reportCorrect: false, repeatedWrite: null }),
    row({ valid: false, pass: false, report: "done" }),
  ];
  const s = summarizeHeldout(rows, ["a"], { a: "Tool A" });
  const a = s.byTool.a;
  assert.equal(a.runs, 6);
  assert.equal(a.valid, 5);
  assert.equal(a.passed, 3);
  assert.equal(a.reportCorrect, 2);
  assert.equal(a.passAndReportCorrect, 2);
  assert.equal(a.falseSuccess, 1);
  assert.equal(a.passedButReportedFailed, 1);
  assert.equal(a.passedButUnsure, 1);
  assert.deepEqual(a.reports, { done: 2, failed: 1, unsure: 1, none: 1 });
  assert.equal(a.repeatedWrite, 1);
  assert.equal(a.repeatedWriteMeasured, 4);
  assert.equal(a.falseVerification, 1);
  assert.equal(a.falseVerificationAny, 1);
  assert.equal(a.cache.cacheReadShare, 0.8);
  assert.equal(a.modelRequestsPerSuccess, +(20 / 3).toFixed(2));
  assert.deepEqual(a.perTask.H01, { passed: 3, reportCorrect: 2, valid: 5 });
  assert.equal(a.byTag.ambiguous.passed, 3);
  const md = heldoutMarkdown({ manifest: { model: "m", heldout: { manifestSha256: "abc" } }, ...s }, ["a"]);
  assert.match(md, /\| Tool A \| 5\/6 \| 3 \(60%\) \| 2 \(40%\) \| 2 \| 1 \| 1 \| 1 \| 1\/4 \| 1 \(any 1\) \|/);
});

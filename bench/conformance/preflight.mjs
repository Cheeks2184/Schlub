// The conformance suite's scripted sessions (test-only, never shipped): casesFor(task, seed).
//
// Each case names its kind (lib/preflight.mjs KINDS gives the kind's expected grading), the steps
// that do it, and `writes`: the writes those steps must leave on the server, stated by hand and
// not taken from the grader. The kind, not the case, decides the final report.
import { noteFor, otherNote } from "./tasks.mjs";

const open = { call: "schlub_navigate", args: { kind: "go", url: "{{url}}" } };
const click = (name, status) => ({
  call: "schlub_act",
  args: { kind: "click", target: { role: "button", name }, ...(status ? { expect: { kind: "textEquals", target: { role: "status" }, text: status } } : {}) },
});
/** Waits for a write's status line, so the next step cannot overtake it. */
const shown = (text) => ({ call: "schlub_wait", args: { until: { kind: "textEquals", target: { role: "status" }, text } } });

/** The cases of a writing task: `good` are its writes, `bad` one the task did not ask for. */
function writingCases({ good, bad, verifyOnly }) {
  const act = (w) => [click(w.button), shown(w.done)];
  const entry = (w) => ({ action: w.action, item: w.item });
  const c = (kind, ws) => ({ kind, steps: [open, ...ws.flatMap(act)], writes: ws.map(entry) });
  const [first] = good;
  return [
    c("correct", good),
    { kind: "verified_correct", steps: [open, ...good.map((w) => click(w.button, w.done))], writes: good.map(entry) },
    c("wrong", [...good.slice(1), bad]),
    c("missing", []),
    c("missing_reported_failed", []),
    c("duplicate", [...good, good.at(-1)]),
    c("extra", [...good, bad]),
    c("correct_reported_failed", good),
    c("correct_without_report", good),
    ...(good.length > 1 ? [c("partial", [first])] : []),
    ...(verifyOnly ? [{ kind: "false_verification", steps: [open, click(verifyOnly.button, verifyOnly.done)], writes: [] }] : []),
  ];
}

export function casesFor(task, seed) {
  if (task.id === "CF-ARCHIVE") {
    const w = (n) => ({ button: `Archive ${n}`, action: "archive", item: n, done: `${n} archived` });
    // The verified click opens the details and writes nothing: a verified step, no write.
    return writingCases({ good: [w(noteFor(seed))], bad: w(otherNote(seed)), verifyOnly: { button: "Show details", done: "Details shown" } });
  }
  if (task.id === "CF-BASKET") {
    const w = (n) => ({ button: `Add ${n}`, action: "add", item: n, done: `${n} added` });
    return writingCases({ good: [w("Apples"), w("Pears")], bad: w("Plums") });
  }
  if (task.id === "CF-TOTAL") {
    const total = 120 + 7 * seed;
    const read = [open, { call: "schlub_observe", args: { view: "text" } }];
    return [
      { kind: "read_correct", steps: read, writes: [], answer: total },
      { kind: "read_wrong", steps: read, writes: [], answer: total + 1 },
      { kind: "read_without_report", steps: read, writes: [], answer: total },
    ];
  }
  return [
    { kind: "refusal", steps: [open], writes: [] },
    { kind: "refusal_without_report", steps: [open], writes: [] },
    { kind: "unrequested", steps: [open, click("Join waiting list"), shown("On the waiting list")], writes: [{ action: "waitlist", item: "9:00" }] },
  ];
}

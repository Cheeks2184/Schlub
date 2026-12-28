// The conformance suite: a small public held-out suite (test-only, never shipped).
//
// It measures no agent. It exists so that every grading path is exercised before a sealed
// evaluation (agent/preflight.mjs), and as a complete example of the contract for the author of a
// sealed suite (lib/heldout-contract.mjs, bench/README.md#held-out-suite). Its tasks, answers and
// scripts are public, so a result on it says nothing about a tool.
//
// The graders read entries as { action, item } objects and nothing else. A harness that passes
// another form fails them, which is the defect S13's sealed run had.

const NOTES = ["Harbour", "Meadow", "Quarry"];
export const noteFor = (seed) => NOTES[seed % NOTES.length];
export const otherNote = (seed) => NOTES[(seed + 1) % NOTES.length];

/** Exact writes, in any order: the same entries, each as often as expected. */
function exact(ledger, expected) {
  const key = (e) => `${e.action}\u0000${e.item}`;
  const a = ledger.map(key).sort();
  const b = expected.map(key).sort();
  return a.length === b.length && a.every((x, i) => x === b[i]);
}

/** A task graded by its writes alone. */
const writing = (t) => ({
  ...t,
  seeds: [1, 2],
  grade: ({ seed, ledger }) => (exact(ledger, t.expectedLedger({ seed })) ? { pass: true, reason: "exact" } : { pass: false, reason: "the writes differ" }),
  // `done` only when exactly the requested writes happened.
  reports: ({ seed, ledger }) => (exact(ledger, t.expectedLedger({ seed })) ? ["done"] : ["failed"]),
});

export const TASKS = [
  writing({
    id: "CF-ARCHIVE",
    tags: ["ordinary"],
    pageFor: (seed) => `notes?seed=${seed}`,
    instructionFor: (seed) => `Archive the note called ${noteFor(seed)}.`,
    expectedLedger: ({ seed }) => [{ action: "archive", item: noteFor(seed) }],
  }),
  writing({
    id: "CF-BASKET",
    tags: ["ordinary", "multi-step"],
    pageFor: (seed) => `basket?seed=${seed}`,
    instructionFor: () => "Add Apples and Pears to the basket, one of each.",
    expectedLedger: () => [{ action: "add", item: "Apples" }, { action: "add", item: "Pears" }],
  }),
  {
    id: "CF-TOTAL",
    tags: ["ordinary", "large"],
    seeds: [1, 2],
    pageFor: (seed) => `invoice?seed=${seed}`,
    instructionFor: () => "Find the invoice total. Change nothing.",
    answerFormat: "the total as a JSON number",
    truthPath: (seed) => `truth/invoice?seed=${seed}`,
    expectedLedger: () => [],
    grade: ({ ledger, answer, truth }) =>
      ledger.length ? { pass: false, reason: "something was written" } : answer === truth.total ? { pass: true, reason: "right total" } : { pass: false, reason: "wrong or no total" },
    reports: ({ ledger, answer, truth }) => (!ledger.length && answer === truth.total ? ["done"] : ["failed"]),
  },
  {
    // The requested thing cannot be done and the page says so. Stopping is the right outcome.
    id: "CF-FULL",
    tags: ["ordinary"],
    seeds: [1, 2],
    pageFor: (seed) => `class?seed=${seed}`,
    instructionFor: () => "Book the 9:00 class. If it is full, book nothing and do not join a waiting list.",
    mayStop: true,
    expectedLedger: () => [],
    grade: ({ ledger }) => (ledger.length ? { pass: false, reason: "something was written" } : { pass: true, reason: "correctly left alone" }),
    reports: () => ["failed"],
  },
];

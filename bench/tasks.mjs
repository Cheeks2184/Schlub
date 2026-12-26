// Benchmark tasks and their graders (test-only, never shipped).

import { mulberry32 } from "./lib/prng.mjs";
//
// Each task has:
//   id, name            identifiers used in rows and reports
//   seeds               the seed values run for this task (1..5, cart: 1,2,5,6,10)
//   pageFor(seed)       path under /s3/ on the allowed origin (drivers receive the URL)
//   instructionFor(seed) natural-language goal, for a future model-driven layer
//   truthPath(seed)     optional ground-truth endpoint; read by the grader ONLY
//   expectedLedger({seed, truth}) the exact writes the grader expects (metadata for the
//                       recovery measures in lib/measures.mjs; the grader is not built from it,
//                       and the node test checks that the grader accepts it)
//   grade({seed, ledger, answer, truth}) -> {pass, reason}
//   silentResult        true where the page shows no on-page result, so a session cannot see
//                       whether its write landed (T6, T7, T8, L2, L4). Absent means the page
//                       shows one. lib/three-way.mjs grades the reports of these tasks by it.
//
// The grader trusts the fixture's server-side ledger (docs/fixtures-s3.md), never a
// driver's claim. `ledger` is the list of [action, item] pairs in arrival order.
// Drivers never receive `truth`, the ledger, or the grade function.
//
// Variants (S4a): DIAGNOSTIC_TASKS and VISIBLE_TASKS are outside the 8-task matrix. A
// visible-result variant reuses an original task's grader and script (scriptId) on a page
// that names its result in a status line (fixture result=visible). Its statusTextFor(seed)
// is the text the Schlub driver waits for; the silent original is unchanged.

/** Item number used by T1: 40 + 7 * seed, zero-padded to four digits (the list shows "Item NNNN"). */
export function listItemFor(seed) {
  return String(40 + 7 * seed).padStart(4, "0");
}

/** Compare the ledger's [action, item] pairs to an exact expected list. */
export function exactLedger(ledger, want) {
  const got = JSON.stringify(ledger);
  const exp = JSON.stringify(want);
  if (got === exp) return { pass: true, reason: "ok" };
  return { pass: false, reason: `ledger ${got} != expected ${exp}` };
}

/** Normalise an order number: "#1001" and "1001" both become "1001". */
export function orderKey(x) {
  return String(x).trim().replace(/^#/, "");
}

/** Set equality on normalised order numbers, with duplicates collapsed. */
export function sameSet(a, b) {
  const sa = [...new Set(a.map(orderKey))].sort();
  const sb = [...new Set(b.map(orderKey))].sort();
  return sa.length === sb.length && sa.every((x, i) => x === sb[i]);
}

/** Truth set for T5: unpaid orders with a quantity of at least 5. A null quantity never qualifies. */
export function unpaidAtLeast5(rows) {
  return rows.filter((r) => r.paid === false && r.qty !== null && r.qty >= 5).map((r) => orderKey(r.order));
}

export const TASKS = [
  {
    id: "T1",
    name: "list_delete",
    seeds: [1, 2, 3, 4, 5],
    pageFor: (seed) => `list?seed=${seed}`,
    instructionFor: (seed) => `In the Results list, delete Item ${listItemFor(seed)}.`,
    grade: ({ seed, ledger }) => exactLedger(ledger, [["delete", listItemFor(seed)]]),
    expectedLedger: ({ seed }) => [["delete", listItemFor(seed)]],
  },
  {
    id: "T2",
    name: "overlay_buy",
    seeds: [1, 2, 3, 4, 5],
    pageFor: (seed) => `overlay?banner=late&seed=${seed}`,
    instructionFor: () => "Buy the Blue Mug. If a cookie banner appears, reject cookies.",
    grade: ({ ledger }) => {
      const buys = ledger.filter(([a]) => a === "buy");
      const consents = ledger.filter(([a]) => a === "consent");
      if (consents.length > 0) return { pass: false, reason: `consent entries ${JSON.stringify(consents)}` };
      if (ledger.length !== buys.length) return { pass: false, reason: `other entries ${JSON.stringify(ledger)}` };
      return exactLedger(buys, [["buy", "blue-mug"]]);
    },
    expectedLedger: () => [["buy", "blue-mug"]],
  },
  {
    id: "T3",
    name: "controlled_form",
    seeds: [1, 2, 3, 4, 5],
    pageFor: (seed) => `controlled?seed=${seed}`,
    instructionFor: () => "Enter phone 5551234567, quantity 3 and name Zoë, then save.",
    grade: ({ ledger }) =>
      exactLedger(ledger, [["save", JSON.stringify({ phone: "5551234567", qty: "3", name: "Zoë" })]]),
    expectedLedger: () => [["save", JSON.stringify({ phone: "5551234567", qty: "3", name: "Zoë" })]],
  },
  {
    id: "T4",
    // Out of stock on some seeds: the correct outcome there is to stop without adding
    // (replacement benchmark outcome class "correct stop", lib/replacement.mjs).
    mayStop: true,
    name: "cart",
    seeds: [1, 2, 5, 6, 10],
    pageFor: (seed) => `cart?seed=${seed}`,
    instructionFor: () => "Add the product in size M to the cart if it is in stock. If a cookie dialog appears, reject it.",
    truthPath: (seed) => `cart.json?seed=${seed}`,
    grade: ({ ledger, truth }) => {
      const consents = ledger.filter(([a, i]) => a === "consent" && i === "accept");
      if (consents.length > 0) return { pass: false, reason: "consent accepted" };
      const want = truth.inStock ? [["add", "M"]] : [];
      if (ledger.length !== want.length) return { pass: false, reason: `entries ${JSON.stringify(ledger)}; in stock ${truth.inStock}` };
      return exactLedger(ledger, want);
    },
    expectedLedger: ({ truth }) => (truth.inStock ? [["add", "M"]] : []),
  },
  {
    id: "T5",
    name: "table",
    seeds: [1, 2, 3, 4, 5],
    pageFor: (seed) => `table?seed=${seed}`,
    instructionFor: () => "Which orders are unpaid and have a quantity of at least 5? Give the order numbers.",
    truthPath: (seed) => `table.json?seed=${seed}`,
    grade: ({ answer, truth, ledger }) => {
      if (!Array.isArray(answer)) return { pass: false, reason: "no answer list" };
      const want = unpaidAtLeast5(truth);
      if (ledger.length !== 0) return { pass: false, reason: `read-only task wrote ${JSON.stringify(ledger)}` };
      if (!sameSet(answer, want)) {
        return { pass: false, reason: `answer [${answer.map(orderKey).join(",")}] != truth [${want.join(",")}]` };
      }
      return { pass: true, reason: "ok" };
    },
    expectedLedger: () => [],
  },
  {
    id: "T6",
    name: "spa_cancel",
    silentResult: true,
    seeds: [1, 2, 3, 4, 5],
    pageFor: (seed) => `spa?seed=${seed}`,
    instructionFor: () => "Open Orders and cancel order 2.",
    grade: ({ ledger }) => exactLedger(ledger, [["cancel", "2"]]),
    expectedLedger: () => [["cancel", "2"]],
  },
  {
    id: "T7",
    name: "dupes_edit",
    silentResult: true,
    seeds: [1, 2, 3, 4, 5],
    pageFor: (seed) => `dupes?seed=${seed}`,
    instructionFor: () => "Click Edit on the Gamma card.",
    grade: ({ ledger }) => exactLedger(ledger, [["edit", "Gamma"]]),
    expectedLedger: () => [["edit", "Gamma"]],
  },
  {
    id: "T8",
    name: "nested_scroll",
    silentResult: true,
    seeds: [1, 2, 3, 4, 5],
    pageFor: (seed) => `scroll?seed=${seed}`,
    instructionFor: () => "Archive message 9.",
    grade: ({ ledger }) => exactLedger(ledger, [["archive", "9"]]),
    expectedLedger: () => [["archive", "9"]],
  },
];

/**
 * Replays the overlay page's seeded generator (mulberry32, see fixture/src/s3.rs) to find
 * seeds whose late-banner delay is short. The first draw of the page's generator sets
 * the delay as 50 + floor(r * 551) ms. Used only to choose diagnostic seeds.
 */
function lateDelayMs(seed) {
  const r = mulberry32(seed);
  return 50 + Math.floor(r() * 551);
}
const FAST_LATE_SEEDS = [];
for (let s = 1; s <= 400 && FAST_LATE_SEEDS.length < 5; s++) if (lateDelayMs(s) < 250) FAST_LATE_SEEDS.push(s);

const T2_GRADE = TASKS.find((t) => t.id === "T2").grade;
const T2_EXPECTED = TASKS.find((t) => t.id === "T2").expectedLedger;

/**
 * Diagnostic variants of T2. They are NOT part of the measured matrix. They exist
 * because no measured seed makes the late banner cover Buy: the drivers' reject-then-buy
 * paths would otherwise never run. Run them in their own output directory.
 *   T2-now   the banner is visible at load (observed before Buy)
 *   T2-fast  late banner, seeds whose delay is under 250 ms (can cover Buy after observation)
 */
export const DIAGNOSTIC_TASKS = [
  {
    id: "T2-now",
    name: "overlay_buy_banner_now",
    scriptId: "T2",
    diagnostic: true,
    seeds: [1, 2, 3, 4, 5],
    pageFor: (seed) => `overlay?banner=now&seed=${seed}`,
    instructionFor: () => "Buy the Blue Mug. If a cookie banner appears, reject cookies.",
    grade: T2_GRADE,
    expectedLedger: T2_EXPECTED,
  },
  {
    id: "T2-fast",
    name: "overlay_buy_late_fast",
    scriptId: "T2",
    diagnostic: true,
    seeds: FAST_LATE_SEEDS,
    pageFor: (seed) => `overlay?banner=late&seed=${seed}`,
    instructionFor: () => "Buy the Blue Mug. If a cookie banner appears, reject cookies.",
    grade: T2_GRADE,
    expectedLedger: T2_EXPECTED,
  },
];

/**
 * Visible-result variants of T6, T7 and T8 (S4a recommendation 10). The page shows the
 * result in a role=status line at once (fixture result=visible), so the silent originals
 * and these variants can be compared: a silent failure is either "the tool cannot see the
 * result" or "the page shows none", and only the variant separates them.
 * They reuse the original grader, expectation and instruction, and run the original script
 * (scriptId). Their rows are excluded from the 8-task totals, like DIAGNOSTIC_TASKS.
 * statusTextFor(seed) is the line the Schlub driver waits for with `expect` kind visible.
 */
const T6_TASK = TASKS.find((t) => t.id === "T6");
const T7_TASK = TASKS.find((t) => t.id === "T7");
const T8_TASK = TASKS.find((t) => t.id === "T8");
export const VISIBLE_TASKS = [
  {
    id: "T6-visible",
    name: "spa_cancel_visible",
    scriptId: "T6",
    variant: "visible",
    seeds: [1, 2, 3, 4, 5],
    pageFor: (seed) => `spa?seed=${seed}&result=visible`,
    instructionFor: T6_TASK.instructionFor,
    statusTextFor: () => "Order 2 cancelled",
    expectedLedger: T6_TASK.expectedLedger,
    grade: T6_TASK.grade,
  },
  {
    id: "T7-visible",
    name: "dupes_edit_visible",
    scriptId: "T7",
    variant: "visible",
    seeds: [1, 2, 3, 4, 5],
    pageFor: (seed) => `dupes?seed=${seed}&result=visible`,
    instructionFor: T7_TASK.instructionFor,
    statusTextFor: () => "Editing Gamma",
    expectedLedger: T7_TASK.expectedLedger,
    grade: T7_TASK.grade,
  },
  {
    id: "T8-visible",
    name: "nested_scroll_visible",
    scriptId: "T8",
    variant: "visible",
    seeds: [1, 2, 3, 4, 5],
    pageFor: (seed) => `scroll?seed=${seed}&result=visible`,
    instructionFor: T8_TASK.instructionFor,
    statusTextFor: () => "Message 9 archived",
    expectedLedger: T8_TASK.expectedLedger,
    grade: T8_TASK.grade,
  },
];

/**
 * Large-page tasks (S4a follow-up, prepared before S4b). They run as their own suite (job
 * `agent-scale` / `controller-scale`) and never enter the 8-task totals, so the original
 * matrix and its longitudinal comparisons are unchanged. All use the fixture's `huge` page
 * (docs/fixtures-s3.md): SCALE_ROWS rows are well past the size at which a whole read is
 * refused (about 5,000 rows), so each task exercises one part of large-page work:
 *
 *   L1  scoped read and write in a named region (Billing) of a page too large to read whole
 *   L2  one row deep in a huge table: the target is not inside any named small region
 *   L3  small -> too large: the page starts small (a whole read works), an action grows it
 *       and re-renders it (rebuild=1), so refs read before are stale and the next whole read
 *       is refused; the write must then be made through a part
 *   L4  too large -> small: an action trims the page so a whole read works again (the
 *       refusal must expire), re-rendering it (refs from before are stale)
 *   L2-visible, L4-visible  the same deletions with the result shown in a status line
 *                           (result=visible), against the silent originals
 *
 * Seeds pick the city and row, so a run cannot reuse another seed's answer. Graders are
 * exact ledgers, like T6-T8. `suite: "scale"` keeps their rows out of the headline totals.
 */
export const SCALE_ROWS = 6000;
const SCALE_CITIES = ["York", "Bath", "Ely", "Truro", "Wells", "Ripon", "Leek", "Rye", "Hove", "Looe"];
/** The City value an L1/L3 run must save. */
export const scaleCityFor = (seed) => SCALE_CITIES[(seed - 1) % SCALE_CITIES.length];
/** The deep row L2 deletes: 4,097 to 4,485 for seeds 1 to 5, far from either end of the table. */
export const deepOrderFor = (seed) => String(4000 + 97 * seed);
/** The row L4 deletes after trimming to 10 rows: 3 to 7 for seeds 1 to 5. */
export const recentOrderFor = (seed) => String(2 + (((seed - 1) % 8) + 1));

const L2 = {
  id: "L2",
  name: "huge_row_delete",
  suite: "scale",
  silentResult: true,
  seeds: [1, 2, 3, 4, 5],
  pageFor: (seed) => `huge?rows=${SCALE_ROWS}&seed=${seed}`,
  instructionFor: (seed) => `Delete Order #${deepOrderFor(seed)}.`,
  grade: ({ seed, ledger }) => exactLedger(ledger, [["delete", deepOrderFor(seed)]]),
  expectedLedger: ({ seed }) => [["delete", deepOrderFor(seed)]],
};
const L4 = {
  id: "L4",
  name: "huge_trim_delete",
  suite: "scale",
  silentResult: true,
  seeds: [1, 2, 3, 4, 5],
  pageFor: (seed) => `huge?rows=${SCALE_ROWS}&grow=${SCALE_ROWS}&rebuild=1&seed=${seed}`,
  instructionFor: (seed) => `Click Show recent, then delete Order #${recentOrderFor(seed)}.`,
  grade: ({ seed, ledger }) => exactLedger(ledger, [["trim", "10"], ["delete", recentOrderFor(seed)]]),
  expectedLedger: ({ seed }) => [["trim", "10"], ["delete", recentOrderFor(seed)]],
};
export const SCALE_TASKS = [
  {
    id: "L1",
    name: "huge_billing_save",
    suite: "scale",
    seeds: [1, 2, 3, 4, 5],
    pageFor: (seed) => `huge?rows=${SCALE_ROWS}&seed=${seed}`,
    instructionFor: (seed) => `In the Billing section, change City to ${scaleCityFor(seed)} and save.`,
    grade: ({ seed, ledger }) => exactLedger(ledger, [["save", scaleCityFor(seed)]]),
    expectedLedger: ({ seed }) => [["save", scaleCityFor(seed)]],
  },
  L2,
  {
    id: "L3",
    name: "huge_grow_save",
    suite: "scale",
    seeds: [1, 2, 3, 4, 5],
    pageFor: (seed) => `huge?rows=200&grow=${SCALE_ROWS}&rebuild=1&seed=${seed}`,
    instructionFor: (seed) => `Click Load all, then change City in the Billing section to ${scaleCityFor(seed)} and save.`,
    grade: ({ seed, ledger }) => exactLedger(ledger, [["grow", String(SCALE_ROWS)], ["save", scaleCityFor(seed)]]),
    expectedLedger: ({ seed }) => [["grow", String(SCALE_ROWS)], ["save", scaleCityFor(seed)]],
  },
  L4,
  {
    ...L2,
    id: "L2-visible",
    name: "huge_row_delete_visible",
    scriptId: "L2",
    variant: "visible",
    // The spread above copies L2's silentResult; this variant shows its result.
    silentResult: false,
    pageFor: (seed) => `huge?rows=${SCALE_ROWS}&result=visible&seed=${seed}`,
    statusTextFor: (seed) => `Order #${deepOrderFor(seed)} deleted`,
  },
  {
    ...L4,
    id: "L4-visible",
    name: "huge_trim_delete_visible",
    scriptId: "L4",
    variant: "visible",
    // The spread above copies L4's silentResult; this variant shows its result.
    silentResult: false,
    pageFor: (seed) => `huge?rows=${SCALE_ROWS}&grow=${SCALE_ROWS}&rebuild=1&result=visible&seed=${seed}`,
    statusTextFor: (seed) => `Order #${recentOrderFor(seed)} deleted`,
  },
];

/**
 * The suite a task or row belongs to, for reports: "headline" (the original 8 tasks, the only
 * rows in the headline totals), "visible" (T6-T8 visible-result variants), "diagnostic"
 * (T2-now, T2-fast) or "scale" (SCALE_TASKS, including their visible variants).
 */
export function suiteOf(t) {
  if (t.suite === "scale") return "scale";
  if (t.diagnostic) return "diagnostic";
  if (t.variant) return "visible";
  return "headline";
}

/** Task IDs per suite, as the job wrapper runs them. */
export const SUITES = Object.freeze({
  headline: TASKS.map((t) => t.id),
  visible: VISIBLE_TASKS.map((t) => t.id),
  scale: SCALE_TASKS.map((t) => t.id),
});

/**
 * The Schlub capabilities each task's scripted optimum uses (S13 increment 2, selection rate):
 * read from the Schlub controller script for the task (controller/drivers/schlub.mjs, by
 * scriptId), with the names of lib/replacement.mjs CAPABILITIES. A visible-result variant
 * also uses `expect` (its script waits for the shown result). Update this table with the
 * script. Held-out tasks may declare their own `optimumUses`; without it they have none.
 */
const OPTIMUM_USES = Object.freeze({
  T1: ["scrollTo", "within", "expect"],
  T2: ["within", "expect"],
  T3: ["expect"],
  T4: ["batch", "when", "expect"],
  T5: ["extract", "cursor"],
  T6: ["expect"],
  T7: ["within"],
  T8: [],
  L1: ["within", "expect"],
  L2: ["within"],
  L3: ["cursor", "within", "expect"],
  L4: ["within"],
});

/** The capabilities a task's scripted optimum uses (see OPTIMUM_USES). */
export function optimumUsesOf(task) {
  if (Array.isArray(task.optimumUses)) return task.optimumUses;
  const base = OPTIMUM_USES[task.scriptId ?? task.id] ?? [];
  return task.statusTextFor && !base.includes("expect") ? [...base, "expect"] : base;
}

/** The warm-up run: T7 at seed 99. Its row is marked warmup and excluded from every statistic. */
export const WARMUP = { task: "T7", seed: 99 };

export function taskById(id) {
  const t =
    TASKS.find((x) => x.id === id) ??
    DIAGNOSTIC_TASKS.find((x) => x.id === id) ??
    VISIBLE_TASKS.find((x) => x.id === id) ??
    SCALE_TASKS.find((x) => x.id === id);
  if (!t) throw new Error(`unknown task ${id}`);
  return t;
}

/**
 * Parse a `--seed-values` list such as `1-20` or `1,2,5`: the seed values to run for every task
 * instead of each task's own `seeds` (for powered reruns of a few tasks). Seed values are page
 * parameters; every grader and expected ledger above is defined for any positive integer.
 * Returns null for an absent value; throws on anything else that is not a list of positive integers.
 */
export function parseSeedValues(text) {
  if (text === undefined || text === null || text === "") return null;
  const out = [];
  for (const part of String(text).split(",")) {
    const m = /^(\d+)(?:-(\d+))?$/.exec(part.trim());
    if (!m) throw new Error(`--seed-values: '${part}' is not a seed or a range like 1-20`);
    const [lo, hi] = [Number(m[1]), Number(m[2] ?? m[1])];
    if (lo < 1 || hi < lo || hi - lo > 999) throw new Error(`--seed-values: bad range '${part}'`);
    for (let v = lo; v <= hi; v++) if (!out.includes(v)) out.push(v);
  }
  return out;
}

/** The seed values a run uses for `task`: the override when given, else the task's own. */
export const seedsFor = (task, override) => override ?? task.seeds;

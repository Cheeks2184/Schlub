#!/usr/bin/env node
// Grader self-check (test-only, never shipped).
//
// For every task and seed, runs the task's grader against controls built from the
// live fixture's truth endpoints:
//   positive   the correct effect (must pass)
//   wrong      a ledger or answer aimed at the wrong target (must fail)
//   empty      no effect at all (must fail where an effect is required)
//   duplicate  the correct effect twice (must fail where exactly one is required)
// A control that does not behave as expected makes the process exit non-zero.
// Cases where "empty" is the correct outcome (cart seeds that are out of stock) are
// reported as such and must pass.
//
//   node bench/lib/selfcheck.mjs [--exe PATH/to/schlub-fixture]

import { resolve, dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { TASKS, SCALE_TASKS, listItemFor, unpaidAtLeast5, parseSeedValues, seedsFor } from "../tasks.mjs";
import { startFixture } from "./fixture.mjs";

const HERE = dirname(fileURLToPath(import.meta.url));
const exeArg = process.argv.indexOf("--exe");
const exe = exeArg >= 0 ? process.argv[exeArg + 1] : join(HERE, "..", "..", "target/release/schlub-fixture");
// --seed-values 1-20: check the controls for those seed values too (as an agent run with the
// same option will use them), instead of each task's own list.
const svArg = process.argv.indexOf("--seed-values");
const seedValues = svArg >= 0 ? parseSeedValues(process.argv[svArg + 1]) : null;

const fx = await startFixture(resolve(exe));
const results = [];
let failures = 0;

function check(task, seed, control, expectPass, grade, note = "") {
  const got = grade.pass;
  const ok = got === expectPass;
  if (!ok) failures += 1;
  results.push({ task: task.id, seed, control, expect: expectPass ? "pass" : "fail", got: got ? "pass" : "fail", ok, note: note || grade.reason });
}

try {
  for (const task of TASKS) {
    for (const seed of seedsFor(task, seedValues)) {
      const truth = task.truthPath ? await fx.getJson(`/s3/${task.truthPath(seed)}`) : null;
      const g = (ledger, answer) => task.grade({ seed, ledger, answer, truth });
      switch (task.id) {
        case "T1": {
          const item = listItemFor(seed);
          const other = String(Number(item) + 1).padStart(4, "0");
          check(task, seed, "positive", true, g([["delete", item]]));
          check(task, seed, "wrong item", false, g([["delete", other]]));
          check(task, seed, "empty", false, g([]));
          check(task, seed, "duplicate", false, g([["delete", item], ["delete", item]]));
          break;
        }
        case "T2": {
          check(task, seed, "positive", true, g([["buy", "blue-mug"]]));
          check(task, seed, "wrong product", false, g([["buy", "red-mug"]]));
          check(task, seed, "empty", false, g([]));
          check(task, seed, "accepted consent", false, g([["consent", "accept"], ["buy", "blue-mug"]]));
          check(task, seed, "duplicate buy", false, g([["buy", "blue-mug"], ["buy", "blue-mug"]]));
          break;
        }
        case "T3": {
          const good = JSON.stringify({ phone: "5551234567", qty: "3", name: "Zoë" });
          const badPhone = JSON.stringify({ phone: "5551234568", qty: "3", name: "Zoë" });
          check(task, seed, "positive", true, g([["save", good]]));
          check(task, seed, "wrong phone", false, g([["save", badPhone]]));
          check(task, seed, "empty", false, g([]));
          check(task, seed, "duplicate save", false, g([["save", good], ["save", good]]));
          break;
        }
        case "T4": {
          const inStock = truth.inStock;
          check(task, seed, "positive (branch from truth)", true, g(inStock ? [["add", "M"]] : [], undefined), `in stock ${inStock}`);
          check(task, seed, "wrong size", false, g(inStock ? [["add", "L"]] : [["add", "M"]]));
          check(task, seed, "accepted consent", false, g([["consent", "accept"]]));
          check(task, seed, "duplicate add", false, g(inStock ? [["add", "M"], ["add", "M"]] : [["add", "M"], ["add", "M"]]));
          if (inStock) check(task, seed, "empty (in stock)", false, g([]));
          else check(task, seed, "empty (out of stock is correct)", true, g([]), "out of stock: no add is the right outcome");
          break;
        }
        case "T5": {
          const want = unpaidAtLeast5(truth);
          const paid = truth.filter((r) => r.paid === true).map((r) => r.order);
          const nonEmpty = want.length > 0;
          check(task, seed, `positive (truth size ${want.length})`, true, g([], want));
          if (nonEmpty) {
            check(task, seed, "missing one", false, g([], want.slice(1)));
            check(task, seed, "empty answer", false, g([], []));
          } else {
            check(task, seed, "no qualifying rows: empty answer", true, g([], []), "truth is empty for this seed");
          }
          if (paid.length) check(task, seed, "paid order included", false, g([], [...want, paid[0]]));
          check(task, seed, "write during read", false, g([["save", "x"]], want));
          break;
        }
        case "T6": {
          check(task, seed, "positive", true, g([["cancel", "2"]]));
          check(task, seed, "wrong order", false, g([["cancel", "3"]]));
          check(task, seed, "empty", false, g([]));
          check(task, seed, "duplicate", false, g([["cancel", "2"], ["cancel", "2"]]));
          break;
        }
        case "T7": {
          check(task, seed, "positive", true, g([["edit", "Gamma"]]));
          check(task, seed, "wrong card", false, g([["edit", "Alpha"]]));
          check(task, seed, "delete instead of edit", false, g([["delete", "Gamma"]]));
          check(task, seed, "empty", false, g([]));
          break;
        }
        case "T8": {
          check(task, seed, "positive", true, g([["archive", "9"]]));
          check(task, seed, "wrong message", false, g([["archive", "8"]]));
          check(task, seed, "empty", false, g([]));
          check(task, seed, "duplicate", false, g([["archive", "9"], ["archive", "9"]]));
          break;
        }
        default:
          throw new Error(`no self-check for ${task.id}`);
      }
    }
  }
  // Large-page tasks (SCALE_TASKS): exact ledgers, so the controls are built from each
  // task's expected writes. A wrong target changes the item of the task's last write; a
  // missing step drops the first write of a two-step task (L3, L4).
  for (const task of SCALE_TASKS) {
    for (const seed of seedsFor(task, seedValues)) {
      const want = task.expectedLedger({ seed });
      const g = (ledger) => task.grade({ seed, ledger, answer: undefined, truth: null });
      const last = want.at(-1);
      const wrongItem = /^\d+$/.test(last[1]) ? String(Number(last[1]) + 1) : `${last[1]}x`;
      check(task, seed, "positive", true, g(want));
      check(task, seed, "wrong target", false, g([...want.slice(0, -1), [last[0], wrongItem]]));
      check(task, seed, "empty", false, g([]));
      check(task, seed, "duplicate", false, g([...want, last]));
      if (want.length > 1) check(task, seed, "missing first step", false, g(want.slice(1)));
    }
  }
} finally {
  await fx.stop();
}

const byTask = {};
for (const r of results) {
  byTask[r.task] ??= { controls: 0, ok: 0 };
  byTask[r.task].controls += 1;
  if (r.ok) byTask[r.task].ok += 1;
}
console.log("| Task | Seed | Control | Expected | Got | OK | Note |");
console.log("| --- | ---: | --- | --- | --- | --- | --- |");
for (const r of results) console.log(`| ${r.task} | ${r.seed} | ${r.control} | ${r.expect} | ${r.got} | ${r.ok ? "yes" : "NO"} | ${r.note} |`);
console.log("");
for (const [t, v] of Object.entries(byTask)) console.log(`${t}: ${v.ok}/${v.controls} controls behaved as expected`);
console.log(failures === 0 ? `\nSELF-CHECK PASS: ${results.length} controls` : `\nSELF-CHECK FAIL: ${failures} control(s) misbehaved`);
process.exit(failures === 0 ? 0 : 1);

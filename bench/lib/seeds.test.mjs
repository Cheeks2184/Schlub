// --seed-values parsing (tasks.mjs parseSeedValues, seedsFor). Test-only.
import { test } from "node:test";
import assert from "node:assert/strict";
import { parseSeedValues, seedsFor, taskById, deepOrderFor, SCALE_ROWS } from "../tasks.mjs";

test("seed value lists and ranges", () => {
  assert.equal(parseSeedValues(undefined), null);
  assert.equal(parseSeedValues(""), null);
  assert.deepEqual(parseSeedValues("1-5"), [1, 2, 3, 4, 5]);
  assert.deepEqual(parseSeedValues("1,3,6-7,3"), [1, 3, 6, 7]);
  assert.equal(parseSeedValues("1-20").length, 20);
  for (const bad of ["0-3", "5-2", "a", "1-", "-1", "1-2000"]) assert.throws(() => parseSeedValues(bad), bad);
});

test("an override replaces each task's own seeds; none keeps them", () => {
  const t6 = taskById("T6");
  assert.deepEqual(seedsFor(t6, null), t6.seeds);
  assert.deepEqual(seedsFor(t6, [7, 8]), [7, 8]);
});

test("L2's row stays inside the table for seeds up to 20", () => {
  for (let s = 1; s <= 20; s++) assert.ok(Number(deepOrderFor(s)) <= SCALE_ROWS, `seed ${s}`);
});

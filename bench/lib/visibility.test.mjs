// Every benchmark task has an entry in fixture/visibility.json: the facts it needs and the
// results its actions show. tests/s13b_visibility.rs walks the entries with the scripted client
// and requires each of them in a default answer (docs/s13b.md, increment 2). This test makes
// sure that a task cannot be added, or its page changed, without that.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import * as suite from "../tasks.mjs";

const { cases } = JSON.parse(readFileSync(new URL("../../fixture/visibility.json", import.meta.url), "utf8"));
// Every list of tasks the module exports, so that a new list is covered as well.
const tasks = new Map(Object.values(suite).filter(Array.isArray).flat().filter((t) => t?.pageFor).map((t) => [t.id, t]));
// A task names its page below /s3/, an entry names it from the root.
const address = (path) => { const u = new URL(path, "http://x/s3/"); u.searchParams.sort(); return u.pathname + u.search; };

test("every task lists the facts it needs and the results it shows", () => {
  assert.ok(tasks.size >= 18, `${tasks.size} tasks found`);
  for (const t of tasks.values()) {
    const mine = cases.filter((c) => c.id === t.id);
    assert.ok(mine.length > 0, `${t.id} has no entry in fixture/visibility.json`);
    for (const c of mine) {
      const seed = t.seeds.find((s) => address(t.pageFor(s)) === address(c.page));
      assert.notEqual(seed, undefined, `${t.id}: ${c.page} is not its page for any of its seeds`);
      // What the task's graders and reports say of its result holds for the entry.
      if (c.steps.length > 0) assert.equal(c.steps.some((s) => s.silent && s === c.steps.at(-1)), t.silentResult === true, `${t.id}: silent result`);
      if (t.statusTextFor) assert.ok(c.steps.some((s) => s.shows?.includes(t.statusTextFor(seed))), `${t.id}: "${t.statusTextFor(seed)}" is not listed as a result`);
    }
  }
});

test("every entry belongs to a task or to a development page", () => {
  for (const c of cases) assert.ok(tasks.has(c.id) || c.id.startsWith("dev-"), c.id);
});

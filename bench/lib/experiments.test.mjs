// Unit tests for the Schlub experiment arms (bench/lib/experiments.mjs).
import { test } from "node:test";
import assert from "node:assert/strict";
import { parseExperiments, experimentArgs } from "./experiments.mjs";
import { serverArgv } from "../controller/drivers/schlub.mjs";

test("no value is the default arm", () => {
  assert.deepEqual(parseExperiments(undefined), []);
  assert.deepEqual(parseExperiments(""), []);
});

test("names become flags, once each, in order", () => {
  const names = parseExperiments("write-delta, network-hints,write-delta");
  assert.deepEqual(names, ["write-delta", "network-hints"]);
  assert.deepEqual(experimentArgs(names), ["--experiment", "write-delta", "--experiment", "network-hints"]);
});

test("an unknown name is refused, never dropped", () => {
  assert.throws(() => parseExperiments("write-delta,faster"), /unknown Schlub experiment 'faster'/);
});

test("the Schlub controller driver passes the arm to the server", () => {
  const cfg = { schlubBin: "schlub", chrome: "chrome", schlubExperiments: ["scoped-reads"] };
  assert.deepEqual(serverArgv({ cfg, allowedOrigin: "http://127.0.0.1:1" }).slice(-2), ["--experiment", "scoped-reads"]);
  assert.equal(serverArgv({ cfg: { ...cfg, schlubExperiments: [] }, allowedOrigin: "x" }).includes("--experiment"), false);
});

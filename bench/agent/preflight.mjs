#!/usr/bin/env node
// Grading preflight for held-out evaluations (test-only, never shipped).
//
// Proves, before any session with a model, that the harness, the suite's graders and the reports
// give known work its known result (lib/preflight.mjs says what is known, and why this exists).
// Nothing is simulated except the model: each session is an ordinary agent/run.mjs --heldout job
// whose agent CLI is a stand-in that plays a scripted session (lib/standin.mjs) against the real
// browser tool, real Chrome and the suite's own fixture. Three parts, per harness:
//
//   1. The public conformance suite (bench/conformance): every kind of session in KINDS.
//   2. The sealed suite's own scripted cases (its preflight.mjs): a session that must pass for every
//      task and evaluated seed, and every wrong outcome each task allows.
//   3. The choice of the strongest other tool: every configured tool does the same work equally
//      well at different token costs, with the alphabetically first tool the dearest.
//
// Every row is compared with its known outcome. Then every kind's rows go through the held-out
// summary and the sealed report, and each count they state is compared with one added up by hand.
//
// Usage:
//   node agent/preflight.mjs --out DIR [--heldout DIR] [--harness claude-code,codex]
//        [--schlub BIN [--schlub BIN]] [--seeds N | --seed-values 1-5] [--jobs 4]
//   --heldout  the sealed suite; without it only parts 1 and 3 run and the record allows nothing
//   --schlub   each Schlub binary the evaluation will use, at most two (candidate, then control);
//              default BENCH_SCHLUB, else target/release/schlub
//   BENCH_PLAYWRIGHT_CLI, BENCH_CHROME_DEVTOOLS_CLI, BENCH_AGENT_BROWSER, as for agent/run.mjs: at
//   least two are needed for part 3. BENCH_CODEX_CHECK: the real codex binary, for Codex.
//
// Output, in a directory that must not exist yet or be empty:
//   preflight.json  the record agent/run.mjs --preflight needs. Aggregates only: safe to share
//   details.json    each disagreement with its task. For a sealed suite, for the evaluator only
//   jobs/           the jobs. Sealed content for a sealed suite
// Exit 0 when everything agrees, 1 when anything does not (the record then says so and allows
// nothing), 2 for a usage error.

import { spawn } from "node:child_process";
import { existsSync, mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { parseSeedValues } from "../tasks.mjs";
import { sha256File } from "../lib/manifest.mjs";
import { entriesOf, expectedEntries, heldoutPrompt, suiteProblems } from "../lib/heldout-contract.mjs";
import { KINDS, PREFLIGHT_VERSION, caseProblems, countProblems, coverageProblems, expectedCounts, finalMessage, harnessSha256, pairDigest, reportedCounts, rowProblems, selectCases, summaryCounts } from "../lib/preflight.mjs";
import { SIDE_LABELS, SIDE_TOOL, runSealed } from "../lib/sealed-report.mjs";

const HERE = dirname(fileURLToPath(import.meta.url));
const BENCH = resolve(HERE, "..");
const CONFORMANCE = join(BENCH, "conformance");
const STANDIN = { "claude-code": { BENCH_CLAUDE: join(BENCH, "lib/fake-claude.mjs") }, codex: { BENCH_CODEX: join(BENCH, "lib/fake-codex.mjs") } };
/** The other tools and the variable that configures each. agent-browser has no Codex arm. */
const OTHERS = { playwright: "BENCH_PLAYWRIGHT_CLI", "chrome-devtools": "BENCH_CHROME_DEVTOOLS_CLI", "agent-browser": "BENCH_AGENT_BROWSER" };

class UsageError extends Error {}

function parseArgs(argv) {
  const a = { schlub: [], harnesses: ["claude-code"], seeds: null, seedValues: null, jobs: 4 };
  for (let i = 0; i < argv.length; i++) {
    const k = argv[i];
    const v = () => {
      if (argv[i + 1] === undefined) throw new UsageError(`${k} needs a value`);
      return argv[++i];
    };
    if (k === "--out") a.out = resolve(v());
    else if (k === "--heldout") a.heldout = resolve(v());
    else if (k === "--harness") a.harnesses = v().split(",");
    else if (k === "--schlub") a.schlub.push(resolve(v()));
    else if (k === "--seeds") a.seeds = Number(v());
    else if (k === "--seed-values") a.seedValues = parseSeedValues(v());
    else if (k === "--jobs") a.jobs = Number(v());
    else throw new UsageError(`unknown argument ${k}`);
  }
  if (!a.out) throw new UsageError("--out DIR is required");
  if (existsSync(a.out) && readdirSync(a.out).length) throw new UsageError(`${a.out} is not empty; a preflight never resumes`);
  for (const h of a.harnesses) if (!STANDIN[h]) throw new UsageError(`unknown harness ${h}`);
  for (const [k, x] of [["--jobs", a.jobs], ["--seeds", a.seeds ?? 1]]) if (!Number.isInteger(x) || x < 1) throw new UsageError(`${k} needs a whole number`);
  if (!a.schlub.length) a.schlub = [resolve(process.env.BENCH_SCHLUB ?? join(BENCH, "../target/release/schlub"))];
  if (a.schlub.length > 2) throw new UsageError("--schlub at most twice: the candidate, then the control");
  for (const b of a.schlub) if (!existsSync(b)) throw new UsageError(`no Schlub binary at ${b}`);
  a.others = Object.keys(OTHERS).filter((t) => process.env[OTHERS[t]]);
  for (const h of a.harnesses) if (othersOn(h, a.others).length < 2) throw new UsageError(`the strongest-tool check on ${h} needs two other tools: set ${Object.values(OTHERS).join(", ")}`);
  return a;
}
const othersOn = (harness, others) => (harness === "codex" ? others.filter((t) => t !== "agent-browser") : others);

/**
 * A suite and its scripted cases, each with the writes its task expects. The expected writes and
 * the prompt come from the suite itself, through the same contract the harness uses. Problems with
 * the suite's shape, its cases or their coverage are returned, never worked around.
 */
async function loadCases(name, dir, a) {
  const load = async (f) => (existsSync(join(dir, f)) ? import(pathToFileURL(join(dir, f)).href) : {});
  const suite = { dir, tasks: (await load("tasks.mjs")).TASKS, startFixture: (await load("fixture.mjs")).startFixture, preflight: (await load("preflight.mjs")).casesFor };
  const problems = suiteProblems(suite);
  const out = { name, dir, sha256: sha256File(join(dir, "MANIFEST.sha256")), cases: [], problems };
  if (problems.length) return out;
  const fx = await suite.startFixture();
  try {
    const cases = [];
    const wanted = [];
    for (const task of suite.tasks) {
      const seeds = name === "conformance" ? task.seeds : a.seedValues ?? (a.seeds ? task.seeds.slice(0, a.seeds) : task.seeds);
      for (const seed of seeds) {
        const truth = task.truthPath ? await fx.getJson(task.truthPath(seed)) : null;
        const expected = expectedEntries(task, { seed, truth });
        const url = new URL(fx.pageUrl(task.pageFor(seed)));
        wanted.push({ task: task.id, seed, expected, asksAnswer: !!task.answerFormat });
        for (const c of suite.preflight(task, seed)) {
          cases.push({ ...c, task: task.id, seed, expected, writes: entriesOf(c.writes, "a case's writes"), path: url.pathname + url.search, prompt: heldoutPrompt(task, "{{url}}", seed) });
        }
      }
    }
    out.covers = wanted.map((w) => pairDigest(out.sha256, w.task, w.seed)).sort();
    out.seeds = [...new Set(wanted.map((w) => w.seed))].sort((x, y) => x - y);
    problems.push(...caseProblems(cases), ...coverageProblems(cases, wanted));
    if (name === "conformance") for (const k of Object.keys(KINDS)) if (!cases.some((c) => c.kind === k)) problems.push(`no '${k}' case`);
    out.cases = selectCases(cases);
  } catch (e) {
    problems.push(`its cases could not be read: ${e.message}`);
  } finally {
    await fx.stop();
  }
  return out;
}

/** One agent/run.mjs job over one case per task, all at one seed. Returns its rows, or an error. */
async function runJob(j) {
  mkdirSync(j.dir, { recursive: true });
  // Beside the job, not in it: the report reads every directory under its root as a job.
  const script = `${j.dir}.script.json`;
  writeFileSync(script, JSON.stringify({ sessions: j.cases.map((c) => ({ prompt: c.prompt, path: c.path, final: finalMessage(c.kind, c.answer), tokens: j.tokens ?? 1, steps: j.steps(c) })) }));
  const env = { ...process.env, ...STANDIN[j.harness], BENCH_STANDIN_DRIVE: "script", BENCH_STANDIN_SCRIPT: script, BENCH_SCHLUB: j.schlub, BENCH_CODEX_AUTH: "none" };
  // A stand-in cannot spend anything, and an experiment or report mode would be another harness.
  for (const k of ["BENCH_SCHLUB_EXPERIMENTS", "BENCH_REPORT_MODE", "ANTHROPIC_API_KEY", "OPENAI_API_KEY"]) delete env[k];
  const args = [join(HERE, "run.mjs"), "--harness", j.harness, "--heldout", j.suite.dir, "--out", j.dir, "--tools", j.tool, "--tasks", j.cases.map((c) => c.task).join(","), "--seed-values", String(j.seed), "--timeout-ms", "120000"];
  const r = await new Promise((done) => {
    const p = spawn(process.execPath, args, { env, stdio: ["ignore", "ignore", "pipe"] });
    let err = "";
    p.stderr.on("data", (d) => (err = (err + d).slice(-4000)));
    p.on("close", (code) => done({ code, err }));
  });
  // Each job keeps its own copy of the binary; its hash is in the manifest.
  rmSync(join(j.dir, "bin"), { recursive: true, force: true });
  if (r.code !== 0) return { rows: [], error: r.err };
  return { rows: readFileSync(join(j.dir, "runs.jsonl"), "utf8").split("\n").filter(Boolean).map((l) => JSON.parse(l)), summary: JSON.parse(readFileSync(join(j.dir, "summary.json"), "utf8")) };
}

/** Run `fn` over `items`, `n` at a time, keeping their order. */
async function pool(items, n, fn) {
  const out = new Array(items.length);
  let next = 0;
  await Promise.all(Array.from({ length: Math.min(n, items.length) }, async () => {
    while (next < items.length) {
      const i = next++;
      out[i] = await fn(items[i]);
    }
  }));
  return out;
}

/** Cases as jobs: one per kind and seed, and one more for each further case of a task in a kind. */
function groups(cases) {
  const g = new Map();
  for (const c of cases) {
    for (let n = 1; ; n++) {
      const k = `${c.kind}-${n}`;
      const slot = g.get(k)?.get(c.seed) ?? [];
      if (slot.some((x) => x.task === c.task)) continue;
      if (!g.has(k)) g.set(k, new Map());
      g.get(k).set(c.seed, [...slot, c]);
      break;
    }
  }
  return [...g].flatMap(([group, bySeed]) => [...bySeed].map(([seed, cs]) => ({ group, seed, cases: cs })));
}

async function main() {
  const a = parseArgs(process.argv.slice(2));
  mkdirSync(a.out, { recursive: true });
  const t0 = Date.now();
  // `problems` may be shared: no task, answer or grader reason. `details` may not.
  const problems = [];
  const details = [];
  const suites = [await loadCases("conformance", CONFORMANCE, a)];
  if (a.heldout) suites.push(await loadCases("sealed", a.heldout, a));
  for (const s of suites) for (const p of s.problems) problems.push(`${s.name} suite: ${p}`);
  const builds = [["candidate", a.schlub[0]], ["control", a.schlub[1] ?? a.schlub[0]]];
  const jobs = [];
  // Without sound cases there is nothing to compare: report that and run nothing.
  if (!problems.length) {
    for (const harness of a.harnesses) {
      for (const suite of suites) {
        for (const g of groups(suite.cases)) {
          for (const [side, schlub] of a.schlub[1] ? builds : builds.slice(0, 1)) {
            jobs.push({ ...g, harness, suite, side, tool: "schlub", schlub, steps: (c) => c.steps, root: join(a.out, "jobs", harness, suite.name, g.group) });
          }
        }
      }
      // Part 3. Every tool leaves the same right writes, sent past the browser because the scripted
      // calls are Schlub's own; only the synthetic token cost differs.
      const others = othersOn(harness, a.others).sort();
      const positive = suites[0].cases.filter((c) => c.seed === suites[0].seeds[0] && ["correct", "read_correct", "refusal"].includes(c.kind));
      const cost = { candidate: 1, control: 1, ...Object.fromEntries(others.map((t, i) => [t, others.length - i])) };
      for (const side of ["candidate", "control", ...others]) {
        jobs.push({
          group: "strongest", seed: suites[0].seeds[0], cases: positive, harness, suite: suites[0], side, tool: SIDE_TOOL[side], tokens: cost[side],
          schlub: side === "control" ? builds[1][1] : builds[0][1],
          steps: (c) => [{ plan: true }, ...c.writes.map((e) => ({ request: { path: "/write", method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify(e) } }))],
          root: join(a.out, "jobs", harness, "strongest"),
        });
      }
    }
  }
  for (const j of jobs) j.dir = join(j.root, j.harness, j.side, `s${j.seed}`);
  const total = jobs.reduce((n, j) => n + j.cases.length, 0);
  console.error(`preflight: ${total} scripted sessions in ${jobs.length} jobs`);
  let finished = 0;
  const results = await pool(jobs, a.jobs, async (j) => {
    const r = await runJob(j);
    finished += j.cases.length;
    console.error(`preflight: ${finished}/${total}`);
    return r;
  });

  // Rows against their known outcomes, and each job's own summary.
  const kinds = {};
  const disagree = new Map();
  jobs.forEach((j, i) => {
    const r = results[i];
    const at = `${j.harness}, ${j.suite.name} suite, ${j.side}, ${j.group}`;
    if (r.error !== undefined) {
      problems.push(`${at}: the job failed (details.json)`);
      details.push({ at, error: r.error });
      return;
    }
    for (const c of j.cases) {
      const row = r.rows.find((x) => x.task === c.task && x.seed === c.seed);
      const p = row ? rowProblems(row, c) : [{ field: "row", want: "recorded", got: "missing" }];
      const k = (kinds[c.kind] ??= { sessions: 0, agree: 0 });
      k.sessions++;
      if (!p.length) k.agree++;
      for (const x of p) {
        const key = `${j.harness}, ${j.suite.name} suite, ${SIDE_LABELS[j.side]}: kind '${c.kind}' disagrees on ${x.field}`;
        disagree.set(key, (disagree.get(key) ?? 0) + 1);
        details.push({ at, task: c.task, seed: c.seed, ...x, reason: row?.reason ?? null, invalidReason: row?.invalidReason ?? null });
      }
    }
    for (const p of countProblems(expectedCounts(j.cases), summaryCounts(r.summary.byTool[j.tool]))) problems.push(`${at}: held-out summary: ${p}`);
  });
  for (const [m, n] of disagree) problems.push(`${m} (${n} session(s))`);

  // The sealed report over each kind's jobs, and over the strongest-tool jobs.
  let reports = 0;
  const strongest = {};
  const roots = [...new Set(jobs.map((j) => j.root))];
  for (const root of roots) {
    const mine = jobs.filter((j) => j.root === root);
    const at = `${mine[0].harness}, ${mine[0].suite.name} suite, ${mine[0].group}: sealed report`;
    if (mine.some((j) => results[jobs.indexOf(j)].error !== undefined)) continue; // already reported
    let made;
    try {
      made = runSealed({ root, manifestSha: mine[0].suite.sha256, candidateSha: sha256File(builds[0][1]), controlSha: sha256File(builds[1][1]), seeds: 1, standIn: true });
    } catch (e) {
      problems.push(`${at}: refused or failed (details.json)`);
      details.push({ at, error: String(e.stack ?? e) });
      continue;
    }
    reports++;
    const arm = made.report.arms[0];
    for (const side of new Set(mine.map((j) => j.side))) {
      const cases = mine.filter((j) => j.side === side).flatMap((j) => j.cases);
      for (const p of countProblems(expectedCounts(cases), reportedCounts(arm.sides[side], { schlub: SIDE_TOOL[side] === "schlub" }))) problems.push(`${at}, ${SIDE_LABELS[side]}: ${p}`);
    }
    if (mine[0].group === "strongest") {
      // Equal success everywhere, so the cheapest tool must be chosen: the last by name here.
      const want = othersOn(mine[0].harness, a.others).sort().at(-1);
      strongest[mine[0].harness] = { tools: othersOn(mine[0].harness, a.others).sort(), expected: want, chosen: arm.strongestOther };
      if (arm.strongestOther !== want) problems.push(`${at}: chose ${arm.strongestOther} on a tie, not the cheapest, ${want}`);
      if (!made.markdown.includes(`**Gate: ${SIDE_LABELS.candidate} against ${SIDE_LABELS[want]}:`)) problems.push(`${at}: its gate table is not against ${want}`);
    }
  }

  const record = {
    version: PREFLIGHT_VERSION,
    pass: problems.length === 0,
    at: new Date().toISOString(),
    // null without --heldout: the record then allows no evaluation.
    suiteSha256: a.heldout ? suites[1].sha256 : null,
    conformanceSha256: suites[0].sha256,
    harnessSha256: harnessSha256(),
    harnesses: a.harnesses,
    seeds: (suites[1] ?? suites[0]).seeds ?? [],
    // Every task and seed whose cases ran, as digests: what a job is checked against.
    covers: (suites[1] ?? suites[0]).covers ?? [],
    schlubSha256: [...new Set(a.schlub.map(sha256File))],
    sessions: total,
    reports,
    kinds,
    strongest,
    seconds: Math.round((Date.now() - t0) / 1000),
    problems,
  };
  writeFileSync(join(a.out, "preflight.json"), JSON.stringify(record, null, 2) + "\n");
  writeFileSync(join(a.out, "details.json"), JSON.stringify(details, null, 2) + "\n");
  for (const p of problems) console.error(`- ${p}`);
  console.error(record.pass ? `PASS: ${total} sessions and ${reports} reports gave their known results (${record.seconds} s)` : `FAIL: ${problems.length} problem(s); no evaluation may start on this record`);
  return record.pass ? 0 : 1;
}

main().then(
  (code) => process.exit(code),
  (e) => {
    console.error(e instanceof UsageError ? e.message : e);
    process.exit(e instanceof UsageError ? 2 : 1);
  },
);

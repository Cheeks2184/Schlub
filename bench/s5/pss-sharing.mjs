#!/usr/bin/env node
// Does one browser tree's PSS depend on how many OTHER browsers run on the host?
// (test-only, never shipped; see bench/s5/README.md#pss-and-other-browsers)
//
//   node bench/s5/pss-sharing.mjs --out <file.json> [--others 8] [--samples 10]
//
// PSS divides each shared page (Chrome's own code, shared libraries) among every process
// that maps it. A tree measured while other Chrome processes run is therefore charged less
// than the same tree measured alone. The S5 mixed soak ran beside other browser work for
// its first hour (the 4x40 soak, then the release gates) and alone afterwards, so its PSS
// levels could rise across generations without any change in the tree itself.
//
// Method. One subject controller opens a session on the S5 multi-origin page and stays
// idle. Its tree is sampled (PSS and USS: private, unshared memory) in three phases:
//   alone      no other browser on the host
//   crowded    --others more controllers, each idle on the same page
//   alone2     after they all closed
// If sharing explains the soak's drift, PSS is lower in `crowded` than in `alone` and
// `alone2`, while USS stays level. Run it on an otherwise idle host.
import { writeFileSync } from "node:fs";
import { join } from "node:path";
import {
  Controller,
  startFixture,
  scanProcs,
  treeOf,
  newRunId,
  runBase,
  removeBase,
  sleep,
  median,
  hostFacts,
  nowIso,
} from "./common.mjs";
import { readFileSync } from "node:fs";

function argv() {
  const a = { others: 8, samples: 10, out: null };
  const v = process.argv.slice(2);
  for (let i = 0; i < v.length; i++) {
    if (v[i] === "--others") a.others = Number(v[++i]);
    else if (v[i] === "--samples") a.samples = Number(v[++i]);
    else if (v[i] === "--out") a.out = v[++i];
    else throw new Error(`unknown argument ${v[i]}`);
  }
  if (!a.out) throw new Error("--out FILE is required");
  return a;
}

/** Pss and private (USS) kB of one process from smaps_rollup; zeros if it has gone. */
function mem(pid) {
  try {
    const t = readFileSync(`/proc/${pid}/smaps_rollup`, "utf8");
    const kb = (k) => Number((t.match(new RegExp(`^${k}:\\s+(\\d+) kB`, "m")) ?? [0, 0])[1]);
    return { pss: kb("Pss"), uss: kb("Private_Clean") + kb("Private_Dirty") };
  } catch {
    return { pss: 0, uss: 0 };
  }
}

/** All Chrome processes on the host (any user's), to show what else was running. */
function chromeCount(procs) {
  let n = 0;
  for (const p of procs.values()) if (/\/chrome(\s|$)|google-chrome/.test(p.cmd)) n++;
  return n;
}

async function openOn(ctl, url) {
  const open = await ctl.call("session", { kind: "open" });
  if (!open.ok) throw new Error(`${ctl.name}: session open failed: ${JSON.stringify(open).slice(0, 300)}`);
  const nav = await ctl.call("navigate", { kind: "go", url }, { session: open.session });
  if (!nav.ok) throw new Error(`${ctl.name}: navigate failed: ${JSON.stringify(nav).slice(0, 300)}`);
  return open.session;
}

async function sampleTree(subject, n, label) {
  const cache = new Map();
  const rows = [];
  for (let i = 0; i < n; i++) {
    await sleep(1000);
    const procs = scanProcs(cache);
    const members = treeOf(procs, { roots: [subject.pid] });
    let pss = 0;
    let uss = 0;
    for (const pid of members.keys()) {
      const m = mem(pid);
      pss += m.pss;
      uss += m.uss;
    }
    rows.push({ pss, uss, pids: members.size, chromeOnHost: chromeCount(procs) });
  }
  const pick = (k) => median(rows.map((r) => r[k]));
  console.error(`[${label}] tree PSS ${pick("pss")} kB, USS ${pick("uss")} kB, ${pick("pids")} processes, ${pick("chromeOnHost")} Chrome processes on the host`);
  return { label, samples: rows, medianPssKb: pick("pss"), medianUssKb: pick("uss"), medianPids: pick("pids"), medianChromeOnHost: pick("chromeOnHost") };
}

async function main() {
  const args = argv();
  const runId = newRunId();
  const base = runBase(runId);
  const fx = await startFixture();
  const o = fx.origins;
  const url = `${o.allowed}/s5/page`;
  const grants = [
    ["--allow-frame-origin", o.second],
    ["--allow-resource-origin", o.third],
  ];
  const mk = (name) => new Controller({ name, tmpdir: join(base, name), allow: [o.allowed], grants }).start();
  const report = { tool: "bench/s5/pss-sharing.mjs", startedAt: nowIso(), host: hostFacts(), config: { others: args.others, samples: args.samples, page: "/s5/page (page, frame and resource origins)" }, phases: [] };
  const subject = mk("subject");
  const others = [];
  try {
    await openOn(subject, url);
    await sleep(3000); // let the page settle
    report.phases.push(await sampleTree(subject, args.samples, "alone"));
    for (let i = 0; i < args.others; i++) others.push(mk(`other${i}`));
    await Promise.all(others.map((c) => openOn(c, url)));
    await sleep(3000);
    report.phases.push(await sampleTree(subject, args.samples, "crowded"));
    await Promise.all(others.map((c) => c.shutdown()));
    others.length = 0;
    await sleep(3000);
    report.phases.push(await sampleTree(subject, args.samples, "alone2"));
  } finally {
    await Promise.all(others.map((c) => c.shutdown().catch(() => {})));
    await subject.shutdown().catch(() => {});
    fx.stop?.();
    removeBase(base);
  }
  const [a, c, a2] = report.phases;
  report.result = {
    pssCrowdedMinusAloneKb: c.medianPssKb - a.medianPssKb,
    pssAlone2MinusAloneKb: a2.medianPssKb - a.medianPssKb,
    ussCrowdedMinusAloneKb: c.medianUssKb - a.medianUssKb,
    ussAlone2MinusAloneKb: a2.medianUssKb - a.medianUssKb,
  };
  report.finishedAt = nowIso();
  writeFileSync(args.out, JSON.stringify(report, null, 2) + "\n");
  console.error(JSON.stringify(report.result));
}

main().catch((e) => {
  console.error(e);
  process.exit(1);
});

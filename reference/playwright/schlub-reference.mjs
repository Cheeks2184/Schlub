#!/usr/bin/env node
// Playwright reference for the S1 gate. Test-only; never shipped.
//
// It accepts the same command line as `schlub run --json --allow-origin ORIGIN
// [--engine PATH]` and reads the same canonical fixture job on stdin, so the S1
// gate runner can drive it through the identical runner, grader and process,
// memory and network observations. It understands only the canonical
// four-step fixture job (navigate, fill by label, click by role with a visible
// expectation, observe text). Anything else is refused.
//
// Fairness choices (documented in docs/decisions/D1-backend.md):
// - same system Chrome binary as Schlub, launched over Playwright's default
//   pipe transport, with Chromium's sandbox ON (`chromiumSandbox: true`;
//   Playwright's default would pass --no-sandbox);
// - requests outside the granted origin are aborted through `context.route`,
//   mirroring Schlub's origin policy for the fixture page;
// - the same `--host-resolver-rules` as Schlub, so the browser cannot resolve any
//   name but the granted host. Without it, Playwright-launched Chrome looked up
//   content-autofill.googleapis.com and www.gstatic.com on every run (observed in
//   the S1 gate's packet capture), which the isolated namespace would flag;
// - Playwright's own default launch flags are otherwise kept.

import { chromium } from 'playwright-core';

const SYSTEM_CHROME = '/opt/google/chrome/chrome';

function fail(code, message, exit = 2) {
  process.stdout.write(JSON.stringify({ v: 1, id: null, ok: false, effect: 'none', error: { code, message } }) + '\n');
  process.exit(exit);
}

function parseArgs(argv) {
  if (argv[0] !== 'run' || !argv.includes('--json')) fail('invalid_request', 'usage: run --json --allow-origin ORIGIN [--engine PATH]');
  let allow = null;
  let engine = SYSTEM_CHROME;
  for (let i = 1; i < argv.length; i++) {
    if (argv[i] === '--allow-origin') allow = new URL(argv[++i]).origin;
    else if (argv[i] === '--engine') engine = argv[++i];
    else if (argv[i] !== '--json') fail('invalid_request', `unknown argument ${argv[i]}`);
  }
  if (!allow) fail('invalid_request', '--allow-origin is required');
  return { allow, engine };
}

async function readStdin() {
  const chunks = [];
  for await (const c of process.stdin) chunks.push(c);
  return Buffer.concat(chunks).toString('utf8');
}

// Accept only the canonical fixture job (fixture/src/runner.rs `fixture_job`).
function parseJob(text) {
  const job = JSON.parse(text);
  const s = job?.args?.steps;
  const ok =
    job.v === 1 && job.op === 'batch' && Array.isArray(s) && s.length === 4 &&
    s[0].op === 'navigate' && s[1].op === 'act' && s[1].args.kind === 'fill' && s[1].args.target.label &&
    s[2].op === 'act' && s[2].args.kind === 'click' && s[2].args.target.role && s[2].args.expect?.kind === 'visible' &&
    s[3].op === 'observe' && s[3].args.view === 'text';
  if (!ok) fail('unsupported', 'the reference runner understands only the canonical S1 fixture job');
  return {
    id: job.id,
    url: s[0].args.url,
    label: s[1].args.target.label,
    text: s[1].args.text,
    button: s[2].args.target,
    expect: s[2].args.expect.target,
    maxBytes: s[3].args.maxBytes ?? 8192,
  };
}

const { allow, engine } = parseArgs(process.argv.slice(2));
const job = parseJob(await readStdin());
const started = performance.now();
const timings = {};
let browser;
let clicked = false;
let result;
try {
  let t = performance.now();
  const host = new URL(allow).hostname;
  browser = await chromium.launch({
    executablePath: engine,
    headless: true,
    chromiumSandbox: true,
    args: [`--host-resolver-rules=MAP * ~NOTFOUND , EXCLUDE ${host}`],
  });
  timings.launchMs = Math.round(performance.now() - t);
  t = performance.now();
  const context = await browser.newContext();
  await context.route('**/*', (route) => {
    let origin = null;
    try { origin = new URL(route.request().url()).origin; } catch { /* unparseable: abort */ }
    return origin === allow ? route.continue() : route.abort('blockedbyclient');
  });
  const page = await context.newPage();
  page.setDefaultTimeout(10_000);
  await page.goto(job.url, { waitUntil: 'domcontentloaded' });
  await page.getByLabel(job.label, { exact: true }).fill(job.text);
  clicked = true;
  await page.getByRole(job.button.role, { name: job.button.name, exact: true }).click();
  await page.getByRole(job.expect.role, { name: job.expect.name, exact: true }).waitFor({ state: 'visible' });
  const body = await page.locator('body').innerText();
  timings.stepsMs = Math.round(performance.now() - t);
  result = {
    v: 1, id: job.id, ok: true, effect: 'verified',
    data: { last: { text: Buffer.from(body).subarray(0, job.maxBytes).toString('utf8') } },
  };
} catch (e) {
  // Mirrors Schlub's rule: once the click may have been sent, the effect is unknown.
  result = { v: 1, id: job.id, ok: false, effect: clicked ? 'unknown' : 'none', error: { code: 'reference_error', message: String(e?.message ?? e).slice(0, 300) } };
} finally {
  const t = performance.now();
  if (browser) await browser.close().catch(() => {});
  timings.closeMs = Math.round(performance.now() - t);
}
result.elapsedMs = Math.round(performance.now() - started);
result.timings = timings;
process.stdout.write(JSON.stringify(result) + '\n');
process.exit(result.ok ? 0 : 1);

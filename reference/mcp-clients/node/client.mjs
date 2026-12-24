#!/usr/bin/env node
/**
 * Independent MCP client check for Schlub, using the official TypeScript SDK
 * (`@modelcontextprotocol/sdk`, pinned exactly in package.json). Run it from the repository
 * root (see README.md in this directory):
 *
 *   node reference/mcp-clients/node/client.mjs [SCHLUB_BIN] [FIXTURE_BIN]
 *
 * One `schlub-fixture` (the sites under test, whose admin origin is never given to the
 * browser) serves the whole run. Three `schlub mcp` processes then run, each over stdio, and
 * the checks are named after what they prove:
 *
 * 1. discovery, task, cancel (the main session, default TMPDIR)
 *    - Discovery. The SDK negotiates by `initialize`. This SDK version does not speak the
 *      2026-07-28 modern protocol, so the expected version is 2025-11-25. A transport hook
 *      records the handshake bytes. The tool list must be exactly the twelve `schlub_*` tools,
 *      each with an object `inputSchema`, and `schlub_describe` must succeed.
 *    - Task. `schlub_batch` opens the allowed form, fills City with "Lisbon", clicks Save, waits
 *      for the "Saved" heading and reads the page. The outcome must be `ok` with effect
 *      `verified` and show "City saved: Lisbon". The fixture's own ledger, read over its admin
 *      origin, must also record the save.
 *    - Cancel. `schlub_wait` on a heading that never appears is abandoned by an AbortSignal
 *      after 500 ms. The SDK must send `notifications/cancelled` for that request, which the
 *      transport hook records. The server then finishes the request with a `cancelled` receipt
 *      and effect `none`. The first status read may still say `pending`, which
 *      docs/interface.md allows, so this check polls until `done` within a bound and records
 *      what it saw first.
 * 2. loss (its own private TMPDIR)
 *    The controller is killed with SIGKILL while a `schlub_wait` is in flight. The in-flight
 *    call must fail with a connection error promptly (not succeed, not hang), a later call must
 *    fail as closed, and the exact error shapes are recorded. The folder is kept for check 3.
 * 3. cleanup (its own private TMPDIR, then the loss folder)
 *    - Normal close. A session is closed with `client.close()`. Within 10 s the schlub process
 *      must have exited, the folder must hold no `schlub-*` data root, and no process may still
 *      name the folder.
 *    - After the loss. `schlub cleanup` run with TMPDIR set to the loss folder must print
 *      `removed` and leave no `schlub-*` root and no process that names that folder.
 *
 * Stdout carries exactly one JSON summary line. Diagnostics go to stderr. The exit status is 0
 * only if every assertion passed.
 */
import { spawn, spawnSync } from 'node:child_process';
import { existsSync, mkdtempSync, readFileSync, readdirSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { basename, dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { Client } from '@modelcontextprotocol/sdk/client/index.js';
import { StdioClientTransport } from '@modelcontextprotocol/sdk/client/stdio.js';
import { ErrorCode, McpError } from '@modelcontextprotocol/sdk/types.js';

// This file lives at reference/mcp-clients/node/client.mjs, so the repo root is three levels up.
const HERE = dirname(fileURLToPath(import.meta.url));
const REPO_ROOT = resolve(HERE, '..', '..', '..');
const DEFAULT_SCHLUB = resolve(REPO_ROOT, 'target', 'release', 'schlub');
const DEFAULT_FIXTURE = resolve(REPO_ROOT, 'target', 'release', 'schlub-fixture');

// The exact tool contract (src/protocol/registry.rs). S3 added extract and events;
// S4b added tab and dialog.
const EXPECTED_TOOLS = [
  'schlub_navigate',
  'schlub_observe',
  'schlub_act',
  'schlub_wait',
  'schlub_batch',
  'schlub_session',
  'schlub_request',
  'schlub_describe',
  'schlub_extract',
  'schlub_events',
  'schlub_tab',
  'schlub_dialog',
];
const REQUEST_ID = 'cancel-me';
const CANCEL_AFTER_MS = 500; // the client abandons schlub_wait after this long
const CANCEL_WAIT_DEADLINE_MS = 20000; // the server-side wait deadline from the brief
const STATUS_POLL_MS = 50;
const STATUS_DEADLINE_MS = 5000; // bound for the cancelled request to reach "done"
const FIRST_STATUS_MAX_MS = 1000; // the status call itself must return promptly
const CANCEL_BUDGET_MS = 5000; // cancellation must take effect well before the 20 s deadline
const LOSS_REQUEST_ID = 'loss-me';
const LOSS_PENDING_MS = 5000; // bound for the in-flight wait to show as pending before the kill
const LOSS_SETTLE_MS = 15000; // bound for a call to fail after the controller is killed
const EXIT_BOUND_MS = 10000; // bound for the process and its folder to be clean after close
const FIXTURE_TIMEOUT_MS = 10000;
const RUN_TIMEOUT_MS = 120000;

const round = (ms) => Math.round(ms * 10) / 10;
const sleep = (ms) => new Promise((done) => setTimeout(done, ms));

/**
 * Collects every failed assertion so one run reports all of its problems. Each assertion
 * belongs to a named check (discovery, task, cancel, loss, cleanup); `results` maps each
 * check that ran to 'pass' or 'fail', so the summary reports them separately.
 */
class Checks {
  constructor() {
    this.failures = [];
    this.results = {};
    this.section = null;
  }

  begin(name) {
    this.section = name;
    this.results[name] ??= 'pass';
  }

  expect(condition, message) {
    if (!condition) {
      this.failures.push(this.section ? `${this.section}: ${message}` : message);
      if (this.section) this.results[this.section] = 'fail';
    }
    return condition;
  }
}

/**
 * Wrap the transport so every JSON-RPC message in and out is recorded with its time, without
 * changing what the SDK sees. The SDK sets `onmessage` before calling `start()`, so the hook
 * wraps the handler at that point.
 */
function tapTransport(transport, wire, elapsed) {
  const originalStart = transport.start.bind(transport);
  transport.start = async () => {
    const inner = transport.onmessage;
    transport.onmessage = (message, extra) => {
      wire.push({ dir: 'in', atMs: elapsed(), message });
      inner?.(message, extra);
    };
    return originalStart();
  };
  const originalSend = transport.send.bind(transport);
  transport.send = (message, options) => {
    wire.push({ dir: 'out', atMs: elapsed(), message });
    return originalSend(message, options);
  };
  return transport;
}

/** Parse the single JSON text block of a tool result into the compact outcome object. */
function outcomeOf(result) {
  const texts = (result.content ?? []).filter((block) => block.type === 'text');
  if (texts.length !== 1) throw new Error(`expected exactly one text block in the tool result, got ${texts.length}`);
  return JSON.parse(texts[0].text);
}

function startFixture(bin) {
  return new Promise((resolveStart, rejectStart) => {
    const child = spawn(bin, [], { stdio: ['pipe', 'pipe', 'pipe'] });
    let fixtureStderrBytes = 0;
    child.stderr.on('data', (chunk) => {
      fixtureStderrBytes += chunk.length;
    });
    let buffer = '';
    const timer = setTimeout(() => {
      child.kill('SIGKILL');
      rejectStart(new Error(`schlub-fixture printed no JSON line within ${FIXTURE_TIMEOUT_MS / 1000} s`));
    }, FIXTURE_TIMEOUT_MS);
    child.stdout.setEncoding('utf8');
    const onData = (chunk) => {
      buffer += chunk;
      const newline = buffer.indexOf('\n');
      if (newline === -1) return;
      clearTimeout(timer);
      child.stdout.off('data', onData);
      try {
        resolveStart({ child, info: JSON.parse(buffer.slice(0, newline)), fixtureStderrBytes: () => fixtureStderrBytes });
      } catch (err) {
        child.kill('SIGKILL');
        rejectStart(err);
      }
    };
    child.stdout.on('data', onData);
    child.on('error', (err) => {
      clearTimeout(timer);
      rejectStart(err);
    });
  });
}

/** Close the fixture's stdin, which makes it exit. Kill it only if it does not. */
function stopFixture(child) {
  return new Promise((resolveStop) => {
    if (child.exitCode !== null || child.signalCode !== null) {
      resolveStop({ exitCode: child.exitCode, signal: child.signalCode, killed: false });
      return;
    }
    let killed = false;
    const timer = setTimeout(() => {
      killed = true;
      child.kill('SIGKILL');
    }, FIXTURE_TIMEOUT_MS);
    child.once('exit', (exitCode, signal) => {
      clearTimeout(timer);
      resolveStop({ exitCode, signal, killed });
    });
    child.stdin.end();
  });
}

/** Read the fixture's server-side ledger. Only ever called with the admin origin. */
async function readLedger(admin) {
  const res = await fetch(`${admin}/state`, { signal: AbortSignal.timeout(5000) });
  if (!res.ok) throw new Error(`ledger read returned HTTP ${res.status}`);
  return res.json();
}

// ---------------------------------------------------------------------------------------------
// Process and folder helpers for the loss and cleanup checks. They read /proc and the data root
// layout that src/engine/launch.rs and src/cleanup.rs define; they never write to the host.
// ---------------------------------------------------------------------------------------------

const ROOT_NAME = /^schlub-[A-Za-z0-9]{6}$/; // a data root: `schlub-` plus six mkdtemp characters

/** A fresh private folder for one schlub process's TMPDIR (mkdtemp: mode 0700). */
function privateFolder() {
  return mkdtempSync(join(tmpdir(), 'mcp-check-'));
}

/** Data roots (`schlub-XXXXXX`) directly inside a folder. */
function rootsIn(folder) {
  return readdirSync(folder)
    .filter((name) => ROOT_NAME.test(name))
    .map((name) => join(folder, name));
}

/** The controller and browser pids from the single data root's owner record, or null. */
function ownerIn(folder) {
  const roots = rootsIn(folder);
  if (roots.length !== 1) return null;
  let text;
  try {
    text = readFileSync(join(roots[0], 'owner'), 'utf8');
  } catch {
    return null;
  }
  const controller = /^controller (\d+) \d+$/m.exec(text);
  const browser = /^browser (\d+)(?: \d+)?$/m.exec(text);
  return {
    root: roots[0],
    controller: controller ? Number(controller[1]) : null,
    browser: browser ? Number(browser[1]) : null,
  };
}

/** The parent pid of a process from /proc, or null when it is gone. */
function parentPid(pid) {
  let stat;
  try {
    stat = readFileSync(`/proc/${pid}/stat`, 'utf8');
  } catch {
    return null;
  }
  // Field 2 (the command name) is in parentheses and may hold spaces; the fields after it follow.
  const fields = stat.slice(stat.lastIndexOf(')') + 2).split(' ');
  return Number(fields[1]);
}

/** Whether a pid names a live process. A zombie has already ended and holds nothing. */
function pidAlive(pid) {
  let stat;
  try {
    stat = readFileSync(`/proc/${pid}/stat`, 'utf8');
  } catch {
    return false;
  }
  const state = stat.slice(stat.lastIndexOf(')') + 2).split(' ')[0];
  return state !== 'Z' && state !== 'X';
}

/** Pids of processes with an argument (on the command line) that contains `needle`. */
function pidsNaming(needle) {
  const pids = [];
  for (const entry of readdirSync('/proc')) {
    if (!/^\d+$/.test(entry)) continue;
    let cmdline;
    try {
      cmdline = readFileSync(`/proc/${entry}/cmdline`, 'utf8');
    } catch {
      continue; // gone, or not readable by this user
    }
    if (cmdline.split('\0').some((arg) => arg.includes(needle))) pids.push(Number(entry));
  }
  return pids;
}

/** Poll `test` every 100 ms until it returns a truthy value or `ms` passes. Returns it, or null. */
async function pollUntil(ms, test) {
  const deadline = performance.now() + ms;
  for (;;) {
    const value = test();
    if (value) return value;
    if (performance.now() >= deadline) return null;
    await sleep(100);
  }
}

/** Await `promise` for at most `ms`. Reports how it ended; never throws. */
async function settle(promise, ms) {
  let timer;
  const timeout = new Promise((resolveTimeout) => {
    timer = setTimeout(() => resolveTimeout({ settled: 'hang' }), ms);
  });
  const first = promise.then(
    (value) => ({ settled: 'resolved', value }),
    (error) => ({ settled: 'rejected', error }),
  );
  const outcome = await Promise.race([first, timeout]);
  clearTimeout(timer);
  return outcome;
}

/** The parts of an error that the report records: its class, name, JSON-RPC code and message. */
function errorShape(error) {
  return {
    class: error?.constructor?.name ?? null,
    name: error?.name ?? null,
    code: error?.code ?? null,
    message: String(error?.message ?? error),
  };
}

/**
 * Whether an error is the transport kind: the SDK's ConnectionClosed, or a plain message saying
 * the connection closed or was never open. An outcome, a server error or a timeout is not.
 */
function isConnectionError(error) {
  if (error instanceof McpError) return error.code === ErrorCode.ConnectionClosed;
  return /connection|closed|not connected/i.test(String(error?.message ?? ''));
}

/** Wait for a child's stderr pipe to end (bounded), so everything it wrote is captured. */
async function streamEnd(stream) {
  if (stream.readableEnded) return;
  await new Promise((done) => {
    const timer = setTimeout(done, 2000);
    stream.once('end', () => {
      clearTimeout(timer);
      done();
    });
  });
}

/**
 * Stop whatever is still running for a folder this check made, then remove the folder. Used on
 * every exit, so a failed run does not leave browsers behind. Only folders from privateFolder().
 */
function disposeFolder(folder) {
  for (const pid of pidsNaming(folder)) {
    try {
      process.kill(pid, 'SIGKILL');
    } catch {
      // already gone
    }
  }
  rmSync(folder, { recursive: true, force: true, maxRetries: 5, retryDelay: 100 });
}

/** A schlub mcp client over stdio whose TMPDIR is `folder`. The SDK merges this over its default env. */
function connectWithTmpdir(schlubBin, allowed, folder) {
  const transport = new StdioClientTransport({
    command: schlubBin,
    args: ['mcp', '--allow-origin', allowed],
    env: { TMPDIR: folder },
    // Capture stderr instead of inheriting it, so the check can assert it stayed empty.
    stderr: 'pipe',
  });
  let stderrText = '';
  transport.stderr.on('data', (chunk) => {
    stderrText += chunk.toString('utf8');
  });
  const client = new Client({ name: 'mcp-conformance-check-node', version: '1.0.0' });
  return { transport, client, stderr: () => stderrText };
}

/** One `schlub mcp` process: discovery, the task, then cancellation. */
async function runSession({ schlubBin, allowed, admin, checks, summary }) {
  const wire = [];
  const t0 = performance.now();
  const elapsed = () => round(performance.now() - t0);
  const transport = tapTransport(
    new StdioClientTransport({
      command: schlubBin,
      args: ['mcp', '--allow-origin', allowed],
      // Capture stderr instead of inheriting it, so the check can assert it is empty.
      stderr: 'pipe',
    }),
    wire,
    elapsed,
  );
  let stderrText = '';
  transport.stderr.on('data', (chunk) => {
    stderrText += chunk.toString('utf8');
  });
  const client = new Client({ name: 'mcp-conformance-check-node', version: '1.0.0' });

  try {
    await client.connect(transport);

    // 1. Discovery. The protocol version comes from the captured `initialize` exchange.
    checks.begin('discovery');
    const initRequest = wire.find((e) => e.dir === 'out' && e.message.method === 'initialize');
    const initResult = wire.find((e) => e.dir === 'in' && e.message.result && 'protocolVersion' in e.message.result);
    summary.protocolVersion = initResult?.message.result.protocolVersion ?? null;
    summary.negotiation = `initialize: client offered ${initRequest?.message.params?.protocolVersion ?? '?'}, server answered ${summary.protocolVersion}`;
    summary.server = client.getServerVersion() ?? null;
    checks.expect(summary.protocolVersion !== null, 'no initialize result carrying protocolVersion was captured');

    let t = performance.now();
    const listed = await client.listTools();
    const names = listed.tools.map((tool) => tool.name);
    checks.expect(
      names.length === EXPECTED_TOOLS.length && EXPECTED_TOOLS.every((name) => names.includes(name)),
      `tool names ${JSON.stringify([...names].sort())} are not exactly the expected ${EXPECTED_TOOLS.length}`,
    );
    const nonObject = listed.tools.filter((tool) => tool.inputSchema?.type !== 'object').map((tool) => tool.name);
    checks.expect(nonObject.length === 0, `tools without an object inputSchema: ${JSON.stringify(nonObject)}`);
    const describe = await client.callTool({ name: 'schlub_describe', arguments: {} });
    const describeOut = outcomeOf(describe);
    const describeOk = describeOut.ok === true && describe.isError !== true;
    checks.expect(describeOk, `schlub_describe({}) did not return ok: ${JSON.stringify(describeOut)}`);
    summary.discovery = {
      toolCount: names.length,
      tools: [...names].sort(),
      objectSchemas: nonObject.length === 0,
      describeOk,
      ms: round(performance.now() - t),
    };

    // 2. Task: a real browser flow through the allowed form.
    checks.begin('task');
    t = performance.now();
    const batch = await client.callTool(
      {
        name: 'schlub_batch',
        arguments: {
          return: 'last',
          steps: [
            { op: 'navigate', args: { kind: 'go', url: `${allowed}/form?v=default` } },
            { op: 'act', args: { kind: 'fill', target: { label: 'City' }, text: 'Lisbon' } },
            {
              op: 'act',
              args: {
                kind: 'click',
                target: { role: 'button', name: 'Save' },
                expect: { kind: 'visible', target: { role: 'heading', name: 'Saved' } },
              },
            },
            { op: 'observe', args: { view: 'text', maxBytes: 1024 } },
          ],
        },
      },
      undefined,
      { timeout: 60000 },
    );
    const batchOut = outcomeOf(batch);
    const lastText = batchOut.data?.last?.text ?? '';
    checks.expect(batchOut.ok === true, `schlub_batch ok is not true: ${batchOut.ok}`);
    checks.expect(batchOut.effect === 'verified', `schlub_batch effect is ${JSON.stringify(batchOut.effect)}`);
    checks.expect(lastText.includes('City saved: Lisbon'), "page text does not contain 'City saved: Lisbon'");
    checks.expect((batch.isError === true) === (batchOut.ok !== true), 'isError does not match !ok on schlub_batch');
    const ledger = await readLedger(admin);
    const writes = ledger.writes ?? [];
    const ledgerHasLisbon = writes.includes('Lisbon');
    checks.expect(ledgerHasLisbon, `fixture ledger does not record the Lisbon save: writes=${JSON.stringify(writes)}`);
    summary.task = {
      ok: batchOut.ok,
      effect: batchOut.effect,
      lastText,
      ledgerWrites: writes,
      ledgerHasLisbon,
      ms: round(performance.now() - t),
    };

    // 3. Cancellation: abandon a wait that cannot finish, then ask the server for its status.
    checks.begin('cancel');
    const waitArgs = {
      until: { kind: 'visible', target: { role: 'heading', name: 'Never' } },
      timeoutMs: CANCEL_WAIT_DEADLINE_MS,
      id: REQUEST_ID,
    };
    const abandon = new AbortController();
    const tWait = performance.now();
    const abandonTimer = setTimeout(() => abandon.abort('client cancelled schlub_wait after 500 ms'), CANCEL_AFTER_MS);
    let waitSettledBy = 'pending';
    let waitError = null;
    try {
      await client.callTool({ name: 'schlub_wait', arguments: waitArgs }, undefined, {
        signal: abandon.signal,
        timeout: 60000,
      });
      waitSettledBy = 'resolved';
    } catch (err) {
      waitSettledBy = 'rejected';
      waitError = String(err?.message ?? err);
    } finally {
      clearTimeout(abandonTimer);
    }
    const cancelledAt = performance.now();
    // If the wait had already returned, the cancel was never exercised.
    checks.expect(abandon.signal.aborted, 'schlub_wait returned before the client cancelled it');

    // The SDK sends notifications/cancelled for the abandoned JSON-RPC request. Find that
    // request's id on the wire and the matching notification.
    const waitCall = wire.find(
      (e) => e.dir === 'out' && e.message.method === 'tools/call' && e.message.params?.name === 'schlub_wait',
    );
    const waitRpcId = waitCall?.message.id;
    const cancelNote = wire.find(
      (e) => e.dir === 'out' && e.message.method === 'notifications/cancelled' && e.message.params?.requestId === waitRpcId,
    );
    checks.expect(waitRpcId !== undefined, 'no tools/call for schlub_wait was sent');
    checks.expect(cancelNote !== undefined, 'the SDK did not send notifications/cancelled for the schlub_wait request');

    let firstState = null;
    let firstCancelRequested = null;
    let firstStatusMs = null;
    let statusOk = true;
    let receipt = null;
    let doneAfterMs = null;
    const deadline = cancelledAt + STATUS_DEADLINE_MS;
    for (;;) {
      const tStatus = performance.now();
      const status = await client.callTool({
        name: 'schlub_request',
        arguments: { kind: 'status', requestId: REQUEST_ID },
      });
      const callMs = round(performance.now() - tStatus);
      const statusOut = outcomeOf(status);
      const data = statusOut.data ?? {};
      if (firstState === null) {
        firstState = data.state ?? null;
        firstStatusMs = callMs;
        firstCancelRequested = data.cancelRequested ?? null;
        statusOk = statusOut.ok === true && status.isError !== true;
      }
      if (data.state === 'done') {
        receipt = data.receipt ?? null;
        doneAfterMs = round(performance.now() - cancelledAt);
        break;
      }
      if (performance.now() >= deadline) break;
      await sleep(STATUS_POLL_MS);
    }

    checks.expect(statusOk, 'first schlub_request status call was not ok');
    checks.expect(
      firstState === 'pending' || firstState === 'done',
      `first status state is ${JSON.stringify(firstState)}, expected pending or done`,
    );
    if (firstState === 'pending') {
      checks.expect(firstCancelRequested === true, 'pending status does not show cancelRequested=true');
    }
    checks.expect(
      firstStatusMs !== null && firstStatusMs < FIRST_STATUS_MAX_MS,
      `status call took ${firstStatusMs} ms, over ${FIRST_STATUS_MAX_MS} ms`,
    );
    checks.expect(receipt !== null, `request never reached done within ${STATUS_DEADLINE_MS / 1000} s`);
    const r = receipt ?? {};
    checks.expect(r.error === 'cancelled', `receipt error is ${JSON.stringify(r.error)}`);
    checks.expect(r.effect === 'none', `receipt effect is ${JSON.stringify(r.effect)}`);
    checks.expect(r.ok === false, `receipt ok is ${JSON.stringify(r.ok)}, expected false`);
    checks.expect(r.op === 'wait', `receipt op is ${JSON.stringify(r.op)}, expected wait`);
    checks.expect(
      doneAfterMs !== null && doneAfterMs < CANCEL_BUDGET_MS,
      `cancellation took ${doneAfterMs} ms to reach done, over ${CANCEL_BUDGET_MS} ms`,
    );
    // The brief says the server sends no response for a cancelled call. Give any late response
    // a grace period to arrive, then check the wire. The SDK drops such a response silently,
    // so the wire is the only place it would show.
    await sleep(200);
    const responseToCancelled = wire.find((e) => e.dir === 'in' && e.message.id === waitRpcId);
    checks.expect(
      responseToCancelled === undefined,
      `server sent a response for the cancelled schlub_wait request: ${JSON.stringify(responseToCancelled?.message)}`,
    );
    summary.cancel = {
      requestId: REQUEST_ID,
      waitDeadlineMs: CANCEL_WAIT_DEADLINE_MS,
      clientAbandonedAfterMs: round(cancelledAt - tWait),
      waitSettledBy,
      waitError,
      cancelNotification: cancelNote
        ? { atMs: cancelNote.atMs, requestId: cancelNote.message.params.requestId, reason: cancelNote.message.params.reason }
        : null,
      serverResponseToCancelledCall: responseToCancelled !== undefined,
      firstStatusState: firstState,
      firstStatusCancelRequested: firstCancelRequested,
      firstStatusMs,
      doneAfterCancelMs: doneAfterMs,
      receipt,
    };
  } finally {
    summary.closeError = null;
    try {
      await client.close();
    } catch (err) {
      summary.closeError = String(err?.message ?? err);
    }
  }
  // The server has exited, so everything it wrote to stderr is in. Wait for the pipe to end.
  await streamEnd(transport.stderr);
  checks.begin('cancel');
  checks.expect(summary.closeError === null, `client.close() failed: ${summary.closeError}`);
  checks.expect(stderrText === '', `schlub mcp wrote to stderr (${stderrText.length} chars): ${JSON.stringify(stderrText.slice(0, 200))}`);
  summary.stderrBytes = Buffer.byteLength(stderrText, 'utf8');
  return stderrText;
}

/**
 * The `loss` check. A `schlub_wait` is in flight when the controller is killed with SIGKILL.
 * The in-flight call must fail with a connection error within LOSS_SETTLE_MS (not succeed,
 * not hang), a later call must fail as closed, and the exact error shapes are recorded. Only
 * the controller is killed. Its browser and helpers are left for `schlub cleanup` to reclaim
 * (check `cleanup`), so this check does not clean up after itself.
 */
async function runLossSession({ schlubBin, allowed, checks, summary, folder }) {
  checks.begin('loss');
  const loss = {};
  summary.loss = loss;
  const { transport, client, stderr } = connectWithTmpdir(schlubBin, allowed, folder);
  await client.connect(transport);
  const pid = transport.pid;
  loss.controllerPid = pid;
  try {
    const nav = outcomeOf(
      await client.callTool({ name: 'schlub_navigate', arguments: { kind: 'go', url: `${allowed}/form?v=default` } }, undefined, {
        timeout: 60000,
      }),
    );
    checks.expect(nav.ok === true, `schlub_navigate did not return ok before the kill: ${JSON.stringify(nav)}`);

    // The owner record must name this child, and a browser must be running, so the kill is a real
    // loss of a live session rather than of an idle controller.
    const owner = ownerIn(folder);
    loss.owner = owner && { controller: owner.controller, browser: owner.browser };
    checks.expect(owner !== null && owner.controller === pid, `owner record does not name the spawned schlub pid ${pid}`);
    checks.expect(owner?.browser != null && pidAlive(owner.browser), 'no browser was running before the kill');
    checks.expect(owner !== null && parentPid(pid) === process.pid, 'the killed controller is not a child of this client');

    // Start a wait that cannot finish; it is the in-flight call the kill must fail.
    let settledAt = null;
    const inflight = client
      .callTool(
        {
          name: 'schlub_wait',
          arguments: {
            until: { kind: 'visible', target: { role: 'heading', name: 'Never shown' } },
            timeoutMs: 5000,
            id: LOSS_REQUEST_ID,
          },
        },
        undefined,
        { timeout: 30000 },
      )
      .then(
        (value) => {
          settledAt = performance.now();
          return { settled: 'resolved', value };
        },
        (error) => {
          settledAt = performance.now();
          return { settled: 'rejected', error };
        },
      );

    // Do not kill until the server reports the wait as pending, so the kill lands mid-request.
    let lastState = null;
    const pendingDeadline = performance.now() + LOSS_PENDING_MS;
    while (lastState !== 'pending' && lastState !== 'done' && performance.now() < pendingDeadline) {
      const status = outcomeOf(
        await client.callTool({ name: 'schlub_request', arguments: { kind: 'status', requestId: LOSS_REQUEST_ID } }),
      );
      lastState = status.data?.state ?? null;
      if (lastState !== 'pending') await sleep(50);
    }
    loss.inFlight = { requestId: LOSS_REQUEST_ID, stateBeforeKill: lastState };
    checks.expect(lastState === 'pending', `schlub_wait was not pending on the server before the kill (last state ${JSON.stringify(lastState)})`);

    const killedAt = performance.now();
    process.kill(pid, 'SIGKILL');
    const outcome = await Promise.race([inflight, sleep(LOSS_SETTLE_MS).then(() => ({ settled: 'hang' }))]);
    loss.inFlight.settled = outcome.settled;
    loss.inFlight.settleMs = settledAt === null ? null : round(settledAt - killedAt);
    if (outcome.settled === 'rejected') loss.inFlight.error = errorShape(outcome.error);
    checks.expect(outcome.settled === 'rejected', `the in-flight schlub_wait after the kill was ${outcome.settled}, expected a connection error`);
    checks.expect(
      outcome.settled !== 'rejected' || isConnectionError(outcome.error),
      `the in-flight schlub_wait failed, but not with a connection error: ${JSON.stringify(errorShape(outcome.error))}`,
    );

    // A call made after the loss must fail as closed, not succeed and not hang.
    const later = await settle(
      client.callTool({ name: 'schlub_describe', arguments: {} }, undefined, { timeout: LOSS_SETTLE_MS }),
      LOSS_SETTLE_MS,
    );
    loss.laterCall = { tool: 'schlub_describe', settled: later.settled, settleMs: round(performance.now() - killedAt) };
    if (later.settled === 'rejected') loss.laterCall.error = errorShape(later.error);
    checks.expect(later.settled === 'rejected', `a call after the kill was ${later.settled}, expected it to fail as closed`);
    checks.expect(
      later.settled !== 'rejected' || isConnectionError(later.error),
      `a call after the kill failed, but not as closed: ${JSON.stringify(errorShape(later.error))}`,
    );

    const gone = await pollUntil(EXIT_BOUND_MS, () => (!pidAlive(pid) ? round(performance.now() - killedAt) : null));
    loss.controllerGoneMs = gone;
    checks.expect(gone !== null, `the killed controller ${pid} is still running ${EXIT_BOUND_MS / 1000} s later`);
    // What the kill left for `schlub cleanup`: the data root, and any browser process still naming the folder.
    loss.leftAfterKill = { roots: rootsIn(folder).map((p) => basename(p)), processesNamingFolder: pidsNaming(folder).length };
    checks.expect(loss.leftAfterKill.roots.length === 1, `expected one data root left by the kill, found ${JSON.stringify(loss.leftAfterKill.roots)}`);
    // How long the browser processes that the kill orphaned keep naming the folder. Measured only; no
    // cleanup happens here, so `schlub cleanup` (check `cleanup`) sees whatever is still running.
    loss.orphanTimeline = [];
    for (const atMs of [0, 50, 100, 200, 500]) {
      const wait = killedAt + atMs - performance.now();
      if (wait > 0) await sleep(wait);
      loss.orphanTimeline.push({ atMs, processesNamingFolder: pidsNaming(folder).length });
    }
  } finally {
    // Nothing may be left running on a failed path: kill the controller if the check did not.
    if (pidAlive(pid)) process.kill(pid, 'SIGKILL');
    try {
      await client.close();
    } catch (err) {
      loss.closeError = errorShape(err);
      checks.expect(false, `client.close() after the loss threw: ${JSON.stringify(loss.closeError)}`);
    }
    await streamEnd(transport.stderr);
    loss.stderrBytes = Buffer.byteLength(stderr(), 'utf8');
    checks.expect(stderr() === '', `schlub mcp wrote to stderr during the loss run (${loss.stderrBytes} bytes)`);
  }
}

/**
 * The `cleanup` check, in two parts. First a normal close: the process must exit, and the
 * folder must end with no data root and no process naming it, within EXIT_BOUND_MS. Second,
 * `schlub cleanup` run on the folder left by the `loss` check must reclaim it: it must print
 * `removed`, and no root or process may remain.
 */
async function runCleanupSession({ schlubBin, allowed, checks, summary, lossFolder, folders }) {
  checks.begin('cleanup');
  const cleanup = { close: null, postLoss: null };
  summary.cleanup = cleanup;

  const folder = privateFolder();
  folders.push(folder);
  const { transport, client, stderr } = connectWithTmpdir(schlubBin, allowed, folder);
  await client.connect(transport);
  const pid = transport.pid;
  try {
    const nav = outcomeOf(
      await client.callTool({ name: 'schlub_navigate', arguments: { kind: 'go', url: `${allowed}/form?v=default` } }, undefined, {
        timeout: 60000,
      }),
    );
    checks.expect(nav.ok === true, `schlub_navigate did not return ok before close: ${JSON.stringify(nav)}`);
    const owner = ownerIn(folder);
    const procsBeforeClose = pidsNaming(folder).length;
    cleanup.close = { controllerPid: pid, browserPid: owner?.browser ?? null, processesNamingFolderBeforeClose: procsBeforeClose };
    checks.expect(owner !== null && owner.controller === pid, `owner record does not name the spawned schlub pid ${pid}`);
    // The check proves nothing unless a browser is running for the folder before the close.
    checks.expect(procsBeforeClose > 0, 'no process named the folder before the close, so the check would prove nothing');

    // The SDK's normal close: stdin ends and the controller exits on its own.
    const closedAt = performance.now();
    await client.close();
    let last = null;
    const clean = await pollUntil(EXIT_BOUND_MS, () => {
      last = {
        exited: !pidAlive(pid),
        rootsLeft: rootsIn(folder).map((p) => basename(p)),
        processesLeft: pidsNaming(folder),
      };
      const ok = last.exited && last.rootsLeft.length === 0 && last.processesLeft.length === 0;
      return ok ? round(performance.now() - closedAt) : null;
    });
    cleanup.close.final = last;
    cleanup.close.cleanMs = clean;
    checks.expect(last?.exited === true, `schlub process ${pid} still running ${EXIT_BOUND_MS / 1000} s after close`);
    checks.expect(
      (last?.rootsLeft ?? []).length === 0,
      `data root(s) left in the folder after close: ${JSON.stringify(last?.rootsLeft)}`,
    );
    checks.expect(
      (last?.processesLeft ?? []).length === 0,
      `process(es) still name the folder ${EXIT_BOUND_MS / 1000} s after close: ${JSON.stringify(last?.processesLeft)}`,
    );
  } finally {
    try {
      await client.close();
    } catch {
      // closing twice is not an error to report; the assertions above already decided the result
    }
    await streamEnd(transport.stderr);
    const stderrBytes = Buffer.byteLength(stderr(), 'utf8');
    if (cleanup.close) cleanup.close.stderrBytes = stderrBytes;
    checks.expect(stderr() === '', `schlub mcp wrote to stderr during the cleanup run (${stderrBytes} bytes)`);
  }

  // After the loss: schlub cleanup, run with TMPDIR on the loss folder, reclaims the leftovers.
  if (lossFolder === undefined) {
    checks.expect(false, 'the loss check did not leave a folder for schlub cleanup');
    return;
  }
  const r = spawnSync(schlubBin, ['cleanup'], {
    env: { ...process.env, TMPDIR: lossFolder },
    encoding: 'utf8',
    timeout: 30000,
  });
  cleanup.postLoss = {
    folder: lossFolder,
    exitCode: r.status,
    signal: r.signal,
    stdout: (r.stdout ?? '').trim().split('\n'),
    stderrBytes: (r.stderr ?? '').length,
    rootsLeft: rootsIn(lossFolder).map((p) => basename(p)),
    processesLeft: pidsNaming(lossFolder),
  };
  checks.expect(r.status === 0, `schlub cleanup exited ${r.status} (signal ${r.signal}), expected 0`);
  checks.expect(/^removed /m.test(r.stdout ?? ''), `schlub cleanup did not print "removed": ${JSON.stringify((r.stdout ?? '').slice(0, 300))}`);
  checks.expect(cleanup.postLoss.rootsLeft.length === 0, `data root(s) left after schlub cleanup: ${JSON.stringify(cleanup.postLoss.rootsLeft)}`);
  checks.expect(cleanup.postLoss.processesLeft.length === 0, `process(es) still name the loss folder after schlub cleanup: ${JSON.stringify(cleanup.postLoss.processesLeft)}`);
}

/** Run one check as a section: a thrown error is recorded as that check's failure, not a crash. */
async function runSection(checks, name, fn) {
  checks.begin(name);
  try {
    await fn();
  } catch (err) {
    checks.expect(false, `threw ${JSON.stringify(errorShape(err))}`);
  }
}

async function main(argv) {
  if (argv.length > 2) {
    console.error('usage: client.mjs [SCHLUB_BIN] [FIXTURE_BIN]');
    return 2;
  }
  const schlubBin = resolve(argv[0] ?? DEFAULT_SCHLUB);
  const fixtureBin = resolve(argv[1] ?? DEFAULT_FIXTURE);
  const checks = new Checks();
  const sdkPackage = JSON.parse(
    readFileSync(new URL('./node_modules/@modelcontextprotocol/sdk/package.json', import.meta.url), 'utf8'),
  );
  const summary = {
    check: 'mcp-client',
    language: 'node',
    sdk: { name: '@modelcontextprotocol/sdk', version: sdkPackage.version },
    binaries: { schlub: schlubBin, fixture: fixtureBin },
  };
  const started = performance.now();
  let fixtureChild = null;
  let stderrText = '';
  let error = null;
  let watchdog = null;
  const folders = []; // private TMPDIR folders this run made; all are disposed in `finally`

  try {
    for (const [label, path] of [
      ['schlub', schlubBin],
      ['schlub-fixture', fixtureBin],
    ]) {
      if (!existsSync(path)) throw new Error(`${label} binary not found at ${path}`);
    }
    const fixture = await startFixture(fixtureBin);
    fixtureChild = fixture.child;
    const { allowed, admin } = fixture.info;
    const timeout = new Promise((_, reject) => {
      watchdog = setTimeout(() => reject(new Error(`run exceeded ${RUN_TIMEOUT_MS / 1000} s`)), RUN_TIMEOUT_MS);
    });
    const work = (async () => {
      const mainStderr = await runSession({ schlubBin, allowed, admin, checks, summary });
      const lossFolder = privateFolder();
      folders.push(lossFolder);
      await runSection(checks, 'loss', () => runLossSession({ schlubBin, allowed, checks, summary, folder: lossFolder }));
      await runSection(checks, 'cleanup', () =>
        runCleanupSession({ schlubBin, allowed, checks, summary, lossFolder, folders }),
      );
      return mainStderr;
    })();
    stderrText = await Promise.race([work, timeout]);
    summary.fixtureStderrBytes = fixture.fixtureStderrBytes();
  } catch (err) {
    error = `${err?.name ?? 'Error'}: ${err?.message ?? err}`;
    console.error(err?.stack ?? err);
    checks.failures.push(error);
  } finally {
    clearTimeout(watchdog);
    for (const folder of folders) {
      try {
        disposeFolder(folder);
      } catch (err) {
        console.error(`could not dispose ${folder}: ${err?.message ?? err}`);
      }
    }
    if (fixtureChild) summary.fixtureExit = await stopFixture(fixtureChild);
  }

  summary.timingsMs = { total: round(performance.now() - started) };
  // Every named check must have run; a check that never started is a failure, not a pass.
  for (const name of ['discovery', 'task', 'cancel', 'loss', 'cleanup']) {
    if (!(name in checks.results)) checks.failures.push(`${name}: did not run`);
  }
  summary.checks = checks.results;
  summary.pass = checks.failures.length === 0;
  summary.failures = checks.failures;
  if (error !== null) summary.error = error;
  return { line: `${JSON.stringify(summary)}\n`, code: summary.pass ? 0 : 1 };
}

// Print the summary once it is flushed, then exit explicitly, so a stray handle left by a failed
// run cannot keep the process alive.
const { line, code } = await main(process.argv.slice(2));
process.stdout.write(line, () => process.exit(code));

#!/usr/bin/env node
/**
 * Independent MCP client check for Schlub, using the official TypeScript SDK
 * (`@modelcontextprotocol/sdk`, pinned exactly in package.json). Run it from the repository
 * root (see README.md in this directory):
 *
 *   node reference/mcp-clients/node/client.mjs [SCHLUB_BIN] [FIXTURE_BIN]
 *
 * Each run starts one `schlub-fixture` (the sites under test, whose admin origin is never given
 * to the browser) and one `schlub mcp` server over stdio, then checks in order:
 *
 * 1. Discovery. The SDK negotiates by `initialize`. This SDK version does not speak the
 *    2026-07-28 modern protocol, so the expected version is 2025-11-25. A transport hook
 *    records the handshake bytes. The tool list must be exactly the ten `schlub_*` tools, each
 *    with an object `inputSchema`, and `schlub_describe` must succeed.
 * 2. Task. `schlub_batch` opens the allowed form, fills City with "Lisbon", clicks Save, waits
 *    for the "Saved" heading and reads the page. The outcome must be `ok` with effect `verified`
 *    and show "City saved: Lisbon". The fixture's own ledger, read over its admin origin, must
 *    also record the save.
 * 3. Cancellation. `schlub_wait` on a heading that never appears is abandoned by an
 *    AbortSignal after 500 ms. The SDK must send `notifications/cancelled` for that request,
 *    which the transport hook records. The server then finishes the request with a `cancelled`
 *    receipt and effect `none`. The first status read may still say `pending`, which
 *    docs/interface.md allows, so this check polls until `done` within a bound and records what
 *    it saw first.
 *
 * Stdout carries exactly one JSON summary line. Diagnostics go to stderr. The exit status is 0
 * only if every assertion passed.
 */
import { spawn } from 'node:child_process';
import { existsSync, readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { Client } from '@modelcontextprotocol/sdk/client/index.js';
import { StdioClientTransport } from '@modelcontextprotocol/sdk/client/stdio.js';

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
const FIXTURE_TIMEOUT_MS = 10000;
const RUN_TIMEOUT_MS = 120000;

const round = (ms) => Math.round(ms * 10) / 10;
const sleep = (ms) => new Promise((done) => setTimeout(done, ms));

/** Collects every failed assertion so one run reports all of its problems. */
class Checks {
  constructor() {
    this.failures = [];
  }

  expect(condition, message) {
    if (!condition) this.failures.push(message);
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

/** One `schlub mcp` process: discovery, the task, then cancellation. */
async function runSession({ schlubBin, allowed, admin, checks, summary }) {
  const wire = [];
  const t0 = performance.now();
  const elapsed = () => round(performance.now() - t0);
  const transport = tapTransport(
    new StdioClientTransport({
      command: schlubBin,
      args: ['mcp', '--allow-origin', allowed],
      // Capture stderr instead of inheriting it, so the check can assert it stayed empty.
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
  const stream = transport.stderr;
  if (!stream.readableEnded) {
    await new Promise((done) => {
      const timer = setTimeout(done, 2000);
      stream.once('end', () => {
        clearTimeout(timer);
        done();
      });
    });
  }
  return stderrText;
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
    stderrText = await Promise.race([runSession({ schlubBin, allowed, admin, checks, summary }), timeout]);
    summary.fixtureStderrBytes = fixture.fixtureStderrBytes();
  } catch (err) {
    error = `${err?.name ?? 'Error'}: ${err?.message ?? err}`;
    console.error(err?.stack ?? err);
    checks.failures.push(error);
  } finally {
    clearTimeout(watchdog);
    if (fixtureChild) summary.fixtureExit = await stopFixture(fixtureChild);
  }

  if (stderrText) {
    checks.failures.push(`schlub mcp wrote to stderr (${stderrText.length} chars): ${JSON.stringify(stderrText.slice(0, 200))}`);
  }
  summary.stderrBytes = Buffer.byteLength(stderrText, 'utf8');
  summary.timingsMs = { total: round(performance.now() - started) };
  if (summary.closeError) checks.failures.push(`client.close() failed: ${summary.closeError}`);
  summary.pass = checks.failures.length === 0;
  summary.failures = checks.failures;
  if (error !== null) summary.error = error;
  return { line: `${JSON.stringify(summary)}\n`, code: summary.pass ? 0 : 1 };
}

// Print the summary once it is flushed, then exit explicitly, so a stray handle left by a failed
// run cannot keep the process alive.
const { line, code } = await main(process.argv.slice(2));
process.stdout.write(line, () => process.exit(code));

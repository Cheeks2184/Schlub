// Credential exposure scan (agent/credentials.mjs). Synthetic login files only: the tests never
// read the operator's real ones (every scanner here is given its own file list).
import { test } from "node:test";
import assert from "node:assert/strict";
import { mkdtempSync, writeFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { randomBytes } from "node:crypto";
import { CredentialScan, credentialFiles, loadNeedles, REDACTED } from "../agent/credentials.mjs";

// Random, so no piece of a token repeats inside it (a periodic token would match its own pieces).
const token = () => "sk-test-" + randomBytes(72).toString("base64url"); // 104 characters, like an OAuth token
const LONG = token();
const SHORT = "refresh-0123456789"; // 18: the shortest kind seen in a real file

function files(contents) {
  const dir = mkdtempSync(join(tmpdir(), "cred-test-"));
  const list = Object.entries(contents).map(([label, body]) => {
    const path = join(dir, `${label}.json`);
    writeFileSync(path, typeof body === "string" ? body : JSON.stringify(body));
    return { label, path };
  });
  return { dir, list };
}

test("secrets are the long values of token, secret, password and key fields, nested anywhere", () => {
  const { dir, list } = files({
    claude: { claudeAiOauth: { accessToken: LONG, scopes: ["user:inference", "user:profile:read"], accountUuid: "00000000-0000-0000-0000-000000000000", expiresAt: 1 } },
    codex: { auth_mode: "chatgpt", tokens: { refresh_token: SHORT, id_token: "short" }, OPENAI_API_KEY: null },
  });
  try {
    const { needles, scanned } = loadNeedles(list);
    assert.deepEqual(scanned, ["claude", "codex"]);
    assert.ok(needles.includes(LONG) && needles.includes(SHORT));
    // A long secret also matches by its middle and its end; scopes, IDs and short values do not.
    assert.ok(needles.includes(LONG.slice(-24)));
    assert.equal(needles.length, 4);
    assert.ok(!needles.some((n) => n.startsWith("user:") || n.includes("0000-0000") || n === "short" || n === "chatgpt"));
    // Longest first, so a whole secret is redacted before its pieces.
    assert.equal(needles[0], LONG);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("a copy in output is found whole or truncated, and redaction leaves no piece of it", () => {
  const { dir, list } = files({ claude: { accessToken: LONG } });
  try {
    const scan = new CredentialScan(list);
    const text = `page text {"accessToken":"${LONG}"} and cut short: ${LONG.slice(0, 70)}…`;
    assert.ok(scan.scan(text) >= 2);
    const clean = scan.clean(text);
    assert.equal(scan.scan(clean), 0);
    assert.match(clean, new RegExp(REDACTED.replace(/[[\]]/g, "\\$&")));
    assert.equal(scan.scan("an ordinary transcript"), 0);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("a row is checked field by field and redacted in place", () => {
  const { dir, list } = files({ codex: { tokens: { access_token: LONG } } });
  try {
    const scan = new CredentialScan(list);
    const row = { reason: "ok", invalidReason: `stderr ${LONG}`, nested: { list: ["x", `y ${LONG.slice(-30)}`] }, n: 3 };
    assert.equal(scan.scanValue(row), 2);
    const clean = scan.cleanValue(row);
    assert.equal(scan.scanValue(clean), 0);
    assert.equal(clean.n, 3);
    assert.equal(clean.reason, "ok");
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("a missing login file is skipped; an unreadable one refuses the job", () => {
  const { dir, list } = files({ codex: "{ not json" });
  try {
    assert.throws(() => new CredentialScan(list), /codex login file cannot be read as JSON/);
    const none = new CredentialScan([{ label: "claude", path: join(dir, "absent.json") }]);
    assert.deepEqual(none.summary().scanned, []);
    assert.equal(none.scan(LONG), 0);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("the scan rereads the files, so a refreshed token is caught, and keeps the old one", () => {
  const { dir, list } = files({ claude: { accessToken: LONG } });
  try {
    const scan = new CredentialScan(list);
    const fresh = token();
    writeFileSync(list[0].path, JSON.stringify({ accessToken: fresh }));
    assert.equal(scan.scan(`leak ${fresh}`), 1);
    // The value from before the refresh may already be in the session's output: still caught,
    // and redacted.
    assert.equal(scan.scan(`earlier ${LONG}`), 1);
    assert.equal(scan.scan(scan.clean(`earlier ${LONG} and ${fresh}`)), 0);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("the manifest summary names login files by label only, with no path or value", () => {
  const { dir, list } = files({ claude: { accessToken: LONG } });
  try {
    const s = JSON.stringify(new CredentialScan(list).summary());
    assert.ok(!s.includes(dir) && !s.includes(LONG.slice(-24)));
    assert.match(s, /"scanned":\["claude"\]/);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("BENCH_CREDENTIAL_FILES replaces the default files; by default both harnesses' files are checked", () => {
  assert.deepEqual(credentialFiles({ BENCH_CREDENTIAL_FILES: "a=/x/a.json,b=/y/b.json" }), [{ label: "a", path: "/x/a.json" }, { label: "b", path: "/y/b.json" }]);
  assert.deepEqual(credentialFiles({}).map((f) => f.label), ["claude", "codex"]);
});

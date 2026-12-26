// Credential exposure scan for agent jobs (S13; test-only, never shipped).
//
// Why: the browser tools under test run as the operator's own user, and some of them can read
// host files (Playwright MCP's browser_run_code_unsafe runs arbitrary code in its server
// process; browser_file_upload and Chrome DevTools MCP's upload_file take host paths). User
// namespaces and bwrap are blocked by AppArmor on the benchmark host, so a separate account is
// the only real isolation, and the operator chose detection instead (docs/benchmarks.md
// "Login files"). This module is that detection: it cannot stop a secret from reaching the
// model provider, but it makes an exposure visible, keeps it out of saved and published files,
// and stops the job so the operator can sign out and back in.
//
// Method: the secrets are the string values under token, secret, password or key fields of the
// local login files (Claude Code's .credentials.json and Codex's auth.json, which also hold the
// MCP connectors' OAuth tokens), 16 characters or longer. They are read fresh for every scan
// (tokens refresh during a long job), kept for the job's lifetime once seen (an old token may
// already be in the output), and held only in memory: never logged, written or returned. A long secret also matches by two 24-character pieces of it (its middle and its
// end), so a truncated copy is caught. A re-encoded copy (base64 of a token, say) is not: the
// documented residual risk.
import { existsSync, readFileSync } from "node:fs";
import { homedir } from "node:os";
import { join } from "node:path";

/** Field names whose string values are secrets. */
const SECRET_KEY = /token|secret|password|key/i;
/** Shorter values are not treated as secrets (scope names, flags). */
const MIN_SECRET = 16;
/** Pieces of a long secret that also count as a match. */
const PIECE = 24;
export const REDACTED = "[REDACTED credential]";

/** The login files to protect, by label. BENCH_CREDENTIAL_FILES (label=path,...) replaces them, for tests. */
export function credentialFiles(env = process.env) {
  if (env.BENCH_CREDENTIAL_FILES !== undefined) {
    return env.BENCH_CREDENTIAL_FILES.split(",").filter(Boolean).map((s) => {
      const i = s.indexOf("=");
      return { label: s.slice(0, i), path: s.slice(i + 1) };
    });
  }
  return [
    { label: "claude", path: join(homedir(), ".claude", ".credentials.json") },
    { label: "codex", path: join(homedir(), ".codex", "auth.json") },
  ];
}

/** Every secret string in a parsed login file, by the field-name rule above. */
function secretsOf(value, key = "", out = []) {
  if (typeof value === "string") {
    if (SECRET_KEY.test(key) && value.length >= MIN_SECRET) out.push(value);
  } else if (value && typeof value === "object") {
    for (const [k, v] of Object.entries(value)) secretsOf(v, Array.isArray(value) ? key : k, out);
  }
  return out;
}

/**
 * The strings to look for, longest first so a whole secret is redacted before its pieces.
 * Throws when a login file exists but cannot be read as JSON: a scan that silently skipped it
 * would report "no exposure" for a file it never checked.
 */
export function loadNeedles(files = credentialFiles()) {
  const needles = new Set();
  const scanned = [];
  for (const { label, path } of files) {
    if (!existsSync(path)) continue;
    let parsed;
    try {
      parsed = JSON.parse(readFileSync(path, "utf8"));
    } catch (e) {
      throw new Error(`credential scan: the ${label} login file cannot be read as JSON (${e.code ?? e.name})`);
    }
    for (const s of secretsOf(parsed)) {
      needles.add(s);
      if (s.length >= 2 * PIECE) {
        const mid = Math.floor((s.length - PIECE) / 2);
        needles.add(s.slice(mid, mid + PIECE));
        needles.add(s.slice(-PIECE));
      }
    }
    scanned.push(label);
  }
  return { needles: [...needles].sort((x, y) => y.length - x.length), scanned };
}

/**
 * How many copies of a secret, whole or in part, occur in text. Needles are longest first and
 * each match is blanked before the next needle is tried, so a whole copy counts once and not
 * again for the pieces inside it.
 */
export function countHits(text, needles) {
  let hits = 0;
  let rest = text;
  for (const n of needles) {
    const parts = rest.split(n);
    hits += parts.length - 1;
    rest = parts.join("\u0000");
  }
  return hits;
}

/** Text with every needle replaced. */
export function redact(text, needles) {
  let out = text;
  for (const n of needles) out = out.split(n).join(REDACTED);
  return out;
}

/** A value (row, string, array) with every string in it redacted. */
export function redactValue(value, needles) {
  if (typeof value === "string") return redact(value, needles);
  if (Array.isArray(value)) return value.map((v) => redactValue(v, needles));
  if (value && typeof value === "object") return Object.fromEntries(Object.entries(value).map(([k, v]) => [k, redactValue(v, needles)]));
  return value;
}

/**
 * The scanner a job uses. scan(text) reloads the login files and returns the hit count;
 * clean(text) returns the text redacted. summary() is what the manifest records: which login
 * files were found and scanned, by label only (no paths, no values).
 */
export class CredentialScan {
  constructor(files = credentialFiles()) {
    this.files = files;
    // Every secret seen during the job: a token refreshed mid-session replaces the file's
    // value, but its old value can already be in that session's output, so it stays a needle
    // for the job's lifetime.
    this.seen = new Set();
    // Fail closed at job start: an unreadable login file refuses the job before any session.
    this.current = this.remember(loadNeedles(files));
  }
  /** The loaded needles merged with every earlier one, longest first. */
  remember(loaded) {
    for (const n of loaded.needles) this.seen.add(n);
    return { ...loaded, needles: [...this.seen].sort((x, y) => y.length - x.length) };
  }
  /**
   * Re-read the login files. A sign-in tool may be rewriting one at that moment, so a file that
   * does not parse is retried briefly; one that still fails throws (the session is then
   * invalid, and its transcript is not saved unchecked).
   */
  reload() {
    for (let attempt = 1; ; attempt++) {
      try {
        this.current = this.remember(loadNeedles(this.files));
        return this.current.needles;
      } catch (e) {
        if (attempt >= 3) throw e;
        Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, 200);
      }
    }
  }
  scan(text) {
    return countHits(text, this.reload());
  }
  /** Hits in every string of a value (a row): read field by field, so JSON escaping cannot hide one. */
  scanValue(value) {
    const needles = this.reload();
    let hits = 0;
    const walk = (v) => {
      if (typeof v === "string") hits += countHits(v, needles);
      else if (Array.isArray(v)) v.forEach(walk);
      else if (v && typeof v === "object") Object.values(v).forEach(walk);
    };
    walk(value);
    return hits;
  }
  clean(text) {
    return redact(text, this.current.needles);
  }
  cleanValue(value) {
    return redactValue(value, this.current.needles);
  }
  summary() {
    return { scanned: this.current.scanned, minSecretChars: MIN_SECRET, pieceChars: PIECE, reencodedCopiesDetected: false };
  }
}

#!/usr/bin/env bash
# S3 gate (docs/roadmap.md#s3--reliable-action-and-observation-loop).
#
# 1. Builds the locked release controller and the test fixture (separately, so
#    the shipped binary is built alone), and compiles the test binaries while
#    the network is still available.
# 2. Creates a fresh network namespace with only loopback (no route out) and
#    drops back to the invoking user.
# 3. Runs `s3-gate run`: every mandatory dynamic workflow ten times with
#    different seeds, the exact-delta and stale-base checks, the 100-seed
#    mutation run and the conditional three-step task, each graded against the
#    fixture's server-side ledger (docs/fixtures-s3.md), never against the
#    controller's own report. Writes gate.json.
# 4. Still offline, runs the S3 browser suite (tests/s3_loop.rs) and the whole
#    workspace test suite, recording each result in gate.json.
#
# Root is used only for `unshare --net` and `ip link set lo up`; everything else
# runs as the invoking user. Unlike the S2 gate there is no packet capture: the
# offline namespace already guarantees no route out, and S2 holds the
# network-dependency evidence.
#
# Usage: scripts/s3-gate.sh          (writes evidence/s3/gate.json and raw/)
# Env:   OUT=dir  SEEDS=100  REPS=10  TESTS=0 to skip the test suites
#        ENGINE=<id or path> to select the browser
set -euo pipefail
cd "$(dirname "$0")/.."
repo=$PWD
out=${OUT:-evidence/s3}
raw=$out/raw
mkdir -p "$raw"
# Never report an earlier run's result as this one's (gate audit, 2026-12-25).
rm -f "$out/gate.json"

cargo build --release --locked -p schlub-fixture
cargo build --release --locked -p schlub
# Test binaries are compiled here, with network, so the namespace run is offline.
if [ "${TESTS:-1}" != 0 ]; then cargo test --workspace --locked --no-run >/dev/null 2>&1; fi

if ! sudo -n true 2>/dev/null; then
  echo "BLOCKED: passwordless sudo is needed to create the isolated network namespace." >&2
  exit 3
fi

engine_args=()
if [ -n "${ENGINE:-}" ]; then engine_args=(--engine "$ENGINE"); fi

sudo -n env \
  UIDV="$(id -u)" GIDV="$(id -g)" HOMEV="$HOME" \
  PATHV="$HOME/.cargo/bin:$HOME/.local/bin:/usr/local/bin:/usr/bin:/bin" \
  REPO="$repo" OUT="$out" RAW="$raw" \
  SEEDS="${SEEDS:-100}" REPS="${REPS:-10}" TESTS="${TESTS:-1}" \
  unshare --net -- bash -s -- "${engine_args[@]}" <<'INNER'
set -uo pipefail
cd "$REPO"
ip link set lo up
as_user() {
  setpriv --reuid="$UIDV" --regid="$GIDV" --init-groups \
    env -i PATH="$PATHV" HOME="$HOMEV" LANG=C.UTF-8 "$@"
}
record() { as_user ./target/release/s3-gate record --report "$OUT/gate.json" --id "$1" --pass "$2" --detail "$3"; }
# A suite passes only when cargo exits 0, some tests ran and none failed.
suite_ok() { [ "$(tail -1 "$1")" = "exit 0" ] && ! grep -q '^test result: FAILED' "$1" \
  && [ "$(grep -E '^test result' "$1" | awk '{p+=$4} END {print p+0}')" -gt 0 ]; }
# The exit code is the report's final status, after every recorded check, never an
# intermediate one: pass 0, fail 1, blocked or partial 3. A recording step that
# failed (rc already 1) still fails the run.
final_rc() {
  local f=$1 s
  [ -f "$f" ] || { echo "no gate report was written; the gate is blocked" >&2; return 3; }
  python3 -c 'import json,sys; s=json.load(open(sys.argv[1])).get("status"); sys.exit({"pass": 0, "fail": 1}.get(s, 3))' "$f"
  s=$?
  if [ "$s" = 0 ]; then return "$rc"; fi
  [ "$rc" = 1 ] && return 1
  return "$s"
}
rc=0
# The run's own exit code is its status before the suites below are recorded
# (blocked while they are pending), so it decides nothing; final_rc does.
as_user ./target/release/s3-gate run --exe target/release/schlub --out "$OUT" \
  --seeds "$SEEDS" --reps "$REPS" "$@" 2>"$RAW/gate.log" || echo "gate run status before recording: exit $?" >&2
cat "$RAW/gate.log" >&2

if [ "$TESTS" != 0 ]; then
  as_user bash -c 'cargo test --locked --offline --test s3_loop >"$1" 2>&1; echo "exit $?" >>"$1"' _ "$RAW/s3_loop.log"
  g=$(grep -E '^test result' "$RAW/s3_loop.log" | tail -1)
  if suite_ok "$RAW/s3_loop.log"; then record browser_suite true "tests/s3_loop.rs: $g" || rc=1
  else record browser_suite false "tests/s3_loop.rs failed: $g (see raw/s3_loop.log)"; rc=1; fi
  as_user bash -c 'cargo test --workspace --locked --offline >"$1" 2>&1; echo "exit $?" >>"$1"' _ "$RAW/tests.log"
  n=$(grep -E '^test result' "$RAW/tests.log" | awk '{p+=$4; f+=$6} END {print p" passed, "f" failed"}')
  if suite_ok "$RAW/tests.log"; then record workspace_tests true "cargo test --workspace: $n" || rc=1
  else record workspace_tests false "cargo test --workspace: $n (see raw/tests.log)"; rc=1; fi
fi
# Skipped suites (TESTS=0) stay "not run", so the report is blocked rather than passed.
final_rc "$OUT/gate.json"
exit $?
INNER

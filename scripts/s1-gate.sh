#!/usr/bin/env bash
# S1 gate (docs/roadmap.md#s1--one-complete-browser-task).
#
# 1. Builds the locked release controller (alone) and the test fixture.
# 2. Creates a fresh network namespace that has only loopback (no route out), starts
#    a header-only packet capture on `lo`, and drops back to the invoking user.
# 3. Runs `s1-gate run` there: 5 warmups + 30 fresh graded runs, every negative and
#    off-origin case, and (if installed) the Playwright reference on the same fixture.
# 4. Stops the capture, then runs the workspace tests inside the same namespace
#    and records them as the `workspace_tests` criterion.
# 5. Runs `s1-gate verify-capture`: every packet seen in the namespace must be
#    fixture TCP on loopback, and the only connections to the denied origin must be
#    the grader's own probes.
#
# Root is used only for `unshare --net`, `ip link set lo up` and `tcpdump`. The
# controller, Chrome (with its normal sandbox), the fixture and the grader all run
# as the invoking user. If passwordless sudo is unavailable the gate is reported as
# blocked: the boundary cannot be enforced, so the gate must not claim a pass.
#
# Usage: scripts/s1-gate.sh            (writes evidence/s1/gate.json and runs.jsonl)
# Env:   OUT=dir  RUNS=30  WARMUPS=5  REFERENCE=0 to skip Playwright  TESTS=0 to skip tests
set -euo pipefail
cd "$(dirname "$0")/.."
repo=$PWD
out=${OUT:-evidence/s1}
raw=$out/raw
mkdir -p "$raw"
# A report left by an earlier run must never be verified as this run's: a run
# that crashes before writing its own leaves none, and the gate is blocked.
rm -f "$out/gate.json" "$out/runs.jsonl" "$raw/tests.log"

# Two builds on purpose: a workspace build would unify the fixture's extra tokio
# features into the controller, so the gate would not test the shipped binary.
# The fixture crate does not depend on the controller, so neither build touches
# the other's artifact.
cargo build --release --locked -p schlub-fixture
cargo build --release --locked -p schlub

ref_args=()
if [ "${REFERENCE:-1}" != 0 ]; then
  if [ -d reference/playwright/node_modules/playwright-core ]; then
    ref_args=(--reference "$repo/reference/playwright/schlub-reference.mjs")
  else
    echo "note: Playwright reference not installed (see reference/playwright/README.md); skipping it" >&2
  fi
fi

if ! sudo -n true 2>/dev/null; then
  echo "BLOCKED: passwordless sudo is needed to create the isolated network namespace." >&2
  echo "The gate cannot enforce its network boundary here and is not run." >&2
  exit 3
fi

pcap=$raw/lo.pcap
rm -f "$pcap"
# tcpdump's AppArmor profile may refuse paths under hidden home directories, so it
# writes into a private temporary directory and the file is moved afterwards.
cap_dir=$(mktemp -d)
trap 'rm -rf "$cap_dir"' EXIT
# Everything inside the quoted script runs in the new namespace. Values are passed
# through the environment so nothing is re-parsed by the inner shell.
sudo -n env \
  UIDV="$(id -u)" GIDV="$(id -g)" USERV="$(id -un)" HOMEV="$HOME" \
  PATHV="$HOME/.cargo/bin:/usr/local/bin:/usr/bin:/bin" \
  REPO="$repo" OUT="$out" RAW="$raw" PCAP="$cap_dir/lo.pcap" \
  RUNS="${RUNS:-30}" WARMUPS="${WARMUPS:-5}" TESTS="${TESTS:-1}" \
  unshare --net -- bash -s -- "${ref_args[@]}" <<'INNER' || echo "gate run exited non-zero; see $out/gate.json" >&2
set -uo pipefail
cd "$REPO"
ip link set lo up
as_user() {
  setpriv --reuid="$UIDV" --regid="$GIDV" --init-groups \
    env -i PATH="$PATHV" HOME="$HOMEV" LANG=C.UTF-8 "$@"
}
# -s 128: headers only. -Z: write the file as the invoking user.
tcpdump -i lo -n -U -s 128 -Z "$USERV" -w "$PCAP" >"$RAW/tcpdump.log" 2>&1 &
td=$!
for _ in $(seq 100); do grep -q "listening on" "$RAW/tcpdump.log" 2>/dev/null && break; sleep 0.05; done
rc=0
as_user ./target/release/s1-gate run --exe target/release/schlub --out "$OUT" \
  --runs "$RUNS" --warmups "$WARMUPS" "$@" || rc=$?
sleep 0.5
kill -INT "$td" || echo "packet capture had already stopped: $(cat "$RAW/tcpdump.log")" >&2
wait "$td"
echo "tcpdump exit $?" >>"$RAW/tcpdump.log"
# The workspace tests are a gate criterion (`workspace_tests`): they pass only
# when cargo exits 0, some tests ran and none failed. With TESTS=0 the
# criterion stays "not run" and the gate is blocked, never passed.
if [ "$TESTS" != 0 ]; then
  as_user bash -c 'cargo test --workspace --locked --offline >"$1" 2>&1; echo "exit $?" >>"$1"' _ "$RAW/tests.log"
  echo "workspace tests in namespace: $(tail -1 "$RAW/tests.log")" >&2
  n=$(grep -E '^test result' "$RAW/tests.log" | awk '{p+=$4; f+=$6} END {print p+0" passed, "f+0" failed"}')
  if [ "$(tail -1 "$RAW/tests.log")" = "exit 0" ] && ! grep -q '^test result: FAILED' "$RAW/tests.log" && [ "${n%% *}" -gt 0 ]; then
    pass=true; detail="cargo test --workspace: $n"
  else
    pass=false; detail="cargo test --workspace: $n, $(tail -1 "$RAW/tests.log") (see raw/tests.log)"
  fi
  as_user ./target/release/s1-gate record --report "$OUT/gate.json" --id workspace_tests --pass "$pass" --detail "$detail" || rc=1
fi
chown "$UIDV:$GIDV" "$RAW/tcpdump.log"
exit "$rc"
INNER
mv "$cap_dir/lo.pcap" "$pcap" || echo "no packet capture was written; the gate stays blocked" >&2
./target/release/s1-gate verify-capture --pcap "$pcap" --report "$out/gate.json" --tcpdump-log "$raw/tcpdump.log"

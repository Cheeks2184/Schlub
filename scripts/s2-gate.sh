#!/usr/bin/env bash
# S2 gate (docs/roadmap.md#s2--one-contract-across-clients).
#
# 1. Builds the locked release controller, the Rust client example and the
#    test fixture (separately, so the shipped binary is built alone).
# 2. Creates a fresh network namespace with only loopback (no route out), starts a
#    header-only packet capture on `lo`, and drops back to the invoking user.
# 3. Runs `s2-gate run`: the S1 task 10 times in a row through each interface
#    (CLI, stdio, MCP, Rust client), every run a fresh lifetime, graded externally.
# 4. Stops the capture. Still inside the offline namespace, runs the golden
#    replay (tests/s2_adapters.rs), the whole workspace test suite and the two
#    independent MCP clients (reference/mcp-clients), recording each result.
# 5. Runs `s1-gate verify-capture`: every packet seen during the graded runs must
#    be fixture TCP on loopback, and the only connections to the denied origin
#    must be the grader's own probes.
#
# Steps 3 and 4 run with no network route at all, which is the evidence for "no
# hidden service or network dependency". Root is used only for `unshare --net`,
# `ip link set lo up` and `tcpdump`; everything else runs as the invoking user.
#
# Usage: scripts/s2-gate.sh          (writes evidence/s2/gate.json and runs.jsonl)
# Env:   OUT=dir  RUNS=10  TESTS=0 to skip tests  CLIENTS=0 to skip MCP clients
#        ENGINE=<id or path> to select the browser
set -euo pipefail
cd "$(dirname "$0")/.."
repo=$PWD
out=${OUT:-evidence/s2}
raw=$out/raw
mkdir -p "$raw"
# Never verify an earlier run's report as this one's (gate audit, 2026-12-25).
rm -f "$out/gate.json" "$out/runs.jsonl" "$raw/tests.log" "$raw/golden.log"

cargo build --release --locked -p schlub-fixture
cargo build --release --locked -p schlub
cargo build --release --locked -p schlub --example client_run
# Test binaries are compiled here, with network, so the namespace run is offline.
if [ "${TESTS:-1}" != 0 ]; then cargo test --workspace --locked --no-run >/dev/null 2>&1; fi

clients=0
if [ "${CLIENTS:-1}" != 0 ]; then
  if [ -d reference/mcp-clients/node/node_modules/@modelcontextprotocol ] && command -v uv >/dev/null \
    && (cd reference/mcp-clients/python && uv sync --frozen --quiet); then
    clients=1
  else
    echo "note: MCP clients not installed (see reference/mcp-clients/*/README.md); that criterion stays unrecorded" >&2
  fi
fi

if ! sudo -n true 2>/dev/null; then
  echo "BLOCKED: passwordless sudo is needed to create the isolated network namespace." >&2
  exit 3
fi

engine_args=()
if [ -n "${ENGINE:-}" ]; then engine_args=(--engine "$ENGINE"); fi

pcap=$raw/lo.pcap
rm -f "$pcap"
cap_dir=$(mktemp -d)
trap 'rm -rf "$cap_dir"' EXIT
sudo -n env \
  UIDV="$(id -u)" GIDV="$(id -g)" USERV="$(id -un)" HOMEV="$HOME" \
  PATHV="$HOME/.cargo/bin:$HOME/.local/bin:/usr/local/bin:/usr/bin:/bin" \
  REPO="$repo" OUT="$out" RAW="$raw" PCAP="$cap_dir/lo.pcap" \
  RUNS="${RUNS:-10}" TESTS="${TESTS:-1}" CLIENTS="$clients" \
  unshare --net -- bash -s -- "${engine_args[@]}" <<'INNER' || echo "gate run exited non-zero; see $out/gate.json" >&2
set -uo pipefail
cd "$REPO"
ip link set lo up
as_user() {
  setpriv --reuid="$UIDV" --regid="$GIDV" --init-groups \
    env -i PATH="$PATHV" HOME="$HOMEV" LANG=C.UTF-8 "$@"
}
record() { as_user ./target/release/s2-gate record --report "$OUT/gate.json" --id "$1" --pass "$2" --detail "$3"; }
tcpdump -i lo -n -U -s 128 -Z "$USERV" -w "$PCAP" >"$RAW/tcpdump.log" 2>&1 &
td=$!
for _ in $(seq 100); do grep -q "listening on" "$RAW/tcpdump.log" 2>/dev/null && break; sleep 0.05; done
rc=0
as_user ./target/release/s2-gate run --exe target/release/schlub --client target/release/examples/client_run \
  --out "$OUT" --runs "$RUNS" "$@" || rc=$?
sleep 0.5
kill -INT "$td" || echo "packet capture had already stopped: $(cat "$RAW/tcpdump.log")" >&2
wait "$td"
echo "tcpdump exit $?" >>"$RAW/tcpdump.log"
chown "$UIDV:$GIDV" "$RAW/tcpdump.log"
# A suite passes only when cargo exits 0, some tests ran and none failed.
suite_ok() { [ "$(tail -1 "$1")" = "exit 0" ] && ! grep -q '^test result: FAILED' "$1" \
  && [ "$(grep -E '^test result' "$1" | awk '{p+=$4} END {print p+0}')" -gt 0 ]; }

if [ "$TESTS" != 0 ]; then
  as_user bash -c 'cargo test --locked --offline --test s2_adapters >"$1" 2>&1; echo "exit $?" >>"$1"' _ "$RAW/golden.log"
  g=$(grep -E '^test result' "$RAW/golden.log" | tail -1)
  if suite_ok "$RAW/golden.log"; then record golden_replay true "tests/s2_adapters.rs: $g" || rc=1
  else record golden_replay false "tests/s2_adapters.rs failed: $g (see raw/golden.log)" || rc=1; fi
  as_user bash -c 'cargo test --workspace --locked --offline >"$1" 2>&1; echo "exit $?" >>"$1"' _ "$RAW/tests.log"
  n=$(grep -E '^test result' "$RAW/tests.log" | awk '{p+=$4; f+=$6} END {print p" passed, "f" failed"}')
  if suite_ok "$RAW/tests.log"; then record workspace_tests true "cargo test --workspace: $n" || rc=1
  else record workspace_tests false "cargo test --workspace: $n (see raw/tests.log)" || rc=1; fi
fi

if [ "$CLIENTS" = 1 ]; then
  ok=1; detail=""
  for i in 1 2 3; do
    as_user uv run --offline --frozen --project reference/mcp-clients/python \
      reference/mcp-clients/python/client.py target/release/schlub target/release/schlub-fixture >"$RAW/mcp-python-$i.json" 2>>"$RAW/mcp-clients.log" || ok=0
    as_user node reference/mcp-clients/node/client.mjs target/release/schlub target/release/schlub-fixture \
      >"$RAW/mcp-node-$i.json" 2>>"$RAW/mcp-clients.log" || ok=0
  done
  py=$(grep -l '"pass": *true' "$RAW"/mcp-python-*.json 2>/dev/null | wc -l)
  nd=$(grep -l '"pass": *true' "$RAW"/mcp-node-*.json 2>/dev/null | wc -l)
  detail="python mcp SDK $py/3, node @modelcontextprotocol/sdk $nd/3 (discovery, task, cancellation)"
  if [ "$ok" = 1 ] && [ "$py" = 3 ] && [ "$nd" = 3 ]; then record independent_mcp_clients true "$detail" || rc=1
  else record independent_mcp_clients false "$detail (see raw/mcp-*.json)" || rc=1; fi
fi
exit "$rc"
INNER
mv "$cap_dir/lo.pcap" "$pcap" || echo "no packet capture was written; the gate stays blocked" >&2
./target/release/s1-gate verify-capture --pcap "$pcap" --report "$out/gate.json" --tcpdump-log "$raw/tcpdump.log"

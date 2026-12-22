#!/usr/bin/env bash
# D1 diagnostic: explains duplicated ledger writes seen in the measured harness.
# Runs d1-run --diagnose N times (never part of the timed data). Each iteration resets the fixture
# ledger, runs one fresh browser, then records the d1-run JSON together with the full fixture state
# (writes, allowed_paths, allowed_accepts). Output: raw/diagnostic/runs.jsonl.
# Usage: ./diagnose.sh [N]   (run from anywhere; paths are absolute to this directory)
set -euo pipefail
SPIKE="$(cd "$(dirname "$0")" && pwd)"
N="${1:-40}"
FIX="$SPIKE/../../target/release/schlub-fixture"
RUN="$SPIKE/target/release/d1-run"
OUT="$SPIKE/raw/diagnostic"
WORK="$OUT/work"   # FIFO and fixture header; kept inside the spike, removed at the end
mkdir -p "$WORK"
: > "$OUT/runs.jsonl"

# Keep the fixture's stdin open through a FIFO; closing it stops the fixture.
mkfifo "$WORK/stdin"
"$FIX" < "$WORK/stdin" > "$WORK/header.json" &
FIX_PID=$!
exec 3> "$WORK/stdin"
for _ in $(seq 1 50); do [ -s "$WORK/header.json" ] && break; sleep 0.1; done
HEADER="$(head -1 "$WORK/header.json")"
ALLOWED="$(jq -r .allowed <<<"$HEADER")"
ADMIN="$(jq -r .admin <<<"$HEADER")"
case "$ALLOWED$ADMIN" in http://127.0.0.1:*http://127.0.0.1:*) ;; *) echo "non-loopback fixture origin" >&2; exit 1 ;; esac

for i in $(seq 1 "$N"); do
  curl -fsS -X POST "$ADMIN/reset" > /dev/null
  RUNJSON="$("$RUN" --allowed "$ALLOWED" --diagnose | tail -1)"
  STATE="$(curl -fsS "$ADMIN/state")"
  jq -c --argjson i "$i" --argjson run "$RUNJSON" \
    '{i: $i, ok: $run.ok, err: $run.err, page_clicks: $run.page_clicks, writes: .writes, allowed_paths: .allowed_paths, allowed_accepts: .allowed_accepts, denied_arrivals: .denied_arrivals}' \
    <<<"$STATE" >> "$OUT/runs.jsonl"
done

exec 3>&-
kill "$FIX_PID" 2>/dev/null || true
wait "$FIX_PID" 2>/dev/null || true
rm -rf "$WORK"
echo "wrote $OUT/runs.jsonl ($(wc -l < "$OUT/runs.jsonl") runs)"

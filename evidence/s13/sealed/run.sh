#!/bin/bash
# S13 sealed confirmation, one arm per invocation (evidence/s13/increments/README.md, "Sealed
# confirmation plan", approved 2026-12-27). Candidate c4730b5 (build-cand), control 9ac3c8f
# (build-main binary via BENCH_SCHLUB), the baseline's pinned other tools. Seed-major; for each
# seed the sides run in the order recorded in order.json (shuffled with a recorded seed). Each side
# and seed is its own agent/run.mjs --heldout job, so a stopped job resumes where it stopped and no
# session with a valid row reruns. The console shows progress lines only (the harness prints no
# task, result or grader reason for a sealed suite); this script prints no row content either.
#
# Stops the arm on: a nonzero job exit (the harness's own stops: invalid streak, credential
# exposure, allowance guard, harness error), a changed binary or tool pin, a sealed-suite manifest
# hash other than the approved one, or consumption above 3x the plan's expected rate.
set -u
ARM=$1
S=$HOME/schlub-bench/s13/sealed
SUITE=$HOME/schlub-bench/heldout-2
cd "$S/build-cand/bench" || exit 1
unset BENCH_SCHLUB_EXPERIMENTS ANTHROPIC_API_KEY OPENAI_API_KEY BENCH_ALLOW_API_BILLING
# STANDIN=1: the preflight. The stand-in CLIs make no model request (bench/README.md "Harness
# smoke"); the real codex validates the Codex configuration offline. Separate output root.
RUNS=$S/runs
SEEDS="1 2 3 4 5"
if [ "${STANDIN:-0}" = 1 ]; then
  RUNS=$S/standin
  SEEDS=1
  export BENCH_CLAUDE=$S/build-cand/bench/lib/fake-claude.mjs BENCH_STANDIN_DRIVE=1
  export BENCH_CODEX=$S/build-cand/bench/lib/fake-codex.mjs BENCH_CODEX_CHECK=$(command -v codex)
fi
export BENCH_PLAYWRIGHT_CLI=$HOME/schlub-bench/s4b/tools/playwright/node_modules/@playwright/mcp/cli.js
export BENCH_CHROME_DEVTOOLS_CLI=$HOME/schlub-bench/s13/tools/chrome-devtools-mcp/node_modules/chrome-devtools-mcp/out/Default/gen/src/bin/chrome-devtools-mcp.js
export BENCH_AGENT_BROWSER=$HOME/schlub-bench/s4b/tools/agent-browser/node_modules/.bin/agent-browser
CAND_BIN=$S/build-cand/target/release/schlub
CTRL_BIN=$HOME/schlub-bench/s13/build-main/target/release/schlub
MANIFEST_SHA=ccdb60ade42961992ad77f386a8473eb0ff4b2f7f5a941a7a8cb45462fd37e04
CAND_SHA=454563057f3906e4956a003b1a3cc2897f0755653cecfd5d816784b00cdd339d
CTRL_SHA=99c2dddc26a5d2455248ce6777c099695b949fa835d5bbf2b8ff988d64b25f74
PINS="70dab09ab9a5bc1943fb78e2655f00af7349f9931073833919f19c5d7d786ad6 $BENCH_PLAYWRIGHT_CLI
afc6cafc606292c776e6d3840130ec34b21baac89b730780382c919bfab04525 $BENCH_CHROME_DEVTOOLS_CLI
02a8212b11c45807eea77cee4dd3cd394f5b7574106d3b7f9d289fc23b934603 $BENCH_AGENT_BROWSER
$CAND_SHA $CAND_BIN
$CTRL_SHA $CTRL_BIN"

die() { echo "=== $ARM STOP: $* $(date -u +%FT%TZ)"; exit 4; }
check_pins() {
  echo "$PINS" | sha256sum --quiet -c - >/dev/null 2>&1 || die "a binary or tool pin changed"
  [ "$(git -C "$S/build-cand" rev-parse HEAD)" = "$(git -C "$S/build-cand" rev-parse c4730b5)" ] || die "build-cand is not at c4730b5"
  [ -z "$(git -C "$S/build-cand" status --porcelain)" ] || die "build-cand is dirty"
  # The suite's manifest file, by hash only (its content is not read here).
  [ "$(sha256sum "$SUITE/MANIFEST.sha256" | cut -d' ' -f1)" = "$MANIFEST_SHA" ] || die "the sealed suite's manifest hash changed"
}
# Allowance use (0-100) from the latest usage.jsonl line of a job: Codex weekly percent, or Claude's
# seven-day utilization as a percent. Empty when the job recorded none.
usage_of() {
  python3 - "$1" <<'EOF'
import json, sys
try:
    lines = [l for l in open(sys.argv[1] + "/usage.jsonl") if l.strip()]
except OSError:
    sys.exit(0)
if not lines:
    sys.exit(0)
u = json.loads(lines[-1]).get("latest") or {}
if "usedPercent" in u and u["usedPercent"] is not None:
    print(u["usedPercent"])
elif (u.get("windows") or {}).get("seven_day"):
    print(round(u["windows"]["seven_day"]["utilization"] * 100, 1))
EOF
}
# A job's recorded suite hash and Schlub binary, checked after it ran.
check_job() {
  python3 - "$1" "$2" "$MANIFEST_SHA" "$3" <<'EOF' || die "job $1 does not match the sealed run's conditions"
import json, sys
d, side, suite, sha = sys.argv[1:5]
m = json.load(open(d + "/manifest.json"))
ok = m.get("suite") == "heldout" and (m.get("heldout") or {}).get("manifestSha256") == suite and not m.get("schlubExperiments")
if side in ("candidate", "control"):
    ok = ok and m["binaries"]["schlub"]["sha256"] == sha
sys.exit(0 if ok else 1)
EOF
}

case $ARM in
  A-haiku) MODEL=(--model claude-haiku-5-5); HARNESS=(); START_LIMIT=9 ;;
  B-opus)  MODEL=(--model claude-opus-5-5);  HARNESS=(); START_LIMIT=9 ;;
  C-luna)  MODEL=(); HARNESS=(--harness codex); [ "${STANDIN:-0}" = 1 ] || export BENCH_CODEX_AUTH=chatgpt-login; START_LIMIT=12 ;;
  *) echo "unknown arm"; exit 2 ;;
esac
# START_LIMIT: the stop threshold in allowance points over the arm's first reading (3x the plan's
# upper expectation: Claude seven-day 3 points, Codex weekly 4 points).

check_pins
echo "=== $ARM start $(date -u +%FT%TZ) candidate $(git -C "$S/build-cand" rev-parse --short HEAD)"
# The arm's first allowance reading is kept in a file, so a resumed arm is held to the same start.
mkdir -p "$RUNS/$ARM"
FIRST=$(cat "$RUNS/$ARM/allowance-start" 2>/dev/null)
for SEED in $SEEDS; do
  ORDER=$(python3 -c "import json,sys; print(' '.join(json.load(open('$S/order.json'))['order']['$ARM']['$SEED']))")
  for SIDE in $ORDER; do
    check_pins
    OUT=$RUNS/$ARM/$SIDE/s$SEED
    case $SIDE in
      candidate) TOOL=schlub; BIN=$CAND_BIN; SHA=$CAND_SHA ;;
      control)   TOOL=schlub; BIN=$CTRL_BIN; SHA=$CTRL_SHA ;;
      *)         TOOL=$SIDE;  BIN=$CAND_BIN; SHA=- ;;
    esac
    echo "--- $ARM seed $SEED $SIDE $(date -u +%FT%TZ)"
    BENCH_SCHLUB=$BIN node agent/run.mjs "${HARNESS[@]}" --out "$OUT" --heldout "$SUITE" --tools "$TOOL" --seed-values "$SEED" "${MODEL[@]}"
    rc=$?
    [ $rc -eq 0 ] || die "job $OUT exited $rc"
    check_job "$OUT" "$SIDE" "$SHA"
    U=$(usage_of "$OUT")
    if [ -n "$U" ]; then
      [ -n "$FIRST" ] || { FIRST=$U; echo "$U" > "$RUNS/$ARM/allowance-start"; }
      echo "    allowance $U (arm start $FIRST)"
      python3 -c "import sys; sys.exit(0 if float('$U') - float('$FIRST') <= $START_LIMIT else 1)" || die "allowance rose more than $START_LIMIT points since the arm started"
    fi
  done
done
echo "=== $ARM done $(date -u +%FT%TZ)"

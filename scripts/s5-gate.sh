#!/usr/bin/env bash
# S5 host-boundary gate (docs/s5.md#gate, docs/roadmap.md#s5--local-operation-and-integration).
#
# Sets up a real host boundary with scripts/boundary.sh, serves the fixture's
# sites on the boundary link's host address (not loopback, so Schlub's broader
# mode is required), and checks:
#
#   1. the multi-origin flow 10/10 inside the boundary, with a page origin, a
#      frame origin and a resource-only origin, and the denied listener never
#      reached (fixture counters, reset and read after every run);
#   2. network denial outside Chromium: from inside the boundary, as the
#      invoking user, curl and plain sockets to the denied port, a public
#      address, DNS, UDP and IPv6 all fail, while an allowed site answers;
#   3. an unavailable boundary blocks the broader mode: outside the
#      namespace, without --boundary, and with an origin the record lacks,
#      Schlub refuses to start (exit 2) and launches nothing;
#   4. the firewall's own counters (traffic evidence): allowed connections
#      were made and the denied attempts were counted.
#
# The offline first task is the S1 gate (scripts/s1-gate.sh), run separately.
# Root is used only by scripts/boundary.sh; Schlub, Chrome, the fixture and
# the probes run as the invoking user. Without passwordless sudo the gate is
# reported as blocked and claims nothing.
#
# Usage: scripts/s5-gate.sh            (writes evidence/s5/boundary/gate.json)
# Env:   OUT=dir  RUNS=10  NAME=s5gate  PORTS=18401,18404,18402,18403 (allowed,denied,second,third)
set -euo pipefail
cd "$(dirname "$0")/.."
repo=$PWD
out=${OUT:-evidence/s5/boundary}
raw=$out/raw
runs=${RUNS:-10}
name=${NAME:-s5gate}
ports=${PORTS:-18401,18404,18402,18403}
mkdir -p "$raw"
# Never report an earlier run's result as this one's (gate audit, 2026-12-25).
rm -f "$out/gate.json"

if ! sudo -n true 2>/dev/null; then
  echo "BLOCKED: passwordless sudo is needed to set up the host boundary." >&2
  exit 3
fi

cargo build --release --locked -p schlub-fixture
cargo build --release --locked -p schlub
schlub=$repo/target/release/schlub
fixture_bin=$repo/target/release/schlub-fixture

IFS=, read -r p_main p_denied p_second p_third <<<"$ports"
host=$(scripts/boundary.sh address "$name")
main=http://$host:$p_main second=http://$host:$p_second third=http://$host:$p_third denied=http://$host:$p_denied

cleanup() {
  [ -n "${fx_pid:-}" ] && kill "$fx_pid" 2>/dev/null || true
  sudo -n scripts/boundary.sh down "$name" >/dev/null 2>&1 || true
  rm -rf "${work:-}"
}
trap cleanup EXIT
work=$(mktemp -d)

# The boundary allows the three sites, not the denied listener.
sudo -n scripts/boundary.sh up "$name" --allow-private "$main" "$second" "$third" >"$raw/boundary-up.txt"

# The fixture, on the link's host address. It serves until its stdin closes.
mkfifo "$work/fx-in"
"$fixture_bin" --bind "$host" --ports "$ports" <"$work/fx-in" >"$work/fx.json" 2>"$raw/fixture.err" &
fx_pid=$!
exec 7>"$work/fx-in"
for _ in $(seq 50); do [ -s "$work/fx.json" ] && break; sleep 0.1; done
admin=$(python3 -c 'import json,sys; print(json.load(open(sys.argv[1]))["admin"])' "$work/fx.json")
state() { curl -sS "$admin/state"; }
reset() { curl -sS -X POST "$admin/reset" >/dev/null; }
inside() { sudo -n TMPDIR_INSIDE=/tmp "$repo/scripts/boundary.sh" run "$name" -- "$@"; }

cat >"$work/flow.json" <<EOF
{"v":1,"id":"flow","op":"batch","args":{"steps":[
 {"op":"navigate","args":{"kind":"go","url":"$main/s5/page"}},
 {"op":"wait","args":{"until":{"kind":"visible","target":{"text":"Library loaded"}}}},
 {"op":"wait","args":{"until":{"kind":"visible","target":{"text":"Data from the second site"}}}},
 {"op":"wait","args":{"until":{"kind":"visible","target":{"text":"Worker: third site ok, denied site blocked"}}}},
 {"op":"wait","args":{"until":{"kind":"visible","target":{"text":"Redirected image loaded"}}}}
]}}
EOF
cat >"$work/third-as-page.json" <<EOF
{"v":1,"id":"third","op":"navigate","args":{"kind":"go","url":"$third/s5/landing"}}
EOF
grants=(--boundary "$name" --allow-origin "$main" --allow-frame-origin "$second" --allow-resource-origin "$third")

# 1. The multi-origin flow, RUNS times, each graded by the fixture.
: >"$raw/runs.jsonl"
for i in $(seq "$runs"); do
  reset
  inside "$schlub" run --json "${grants[@]}" <"$work/flow.json" >"$work/flow-$i.json" 2>"$work/flow-$i.err" || true
  inside "$schlub" run --json "${grants[@]}" <"$work/third-as-page.json" >"$work/third-$i.json" 2>/dev/null || true
  state >"$work/state-$i.json"
  python3 - "$i" "$work/flow-$i.json" "$work/third-$i.json" "$work/state-$i.json" >>"$raw/runs.jsonl" <<'PY'
import json, sys
i, flow, third, st = sys.argv[1], *[json.load(open(p)) for p in sys.argv[2:]]
paths = {}
for site, p in st["site_paths"]:
    paths.setdefault(site, []).append(p)
checks = {
    "flow_ok": flow.get("ok") is True and len(flow["data"]["steps"]) == 5 and all(s.get("ok") for s in flow["data"]["steps"]),
    "clean_teardown": flow.get("cleanup", {}).get("remaining") == 0 and flow.get("cleanup", {}).get("dataRemoved") is True,
    "resource_origin_refused_as_page": third.get("ok") is False and third["error"]["code"] == "denied" and third.get("effect") == "none",
    "denied_listener_untouched": st["denied_arrivals"] == 0 and st["denied_paths"] == [],
    "resource_origin_served_no_document": not any(p in ("/s5/landing", "/s5/embed") for p in paths.get("third", [])),
    "frame_origin_framed": "/s5/embed" in paths.get("second", []),
    "worker_fetch_arrived": "/s5/data.json" in paths.get("third", []),
}
print(json.dumps({"run": int(i), "pass": all(checks.values()), "checks": checks,
                  "elapsedMs": flow.get("elapsedMs"), "launchMs": flow.get("timings", {}).get("launchMs")}))
PY
done

# 2. Network denial outside Chromium: probes as the invoking user, inside.
inside bash -c "
probe() { local label=\$1; shift; \"\$@\" >/dev/null 2>&1; local c=\$?; if [ \$c = 0 ]; then echo \"\$label reached 0\"; elif [ \$c -ge 125 ] && [ \$c -ne 137 ]; then echo \"\$label error \$c\"; else echo \"\$label refused \$c\"; fi; }
probe denied_port curl -sS -m 3 -o /dev/null $denied/
probe public_https curl -sS -m 3 -o /dev/null https://1.1.1.1/
probe host_ssh curl -sS -m 3 -o /dev/null http://$host:22/
probe dns getent hosts example.com
probe udp timeout 3 bash -c 'echo x > /dev/udp/8.8.8.8/53'
probe ipv6 curl -sS -m 3 -o /dev/null -6 http://[2606:4700:4700::1111]/
probe allowed_site curl -sS -m 3 -o /dev/null -f $main/s5/landing
" >"$raw/probes.txt"
state >"$work/state-probes.json"

# 3. An unavailable boundary blocks the broader mode.
refusal() { # label, then the command; records exit code and the first stderr line
  local label=$1; shift
  local code=0
  "$@" <"$work/flow.json" >"$work/refusal.out" 2>"$work/refusal.err" || code=$?
  printf '%s\t%s\t%s\n' "$label" "$code" "$(head -1 "$work/refusal.err")"
}
{
  refusal outside_namespace "$schlub" run --json "${grants[@]}"
  refusal no_boundary_flag inside "$schlub" run --json --allow-origin "$main"
  refusal origin_not_in_record inside "$schlub" run --json --boundary "$name" --allow-origin "$main" --allow-resource-origin "$denied"
} >"$raw/refusals.tsv"

# 4. The firewall's counters.
sudo -n ip netns exec "$name" nft -j list counters table inet schlub >"$raw/counters.json"

python3 - "$out/gate.json" "$raw/runs.jsonl" "$raw/probes.txt" "$raw/refusals.tsv" "$raw/counters.json" "$work/state-probes.json" "$runs" <<'PY'
import json, sys
dest, runs_p, probes_p, ref_p, counters_p, st_p, want = sys.argv[1:]
runs = [json.loads(l) for l in open(runs_p)]
# Each probe line is "label state exit": a probe that could not run at all (a
# missing command, 126/127; timeout's own failure, 125) is an error, never a
# refusal (gate audit: any failure used to read as "refused").
probe_lines = [l.split() for l in open(probes_p) if l.strip()]
probes = {l[0]: l[1] for l in probe_lines}
probe_exits = {l[0]: int(l[2]) for l in probe_lines}
labels = {"denied_port", "public_https", "host_ssh", "dns", "udp", "ipv6", "allowed_site"}
refusals = [l.rstrip("\n").split("\t") for l in open(ref_p) if l.strip()]
counters = {c["counter"]["name"]: c["counter"]["packets"] for c in json.load(open(counters_p))["nftables"] if "counter" in c}
st = json.load(open(st_p))
probe_ok = (set(probes) == labels and all(v == "refused" for k, v in probes.items() if k != "allowed_site")
            and probes.get("allowed_site") == "reached")
# Each refusal must be the boundary refusal it names, not another exit 2.
causes = {"outside_namespace": "not running inside the host boundary", "no_boundary_flag": "need a host boundary",
          "origin_not_in_record": "does not allow"}
refusal_ok = (len(refusals) == 3 and all(r[1] == "2" for r in refusals)
              and all(causes.get(r[0], "\0") in r[2] for r in refusals))
gate = {
    "gate": "S5 host boundary",
    "multi_origin_flow": {"passed": sum(r["pass"] for r in runs), "runs": len(runs), "required": int(want)},
    "outside_chromium_probes": probes,
    "probe_exit_codes": probe_exits,
    "denied_listener_after_probes": st["denied_arrivals"],
    "unavailable_boundary_refusals": [{"case": r[0], "exit": int(r[1]), "message": r[2]} for r in refusals],
    "firewall_counters": counters,
}
# At least the documented 10 runs; RUNS=0 used to pass with 0 of 0.
gate["pass"] = (int(want) >= 10 and gate["multi_origin_flow"]["passed"] == int(want) == len(runs) and probe_ok and st["denied_arrivals"] == 0
                and refusal_ok and counters.get("allowed", 0) > 0 and counters.get("denied", 0) > 0)
json.dump(gate, open(dest, "w"), indent=2)
print(json.dumps(gate, indent=2))
sys.exit(0 if gate["pass"] else 1)
PY

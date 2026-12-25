#!/usr/bin/env bash
# S5 clean-host install check (docs/s5.md#install-candidate).
#
# 1. Builds the install candidate (scripts/package.sh) and the test fixture.
# 2. Builds a clean Ubuntu 24.04 image that has only Google Chrome from
#    Google's repository and an ordinary user (this step needs the network).
# 3. Runs a container from it with no network at all (--network none) and
#    the browser's sandbox allowed (seccomp=unconfined; no extra capabilities,
#    not privileged; see docs/guide.md#containers). Inside, as the ordinary
#    user, it installs the tarball exactly as INSTALL.md says and runs:
#      - `schlub doctor`;
#      - the first task, examples/job.json, unchanged, RUNS times;
#      - the multi-origin flow (page, frame and resource-only origins) RUNS times;
#      - examples/stdio.jsonl over `schlub stdio`, and an MCP handshake and
#        tool list over `schlub mcp` (the shape of examples/mcp.json);
#    and checks the fixture's counters: one save per first task, nothing at
#    the denied listener.
#
# Usage: scripts/s5-install-check.sh   (writes evidence/s5/install/check.json)
# Env:   OUT=dir  RUNS=10  IMAGE=schlub-cleanhost:ubuntu24.04  CPUS=6-11 (container CPU set)
set -euo pipefail
cd "$(dirname "$0")/.."
repo=$PWD
out=${OUT:-evidence/s5/install}
runs=${RUNS:-10}
image=${IMAGE:-schlub-cleanhost:ubuntu24.04}
mkdir -p "$out"
rm -f "$out/check.json"

if ! sudo -n docker info >/dev/null 2>&1; then
  echo "BLOCKED: this check needs Docker (through passwordless sudo)." >&2
  exit 3
fi

tarball=$(scripts/package.sh | grep '\.tar\.gz$' | head -1)
cargo build --release --locked -p schlub-fixture
work=$(mktemp -d)
# The container writes its results as its own user: remove them as root.
trap 'sudo -n rm -rf "$work"' EXIT
cp "$tarball" "$work/schlub.tar.gz"
cp target/release/schlub-fixture "$work/schlub-fixture"

cat >"$work/Dockerfile" <<'EOF'
FROM ubuntu:24.04
RUN apt-get update && apt-get install -y --no-install-recommends curl gnupg ca-certificates \
 && curl -fsSL https://dl.google.com/linux/linux_signing_key.pub | gpg --dearmor -o /usr/share/keyrings/google-chrome.gpg \
 && echo "deb [arch=amd64 signed-by=/usr/share/keyrings/google-chrome.gpg] https://dl.google.com/linux/chrome/deb/ stable main" > /etc/apt/sources.list.d/google-chrome.list \
 && apt-get update && apt-get install -y --no-install-recommends google-chrome-stable \
 && rm -rf /var/lib/apt/lists/* \
 && useradd -m -s /bin/bash you
EOF
sudo -n docker build -q -t "$image" "$work" >/dev/null

cat >"$work/check.sh" <<'EOF'
#!/bin/bash
# Runs inside the container, as the ordinary user, with no network.
set -uo pipefail
runs=$1
cd ~
tar -xzf /in/schlub.tar.gz
mkdir -p ~/.local/bin
install -m 0755 schlub-*-linux/bin/schlub ~/.local/bin/schlub
export PATH=$HOME/.local/bin:$PATH
ex=$(echo ~/schlub-*-linux/examples)
res=/out/results; mkdir -p "$res"

schlub doctor --json >"$res/doctor.json"; echo $? >"$res/doctor.exit"
mkfifo /tmp/fx-in
/in/schlub-fixture --bind 127.0.0.1 --ports 8400,8404,8402,8403 </tmp/fx-in >/tmp/fx.json &
exec 7>/tmp/fx-in
for _ in $(seq 50); do [ -s /tmp/fx.json ] && break; sleep 0.1; done
admin=$(sed 's/.*"admin":"\([^"]*\)".*/\1/' /tmp/fx.json)

# Each run is graded on its own writes, as in the S1 gate: the ledger is read
# and cleared after every run (gate audit: one run's double save could hide
# another run's missing save in a total).
for i in $(seq "$runs"); do
  schlub run --json --allow-origin http://127.0.0.1:8400 <"$ex/job.json" >"$res/first-$i.json"; echo $? >"$res/first-$i.exit"
  curl -sS "$admin/state" >"$res/state-first-$i.json"
  curl -sS -X POST "$admin/reset" >/dev/null
done

cat >/tmp/flow.json <<'J'
{"v":1,"id":"flow","op":"batch","args":{"steps":[
 {"op":"navigate","args":{"kind":"go","url":"http://127.0.0.1:8400/s5/page"}},
 {"op":"wait","args":{"until":{"kind":"visible","target":{"text":"Library loaded"}}}},
 {"op":"wait","args":{"until":{"kind":"visible","target":{"text":"Data from the second site"}}}},
 {"op":"wait","args":{"until":{"kind":"visible","target":{"text":"Worker: third site ok, denied site blocked"}}}}
]}}
J
for i in $(seq "$runs"); do
  schlub run --json --allow-origin http://127.0.0.1:8400 --allow-frame-origin http://127.0.0.1:8402 \
    --allow-resource-origin http://127.0.0.1:8403 </tmp/flow.json >"$res/flow-$i.json" 2>/dev/null; echo $? >"$res/flow-$i.exit"
done
curl -sS "$admin/state" >"$res/state-flow.json"

schlub stdio --allow-origin http://127.0.0.1:8400 <"$ex/stdio.jsonl" >"$res/stdio.jsonl" 2>/dev/null; echo $? >"$res/stdio.exit"
printf '%s\n' \
  '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"install-check","version":"1"}}}' \
  '{"jsonrpc":"2.0","method":"notifications/initialized"}' \
  '{"jsonrpc":"2.0","id":2,"method":"tools/list"}' \
  | schlub mcp --allow-origin http://127.0.0.1:8400 >"$res/mcp.jsonl" 2>/dev/null; echo $? >"$res/mcp.exit"
find /tmp -maxdepth 1 -name 'schlub-*' | wc -l >"$res/leftover-roots"
exit 0
EOF
chmod +x "$work/check.sh"
mkdir -p "$work/out"; chmod 0777 "$work/out"
sudo -n docker run --rm --network none --cpuset-cpus "${CPUS:-6-11}" --security-opt seccomp=unconfined --user you \
  -v "$work/schlub.tar.gz:/in/schlub.tar.gz:ro" -v "$work/schlub-fixture:/in/schlub-fixture:ro" \
  -v "$work/check.sh:/in/check.sh:ro" -v "$work/out:/out" "$image" /in/check.sh "$runs"

chrome=$(sudo -n docker run --rm "$image" google-chrome --version)
python3 - "$work/out/results" "$runs" "$out/check.json" "$chrome" "$(sha256sum "$tarball" | cut -d' ' -f1)" <<'PY'
import json, os, sys
res, runs, dest, chrome, sha = sys.argv[1], int(sys.argv[2]), sys.argv[3], sys.argv[4], sys.argv[5]
rd = lambda n: open(os.path.join(res, n)).read()
js = lambda n: json.loads(rd(n))
doctor = js("doctor.json")
first = [js(f"first-{i}.json") for i in range(1, runs + 1)]
flow = [js(f"flow-{i}.json") for i in range(1, runs + 1)]
first_states = [js(f"state-first-{i}.json") for i in range(1, runs + 1)]
st2 = js("state-flow.json")
# A first-task run passes with the S1 grader's rule: verified, the expected
# text, and exactly one save of the expected city in that run.
first_ok = sum(1 for o, st in zip(first, first_states)
               if o.get("ok") and o.get("effect") == "verified" and "City saved: Lisbon" in o["data"]["last"]["text"]
               and st.get("writes") == ["Lisbon"])
flow_ok = sum(1 for o in flow if o.get("ok") and len(o["data"]["steps"]) == 4 and all(s.get("ok") for s in o["data"]["steps"]))
stdio = [json.loads(l) for l in rd("stdio.jsonl").splitlines() if l.strip()]
mcp = [json.loads(l) for l in rd("mcp.jsonl").splitlines() if l.strip()]
tools = next((m["result"]["tools"] for m in mcp if m.get("id") == 2 and "result" in m), [])
third_docs = [p for s, p in st2["site_paths"] if s == "third" and p in ("/s5/landing", "/s5/embed")]
check = {
    "check": "S5 clean-host install",
    "image": "ubuntu:24.04 + google-chrome-stable from Google's repository; no network while testing",
    "chrome": chrome.strip(),
    "tarball_sha256": sha,
    "doctor": {"status": doctor.get("status"), "exit": int(rd("doctor.exit"))},
    "first_task": {"passed": first_ok, "runs": runs, "saves_recorded": sum(len(st.get("writes", [])) for st in first_states)},
    "multi_origin_flow": {"passed": flow_ok, "runs": runs, "resource_origin_documents": third_docs},
    "denied_listener_arrivals": sum(st["denied_arrivals"] for st in first_states) + st2["denied_arrivals"],
    "stdio_example": {"replies": len(stdio), "all_ok": len(stdio) == 4 and all(r.get("result", {}).get("ok") for r in stdio)},
    "mcp_example": {"tools": len(tools)},
    "leftover_roots": int(rd("leftover-roots")),
}
# At least 10 runs, as documented; RUNS=0 used to pass with 0 of 0.
check["pass"] = (runs >= 10 and check["doctor"]["exit"] == 0 and first_ok == runs and flow_ok == runs and not third_docs
                 and check["first_task"]["saves_recorded"] == runs and check["denied_listener_arrivals"] == 0
                 and check["stdio_example"]["all_ok"] and len(tools) >= 12 and check["leftover_roots"] == 0)
json.dump(check, open(dest, "w"), indent=2)
print(json.dumps(check, indent=2))
sys.exit(0 if check["pass"] else 1)
PY

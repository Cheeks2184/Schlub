#!/usr/bin/env python3
"""MCP tool-list cost measurement over stdio (newline-delimited JSON-RPC).

Only three messages are ever sent to a server:
  initialize -> notifications/initialized -> tools/list (following nextCursor).
No tools/call is sent, so no browser should be needed. Each server is started in
its own process group (start_new_session) so every descendant, including any
browser, can be found in /proc and stopped afterwards.

Usage: python3 -I scripts/measure-tool-cost.py <work_dir>
Writes raw outputs under <work_dir>/out/ and prints a summary.

Prepare first (see docs/comparison.md#tool-list-cost):
  npm install --save-exact --ignore-scripts --no-audit --no-fund --prefix <work_dir>/pkgs \
      @playwright/mcp@0.0.88 chrome-devtools-mcp@1.17.0
  cargo build --release --locked
"""
import hashlib
import ipaddress
import json
import os
import pathlib
import queue
import re
import shutil
import signal
import statistics
import subprocess
import sys
import threading
import time

ROOT = pathlib.Path(sys.argv[1]).resolve()
PKG = ROOT / "pkgs" / "node_modules"
OUT = ROOT / "out"
WORK = OUT / "server-cwd"  # servers run here so nothing is written into the repo
SCHLUB_REPO = pathlib.Path(__file__).resolve().parent.parent  # this repository
SCHLUB_BIN = SCHLUB_REPO / "target/release/schlub"
PROTO = "2025-06-18"
RUNS = 3
TIMEOUT = 60.0  # seconds to wait for any single response
NODE = shutil.which("node")

PW_CLI = str(PKG / "@playwright/mcp/cli.js")
PW_ALL_CAPS = "vision,pdf,devtools,config,network,storage,testing"
CDT_BIN = str(PKG / "chrome-devtools-mcp/out/Default/gen/src/bin/chrome-devtools-mcp.js")
CDT_OPTOUT = ["--no-usage-statistics", "--no-performance-crux"]
CDT_ENV = {
    "CHROME_DEVTOOLS_MCP_NO_USAGE_STATISTICS": "1",
    "CHROME_DEVTOOLS_MCP_NO_UPDATE_CHECKS": "1",
}

CONFIGS = [
    dict(id="playwright-mcp-default", pkg="@playwright/mcp", ver="0.0.88",
         license_file=PKG / "@playwright/mcp/package.json",
         flags="(none)", argv=[NODE, PW_CLI], env={}),
    dict(id="playwright-mcp-all-caps", pkg="@playwright/mcp", ver="0.0.88",
         license_file=PKG / "@playwright/mcp/package.json",
         flags=f"--caps={PW_ALL_CAPS}", argv=[NODE, PW_CLI, f"--caps={PW_ALL_CAPS}"], env={}),
    dict(id="chrome-devtools-mcp-default", pkg="chrome-devtools-mcp", ver="1.17.0",
         license_file=PKG / "chrome-devtools-mcp/package.json",
         flags="--no-usage-statistics --no-performance-crux",
         argv=[NODE, CDT_BIN] + CDT_OPTOUT, env=CDT_ENV),
    dict(id="chrome-devtools-mcp-slim", pkg="chrome-devtools-mcp", ver="1.17.0",
         license_file=PKG / "chrome-devtools-mcp/package.json",
         flags="--no-usage-statistics --no-performance-crux --slim",
         argv=[NODE, CDT_BIN] + CDT_OPTOUT + ["--slim"], env=CDT_ENV),
    dict(id="schlub-mcp", pkg="schlub (repo target/release)", ver=None,
         license_file=SCHLUB_REPO / "Cargo.toml",
         flags="--allow-origin http://127.0.0.1:9",
         argv=[str(SCHLUB_BIN), "mcp", "--allow-origin", "http://127.0.0.1:9"], env={}),
]

BROWSER_RE = re.compile(r"^(chrome|chromium|headless_shell|firefox|msedge|webkit)", re.I)


# ---------- process and network observation (read-only, /proc) ----------

def proc_table():
    table = {}
    for name in os.listdir("/proc"):
        if not name.isdigit():
            continue
        try:
            with open(f"/proc/{name}/stat") as f:
                s = f.read()
            rp = s.rfind(")")
            comm = s[s.find("(") + 1:rp]
            fields = s[rp + 2:].split()
            with open(f"/proc/{name}/cmdline", "rb") as f:
                cmd = f.read().replace(b"\0", b" ").decode("utf-8", "replace").strip()
            table[int(name)] = dict(pid=int(name), state=fields[0], ppid=int(fields[1]),
                                    pgid=int(fields[2]), comm=comm, cmd=cmd)
        except (OSError, ValueError, IndexError):
            continue
    return table


def descendants(table, root):
    kids = {}
    for p in table.values():
        kids.setdefault(p["ppid"], []).append(p["pid"])
    order, stack, seen = [], [root], {root}
    while stack:
        cur = stack.pop()
        order.append(cur)
        for c in kids.get(cur, []):
            if c not in seen:
                seen.add(c)
                stack.append(c)
    return [table[p] for p in order if p in table]


def is_browser(p):
    # Chrome/Firefox/WebKit binaries, or Chromium-style flags on a child process.
    return bool(BROWSER_RE.match(p["comm"])) or "--remote-debugging" in p["cmd"] or "--type=" in p["cmd"]


def decode_addr(h):
    ip_hex, port_hex = h.split(":")
    port = int(port_hex, 16)
    raw = bytes.fromhex(ip_hex)
    if len(raw) == 4:
        ip = ".".join(str(b) for b in raw[::-1])
    else:
        words = [raw[i:i + 4][::-1] for i in range(0, 16, 4)]
        ip = str(ipaddress.IPv6Address(b"".join(words)))
    return f"{ip}:{port}"


def net_endpoints(pids):
    """Map socket inodes held by the given pids to tcp/udp rows. Observation only; no interception."""
    inodes = {}
    for pid in pids:
        fd_dir = f"/proc/{pid}/fd"
        try:
            fds = os.listdir(fd_dir)
        except OSError:
            continue
        for fd in fds:
            try:
                link = os.readlink(f"{fd_dir}/{fd}")
            except OSError:
                continue
            m = re.fullmatch(r"socket:\[(\d+)\]", link)
            if m:
                inodes[m.group(1)] = pid
    rows = []
    for proto in ("tcp", "tcp6", "udp", "udp6"):
        try:
            with open(f"/proc/net/{proto}") as f:
                lines = f.read().splitlines()[1:]
        except OSError:
            continue
        for ln in lines:
            fl = ln.split()
            if len(fl) < 10 or fl[9] not in inodes:
                continue
            rows.append(dict(proto=proto, pid=inodes[fl[9]], local=decode_addr(fl[1]),
                             remote=decode_addr(fl[2]), state=fl[3]))
    return rows


# ---------- MCP stdio client (tools/list only) ----------

def send(proc, obj):
    proc.stdin.write((json.dumps(obj, separators=(",", ":")) + "\n").encode("utf-8"))
    proc.stdin.flush()


def signal_group(pgid, sig):
    try:
        os.killpg(pgid, sig)
        return True
    except ProcessLookupError:
        return False


def group_alive(table, pgid):
    return [p for p in table.values() if p["pgid"] == pgid and p["state"] != "Z"]


def stop(proc, readers):
    """Close stdin, then TERM and KILL the whole process group. Returns what was done and leftovers."""
    steps = []
    try:
        proc.stdin.close()
    except OSError:
        pass
    try:
        proc.wait(timeout=2)
        steps.append("exited-on-stdin-eof")
    except subprocess.TimeoutExpired:
        pass
    if group_alive(proc_table(), proc.pid) or proc.poll() is None:
        signal_group(proc.pid, signal.SIGTERM)
        steps.append("SIGTERM-group")
        deadline = time.monotonic() + 5
        while time.monotonic() < deadline and (proc.poll() is None or group_alive(proc_table(), proc.pid)):
            time.sleep(0.1)
    if group_alive(proc_table(), proc.pid):
        signal_group(proc.pid, signal.SIGKILL)
        steps.append("SIGKILL-group")
        deadline = time.monotonic() + 5
        while time.monotonic() < deadline and group_alive(proc_table(), proc.pid):
            time.sleep(0.1)
    try:
        proc.wait(timeout=5)
    except subprocess.TimeoutExpired:
        pass
    for r in readers:
        r.join(timeout=5)
    leftover = [dict(pid=p["pid"], comm=p["comm"], cmd=p["cmd"][:160]) for p in group_alive(proc_table(), proc.pid)]
    return dict(stop_steps=steps, leftover_after_stop=leftover, exit_code=proc.returncode)


def run_once(cfg, idx, outdir):
    rec = {"run": idx, "status": "FAIL"}
    env = dict(os.environ)
    env.update(cfg["env"])
    q = queue.Queue()
    stdout_raw, stderr_buf = [], bytearray()

    t0 = time.monotonic()
    proc = subprocess.Popen(cfg["argv"], cwd=str(WORK), env=env, stdin=subprocess.PIPE,
                            stdout=subprocess.PIPE, stderr=subprocess.PIPE, start_new_session=True)

    def reader_out():
        try:
            for raw in iter(proc.stdout.readline, b""):
                t = time.monotonic()  # arrival time, before any parsing
                stdout_raw.append(raw)
                q.put(("line", t, raw))
        except (OSError, ValueError) as e:
            q.put(("error", time.monotonic(), repr(e)))
        q.put(("eof", time.monotonic(), None))

    def reader_err():
        fd = proc.stderr.fileno()
        while True:
            try:
                chunk = os.read(fd, 65536)
            except OSError:
                break
            if not chunk:
                break
            stderr_buf.extend(chunk)

    readers = [threading.Thread(target=reader_out, daemon=True), threading.Thread(target=reader_err, daemon=True)]
    for r in readers:
        r.start()

    def wait_for(req_id):
        deadline = time.monotonic() + TIMEOUT
        while True:
            left = deadline - time.monotonic()
            if left <= 0:
                raise RuntimeError(f"timeout waiting for response id={req_id}")
            try:
                kind, t, payload = q.get(timeout=left)
            except queue.Empty:
                raise RuntimeError(f"timeout waiting for response id={req_id}")
            if kind != "line":
                raise RuntimeError(f"stdout {kind} before response id={req_id}: {payload}")
            try:
                obj = json.loads(payload)
            except ValueError:
                continue  # non-JSON lines are recorded in stdout_raw and counted in analysis
            if isinstance(obj, dict) and obj.get("id") == req_id and ("result" in obj or "error" in obj):
                return obj, t

    try:
        send(proc, {"jsonrpc": "2.0", "id": 1, "method": "initialize",
                    "params": {"protocolVersion": PROTO, "capabilities": {},
                               "clientInfo": {"name": "toolcost-measure", "version": "0.1.0"}}})
        init, t_init = wait_for(1)
        if "error" in init:
            raise RuntimeError(f"initialize error: {init['error']}")
        send(proc, {"jsonrpc": "2.0", "method": "notifications/initialized"})

        tools, pages, cursor, rid, t_list = [], 0, None, 2, None
        while True:
            params = {} if cursor is None else {"cursor": cursor}
            send(proc, {"jsonrpc": "2.0", "id": rid, "method": "tools/list", "params": params})
            resp, t_list = wait_for(rid)
            if "error" in resp:
                raise RuntimeError(f"tools/list error: {resp['error']}")
            res = resp["result"]
            tools.extend(res.get("tools", []))
            pages += 1
            cursor = res.get("nextCursor") or None
            rid += 1
            if not cursor:
                break
            if pages >= 100:
                raise RuntimeError("more than 100 tools/list pages")

        rec["wall_ms"] = round((t_list - t0) * 1000, 1)
        rec["initialize_ms"] = round((t_init - t0) * 1000, 1)
        rec["protocolVersion"] = init["result"].get("protocolVersion")
        rec["serverInfo"] = init["result"].get("serverInfo")
        rec["serverCapabilities"] = init["result"].get("capabilities")
        rec["pages"] = pages
        rec["tools"] = tools
        table = proc_table()
        desc = descendants(table, proc.pid)
        rec["procs_at_tools_list"] = [dict(pid=p["pid"], ppid=p["ppid"], comm=p["comm"], cmd=p["cmd"][:200]) for p in desc]
        rec["browser_procs"] = [dict(pid=p["pid"], comm=p["comm"]) for p in desc if is_browser(p)]
        rec["net_at_tools_list"] = net_endpoints([p["pid"] for p in desc])
        rec["status"] = "OK"
    except Exception as e:  # recorded, never hidden
        rec["error"] = str(e)
    finally:
        rec.update(stop(proc, readers))
        # stderr is complete only after the readers have drained the pipe
        rec["stderr_bytes"] = len(stderr_buf)

    # Stdout cleanliness: every line must be one complete JSON-RPC 2.0 object terminated by LF.
    non_clean, server_requests, server_notifs, jsonrpc_lines = [], [], [], 0
    for raw in stdout_raw:
        if not raw.endswith(b"\n"):
            non_clean.append(dict(kind="no-trailing-newline", head=raw[:120].decode("utf-8", "replace")))
        try:
            obj = json.loads(raw)
        except ValueError:
            non_clean.append(dict(kind="not-json", head=raw[:120].decode("utf-8", "replace")))
            continue
        if not (isinstance(obj, dict) and obj.get("jsonrpc") == "2.0"):
            non_clean.append(dict(kind="not-jsonrpc", head=raw[:120].decode("utf-8", "replace")))
            continue
        jsonrpc_lines += 1
        if "method" in obj and "id" in obj:
            server_requests.append(obj["method"])
        elif "method" in obj:
            server_notifs.append(obj["method"])
    rec["stdout_bytes"] = sum(len(x) for x in stdout_raw)
    rec["stdout_jsonrpc_lines"] = jsonrpc_lines
    rec["stdout_non_jsonrpc"] = non_clean
    rec["stdout_clean"] = len(non_clean) == 0
    rec["server_requests"] = server_requests
    rec["server_notifications"] = server_notifs

    # raw outputs
    rd = outdir / f"run{idx}"
    rd.mkdir(parents=True, exist_ok=True)
    (rd / "stdout.raw").write_bytes(b"".join(stdout_raw))
    (rd / "stderr.raw").write_bytes(bytes(stderr_buf))
    if "tools" in rec:
        compact = json.dumps(rec["tools"], separators=(",", ":")).encode("utf-8")
        (rd / "tools_compact.json").write_bytes(compact)
        rec["tools_sha256"] = hashlib.sha256(compact).hexdigest()
    with open(rd / "record.json", "w", encoding="utf-8") as f:
        json.dump({k: v for k, v in rec.items() if k != "tools"}, f, indent=1, ensure_ascii=False)
    return rec


def metrics(tools):
    full = json.dumps(tools, separators=(",", ":")).encode("utf-8")
    slim_tools = [{k: v for k, v in t.items() if k not in ("outputSchema", "annotations")} for t in tools]
    slim = json.dumps(slim_tools, separators=(",", ":")).encode("utf-8")
    per = sorted(((len(json.dumps(t, separators=(",", ":")).encode("utf-8")), t.get("name")) for t in tools),
                 reverse=True)
    return dict(
        tool_count=len(tools),
        bytes=len(full),
        bytes_no_output_annotations=len(slim),
        est_tokens=round(len(full) / 4),
        est_tokens_no_output_annotations=round(len(slim) / 4),
        with_outputSchema=sum(1 for t in tools if "outputSchema" in t),
        with_annotations=sum(1 for t in tools if "annotations" in t),
        top3=[dict(name=n, bytes=b) for b, n in per[:3]],
    )


def license_of(cfg):
    p = cfg["license_file"]
    try:
        if p.name == "package.json":
            return json.loads(p.read_text())["license"]
        m = re.search(r'^license\s*=\s*"([^"]+)"', p.read_text(), re.M)
        return m.group(1) if m else "not-declared-in-Cargo.toml"
    except (OSError, ValueError, KeyError) as e:
        return f"unreadable: {e}"


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    WORK.mkdir(parents=True, exist_ok=True)
    meta = dict(node=NODE, python=sys.version.split()[0], ci_env=os.environ.get("CI"),
                usage_env_preset=os.environ.get("CHROME_DEVTOOLS_MCP_NO_USAGE_STATISTICS"),
                tiktoken="not installed (not installed by this run)")
    summary = dict(meta=meta, configs=[])
    for cfg in CONFIGS:
        outdir = OUT / cfg["id"]
        runs = []
        for i in range(1, RUNS + 1):
            print(f"[{cfg['id']}] run {i}/{RUNS} ...", flush=True)
            runs.append(run_once(cfg, i, outdir))
        ok = [r for r in runs if r["status"] == "OK"]
        entry = dict(id=cfg["id"], pkg=cfg["pkg"], ver=cfg["ver"], flags=cfg["flags"],
                     argv=cfg["argv"], env_added=cfg["env"], license=license_of(cfg),
                     status="OK" if len(ok) == RUNS else "FAIL",
                     errors=[r.get("error") for r in runs if r["status"] != "OK"])
        if ok:
            first = ok[0]
            entry["server_info"] = first.get("serverInfo")
            entry["protocolVersion"] = first.get("protocolVersion")
            entry["server_capabilities"] = first.get("serverCapabilities")
            entry["metrics"] = metrics(first["tools"])
            entry["tools_identical_across_runs"] = len({r["tools_sha256"] for r in ok}) == 1
            entry["tool_names"] = [t.get("name") for t in first["tools"]]
            entry["median_wall_ms"] = round(statistics.median(r["wall_ms"] for r in ok), 1)
            entry["wall_ms_runs"] = [r["wall_ms"] for r in ok]
            entry["pages"] = first["pages"]
        entry["stdout_clean_all_runs"] = all(r.get("stdout_clean") for r in runs if r["status"] == "OK")
        entry["stdout_non_jsonrpc_run1"] = runs[0].get("stdout_non_jsonrpc", [])
        entry["stderr_bytes_runs"] = [r.get("stderr_bytes") for r in runs]
        entry["browser_procs_at_tools_list"] = sorted({(b["comm"]) for r in runs for b in r.get("browser_procs", [])})
        entry["net_at_tools_list_run1"] = runs[0].get("net_at_tools_list", [])
        entry["server_requests_run1"] = runs[0].get("server_requests", [])
        entry["server_notifications_run1"] = runs[0].get("server_notifications", [])
        entry["leftover_after_stop"] = sorted({json.dumps(x, sort_keys=True) for r in runs for x in r.get("leftover_after_stop", [])})
        entry["stop_steps_runs"] = [r.get("stop_steps") for r in runs]
        summary["configs"].append(entry)
    with open(OUT / "summary.json", "w", encoding="utf-8") as f:
        json.dump(summary, f, indent=1, ensure_ascii=False)
    print("WROTE", OUT / "summary.json")


if __name__ == "__main__":
    main()

#!/usr/bin/env python3
"""Independent MCP client check for Schlub, using the official Python SDK (``mcp``).

Run from the repository root (see README.md in this directory):

    uv run --project reference/mcp-clients/python reference/mcp-clients/python/client.py \
        [SCHLUB_BIN] [FIXTURE_BIN]

One ``schlub-fixture`` (the sites under test, whose admin origin is never given to the
browser) serves the whole run. Three ``schlub mcp`` processes then run, each over stdio, and
the checks are named after what they prove:

1. discovery, task, cancel (the main session, default TMPDIR)

   - Discovery. The SDK negotiates a protocol version. Its default ``mode="auto"`` probes
     ``server/discover`` first, so Schlub's 2026-07-28 path is expected. The tool list must be
     exactly the twelve ``schlub_*`` tools, each with an object ``inputSchema``, and
     ``schlub_describe`` must succeed.
   - Task. ``schlub_batch`` opens the allowed form, fills City with "Lisbon", clicks Save, waits
     for the "Saved" heading and reads the page. The outcome must be ``ok`` with effect
     ``verified`` and show "City saved: Lisbon". The fixture's own ledger, read over its admin
     origin, must also record the save.
   - Cancel. ``schlub_wait`` on a heading that never appears is abandoned by the client after
     0.5 s. The SDK sends ``notifications/cancelled``, and the server then finishes the request
     with a ``cancelled`` receipt and effect ``none``. The first status read may still say
     ``pending``, which docs/interface.md allows, so this check polls until ``done`` within a
     bound and records what it saw first.

2. loss (its own private TMPDIR)

   The controller is killed with SIGKILL while a ``schlub_wait`` is in flight. The in-flight
   call must fail with a connection error promptly (not succeed, not hang), a later call must
   fail as closed, and the exact error shapes are recorded. The folder is kept for check 3.

3. cleanup (its own private TMPDIR, then the loss folder)

   - Normal close. The session is closed by leaving its ``async with`` block. Within 10 s the
     schlub process must have exited, the folder must hold no ``schlub-*`` data root, and no
     process may still name the folder.
   - After the loss. ``schlub cleanup`` run with TMPDIR set to the loss folder must print
     ``removed`` and leave no ``schlub-*`` root and no process that names that folder.

Stdout carries exactly one JSON summary line. Diagnostics go to stderr. The exit status is 0
only if every assertion passed.
"""

from __future__ import annotations

import json
import os
import re
import shutil
import signal
import subprocess
import sys
import tempfile
import threading
import time
import traceback
import urllib.request
from importlib import metadata
from pathlib import Path
from typing import Any, IO

import anyio
from mcp import Client, ConnectionClosedError, MCPError, StdioServerParameters
from mcp.client.stdio import stdio_client
from mcp.types import Implementation

# This file lives at reference/mcp-clients/python/client.py, so the repo root is three parents up.
REPO_ROOT = Path(__file__).resolve().parents[3]
DEFAULT_SCHLUB = REPO_ROOT / "target" / "release" / "schlub"
DEFAULT_FIXTURE = REPO_ROOT / "target" / "release" / "schlub-fixture"

# The exact tool contract (src/protocol/registry.rs). S3 added extract and events;
# S4b added tab and dialog.
EXPECTED_TOOLS = {
    "schlub_navigate",
    "schlub_observe",
    "schlub_act",
    "schlub_wait",
    "schlub_batch",
    "schlub_session",
    "schlub_request",
    "schlub_describe",
    "schlub_extract",
    "schlub_events",
    "schlub_tab",
    "schlub_dialog",
}
REQUEST_ID = "cancel-me"
CANCEL_AFTER_S = 0.5  # the client abandons schlub_wait after this long
CANCEL_WAIT_DEADLINE_MS = 20000  # the server-side wait deadline from the brief
STATUS_POLL_S = 0.05
STATUS_DEADLINE_S = 5.0  # bound for the cancelled request to reach "done"
FIRST_STATUS_MAX_MS = 1000  # the status call itself must return promptly
CANCEL_BUDGET_MS = 5000  # cancellation must take effect well before the 20 s deadline
LOSS_REQUEST_ID = "loss-me"
LOSS_PENDING_S = 5.0  # bound for the in-flight wait to show as pending before the kill
LOSS_SETTLE_S = 15.0  # bound for a call to fail after the controller is killed
EXIT_BOUND_S = 10.0  # bound for the process and its folder to be clean after close
FIXTURE_TIMEOUT_S = 10
RUN_TIMEOUT_S = 120
CONNECTION_CLOSED_CODE = -32000  # the SDK's ConnectionClosed code (JSON-RPC server error range)

# A data root's name: `schlub-` plus six mkdtemp characters (src/engine/launch.rs).
ROOT_NAME = re.compile(r"^schlub-[A-Za-z0-9]{6}$")

# A direct opener with no proxy handler, so 127.0.0.1 is never sent through an env proxy.
_OPENER = urllib.request.build_opener(urllib.request.ProxyHandler({}))


def start_fixture(fixture_bin: str, errfile: IO[str]) -> tuple[subprocess.Popen[str], dict[str, str]]:
    """Start the fixture and read its one JSON line. Its stdin must stay open until we stop it."""
    proc = subprocess.Popen(
        [fixture_bin], stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=errfile, text=True
    )
    box: dict[str, str] = {}

    def read_first_line() -> None:
        box["line"] = proc.stdout.readline() if proc.stdout else ""

    reader = threading.Thread(target=read_first_line, daemon=True)
    reader.start()
    reader.join(FIXTURE_TIMEOUT_S)
    line = box.get("line", "")
    if not line.strip():
        proc.kill()
        raise RuntimeError(f"schlub-fixture printed no JSON line within {FIXTURE_TIMEOUT_S} s")
    return proc, json.loads(line)


def stop_fixture(proc: subprocess.Popen[str]) -> dict[str, Any]:
    """Close the fixture's stdin, which makes it exit. Kill it only if it does not."""
    if proc.stdin:
        proc.stdin.close()
    try:
        code = proc.wait(timeout=FIXTURE_TIMEOUT_S)
        return {"exitCode": code, "killed": False}
    except subprocess.TimeoutExpired:
        proc.kill()
        return {"exitCode": proc.wait(), "killed": True}


def read_ledger(admin: str) -> dict[str, Any]:
    """Read the fixture's server-side ledger. Only ever called with the admin origin."""
    with _OPENER.open(f"{admin}/state", timeout=5) as resp:
        return json.loads(resp.read())


def outcome_of(result: Any) -> dict[str, Any]:
    """Parse the single JSON text block of a tool result into the compact outcome object."""
    texts = [block.text for block in result.content if getattr(block, "type", None) == "text"]
    if len(texts) != 1:
        raise AssertionError(f"expected exactly one text block in the tool result, got {len(texts)}")
    return json.loads(texts[0])


def is_error(result: Any) -> bool:
    return bool(result.model_dump(by_alias=True).get("isError"))


def ms_since(start: float) -> float:
    return round((time.perf_counter() - start) * 1000, 1)


def read_all(errfile: IO[str]) -> str:
    errfile.seek(0)
    return errfile.read()


# ---------------------------------------------------------------------------------------------
# Process and folder helpers for the loss and cleanup checks. They read /proc and the data root
# layout that src/engine/launch.rs and src/cleanup.rs define; they never write to the host.
# ---------------------------------------------------------------------------------------------


def private_folder() -> str:
    """A fresh private folder for one schlub process's TMPDIR (mkdtemp: mode 0700)."""
    return tempfile.mkdtemp(prefix="mcp-check-")


def roots_in(folder: str) -> list[str]:
    """Data roots (``schlub-XXXXXX``) directly inside a folder."""
    return sorted(name for name in os.listdir(folder) if ROOT_NAME.match(name))


def owner_in(folder: str) -> dict[str, Any] | None:
    """The controller and browser pids from the single data root's owner record, or None."""
    roots = roots_in(folder)
    if len(roots) != 1:
        return None
    try:
        text = (Path(folder) / roots[0] / "owner").read_text()
    except OSError:
        return None
    controller = re.search(r"^controller (\d+) \d+$", text, re.MULTILINE)
    browser = re.search(r"^browser (\d+)(?: \d+)?$", text, re.MULTILINE)
    return {
        "root": roots[0],
        "controller": int(controller.group(1)) if controller else None,
        "browser": int(browser.group(1)) if browser else None,
    }


def _stat_rest(pid: int) -> str | None:
    """Everything in /proc/PID/stat after the command name, or None when the process is gone."""
    try:
        stat = Path(f"/proc/{pid}/stat").read_text()
    except OSError:
        return None
    return stat[stat.rfind(")") + 2 :]


def parent_pid(pid: int) -> int | None:
    rest = _stat_rest(pid)
    return int(rest.split(" ")[1]) if rest else None


def pid_alive(pid: int) -> bool:
    """Whether a pid names a live process. A zombie has already ended and holds nothing."""
    rest = _stat_rest(pid)
    return rest is not None and rest.split(" ")[0] not in ("Z", "X")


def pids_naming(needle: str) -> list[int]:
    """Pids of processes with a command-line argument that contains ``needle``."""
    needle_bytes = needle.encode()
    pids: list[int] = []
    for entry in os.listdir("/proc"):
        if not entry.isdigit():
            continue
        try:
            cmdline = Path(f"/proc/{entry}/cmdline").read_bytes()
        except OSError:
            continue  # gone, or not readable by this user
        if any(needle_bytes in arg for arg in cmdline.split(b"\0")):
            pids.append(int(entry))
    return pids


def dispose_folder(folder: str) -> None:
    """Stop whatever still runs for a folder this check made, then remove it. Used on every exit."""
    for pid in pids_naming(folder):
        try:
            os.kill(pid, signal.SIGKILL)
        except OSError:
            pass  # already gone
    shutil.rmtree(folder, ignore_errors=True)


async def poll_until(seconds: float, test: Any) -> bool:
    """Call ``test`` every 100 ms until it is true or ``seconds`` pass. Returns whether it became true."""
    start = time.perf_counter()
    while True:
        if test():
            return True
        if time.perf_counter() - start >= seconds:
            return False
        await anyio.sleep(0.1)


def error_shape(exc: BaseException | None) -> dict[str, Any] | None:
    """The parts of an error the report records: its class, module, JSON-RPC code and message."""
    if exc is None:
        return None
    error = getattr(exc, "error", None)
    return {
        "class": type(exc).__name__,
        "module": type(exc).__module__,
        "code": getattr(error, "code", None),
        "message": str(exc),
    }


def is_connection_error(exc: BaseException | None) -> bool:
    """Whether an error is the transport kind: ConnectionClosed, or a message saying the connection closed."""
    if isinstance(exc, ConnectionClosedError):
        return True
    if isinstance(exc, MCPError):
        return exc.error.code == CONNECTION_CLOSED_CODE
    return exc is not None and bool(re.search(r"connection|closed|not connected", str(exc), re.IGNORECASE))


class Checks:
    """Collects every failed assertion so one run reports all of its problems.

    Each assertion belongs to a named check (discovery, task, cancel, loss, cleanup). ``results``
    maps each check that ran to "pass" or "fail", so the summary reports them separately.
    """

    def __init__(self) -> None:
        self.failures: list[str] = []
        self.results: dict[str, str] = {}
        self.section: str | None = None

    def begin(self, name: str) -> None:
        self.section = name
        self.results.setdefault(name, "pass")

    def expect(self, condition: bool, message: str) -> bool:
        if not condition:
            self.failures.append(f"{self.section}: {message}" if self.section else message)
            if self.section:
                self.results[self.section] = "fail"
        return condition


def _client_info() -> Implementation:
    return Implementation(name="mcp-conformance-check-python", version="1.0.0")


async def run_session(schlub_bin: str, allowed: str, admin: str, checks: Checks, summary: dict[str, Any]) -> None:
    """The main ``schlub mcp`` process: discovery, the task, then cancellation."""
    errfile = tempfile.TemporaryFile("w+")
    params = StdioServerParameters(command=schlub_bin, args=["mcp", "--allow-origin", allowed])
    try:
        async with Client(
            stdio_client(params, errlog=errfile), client_info=_client_info(), read_timeout_seconds=60
        ) as client:
            summary["protocolVersion"] = client.protocol_version
            summary["negotiation"] = "mode=auto: server/discover probe (SDK default)"
            info = client.server_info
            summary["server"] = {"name": info.name if info else None, "version": info.version if info else None}

            # 1. Discovery.
            checks.begin("discovery")
            t = time.perf_counter()
            listed = await client.list_tools()
            tool_dumps = [tool.model_dump(by_alias=True, exclude_none=True) for tool in listed.tools]
            names = [tool["name"] for tool in tool_dumps]
            checks.expect(
                len(names) == len(EXPECTED_TOOLS) and set(names) == EXPECTED_TOOLS,
                f"tool names {sorted(names)} are not exactly the expected {len(EXPECTED_TOOLS)}",
            )
            non_object = [tool["name"] for tool in tool_dumps if (tool.get("inputSchema") or {}).get("type") != "object"]
            checks.expect(not non_object, f"tools without an object inputSchema: {non_object}")
            describe = await client.call_tool("schlub_describe", {})
            describe_out = outcome_of(describe)
            describe_ok = describe_out.get("ok") is True and not is_error(describe)
            checks.expect(describe_ok, f"schlub_describe({{}}) did not return ok: {describe_out}")
            summary["discovery"] = {
                "toolCount": len(names),
                "tools": sorted(names),
                "objectSchemas": not non_object,
                "describeOk": describe_ok,
                "ms": ms_since(t),
            }

            # 2. Task: a real browser flow through the allowed form.
            checks.begin("task")
            t = time.perf_counter()
            batch = await client.call_tool(
                "schlub_batch",
                {
                    "return": "last",
                    "steps": [
                        {"op": "navigate", "args": {"kind": "go", "url": f"{allowed}/form?v=default"}},
                        {"op": "act", "args": {"kind": "fill", "target": {"label": "City"}, "text": "Lisbon"}},
                        {
                            "op": "act",
                            "args": {
                                "kind": "click",
                                "target": {"role": "button", "name": "Save"},
                                "expect": {"kind": "visible", "target": {"role": "heading", "name": "Saved"}},
                            },
                        },
                        {"op": "observe", "args": {"view": "text", "maxBytes": 1024}},
                    ],
                },
            )
            batch_out = outcome_of(batch)
            last_text = ((batch_out.get("data") or {}).get("last") or {}).get("text") or ""
            checks.expect(batch_out.get("ok") is True, f"schlub_batch ok is not true: {batch_out.get('ok')!r}")
            checks.expect(batch_out.get("effect") == "verified", f"schlub_batch effect is {batch_out.get('effect')!r}")
            checks.expect("City saved: Lisbon" in last_text, "page text does not contain 'City saved: Lisbon'")
            checks.expect(is_error(batch) == (batch_out.get("ok") is not True), "isError does not match !ok on schlub_batch")
            ledger = read_ledger(admin)
            writes = ledger.get("writes") or []
            ledger_has_lisbon = "Lisbon" in writes
            checks.expect(ledger_has_lisbon, f"fixture ledger does not record the Lisbon save: writes={writes}")
            summary["task"] = {
                "ok": batch_out.get("ok"),
                "effect": batch_out.get("effect"),
                "lastText": last_text,
                "ledgerWrites": writes,
                "ledgerHasLisbon": ledger_has_lisbon,
                "ms": ms_since(t),
            }

            # 3. Cancellation: abandon a wait that cannot finish, then ask the server for its status.
            checks.begin("cancel")
            wait_args = {
                "until": {"kind": "visible", "target": {"role": "heading", "name": "Never"}},
                "timeoutMs": CANCEL_WAIT_DEADLINE_MS,
                "id": REQUEST_ID,
            }
            t_wait = time.perf_counter()
            with anyio.move_on_after(CANCEL_AFTER_S) as scope:
                await client.call_tool("schlub_wait", wait_args)
            cancelled_at = time.perf_counter()
            # If the wait had already returned, the cancel would not have been exercised at all.
            checks.expect(scope.cancelled_caught, "schlub_wait returned before the client cancelled it")

            first_state: str | None = None
            first_status_ms: float | None = None
            first_cancel_requested: bool | None = None
            receipt: dict[str, Any] | None = None
            done_after_ms: float | None = None
            status_ok = True
            deadline = cancelled_at + STATUS_DEADLINE_S
            while True:
                t_status = time.perf_counter()
                status = await client.call_tool("schlub_request", {"kind": "status", "requestId": REQUEST_ID})
                call_ms = ms_since(t_status)
                status_out = outcome_of(status)
                data = status_out.get("data") or {}
                if first_state is None:
                    first_state = data.get("state")
                    first_status_ms = call_ms
                    first_cancel_requested = data.get("cancelRequested")
                    status_ok = status_out.get("ok") is True and not is_error(status)
                if data.get("state") == "done":
                    receipt = data.get("receipt")
                    done_after_ms = ms_since(cancelled_at)
                    break
                if time.perf_counter() >= deadline:
                    break
                await anyio.sleep(STATUS_POLL_S)

            checks.expect(status_ok, "first schlub_request status call was not ok")
            checks.expect(
                first_state in ("pending", "done"),
                f"first status state is {first_state!r}, expected pending or done",
            )
            if first_state == "pending":
                checks.expect(first_cancel_requested is True, "pending status does not show cancelRequested=true")
            checks.expect(
                first_status_ms is not None and first_status_ms < FIRST_STATUS_MAX_MS,
                f"status call took {first_status_ms} ms, over {FIRST_STATUS_MAX_MS} ms",
            )
            checks.expect(receipt is not None, f"request never reached done within {STATUS_DEADLINE_S} s")
            receipt = receipt or {}
            checks.expect(receipt.get("error") == "cancelled", f"receipt error is {receipt.get('error')!r}")
            checks.expect(receipt.get("effect") == "none", f"receipt effect is {receipt.get('effect')!r}")
            checks.expect(receipt.get("ok") is False, f"receipt ok is {receipt.get('ok')!r}, expected false")
            checks.expect(receipt.get("op") == "wait", f"receipt op is {receipt.get('op')!r}, expected wait")
            checks.expect(
                done_after_ms is not None and done_after_ms < CANCEL_BUDGET_MS,
                f"cancellation took {done_after_ms} ms to reach done, over {CANCEL_BUDGET_MS} ms",
            )
            summary["cancel"] = {
                "requestId": REQUEST_ID,
                "waitDeadlineMs": CANCEL_WAIT_DEADLINE_MS,
                "clientAbandonedAfterMs": ms_since(t_wait) if scope.cancelled_caught else None,
                "firstStatusState": first_state,
                "firstStatusCancelRequested": first_cancel_requested,
                "firstStatusMs": first_status_ms,
                "doneAfterCancelMs": done_after_ms,
                "receipt": receipt,
            }
    finally:
        # The session is closed here, so the server has exited and everything on its stderr is in.
        stderr_text = read_all(errfile)
        errfile.close()
        checks.begin("cancel")
        checks.expect(stderr_text == "", f"schlub mcp wrote to stderr ({len(stderr_text)} chars): {stderr_text[:200]!r}")
        summary["stderrBytes"] = len(stderr_text.encode())


async def loss_session(schlub_bin: str, allowed: str, checks: Checks, summary: dict[str, Any], folder: str) -> None:
    """The ``loss`` check: the controller is killed with SIGKILL while a schlub_wait is in flight.

    The in-flight call must fail with a connection error within LOSS_SETTLE_S (not succeed, not
    hang), a later call must fail as closed, and the exact error shapes are recorded. Only the
    controller is killed. Its browser and helpers are left for ``schlub cleanup`` to reclaim (the
    ``cleanup`` check), so this check does not clean up after itself.
    """
    checks.begin("loss")
    loss: dict[str, Any] = {}
    summary["loss"] = loss
    errfile = tempfile.TemporaryFile("w+")
    pid: int | None = None
    try:
        params = StdioServerParameters(
            command=schlub_bin, args=["mcp", "--allow-origin", allowed], env={"TMPDIR": folder}
        )
        async with Client(
            stdio_client(params, errlog=errfile), client_info=_client_info(), read_timeout_seconds=60
        ) as client:
            nav = outcome_of(
                await client.call_tool("schlub_navigate", {"kind": "go", "url": f"{allowed}/form?v=default"})
            )
            checks.expect(nav.get("ok") is True, f"schlub_navigate did not return ok before the kill: {nav}")

            # The owner record must name this child, and a browser must be running, so the kill is a
            # real loss of a live session rather than of an idle controller.
            owner = owner_in(folder)
            pid = owner["controller"] if owner else None
            loss["controllerPid"] = pid
            loss["owner"] = {"controller": owner["controller"], "browser": owner["browser"]} if owner else None
            checks.expect(owner is not None and pid is not None, "owner record does not name the spawned schlub pid")
            checks.expect(
                owner is not None and owner["browser"] is not None and pid_alive(owner["browser"]),
                "no browser was running before the kill",
            )
            checks.expect(pid is not None and parent_pid(pid) == os.getpid(), "the killed controller is not a child of this client")

            # Start a wait that cannot finish; it is the in-flight call the kill must fail.
            inflight: dict[str, Any] = {"settled": None}
            settled_evt = anyio.Event()

            async def wait_call() -> None:
                try:
                    await client.call_tool(
                        "schlub_wait",
                        {
                            "until": {"kind": "visible", "target": {"role": "heading", "name": "Never shown"}},
                            "timeoutMs": 5000,
                            "id": LOSS_REQUEST_ID,
                        },
                    )
                    inflight["settled"] = "resolved"
                except Exception as exc:  # a failure is an outcome to record, not a crash
                    inflight["settled"] = "rejected"
                    inflight["error"] = exc
                inflight["settledAt"] = time.perf_counter()
                settled_evt.set()

            async with anyio.create_task_group() as tg:
                tg.start_soon(wait_call)
                # Do not kill until the server reports the wait as pending, so the kill lands mid-request.
                last_state: str | None = None
                pending_deadline = time.perf_counter() + LOSS_PENDING_S
                while last_state not in ("pending", "done") and time.perf_counter() < pending_deadline:
                    status = outcome_of(
                        await client.call_tool("schlub_request", {"kind": "status", "requestId": LOSS_REQUEST_ID})
                    )
                    last_state = (status.get("data") or {}).get("state")
                    if last_state != "pending":
                        await anyio.sleep(0.05)
                loss["inFlight"] = {"requestId": LOSS_REQUEST_ID, "stateBeforeKill": last_state}
                checks.expect(
                    last_state == "pending",
                    f"schlub_wait was not pending on the server before the kill (last state {last_state!r})",
                )

                killed_at = time.perf_counter()
                if pid is not None:
                    os.kill(pid, signal.SIGKILL)
                with anyio.move_on_after(LOSS_SETTLE_S) as scope:
                    await settled_evt.wait()
                if scope.cancelled_caught:
                    inflight["settled"] = "hang"
                    tg.cancel_scope.cancel()

            settled_ms = round((inflight["settledAt"] - killed_at) * 1000, 1) if "settledAt" in inflight else None
            loss["inFlight"].update(
                {
                    "settled": inflight["settled"],
                    "settleMs": settled_ms,
                    "error": error_shape(inflight.get("error")),
                }
            )
            checks.expect(
                inflight["settled"] == "rejected",
                f"the in-flight schlub_wait after the kill was {inflight['settled']}, expected a connection error",
            )
            checks.expect(
                inflight["settled"] != "rejected" or is_connection_error(inflight.get("error")),
                f"the in-flight schlub_wait failed, but not with a connection error: {error_shape(inflight.get('error'))}",
            )

            # A call made after the loss must fail as closed, not succeed and not hang.
            later: dict[str, Any] = {"tool": "schlub_describe"}
            later_exc: BaseException | None = None
            try:
                with anyio.fail_after(LOSS_SETTLE_S):
                    await client.call_tool("schlub_describe", {})
                later["settled"] = "resolved"
            except TimeoutError as exc:
                later["settled"] = "hang"
                later_exc = exc
            except Exception as exc:
                later["settled"] = "rejected"
                later["error"] = error_shape(exc)
                later_exc = exc
            later["settleMs"] = ms_since(killed_at)
            loss["laterCall"] = later
            checks.expect(later["settled"] == "rejected", f"a call after the kill was {later['settled']}, expected it to fail as closed")
            checks.expect(
                later["settled"] != "rejected" or is_connection_error(later_exc),
                f"a call after the kill failed, but not as closed: {error_shape(later_exc)}",
            )

            gone = await poll_until(EXIT_BOUND_S, lambda: pid is None or not pid_alive(pid))
            loss["controllerGoneMs"] = ms_since(killed_at) if gone else None
            checks.expect(gone, f"the killed controller {pid} is still running {EXIT_BOUND_S:g} s later")
            # What the kill left for `schlub cleanup`: the data root, and any process still naming the folder.
            loss["leftAfterKill"] = {"roots": roots_in(folder), "processesNamingFolder": len(pids_naming(folder))}
            checks.expect(
                len(loss["leftAfterKill"]["roots"]) == 1,
                f"expected one data root left by the kill, found {loss['leftAfterKill']['roots']}",
            )
            # How long the browser processes that the kill orphaned keep naming the folder. Measured only;
            # no cleanup happens here, so `schlub cleanup` (the cleanup check) sees whatever still runs.
            loss["orphanTimeline"] = []
            for at_ms in (0, 50, 100, 200, 500):
                await anyio.sleep(max(0.0, killed_at + at_ms / 1000 - time.perf_counter()))
                loss["orphanTimeline"].append({"atMs": at_ms, "processesNamingFolder": len(pids_naming(folder))})
    finally:
        # Nothing may be left running on a failed path: kill the controller if the check did not.
        if pid is not None and pid_alive(pid):
            os.kill(pid, signal.SIGKILL)
        stderr_text = read_all(errfile)
        errfile.close()
        loss["stderrBytes"] = len(stderr_text.encode())
        checks.expect(stderr_text == "", f"schlub mcp wrote to stderr during the loss run ({loss['stderrBytes']} bytes)")


async def cleanup_session(
    schlub_bin: str,
    allowed: str,
    checks: Checks,
    summary: dict[str, Any],
    loss_folder: str,
    folders: list[str],
) -> None:
    """The ``cleanup`` check, in two parts.

    First a normal close: the process must exit, and the folder must end with no data root and no
    process naming it, within EXIT_BOUND_S. Second, ``schlub cleanup`` run on the folder left by the
    ``loss`` check must reclaim it: it must print ``removed``, and no root or process may remain.
    """
    checks.begin("cleanup")
    cleanup: dict[str, Any] = {"close": None, "postLoss": None}
    summary["cleanup"] = cleanup
    folder = private_folder()
    folders.append(folder)
    errfile = tempfile.TemporaryFile("w+")
    try:
        params = StdioServerParameters(
            command=schlub_bin, args=["mcp", "--allow-origin", allowed], env={"TMPDIR": folder}
        )
        async with Client(
            stdio_client(params, errlog=errfile), client_info=_client_info(), read_timeout_seconds=60
        ) as client:
            nav = outcome_of(
                await client.call_tool("schlub_navigate", {"kind": "go", "url": f"{allowed}/form?v=default"})
            )
            checks.expect(nav.get("ok") is True, f"schlub_navigate did not return ok before close: {nav}")
            owner = owner_in(folder)
            pid = owner["controller"] if owner else None
            procs_before = len(pids_naming(folder))
            cleanup["close"] = {
                "controllerPid": pid,
                "browserPid": owner["browser"] if owner else None,
                "processesNamingFolderBeforeClose": procs_before,
            }
            checks.expect(owner is not None and pid is not None, "owner record does not name the spawned schlub pid")
            # The check proves nothing unless a browser is running for the folder before the close.
            checks.expect(procs_before > 0, "no process named the folder before the close, so the check would prove nothing")
            closed_at = time.perf_counter()
        # Leaving the block closed the client the SDK's normal way (stdin ends, the controller exits).
        last: dict[str, Any] = {}

        def clean() -> bool:
            last.update(
                exited=pid is None or not pid_alive(pid),
                rootsLeft=roots_in(folder),
                processesLeft=pids_naming(folder),
            )
            return last["exited"] and not last["rootsLeft"] and not last["processesLeft"]

        remaining = max(0.0, closed_at + EXIT_BOUND_S - time.perf_counter())
        ok = await poll_until(remaining, clean)
        cleanup["close"]["final"] = dict(last)
        cleanup["close"]["cleanMs"] = ms_since(closed_at) if ok else None
        checks.expect(last.get("exited") is True, f"schlub process {pid} still running {EXIT_BOUND_S:g} s after close")
        checks.expect(not last.get("rootsLeft"), f"data root(s) left in the folder after close: {last.get('rootsLeft')}")
        checks.expect(
            not last.get("processesLeft"),
            f"process(es) still name the folder {EXIT_BOUND_S:g} s after close: {last.get('processesLeft')}",
        )
    finally:
        stderr_text = read_all(errfile)
        errfile.close()
        if cleanup["close"] is not None:
            cleanup["close"]["stderrBytes"] = len(stderr_text.encode())
        checks.expect(stderr_text == "", f"schlub mcp wrote to stderr during the cleanup run ({len(stderr_text.encode())} bytes)")

    # After the loss: schlub cleanup, run with TMPDIR on the loss folder, reclaims the leftovers.
    run = subprocess.run(
        [schlub_bin, "cleanup"],
        env={**os.environ, "TMPDIR": loss_folder},
        capture_output=True,
        text=True,
        timeout=30,
    )
    cleanup["postLoss"] = {
        "folder": loss_folder,
        "exitCode": run.returncode,
        "stdout": run.stdout.strip().split("\n"),
        "stderrBytes": len(run.stderr.encode()),
        "rootsLeft": roots_in(loss_folder),
        "processesLeft": pids_naming(loss_folder),
    }
    checks.expect(run.returncode == 0, f"schlub cleanup exited {run.returncode}, expected 0")
    checks.expect(
        any(line.startswith("removed ") for line in run.stdout.splitlines()),
        f"schlub cleanup did not print \"removed\": {run.stdout[:300]!r}",
    )
    checks.expect(not roots_in(loss_folder), f"data root(s) left after schlub cleanup: {roots_in(loss_folder)}")
    checks.expect(
        not pids_naming(loss_folder),
        f"process(es) still name the loss folder after schlub cleanup: {pids_naming(loss_folder)}",
    )


async def run_section(checks: Checks, name: str, coro: Any) -> None:
    """Run one check as a section: a raised error is recorded as that check's failure, not a crash."""
    checks.begin(name)
    try:
        await coro
    except Exception as exc:
        checks.expect(False, f"threw {type(exc).__name__}: {exc}")


async def _run(
    schlub_bin: str, allowed: str, admin: str, checks: Checks, summary: dict[str, Any], folders: list[str]
) -> None:
    # Bound the whole run so a hung server fails the run instead of blocking it forever.
    with anyio.fail_after(RUN_TIMEOUT_S):
        await run_session(schlub_bin, allowed, admin, checks, summary)
        loss_folder = private_folder()
        folders.append(loss_folder)
        await run_section(checks, "loss", loss_session(schlub_bin, allowed, checks, summary, loss_folder))
        await run_section(
            checks,
            "cleanup",
            cleanup_session(schlub_bin, allowed, checks, summary, loss_folder, folders),
        )


def main(argv: list[str]) -> int:
    if len(argv) > 3:
        print("usage: client.py [SCHLUB_BIN] [FIXTURE_BIN]", file=sys.stderr)
        return 2
    schlub_bin = Path(argv[1]).resolve() if len(argv) > 1 else DEFAULT_SCHLUB
    fixture_bin = Path(argv[2]).resolve() if len(argv) > 2 else DEFAULT_FIXTURE

    checks = Checks()
    summary: dict[str, Any] = {
        "check": "mcp-client",
        "language": "python",
        "sdk": {"name": "mcp", "version": metadata.version("mcp")},
        "binaries": {"schlub": str(schlub_bin), "fixture": str(fixture_bin)},
    }
    started = time.perf_counter()
    fixture: subprocess.Popen[str] | None = None
    error: str | None = None
    folders: list[str] = []  # private TMPDIR folders this run made; all are disposed in `finally`

    with tempfile.TemporaryFile("w+") as fixture_err:
        try:
            for label, path in (("schlub", schlub_bin), ("schlub-fixture", fixture_bin)):
                if not path.is_file():
                    raise FileNotFoundError(f"{label} binary not found at {path}")
            fixture, info = start_fixture(str(fixture_bin), fixture_err)
            allowed, admin = info["allowed"], info["admin"]
            anyio.run(_run, str(schlub_bin), allowed, admin, checks, summary, folders)
        except Exception as exc:  # report every failure in the summary; never hide it
            error = f"{type(exc).__name__}: {exc}"
            traceback.print_exc(file=sys.stderr)
            checks.failures.append(error)
        finally:
            for folder in folders:
                dispose_folder(folder)
            if fixture is not None:
                summary["fixtureExit"] = stop_fixture(fixture)
            fixture_err.seek(0)
            summary["fixtureStderrBytes"] = len(fixture_err.read().encode())

    summary["timingsMs"] = {"total": ms_since(started)}
    # Every named check must have run; a check that never started is a failure, not a pass.
    for name in ("discovery", "task", "cancel", "loss", "cleanup"):
        if name not in checks.results:
            checks.failures.append(f"{name}: did not run")
    summary["checks"] = checks.results
    summary["pass"] = not checks.failures
    summary["failures"] = checks.failures
    if error is not None:
        summary["error"] = error
    print(json.dumps(summary, sort_keys=True))
    return 0 if summary["pass"] else 1


if __name__ == "__main__":
    sys.exit(main(sys.argv))

#!/usr/bin/env python3
"""Independent MCP client check for Schlub, using the official Python SDK (``mcp``).

Run from the repository root (see README.md in this directory):

    uv run --project reference/mcp-clients/python reference/mcp-clients/python/client.py \
        [SCHLUB_BIN] [FIXTURE_BIN]

Each run starts one ``schlub-fixture`` (the sites under test, whose admin origin is never
given to the browser) and one ``schlub mcp`` server over stdio, then checks in order:

1. Discovery. The SDK negotiates a protocol version. Its default ``mode="auto"`` probes
   ``server/discover`` first, so Schlub's 2026-07-28 path is expected. The tool list must be
   exactly the ten ``schlub_*`` tools, each with an object ``inputSchema``, and
   ``schlub_describe`` must succeed.
2. Task. ``schlub_batch`` opens the allowed form, fills City with "Lisbon", clicks Save, waits
   for the "Saved" heading and reads the page. The outcome must be ``ok`` with effect
   ``verified`` and show "City saved: Lisbon". The fixture's own ledger, read over its admin
   origin, must also record the save.
3. Cancellation. ``schlub_wait`` on a heading that never appears is abandoned by the client
   after 0.5 s. The SDK sends ``notifications/cancelled``, and the server then finishes the
   request with a ``cancelled`` receipt and effect ``none``. The first status read may still
   say ``pending``, which docs/interface.md allows, so this check polls until ``done`` within a
   bound and records what it saw first.

Stdout carries exactly one JSON summary line. Diagnostics go to stderr. The exit status is 0
only if every assertion passed.
"""

from __future__ import annotations

import json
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
from mcp import Client, StdioServerParameters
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
FIXTURE_TIMEOUT_S = 10
RUN_TIMEOUT_S = 120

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


class Checks:
    """Collects every failed assertion so one run reports all of its problems."""

    def __init__(self) -> None:
        self.failures: list[str] = []

    def expect(self, condition: bool, message: str) -> bool:
        if not condition:
            self.failures.append(message)
        return condition


async def run_session(schlub_bin: str, allowed: str, admin: str, errfile: IO[str], checks: Checks) -> dict[str, Any]:
    """One ``schlub mcp`` process: discovery, the task, then cancellation."""
    params = StdioServerParameters(command=schlub_bin, args=["mcp", "--allow-origin", allowed])
    summary: dict[str, Any] = {}
    client_info = Implementation(name="mcp-conformance-check-python", version="1.0.0")

    async with Client(
        stdio_client(params, errlog=errfile), client_info=client_info, read_timeout_seconds=60
    ) as client:
        summary["protocolVersion"] = client.protocol_version
        summary["negotiation"] = "mode=auto: server/discover probe (SDK default)"
        info = client.server_info
        summary["server"] = {"name": info.name if info else None, "version": info.version if info else None}

        # 1. Discovery.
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
    # The session is closed here, so the server has exited and everything on its stderr is in.
    return summary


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
    stderr_text = ""
    error: str | None = None

    with tempfile.TemporaryFile("w+") as errfile, tempfile.TemporaryFile("w+") as fixture_err:
        try:
            for label, path in (("schlub", schlub_bin), ("schlub-fixture", fixture_bin)):
                if not path.is_file():
                    raise FileNotFoundError(f"{label} binary not found at {path}")
            fixture, info = start_fixture(str(fixture_bin), fixture_err)
            allowed, admin = info["allowed"], info["admin"]
            summary.update(anyio.run(_run, str(schlub_bin), allowed, admin, errfile, checks))
        except Exception as exc:  # report every failure in the summary; never hide it
            error = f"{type(exc).__name__}: {exc}"
            traceback.print_exc(file=sys.stderr)
            checks.failures.append(error)
        finally:
            if fixture is not None:
                summary["fixtureExit"] = stop_fixture(fixture)
            fixture_err.seek(0)
            summary["fixtureStderrBytes"] = len(fixture_err.read().encode())
            errfile.seek(0)
            stderr_text = errfile.read()

    if stderr_text:
        checks.failures.append(f"schlub mcp wrote to stderr ({len(stderr_text)} chars): {stderr_text[:200]!r}")
    summary["stderrBytes"] = len(stderr_text.encode())
    summary["timingsMs"] = {"total": ms_since(started)}
    summary["pass"] = not checks.failures
    summary["failures"] = checks.failures
    if error is not None:
        summary["error"] = error
    print(json.dumps(summary, sort_keys=True))
    return 0 if summary["pass"] else 1


async def _run(schlub_bin: str, allowed: str, admin: str, errfile: IO[str], checks: Checks) -> dict[str, Any]:
    # Bound the whole session so a hung server fails the run instead of blocking it forever.
    with anyio.fail_after(RUN_TIMEOUT_S):
        return await run_session(schlub_bin, allowed, admin, errfile, checks)


if __name__ == "__main__":
    sys.exit(main(sys.argv))

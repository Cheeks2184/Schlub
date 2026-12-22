# Build and run guide (S1)

S1 ships a single command: `schlub run --json`. It reads one bounded job on stdin, runs it in a fresh, sandboxed, disposable Chromium, prints one JSON result on stdout and cleans up. There is no daemon, MCP server or persistent profile yet. Use it only with sites and data you control.

## Requirements

| Need | Tested | Notes |
| --- | --- | --- |
| Linux x86-64 | Ubuntu 24.04.5, kernel 7.0 | Other distributions are untested. |
| Chrome or Chromium 132 or newer | Google Chrome 159.0.8154.112 at `/opt/google/chrome/chrome` | Found automatically at `/opt/google/chrome/chrome`, `/opt/google/chrome-beta/chrome`, `/usr/lib/chromium/chromium` or `/usr/lib*/chromium-browser/chromium-browser`. Otherwise pass `--engine PATH`. Snap and distribution wrapper scripts are not used. |
| A working Chromium sandbox | setuid `chrome-sandbox` from the Google Chrome package | Schlub refuses to run without one (`sandbox_unavailable`). Ubuntu 24.04 restricts unprivileged user namespaces through AppArmor. The Google Chrome package ships a profile that allows them, but downloaded builds such as Chrome for Testing do not, so they fail here. Never work around this with `--no-sandbox`. Schlub has no such option. |
| Rust 1.95.0 | via rustup | Pinned in `rust-toolchain.toml`. rustup installs it on first use. |
| A short `TMPDIR` | `/tmp` | At most 48 bytes, because Chrome's local socket paths are limited. A longer path is refused before launch, with a message saying so. |

## Build

```sh
cargo build --release --locked -p schlub      # target/release/schlub (about 1.4 MB)
```

Build the controller with `-p schlub`. A workspace build also compiles the test fixture, and Cargo then merges the fixture's extra `tokio` features into the controller binary.

## Run the fixture task

The test fixture is a tiny local site with two origins. The allowed one has a "City" form. The denied one exists so tests can prove nothing reaches it. Start it in one terminal. It prints its origins and runs until its stdin closes.

```sh
cargo build --release --locked -p schlub-fixture
target/release/schlub-fixture
# {"admin":"http://127.0.0.1:36579","allowed":"http://127.0.0.1:46109","denied":"http://127.0.0.1:42945"}
```

In another terminal, use the printed `allowed` origin:

```sh
ORIGIN=http://127.0.0.1:46109
cat > job.json <<EOF
{"v": 1, "id": "fixture1", "op": "batch",
 "args": {"return": "last", "steps": [
  {"op": "navigate", "args": {"kind": "go", "url": "$ORIGIN/form"}},
  {"op": "act", "args": {"kind": "fill", "target": {"label": "City"}, "text": "Leeds"}},
  {"op": "act", "args": {"kind": "click", "target": {"role": "button", "name": "Save"},
                         "expect": {"kind": "visible", "target": {"role": "heading", "name": "Saved"}}}},
  {"op": "observe", "args": {"view": "text", "maxBytes": 1024}}]}}
EOF
target/release/schlub run --json --allow-origin "$ORIGIN" < job.json
```

Result (one line, reformatted here, step records abbreviated):

```json
{"v": 1, "id": "fixture1", "ok": true, "effect": "verified", "elapsedMs": 758,
 "data": {
   "steps": [
     {"index": 0, "op": "navigate", "ok": true, "effect": "verified", "elapsedMs": 47, "evidence": {"kind": "documentReady"}},
     {"index": 1, "op": "act", "ok": true, "effect": "verified", "elapsedMs": 12,
      "target": {"ref": "e1", "role": "textbox", "name": "City", "source": "untrusted_page"},
      "evidence": {"kind": "value", "matches": true}},
     {"index": 2, "op": "act", "ok": true, "effect": "verified", "elapsedMs": 483,
      "target": {"ref": "e2", "role": "button", "name": "Save", "source": "untrusted_page"},
      "evidence": {"kind": "visible", "before": false, "after": true}},
     {"index": 3, "op": "observe", "ok": true, "effect": "none", "elapsedMs": 0}],
   "last": {"view": "text", "source": "untrusted_page", "url": "http://127.0.0.1:46109/form",
            "text": "Delivery details\nCity  Save\nSaved\n\nCity saved: Leeds", "truncated": false}},
 "timings": {"launchMs": 122, "stepsMs": 536, "closeMs": 99},
 "cleanup": {"graceful": true, "killed": 0, "remaining": 0, "dataRemoved": true}}
```

`GET <admin>/state` shows the fixture's server-side ledger (`"writes": ["Leeds"]`). `POST <admin>/reset` clears it. The [S1 subset](interface.md#s1-implemented-subset) lists every supported field.

## Exit status

| Code | Meaning |
| --- | --- |
| 0 | `ok: true` |
| 1 | Other failure, including refused targets (`not_found`, `ambiguous`, `stale_ref`, `not_actionable`) and `internal` |
| 2 | Invalid or unsupported request (no browser was started) |
| 3 | Policy refusal (`denied`) or a person is required (`human_required`) |
| 4 | Engine or session problem (`engine_missing`, `sandbox_unavailable`, `engine_incompatible`, `navigation_failed`, `session_lost` before anything was sent) |
| 5 | Deadline, cancellation or an uncertain effect. **Do not retry blindly**: check the site first. |

Always read `effect` before deciding what to do next. `unknown` means an action may have taken effect.

## What it touches on the host

- **A private data root.** It is a fresh `schlub-XXXXXX` directory in `$TMPDIR`, mode 0700, holding the profile, `HOME`, XDG directories and temporary files. It is removed at the end of every job. `cleanup.dataRemoved` reports whether that worked.
- **A shared font cache.** It lives in `$XDG_CACHE_HOME/schlub/fontconfig`, or `~/.cache/schlub/fontconfig`, and holds metadata about installed fonts only. It saves about 230 ms per launch. Deleting it is safe; the next launch rebuilds it.
- **Nothing else.** The browser gets no display, session bus, proxy or credentials. It writes nothing to your real Chrome profile and never opens a debugging port.

SIGINT, SIGTERM and SIGHUP cancel the job. The result is still printed, and the browser is still cleaned up. If the controller is killed with SIGKILL, the browser dies with it through a parent-death signal. The data root may then remain in `$TMPDIR`.

## Checks

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked          # needs a supported Chrome; about 10 s
```

Browser tests fail with `engine_missing` when no supported browser is installed. They are never skipped. Set `SCHLUB_TEST_ENGINE=/path/to/chrome` to test a specific binary.

## The S1 gate

```sh
scripts/s1-gate.sh       # about 2.5 minutes; writes evidence/s1/gate.json and runs.jsonl
```

The script builds the controller alone, then creates a loopback-only network namespace with a header-only packet capture on `lo`. It runs 5 warmups, 30 graded fresh runs, 14 negative and off-origin cases, the Playwright reference and the workspace tests there. Finally it checks that every captured packet was fixture traffic. It needs passwordless `sudo` for `unshare`, `ip` and `tcpdump` only. Without that it stops and reports the gate as blocked. The controller, Chrome and the grader all run as you.

Options are set through the environment: `RUNS`, `WARMUPS`, `OUT`, `REFERENCE=0` and `TESTS=0`. The Playwright reference is optional. Install it once with network access, as described in [reference/playwright](../reference/playwright/README.md).

## Troubleshooting

| Result | Cause and fix |
| --- | --- |
| `engine_missing` | No supported browser was found. Install Google Chrome or Chromium, or pass `--engine`. |
| `sandbox_unavailable` | The browser could not start its sandbox. Use a distribution or Google Chrome package. Downloaded test builds fail on AppArmor-restricted Ubuntu. |
| `engine_incompatible` | The browser is older than 132. |
| `internal` with "temporary directory path is too long" | Set `TMPDIR` to a shorter directory, such as `/tmp`. |
| `denied` | The URL, a redirect or the final page was outside the `--allow-origin` grants. |
| `navigation_failed` | The site could not be reached. The message includes the Chromium network error name. |

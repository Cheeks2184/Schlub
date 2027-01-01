# Build, install and run guide (S5)

Schlub drives a fresh, sandboxed, disposable Chromium on behalf of a software agent. Every interface speaks the same versioned contract ([interface](interface.md#s3-implemented-subset)). For how an agent should use it, read the [agent guide](agent-guide.md).

| Command | What it is for |
| --- | --- |
| `schlub run --json` | One request on stdin, one JSON result on stdout, a fresh browser each time. For shell scripts and agents with a shell. |
| `schlub stdio` | A persistent subprocess: JSON-RPC 2.0, one message per line, method `schlub.call`. One browser session for the life of the process. For programs in any language. |
| `schlub mcp` | The same operations as MCP tools over stdio, for agent hosts such as Claude Code, Codex and T3 Code. |
| Rust `schlub::client` | An async client over `schlub stdio` ([example](../examples/s1_task.rs)). |
| `schlub doctor` | Checks this computer and the browser, and says exactly how to fix problems. |
| `schlub cleanup` | Removes what a killed Schlub left behind, and nothing else ([below](#after-a-forced-kill)). |
| `schlub schema` | Prints the request or result schema, the MCP tool list, or one operation's details. |

There is no daemon, network listener, account or telemetry. Nothing is downloaded or updated at run time. Use Schlub only with sites and data you control.

## Install on a clean host

**From a release tarball.** `scripts/package.sh` builds `schlub-VERSION-x86_64-linux.tar.gz` with the binary, an install guide and copyable examples; install the browser (step 1 below), unpack the tarball, and follow its `INSTALL.md` ([source](../packaging/INSTALL.md)). No Rust toolchain is needed. The steps below build from source.


The steps below were tested on Ubuntu 24.04 x86-64, on a desktop install and in a fresh `ubuntu:24.04` container. On a minimal system, first install the basic tools as root:

```sh
apt-get update && apt-get install -y curl gnupg ca-certificates sudo
```

1. **A browser.** Install Google Chrome from Google's signed repository (stable, or beta, dev or canary for testing upcoming releases):

   ```sh
   curl -fsSL https://dl.google.com/linux/linux_signing_key.pub | sudo gpg --dearmor -o /usr/share/keyrings/google-chrome.gpg
   echo "deb [arch=amd64 signed-by=/usr/share/keyrings/google-chrome.gpg] https://dl.google.com/linux/chrome/deb/ stable main" \
     | sudo tee /etc/apt/sources.list.d/google-chrome.list
   sudo apt-get update && sudo apt-get install -y google-chrome-stable
   ```

   Schlub recognizes distribution Chromium packages in [known locations](#choosing-a-browser). The [lab](compatibility.md#coverage) has not verified those packages. Snap packages and wrapper scripts are not used.
2. **Rust**, through [rustup](https://rustup.rs), and a C linker. The repository pins 1.95.0 in `rust-toolchain.toml`, and rustup installs it on first use.

   ```sh
   sudo apt-get install -y build-essential
   curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal
   . ~/.cargo/env
   ```
3. **Build and install** the controller. It is a single binary of about 2 MB.

   ```sh
   cargo build --release --locked -p schlub
   mkdir -p ~/.local/bin
   install -m 0755 target/release/schlub ~/.local/bin/schlub     # or /usr/local/bin with sudo
   ```

   Ubuntu adds `~/.local/bin` to `PATH` at login only if it already exists, so after creating it, log in again or run `. ~/.profile`.

   Build with `-p schlub`. A workspace build also compiles the test fixture, and Cargo would then merge the fixture's extra `tokio` features into the controller.
4. **Check** the result:

   ```sh
   schlub doctor
   ```

   Doctor starts the browser once on a blank page, with every site blocked, then removes it. It reports the platform, the sandbox, the temporary directory, the installed browsers and their compatibility, and the result of every capability check. Exit status is 0 if Schlub can run (possibly with warnings) and 4 if it cannot. Add `--json` for machine-readable output and `--no-launch` to skip starting the browser. `--no-launch` checks the installation only; it says "the browser was not started" and does not prove the sandbox works. In a container, see [containers](#containers).

**Uninstall.** Run `schlub cleanup` once, in case a killed session left anything behind, then delete the binary and, if you like, the font cache in `~/.cache/schlub`. Normal shutdown removes the disposable profile.

## Choosing a browser

Schlub detects installed browsers and their versions automatically. It checks them against its built-in [compatibility manifest](compatibility.md). Selection order:

1. `--engine BROWSER` on the command line;
2. the `SCHLUB_ENGINE` environment variable;
3. the first installed of `chrome`, `chrome-beta`, `chromium`, `chromium-browser`.

`BROWSER` is an installation ID or a path to the browser binary. A value containing `/` is a path; anything else must be a known ID.

| ID | Location | Channel |
| --- | --- | --- |
| `chrome` | `/opt/google/chrome/chrome` | stable |
| `chrome-beta` | `/opt/google/chrome-beta/chrome` | beta |
| `chrome-dev` | `/opt/google/chrome-unstable/chrome` | dev |
| `chrome-canary` | `/opt/google/chrome-canary/chrome` | canary |
| `chromium` | `/usr/lib/chromium/chromium` | distribution |
| `chromium-browser` | `/usr/lib*/chromium-browser/chromium-browser` | distribution |

Dev and canary builds are never picked by default. Schlub never searches `$PATH`, never switches browsers on its own, and never downloads, updates or downgrades one. When it refuses a browser it names compatible installed alternatives, and you choose.

What happens with each build:

- **Tested** or **supported** build: it runs.
- **Newer, unverified** build: it runs only after lightweight capability checks pass, and every session's first result carries an `engine_unverified` warning.
- **Too old**, **known incompatible**, or **failing a required check**: it is refused with `engine_incompatible`. The result's `error.detail.compatibility` says why and what to do: update the browser, update Schlub, or select another browser.

The [compatibility page](compatibility.md) has the policy and the tested versions.

## Run one request (CLI)

The test fixture is a tiny local site with an allowed and a denied origin. Start it in one terminal, from the repository. It picks free ports, prints its origins and runs until its stdin closes.

```sh
cargo build --release --locked -p schlub-fixture
target/release/schlub-fixture
# {"admin":"http://127.0.0.1:36579","allowed":"http://127.0.0.1:46109","denied":"http://127.0.0.1:42945"}
```

In another terminal, set `ORIGIN` to the `allowed` address it printed (the port differs on every start):

```sh
ORIGIN=http://127.0.0.1:46109     # use the port your fixture printed
cat > job.json <<EOF
{"v": 1, "id": "fixture1", "op": "batch",
 "args": {"return": "last", "steps": [
  {"op": "navigate", "args": {"kind": "go", "url": "$ORIGIN/form"}},
  {"op": "act", "args": {"kind": "fill", "target": {"label": "City"}, "text": "Leeds"}},
  {"op": "act", "args": {"kind": "click", "target": {"role": "button", "name": "Save"},
                         "expect": {"kind": "visible", "target": {"role": "heading", "name": "Saved"}}}},
  {"op": "observe", "args": {"view": "text", "maxBytes": 1024}}]}}
EOF
schlub run --json --allow-origin "$ORIGIN" < job.json
```

The result is one line, shown reformatted here with the step records abbreviated:

```json
{"v": 1, "id": "fixture1", "ok": true, "session": "s1", "tab": "t1", "seq": 1, "effect": "verified", "elapsedMs": 758,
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

`cleanup.killed` counts browser helper processes that were still exiting when cleanup ran; on a slower machine it is often above zero even when `graceful` is true. `remaining` and `dataRemoved` are what show a clean finish.

`GET <admin>/state` shows the fixture's server-side ledger (`"writes": ["Leeds"]`). `POST <admin>/reset` clears it.

## Keep a session open (stdio)

`schlub stdio` keeps one browser session for as long as its stdin stays open, so an agent can observe, act and check across several calls. Write one JSON-RPC request per line, and read one response per line. Responses can arrive in any order; match them by `id`.

```sh
cat > requests.jsonl <<EOF
{"jsonrpc":"2.0","id":1,"method":"schlub.call","params":{"v":1,"id":"open","op":"navigate","args":{"kind":"go","url":"$ORIGIN/form"}}}
{"jsonrpc":"2.0","id":2,"method":"schlub.call","params":{"v":1,"id":"look","op":"observe","args":{"view":"semantic"}}}
EOF
schlub stdio --allow-origin "$ORIGIN" < requests.jsonl
```

With a file, the session ends when the file ends, after both requests finish. An agent or program instead keeps stdin open and writes requests as it goes; typing them into `schlub stdio --allow-origin "$ORIGIN"` works too.

Key behaviour:

- **Sessions.** The first page operation opens the session. Closing stdin ends it: requests already sent finish first, each within its own deadline, and then the browser is removed. A termination signal cancels work in progress instead.
- **Repeated IDs.** A repeated `id` with the identical request returns the recorded result, with a `replayed` warning, without touching the page again. Reusing an `id` for a different request is `id_conflict`.
- **Cancellation.** `{"op":"request","args":{"kind":"cancel","requestId":"…"}}` cancels a running request.
- **Status.** `{"op":"request","args":{"kind":"status","requestId":"…"}}` reports what happened to a request.

## Connect an agent host (MCP)

`schlub mcp` serves twelve tools: `schlub_navigate`, `schlub_observe`, `schlub_act`, `schlub_wait`, `schlub_batch`, `schlub_extract`, `schlub_events`, `schlub_session`, `schlub_request`, `schlub_describe`, `schlub_tab` and `schlub_dialog`. With [file grants](file-grants.md) it also lists `schlub_file`. It supports MCP protocol 2026-07-28, plus 2025-11-25, 2025-06-18, 2025-03-26 and 2024-11-05 through `initialize`.

Each Schlub subprocess owns its own disposable session. Use an absolute path to the binary. The operator chooses the origins; an agent cannot widen them.

**Claude Code** (tested: 2.1.353):

```sh
claude mcp add --scope user schlub -- /home/you/.local/bin/schlub mcp --allow-origin http://127.0.0.1:8400
```

Keep the server in user scope, not in a shared project file. The 64 KiB result ceiling measures bytes. A host token limit can still truncate output. Request a narrower view if needed.

**Codex** (tested: 0.179.0), in `~/.codex/config.toml`:

```toml
[mcp_servers.schlub]
command = "/home/you/.local/bin/schlub"
args = ["mcp", "--allow-origin", "http://127.0.0.1:8400"]
tool_timeout_sec = 90   # a batch may use up to 60 s plus browser start-up
```

**T3 Code**: use **Settings → Tools**, or add the server to `~/.t3/userdata/settings.json`:

```json
{"mcpServers": {"schlub": {"command": "/home/you/.local/bin/schlub",
                           "args": ["mcp", "--allow-origin", "http://127.0.0.1:8400"]}}}
```

**OpenClaw** (unverified). In [MCP settings](https://docs.openclaw.ai/tools/mcp) choose Stdio. Use the absolute Schlub executable on the agent host with arguments `mcp`, `--allow-origin`, `http://127.0.0.1:8400` for the fixture. Check discovery, run the fixture and check cancellation before relying on this route. Host reset can end the session.

**Other MCP clients.** Give the client the command and argument array above. `schlub schema mcp-tools` prints the exact tool definitions. Each result comes once, as JSON text in `content`. If your client reads only `structuredContent`, add `--experiment no-single-copy` to the arguments and Schlub sends both ([details](interface.md#s13-correctness-changes)).

The [compatibility page](compatibility.md#agent-hosts) records which hosts and SDKs were tested, and how.

## Use it from Rust

```rust
use schlub::client::{Call, Client, Target};
let client = Client::builder("/home/you/.local/bin/schlub").allow_origin("http://127.0.0.1:8400").spawn().await?;
client.call(Call::navigate("http://127.0.0.1:8400/form")).await?;
client.call(Call::fill(Target::label("City"), "Leeds")).await?;
let saved = client.call(Call::click(Target::role("button", "Save"))
    .expect_visible(Target::role("heading", "Saved")).with_id("save")).await?;
client.close().await?;
```

`call` returns the typed `Outcome` for every request the controller answered, including failed ones. `Err` means the transport failed; after the request was sent, that is indeterminate, so check `Call::status` if that lifetime is still available. A new process cannot recover the receipt. Reconcile with the site or stop. Dropping a call future cancels the request. The runnable versions are [`examples/s1_task.rs`](../examples/s1_task.rs), and [`examples/client_run.rs`](../examples/client_run.rs), which pipes one request through the client.

## Reading results

Always read `effect` before deciding what to do next:

- `none`: nothing was sent to the page.
- `verified`: there is evidence of the intended change.
- `dispatched`: the input was sent, but the outcome is unproven.
- `partial`: part of a batch was applied.
- `unknown`: the action may have taken effect. Check the site before trying again, and never resend blindly.

`error.next` suggests the next step. `schlub schema result` prints the full result schema.

CLI exit status:

| Code | Meaning |
| --- | --- |
| 0 | `ok: true` |
| 1 | Other failure, including refused targets (`not_found`, `ambiguous`, `stale_ref`, `not_actionable`) and `internal` |
| 2 | Invalid or unsupported request (no browser was started), or a usage error |
| 3 | Policy refusal (`denied`) or a person is required (`human_required`) |
| 4 | Browser or session problem (`engine_missing`, `engine_incompatible`, `sandbox_unavailable`, `navigation_failed`, `session_lost`) |
| 5 | Deadline, cancellation or an uncertain effect. **Do not retry blindly.** |

## What it touches on the host

- **A private data root.** Each session gets a fresh `schlub-XXXXXX` directory in `$TMPDIR` (mode 0700). It holds the profile, `HOME`, the XDG directories and temporary files, and is removed when the session ends. `cleanup.dataRemoved` reports whether that worked.
- **A shared font cache** in `$XDG_CACHE_HOME/schlub/fontconfig` (or `~/.cache/schlub/fontconfig`). It holds metadata about installed fonts only, and saves about 230 ms per launch. It is safe to delete.
- **`<browser> --version`** runs for detection (about 20 ms, no files) in `doctor`, after a failed launch, and once per lifetime for `describe` before a session exists.
- **Files you grant, and nothing else.** With [file grants](file-grants.md) (`--upload`, `--download-dir`), Schlub reads each granted file and writes finished downloads and printed PDFs into the one folder you named, never replacing a file. Downloads wait in `transfers/` inside the data root and are deleted with it. Without grants it reads and writes none of your files.
- **Nothing else.** The browser gets no display, session bus, proxy or credentials. It never touches your real Chrome profile and never opens a debugging port.

SIGINT, SIGTERM and SIGHUP cancel work in progress, still report it, and clean up. So does closing Schlub's input or stopping reading its output. If the controller is killed with SIGKILL, the browser dies with it, but the data root may remain in `$TMPDIR`.

### After a forced kill

Every data root holds a small `owner` file naming the Schlub process that made it. `schlub cleanup --dry-run` lists what a dead Schlub left in `$TMPDIR`; `schlub cleanup` removes it: the root, and any of that browser's processes still running. It touches a root only when the file proves its Schlub is gone, never a running session and never a folder without the file. `schlub doctor` mentions leftovers when it finds any. Run cleanup with the same `TMPDIR` the killed process used. See [lifetime](s5.md#lifetime).

## Sites and access

`--allow-origin` lets tabs open a site. S5 adds two narrower grants: `--allow-frame-origin` for a site shown only inside another page's frame, and `--allow-resource-origin` for a site that only serves scripts, styles, images or data, such as a CDN. Everything else is blocked. To see what a task needed, add `--blocked-report blocked.txt`. When Schlub exits, that file lists every blocked site and the access it would have needed, each line commented out. Remove the `# ` from the lines you accept and relaunch with `--policy blocked.txt`. Nothing is ever allowed because a page asked for it ([origin policy](s5.md#origin-policy)).

## Sites beyond this machine

Sites on this machine (`127.0.0.1`, `localhost`, `[::1]`) need nothing more. For any other site, Schlub requires a *host boundary*: a network namespace, set up by root, whose firewall lets the browser reach only the allowed sites. Schlub checks it before starting and refuses to run without it.

```sh
sudo scripts/boundary.sh up shop --egress https://shop.example.test   # once, as root
sudo scripts/boundary.sh run shop -- schlub mcp --boundary shop --allow-origin https://shop.example.test
sudo scripts/boundary.sh down shop                                    # when finished
```

`run` starts the command as you, inside the boundary. Add `--allow-private` to `up` only for sites on your own network. See [host boundary](s5.md#host-boundary) for what it blocks and its limits.

## Checks

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked          # needs a supported browser; about 20 s
```

Browser tests fail with `engine_missing` when no supported browser is installed. They are never skipped. Set `SCHLUB_TEST_ENGINE` (an ID or a path) to test a specific browser.

S4a's checks are part of the workspace tests: `tests/s4a_recovery.rs` (verification after input, unmet-expectation detail, permanent conditions, closed selects, protected values, lost replies), `tests/s4a_scale.rs` (pages too large to read whole, cutoffs and cursors) and `tests/s4a_experiments.rs` (each [experiment](s4a.md#experiments) off by default and correct when on). Their measurements are ignored tests, run on request on a release build:

```sh
SCALE_SIZES=500,1000,2000,4000,8000,16000,32000 SCALE_REPS=10 \
  cargo test --release --locked --test s4a_scale scale_measurements -- --ignored --nocapture
EXP_REPS=10 cargo test --release --locked --test s4a_experiments experiment_measurements -- --ignored --nocapture
```

Large requests from a page are covered by `tests/large_requests.rs` ([evidence](../evidence/large-requests/README.md)).

S4c's checks are in `tests/s4c_transfers.rs`: ten seeded upload, download and print runs alternating stdio and MCP, graded by the fixture server's own digests and independent page counts (`pdfinfo` when installed), plus naming, folder-swap, failure, expiry and launch-refusal cases ([S4c](s4c.md#tests)).

S4b's checks are in `tests/s4b_lifecycle.rs`: tabs, popups, windows, the foreground switch against the headed order, close and crash, dialogs, history, pickers and permissions, frames, service workers, adapter agreement and the target mutation trials. `SCHLUB_TRIALS` sets the trial count (default 100). Add `--nocapture` to print the exact-order switch count and the trial summary ([S4b](s4b.md)).

After an intended contract change, regenerate the golden transcripts with `SCHLUB_BLESS=1 cargo test --test s2_adapters` and review the diff.

## Gates and compatibility lab

```sh
scripts/s1-gate.sh       # S1: 30 graded CLI runs and 14 negative cases, offline, with packet capture
scripts/s2-gate.sh       # S2: 10 graded runs per interface, golden replay, MCP clients, offline
scripts/s3-gate.sh       # S3: dynamic workflows, 100-seed mutation run, exact deltas, stale bases, offline
scripts/s5-gate.sh       # S5: multi-origin flow through a host boundary, firewall probes, refusals
scripts/s5-install-check.sh  # S5: the release tarball on a fresh container, network off (needs Docker)
scripts/compat-lab.sh    # several Chrome builds side by side; see docs/compatibility.md
```

The gate scripts create a loopback-only network namespace and capture its packets. They need passwordless `sudo` for `unshare`, `ip` and `tcpdump` only, and report the gate as blocked without it. Everything else, including the browser, runs as you. Options are set through the environment (`RUNS`, `OUT`, `TESTS=0`, `CLIENTS=0`, `ENGINE`). The MCP client checks need a one-time install with network access ([reference/mcp-clients](../reference/mcp-clients/)).

### The S1 gate

`scripts/s1-gate.sh` writes `evidence/s1/gate.json` by default. To rerun it on a newer build without touching the approved S1 record, set `OUT`, as S2 did: `OUT=evidence/s2/s1-regression scripts/s1-gate.sh`. It also runs the Playwright reference unless `REFERENCE=0`. The workspace tests it runs inside the namespace are a gate criterion, `workspace_tests`, as in S2 and S3: a failing suite fails the gate, and `TESTS=0` leaves it blocked.

### The S2 gate

`scripts/s2-gate.sh` writes `evidence/s2/gate.json` and `runs.jsonl`. It runs the golden replay, the workspace tests and the two MCP clients inside the offline namespace and records each result as a gate criterion ([S2 evidence](../evidence/s2/README.md)).

### The S3 gate

`scripts/s3-gate.sh` writes `evidence/s3/gate.json` and `raw/`. Inside the offline namespace it runs `s3-gate run` against the [S3 fixture pack](fixtures-s3.md): each of 16 dynamic workflows ten times with different seeds, the exact-delta and stale-base checks, the 100-seed mutation run and the conditional cart task, all graded from the fixture's server-side ledger. It then runs `tests/s3_loop.rs` and the workspace tests and records both. `SEEDS` and `REPS` change the run sizes; a run with fewer than 100 seeds or 10 repetitions cannot pass. No packet capture is taken: the namespace has no route out, and the S2 gate already holds the network evidence ([S3 evidence](../evidence/s3/README.md)).

The browser-tool comparison is separate and needs Node.js and the other tools installed ([bench](../bench/README.md)).

### Comparative benchmarks

Benchmarks against Playwright MCP and agent-browser are separate from the gates and never block a commit. `bench/jobs.sh` runs them as independent, stoppable and resumable jobs (`selfcheck`, `controller`, `agent`), builds into `target/bench-build/` so it cannot disturb a gate or test run, and publishes redacted results per commit under `evidence/s3/bench/` (`EVIDENCE=evidence/s4a/bench` for S4a). `VARIANTS=visible` adds the visible-result tasks and `EXPERIMENTS=write-delta` (for example) runs a Schlub experiment arm as its own job. The model-driven `agent` job needs a logged-in `claude` CLI and spends model usage. See [bench/README.md](../bench/README.md#running-the-benchmarks-as-jobs).

### The S5 checks

`scripts/s5-gate.sh` writes `evidence/s5/boundary/gate.json`. It builds the release binary, sets up a host boundary named `s5gate` for the S5 fixture on a non-loopback address, runs the multi-origin flow through it ten times, probes the firewall from inside without the browser, counts arrivals at the denied listener and checks the three launch refusals. It removes the boundary afterwards. `scripts/s5-install-check.sh` builds the tarball, installs it in a fresh `ubuntu:24.04` container with Chrome and the network off, and writes `evidence/s5/install/check.json`. `tests/s5_policy.rs` and `tests/s5_lifetime.rs` are part of the workspace tests ([S5](s5.md#tests)).

### Gate audit (2026-12-24)

An audit of every gate for ways to report a pass while a step failed, did not run or checked nothing ([findings](../evidence/gate-audit/README.md)). The acceptance criteria are unchanged. Every gate now holds to these rules:

- **A step that fails fails the gate**, including the S1 workspace tests.
- **A step that did not run blocks it.** That covers a skipped suite (`TESTS=0`), a missing report and fewer runs than documented.
- **A step that checks nothing proves nothing:**
  - a test suite must run some tests;
  - a mutation run must land at least one intended delete;
  - a delta page whose first read fails counts as a failure.
- **Nothing is reported from an earlier run.** Each wrapper deletes its previous report before it starts.
- **The packet capture must cover the run.** tcpdump must be listening first, the kernel must drop no packets, and tcpdump must exit 0.
- **Refusals and probes must fail for the stated reason:**
  - a denied-listener probe that gets no answer fails its case;
  - a firewall probe that cannot run at all is an error, not a refusal;
  - each launch refusal must give its own message.
- **The install check grades each first-task run on its own writes**, with the S1 rule: verified, and exactly one save.

### The compatibility lab

`scripts/compat-lab.sh` installs pinned builds under `/opt/schlub-lab` (as root, with each build's setuid `chrome-sandbox` helper) and runs doctor and the S1 task on each. `--phase run` reruns it against the installed builds. Remove the lab with `sudo rm -rf /opt/schlub-lab`. See [compatibility](compatibility.md#automated-testing).

## Containers

Chrome's sandbox creates unprivileged user namespaces. Docker's default seccomp profile refuses that, so in a default container `schlub doctor` fails its launch check with `sandbox_unavailable` and names the container's filter as the cause. Schlub will not fall back to running the browser unsandboxed.

Allow user namespaces at the container level instead. Either:

- start the container with a seccomp profile that adds `unshare` and namespace-creating `clone` calls to Docker's default (this keeps the rest of the default filter, but the project has not tested it yet), or
- start it with `--security-opt seccomp=unconfined`, which was tested with `ubuntu:24.04` and Chrome 159. This removes the container's system-call filter entirely, while the browser's own sandbox stays on. Keep the container otherwise locked down: no `--privileged`, no added capabilities.

Never use `--privileged`, `--cap-add SYS_ADMIN` or a browser flag that disables the sandbox to work around this.

## Troubleshooting

| Result | Cause and fix |
| --- | --- |
| `engine_missing` | No supported browser was found, or the selected one is not installed. Run `schlub doctor` to see what was found. |
| `engine_incompatible` | `error.detail.compatibility` gives the reason and `remedy.action`: `update_browser`, `update_schlub` or `select_browser`. See [compatibility](compatibility.md). |
| `engine_unverified` warning | The browser is newer than this Schlub has been tested with. It passed the capability checks, so it runs, but update Schlub when you can. |
| `sandbox_unavailable` | The browser could not start its sandbox. `schlub doctor` names the likely cause. Use Google's package or a distribution package. A downloaded build needs its `chrome-sandbox` helper installed root-owned with mode 4755. In a container, see [containers](#containers). Never use `--no-sandbox`; Schlub has no such option. |
| `internal` with "temporary directory path is too long" | Set `TMPDIR` to a shorter directory, such as `/tmp`. |
| `denied` | The URL, a redirect, a frame or the final page was outside the grants, or was granted for less (a resource-only site opened as a page). Add `--blocked-report FILE` to see what was blocked and the access it needed. With file grants, `detail.reason: "site_not_granted"` means the site was not chosen with `--transfer-origin`. |
| Exit 2 naming a host boundary | A site is not on this machine. Run Schlub inside a boundary and name it with `--boundary` ([above](#sites-beyond-this-machine)), or use a loopback address. |
| A page loads but a script, image or frame is missing | That site was blocked. Check the blocked report and grant the narrowest access that works (`--allow-resource-origin` for scripts and images). |
| `navigation_failed` | The site could not be reached. The message includes the Chromium network error name. |
| `id_conflict` / `busy` | The ID was already used for a different request, or the same request is still running. Check `request status` in the original lifetime. A new ID means new work and can repeat a write. |
| `session_lost` | The session was closed or the browser died. Run `session open` (stdio, MCP) to start a new one. |

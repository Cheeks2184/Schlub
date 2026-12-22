# D1 spike: fluxwright-cdp 0.17.0 on the S1 fixture task

Evidence for decision record D1. Not shipped. No file outside this directory was edited.
Raw per-run numbers and build numbers: [results.json](results.json). Per-run logs: `raw/`.

## Summary

- Final measured harness run: **30/30 measured runs passed** (5/5 warmups passed). Every run wrote exactly `["Leeds"]` to the fixture ledger, closed its browser, and left no Chrome process or process group behind.
- Median end-to-end task time was **880 ms**. About 420 ms of that is the fixture's deliberate 250 ms + 150 ms confirmation delay. Launch was 112 ms p50, and close was 109 ms p50 (221 ms p95).
- Peak process-tree PSS was **462 MB p50** (460–468 MB across runs), with 15–16 processes at peak.
- The first measured attempt showed 10 of 30 failures. All were harness-side, caused by a bug in the spike's admin HTTP client (see "Harness defect"). The task itself reported `ok=true` in all 30 of those runs. The fixed client shows no ledger problems.
- Labelled inputs and role buttons are reachable by fluxwright's own locators (`label=`, `role=`), so no CSS `#city` fallback was needed.

## Environment

- Host: Ubuntu 24.04 per the work order, kernel `7.0.0-44-generic`, 12 logical cores.
- Toolchain: `rustc 1.95.0 (59807616e 2026-04-14)`, `cargo 1.95.0`. The repo-root `rust-toolchain.toml` is copied into this directory unchanged.
- Engine: `/opt/google/chrome/chrome`, Google Chrome 159.0.8154.112. Launched by that exact path with the sandbox on. No `--no-sandbox` or `--disable-setuid-sandbox` was passed.
- Library: `fluxwright-cdp = "=0.17.0"` from crates.io. The registry copy's `src/` and `Cargo.toml` are identical to the unpacked source in the scratchpad (`diff -rq` clean). This spike's lock resolves `tokio 1.55.0`, while the root project pins `=1.54.1`.
- Runtime: `#[tokio::main(flavor = "current_thread")]`, matching the root project's tokio feature set (no `rt-multi-thread`).
- Fixture: repo-root `target/release/schlub-fixture`, allowed origin `127.0.0.1` only. The harness asserts loopback origins and `d1-run` refuses any other origin.

## Method

- `src/bin/d1-run.rs`: one fresh browser per process. Phases: `launch` (`CdpBrowser::launch`, pipe transport, profile and sandbox defaults), `page` (`create_context(None)` then `create_page`), `navigate` (`goto` with `DomContentLoaded`), `read_text` (`inner_text("body")`, must contain "City"), `fill` (`Selector::label("City")`, strict), `click` (`Selector::role("button", "Save")`, strict), `wait_saved` (`role=heading "Saved"`, visible, 10 s), `close` (`Browser.close`), and `reap` (poll up to 5 s until no process is in Chrome's process group and none has the run's profile in its command line). Prints one JSON line.
- `src/bin/harness.rs`: resets the ledger, runs `d1-run`, samples the summed PSS (`/proc/<pid>/smaps_rollup`) of `d1-run` and all descendants every 40 ms, checks `writes == ["Leeds"]`, checks for survivors by the run's `fluxwright-<pid>-` profile prefix (killing and recording any), and writes `results.json`.
- Percentiles are nearest-rank over the 30 measured runs. Each phase uses only the runs where that phase completed. Failures are counted, not removed.

## Exact commands

| # | Working directory | Command | Result |
|---|---|---|---|
| 1 | repo root | `cargo build --release -p schlub-fixture --locked` | PASS, 9.3 s. Root `Cargo.lock` MD5 unchanged. |
| 2 | spike dir | `cargo fetch` | PASS, 10.6 s |
| 3 | spike dir | `cargo check --release` | PASS, no warnings |
| 4 | spike dir | `cargo clean && /usr/bin/time -v -o raw/build/time-online.txt cargo build --release` | PASS, 32.70 s wall (final); see Build cost |
| 5 | spike dir | `cargo clean && /usr/bin/time -v -o raw/build/time-offline.txt cargo build --release --offline` | PASS, 26.47 s wall (final) |
| 6 | spike dir | `sha256sum target/release/d1-run` before and after clean rebuild | Identical hash (`ad982448…`) |
| 7 | spike dir | `./target/release/harness --warmups 5 --runs 30` | 30/30 measured pass; 5/5 warmups pass (`raw/harness.stderr`) |
| 8 | spike dir | `./diagnose.sh 40` | 40/40 ok, `writes == ["Leeds"]` in all 40 (`raw/diagnostic/runs.jsonl`) |
| 9 | spike dir | `cargo tree -e normal --prefix none \| sort -u \| wc -l` | 86 (includes the spike root line) |
| 10 | spike dir | `cargo tree -e normal --depth 1` | 3 direct: `fluxwright-cdp`, `serde_json`, `tokio` |
| 11 | spike dir | `file target/release/d1-run`, `stat -c %s` | stripped, 1,736,144 bytes |
| 12 | spike dir | `cargo build --release --offline` (final check) | PASS, up to date |

## Results: final measured attempt (n = 30 measured, ms)

| Phase | p50 | p95 | min | max |
|---|---:|---:|---:|---:|
| launch (incl. `Browser.getVersion`) | 112.0 | 131.5 | 101.8 | 132.2 |
| page (context + target) | 53.7 | 67.2 | 34.8 | 69.5 |
| navigate (`DomContentLoaded`) | 34.8 | 65.6 | 14.7 | 107.3 |
| read_text | 13.4 | 34.0 | 8.0 | 71.5 |
| fill (`label=City`) | 61.0 | 65.1 | 58.6 | 72.5 |
| click (`role=button Save`) | 59.5 | 66.1 | 56.3 | 68.3 |
| wait_saved (`role=heading Saved`) | 421.6 | 424.8 | 418.1 | 424.8 |
| close (`Browser.close` + kill + wait) | 108.5 | 220.6 | 24.9 | 221.7 |
| reap (group and profile empty) | 4.4 | 5.4 | 3.2 | 6.6 |
| **total (launch to reap)** | **879.6** | **992.3** | **796.0** | **1009.6** |

Other measured values: peak process-tree PSS **462 MB p50, 465 p95, 460 min, 468 max**. Processes in the tree at peak: 15–16. Achieved PSS sampling interval: 40.07–40.17 ms. Samples per run: 20–27.

Checks, measured attempt:
- `writes == ["Leeds"]`: 30/30 (warmups 5/5).
- Survivors after `close`: 0 by the run's own process-group and profile check, and 0 by the harness's prefix scan.
- `close_error`: none. `denied_arrivals`: 0. Allowed-origin paths: `/form,/submit` only. Allowed-origin TCP connections: 2–3 per run.

Note: `wait_saved` is dominated by the fixture's delays, so its value is not fluxwright overhead. The sum of the p50s of the non-wait phases (launch, page, navigate, read_text, fill, click, close, reap) is 447 ms. That is the fluxwright-side cost of the task under these conditions.

## Harness defect and the attempt-1 failures (counted, not deleted)

Raw attempt 1 is in `raw/attempt1/`: 20 passed, 10 failed, 30 task runs all `ok=true`.

Cause: the first admin HTTP client wrote each request with `write!` on an unbuffered `TcpStream`, which can split one request across segments. The fixture reads once, so:
- A partial `POST /reset` was not recognised, so the ledger carried over. Five runs show duplicate entries (`["Leeds","Leeds"]` or three entries). All five had `reset_ok=false`.
- Two `GET /state` reads were reset by the fixture (`ledger_err`).
- Three runs had `reset_ok=false` but a clean ledger.

The client now sends each request with a single `write_all`. The final attempt has `reset_ok` true and `writes == ["Leeds"]` in all 35 runs. The duplicate writes are not a fluxwright behaviour.

Duplicate-click check: `d1-run --diagnose` adds a capture-phase click counter (not used in timed runs). In 40 diagnostic runs, `writes == ["Leeds"]` every time. `page_clicks` is 2 per run: one from `fill()`'s focus click on the City input, one from the Save click. Allowed-origin TCP connections were 2 (32 runs) or 3 (8 runs).

## Build cost

| Measure | Value |
|---|---|
| (a) clean `cargo build --release` (online) | **32.70 s wall**, user 110.4 s, sys 6.3 s, max RSS **571,492 kB** (GNU time) |
| (b) clean `cargo build --release --offline` | **26.47 s wall**, user 96.0 s, sys 5.9 s, max RSS 570,992 kB. Network-free build succeeds. |
| Earlier clean builds, same host, superseded by the final pair | 25.3–28.3 s wall; RSS 571–572 MB |
| (c) stripped release binary, product profile | `d1-run` **1,736,144 bytes**; `harness` 637,112 bytes. Spike code included. |
| (d) unique normal deps | **86** lines (85 third-party crates plus the spike root). Direct: `fluxwright-cdp`, `serde_json`, `tokio`. |
| (e) `unsafe` in fluxwright-cdp `src` | **8** occurrences: `launch.rs` 6 (2 Windows-only, `:702`, `:722`), `browser.rs` 1, `font_cache.rs` 1 |

RSS is GNU time's `ru_maxrss`, the peak of the largest single process in the build tree (roughly one `rustc`), not a sum.

Dependency graph: `tokio-tungstenite 0.30.0`, `tungstenite`, `rustls 0.23.49`, `tokio-rustls`, `webpki-roots`, and `ring 0.17.14` are all in the normal graph. `fluxwright-cdp` declares them unconditionally in its `Cargo.toml`, so they compile even for pipe-only use.

## Review observations (fluxwright-cdp 0.17.0, registry copy, file:line)

1. **Unbounded queues.** CDP outgoing writer: `connection.rs:467` (`unbounded_channel::<Outgoing>()`, drained by `run_pipe_writer`, `connection.rs:353`). Event subscriptions: `connection.rs:493` (`subscribe_unbounded`) and `connection.rs:506` (`subscribe_session`). Page logs: `log.rs:97`, `108`, `119`. Buffers in `log.rs` are capped (`KEEP = 1000`, `log.rs:17`; text cap 16 KiB, `log.rs:21`), but the channels feeding them are not.
2. **Inbound message size (pipe).** `connection.rs:445`, `reader.read_until(0, &mut buf)`, has no maximum. A peer that never sends NUL grows the buffer without limit. The WebSocket path caps messages at 256 MiB (`connection.rs:397-400`), but the pipe path, which is the one used here, has no cap.
3. **Default flags** (`launch.rs:365-401`, pipe at `474-476`):
   - Weakening: `--disable-popup-blocking` (`:368`), `--disable-ipc-flooding-protection` (`:374`), `--disable-client-side-phishing-detection` (`:387`), `--disable-hang-monitor` (`:373`), `--disable-features=…PaintHolding…` (`:391`), `--disable-crash-reporter` and `--disable-breakpad` (`:379-380`), `--password-store=basic` and `--use-mock-keychain` (`:376-377`).
   - Not present: `--enable-automation`, `--remote-allow-origins`, `--disable-web-security`. `--no-sandbox` and `--disable-setuid-sandbox` are added only when `LaunchOptions.no_sandbox` is set (`launch.rs:421-427`).
   - Removable without forking: `LaunchOptions.ignore_default_args = IgnoreDefaultArgs::Some(vec![…])` (`error.rs:61`). Matching is by full flag or the part before `=`, applied with `default_args.retain` at `launch.rs:407`. This path was not exercised in the spike.
   - `--disable-gpu` and `--js-flags=--max-old-space-size=256` appear only with `low_memory` (`launch.rs:457-461`).
4. **Browser stderr and logging.** Chrome's stdin, stdout and stderr all go to `Stdio::null()` on Linux (`launch.rs:560-562`), so Chrome's own crash and sandbox messages are discarded. Diagnosis relies on exit status and fluxwright's `tracing` events. The crate installs no subscriber.
5. **Process cleanup.**
   - Spawn: `process_group(0)` (`launch.rs:574`), `kill_on_drop(true)` (`:563`), `PR_SET_PDEATHSIG = SIGKILL` on the Chrome main process plus a parent check before exec (`:610`).
   - `close()` (`browser.rs:2668-2692`): `Browser.close` with a 5 s timeout, then `child.kill()` (SIGKILL to the main pid only, not the group), then `wait`, then `wait_for_profile_writers` (`browser.rs:545-556`). That last function polls `kill(-pgid, 0)` for up to 2 s and returns silently. It never signals the group. `kill_process` (`browser.rs:2719`) behaves the same.
   - Crash: the death signal kills the Chrome main process, and Chrome exits when its pipe closes (`launch.rs:506-507`). Renderer, GPU and utility children get no signal from fluxwright; they rely on Chrome's own IPC handling. Not tested: no crash was injected.
   - Measured: zero survivors in 35 runs. `close` p95 of 221 ms suggests child exits can take about 200 ms after the main process is killed.
6. **Shared temp dir.** `sweep_stale_profiles` (`launch.rs:741`) runs once per process in a background thread and deletes `fluxwright-<pid>-*` directories under `std::env::temp_dir()` whose pid is dead. This matters if the profile root is a shared `/tmp`.
7. **Retry that re-dispatches a click.** `click_in_scope` (`page.rs:3689`) re-dispatches the whole click (move, press, release) up to three times (`page.rs:3703`) when the target is in a cross-site iframe and the press did not arrive. For a main-frame target the loop runs once. This bears on the "never repeat an uncertain write" invariant if Schlub clicks into cross-site frames. `fill_with` (`page.rs:3723`) also clicks the field before typing, so a fill produces a click event.
8. **Profile lifetime.** The profile is a `TempDir` owned by the browser (`browser.rs:510`) and is removed when the last reference drops.

## Limitations and not tested

- One host, one Chrome build, one fixture task, sequential runs. No concurrency, proxy, crash injection or heavy-load test.
- Timings were taken while the harness's PSS sampler (a separate process reading `/proc` every 40 ms) was running. Absolute numbers may include some contention. No unsampled comparison was run.
- Observations 3 (flag removal) and 5 (crash path) are from code reading. They were not exercised.
- The attempt-1 duplicates are explained by the harness defect: all five had `reset_ok=false`. They did not recur in 35 measured runs or 40 diagnostic runs with the fixed client. That is not proof that duplicate clicks can never happen.

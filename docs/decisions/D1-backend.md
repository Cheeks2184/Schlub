# D1 · S1 browser backend

**Decision (2026-12-22): keep the minimal direct adapter.** Schlub talks to Chromium through its own small pipe client (`src/cdp.rs`, `src/engine/`, `src/browser/`). No external CDP library is retained. This closes [D1](../decisions.md) for S1. Revisit it if the direct path's maintenance cost grows faster than its scope (see [Reconsider when](#reconsider-when)).

The comparison followed the [selection procedure](../technology.md#s1-backend-selection-procedure). Every number below comes from the same host and the same Chrome build.

## Candidates and hard gates

The procedure rejects any candidate that needs a public debugging endpoint, has insecure launch defaults that cannot be removed, has unbounded queues under a slow reader, loses control events, produces unauditable logs, or would need a long-lived fork.

| Candidate | Version | Result | Evidence |
| --- | --- | --- | --- |
| chromiumoxide | 0.9.1 | Excluded: WebSocket debugging port only, no pipe transport. | Source review. |
| headless_chrome | 1.0.22 | Excluded: WebSocket debugging port only, no pipe transport. | Source review. |
| chromist | 0.1.0 | Excluded: unbounded queues, an uncapped pipe reader and a `--remote-debugging-port` launch path. 45 downloads at review time. | Source review. |
| fluxwright-cdp | 0.17.0 (Apache-2.0) | Completed the fixture task 30/30. Fails several hard gates without a fork. | [Spike](../../experiments/d1-fluxwright/RESULTS.md), source review below. |
| Direct adapter | this repository | Passes every hard gate and the [S1 gate](../../evidence/s1/README.md). | `tests/`, `evidence/s1/`. |

fluxwright-cdp findings. Line numbers refer to the 0.17.0 crate source.

- The writer queue is unbounded (`connection.rs:467`), event subscriptions are unbounded (`:493`, `:506`) and the pipe reader has no frame-size cap (`:445`). Its 256 MiB cap applies only to WebSocket (`:397–400`). A slow reader or hostile page can grow memory without limit.
- Default flags include `--disable-popup-blocking` (`launch.rs:368`), `--disable-ipc-flooding-protection` (`:374`) and `--disable-client-side-phishing-detection` (`:387`). These can be removed with `IgnoreDefaultArgs`.
- Browser stderr goes to `/dev/null` (`launch.rs:560–562`), so sandbox and launch failures cannot be diagnosed.
- `close()` sends SIGKILL to the main PID only (`browser.rs:2668–2692`). Descendant cleanup depends on Chrome.
- `click_in_scope` re-dispatches a click up to three times for cross-site iframes (`page.rs:3703`). That conflicts with "never repeat an uncertain write".
- It compiles the WebSocket and TLS stack (rustls, tungstenite) even when only the pipe is used.

Fixing these would mean maintaining a fork of a young crate (139 downloads, published the day of review), which the procedure rules out.

## Measurements

Host: Ubuntu 24.04.5, kernel 7.0.0-44, AMD Ryzen AI 7 445 (12 logical CPUs), 15 GiB RAM, Google Chrome 159.0.8154.112 with its normal sandbox, Rust 1.95.0. Percentiles are nearest-rank over 30 measured runs after 5 warmups. Each row is formatted as p50 / p95. The fixture spends about 400 ms of every run on its deliberate confirmation delay (250 ms server, 150 ms render).

### Build and footprint

| | Direct adapter | fluxwright-cdp spike |
| --- | --- | --- |
| Cold release build, `--locked --offline` | 13.3 s | 26.5 s (32.7 s online) |
| Peak builder memory | 393 MB | 571 MB |
| Stripped binary | 1,399,320 bytes (`-p schlub`) | 1,736,144 bytes |
| Crates in the normal dependency graph | 63 (5 direct: libc, serde, serde_json, tokio, url) | 85 (3 direct) |
| `unsafe` | 23 blocks in our code (process supervision, pipes, pidfd, `mkdtemp`) | 8 occurrences in the library source |
| Product source, including unit tests and comments | about 4,800 lines | library 0.17.0, not counted |

The build figures come from `CARGO_TARGET_DIR=<fresh> /usr/bin/time -v cargo build --release --locked --offline -p schlub` and the spike's own [commands](../../experiments/d1-fluxwright/RESULTS.md#exact-commands).

### Runtime

The direct adapter row comes from the [S1 gate](../../evidence/s1/gate.json) at commit `1a67186`. It ran inside an isolated network namespace through the external runner and grader. Wall time runs from process spawn to exit, so it includes reading the job and writing the result. The spike measured inside its own process, from launch until it had reaped the browser.

| | Direct adapter (S1 gate) | fluxwright-cdp spike | Playwright reference (S1 gate) |
| --- | --- | --- | --- |
| Fixture task passed | 30/30 | 30/30 | 30/30 |
| End to end, ms | 841 / 904 (wall) | 880 / 992 (launch→reap) | 1,343 / 1,441 (wall) |
| Launch, ms | 130 / 191 † | 112 / 132 ‡ | 73 / 77 ‡ |
| Steps, ms | 569 / 620 | — | 957 / 1,017 |
| Close and cleanup, ms | 123 / 166 | 109 / 221 | 111 / 184 |
| Peak process-tree PSS | 409 MiB / 410 MiB | 462 MB p50 | 417 MiB / 418 MiB |
| Controller PSS | 1.6 MiB | — | 82 MiB (Node) |
| Processes at peak | 16 | 15–16 | 10 |

† Spawn to a blank page that is attached, sandbox-verified and under policy (browser-wide request interception, downloads denied).
‡ Spawn until the browser answers. The page is created later and counted in the steps.

Per step (direct adapter, p50 / p95, ms): navigate 74 / 117, fill 10 / 20, click with expectation 480 / 482 (mostly the fixture's delay), text observation under 1 ms. Four passing gate runs followed the font-cache change, on commits `4adf5f5`, `7069cb6`, `221a358` and `1a67186`. Across them, p50 wall time ranged from 771 to 861 ms and p50 launch from 130 to 149 ms. Only the final report and [`7069cb6`](../../evidence/s1/archive/gate-7069cb6.json) were kept; the other two were overwritten. Treat differences below about 10% as runner noise until benchmark variance is measured.

## Findings that changed the implementation

- **Font cache.** Chrome bundles a fontconfig whose cache format is newer than the distribution's. With a fresh `XDG_CACHE_HOME` per job, every launch rebuilt the whole font cache before Chrome answered its first command. That cost about 230 ms and 1.5 MB of writes, and launch p50 was 371 ms ([archived gate](../../evidence/s1/archive/gate-f5917d1-per-job-font-cache.json)). Schlub now shares only that cache, in `$XDG_CACHE_HOME/schlub/fontconfig` (mode 0700, ownership checked), through a generated `FONTCONFIG_FILE`. Launch p50 fell to 130–149 ms. The cache describes installed fonts only. Web fonts never pass through fontconfig, and only the unsandboxed browser process writes it. Every other cache stays in the disposable data root. See [security](../security.md#s1-implementation).
- **Late subresources.** In release builds, an off-origin image could be refused after navigation had already reported ready. Blocked requests are now summarized once per job, in a `blocked_requests` warning.
- **Socket path length.** Chrome aborts if `$TMPDIR/com.google.Chrome.XXXXXX/SingletonSocket` exceeds the 107-byte Unix socket limit. Schlub refuses a temporary directory path longer than 48 bytes before launch, with an actionable message.
- **Playwright defaults** (reference only). By default, Playwright passes `--no-sandbox`, and the Chrome it launched resolved `content-autofill.googleapis.com` and `www.gstatic.com` on every run (seen in the namespace packet capture). With `HOME` set, it also updated the operator's real `~/.config/google-chrome/Crash Reports/settings.dat`. With `HOME` unset, it left `.config/google-chrome` in `TMPDIR`. The reference therefore runs with the sandbox on, origin routing and the same resolver rules, so the comparison measures the tools rather than their defaults. Schlub replaces the browser's whole environment, so none of these writes or lookups can occur.

## Implementation burden

The direct path implements only what S1 uses: 28 CDP commands and 8 events across the Browser, Target, Page, Fetch, Accessibility, DOM, Runtime and Input domains. It has no generated bindings and no schema download. Responses are read as `serde_json::Value` with targeted field access, so unknown fields are tolerated and missing required fields fail. New stages add methods only when they need them. The protocol client has scripted-transport tests for split and fragmented UTF-8 frames, out-of-order and late replies, disconnects, malformed and oversized frames, event overflow and session routing.

Other S1 choices recorded here:

- **CLI parsing** is hand-written. S1 has three flags, and clap would add about 10 crates. Revisit at S2, when the operation registry generates the CLI.
- **Minimum engine.** Chrome or Chromium 132 or newer, checked through `Browser.getVersion`. Only 159 has been tested. The support matrix is S12 work.
- **Error codes.** S1 adds `not_actionable` (the target can never accept the action, such as filling a checkbox) and `navigation_failed` (a network-level load failure, named by its Chromium net error). Both are recorded in [interface](../interface.md#s1-implemented-subset).
- **Semantic observation** uses `Accessibility.getFullAXTree` on each call, capped by the 16 MiB frame limit. Incremental views and very large pages belong to [D11](../decisions.md).

## Tradeoffs, fallback and review

- **Accepted tradeoffs.** We maintain our own protocol client and process supervisor, including 23 `unsafe` blocks around `fork`/`exec`, pipes, pidfds and `mkdtemp`, each with a safety comment. Launch also takes longer than a bare start, because Schlub verifies the sandbox and installs request policy before returning. That trade is deliberate.
- **Operational fallback.** If a Chrome release breaks the adapter, pin the last tested engine with `--engine` while the adapter is fixed. Schlub never falls back silently to another engine or an unsandboxed mode. The spike harness under `experiments/d1-fluxwright/` can re-run the library comparison.
- **Review.** Implemented and measured by the S1 implementer. It has not yet been reviewed by a maintainer. The decision changes no public behavior beyond the documented S1 subset.

## S4c dependency: sha2 (2026-12-23)

Transfers are graded and released by SHA-256 ([S4c](../s4c.md)), which the standard library does not provide. S4c adds **`sha2 = "=0.11.3"`** with `default-features = false`, from the [RustCrypto hashes](https://github.com/RustCrypto/hashes) project: pure Rust, no C, no network or OS access, and used only through `Digest` (`src/transfer.rs`). It brings eight crates into the normal graph: `sha2`, `digest`, `block-buffer`, `crypto-common`, `hybrid-array`, `typenum`, `cpufeatures` (run-time CPU feature detection for the accelerated implementations) and `cfg-if`. All eight are licensed MIT OR Apache-2.0, compatible with Schlub's MIT license, with no other terms. The test-only fixture uses the same pinned crate to hash uploads it receives; the tests cross-check it against `sha256sum` and known vectors. Alternatives: hand-written SHA-256 (more unreviewed code on the release path) or `ring` (C and assembly, a larger build). Reconsider if a hash is needed elsewhere that RustCrypto does not cover.

## Reconsider when

- Scope beyond S3 makes the direct client larger than a maintained library that passes the hard gates. Re-run the hard-gate review against fluxwright-cdp or a successor.
- Repeated Chrome protocol changes break action contracts faster than we can track them. Consider a maintained driver behind the same adapter boundary.
- Generated bindings become necessary. Check in the protocol revision and generation provenance, per the procedure.

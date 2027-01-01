# Large requests from a page

A page that sent a request with a body of a few megabytes ended the browser session. This record gives the cause, the fix and what was measured. Chrome 159.0.8154.112, headless, Ubuntu 24.04, x86-64, 12 threads. No model-driven run was made.

## Cause

Every request waits for the origin policy. Chrome asks for the decision with a `Fetch.requestPaused` event that holds the whole request, and the body in it twice: as escaped text (`postData`) and as base64 (`postDataEntries`). Schlub closes the connection when an event passes 16 MiB, because an event dropped silently could hide a change. So the limit applied to the event, not to the body:

| Body | Event size | Body that ended the session |
| --- | --- | --- |
| Text | 2.3 times the body | From about 7 MB |
| Mixed binary | 2.9 times | From about 6 MB |
| Text with many quotes, line ends or accents | about 4 times | From about 4 MB |
| Zero bytes (written as `\u0000`) | 7.3 times | From about 2.3 MB |

The earlier note that a body had to pass 16 MiB was wrong. `fetch`, `XMLHttpRequest`, files, form data, workers and form navigations all behave the same. A very long header does it too.

The protocol has no option to leave the body out. `frameId` and `resourceType`, which the decision needs, come after it, so cutting the event short does not work. Dropping the event would leave the request waiting for ever with nobody deciding on it.

## Fix

- **The event is read as it arrives** (`src/cdp/paused.rs`). Six short fields are kept, everything else is passed over. This is done for every paused request, so there is one path and it is always exercised. The browser keeps the request and sends it whole once allowed.
- **A page cannot supply those fields.** Only keys at their exact place count. A field that comes twice, or an event that ends early, closes the connection as before. No request is let through on a guess.
- **The quiet stop's request events now leave bodies out.** PR #26 asked for that with `maxPostDataSize: 0`, which Chrome reads as "no limit". The value is now 1. Chrome ignores it for a form that navigates.
- **Unchanged:** the 16 MiB limit, the policy, effect states, and what happens to any other oversized event.

## Before and after

`node evidence/large-requests/probe.mjs before=<main> after=<fix>`, release builds. Each row is a fresh session: click "Send", wait for the page to say so, then open another page. "Before" is the code of `98f2da8`, the same as main `465a078`.

| Request | Before: click | Session after | After: click | Time | Arrived | Peak memory |
| --- | --- | --- | --- | --- | --- | --- |
| Text, 6 MB | verified | works | verified | 0.13 s | whole, once | 6 MB (was 34) |
| Text, 8 MB | `tab_closed`, unknown | lost | verified | 0.17 s | whole, once | 6 MB |
| Text, 18 MB | `tab_closed`, unknown | lost | verified | 0.30 s | whole, once | 6 MB |
| Text, 60 MB | `tab_closed`, unknown | lost | verified | 0.80 s | whole, once | 6 MB |
| Zero bytes, 2 MB | verified | works | verified | 0.11 s | whole, once | 6 MB (was 27) |
| Zero bytes, 3 MB | `tab_closed`, unknown | lost | verified | 0.14 s | whole, once | 6 MB |
| Zero bytes, 18 MB | `tab_closed`, unknown | lost | verified | 0.52 s | whole, once | 6 MB |
| Form navigation, 8 MB | `outcome_unknown` | lost | verified | 0.32 s | whole, once | 22 MB |
| Form navigation, 18 MB | `outcome_unknown` | lost | verified | 0.66 s | whole, once | 22 MB |
| Header, 18 MB | `session_lost` | lost | verified as not sent | 0.72 s | nothing | 22 MB |

"Arrived" compares the server's SHA-256 with the body the page made. Peak memory is the controller's own. The 22 MB rows are the quiet stop's event, collected up to the 16 MiB limit and then dropped.

## Tests

- **`tests/large_requests.rs`, six browser tests.** A small and a large body go through the same steps and must get the same answer: allowed bodies arrive whole and once, refused ones reach nothing and are reported, forms navigate or are refused, a long header and an 8 MB file from an upload grant work, and no answer carries the body. All six fail on the code before the fix. The one about the quiet stop also fails with only `maxPostDataSize: 0` put back.
- **`src/cdp/paused.rs`, unit tests.** 4,000 generated events, with field names and quotes placed to mislead at every depth and split at random points, must give the same six values as a full parse. Also every split of one event, every early end, and runs of backslashes.
- **`src/cdp.rs`, unit tests.** Order is kept around bodies of 16 and 32 MiB, memory does not grow with the body, and other oversized events still close the connection.

## Checks

The gates ran on `3f1c2c9`, the last change under `src/`. After it, only `tests/large_requests.rs` and its fixture page changed ([why](#the-tests-on-ci)), and the workspace tests were run again.

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`; `cargo clippy --workspace --all-targets --locked -- -D warnings` | Clean |
| `scripts/s1-gate.sh` (`REFERENCE=0`) | Pass, 9 of 9 criteria |
| `scripts/s2-gate.sh` | Pass, 9 of 9 criteria |
| `scripts/s3-gate.sh` | Pass, 8 of 8 criteria |
| `scripts/s5-gate.sh` (host boundary) | Pass |
| `cargo test --workspace --locked`, inside each of the S1, S2 and S3 gates | 378 passed, 0 failed, three times |
| The same, after the change to the new tests | 378 passed, 0 failed |
| `npm test` in `bench` | 293 passed, 0 failed |
| CI on the pull request | Passed on `3f1c2c9` (both runs), failed on `e8c7f66` (both runs, below). For the last commit see the pull request |
| Codex code and security review of `3f1c2c9` | No finding |

Not run: the Playwright reference inside the S1 gate, the S5 install check (packaging did not change), and every model-driven run.

## The tests on CI

Both CI runs of `e8c7f66`, which changed only documentation, failed: one in `a_huge_header_does_not_end_the_session`, the other in the older `large_pages::a_part_revision_is_compared_in_its_part`. Both answered "could not confirm where the input landed", the limit in [issue #28](https://github.com/Cheeks2184/Schlub/issues/28).

- **The new tests were changed, not repeated until they passed.** Their page started a large request in the same moment as the click, so Chrome's work on it competed with the check of where that click landed. Now the request starts a second after the click, or without one. What each test requires of requests is the same, except that the form test no longer compares the two answers to a click: the two `fetch` tests do that.
- **Measured under more load than CI,** two copies of the file sharing two cores: an earlier version failed in 7 of 24 runs, the final one in 0 of 32.
- **The older test is unchanged** and can fail again on a slow runner until issue #28 is resolved. The same click on the build before S13 and on this one takes the same time, and fails on both when two browsers share a core (4 of 30 and 9 of 30, in clusters). The three CI runs in which it failed were the slowest ones.

**Since then (2027-01-01):** #28 and #29 are fixed on main. The read after input now waits until the action's deadline, and the two racing tests no longer depend on the machine's speed. The sections below are as they were on 2026-12-28.

## Limits

- **Chrome's own work delays other answers.** Writing the event for 60 MB of text holds up unrelated replies for about 0.45 s, and 18 MB of zero bytes for 0.4 s. Past roughly that size the read that confirms where input landed can run out of its fixed 500 ms, and the answer is then an honest `outcome_unknown` ([issue #28](https://github.com/Cheeks2184/Schlub/issues/28)).
- **An address longer than 16 MB still ends the session**, through other events ([issue #30](https://github.com/Cheeks2184/Schlub/issues/30)).
- **Seen on the way, not changed:** when a page is refused the same site a second time, the `blocked_requests` warning counts the request but does not name the site again. A request whose answer the page never reads keeps the quiet stop off.

## Load-sensitive tests reviewed

| Test | Finding | Outcome |
| --- | --- | --- |
| `s2_adapters::golden_cli` | A race in the test: two fixed times of 1.5 s include starting the browser. Third occasion | Worth fixing, [issue #29](https://github.com/Cheeks2184/Schlub/issues/29) |
| `s4c_transfers::a_replaced_folder_does_not_redirect_collection` | A product limit: the 500 ms read after input. Also behind a CI failure in `large_pages::a_part_revision_is_compared_in_its_part`, and reproduced without load | Worth fixing in the product, [issue #28](https://github.com/Cheeks2184/Schlub/issues/28) |
| `large_pages::a_busy_page_bounds_every_settle` | A race in the test: the page stops being busy when its timer stalls | Small, [issue #29](https://github.com/Cheeks2184/Schlub/issues/29) |

None of these tests was changed, retried or relaxed.

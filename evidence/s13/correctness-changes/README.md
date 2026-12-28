# Checks on the S13 correctness changes

[PR #26](https://github.com/Cheeks2184/Schlub/pull/26), commit `5bd660b`: the last change under `src/`, `tests/` and `fixture/`. Later commits are documentation and evidence. What changed and why: [S13](../../../docs/s13.md#correctness-changes). Run on 2026-12-27 with Google Chrome 159.0.8154.112, headless, on Ubuntu 24.04, x86-64, 12 threads. No model-driven run was made.

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`; `cargo clippy --workspace --all-targets --locked -- -D warnings` | Clean |
| `scripts/s1-gate.sh` (`REFERENCE=0`) | Pass, 9 of 9 criteria |
| `scripts/s2-gate.sh` | Pass, 9 of 9 criteria |
| `scripts/s3-gate.sh` | Pass, 8 of 8 criteria |
| `scripts/s5-gate.sh` (host boundary) | Pass |
| `cargo test --workspace --locked`, inside each of the S1, S2 and S3 gates | 362 passed, 0 failed, three times |
| `npm test` in `bench` | 293 passed, 0 failed |
| CI on the pull request | Pass |
| Codex code review and security review | No open finding on `5bd660b` |

Not run: the Playwright reference inside the S1 gate, the S5 install check (packaging did not change), and every model-driven run.

## Reviews

**Independent review of the extracted diff** (`a1c616e`, by a separate agent that was given the code and the scope, reading only). Sixteen points:

- **Fixed (1 to 11, 13 to 16):** the wording of failed batches and unreadable `when` conditions; total rows dropped on huge pages; early answers for targets under a heading, and in frames of another process; two-level headers; group titles; marks when one row is read; dead refs from scroll-to-find; candidates for a missing container; cells with more than a checkbox; two refusal texts; pages still streaming; lost sessions.
- **Not shown (12):** that a cross-site frame's request is never reported as ended, so that the page never counts as quiet. Taking the guard out did not change the test on this Chrome. The guard stays as a precaution.

Point 13 was rated a low risk. Measured with a page that fetches an 18 MB `data:` URL, it ended the session on the extracted build and not on main, so it was a regression inherited from PR #21.

**Codex**, on `a9db409`: a burst of request events could still leave no room in the event queue for the next lifecycle event. Fixed in `5bd660b`.

Two mutations were checked: with requests not counted, or with frames of another process stopped early, `a_target_that_a_request_will_bring_is_waited_for` fails.

## Failures on the way, kept as found

- **Under load from this work's own parallel runs**, three tests failed once each, and passed alone afterwards:
  - `s2_adapters::golden_cli`: "the first tab could not be brought to the front";
  - `s4c_transfers::a_replaced_folder_does_not_redirect_collection`: "could not confirm where the input landed";
  - `large_pages::a_busy_page_bounds_every_settle`: the page's 30 ms timer stalled long enough to look settled.
- **Compared with main for the first two**, both builds side by side for 75 seconds with 12 busy loops on 12 threads. `golden_cli` failed 18 of 27 runs here and 19 of 26 on main, at its short fixed deadlines. The folder test failed 0 of 109 here and 0 of 112 on main, so its failure was not reproduced. The third was not compared: the settling code is unchanged.
- **None failed in the three gate runs.** They are sensitive to load and are named here so that a later failure is recognized.

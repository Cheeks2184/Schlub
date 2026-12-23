# S3 baseline benchmarks: analysis (`a151d8b`)

This is the official S3 baseline: the merged S3 build, measured before any later implementation change. The raw summaries are [`controller/a151d8b/`](controller/a151d8b/summary.md) and [`agent/a151d8b/`](agent/a151d8b/summary.md), published unchanged by `bench/jobs.sh`. Full transcripts stay local; they are archived outside the repository because they repeat page content and local paths.

- **Build:** Schlub `a151d8b` (binary SHA-256 `4d8cf883…`), fixture `fea456f5…`.
- **Environment:** Google Chrome 159.0.8154.112, Ubuntu 24.04.5. Run on 2026-12-23, 23:16–23:36 local time.
- **Model-driven pilot:** `claude-haiku-5-5` through Claude Code 2.1.353 in headless mode. 3 tools × 8 tasks × 3 seeds = 72 runs, all valid.
- **Scripted controller:** 3 tools × 8 tasks × 5 seeds, plus two diagnostic tasks. The grader self-check passed 175 controls.
- **Other load:** the machine also ran a desktop session with a few interactive applications.

**Read the success rates as a pilot.** With 24 runs per tool, 21/24 against 20/24 is not a difference: the 95% intervals overlap almost entirely. The cost, behaviour and failure findings below come from reading every failed run's transcript and are more reliable than the rates.

## Results

### Scripted controller (no model)

| Tool | Pass | Calls per run | Response bytes per run | Wall p50 / p95 (ms) | CPU (ms) | Peak memory (MiB) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Schlub | 40/40 | **2.9** | **1,713** | **674** / 1,236 | **730** | **193.5** |
| Playwright MCP | 40/40 | 3.7 | 3,662 | 1,558 / 2,086 | 1,019 | 245.2 |
| agent-browser | 40/40 | 4.0 | 2,221 | 729 / **884** | 1,152 | 246.4 |

Unchanged from the earlier run at `032b8d2` within noise: Schlub's calls and bytes are identical, wall p50 661 → 674 ms and p95 1,418 → 1,236 ms. Given a competent script, Schlub is the cheapest tool to drive on every resource measure. Agent-browser has the tighter p95.

### Model-driven pilot

| Tool | Pass | Model said done and it was | Passed but model said it failed | Runs with a repeated write | Requests per success¹ | Input tokens per success¹ | Wall p50 (s) | Cost (USD, 24 runs) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Schlub | **21/24** | 14 | **7** | 2 | 7.76 | 77,296 | 17.0 | 0.062 |
| Playwright MCP | 20/24 | **18** | 2 | **1** | **5.90** | **62,018** | **8.6** | **0.049** |
| agent-browser | 18/24 | 17 | 1 | 6 | 10.61 | 129,085 | 10.9 | 0.072 |

¹ All requests and tokens spent across the 24 runs, divided by the number of successes, so failed runs count against the tool.

No tool produced a false success, meaning the model reported done when the grader disagreed. Input tokens per request were similar (Schlub 9,958; Playwright 10,511; agent-browser 12,165), so request count drives token cost.

| Task | Schlub | Playwright MCP | agent-browser |
| --- | --- | --- | --- |
| T1 list_delete (virtualized list) | **3/3** · 9.0 req | 0/3 · 6.7 req | 3/3 · 15.7 req |
| T2 overlay_buy | 3/3 · 5.7 | 3/3 · 6.0 | 3/3 · 7.7 |
| T3 controlled_form (reformatting phone field) | 2/3 · 11.0 | **3/3 · 3.7** | 3/3 · 7.0 |
| T4 cart | 3/3 · 7.3 | 3/3 · 5.7 | 3/3 · 8.7 |
| T5 table (read only) | 3/3 · 3.0 | 3/3 · 2.7 | 3/3 · 3.0 |
| T6 spa_cancel (no visible result) | 1/3 · 8.3 | **3/3 · 5.7** | 0/3 · 8.3 |
| T7 dupes_edit (no visible result) | 3/3 · 5.0 | 3/3 · **3.0** | 3/3 · 5.3 |
| T8 nested_scroll (no visible result) | **3/3** · 5.0 | 2/3 · 6.0 | 0/3 · 8.0 |

Compared with the partial pilot at `032b8d2` (35 of 72 runs), Schlub's T1 went from 0/3 to 3/3 after the fixes in `d0b5549`.

## What drove the outcomes

### 1. Waiting for expectations that could not come true (Schlub only)

Schlub's server instructions tell the model to give each action an `expect` condition. On three task pages the action has no visible result: T6 cancel, T7 edit and T8 archive record the write on the server only. The model's expectation then stays false until the deadline. In 10 of 24 Schlub runs an action ended in `outcome_unknown` after a 5–10 s wait. That happened 19 times and cost 190 s in total.

| Cause | Count | Tasks |
| --- | ---: | --- |
| No visible result, so `changedSince` never became true | 8 | T6 (5), T7 (3) |
| Phone field reformatted to `(555) 123-4567`: exact text never matched (5), or re-filling the same value changed nothing (2) | 7 | T3 |
| A scroll step stopped short of the target | 2 | T1 |
| Expected text that no element has exactly (`{text: "Order"}`; matching is exact) | 1 | T6 |
| Undecidable: `{role: button, name: Delete}` matched every row | 1 | T1 |

These waits explain the whole wall-time gap. Schlub runs without a verify timeout had a p50 of 6.9 s, faster than Playwright's 8.6 s. With the waits, Schlub's p50 was 17.0 s.

### 2. Uncertain answers turned into repeated writes or under-claimed success

After `outcome_unknown` ("The action was sent, but the expected result did not appear in time. Check the page before trying again."), the model did check the page. It found no change, and in two T6 runs it clicked Cancel again (ledger: two cancels). The other tools repeated writes the same way when their responses showed nothing (agent-browser `observation unchanged`, Playwright a focus-only diff): in six agent-browser runs and one Playwright run. Schlub never repeated a write on its own. The second click was the model's choice in every case.

In 7 runs the task succeeded but the model reported failure because it could not confirm the effect: T6 seed 3, T7 ×3 and T8 ×3. Under-claiming is the safe direction, but a user who trusts the report would redo work that was done.

### 3. A false "verified" (defect)

In all three T8 runs Schlub answered `effect: verified` for the model's `changedSince` expectation. The only change was in the Messages panel's scroll position, and Schlub itself had caused it by scrolling message 9 into view before clicking. The pre-action sample is taken before actionability scrolling, so Schlub's own scrolling counts as the page's response. The click did reach the right button and the write was recorded, but the evidence for "verified" was not evidence of the action's effect. The model noticed that message 9 was still listed and correctly reported that it could not confirm. **This is a correctness defect in verification**, and it should be fixed before any efficiency work.

### 4. Observations that lacked what the model needed

- **Field values.** Schlub's views show a text field's name and role, not its current value. In T3, Playwright's snapshot shows `textbox "Phone": (555) 123-4567`, and agent-browser's shows it too, with a warning that the page changed the input from 10 to 14 characters. Schlub's `fill` reads the value back, but once the model's `expect` failed, the error carried only `outcome_unknown`, not the value. The model filled the field three times and gave up without saving (T3 seed 1, the only Schlub T3 failure).
- **Lost reasons.** When an `expect` ends at its deadline, Schlub builds a new `outcome_unknown` error and drops the reason the condition check had produced. That breaks the documented promise that a timeout says whether the condition was false or undecidable, and why. In T1 seed 2, `{role: button, name: Delete}` matched every row, so the condition was undecidable for the whole 5 s. The answer carried only `{"last": "unknown"}`, with no candidates and no reason.
- **No evidence for invisible effects.** On T6 the one Playwright run that called `browser_network_requests` saw `[POST] /s3/ledger => [204]` and reported done. Schlub has no way to show that an action caused a request. Its `events` ring holds navigations, documents, focus, dialogs and losses, not requests.
- **Options of a closed list.** Schlub's semantic view gives refs to the `<option>`s of a closed native `select`. In two T4 runs the model clicked one, waited 10 s for `not_actionable`, then used `select`.

### 5. Where Schlub's observations won

- **T1 (virtualized list inside a panel).** Playwright scrolled the page instead of the list, saw only 14 rows and concluded the item did not exist (0/3). Schlub's views mark scrollable panels (`"scroll": ["down"]`), and its actions scroll panels to find their target (3/3, with no row-pitch assumption). agent-browser also passed, but needed 15.7 requests and 215,000 input tokens per run.
- **T8 (archive inside a nested scroller).** Schlub 3/3; Playwright 2/3 and agent-browser 0/3 because of repeated clicks.
- **Repeated writes.** Schlub's runs repeated a write in 2 of 24 runs, against 6 of 24 for agent-browser.

## Where the competitors outperform Schlub

| Measure | Better tool | Margin | Main reason |
| --- | --- | --- | --- |
| Requests and input tokens per success | Playwright MCP | 5.90 vs 7.76 requests, 62,018 vs 77,296 tokens | No expectation timeouts or recovery loops. `browser_fill_form` sets three fields in one call. Its snapshot shows values. |
| Wall time per run (p50) | Playwright MCP | 8.6 vs 17.0 s | Schlub's 5–10 s verify timeouts (6.9 s without them) |
| Model's own report matching reality | Playwright MCP | 18 vs 14 correct "done" | Schlub's `outcome_unknown` on pages with no visible result |
| T3 controlled form | Playwright MCP, agent-browser | 3/3 at 3.7 and 7.0 requests vs 2/3 at 11.0 | Values in snapshots; agent-browser's reformat warning |
| T6 cancel | Playwright MCP | 3/3 vs 1/3 | Network status visible; no retry prompt |
| Tool-result bytes per run | agent-browser | 3,525 vs 5,158 | Terse CLI output (but more requests) |
| Controller p95 | agent-browser | 884 vs 1,236 ms | Schlub's T1 tail (scroll-to-find) |

## Recommendations

Nothing below has been implemented. They are ordered by evidence and risk. None trades correctness for efficiency, and the first two make Schlub more correct.

| # | Change | Evidence | Expected effect | Risk |
| --- | --- | --- | --- | --- |
| 1 | **Exclude Schlub's own scrolling from verification.** Take an expectation's "before" sample after actionability scrolling, immediately before input, or exclude scroll positions that Schlub itself changed. | T8 ×3: false `verified` | No false "verified". The model's report matches reality | Low; add a fixture where scrolling is the only change |
| 2 | **Keep the reason and the last observed value in an unmet expectation's error**: why it was undecidable (ambiguous, with candidates), the value `textEquals` last saw, and the action's own read-back (`fill`'s value). | T3 ×7, T1 s2; documented contract | T3 recovers in one request instead of three failed fills | Low; restores documented behaviour |
| 3 | **Separate "delivered" from "unknown".** When the dispatch guard proved the input reached the intended element and only the expectation failed, answer `effect: dispatched` with an `expectation_unmet` code and a clear instruction not to resend. Keep `outcome_unknown` for input whose delivery is uncertain. | T6 duplicate cancels; 7 under-claimed successes | Fewer repeated writes and fewer false failure reports | Medium: an error-model change across adapters and docs; needs review against D10 |
| 4 | **Fail fast on expectations that cannot be decided by waiting** (an ambiguous target, a ref that changed meaning), instead of waiting out the deadline. A condition that is merely false keeps its full deadline. | T1 s2 (5 s); any ambiguous expectation | Saves the whole deadline per case | Low |
| 5 | **Show form state in semantic views**: text field values (never password fields, truncated, marked as page content), and checked and selected state where it is not shown already. | T3; both competitors show values | T3 parity with Playwright | Low to medium: token cost per observation must be measured |
| 6 | **Report what an action caused on the network**: same-origin requests started within the settle window, as method, path without the query string, and status. | T6/T7/T8 have no visible result; Playwright T6 | Gives evidence where the page shows none, and fewer retries | Medium: privacy and redaction review, bounded size |
| 7 | **Revise the server instructions and agent guide.** Use `expect` when the page shows a result. Never resend a write that was delivered or whose outcome is unknown; report instead. Use `within` (not `hasText`) to pick a button in a row. | 19 timeouts; 2 duplicate-write runs; 2 `not_found` and 3 `invalid_request` from schema misuse | Fewer wasted requests | Low; measure, because instructions cost tokens on every request |
| 8 | **Make collapsed `select` options non-targets** (no refs), or route a click on one to `select`. | T4 ×2, 10 s each | Removes a dead end | Low |
| 9 | **Return the changes with actions when asked, and make that cheap**: measure `return: "delta"` as the default for writes against observe-after-act. | 94 observes vs 59 acts | Fewer requests | Medium: token trade-off; measure first |
| 10 | **Benchmark protocol:** add the measures used above to the summary (passed but reported failed; runs with a repeated write; time spent in verify timeouts). Add fixture variants of T6/T7/T8 that show a result, to separate "the tool cannot see it" from "the page shows nothing". Then run a powered comparison: more seeds and a second model. | This analysis was done by hand | Decisions based on power, not anecdotes | Model usage cost |

Recommendations 1 and 2 are defects against Schlub's own documented behaviour. 3–9 are agent-usability changes for your review, as requested. Measure each against this baseline with `bench/jobs.sh` on its own commit.

## Method

`runs.jsonl` gives outcomes and tokens. Error codes, wait times and repeated writes were extracted from every transcript. All 13 failed runs, and the runs that passed but were reported as failed, were read in full. The scripts used are local helpers (they read transcripts that stay local). The counts above can be recomputed from the transcripts in `target/bench/a151d8b/agent/transcripts/` or from the archive kept with the lab builds.

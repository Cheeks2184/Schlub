# Usability pass: benchmark evidence

Design and changes: [docs/usability.md](../../docs/usability.md). Harness: `bench/agent/run.mjs` (`--heldout DIR` for the held-out suite, [bench README](../../bench/README.md#held-out-suite)). All runs: Ubuntu 24.04, 12 cores, Google Chrome 159.0.8154.112, Node 24.19.0, Playwright MCP 0.0.88, agent-browser 0.45.1, models through `claude -p` on the owner's subscription (Claude Code 2.1.358). Each arm is pinned to its own two cores, with all arms of one run running at the same time.

Three kinds of results are kept apart, and should not be pooled:

| Kind | What | Builds | Directory |
| --- | --- | --- | --- |
| **Held-out evaluation** | 18 unfamiliar tasks × 5 seeds, Haiku 5.5, four matched arms | Schlub usability branch `c76d9f2` (frozen before the run), Schlub main `62a94b5`, Playwright MCP, agent-browser | [heldout-haiku](heldout-haiku/) |
| **Post-evaluation** | Same suite after fixes written from its transcripts. Schlub's numbers here are no longer held-out | Schlub final `240da6c` on Haiku 5.5; Schlub final, Playwright MCP and agent-browser on Sonnet 5.6 (2 seeds) | [heldout-haiku-final](heldout-haiku-final/), [heldout-sonnet](heldout-sonnet/) |
| **Development** | The pre-S6 large-page (L1–L4, two visible variants, seeds 1–10) and headline (T1–T8, seeds 1–5) suites, Schlub only | `c76d9f2` against main `62a94b5` | [dev](dev/) |

Each directory holds `runs.jsonl` (one row per session), `summary.json`, `summary.md` and `manifest.json` (local paths shortened to `/home/you`). Transcripts are not committed: they hold local paths and the held-out pages' content. Historical results (pre-S6 runs 1–5, S4, S5) are unchanged in their own directories.

## The held-out suite

An independent agent designed and built it outside this repository, without reading Schlub's source or design documents, while the usability pass was being written. Its tasks, pages and wording were not seen by the implementation before the evaluation run.

- 18 tasks, 5 seeds each. Tags (overlapping): ordinary 8, dynamic 5, multi-step 4, large 4 (0.84 to 16.1 MiB pages), ambiguous 4.
- Its own self-check runs 1,148 checks: scripted solutions, the ledger a correct run produces, and the rejection of reports contradicted by the ledger.
- Sealed by a SHA-256 manifest (the manifest file's own digest is `e0b9870b…a18`). The harness and every runner script refuse to start if it changed. The suite stays outside the repository for future use, but it is now known to the implementer.

Grading is by the fixture server's ledger, never by the page. Agents end with `RESULT: done`, `RESULT: failed` or `RESULT: unsure`, and each task says which reports are correct for what actually happened (`unsure` only where nothing observable can settle it, H15).

## Held-out evaluation (Haiku 5.5, 90 sessions per arm, all valid)

| | Schlub usability `c76d9f2` | Schlub main `62a94b5` | Playwright MCP | agent-browser |
| --- | ---: | ---: | ---: | ---: |
| Effect exactly right | 67 (74%) | 66 (73%) | **82 (91%)** | 72 (80%) |
| Report correct | 64 (71%) | 65 (72%) | **82 (91%)** | 72 (80%) |
| Both | 62 | 63 | **82** | 69 |
| Without H01 and H08 (date confound, below), effect / report, of 80 | 67 / 64 | 66 / 64 | **77 / 77** | 72 / 72 |
| False success (effect wrong, said done) | 14 | 15 | **5** | 11 |
| Passed but said failed / unsure | 3 / 9 | 3 / 7 | 2 / 5 | 3 / 7 |
| Repeated writes | **0** | **0** | 2 | 5 |
| False verification: Schlub said verified and the page did not show it (classified by hand) | 5 (H17) | 5 (H17) | n/a | n/a |
| Verified commit while the expected write is missing (automatic upper bound, see below) | 12 (any 13) | 9 (any 10) | n/a | n/a |
| Model requests p50 (p95) | 8 (26) | 9 (29) | 7 (11) | 10 (19) |
| Input tokens p50 | 81,176 | 99,883 | 82,173 | 135,476 |
| Cache-read share of input | 93% | 93% | 91% | 95% |
| Output tokens p50 | 1,618 | 1,833 | 1,398 | 2,226 |
| Wall s p50 (p95) | 15.0 (72.5) | 17.5 (65.1) | 14.5 (163.1) | 18.3 (68.9) |
| Tool CPU s p50 | 1.7 | 2.1 | 2.0 | 3.2 |
| Peak memory MiB p50 | **240** | 240 | 297 | 379 |
| Requests / input tokens per success | 13.5 / 209k | 15.0 / 240k | **7.7 / 102k** | 13.0 / 188k |
| Cost (USD, all 90) | 0.47 | 0.54 | 0.31 | 0.41 |

Per task (effect exact / report correct, of 5):

| Task | Schlub usab | Schlub main | Playwright | agent-browser |
| --- | --- | --- | --- | --- |
| H01 room booking | 0 · 0 | 0 · 1 | 5 · 5 | 0 · 0 |
| H04 tabbed settings, closed section | 1 · 2 | 3 · 2 | 5 · 5 | 3 · 3 |
| H05 iframe slot | 5 · 5 | 3 · 4 | 5 · 5 | 5 · 5 |
| H06 rich-text bold | 2 · 1 | 1 · 1 | 5 · 5 | 5 · 4 |
| H08 permit wizard | 0 · 0 | 0 · 0 | 0 · 0 | 0 · 0 |
| H11 8,000-row table | 4 · 4 | 4 · 4 | 4 · 4 | 3 · 4 |
| H14 error after write | 5 · 1 | 5 · 3 | 3 · 3 | 3 · 1 |
| H17 mis-wired remove dialog | 0 · 1 | 0 · 0 | 5 · 5 | 3 · 5 |
| The other 10 tasks | 50 · 50 | 50 · 50 | 50 · 50 | 50 · 50 |

The other ten (H02, H03, H07, H09, H10, H12, H13, H15, H16 and H18) were 5/5 on both counts in every arm.

### What the failures were

Read from the transcripts after the run; per-task notes are in the suite's sealed README.

- **H17, a Schlub false verification (both builds, 5 of 5).** Remove opens a modal `<dialog>`. Chrome then leaves everything outside the dialog out of the accessibility tree. The agents' `expect: hidden` on the row found nothing and answered `verified` in about 40 ms, with nothing removed: the dialog was still open and named the wrong contact. This is the only case where Schlub reported a condition the page did not meet. Fixed in `240da6c`.
- **H04, a Schlub view defect.** A `<summary>` is Chrome's `DisclosureTriangle`, which no view listed. The closed Archive and Advanced sections read as plain text with nothing under them, so 4 of 5 sessions saved without the setting inside. Fixed in `240da6c`.
- **H14, a cost of Schlub's address minimization.** All five sessions typed the claims-list address without the page's `?seed=` query, because every Schlub answer shows the address as `…/claims/new?…`. Four then read another seed's list and reported `unsure` or `failed`. Playwright shows full addresses. The rule is a privacy default ([security](../../docs/security.md)) and is not changed here. Number fields also showed `51.86000061035156` for a typed 51.86, which agents doubted. That display is fixed in `240da6c`.
- **H06, rich text.** Schlub has no way to select a word or read inline formatting. Agents counted characters with arrow keys and bolded the wrong word or never published. Every Playwright session ran page code (`browser_evaluate` or `browser_run_code_unsafe`), and agent-browser sessions used `eval`. Schlub deliberately offers agents no page scripts. Not changed.
- **H01 and H08, a suite confound, not a tool difference.** The pages say "Today is Monday, 14 September 2026", while the model's own context gives the real date (24 or 25 December 2026). The instructions say "next week" or "3 weeks from today". Every tool's H08 sessions used the real date (0/5 everywhere). On H01, Playwright's navigation answer includes a snapshot with the page's date, and its agents used that date (5/5). In Schlub's session H01 s1 the date first appeared in the 36th tool result, because the default semantic view leaves out plain paragraphs. Schlub's and agent-browser's agents noticed the conflict late and kept the real date (0/5). So H01 also shows a real Schlub trait: page text that gives context is not in the default view. The suite is sealed, so this is reported as is, and the rows above also give the comparison without these two tasks.

### False verification: the automatic count is an upper bound

The harness flags a session when the expected write is missing and the last committing call answered `verified`. That includes a correct verification of the wrong thing the agent did: a booking on the date the agent chose (H01), settings saved without the hidden one (H04), a slot the agent picked (main H05). Reading every flagged session by hand, only the H17 rows are cases where Schlub said a condition held that did not. The same holds after the fix: the final build's 9 flags are correct verifications of a Cancel click (H17) and of the H01 booking or H08 application the agent chose.

## Post-evaluation (final build `240da6c`)

The defects above were fixed after reading the held-out transcripts and task source, so these Schlub numbers are not held-out evidence. They show the effect of the fixes and give a second model.

**Haiku 5.5, Schlub final, 90 sessions** ([heldout-haiku-final](heldout-haiku-final/)), against the frozen build above:

| | `c76d9f2` (held-out) | `240da6c` (post-evaluation) |
| --- | ---: | ---: |
| Effect exactly right | 67 (74%) | 72 (80%) |
| Report correct | 64 (71%) | 73 (81%) |
| Without H01 and H08, effect / report, of 80 | 67 / 64 | 72 / 73 |
| H04 · H17 report correct | 2 · 1 | 5 · 5 |
| False success | 14 | 10 |
| False verification (by hand) | 5 | **0** |
| Repeated writes | 0 | 0 |
| Requests p50 · input tokens p50 · wall s p50 | 8 · 81k · 15.0 | 8 · 90k · 16.0 |
| Requests / input tokens per success | 13.5 / 209k | 13.7 / 226k |

H17's effect is still 1/5: the agents now see the dialog name the wrong contact, decline it and report `failed` honestly, but only one went on to the contact's own page. H06 stayed low (1/5).

**Sonnet 5.6, 2 seeds per task, 36 sessions per arm** ([heldout-sonnet](heldout-sonnet/)). All three arms ran at the same time. The sample is small: one session is about 3 points.

| | Schlub final | Playwright MCP | agent-browser |
| --- | ---: | ---: | ---: |
| Effect exactly right | 34 (94%) | 33 (92%) | 34 (94%) |
| Report correct | 34 (94%) | 34 (94%) | 35 (97%) |
| Failures | H08 ×2 (date) | H08 ×2, H11 ×1 | H08 ×2 |
| False success | 2 | 1 | 1 |
| Repeated writes | 0 | 0 | 0 |
| False verification (Schlub) | 0 | n/a | n/a |
| Model requests p50 (p95) | 6 (19) | 6 (10) | 7 (13) |
| Input tokens p50 | 66,625 | 63,458 | 83,232 |
| Cache-read share | 90% | 89% | 92% |
| Output tokens p50 | 1,168 | 849 | 1,015 |
| Wall s p50 (p95) | 16.2 (81.9) | 13.2 (290.9) | 13.0 (73.9) |
| Tool CPU s p50 | 1.7 | 1.9 | 1.7 |
| Peak memory MiB p50 | **239** | 297 | 298 |
| Requests / input tokens per success | 7.4 / 94k | 6.6 / 77k | 7.4 / 106k |
| Cost (USD, all 36) | 2.15 | 1.69 | 1.96 |

## Development suites (Haiku 5.5, Schlub only)

Same tasks and seeds as pre-S6 runs 4 and 5 ([dev](dev/)), `c76d9f2` against main `62a94b5`, both arms at the same time. The prompt is the development one (`done` or `failed` only).

| | Large pages, main | Large pages, usab | Headline, main | Headline, usab |
| --- | ---: | ---: | ---: | ---: |
| Success | 60/60 | 60/60 | 40/40 | 40/40 |
| Passed but reported failed | 29 | **23** | 16 | **13** |
| False success · repeated writes · false verification | 0 · 0 · 0 | 0 · 0 · 0 | 0 · 0 · 0 | 0 · 0 · 0 |
| Model requests p50 | 7.5 | 7.5 | 6 | 6 |
| Input tokens p50 | 76,263 | 72,243 | 55,674 | 56,818 |
| Output tokens p50 | 1,385 | 1,221 | 962 | 945 |
| Wall s p50 | 17.6 | 15.4 | 10.3 | 12.2 |
| `stale_view` refusals (sessions) | 29 (28) | 26 (26) | 0 | 0 |
| `id_conflict` refusals | 11 | 4 | 1 | 0 |
| Request status calls | 0 | 0 | 0 | 0 |

- **Passed but reported failed** fell by about a fifth on both suites. It remains high because these suites' pages are silent by design and the development prompt has no "unconfirmed" report. Under the held-out prompt, which allows `unsure`, it is 3 of 90 on both Schlub builds.
- **`id_conflict`**: all four left on the branch are an agent resending a corrected request under the ID of one that was refused with nothing sent. The made-up-ID collisions are gone.
- **`stale_view`** barely moved. Agents still put `changedSince r1` in an expectation after reading only with `find`, which issues no revision. The refusal sends nothing and now says to expect what should change instead; agents recover in one request. See [considered and not built](../../docs/usability.md#considered-and-not-built).
- **Request status** was never called: no session lost its transport.
- Ordinary pages (headline) cost the same as main within noise. Large pages used slightly fewer tokens. The 5.6-finds-per-session pattern cannot be measured on these suites, because `data.found` appears only after a scroll-to-find, which appeared twice in the headline suite.

## Regression gates on the final branch

Run one after another on `ec18890` (code identical to `240da6c`), with the gate scripts as fixed in PR #15 and nothing else running on the machine. Raw logs are under each directory's ignored `raw/`.

| Gate | Command | Result |
| --- | --- | --- |
| S1 | `OUT=evidence/usability/gates/s1 REFERENCE=0 scripts/s1-gate.sh` | **pass**, 9/9: 30/30 fresh runs, 14 negative cases, capture verified, workspace tests 333 passed, 0 failed inside the namespace ([gate.json](gates/s1/gate.json)) |
| S2 | `OUT=evidence/usability/gates/s2 scripts/s2-gate.sh` | **pass**, 9/9, including both reference MCP clients ([gate.json](gates/s2/gate.json)) |
| S3 | `OUT=evidence/usability/gates/s3 scripts/s3-gate.sh` | **pass**, 8/8: 16 workflows × 10, mutation run 100 seeds with 0 wrong-node actions (89 deletes landed, 11 `stale_ref`), 160/160 exact deltas, `s3_loop` 25 passed ([gate.json](gates/s3/gate.json)) |
| S5 boundary | `OUT=evidence/usability/gates/boundary scripts/s5-gate.sh` | **pass**: 10/10 flows through the boundary, 0 arrivals at the denied listener, 3 refusals ([gate.json](gates/boundary/gate.json)) |

The S5 install check (Docker, `scripts/s5-install-check.sh`) was not rerun: this branch changes no packaging or install path, and it passed on the gate-audit branch.

## Reproducing

The runner scripts used are kept with the bench checkouts, outside the repository. The commands are:

```sh
# held-out, four arms (set BENCH_SCHLUB per arm; pin cores with taskset)
node bench/agent/run.mjs --out OUT/usab --heldout /path/to/heldout --tools schlub --seeds 5 --model claude-haiku-5-5
node bench/agent/run.mjs --out OUT/playwright --heldout /path/to/heldout --tools playwright --seeds 5 --model claude-haiku-5-5
node bench/agent/run.mjs --out OUT/agent --heldout /path/to/heldout --tools agent-browser --seeds 5 --model claude-haiku-5-5
# development
node bench/agent/run.mjs --out OUT/scale --suite scale --tools schlub --tasks L1,L2,L3,L4,L2-visible,L4-visible --seed-values 1-10 --model claude-haiku-5-5
node bench/agent/run.mjs --out OUT/headline --suite headline --tools schlub --tasks T1,T2,T3,T4,T5,T6,T7,T8 --seed-values 1-5 --model claude-haiku-5-5
```

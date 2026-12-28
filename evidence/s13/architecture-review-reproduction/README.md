# Reproducing the architectural review's central findings

2026-12-27. The [review](https://github.com/Cheeks2184/Schlub/blob/t3/s13-architecture-review/docs/s13-architecture-review.md) (branch `t3/s13-architecture-review`, `001350c`, not on main) rests on two findings. The maintainer asked for both to be reproduced independently before any redesign. **Both are reproduced.** No model was run, and no sealed or evaluator file was read.

1. **The default view hides plain text and does not say so.** `observe` with `view: "semantic"` leaves out paragraphs, plain boxes and table cells, and still answers `omitted: 0, truncated: false`.
2. **After an action, plain-text results are not shown.** Not in the answer, not in the read the answer recommends, and not in the next default read. Candidate A (PR #21) also states that the page showed nothing.

## Setup

| Item | Value |
| --- | --- |
| Browser | Google Chrome 159.0.8154.112, headless, Linux x86-64 |
| `main` | Release build of `82ff282` (same `src/` as the baseline `9ac3c8f`) |
| `A` | Release build of `6284831`, candidate A (same `src/` as the sealed candidate `c4730b5`) |
| `extracted` | Release build of `5bd660b`, the [correctness changes](../../../docs/s13.md#correctness-changes) |
| Other tools | Chrome DevTools MCP 1.17.0, Playwright MCP 0.0.88 |

## 1. The review's own probes

`node probes/probe.mjs <main> <A> <chrome-devtools-mcp> <playwright-mcp> -` from the review's `evidence/architecture-review/`, unchanged. The `extracted` row is a second run with that build in place of `main`. It counts which of each page's facts appear in each reply. Rows: [review-probes.json](review-probes.json).

| Build | Facts in the default read, of 29 | Results shown after a click, of 5: answer / next read / default read 1.2 s later | Results in the text view, of 5 |
| --- | ---: | ---: | ---: |
| Schlub main | 7 | 0 / 0 / 0 | 5 |
| Schlub A | 7 | 0 / 0 / 0 | 5 |
| Schlub extracted | 7 | 0 / 0 / 0 | 5 |
| Chrome DevTools MCP | 29 | 0 / 3 / 5 | — |
| Playwright MCP | 29 | 3 / 4 / 4 | — |

**Against the review's record.** For the four tools it ran, every page and every step shows the same number of facts. Sizes differ by at most 5 bytes in 12,046, from the digits of elapsed times.

`probes/silence.mjs` on A reproduces the false sentence: "The page showed no message or visible change after the input", while the page's text reads "Tax code must have nine digits. Nothing was saved." That probe needs the view A adds to a navigation, so it cannot test the other builds. The next one does.

## 2. A second probe, written separately

[independent.mjs](independent.mjs) shares no page, client or helper with the review. It puts one sentence in one kind of element at a time. Ground truth comes from no browser tool: the page posts its own `innerText` to the probe's server before and after the click. The click carries `expect: changedSince`, which is what Schlub offers for "did anything happen". Rows and answers: [independent.json](independent.json).

```sh
OUT=independent.json node independent.mjs main=PATH A=PATH extracted=PATH      # about 40 s for three builds
```

The page showed both sentences in all 15 rows. `omitted` was 0 in all 15.

| Element | In the default read | After the click, in the recommended delta and the next default read | In the text view |
| --- | --- | --- | --- |
| Paragraph, plain box, table cell | No, on all three builds | No, on all three builds | Yes |
| `role=status`, heading (controls) | Yes, on all three builds | Yes, on all three builds | Yes |

The two controls matter: the same sentence in the same place is found when it has a role. The probe is not blind. The view filters by role.

**What each build said about a click whose result was a paragraph:**

| Build | Answer to the unmet `changedSince` |
| --- | --- |
| main | "…the expected result did not appear within 4960 ms…" The delta lists only a focus change, with no caveat |
| A | "The page showed no message or visible change after the input" (false; also for a plain box) |
| extracted | "`changedSince` compares one view, which does not hold all of the page's text, so the page may have changed without it: `observe` with view "text" shows its text." The delta carries the same note |

## Discrepancies and additions

- **None on the central findings.**
- **The false claim is not only A's.** On main, the review's `widgets` page answers the recommended delta with `unchanged: true` while it shows "Plan chosen: Team". No caveat goes with it. The correctness branch adds one to every delta.
- **"Default read" is a convention.** `observe` has no default view: a call without `view` is refused. Both probes use `semantic`, which the server's instructions recommend.
- **A shows a changed table cell** in its answer to a click (its `outcome-evidence` list includes cells), though still not in its reads. The review's five result pages have no such case.

## Limits

These pages were written to test a known mechanism. They show that it exists, and how it behaves on one browser and one host. They do not show how often real sites depend on plain text, or what a model does with either answer. The review's plan for that is its E1 and E2, which were not started.

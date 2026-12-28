# Architecture review probes (2026-12-27)

Model-free evidence for the [architecture review](../../docs/s13-architecture-review.md). No model, no account and no public site was used. These are not benchmark results.

The implementation agent reproduced the two central findings with these probes and with a separate one ([record](https://github.com/Cheeks2184/Schlub/blob/98f2da8/evidence/s13/architecture-review-reproduction/README.md)). Corrections to the review are in its [section 11](../../docs/s13-architecture-review.md#11-after-the-review).

| File | Content |
| --- | --- |
| [probes/pages.mjs](probes/pages.mjs) | Eleven synthetic pages (and two destination or frame pages), with the facts a person can read, the controls, and for five of them one action and its result |
| [probes/probe.mjs](probes/probe.mjs) | Opens, reads, clicks and reads again with each tool, and records which facts appear and the reply's bytes |
| [probe-results.json](probe-results.json), [probe-replies.md](probe-replies.md) | Its results and every raw reply |
| [probes/slips.mjs](probes/slips.mjs), [near-misses.md](near-misses.md) | Twelve constructed near-miss calls against Candidate A |
| [probes/silence.mjs](probes/silence.mjs), [silence.md](silence.md) | A visible error that Candidate A reports as "no message or visible change" |
| [probes/mock-page-view.mjs](probes/mock-page-view.mjs), [mock-page-view.md](mock-page-view.md), [mock-page-view.json](mock-page-view.json) | A throwaway renderer of the proposed view, and its output. Not product code |
| [probes/readonly-script.mjs](probes/readonly-script.mjs), [readonly-script.md](readonly-script.md) | Whether Chrome refuses scripts with side effects |
| [probes/power.mjs](probes/power.mjs), [power.md](power.md) | How many tasks a sealed run needs, estimated from published intervals. Added 2026-12-28 for the plan |

## Setup

| Item | Value |
| --- | --- |
| Schlub main | `82ff282`, locked release build |
| Schlub Candidate A | `6284831` (PR #21), locked release build, defaults |
| Chrome DevTools MCP | 1.17.0, `--headless --isolated`, usage statistics and CrUX lookups off, as in the benchmark |
| Playwright MCP | 0.0.88, `--headless --isolated --sandbox`, as in the benchmark |
| Browser | Google Chrome 159.0.8154.112, headless, sandbox on |

```console
node probes/probe.mjs <schlub-main> <schlub-a> <chrome-devtools-mcp.js> <playwright cli.js> <agent-browser or ->
node probes/slips.mjs <schlub-a>
node probes/silence.mjs <schlub-a>
node probes/mock-page-view.mjs <playwright-core directory>
node probes/readonly-script.mjs <playwright-core directory>
```

The scripts need the tools already installed. They install nothing and rewrite the result files here.

## Results

Totals over the eleven pages (29 facts, 18 controls, 5 actions):

| Tool | Facts in the reply to opening | Facts in the default read | Controls named | Bytes, opening | Bytes, default read | Result in the action reply | In the next read | In a default read 1.2 s later |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Schlub main | 0 | 7 | 14 | 3,092 | 8,954 | 0 | 0 | 0 |
| Schlub Candidate A | 7 | 7 | 14 | 11,000 | 8,950 | 0 | 0 | 0 |
| Chrome DevTools MCP | 0 | 29 | 17 | 1,523 | 14,847 | 0 | 3 | 5 |
| Playwright MCP | 0 | 29 | 17 | 2,797 | 20,416 | 3 | 4 | 4 |

The sketch of the proposed view: 29 of 29 facts, 17 of 18 controls with a handle, 9,768 bytes.

Schlub's fuller reads, which an agent must ask for by name (identical facts on both builds; bytes from Candidate A):

| Read | Facts | Bytes | Result shown 1.2 s after the action | What is missing |
| --- | ---: | ---: | ---: | --- |
| `view: semantic, interactive: false` | 22 of 29 | 17,043 | not tested | All cells of a table without controls, text past the size limit, link queries |
| `view: text` | 25 of 29 | 11,215 | 5 of 5 | Frame text, link queries, and every handle |

Every default read by Schlub reported `"omitted":0` and `"truncated":false`.

### By page

Facts in the default read, then whether the action's result ever appeared:

| Page | Facts | Schlub main | Schlub A | Chrome DevTools MCP | Playwright MCP |
| --- | ---: | ---: | ---: | ---: | ---: |
| booking | 5 | 0 | 0 | 5 | 5 |
| dashboard | 5 | 0 | 0 | 5 | 5 |
| table | 5 | 5 | 5 | 5 | 5 |
| plainTable | 3 | 0 | 0 | 3 | 3 |
| article | 3 | 0 | 0 | 3 | 3 |
| widgets | 2 | 0, result never shown | 0, result never shown | 2, result shown | 2, result shown |
| inlineError | 1 | 1, result never shown | 1, result never shown | 1, result shown | 1, result shown |
| inlineResult | 1 | 0, result never shown | 0, result never shown | 1, result shown | 1, result shown |
| toast | 1 | 1, result never shown | 1, result never shown | 1, result shown | 1, result shown |
| newPage | 1 | 0, result never shown | 0, result never shown | 1, result shown | 1, result shown |
| frame | 2 | 0 | 0 | 2 | 2 |

## Limits

- The reviewer wrote the pages after reading Schlub's view code, to test a suspected blind spot. They show that it exists, not how often real pages trigger it.
- "Shown" means the text appears in the reply. It does not mean a model would use it.
- A control counts when its name appears in the reply. Only the sketch's count requires a handle on the same line.
- Schlub's calls use its documented defaults. The fuller reads an agent could ask for are listed separately.
- The next read follows the click at once, so slow results can be missed by any tool. "Later" is 1.2 s after that.
- Timings are not compared. The tools ran side by side on a busy host.
- agent-browser is absent: its binary had not finished downloading.

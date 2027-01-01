# Architecture review after the S13 sealed confirmation

**Status: approved by the maintainer on 2026-12-27, with changes.** [D18](decisions/D18-page-interface.md) records the decisions, and the plan now lives in the [roadmap](roadmap.md#s13b--page-interface), the [S13b handoff](s13b.md) and the [benchmark page](benchmarks.md#s13b-experiments). Where they differ from this page, they apply. Sections 1 to 10 are the review as submitted. [Section 11](#11-after-the-review) lists what was confirmed, corrected and changed. **E1 does not support the ranking in section 4:** it found needed text missing in only 7% to 10% of struggling sessions.

An independent review of main `82ff282` and of [PR #21](https://github.com/Cheeks2184/Schlub/pull/21) at `6284831`. It changes no code, benchmark, gate, roadmap or existing PR. No model was run. Of the sealed evaluation, only the [published aggregates](../evidence/s13/sealed-rescore/README.md) were read.

## 1. The short answer

**Schlub's engine is worth keeping. The page it shows agents is not good enough, and S13 optimized around that.**

By default Schlub answers "what is on this page?" with a list of controls, headings and status regions. Ordinary text is left out, and the same answer says `"omitted":0,"truncated":false`. After a click, the reply and the read Schlub recommends next have the same blind spot. An agent can click Save, be refused by a plain red sentence, and be told by Candidate A that "the page showed no message or visible change".

On eleven synthetic pages written for this review:

| Tool | Page facts shown by the default read | Bytes of those reads | Click results ever shown by the reply, the next read or a later default read |
| --- | ---: | ---: | ---: |
| Schlub main | 7 of 29 | 8,954 | 0 of 5 |
| Schlub Candidate A | 7 of 29 | 8,950 | 0 of 5 |
| Chrome DevTools MCP 1.17.0 | 29 of 29 | 14,847 | 5 of 5 |
| Playwright MCP 0.0.88 | 29 of 29 | 20,416 | 5 of 5 |
| Throwaway sketch of the view proposed here | 29 of 29 | 9,768 | not built |

The last row matters most. A complete page in plain text costs about what Schlub's incomplete page costs in JSON. The compactness was not buying much.

**Verdicts**

- **Viability: yes, conditionally.** With Opus, Schlub is within one session in 100 of every other tool. Its engine, dispatch guard, stale-reference checks and refusal to repeat writes are sound. With weaker models it is behind, and that is the audience the product is for.
- **Is the approach fundamentally flawed?** The observation and call layer is. The engine and the safety model are not. The evidence justifies redesigning the first and does not justify a rewrite.
- **PR #21: do not merge as it stands.** Merge its correctness fixes separately, keep two small behavior changes, and rebuild the other two on a complete page view ([section 5](#5-disposition-of-pr-21)).
- **Roadmap: insert a page-interface stage before S14.** Making public sites reachable through a view that hides their text would spread the problem ([section 8](#8-development-sequence-and-roadmap)).
- **What would prove this review wrong** is stated for every hypothesis, starting with one aggregate question the evaluator can answer without a new model run ([E1](#7-experiments)).

### How evidence is labelled

| Label | Meaning |
| --- | --- |
| **Aggregate** | Published totals of the corrected sealed evaluation, or of an earlier published run |
| **Experiment** | A model-free probe made for this review ([method, raw replies and limits](../evidence/architecture-review/README.md)) |
| **Source** | Read in the code of the exact version named |
| **Docs** | The project's own documentation, not checked by running it |
| **Judgment** | Inference. Not measured |

## 2. What the sealed evaluation does and does not say

**Aggregate**, 100 sessions per cell, from the [corrected report](../evidence/s13/sealed-rescore/report/sealed-report.md):

| Measure | Candidate A | Pre-S13 control | Playwright MCP | Chrome DevTools MCP | agent-browser |
| --- | ---: | ---: | ---: | ---: | ---: |
| Success, Haiku | 90 | 92 | 98 | 99 | 91 |
| Success, Opus | 97 | 98 | 98 | 98 | 98 |
| Success, Luna | 68 | 65 | 79 | 83 | – |
| Correct final report, Haiku | 82 | 89 | 100 | 98 | 99 |
| Correct final report, Opus | 95 | 95 | 100 | 100 | 100 |
| Sessions with a recovery loop, Haiku | 29 | 20 | 8 | 11 | 23 |
| Sessions with a recovery loop, Opus | 16 | 16 | 0 | 4 | 9 |
| Sessions with a recovery loop, Luna | 18 | 14 | 3 | 5 | – |
| Sessions that hit the call limit, Haiku | 8 | 4 | 0 | 0 | 0 |
| Requests per success, Haiku | 12.82 | 10.78 | 7.35 | 8.56 | 9.86 |
| Result bytes per success, Haiku | 14,000 | 10,413 | 15,845 | 68,917 | 7,733 |

Four readings follow.

1. **The gap is about weak models on unfamiliar pages, and it predates S13.** The control trails Chrome DevTools MCP by 7 points on Haiku (interval −15 to −1) and 18 on Luna (−34 to −3). The [first held-out suite](../evidence/usability/README.md) showed the same shape: 67 of 90 against Playwright MCP's 82. Two independently written suites agree, so noise is an unlikely explanation.
2. **Candidate A did not fix it and cost more.** Success against the control is not separable from zero on Haiku (−2, interval −8 to +3). Requests per success rose by 2.04 (interval +0.87 to +4.07).
3. **Loops and wrong reports are the clearest signal, because Opus shows them too.** Opus loops in 16 sessions with Schlub and in none with Playwright MCP. A strong model finishes anyway. A weak one runs out of calls.
4. **Bytes are not the cost that matters.** Chrome DevTools MCP returned about five times Schlub's result bytes on Haiku and needed fewer requests, less time and fewer failures. It did use far more tokens than Playwright MCP (174k against 95k per success), so "more context is free" would be the wrong lesson too. Playwright MCP is the better target: near-top success at the lowest measured token cost.

**Limits.** Twenty tasks give wide intervals: one Opus session separates the builds. Tags overlap and hold as few as 15 sessions. The aggregates show where Schlub loses and cannot show why. The causes in section 4 are therefore hypotheses, however clear the mechanism is.

## 3. Competitive analysis

This extends the [2026-12-24 survey](competitive-analysis.md), which covers features, licences and platforms. The question here is narrower: why might another interface suit a weaker model better?

### Chrome DevTools MCP 1.17.0

| Aspect | What it does | Evidence |
| --- | --- | --- |
| Page state | The whole accessibility tree as indented text, one line per node, static text included, frames included. Handles are kept for the same node across snapshots | Source `TextSnapshot.js`, Experiment |
| Getting a page | Navigation returns only the address. The agent must call `take_snapshot`. It costs a turn and is always the same turn | Experiment |
| Actions | Flat calls: `click {uid}`, `fill {uid, value}`, `fill_form`. One `fill` handles text, choices and checkboxes | Source `tools/input.js` |
| After an action | Waits for a possible navigation and for the page to stop changing (100 ms quiet, 3 s cap), then answers in one sentence. A snapshot is attached only on request | Source `WaitForHelper.js`, Experiment |
| Errors | One plain sentence: `Element uid "9_4" not found on page 1.` | Experiment |
| Way out | `evaluate_script` runs any function, with handles as arguments | Source `tools/script.js` |
| Cost | 38 tools and 38,292 bytes of definitions, no server instructions. This version also requires a `pageId` on page tools | Experiment |

**Why it suits weaker models (judgment).** Nothing about it is clever. There is one way to look and one obvious argument per action. Looking always shows everything, so a careless read is still a sufficient one. Its replies make no claims an agent must interpret. It is not a design to copy wholesale: it says nothing when a click had no effect, has 38 tools, spends the most tokens, and offers unrestricted page script.

### Playwright MCP 0.0.88

**Experiment and Source.** Its snapshot includes all text and marks clickable boxes that have no role (`[cursor=pointer]`). Its strongest idea is the action reply: a diff of the page.

```diff
-     - paragraph
+     - paragraph [ref=f6e9]: Tax code must have nine digits. Nothing was saved.
```

That one reply did what Schlub's `changes`, `check` and `expect` together did not. The full snapshot goes to a file, with the diff inline when it is at most 4,000 characters (**Source** `response.ts`). After a navigation only the link came back, so the agent still pays for one read. It waits 500 ms after an action, then for the requests the action started, up to 5 s. It had the lowest tokens per success of any tool measurable on Haiku, and on Opus.

### agent-browser 0.45.1

**Docs and Source; not run here.** This is the closest relative of Schlub's design, which makes it informative. Its shipped guide, which the benchmark gives to the agent, recommends `snapshot -i`, "interactive elements only", as the preferred read. Its MCP server defaults to the same filter. After an action the change is shown only if the agent asks with `--observe`.

It is also the only other tool that struggled on Haiku: 91 successes and 23 looping sessions, against 98 or 99 and 8 to 11 for the two tools that show the whole page (**Aggregate**). That fits H1 and H2 below. It does not prove them: its losses are mostly on large pages (14 of 20), it did well on `context` (14 of 15), and it differs in many other ways.

### Others

| Tool | Relevant design | Evidence |
| --- | --- | --- |
| Anthropic's API browser tool | `read_page` returns the accessibility tree as text, every visible element by default, with "interactive" as an opt-in filter. Page script is **off by default** for security | Docs ([reference](https://platform.claude.com/docs/en/agents-and-tools/tool-use/browser-use-tool)) |
| Stagehand, Browserbase | `act`, `observe` and `extract` use a model inside the library. This conflicts with Schlub's no-embedded-inference rule. Browserbase's value is hosted browsers, which is a different product | Docs ([README](https://github.com/browserbase/stagehand)) |
| browser-use 1.0 | "No longer picks one action per step from a DOM dump". The model writes Python against the browser in a persistent session | Docs ([migration note](https://github.com/browser-use/browser-use/blob/main/MIGRATING.md)) |
| dev-browser | Short scripts plus compact snapshots | Docs ([README](https://github.com/SawyerHood/dev-browser)) |
| WebMCP | Pages declare their own tools. Playwright MCP and agent-browser already list them | Source and Docs. Worth watching, not worth building yet |

Two directions are visible. One shows the page as text and keeps actions simple. The other hands the model a programming environment. Schlub follows neither. The second suits strong models, needs a capable sandbox and conflicts with Schlub's guarantees. The first fits its identity.

**Not examined:** Codex, Cursor, VS Code, Gemini and ChatGPT's built-in browser tools, the official Claude in Chrome schemas, Vibium and Lightpanda. The [earlier survey](competitive-analysis.md) covers some of them.

### Published research

Read in the papers' own tables. None tests Schlub or an effect-verifying interface.

| Finding | Bearing |
| --- | --- |
| Raw HTML (57k tokens) against an accessibility tree (7k), 330 tasks: Claude Sonnet 4.6 rose from 52.4 to 67.0, while gpt-oss-20b fell from 46.4 to 27.6 ([arXiv 2604.01535](https://arxiv.org/html/2604.01535)) | **A warning.** Much richer input helps strong models and hurts most weaker ones |
| Cutting the tree bluntly to 5k tokens took GPT-4.1 from 53.6 to 44.5. Pruning by a model that knew the goal cost almost nothing, and took Qwen3-235B from 27.0 to 38.2 ([arXiv 2510.03204](https://arxiv.org/abs/2510.03204)) | What matters is not dropping what the task needs. Schlub cannot know the goal without a model, so it should not drop silently |
| In a system built for a 32B model, removing its page-observation layer cost 17.6 points and removing compound actions 9.7 ([arXiv 2606.10423](https://arxiv.org/html/2606.10423)) | Structured pages and multi-step calls help small models |

Together they support a complete, tidy, moderate-sized text page. They do not support maximum richness.


### What Schlub has that they do not

- **Repeated writes: none on Haiku or Opus**, against 1 for Playwright MCP and 2 for agent-browser on Haiku. On Luna, 1 against 4 and 2. The counts are small, but the mechanism is deterministic. (**Aggregate**)
- **Almost no false verification**: 1 session in 300 with Candidate A and 4 in 300 with the control, all but one of the five on Luna. The rivals make no such claim to check. (**Aggregate**)
- **Handles that refuse to act on a different element**, a private browser pipe, exact origin grants, one small binary and no telemetry. (**Source**)

None of this requires a sparse view or strict grammar. That is the key design fact: **the guarantees live in the engine, while the friction lives in the interface.**

## 4. Root causes, ranked

Two confidence figures are given, because they differ: that the mechanism is real, and that it explains a large part of the gap.

| # | Hypothesis | Mechanism | Share of the gap |
| --- | --- | --- | --- |
| H1 | The default view hides the page's text and does not say so | Proven | Medium to high |
| H2 | After an action, the agent is not shown what happened | Proven | Medium to high |
| H3 | The call format is unfamiliar and unforgiving | High | Medium |
| H4 | Development fixtures hid H1 and H2, so tuning rewarded the wrong thing | High | Explains the lost gains, not the gap itself |
| H5 | There is no way out when the built-in reads do not fit | High | Medium to low |
| H6 | Cautious wording causes hesitation and wrong reports | Low to medium | Low to medium |
| H7 | Weaker models know the other interfaces from training | Unknown | Unknown |

### H1 · The default view is a control list, not a page

**Source.** `src/browser/view.rs` admits interactive roles and a short context list (heading, alert, status, dialog and similar, line 101). Static text enters only with `interactive: false` (line 223). Skipped text is not counted in `omitted`.

**Experiment.** On the booking page the default read leaves out today's date, "Rooms on floor 3 are closed for painting", the price and the date rule. On a small price table with no buttons it returns the heading alone. On a page of clickable cards it returns the heading alone, although the cards can be clicked.

**The fuller reads do not repair it.** `interactive: false` shows 22 of 29 facts and drops every cell of a plain table: `named_by_ancestor` (line 256) discards text that a named cell carries, although the cell is not in the view either. `view: "text"` shows 25 of 29 and gives no handles, no frame text and no link queries. No single Schlub read showed everything.

**Against it.** Agents can ask for the text view, and strong models do well. On the `context` tag (15 sessions) Luna scored 10 with A, 11 with Playwright MCP and 13 with Chrome DevTools MCP, so context alone does not explain Luna's gap.

### H2 · The agent acts, and is not shown the result

**Experiment.** Five pages, one click each, with the result in plain text. Neither build showed the result in the action's reply, in the `check` read it recommends, or in a default read 1.2 seconds later. Only `view: "text"` showed it, and nothing in the reply suggests that view. Candidate A returned `"changed":true,"changes":{"items":[]}`: something changed, and we will not say what.

With an expectation set, A's wording is false: *"The page showed no message or visible change after the input"*, while the page displays an error ([record](../evidence/architecture-review/silence.md)). Even `changedSince`, the condition meaning "anything changed", stayed false, so the action ended as `outcome_unknown` after 2.3 seconds. The journal (`outcome.rs`) records live regions, state attributes and elements with certain roles. A plain sentence in a paragraph is none of these. When a click opens another page, A also returns no view of it, because orientation runs only on `navigate`.

This predicts what the aggregates show: loops, extra requests and wrong reports, for strong models as well as weak ones.

**Against it.** Chrome DevTools MCP's action reply shows nothing either, and it did best. So the reply itself is not the whole story. What it has is an obvious next read that always contains the answer. The combination of a silent reply *and* a blind next read is the likely fault.

### H3 · The call format asks too much

A task needs `kind`, `view`, `target` with exactly one selector type, `expect` as a typed condition, `revision`, `since`, `effect` and `check`. The equivalents elsewhere are `click {uid}` and `take_snapshot {}`.

**Experiment.** Of twelve plausible near-miss calls, written by the reviewer, nine were refused ([list](../evidence/architecture-review/near-misses.md)). Opening a page with only a `url`, reading with no arguments, `{"kind":"click","ref":"e12"}` and `fill` with `value` all fail. Some messages expose Rust types (`expected struct WireSelector`). Asking for "Save" when the page has one "Save supplier" waits two seconds, or ten before S13, and does not mention it.

**Aggregate.** The longest run of consecutive errors on Haiku is 8 for A and 6 for the control, against 2 for either MCP rival.

**Against it.** The near misses are constructed, and their real frequency is not known here. Agents also handle parts of the format well.

### H4 · The development suites could not see the problem

**Source.** Every development variant that shows its result does so in a `role=status` line (`bench/tasks.mjs`, line 203), one of the few text roles Schlub's default view includes. The suites therefore tested the one kind of page on which the blind spot is invisible.

**Aggregate.** On development tasks Schlub led every arm. On both sealed suites it trailed on Haiku. S13's development gains (23% to 41% less wall time, almost no loops) disappeared or reversed. Four of the last five changes on the branch repaired regressions the same pass had introduced, which is what tuning to a narrow suite looks like.

### H5 · No way out

**Aggregate.** Chrome DevTools MCP agents used a "workaround", mostly page script, in 45 of 100 Haiku sessions and 47 of 100 Opus sessions, and succeeded 99 and 98 times. Schlub scored zero workarounds. The benchmark counts that in Schlub's favour. It may equally mean that a stuck Schlub agent had nothing left to try.

**Against it.** This is a correlation. agent-browser's 27 workaround sessions on Haiku went with 91 successes.

### H6 · Cautious wording

**Aggregate.** In the last development run Opus reported correctly in 0 of 10 sessions on one page that shows its result, against 10 of 10 for the control. That page contradicts itself, earlier runs ranged from 1 to 9 of 10, and the S13 record considers the "unsure" reports accurate, so this is weak evidence. On the sealed suite, correct Haiku reports fell from 89 to 82. In the baseline, 189 unconfirmed outcomes cost 1,990 seconds of waiting.

Honest uncertainty is right. A paragraph about it on every unconfirmed write is not, and most of it is unnecessary once the agent can see the page.

### Assumptions the brief asked about

| Question | Answer |
| --- | --- |
| Do compact observations deprive agents of context? | Yes, demonstrably. How much failure this causes needs [E1](#7-experiments) and [E3](#7-experiments) |
| Would richer default snapshots reduce total inference? | Probably, up to a limit. Playwright MCP's results are the best evidence for it, and the published HTML results show the limit. The sketch suggests Schlub can be richer without being larger |
| Too many browser-specific abstractions? | In the agent's face, yes. In the engine, no |
| Do verification requirements cause hesitation or loops? | Partly. The larger problem is verification that cannot see the page's answer |
| Aligned with models' tool training? | Unknown. Flat calls are cheap to test |
| Enough flexibility for unfamiliar problems? | No |
| Are higher-level capabilities useful and found? | `batch`, `when` and cursors had 0% use. Agents used 4 of 12 tools. Unused features should leave the default list |
| Can browser-side work remove reasoning steps? | Yes: page after open, change after action, whole forms in one call, table extraction |
| Do development benchmarks encourage overfitting? | Yes (H4) |
| Do architectural constraints limit unnecessarily? | Two do: "text is optional" and "no script, ever" |

## 5. Disposition of PR #21

**Recommendation: selectively adopt. Do not merge unchanged.** Split the correctness work into its own PR against main, and leave the interface experiments on the branch as evidence.

| Change | Kind | Decision | Reason |
| --- | --- | --- | --- |
| Table extraction: unknown columns reported once with the headers, header rows excluded, case-insensitive headers, checkbox cells read as state | Correctness | **Retain, merge now** | Previously returned nulls or blanks that agents read as data. Deterministic tests |
| Scroll-to-find returns the item's current handle | Correctness | **Retain, merge now** | Every such answer on a virtual list carried a stale handle |
| Refusals that name the faulty part, the new-ID note, "a refused batch ran no step", candidates in a heading's section | Correctness of messages | **Retain, merge now** | True, short, and they point to the fix |
| Checkbox marks in the text view | Correctness | **Retain, merge now** | The text view lost state |
| `quiet-stop`, target not found | Behavior | **Retain, on by default** | Nothing was sent, so stopping after 2 s of quiet is safe. Add near matches to the message |
| `quiet-stop`, expected result missing | Behavior | **Revise** | Stopping early is reasonable. Doing so while saying nothing was shown is not. Adopt once the reply can show plain text |
| `single-copy` | Transport | **Retain, on by default** | Removes a duplicate. Keep the operator switch for clients that read only `structuredContent` |
| `orient` | Interface | **Revise, off until then** | The right idea carrying the wrong view. It must include text and also run when a click opens a page |
| `outcome-evidence` | Interface | **Revise, off until then** | The right idea with a narrow filter. Record changed text, not chosen roles |
| The sentence "The page showed no message or visible change" | Defect | **Remove. Blocks any merge that enables it** | Shown to be false in the probe |
| `changedSince` ignores plain text | Defect | **Fix with the page view** | It is offered as the general check for "something happened", and missed a visible error |
| `budget_exceeded` on an expectation reading as "the click worked" | Defect | **Fix before merge** | A known false-success path on Luna, already recorded in the PR |
| `compact-tools` | Interface | **Decline** | It produced duplicate writes on Haiku. Section 6 replaces the idea |
| `strict-expect` | Interface | **Decline** (already dropped) | It added refusals and did worse |
| Benchmark harness, evidence and records | Records | **Retain** | Coordinate with the infrastructure work in progress |

**Interactions.** Two pairs reinforce each other's faults:

- **`orient` with the control-only view.** It removed the agent's own first read (35 of 42 sessions down to 5 of 42 for Luna in development). That read was the moment an agent might have asked for text. The orientation looks complete, so fewer agents look further.
- **`quiet-stop` with `outcome-evidence`.** One stops waiting sooner. The other then states with confidence that nothing appeared.

**Confidence.** High on the correctness items and the two defects. Medium that `orient` and `outcome-evidence` will help once revised: the sealed run tested the package, not its parts, and no arm isolates them.

## 6. What the best local browser toolkit looks like

Five principles, in order:

1. **Show the page.** Every reply that lands on a page shows its text, with handles on what can be operated. If anything is cut, say what and how to get it.
2. **After every action, show what changed.**
3. **Let agents call it the way they already expect to.** Flat arguments, one obvious tool per intent, forgiving where forgiveness is safe.
4. **Keep safety in the engine, invisible until needed.** Handle checks, origin grants, no repeated writes and honest effects cost the agent nothing on the ordinary path.
5. **Offer one bounded way out** for pages nobody predicted.

### Alternative A · An honest page in the current interface (incremental)

Keep the twelve tools and the typed calls. Make the default view include text, merge table rows into lines, mark clickable elements without a role, count what is left out, and base `orient`, `changes` and `delta` on it.

Clickable detection needs no page script. Chrome's `DOMSnapshot` reports `isClickable`, and the [sketch](../evidence/architecture-review/mock-page-view.md) used it to find all four role-less controls on the widgets page.

### Alternative B · A page-first tool surface on the same engine (recommended)

A plus a new MCP projection: flat calls and plain-text replies. JSON-RPC, the CLI and the Rust client keep today's typed contract, which programs want and models do not.

| Tool | Arguments | Notes |
| --- | --- | --- |
| `open` | `url`, or `back` / `reload` | Returns the page |
| `read` | optional `part`, `more` | No arguments means the page |
| `click` | `ref` or `text` | Returns the change, or the new page |
| `fill` | `fields: [{ref, value}]`, optional `submit` | Text, choices, checkboxes and dates. Returns each stored value and any error |
| `press` | `key`, optional `ref` | |
| `find` | `text` | Matches with their surroundings and handles |
| `extract` | `rows`, `fields` | Kept, for tables and lists |
| `query` | `script` | Read-only (Alternative C) |
| `tabs` | optional `switch`, `close` | |
| `respond` | dialog or upload answer | Named by a reply only when needed |

A session, as a sketch:

```text
> open {"url": "http://localhost:8080/suppliers/new"}

New supplier  /suppliers/new
# New supplier
Suppliers are checked overnight.
[1] textbox "Name" = Aldgate Paper
[2] textbox "Tax code" = 77-1
[3] button "Save supplier"

> click {"ref": 3}

Clicked [3] button "Save supplier". The page changed:
+ Tax code must have nine digits. Nothing was saved.

> fill {"fields": [{"ref": 2, "value": "123456789"}], "submit": 3}

[2] "Tax code" = 123456789
Clicked [3] button "Save supplier". Now on another page:
Supplier 88  /suppliers/88
# Aldgate Paper
Saved. Waiting for the overnight check.
[4] link "Back to suppliers" -> /suppliers
```

The same first click in Candidate A today, shortened:

```json
{"ok": true, "effect": "dispatched", "data": {"changed": true, "changes": {"items": [], "requests": 0}, "check": {"since": "r7", "view": "delta"}, "navigated": false}}
```

**How the guarantees survive**

| Guarantee | In the new surface |
| --- | --- |
| Never act on a different element | Handles keep their fingerprints. A stale one is refused, and the reply shows the current page |
| Never repeat an uncertain write | Request IDs are generated and tracked by the adapter. The caution appears only when delivery is truly uncertain: "This may already have been sent. Do not repeat it." |
| Honest effects | "Clicked … the page changed" states what was seen, and never "succeeded". The typed effect stays in the JSON-RPC, CLI and Rust answers |
| Explicit checks | `expect` stays in the typed contract and as an optional argument, no longer the expected path |
| Strict names | Case and spacing are ignored when one element matches. A partial name is refused at once, naming the candidates and their handles |
| Untrusted content | One marker per reply, not one per node |

**Large pages.** Fill a budget of about 8 KB with the outline and the first parts, then state what is left: `… 14 more sections, 212 rows. read {"part": "Orders"} or find`. The number is a starting point for [E3](#7-experiments).

### Alternative C · A read-only way out

The [agent-native review](agent-native-review.md) and [D17](decisions/D17-replacement-readiness.md) reject agent script because it "removes every guarantee". That is right for ordinary script and too broad in general. Chrome can evaluate a script and refuse it if it could have side effects.

**Experiment.** With `throwOnSideEffect` in an isolated world, nine of nine useful reads ran (table rows, sums, computed style, link addresses). All thirteen attempts to change the page, store data, navigate or reach the network were refused, with no request made ([results](../evidence/architecture-review/readonly-script.md)).

**This is promising and not yet a security argument.** Twenty-two cases are not a proof. A script can read things Schlub withholds: password fields, hidden text and cookies visible to the page. It needs a time and size limit, the same withholding rules, an operator switch, exclusion from authenticated sessions, and the independent review. If those rules cannot be enforced, extend `extract` instead.

### Alternative D · Put Schlub's guards in front of an existing tool

Stop building an interface. Run Playwright MCP or Chrome DevTools MCP inside Schlub's network boundary, and add only policy and handle checks.

This deserves honest consideration, because the interface is where Schlub loses. It would reach parity fastest and shed most maintenance. It would also give up the single small binary, honest effect states and control over the page view, add Node.js, and follow someone else's weekly releases. **Not recommended now. It becomes the leading option if B fails its gate** ([stop rule](#stop-rule)).

### Comparison

| | A · Honest page | B · Page-first surface | C · Read-only script | D · Wrap a rival |
| --- | --- | --- | --- | --- |
| Addresses | H1, H2 | H1, H2, H3, H6 | H5 | H1, H2, H3, H5 |
| Work | Small: view, change record, budgets | Medium: A, plus one adapter and its tests | Small in code, large in review | Medium, then permanent upkeep |
| Memory and size | Unchanged | Unchanged | Unchanged | Adds a Node.js process |
| Compatibility | The default view changes | MCP tool names change. Other adapters do not. The old list stays as a preset for one release | Additive, off by default | A new product |
| Complexity over time | Slightly lower | Lower for agents. Two projections until the old one retires | One more sensitive path | Lower code, less control |
| Main risk | Not enough for weak models | Two surfaces linger | Data exposure | Identity and dependence |

**Recommendation: A, then B on top of it, with C tested separately.** A is a prerequisite for B, and measuring them in turn shows which one matters. Do not add tools beyond the table above: agents ignore most of the current ones.

## 7. Experiments

In priority order. Those marked **model** need separate authorization. Baselines are Haiku figures for the pre-S13 control unless stated.

| | Question | Design | Accept if | Reject if |
| --- | --- | --- | --- | --- |
| **E1** | Did hidden text cause the sealed losses? (H1, H2) | No new runs. The evaluator, not an implementer, counts two totals over the existing Schlub transcripts: failed or looping sessions, and those in which a needed fact or result was on the page and in no Schlub reply before the failure or loop. Only the two totals per arm are published | At least 50% | Below 25%. Then H1 and H2 are not the main cause: run E4 before building B |
| **E2** | Is a complete view affordable? (H1) | Model-free. At least 40 pages written by someone who has not read Schlub's view code, scored against a DOM oracle | At least 98% of visible text and 95% of operable elements with handles, nothing cut without saying so, median bytes no more than Playwright MCP's snapshot | Bytes above 1.5 times Playwright MCP's |
| **E3** | Does showing the page help? (H1, H2) | **Model.** Haiku and Luna on new development tasks. Three arms: main, main with the complete view, and that plus changes after actions | Loop sessions fall by at least half (20 to 10 or fewer), correct reports reach 97%, requests per success fall with the interval excluding zero | Loops fall by less than a quarter. Then H2 is wrong, or something else dominates |
| **E4** | Does the flat surface help beyond that? (H3) | **Model.** The E3 winner under the current calls, against the same engine under surface B | Malformed or refused calls halve and requests per success fall with the interval excluding zero | No difference. Then keep the current tools and ship A alone |
| **E5** | Is short wording better? (H6) | **Model.** Added to E4 as a wording switch, on pages that do and do not show a result | Correct reports rise with no more false successes or repeated writes | Any rise in repeated writes |
| **E6** | Does the way out rescue sessions? (H5) | **Model**, after a security design. B with and without `query` | Used in at least 15% of sessions, and success rises on tasks the built-in reads do not fit | Used but no better, or any withheld value is exposed |
| **E7** | Does it generalize? | **Model.** A new sealed suite, once, at the stage's close | The gate below | – |

E1 is cheap and could overturn this review, so it should come first. It uses the consumed sealed suite and discloses only totals, but whether to allow it is the maintainer's decision.

### Method changes

These are proposals for the next stage. They leave S13's gate and record alone, and none touches the infrastructure fixes in progress.

1. **Write development pages the way the web is written.** Results in plain paragraphs, clickable boxes without roles, tables without buttons, unlabelled fields, copy next to controls. Ban any fixture convention that matches a role list in the code under test.
2. **Add a visibility check to continuous integration.** For each fixture, every fact the task needs and every result must appear in some default reply. This would have caught H1 and H2 at no model cost.
3. **More tasks, fewer seeds.** Intervals here are set by the number of tasks. Forty tasks at two or three seeds say more than twenty at five.
4. **Use a gate that a good tool can pass.** "Zero false successes in 100 sessions" failed every tool on Haiku, including Chrome DevTools MCP at 99% success. "Lower bound above −2 points" fails on a single lost session: Candidate A missed it on Opus with 97 against 98. Proposed: false successes no higher than the best rival's, a margin of −5 points on at least 40 tasks, and loops and requests per success as co-primary measures. Set it before the suite is sealed.
5. **Rename "workaround" to "used page script" and report it neutrally.** It is not evidence of failure.
6. **Keep token counts for sessions stopped at the call limit.** Record usage per request. Eight missing sessions made tokens per success unmeasurable for Candidate A on Haiku.
7. **Three tiers of evidence.** Development (tune freely), a rotating unseen set (run per candidate, then moved to development), and a sealed set (once per stage).

## 8. Development sequence and roadmap

**S14 and S15 should not start as planned.** S14 step 2 (reader view) and S15 step 3 (form facts) are partly the same work as the page view, and would otherwise be built on the present one.

| Order | Work | Change from the [current plan](roadmap.md#delivery-order) |
| --- | --- | --- |
| 1 | **S13 close.** Record the gate as failed. Merge the correctness PR | PR #21 is split |
| 2 | **S13b · Page interface** (new). E1, E2, Alternative A, E3, Alternative B, E4 and E5, then E7 | Inserted. Its gate blocks S14's agent-facing work |
| 2, in parallel | **S14 review package.** The threat model and address matrix for the public-web relay, and the independent review | Brought forward: it depends on an outside reviewer and not on the interface |
| 3 | **S14 · Public web and blockers.** The reader view shrinks to "main content first" on the page view | Mostly unchanged |
| 4 | **S6 reduced · One screenshot tool.** Viewport or element. No annotation, comparison or streaming yet | Brought ahead of S15. Canvas pages and icon-only controls cannot be read otherwise, and every rival has it |
| 5 | **S15 · Forms, collections and page data.** Form facts move into S13b's `fill`. Collections stay | Smaller |
| 6 | **S7, the rest of S6, S8, S9, S12** | Unchanged |

**Why not public reach first?** Reach is Schlub's largest functional gap, and it would be the right first choice if the interface were sound. It is not, and public pages have more plain text and fewer proper roles than the fixtures.

**What to stop:** tuning reply wording against T1–T8 and L1–L4, adding conditions and options to `act`, and treating bytes per reply as a goal.

### Stop rule

*Not adopted. D18 replaces it with a [reconsideration checkpoint](decisions/D18-page-interface.md#reconsideration-checkpoint).*

If B, after one round of development, is still behind the best rival on Haiku by more than 5 points on a fresh unseen set, stop investing in a separate agent interface. Then choose between Alternative D and a narrower product: a safe engine for programs through the CLI, JSON-RPC and Rust client.

## 9. Handoff to the implementation agent

Nothing here is authorized until the maintainer approves it. Finish the infrastructure, documentation and intermittent-test work first.

1. **Do not merge PR #21 as it is.** Leave its branch intact as evidence.
2. **Open a correctness PR from main** with the rows marked "Retain, merge now" in [section 5](#5-disposition-of-pr-21), and `quiet-stop` for missing targets with near matches in the message. `single-copy` may join it. Exclude `orient`, `outcome-evidence`, `compact-tools` and `strict-expect`. Run the locked build, tests and the S1, S2, S3 and boundary gates.
3. **Reproduce the two central findings** with [`probe.mjs`](../evidence/architecture-review/README.md) before designing anything. If you cannot, stop and say so.
4. **After approval, build Alternative A behind an operator switch**, in this order:
   - Text in the default view, in document order. Fix `named_by_ancestor` so text is dropped only when its ancestor is itself shown.
   - `omitted` and `truncated` that count everything left out.
   - Rows as single lines. Role-less clickable elements through `DOMSnapshot`. Frame text. A label for icon-only controls.
   - A change record of added and removed text, reused by `changes`, `delta` and `changedSince`.
   - The new page in the reply whenever an action navigates.
5. **Turn the probe pages into deterministic regression tests**, then have someone else write the E2 pages.
6. **Request authorization for E3** with a run plan. Build B only after E3 is read.
7. **Do not** change effect states, dispatch guards, origin policy or the ledger. Do not add an embedded model or a planner. Do not read sealed tasks or transcripts.

**Decisions needed from the maintainer**

| | Decision | Recommendation |
| --- | --- | --- |
| 1 | Split PR #21 as in section 5 | Yes |
| 2 | Insert S13b before S14's agent-facing work | Yes |
| 3 | Allow the evaluator to publish E1's two totals per arm | Yes |
| 4 | Start the public-web security review in parallel | Yes |
| 5 | Reopen D17's ban on agent script for the read-only form only, as a design study | Yes, with no commitment to ship |
| 6 | Adopt the stop rule | Yes |

## 10. Limits of this review

- The probe pages were written by the reviewer after reading Schlub's view code, and they target the suspected weakness. They prove the mechanism. They do not measure how common it is on real sites. That is what E1 and E2 are for.
- The proposed view's 9,768 bytes come from a sketch with no revision, no trust marker and no budget logic, on eleven small pages.
- agent-browser was not run here, because its download did not finish. The published research was read selectively, not surveyed.
- Whether JSON or plain text is easier for weaker models is assumed here, not shown. No controlled comparison was found.
- Only headless Chrome 159 on one Linux host was used.
- No confidence figure in section 4 is a measured probability.

## 11. After the review

Added 2026-12-28, after the maintainer's decision.

**Confirmed.** The implementation agent reproduced both central findings on main `82ff282`, on PR #21 and on PR #26: every page and step gave the same number of facts. A second probe, sharing nothing with this one, found the same with one sentence in one kind of element at a time ([record](../evidence/s13/architecture-review-reproduction/README.md)).

**Corrected**

| This review said | Correction |
| --- | --- |
| "Default read" | `observe` has no default view and refuses a call without one. The probes use `semantic`, which Schlub's instructions recommend |
| The false "no message or visible change" is a defect of Candidate A | Main has a quieter form: `unchanged: true` with no caveat on a page that had just answered. PR #26 adds the caveat |
| Neither build shows a plain result in the action's reply | Candidate A does show a changed table cell there. The five result pages had no such case |
| "Almost no false verification: 1 session in 300 and 4 in 300" | The audit examined all five. Each had correctly verified an earlier step and never reached its write. None was a false claim by Schlub |
| A −5 point margin on at least 40 tasks is a gate a good tool can pass (section 7) | Not reliably. A tool equal to its rival would pass in about 25% to 62% of runs. About 61 to 188 tasks are needed for 80% ([estimate](../evidence/architecture-review/power.md)) |
| Schlub shows 7 of 29 facts, the sketch 29 of 29 | Two of the 29 are the contents of link queries, which Schlub withholds by policy and the sketch printed. As page text the comparison is 7 of 27 against 27 of 27. The finding stands. S13b does not change the policy |
| E3 judges the page view by recovery loops, "from 20 to 10 or fewer" | Those figures come from the sealed suite, and a loop is two refused calls in a row, which the call format affects more than the view. E3 now looks first at browser calls per success, against the control in its own run |
| E5 compares two wordings with a model | Repeated writes are too rare for that. It is now a scripted check |
| E1 needs two totals | It also needs the same share among sessions that did *not* struggle. Otherwise hidden text may look like a cause when it is only common |
| H1 and H2 explain a "medium to high" share of the gap (section 4) | Not in the sealed run. [E1](benchmarks.md#e1--did-the-text-reach-the-agent) found needed text missing in 7% to 10% of struggling sessions. The faults are real. E1 does not support that share. It is association, not cause. Added 2027-01-01 |
| "Below 25%, run E4 before building B" | E4 needs B. The [handoff](s13b.md#stopping-points) now says: finish A's corrections, then test a thin version of B |

**Changed in planning**

- The complete page becomes a new view, `page`. This review would have changed what `semantic` returns, which would have surprised programs.
- Plain text needs its own protection against page text that imitates Schlub's lines. This review missed that ([R8](s13b.md#requirements)).
- `isClickable` can miss lists where one parent handles every click. A comparison with the pointer-cursor rule comes first.
- Surface B is built without `query`.

**Already done elsewhere**

| Recommendation | Where |
| --- | --- |
| Correctness changes, honest notes, near matches, early stop for a missing target, one copy of each result | [PR #26](https://github.com/Cheeks2184/Schlub/pull/26), merged |
| Grading repairs, one suite contract, preflight before any sealed run, bench tests in CI | [PR #24](https://github.com/Cheeks2184/Schlub/pull/24), merged |
| The intermittent dialog failure, which was a product defect | [PR #25](https://github.com/Cheeks2184/Schlub/pull/25), merged |
| S13's gate recorded as not met | [Audit](../evidence/s13/sealed-rescore/README.md) and main's status page |

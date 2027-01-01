# Development state

**S1–S3, the S3 follow-up, S4a (recovery and scale) and S4b (target lifecycle) are approved.** S4b was approved on 2026-12-23, including its documented focus-event ordering deviation, and is merged through PR #9 after the review fixes recorded below. S4a was approved on 2026-12-23 and merged in PR #8 at `34661d0` after two fixes from its automated review ([PR #8 review](docs/s4a.md#pr-8-review)); CI passed on the merged commit. PR #6 merged at `0ec726e` after final S3 approval. It preserved the official [pre-focus benchmark](evidence/s3/bench/analysis-a151d8b.md) at `a151d8b` and fixed [foreground focus](docs/decisions/D14-foreground-focus.md). Current use remains limited to controlled sites, synthetic data and a disposable single page. See the [agent guide](docs/agent-guide.md). S4a's experiments stay disabled by default pending model-driven evaluation.

**Roadmap approved.** [D15](docs/decisions/D15-product-scope.md) sets the v1 boundary. [D16](docs/decisions/D16-authenticated-browsing.md) makes authenticated research a conditional objective. Both private sign-in and delegated access stay disabled until separately qualified. S10 and S11 are retired. No release is authorized by this record.

**S4 benchmark run** (2026-12-23, against the merged S4b build `0ef8047`, Claude Haiku 5.5, [analysis](evidence/s4b/bench/analysis-0ef8047.md), [D12](docs/decisions/D12-whole-task-comparison.md)). 255 sessions, all valid, $0.74. On the headline tasks Schlub completed 24/24 at 5.42 requests and 53,168 tokens per success, against 21/24, 7.76 and 77,296 at the official baseline `a151d8b`. Playwright MCP completed 21/24 at 5.76 and 60,159, agent-browser 19/24 at 10.16 and 120,973. Schlub had no repeated write and no false verification. Large pages remain the main gap (Schlub 10/18, Playwright MCP 14/18). `write-delta` saved 0.33 requests per headline task (confidence interval excludes zero) but is not adopted pending a targeted rerun; `scoped-reads` showed no benefit. Neither experiment is enabled.

**S4b approved.** Target lifecycle ([record](#s4b-record-2026-12-23), [design and measurements](docs/s4b.md)): several tabs and windows with a confirmed foreground, popups, close and crash, dialogs, history, frames (including out-of-process ones), service workers, refused pickers and permissions. The guaranteed focus ordering and the refusal of input during unresolved transitions are preserved. Its open frame and evidence limits are tracked in [issue #10](https://github.com/Cheeks2184/Schlub/issues/10). A page dialog in the front tab no longer blocks leaving that tab. That product defect was behind an intermittent S4b test failure ([issue #23](https://github.com/Cheeks2184/Schlub/issues/23), [cause and fix](docs/s4b.md#a-dialog-in-the-tab-in-front-issue-23)).

**S4c approved and merged** in [PR #11](https://github.com/Cheeks2184/Schlub/pull/11) (`1c6faf0`, 2026-12-24). CI passed on the PR head and on main after the merge. Automated review of the PR found three issues, all fixed with regression tests in `0a30d85`: file collection now honours the request deadline, file requests observe cancellation (an interruption after dispatch is `outcome_unknown`), and a print reserves its quarantine space and record before it starts ([review](docs/s4c.md#pull-request-review)). Transfers ([record](#s4c-record-2026-12-23), [design](docs/s4c.md), [file grants](docs/file-grants.md), [evidence](evidence/s4c/README.md)). They comprise operator file grants fixed at launch, uploads, downloads into a private quarantine, collection into one granted folder, cancellation, `downloadComplete`, and print to PDF without protected values. All three gates pass on `1c6fa25`. The branch also enforces S4b's focus hand-over, which a gate run showed had only been observed, and it fixes a session loss on binary uploads that dated from S1.

**S5 approved and merged** in [PR #12](https://github.com/Cheeks2184/Schlub/pull/12) (`ddb3013`, 2026-12-24) after its follow-up work ([record](#s5-approval-follow-up-2026-12-24), [S5 record](#s5-record-2026-12-23), [design and measurements](docs/s5.md), [evidence](evidence/s5/README.md)):

- **The local-mode WebSocket gap is closed.** A connection relay admits only granted loopback destinations, and a profile preference stops WebRTC UDP ([D4](docs/decisions/D4-host-boundary.md) point 6). Its independent review is a release prerequisite.
- **CI failures traced and fixed at their causes**, together with a cleanup defect. CI on the merge commit then failed once more in a test of the same kind (a cancellation signal at a fixed time from spawn), fixed the same way ([details](docs/s5.md#intermittent-test-failures-after-the-s4c-merge)).
- **Every gate passes** on `0344af2`. The automated security review of the PR found nothing.

**Follow-up work done, for the maintainer's review.**

- The targeted `write-delta` benchmark: no benefit as built, so it is not adopted ([report](evidence/s5/bench/write-delta-87b32d2/README.md)).
- The pre-S6 optimization branch was approved subject to review and **merged** in [PR #14](https://github.com/Cheeks2184/Schlub/pull/14) (`62a94b5`, 2026-12-24) after three review fixes (`adfc9ce`: readable-text search, text-node targets, find budgets). CI passed on the PR and on main ([record](#pre-s6-optimization-item-5), [design](docs/optimization.md), [evidence](evidence/pre-s6/README.md)).
  - On large pages, against S5 main in the final matched run: 60/60 against 55/60, 7.83 against 12.90 requests and 81k against 157k tokens per session.
  - On ordinary pages it costs slightly more: 5.78 against 5.33 requests.
  - It also fixes an S3 defect: page activity reports never reached Schlub.

- **Gate audit** (2026-12-24, [record](evidence/gate-audit/README.md), [rules](docs/guide.md#gate-audit-2026-12-24)). The S1 gate now fails when the workspace tests it runs in the namespace fail (criterion `workspace_tests`). The other gates were audited for passes that a failed, skipped or empty step could produce, and 16 such conditions were fixed without changing an acceptance criterion. S1, S2, S3, the S5 boundary gate and the install check all pass on the branch.
- The gate audit is **merged** in [PR #15](https://github.com/Cheeks2184/Schlub/pull/15) (`f854fd0`). CI passed on the PR and on main.
- **Agent-usability pass and held-out benchmark** (2026-12-25, approved on 2026-12-25 and merged in PR #17 at `f9f4725` after four rounds of review fixes, each with a regression test; CI passed on main; [design](docs/usability.md), [evidence](evidence/usability/README.md)).
  - An independent agent built a sealed held-out suite: 18 unfamiliar tasks × 5 seeds, covering ordinary, large, dynamic, multi-step and ambiguous cases.
  - On it (Haiku 5.5, 90 sessions per arm) the usability build matched main (67 against 66 exact effects, 64 against 65 correct reports) with a fifth fewer tokens. Playwright MCP scored 82 and agent-browser 72. Schlub had no repeated writes, against 2 and 5.
  - The transcripts showed three Schlub defects, fixed after the evaluation in `240da6c` and labelled post-evaluation:
    - a row behind a modal dialog was verified as hidden, the evaluation's only false verification (H17);
    - closed `<summary>` sections were missing from views (H04);
    - number fields showed float noise.
  - With them, Haiku scored 72 effects and 73 correct reports with no false verification. On Sonnet 5.6 (2 seeds) the three tools were within one session (34, 33 and 34 of 36).
  - Remaining weaknesses: Haiku needs more requests per success than with Playwright (13.7 against 7.7); context text is not in the default view; addresses hide their query; there is no rich-text selection.
  - S1, S2, S3 and the S5 boundary gate pass on `ec18890` ([results](evidence/usability/README.md#regression-gates-on-the-final-branch)). The install check was not rerun.

S6 has not started. [D18](docs/decisions/D18-page-interface.md) splits it: S6a follows S14, and S6b follows S15.

**Agent-native review and D17 (2026-12-24 and 2026-12-25, planning only).** Branch `t3/agent-native-browser-review`, documentation only: no change under `src/`, no build, gate or benchmark run, browser tests inapplicable. The review asked whether Schlub can replace an agent's usual browser tools ([review](docs/agent-native-review.md), [competitive analysis](docs/competitive-analysis.md)). The maintainer approved its direction on 2026-12-25 with seven decisions, recorded in [D17](docs/decisions/D17-replacement-readiness.md). The plan is approved. **No implementation, model-driven run or release is authorized by it.**

- **Verdict: not yet.** Schlub had no false verification in any recorded run, and no surveyed tool documents effect verification or an enforced boundary. Most of those tools were never run here. Two things limit usefulness: Schlub cannot open a public site without a root-prepared boundary listing every origin, and the efficiency gate is not established on ordinary pages.
- **Figures corrected on 2026-12-25.** The first version of the review compared per-session means and called Schlub level with Playwright MCP on tokens and behind on requests. Per successful outcome, which the benchmark protocol and D17 require, Schlub used 5.33–5.78 requests and 52,346–56,685 tokens against 6.10 and 65,216, in runs that were not matched. That is a modest lead short of the gate, and no claim follows from it. Per session Playwright MCP used fewer requests (5.03) and less wall time (10.2 s against 14.2–17.2 s).
- **Agents use four of twelve tools.** `batch` and `extract` were never called on ordinary pages. The tool list is an estimated 38% of an ordinary session's input tokens.
- **Order approved then:** S13, S14, S15, S6, S7, S8, S9, S12, since changed by D18 ([delivery order](docs/roadmap.md#delivery-order)). Stage identifiers are unchanged.
- **Primary measure:** the [replacement benchmark](docs/benchmarks.md#replacement-benchmark). Success first, then blockers and workarounds, then inference per successful outcome. Planned arms: Claude Code with Haiku and with Opus, Codex with a GPT model, native integrations where testable.
- **Public-web mode:** one operator option without root if isolation is independently shown, the root-prepared boundary kept, and not enabled before an independent security review ([design](docs/security.md#public-web-mode-planned)). Public resource loading for local development is a separate explicit option.
- **Approved capabilities:** bounded traversal that honors `robots.txt` and site restrictions, structured form support, reader views, declared page data and developer-site diagnostics. Consent controls are identified and never activated.
- **Discoverability** is an acceptance requirement for every agent-facing change. Tool count and description size are hypotheses under the existing 16 KiB ceiling ([requirements](docs/roadmap.md#requirements-for-every-agent-facing-change)).
- **Reconciled** with the gate audit (merged, PR #15) and the usability pass and held-out benchmark (`t3/schlub-usability`, not merged). S13 redoes nothing from that pass and reuses its held-out harness. That branch's last commit (`240da6c`) records three fixes found by reading held-out transcripts, so the suite's consumption is recorded and S13's confirmation run needs fresh sealed tasks ([rule](docs/benchmarks.md#held-out-integrity)). The four `next` values missing from the result schema are the first build item of S13. Only the held-out suite's public summary was read.
- **Rejected or deferred** with reasons: stealth, challenge solving, automatic consent handling, an embedded model, agent-supplied script, borrowing the everyday browser, crawling, performance tooling, workflow replay.

**S13 increments 1 and 2 (2026-12-25, branch `t3/s13-turn-economy`, [progress](docs/s13.md#progress), [evidence](evidence/s13/README.md)).** Assigned by the maintainer to be done without a stop between them. No model-driven run was made.

- **Contract.** The result schema's `next` enum is built from the code's own list, with a test that fails if they drift (the only production change). Tool list: 12 tools, 14,914 bytes; 13 and 16,319 with a file grant.
- **Cross-build pairing** in `bench/compare.mjs --cross-build`. It reproduces every published pre-S6 mean and success count; the interval bounds are republished from the in-repo method, and no interval changes whether it excludes zero ([correction](evidence/pre-s6/README.md#setup)).
- **Replacement report** by published rule: one outcome class per run (correct stops apart from completions), blockers, workarounds, flow and worst case, inference per success with an estimated token split, selection rate per capability and arm, and the model gap.
- **Harnesses and baselines.** Codex (`codex exec`) beside Claude Code, on the same tasks and report, isolated from the operator's setup and checked offline against the real binary. Chrome DevTools MCP beside Playwright MCP and agent-browser. Every tool's version, entry hash and tool list pinned in the manifest. Native integrations probed: Claude in Chrome and the Codex app browser are not testable here.
- **Sealed suite 2**, written by an independent agent: 20 tasks × 5 seeds. Only its summary and stand-in aggregates were read. Suite 1 is development evidence.
- **Stand-ins** drive every tool on both harnesses end to end without a model. The Codex check found and closed three leaks of the operator's setup (personal skills, sub-agent tools, memory import).
- Write-delta and scoped-reads stay off. Rich-text editing is recorded as a [capability gap](docs/agent-native-review.md#rejected-and-deferred).
- **Checks** on `987bcbc` (main merged): workspace 337 passed, `npm test` 130 passed, fmt and clippy clean, S1, S2 and S3 gates pass. One intermittent test failure on the way is recorded in the [evidence](evidence/s13/README.md#checks).
- **Before the baseline** (approved and authorized 2026-12-25, [evidence](evidence/s13/README.md#before-the-baseline)). Arm C is GPT-6 Luna (`gpt-6-luna`, effort `medium`), in place of Astra. One tool-call limit holds on both harnesses. Jobs run only on subscription logins, report the allowance used apart from Claude Code's estimated cost, and stop on their own before a limit, overage or paid credits. The Codex allowance ran out on 2026-12-25 and reset before any Codex session ran, so no credits were used. Each session's transcript and row are also checked against the local login files' secrets: a match is redacted, the session is invalid and the job stops (the maintainer chose detection over a separate account). `npm test` 166 passed.

- **Merged.** Increments 1 and 2 in PR #18 (`9ed7ee8`), and the Codex approval and code-cell fixes the pilot probes found in PR #19 (`9ac3c8f`). CI passed on main.

**S13 development baseline (2026-12-26, main `9ac3c8f`, [evidence](evidence/s13/baseline/README.md)).** Pilot 33 of 33 valid, then 1,540 sessions on Haiku 5.5 and Opus 5.5 (Claude Code) and GPT-6 Luna (Codex), all valid, with no automatic stop. Subscriptions only: the Codex weekly window went from 4% to 6%, and Claude's 7-day window reset during the run, then rose 1% over 443 sessions. No credits or API billing were used.

- **Success:** Schlub 100%, 100% and 97.9% on the three arms. The best other tool reached 85.0% on Haiku (Chrome DevTools MCP), 98.6% on Opus and 95.7% on Luna (Playwright MCP). On large pages Haiku reached 60 of 60 with Schlub against 24 to 53 with the others.
- **Per success:**
  - Haiku with Schlub used 6.17 requests and 61,850 input tokens, against 8.18 and 94,836 with Playwright MCP.
  - Opus used 5.90 and 55,412, against 6.21 and 62,159.
  - Luna with Schlub used more tokens than with Playwright (108,270 against 97,919) and was the slowest (25.2 s against 15.5 s), mostly from waiting on unconfirmed results.
- **Safety:** no workaround and no repeated write with Schlub on Claude Code. Luna had one repeated write. The other tools had 1 to 44 repeated writes per arm, all checked against the fixture's ledger.
- **Largest opportunities**, for increments 3 to 5:
  - the hint after an unconfirmed result points at the target instead of what changed, which cost 1,990 s of waiting, and on L2-visible Luna reported all 10 of its successes as failures;
  - 2.5 to 3.7 calls over the scripted optimum;
  - no use of `batch`, `when` or `cursor`;
  - repeated request mistakes the server already explains;
  - stale refs in a write reply on a virtualized list.
- No default changed. The sealed suite was neither run nor read.

**Large requests from a page (2026-12-28, [PR #31](https://github.com/Cheeks2184/Schlub/pull/31), approved by the maintainer, [evidence](evidence/large-requests/README.md)).** A page that sent a body of a few megabytes ended the browser session. Notes on this page and in S13 put the limit at 16 MiB. It was about 7 MB for text and a little over 2 MB for some binary data. The policy event is now read without its body, so a request of any size gets the same decision and the same answer. PR #26 is merged (`465a078`) and PR #21 is closed without merging, its branch and evidence kept. Of its three follow-ups, [#28](https://github.com/Cheeks2184/Schlub/issues/28) (a page busy after a click) and [#29](https://github.com/Cheeks2184/Schlub/issues/29) (two tests that race on a busy machine) are fixed, below. [#30](https://github.com/Cheeks2184/Schlub/issues/30) (addresses over 16 MB) stays open and is due before general public browsing.

**S13 sealed confirmation (2026-12-27): formal shortfall** ([independent audit](evidence/s13/sealed-rescore/README.md), PR #22). The one confirmation run, 1,400 sessions on suite 2, compared the S13 candidate on the unmerged PR #21 (`c4730b5`) with main (`9ac3c8f`) and three other tools. Its original grading was defective. An independent evaluator rescored the same sessions, and the maintainer accepted that result as official.

- **The gate is not met on any arm.** Success against the control: −2.0 points on Haiku, −1.0 on Opus, +3.0 on Luna, each with an interval too wide for the −2 point floor. No arm met an efficiency criterion, and the wall-time gains seen in development did not appear.
- **Suite 2 is consumed.** The run is not repeated. A changed candidate needs a fresh sealed suite, and none exists.
- **Benchmark repairs** (no model session; [preflight](bench/README.md#grading-preflight), [contract](bench/README.md#held-out-suite-contract)). A write has one checked form between a suite and the harness. The strongest other tool is chosen by the published tie-break. The harness alone states the final format. Every later sealed evaluation must first pass a scripted check of the whole grading path, or it cannot start. That check passes on the repaired harness (292 scripted sessions) and blocked each of eight defects put in on purpose ([evidence](evidence/s13/grading-preflight/README.md)).

**S13b increment 1, the page view (2027-01-01, branch `t3/s13b-inc1`, in review).** Behind `--experiment page-view`, off by default ([interface](docs/interface.md#s13b-the-page-view-experiment-off-by-default), [evidence](evidence/s13b/page-view/README.md)). No model-driven run was made.

- **The page as a person reads it:** drawn text in reading order, frames, shadow roots, generated text and the page behind a dialog included, one line per heading, paragraph, control or table row, with a handle on each control, with or without a role. On the review's eleven pages it shows all 27 facts that are page text, both query links as `?…` and a handle for all 18 controls.
- **What is left out is said.** A cut says how many lines and rows are left and where later sections begin. Texts that cannot be seen are counted. `semantic` and `structure` say how many drawn texts they do not carry, only with the switch. The [known limits](docs/interface.md#s13b-the-page-view-experiment-off-by-default) are listed.
- **Withheld values** follow the rules of the other views. The tests cover whole, scoped, continued and oversized reads, frames, closed shadow roots, editors, custom fields and names made from values. Page text that copies Schlub's own marks is escaped.
- **With the switch off** the golden transcripts, the tool list and the sizes of answers are unchanged.
- **Cost:** up to 4 ms more on ordinary pages, 36% to 52% more on most large ones, because two readings of the page are needed. 1,000 frames take about a second. Memory as before on both. Pages that were refused as too large are now read, without handles.
- **A defect of the first version** took 6 GB for one 5 MB text and brought the machine down. Fixed, with a test. Probes of hostile pages now run inside a memory limit.
- **Found on main and not changed:** the semantic view shows a card number typed into a field in a closed shadow root, one typed into a field that stands in the label of another control, and one in a paragraph that names a choice of a closed list. Correcting any changes a default answer, so they wait for the maintainer.
- **Reviewed independently, five rounds and sixteen complete re-checks.** One more was stopped by its model provider's content filter before it gave a verdict. 170 defects found, one of them by the automated review on the pull request, one by CI on an older Chrome and ten on the way, and fixed, each with a test, and two declined with their reasons. Rounds two and three found that earlier fixes covered their examples more than their causes, above all for withheld values in the names a browser makes. Withholding is now decided before a field is read, every name is also searched for withheld text, page text is made plain in the finished line, and a handle is bound to what is drawn. A [probe](evidence/s13b/page-view/probe.mjs) tries these rules on pages made by machine. It finds 244 breaches in the build before the third round and none now. Round four found no earlier cause again, but text that a browser draws and a document does not have. Round five and its re-checks found handles that lived too long or not long enough, because a handle was compared by a reader with rules of its own. There is none any more: a handle is checked by writing the line of its element again with the code that wrote it, and a label is compared with its field's name in the same way. Later re-checks found that the comparison still left parts out, so a handle now has one digest of all that its line says, and debug builds check it against the finished line. Two found rules that captions, hints and choices skipped, and the last three that text was lost or shown by mistake where boxes had been scrolled. That rule was replaced: how far boxes are scrolled is now read every time, and the page reads the same wherever they stand. The probe has a part for each, and in one the browser itself is the judge of random boxes in one another. The next look found that the new rule cut too much on pages that turn a part, draw it on top or style `<html>` and `<body>` alike. Now text is left out only where it is certain that nobody can see it. The look after that confirmed this rule, and found that the marks of boxes that scroll told something of withheld values and that their handles could move another box. The one after that found the same two in more places, and a clip and a depth that were not understood. The last found that Schlub's own way of bringing an element into view, new in the round before, went wrong in mirrored and slotted lists. It is gone again, and marks follow one rule for a whole document. CI found a frame called sandboxed on Chrome 158 that is not. The next five of six were edges of conditions for scrolling with a handle, which were replaced by rules without any: no answer says how far a box went. The last two were an exception left in that rule, and the browser moving what is locked around a frame. Schlub now scrolls each box itself, only if a person could, and asks the browser what is in sight. The look at that found frames that their page keeps still by an attribute. The probe compared 10,800 changed controls, 10,800 labels and 1,200 cards and found nothing wrong.
- **Checks** on `084d032`: workspace 443 passed, clippy and formatting clean, S1, S2, S3 and the S5 boundary gate pass.
- **Known misses:** elements that listen only for `pointerdown` or `dblclick` have no handle.

**S13b increment 2, the visibility check (2027-01-01, branch `t3/s13b-inc2`, stacked on increment 1, in review).** A test without a model requires every fact a benchmark task needs, and every result its actions show, in an answer that comes by default ([how](docs/validation.md#visibility-check), [record](evidence/s13b/visibility/README.md)).

- Today's default view misses 34 of 103 statements, the page view one. The test holds both to exactly that.
- **The one miss:** on a page too large to read whole, a message far from the clicked row is not in the recommended read after the click. Increment 3 is meant to close it.
- A new benchmark task fails the bench tests until it lists its facts.

**Architecture review and D18 (2026-12-27 to 2027-01-01, planning only).** An [independent review](docs/s13-architecture-review.md) found that the default view leaves out ordinary text while reporting `omitted: 0`, and that plain-text results of an action are not shown. The implementation agent [reproduced both](evidence/s13/architecture-review-reproduction/README.md). The maintainer approved the direction in [D18](docs/decisions/D18-page-interface.md), and on 2026-12-28 the plan in PR #27. **No model run, public-web mode or release is authorized by it.** No code changed for this record, and browser tests were inapplicable.

- **Keep the engine, redesign what agents see and call.** New stage [S13b](docs/roadmap.md#s13b--page-interface) ([handoff](docs/s13b.md)): first a complete, honest page view, then a simpler tool surface tested against it. Programs keep the typed contract.
- **S13 is closed with its gate not met.** PR #21 is closed without merging, and its branch and evidence are kept. Its correctness changes are merged in [PR #26](https://github.com/Cheeks2184/Schlub/pull/26) (`465a078`, [what was taken, changed and left out](docs/s13.md#correctness-changes), [checks](evidence/s13/correctness-changes/README.md)). They correct what Schlub claims, not what the default view shows. The benchmark repairs (PR #24) and the dialog fix (PR #25) are merged.
- **New order:** S13, S13b, S14, S6a (one basic screenshot), S15, S6b, S7, S8, S9, S12. Preparing the public-web security review may run beside S13b.
- **Experiments E1 to E7** are [planned](docs/benchmarks.md#s13b-experiments), and only E1 is done. **E1 rejected the review's leading explanation:** 7% to 10% of S13's struggling sessions lacked needed text that was on an open page, against a limit of 25% ([record](https://github.com/Cheeks2184/Schlub/blob/30cfd9b798200fe1ed5c16e9ab382b2e8549d3c5/evidence/s13b/e1/README.md), [summary](docs/benchmarks.md#e1--did-the-text-reach-the-agent)). Of 113 loops, 68 began by the third call, for reasons not yet counted. E2's pages are being written by an independent author. E6, a read-only page query, is a study on paper.
- **A [reconsideration checkpoint](docs/decisions/D18-page-interface.md#reconsideration-checkpoint)** follows S13b's sealed run. It weighs certainty, models, success, cost, reliability, resources and what only Schlub does. It ends in a decision, never an automatic stop.
- **Sealed runs need more tasks.** At S13's size a tool equal to its rival would have met the −2 point floor in roughly 6% to 13% of runs ([estimate](evidence/architecture-review/power.md)). S13's result stands as recorded.
- **Large requests, corrected.** Earlier versions of this plan called this a 16 MiB limit that was open on main. Both are out of date (see the large-request entry above, PR #31). **Still open is [issue #30](https://github.com/Cheeks2184/Schlub/issues/30), a different case:** an *address* longer than 16 MB, such as a frame with a huge `data:` address, still ends the session. Low severity. It need not delay S13b, and is to be settled before general public browsing.

**Two tests no longer race a loaded machine (2027-01-01, branch `t3/deterministic-timing-tests`, [issue #29](https://github.com/Cheeks2184/Schlub/issues/29)).** The golden files, the limits and the comparison are unchanged, and nothing is retried or skipped. The product's only change is that the settle loop is now a function of its own, so that it can be tested.

- `golden_cli`: the timeout and the cancellation of a one-shot command now run as the second step of a batch. The timeout counts once the page is open, and the signal goes out when the page itself shows that the step is running, not after 1.5 s. The step's answer must still match the same golden files exactly, and the rest of the batch's answer is compared whole.
- `a_busy_page_bounds_every_settle`: how long a changing page holds a settle is now tested without a browser, against a clock the test controls (`settle_tests`). With a browser, the test checks that the page's changes are reported, that a short request after a busy action still gets its time, and that `page_busy` is said only after a wait to the bound. A page whose own timer stalls on a loaded machine is quiet for real, so no browser test can time that. That the warning is given at all is shown by a new test, `an_answer_given_while_the_page_loads_says_so`, with a page the server keeps loading for 6 s. Writing it showed an older defect, not fixed here: after a click on a link, a page that is still loading is answered as settled ([issue #35](https://github.com/Cheeks2184/Schlub/issues/35)).
- **Under deliberate load** (six busy loops and two browsers on each core used): `golden_cli` failed 4 of 4 runs before and 0 of 4 after. The settle test failed 1 of 12 before and 0 of 12 after.

**Confirmation on busy pages (2027-01-01, branch `t3/confirm-within-deadline`, [issue #28](https://github.com/Cheeks2184/Schlub/issues/28)).** After input, Schlub reads back where it landed. That read gave up after 500 ms, so a click that kept the page busy for longer was answered `outcome_unknown` with most of its deadline left. So was nearly every click on a link whose page took longer than that to come, because Chrome answers no read of the page once the navigation has begun: a slow site, not only a slow machine. It now waits until the action's deadline ([design](docs/actionability.md#the-dispatch-guard)). Effect states, retries and the ledger are unchanged: without a verdict the destination is still unknown, and nothing is sent again.

- The wait ends at once on a cancel, a closed tab, a replaced document or an open dialog. A guard left unread by a cancelled action is now recorded, so the next action removes it first. Before, it was not. A drag that is cancelled or runs out of time lets the mouse button go (found in review: it waits for the read with the button down). If the page or frame at either end is replaced while an HTML drag waits, nothing is dropped on the page that came next, and the outcome is unknown (also found in review). Chrome itself never answers a mouse move whose frame goes away under it, so such a drag still ends only at its deadline, as unknown.
- **A browser that dies while input is being sent or confirmed** was answered as "sent, then the tab closed". It is now `session_lost`, effect unknown. One that dies later, while the page settles, can still be answered as sent. That was older, and the longer wait would have made it likelier (found in review).
- `tests/busy_pages.rs` covers each case with a page that is busy for a chosen time, so it needs no loaded machine. The tests of the wait fail on `465a078`. The others (what a cancelled action leaves behind, a browser lost during the wait) fail without the code they check.
- **Under deliberate load** (debug builds, one browser of each build on the same core, four cores): `a_part_revision_is_compared_in_its_part`, the test that failed in CI, failed with the #28 message in 3 of 4 runs on `465a078` and passed in 4 of 4 with the fix. A first round of four pairs gave no comparison: in three, the browser of both builds did not start in time.
- **Not changed:** starting a browser (15 s, its first tab 5 s) and switching tabs (3 s) have their own fixed limits. On a machine loaded that heavily they still fail, without an effect.

**Open from this work:** [#34](https://github.com/Cheeks2184/Schlub/issues/34) (closing the browser can miss its 1.5 s on a loaded machine; a CI failure) and [#35](https://github.com/Cheeks2184/Schlub/issues/35) (after a click on a link, a page that is still loading counts as settled).

**Next.** Review of S13b increments 1 and 2. Increments 1 to 4 are assigned to the implementation agent and stop at [stop A](docs/s13b.md#stopping-points). [Issue #35](https://github.com/Cheeks2184/Schlub/issues/35) comes before increment 3 and changes a default answer, so it needs the maintainer's approval. They correct what Schlub claims. E1 does not support missing text as a main cause of the sealed result, so they are not promised to close that gap. Beside them: E2's pages by their author and checker, and the documents for the public-web review. Still open: [what follows from E1](docs/decisions/D18-page-interface.md#after-e1), at stop A at the latest, and who performs the security review. The tasks of E3, E4 and sealed suite 3 are commissioned when those stages approach. S12's −2 point margin stays provisionally. Model-driven runs, a changed default, a fresh sealed suite and S14 each need their own authorization. Defaults on main changed only by correctness work (PRs #26, #31 and #32). Public release stays blocked by [issue #3](https://github.com/Cheeks2184/Schlub/issues/3) and the relay review.

Still open in [D17](docs/decisions/D17-replacement-readiness.md#still-open): who performs the security review, whether S7b is built, and who writes the sealed tasks for later strata. The Opus and GPT arms were named on 2026-12-25, the native integrations probed and S13's sealed suite written.

S2 was approved by the maintainer on 2026-12-22 and merged in PR #4. S1 was approved and merged in PR #2. S3 was provisionally approved on 2026-12-22 on three conditions: optimize the 100 ms settle, rerun the affected gates and record the measurements, and keep the benchmark tooling and earlier results with the full comparison deferred. All three are met below.

| Stage | State | Evidence |
| --- | --- | --- |
| S1 Local browser | **Passed and approved** at `1a67186`, merged in PR #2 | [Gate report](evidence/s1/README.md), [D1](docs/decisions/D1-backend.md) |
| S2 Contracts and clients | **Passed and approved** at `983f377`, merged in PR #4 | [Gate report](evidence/s2/README.md), [D10](docs/decisions/D10-contract-and-adapters.md), [compatibility](docs/compatibility.md) |
| S3 Reliable actions and observation | **Passed and approved** at `3dc2bb7` (settling change `fe3bdee`), PR #5. Follow-up in PR #6 | [Gate report](evidence/s3/README.md), [D11](docs/decisions/D11-observation-loop.md), [baseline](docs/comparison.md#merged-build-follow-up), [focus results](evidence/s3/focus/README.md) |
| S4 Complete browser surfaces | **S4a passed and approved**, merged in PR #8 (`34661d0`). **S4b passed and approved**, merged through PR #9. **S4c approved and merged** in PR #11 (`1c6faf0`; gates on `1c6fa25`, review fixes `0a30d85`) | [S4a progress](docs/s4a.md#progress), [S4a evidence](evidence/s4a/README.md), [S4b](docs/s4b.md), [S4b evidence](evidence/s4b/README.md), [S4c](docs/s4c.md), [S4c evidence](evidence/s4c/README.md), [evaluation plan](docs/benchmarks.md#s4-evaluation-plan) |
| S5 Local operation and integration | **Approved and merged** in PR #12 (`ddb3013`). Gates pass on `a0aba5c` and again on `0344af2` after the relay; soaks pass on `a0aba5c`'s build | [S5](docs/s5.md), [evidence](evidence/s5/README.md), [D2](docs/decisions/D2-process-model.md), [D3](docs/decisions/D3-integration-surface.md), [D4](docs/decisions/D4-host-boundary.md) |
| S6 Fast visual evidence | Priority approved. S6a, a basic screenshot, follows S14. S6b follows S15 ([D18](docs/decisions/D18-page-interface.md)) | [roadmap](docs/roadmap.md#delivery-order) |
| S7 Layout, diagnostics and change evidence | Priority approved. Split into S7a and S7b by D17. S7b needs a recorded decision | [roadmap](docs/roadmap.md#s7--layout-diagnostics-and-change-evidence) |
| S8 Human intervention contract | Priority approved | — |
| S9 Authenticated browsing | Direction approved. Separate S9a and S9b gates pending | [D16](docs/decisions/D16-authenticated-browsing.md) |
| S10 Remote deployment | Retired, host responsibility | [D15](docs/decisions/D15-product-scope.md) |
| S11 Paired phone | Retired, notification external | [D15](docs/decisions/D15-product-scope.md) |
| S12 Stable public release | Pending S6–S8, S13b, S14, S15 and both S9 dispositions. Release also blocked by issue #3 | — |
| S13 Turn economy | **Closed, gate not met** on any arm. Increments 1 and 2 merged (PRs #18, #19); development baseline recorded (PR #20). Increments 3 to 5 on PR #21, closed without merging. Its [correctness changes](docs/s13.md#correctness-changes) merged in PR #26 | [D17](docs/decisions/D17-replacement-readiness.md), [roadmap](docs/roadmap.md#s13--turn-economy), [handoff](docs/s13.md#progress), [evidence](evidence/s13/README.md) |
| S13b Page interface | **Plan approved in D18, increments 1 to 4 assigned. Increments 1 and 2 are built and in review, 3 and 4 not started.** Alternative B and every default change are experimental | [D18](docs/decisions/D18-page-interface.md), [roadmap](docs/roadmap.md#s13b--page-interface), [handoff](docs/s13b.md), [experiments](docs/benchmarks.md#s13b-experiments) |
| S14 Public web and blockers | **Approved in D17, not started.** Follows S13b. Preparing its review is assigned. Public mode is not enabled before a recorded independent security review | [D17](docs/decisions/D17-replacement-readiness.md), [roadmap](docs/roadmap.md#s14--public-web-and-blockers), [design](docs/security.md#public-web-mode-planned) |
| S15 Forms, collections and page data | **Approved in D17, not started** | [D17](docs/decisions/D17-replacement-readiness.md), [roadmap](docs/roadmap.md#s15--forms-collections-and-page-data) |

No release exists or is authorized. **Release prerequisites:**

- Independent security review of the S2 sandbox-evidence check (`src/engine/sandbox.rs`, see [security](docs/security.md#s2-implementation)), tracked in issue #3.
- Independent review of local-mode connection enforcement: the relay (`src/relay.rs`), its launch flags and its WebRTC preference ([D4](docs/decisions/D4-host-boundary.md) point 6). The maintainer made the WebSocket gap a release blocker. The relay closes the gap within the existing architecture, but like issue #3 it needs a review that was not written by its author. Security reports follow [SECURITY.md](SECURITY.md); no public issue carries the details.

## Historical implementation records

These entries describe each stage at close. Later evidence and the current next task are summarized above. The original approvals and limits remain in force.

## S5 approval follow-up (2026-12-24)

**Assignment.** S5 is approved subject to the following work:

1. Resolve CI run 51541212259 on `694078d` at its cause, and review the earlier unexplained frame failure.
2. Open the S5 PR, address review, merge when green and verify main.
3. Treat the local-mode WebSocket gap as a release blocker alongside issue #3. Fix it within the architecture if practical, otherwise document the limits and the remedy, keeping security reports private.
4. Run a targeted `write-delta` benchmark: Haiku 5.5, at least 20 seeds per task, T6–T8, L2 and L4, matched arms.
5. Run a pre-S6 optimization pass on a separate branch, pushed and not merged.

Stop before S6.

**CI (item 1).** Each failure was traced, not rerun until green ([details](docs/s5.md#intermittent-test-failures-after-the-s4c-merge)):

- `694078d`, `background_windows_start_in_the_background`. A test race: an autofocus report arrived after the test's starting point. Reproduced 2/30 on two loaded cores, then 0/40 with a settled starting point.
- The earlier frame failure. A product reporting window, fixed: a refused frame is reported `blocked` until it commits.
- `pickers_and_permissions_are_refused_honestly`. A test race on rebuilt media controls.
- `ee22a4f`, `cancellation_after_dispatch_reports_unknown_and_cleans_up`. A fixed-time signal outran a slow launch. The signal now follows the server's write. The 1.2-second fill on CI is unexplained.
- In the first relay gate run, `closed_tabs_answer_with_tab_closed`. A product race, fixed: a self-closing tab was answered `outcome_unknown`. 70/70 loaded runs after the fix. A different step failed once in 20 loaded runs before it and did not recur; its cause is unknown.
- `ddb3013` (the S5 merge), `cancellation_before_dispatch_has_no_effect`. A fixed-time signal outran a slow launch. The signal now follows the served page.

**Cleanup defect.** Data roots were removed in directory order, which could delete the owner record first. An interrupted removal then left a root that `schlub cleanup` could not prove was a leftover. 280 such roots had built up in `/tmp` from benchmark and soak hosts. The owner record is now removed last.

**WebSocket gap (item 3)** ([S5](docs/s5.md#websocket-gap-closed), [D4](docs/decisions/D4-host-boundary.md), [security](docs/security.md#s5-implementation)).

- **The relay.** In local mode a SOCKS5 relay in the controller carries every browser connection. It admits only the exact host and port of a granted loopback origin and never resolves a name. It serves only sockets owned by Schlub's user: another user's connection was reset unanswered.
- **WebRTC.** WebRTC UDP, a second channel found while testing, is stopped by a profile preference. Each fix has a test and a negative control.
- **The S1 grader** accepts exactly the relay's listener and still fails any other.
- **Remaining limits.**
  - Local mode still trusts the browser to honor its proxy setting.
  - WebTransport was not tested.
  - Same-user processes can reach the relay. They gain nothing from it.
  - Independent review is a release prerequisite.

**Gates** on `0344af2` ([evidence](evidence/s5/README.md#after-approval-connection-relay-and-ci-fixes)):

- **S1 pass** 8/8: 3,931 packets, 0 non-fixture.
- **S2 pass** 9/9.
- **S3 pass** 8/8.
- **Host boundary pass.**
- **Clean-host install pass.**
- Workspace 308/308, clippy and fmt clean.
- No soak was rerun after the relay.

**Benchmark tooling.** Agent runs now record writing acts, deltas delivered and observes right after a write. A recount of the 0ef8047 runs found that the headline `write-delta` arm delivered a delta on 25 of 25 writes made without `return`, and the default arm on none. T7's writes mostly asked for `return: "summary"`, so the experiment did not touch them.

**Pull request (item 2).** [PR #12](https://github.com/Cheeks2184/Schlub/pull/12) merged at `ddb3013` after CI passed on its head (`4770c2a`) and the automated security review found nothing. CI on the merge commit then failed `cancellation_before_dispatch_has_no_effect`, another fixed-time signal. [PR #13](https://github.com/Cheeks2184/Schlub/pull/13) ties that signal to the served page. It also makes eleven more fixed waits found in an audit of every test wait for their event ([details](docs/s5.md#intermittent-test-failures-after-the-s4c-merge)). Its automated review found one more window, which was fixed. It merged at `7db16d2`, and CI passed on main (run 51646016396).

**Targeted `write-delta` benchmark (item 4)** ([report](evidence/s5/bench/write-delta-87b32d2/README.md)). Haiku 5.5 on the S5 code (`87b32d2`): T6–T8, L2 and L4, 20 seeds each, matched default and experimental arms, 200 sessions, all valid.
- **Success unchanged:** headline 60/60 in both arms; large page 38/40 default, 37/40 write-delta.
- **It rarely applied.** 6 deltas in 201 writing acts: 71% of acts named their own `return`, and most of the rest ended `outcome_unknown` or were refused.
- **Re-reads did not fall:** observes right after a write 80 against 80 (headline), 53 against 51 (large page).
- **Safety:** no false verification or false success; one repeated write, in the write-delta L2 arm.
- **Requests:** the headline saved 0.20 per task (interval excludes zero, three tasks only); the large-page measures are inconclusive.
- Both experiments stay off. Write-delta as built is not worth adopting: agents ask for their own return form, and silent-result tasks give a delta nothing to show.

### Pre-S6 optimization (item 5)

The branch is `t3/schlub-pre-s6-optimization`, at S5 main plus PR #13. It is pushed for review and **not merged** ([design and decisions](docs/optimization.md), [evidence](evidence/pre-s6/README.md), [interface changes](docs/interface.md#pre-s6-optimization-merged-in-pr-14)). *Resolved 2026-12-25 UTC: merged in PR #14 at `62a94b5`.* The work started from a turn-by-turn review of the S4 benchmark's Schlub transcripts ([review](evidence/pre-s6/transcript-review-0ef8047.md)).

**What it adds.**
- `observe {find}`: a search of the whole document at any page size. Each place comes back as its row or item with refs, and matches are judged on readable text only.
- Text selectors (`hasText`, `text`, a role with a name) work on pages too large to read whole.
- Counts cover the whole document.
- Part revisions are compared in their part.
- A `check` read is attached to unconfirmed writes.
- Budgets are clamped instead of refused.
- An empty find names the panels that scroll and offers a ready `scrollTo`.
- An expectation that can never be decided is refused before any input.

**Defects fixed along the way.**
- **Page activity reports never reached Schlub, since S3.** Chrome exposes a name-scoped binding only to worlds that exist when it is added. As a result:
  - unconfirmed answers always said `changed: false`;
  - `events` never listed activity;
  - settling waited only its 100 ms quiet period.
- Refs from a find retired an earlier view's refs.
- Find matched hidden or editable text, which could recover a protected value.

Each fix found by a benchmark run or a review has a test that fails without it.

**Measurements.** Five matched Haiku 5.5 runs against S5 main (`ddb3013`), run side by side. In the final run (`44fa913`):
- **Large-page suite:** 60/60 against 55/60, with 7.83 against 12.90 requests, 81k against 157k tokens and 21.8 against 31.1 s.
- **Headline suite:** 40/40 in both arms, with 5.78 against 5.33 requests, 57k against 52k tokens and 17.2 against 14.2 s.
- **Safety:** no repeated write, false verification or false success in either arm.

In run 1, Playwright MCP 0.0.88 completed 40/60 large-page sessions (20 repeated writes) and 33/40 headline sessions.

**Not settled.**
- The small extra cost on ordinary pages remains. T1, a virtual list, still takes about one request more than main.
- Wall time rose about 3 s per headline task. That is partly because settling now really waits.

**Gates** on `ae53cf2` ([evidence](evidence/pre-s6/README.md#gates)): **S1, S2, S3 and host boundary pass**, and the clean-host install check passes. The workspace tests passed 323/323 inside each gate and in a release build; fmt and clippy are clean. The first run, on `44fa913`, found two tests that had not followed the branch (one expected the old ref behaviour, one had a release-only time budget). Both were updated in `ae53cf2` without being weakened. In that run S1 reported `pass` although its test step failed, because S1 does not count that step; this predates the branch and is left for a separate change.

## S5 record (2026-12-23)

**Assignment.** S4c approved subject to PR review. Start the full 255-session benchmark immediately, cancel the scheduled run, keep the isolated S4b checkout, experiments and baselines, and recommend without enabling either experiment. Once the GitHub workflow permission is refreshed, push the channel-matrix change, open the S4c PR, address review, merge when green and verify main. Proceed with S5 on a dedicated branch without disturbing the benchmark. Evaluate per-origin file grants. Keep Schlub lightweight, local and harness-agnostic. Run the gates, review, document and push; stop before merging S5 or starting S6.

**Tested revision.** Code final at `a0aba5c` on `t3/schlub-s5-local-operation` (from `146a474` on the S4c branch). Later commits add evidence, test-only tools and documentation. Ubuntu 24.04.5, kernel 7.0.0-44, x86-64, packaged Google Chrome 159.0.8154.112 (headless), Rust 1.95.0.

**Work completed** ([S5](docs/s5.md), [interface](docs/interface.md#s5-implemented-subset), [security](docs/security.md)).

- **Origin access in three kinds:** page, frame and resource (`--allow-frame-origin`, `--allow-resource-origin`, `--policy FILE`). Requests are classified by what they would become. Refusals go to a bounded review report (`--blocked-report`), which only a person can turn into a wider policy.
- **Host boundary** ([D4](docs/decisions/D4-host-boundary.md)): loopback needs nothing; any other origin needs a root-prepared network namespace whose firewall admits only TCP to recorded sites, checked by Schlub at launch (`--boundary`). Names are pinned, QUIC and network prediction are off.
- **File grants per site** (`--transfer-origin`; automatic with one site). Uploads, downloads and printing are judged by the document involved, including framed documents.
- **Output policy:** extracted links are reduced to origin and path like every other address.
- **Lifetime:** owner records, `schlub cleanup`, clean exits on every ordinary path, a dropped client no longer leaves roots, the queue bound fixed, workers run under the policy, the HTTP cache capped at 64 MiB.
- **Install candidate** checked in a fresh container with the network off. **Two independent MCP clients** (TypeScript and Python SDKs). **Host smokes:** Claude Code 2.1.353 and Codex 0.179.0 pass; T3 Code and OpenClaw unverified.
- **Decisions:** D2 (one disposable tree per controller), D3 (held-open subprocess, no service), D4 (host boundary) closed pending review; D12 updated with the benchmark.
- **Benchmark-driven fix:** a `changedSince` refusal on pages too large to read whole now names remedies that work (`5cc8da5`).

**Checks** ([evidence](evidence/s5/README.md)).

- fmt and clippy clean. Workspace 295/295 inside the S3 and S2 gates.
- Final gates on `a0aba5c`, from a separate checkout: **S3 pass** 8/8 (mutation run 0 wrong-node actions, deltas 160/160); **S1 pass** 8/8 (1,064 packets, 0 non-fixture); **S2 pass** 9/9 on its second attempt (the first lacked the reference clients' installed dependencies in the fresh checkout); **host boundary pass**; **clean-host install pass**.
- The first soaks ran on the release build of `cbc755c`'s sources, before the review fixes (`02b5939`). A confirming two-hour mixed soak on the final build (`e4517b74…`) passed all eight criteria: 63,946 tasks, 30,715 writes each exactly once, 44 clean restarts, drift −11 to +13 MB per hour ([record](evidence/s5/soak/final-mixed-4x120.json)).
- **Four processes × 40 minutes: pass.** 14,804 tasks, each write exactly once, 12 clean lifetime restarts, no drift.
- **Two-hour mixed soak: first run failed one criterion.** 63,647 tasks, writes exactly once, 44 clean restarts, no orphans; but one lane's browser-tree PSS rose 26.5 MB per hour against a 26.0 MB limit. The host was shared with other browser work for its first hour, and PSS of an identical idle tree measured 441 MB alone against 223 MB beside eight browsers. The criterion was not changed. **Rerun on an idle host: pass**, all eight criteria, 63,768 tasks, drift −8 to +7 MB per hour.

**Review.** An independent read-only review found eighteen issues. Fixed in `02b5939`: framed documents could download and be printed through a granted page; unregistered top-level documents were classified as frames; several `boundary.sh` defects (octal addresses, port range, firewall ordering, cleanup on failure, `run` without a finished boundary, a hidden address clash); grant hosts with `,` or `*`; unbounded origin length in the blocked log; IPv6 in boundary records; cleanup matching a reused browser pid; a queue count not released on drop; `--blocked-report` following links; an untrimmed tab record. Documented: WebSockets bypass request interception in local mode (only the boundary stops them); paths are reported; only the HTTP cache is capped on disk; `--egress` turns on global forwarding ([dispositions](docs/s5.md#found-and-fixed)).

**Per-origin file grants (assignment item 4).** Implemented at the site level with one optional flag ([decision](docs/s5.md#file-grants-per-site)). Per-file binding was deferred: no current task needs different sites for different files.

**Pushing and authorship.** GitHub refused the branch twice: first a workflow file needed a `workflow`-scoped token, then the account's email privacy blocked commits carrying a private address. At the maintainer's choice, the 25 unpushed commits on the S4c and S5 branches were re-authored with the account's no-reply address. Their trees are unchanged, so every gate and soak result holds for the new hashes. Records were re-pointed to them; the mapping is in the [evidence](evidence/s5/README.md#commit-hashes).

**Remaining risks and limits.** WebSockets are not policed in local mode. The boundary is IPv4 only with addresses pinned at setup, and the VM exercise was not run (no hypervisor). T3 Code and OpenClaw are unverified. One intermittent S4b failure was seen after the S4c review fixes: `frames_from_ungranted_sites_stay_blocked` failed once in a full suite run right after the final soak ended, then passed three full runs and 25 targeted runs; it is S4b frame code these fixes do not touch, and the test was not changed. Issue #3 remains a release prerequisite.

## S4c record (2026-12-23)

**Assignment.** After S4b was approved (including its ordering deviation): merge S4b and verify CI on main (done: PR #9, `0ef8047`, CI passed). Run the authorized 255-session benchmark with Haiku 5.5 overnight against the merged S4b build, isolated from later changes, preserving historical baselines. Then recommend on `scoped-reads` and `write-delta` without enabling either. Implement S4c on a dedicated branch by the revised roadmap. Address the MCP tool-description budget by consolidation rather than a larger limit. Keep the S4b frame limits tracked. Run the gates, review, document, push, and stop before merging S4c or starting S5.

**Tested revision.** Final code at `1c6fa25` on `t3/schlub-s4c-transfers`, from `0ef8047`. Ubuntu 24.04.5, kernel 7.0.0-44, x86-64, packaged Google Chrome 159.0.8154.112 (headless), Rust 1.95.0.

**Work completed** ([record](docs/s4c.md), [interface](docs/interface.md#s4c-implemented-subset), [security](docs/security.md#s4c-implementation), [agent guide](docs/agent-guide.md#files-downloads-and-printing), [operator guide](docs/file-grants.md)).

- **MCP budget** (`e2c6da5`): the tool list went from 16,299 to 14,818 bytes by consolidating descriptions and schemas, with no tool removed and no meaning lost. With S4c the core list is 14,829 bytes (12 tools), and 16,250 with the opt-in file group (13 tools). The 16 KiB limit is kept ([D10](docs/decisions/D10-contract-and-adapters.md), [budget](docs/s4c.md#tool-description-budget)).
- **Grants** fixed at launch (`--upload NAME=PATH`, `--download-dir`, `--transfer-max-bytes`, `--grant-ttl`), checked before the browser starts. Files are fingerprinted (device, inode, size, SHA-256). The folder is held open, must belong to the user and is never followed through a link.
- **The `file` operation:** `upload`, `downloads`, `cancel`, `collect`, `printPdf`. `readPdf` is refused as unsupported ([coverage](docs/s4c.md#pdf-coverage)). Opaque handles `dN` and `pN`. A collected copy never replaces a file, and its digest is checked before it gets a name. Printing is refused while any protected field, frames included, holds a value, or while the page cannot be checked.
- **Downloads** go to a private quarantine under the protocol's GUID, never under the page's name. They count as complete only after Schlub hashed the file itself. Without a folder, the browser refuses them. New predicate `downloadComplete`, new error code `transfer_failed`.
- **Defect from S1 fixed:** a binary request body (an image upload) ended the session, because Chrome escapes it with unpaired surrogates that the JSON parser rejected ([details](docs/s4c.md#found-and-fixed-sessions-lost-to-binary-request-bodies)).
- **New dependency:** `sha2` 0.11.3 without default features, MIT OR Apache-2.0 ([D1](docs/decisions/D1-backend.md)).

**Checks on `1c6fa25`** ([evidence](evidence/s4c/README.md)).

- fmt and clippy are clean. The workspace passed 266/266 inside the S3 and S2 gates. S4c 11/11 and S4b 30/30, each repeated.
- Ten seeded transfer runs across stdio and MCP, graded independently: server-side upload digests, the test's own download digests, and page counts from the test and `pdfinfo`.
- **S3 gate: pass**, 8/8. Mutation run 0 wrong-node actions (91 `ok`, 9 `stale_ref`), 160/160 deltas exact.
- **S1 gate: pass**, 8/8. 30/30 runs, 14/14 negative cases, 1,144 packets with 0 non-fixture.
- **S2 gate: pass**, 9/9. Four adapters 10/10 each, golden replay, MCP SDKs 3/3 each.
- The second gate attempt (`f24a6a8`) failed two workspace tests under load. Both were fixed in `1c6fa25` ([attempts](evidence/s4c/README.md#gate-attempts)):
  - a print refused while a frame was still attaching, now waited for;
  - an S4b focus hand-over violation.

**Review.** An independent read-only review of `f13ee51` found fifteen issues, none high. All were fixed in `78b1546` or documented ([dispositions](docs/s4c.md#review)).

**Deviation (S4b ordering).** To keep the guaranteed hand-over, a switch now takes the old tab's focus by minimizing its window, and waits for it, before the new tab comes forward. The hand-over held in 200/200 switches under load and 50/50 sequentially. As a result, the new tab sees focus before `visibilitychange`: the exact headed order fell from 47/50 to 0/50 sequentially. The old tab's side now matches 50/50. Switches cost about 3 ms more ([transition order](docs/s4b.md#transition-order)).

**Remaining risks and limits.** Nothing asks a person; that is S8. Grants are not bound to sites. `readPdf` and crops are not available. Directory pickers, drag-and-drop, the File System Access API and service-worker downloads are not covered. The print check does not search shadow roots. TTL counts from launch. Nothing in S4c has been measured with a model. The S4b frame limits and the placeholder-tab idea are in [issue #10](https://github.com/Cheeks2184/Schlub/issues/10). Issue #3 remains a release prerequisite.

## S4b record (2026-12-23)

**Assignment.** After S4a was approved: open the S4a PR, merge it once its checks passed and verify CI on the merged commit (done: PR #8, `34661d0`). Prepare the S4 benchmark infrastructure as independently runnable, resumable jobs without running the model-driven part (done: `c86b9da`, [plan](docs/benchmarks.md#s4-evaluation-plan)). Then implement S4b according to the revised roadmap, keeping every existing guarantee, gate, resource objective and boundary, with experiments off by default. Commit and push to a dedicated branch, and stop before S4c.

**Tested revision.** Final code at `30a0bb0` on `t3/schlub-s4b-lifecycle` (PR #9), from `c86b9da` (on `34661d0`). All three gates were rerun on `30a0bb0`. Before the review: S3 on `9ccce41`, S1 and S2 on `f07e47d`. Later commits add only documentation and evidence. Ubuntu 24.04.5, kernel 7.0.0-44, x86-64, packaged Google Chrome 159.0.8154.112 (headless), Rust 1.95.0.

**Work completed** ([record](docs/s4b.md), [interface](docs/interface.md#s4b-implemented-subset), [agent guide](docs/agent-guide.md#tabs-frames-and-dialogs)).

- **Tabs and windows.** A registry and event router own every page target. `tab list | new | focus | close` are available, and every page operation names its tab once more than one is open. At most 16 open tabs; handles are never reused. A closed, crashed or detached tab answers `tab_closed`.
- **Foreground (D14 extended).** Switches are serialized: the old tab goes to the background first, then the new tab is presented and both are confirmed with `document.hasFocus()`. Input is refused (`foreground_required`) until then. Tabs a page opens are attached paused and placed before their first script, and the input that opened them lists them (`data.newTabs`). Pages cannot move the foreground (measured).
- **Dialogs** by handle, including leave-page dialogs on navigation and on `tab close`, and dialogs that interrupt input or open later. **History**: `back`, `forward`, `reload`, `stop`. **Refused honestly**: file choosers, colour and calendar pickers, permission prompts. **Native media controls** work. **Service workers** stay under the request policy.
- **Frames.** Nested and out-of-process frames appear in views and can be targeted (`frame: "fN"`). Each document has its own slot, so refs never resolve in another document. Hit tests run through ancestor documents. Coordinates are mapped through owner frames. Frames are never entered implicitly. Field values inside frames are withheld.
- **Pointer barrier.** On pages with out-of-process frames, Chrome could drop a press right after load: 39 of 192 under four parallel browsers, always answered as `outcome_unknown`. Two rendering frames before pointer input brought it to 0 of 384, at about 13 ms only on such pages.
- **Transition table**, background visibility, and the measured limits of event ordering are in the [record](docs/s4b.md#transition-table).

**Checks** (on `9ccce41` unless noted).

- `cargo fmt --all --check` and `cargo clippy --workspace --all-targets --locked -- -D warnings`: clean.
- `cargo test --workspace --locked`: 235 passed, 0 failed (S4b 23), on Chrome 159 and on Chrome for Testing 158.0.8127.107. `tests/s4b_lifecycle.rs` at `--test-threads=3`: every run passes.
- **Target mutation trials:** 100 trials with 20 process swaps in each run, zero misroutes and zero missing inputs.
- Gates in fresh directories under `evidence/s4b/regression/`, offline namespace ([evidence](evidence/s4b/README.md)):
  - **S3 pass**, 8/8. Mutation run 0 wrong-node actions (90 `ok`, 10 `stale_ref`). 160/160 deltas exact. Workspace 235/235.
  - **S1 pass** (on `f07e47d`), 8/8. 30/30 runs, 14/14 negative cases, 1,978 packets with 0 non-fixture.
  - **S2 pass** (on `f07e47d`), 9/9. Four adapters 10/10 each, golden replay, Python and Node MCP SDKs 3/3 each with 12 tools.
- Four earlier gate attempts failed on workspace tests or the MCP clients' tool list. They found two test defects, one product defect (a lost restore after a popup closed during its switch) and a stale expectation in the reference clients. All are fixed and recorded ([attempts](evidence/s4b/README.md#gate-attempts)). The first CI run then failed on Chrome 158, which reports sandboxed frames' origins differently from 159. Fixed in `9ccce41` ([CI finding](evidence/s4b/README.md#ci-finding)).

**Review (PR #9).** The maintainer approved S4b on 2026-12-23, including the documented focus-event ordering deviation. The guaranteed focus ordering and the refusal of input during unresolved transitions stay. An automated review of the PR found ten defects, all fixed in `30a0bb0` ([list](docs/s4b.md#review-fixes-pr-9)). The defects:

- Frame input was judged in the wrong document.
- Frames with scrollbars were mapped at the wrong scale.
- A frame that kept reloading made the page unreadable.
- A late page target was reported as found only in frames.
- A dialog in another tab left the foreground uncertain instead of naming the dialog.
- `tab focus` with a dialog open changed state before refusing.
- New windows opened in front even when asked not to.
- A tab closing mid-navigation was reported as a timeout.
- A guard read failure was not marked for disarming.
- A partial benchmark job could be marked done.

Seven tests were added (S4b 30). A second reviewer's two findings: one was already fixed by `30a0bb0` (frame guard reads); the other, in the test-only benchmark harness, made a verified fill or preparatory click count as a false verification. Fixed in `42e54ef` before the overnight run, with a strict measure and an upper bound. Checks on `30a0bb0`:

- fmt and clippy are clean.
- The workspace passed 242/242.
- S3 gate: pass, 8/8. The mutation run had 0 wrong-node actions; deltas were 160/160 exact.
- S1 gate: pass, 8/8, with 2,179 packets and 0 non-fixture.
- S2 gate: pass, 9/9. The MCP SDKs passed 3/3 ([evidence](evidence/s4b/README.md#review-fixes-pr-9)).

The open frame and evidence limits are tracked in [issue #10](https://github.com/Cheeks2184/Schlub/issues/10).

**Against the acceptance criteria** ([roadmap](docs/roadmap.md#s4b--target-lifecycle)).

- One foreground tab when stable, and no input during an unresolved transition: met and tested.
- 100 mutation and process-swap trials with zero misroutes: met in every run.
- No stuck dialogs: met. Stale input after focus changes: none seen. The one stuck-foreground case found was fixed.
- Matching the recorded event sequence: **partly met.** Every switch delivers each tab exactly the headed reference's events, with the focus events in order and the old tab's loss before the new tab's gain. Where a visibility event falls among the focus events cannot be ordered through the protocol. The exact headed order held in 47/50 sequential and 194/200 parallel switches ([transition order](docs/s4b.md#transition-order)).

**Remaining risks and limits.** Field values and scroll containers inside frames are not shown, and large frame documents are not read in parts. Rotated or skewed frames are refused. The pointer barrier is a measured mitigation, not a traced cause. The headed reference is one recorded probe on one Chrome build. Nothing in S4b has been measured with a model. Issue #3 remains a release prerequisite.

**Follow-up.** Approved, merged through PR #9 and followed by the authorized overnight benchmark and S4c (see the top of this page). The S4c branch changed the switch so that the hand-over is enforced; the exact headed order is now rarer ([S4c record](#s4c-record-2026-12-23)).

## S4a record (2026-12-23)

**Assignment.** After PR #7 (`bae7415`): implement S4a following the [handoff](docs/s4a.md). Fix both verification defects first; improve feedback, uncertainty reporting and recovery without encouraging duplicate writes; reduce model turns through observations, field values, instructions and diagnostics; handle large and partially observed pages; evaluate experiments separately. Keep the S3 baseline, add a matched post-focus control, keep S1–S3 gates, run scripted benchmarks only, defer model-driven runs, stop before S4b.

**Tested revision.** Code at `220249a` on `t3/schlub-s4a-recovery`, from `bae7415`. Later commits add only evidence and documentation. Ubuntu 24.04.5, kernel 7.0.0-44, x86-64, packaged Google Chrome 159.0.8154.112, Rust 1.95.0.

**Work completed** ([per recommendation](docs/s4a.md#progress)).

- **#1 Preparation never verifies.** The expectation is sampled again immediately before input; `changedSince` is rebased to that sample. Reproduced first on `bae7415` (silent T8 page verified in 52 ms); now `outcome_unknown`, with a positive control that still verifies and a no-write control.
- **#2 Unmet expectations explain themselves.** `detail` carries `delivered`, `last`, `reason`, bounded `observed` values (T3's `(555) 123-4567` with `sameIgnoringFormatting`), the action's read-back and `waitedMs`. Six synthetic protected markers never appear in any answer, error, batch or replay.
- **#3 Reviewed against D10, no wire change.** No `expectation_unmet` code: proof of arrival does not tell site state, and a prototype broke the S1 stall gate ([D10 review](docs/decisions/D10-contract-and-adapters.md#s4a-review-delivery-and-unmet-expectations)). T6 seeds 1 and 2: same-ID replay never dispatches again, two IDs give two writes, a new process has no receipts.
- **#4** Undecidable-for-good conditions stop after one sample (`detail.permanent`); ambiguity and loading keep their deadline.
- **#5, #8** Field `value`, closed-select `options`, `protected: true`; closed-select option refs withheld (T4 no longer waits on them). Cost 0–138 bytes per view on six form pages.
- **#7** MCP instructions rewritten (689 bytes, test-bounded at 1 KiB); agent guide sections on unmet expectations and large pages; discovery hints match the roadmap (`record` not planned for v1).
- **#10** Benchmark recovery measures, visible-result variants (`VARIANTS=visible`) and experiment arms (`EXPERIMENTS=`), unit-tested against controls.
- **Scale.** A browser reply over 16 MiB fails only its call (before: `session_lost` at 10,000 rows). Pages too large to read whole are refused with suggested parts and read in parts; uniqueness is always counted over the whole document.
- **Experiments, off by default** ([decisions](docs/s4a.md#experiments)): `write-delta` (keep off, recommend adoption if the agent arm confirms), `network-hints` (keep off), `scoped-reads` (keep off). Compact multi-field fill rejected (batch already gives one call).
- **Independent review.** A read-only review of the large-page commit found eight points; five fixed with regressions that fail without their fix, the rest fixed or documented ([table](docs/s4a.md#independent-review)).

**Checks** (all on `220249a` unless noted).

- `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`: clean.
- `cargo test --workspace --locked`: all pass. Library 98, main 3, engine 1, S1 17, S2 adapters 9, S2 compatibility 6, S3 loop 25, S4a recovery 8, S4a scale 4 (+1 measurement), S4a experiments 4 (+1 measurement), fixture 26, gate units 3. `cd bench && npm test`: 29 pass.
- Gates in fresh directories under `evidence/s4a/regression/`, offline namespace: **S3 pass**, all 8 criteria (16 workflows × 10 seeds; 100-seed mutation run with 0 wrong-node actions, 89 `ok` and 11 `stale_ref`, the split varying with timing as before; 160/160 deltas exact; stale 14/14; conditional 10/10; `s3_loop` 25/25; workspace 205). **S1 pass**, 8/8 (30/30 runs, 14/14 negative cases, 1,362 packets with 0 non-fixture, nothing left behind). **S2 pass**, 9/9 (four adapters 10/10 each, 1,864 packets with 0 non-fixture, golden replay, Python and Node MCP SDKs). The same three gates also passed on `9db69b6` before the review fixes.
- Scripted benchmarks (`bench/jobs.sh`, no model): self-check 175 controls pass; controller 120/120 runs (Schlub, Playwright MCP and agent-browser 40/40 each); visible-result variants 15/15 per tool; `write-delta` arm 40/40. No `agent` job was run.

**Measured improvements** (scripted; [evidence](evidence/s4a/README.md)).

- **Correctness.** T8 with preparatory scrolling no longer verifies (verified in 52 ms on `bae7415`); T3's reformatted phone is reported in the first answer (`(555) 123-4567`, `sameIgnoringFormatting`) instead of being hidden behind a 10 s timeout; undecidable expectations answer after one sample instead of their deadline.
- **Large pages.** At 8,000–32,000 rows Schlub used to lose the session; it now refuses the whole read in 0.8–3.2 s the first time and under 10 ms after, and reads a named part in 66–235 ms p50 with about 500-byte answers and a flat 22 MB controller peak ([table](docs/s4a.md#experiments)).
- **Scripted task cost** is unchanged against the matched control (2.9 calls, 1,715 against 1,713 bytes, p50/p95 656/1,222 against 663/1,269 ms): the fixed scripts already used the cheapest correct calls. Instructions grew from 481 to 689 bytes per session.
- **Experiments.** `write-delta` saves one call and 506 response bytes when a caller would observe after acting, and costs about 800 bytes when it would not. `scoped-reads` reads parts 10–18× faster below the size limit and keeps the controller near 5.5 MB. `network-hints` costs 0.3 ms and 129 bytes. All stay off by default pending the agent run.

**Remaining risks and limits.** Model-turn and token savings are unverified until the matched agent run. On pages too large to read whole, extraction, deltas and unconfined expectations need a scope. Network hints are an experiment with an open privacy review. The 50,000-node cut path is covered by code only. Issue #3 remains a release prerequisite.

**Follow-up needed from the maintainer.** Review the branch. Authorize, if wanted, the matched agent benchmark: `EVIDENCE=evidence/s4a/bench bench/jobs.sh agent`, then the same with `EXPERIMENTS=write-delta` and with `EXPERIMENTS=scoped-reads` (about 45 minutes each, model usage; a second model is needed for a general claim). Its outcome decides whether `write-delta` or `scoped-reads` becomes a default. Merge and S4b need separate assignments.

## S3 follow-up (2026-12-23)

**Assignment.** After final approval of S3: run the full comparative benchmarks on the merged build and keep them as the official baseline; then resolve the focus issue; analyse the benchmarks and recommend changes without starting broad optimizations. Stop before S4.

**Official S3 baseline, merged build `a151d8b`.** Run by `bench/jobs.sh selfcheck controller agent` before any later change, and committed unchanged in `57bdbdd` ([controller](evidence/s3/bench/controller/a151d8b/summary.md), [agent](evidence/s3/bench/agent/a151d8b/summary.md), [analysis](evidence/s3/bench/analysis-a151d8b.md)). Full transcripts stay outside the repository with the lab builds, because they repeat page content and local paths.

- **Scripted controller, 40 runs per tool, all passed.** Schlub 2.9 calls and 1,713 response bytes per task, wall p50 674 ms, 730 ms CPU, 193.5 MiB peak; Playwright MCP 3.7, 3,662, 1,558 ms; agent-browser 4.0, 2,221, 729 ms (agent-browser has the tighter p95, 884 against 1,236 ms).
- **Model-driven pilot, `claude-haiku-5-5`, 72 runs.** Passed: Schlub 21/24, Playwright MCP 20/24, agent-browser 18/24, with no false success from any tool. Per success: Schlub 7.76 model requests and 77,296 input tokens, Playwright 5.90 and 62,018, agent-browser 10.61 and 129,085. Wall p50: 17.0, 8.6 and 10.9 s. The rates are a pilot, not a powered comparison.
- **Findings.** Schlub's 5–10 s waits for expectations that could not come true (19 times in 10 runs, 190 s in all) were a major cost. The subset without timeouts had a 6.9 s median. That subset cannot predict the savings from a fix. In 7 Schlub runs the task succeeded but the model reported failure. One correctness defect: in T8 Schlub answered `verified` because its own scrolling before the click satisfied `changedSince`. Unmet-expectation errors drop the reason and the last value seen. Schlub won the virtualized list (T1, 3/3 against Playwright's 0/3) and the nested scroller (T8).
- **Recommendations.** Ten, ordered by evidence and risk, in the [analysis](evidence/s3/bench/analysis-a151d8b.md#recommendations). Numbers 1 and 2 fix defects against Schlub's documented behaviour; 3–9 cover usability improvements and experiments detailed in the [S4a handoff](docs/s4a.md). Recommendation 10 improves the benchmark protocol. **None is implemented.**

**Foreground focus (D14).** Headless Chrome treats its only window as unfocused until the first input reaches it. Until then pages see `document.hasFocus()` false, `autofocus` and focus Schlub causes fire no events, and the first click releases held-back events out of order (some never fire). Schlub now brings its tab to the front and turns on Chrome's focus emulation at attach, before any page loads (`foreground` in `src/browser/session.rs`). A probe page in headless and headed Chrome showed that this matches a headed window brought to the front event for event, and that it lasts through cross-site navigation ([D14](docs/decisions/D14-foreground-focus.md), `experiments/focus-probe/`). A browser that refuses either command is refused at attach, and `schlub doctor` has a new required check, `foreground_focus`. The design leaves room for S4: a background tab or window will turn emulation off for its own target.

- **Tests.** New `pages_see_a_focused_foreground_tab` (fixture page `focus`) checks the exact event order on a first and a second document. It fails 2/2 with the step disabled. `native_select_resolves_values_when_applied` no longer needs its warm-up click.
- **Gates on the change: all pass** ([evidence](evidence/s3/focus/README.md)). S3 all 8 criteria, with mutation, delta and byte results identical to the baseline; S1 30/30 and 14/14; S2 all 9 criteria. `tests/s3_loop.rs` 25/25, workspace 183 tests, `fmt` and `clippy -D warnings` clean.
- **Differences.** Behaviour: pages see a focused document from the first script, and focus events fire when focus moves instead of at the first click; no gate result depended on the old behaviour. Performance: about 7 ms more per launch in an interleaved comparison with and without the step (first call p50 218.5 against 211 ms, 80 runs each); no other measurable change. The S1 gate's launch and memory figures moved with host load, not with the change.

**Housekeeping.** The local `main` checkout was fast-forwarded to `a151d8b`. An empty T3 Code settings entry left from S2 testing was removed.

**Remaining risks.** The pilot is small (24 runs per tool, one model). Recommendations 1 and 2 are known defects still present. Focus emulation keeps pages focused even when no input arrives for a long time, as a person's foreground tab would.

**Open decisions.** D14 (foreground focus) is decided and approved. D12 now has a task-success pilot, still not powered.

**Approval.** The maintainer approved the follow-up on 2026-12-23 and agreed with the [recommendations](evidence/s3/bench/analysis-a151d8b.md#recommendations), deferring their implementation.

## S3 record

**Tested revision.** Code at commit `3dc2bb7` on branch `t3/schlub-s3-loop` (later commits add only evidence and documentation). The review fixes were first gated at `018a0a1`; the settling change in `fe3bdee` and the PR review fixes in `3dc2bb7` were each gated again in full. Same host and browser as S1 and S2: Ubuntu 24.04.5, kernel 7.0.0-44, x86-64, packaged Google Chrome 159.0.8154.112. Rust 1.95.0.

**Work completed.**

- **Observation.** One accessibility read per call builds a page index (`src/browser/index.rs`). Semantic, structure and text views, scopes, depth and cursors; 16 filtered revisions cached per session for exact deltas (`at` positions, moves by longest increasing subsequence). Scroll containers that hide content are records with their directions; status, alert and tooltip records carry their text; addresses mark withheld query strings (`?…`). ([interface](docs/interface.md), [D11](docs/decisions/D11-observation-loop.md))
- **Refs.** Fingerprinted with role, name and the item or section they sit in, so a recycled row or a renamed section retires the ref (`stale_ref`) instead of redirecting it.
- **Actions.** Click, double click, hover, tap, focus, fill, clear, type, key chords, check, select, pointer sequences, scroll (by distance, or to an element through the page and then each panel) and drag (HTML drag and drop or pointer). Each runs an actionability loop and, for pointer and touch input, an in-page dispatch guard installed at document creation in Schlub's isolated world. Effects are reported as none, dispatched, verified or unknown; an automatic retry happens only when the guard proves no input reached the page ([actionability](docs/actionability.md)).
- **Conditions and workflows.** Three-valued predicates (`visible`, `enabled`, `checked`, `textEquals`, `count`, `urlMatches`, `documentReady`, `dialog`, `changedSince`, `all`/`any`), `wait`, `expect` on actions, and `batch` with up to 16 steps and `when` guards.
- **Extraction and events.** Typed row extraction with frozen cursors and ref provenance; a bounded event ring (1,024) with gap reporting.
- **Deliverables.** [Agent guide](docs/agent-guide.md) with real requests and results, [S3 fixture pack](docs/fixtures-s3.md) (`fixture/src/s3.rs`), [actionability matrix](docs/actionability.md), the gate runner (`scripts/s3-gate.sh`), and the benchmark harness and jobs (`bench/`).

**Reproduce.**

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked                   # 177 tests; needs a supported Chrome
scripts/s3-gate.sh                                # passwordless sudo for unshare
OUT=evidence/s3/s1-regression scripts/s1-gate.sh  # the S1 gate on this build
OUT=evidence/s3/s2-regression scripts/s2-gate.sh  # the S2 gate on this build
bench/jobs.sh                                     # benchmarks (separate; see bench/README.md)
```

**Results (implementation readiness).**

- **S3 gate: pass** on all eight criteria, offline. 16 workflows × 10 seeds; 100-seed mutation run with 0 wrong-node actions (90 `ok`, each one correct write; 10 `stale_ref`, no write); 160/160 deltas exact (130/130 also against a fresh read); 14/14 stale bases and scopes explicit; conditional cart task in one request on 10/10 seeds; observation bytes and estimated tokens per workflow; `tests/s3_loop.rs` 24/24; workspace 182/182 ([report](evidence/s3/README.md)).
- **S1 gate on the S3 build: pass.** 30/30 runs, 14/14 negative cases, 0 denied-origin arrivals, nothing left behind. Wall p50 / p95 940 / 1,030 ms (S1 build 841 / 904). `fill` fell from 121 to 18 ms with the settle owed instead of paid; the scripted click that follows at once pays it instead (click with verification 617 ms, before 513), so the whole run is unchanged by design. Peak tree memory 382 MiB (409 at S1) ([settling and latency](evidence/s3/README.md#regression-gates-on-the-s3-build)).
- **S2 gate on the S3 build: pass**, all 9 criteria, including both independent MCP SDKs 3/3.
- **Formatting and lints** clean (`cargo fmt --check`, `clippy -D warnings`).
- **Context cost.** Ten MCP tools, 14,779 bytes (about 3,700 tokens), plus 481 bytes of server instructions.

**Benchmarks (separate from readiness).**

- **Completed, at `032b8d2`:** the controller benchmark, 120/120 measured runs and 30/30 diagnostics. Schlub averaged 2.9 calls and 1,717 response bytes per task, against 3.7 and 3,662 for Playwright MCP and 4.0 and 2,221 for agent-browser, with the lowest CPU and memory. agent-browser returned fewer bytes on 5 of 8 tasks ([comparison](docs/comparison.md#s3-task-benchmarks)).
- **Partial, at `032b8d2`:** the model-driven pilot, 35 of 72 runs. Schlub 8/11, Playwright MCP 11/12, agent-browser 12/12, no false successes. Schlub's T1 failures and slow T3 led to fixes in `d0b5549` (scroll containers, panel search, field values, message text).
- **Pending, on the merged S3 build:** `bench/jobs.sh controller agent`, as a separate overnight run. The agent job needs a logged-in `claude` CLI and spends model usage. Until it runs, no task-success comparison exists for the reviewed build. *Done 2026-12-23 at `a151d8b`: see the S3 follow-up above.*

**Deviations from the plan, with reasons.**

- **Frames are not reached.** Observation and locators cover the top document and open shadow roots. Frames, popups and dialogs beyond detection move to S4, which owns browser surfaces.
- **No touch gestures beyond tap.** `pointer` covers multi-step mouse gestures; multi-touch is not implemented.
- **Dialogs are detected, not handled.** An open dialog fails actions with `dialog_pending`; handling is S4 work.

**Changes at review.** The maintainer approved S3 on condition that the 100 ms post-action settle be optimized without trading away correctness. `fe3bdee` samples the expectation from the moment of input and makes the settle owed: an answer waits only when its content depends on a settled page (unverified outcome, requested delta, pending navigation); otherwise the next operation on the page settles first, measured from the input ([settling](docs/actionability.md#settling), D11 item 9). A new fixture page and test prove that a batch `when` and a later observation still see the page's full reaction (the test fails 3/3 with the owed settle disabled). Review also found D11 claiming that the model-driven pilot had been rerun; it had not, and the record was corrected. Automated review of PR #5 found two more defects, both fixed with regression tests that fail without the fix: a native `select` applied the option positions it had planned, so a list re-ordered or trimmed in between (for example by a focus handler) got the wrong option and still reported `verified` (now every value is matched again by value or label when applied, and a value that no longer matches selects nothing and fails with `stale_ref`; `native_select_resolves_values_when_applied`); and a ref whose element had been removed read as absent once and then as unknown, so `wait hidden` with `stableMs` could never complete (the ref table now keeps the reason; `removed_refs_stay_absent_across_checks`). The select test also showed that, before the first click in a fresh browser, a page's focus handler ran only at that click, not when Schlub focused the list. That is consistent with Chrome deferring focus events while its window has not been focused; Schlub does not turn on focus emulation. The test clicks once first so the race happens every run. Whether to enable focus emulation is an open follow-up, not changed at S3. *Resolved in the S3 follow-up: D14.*

**Defects found and fixed during S3.**

- A ticking clock beside a button changed its ref identity and failed one `long_polling` seed in the first official gate run. Identity now uses the item or section only.
- The guard's listeners were added after the page's own, so a correct refusal was reported as an unknown effect. They are now installed at document creation.
- The model-driven pilot found that the semantic view hid scroll containers (the model concluded a row did not exist), `textEquals` compared a field's element text rather than its value, and an unnamed status hid its message. All fixed with regression tests.
- An S2 regression check expected exactly eight MCP tools; S3 adds two. The expected list was updated; the criterion is unchanged.
- CI on `main` had failed since the S2 merge, and again on this branch, in `selection_errors_are_explicit` (`tests/s2_compat.rs`). It was a race in the test harness, not a product fault: `schlub run` refuses an unknown browser before reading its input, and the harness wrote the input after spawning, so the write broke on a closed pipe whenever the child exited first. The harness now writes input on its own thread and accepts a closed pipe (exit code and output are still asserted). An added case sends 1 MiB of input, more than a pipe holds, which made the old harness fail every time.
- Found by code review of the branch and fixed with regression tests where feasible: a click was retried after the page had seen pointer boundary events; `pointer` and `drag` could be retried although their moves were not judged; a failed guard read-back was silently treated as success and could leave a guard armed; drag measured its destination before scrolling to the source and could drop at a stale point, skipped cleanup on some errors and sent a release when nothing was pressed; a navigation to a new tab or download left the page waiting for a load that never came; a CSS match cap was never detected; `return: delta` with an open dialog stalled; scroll-to an element already in view reported a dispatch.

**Remaining risks and limitations.**

- **Large pages.** Every observation and actionability pass reads the full accessibility tree. Pages near the 16 MiB frame limit fail to observe.
- **Guard limits.** CSS `:hover` changes cannot be stopped. Keyboard input is guarded by focus identity only. In the first blank page the guard's listeners run after the page's, so blocks there are never retried.
- **Drag needs both ends on screen together.** Otherwise it is refused (`not_actionable`).
- **Benchmarks unproven for the final build.** See above. The pilot is not powered for success differences in any case.
- **Settling is a heuristic.** A reaction that starts more than 100 ms after the page's last activity is not waited for, by an answer or by the next operation (as before the change). Verified answers no longer report `page_busy`; the next operation settles instead.
- **Shared host.** Other workloads ran during the gates; timing differences under about 10% are noise.
- **No release.** S3 is approved and merged; no release exists or is authorized.

**Open decisions.** D11's S3 part is decided and approved, with item 9 (owed settling) added at review. D12 has controller evidence but no powered task-success comparison. D10 records the larger tool list (10 tools, 14,779 bytes).

**Next smallest unblocked task.** Run the pending benchmark jobs on the merged S3 build (`bench/jobs.sh`, overnight). Then decide whether pages should always see a focused window (focus emulation, found at PR review above) and measure it against the gates before changing it. S4 waits for the maintainer: when authorized, start with the target-lifecycle fixture (tabs and popups opened by a click, with the same strict ref and guard rules extended to frames).

## S2 record

**Tested revision.** Commit `983f377` on branch `t3/schlub-s2-contracts`. Same host and browser as S1: Ubuntu 24.04.5, kernel 7.0.0-44, x86-64, packaged Google Chrome 159.0.8154.112. Rust 1.95.0. The compatibility lab also covered ten other Chrome builds.

**Work completed.**

- **One contract, four adapters.** `schlub run --json`, `schlub stdio` (NDJSON JSON-RPC), `schlub mcp` (five MCP revisions from 2024-11-05 to 2026-07-28) and `schlub::client` all drive one controller. One operation registry generates the request schema, `describe` and the MCP tool list ([interface](docs/interface.md#s2-implemented-subset), [D10](docs/decisions/D10-contract-and-adapters.md)).
- **Contract features.** Closed versioned requests; capability discovery (`describe`, `schlub schema`); effect receipts and a per-lifetime ledger with replay and `id_conflict`; cancellation through every adapter; bounded results and queues; one disposable session per client lifetime. Closing stdin lets admitted requests finish; a signal cancels them.
- **Browser compatibility management.** A versioned manifest compiled into the binary (`compat/chromium.json`, revision 2), version detection, capability checks on a blank page, and statuses `tested`, `supported`, `unverified`, `too_old` and `incompatible`, with remedies `update_browser`, `update_schlub` or `select_browser`. Explicit browser selection by ID or path; nothing is ever downloaded, installed, downgraded or switched. `schlub doctor` reports all of this, and the same structured diagnosis reaches every adapter ([compatibility](docs/compatibility.md)).
- **Automated compatibility testing.** CI on every push (`.github/workflows/ci.yml`). A scheduled matrix over Chrome stable, beta, dev and canary (`compat.yml`). A local lab over pinned builds (`scripts/compat-lab.sh`). The maintenance process is in [compatibility](docs/compatibility.md#maintenance-process).
- **Deliverables.** Golden transcripts (`tests/golden/s2/`), focused schema and help, client examples (`examples/`, `reference/mcp-clients/`), clean-host install and host recipes ([guide](docs/guide.md)), a host compatibility table and supported-version policy ([compatibility](docs/compatibility.md#agent-hosts)), and a comparison with the closest tools ([comparison](docs/comparison.md)).

**Reproduce.**

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked                   # 118 tests; needs a supported Chrome
scripts/s2-gate.sh                                # passwordless sudo for unshare/ip/tcpdump
OUT=evidence/s2/s1-regression scripts/s1-gate.sh  # the S1 gate on this build
scripts/compat-lab.sh                             # installs builds under /opt/schlub-lab (sudo)
```

**Results.**

- **S2 gate.** All four adapters completed the S1 task 10/10. Golden replay matches across adapters. Two independent MCP SDKs passed discovery, tool call and cancellation 3/3. All 118 workspace tests pass with no network route. Zero non-fixture packets.
- **Agent hosts.** Claude Code 2.1.353, Codex 0.179.0 and T3 Code 0.1.17-nightly completed the task through MCP.
- **S1 baseline preserved.** The S1 gate passes on the S2 build. Wall p50 / p95 is 811 / 909 ms, against 841 / 904 ms. Peak tree memory is unchanged at 409 MiB.
- **Compatibility lab.** 11 builds met every expectation: Chrome for Testing 125 (refused, too old), 132, 140, 150, 155, 158 and 159 (tested), beta 161, dev 162 and canary 162 (unverified, run with a warning), and packaged stable 159.
- **Context cost.** The MCP tool list is 8 tools, 8,714 bytes, about 2,200 tokens. That is about 40% of Playwright MCP's default and 23% of chrome-devtools-mcp's.

**Deviations from the plan, with reasons.**

- **`session` and `tab` are optional** in requests, because there is one of each per lifetime ([D10](docs/decisions/D10-contract-and-adapters.md#deviations-from-the-interface-proposal)).
- **No MCP tool presets yet.** Eight tools are cheap enough.
- **Hand-written MCP server and CLI parser.** rmcp would have added 51 crates and 1.8 MB, and clap 14 crates, for no gain at this size (D10).
- **The sandbox check gained a second proof.** Builds that use the setuid `chrome-sandbox` helper hide their namespaces from an unprivileged reader. S2 now accepts an inherited-namespace proof with the same requirement, checked by a `--no-sandbox` negative control ([security](docs/security.md#s2-implementation)).
- **`doctor` is container-aware.** In a container whose seccomp filter blocks the sandbox, doctor names the filter instead of the browser.

**Defects found and fixed during S2.**

- An attach race, latent since S1: a browser could answer before its first page existed. It was seen once in 33 lab launches.
- End of input cancelled admitted work. It now drains.
- serde accepted arrays for objects.
- An oversized NDJSON line arriving whole was not caught.
- A non-Chromium binary produced `internal`.
- Blocking version probes ran on the async executor.
- Agent-facing errors echoed the configured browser path.
- Found by automated review of the pull request, and fixed with regression tests:
  - Ref numbers restarted after `session close` and `open`, so a ref kept from the earlier browser could name an unrelated element. Ref numbers are now unique for the whole process.
  - An MCP cancellation in the same input buffer as its call could be read before the call was registered, and was then ignored.
  - A Rust client call made after the controller had exited could wait forever.
  - The client built its cancellation ID by extending the operation ID, so a 58–64 character ID produced an invalid cancellation.

**Remaining risks and limitations.**

- **Sandbox proof needs review.** The inherited-namespace proof for the setuid helper is new security-relevant logic. Independent review of it is a **prerequisite for any public release** (tracked in [security](docs/security.md#s2-implementation) and the [release lane](docs/validation.md)).
- **Thin independent coverage of legacy MCP revisions.** Revisions 2025-06-18, 2025-03-26 and 2024-11-05 are checked only by Schlub's own tests. Two SDKs cover 2026-07-28 and 2025-11-25.
- **Scheduled compatibility job not yet run.** The scheduled `compat` workflow has not run on GitHub yet. Its beta, dev and canary install paths match the packages the lab unpacked. The lab covered those channels only as unpacked builds with the setuid helper, not as packaged installs with their own AppArmor profiles.
- **Untested majors.** Majors between the tested builds (for example 133–139) run only after their capability checks pass, with a warning.
- **Container sandbox remedy untested.** A custom seccomp profile allowing user namespaces is documented but untested. Only `seccomp=unconfined` was verified.
- **Slow sandbox refusal.** A browser running without its sandbox is refused only after the 15 s launch budget, because the verifier waits for evidence until then.
- **Controller memory.** The controller grew from 1.6 to 2.1 MiB PSS, tracking the binary's growth from 1.40 to 1.96 MB.
- **Shared host during measurements.** Another project's tests ran on the host during the gate runs. Differences under about 10% are noise.
- **Not merged or reviewed.** The S2 branch has no maintainer review yet and is not merged. No release exists or is authorized. *Resolved 2026-12-22: approved and merged in PR #4. No release exists.*
- **S1 limitations carried forward.** All S1 limitations below still apply, except where noted there.

**Open decisions.** D10's S2 part is decided and awaits review (*approved with S2*). D12 has comparison evidence but no task-success comparison yet; that needs S3 fixtures. D13 gained the per-build manifest.

**Approval.** The maintainer approved S2 on 2026-12-22. PR #4 merged it.

**Next smallest unblocked task (at S2 close; done in S3).** Start S3 with the frame-aware observation fixture. Extend locators past the top document behind the same strictness rules, and add the S3 fixture suite. Run that suite against agent-browser and Playwright MCP with equal browser flags, to give D12 a task-success comparison.

## S1 record

**Tested revision.** Commit `1a67186` on branch `t3/implement-schlub-phase-one`. Ubuntu 24.04.5, kernel 7.0.0-44, x86-64. Google Chrome 159.0.8154.112 with its setuid sandbox. Rust 1.95.0. The full environment manifest is in [`evidence/s1/gate.json`](evidence/s1/gate.json).

**Work completed.**

- Controller (`src/`). Covers launch and supervision, the pipe protocol client, origin policy, strict locators and refs, actionability and revalidation, honest effect reporting, cancellation and cleanup. See the [guide](docs/guide.md) and the [S1 interface subset](docs/interface.md#s1-implemented-subset).
- Fixture, grader, black-box runner and gate runner (`fixture/`). The gate runs in an isolated network namespace (`scripts/s1-gate.sh`). There is also a Playwright reference (`reference/playwright/`).
- Backend comparison closed as D1: direct adapter. The fluxwright-cdp spike is in `experiments/d1-fluxwright/`.

**Reproduce.**

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked          # 72 tests; needs a supported Chrome
scripts/s1-gate.sh                       # needs passwordless sudo for unshare/ip/tcpdump
```

**Results.**

- 30/30 fresh runs and 14/14 negative and boundary cases passed.
- 0 arrivals at the denied origin. 2,311 captured packets, all fixture traffic.
- 0 surviving processes, data roots or listeners.
- All workspace tests also pass inside the namespace.
- Baseline (p50 / p95):

  | Measure | Schlub | Playwright reference |
  | --- | --- | --- |
  | Wall time | 841 / 904 ms | 1,343 / 1,441 ms |
  | Launch | 130 / 191 ms | — |
  | Close | 123 / 166 ms | — |
  | Peak tree memory | 409 MiB | 417 MiB |
  | Controller memory | 1.6 MiB | 82 MiB |

  The fixture's own delay accounts for about 400 ms of each run.

**Deviations from the plan, with reasons.**

- **Shared font cache.** Schlub shares the fontconfig cache across jobs, under `$XDG_CACHE_HOME/schlub/fontconfig`. A per-job cache cost about 230 ms per launch. The cache holds no job data ([D1](docs/decisions/D1-backend.md#findings-that-changed-the-implementation), [security](docs/security.md#s1-implementation)).
- **No per-port firewall inside the namespace.** The per-port restriction is enforced by Schlub's policy and checked by packet capture. A separate firewall does not enforce it ([validation](docs/validation.md#first-fixture-and-grader)).
- **Two added error codes.** `not_actionable` and `navigation_failed`.
- **Exit code 5 covers cancellation.**
- **Hand-written CLI parsing.** clap is deferred to S2.

**Remaining risks and limitations.**

- **One host.** Only Chrome 159 on one Ubuntu host has been tested. The engine floor (132) is an untested assumption. Runner variance has not been measured, so treat differences below about 10% as noise. *S2: the floor now has evidence (Chrome for Testing 132 passes in the lab). The single host and the unmeasured variance remain.*
- **Sandbox requirement.** Chrome for Testing and Playwright-downloaded browsers cannot start their sandbox under Ubuntu's AppArmor user-namespace restriction. Schlub refuses them. *S2: with a root-owned setuid `chrome-sandbox` helper installed, they start sandboxed and Schlub accepts them (pending security review). Without a helper they are still refused.*
- **Font cache trust.** The shared font cache is the only state that outlives a job. It must stay free of page influence.
- **Large pages.** Semantic observation reads the full accessibility tree on each call, limited by the 16 MiB frame cap. Large pages need D11 work at S3.
- **Top document only.** Locators resolve only in the top document. Frames, popups, dialogs beyond detection, downloads and files are S3/S4 work.
- **SIGKILL leftovers.** If the controller is killed with SIGKILL, the browser dies, but the data root can remain in `$TMPDIR`.
- **Isolation in tests only.** The S1 network boundary comes from the test runner. Ordinary browsing still needs the S5 boundary ([security](docs/security.md#policy-enforcement)).
- **Review.** No maintainer has reviewed D1 or the implementation yet. *Resolved 2026-12-22: S1 and D1 approved.*

**Approval.** The maintainer approved S1 on 2026-12-22 and accepted D1 and the deviations above. PR #2 merged it.

**Open decisions.** D1 is closed. D10 (S2 schema and MCP presets) and D12 (maintenance cost) are next to inform.

**Next smallest unblocked task (at S1 close; done in S2).** Start S2 by deriving the CLI parser and a machine-readable schema from one typed operation registry. The current `src/protocol/request.rs` types are the starting point. First publish golden request and result fixtures for the S1 subset, including error cases and the `target`/`evidence` split, so later adapters are checked against them.

## Updating the record

Keep one active integration stage. For each pass add the tested revision, work completed, exact reproduction commands, environment, evidence links, remaining failures, open decision IDs and the next smallest unblocked task. Mark blocked work explicitly. Advance only after the [stage gate](docs/roadmap.md) passes. Distinguish passed, failed, skipped and unsupported. Preserve failed trials. Link immutable evidence or a checked-in redacted summary, never a secret-bearing trace. Record release availability independently of stage completion.

# D3: Sessions live in a held-open subprocess; no service or profile store in v1

**Status:** closed 2026-12-23 at S5, approved with S5 and merged in PR #12 (2026-12-24). Owner stage: S5. See [D15](D15-product-scope.md) for the triggers that would reopen a service.

## Context

An agent keeps browser state between turns through one of three shapes:

- a one-shot command per batch (`schlub run --json`), where each call starts a fresh browser;
- a held-open subprocess that the host starts and keeps (`schlub stdio`, `schlub mcp`, the Rust client);
- a long-running service, with a profile store that outlives clients.

Since S2, Schlub has had the first two. S5 measures them against each other, tests lifetime exhaustion, crash cleanup and rotation, and decides whether anything more is needed for v1.

## Measurements

On a release build at `7d240c4`, Chrome 159.0.8154.112 and six cores. The task fills and saves the S1 form, 20 tasks per mode ([`resources.json`](../../evidence/s5/resources.json), [`bench/s5/resources.mjs`](../../bench/s5/resources.mjs)).

| | One-shot `run --json` per batch | Held-open, one batch per task | Held-open, five calls per task |
| --- | ---: | ---: | ---: |
| Wall per task, p50 | 1,087 ms | 650 ms | 650 ms |
| Browser-tree CPU per task | 0.60 s | 0.12 s | 0.12 s |
| Peak tree memory (PSS) | 260 MiB | 284 MiB | 282 MiB |
| Peak processes | 19 | 19 | 19 |
| Writes exactly once | 20/20 | 20/20 | 20/20 |
| Roots or processes left after exit | 0 | 0 | 0 |

A single read-only call costs 472 ms one-shot (p50, including a 210 ms launch) against 15 ms warm in a held-open process. The first call of a held-open process costs 210 ms. Splitting a task into five calls costs nothing extra in a held-open process. Eight concurrent requests to one session were all answered, at a p50 of 2.3 ms.

**Lifetime.** One process admits 4,096 request IDs. The next new ID is refused at admission (`budget_exceeded`, "Start a new client to continue"), and a repeated ID still replays its receipt. A new process has no receipts ([tests](../s5.md#tests)). The S5 soaks first found this limit in practice: a scripted loop that sent four calls per task reached it after about 1,024 tasks, around ten minutes of continuous work. The soak client now rotates to a new process on that refusal, as a long-lived host must ([soak](../s5.md#resources)). An agent at a model's pace (5–10 calls per task, seconds per call) needs several hours of continuous work to reach it.

**Teardown and crash cleanup.** End of input, SIGTERM, SIGINT and a lost reader each remove the browser tree and the data root, in about 0.1–0.15 s. After SIGKILL the browser follows its controller, and `schlub cleanup` removes the root using the owner record ([lifetime](../s5.md#lifetime)). Twice during S5 a soak runner was killed, and its four held-open controllers each saw end of input and removed everything, leaving 0 processes and 0 roots.

## Decision

1. **The held-open subprocess is the supported way to keep a session.** It saves about 80% of browser CPU and 40% of wall time per task over one-shot batches, and it keeps tabs, refs, receipts and file grants. Hosts start it as an MCP server or a stdio child. Ending the host ends the session cleanly.
2. **`schlub run --json` remains** for single self-contained batches and shell-only use. It costs about 0.5 s and a browser launch per call. It accepts no file grants (S4c).
3. **No service, socket, daemon or profile store in v1.** The measured cost of the subprocess is small, and its failure behavior is simple: one owner, cleanup on every exit, and a proof-based cleanup after a crash. A service would add authority questions (who may attach) and state that outlives its owner, with no blocked task to justify them ([D15](D15-product-scope.md)).
4. **The 4,096-ID lifetime is kept.** Receipts are the duplicate-execution guarantee: a repeated ID never runs twice. Evicting old receipts would let an old ID run again. Rotation therefore belongs to the host: when the refusal arrives, start a new process. Nothing carries over, by design.

## Consequences and limits

- A host that never restarts its server stops working after 4,096 calls. Claude Code and Codex start their MCP servers with each session (as in the smokes). A session would need sustained, very long use to reach the limit, and reaching it is a clear, refused, non-destructive failure. Documented in [compatibility](../compatibility.md#agent-hosts).
- One-shot batches cannot keep refs between calls, so shell-only agents pay a fresh observation per batch.
- Sessions do not survive their process. There is no resume after a host restart.

## Revisit when

- A qualified host workflow keeps one server for days, or needs several clients on one browser.
- S9 needs state (a signed-in profile) that must outlive one process. That is an explicit D15 trigger.

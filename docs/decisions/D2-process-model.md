# D2: One disposable browser tree per controller, one writer

**Status:** closed 2026-12-23 at S5, approved with S5 and merged in PR #12 (2026-12-24). Owner stage: S5.

## Context

The working decision since the plan was one disposable browser tree per controller process, with one ordered writer per session, and independent processes for separate jobs. The alternatives were sharing one browser between controllers or jobs, and a pool of warm browsers. S5 was asked to measure four-process load, overload and long runs, and to confirm that browser memory dominates and nothing is shared across principals ([roadmap](../roadmap.md#s5--local-operation-and-integration)).

## Measurements

Release builds on Ubuntu 24.04, Chrome 159.0.8154.112, six reserved cores per run. Records: [`resources.json`](../../evidence/s5/resources.json), [`soak/plain-4x40.json`](../../evidence/s5/soak/plain-4x40.json), [`soak/mixed-4x120.json`](../../evidence/s5/soak/mixed-4x120.json) and [`soak/final-mixed-4x120.json`](../../evidence/s5/soak/final-mixed-4x120.json), from [`bench/s5`](../../bench/s5/README.md).

**Four processes for 40 minutes** (the roadmap asks for 30). Four held-open `schlub stdio` controllers, each with its own browser and private `TMPDIR`, submitted the S1 form in a loop with a unique value per task:

| Measure | Result |
| --- | --- |
| Tasks completed | 14,804 (3,699–3,703 per lane; the slowest lane did 99.95% of the median) |
| Writes | 14,812 submitted, each written exactly once; none duplicated, none unexpected |
| Restarts at the 4,096-ID lifetime | 12 (3 per lane), all clean: root gone and no process left, verified 8–31 ms after close; close p50 140 ms, max 276 ms |
| Browser tree per controller | 186–205 MB PSS with the mixed soak's four browsers also running, 16–17 processes |
| Controller | 5.6–8.1 MB RSS, 13 file descriptors throughout |
| Data root on disk | 2.6 MB after launch, levelling off near 18 MB |
| Growth across generations | none: every lane's drift was within 10% per hour on all five measures |
| Cross-session results, starvation, orphans, roots left, denied-listener arrivals | 0 |

Within one controller's life the controller's memory rises by about 2 MB, because the ledger keeps a receipt for each admitted ID up to the lifetime limit. It resets at the restart.

**Two hours, mixed tasks.** The first run passed seven of eight criteria: 63,647 tasks, each of 30,571 writes exactly once, 44 clean restarts, 994 sessions with no orphan. It failed the growth criterion on one lane's browser-tree PSS (26.5 MB per hour against a 26.0 MB limit). It shared the host with other browser work for its first hour and ran alone after that. Rerun with nothing else on the host, it passed all eight: 63,768 tasks, 30,630 writes each exactly once, 44 clean restarts, 991 sessions, and a browser-tree drift of −8 to +7 MB per hour against a 27 MB limit. Trees held 238–318 MB PSS with 19–22 processes; the controller 9–11 MB ([evidence](../../evidence/s5/README.md#soaks)). A confirming run on the final build passed all eight as well: 63,946 tasks, 30,715 writes each exactly once, 44 clean restarts, 996 sessions, trees 242–308 MB with 19–22 processes, drift −11 to +13 MB per hour.

**PSS depends on the host.** PSS divides shared pages, Chrome's code among them, between every process that maps them. One idle tree measured 441 MB alone and 223 MB while eight other browsers ran ([`pss-sharing.json`](../../evidence/s5/soak/pss-sharing.json)). A single tree on an idle host therefore accounts for about 410–440 MB. Each of several trees on one host accounts for about 200 MB.

**One-shot against held-open** ([D3](D3-integration-surface.md)): a one-shot batch peaks at 260 MiB and 19 processes, a held-open session at 284 MiB and 19 processes. The controller is a few megabytes in every mode. The browser tree is about 97% of the memory.

**Overload.** Eight concurrent requests to one session were all answered, at a p50 of 2.3 ms. Past the queue bound, a request is refused at once with `busy`, and the session continues (`overload_is_refused_and_recovers`). The bound was off by one before S5 ([lifetime](../s5.md#lifetime)).

## Decision

1. **One browser tree per controller, disposable.** Every controller launches its own browser with a fresh data root and removes both when it ends. Nothing is shared between controllers: no browser, profile, cookie jar, cache, ledger or file grant. Separate jobs and separate principals run separate controllers.
2. **One writer per session.** Requests to a session pass through one ordered slot, with a bounded queue and deadlines counted from arrival. Concurrency comes from more controllers, not from parallel writers in one browser.
3. **No pool or shared browser in v1.** A warm pool would save about 210 ms per launch, which held-open sessions already avoid after the first call, at the cost of shared state between principals and a long-lived component to supervise. Neither is justified by a blocked task.

## Consequences and limits

- Memory scales with the number of controllers: about 400 MB for the first tree on these pages, and about 200 MB for each further one, since the trees share Chrome's code. A host running many sessions at once needs that memory, and the operator sets how many run.
- A controller's lifetime is bounded by its 4,096 request IDs; rotation belongs to the host ([D3](D3-integration-surface.md)).
- The soaks used synthetic loopback pages. Heavier real pages use more memory per tree; the HTTP cache is capped at 64 MiB per data root, other profile stores are not ([limits](../s5.md#remaining-limits)).

## Revisit when

- A qualified workload needs more concurrent sessions than one host's memory allows.
- S9 needs a profile that outlives one controller (a [D15](D15-product-scope.md) trigger).

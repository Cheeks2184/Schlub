# Development state

**Planning complete. Implementation has not started.** The next authorized implementation task would begin at [S1](docs/roadmap.md#s1--one-complete-browser-task). Implementation requires a separate assignment.

| Stage | State | Evidence |
| --- | --- | --- |
| S1 Local browser | Next | None |
| S2 Contracts and clients | Pending | — |
| S3 Reliable actions and observation | Pending | — |
| S4 Browser surfaces and files | Pending | — |
| S5 Service and identities | Pending | — |
| S6 Visual capture | Pending | — |
| S7 Visual analysis | Pending | — |
| S8 Protected desktop handoff | Pending | — |
| S9 Scoped authorization | Pending | — |
| S10 Remote deployment | Pending | — |
| S11 Paired phone | Pending | — |
| S12 Stable release | Pending | — |

## First handoff

Start with a loopback fixture containing a labeled input, a button and a delayed confirmation backed by a submission counter. Compare one private-pipe Rust adapter with a small direct CDP path using that same fixture. Record compatibility, build cost, runtime measurements and cleanup before expanding the backend. No application scaffold, dependency pins, CI or benchmark corpus exists yet.

## Updating the record

Keep one active integration stage. For each pass add the tested revision, work completed, exact reproduction commands, environment, evidence links, remaining failures, open decision IDs and the next smallest unblocked task. Mark blocked work explicitly. Advance only after the [stage gate](docs/roadmap.md) passes. Distinguish passed, failed, skipped and unsupported. Preserve failed trials. Link immutable evidence or a checked-in redacted summary, never a secret-bearing trace. Record release availability independently of stage completion.

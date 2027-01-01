# S13b increment 2: the visibility check

What the check for [increment 2](../../../docs/s13b.md#increments) found on 2027-01-01, on the build it is committed with. Chrome 159, headless, Ubuntu 24.04, x86-64. No model-driven run was made, and no sealed or E2 material was read.

```sh
cargo test --locked --test s13b_visibility   # about 20 s
cd bench && node --test lib/visibility.test.mjs
```

[`fixture/visibility.json`](../../../fixture/visibility.json) has 24 entries: one or two for each of the 19 tasks the benchmark defines, and four development pages that show a result in a paragraph, a box, a table cell and a toast. They hold 103 statements, each a text that must be there, appear or be gone. How to add one is described in [validation](../../../docs/validation.md#visibility-check).

| | Today's default view | Page view |
| --- | --- | --- |
| Entries with something missing | 22 of 24 | 1 of 24 |
| Statements missed | 34 of 103 | 1 of 103 |

- **The check can fail.** Today's view misses 34 statements, and the test requires exactly those. Most are ordinary text: results in a paragraph, the words of a banner, which order a checkbox in a table belongs to.
- **That does not explain the sealed result.** A missed statement is one that a default answer does not carry. Agents can ask for more, and [E1](../../../docs/decisions/D18-page-interface.md#after-e1) did not find missing text to be a main cause.
- **The one miss of the page view.** L2-visible deletes one of 6,000 orders, and the page says so in a line at its top. The page is too large to read whole, so the read that Schlub recommends after the click covers the row's surroundings and not that line. A new default read shows it. Saying what changed ([increment 3](../../../docs/s13b.md#3--what-changed)) is meant to close this, and then the test demands that the exception goes.

## Limits

- One seed a task, two for the one whose outcome depends on it. The facts were written by the implementer from the pages, so the check guards against known needs and is no measure of unknown pages. That is E2's part.
- A statement counts as shown when its words stand on one line. Whether an agent finds and uses them is not tested.
- The development pages are new. The old fixtures are unchanged.

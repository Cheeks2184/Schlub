# Playwright reference for the S1 gate

Test-only. Never shipped, never a runtime dependency of Schlub.

`schlub-reference.mjs` accepts the same command line as `schlub run --json --allow-origin ORIGIN [--engine PATH]` and reads the canonical S1 fixture job on stdin. The S1 gate runner (`fixture/src/bin/s1-gate.rs`) drives it through the same runner, grader and process, memory, temporary-file and packet observations it uses for Schlub. It understands only that one job shape.

Fairness settings, so the comparison measures the tools and not their defaults:

- the same system Chrome binary, over Playwright's default pipe transport;
- the Chromium sandbox on (`chromiumSandbox: true`; Playwright's default adds `--no-sandbox`);
- requests outside the granted origin aborted with `context.route`;
- the same `--host-resolver-rules` as Schlub.

Install once, with network access, before running the gate. It fetches only `playwright-core` (no browser download, no install scripts):

```sh
cd reference/playwright
PLAYWRIGHT_SKIP_BROWSER_DOWNLOAD=1 npm ci --ignore-scripts --no-audit --no-fund
```

`scripts/s1-gate.sh` uses it automatically when `node_modules/playwright-core` exists. Set `REFERENCE=0` to skip it.

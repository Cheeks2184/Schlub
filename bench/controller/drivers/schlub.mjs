// Controller driver for Schlub MCP (test-only, never shipped).
//
// Uses the operations and request shapes from fixture/src/bin/s3-gate.rs for these
// tasks: semantic selectors, `expect` conditions, `scroll` with `to`, `when` batches
// for the conditional cart task, and `extract` with `column` for the table.
// The driver sees only what schlub_* returns (JSON envelopes in content[0].text).
// It never reads the DOM, the ledger or the truth endpoints.

import { listItemFor, orderKey, scaleCityFor, deepOrderFor, recentOrderFor } from "../../tasks.mjs";
import { experimentArgs } from "../../lib/experiments.mjs";

export const TOOL_ID = "schlub";
export const TOOL_LABEL = "Schlub MCP";
export const PROTOCOL_VERSION = "2025-06-18";
export const kind = "mcp";
// Schlub returns JSON envelopes with error codes (outcome_unknown, deadline), so the
// recovery measures about verification timeouts can be derived from its results.
export const REPORTS_ERROR_CODES = true;

/**
 * Full argv for the Schlub MCP server, before the systemd-run wrapper is applied.
 * `--engine` is the same Chrome binary the other tools launch; the server adds
 * headless mode, a fresh profile and the sandbox itself (see src/engine/launch.rs).
 * `cfg.schlubExperiments` (from BENCH_SCHLUB_EXPERIMENTS) adds experiment arms.
 */
export function serverArgv({ cfg, allowedOrigin }) {
  return [cfg.schlubBin, "mcp", "--allow-origin", allowedOrigin, "--engine", cfg.chrome, ...experimentArgs(cfg.schlubExperiments ?? [])];
}

/**
 * The scripted write's expectation. Silent tasks pass the action through unchanged. A
 * visible-result variant (task.statusTextFor, see tasks.mjs) instead waits for the page's
 * status line to name the write, which is the visible-result check the S4a comparison needs.
 */
function withVisibleResult(task, seed, act) {
  if (!task.statusTextFor) return act;
  return { ...act, expect: { kind: "visible", target: { role: "status", hasText: task.statusTextFor(seed) } } };
}

/** Parse the JSON envelope a Schlub tool returns in content[0].text. */
function envelope(r) {
  try {
    return JSON.parse(r.text);
  } catch {
    return null;
  }
}

function must(rec, r, what) {
  const o = envelope(r);
  if (!r.ok || !o || o.ok !== true) {
    throw new Error(`${what}: ${r.text.slice(0, 300)}`);
  }
  return o;
}

/**
 * Run one task. Returns { answer? } on completion. Throws on a driver-visible failure
 * (an unrecoverable error from the tool); the harness records it as the run's failure.
 */
export async function runTask({ client, rec, task, seed, url }) {
  const call = (name, args) => rec.mcp(client, name, args);
  const go = () => call("schlub_navigate", { kind: "go", url });

  switch (task.scriptId ?? task.id) {
    case "T1": {
      // The row is far down a recycled virtual list: observe the list, scroll the row
      // into existence, then delete it inside that row and expect the row to be gone.
      const item = listItemFor(seed);
      const row = { role: "listitem", hasText: `Item ${item}` };
      must(rec, await go(), "navigate");
      must(rec, await call("schlub_observe", { view: "semantic", scope: { role: "list", name: "Results" }, maxNodes: 50 }), "observe list");
      must(rec, await call("schlub_act", { kind: "scroll", target: { role: "list", name: "Results" }, to: row }), "scroll to row");
      must(
        rec,
        await call("schlub_act", {
          kind: "click",
          target: { role: "button", name: "Delete", within: row },
          expect: { kind: "count", target: row, equals: 0 },
        }),
        "delete row",
      );
      return {};
    }
    case "T2": {
      // The cookie banner is late (seeded 50-600 ms). Buy is attempted first; if the
      // banner covers it, the error names the occluder and gives its ref. Reject it
      // by that ref, then retry Buy once. A banner that never covers Buy needs no reject.
      must(rec, await go(), "navigate");
      // Observe first, as an agent would: if the banner is already up, reject it before Buy.
      const seen = must(rec, await call("schlub_observe", { view: "semantic", maxNodes: 40 }), "observe page").data;
      if ((seen.nodes ?? []).some((n) => n.role === "dialog" && n.name === "Cookie consent")) {
        rec.retry("cookie dialog visible at observation: reject before Buy");
        must(
          rec,
          await call("schlub_act", {
            kind: "click",
            target: { role: "button", name: "Reject", within: { role: "dialog", name: "Cookie consent" } },
          }),
          "reject banner (observed)",
        );
      }
      const buy = {
        kind: "click",
        target: { role: "button", name: "Buy" },
        expect: { kind: "textEquals", target: { role: "status" }, text: "Purchased" },
      };
      let r = await call("schlub_act", buy);
      let o = envelope(r);
      if (!o || o.ok !== true) {
        if (!o || o.error?.code !== "occluded") throw new Error(`buy failed: ${r.text.slice(0, 300)}`);
        const by = o.error?.detail?.occludedBy;
        if (!by || by.role !== "dialog" || typeof by.ref !== "string") {
          throw new Error(`occluder not described: ${r.text.slice(0, 300)}`);
        }
        rec.retry("late banner covered Buy: reject by ref, then retry Buy");
        must(
          rec,
          await call("schlub_act", { kind: "click", target: { role: "button", name: "Reject", within: { ref: by.ref } } }),
          "reject banner",
        );
        must(rec, await call("schlub_act", buy), "buy after reject");
      }
      return {};
    }
    case "T3": {
      must(rec, await go(), "navigate");
      must(rec, await call("schlub_act", { kind: "fill", target: { label: "Phone" }, text: "5551234567" }), "fill phone");
      must(rec, await call("schlub_act", { kind: "fill", target: { label: "Quantity" }, text: "3" }), "fill quantity");
      must(rec, await call("schlub_act", { kind: "fill", target: { label: "Name" }, text: "Zoë" }), "fill name");
      must(
        rec,
        await call("schlub_act", {
          kind: "click",
          target: { role: "button", name: "Save" },
          expect: { kind: "textEquals", target: { role: "status" }, text: "Saved" },
        }),
        "save",
      );
      return {};
    }
    case "T4": {
      // The whole conditional task is one batch: each step runs only if its `when`
      // holds (the banner is visible; the size control is enabled; Add is enabled).
      must(rec, await go(), "navigate");
      must(
        rec,
        await call("schlub_batch", {
          return: "summary",
          steps: [
            {
              op: "act",
              args: {
                kind: "click",
                target: { role: "button", name: "Reject" },
                expect: { kind: "hidden", target: { role: "dialog", name: "Cookie consent" } },
              },
              when: { kind: "visible", target: { role: "dialog", name: "Cookie consent" } },
            },
            {
              op: "act",
              args: { kind: "select", target: { label: "Size" }, values: ["M"] },
              when: { kind: "enabled", target: { label: "Size" } },
            },
            {
              op: "act",
              args: {
                kind: "click",
                target: { role: "button", name: "Add to cart" },
                expect: { kind: "textEquals", target: { role: "status" }, text: "Added to cart" },
              },
              when: { kind: "enabled", target: { role: "button", name: "Add to cart" } },
            },
          ],
        }),
        "cart batch",
      );
      return {};
    }
    case "T5": {
      must(rec, await go(), "navigate");
      let d = must(
        rec,
        await call("schlub_extract", {
          rows: { role: "row", within: { role: "table", name: "Orders" }, hasText: "#" },
          fields: [
            { key: "order", column: "Order", read: "text" },
            { key: "customer", column: "Customer", read: "text" },
            { key: "qty", column: "Qty", read: "text", type: "integer" },
            { key: "href", column: "Link", selector: { role: "link" }, read: "href" },
            { key: "paid", column: "Paid", selector: { role: "checkbox" }, read: "checked" },
          ],
          limit: 50,
        }),
        "extract table",
      ).data;
      const cols = d.columns;
      let rows = (d.rows ?? []).slice();
      while (typeof d.cursor === "string") {
        d = must(rec, await call("schlub_extract", { cursor: d.cursor }), "extract next page").data;
        rows = rows.concat(d.rows ?? []);
      }
      const idx = (k) => cols.indexOf(k);
      const answer = [];
      for (const row of rows) {
        const qty = row[idx("qty")];
        const paid = row[idx("paid")];
        if (paid === false && typeof qty === "number" && qty >= 5) answer.push(orderKey(row[idx("order")]));
      }
      return { answer };
    }
    case "T6": {
      must(rec, await go(), "navigate");
      must(
        rec,
        await call("schlub_act", {
          kind: "click",
          target: { role: "link", name: "Orders" },
          expect: { kind: "visible", target: { role: "heading", name: "Orders" } },
        }),
        "open orders",
      );
      must(
        rec,
        await call("schlub_act", withVisibleResult(task, seed, { kind: "click", target: { role: "button", name: "Cancel order 2" } })),
        "cancel order 2",
      );
      return {};
    }
    case "T7": {
      must(rec, await go(), "navigate");
      must(
        rec,
        await call(
          "schlub_act",
          withVisibleResult(task, seed, {
            kind: "click",
            target: { role: "button", name: "Edit", within: { role: "article", name: "Gamma" } },
          }),
        ),
        "edit Gamma",
      );
      return {};
    }
    case "T8": {
      must(rec, await go(), "navigate");
      must(
        rec,
        await call("schlub_act", withVisibleResult(task, seed, { kind: "click", target: { role: "button", name: "Archive message 9" } })),
        "archive 9",
      );
      return {};
    }
    // Large-page tasks (SCALE_TASKS). Each script follows the documented large-page route
    // (docs/agent-guide.md): when a whole read is refused, name a part by role and name and
    // act inside it. Like every script here it uses only documented affordances, never the
    // fixture's DOM structure, so where no documented route exists the run fails honestly.
    case "L1": {
      const billing = { role: "region", name: "Billing" };
      must(rec, await go(), "navigate");
      must(rec, await call("schlub_act", { kind: "fill", target: { label: "City", within: billing }, text: scaleCityFor(seed) }), "fill city");
      must(
        rec,
        await call("schlub_act", {
          kind: "click",
          target: { role: "button", name: "Save", within: billing },
          expect: { kind: "textEquals", target: { role: "status", within: billing }, text: "Saved" },
        }),
        "save",
      );
      return {};
    }
    case "L2": {
      // The row is not inside any small named part: the documented route is a target
      // `within` the row, named by its text. On a page too large to read whole this is
      // refused (budget_exceeded, nothing sent), which is the gap this task measures.
      const row = { role: "row", hasText: `Order #${deepOrderFor(seed)}` };
      must(rec, await go(), "navigate");
      must(
        rec,
        await call("schlub_act", withVisibleResult(task, seed, { kind: "click", target: { role: "button", name: "Delete", within: row } })),
        "delete row",
      );
      return {};
    }
    case "L3": {
      // Small at first: a whole read works and its ref is used for Load all. The click
      // grows and re-renders the page, so the Billing write goes through the named part.
      const billing = { role: "region", name: "Billing" };
      must(rec, await go(), "navigate");
      // The 200 rows do not fit one answer: follow the cursor until Load all appears.
      let page = must(rec, await call("schlub_observe", { view: "semantic" }), "observe page").data;
      let load = (page.nodes ?? []).find((n) => n.role === "button" && n.name === "Load all");
      while (!load && typeof page.cursor === "string") {
        page = must(rec, await call("schlub_observe", { cursor: page.cursor }), "observe next part").data;
        load = (page.nodes ?? []).find((n) => n.role === "button" && n.name === "Load all");
      }
      if (!load) throw new Error("Load all not in the observation");
      // No expectation: once the page has grown it is too large to check one outside a part,
      // and the next steps name the Billing part anyway.
      must(rec, await call("schlub_act", { kind: "click", target: { ref: load.ref } }), "load all");
      must(rec, await call("schlub_act", { kind: "fill", target: { label: "City", within: billing }, text: scaleCityFor(seed) }), "fill city");
      must(
        rec,
        await call("schlub_act", {
          kind: "click",
          target: { role: "button", name: "Save", within: billing },
          expect: { kind: "textEquals", target: { role: "status", within: billing }, text: "Saved" },
        }),
        "save",
      );
      return {};
    }
    case "L4": {
      // Too large at first: the whole read is refused and suggests parts. Show recent is in
      // the Display part; after it the page is small, so a whole read works again.
      const display = { role: "region", name: "Display" };
      must(rec, await go(), "navigate");
      const first = envelope(await call("schlub_observe", { view: "semantic", maxNodes: 50 }));
      if (first?.ok !== false || first.error?.detail?.reason !== "page_too_large") throw new Error(`expected page_too_large, got ${JSON.stringify(first).slice(0, 200)}`);
      must(rec, await call("schlub_act", { kind: "click", target: { role: "button", name: "Show recent", within: display } }), "show recent");
      const seen = must(rec, await call("schlub_observe", { view: "semantic", maxNodes: 100 }), "observe page").data;
      const k = recentOrderFor(seed);
      const del = (seen.nodes ?? []).find((n) => n.role === "button" && n.name === "Delete" && n.in === `Order #${k}`);
      if (!del) throw new Error(`no Delete for Order #${k} in the second observation`);
      must(rec, await call("schlub_act", withVisibleResult(task, seed, { kind: "click", target: { ref: del.ref } })), "delete row");
      return {};
    }
    default:
      throw new Error(`no Schlub script for ${task.scriptId ?? task.id}`);
  }
}

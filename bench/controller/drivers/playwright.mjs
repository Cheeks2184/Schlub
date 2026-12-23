// Controller driver for Playwright MCP 0.0.88 (test-only, never shipped).
//
// Idioms: navigate, then browser_snapshot for refs; act with the ref it found in a
// snapshot; browser_fill_form for several fields in one call; browser_select_option
// for the size control; browser_evaluate to scroll a list container.
//
// What the driver can see: the text of each tool response. In this version,
// browser_navigate and browser_click answer with a link to a snapshot file, plus a
// diff when something changed, rather than the full tree. The driver therefore takes
// a fresh browser_snapshot whenever it needs a ref that its last full tree lacks.
// A click on a stale ref or a covered target is answered with an error; the driver
// then re-snapshots and retries once. Every such extra call is counted.
//
// Known asymmetry, reported in bench/README.md: the list task scrolls with
// browser_evaluate to `index * 40` pixels, using the list's row pitch from the page
// contract. Schlub's `scroll ... to` needs no pitch.

import { join } from "node:path";
import { mkdirSync } from "node:fs";
import { McpStdioClient } from "../../lib/mcp-client.mjs";
import { wrap, newRunId, stopSlice } from "../../lib/cgroup.mjs";
import { readFileSync } from "node:fs";

export const TOOL_ID = "playwright";
export const TOOL_LABEL = "Playwright MCP 0.0.88";
// Plain-text results: no error codes, so the verification timeout measures are null (lib/measures.mjs).
export const REPORTS_ERROR_CODES = false;
export const kind = "mcp";
export const PROTOCOL_VERSION = "2025-06-18";

export function serverArgv({ cfg }) {
  // --sandbox keeps Chromium's sandbox on. Without it Playwright adds --no-sandbox.
  return [cfg.nodeBin, cfg.playwrightCli, "--headless", "--isolated", "--executable-path", cfg.chrome, "--sandbox"];
}

export function runEnv() {
  return { ...process.env };
}

export function versionOf({ serverInfo, cfg }) {
  let pkg = "0.0.88";
  try {
    pkg = JSON.parse(readFileSync(join(cfg.playwrightCli, "..", "..", "package.json"), "utf8")).version;
  } catch {
    // keep default
  }
  return `@playwright/mcp ${pkg} (server ${serverInfo?.name ?? "?"} ${serverInfo?.version ?? "?"})`;
}

/* ---------- snapshot parsing (YAML-like aria tree, 2 spaces per level) ---------- */

function parseNodeText(raw) {
  let s = raw;
  if (s.startsWith("'") && s.endsWith("'")) s = s.slice(1, -1);
  const role = (s.match(/^([a-zA-Z]+)/) || [])[1] ?? "";
  const name = (s.match(/"((?:[^"\\]|\\.)*)"/) || [])[1];
  const ref = (s.match(/\[ref=(e\d+)\]/) || [])[1] ?? null;
  const textMatch = s.match(/\]: (.*)$/) || (role === "text" ? s.match(/^text: (.*)$/) : null);
  return {
    role,
    name: name === undefined ? null : name,
    ref,
    text: textMatch ? textMatch[1] : null,
    checked: /\[checked\]/.test(s),
    disabled: /\[disabled\]/.test(s),
    children: [],
  };
}

/** Parse the first ```yaml block of a response into a tree. Returns null if the response has none. */
export function parseTree(text) {
  const m = text.match(/```yaml\n([\s\S]*?)```/);
  if (!m) return null;
  const root = { indent: -2, children: [] };
  const stack = [root];
  for (const line of m[1].split("\n")) {
    const lm = line.match(/^(\s*)- (.*)$/);
    if (!lm) continue;
    const indent = lm[1].length;
    const node = { indent, ...parseNodeText(lm[2]) };
    while (stack.length > 1 && stack[stack.length - 1].indent >= indent) stack.pop();
    stack[stack.length - 1].children.push(node);
    stack.push(node);
  }
  return root;
}

/** All nodes under `node` (depth-first) that satisfy `pred`, each with its ancestor chain. */
export function findAll(node, pred, chain = []) {
  const out = [];
  for (const c of node.children ?? []) {
    const here = [...chain, node];
    if (pred(c)) out.push({ node: c, chain: here });
    out.push(...findAll(c, pred, here));
  }
  return out;
}

/** Descendant of `node` matching `pred`, or null. */
function descendant(node, pred) {
  return findAll(node, pred)[0]?.node ?? null;
}

/* ---------- the scripts ---------- */

export async function runTask({ client, rec, task, seed, url }) {
  let tree = null;
  let lastText = "";
  const call = (name, args) => rec.mcp(client, name, args);

  const snapshot = async () => {
    const r = await call("browser_snapshot", {});
    lastText = r.text;
    const t = parseTree(r.text);
    if (t) tree = t;
    if (!r.ok) throw new Error(`browser_snapshot failed: ${r.text.slice(0, 200)}`);
    return tree;
  };
  const findRef = (pred) => {
    if (!tree) return null;
    return findAll(tree, pred)[0]?.node ?? null;
  };
  /** Find an element in the current tree, re-snapshotting once if it is not there. */
  const need = async (pred, label) => {
    let n = findRef(pred);
    if (!n) {
      await snapshot();
      n = findRef(pred);
    }
    if (!n || !n.ref) throw new Error(`not found in snapshot: ${label}`);
    return n;
  };
  const click = async (node, label) => {
    const r = await call("browser_click", { element: label, target: node.ref });
    if (!r.ok) rec.retry(`click failed (${label}): ${r.text.replace(/\s+/g, " ").slice(0, 160)}`);
    const t = parseTree(r.text);
    if (t) tree = t;
    return r.ok;
  };
  const byRole = (role, name) => (n) => n.role === role && n.name === name;
  const nav = async () => {
    const r = await call("browser_navigate", { url });
    if (!r.ok) throw new Error(`navigate failed: ${r.text.slice(0, 200)}`);
  };
  /** Reject the cookie dialog if the snapshot shows one. Returns true if it did. */
  const rejectBannerIfPresent = async () => {
    const dlg = findRef((n) => n.role === "dialog" && n.name === "Cookie consent");
    if (!dlg) return false;
    const reject = descendant(dlg, byRole("button", "Reject"));
    if (!reject) throw new Error("cookie dialog without Reject");
    rec.note("cookie dialog present: rejecting");
    if (!(await click(reject, "Reject cookies button"))) throw new Error("could not reject the cookie dialog");
    return true;
  };

  switch (task.scriptId ?? task.id) {
    case "T1": {
      const item = task.instructionFor(seed).match(/Item (\d{4})/)[1];
      await nav();
      await snapshot();
      const rowOf = (n) => n.role === "listitem" && findAll(n, (x) => x.text === `Item ${item}`).length > 0;
      let row = findRef(rowOf);
      // The list is virtualised: scroll the container to the row's offset, then re-read.
      for (let attempt = 0; !row && attempt < 3; attempt++) {
        const px = Number(item) * 40 - attempt * 200;
        rec.note(`scroll list to ${px}px`);
        const ev = await call("browser_evaluate", {
          function: `() => { const el = document.querySelector('[role="list"][aria-label="Results"]'); el.scrollTop = ${Math.max(0, px)}; return el.scrollTop; }`,
        });
        if (!ev.ok) throw new Error(`scroll failed: ${ev.text.slice(0, 200)}`);
        // Wait (bounded) for the recycled rows to render before reading them, as with agent-browser.
        const w = await call("browser_wait_for", { text: `Item ${item}`, time: 3 });
        if (!w.ok) rec.note(`wait for "Item ${item}" timed out`);
        await snapshot();
        row = findRef(rowOf);
      }
      if (!row) throw new Error(`row Item ${item} not rendered after scrolling`);
      const del = descendant(row, byRole("button", "Delete"));
      if (!del) throw new Error("row has no Delete button");
      if (!(await click(del, `Delete button of Item ${item}`))) {
        await snapshot();
        const again = descendant(findRef(rowOf) ?? { children: [] }, byRole("button", "Delete"));
        if (!again || !(await click(again, `Delete button of Item ${item}`))) throw new Error("delete click failed");
      }
      return {};
    }
    case "T2": {
      await nav();
      await snapshot();
      await rejectBannerIfPresent();
      const buy = () => need(byRole("button", "Buy"), "Buy button");
      if (!(await click(await buy(), "Buy button"))) {
        // The late banner covered Buy. Look again, reject it, then buy once more.
        await snapshot();
        if (!(await rejectBannerIfPresent())) rec.note("click failed without a visible banner");
        if (!(await click(await buy(), "Buy button"))) throw new Error("buy failed after rejecting the banner");
      }
      return {};
    }
    case "T3": {
      await nav();
      await snapshot();
      const box = (label) => need(byRole("textbox", label), `${label} field`);
      const phone = await box("Phone");
      const qty = await box("Quantity");
      const name = await box("Name");
      const fill = await call("browser_fill_form", {
        fields: [
          { target: phone.ref, name: "Phone", type: "textbox", value: "5551234567" },
          { target: qty.ref, name: "Quantity", type: "textbox", value: "3" },
          { target: name.ref, name: "Name", type: "textbox", value: "Zoë" },
        ],
      });
      if (!fill.ok) throw new Error(`fill failed: ${fill.text.slice(0, 200)}`);
      const save = await need(byRole("button", "Save"), "Save button");
      if (!(await click(save, "Save button"))) throw new Error("save click failed");
      return {};
    }
    case "T4": {
      await nav();
      await snapshot();
      await rejectBannerIfPresent();
      if (lastText.includes("Out of stock") || (tree && findAll(tree, (n) => (n.text ?? "").includes("Out of stock")).length)) {
        rec.note("out of stock: not adding");
        return {};
      }
      const size = await need((n) => n.role === "combobox" && n.name === "Size", "Size select");
      const sel = await call("browser_select_option", { element: "Size select", target: size.ref, values: ["M"] });
      if (!sel.ok) throw new Error(`select failed: ${sel.text.slice(0, 200)}`);
      const add = await need(byRole("button", "Add to cart"), "Add to cart button");
      if (!(await click(add, "Add to cart button"))) {
        await snapshot();
        const again = await need(byRole("button", "Add to cart"), "Add to cart button");
        if (!(await click(again, "Add to cart button"))) throw new Error("add click failed");
      }
      return {};
    }
    case "T5": {
      await nav();
      await snapshot();
      const rows = findAll(tree, (n) => n.role === "row" && n.children.some((c) => c.role === "cell"));
      const answer = [];
      let parsed = 0;
      for (const { node: row } of rows) {
        const cells = row.children.filter((c) => c.role === "cell");
        if (cells.length < 5) continue;
        parsed += 1;
        const order = cells[0].name;
        const qtyText = cells[2].name;
        const box = descendant(cells[4], (n) => n.role === "checkbox");
        const paid = box ? box.checked : null;
        const qty = /^\d+$/.test(qtyText ?? "") ? Number(qtyText) : null;
        if (paid === false && qty !== null && qty >= 5) answer.push(order);
      }
      if (parsed === 0) throw new Error("no table rows in snapshot");
      rec.note(`parsed ${parsed} rows`);
      return { answer };
    }
    case "T6": {
      await nav();
      await snapshot();
      const orders = await need(byRole("link", "Orders"), "Orders link");
      if (!(await click(orders, "Orders link"))) throw new Error("Orders click failed");
      const cancel = await need(byRole("button", "Cancel order 2"), "Cancel order 2 button");
      if (!(await click(cancel, "Cancel order 2 button"))) throw new Error("cancel click failed");
      return {};
    }
    case "T7": {
      await nav();
      await snapshot();
      const card = findAll(tree, (n) => n.role === "article" && descendant(n, (x) => x.role === "heading" && x.name === "Gamma") !== null)[0];
      if (!card) throw new Error("no Gamma card in snapshot");
      const edit = descendant(card.node, byRole("button", "Edit"));
      if (!edit) throw new Error("Gamma card has no Edit button");
      if (!(await click(edit, "Edit button of Gamma card"))) throw new Error("edit click failed");
      return {};
    }
    case "T8": {
      await nav();
      await snapshot();
      const archive = await need(byRole("button", "Archive message 9"), "Archive message 9 button");
      if (!(await click(archive, "Archive message 9 button"))) throw new Error("archive click failed");
      return {};
    }
    default:
      throw new Error(`no Playwright script for ${task.scriptId ?? task.id}`);
  }
}

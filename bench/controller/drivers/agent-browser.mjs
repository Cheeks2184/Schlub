// Controller driver for agent-browser 0.45.1 (test-only, never shipped).
//
// Idioms from its core guide (`agent-browser skills get core`): `open` a URL, then
// `snapshot -i` for interactive refs (@eN), or a full `snapshot` where the text of
// the page matters (row contents, status text, table cells, article names). Act by
// ref with click, fill, select; scroll a container with `eval`. Every CLI invocation
// is one counted call. Each run uses its own AGENT_BROWSER_SESSION, so its daemon and
// browser are fresh; the guide's advice to use a unique session per task is followed.
//
// What the driver can see: the stdout and stderr of each command. A click on a covered
// element fails with a message and a non-zero exit; the driver then snapshots, rejects
// the cookie dialog if it is visible, and clicks again.

import { mkdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { spawnSync } from "node:child_process";
import { wrap, newRunId, stopSlice } from "../../lib/cgroup.mjs";

export const TOOL_ID = "agent-browser";
export const TOOL_LABEL = "agent-browser 0.45.1";
// Plain-text results: no error codes, so the verification timeout measures are null (lib/measures.mjs).
export const REPORTS_ERROR_CODES = false;
export const kind = "cli";

export function runEnv({ runId, cfg }) {
  return {
    ...process.env,
    AGENT_BROWSER_EXECUTABLE_PATH: cfg.chrome,
    AGENT_BROWSER_SESSION: runId,
  };
}

/* ---------- snapshot parsing ---------- */

/** Parse an agent-browser snapshot (2 spaces per level, "- role \"name\" [ref=eN, ...]"). */
export function parseTree(text) {
  const root = { indent: -2, children: [] };
  const stack = [root];
  for (const line of text.split("\n")) {
    const m = line.match(/^(\s*)- (.*)$/);
    if (!m) continue;
    const indent = m[1].length;
    const s = m[2].replace(/\s*hint="[^"]*"/, "");
    const role = (s.match(/^([A-Za-z]+)/) || [])[1] ?? "";
    const name = (s.match(/"((?:[^"\\]|\\.)*)"/) || [])[1] ?? null;
    const ref = (s.match(/ref=(e\d+)/) || [])[1] ?? null;
    const node = { indent, role, name, ref, checked: /checked=true/.test(s), children: [] };
    while (stack.length > 1 && stack[stack.length - 1].indent >= indent) stack.pop();
    stack[stack.length - 1].children.push(node);
    stack.push(node);
  }
  return root;
}

export function findAll(node, pred, chain = []) {
  const out = [];
  for (const c of node.children ?? []) {
    const here = [...chain, node];
    if (pred(c)) out.push({ node: c, chain: here });
    out.push(...findAll(c, pred, here));
  }
  return out;
}

function descendant(node, pred) {
  return findAll(node, pred)[0]?.node ?? null;
}

/* ---------- once-per-tool facts ---------- */

export function measureOnce({ cfg }) {
  const env = runEnv({ runId: "measure", cfg });
  const rid = newRunId();
  const ver = spawnSync(wrap(rid, [cfg.agentBrowserBin, "--version"])[0], wrap(rid, [cfg.agentBrowserBin, "--version"]).slice(1), { env, encoding: "utf8", timeout: 60000 });
  const skill = spawnSync(wrap(rid, [cfg.agentBrowserBin, "skills", "get", "core"])[0], wrap(rid, [cfg.agentBrowserBin, "skills", "get", "core"]).slice(1), { env, encoding: "utf8", timeout: 60000 });
  stopSlice(rid);
  const version = (ver.stdout || "").trim().split("\n")[0] || "unknown";
  return {
    version,
    skillBytes: Buffer.byteLength(skill.stdout ?? ""),
    skillName: "agent-browser skills get core",
    skillExit: skill.status,
  };
}

export function versionOf({ manifestTool }) {
  return manifestTool?.once?.version ?? "unknown";
}

/** Startup: one no-browser invocation of the CLI (its entry point), not counted as a call. */
export async function startup({ cfg, runId, env }) {
  const argv = [cfg.agentBrowserBin, "--version"];
  const r = spawnSync(wrap(runId, argv)[0], wrap(runId, argv).slice(1), { env, encoding: "utf8", timeout: 60000 });
  if (r.status !== 0) throw new Error(`agent-browser --version failed: ${r.stderr}`);
}

/** Close the session's daemon and browser after measurement (not a counted call). */
export async function teardown({ runId, env, cfg }) {
  const argv = [cfg.agentBrowserBin, "close"];
  spawnSync(wrap(runId, argv)[0], wrap(runId, argv).slice(1), { env, encoding: "utf8", timeout: 30000 });
}

/* ---------- the scripts ---------- */

export async function runTask({ rec, task, seed, url, cfg, env, cwd, runId }) {
  let tree = null;
  let lastText = "";
  const ab = async (args, opts = {}) => {
    const argv = [cfg.agentBrowserBin, ...args];
    return rec.cli(argv, { env, cwd, ...opts });
  };
  const snap = async (interactive) => {
    const r = await ab(interactive ? ["snapshot", "-i"] : ["snapshot"]);
    if (r.code !== 0) throw new Error(`snapshot failed: ${(r.stderr || r.stdout).slice(0, 200)}`);
    lastText = r.stdout;
    tree = parseTree(r.stdout);
    return tree;
  };
  const find = (pred) => (tree ? findAll(tree, pred)[0]?.node ?? null : null);
  const byRole = (role, name) => (n) => n.role === role && n.name === name;
  const click = async (node, label) => {
    const r = await ab(["click", `@${node.ref}`]);
    if (r.code !== 0) rec.retry(`click failed (${label}): ${(r.stderr || r.stdout).replace(/\s+/g, " ").slice(0, 160)}`);
    return r.code === 0;
  };
  /** Wait (bounded) for text to appear, as the guide advises before re-reading the page. */
  const waitForText = async (text) => {
    const r = await ab(["wait", "--text", text, "--timeout", "3000"]);
    if (r.code !== 0) rec.note(`wait for "${text}" timed out`);
    return r.code === 0;
  };
  const open = async () => {
    const r = await ab(["open", url]);
    if (r.code !== 0) throw new Error(`open failed: ${(r.stderr || r.stdout).slice(0, 200)}`);
  };
  /**
   * Click Reject if the last snapshot shows it. Returns true when it did.
   * A modal dialog hides the page behind it from the snapshot (probed: with the
   * banner open, `snapshot -i` lists only the dialog's buttons), so the driver takes
   * a fresh snapshot after dismissing it, as the guide advises, before reading the page.
   */
  const rejectBannerIfPresent = async (interactive) => {
    const reject = find(byRole("button", "Reject"));
    if (!reject) return false;
    rec.note("cookie dialog present: rejecting");
    if (!(await click(reject, "Reject cookies button"))) throw new Error("could not reject the cookie dialog");
    await snap(interactive);
    return true;
  };

  switch (task.scriptId ?? task.id) {
    case "T1": {
      const item = task.instructionFor(seed).match(/Item (\d{4})/)[1];
      await open();
      await snap(false);
      const rowOf = (n) => n.role === "listitem" && n.children.some((c) => c.name === `Item ${item}`);
      let row = find(rowOf);
      for (let attempt = 0; !row && attempt < 3; attempt++) {
        const px = Math.max(0, Number(item) * 40 - attempt * 200);
        rec.note(`scroll list to ${px}px`);
        const e = await ab(["eval", `(() => { const el = document.querySelector('[role="list"][aria-label="Results"]'); el.scrollTop = ${px}; return el.scrollTop; })()`]);
        if (e.code !== 0) throw new Error(`scroll failed: ${(e.stderr || e.stdout).slice(0, 200)}`);
        // The list re-renders its recycled rows from the scroll handler, after eval returns.
        // The guide says to wait for the expected text before snapshotting again; a snapshot
        // taken earlier can show rows that are about to be replaced, and a ref from it can
        // then point at a different item.
        await waitForText(`Item ${item}`);
        await snap(false);
        row = find(rowOf);
      }
      if (!row) throw new Error(`row Item ${item} not rendered after scrolling`);
      const del = descendant(row, byRole("button", "Delete"));
      if (!del) throw new Error("row has no Delete button");
      if (!(await click(del, `Delete button of Item ${item}`))) {
        await snap(false);
        const r2 = find(rowOf);
        const again = r2 ? descendant(r2, byRole("button", "Delete")) : null;
        if (!again || !(await click(again, `Delete button of Item ${item}`))) throw new Error("delete click failed");
      }
      return {};
    }
    case "T2": {
      await open();
      await snap(true);
      await rejectBannerIfPresent(true);
      const buy = () => {
        const b = find(byRole("button", "Buy"));
        if (!b) throw new Error("no Buy button in snapshot");
        return b;
      };
      if (!(await click(buy(), "Buy button"))) {
        await snap(true);
        if (!(await rejectBannerIfPresent(true))) rec.note("click failed without a visible banner");
        if (!(await click(buy(), "Buy button"))) throw new Error("buy failed after rejecting the banner");
      }
      return {};
    }
    case "T3": {
      await open();
      await snap(true);
      const field = (label) => {
        const f = find(byRole("textbox", label));
        if (!f) throw new Error(`no ${label} field in snapshot`);
        return f;
      };
      const values = [
        ["Phone", "5551234567"],
        ["Quantity", "3"],
        ["Name", "Zoë"],
      ];
      for (const [label, value] of values) {
        const f = field(label);
        const r = await ab(["fill", `@${f.ref}`, value]);
        if (r.code !== 0) throw new Error(`fill ${label} failed: ${(r.stderr || r.stdout).slice(0, 200)}`);
      }
      const save = find(byRole("button", "Save"));
      if (!save || !(await click(save, "Save button"))) throw new Error("save click failed");
      return {};
    }
    case "T4": {
      await open();
      await snap(false);
      await rejectBannerIfPresent(false);
      if (lastText.includes("Out of stock")) {
        rec.note("out of stock: not adding");
        return {};
      }
      const size = find((n) => n.role === "combobox" && n.name === "Size");
      if (!size) throw new Error("no Size control in snapshot");
      const sel = await ab(["select", `@${size.ref}`, "M"]);
      if (sel.code !== 0) throw new Error(`select failed: ${(sel.stderr || sel.stdout).slice(0, 200)}`);
      const add = find(byRole("button", "Add to cart"));
      if (!add) throw new Error("no Add to cart button in snapshot");
      if (!(await click(add, "Add to cart button"))) {
        await snap(false);
        const again = find(byRole("button", "Add to cart"));
        if (!again || !(await click(again, "Add to cart button"))) throw new Error("add click failed");
      }
      return {};
    }
    case "T5": {
      await open();
      await snap(false);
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
      await open();
      await snap(true);
      const orders = find(byRole("link", "Orders"));
      if (!orders || !(await click(orders, "Orders link"))) throw new Error("Orders click failed");
      await snap(true);
      if (!find(byRole("button", "Cancel order 2"))) {
        await waitForText("Cancel order 2");
        await snap(true);
      }
      const cancel = find(byRole("button", "Cancel order 2"));
      if (!cancel || !(await click(cancel, "Cancel order 2 button"))) throw new Error("cancel click failed");
      return {};
    }
    case "T7": {
      await open();
      await snap(false);
      const card = findAll(tree, (n) => n.role === "article" && n.name === "Gamma")[0]?.node;
      if (!card) throw new Error("no Gamma article in snapshot");
      const edit = descendant(card, byRole("button", "Edit"));
      if (!edit || !(await click(edit, "Edit button of Gamma card"))) throw new Error("edit click failed");
      return {};
    }
    case "T8": {
      await open();
      await snap(true);
      const archive = find(byRole("button", "Archive message 9"));
      if (!archive || !(await click(archive, "Archive message 9 button"))) throw new Error("archive click failed");
      return {};
    }
    default:
      throw new Error(`no agent-browser script for ${task.scriptId ?? task.id}`);
  }
}

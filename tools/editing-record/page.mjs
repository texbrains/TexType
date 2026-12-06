// Today's editor page (the TypeScript editor, built: npm run build:ui) open in a headless browser for the recorders of
// this folder: the built pages served, the app's commands stood in for, the page driven through the DevTools protocol
// (test tooling only). Node built-in modules only. Only for the move of the editor to Rust.
import { spawn } from "node:child_process";
import { createServer } from "node:http";
import { readFileSync, readdirSync, existsSync } from "node:fs";
import { extname, join } from "node:path";
import { fileURLToPath } from "node:url";

export const root = fileURLToPath(new URL("../../", import.meta.url));

/**
 * The formulas the sessions are made of: every formula of the TeX-typeset cases (testing/corpus/tex-layout/cases),
 * which TeX set without an error; not the engine's own stress list of odd input.
 */
export function formulas() {
  const dir = join(root, "testing/corpus/tex-layout/cases");
  const out = [];
  for (const group of readdirSync(dir).sort())
    for (const file of readdirSync(join(dir, group)).sort()) {
      if (!file.endsWith("-display.json")) continue;
      const c = JSON.parse(readFileSync(join(dir, group, file), "utf8"));
      if (c.errors.length === 0 && c.source.trim()) out.push(c.source);
    }
  return [...new Set(out)];
}
const browser = process.argv[process.argv.indexOf("--browser") + 1];
if (!browser || !existsSync(browser)) throw new Error("--browser <path to Chrome or Edge> is needed");
const dist = join(root, "ui/app-ui/dist");
if (!existsSync(join(dist, "editor.html"))) throw new Error("build the pages first: npm run build:ui");

// the built pages, served
const types = { ".html": "text/html", ".js": "text/javascript", ".css": "text/css", ".json": "application/json", ".otf": "font/otf", ".woff2": "font/woff2", ".svg": "image/svg+xml", ".png": "image/png" };
const server = createServer((req, res) => {
  const path = join(dist, decodeURIComponent(new URL(req.url, "http://x").pathname));
  if (!path.startsWith(dist) || !existsSync(path)) {
    res.writeHead(404).end();
    return;
  }
  res.writeHead(200, { "content-type": types[extname(path)] ?? "application/octet-stream" }).end(readFileSync(path));
});
await new Promise((ok) => server.listen(0, "127.0.0.1", ok));
const port = server.address().port;

// the browser, headless, with its DevTools endpoint
// (a Linux server without user namespaces runs the browser without its sandbox: test tooling, local pages only)
const sandbox = process.platform === "linux" ? ["--no-sandbox"] : [];
const chrome = spawn(browser, [...sandbox, "--headless=new", "--remote-debugging-port=0", "--no-first-run", "--no-default-browser-check", `--user-data-dir=${join(root, "target/editing-record/profile")}`, "about:blank"], { stdio: ["ignore", "ignore", "pipe"] });
const wsUrl = await new Promise((ok, fail) => {
  let text = "";
  chrome.stderr.on("data", (d) => {
    text += d;
    const m = text.match(/DevTools listening on (ws:\/\/\S+)/);
    if (m) ok(m[1]);
  });
  chrome.on("exit", () => fail(new Error(`the browser stopped: ${text}`)));
});

/** A DevTools client of one page. */
async function connect(url) {
  const ws = new WebSocket(url);
  await new Promise((ok) => ws.addEventListener("open", ok, { once: true }));
  let id = 0;
  const waiting = new Map();
  ws.addEventListener("message", (e) => {
    const msg = JSON.parse(e.data);
    if (msg.id && waiting.has(msg.id)) {
      const { ok, fail } = waiting.get(msg.id);
      waiting.delete(msg.id);
      msg.error ? fail(new Error(JSON.stringify(msg.error))) : ok(msg.result);
    }
  });
  return {
    send: (method, params = {}, sessionId) =>
      new Promise((ok, fail) => {
        const n = ++id;
        waiting.set(n, { ok, fail });
        ws.send(JSON.stringify({ id: n, method, params, ...(sessionId ? { sessionId } : {}) }));
      }),
    close: () => ws.close(),
  };
}

const cdp = await connect(wsUrl);
const { targetId } = await cdp.send("Target.createTarget", { url: "about:blank" });
const { sessionId } = await cdp.send("Target.attachToTarget", { targetId, flatten: true });
const send = (m, p) => cdp.send(m, p, sessionId);
await send("Page.enable");
await send("Runtime.enable");
// the app's commands, stood in for: the formula to open comes from window.__nextInput; layouts are not kept
await send("Page.addScriptToEvaluateOnNewDocument", {
  // every session starts from the same candidate order: an accepted command is not stored as the user's history
  // (the history-based ranking is the user's, not an editing rule)
  source: `window.addEventListener("kernel-command-accepted", (event) => event.stopImmediatePropagation(), true);
window.__handlers = {};
window.__TAURI__ = {
  core: { invoke: async (command) => command === "editor_input" ? window.__nextInput ?? null : command === "layout_read" ? null : null },
  event: { listen: async (name, handler) => { window.__handlers[name] = handler; } },
};`,
});
await send("Emulation.setDeviceMetricsOverride", { width: 1200, height: 800, deviceScaleFactor: 1, mobile: false });
await send("Page.navigate", { url: `http://127.0.0.1:${port}/editor.html` });

export const evaluate = async (expression) => {
  const r = await send("Runtime.evaluate", { expression, awaitPromise: true, returnByValue: true });
  if (r.exceptionDetails) throw new Error(JSON.stringify(r.exceptionDetails));
  return r.result.value;
};
// after a key the editor's timers run (the candidates show on a timer, the host renders after the input event):
// the state is read once it has held still for a while
const frames = () => evaluate("new Promise((ok) => requestAnimationFrame(() => requestAnimationFrame(() => ok(true))))");
// what must hold still: every row's formula and selection, the active row, the input mode, the candidates showing
const STILL = `(() => [document.querySelector("[data-active-line-id]")?.dataset.activeLineId, !!document.querySelector("#mathlive-suggestion-popover.is-visible"), ...[...document.querySelectorAll("math-field")].map((el) => { const mf = el._mathfield; return mf ? [mf.getValue(), mf.model.anchor, mf.model.position, mf.model.mode] : null; })])()`;
export const settle = async () => {
  let last = null;
  for (let still = 0; still < 3; ) {
    await frames();
    await evaluate("new Promise((ok) => setTimeout(() => ok(true), 40))");
    const now = JSON.stringify(await evaluate(STILL));
    still = now === last ? still + 1 : 0;
    last = now;
  }
};
for (let i = 0; i < 100 && !(await evaluate("!!window.__handlers['editor-open']")); i++) await new Promise((ok) => setTimeout(ok, 100));

/** The focused formula's state: LaTeX, anchor, position, caret level, mode. */
export const STATE = `(() => {
  const el = document.activeElement?.closest?.("math-field") ?? document.querySelector("math-field");
  const mf = el?._mathfield;
  if (!mf) return null;
  const m = mf.model;
  const held = mf.kernelCaretLevel;
  return [mf.getValue ? mf.getValue() : el.value, m.anchor, m.position, held && held.offset === m.position ? held.level : 0, m.mode];
})()`;

/**
 * The rows' state: every row's formula and selection (anchor, position), the active row, the active row's caret
 * level and input mode.
 */
export const ROWS = `(() => {
  const active = document.querySelector("[data-active-line-id]")?.dataset.activeLineId;
  const rows = [...document.querySelectorAll("[data-line-id]")];
  const index = rows.findIndex((r) => r.dataset.lineId === active);
  const fields = rows.map((r) => r.querySelector("math-field")?._mathfield);
  if (index < 0 || fields.some((mf) => !mf)) return null;
  const mf = fields[index];
  const held = mf.kernelCaretLevel;
  return [fields.map((f) => [f.getValue(), f.model.anchor, f.model.position]), index, held && held.offset === mf.model.position ? held.level : 0, mf.model.mode];
})()`;

const KEYS = {
  Backspace: { code: "Backspace", vk: 8 }, Delete: { code: "Delete", vk: 46 }, Tab: { code: "Tab", vk: 9 },
  Enter: { code: "Enter", vk: 13 }, Escape: { code: "Escape", vk: 27 }, ArrowLeft: { code: "ArrowLeft", vk: 37 },
  ArrowUp: { code: "ArrowUp", vk: 38 }, ArrowRight: { code: "ArrowRight", vk: 39 }, ArrowDown: { code: "ArrowDown", vk: 40 },
  Home: { code: "Home", vk: 36 }, End: { code: "End", vk: 35 },
};

/** One key: a named key ("Backspace", "Shift+ArrowLeft") or one character typed. */
export async function press(key) {
  const parts = key.length > 1 && key.includes("+") && !key.startsWith("+") ? key.split("+") : [key];
  const name = parts.pop();
  const mods = (parts.includes("Alt") ? 1 : 0) | (parts.includes("Ctrl") ? 2 : 0) | (parts.includes("Shift") ? 8 : 0);
  const special = KEYS[name];
  if (special) {
    const base = { key: name, code: special.code, windowsVirtualKeyCode: special.vk, modifiers: mods };
    await send("Input.dispatchKeyEvent", { type: "rawKeyDown", ...base });
    await send("Input.dispatchKeyEvent", { type: "keyUp", ...base });
  } else {
    const upper = name.length === 1 && name !== name.toLowerCase();
    const code = /^[a-z]$/i.test(name) ? `Key${name.toUpperCase()}` : /^[0-9]$/.test(name) ? `Digit${name}` : "";
    const vk = /^[a-z]$/i.test(name) ? name.toUpperCase().charCodeAt(0) : /^[0-9]$/.test(name) ? name.charCodeAt(0) : 0;
    const base = { key: name, code, windowsVirtualKeyCode: vk, modifiers: mods | (upper ? 8 : 0) };
    // a chord with Ctrl or Alt types nothing
    const text = mods & 3 ? {} : { text: name, unmodifiedText: name };
    await send("Input.dispatchKeyEvent", { type: "keyDown", ...text, ...base });
    await send("Input.dispatchKeyEvent", { type: "keyUp", ...base });
  }
  await settle();
}

/** Open a formula in the editor, as the app opens one. */
export async function openFormula(latex) {
  await evaluate(`window.__nextInput = ${JSON.stringify({ latex, display: true, fontSizePt: 12 })}; window.__handlers["editor-open"]({ payload: null }); true`);
  await settle();
}

export function close() {
  cdp.close();
  chrome.kill();
  server.close();
}

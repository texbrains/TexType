// Typing sessions recorded from today's editor (the TypeScript editor page, built: npm run build:ui) in a headless
// browser, for the Rust editing core's replay (core/editing, tests/typing.rs). Keys go in through the DevTools
// protocol as the user's keys would (test tooling only); after every key the formula's LaTeX, the selection, the
// caret's level and the input mode are stored. Node built-in modules only.
//   node tools/editing-record/record.mjs --browser <chrome or msedge>  ->  testing/corpus/editing/typing.jsonl
// Only for the move of the editor to Rust; removed with the TypeScript editor.
import { spawn } from "node:child_process";
import { createServer } from "node:http";
import { readFileSync, writeFileSync, existsSync } from "node:fs";
import { extname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { sessions } from "./sessions.mjs";

const root = fileURLToPath(new URL("../../", import.meta.url));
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

const evaluate = async (expression) => {
  const r = await send("Runtime.evaluate", { expression, awaitPromise: true, returnByValue: true });
  if (r.exceptionDetails) throw new Error(JSON.stringify(r.exceptionDetails));
  return r.result.value;
};
// after a key the editor's timers run (the candidates show on a timer, the host renders after the input event):
// the state is read once it has held still for a while
const frames = () => evaluate("new Promise((ok) => requestAnimationFrame(() => requestAnimationFrame(() => ok(true))))");
const settle = async () => {
  let last = null;
  for (let still = 0; still < 3; ) {
    await frames();
    await evaluate("new Promise((ok) => setTimeout(() => ok(true), 40))");
    const now = JSON.stringify(await evaluate(`(() => { const el = document.querySelector("math-field"); const mf = el?._mathfield; return mf ? [mf.getValue(), mf.model.anchor, mf.model.position, mf.model.mode, !!document.querySelector("#mathlive-suggestion-popover.is-visible")] : null; })()`));
    still = now === last ? still + 1 : 0;
    last = now;
  }
};
for (let i = 0; i < 100 && !(await evaluate("!!window.__handlers['editor-open']")); i++) await new Promise((ok) => setTimeout(ok, 100));

/** The focused formula's state: LaTeX, anchor, position, caret level, mode. */
const STATE = `(() => {
  const el = document.activeElement?.closest?.("math-field") ?? document.querySelector("math-field");
  const mf = el?._mathfield;
  if (!mf) return null;
  const m = mf.model;
  const held = mf.kernelCaretLevel;
  return [mf.getValue ? mf.getValue() : el.value, m.anchor, m.position, held && held.offset === m.position ? held.level : 0, m.mode];
})()`;

const KEYS = {
  Backspace: { code: "Backspace", vk: 8 }, Delete: { code: "Delete", vk: 46 }, Tab: { code: "Tab", vk: 9 },
  Enter: { code: "Enter", vk: 13 }, Escape: { code: "Escape", vk: 27 }, ArrowLeft: { code: "ArrowLeft", vk: 37 },
  ArrowUp: { code: "ArrowUp", vk: 38 }, ArrowRight: { code: "ArrowRight", vk: 39 }, ArrowDown: { code: "ArrowDown", vk: 40 },
  Home: { code: "Home", vk: 36 }, End: { code: "End", vk: 35 },
};

/** One key: a named key ("Backspace", "Shift+ArrowLeft") or one character typed. */
async function press(key) {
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
    await send("Input.dispatchKeyEvent", { type: "keyDown", text: name, unmodifiedText: name, ...base });
    await send("Input.dispatchKeyEvent", { type: "keyUp", ...base });
  }
  await settle();
}

const out = [];
for (const session of sessions(JSON.parse(readFileSync(join(root, "testing/corpus/tex-layout/svg-extra-cm.jsonl"), "utf8").replace(/\n(?=.)/g, ",\n").replace(/^/, "[").replace(/,?\s*$/, "]")).map((r) => r.source).filter(Boolean))) {
  await evaluate(`window.__nextInput = ${JSON.stringify({ latex: session.latex, display: true, fontSizePt: 12 })}; window.__handlers["editor-open"]({ payload: null }); true`);
  await settle();
  await settle();
  // the caret where the session starts: the formula's end (as opened), or its start
  const start = await evaluate(STATE);
  if (!start) continue;
  if (session.from === "start") await press("Home"), await press("Home");
  const steps = [await evaluate(STATE)];
  for (const key of session.keys) {
    await press(key);
    steps.push(await evaluate(STATE));
  }
  out.push(JSON.stringify({ name: session.name, latex: session.latex, from: session.from, keys: session.keys, steps }));
}
writeFileSync(join(root, "testing/corpus/editing/typing.jsonl"), out.join("\n") + "\n");
console.log(`${out.length} sessions recorded`);
cdp.close();
chrome.kill();
server.close();

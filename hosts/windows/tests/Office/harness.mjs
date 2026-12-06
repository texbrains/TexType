// What every mode of e2e.mjs shares: the host and the run's work folder, the test document's actions (document.ps1),
// the Ribbon, the editor window and the checks.
import { execFile, spawn } from "node:child_process";
import { promisify } from "node:util";
import { mkdirSync, appendFileSync, openSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { Page } from "./editor-page.mjs";

export const run = promisify(execFile);
export const HOST = process.argv[2] ?? "word";
export const MODE = process.argv[3] ?? "full";
export const WPS = HOST === "wps";
// PowerPoint and WPS Presentation (wpp): the presentation runs (e2e-slides.mjs)
export const WPP = HOST === "wpp";
export const SLIDES = HOST === "powerpoint" || WPP;
// (the process of the add-in's message boxes: in WPS Presentation the add-in runs in wpp.exe)
const PROCESS = WPP ? "wpp" : SLIDES ? "POWERPNT" : WPS ? "wps" : "WINWORD";
// WPS Writer's Ribbon buttons and menus by their order on the tab, and each menu's items by their order in it (none of
// them has a UI Automation name); items are named as in Word ("Word 公式" reads "WPS 公式" there)
const WPS_BUTTONS = { "行内公式": 1, "行间公式": 2, "编辑公式": 3, "编号公式": 5, "插入引用": 6, "更新编号": 7 };
const WPS_MENUS = {
  "插入为": [4, "Word 公式", "MathType"],
  "编号": [8, "为所选行间公式编号", "为全文行间公式编号", "删除所选编号", "(1)", "(1.1)", "(1-1)", "(1.1.1)", "(1.1-1)", "插入章分隔符", "插入节分隔符"],
  "转换": [9, "转为 Word 公式", "转为 MathType", "全部转为 Word 公式", "全部转为 MathType"],
  "LaTeX": [10, "LaTeX 转公式", "公式转 LaTeX", "全部 LaTeX 转公式", "全部公式转 LaTeX"],
};
// the same in WPS Presentation (no numbering; "PowerPoint 公式" reads "WPS 公式" there); while MathType is the
// insert format one insert button stands for inline and display, so the controls after it move one place left
const WPP_BUTTONS = { "行内公式": 1, "行间公式": 2, "插入公式": 1, "编辑公式": 3 };
const WPP_MENUS = {
  "插入为": [4, "PowerPoint 公式", "MathType"],
  "转换": [5, "转为 PowerPoint 公式", "转为 MathType", "全部转为 PowerPoint 公式", "全部转为 MathType"],
  "LaTeX": [6, "LaTeX 转公式", "公式转 LaTeX", "全部 LaTeX 转公式", "全部公式转 LaTeX"],
};
let wppMathType = false;
// a WPS Presentation control's place on the tab, as the insert format leaves it
const wppPlace = (place, button) => (wppMathType && button !== "插入公式" && place > 1 ? place - 1 : place);
// Ribbon clicks posted in WPS: the window they reached (Writer's Ribbon host, a presentation's frame)
const WPS_RIBBON = /bosa_sdm|PP12FrameClass|PPTFrameClass/;
export const kit = path.dirname(fileURLToPath(import.meta.url));
export const root = path.resolve(kit, "..", "..", "..", "..");
const stamp = new Date().toISOString().replace(/[-:]/g, "").slice(4, 15);
export const work = path.join(root, "target", "office-tests", `${HOST}-${MODE}-${stamp}`);
mkdirSync(work, { recursive: true });
export const doc = path.join(work, SLIDES ? "test.pptx" : "test.docx");
const logFile = path.join(work, "e2e.log");
export const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
export const log = (...a) => { const line = `${new Date().toTimeString().slice(0, 8)} ${a.join(" ")}`; console.log(line); appendFileSync(logFile, line + "\n"); };
export const b64 = (s) => "b64:" + Buffer.from(String(s), "utf8").toString("base64");
// PowerShell writes a list of one as that one item
export const list = (value) => (value == null ? [] : [].concat(value));

export async function ps(script, args, timeout = 90000) {
  const { stdout } = await run("powershell", ["-NoProfile", "-ExecutionPolicy", "Bypass", "-File", path.join(kit, script), ...args], { timeout, encoding: "utf8" });
  return stdout.trim();
}
// an action of document.ps1 on a document of the run (the test document unless another file is given)
export function wordOn(file, action, opts = {}, timeout = 90000) {
  const args = ["-Action", action, "-Path", file];
  for (const [k, v] of Object.entries(opts)) args.push(`-${k}`, typeof v === "number" ? String(v) : b64(v));
  if (WPS) args.push("-Wps");
  return ps("document.ps1", args, timeout);
}
export const word = (action, opts = {}, timeout) => wordOn(doc, action, opts, timeout);
export const state = async () => JSON.parse(await word(WPS ? "xstate" : "state"));
export const eqs = async () => (await state()).equations.map((e) => ({ text: e.text.normalize("NFKC"), display: e.display, size: e.size }));
// WPS: equations are read from the saved file (out-of-process COM sees none)
// (PowerShell writes an empty list as nothing)
export const numbers = async () => list(JSON.parse((await word(WPS ? "xnumbers" : "numbers")) || "[]")).map((n) => `${n.kind}:${list(n.parts).join(".")}`);
export const pick = (n) => word(WPS ? "select-math" : "select-omath", { Index: n });
export const popupList = async (press) => JSON.parse((await ps("popups.ps1", ["-Process", PROCESS, ...(press ? ["-Press", b64(press)] : [])])) || "[]");
// a TexType Ribbon button
export async function press(button) {
  if (!WPS && !WPP) return ps("ribbon.ps1", ["-Name", b64(button), ...(SLIDES ? ["-App", "PowerPoint"] : [])]);
  const nth = WPP ? wppPlace(WPP_BUTTONS[button], button) : WPS_BUTTONS[button];
  const result = await ps("ribbon.ps1", ["-Wps", "-Nth", String(nth)]);
  if (!WPS_RIBBON.test(result)) throw new Error(`the click did not reach the Ribbon: ${result}`);
  return result;
}
// a TexType Ribbon menu: with an item, clicks it; without, its label (Word only: WPS's label cannot be read)
export async function menu(prefix, item) {
  if (!WPS && !WPP) return ps("ribbon.ps1", ["-Menu", b64(prefix), ...(item ? ["-Item", b64(item)] : []), ...(SLIDES ? ["-App", "PowerPoint"] : [])]);
  if (!item) return null;
  const [nth, ...items] = (WPP ? WPP_MENUS : WPS_MENUS)[prefix];
  const down = items.indexOf(item) + 1;
  if (!down) throw new Error(`no item ${item} in the WPS menu ${prefix}`);
  const result = await ps("ribbon.ps1", ["-Wps", "-Nth", String(WPP ? wppPlace(nth, prefix) : nth), "-Down", String(down)]);
  if (!/menu item/.test(result)) throw new Error(`the menu item was not chosen: ${result}`);
  return result;
}
// the insert format (Word: until the menu's label shows it; WPS: a moment for the setting to be saved)
export async function insertFormat(item) {
  // WPS Presentation: the layout the format left (the app keeps the format chosen last): one insert button for
  // MathType makes five controls, the inline and display buttons six
  if (WPP) wppMathType = /buttons 5\b/.test(await ps("ribbon.ps1", ["-Wps", "-Count"]));
  log(await menu("插入为", item));
  wppMathType = item === "MathType";
  if (WPS || WPP) return sleep(1500);
  await waitFor(`insert format ${item}`, async () => (await menu("插入为")).endsWith(item));
}
// selects equation n (document order): Word selects it; WPS gets the caret inside it (equation positions are not
// readable out of process, so the places of the full run's two equations are used)
export async function selectEq(n) {
  if (!WPS) return word("select-omath", { Index: n });
  const e = await eqs();
  return e[n - 1].display ? word("caret-at", { Index: 2, Offset: 1 }) : word("caret-at", { Index: 1, Offset: 15 });
}

// closes the document and opens it again (WPS: closing the last document ends the add-in's connection)
export async function reopen() {
  log(await word("reopen"));
  await sleep(1500);
  if (WPS) { log(await word("connect")); await sleep(1500); }
}

export async function waitFor(what, test, timeout = 20000, every = 300) {
  const t0 = Date.now();
  for (;;) {
    const v = await test().catch(() => undefined);
    if (v) return v;
    if (Date.now() - t0 > timeout) throw new Error(`timed out: ${what}`);
    await sleep(every);
  }
}

// the app's editor window (set by the run once the app is up)
export let page = null;

// The program from the packaging folder (target/package, `npm run package`), with its test door open; its add-ins'
// editor window becomes `page`. Returns the program's process.
export async function startApp() {
  const exe = path.join(root, "target", "package", "TexType", "TexType.exe");
  const out = openSync(path.join(work, "app.log"), "a");
  const app = spawn(exe, ["--test-door"], { cwd: path.dirname(exe), stdio: ["ignore", out, out] });
  log("app pid", app.pid);
  page = new Page(root);
  await waitFor("the app's test door", () => page.open().then(() => true, () => false), 40000);
  return app;
}

export async function popups() {
  const shown = await popupList();
  if (shown.length) log("POP-UP", JSON.stringify(shown));
  return shown;
}
export function check(cond, message) { if (!cond) throw new Error(`check failed: ${message}`); log("ok", message); }
export const same = (actual, expected, what) => check(JSON.stringify(actual) === JSON.stringify(expected), `${what}: ${JSON.stringify(actual)}`);

// Opens the editor with a Ribbon button; returns the formula shown in it.
export async function openEditor(button) {
  log(await press(button));
  try {
    await waitFor("editor shown", async () => (await page.state()).open);
  } catch (error) {
    await popups();
    throw error;
  }
  await sleep(700);
  return page.value();
}
export async function finish(re) {
  check(await page.button(re), `pressed ${re}`);
  try {
    await waitFor("editor closed", async () => (await page.openFormula()) === "null");
  } catch (error) {
    log("message", JSON.stringify((await page.state()).message));
    throw error;
  }
  await sleep(1200);
  if ((await popups()).length) {
    // the add-in's error is in the status bar too (PowerPoint has none)
    if (!SLIDES) log("status bar:", await word("statusbar").catch((e) => e.message));
    throw new Error("a message box appeared");
  }
}
export const INSERT = "insert";
export const CANCEL = "cancel";

// Writes with the editor, then checks one Undo (the document exactly as before) and one Redo (exactly as after).
export async function undoableCase(snapshot, name, button, typed, place, expected, end = false) {
  if (place) log(await place());
  const before = await snapshot();
  await openEditor(button);
  if (end) await page.end();
  if (typeof typed === "function") await typed(); else await page.type(typed);
  log(`${name}: editor value`, await page.value());
  await finish(INSERT);
  const after = await snapshot();
  log(`${name}: after`, after);
  if (!(after !== before && expected(JSON.parse(after), JSON.parse(before))) && !WPS) {
    // the characters of the paragraphs that changed, for the diagnosis
    const [a, b] = [JSON.parse(after).p, JSON.parse(before).p];
    if (a && b) for (let i = 0; i < a.length; i++) if (a[i] !== b[i]) log(await word("chars", { Index: i + 1 }));
  }
  check(after !== before && expected(JSON.parse(after), JSON.parse(before)), `${name}: written as expected`);
  log(await word("undo"));
  const undone = await snapshot();
  if (undone !== before) log(`${name}: before`, before, "undone", undone);
  check(undone === before, `${name}: one undo restores the document exactly`);
  log(await word("redo"));
  check((await snapshot()) === after, `${name}: redo restores it`);
}

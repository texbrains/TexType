// TexType in real Word or WPS Writer: the add-in's Ribbon buttons, the app's editor window (Chrome DevTools Protocol
// into its WebView2, input sent to the page only), the document read back through COM. Stops at the first failure.
//   node hosts/windows/tests/Office/e2e.mjs <word|wps> [full|inserts|edge|source|file-undo|mathtype|convert|numbering]
// See README.md for what each mode checks and what has to be set up first.
import { spawn, execFile } from "node:child_process";
import { promisify } from "node:util";
import { mkdirSync, appendFileSync, openSync, writeFileSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { Page } from "./editor-page.mjs";

const run = promisify(execFile);
const HOST = process.argv[2] ?? "word";
const MODE = process.argv[3] ?? "full";
const WPS = HOST === "wps";
const MODES = ["full", "inserts", "edge", "source", "file-undo", "mathtype", "convert", "numbering"];
if (!["word", "wps"].includes(HOST) || !MODES.includes(MODE)) {
  console.error(`usage: node hosts/windows/tests/Office/e2e.mjs <word|wps> [${MODES.join("|")}]`);
  process.exit(2);
}
// WPS Writer's Ribbon buttons and menus by their order on the tab, and each menu's items by their order in it (none of
// them has a UI Automation name); items are named as in Word ("Word 公式" reads "WPS 公式" there)
const WPS_BUTTONS = { "行内公式": 1, "行间公式": 2, "编辑公式": 3, "编号公式": 5, "插入引用": 6, "更新编号": 7 };
const WPS_MENUS = {
  "插入为": [4, "Word 公式", "MathType"],
  "编号": [8, "为所选行间公式编号", "为全文行间公式编号", "删除所选编号", "(1)", "(1.1)", "(1-1)", "(1.1.1)", "(1.1-1)", "插入章分隔符", "插入节分隔符"],
  "转换": [9, "转为 Word 公式", "转为 MathType", "全部转为 Word 公式", "全部转为 MathType"],
  "LaTeX": [10, "LaTeX 转公式", "公式转 LaTeX", "全部 LaTeX 转公式", "全部公式转 LaTeX"],
};
const PORT = 9341;
const kit = path.dirname(fileURLToPath(import.meta.url));
const root = path.resolve(kit, "..", "..", "..", "..");
const stamp = new Date().toISOString().replace(/[-:]/g, "").slice(4, 15);
const work = path.join(root, "target", "office-tests", `${HOST}-${MODE}-${stamp}`);
mkdirSync(work, { recursive: true });
const doc = path.join(work, "test.docx");
const logFile = path.join(work, "e2e.log");
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const log = (...a) => { const line = `${new Date().toTimeString().slice(0, 8)} ${a.join(" ")}`; console.log(line); appendFileSync(logFile, line + "\n"); };
const b64 = (s) => "b64:" + Buffer.from(String(s), "utf8").toString("base64");

async function ps(script, args, timeout = 90000) {
  const { stdout } = await run("powershell", ["-NoProfile", "-ExecutionPolicy", "Bypass", "-File", path.join(kit, script), ...args], { timeout, encoding: "utf8" });
  return stdout.trim();
}
// an action of document.ps1 on the test document
function word(action, opts = {}) {
  const args = ["-Action", action, "-Path", doc];
  for (const [k, v] of Object.entries(opts)) args.push(`-${k}`, typeof v === "number" ? String(v) : b64(v));
  if (WPS) args.push("-Wps");
  return ps("document.ps1", args);
}
const state = async () => JSON.parse(await word(WPS ? "xstate" : "state"));
const eqs = async () => (await state()).equations.map((e) => ({ text: e.text.normalize("NFKC"), display: e.display, size: e.size }));
const popupList = async (press) => JSON.parse((await ps("popups.ps1", ["-Process", WPS ? "wps" : "WINWORD", ...(press ? ["-Press", b64(press)] : [])])) || "[]");
// a TexType Ribbon button
async function press(button) {
  if (!WPS) return ps("ribbon.ps1", ["-Name", b64(button)]);
  const result = await ps("ribbon.ps1", ["-Wps", "-Nth", String(WPS_BUTTONS[button])]);
  if (!/bosa_sdm/.test(result)) throw new Error(`the click did not reach the Ribbon: ${result}`);
  return result;
}
// a TexType Ribbon menu: with an item, clicks it; without, its label (Word only: WPS's label cannot be read)
async function menu(prefix, item) {
  if (!WPS) return ps("ribbon.ps1", ["-Menu", b64(prefix), ...(item ? ["-Item", b64(item)] : [])]);
  if (!item) return null;
  const [nth, ...items] = WPS_MENUS[prefix];
  const down = items.indexOf(item) + 1;
  if (!down) throw new Error(`no item ${item} in the WPS menu ${prefix}`);
  const result = await ps("ribbon.ps1", ["-Wps", "-Nth", String(nth), "-Down", String(down)]);
  if (!/menu item/.test(result)) throw new Error(`the menu item was not chosen: ${result}`);
  return result;
}
// the insert format (Word: until the menu's label shows it; WPS: a moment for the setting to be saved)
async function insertFormat(item) {
  log(await menu("插入为", item));
  if (WPS) return sleep(1500);
  await waitFor(`insert format ${item}`, async () => (await menu("插入为")).endsWith(item));
}
// selects equation n (document order): Word selects it; WPS gets the caret inside it (equation positions are not
// readable out of process, so the places of the full run's two equations are used)
async function selectEq(n) {
  if (!WPS) return word("select-omath", { Index: n });
  const e = await eqs();
  return e[n - 1].display ? word("caret-at", { Index: 2, Offset: 1 }) : word("caret-at", { Index: 1, Offset: 15 });
}

// closes the document and opens it again (WPS: closing the last document ends the add-in's connection)
async function reopen() {
  log(await word("reopen"));
  await sleep(1500);
  if (WPS) { log(await word("connect")); await sleep(1500); }
}

async function waitFor(what, test, timeout = 20000) {
  const t0 = Date.now();
  for (;;) {
    const v = await test().catch(() => undefined);
    if (v) return v;
    if (Date.now() - t0 > timeout) throw new Error(`timed out: ${what}`);
    await sleep(300);
  }
}

let app = null;
let page = null;
async function popups() {
  const list = await popupList();
  if (list.length) log("POP-UP", JSON.stringify(list));
  return list;
}
function check(cond, message) { if (!cond) throw new Error(`check failed: ${message}`); log("ok", message); }

// Opens the editor with a Ribbon button; returns the formula shown in it.
async function openEditor(button) {
  log(await press(button));
  try {
    await waitFor("editor shown", async () => (await page.openFormula()) !== "null" && (await page.eval("!!document.querySelector('math-field')")));
  } catch (error) {
    await popups();
    throw error;
  }
  await sleep(700);
  return page.value();
}
async function finish(re) {
  check(await page.button(re), `pressed ${re}`);
  try {
    await waitFor("editor closed", async () => (await page.openFormula()) === "null");
  } catch (error) {
    log("toast", JSON.stringify(await page.eval("document.querySelector('[role=status]')?.textContent ?? null")));
    throw error;
  }
  await sleep(1200);
  if ((await popups()).length) throw new Error("a message box appeared");
}
const INSERT = "/^(完成并插入|更新公式|Insert|Update)$/";
const CANCEL = "/^(取消|Cancel)$/";

// Writes with the editor, then checks one Undo (the document exactly as before) and one Redo (exactly as after).
async function undoableCase(snapshot, name, button, typed, place, expected, end = false) {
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
    for (let i = 0; i < a.length; i++) if (a[i] !== b[i]) log(await word("chars", { Index: i + 1 }));
  }
  check(after !== before && expected(JSON.parse(after), JSON.parse(before)), `${name}: written as expected`);
  log(await word("undo"));
  const undone = await snapshot();
  if (undone !== before) log(`${name}: before`, before, "undone", undone);
  check(undone === before, `${name}: one undo restores the document exactly`);
  log(await word("redo"));
  check((await snapshot()) === after, `${name}: redo restores it`);
}

// ---------- the modes ----------

// Insert inline and display, edit, undo and redo, save and reopen, five edits in a row, cancel, edit the display one.
async function full() {
  log(await word("caret", { Where: "end" }));
  check((await openEditor("行内公式")) === "", "new inline formula opens empty");
  await page.type("a+b");
  await finish(INSERT);
  let e = await eqs();
  log("equations", JSON.stringify(e));
  check(e.length === 1 && e[0].text === "a+b" && !e[0].display, "inline a+b inserted");

  // the add-in left the caret after the inline equation (WPS: no equation positions out of process)
  if (!WPS) log(await word("caret", { Where: "after-omath", Index: 1 }));
  check((await openEditor("行间公式")) === "", "new display formula opens empty");
  await page.type("c=d");
  await finish(INSERT);
  e = await eqs();
  log("equations", JSON.stringify(e));
  check(e.length === 2 && e.some((x) => x.text === "c=d" && x.display), "display c=d inserted");

  log(await selectEq(1));
  check((await openEditor("编辑公式")) === "a+b", "edit opens with a+b");
  await page.end();
  await page.type("+e");
  await finish(INSERT);
  e = await eqs();
  check(e[0].text === "a+b+e" && !e[0].display && e.length === 2, "inline edited to a+b+e");

  // Word: undo and redo right after the checked edit
  if (!WPS) {
    log(await word("undo"));
    check((await eqs())[0].text === "a+b", "one undo restores a+b");
    log(await word("redo"));
    check((await eqs())[0].text === "a+b+e", "redo restores a+b+e");
  }
  // a second edit undone with nothing read in between, as a user does (WPS: reading saves the document, so the edit
  // is read once to see it)
  log(await selectEq(1));
  check((await openEditor("编辑公式")) === "a+b+e", "edit before undo opens a+b+e");
  await page.end();
  await page.type("+u");
  await finish(INSERT);
  if (WPS) check((await eqs())[0].text === "a+b+e+u", "second edit a+b+e+u");
  log(await word("undo"));
  e = await eqs();
  check(e.length === 2 && e[0].text === "a+b+e", "one undo takes back the unsaved edit +u");
  log(await word("redo"));
  check((await eqs())[0].text === "a+b+e+u", "redo brings +u back");
  log(await word("undo"));
  check((await eqs())[0].text === "a+b+e", "undo again");

  log(await word("save"));
  await reopen();
  e = await eqs();
  check(e.length === 2 && e[0].text === "a+b+e" && e.some((x) => x.text === "c=d" && x.display), "equations survive save and reopen");
  log(await selectEq(1));
  check((await openEditor("编辑公式")) === "a+b+e", "reopened equation opens in the editor");
  await page.end();
  await page.type("+f");
  await finish(INSERT);
  check((await eqs())[0].text === "a+b+e+f", "reopened equation edited");

  for (let i = 1; i <= 5; i++) {
    log(await selectEq(1));
    const before = await openEditor("编辑公式");
    await page.end();
    await page.type(`+${i}`);
    await finish(INSERT);
    const now = (await eqs())[0].text;
    check(now === `${before}+${i}`, `edit ${i} of 5: ${now}`);
  }

  const kept = (await eqs())[0].text;
  log(await selectEq(1));
  await openEditor("编辑公式");
  await page.end();
  await page.type("+z");
  await finish(CANCEL);
  check((await eqs())[0].text === kept, "cancel leaves the equation unchanged");

  const d = (await eqs()).findIndex((x) => x.display) + 1;
  log(await selectEq(d));
  check((await openEditor("编辑公式")) === "c=d", "display equation opens in the editor");
  await page.end();
  await page.type("+g");
  await finish(INSERT);
  e = await eqs();
  check(e[d - 1].text === "c=d+g" && e[d - 1].display, "display equation edited and still display");
  log(await word("undo"));
  e = await eqs();
  check(e[d - 1].text === "c=d" && e[d - 1].display && e.length === 2, "one undo restores the display c=d");
  log(await word("redo"));
  e = await eqs();
  check(e[d - 1].text === "c=d+g" && e[d - 1].display, "redo restores c=d+g");
  log(await word("save"));
  log("final", JSON.stringify(await state()));
}

// Each kind of insert, each with one Undo and one Redo.
async function inserts() {
  const snapshot = async () => {
    const s = await state();
    return JSON.stringify({ p: s.paragraphs.map((p) => p.normalize("NFKC")), e: s.equations.map((x) => [x.text.normalize("NFKC"), x.display]) });
  };
  const insert = (...args) => undoableCase(snapshot, ...args);
  log(await word("add-table"));
  log("document", await snapshot());
  await insert("inline at a paragraph's end", "行内公式", "a+b", () => word("caret", { Where: "end" }),
    (s, b) => s.e.length === 1 && s.e[0][0] === "a+b" && !s.e[0][1] && s.p[0].replace(/\r$/, "") === "TexType test: a+b" && s.p.length === b.p.length);
  await insert("display right after an inline equation", "行间公式", "c=d", null,
    (s, b) => s.e.length === 2 && s.e[1][0] === "c=d" && s.e[1][1] && s.p[1].replace(/\r$/, "") === "c=d" && s.p.length === b.p.length + 1);
  await insert("inline inside text", "行内公式", "y", () => word("caret-at", { Index: 3, Offset: 6 }),
    (s, b) => s.e.length === 3 && s.p[2].replace(/\r$/, "") === "Secondy paragraph." && s.p.length === b.p.length);
  // before text: Word imports the package's paragraph mark there, which the add-in takes out again
  await insert("inline at a paragraph's start", "行内公式", "z", () => word("caret-at", { Index: 3, Offset: 0 }),
    (s, b) => s.e.length === 4 && s.e[2][0] === "z" && !s.e[2][1] && s.p[2].replace(/\r$/, "") === "zSecondy paragraph." && s.p.length === b.p.length);
  await insert("inline in a table cell", "行内公式", "t", () => word("caret-cell"),
    (s, b) => s.e.length === 5 && s.p.some((p) => /^cellt(\r\u0007)?$/.test(p)) && s.p.length === b.p.length);
  // between a and + (the math italic a counts as two characters)
  await insert("inline with the caret inside an equation (joins it)", "行内公式", "x", () => word("caret-at", { Index: 1, Offset: 16 }),
    (s, b) => s.e.length === 5 && s.e[0][0] === "ax+b" && !s.e[0][1] && s.p.length === b.p.length);
  // the host's own rule: an equation alone in its paragraph is a display equation
  await insert("inline in an empty paragraph (the host makes it display)", "行内公式", "w", () => word("caret-last"),
    (s, b) => s.e.length === 6 && s.e[5][0] === "w" && s.e[5][1] && s.p.length === b.p.length);
}

// Writing next to a hyperlink, a content control and tracked changes, and joining inside a fraction.
async function edge() {
  const snapshot = async () => {
    const s = await state();
    return JSON.stringify({
      p: s.paragraphs.map((p) => p.normalize("NFKC").replace(/[\r\u0007]/g, "")),
      e: s.equations.map((x) => [x.text.normalize("NFKC"), x.display]),
      links: s.links, ccs: s.ccs, revs: s.revs, linkMath: s.linkMath, ccMath: s.ccMath,
      f: await word("paragraph-format", { Index: 6 }),
    });
  };
  const write = (...args) => undoableCase(snapshot, ...args);
  log(await word("setup-edge"));
  const start = JSON.parse(await snapshot());
  log("document", JSON.stringify(start));
  await write("inline inside a hyperlink", "行内公式", "h", () => word("caret-after-text", { Index: 3, Name: "link" }),
    (s, b) => s.p[2] === "linkh text" && s.links === b.links && s.linkMath === 1);
  await write("edit of the equation inside the hyperlink", "编辑公式", "+i", () => word("caret-after-text", { Index: 3, Name: "link" }),
    (s, b) => s.p[2] === "linkh+i text" && s.links === b.links && s.linkMath === 1, true);
  // at the start of the link's text the hosts put a new equation in front of the link, as typing there does
  await write("inline at the start of the hyperlink's text", "行内公式", "s", () => word("caret-link-start", { Index: 1 }),
    (s, b) => s.p[2] === "slinkh+i text" && s.links === b.links && s.linkMath === 1);
  // the link's equation is now the second of its paragraph: the edit takes the right one out of the paragraph's export
  await write("edit of the hyperlink's equation, second in its paragraph", "编辑公式", "+k", () => word("caret-after-text", { Index: 3, Name: "link" }),
    (s, b) => s.p[2] === "slinkh+i+k text" && s.links === b.links && s.linkMath === 1, true);
  // written over an equation that a field follows: Word does not import the package's paragraph mark there
  await write("edit of the equation in front of the hyperlink", "编辑公式", "+j", () => word("caret-at", { Index: 3, Offset: 0 }),
    (s, b) => s.p[2] === "s+jlinkh+i+k text" && s.links === b.links && s.linkMath === 1, true);
  if (start.ccs > 0) {
    await write("inline inside a content control", "行内公式", "k", () => word("caret-after-text", { Index: 4, Name: "cc" }),
      (s, b) => s.p[3] === "cck text" && s.ccs === b.ccs && s.ccMath === 1);
  } else log("SKIPPED: content control (the host could not add one)");
  // \frac from the command candidates: the numerator gets 1, the denominator 2
  const fractionKeys = async () => {
    await page.type("\\frac");
    await sleep(400);
    await page.enter();
    await sleep(300);
    await page.type("1");
    await page.down();
    await page.type("2");
  };
  await write("inline fraction at a paragraph's end", "行内公式", fractionKeys, () => word("caret-after-text", { Index: 2, Name: "paragraph." }),
    (s) => s.e.some((x) => x[0].replace(/[^0-9]/g, "") === "12"));
  await write("join inside the fraction's numerator", "行内公式", "x", () => word("caret-after-text", { Index: 2, Name: "1" }),
    (s, b) => s.e.length === b.e.length);
  const fraction = (await state()).equations.find((x) => /<m:f>|<m:f /.test(x.xml ?? ""));
  check(fraction && /<m:num>[\s\S]*>1<[\s\S]*>x<[\s\S]*<\/m:num>/.test(fraction.xml), "x joined the numerator after 1");
  // the paragraph keeps its own formatting (Word gives it the imported package paragraph's)
  await write("inline in a heading with its own indents", "行内公式", "q", () => word("caret-after-text", { Index: 6, Name: "styled" }),
    (s, b) => s.p[5] === "styledq text" && s.f === b.f);
  log(await word("track", { Where: "on" }));
  await write("inline with tracked changes on", "行内公式", "r", () => word("caret-after-text", { Index: 5, Name: "tracked" }),
    (s, b) => s.p[4] === "trackedr text" && s.revs > b.revs);
  log(await word("track", { Where: "off" }));
}

// The LaTeX source view's completion list and colours, which read the command catalogue.
async function source() {
  log(await word("caret", { Where: "end" }));
  await openEditor("行内公式");
  check(await page.button("/LaTeX/"), "opened the LaTeX source");
  await sleep(600);
  await page.eval("document.querySelector('[data-source-editor] .cm-content').focus()");
  await page.type("\\alpha+\\fr");
  await sleep(800);
  const options = await page.eval("[...document.querySelectorAll('.cm-tooltip-autocomplete li')].slice(0, 6).map((li) => li.textContent)");
  log("source completion for \\fr", JSON.stringify(options));
  check(options.some((o) => o.includes("\\frac")), "the source view offers \\frac");
  const colour = await page.eval("[...document.querySelectorAll('[data-source-editor] [class*=cm-latex-command-]')].map((e) => e.className).join(' ')");
  check(colour.includes("cm-latex-command-greek"), "\\alpha is coloured as a Greek letter");
  await finish(CANCEL);

  // a formula the app cannot convert stays in the window, which says why: an unknown command typed is dropped by the
  // editor, a pasted one stays (shown as its text), so it is pasted into the field's keyboard sink
  await openEditor("行内公式");
  await page.eval(`(() => {
    const sink = document.querySelector('math-field').shadowRoot.activeElement;
    const data = new DataTransfer();
    data.setData('text/plain', 'x+\\\\nosuchcommand');
    sink.dispatchEvent(new ClipboardEvent('paste', { clipboardData: data, bubbles: true, cancelable: true }));
  })()`);
  await sleep(500);
  const pasted = await page.value();
  log("editor value", pasted);
  check(/nosuchcommand/.test(pasted), "the pasted formula holds the unknown command");
  check(await page.button(INSERT), "pressed insert with an unknown command");
  const toast = await waitFor("the refusal shown", () => page.eval("document.querySelector('[role=status]')?.textContent ?? null"));
  log("toast", toast);
  check(/nosuchcommand/.test(toast), "the window names the unknown command");
  check((await page.openFormula()) !== "null", "the formula is still open");
  await finish(CANCEL);
  check((await state()).equations.length === 0, "nothing was written");
}

// An equation written in the file (not by the add-in): edited, then one Undo gives it back.
async function fileUndo() {
  log(await word("caret-at", { Index: 1, Offset: 15 }));
  check((await openEditor("编辑公式")) === "a+b", "file equation opens");
  await page.end();
  await page.type("+e");
  await finish(INSERT);
  check((await eqs())[0].text === "a+b+e", "file equation edited");
  log(await word("undo"));
  const e = await eqs();
  check(e.length === 1 && e[0].text === "a+b", "one undo restores the file's a+b");
}

// MathType objects: the Ribbon's insert format, inline and display inserts, edits, Undo and Redo, save and reopen,
// resizing.
async function mathtype() {
  const format = insertFormat;
  const snapshot = async () => {
    const s = await state();
    return JSON.stringify({ p: s.paragraphs, o: (s.objects ?? []).map((x) => [x.progId, x.paragraph, x.position, x.style]), e: s.equations.length });
  };
  const objects = async () => (await state()).objects ?? [];
  const undoRedo = async (name, before, after) => {
    log(await word("undo"));
    check((await snapshot()) === before, `${name}: one undo restores the document exactly`);
    log(await word("redo"));
    check((await snapshot()) === after, `${name}: redo restores it`);
  };
  const reads = async (n, expected) => {
    log(await word("select-object", { Index: n }));
    const value = await openEditor("编辑公式");
    await finish(CANCEL);
    check(value === expected, `object ${n} opens as ${expected}: ${value}`);
  };

  await format("Word 公式");
  await format("MathType");

  log(await word("caret", { Where: "end" }));
  let before = await snapshot();
  check((await openEditor("行内公式")) === "", "new inline formula opens empty");
  await page.type("a+b");
  await finish(INSERT);
  let after = await snapshot();
  let o = await objects();
  log("objects", JSON.stringify(o));
  check(o.length === 1 && o[0].progId === "Equation.DSMT4" && o[0].paragraph === 1, "an inline MathType object is in the first paragraph");
  check((await state()).equations.length === 0, "and no Word equation");
  check(o[0].position < 0, `it is lowered onto the baseline (${o[0].position} pt)`);
  await undoRedo("inline MathType insert", before, after);
  await reads(1, "a+b");

  log(await word("caret-after-object", { Index: 1 }));
  before = await snapshot();
  check((await openEditor("行间公式")) === "", "new display formula opens empty");
  await page.type("c=d");
  await finish(INSERT);
  after = await snapshot();
  o = await objects();
  log("objects", JSON.stringify(o), "paragraphs", JSON.stringify((await state()).paragraphs));
  check(o.length === 2 && o[1].paragraph === 2 && o[1].style === "MTDisplayEquation", "the display object has its own MTDisplayEquation paragraph");
  check((await state()).paragraphs[1].startsWith("\t"), "after a tab on the centre stop");
  await undoRedo("display MathType insert", before, after);

  log(await word("select-object", { Index: 1 }));
  before = await snapshot();
  check((await openEditor("编辑公式")) === "a+b", "the inline object opens as a+b");
  await page.end();
  await page.type("+e");
  await finish(INSERT);
  after = await snapshot();
  o = await objects();
  check(o.length === 2 && o[0].paragraph === 1 && o[0].progId === "Equation.DSMT4", "the edited object is still a MathType object in its place");
  await reads(1, "a+b+e");
  await undoRedo("MathType edit", before, await snapshot());

  log(await word("save"));
  await reopen();
  o = await objects();
  check(o.length === 2 && o.every((x) => x.progId === "Equation.DSMT4"), "both objects survive save and reopen");
  await reads(1, "a+b+e");
  log(await word("select-object", { Index: 2 }));
  check((await openEditor("编辑公式")) === "c=d", "the display object opens as c=d");
  await page.end();
  await page.type("+g");
  await finish(INSERT);
  o = await objects();
  check(o[1].style === "MTDisplayEquation" && o[1].paragraph === 2, "the edited display object keeps its paragraph");
  await reads(2, "c=d+g");

  // resized with its handles, as MathType's own objects are: the picture scales in proportion, the size survives save
  // and reopen, and an edit writes the formula at its normal size again
  const size = async (n) => JSON.parse(await word("object-size", { Index: n }));
  const near = (a, b) => Math.abs(a - b) < 1;
  const normal = await size(1);
  log("object 1", JSON.stringify(normal));
  log(await word("scale-object", { Index: 1, Where: "corner", Offset: 150 }));
  const corner = await size(1);
  check(near(corner.width, normal.width * 1.5) && near(corner.height, normal.height * 1.5), `a corner handle scales it in proportion: ${JSON.stringify(corner)}`);
  check(corner.lock === -1, "its proportions are locked, as MathType's");
  // a side handle: Word stretches one way (its rule for every picture), WPS keeps the proportions
  log(await word("scale-object", { Index: 1, Where: "side", Offset: 120 }));
  const side = await size(1);
  check(near(side.width, corner.width * 1.2) && near(side.height, WPS ? corner.height * 1.2 : corner.height),
    `a side handle ${WPS ? "keeps the proportions" : "stretches its width only"}: ${JSON.stringify(side)}`);
  log(await word("save"));
  await reopen();
  const reopened = await size(1);
  check(near(reopened.width, side.width) && near(reopened.height, side.height), `the size survives save and reopen: ${JSON.stringify(reopened)}`);
  log(await word("select-object", { Index: 1 }));
  check((await openEditor("编辑公式")) === "a+b+e", "the resized object opens as a+b+e");
  await page.end();
  await page.type("+h");
  await finish(INSERT);
  const edited = await size(1);
  // (Word reads an object's scale as 0: its height tells)
  check(near(edited.height, normal.height), `the edit writes it at its normal size: ${JSON.stringify(edited)}`);
  await reads(1, "a+b+e+h");

  await format("Word 公式");
  log(await word("caret-last"));
  await openEditor("行内公式");
  await page.type("x");
  await finish(INSERT);
  check((await state()).equations.length === 1 && (await objects()).length === 2, "with Word equations chosen again, a new equation is a Word equation");
  log(await word("save"));
  log("final", JSON.stringify(await state()));
}

// The conversion commands: LaTeX in the text to equations (the whole document in both formats, and the selection), the
// document's equations to MathType, to Word equations and to LaTeX, and the selection's to LaTeX; each with one Undo
// and one Redo; last, formulas that fail in the middle of a batch.
async function convert() {
  const format = insertFormat;
  const snapshot = async () => {
    const s = await state();
    return JSON.stringify({ p: s.paragraphs, o: (s.objects ?? []).map((x) => [x.paragraph, x.style]), e: s.equations.map((x) => [x.text.normalize("NFKC"), x.display]) });
  };
  // a command, its confirmation answered with OK, and its result read once the document has changed
  const command = async (name, run, confirm) => {
    const before = await snapshot();
    log(await run());
    if (confirm) await waitFor("confirmation", async () => (await popupList("确定")).length > 0);
    await waitFor(`${name} written`, async () => (await snapshot()) !== before, 30000);
    await sleep(800);
    if ((await popups()).length) throw new Error("a message box appeared");
    const after = await snapshot();
    log(`${name}:`, after);
    return { before, after, s: JSON.parse(after) };
  };
  const undoRedo = async (name, { before, after }) => {
    log(await word("undo"));
    const undone = await snapshot();
    if (undone !== before) log("undone", undone);
    check(undone === before, `${name}: one undo restores the document exactly`);
    log(await word("redo"));
    check((await snapshot()) === after, `${name}: redo restores it`);
  };
  const latex = (item) => () => menu("LaTeX", item);
  const all = (item) => () => menu("转换", item);

  await format("Word 公式");
  log(await word("set-text", { Name: "Let $x^2+1$ and \\(y\\) be.\n$$\\frac{a}{b}$$\nNext \\[c=d\\] text." }));
  log(await word("caret-last"));
  let r = await command("LaTeX to Word equations", latex("全部 LaTeX 转公式"), true);
  check(r.s.e.length === 4 && r.s.e.filter((x) => x[1]).length === 2, "four Word equations, two of them display");
  check(r.s.p.length === 5 && r.s.p[3].normalize("NFKC").startsWith("c"), "the display formula in running text got a paragraph of its own");
  await undoRedo("LaTeX to Word equations", r);

  r = await command("all to MathType", all("全部转为 MathType"), true);
  check(r.s.e.length === 0 && r.s.o.length === 4, "four MathType objects, no Word equation");
  check(r.s.o.filter((x) => x[1] === "MTDisplayEquation").length === 2, "the two display ones in MathType's display paragraphs");
  await undoRedo("all to MathType", r);

  r = await command("all to Word equations", all("全部转为 Word 公式"), true);
  check(r.s.o.length === 0 && r.s.e.length === 4 && r.s.e.filter((x) => x[1]).length === 2, "back to four Word equations, two display");
  check(r.s.e[2][0] === "c=d" || r.s.e.some((x) => x[0] === "c=d"), "c=d came back as itself");
  check(!r.s.p.some((p) => /[\t\v]/.test(p)), "nothing of MathType's display layout (tab, line break) is left");
  await undoRedo("all to Word equations", r);

  log(await word("select-paragraph", { Index: 1 }));
  r = await command("selection to LaTeX", latex("公式转 LaTeX"), false);
  check(r.s.e.length === 2 && /\$x\^\{?2\}?\+1\$/.test(r.s.p[0]) && r.s.p[0].includes("$y$"), `the selected paragraph's equations became LaTeX: ${r.s.p[0]}`);
  await undoRedo("selection to LaTeX", r);

  r = await command("all to LaTeX", latex("全部公式转 LaTeX"), true);
  check(r.s.e.length === 0 && r.s.p.some((p) => p.includes("$$\\frac{a}{b}$$")), "every equation became LaTeX text");

  log(await word("select-paragraph", { Index: 1 }));
  r = await command("selection LaTeX to equations", latex("LaTeX 转公式"), false);
  check(r.s.e.length === 2 && r.s.e.every((x) => !x[1]), "the selected paragraph's LaTeX became two inline equations, the rest stayed text");
  await undoRedo("selection LaTeX to equations", r);
  log(await word("undo"));

  await format("MathType");
  log(await word("caret-last"));
  r = await command("LaTeX to MathType", latex("全部 LaTeX 转公式"), true);
  check(r.s.o.length === 4 && r.s.e.length === 0, "with MathType chosen, LaTeX became four MathType objects");
  await undoRedo("LaTeX to MathType", r);
  await format("Word 公式");

  // formulas that fail in the middle of a batch: one the app cannot convert (before any write) and one Word refuses to
  // write (in a locked content control); the others are written, the failed ones stay as they were and are listed,
  // and one Undo takes the command back
  log(await word("set-text", { Name: "Good $a$ bad $\\nosuchcommand$ then $b$.\nLocked $c$ here and $d$." }));
  log(await word("lock-text", { Name: "$c$" }));
  log(await word("caret-last"));
  const before = await snapshot();
  log(await latex("全部 LaTeX 转公式")());
  await waitFor("confirmation", async () => (await popupList("确定")).length > 0);
  // the summary is a message box on Word's thread: read and closed before the document is read
  const summary = await waitFor("summary", async () => (await popupList()).find((p) => /没有转换/.test(p.text)), 30000);
  log("summary:", summary.text);
  check(/nosuchcommand/.test(summary.text) && /\$c\$/.test(summary.text), "the summary lists the formula the app refused and the one Word refused");
  log(JSON.stringify(await popupList("确定")));
  await sleep(1200);
  const after = await snapshot();
  const s = JSON.parse(after);
  log("failures in the middle:", after);
  check(s.e.length === 3, "a, b and d became equations");
  check(s.p[0].includes("$\\nosuchcommand$") && s.p[1].includes("$c$"), "the two failed formulas stay as their LaTeX");
  log(await word("undo"));
  check((await snapshot()) === before, "failures in the middle: one undo restores the document exactly");
  log(await word("save"));
  log("final", JSON.stringify(await state()));
}

// Numbered equations: chapters from the hidden breaks (chapter 1 before the first heading and continuing into it),
// every number renumbered after an insert, update numbers after a deletion, an edit keeping its number, a MathType
// number in the same chapters, save and reopen; one Undo each.
async function numbering() {
  const format = insertFormat;
  // PowerShell writes a list of one as that one item
  const list = (value) => (value == null ? [] : [].concat(value));
  // WPS: equations are read from the saved file (out-of-process COM sees none)
  const numbers = async () => list(JSON.parse(await word(WPS ? "xnumbers" : "numbers"))).map((n) => `${n.kind}:${list(n.parts).join(".")}`);
  const pick = (n) => word(WPS ? "select-math" : "select-omath", { Index: n });
  const remove = (n) => word(WPS ? "delete-math" : "delete-omath", { Index: n });
  const snapshot = async () => {
    const s = await state();
    return JSON.stringify({ p: s.paragraphs, e: s.equations.map((x) => x.text.normalize("NFKC")), o: (s.objects ?? []).length });
  };
  const numbered = async (name, typed) => {
    const before = await snapshot();
    check((await openEditor("编号公式")) === "", `${name}: the editor opens empty`);
    await page.type(typed);
    await finish(INSERT);
    const after = await snapshot();
    const n = await numbers();
    log(`${name}:`, JSON.stringify(n));
    return { before, after, n };
  };
  const undoRedo = async (name, { before, after }) => {
    log(await word("undo"));
    const undone = await snapshot();
    if (undone !== before) log("undone", undone);
    check(undone === before, `${name}: one undo restores the document exactly`);
    log(await word("redo"));
    check((await snapshot()) === after, `${name}: redo restores it`);
  };
  const same = (actual, expected, what) => check(JSON.stringify(actual) === JSON.stringify(expected), `${what}: ${JSON.stringify(actual)}`);

  await format("Word 公式");
  log(await word("set-text", { Name: "Intro.\nChapter one\nBody one.\nChapter two\nBody two." }));
  log(await word("heading", { Index: 2, Where: "1" }));
  log(await word("heading", { Index: 4, Where: "1" }));

  log(await word("caret-end-of", { Name: "Intro." }));
  let r = await numbered("before the first heading", "a=b");
  same(r.n, ["word:1.1"], "an equation before the first heading is chapter 1");
  await undoRedo("numbered insert", r);

  log(await word("caret-end-of", { Name: "Body one." }));
  r = await numbered("in chapter one", "c=d");
  same(r.n, ["word:1.1", "word:1.2"], "the first heading continues chapter 1");

  log(await word("caret-end-of", { Name: "Body two." }));
  r = await numbered("in chapter two", "e=f");
  same(r.n, ["word:1.1", "word:1.2", "word:2.1"], "the second heading starts chapter 2");
  await undoRedo("numbered insert with a chapter break", r);

  log(await word("caret-end-of", { Name: "Intro." }));
  r = await numbered("before all others", "g=h");
  same(r.n, ["word:1.1", "word:1.2", "word:1.3", "word:2.1"], "every number moved on after an insert");

  // a number deleted by hand; update numbers puts the rest in order again
  log(await remove(1));
  log("after deleting the first:", JSON.stringify(await numbers()));
  if (WPS) {
    // WPS recounts them wrongly by itself; the add-in updates them (one undo entry), so two Undos bring the equation
    // back, its numbers right, and a Redo of the deletion is followed by the update again
    const inOrder = JSON.stringify(["word:1.1", "word:1.2", "word:2.1"]);
    await waitFor("the numbers updated after the deletion", async () => JSON.stringify(await numbers()) === inOrder, 10000);
    check(true, "the numbers were updated after the deletion by themselves");
    log(await word("undo", { Times: 2 }));
    same(await numbers(), ["word:1.1", "word:1.2", "word:1.3", "word:2.1"], "two Undos bring the equation back with its numbers");
    log(await word("redo"));
    await waitFor("the numbers updated after the Redo", async () => JSON.stringify(await numbers()) === inOrder, 10000);
    check(true, "a Redo of the deletion is followed by the update");
  }
  let before;
  log(await press("更新编号"));
  await waitFor("numbers updated", async () => JSON.stringify(await numbers()) === JSON.stringify(["word:1.1", "word:1.2", "word:2.1"]), 20000);
  check(true, "update numbers put the numbers in order again");

  // an edit keeps the number
  log("before the edit:", JSON.stringify(await numbers()));
  log(await pick(1));
  const value = await openEditor("编辑公式");
  check(/^a=b$/.test(value ?? ""), `the numbered equation opens without its number: ${value}`);
  await page.end();
  await page.type("+1");
  await finish(INSERT);
  same(await numbers(), ["word:1.1", "word:1.2", "word:2.1"], "the edited equation kept its number");
  check((await state()).equations[0].text.normalize("NFKC").includes("a=b+1"), "and has the new content");

  // a MathType number counts in the same chapters, with MathType's own counter
  await format("MathType");
  log(await word("caret-end-of", { Name: "Body two." }));
  r = await numbered("MathType in chapter two", "x");
  check(r.n.includes("mathtype:2.1"), "a MathType number in chapter 2 is (2.1)");
  await undoRedo("numbered MathType insert", r);
  await format("Word 公式");

  // the numbering menu: format changes rewrite every number (Word equations and MathType), remove and number again
  const numberMenu = (item) => menu("编号", item);
  const texts = async () => list(JSON.parse(await word(WPS ? "xnumbers" : "numbers"))).map((n) => `${n.kind}:${list(n.parts).join(".")}:${n.kind === "word" ? (n.text.match(/\d[\d.\-]*\d/) ?? [""])[0] : ""}`);
  const settle = (what, test) => waitFor(what, test, 20000);
  log("ranges", await word("ranges"));
  log(await numberMenu("(1-1)"));
  await settle("format (1-1)", async () => (await texts()).join() === "word:1.1:1-1,word:1.2:1-2,mathtype:2.1:,word:2.1:2-1");
  check(true, `format (1-1): ${(await texts()).join(" ")}`);
  log(await numberMenu("(1.1.1)"));
  await settle("format (1.1.1)", async () => (await numbers()).join() === "word:1.1.1,word:1.1.2,mathtype:2.1.1,word:2.1.1");
  check(true, `format (1.1.1): ${(await numbers()).join(" ")}`);
  log(await word("undo"));
  same(await numbers(), ["word:1.1", "word:1.2", "mathtype:2.1", "word:2.1"], "one undo takes the format change back");
  log(await numberMenu("(1.1)"));
  await settle("format (1.1)", async () => (await texts()).join() === "word:1.1:1.1,word:1.2:1.2,mathtype:2.1:,word:2.1:2.1");

  log(await pick(1));
  before = await snapshot();
  log(await numberMenu("删除所选编号"));
  await settle("number removed", async () => (await numbers()).join() === "word:1.1,mathtype:2.1,word:2.1");
  check(!(await state()).equations[0].text.includes("#"), "the first equation has no number any more");
  log(await pick(1));
  log(await numberMenu("为所选行间公式编号"));
  await settle("numbered again", async () => (await numbers()).join() === "word:1.1,word:1.2,mathtype:2.1,word:2.1");
  check(true, "numbering the selection gave it its number back");

  log(await word("caret-end-of", { Name: "Body one." }));
  check((await openEditor("行间公式")) === "", "an unnumbered display equation");
  await page.type("y=z");
  await finish(INSERT);
  log(await numberMenu("为全文行间公式编号"));
  await waitFor("confirmation", async () => (await popupList("确定")).length > 0);
  await settle("all numbered", async () => (await numbers()).join() === "word:1.1,word:1.2,word:1.3,mathtype:2.1,word:2.1");
  check(true, "numbering the document numbered the new display equation in its place");

  // references: the dialog chooses the last numbered equation before the caret; formats and moves update them
  const reference = async (name, place) => {
    log(await word("caret-end-of", { Name: place }));
    log(await press("插入引用"));
    await waitFor(`${name}: the reference dialog`, async () => (await popupList()).some((p) => p.title === "插入公式引用"));
    log(JSON.stringify(await popupList("插入")));
    await sleep(1500);
  };
  await reference("Word equation", "Body two.");
  const paragraph = async (start) => (await state()).paragraphs.find((p) => p.startsWith(start)) ?? "";
  check((await paragraph("Body two.")).includes("(1.3)"), `a reference to the Word equation before it: ${await paragraph("Body two.")}`);
  log(await remove(4));
  log(await word("set-last", { Name: "See " }));
  await reference("MathType", "See ");
  const mathTypeRef = async () => list(JSON.parse(await word("ref-results", { Name: "See " }))).join(" ");
  check((await mathTypeRef()).includes("(2.1)"), `a reference to the MathType number before it: ${await mathTypeRef()}`);
  log(await numberMenu("(1-1)"));
  await settle("references follow the format", async () => (await paragraph("Body two.")).includes("(1-3)") && (await mathTypeRef()).includes("(2-1)"));
  check(true, `the references follow the format: ${await paragraph("Body two.")} / ${await mathTypeRef()}`);
  log(await numberMenu("(1.1)"));
  await settle("format (1.1) again", async () => (await paragraph("Body two.")).includes("(1.3)"));

  // conversions keep the numbers and the references: everything to MathType (one Undo) and back to Word equations,
  // whose references then follow a format change
  const convertAll = async (item, expected) => {
    log(await menu("转换", item));
    await waitFor("confirmation", async () => (await popupList("确定")).length > 0);
    try {
      await waitFor(`${item}: the numbers`, async () => (await popupList()).length > 0 || (await numbers()).join() === expected, 60000);
    } catch (error) {
      log("status bar:", await word("statusbar").catch((e) => e.message));
      log("numbers:", JSON.stringify(await numbers().catch((e) => e.message)));
      log("state:", JSON.stringify((await state().catch(() => ({}))).paragraphs));
      throw error;
    }
    await sleep(800);
    const shown = await popups();
    if (shown.length) throw new Error(`a message box appeared: ${JSON.stringify(shown)}`);
  };
  before = await snapshot();
  await convertAll("全部转为 MathType", "mathtype:1.1,mathtype:1.2,mathtype:1.3,mathtype:2.1");
  const asMathType = await state();
  check((asMathType.objects ?? []).length === 4 && asMathType.equations.length === 0,
    `to MathType: four MathType objects, no equation left: ${(asMathType.objects ?? []).length} objects, ${asMathType.equations.length} equations`);
  check((await paragraph("Body two.")).includes("(1.3)") && (await mathTypeRef()).includes("(2.1)"),
    `to MathType: the numbers and both references stay: ${await paragraph("Body two.")} / ${await mathTypeRef()}`);
  const converted = await snapshot();
  log(await word("undo"));
  check((await snapshot()) === before, "numbered equations to MathType: one undo restores the document exactly");
  log(await word("redo"));
  check((await snapshot()) === converted, "numbered equations to MathType: redo restores it");
  await convertAll("全部转为 Word 公式", "word:1.1,word:1.2,word:1.3,word:2.1");
  check((await paragraph("Body two.")).includes("(1.3)") && (await paragraph("See ")).includes("(2.1)"),
    `back to Word equations: the numbers and both references stay: ${await paragraph("Body two.")} / ${await paragraph("See ")}`);
  log(await numberMenu("(1-1)"));
  await settle("converted references follow the format", async () => (await paragraph("Body two.")).includes("(1-3)") && (await paragraph("See ")).includes("(2-1)"));
  check(true, `the converted references follow the format: ${await paragraph("Body two.")} / ${await paragraph("See ")}`);
  log(await numberMenu("(1.1)"));
  await settle("format (1.1) after the conversions", async () => (await paragraph("See ")).includes("(2.1)"));

  // a chapter without its break, the equation inserted right after the heading: the break goes in before the new
  // equation and the insert ends normally
  const upTo3 = ["word:1.1", "word:1.2", "word:1.3", "word:2.1", "word:3.1"];
  log(await word("append", { Name: "Chapter three" }));
  log(await word("heading-of", { Name: "Chapter three", Where: "1" }));
  log(await word("append", { Name: "Body three." }));
  log(await word("caret-start-of", { Name: "Body three." }));
  r = await numbered("right after a heading without a break", "u=v");
  same(r.n, upTo3, "the new chapter's first equation is (3.1)");
  check((await popups()).length === 0, "no message after the insert");
  // a break the user put on a heading (before it) counts for that heading: updating adds no second one
  const upTo4 = [...upTo3, "word:4.1"];
  log(await word("append", { Name: "Chapter four" }));
  log(await word("heading-of", { Name: "Chapter four", Where: "1" }));
  log(await word("append", { Name: "Body four." }));
  log(await word("caret-end-of", { Name: "Chapter four" }));
  log(await numberMenu("插入章分隔符"));
  await sleep(1500);
  log(await word("caret-end-of", { Name: "Body four." }));
  r = await numbered("in a chapter with the user's break", "w");
  same(r.n, upTo4, "the user's break starts chapter 4");
  log(await press("更新编号"));
  await sleep(2500);
  same(await numbers(), upTo4, "updating adds no second break for that heading");
  // a display equation at the end of a heading gets a body paragraph, not a heading (no chapter of its own)
  log(await word("caret-end-of", { Name: "Chapter four" }));
  check((await openEditor("行间公式")) === "", "a display equation after a heading");
  await page.type("h");
  await finish(INSERT);
  const levels = list(JSON.parse(await word("levels")));
  const below = levels[levels.findIndex((l) => l.endsWith(":Chapter four")) + 1] ?? "";
  check(below.startsWith("10:"), `the paragraph after the heading is body text: ${below}`);
  // (WPS: the file read has no sizes)
  const sizes = (await state()).equations.map((e) => e.size);
  if (!WPS) check(sizes.every((size) => size === sizes[0]), `and its equation has the body text's size, not the heading's: ${sizes.join(" ")}`);
  log(await press("更新编号"));
  await sleep(2500);
  same(await numbers(), upTo4, "and no chapter is counted for it");

  log(await word("save"));
  const saved = await numbers();
  await reopen();
  same(await numbers(), saved, "the numbers are the same after save and reopen");
  log("final", JSON.stringify(await state()));

  // WPS: numbers as Word saves them, in a document opened while the add-in runs, are made right (WPS alone shows and
  // saves them a chapter too high); that is no edit of the user's: nothing to undo
  if (WPS) {
    const other = path.join(work, "word-numbered.docx");
    const on = (action, opts = {}) =>
      ps("document.ps1", ["-Action", action, "-Path", other, ...Object.entries(opts).flatMap(([k, v]) => [`-${k}`, b64(v)]), "-Wps"]);
    log(await on("newdoc", { Where: "word-numbered" }));
    log(await on("start"));
    await waitFor("the Word document open", async () => { try { await on("statusbar"); return true; } catch { return false; } }, 30000);
    await sleep(4000);
    check(/False/.test(await on("undo")), "the repair left nothing to undo");
    const repaired = list(JSON.parse(await on("xnumbers"))).map((n) => `${n.kind}:${list(n.parts).join(".")}`);
    same(repaired, ["word:1.1", "word:1.2", "word:2.1"], "Word's numbers opened in WPS");
    const see = list(JSON.parse(await on("xstate")).paragraphs).find((p) => p.startsWith("See")) ?? "";
    check(see.includes("(1.2)"), `and the reference to one of them: ${see}`);
    log(await on("quit"));
  }
}

// ---------- the run ----------
let failed = null;
try {
  log("work folder", work);
  log(await word("newdoc", MODE === "file-undo" ? { Where: "equation" } : {}));

  const exe = path.join(root, "target", "debug", "app.exe");
  const out = openSync(path.join(work, "app.log"), "a");
  app = spawn(exe, [], {
    cwd: path.dirname(exe), stdio: ["ignore", out, out],
    env: { ...process.env, WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${PORT} --remote-debugging-address=127.0.0.1` },
  });
  log("app pid", app.pid);
  const target = await waitFor("editor page on the debug port", async () =>
    (await (await fetch(`http://127.0.0.1:${PORT}/json/list`)).json()).find((t) => t.type === "page" && /editor\.html/.test(t.url)), 40000);
  page = new Page(target);
  await page.open();
  // the toolbar, made from the command catalogue: nine tabs, the common tab's 45 templates
  const toolbar = await waitFor("toolbar drawn", async () => {
    const t = await page.eval("({ tabs: document.querySelectorAll('[data-category]').length, templates: document.querySelectorAll('[aria-label=\"公式模板\"] button').length })");
    return t.tabs ? t : null;
  });
  check(toolbar.tabs === 9 && toolbar.templates === 45, "toolbar has 9 tabs and the 45 common templates");

  if (WPS) {
    // only a newly started WPS reads the add-in registration
    await run("powershell", ["-NoProfile", "-Command", "Get-Process wps,wpp,et -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue; exit 0"]);
    await sleep(2500);
  }
  log(await word("start"));
  for (let i = 0; i < 15; i++) {
    await sleep(1000);
    // a start prompt (WPS: the file association question) is answered with No
    const seen = await popupList("否");
    if (seen.length) log("start prompt", JSON.stringify(seen));
    if (i >= 4 && (await word("caret-at", { Index: 1, Offset: 0 }).then(() => true).catch(() => false))) break;
  }
  // WPS does not connect a newly registered add-in by itself
  if (WPS) { log(await word("connect")); await sleep(1500); }
  log("document", JSON.stringify(await state()));

  await { full, inserts, edge, source, "file-undo": fileUndo, mathtype, convert, numbering }[MODE]();
} catch (error) {
  failed = error;
  log("FAILED", error.message);
  try { await popups(); } catch {}
} finally {
  if (page?.errors.length) log("page errors", JSON.stringify(page.errors.slice(0, 10)));
  if (failed) {
    // what was on screen: the host's window and the editor page
    try {
      const { stdout } = await run("powershell", ["-NoProfile", "-Command", "'{0:x}' -f (Get-Process " + (WPS ? "wps" : "WINWORD") + " | ? { $_.MainWindowHandle -ne 0 } | select -First 1).MainWindowHandle.ToInt64()"], { encoding: "utf8" });
      log(await ps("capture-window.ps1", ["-Handle", stdout.trim(), "-Out", path.join(work, "host.png")]));
    } catch (error) { log("host screenshot:", error.message); }
    try {
      const shot = await page.send("Page.captureScreenshot", { format: "png" });
      writeFileSync(path.join(work, "editor.png"), Buffer.from(shot.data, "base64"));
      log("screenshot editor.png");
    } catch (error) { log("editor screenshot:", error.message); }
  }
  // the document stays in the work folder as last saved; the host is closed either way, after its message boxes
  // (the add-in's error, Word's "a dialog is open") are closed with their one button
  try {
    for (let i = 0; i < 3 && (await popupList("确定")).length; i++) await sleep(700);
  } catch (error) { log("message boxes:", error.message); }
  try { log(await word("quit")); } catch (error) { log("quit:", error.message); }
  if (WPS) {
    // a normal exit (WM_CLOSE to its main window) instead of dying with this run
    try {
      await run("powershell", ["-NoProfile", "-Command", "Add-Type -Name W -Namespace U -MemberDefinition '[DllImport(\"user32.dll\")] public static extern bool PostMessage(System.IntPtr h, int m, System.IntPtr w, System.IntPtr l);'; Get-Process wps | ? { $_.MainWindowHandle -ne 0 } | % { [U.W]::PostMessage($_.MainWindowHandle, 0x10, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null }"]);
      await sleep(4000);
      log("WPS closed", JSON.stringify(await popupList()));
    } catch (error) { log("WPS close:", error.message); }
  }
  try { page?.ws.close(); } catch {}
  if (app) { app.kill(); log("app stopped"); }
  log(failed ? "RESULT: FAILED" : "RESULT: PASSED");
  process.exitCode = failed ? 1 : 0;
}

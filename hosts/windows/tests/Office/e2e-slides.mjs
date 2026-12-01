// End-to-end runs of the PowerPoint add-in in real PowerPoint: its Ribbon buttons, the app's editor window and the
// slide as PowerPoint saved it.
//   node hosts/windows/tests/Office/e2e-slides.mjs powerpoint full
import { spawn } from "node:child_process";
import { openSync, writeFileSync } from "node:fs";
import path from "node:path";
import { Page } from "./editor-page.mjs";
import {
  run, MODE, PORT, root, work, doc, sleep, log, ps, b64, menu, insertFormat, waitFor, page, setPage, popups, check, same,
  openEditor, finish, INSERT, CANCEL, popupList,
} from "./harness.mjs";

const slides = (action, opts = {}, timeout = 90000) => {
  const args = ["-Action", action, "-Path", doc];
  for (const [k, v] of Object.entries(opts)) args.push(`-${k}`, typeof v === "number" ? String(v) : b64(v));
  return ps("slides.ps1", args, timeout);
};
const state = async () => JSON.parse(await slides("state"));
const snapshot = () => slides("snapshot");
// the paragraphs of shape n (1-based, in slide order) as "text|alignment", equations in [ ]
const paragraphs = async (n) => (await state()).shapes[n - 1].paragraphs.map((p) => `${p.text.normalize("NFKC")}|${p.align}`);

// Writes with the editor, then checks one Undo (the slide exactly as before) and one Redo (exactly as after); `steps`
// Undos and Redos where PowerPoint records the write as several steps (a table cell: its own commands are steps).
async function undoable(name, button, place, typed, expected, steps = 1) {
  log(await place());
  const before = await snapshot();
  await openEditor(button);
  await page.type(typed);
  log(`${name}: editor value`, await page.value());
  await finish(INSERT);
  const after = await snapshot();
  check(after !== before, `${name}: the slide changed`);
  await expected();
  for (let step = 0; step < steps; step++) log(await slides("undo"));
  const undone = await snapshot();
  if (undone !== before) {
    writeFileSync(path.join(work, `${name}-before.xml`), before);
    writeFileSync(path.join(work, `${name}-undone.xml`), undone);
  }
  check(undone === before, `${name}: ${steps} undo restore${steps > 1 ? "" : "s"} the slide exactly`);
  for (let step = 0; step < steps; step++) log(await slides("redo"));
  const redone = await snapshot();
  if (redone !== after) {
    writeFileSync(path.join(work, `${name}-after.xml`), after);
    writeFileSync(path.join(work, `${name}-redone.xml`), redone);
  }
  check(redone === after, `${name}: redo restores it`);
}

async function full() {
  await undoable("inline", "行内公式", () => slides("caret", { Index: 1, Offset: 7 }), "a+b", async () => {
    same(await paragraphs(1), ["Before [a+b]after.|"], "inline equation in the text, the space before it kept");
    const math = (await state()).shapes[0].paragraphs[0].math[0];
    same(math.sizes, ["2400"], "the equation has the text's size");
  });
  await undoable("display", "行间公式", () => slides("caret", { Index: 2, Offset: 9 }), "c", async () => {
    same(await paragraphs(2), ["Line one.|", "[c]|ctr", "Line two.|"], "display equation in a centred paragraph of its own");
  });
  await undoable("table cell", "行内公式", () => slides("cell", { Index: 3, Row: 1, Column: 1, Offset: 4 }), "e", async () => {
    same((await state()).cells[0], "Cell math=1", "an equation in the table cell, built up");
  }, 3);
  await undoable("no caret", "行间公式", () => slides("no-selection"), "d", async () => {
    const shapes = (await state()).shapes;
    same(shapes.length, 3, "a new text box");
    same(shapes[2].paragraphs.map((p) => p.text.normalize("NFKC")), ["[d]"], "holding the equation");
    same(shapes[2].paragraphs[0].math[0].sizes, ["1800"], "at a new text box's size");
  });
  // the editor reads the equation back and writes the edit into its own zone
  log(await slides("caret", { Index: 1, Offset: 8 }));
  check((await openEditor("编辑公式")) === "a+b", "the editor opens the inline equation");
  await page.end();
  await page.type("+1");
  await finish(INSERT);
  same(await paragraphs(1), ["Before [a+b+1]after.|"], "the edit replaced the equation in place");
  // Cancel writes nothing
  log(await slides("caret", { Index: 1, Offset: 8 }));
  const before = await snapshot();
  await openEditor("编辑公式");
  await finish(CANCEL);
  check((await snapshot()) === before, "Cancel leaves the slide as it was");
  log(await slides("save"));
  log(await slides("reopen"));
  await sleep(1500);
  same(await paragraphs(1), ["Before [a+b+1]after.|"], "kept through save and reopen");
}

// MathType objects: each its own shape, also with a caret in text; an edit in place at the same scale
async function mathtype() {
  await insertFormat("MathType");
  try {
    await undoable("new MathType", "行间公式", () => slides("no-selection"), "x", async () => {
      const objects = (await state()).objects;
      same(objects.map((o) => o.progId), ["Equation.DSMT4"], "a MathType object on the slide");
      check(objects[0].w > 5 && objects[0].h > 5, `at its picture's size: ${JSON.stringify(objects[0])}`);
    });
    await undoable("MathType at a caret", "行内公式", () => slides("caret", { Index: 1, Offset: 7 }), "y", async () => {
      same((await state()).objects.length, 2, "a second object, its own shape");
      same(await paragraphs(1), ["Before after.|"], "the text is left as it was");
    });
    // an edit: in place at the same scale, its animation kept, one Undo and one Redo
    const before = (await state()).objects[0];
    log(await slides("animate-object", { Index: 1 }));
    const slideBefore = await snapshot();
    log(await slides("select-object", { Index: 1 }));
    check((await openEditor("编辑公式")) === "x", "the editor opens the MathType object");
    await page.end();
    await page.type("+1");
    await finish(INSERT);
    const slideAfter = await snapshot();
    const objects = (await state()).objects;
    same(objects.length, 2, "the edited object replaced, not added");
    const edited = objects.find((o) => o.x === before.x && o.y === before.y);
    check(edited && edited.w > before.w, `the edit at the same place, wider: ${JSON.stringify(objects)} (was ${JSON.stringify(before)})`);
    same(JSON.parse(await slides("animations")), [`Equation.DSMT4 at ${before.x}`], "its animation moved to the edited object");
    log(await slides("undo"));
    check((await snapshot()) === slideBefore, "one undo restores the object before the edit");
    log(await slides("redo"));
    check((await snapshot()) === slideAfter, "redo restores the edit");
    log(await slides("save"));
    log(await slides("reopen"));
    await sleep(1500);
    same((await state()).objects.length, 2, "kept through save and reopen");
  } finally {
    await insertFormat("PowerPoint 公式");
  }
}

// ---------- the run ----------
let app = null;
let failed = null;
try {
  log("work folder", work);
  const exe = path.join(root, "target", "debug", "app.exe");
  const out = openSync(path.join(work, "app.log"), "a");
  app = spawn(exe, [], {
    cwd: path.dirname(exe), stdio: ["ignore", out, out],
    env: { ...process.env, WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${PORT} --remote-debugging-address=127.0.0.1` },
  });
  log("app pid", app.pid);
  const target = await waitFor("editor page on the debug port", async () =>
    (await (await fetch(`http://127.0.0.1:${PORT}/json/list`)).json()).find((t) => t.type === "page" && /editor\.html/.test(t.url)), 40000);
  setPage(new Page(target));
  await page.open();
  // a PowerPoint left from an earlier run would not load a new build of the add-in: quit (killed, PowerPoint asks
  // about its safe mode on the next start)
  log(await slides("quit").catch((error) => error.message));
  await sleep(2000);
  log(await slides("launch"));
  // a start prompt (PowerPoint's safe mode after a failed start) is answered with No
  await waitFor("PowerPoint started and the test deck made", async () => {
    const seen = await popupList("否");
    if (seen.length) log("start prompt", JSON.stringify(seen));
    return slides("newdeck");
  }, 60000, 1500).then(log);
  await sleep(2000);
  // every mode starts inserting PowerPoint equations: the app keeps the format chosen last
  if (!(await menu("插入为")).endsWith("PowerPoint 公式")) await insertFormat("PowerPoint 公式");
  await { full, mathtype }[MODE]();
} catch (error) {
  failed = error;
  log("FAILED", error.message);
  try { await popups(); } catch {}
} finally {
  if (page?.errors.length) log("page errors", JSON.stringify(page.errors.slice(0, 10)));
  if (failed) {
    try {
      const { stdout } = await run("powershell", ["-NoProfile", "-Command", "'{0:x}' -f (Get-Process POWERPNT | ? { $_.MainWindowHandle -ne 0 } | select -First 1).MainWindowHandle.ToInt64()"], { encoding: "utf8" });
      log(await ps("capture-window.ps1", ["-Handle", stdout.trim(), "-Out", path.join(work, "host.png")]));
    } catch (error) { log("host screenshot:", error.message); }
    try {
      const shot = await page.send("Page.captureScreenshot", { format: "png" });
      writeFileSync(path.join(work, "editor.png"), Buffer.from(shot.data, "base64"));
    } catch (error) { log("editor screenshot:", error.message); }
  }
  try {
    // the add-in's message boxes closed with their one button
    for (let i = 0; i < 3 && (await popupList("确定")).length; i++) await sleep(700);
  } catch (error) { log("message boxes:", error.message); }
  if (failed && process.env.KEEP_OPEN) log("PowerPoint stays open (KEEP_OPEN)");
  else try { log(await slides("quit")); } catch (error) { log("quit:", error.message); }
  try { page?.ws.close(); } catch {}
  if (app) { app.kill(); log("app stopped"); }
  log(failed ? "RESULT: FAILED" : "RESULT: PASSED");
  process.exitCode = failed ? 1 : 0;
}

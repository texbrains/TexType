// End-to-end runs of the PowerPoint add-in in real PowerPoint and in WPS Presentation: its Ribbon buttons, the app's
// editor window and the slide as the host saved it.
//   node hosts/windows/tests/Office/e2e-slides.mjs powerpoint|wpp full
// WPS Presentation (wpp): the deck is made in PowerPoint, then opened in WPS; Undo and Redo are not checked (WPS ignores
// them through COM).
import { writeFileSync } from "node:fs";
import path from "node:path";
import { TYPES } from "./formulas.mjs";
import { setLatex } from "./level2.mjs";
import {
  run, MODE, root, work, doc, sleep, log, ps, b64, menu, press, insertFormat, waitFor, page, startApp, popups, check,
  same, openEditor, finish, INSERT, CANCEL, popupList, WPP,
} from "./harness.mjs";

// the deck a mode starts with (slides.ps1 newdeck -Text); none: two text boxes and a table
const DECKS = { places: "places", budgets: `formulas:${process.env.SLIDES ?? 30}x10` };
// an action of slides.ps1 on the test deck, in PowerPoint or (wps) in WPS Presentation
const slidesIn = (wps, action, opts = {}, timeout = 90000) => {
  const args = ["-Action", action, "-Path", doc];
  for (const [k, v] of Object.entries(opts)) args.push(`-${k}`, typeof v === "number" ? String(v) : b64(v));
  if (wps) args.push("-Wps");
  return ps("slides.ps1", args, timeout);
};
const slides = (action, opts, timeout) => slidesIn(WPP, action, opts, timeout);
const state = async () => JSON.parse(await slides("state"));
const snapshot = () => slides("snapshot");
// PowerPoint's own Redo of an equation pasted into text drops a space right after it (measured; the write itself keeps
// it): a redo is compared without the spaces of text runs
const spacesOut = (xml) => xml.replace(/<a:t>([^<]*)<\/a:t>/g, (_, text) => `<a:t>${text.replace(/ /g, "")}</a:t>`);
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
  if (WPP) return;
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
  check(spacesOut(redone) === spacesOut(after), `${name}: redo restores it`);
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
  if (WPP) {
    // WPS: a table cell is refused with a message, the slide left as it was
    log(await slides("cell", { Index: 3, Row: 1, Column: 1, Offset: 4 }));
    const unchanged = await snapshot();
    await openEditor("行内公式");
    await page.type("e");
    check(await page.button(INSERT), "table cell: pressed insert");
    const message = await waitFor("the refusal", async () => (await page.state()).message);
    log("message", message);
    check(/表格单元格/.test(message), "table cell: the panel says why");
    check((await page.value()) === "e", "table cell: the formula stays in the panel");
    check((await snapshot()) === unchanged, "table cell: refused, the slide as it was");
    await finish(CANCEL);
  } else {
    await undoable("table cell", "行内公式", () => slides("cell", { Index: 3, Row: 1, Column: 1, Offset: 4 }), "e", async () => {
      same((await state()).cells[0], "Cell math=1", "an equation in the table cell, built up");
    }, 3);
  }
  await undoable("no caret", "行间公式", () => slides("no-selection"), "d", async () => {
    const shapes = (await state()).shapes;
    same(shapes.length, 3, "a new text box");
    same(shapes[2].paragraphs.map((p) => p.text.normalize("NFKC")), ["[d]"], "holding the equation");
    // (WPS writes no size where the text has a new box's own size)
    same(shapes[2].paragraphs[0].math[0].sizes, [WPP ? "" : "1800"], "at a new text box's size");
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
    // (one insert button while MathType is the insert format: a MathType object on a slide is neither inline nor display)
    await undoable("new MathType", "插入公式", () => slides("no-selection"), "x", async () => {
      const objects = (await state()).objects;
      same(objects.map((o) => o.progId), ["Equation.DSMT4"], "a MathType object on the slide");
      check(objects[0].w > 5 && objects[0].h > 5, `at its picture's size: ${JSON.stringify(objects[0])}`);
    });
    await undoable("MathType at a caret", "插入公式", () => slides("caret", { Index: 1, Offset: 7 }), "y", async () => {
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
    if (!WPP) {
      log(await slides("undo"));
      check((await snapshot()) === slideBefore, "one undo restores the object before the edit");
      log(await slides("redo"));
      check((await snapshot()) === slideAfter, "redo restores the edit");
    }
    log(await slides("save"));
    log(await slides("reopen"));
    await sleep(1500);
    same((await state()).objects.length, 2, "kept through save and reopen");
  } finally {
    await insertFormat("PowerPoint 公式");
  }
}

// LaTeX in text to PowerPoint equations, the whole presentation to MathType (an equation sharing its box with text
// stays and is listed), back to PowerPoint equations and to LaTeX; one Undo and one Redo for each
async function convert() {
  // a command, its confirmation answered with OK, and its result read once the slide has changed; the summary of
  // what was left, if one is expected, closed
  const command = async (name, item, menuName, summary = false) => {
    const before = await snapshot();
    log(await menu(menuName, item));
    await waitFor("confirmation", async () => (await popupList("确定")).length > 0);
    // the summary's message box holds PowerPoint (no saved copy can be read while it is open): closed first
    if (summary) {
      const shown = await waitFor("the summary", async () => { const s = await popupList("确定"); return s.length ? s : null; }, 30000);
      log("message box", JSON.stringify(shown));
      check(shown.length === 1 && /1/.test(shown[0].text), `${name}: the summary lists what was left`);
    }
    await waitFor(`${name} written`, async () => (await snapshot()) !== before, 30000);
    await sleep(800);
    if (!summary) check((await popupList()).length === 0, `${name}: no message box`);
    const after = await snapshot();
    const written = await state();
    if (WPP) return written;
    log(await slides("undo"));
    check((await snapshot()) === before, `${name}: one undo restores the slide exactly`);
    log(await slides("redo"));
    const redone = await snapshot();
    if (redone !== after) {
      writeFileSync(path.join(work, `${name}-after.xml`), after);
      writeFileSync(path.join(work, `${name}-redone.xml`), redone);
    }
    check(spacesOut(redone) === spacesOut(after), `${name}: redo restores it`);
    return written;
  };
  log(await slides("set-text", { Index: 1, Text: "Sum $a+b$ here." }));
  log(await slides("set-text", { Index: 2, Text: "$$c$$" }));
  log(await slides("no-selection"));
  let s = await command("LaTeX to PowerPoint equations", "全部 LaTeX 转公式", "LaTeX");
  same(s.shapes[0].paragraphs.map((p) => p.text.normalize("NFKC")), ["Sum [a+b] here."], "the inline formula in its text");
  same(s.shapes[1].paragraphs.map((p) => p.text.normalize("NFKC")), ["[c]"], "the display formula in its box");
  s = await command("all to MathType", "全部转为 MathType", "转换", true);
  same(s.objects.length, 1, "the equation alone in its box became a MathType object");
  const left = s.shapes.map((x) => x.paragraphs.map((p) => p.text.normalize("NFKC")).join("|"));
  // (the space after the inline formula may be gone: PowerPoint's redo of the first step)
  check(left.length === 1 && /^Sum \[a\+b\] ?here\.$/.test(left[0]), `the box is gone; the equation in text stays: ${JSON.stringify(left)}`);
  s = await command("all to PowerPoint equations", "全部转为 PowerPoint 公式", "转换");
  same(s.objects.length, 0, "no MathType object left");
  check(s.shapes.some((x) => x.paragraphs.some((p) => p.text.normalize("NFKC") === "[c]")), "the object became an equation in a box of its own");
  s = await command("all to LaTeX", "全部公式转 LaTeX", "LaTeX");
  const texts = s.shapes.map((x) => x.paragraphs.map((p) => p.text).join("|"));
  // (the space after the inline formula may be gone: PowerPoint's redo above)
  check(texts.some((t) => /^Sum \$a\+b\$ ?here\.$/.test(t)) && texts.some((t) => /^\$\$\s*c\s*\$\$$/.test(t)), `every formula is LaTeX text again: ${JSON.stringify(texts)}`);
}

// Every formula type inline and display, as PowerPoint equations and as MathType objects: each written without a caret
// (its own box or object) and read back by the editor as written (or as the host writes it). ONLY=<regex> runs the
// matching cases.
async function types() {
  const only = process.env.ONLY ? new RegExp(process.env.ONLY) : null;
  const canonical = (latex) => (latex ?? "")
    .replace(/\\left|\\right|\\limits/g, "").replace(/\\mathrm\{d\}/g, "d").replace(/\\[,;:!]/g, "")
    .replace(/([_^])\{([A-Za-z0-9])\}/g, "$1$2")
    .replace(/(\\[a-zA-Z]+) +(?=[a-zA-Z])/g, "$1\u0000").replace(/\s+/g, "").replace(/\u0000/g, " ");
  const different = [];
  let expected = { equations: 0, objects: 0 };
  try {
    for (const [format, key] of [["PowerPoint 公式", "equations"], ["MathType", "objects"]]) {
      await insertFormat(format);
      for (const [name, latex, reads = {}] of TYPES) {
        const readsAs = reads[key === "equations" ? "word" : "mathtype"];
        // (MathType: the one insert button, a display equation)
        const buttons = key === "objects" ? [["object", "插入公式"]] : [["inline", "行内公式"], ["display", "行间公式"]];
        for (const [kind, button] of buttons) {
          const label = `${format} ${name} ${kind}`;
          if (only && !only.test(label)) continue;
          log(await slides("no-selection"));
          check((await openEditor(button)) === "", `${label}: the editor opens empty`);
          await setLatex(latex);
          await sleep(300);
          const value = await page.value();
          await finish(INSERT);
          expected = { ...expected, [key]: expected[key] + 1 };
          const totals = JSON.parse(await slides("totals"));
          check(totals.equations === expected.equations && totals.objects === expected.objects,
            `${label}: written (${totals.equations} equations, ${totals.objects} objects)`);
          log(await slides("select-last"));
          const back = await openEditor("编辑公式");
          await finish(CANCEL);
          if (canonical(back) === canonical(readsAs ?? value)) check(true, `${label}: reads back: ${back}`);
          else { log(`DIFFERENT ${label}: written ${value} read ${back}`); different.push(`${label}: ${value} -> ${back}`); }
        }
      }
    }
  } finally {
    await insertFormat("PowerPoint 公式");
  }
  check(different.length === 0, `every formula reads back as written${different.length ? `; not: ${different.join(" | ")}` : ""}`);
}

// Each kind in a title placeholder and in a bulleted list item of a content placeholder (a display one splits the item:
// the text after it goes on without a bullet of its own), as PowerPoint equations and as MathType objects; one Undo and
// one Redo each. A formula in a group is left by a conversion and the summary says so.
async function places() {
  const bulletOf = async (n) => JSON.parse(await slides("bullets", { Index: n }));
  await undoable("title, inline", "行内公式", () => slides("caret", { Index: 1, Offset: 5 }), "a", async () => {
    same(await paragraphs(1), ["Title[a]|"], "an inline equation in the title placeholder");
  });
  await undoable("list item, display", "行间公式", () => slides("caret", { Index: 2, Offset: 5 }), "b", async () => {
    same((await paragraphs(2)).map((p) => p.split("|")[0]), ["First", "[b]", " item", "Second item"], "the display equation splits the list item");
    same(await bulletOf(2), [true, false, false, true], "no bullet on the equation and on the text it split off");
  });
  await insertFormat("MathType");
  try {
    await undoable("MathType with the caret in a placeholder", "插入公式", () => slides("caret", { Index: 1, Offset: 2 }), "c", async () => {
      same((await state()).objects.length, 1, "a MathType object, its own shape");
      same(await paragraphs(1), ["Title[a]|"], "the placeholder's text untouched");
    });
  } finally {
    await insertFormat("PowerPoint 公式");
  }
  // a formula in a group: the conversion leaves it and says so
  log(await slides("set-text", { Index: 3, Text: "$$d$$" }));
  log(await slides("no-selection"));
  const before = JSON.parse(await slides("totals"));
  log(await menu("LaTeX", "全部 LaTeX 转公式"));
  await waitFor("confirmation", async () => (await popupList("确定")).length > 0);
  await sleep(2500);
  const shown = await popupList("确定");
  log("message box", JSON.stringify(shown));
  check(shown.length === 1 && /组合/.test(shown[0].text), "the message says the LaTeX in the group was left");
  same(JSON.parse(await slides("totals")), before, "the LaTeX in the group is left");
}

// The panel on slides (decided 2026-12-09): it stays open after a PowerPoint equation, follows the text caret into an
// equation and on into another, and at an equation's edge as PowerPoint types there (2026-12-10), leaves a shape
// selection alone, writes what it shows, and closes after a MathType object.
async function panel() {
  const follows = (what, test) => waitFor(what, async () => {
    const s = await page.state();
    return s.visible && !s.writing && test(s) ? s : null;
  });
  log(await slides("caret", { Index: 1, Offset: 7 }));
  await openEditor("行内公式");
  await page.type("a+b");
  await finish(INSERT);
  same(await paragraphs(1), ["Before [a+b]after.|"], "the inline equation written");
  const after = await page.state();
  check(after.visible && after.mark !== null && after.latex === "", `the panel stays open, empty: ${JSON.stringify(after)}`);
  // the caret into the other box's text: a new formula goes there
  log(await slides("caret", { Index: 2, Offset: 4 }));
  await follows("a new formula at the caret", (s) => s.mark === "inline");
  await page.type("c");
  await finish(INSERT);
  check((await paragraphs(2))[0].includes("[c]"), "the second equation written where the caret went");
  // the caret into the first equation, then onto the second: the panel shows each; the insert writes the one shown
  log(await slides("caret", { Index: 1, Offset: 8 }));
  await follows("the panel shows the first equation", (s) => s.mark === null && s.latex === "a+b");
  log(await slides("select-text", { Index: 2, Offset: 4, Length: 1 }));
  await follows("the panel shows the second equation", (s) => s.mark === null && s.latex === "c");
  await page.end();
  await page.type("+1");
  await finish(INSERT);
  check((await paragraphs(2))[0].includes("[c+1]"), "the equation shown was edited");
  same(await paragraphs(1), ["Before [a+b]after.|"], "the other equation left as it was");
  // a caret at an equation's edge (decided 2026-12-10): at its start PowerPoint types math, so the panel shows the
  // equation; right after it PowerPoint types text, so a new formula (the places from PowerPoint's math zone, which
  // counts more characters than the formula's letters: 8+5 for a+b). WPS Presentation tells no side: the text.
  if (WPP) {
    log(await slides("caret", { Index: 1, Offset: 7 }));
    await sleep(1500);
    const at = await page.state();
    check(at.visible && at.mark === "inline", `WPS: a caret at the equation's start is in the text: ${JSON.stringify(at)}`);
  } else {
    const zones = await slides("zones", { Index: 1 });
    log(zones);
    const [, start, length] = /: (\d+)\+(\d+)/.exec(zones).map(Number);
    log(await slides("caret", { Index: 1, Offset: start - 1 }));
    await follows("the caret at the first equation's start", (s) => s.mark === null && s.latex === "a+b");
    log(await slides("caret", { Index: 1, Offset: start - 1 + length }));
    await follows("the caret right after the first equation: a new formula", (s) => s.mark === "inline");
  }
  // a formula begun at a caret stays while a box is selected, and goes to that caret
  log(await slides("caret", { Index: 1, Offset: 0 }));
  await follows("a new formula at the start", (s) => s.mark !== null);
  await page.set("x^{2}");
  const second = await paragraphs(2);
  log(await slides("select-shape", { Index: 2 }));
  await sleep(1500);
  const kept = await page.state();
  check(kept.visible && kept.mark !== null && kept.latex === "x^{2}", `a shape selected leaves the panel as it was: ${JSON.stringify(kept)}`);
  await finish(INSERT);
  const first = (await paragraphs(1))[0];
  check(/^\[[^\]]+\]Before \[a\+b\]after\.\|$/.test(first), `written at the caret, not into the selected box: ${first}`);
  same(await paragraphs(2), second, "the selected box left as it was");
  // a MathType object: its own shape, and the panel closes
  await insertFormat("MathType");
  try {
    log(await slides("no-selection"));
    await openEditor("插入公式");
    await page.type("y");
    await finish(INSERT);
    same((await state()).objects.length, 1, "a MathType object on the slide");
    await waitFor("the panel closed", async () => !(await page.state()).visible);
  } finally {
    await insertFormat("PowerPoint 公式");
  }
}

// The commands timed on a large deck (SLIDES x 10 formulas, half alone in a box, half in running text): the whole
// presentation's LaTeX to PowerPoint equations, to MathType (the ones alone in a box), back to PowerPoint equations, to
// LaTeX; each from the confirmation to the summary, against its budget (about twice the time measured on the
// development PC).
async function budgets() {
  // 300 formulas (30 slides); measured on 100 (10 slides): 17, 17, 14 and 2 s
  const BUDGETS = { latex: 110000, mathtype: 110000, equations: 90000, back: 20000 };
  const timed = async (name, menuName, item, expect) => {
    log(await slides("no-selection"));
    log(await menu(menuName, item));
    await waitFor("confirmation", async () => (await popupList("确定")).length > 0);
    const t0 = Date.now();
    // done: the counts as expected, or a summary shown (which holds PowerPoint)
    const totals = await waitFor(`${name} done`, async () => {
      const shown = await popupList("确定");
      if (shown.length) log("summary", JSON.stringify(shown));
      const t = JSON.parse(await slides("totals"));
      return expect(t) ? t : null;
    }, 600000, 1000);
    const ms = Date.now() - t0;
    log(`TIME ${name}: ${ms} ms (budget ${BUDGETS[name]}) ${JSON.stringify(totals)}`);
    check(ms <= BUDGETS[name], `${name} within its budget: ${ms} ms`);
  };
  const formulas = Number(DECKS.budgets.split(":")[1].split("x")[0]) * 10;
  await timed("latex", "LaTeX", "全部 LaTeX 转公式", (t) => t.equations === formulas && t.latex === 0);
  await timed("mathtype", "转换", "全部转为 MathType", (t) => t.objects === formulas / 2);
  await timed("equations", "转换", "全部转为 PowerPoint 公式", (t) => t.objects === 0 && t.equations === formulas);
  await timed("back", "LaTeX", "全部公式转 LaTeX", (t) => t.equations === 0 && t.latex === formulas);
}

// ---------- the run ----------
let app = null;
let failed = null;
try {
  log("work folder", work);
  app = await startApp();
  // a PowerPoint left from an earlier run would not load a new build of the add-in: quit (killed, PowerPoint asks
  // about its safe mode on the next start)
  log(await slidesIn(false, "quit").catch((error) => error.message));
  await sleep(2000);
  log(await slidesIn(false, "launch"));
  // a start prompt (PowerPoint's safe mode after a failed start) is answered with No
  await waitFor("PowerPoint started and the test deck made", async () => {
    const seen = await popupList("否");
    if (seen.length) log("start prompt", JSON.stringify(seen));
    return slidesIn(false, "newdeck", DECKS[MODE] ? { Text: DECKS[MODE] } : {});
  }, 60000, 1500).then(log);
  if (WPP) {
    log(await slidesIn(false, "quit"));
    log(await slides("open", {}, 120000));
  }
  await sleep(2000);
  // every mode starts inserting PowerPoint equations: the app keeps the format chosen last (WPS: its label is not
  // readable)
  if (WPP || !(await menu("插入为")).endsWith("PowerPoint 公式")) await insertFormat("PowerPoint 公式");
  await { full, panel, mathtype, convert, types, places, budgets }[MODE]();
} catch (error) {
  failed = error;
  log("FAILED", error.message);
  try { await popups(); } catch {}
} finally {
  if (failed) {
    try {
      const host = WPP ? "wps | ? { $_.MainWindowTitle -like 'test.pptx*' }" : "POWERPNT | ? { $_.MainWindowHandle -ne 0 }";
      const { stdout } = await run("powershell", ["-NoProfile", "-Command", `'{0:x}' -f (Get-Process ${host} | select -First 1).MainWindowHandle.ToInt64()`], { encoding: "utf8" });
      log(await ps("capture-window.ps1", ["-Handle", stdout.trim(), "-Out", path.join(work, "host.png")]));
    } catch (error) { log("host screenshot:", error.message); }
    try {
      await page.picture(path.join(work, "editor.png"));
    } catch (error) { log("editor screenshot:", error.message); }
  }
  try {
    // the add-in's message boxes closed with their one button
    for (let i = 0; i < 3 && (await popupList("确定")).length; i++) await sleep(700);
  } catch (error) { log("message boxes:", error.message); }
  if (failed && process.env.KEEP_OPEN) log("the host stays open (KEEP_OPEN)");
  else try { log(await slides("quit")); } catch (error) { log("quit:", error.message); }
  page?.close();
  if (app) { app.kill(); log("app stopped"); }
  log(failed ? "RESULT: FAILED" : "RESULT: PASSED");
  process.exitCode = failed ? 1 : 0;
}

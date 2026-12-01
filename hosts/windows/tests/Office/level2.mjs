// The level-2 modes of e2e.mjs: every formula type in every kind and format, the places a formula goes, and copying,
// cutting and renumbering.
import path from "node:path";
import {
  WPS, work, sleep, log, ps, word, state, numbers, insertFormat, waitFor, page, check, same as sameJson, openEditor, finish,
  INSERT, CANCEL, press, popupList, undoableCase, list,
} from "./harness.mjs";
import { TYPES } from "./formulas.mjs";

const KINDS = [["inline", "行内公式"], ["display", "行间公式"], ["numbered", "编号公式"]];
const FORMATS = [["Word 公式", "omath", "equations"], ["MathType", "object", "objects"]];
// the formula set in the editor as LaTeX (typing it key by key would test the keyboard, not the formula), with the
// input event the editor's window follows
export const setLatex = (latex) => page.eval(`(() => {
  const field = document.querySelector('math-field');
  field.setValue(${latex === null ? "field.value + '+1'" : JSON.stringify(latex)});
  field.dispatchEvent(new InputEvent('input', { bubbles: true, inputType: 'insertText' }));
})()`);

// Every formula type inline, display and numbered, as Word equations and as MathType objects: each written where it
// belongs (an inline one at the end of its text, a display one in a paragraph of its own, a numbered one with its
// number) and read back by the editor as it was written. ONLY=<regex> runs the matching cases.
export async function types() {
  // the same formula, also when the LaTeX reads back in another way: braces around one character (x_{i}, x_i), spaces,
  // brackets (a Word equation's are always stretched: \left( \right)), the thin spaces the host sets itself, the
  // differential d (upright, \mathrm{d}), the limits under a function name (Word sets them so inline too: \limits);
  // and as formulas.mjs says a host writes it. Every other difference is listed at the end.
  const different = [];
  const canonical = (latex) => (latex ?? "")
    .replace(/\\left|\\right|\\limits/g, "").replace(/\\mathrm\{d\}/g, "d").replace(/\\[,;:!]/g, "")
    .replace(/([_^])\{([A-Za-z0-9])\}/g, "$1$2")
    .replace(/(\\[a-zA-Z]+) +(?=[a-zA-Z])/g, "$1\u0000").replace(/\s+/g, "").replace(/\u0000/g, " ");
  let expected = { equations: 0, objects: 0 };
  for (const [format, where, key] of FORMATS) {
    await insertFormat(format);
    for (const [name, latex, reads = {}] of TYPES) {
      const readsAs = reads[key === "equations" ? "word" : "mathtype"];
      for (const [kind, button] of KINDS) {
        const label = `${format} ${name} ${kind}`;
        if (only && !only.test(label)) continue;
        log(await word("append", { Name: `${label}: `, Where: "caret" }));
        check((await openEditor(button)) === "", `${label}: the editor opens empty`);
        await setLatex(latex);
        await sleep(300);
        const value = await page.value();
        await finish(INSERT);
        expected = { ...expected, [key]: expected[key] + 1 };
        const last = JSON.parse(await word("last-formula", { Where: where }));
        check(last.equations === expected.equations && last.objects === expected.objects,
          `${label}: written (${last.equations} equations, ${last.objects} objects)`);
        check(last.display === (kind !== "inline") && last.numbered === (kind === "numbered"),
          `${label}: ${kind} (display ${last.display}, numbered ${last.numbered})`);
        log(await word("select-last", { Where: where }));
        const back = await openEditor("编辑公式");
        await finish(CANCEL);
        if (back !== value) log(`READS BACK ${label}: written ${value} read ${back}`);
        if (canonical(back) === canonical(readsAs ?? value)) check(true, `${label}: reads back as ${readsAs ? "the host writes it" : "written"}: ${back}`);
        else { log(`DIFFERENT ${label}: written ${value} read ${back}`); different.push(`${label}: ${value} -> ${back}`); }
      }
    }
  }
  log(await word("save"));
  check(different.length === 0, `every formula reads back as written${different.length ? `; not: ${different.join(" | ")}` : ""}`);
}

// Each kind of formula in a list item, in the last paragraph, in a table cell and with Track Changes on, as Word
// equations and as MathType objects: one Undo and one Redo each, and every paragraph's XML as before apart from the
// formula (with Track Changes on too: only the formula is a tracked change). ONLY=<regex> runs the matching cases.
const only = process.env.ONLY ? new RegExp(process.env.ONLY) : null;
export async function places() {
  const snapshot = async () => {
    const s = await state();
    return JSON.stringify({
      p: s.paragraphs.map((p) => p.normalize("NFKC").replace(/[\r\u0007]/g, "")),
      e: s.equations.map((x) => [x.text.normalize("NFKC"), x.display]),
      o: (s.objects ?? []).map((x) => [x.paragraph, x.style]), revs: s.revs,
      n: await numbers(),
      // the headings (outline level 1): a formula's paragraph is never one
      h: list(JSON.parse(await word("levels"))).filter((l) => l.startsWith("1:")).length,
      x: JSON.parse(await word("body-xml")),
    });
  };
  // the paragraphs with text: a display formula may get an empty paragraph after it for the caret (at the end of the
  // document, in a table cell)
  const texts = (x) => JSON.stringify(x.filter((p) => /<w:r>|<w:r /.test(p)));
  log(await word("add-table"));
  log(await word("append", { Name: "Before the heading." }));
  log(await word("append", { Name: "A heading" }));
  log(await word("heading-of", { Name: "A heading", Where: "1" }));
  log(await word("list"));
  log(await word("append", { Name: "Last paragraph." }));
  // Track Changes first: after some 30 imports in one session (each undone, redone and undone) Word records an
  // import as no change at all, until the document is opened again (Word 16, seen in full runs only; open)
  for (const tracked of [true, false]) for (const [format, where] of FORMATS) {
    await insertFormat(format);
    const counted = (s) => (where === "omath" ? s.e.length : s.o.length);
    for (const [kind, button] of KINDS) {
      const write = async (place, caret, extra = () => true) => {
        if (tracked !== place.includes("Track Changes")) return;
        const name = `${format} ${kind} ${place}`;
        if (only && !only.test(name)) return;
        await undoableCase(snapshot, name, button, () => setLatex("\\frac{a}{b}"), caret, (s, b) => {
          const xml = texts(s.x) === texts(b.x);
          if (!xml) log(`${name}: XML before`, texts(b.x), "after", texts(s.x));
          return counted(s) === counted(b) + 1 && s.n.length === b.n.length + (kind === "numbered" ? 1 : 0) && s.h === b.h
            && xml && extra(s, b);
        });
        // each place as it was for the next case (a mark typed after an equation takes the equation's formatting in
        // Word)
        log(await word("undo"));
      };
      await write("in a list item", () => word("caret-end-of", { Name: "Item one" }));
      await write("in the last paragraph", () => word("caret-end-of", { Name: "Last paragraph." }));
      await write("before a table", () => word("caret-end-of", { Name: "Second paragraph." }));
      await write("before a heading", () => word("caret-end-of", { Name: "Before the heading." }));
      if (kind !== "numbered") await write("in a table cell", () => word("caret-cell"));
      else if (!tracked && (!only || only.test(`${format} numbered in a table cell`))) {
        // display equations in table cells are never numbered: the button says so and writes nothing
        log(await word("caret-cell"));
        const before = await snapshot();
        log(await press(button));
        const told = await waitFor("the message", async () => (await popupList()).find((p) => /表格/.test(p.text)), 20000);
        log(JSON.stringify(await popupList("确定")));
        await sleep(800);
        check((await snapshot()) === before, `${format} numbered in a table cell: refused (${told.text}), nothing written`);
      }
      if (tracked) {
        log(await word("track", { Where: "on" }));
        await write("with Track Changes on", () => word("caret-end-of", { Name: "Second paragraph." }), (s, b) => s.revs > b.revs);
        log(await word("track", { Where: "off" }));
      }
    }
  }
  log(await word("save"));
}

// Numbered equations copied and pasted, cut and pasted elsewhere, through the clipboard (the user's is kept in files
// and put back); update numbers puts every number in order, and a reference follows the equation it points at.
export async function paste() {
  const kept = path.join(work, "clipboard");
  log(await ps("clipboard.ps1", ["-Save", kept]));
  try {
    await insertFormat("Word 公式");
    log(await word("set-text", { Name: "Chapter one\nOne a.\nOne b.\nSee \nChapter two\nTwo a." }));
    log(await word("heading", { Index: 1, Where: "1" }));
    log(await word("heading", { Index: 5, Where: "1" }));
    const numbered = async (place, latex) => {
      log(await word("caret-end-of", { Name: place }));
      await openEditor("编号公式");
      await setLatex(latex);
      await finish(INSERT);
    };
    await numbered("One a.", "x=1");
    await numbered("One b.", "y=2");
    await numbered("Two a.", "z=3");
    sameJson(await numbers(), ["word:1.1", "word:1.2", "word:2.1"], "three numbered equations");
    log(await word("caret-end-of", { Name: "See " }));
    log(await press("插入引用"));
    await waitFor("the reference dialog", async () => (await popupList()).some((p) => p.title === "插入公式引用"));
    log(JSON.stringify(await popupList("插入")));
    await sleep(1500);
    const see = async () => (await state()).paragraphs.find((p) => p.startsWith("See")) ?? "";
    check((await see()).includes("(1.2)"), `a reference to (1.2): ${await see()}`);

    const update = async (what, expected) => {
      log(await press("更新编号"));
      await waitFor(what, async () => JSON.stringify(await numbers()) === JSON.stringify(expected), 20000)
        .catch(async (error) => { log("numbers:", JSON.stringify(await numbers()), JSON.stringify((await state()).paragraphs)); throw error; });
      check(true, `${what}: ${expected.join(" ")}`);
    };
    // a copy of (1.1) at the start of chapter two
    log(await word("copy-math", { Index: 1, Where: "copy" }));
    await sleep(400);
    log(await word("paste-before", { Name: "Two a." }));
    await sleep(1500);
    await update("the copy counts in chapter two", ["word:1.1", "word:1.2", "word:2.1", "word:2.2"]);
    check((await see()).includes("(1.2)"), `the reference still points at (1.2): ${await see()}`);
    // (a numbered equation's text holds the marks of its parts: \r)
    const texts = async () => (await state()).equations.map((e) => e.text.normalize("NFKC").replace(/[\r\s]/g, ""));
    check((await texts()).filter((t) => t.startsWith("x=1")).length === 2, `the copy is the same equation: ${(await texts()).join(" ")}`);

    // the referenced (1.2) cut and pasted into chapter two: the reference follows it
    log(await word("copy-math", { Index: 2, Where: "cut" }));
    await sleep(400);
    log(await word("paste-before", { Name: "Two a." }));
    await sleep(1500);
    await update("the moved equation counts in chapter two", ["word:1.1", "word:2.1", "word:2.2", "word:2.3"]);
    const order = (await texts()).map((t) => t[0]).join("");
    check(order === "xxyz", `the equations' order: ${order}`);
    await waitFor("the reference follows", async () => (await see()).includes("(2.2)"), 10000).catch(() => null);
    check((await see()).includes("(2.2)"), `the reference follows the moved equation to (2.2): ${await see()}`);

    // a MathType number copied before the reference: MathType's counter in the same chapters
    await insertFormat("MathType");
    await numbered("Two a.", "w");
    // (right after "Two a.", before z)
    sameJson(await numbers(), ["word:1.1", "word:2.1", "word:2.2", "mathtype:2.1", "word:2.3"], "a MathType number in chapter two");
    log(await word("copy-object", { Index: 1, Where: "copy" }));
    await sleep(400);
    log(await word("paste-before", { Name: "See " }));
    await sleep(1500);
    await update("the MathType copy counts in chapter one", ["word:1.1", "mathtype:1.1", "word:2.1", "word:2.2", "mathtype:2.1", "word:2.3"]);
    await insertFormat("Word 公式");
    log(await word("save"));
    log("final", JSON.stringify(await state()));
  } finally {
    log(await ps("clipboard.ps1", ["-Restore", kept]));
  }
}

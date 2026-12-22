// The equation number modes of e2e.mjs besides `numbering`: formats of the user's own, in MathType's notation, formulas
// beside the hidden chapter breaks, and the appendix.
import { copyFileSync, readFileSync } from "node:fs";
import path from "node:path";
import {
  WPS, root, work, doc, sleep, log, word, state, eqs, insertFormat, menu, press, pick, waitFor, page, check, same, openEditor, finish, reopen, keptView,
  INSERT, popupList, popups, list,
} from "./harness.mjs";

// MathType's document property for the format
const FORMAT = "MTEquationNumber2";
const ADVANCED = "MTCustomEquationNumber";
// the mark in the break the appendix begins with (product.toml names it)
const APPENDIX = /^appendix_mark\s*=\s*"([^"]+)"/m.exec(readFileSync(path.join(root, "product.toml"), "utf8"))[1];
const format = () => word("property", { Name: FORMAT });
const setFormat = (text) => word("property", { Name: FORMAT, Where: text, Times: 2 });
// each number as a reader sees it, in order ("word 【1-1】", "mathtype (1.1)")
const shown = async () => list(JSON.parse((await word("shown")) || "[]"));
// each chapter / section break: its label and what its fields do with the counters (the Word-equation series, whose name
// is the system's caption label, as "series")
const breakLines = async () => list(JSON.parse((await word("breaks")) || "[]")).map((line) => line.replace(/\| (?!MT|ADDIN)\S+/, "| series"));
const paragraph = async (start) => ((await state()).paragraphs.find((p) => p.startsWith(start)) ?? "").replace(/[\r\u0007]/g, "");
// the results of the reference fields in the paragraph (what MathType's GOTOBUTTON shows is not in its text)
const references = async (start) => list(JSON.parse(await word("ref-results", { Name: start })));
// each Word equation's formula, without its number
const contents = async () => (await eqs()).map((e) => e.text.split("#")[0].replace(/[\r\n]/g, ""));
const snapshot = async () => JSON.stringify([(await state()).paragraphs, await shown(), await breakLines()]);
const settle = (what, expected) => waitFor(what, async () => (await shown()).join() === expected.join(), 30000);

// A numbered equation at the end of the paragraph that starts with the text.
async function numbered(after, latex) {
  log(await word("caret-end-of", { Name: after }));
  check((await openEditor("编号公式")) === "", `the editor opens empty after ${after}`);
  await page.set(latex);
  await finish(INSERT);
}
// A reference at the end of that paragraph to the last numbered equation before it.
async function refer(at) {
  log(await word("caret-end-of", { Name: at }));
  log(await press("插入引用"));
  await waitFor("the reference dialog", async () => (await popupList()).some((p) => p.title === "插入公式引用"));
  log(JSON.stringify(await popupList("插入")));
  await sleep(1500);
}
async function convertAll(item, expected) {
  log(await menu("转换", item));
  await waitFor("confirmation", async () => (await popupList("确定")).length > 0);
  await settle(`${item}: the numbers`, expected);
  await sleep(800);
  if ((await popups()).length) throw new Error("a message box appeared");
}
async function undoRedo(name, before) {
  const after = await snapshot();
  log(await word("undo"));
  const undone = await snapshot();
  if (undone !== before) log(`${name}: before`, before, "undone", undone);
  check(undone === before, `${name}: one undo restores the document exactly`);
  log(await word("redo"));
  check((await snapshot()) === after, `${name}: redo restores it`);
}

const START = "Equation Chapter 1 Section 1 | MTEqn \\r | MTSec \\r 1 | MTChap \\r 1 | series \\r 0";
const NEXT = "Equation Chapter (Next) Section 1 | MTEqn \\r | MTSec \\r 1 | MTChap | series \\r 0";

// A document with a format of its own, as MathType's dialog leaves one: TexType's numbers follow it, Word equations and
// MathType objects, with full-width brackets, a word and a letter; references have the number's brackets and follow a
// format change, edits and conversions keep the format; MathType's own default format, by section alone, gets no breaks;
// the box for a format of the user's own.
export async function formats() {
  await insertFormat("Word 公式");
  log(await word("set-text", { Name: "Chapter one\nBody one.\nSee \nChapter two\nBody two.\nAlso " }));
  log(await word("heading", { Index: 1, Where: "1" }));
  log(await word("heading", { Index: 4, Where: "1" }));
  const own = "【附#CA-#E1】";
  log(await setFormat(own));
  await numbered("Body one.", "a=b");
  same(await shown(), ["word 【附A-1】"], "a Word equation in the document's own format");
  await insertFormat("MathType");
  await numbered("Body two.", "c=d");
  await insertFormat("Word 公式");
  await numbered("Body two.", "e=f");
  const numbers = ["word 【附A-1】", "word 【附B-1】", "mathtype 【附B-1】"];
  same(await shown(), numbers, "both kinds of equation, in two chapters");
  same(await format(), own, "the document keeps its format");
  same(await breakLines(), [START, NEXT], "the breaks of a format by chapter");

  await refer("See ");
  same(await paragraph("See "), "See 【附A-1】", "a reference to the Word equation has its number's brackets");
  await refer("Also ");
  same(await references("Also "), ["【附B-1】"], "a reference to the MathType number");

  let before = await snapshot();
  log(await menu("编号", "(1.1)"));
  await settle("format (1.1)", ["word (1.1)", "word (2.1)", "mathtype (2.1)"]);
  await sleep(1000);
  same(await paragraph("See "), "See (1.1)", "the reference to the Word equation has the new brackets");
  same(await references("Also "), ["(2.1)"], "and the one to the MathType number");
  same(await contents(), ["a=b", "e=f"], "the formulas are whole");
  same(await format(), "(#C1.#E1)", "MathType's property has the new format");
  await undoRedo("format change", before);
  log(await word("undo"));
  // (a document's properties are not in Word's undo list)
  log(await setFormat(own));

  log(await pick(1));
  check((await openEditor("编辑公式")) === "a=b", "the numbered equation opens without its number");
  await page.set("a=b+1");
  await finish(INSERT);
  same(await shown(), numbers, "the edited equation keeps its number");
  same(await contents(), ["a=b+1", "e=f"], "and has its new content, the other its own");
  same(await paragraph("See "), "See 【附A-1】", "and its reference");

  before = await snapshot();
  await convertAll("全部转为 MathType", ["mathtype 【附A-1】", "mathtype 【附B-1】", "mathtype 【附B-2】"]);
  same(await paragraph("See "), "See 【附A-1】", "a Word reference to a MathType number");
  same(await references("Also "), ["【附B-2】"], "a MathType reference after another number before it");
  await undoRedo("numbered equations to MathType", before);
  log(await menu("编号", "(1-1)"));
  await settle("format (1-1)", ["mathtype (1-1)", "mathtype (2-1)", "mathtype (2-2)"]);
  await sleep(1000);
  same(await paragraph("See "), "See (1-1)", "the Word reference to a MathType number has the new brackets");
  await convertAll("全部转为 Word 公式", ["word (1-1)", "word (2-1)", "word (2-2)"]);
  same([await paragraph("See "), await paragraph("Also ")], ["See (1-1)", "Also (2-2)"], "both references after the conversion");

  log(await word("save"));
  before = await snapshot();
  await reopen();
  same(await snapshot(), before, "the same after save and reopen");

  // MathType's default: by section alone. The user places the section breaks; only the document's start gets one
  log(await word("set-text", { Name: "One\nBody one.\nTwo\nBody two." }));
  log(await word("heading", { Index: 1, Where: "1" }));
  log(await word("heading", { Index: 3, Where: "1" }));
  log(await setFormat("(#S1.#E1)"));
  await numbered("Body one.", "a");
  await numbered("Body two.", "b");
  same(await shown(), ["word (1.1)", "word (1.2)"], "a format by section alone counts on over the headings");
  same(await breakLines(), [START], "with the break at the document's start only");
  same(await format(), "(#S1.#E1)", "and stays the document's format");

  // the user's own format, entered in the box; one that cannot be used says why
  log(await menu("编号", "自定义编号格式…"));
  const box = async (...how) => (await popupList(...how)).find((p) => p.title === "编号格式")?.text ?? "";
  await waitFor("the format box", box);
  const starts = await box();
  check(starts.includes("(#S1.#E1)") && starts.includes("(1.1)   (3.12)"), `the box starts with the document's format: ${starts}`);
  for (const [text, reason] of [["（#C1）", "还缺公式序号 #E。"], ["式#E1", "MathType 会把这个格式显示为 #E1。"], ["（#C1-#E1）", "（1-1）   （2-12）"]]) {
    const says = await box(undefined, text);
    check(says.includes(reason), `${text}: ${says}`);
  }
  log(JSON.stringify(await popupList("确定")));
  await settle("the user's own format", ["word （1-1）", "word （2-1）"]);
  same([await format(), await word("property", { Name: ADVANCED })], ["（#C1-#E1）", "1"], "MathType's properties have it, as an advanced format");
  log(await menu("编号", "(1.1)"));
  await settle("format (1.1)", ["word (1.1)", "word (2.1)"]);
  same(await word("property", { Name: ADVANCED }), "(none)", "a simple format is no advanced one");

  // several Word equations whose numbers change together: each formula stays as it is, whatever stands before the number
  log(await word("set-text", { Name: "One\nBody one." }));
  log(await word("heading", { Index: 1, Where: "1" }));
  for (const latex of ["\\sqrt{x}", "\\int_0^1\\frac{\\sqrt{x}}{y^2}dx", "\\begin{pmatrix}a&b\\\\c&d\\end{pmatrix}\\hat{x}"])
    await numbered("Body one.", latex);
  // (WPS: their text; the equations are written again there, the math font named in more places than before)
  const formulas = async () => JSON.stringify(WPS ? await contents() : (await state()).equations.map((e) => [e.xml.split("#")[0], e.size]));
  before = await formulas();
  const three = await snapshot();
  log(await menu("编号", "(1-1)"));
  await settle("three numbers at once", ["word (1-1)", "word (1-2)", "word (1-3)"]);
  await sleep(1000);
  check((await formulas()) === before, "the formulas and their sizes are as before");
  await undoRedo("three numbers at once", three);
  log(await word("save"));
}

// Formulas beside hidden chapter breaks, while hidden text is shown and while it is not: Word then counts a break and the
// paragraph after it as one. A MathType display equation right after a break is converted and leaves the break and no
// empty paragraph, a numbered equation at a heading's end goes right after its break, a break the user put on a heading
// is not doubled, nor is one that text typed under its heading has pushed down, and formulas at the end of a heading
// leave it a heading and are body text.
export async function breaks() {
  const texts = async () => (await state()).paragraphs.map((p) => (p ?? "").replace(/[\r\u0007\u0015]/g, "").normalize("NFKC"));
  for (const view of ["hidden", "shown"]) {
    const seen = (what) => `${what} (hidden text ${view})`;
    await insertFormat("Word 公式");
    log(await word("set-text", { Name: "Chapter one\nBody one.\nChapter two\nBody two.\nChapter three\nBody three.\nEnd" }));
    log(await word("hidden-text", { Where: view }));
    for (const heading of [1, 3, 5]) log(await word("heading", { Index: heading, Where: "1" }));
    log(await word("caret-end-of", { Name: "Chapter three" }));
    log(await menu("编号", "插入章分隔符"));
    await sleep(1500);
    await numbered("Body three.", "c");
    await numbered("Body one.", "a");
    same(await shown(), ["word (1.1)", "word (3.1)"], seen("the user's break on a heading is not doubled"));
    const three = await breakLines();
    same(three.length, 3, seen("one break for each chapter"));

    await insertFormat("MathType");
    log(await word("caret-end-of", { Name: "Body two." }));
    log(await word("caret-home"));
    check((await openEditor("行间公式")) === "", "a MathType display equation right after a break");
    await page.set("m");
    await finish(INSERT);
    await insertFormat("Word 公式");
    log(await menu("转换", "全部转为 Word 公式"));
    await waitFor("confirmation", async () => (await popupList("确定")).length > 0);
    await waitFor("the object converted", async () => ((await state()).objects ?? []).length === 0);
    await sleep(800);
    same(await breakLines(), three, seen("its conversion keeps the break"));
    const around = await texts();
    same(around.slice(around.indexOf("Body two.") - 1, around.indexOf("Body two.") + 1), ["m", "Body two."], seen("and there is no empty paragraph"));

    await numbered("Chapter two", "b");
    same(await shown(), ["word (1.1)", "word (2.1)", "word (3.1)"], seen("a numbered equation at the end of a heading with its break"));
    const order = await texts();
    same(order.slice(order.indexOf("m") - 1, order.indexOf("m")).map((p) => p.slice(0, 2)), ["b#"], seen("stands right after the heading"));

    // a paragraph typed under a heading pushes the heading's break down
    log(await word("caret-end-of", { Name: "Chapter two" }));
    log(await word("type-keep", { Name: "\nTyped under the heading." }));
    log(await press("更新编号"));
    await sleep(2500);
    same(await shown(), ["word (1.1)", "word (2.1)", "word (3.1)"], seen("a paragraph typed under a heading adds no chapter"));
    log(await word("caret-after-text", { Index: (await texts()).indexOf("Typed under the heading.") + 1, Name: "Typed under" }));
    check((await openEditor("编号公式")) === "", "a numbered equation in it, before the break");
    await page.set("t");
    await finish(INSERT);
    same(await shown(), ["word (1.1)", "word (2.1)", "word (2.2)", "word (3.1)"], seen("counts in the heading's chapter"));
    same((await breakLines()).length, 3, seen("the break is put back, not doubled"));

    log(await word("caret-end-of", { Name: "Chapter three" }));
    check((await openEditor("行间公式")) === "", "a display equation at the end of the heading with the user's break");
    await page.set("h");
    await finish(INSERT);
    log(await word("caret-end-of", { Name: "Chapter three" }));
    check((await openEditor("行内公式")) === "", "an inline equation in it");
    await page.set("i");
    await finish(INSERT);
    log(await word("hidden-text", { Where: "shown" }));
    same(list(JSON.parse(await word("levels"))).filter((l) => l.startsWith("1:")), ["1:Chapter one", "1:Chapter two", "1:Chapter thre"], seen("the headings are the three chapters"));
    log(await word("save"));
  }
  // as the user has it
  log(await word("hidden-text", { Where: (await keptView()).startsWith("hidden text 1") ? "shown" : "hidden" }));
}

// The appendix, begun at its heading: from there on Word equations and MathType numbers count from A in the appendix's
// format, which follows the main text's until the user chooses one; references, edits, conversions, a new equation and a
// new chapter there; an equation moved into it and one numbered with the other part's format put right by Update Numbers,
// a third format left alone; begun elsewhere instead, and cancelled.
export async function appendix() {
  const begin = "附录从这里开始", form = (item) => menu("编号", `附录编号格式 > ${item}`);
  const mark = async () => (await breakLines()).filter((line) => line.includes("ADDIN"));
  await insertFormat("Word 公式");
  log(await word("set-text", { Name: "Intro\nBody one.\nMethod\nBody two.\nProof\nBody proof.\nSee \nData\nBody data.\nEnd." }));
  for (const heading of [1, 3, 5, 8]) log(await word("heading", { Index: heading, Where: "1" }));
  log(await menu("编号", "(1.1)"));
  await sleep(1500);
  await numbered("Body one.", "a");
  await numbered("Body two.", "b");
  await insertFormat("MathType");
  await numbered("Body proof.", "m");
  await insertFormat("Word 公式");
  await numbered("Body proof.", "c");
  await refer("See ");
  await numbered("Body data.", "d");
  const plain = ["word (1.1)", "word (2.1)", "word (3.1)", "mathtype (3.1)", "word (4.1)"];
  same(await shown(), plain, "four chapters without an appendix");
  await refer("End.");
  same([await references("See "), await paragraph("End.")], [["(3.1)"], "End.(4.1)"], "references to the MathType number of the third and the Word equation of the fourth");

  let before = await snapshot();
  log(await word("caret-end-of", { Name: "Proof" }));
  log(await menu("编号", begin));
  const lettered = ["word (1.1)", "word (2.1)", "word (A.1)", "mathtype (A.1)", "word (B.1)"];
  await settle("the appendix", lettered);
  await sleep(800);
  const refs = async () => [...await references("See "), await paragraph("End.")];
  same(await refs(), ["(A.1)", "End.(B.1)"], "the references follow their numbers");
  same(await mark(), [`${START} | ADDIN ${APPENDIX}`], "the appendix's break has its mark, without a format of its own");
  await undoRedo("the appendix begun", before);
  log(await word("caret-end-of", { Name: "Proof" }));
  log(await menu("编号", begin));
  await waitFor("the message", async () => (await popupList("确定")).some((p) => p.text.includes("附录已经从这里开始")));

  // the format: the appendix's follows the main text's until it has its own
  log(await menu("编号", "(1-1)"));
  await settle("(1-1) and (A-1)", ["word (1-1)", "word (2-1)", "word (A-1)", "mathtype (A-1)", "word (B-1)"]);
  before = await snapshot();
  log(await form("(A1)"));
  const own = ["word (1-1)", "word (2-1)", "word (A1)", "mathtype (A1)", "word (B1)"];
  await settle("the appendix's own (A1)", own);
  await sleep(800);
  same([await refs(), await format()], [["(A1)", "End.(B1)"], "(#C1-#E1)"], "the references have it, MathType's property the main text's");
  await undoRedo("the appendix's format", before);
  log(await menu("编号", "(1.1)"));
  await settle("the main text's alone", ["word (1.1)", "word (2.1)", "word (A1)", "mathtype (A1)", "word (B1)"]);

  // a format of the user's own for the appendix; what a new equation and one edited there get
  log(await form("自定义…"));
  await waitFor("the appendix's format box", async () => (await popupList()).some((p) => p.title === "附录编号格式"));
  log(JSON.stringify(await popupList("确定", "【附#CA-#E1】")));
  await settle("the user's own for the appendix", ["word (1.1)", "word (2.1)", "word 【附A-1】", "mathtype 【附A-1】", "word 【附B-1】"]);
  await sleep(800);
  same(await mark(), [`${START} | ADDIN ${APPENDIX} 【附#CA-#E1】`], "the mark holds it");
  same(await refs(), ["【附A-1】", "End.【附B-1】"], "and the references have its brackets");
  await numbered("Body data.", "e");
  same(await shown(), ["word (1.1)", "word (2.1)", "word 【附A-1】", "mathtype 【附A-1】", "word 【附B-1】", "word 【附B-2】"], "a new equation in the appendix's second chapter");
  log(await pick(3));
  check((await openEditor("编辑公式")) === "c", "an equation of the appendix");
  await page.set("c+1");
  await finish(INSERT);
  same((await shown())[2], "word 【附A-1】", "keeps its number when edited");

  // (a copy as it is here, with both kinds of number in both parts: for a look at it, or for MathType's own commands)
  log(await word("save"));
  copyFileSync(doc, path.join(work, "both-kinds.docx"));

  // everything to MathType and back: each number in its part's format
  before = await snapshot();
  await convertAll("全部转为 MathType", ["mathtype (1.1)", "mathtype (2.1)", "mathtype 【附A-1】", "mathtype 【附A-2】", "mathtype 【附B-1】", "mathtype 【附B-2】"]);
  await undoRedo("the document to MathType", before);
  await convertAll("全部转为 Word 公式", ["word (1.1)", "word (2.1)", "word 【附A-1】", "word 【附A-2】", "word 【附B-1】", "word 【附B-2】"]);

  // an equation moved from the main text into the appendix: Update Numbers gives it the appendix's format
  log(await word("move-omath", { Index: 1, Name: "End." }));
  log(await press("更新编号"));
  await settle("the moved equation", ["word (2.1)", "word 【附A-1】", "word 【附A-2】", "word 【附B-1】", "word 【附B-2】", "word 【附B-3】"]);

  // numbers in neither part's format (here the main text's before MathType's dialog changed the property) stay
  const moved = await shown();
  log(await setFormat("[#C1.#E1]"));
  log(await press("更新编号"));
  await sleep(2500);
  same(await shown(), moved, "numbers in a third format stay");
  log(await setFormat("(#C1.#E1)"));

  // a third chapter of the appendix, then the appendix begun at its second instead, and cancelled
  log(await word("append", { Name: "More" }));
  log(await word("heading-of", { Name: "More", Where: "1" }));
  log(await word("append", { Name: "Body more." }));
  await numbered("Body more.", "f");
  same((await shown()).at(-1), "word 【附C-1】", "the appendix's third chapter");
  log(await word("save"));
  before = await snapshot();
  await reopen();
  same(await snapshot(), before, "the same after save and reopen");
  log(await word("caret-end-of", { Name: "Data" }));
  log(await menu("编号", begin));
  await settle("the appendix begins later", ["word (2.1)", "word (3.1)", "word (3.2)", "word 【附A-1】", "word 【附A-2】", "word 【附A-3】", "word 【附B-1】"]);
  same((await mark()).length, 1, "with one mark");
  before = await snapshot();
  log(await menu("编号", "取消附录"));
  await settle("no appendix", ["word (2.1)", "word (3.1)", "word (3.2)", "word (4.1)", "word (4.2)", "word (4.3)", "word (5.1)"]);
  same(await mark(), [], "and no mark");
  await undoRedo("the appendix cancelled", before);

  // in a text box: the appendix begins in the document's text alone
  log(await word("caret-box"));
  log(await menu("编号", begin));
  await waitFor("the message", async () => (await popupList("确定")).some((p) => p.text.includes("光标放到正文里")));
  same(await mark(), [], "a caret in a text box begins no appendix");
  log(await word("save"));
}

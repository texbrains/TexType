// The equation number modes of e2e.mjs besides `numbering`: formats of the user's own, in MathType's notation.
import {
  sleep, log, word, state, insertFormat, menu, press, pick, waitFor, page, check, same, openEditor, finish, reopen,
  INSERT, popupList, popups, list,
} from "./harness.mjs";

// MathType's document property for the format
const FORMAT = "MTEquationNumber2";
const ADVANCED = "MTCustomEquationNumber";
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
  log(await word("save"));
}

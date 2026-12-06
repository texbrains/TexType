// Row sessions recorded from today's editor (the TypeScript editor page, built: npm run build:ui) in a headless browser,
// for the Rust rows' replay (core/editing, tests/rows_replay.rs): Enter splitting rows, Backspace joining and removing
// them, Up and Down between rows, Select All, undo and redo across rows. After every key every row's LaTeX and
// selection, the active row, its caret level and input mode are stored. Node built-in modules only.
//   node tools/editing-record/rows.mjs --browser <chrome or msedge>  ->  testing/corpus/editing/rows.jsonl
// Only for the move of the editor to Rust; removed with the TypeScript editor.
import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { close, evaluate, openFormula, press, root, ROWS } from "./page.mjs";

/** A small seeded generator (mulberry32), so the random sessions are the same every run. */
function generator(seed) {
  let a = seed >>> 0;
  return () => {
    a = (a + 0x6d2b79f5) >>> 0;
    let t = a;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

const type = (text) => [...text];
const undo = "Ctrl+z";
const redo = "Ctrl+y";
const all = "Ctrl+a";

const SCRIPTED = [
  ["split in the middle", "a+b", ["ArrowLeft", "Enter", ...type("x")]],
  ["enter at the end", "x", ["Enter", ...type("y"), "Enter", ...type("z")]],
  ["enter inside a structure", "\\frac{a}{b}", ["ArrowLeft", "ArrowLeft", "Enter", ...type("c")]],
  ["enter on a selection", "a+b+c", ["Shift+ArrowLeft", "Shift+ArrowLeft", "Enter"]],
  ["enter at the start", "ab", ["Home", "Home", "Enter", ...type("c")]],
  ["backspace joins", "ab", ["ArrowLeft", "Enter", "Backspace", ...type("c")]],
  ["backspace joins a command and a letter", "\\alpha b", ["ArrowLeft", "Enter", "Backspace"]],
  ["backspace removes an empty row", "x", ["Enter", "Backspace", ...type("y")]],
  ["backspace in the first empty row", "", ["Enter", ...type("a"), "ArrowUp", "Backspace", ...type("b")]],
  ["delete at a row's end", "ab", ["ArrowLeft", "Enter", "ArrowUp", "End", "Delete"]],
  ["up and down", "ab", ["Enter", ...type("c"), "ArrowUp", "ArrowDown", "ArrowDown", ...type("d"), "ArrowUp", ...type("e")]],
  ["up from a structure", "\\frac{a}{b}", ["Enter", ...type("x"), "ArrowUp", ...type("y")]],
  ["down into a longer row", "a", ["Enter", ...type("bcd"), "ArrowUp", "End", "ArrowDown", ...type("e")]],
  ["undo and redo across rows", "", [...type("ab"), "Enter", ...type("c"), undo, undo, undo, redo, redo, ...type("d")]],
  ["undo a join", "ab", ["ArrowLeft", "Enter", "Backspace", undo, ...type("x")]],
  ["select all and type", "a", ["Enter", ...type("b"), all, ...type("y")]],
  ["select all and delete", "a", ["Enter", ...type("b"), "Enter", ...type("c"), all, "Backspace", ...type("d")]],
  ["select all then left", "ab", ["Enter", ...type("c"), all, "ArrowLeft", ...type("x")]],
  ["select all then right", "ab", ["Enter", ...type("c"), all, "ArrowRight", ...type("x")]],
  ["select all then escape", "ab", ["Enter", ...type("c"), all, "Escape", ...type("x")]],
  ["select all then undo", "a", ["Enter", ...type("b"), all, "Backspace", undo, ...type("x")]],
  ["select all in one row", "a+b", [all, ...type("c")]],
  ["select all and enter", "a", ["Enter", ...type("b"), all, "Enter", ...type("c")]],
  ["a command and enter", "", [...type("\\alp"), "Enter", ...type("x"), "Enter", ...type("y")]],
  ["up while candidates show", "a", ["Enter", ...type("\\al"), "ArrowUp", "ArrowDown", "Enter"]],
  ["shift enter breaks inside the formula", "a=b", ["Shift+Enter", ...type("c")]],
  ["cases enter", "\\begin{cases}x&a\\end{cases}", ["ArrowLeft", "Enter", ...type("y")]],
  ["typing after a split", "x^2+y", ["ArrowLeft", "ArrowLeft", "Enter", ...type("^3")]],
];

const ALPHABET = [..."abx12+=(^_/", "\\", " ", "Enter", "Enter", "Backspace", "Backspace", "Delete", "ArrowUp", "ArrowDown", "ArrowLeft", "ArrowRight", "Home", "End", "Shift+ArrowLeft", undo, redo, all];

function sessions(corpus) {
  const out = SCRIPTED.map(([name, latex, keys]) => ({ name, latex, keys }));
  const random = generator(20261206);
  const formulas = [...new Set(corpus)].filter((s) => s.length < 40);
  for (let i = 0; i < 150; i++) {
    const latex = formulas[Math.floor(random() * formulas.length)];
    const keys = Array.from({ length: 12 }, () => ALPHABET[Math.floor(random() * ALPHABET.length)]);
    out.push({ name: `random ${i}`, latex, keys });
  }
  return out;
}

const corpus = readFileSync(join(root, "testing/corpus/tex-layout/svg-extra-cm.jsonl"), "utf8")
  .split("\n")
  .filter(Boolean)
  .map((line) => JSON.parse(line).source)
  .filter(Boolean);
const out = [];
for (const session of sessions(corpus)) {
  await openFormula(session.latex);
  const steps = [await evaluate(ROWS)];
  if (!steps[0]) continue;
  for (const key of session.keys) {
    await press(key);
    steps.push(await evaluate(ROWS));
  }
  out.push(JSON.stringify({ name: session.name, latex: session.latex, keys: session.keys, steps }));
}
writeFileSync(join(root, "testing/corpus/editing/rows.jsonl"), out.join("\n") + "\n");
console.log(`${out.length} sessions recorded`);
close();

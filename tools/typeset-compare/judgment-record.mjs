// The input judgment of the TypeScript editor (ui/kernel/src/typing/judgment.ts) recorded for the Rust port's check
// (core/editing, tests/judgment.rs): every formula of the picture corpus and generated typed words, each judged with
// the option sets the editor uses (typed, deferred, reverted, stored), and the escape of the letters at the caret.
// Run from the repository root with Node 22 or later:
//   node --experimental-strip-types tools/typeset-compare/judgment-record.mjs  ->  testing/corpus/editing/judgment.jsonl
// Only for the move of the editor to Rust; removed with the TypeScript editor.
import { readdirSync, readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath, pathToFileURL } from "node:url";

const root = fileURLToPath(new URL("../../", import.meta.url));
const { applyInputJudgment, escapeWordAtEnd } = await import(pathToFileURL(`${root}ui/kernel/src/typing/judgment.ts`).href);

const sources = new Set();
const casesDir = `${root}testing/corpus/tex-layout/cases`;
for (const dir of readdirSync(casesDir)) {
  for (const file of readdirSync(`${casesDir}/${dir}`)) {
    if (file.endsWith(".json")) sources.add(JSON.parse(readFileSync(`${casesDir}/${dir}/${file}`, "utf8")).source);
  }
}

// typed words and their surroundings, from a fixed seed
let seed = 20261205;
const random = () => ((seed = (seed * 1103515245 + 12345) % 2147483648) / 2147483648);
const pick = (list) => list[Math.floor(random() * list.length)];
const words = [
  "sin", "cos", "x", "theta", "alpha", "lim", "log", "nlogn", "asin", "sinxcosx", "sintheta", "pir", "intx", "km",
  "kg", "cm", "m", "s", "h", "min", "deg", "dx", "dt", "dtheta", "dd", "e", "i", "ii", "ee", "pH", "max", "infty",
  "frac", "sqrt", "in", "spin", "point", "lg", "Re", "tr", "argmin", "kmax", "mol", "Hz", "eV", "d", "y", "t", "r",
];
const joins = ["", " ", "+", "-", "=", "/", "\\,", "\\cdot ", "^{2}", "_{max}", "(", ")", "^{x}", "^{i\\pi}", "~", "3", "2.5"];
for (let n = 0; n < 1500; n += 1) {
  let s = "";
  const parts = 1 + Math.floor(random() * 4);
  for (let p = 0; p < parts; p += 1) s += pick(joins) + pick(words);
  if (random() < 0.3) s = `\\frac{${s}}{${pick(["dx", "dt", "d x", "dt^2", "\\mathrm{d}x", "x"])}}`;
  if (random() < 0.2) s = `\\int ${s}\\,${pick(["dx", "dy\\,dx", "d\\theta", "x"])}`;
  if (random() < 0.15) s = `e^{${s}}`;
  if (random() < 0.1) s = `x_{${s}}`;
  sources.add(s);
}

const optionSets = [
  { upright: true, escapes: false, typed: true, deferLetterRuns: false },
  { upright: true, escapes: false, typed: true, deferLetterRuns: true },
  { upright: true, escapes: false, typed: true, deferLetterRuns: false, revert: true },
  { upright: true, escapes: false, typed: false },
  { upright: true, escapes: true, typed: true },
  { upright: false, escapes: true, typed: true },
];

const lines = [];
for (const source of sources) {
  const results = optionSets.map((options) => applyInputJudgment(source, options));
  const letters = /[A-Za-z]+$/.exec(source)?.[0] ?? "";
  const escape = letters ? escapeWordAtEnd(letters, /\d\s?[A-Za-z]+$/.test(source)) : null;
  lines.push(JSON.stringify({ source, results, letters, escape }));
}
writeFileSync(`${root}testing/corpus/editing/judgment.jsonl`, lines.join("\n") + "\n");
console.log(`${lines.length} formulas`);

// Copies and pastes recorded from today's editor (the TypeScript editor page, built: npm run build:ui) in a headless
// browser, for the Rust rows' check (core/editing, tests/clipboard.rs): corpus formulas copied whole and in part, rows
// copied after Select All, and LaTeX pasted as text. A copy stores what the editor put on the clipboard (text,
// application/x-latex, the rows' type); a paste the rows after it. Node built-in modules only.
//   node tools/editing-record/clipboard.mjs --browser <chrome or msedge>  ->  testing/corpus/editing/clipboard.jsonl
// Only for the move of the editor to Rust; removed with the TypeScript editor.
import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { close, evaluate, openFormula, press, root, ROWS, settle } from "./page.mjs";

/** A clipboard event dispatched where the editor's keys go (the focused formula's keyboard sink). */
const dispatch = (type, data) => `(() => {
  const el = document.activeElement?.closest?.("math-field") ?? document.querySelector("[data-active=true] math-field") ?? document.querySelector("math-field");
  const sink = el.shadowRoot?.querySelector('[part="keyboard-sink"]') ?? el;
  const dt = new DataTransfer();
  for (const [k, v] of Object.entries(${JSON.stringify(data ?? {})})) dt.setData(k, v);
  sink.dispatchEvent(new ClipboardEvent(${JSON.stringify(type)}, { clipboardData: dt, bubbles: true, cancelable: true, composed: true }));
  return { text: dt.getData("text/plain"), latex: dt.getData("application/x-latex"), rows: dt.getData("application/x-kernel-multiline-latex") };
})()`;

const copy = async () => {
  const got = await evaluate(dispatch("copy"));
  await settle();
  return got;
};

const corpus = [
  ...new Set(
    readFileSync(join(root, "testing/corpus/tex-layout/svg-extra-cm.jsonl"), "utf8")
      .split("\n")
      .filter(Boolean)
      .map((line) => JSON.parse(line).source)
      .filter((s) => s && s.length < 60),
  ),
].slice(0, 400);

const out = [];
for (const latex of corpus) {
  // the whole formula (nothing selected), then its last two items
  await openFormula(latex);
  const start = await evaluate(ROWS);
  if (!start) continue;
  out.push(JSON.stringify({ kind: "copy", latex, start, keys: [], state: start, copied: await copy() }));
  const keys = ["Shift+ArrowLeft", "Shift+ArrowLeft"];
  for (const key of keys) await press(key);
  out.push(JSON.stringify({ kind: "copy", latex, start, keys, state: await evaluate(ROWS), copied: await copy() }));
}
// rows: a formula split in two, all selected, copied
for (const latex of corpus.slice(0, 120)) {
  await openFormula(latex);
  const start = await evaluate(ROWS);
  if (!start) continue;
  const keys = ["Enter", ..."x+1", "Ctrl+a"];
  for (const key of keys) await press(key);
  out.push(JSON.stringify({ kind: "copy", latex, start, keys, state: await evaluate(ROWS), copied: await copy() }));
}
// LaTeX pasted as text at the end of a formula
const pastes = ["$x^2$", "\\[\\frac{a}{b}\\]", "\\(a+b\\)", "a\\cong b", "x \\sim y", "\\begin{equation}E=mc^2\\end{equation}", "\\alpha b", "且x>0", ...corpus.slice(0, 60)];
for (const text of pastes) {
  await openFormula("y=");
  const start = await evaluate(ROWS);
  await evaluate(dispatch("paste", { "text/plain": text }));
  await settle();
  out.push(JSON.stringify({ kind: "paste", latex: "y=", start, text, state: await evaluate(ROWS) }));
}
writeFileSync(join(root, "testing/corpus/editing/clipboard.jsonl"), out.join("\n") + "\n");
console.log(`${out.length} copies and pastes recorded`);
close();

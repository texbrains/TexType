// Today's Word path, frozen as the reference for LaTeX -> MathML in Rust (docs/MATHML.md, step M0): every corpus
// formula through the kernel's latexToMathMl (MathJax), written to target/mathml-truth/mathjax.jsonl as
// { source, latex, display, mathml } or { source, latex, display, error }. The OMML and the MathType equation data
// made from it are stored by core/convert/tests/mathml.rs (MATHML_TRUTH_STORE=1) as testing/corpus/mathml/word.jsonl.
// Run from the repository root: node tools/mathml-truth/mathjax.mjs [forward-latex.jsonl]
// The forward rows (LaTeX of the C# converter corpus) come from word.jsonl itself once stored, or from the file given.
// Only until the MathJax path is removed (step M5).
import { execFileSync } from "node:child_process";
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { gunzipSync } from "node:zlib";

execFileSync(process.execPath, ["ui/kernel/test/kernel-node.mjs"], { stdio: "inherit" });
const { kernelNodeUrl } = await import("../../ui/kernel/test/kernel-node.mjs");
const quiet = console.warn;
console.warn = () => {};
const kernel = await import(kernelNodeUrl);
console.warn = quiet;

const lines = (path) => {
  const raw = readFileSync(path);
  const text = (path.endsWith(".gz") ? gunzipSync(raw) : raw).toString("utf8");
  return text.split("\n").filter((l) => l.trim()).map((l) => JSON.parse(l));
};

// the formulas, unique by (LaTeX, display), in the order of the sources; a row's source is its first origin
const rows = new Map();
const add = (latex, display, source) => {
  if (typeof latex !== "string" || !latex.trim()) return;
  const key = (display ? "D" : "I") + latex;
  if (!rows.has(key)) rows.set(key, { source, latex, display });
};
const stored = "testing/corpus/mathml/word.jsonl";
const forward = process.argv[2]
  ? lines(process.argv[2]).map((r) => ({ ...r, source: "forward:" + r.source }))
  : existsSync(stored)
    ? lines(stored).filter((r) => r.source.startsWith("forward:"))
    : [];
if (!forward.length) throw new Error("no forward rows: give the forward corpus's LaTeX rows as the argument");
for (const r of forward) add(r.latex, r.display, r.source.replace(/@(inline|display)$/, ""));
for (const r of lines("testing/corpus/omml/latex-to-mathml.jsonl")) add(r.latex, r.display, "l2m:" + r.source);
for (const r of lines("testing/corpus/mathtype/import.jsonl")) add(r.latex, r.display, "import:" + r.source);
for (const r of lines("testing/corpus/tex-layout/mathml-cm.jsonl")) {
  const c = JSON.parse(readFileSync(`testing/corpus/tex-layout/cases/${r.file}`, "utf8"));
  add(c.source, c.style === "display", "case:" + r.file);
}
lines("testing/corpus/tex-layout/svg-extra-cm.jsonl").forEach((r, i) => add(r.source, r.style === "display", `extra:${i}`));

// unique sources: the same origin in both displays gets the display as a suffix
const seen = new Map();
for (const r of rows.values()) seen.set(r.source, (seen.get(r.source) ?? 0) + 1);
const out = [];
for (const r of rows.values()) {
  const source = seen.get(r.source) > 1 ? `${r.source}@${r.display ? "display" : "inline"}` : r.source;
  const row = { source, latex: r.latex, display: r.display };
  try {
    row.mathml = kernel.latexToMathMl(r.latex, r.display);
  } catch (e) {
    row.error = String(e?.message ?? e);
  }
  out.push(row);
}

// it must still be today's path: the stored MathML of the two oracles, exactly
const byKey = new Map(out.map((r) => [(r.display ? "D" : "I") + r.latex, r]));
for (const [file, name] of [["testing/corpus/omml/latex-to-mathml.jsonl", "latex-to-mathml"], ["testing/corpus/mathtype/import.jsonl", "import"]]) {
  const oracle = lines(file);
  const same = oracle.filter((o) => byKey.get((o.display ? "D" : "I") + o.latex)?.mathml === o.mathml).length;
  console.log(`${name}: ${same} of ${oracle.length} same MathML`);
  if (same !== oracle.length) process.exitCode = 1;
}
mkdirSync("target/mathml-truth", { recursive: true });
writeFileSync("target/mathml-truth/mathjax.jsonl", out.map((r) => JSON.stringify(r)).join("\n") + "\n");
console.log(`formulas ${out.length}, MathML ${out.filter((r) => r.mathml).length}, refused ${out.filter((r) => r.error).length}`);

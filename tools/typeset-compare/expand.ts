// The TypeScript compatibility-macro expansion of many LaTeX sources, for the Rust port's comparison (core/typeset,
// tests/expand.rs). Each line: { source, out, bare }, where out is the layout path's call (the kernel's package
// commands kept) and bare is the same function with nothing kept.
// Run from the repository root: node tools/typeset-compare/expand.ts  ->  target/typeset-compare/expand.jsonl
// (also target/typeset-compare/expand-package-commands.json, the package command names).
// Only for the move of the engine to Rust; removed with the TypeScript engine.
import { mkdirSync, readFileSync, readdirSync, statSync, writeFileSync } from "node:fs";
import { resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { build } from "esbuild";
import {
  KERNEL_MATHLIVE_COMPATIBILITY_MACROS,
  expandKernelMathLiveCompatibilityMacros,
} from "../../ui/kernel/src/latex/kernel-macros.ts";

const out = "target/typeset-compare";
mkdirSync(out, { recursive: true });

// kernel-packages.ts imports without file extensions, so Node cannot load it as it is: bundle it first.
const bundled = await build({
  entryPoints: ["ui/kernel/src/kernel/latex-commands/kernel-packages.ts"],
  bundle: true,
  platform: "node",
  format: "esm",
  write: false,
  logLevel: "warning",
  tsconfigRaw: { compilerOptions: { useDefineForClassFields: false } },
});
writeFileSync(`${out}/kernel-packages.mjs`, bundled.outputFiles[0].text);
const { KERNEL_PACKAGE_COMMANDS } = (await import(pathToFileURL(resolve(`${out}/kernel-packages.mjs`)).href)) as {
  KERNEL_PACKAGE_COMMANDS: readonly string[];
};

const sources: string[] = [];
const seen = new Set<string>();
const add = (source: unknown) => {
  if (typeof source !== "string" || seen.has(source)) return;
  seen.add(source);
  sources.push(source);
};

// every case file's source
const caseFiles = (dir: string): string[] =>
  readdirSync(dir)
    .sort()
    .flatMap((name) => {
      const path = `${dir}/${name}`;
      return statSync(path).isDirectory() ? caseFiles(path) : name.endsWith(".json") ? [path] : [];
    });
const caseSource = (path: string) => JSON.parse(readFileSync(path, "utf8")).source;
for (const root of ["testing/corpus/tex-layout/cases", "testing/corpus/tex-layout/profiles/ntx/cases"]) {
  for (const path of caseFiles(root)) add(caseSource(path));
}

// the drawing corpora: their sources, or the case file they name
const jsonl = (path: string) =>
  readFileSync(path, "utf8")
    .split("\n")
    .filter((line) => line.trim())
    .map((line) => JSON.parse(line));
for (const [file, root] of [
  ["svg-cm", "testing/corpus/tex-layout/cases"],
  ["svg-ntx", "testing/corpus/tex-layout/profiles/ntx/cases"],
  ["svg-mhchem", ""],
]) {
  for (const row of jsonl(`testing/corpus/tex-layout/${file}.jsonl`)) {
    if (typeof row.source === "string") add(row.source);
    else if (typeof row.file === "string" && root) add(caseSource(`${root}/${row.file}`));
  }
}

// every compatibility macro and package command in its usual and broken forms
const names = [...new Set([...Object.keys(KERNEL_MATHLIVE_COMPATIBILITY_MACROS), ...KERNEL_PACKAGE_COMMANDS])];
for (const name of names) {
  for (const form of [
    `\\${name}`,
    `\\${name} x`,
    `\\${name}x`,
    `\\${name}{a}`,
    `\\${name}{a}{b}`,
    `\\${name}{a}{b}{c}d`,
    `\\${name} {a} {b} {c}`,
    `\\${name}abc`,
    `\\${name} a b c`,
    `\\${name}\\alpha\\beta\\gamma`,
    `\\${name}{x^{2}}{\\frac{1}{2}}{y}`,
    `\\${name}{a`,
    `\\${name}{}{}{}`,
    `\\${name}[n]{a}{b}`,
    `\\${name}*{a}{b}`,
    `\\${name}(a)`,
    `\\${name}{\\${name}{a}{b}{c}}{d}{e}`,
    `x\\${name}`,
    `\\\\${name}{a}`,
    `% \\${name}{a}\n\\${name}{b}{c}{d}`,
    `\\${name}{中文}{文字}{测试}`,
  ]) {
    add(form);
  }
}

// hand-made cases for each family and the scanner's corners
const hand = [
  "",
  " ",
  "x",
  "\\",
  "\\\\",
  "\\\\\\",
  "{",
  "}",
  "{{}",
  "\\{",
  "\\}",
  "%",
  "% only a comment",
  "a % comment \\vb{x}\n\\vb{y}",
  "a \\% \\vb{x}",
  "a \\\\% \\vb{x}\n\\vb{y}",
  "a % \\vb{x}",
  "\\vb\n{x}",
  "\\vb\t{x}",
  "\\vb\u00a0{x}",
  "\\vb\u3000{x}",
  "\\vb\ufeff{x}",
  "\\vb\u0085{x}",
  "\\vb\u2028{x}",
  "\\vb\\\n",
  "\\vb\\\r",
  "\\vb\\\u2028x",
  "\\vb\\ x",
  "\\vb\\,x",
  "\\vb\\{x\\}",
  "\\vb{\\{}",
  "\\vb{\\}}",
  "\\vb{a\\\\}b}",
  "\\vb{a{b}c}",
  "\\vb{a{b{c{d}}}e}",
  "\\vb{",
  "\\vb}",
  "\\vb{}}",
  "\\vb@x",
  "\\vb@{x}",
  "\\vbx",
  "\\vb 1",
  "\\vb12",
  "\\vb^2",
  "\\vb_x",
  "\\vb~",
  "\\vb&",
  "\\vb𝑥",
  "\\vb{𝑥}",
  "\\vb{中}",
  "\\vb中文",
  "中文 \\abs{x} 文字",
  "\\text{中文} \\qq{如果} x",
  "\\abs{\\abs{\\abs{x}}}",
  "\\norm{\\vb{v}}",
  "\\comm{A}{B}",
  "\\comm AB",
  "\\comm{A}",
  "\\acomm{A}{B}",
  "\\pb{f}{g}",
  "\\dv{f}{x}",
  "\\dv fx",
  "\\dv[2]{f}{x}",
  "\\pdv{f}{x}",
  "\\pdv{f}{x}{y}",
  "\\dd{x}",
  "\\dd x",
  "\\dd",
  "\\bra{\\psi}",
  "\\ket{\\psi}",
  "\\bra{\\phi}\\ket{\\psi}",
  "\\braket{\\phi}{\\psi}",
  "\\braket{\\phi|\\psi}",
  "\\braket{\\phi}",
  "\\braket{a}{b}c",
  "\\braket{a}c",
  "\\braket{a} {b}",
  "\\braket{a}\n{b}",
  "\\braket a b",
  "\\braket\\alpha\\beta",
  "\\braket\\alpha{\\beta}",
  "\\braket{\\braket{a}{b}}{c}",
  "\\braket{\\braket{a|b}}",
  "\\braket{a|b|c}",
  "\\braket{a{|}b}",
  "\\braket{a\\|b}",
  "\\braket{a||b}",
  "\\braket{",
  "\\braket{a",
  "\\braket{a}{b",
  "\\braket",
  "\\braket ",
  "\\braketx{a}",
  "\\braket@{a}",
  "\\braket1",
  "\\braket{x}1",
  "\\braket{x}{y}z",
  "\\braket{x}{y}Z",
  "\\braket{x}{y}@",
  "\\\\braket{a}{b}",
  "x\\braket{a}{b}\\braket{c}{d}",
  "\\Braket{a}",
  "\\expval{A}",
  "\\expval{A}{\\psi}",
  "\\mel{n}{H}{m}",
  "\\mel{n}{H}",
  "\\ketbra{a}{b}",
  "\\outerproduct{a}{b}",
  "\\expectationvalue{A}{\\psi}",
  "\\vev{A}",
  "\\matrixel{a}{b}{c}",
  "\\flatfrac{a}{b}",
  "\\nicefrac{1}{2}",
  "\\nicefrac12",
  "\\vb{x}\\va{y}\\vu{z}",
  "\\vectorbold{x}\\vectorarrow{y}\\vectorunit{z}",
  "\\grad\\cdot\\curl\\laplacian",
  "\\divergence\\vb{E}",
  "\\cross\\cp\\vdot\\dotproduct\\crossproduct\\vnabla\\gradient",
  "\\trace\\Trace\\rank\\erf\\Residue\\tr\\Tr\\Res",
  "\\pv\\PV\\principalvalue\\imaginary",
  "\\arccot x \\asin x \\acos x \\atan x \\sech x \\csch x",
  "\\qif \\qthen \\qelse \\qotherwise \\qunless \\qgiven \\qusing \\qassume",
  "\\qsince \\qlet \\qfor \\qall \\qeven \\qodd \\qinteger \\qand \\qor \\qas \\qin \\qcc",
  "\\qcomma \\qc \\qq{text} \\qqtext{text}",
  "\\qq{\\vb{x}}",
  "\\differential x \\variation f \\var f",
  "\\derivative{f}{x} \\partialderivative{f}{x} \\pderivative{f}{x}",
  "\\functionalderivative{F}{f} \\fderivative{F}{f} \\fdv{F}{f}",
  "\\innerproduct{a}{b} \\ip{a}{b}",
  "\\dyad{a}{b} \\op{a}{b}",
  "\\quantity{x} \\pqty{x} \\bqty{x} \\Bqty{x} \\vqty{x}",
  "\\pmqty{a & b \\\\ c & d}",
  "\\Pmqty{a & b \\\\ c & d}",
  "\\bmqty{a & b \\\\ c & d}",
  "\\vmqty{a & b \\\\ c & d}",
  "\\mqty{a & b \\\\ c & d}",
  "\\mqty(a & b \\\\ c & d)",
  "\\mqty[a & b]",
  "\\matrixquantity{a} \\matrixdeterminant{a} \\mdet{a}",
  "\\spmqty{a} \\sPmqty{a} \\sbmqty{a} \\svmqty{a}",
  "\\smallmatrixquantity{a} \\smqty{a} \\smallmatrixdeterminant{a} \\smdet{a}",
  "\\absolutevalue{x} \\order{x^2} \\evaluated{f}_0^1 \\eval{f}_a^b",
  "\\poissonbracket{f}{g} \\commutator{A}{B} \\anticommutator{A}{B} \\acommutator{A}{B} \\anticomm{A}{B}",
  "\\varE \\ordersymbol \\divisionsymbol",
  "\\varparallel \\parallelslant \\sslash",
  "a\\varparallel b",
  "\\dots \\dotsc \\dotso \\dotsb \\dotsm \\dotsi",
  "1,\\dots,n",
  "\\qed \\qedsymbol \\diagdown",
  "A\\thinspace B\\negthinspace C\\medspace D\\negmedspace E\\thickspace F\\negthickspace G",
  "a \\pod{m}",
  "a \\pmod{m}",
  "\\sum_{\\substack{i<n\\\\j<m}} a_{ij}",
  "\\prescript{14}{6}{C}",
  "\\prescript{a}{b}",
  "\\sideset{_a^b}{_c^d}\\sum",
  "\\sideset{}{'}\\sum_{n<k} a_n",
  "\\symup{x}\\symit{x}\\symbf{x}\\symbfup{x}\\symbfit{x}",
  "\\simbfit{x}",
  "\\symbb{R}\\symcal{L}\\symbfcal{L}\\symscr{F}\\symbfscr{F}",
  "\\symfrak{g}\\symbffrak{g}\\symsfup{A}\\symsfit{A}\\symbfsfup{A}\\symbfsfit{A}\\symtt{x}",
  "\\boldmath{x}\\bold{x}\\pmb{x}",
  "\\bf{x}\\bfseries{x}\\it{x}\\rm{x}\\sf{x}\\tt{x}",
  "{\\bf x}",
  "{\\rm d}x",
  "\\cal{L}\\Bbb{R}\\frak{g}",
  "\\cal L",
  "\\bm{x}",
  "\\bm x",
  "\\boldsymbol{x}",
  "\\mathbbm{1}",
  "\\num{12345} \\qty{1}{\\metre} \\SI{1}{m} \\unit{m} \\si{m}",
  "\\ang{30} \\numlist{1;2} \\numrange{1}{2} \\qtyrange{1}{2}{m}",
  "\\set{x | x>0} \\Set{x} \\Braket{a|b}",
  "\\sin\\cos\\tan\\log\\ln",
  "\\sin(x) \\cos[x] \\log{x}",
  "\\frac{\\abs{x}}{\\norm{y}}",
  "\\left( \\vb{x} \\right)",
  "\\begin{pmatrix} \\vb{a} & \\abs{b} \\end{pmatrix}",
  "\\begin{aligned} \\dv{f}{x} &= 0 \\\\ \\pdv{g}{y} &= 1 \\end{aligned}",
  "\\begin{cases} \\abs{x} & x>0 \\\\ 0 & \\text{else} \\end{cases}",
  "\\oiint \\oiiint \\varointclockwise \\ointctrclockwise",
  "\\iint \\iiint \\iiiint \\idotsint",
  "\\tensor{T}{^a_b} \\indices{^a_b}",
  "\\parallel \\nparallel \\because \\therefore",
  "\\overarc{AB} \\wideparen{AB}",
  "\\llbracket a \\rrbracket",
  "\\ce{H2O}",
  "\\ce{A + B -> C}",
  "\\pu{123 kJ/mol}",
  "\\text{\\vb{x}}",
  "\\mbox{\\abs{x}}",
  "\\operatorname{\\tr}",
  "\\vb{x}%\n\\vb{y}",
  "\\vb{x}%\r\n\\vb{y}",
  "%\\vb{x}",
  "\\%\\vb{x}",
  "\\vb{%}\n}",
  "\\vb{a%}\nb}",
  "\\vb%\n{x}",
  "\\vb",
  "\\vb ",
  "\\vb\n",
  "\\simbfit\\simbfit{x}",
  "\\simbfit{\\simbfit{\\simbfit{x}}}",
  "\\vb{\\vb{\\vb{\\vb{\\vb{\\vb{\\vb{\\vb{\\vb{\\vb{\\vb{\\vb{\\vb{\\vb{\\vb{\\vb{\\vb{\\vb{x}}}}}}}}}}}}}}}}}}",
  "\\qq{\\qq{\\qq{\\qq{\\qq{\\qq{\\qq{\\qq{\\qq{a}}}}}}}}}",
  "\\sideset{\\sideset{a}{b}{c}}{\\sideset{d}{e}{f}}{\\sideset{g}{h}{i}}",
  "#1 \\vb{#1} \\vb{##} \\vb#",
  "\\prescript{#2}{#1}{#3}",
  "\\vb{$}",
  "\\vb{$&}",
  "\\vb{$1}",
  "\\vb{$$}",
  "x^{\\abs{y}}_{\\norm{z}}",
  "\\sqrt[\\abs{n}]{\\vb{x}}",
  "\\abs{x}y",
  "\\dots x",
  "\\dotsx",
  "\\dots{}x",
  "\\qed1",
  "\\tr A",
  "\\tr{A}",
  "\\tr(A)",
  "\\Tr\\rho",
  "\\constructor",
  "\\toString{x}",
  "\\valueOf",
  "\\hasOwnProperty{a}",
  "\\__proto__",
  "\\prototype",
  "unclosed {\\vb{x}",
  "\\vb{x}} extra",
  "\\begin{matrix} a",
  "\\end{matrix}",
  "\\left( \\abs{x}",
  "  \\vb  {x}  ",
  "\\vb{x}\\vb{y}\\vb{z}",
  "\\vb{x}{y}",
  "\\comm{\\vb{a}}{\\vb{b}}",
  "\\comm{a}\\vb{b}",
  "\\comm\\vb{b}{c}",
  "\\ip{\\braket{a}{b}}{c}",
  "\\vb{\\braket{a}{b}}",
  "\\nicefrac{\\vb{a}}{\\abs{b}}",
  "\\nicefrac{1}",
  "\\pdv{f}",
  "\\mel{a}{b}",
  "\\sideset{a}{b}",
  "\\Bbb R",
  "\\Bbb{\\vb{R}}",
  "\\frak g",
  "\\frak{g}h",
  "\\it x y",
  "\\rm{d}\\it{x}",
  "\\bfseries\\it{x}",
  "\\sf\\tt{x}",
  "\\cal\\Bbb{x}",
  "\\qcc{}",
  "\\qcc x",
  "\\qqtext\\alpha",
  "\\symbfit\\alpha",
  "\\symbfit{\\alpha\\beta}",
  "\\symbfit{\\symbfit{x}}",
  "\\boldmath\\alpha",
  "\\pmb{\\sum}",
];
for (const source of hand) add(source);

const keepPackages = new Set(KERNEL_PACKAGE_COMMANDS);
const lines: string[] = [];
const broken: string[] = [];
for (const source of sources) {
  const row = {
    source,
    out: expandKernelMathLiveCompatibilityMacros(source, keepPackages),
    bare: expandKernelMathLiveCompatibilityMacros(source, new Set()),
  };
  // a one-character argument cut from a character outside the BMP leaves half of it (JavaScript strings are UTF-16):
  // such output has no UTF-8 form, so it cannot be compared
  if (row.out.isWellFormed() && row.bare.isWellFormed()) lines.push(JSON.stringify(row));
  else broken.push(source);
}
writeFileSync(`${out}/expand.jsonl`, lines.join("\n") + "\n");
writeFileSync(`${out}/expand-package-commands.json`, JSON.stringify(KERNEL_PACKAGE_COMMANDS) + "\n");
console.log(`${lines.length} sources; ${broken.length} left out (split surrogate pairs): ${JSON.stringify(broken)}`);

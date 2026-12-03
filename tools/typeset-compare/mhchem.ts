// The TypeScript engine's mhchem (\ce and \pu) output for many arguments, for the Rust port's comparison (core/typeset,
// tests/mhchem.rs). Evaluates the parser and the TeX writer of ui/kernel/src/kernel/latex-commands/mhchem.ts on their
// own (the atom part of that file is left out) and writes one line per argument: { arg, pu, tex } or { arg, pu, error }.
// Run from the repository root: node tools/typeset-compare/mhchem.ts  ->  target/typeset-compare/mhchem.jsonl
// Only for the move of the engine to Rust; removed with the TypeScript engine.
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";

const source = readFileSync("ui/kernel/src/kernel/latex-commands/mhchem.ts", "utf8");
const start = source.indexOf("var mhchemParser = {");
if (start < 0) throw new Error("mhchemParser not found");
const engine = new Function(source.slice(start) + "\nreturn { mhchemParser, texify };")() as {
  mhchemParser: { go(input: string, machine: string): unknown };
  texify: { go(input: unknown, inner: boolean): string };
};

const run = (arg: string, pu: boolean): { tex: string } | { error: string } => {
  try {
    return { tex: engine.texify.go(engine.mhchemParser.go(arg, pu ? "pu" : "ce"), false) };
  } catch (e) {
    if (Array.isArray(e)) return { error: String(e[0]) };
    return { error: (e as Error)?.name ?? "Error" };
  }
};

// Arguments of \ce and \pu in the layout corpus: balanced braces, backslash escapes skipped.
const corpusArgs: [string, boolean][] = [];
for (const line of readFileSync("testing/corpus/tex-layout/svg-mhchem.jsonl", "utf8").split("\n")) {
  if (!line.trim()) continue;
  const text: string = JSON.parse(line).source;
  const re = /\\(ce|pu)\s*\{/g;
  let m: RegExpExecArray | null;
  while ((m = re.exec(text))) {
    let depth = 1;
    let i = m.index + m[0].length;
    const begin = i;
    for (; i < text.length; i++) {
      const c = text[i];
      if (c === "\\") i++;
      else if (c === "{") depth++;
      else if (c === "}" && --depth === 0) break;
    }
    if (depth === 0) corpusArgs.push([text.slice(begin, i), m[1] === "pu"]);
  }
}

const ce: string[] = [
  "", " ", "  ", "\t", "H2O", "Sb2O3", "H+", "CrO4^2-", "[AgCl2]-", "Y^99+", "Y^{99+}", "H2O+", "NO_x", "Fe(II)Cl2",
  "Fe^{II}Fe^{III}2O4", "Fe^{+III}", "Mn^{+VII}", "^{227}_{90}Th+", "^{0}_{-1}n^{-}", "^{0}_{-1}e", "^{40}_{18}Ar",
  "^{14}C", "^14C", "_{6}C", "^{238}U", "H2_{(aq)}", "CO2_{(g)}", "NaCl(aq)", "NaCl (aq)", "NaOH(aq,$\\infty$)",
  "NaOH(aq, sat)", "ZnO(s)", "H2O(l)", "CaCO3(s) -> CaO(s) + CO2(g)", "($o$)", "Fe($c$)", "Fe(\\ca$c$)", "Fe (\\ca $c$)",
  "KCr(SO4)2*12H2O", "KCr(SO4)2.12H2O", "CuSO4.5H2O", "CuSO4 . 5H2O", "CuSO4 * 5H2O", "Na2SO4·10H2O",
  "A⋅B", "A•B", "2H2O", "2 H2O", "0.5H2O", "0,5H2O", ".5H2O", "1/2H2O", "1/2 H2O", "(1/2)H2O", "$n$ H2O",
  "$2n-1$ H2O", "$-$ H2O", "$+$", "n H2O", "nH2O", "x Na", "$x$ Na", "3/2 O2", "-1/2 O2", "+1/2 O2", "n/2 O2",
  "$n$/2 O2", "1/2$n$ O2", "1/2n O2", "2n H2O", "2$n$ H2O", "-2 H2O", "+ H2O", "+H2O", "+", "2", "2.5", "2,5",
  "A -> B", "A <- B", "A <-> B", "A <--> B", "A <=> B", "A <=>> B", "A <<=> B", "A → B", "A ⟶ B",
  "A ⇌ B", "A->B", "A<=>B", "->", "<=>", "-> B", "A ->", "A ->[H2O] B", "A ->[{text above}][{text below}] B",
  "A ->[$x$][$x_i$] B", "A ->[\\Delta] B", "A ->T[text][text2] B", "A ->[][below] B", "A <=>[above][below] B",
  "A <-->[a][b] B", "A <=>>[a][b] B", "A <<=>[a] B", "A <-->[][b] B", "A <=>[][b] B", "A ->C[a] B", "A ->M[x^2][y] B",
  "A ->T[a b][c d] B", "A ->[a]T[b] B", "A ->[a]M[b^2] B", "A ->[\\ce{H2O}] B", "A ->[H2O]B", "A ->[x]", "A ->[x][y]",
  "A + B", "A - B", "A = B", "A < B", "A > B", "A << B", "A >> B", "A \\approx B", "A $\\approx$ B", "A +- B",
  "A \\pm B", "A +/- B", "A $\\pm$ B", "A v", "A ^", "BaSO4 v", "CO2 ^", "A (v)", "A (^)", "v", "^", "A v B",
  "A-B=C#D", "A\\bond{-}B", "\\bond{=}", "A\\bond{~}B", "A\\bond{~-}B", "A\\bond{~=}B", "A\\bond{~--}B",
  "A\\bond{-~-}B", "A\\bond{...}B", "A\\bond{....}B", "A\\bond{->}B", "A\\bond{<-}B", "A\\bond{<}B", "A\\bond{>}B",
  "A\\bond{1}B", "A\\bond{2}B", "A\\bond{3}B", "A\\bond{x}B", "A\\bond{}B", "C6H5-CHO", "CH3-CH2-OH", "H-C#C-H",
  "CH2=CH2", "-CH3", "=O", "#N", "A≡B", "A...B", "A....B", "...", "A...", "Na...Cl", "A ... B", "OH-", "OH^-",
  "Na+", "Ca^2+", "Ca^{2+}", "SO4^2-", "Fe^3+", "Fe^{3+}", "NH4+", "[Fe(CN)6]^{3-}", "[Cu(NH3)4]^2+", "e-", "e^-",
  "H^+", "X^{2-}_{3}", "Cl^-_{(aq)}", "Fe^{n+}", "Cl^{\\bullet}", "OH^.", "Cl^{.}", "NO^{.-}", "H^{.}", "A^x",
  "A^{x}", "CO^{x-}", "A^{x2}", "A'", "A''", "X^{'}", "A^\\circ", "A^{\\circ}", "H^{\\oplus}", "A^\\frac{a}{b}",
  "A_\\alpha", "A_{\\alpha}", "A_{n}", "A_n", "A_{2n}", "A_{n-1}", "C_nH_{2n+2}", "C_{n}H_{2n+2}", "C_$n$",
  "A^$x$", "A_{i}", "A_i", "A_{i,j}", "A_{K,L}", "A_{K,i}", "A_{1,2}", "A_{1.5}", "A_{1,5}", "A_{text}",
  "A_{\\text{a b}}", "A_{\\color{red}{x}}", "A^{\\color{red}{x}}", "A_{\\color{red}}", "A_{\\ce{H2O}}", "A^{\\ce{+}}",
  "A_{(s)}", "A_{(aq)}", "A_{$x$}", "A_{${x}$}", "A^{${x}$}", "A^{1.5}", "A^{1,5}", "A^{-1}", "A^-1", "A^{a.b}",
  "\\alpha-Fe", "$\\alpha$-Fe", "α-Fe", "\\gamma ray", "\\mu-Cl", "\\Delta H", "\\beta{}-", "\\alpha",
  "\\alpha\\beta", "\\alpha \\beta", "\\alphax", "Ωmega", "μ-Cl", "\\Omega", "\\pi-bond", "1s", "2p", "sp3",
  "3d^{10}", "2s^2 2p^6", "s-p", "A-s", "sp-sp", "Cl-p", "p-orbital", "12s", "123s", "sp", "1sp", "2sp3", "pH",
  "pOH", "pK_a", "pKa", "iPr", "iBu", "pH = 7", "pHx", "A & B", "A \\\\ B", "\\hline A", "A & B \\\\ C & D", "$x$",
  "${x}$", "$x+y$", "$x-y$", "${\\frac{1}{2}}$", "A \\, B", "A\\,B", "A\\ B", "A\\;B", "A\\:B", "A \\text{text} B",
  "\\textbf{x}", "\\mathrm{X}", "\\frac{A}{B}", "\\frac{H2O}{2}", "\\frac{1}{2}H2O", "\\overset{a}{B}",
  "\\underset{a}{B}", "\\underbrace{A}_{B}", "\\color{red}{A}", "\\color{red}A", "\\color\\red{A}", "\\color{}",
  "A\\color{red}{B}C", "\\ce{H2O}", "A \\ce{B}", "\\ca", "\\ca 5", "\\ca5", "\\cat", "{text}", "{A}", "{}", "A{}B",
  "{H2O}", "{A} B", "\\{A\\}", "\\_", "\\%", "\\&", "\\{", "A  B", " A ", "\tA", "A\tB", "+II", "-III", "\\pm 0",
  "$\\pm$ 0", "\\pm0", "Fe^{+II}", "Fe^{II}", "Fe^{ii}", "Fe^{0}", "Fe^{\\pm 0}", "Fe^{-I}", "Fe^{+ II}", "Fe^{IV}2",
  "Fe^{II}_{2}", "Fe^{x}_{2}", "A/B", "A~B", "A|B", "A, B", "A; B", "A,B", "(A, B)", "(A,B)", "Na,K", "A,B,C",
  "a, b", "A^_", "A_^", "A^", "A_", "^", "_", "A^{}", "A_{}", "{", "}", "A}", "A{", "$", "$$", "$x", "\\", "\\frac{",
  "\\frac{a}", "^{", "_{a", "\\bond{", "->[", "A ->[B", "[", "]", "(", ")", "((A))", "\\ce{", "\\color{",
  "A -> -> B", "-", "--", "---", "++", "+-", "1", "12", "12.3", "-1", "1,2", "x", "ab", "abc", "Abc", "ABC", "?",
  "@", "!", "\"", "*", "**", ".", "..", "....", ",", ";", ":", "=", "==", "#", "##", "<", ">", "<<", ">>", "~", "'",
  "''", "`", "|", "/", "//", "A}B{", "a}{b", "$a{$}", "A^{a}}", "x}", "\\}", "CH4 + 2 $\\left( \\ce{O2 + 79/21 N2} \\right)$",
  "Zn^2+ <=>[+ 2OH-][+ 2H+] $\\underset{\\text{amphoteric}}{\\ce{Zn(OH)2 v}}$", "Hg^2+ ->[I-] HgI2 ->[I-] [Hg^{II}I4]^2-",
  "x Na(NH4)HPO4 ->[\\Delta] (NaPO3)_x + x NH3 ^ + x H2O", "$K = \\frac{[\\ce{Hg^2+}][\\ce{Hg}]}{[\\ce{Hg2^2+}]}$",
  "H2O\n", "A\nB", "A\rB", "A−B", "A – B", "A—B", "A‐B", "A…", " A", "A　B", "A\u0085B",
  "A﻿B", "A B", "μ", "Δ", "€", "中文", "😀", "A😀B",
  "NaCl·H2O", "Na2CO3 * 10 H2O", "[Ni(H2O)6]^2+", "Fe2(SO4)3", "(NH4)2S", "NH4Cl(s) <=> NH3(g) + HCl(g)",
  "2H2 + O2 -> 2H2O", "N2 + 3H2 <=> 2NH3", "Cr2O7^2- + 6Fe^2+ + 14H+ -> 2Cr^3+ + 6Fe^3+ + 7H2O",
  "{}^{14}_{6}C", "{}^{235}_{92}U + {}^{1}_{0}n -> {}^{141}_{56}Ba + {}^{92}_{36}Kr + 3{}^{1}_{0}n",
  "A_{2}^{3-}", "A^{3-}_{2}", "A2^3-", "A^3-2", "Ca(OH)2", "Ca(OH)_2", "(CH3)3C-OH", "CH3CH(OH)CH3",
  "\\mathrm{Fe}", "A \\cdot B", "A \\times B", "\\Delta", "\\Delta_r H", "A_{\\text{(g)}}", "MgCl2(aq) + 2 NaOH(aq)",
  "Fe(s)", "Fe (s)", "Fe(aq)2", "(aq)", "(s)", "(abcd)", "Fe(abcd)", "A(s),B", "(KCl)", "X(I)", "Ni(CO)4",
  "A^{+}", "A^{-}", "A^{2+}", "A^{+2}", "A^+2", "A^-", "A^{-}2", "B-", "B-2", "B-C", "B- C", "B -C", "B - C",
  "B-(aq)", "B-;", "B-]", "B-/", "B-}", "B-_", "a-b", "x-y", "$a$-b", "a-", "-a", "A^2-B", "A^{2}-B", "A2-B",
  "A-2", "A-2B", "2-A", "A=B", "A=", "=", "A#", "A<B", "A>B", "<A", "A=2", "A = 2", "A = -2", "A < -1",
  "A \\approx 2", "A - 2", "A -2", "A >> 2", "A + 2", "A +2", "A+ 2", "2A", "2 A", "2a", "2a B", "a B", "aB",
  "2a(s)", "A2B3C4", "A 2", "A 2B", "H2O H2O", "H2O(aq) (s)", "C=O", "O=C=O", "C#O", "N#N", "H3C-CH=CH-C#CH",
];

const pu: string[] = [
  "", " ", "123 kJ", "123 kJ/mol", "123 kJ//mol", "1.2e3 kJ", "1.2E3 kJ", "1.2x10^3 kJ", "1.2*10^3 kJ",
  "1.2\\times10^3 kJ", "1.2 \\times 10^3 kJ", "1.2×10^3", "1.2 \\times 10^{-3} m", "10^3 m", "10^{-3}",
  "-273.15 \\degree C", "-273.15 °C", "25 ^oC", "25 ^{o}C", "77 °F", "77 ^oF", "123 J s", "123 J*s",
  "123 J.s", "1 m^2", "1 m2", "1 m^{-2}", "1 m-2", "1 m^-2", "9.81 m/s^2", "9.81 m s^-2", "9.81 m//s^2", "1/2",
  "1,2 m", "1.234567 m", "12345 m", "123456789", "1234567.1234567", "0.12345", ".5", "+5", "-5", "+-5", "+/-5",
  "\\pm 5", "\\pm5", "5 +- 0.1 m", "5 \\pm 0.1 m", "1.23(4) m", "1.23(0.04) m", "1.2(3)e4", "(1.2 +- 0.1) m",
  "[1 m]", "{1 m}", "kJ/mol", "J/(mol K)", "mol//L", "\\mu m", "\\mu{}m", "\\Omega", "km/h", "m s^{-1}", "{m}",
  "1  m", " 1 m", "1 m ", "1e5", "1e-5", "1e+5", "1E5", "1e{5}", "1x10^{5}", "10^5", "2^10", "1.5^2", "+2^3", "-2^{3}",
  "\\pm 2^3", "e", "x", "abc", "1 2", "1-2", "1--2", "1 = 2", "1 < 2", "1 > 2", "1 << 2", "1 - 2", "1 + 2", "1 +2",
  "$x$ m", "\\frac{1}{2} m", "\\SI{1}{m}", "^", "/", "//", "*", "a/b/c", "1 kg m^2/s^2", "1 kg*m^2*s^-2",
  "1 kg.m", "1 {kg m}/{s}", "{1 m}/{2 s}", "1 m/{s^2}", "5 {}^{\\circ}C", "1 \\mu{}m", "1 mm^3", "1 m^{3}",
  "1 m^3/kg", "1 J K^{-1} mol^{-1}", "1 J//(K mol)", "6.022e23 mol^-1", "1.380649\\times10^{-23} J/K",
  "1 m²", "100 %", "1 \\%", "12 h", "1 a", "1,5", "1.5", "12,345.678", "0,001", "1000", "10000", "100000",
  "1000000", "1 000", "1.0001", "1.00001", "12345.12345", "1e", "e5", "1.2.3", "1..2", "-", "+", "--5", "+-",
  "(", ")", "[", "]", "{", "}", "\\", "$", "1 m}", "{1 m", "1 m / s", "1 m  /  s", "1 m // s", "1/s", "1 1/s",
  "a b c", "a  b", "a*b", "a.b", "a^2", "a^{2}", "a^-1", "a1", "a-1", "a^{-1}b", "J^{0.5}", "m^{1/2}", "\\AA",
  "1 \\AA", "1 \\AA^3", "1.2(3) m", "(1)", "1(2)", "1.(2)", "1.2 x 10^3", "1.2 * 10^3", "1.2 \\times 10^{+3}",
  "1.2e+3", "1.2e-3 m^{-1}", "−273.15 K", "1– 2", "1…", "1\n m", "1\r m", "°C", "^oC", "^{o}C",
];

const corpusSet = new Set(corpusArgs.map(([a, p]) => `${p ? 1 : 0}${a}`));
const inputs: [string, boolean][] = [...corpusArgs, ...ce.map((a): [string, boolean] => [a, false]), ...pu.map((a): [string, boolean] => [a, true])];

// Pairs of short pieces, joined directly and with a space, to reach the state machines' less common transitions.
const ceParts = [
  "H2O", "A", "a", "x", "2", "1/2", "+", "-", "=", "#", "^2+", "^{2-}", "_2", "_{n}", "(aq)", "(s)", "v", "^", "->",
  "<=>", "->[a][b]", ".", "*", "...", "$x$", "${y}$", "\\alpha", "\\x", "\\x{a}", "\\,", "{}", "{t}", "[", "]", "(",
  ")", ",", ";", " ", "'", "^a", "_a", "^\\x", "_\\x", "pH", "1s", "sp", "\\ca", "&", "\\\\", "\\bond{~}", "\\frac{a}{b}",
  "\\color{red}{c}", "\\ce{O}", "Fe^{II}", "+II", "i", "e-", "n", "·", "~", "/", "|", "<", ">", "2a", "$n$", "Cl",
  "OH-", "^{14}_{6}", "_{(g)}", "-$", "--", "^_", "?",
];
const puParts = [
  "1", "1.5", "12345", "1,5", "1e3", "1.2x10^3", "10^3", "-", "+", "+-", "\\pm", " ", "m", "kJ", "mol", "/", "//",
  "^2", "^{-1}", "-1", "*", ".", "{m}", "{1 m}", "(", ")", "[", "]", "\\mu", "°C", "^oC", "s", "x", "e", "=",
  "<", "$x$", "1(2)", "\\times", "{",
];
for (const parts of [ceParts, puParts]) {
  for (const a of parts) {
    for (const b of parts) {
      inputs.push([a + b, parts === puParts]);
      inputs.push([a + " " + b, parts === puParts]);
    }
  }
}

// Random token strings from a fixed seed.
let seed = 12345;
const next = () => {
  // mulberry32
  seed = (seed + 0x6d2b79f5) | 0;
  let x = Math.imul(seed ^ (seed >>> 15), 1 | seed);
  x = (x + Math.imul(x ^ (x >>> 7), 61 | x)) ^ x;
  return (x ^ (x >>> 14)) >>> 0;
};
for (const [parts, pick, count] of [[ceParts, false, 4000], [puParts, true, 2000]] as const) {
  for (let n = 0; n < count; n++) {
    const len = 1 + (next() % 6);
    let s = "";
    for (let k = 0; k < len; k++) s += parts[next() % parts.length];
    inputs.push([s, pick]);
  }
}

// Random strings of single characters and short commands, for the hand-written pattern tests.
const alphabet = [
  ..."AaBbCcHOxnispdfvVIX^_{}[]()$\\-+=#~.,;:*/|'<>0123456789 \t&e?@",
  "\\alpha", "\\Delta", "\\ca", "\\color", "\\frac", "\\bond", "\\ce", "\\pm", "\\approx", "\\x", "->", "<=>",
  "<->", "(aq)", "(s)", "°", "×", "·", "μ", "\r", "{}", "\\,", "\\\\", "^{", "_{", "${", "}$", "sp", "pH",
];
for (const [pick, count] of [[false, 8000], [true, 4000]] as const) {
  for (let n = 0; n < count; n++) {
    const len = 1 + (next() % 12);
    let s = "";
    for (let k = 0; k < len; k++) s += alphabet[next() % alphabet.length];
    inputs.push([s, pick]);
  }
}
const extra: [string, boolean][] = [
  ["$}$", false], ["A $}$ B", false], ["A->[}]B", false], ["\\color{red}{}}", false], ["{a\rb}", false],
  ["$a\rb$", false], ["A\rB", false], ["A ->[a\rb] B", false], ["1 m\rs", true], ["m\rs", true], ["\r", true],
  ["1\r", true], ["{a}}", true], ["$a}$", true], ["2$}$", false], ["^{a}}b", false], ["(aq,})", false],
];
inputs.push(...extra);

const seen = new Set<string>();
const lines: string[] = [];
for (const [arg, isPu] of inputs) {
  const key = `${isPu ? 1 : 0}${arg}`;
  if (seen.has(key)) continue;
  seen.add(key);
  lines.push(JSON.stringify({ arg, pu: isPu, ...run(arg, isPu) }));
}
mkdirSync("target/typeset-compare", { recursive: true });
writeFileSync("target/typeset-compare/mhchem.jsonl", lines.join("\n") + "\n");
const errors = lines.filter((l) => l.includes('"error"')).length;
console.log(`${lines.length} arguments (${corpusSet.size} from the corpus), ${errors} errors`);

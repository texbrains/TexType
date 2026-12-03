// The TypeScript engine's pictures of the parser comparison formulas (parse-cases.ts, without options) and a few
// more (Chinese text, colours, mhchem errors), in both font profiles, for the Rust picture path's comparison
// (core/typeset, tests/pictures.rs). renderEngineSvg as svg.test.mjs calls it; errors as the caller sees them.
// Run from the repository root:
//   node tools/typeset-compare/render-build.mjs && node tools/typeset-compare/pictures-extra.ts
// -> target/typeset-compare/pictures-extra.jsonl. Only for the move of the engine to Rust.
import { mkdirSync, writeFileSync } from "node:fs";
import { pathToFileURL } from "node:url";
import { FEATURE_CASES } from "./parse-cases.ts";

const k = await import(pathToFileURL("target/typeset-compare/render-kernel/kernel.mjs").href);
const r = String.raw;
const extra = [
  r`\text{中文 x}`, r`x\text{和}y`, r`\text{é ß ł}`, r`\color{red}x+\textcolor{blue}{y}`, r`\colorbox{yellow}{x}`,
  r`\fcolorbox{red}{yellow}{x}`, r`\boxed{x^2}`, r`\cancel{x}+\bcancel{y}+\xcancel{z}`, r`\cancelto{0}{x}`,
  r`\oiiint_V f`, r`\sumint_0^1`, r`\mathbbm{1}`, r`\ce{A\bond{x}B}`, r`x+\ce{A\bond{}B}`, r`\foo`, r`\ce{H2O}`,
  r`\tensor[^a_b]{T}{^c_d}`, r`T\indices{^a_b^c}`, r`\overbracket{x+y}`, r`\underbracket[1pt][2pt]{x}`,
  r`\framebox[2cm][l]{x}`, r`\hbox{a b}`, r`\backcong \not\backsim`, r`\llbracket x \rrbracket`, r`\upalpha`,
  r`\begin{align}a&=b\tag{1}\\c&=d\end{align}`, r`\begin{gather}a\\b\tag{2}\end{gather}`,
  r`\begin{multline}a\\b\\c\tag{3}\end{multline}`, r`x=1\tag{4}`, r`\begin{eqnarray}a&=&b\\c&=&d\end{eqnarray}`,
  r`\begin{align}a&=b\intertext{and}c&=d\end{align}`, r`\begin{dcases}a&b\\c&d\end{dcases}`,
  r`\begin{rcases*}a&text\end{rcases*}`, r`\begin{array}{:c:}a\\\hdashline b\end{array}`,
];
const cases: { source: string; style: string }[] = [];
for (const c of FEATURE_CASES as { source: string; mode?: string; options?: unknown }[]) {
  if (c.options || c.mode === "text") continue;
  cases.push({ source: c.source, style: c.mode === "inline-math" ? "text" : "display" });
}
for (const source of extra) for (const style of ["display", "text"]) cases.push({ source, style });
const lines: string[] = [];
for (const letter of ["katex", "times"]) {
  for (const c of cases) {
    let got: Record<string, unknown>;
    try {
      const s = await k.renderEngineSvg(c.source, {
        displayMode: c.style === "display",
        fontSizePx: 16,
        color: "#000000",
        idPrefix: "f",
        fonts: { letter, chinese: "system" },
      });
      got = { body: s.body, left: s.left, right: s.right, ascent: s.ascent, descent: s.descent, missing: s.missing };
    } catch (error) {
      got = { error: error instanceof Error ? error.message : String(error) };
    }
    lines.push(JSON.stringify({ letter, source: c.source, style: c.style, ...got }));
  }
}
mkdirSync("target/typeset-compare", { recursive: true });
writeFileSync("target/typeset-compare/pictures-extra.jsonl", lines.join("\n") + "\n");
console.log(`${lines.length} pictures`);

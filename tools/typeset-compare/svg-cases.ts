// The TypeScript engine's drawing of every LaTeX comparison case, for the Rust engine's comparison (core/typeset,
// tests/svg_cases.rs): each case's own math list typeset, shipped out and drawn as SVG at 16 px per em.
// Run from the repository root: node tools/typeset-compare/svg-cases.ts  ->  target/typeset-compare/svg-cases.jsonl
// Only for the move of the engine to Rust; removed with the TypeScript engine.
import { mkdirSync, readFileSync, readdirSync, writeFileSync } from "node:fs";
import { layoutOracleCase } from "../../ui/kernel/test/oracle-compare.ts";
import { formulaSvgBody, type GlyphTable } from "../../ui/kernel/src/layout/svg.ts";

const corpus = "testing/corpus/tex-layout/cases";
const tables = new Map<string, GlyphTable | null>();
const glyphs = (tfm: string) => {
  if (!tables.has(tfm)) {
    try {
      tables.set(tfm, JSON.parse(readFileSync(`ui/kernel/data/glyphs/${tfm}.json`, "utf8")));
    } catch {
      tables.set(tfm, null);
    }
  }
  return tables.get(tfm) ?? undefined;
};

const lines: string[] = [];
for (const dir of readdirSync(corpus).sort()) {
  for (const name of readdirSync(`${corpus}/${dir}`).sort()) {
    const file = `${dir}/${name}`;
    try {
      const { box, ship } = layoutOracleCase(`${corpus}/${file}`);
      const r = formulaSvgBody(box, ship, { pxPerEm: 16, glyphs, idPrefix: "f" });
      lines.push(JSON.stringify({ file, body: r.body, left: r.left, right: r.right, ascent: r.ascent, descent: r.descent, missing: r.missing }));
    } catch (error) {
      lines.push(JSON.stringify({ file, error: String((error as Error).message) }));
    }
  }
}
mkdirSync("target/typeset-compare", { recursive: true });
writeFileSync("target/typeset-compare/svg-cases.jsonl", lines.join("\n") + "\n");
console.log(`${lines.length} cases`);

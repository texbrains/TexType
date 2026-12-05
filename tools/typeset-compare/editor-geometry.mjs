// The TypeScript editor's geometry of every formula of the picture corpus, for the Rust port's comparison
// (core/typeset, tests/geometry.rs): the formula laid out as the editor lays it out, its offsets (each as the path
// of its atom from the root) and the geometry of every stop and empty-slot marker, in both font profiles.
// Run from the repository root: node tools/typeset-compare/editor-geometry.mjs  ->  target/typeset-compare/geometry.jsonl
// Only for the move of the editor to Rust; removed with the TypeScript editor.
import { build } from "vite";
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath, pathToFileURL } from "node:url";

const root = fileURLToPath(new URL("../../", import.meta.url));
const outDir = `${root}node_modules/.cache/typeset-compare`;
await build({
  configFile: false,
  root,
  logLevel: "warn",
  esbuild: { tsconfigRaw: { compilerOptions: { useDefineForClassFields: false } } },
  build: {
    ssr: fileURLToPath(new URL("geometry-entry.ts", import.meta.url)),
    outDir,
    emptyOutDir: true,
    target: "node22",
    minify: false,
    rollupOptions: { output: { format: "es", entryFileNames: "geometry.mjs" } },
  },
  ssr: { noExternal: true },
});
// the kernel's editor element is defined when its module loads; Node has no DOM, so a bare class stands in
globalThis.HTMLElement ??= class {};
const kernel = await import(pathToFileURL(`${outDir}/geometry.mjs`).href);
kernel.installTexLayout();

/** The path of an atom from the root: [branch, index] steps; a cell branch is [row, column]. */
function pathOf(atom) {
  const steps = [];
  for (let a = atom; a.parent; a = a.parent) {
    const list = a.parent.branch(a.parentBranch) ?? [];
    steps.unshift([a.parentBranch, list.indexOf(a)]);
  }
  return steps;
}

const num = (v) => (v === undefined ? null : v);
function stopOut(s) {
  if (!s) return null;
  return {
    x: s.x, top: s.top, bottom: s.bottom, baseline: s.baseline, scale: s.scale, side: s.side,
    region: s.region ?? null, underline: !!s.underline, empty: s.empty ? pathOf(s.empty) : null,
    levels: s.levels ? s.levels.map(stopOut) : null,
  };
}

const sources = readFileSync(`${root}testing/corpus/tex-layout/svg-extra-cm.jsonl`, "utf8")
  .trim().split("\n").map((l) => JSON.parse(l)).filter((r) => r.source).map((r) => ({ source: r.source, display: r.style === "display" }));
const lines = [];
let skipped = 0;
for (const letter of ["katex", "times"]) {
  await kernel.formulaLayoutReady(letter);
  for (const { source, display } of sources) {
    kernel.withFormulaLayoutFonts({ letter, chinese: "system" }, () => {
      let body;
      try {
        body = kernel.parseLatex(source);
      } catch (error) {
        lines.push(JSON.stringify({ letter, source, display, error: String(error?.message ?? error) }));
        return;
      }
      if (body.length === 1 && body[0].isRoot) {
        skipped++;
        return;
      }
      const rootAtom = new kernel.Atom({ type: "root", mode: "math", body });
      const atoms = rootAtom.children;
      const model = { root: rootAtom, atoms, at: (i) => atoms[i], lastOffset: atoms.length - 1, mode: "math", position: 0, selection: { ranges: [[0, 0]], direction: "none" }, selectionIsCollapsed: true };
      const field = { model, options: { defaultMode: display ? "math" : "inline-math" } };
      try {
        kernel.kernelLayoutEngine.renderMathfield(field);
      } catch (error) {
        lines.push(JSON.stringify({ letter, source, display, error: String(error?.message ?? error) }));
        return;
      }
      const g = field.kernelGeometry;
      lines.push(JSON.stringify({
        letter, source, display,
        offsets: atoms.map(pathOf),
        types: atoms.map((a) => a.type ?? null),
        commands: atoms.map((a) => a.command ?? null),
        width: g.width, height: g.height, depth: g.depth, right: g.right,
        stops: g.stops.map(stopOut),
        markers: [...g.markers].map(([atom, r]) => ({ atom: pathOf(atom), ...r })),
      }));
    });
  }
}
mkdirSync(`${root}target/typeset-compare`, { recursive: true });
writeFileSync(`${root}target/typeset-compare/geometry.jsonl`, lines.join("\n") + "\n");
console.log(`${lines.length} formulas, ${skipped} skipped (a root environment)`);

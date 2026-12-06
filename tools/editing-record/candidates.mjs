// The candidates today's editor offers for a typed command, recorded for the Rust core's check (core/editing,
// tests/candidates.rs): every prefix of every catalogue and table command (with its backslash), typed into the LaTeX
// box as keys type it; the list it shows, best first. The first line holds the bare commands today's editor ranks
// besides the catalogue (its command and symbol registries and the page's macros, in the order it reads them).
//   node tools/editing-record/candidates.mjs --browser <chrome or msedge>  ->  testing/corpus/editing/candidates.jsonl
// Only for the move of the editor to Rust; removed with the TypeScript editor.
import { build } from "vite";
import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { close, evaluate, openFormula, root } from "./page.mjs";

// the kernel's registries, from a bundle of its modules
const outDir = join(root, "node_modules/.cache/editing-record");
await build({
  configFile: false,
  root,
  logLevel: "warn",
  esbuild: { tsconfigRaw: { compilerOptions: { useDefineForClassFields: false } } },
  build: {
    ssr: fileURLToPath(new URL("names-entry.ts", import.meta.url)),
    outDir,
    emptyOutDir: true,
    target: "node22",
    minify: false,
    rollupOptions: { output: { format: "es", entryFileNames: "names.mjs" } },
  },
  ssr: { noExternal: true },
});
globalThis.HTMLElement ??= class {};
const kernel = await import(pathToFileURL(join(outDir, "names.mjs")).href);

const catalogue = JSON.parse(readFileSync(join(root, "resources/symbols/command-catalogue.json"), "utf8"));
const frequency = JSON.parse(readFileSync(join(root, "resources/symbols/command-frequency.json"), "utf8"));
const names = new Set();
for (const command of [...catalogue.map((r) => r.command), ...Object.keys(frequency)]) {
  const m = /^\\[A-Za-z]+/.exec(command);
  if (m) for (let n = 2; n <= m[0].length; n++) names.add(m[0].slice(0, n));
}
const prefixes = [...names].sort();

await openFormula("");
const macros = await evaluate(`Object.keys(document.querySelector("math-field")._mathfield.options.macros)`);
const natives = [...Object.keys(kernel.LATEX_COMMANDS), ...Object.keys(kernel.MATH_SYMBOLS), ...macros.map((m) => "\\" + m)];
const out = [JSON.stringify({ natives })];
for (let i = 0; i < prefixes.length; i += 200) {
  const batch = prefixes.slice(i, i + 200);
  const lists = await evaluate(`(() => {
    const el = document.querySelector("math-field");
    const mf = el._mathfield;
    return ${JSON.stringify(batch)}.map((prefix) => {
      el.executeCommand(["switchMode", "latex", "", "\\\\"]);
      el.executeCommand(["typedText", prefix.slice(1)]);
      const list = (mf.kernelCompletion && mf.kernelCompletion.suggestions) || [];
      el.executeCommand(["complete", "reject"]);
      return [prefix, list];
    });
  })()`);
  for (const [prefix, list] of lists) out.push(JSON.stringify({ prefix, candidates: list }));
}
writeFileSync(join(root, "testing/corpus/editing/candidates.jsonl"), out.join("\n") + "\n");
console.log(`${out.length - 1} prefixes recorded`);
close();

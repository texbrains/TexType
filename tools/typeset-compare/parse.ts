// The TypeScript parser's atom tree for every comparison formula, for the Rust parser's comparison (core/typeset,
// tests/parse.rs): the formula as the app reads it for layout (expandKernelLatexForLayout, then parseForLayout of
// mathlive-ssr.ts) and the root atom's toJson(). `used` lists the command, environment and symbol definitions the
// parse looked up, so the Rust test can tell which formulas only need definitions it has.
// Run from the repository root:
//   node tools/typeset-compare/parse-build.mjs && node tools/typeset-compare/parse.ts
// -> target/typeset-compare/parse.jsonl. Only for the move of the engine to Rust; removed with the TypeScript engine.
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { pathToFileURL } from "node:url";
import { FEATURE_CASES } from "./parse-cases.ts";

const k = await import(pathToFileURL("target/typeset-compare/parse-kernel/kernel.mjs").href);

// Every lookup of a defined command, environment or symbol is recorded.
const used = new Set<string>();
function track(table: Record<string, unknown>, prefix: string) {
  for (const key of Object.keys(table)) {
    const value = table[key];
    Object.defineProperty(table, key, {
      configurable: true,
      enumerable: true,
      get() {
        used.add(prefix + key);
        return value;
      },
    });
  }
}
track(k.LATEX_COMMANDS, "cmd:");
track(k.ENVIRONMENTS, "env:");
track(k.MATH_SYMBOLS, "sym:");
const packageCommands = new Set<string>(k.KERNEL_PACKAGE_COMMANDS);

type Options = { letterShapeStyle?: string; macros?: Record<string, string>; registers?: Record<string, unknown> };

// parseForLayout of mathlive-ssr.ts (not exported there)
function parseForLayout(text: string, defaultMode: string, options: Options) {
  const from = { ...k.getDefaultContext() };
  if (options.letterShapeStyle && options.letterShapeStyle !== "auto") from.letterShapeStyle = options.letterShapeStyle;
  if (options.macros) {
    const macros = k.normalizeMacroDictionary(options.macros);
    from.getMacro = (token: string) => k.getMacroDefinition(token, macros);
  }
  if (options.registers) from.registers = { ...from.registers, ...options.registers };
  let parseMode = "math";
  let mathstyle = "displaystyle";
  if (defaultMode === "inline-math") mathstyle = "textstyle";
  else if (defaultMode === "text") {
    mathstyle = "textstyle";
    parseMode = "text";
  }
  const context = new k.Context({ from });
  return new k.Atom({ type: "root", mode: parseMode, body: k.parseLatex(text, { context, parseMode, mathstyle }) });
}

const inputs: { source: string; mode: string; options?: Options; origin: string }[] = [];
const seen = new Set<string>();
function add(source: string, mode: string, origin: string, options?: Options) {
  const key = JSON.stringify([source, mode, options ?? null]);
  if (seen.has(key)) return;
  seen.add(key);
  inputs.push({ source, mode, origin, ...(options ? { options } : {}) });
}
const corpus = "testing/corpus/tex-layout";
const lines = (file: string) =>
  readFileSync(file, "utf8").split("\n").filter((l) => l.trim()).map((l) => JSON.parse(l));
for (const [list, dirs] of [
  ["svg-cm.jsonl", [`${corpus}/cases`]],
  ["svg-ntx.jsonl", [`${corpus}/profiles/ntx/cases`, `${corpus}/cases`]],
] as const) {
  for (const line of lines(`${corpus}/${list}`)) {
    const dir = dirs.find((d) => existsSync(`${d}/${line.file}`));
    if (!dir) continue;
    const c = JSON.parse(readFileSync(`${dir}/${line.file}`, "utf8"));
    add(c.source, c.style === "text" ? "inline-math" : "math", list);
  }
}
for (const line of lines(`${corpus}/svg-mhchem.jsonl`))
  add(line.source, line.style === "text" ? "inline-math" : "math", "svg-mhchem.jsonl");
for (const c of FEATURE_CASES) add(c.source, c.mode ?? "math", "features", c.options);

function dump(): string[] {
  const out: string[] = [];
  for (const input of inputs) {
    if (progress) process.stderr.write(JSON.stringify(input.source) + "\n");
    used.clear();
    let text = input.source;
    const line: Record<string, unknown> = { source: input.source, origin: input.origin };
    try {
      text = k.expandKernelLatexForLayout(input.source);
      line.text = text;
      line.mode = input.mode;
      if (input.options) line.options = input.options;
      const root = parseForLayout(text, input.mode, input.options ?? {});
      line.json = JSON.parse(JSON.stringify(root.toJson()));
    } catch (error) {
      line.text = text;
      line.mode = input.mode;
      if (input.options) line.options = input.options;
      line.error = String((error as Error)?.message ?? error);
    }
    for (const m of text.matchAll(/\\([a-zA-Z]+)\*?/g)) if (packageCommands.has(m[1])) used.add("pkg:\\" + m[1]);
    line.used = [...used].sort();
    out.push(JSON.stringify(line));
  }
  return out;
}

const progress = process.env.PARSE_PROGRESS === "1";
const out = dump();
mkdirSync("target/typeset-compare", { recursive: true });
writeFileSync("target/typeset-compare/parse.jsonl", out.join("\n") + "\n");
console.log(`${out.length} formulas`);

// The same formulas with only the definitions the Rust registry has (their names in parse-registry.json, written
// by the Rust test): the parser itself compared on every formula, whatever definitions are ported yet.
const registryFile = "target/typeset-compare/parse-registry.json";
if (existsSync(registryFile)) {
  const names = JSON.parse(readFileSync(registryFile, "utf8"));
  for (const [table, keep] of [
    [k.LATEX_COMMANDS, names.functions],
    [k.ENVIRONMENTS, names.environments],
    [k.MATH_SYMBOLS, names.symbols],
  ] as const) {
    const allowed = new Set<string>(keep);
    for (const key of Object.keys(table)) if (!allowed.has(key)) delete (table as Record<string, unknown>)[key];
  }
  const core = [JSON.stringify({ registry: names }), ...dump()];
  writeFileSync("target/typeset-compare/parse-core.jsonl", core.join("\n") + "\n");
  console.log(`${core.length - 1} formulas with the Rust registry's definitions`);
}

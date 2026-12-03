// Builds the kernel's parser for Node (tools/typeset-compare/parse.ts): parse-entry.ts bundled by Vite into
// target/typeset-compare/parse-kernel/kernel.mjs. The kernel imports without file extensions, so Node needs a build.
// Run from the repository root: node tools/typeset-compare/parse-build.mjs
import { build } from "vite";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("../../", import.meta.url));
await build({
  configFile: false,
  root,
  logLevel: "warn",
  esbuild: { tsconfigRaw: { compilerOptions: { useDefineForClassFields: false } } },
  build: {
    ssr: fileURLToPath(new URL("parse-entry.ts", import.meta.url)),
    outDir: `${root}target/typeset-compare/parse-kernel`,
    emptyOutDir: true,
    target: "node22",
    minify: false,
    rollupOptions: { output: { format: "es", entryFileNames: "kernel.mjs" } },
  },
  ssr: { noExternal: true },
});

// Builds the kernel's picture path for Node (render-entry.ts) into target/typeset-compare/render-kernel/kernel.mjs,
// for dumps that compare the Rust picture path (core/typeset src/render) with the TypeScript one.
// Run from the repository root: node tools/typeset-compare/render-build.mjs
import { build } from "vite";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("../../", import.meta.url));
await build({
  configFile: false,
  root,
  logLevel: "warn",
  esbuild: { tsconfigRaw: { compilerOptions: { useDefineForClassFields: false } } },
  build: {
    ssr: fileURLToPath(new URL("render-entry.ts", import.meta.url)),
    outDir: `${root}target/typeset-compare/render-kernel`,
    emptyOutDir: true,
    target: "node22",
    minify: false,
    rollupOptions: { output: { format: "es", entryFileNames: "kernel.mjs" } },
  },
  ssr: { noExternal: true },
});

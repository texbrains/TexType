// The packaging folder target/package/TexType (Windows): the program built in release, the Qt libraries, plugins and
// translations it needs beside it, the C++ runtime, the notices and the bundled fonts (ui/window/CMakeLists.txt's
// install rules); ONNX Runtime (CPU) beside the program (recognition loads it from there); the add-ins built
// for both Office bitnesses in addins/<Word|PowerPoint>/<x64|x86>. The installer is made from it (tools/installer.mjs);
// the Office runs start the program from it.
// Run: node tools/package.mjs
import { copyFileSync, mkdirSync, readdirSync, rmSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { extractPinned, pinned } from './fetch.mjs';
import { inMsvc } from './msvc.mjs';

const root = join(fileURLToPath(new URL('.', import.meta.url)), '..');
if (process.platform !== 'win32') throw new Error('the packaging folder is made on Windows');

// Microsoft's ONNX Runtime 1.24.4, the CPU build, from NuGet, the package and the file pinned. Only onnxruntime.dll:
// onnxruntime_providers_shared.dll is loaded only for the GPU and accelerator providers, which TexType does not use.
const NUGET = 'https://api.nuget.org/v3-flatcontainer';
const RUNTIME = [
  {
    id: 'microsoft.ml.onnxruntime',
    version: '1.24.4',
    size: 125_194_303,
    sha256: '4b978d5065b85e7004b6c6f60ca494bd978fbe6836cbf0a0b52d82b61ab99638',
    files: [
      {
        entry: 'runtimes/win-x64/native/onnxruntime.dll',
        name: 'onnxruntime.dll',
        size: 14_203_464,
        sha256: 'b95efb2113b603bbbf3f191061c5516a871ed546893c820e4f3b7b6c358dbf2a',
      },
    ],
  },
];

const folder = join('target', 'package', 'TexType');
const out = join(root, folder);
rmSync(out, { recursive: true, force: true });
inMsvc(
  [
    'cmake --preset windows',
    'cmake --build --preset windows',
    `cmake --install target\\cmake\\windows --prefix ${folder}`,
    'dotnet build hosts\\windows -c Release -p:Platform=x64',
    'dotnet build hosts\\windows -c Release -p:Platform=x86',
  ],
  root,
);

for (const pkg of RUNTIME) {
  const nupkg = await pinned({ url: `${NUGET}/${pkg.id}/${pkg.version}/${pkg.id}.${pkg.version}.nupkg`, name: `${pkg.id}.${pkg.version}.nupkg`, size: pkg.size, sha256: pkg.sha256 });
  extractPinned(nupkg, pkg.files, out);
}

// the add-ins' own libraries (no symbols, no logs a development run left there)
for (const app of ['Word', 'PowerPoint']) {
  for (const platform of ['x64', 'x86']) {
    const built = join(root, 'target', 'windows', 'bin', app, platform, 'Release', 'net472');
    const target = join(out, 'addins', app, platform);
    mkdirSync(target, { recursive: true });
    for (const name of readdirSync(built).filter((n) => n.endsWith('.dll'))) copyFileSync(join(built, name), join(target, name));
  }
}
console.log(`package: ${folder}`);

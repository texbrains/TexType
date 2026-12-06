// Builds and tests the Qt windows (ui/window) with CMake: on Windows inside Visual Studio 2022's x64 environment,
// with the Qt that tools/qt/build-qt.ps1 built. Other systems skip it until their build exists (docs/EDITOR.md).
// Run: node tools/check-window.mjs
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { inMsvc } from './msvc.mjs';

const root = join(fileURLToPath(new URL('.', import.meta.url)), '..');

if (process.platform !== 'win32') {
  console.log('window: skipped (the Qt windows are built on Windows only for now)');
  process.exit(0);
}
inMsvc(['cmake --preset windows', 'cmake --build --preset windows', 'ctest --preset windows'], root);
console.log('window: ok');

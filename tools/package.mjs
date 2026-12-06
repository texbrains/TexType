// The packaging folder target/package/TexType (Windows): the program built in release, the Qt libraries, plugins and
// translations it needs beside it, the C++ runtime, the notices and the bundled fonts (ui/window/CMakeLists.txt's
// install rules). The installer is made from it later; the Office runs start the program from it.
// Run: node tools/package.mjs
import { rmSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { inMsvc } from './msvc.mjs';

const root = join(fileURLToPath(new URL('.', import.meta.url)), '..');
if (process.platform !== 'win32') throw new Error('the packaging folder is made on Windows');
const folder = join('target', 'package', 'TexType');
rmSync(join(root, folder), { recursive: true, force: true });
inMsvc(['cmake --preset windows', 'cmake --build --preset windows', `cmake --install target\\cmake\\windows --prefix ${folder}`], root);
console.log(`package: ${folder}`);

// Builds and tests the Qt windows (ui/window) with CMake: on Windows inside Visual Studio 2022's x64 environment,
// with the Qt that tools/qt/build-qt.ps1 built. Other systems skip it until their build exists (docs/EDITOR.md).
// Run: node tools/check-window.mjs
import { execFileSync } from 'node:child_process';
import { existsSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = join(fileURLToPath(new URL('.', import.meta.url)), '..');

if (process.platform !== 'win32') {
  console.log('window: skipped (the Qt windows are built on Windows only for now)');
  process.exit(0);
}

const vswhere = join(process.env['ProgramFiles(x86)'], 'Microsoft Visual Studio', 'Installer', 'vswhere.exe');
const vs = execFileSync(vswhere, ['-version', '[17.0,18.0)', '-products', '*', '-requires',
  'Microsoft.VisualStudio.Component.VC.Tools.x86.x64', '-property', 'installationPath'], { encoding: 'utf8' })
  .split(/\r?\n/)[0].trim();
if (!vs) throw new Error('Visual Studio 2022 with the C++ tools is needed');
const vcvars = join(vs, 'VC', 'Auxiliary', 'Build', 'vcvars64.bat');
if (!existsSync(vcvars)) throw new Error(`${vcvars} is missing`);

const steps = ['cmake --preset windows', 'cmake --build --preset windows', 'ctest --preset windows'];
// cmd.exe takes its command line as written (/s strips the outer quotes), so the arguments are not re-quoted;
// VSLANG keeps the compiler's messages in English (Ninja reads its include notes by their English prefix)
execFileSync('cmd.exe', ['/d', '/s', '/c', `"set VSLANG=1033&& call "${vcvars}" >nul && ${steps.join(' && ')}"`],
  { cwd: root, stdio: 'inherit', windowsVerbatimArguments: true });
console.log('window: ok');

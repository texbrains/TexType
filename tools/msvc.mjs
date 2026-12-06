// Runs commands inside Visual Studio 2022's x64 environment (Windows), as the C++ build needs: the compiler, CMake and
// Ninja on the path, the compiler's messages in English (Ninja reads its include notes by their English prefix).
import { execFileSync } from 'node:child_process';
import { existsSync } from 'node:fs';
import { join } from 'node:path';

export function inMsvc(steps, cwd) {
  const vswhere = join(process.env['ProgramFiles(x86)'], 'Microsoft Visual Studio', 'Installer', 'vswhere.exe');
  const vs = execFileSync(vswhere, ['-version', '[17.0,18.0)', '-products', '*', '-requires',
    'Microsoft.VisualStudio.Component.VC.Tools.x86.x64', '-property', 'installationPath'], { encoding: 'utf8' })
    .split(/\r?\n/)[0].trim();
  if (!vs) throw new Error('Visual Studio 2022 with the C++ tools is needed');
  const vcvars = join(vs, 'VC', 'Auxiliary', 'Build', 'vcvars64.bat');
  if (!existsSync(vcvars)) throw new Error(`${vcvars} is missing`);
  // cmd.exe takes its command line as written (/s strips the outer quotes), so the arguments are not re-quoted
  execFileSync('cmd.exe', ['/d', '/s', '/c', `"set VSLANG=1033&& call "${vcvars}" >nul && ${steps.join(' && ')}"`],
    { cwd, stdio: 'inherit', windowsVerbatimArguments: true });
}

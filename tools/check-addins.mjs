// Builds the Windows add-ins (hosts/windows) for x64 and x86 as the package does, then reads the stored protocol
// messages through the add-ins' own message code (tests/ProtocolCorpus). Other systems skip it: the add-ins are
// .NET Framework, which runs on Windows only.
// Run: node tools/check-addins.mjs
import { execFileSync } from 'node:child_process';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = join(fileURLToPath(new URL('.', import.meta.url)), '..');

if (process.platform !== 'win32') {
  console.log('add-ins: skipped (built on Windows only)');
  process.exit(0);
}
const run = (file, args) => execFileSync(file, args, { cwd: root, stdio: 'inherit' });
for (const platform of ['x64', 'x86']) {
  run('dotnet', ['build', join('hosts', 'windows'), '-c', 'Release', `-p:Platform=${platform}`, '-nologo']);
}
run(join(root, 'target', 'windows', 'bin', 'ProtocolCorpus', 'x64', 'Release', 'net472', 'ProtocolCorpus.exe'),
  [join(root, 'testing', 'corpus', 'protocol')]);
console.log('add-ins: ok');

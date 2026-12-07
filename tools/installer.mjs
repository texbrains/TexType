// The Windows installer target/installer/TexType-<version>-setup.exe: NSIS 3.11 (its official release, pinned) builds
// installer/windows/TexType.nsi from the packaging folder (run `npm run package` first). Unsigned.
// Run: node tools/installer.mjs
import { execFileSync } from 'node:child_process';
import { existsSync, mkdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { extractTree, pinned } from './fetch.mjs';

const root = join(fileURLToPath(new URL('.', import.meta.url)), '..');
if (process.platform !== 'win32') throw new Error('the installer is made on Windows');
const pkg = join(root, 'target', 'package', 'TexType');
if (!existsSync(join(pkg, 'TexType.exe'))) throw new Error('no packaging folder: run npm run package first');

const nsis = join(root, 'target', 'tools', 'nsis-3.11');
if (!existsSync(join(nsis, 'makensis.exe'))) {
  const zip = await pinned({
    url: 'https://downloads.sourceforge.net/project/nsis/NSIS%203/3.11/nsis-3.11.zip',
    name: 'nsis-3.11.zip',
    size: 2_361_546,
    sha256: 'c7d27f780ddb6cffb4730138cd1591e841f4b7edb155856901cdf5f214394fa1',
  });
  extractTree(zip, 'nsis-3.11/', nsis);
}

const version = /^version\s*=\s*"([^"]+)"/m.exec(readFileSync(join(root, 'Cargo.toml'), 'utf8'))[1];
const out = join(root, 'target', 'installer');
mkdirSync(out, { recursive: true });
const file = join(out, `TexType-${version}-setup.exe`);
execFileSync(join(nsis, 'makensis.exe'), ['/V2', '/INPUTCHARSET', 'UTF8', `/DVERSION=${version}`, `/DPACKAGE=${pkg}`, `/DICON=${join(root, 'ui', 'window', 'assets', 'app', 'icon.ico')}`, `/DOUTFILE=${file}`, join(root, 'installer', 'windows', 'TexType.nsi')], { stdio: 'inherit' });
console.log(`installer: ${file}`);

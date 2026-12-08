// Checks the separation rules of docs/ARCHITECTURE.md. Run: node tools/check-structure.mjs
// Every rule here exists so that a change is made in the part that owns it,
// instead of being patched into a part that happens to be nearby.
import { readFileSync, readdirSync, statSync, existsSync } from 'node:fs';
import { join, relative, sep } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = join(fileURLToPath(new URL('.', import.meta.url)), '..');
const problems = [];
const fail = (rule, message) => problems.push(`[${rule}] ${message}`);
const rel = (path) => relative(root, path).split(sep).join('/');
const read = (path) => readFileSync(path, 'utf8');
const dirs = (path) =>
  existsSync(path)
    ? readdirSync(path).filter((name) => statSync(join(path, name)).isDirectory())
    : [];

const SKIP_DIRS = new Set(['target', 'node_modules', '.git', 'dist']);
function* walk(dir) {
  for (const name of readdirSync(dir)) {
    if (SKIP_DIRS.has(name)) continue;
    const path = join(dir, name);
    if (statSync(path).isDirectory()) yield* walk(path);
    else yield path;
  }
}
const allFiles = [...walk(root)];
const SOURCE = /\.(rs|ts|tsx|js|mjs|cs|cpp|h|idl|bas|cls|swift)$/;
const TEXT = /\.(rs|ts|tsx|js|mjs|cs|cpp|h|idl|bas|cls|swift|toml|json|md|xml|html|css|yml|yaml|iss|wxs|ps1|sh)$/;

// Dependency names and local paths of a Cargo.toml (all dependency tables).
function cargoDeps(manifestPath) {
  const deps = [];
  let inDeps = false;
  for (const raw of read(manifestPath).split('\n')) {
    const line = raw.trim();
    if (line.startsWith('[')) {
      inDeps = /dependencies\]$/.test(line) || /dependencies\./.test(line);
      continue;
    }
    if (!inDeps || !line || line.startsWith('#')) continue;
    const match = line.match(/^([A-Za-z0-9_-]+)\s*=\s*(.*)$/);
    if (!match) continue;
    const path = match[2].match(/path\s*=\s*"([^"]+)"/);
    deps.push({ name: match[1], path: path ? path[1] : null });
  }
  return deps;
}

// ---- Rule 1: the core has no interface and no host. --------------------------
const FORBIDDEN_IN_CORE = /^(tauri|tauri-.*|wry|tao|webview2-com.*|eframe|egui|winit)$/;
for (const crate of dirs(join(root, 'core'))) {
  const manifest = join(root, 'core', crate, 'Cargo.toml');
  if (!existsSync(manifest)) {
    fail('core', `core/${crate} has no Cargo.toml`);
    continue;
  }
  for (const dep of cargoDeps(manifest)) {
    if (FORBIDDEN_IN_CORE.test(dep.name)) {
      fail('core', `core/${crate} depends on ${dep.name}: the core has no windows`);
    }
    if (dep.path) {
      const target = rel(join(root, 'core', crate, dep.path));
      if (!target.startsWith('core/') && target !== 'legacy-import') {
        fail('core', `core/${crate} depends on ${target}: the core depends only on the core`);
      }
      // ---- Rule 2: the temporary importer can be deleted at any time. ---------
      if (target === 'legacy-import') {
        fail('legacy', `core/${crate} depends on legacy-import: only the app may`);
      }
    }
  }
}
for (const dep of cargoDeps(join(root, 'app', 'Cargo.toml'))) {
  const target = dep.path ? rel(join(root, 'app', dep.path)) : null;
  if (target && !target.startsWith('core/') && target !== 'legacy-import') {
    fail('app', `app depends on ${target}: the app's local dependencies are core crates and legacy-import`);
  }
}

// ---- Rule 2b: the old-format reader can be removed. ----------------------------
// It lives outside core/, depends on core only, is used by nothing but the app, only as an optional
// feature, and only from app/src/legacy.rs.
if (existsSync(join(root, 'legacy-import'))) {
  for (const dep of cargoDeps(join(root, 'legacy-import', 'Cargo.toml'))) {
    if (dep.path && !rel(join(root, 'legacy-import', dep.path)).startsWith('core/')) {
      fail('legacy', `legacy-import depends on ${dep.path}: it may depend on core crates only`);
    }
  }
  for (const line of read(join(root, 'app', 'Cargo.toml')).split('\n')) {
    if (/path\s*=\s*"\.\.\/legacy-import"/.test(line) && !/optional\s*=\s*true/.test(line)) {
      fail('legacy', `app/Cargo.toml: legacy-import must be an optional dependency (feature "legacy-import")`);
    }
  }
  for (const file of allFiles) {
    const path = rel(file);
    if (path.startsWith('app/src/') && path.endsWith('.rs') && path !== 'app/src/legacy.rs' && /\blegacy_import\b/.test(read(file))) {
      fail('legacy', `${path} uses legacy_import: only app/src/legacy.rs may`);
    }
  }
}

// ---- Rule 3: the windows are one program. -----------------------------------
// ui/ holds the program (C++ on Qt Widgets, CMake) and nothing else; Rule 9 checks its look and texts.
for (const name of dirs(join(root, 'ui'))) {
  if (name !== 'window') fail('ui', `ui/${name}: the windows are ui/window (C++ on Qt), nothing else lives in ui/`);
}

// ---- Rule 4: the earlier products are named only where they are imported. ----
// (Patterns are assembled so that this file does not match itself.)
const EARLIER = [new RegExp('visual' + 'tex', 'i'), new RegExp('latex' + 'snipper', 'i')];
const EARLIER_ALLOWED = ['docs/', 'legacy-import/', 'core/mathcraft/'];
// ---- Rule 5: the product's technical identifiers are written in product.toml only.
// The technical identifiers only; the product name itself may appear in prose and comments.
const productValues = [...read(join(root, 'product.toml')).matchAll(/^(?!name\b|vendor\b)(\w+)\s*=\s*"([^"]+)"/gm)]
  .map((match) => match[2])
  .filter((value) => value.length >= 6);
for (const file of allFiles) {
  const path = rel(file);
  if (!TEXT.test(path) || path === 'Cargo.lock' || path === 'package-lock.json') continue;
  const text = read(file);
  if (!EARLIER_ALLOWED.some((prefix) => path.startsWith(prefix))) {
    for (const pattern of EARLIER) {
      if (pattern.test(text)) fail('names', `${path} names an earlier product: only docs/ and legacy-import/ may`);
    }
  }
  // testing/corpus and testing/fixtures hold stored formulas and documents, which carry the identifiers by nature.
  const IDENTIFIERS_ALLOWED = ['docs/', 'testing/corpus/', 'testing/fixtures/'];
  if (path !== 'product.toml' && path !== 'README.md' && !IDENTIFIERS_ALLOWED.some((prefix) => path.startsWith(prefix))) {
    for (const value of productValues) {
      if (text.includes(value)) fail('names', `${path} spells out "${value}": read it from core/protocol (product.toml)`);
    }
  }
}

// ---- Rule 6: no Python in the product. ---------------------------------------
// ---- Rule 7: a large file is a decision, not an accident. ---------------------
// Over MAX_LINES a source file is split along a real seam, or named here with the reason it stays whole.
const MAX_LINES = 1000;
const LARGE_FILES = {
  // The Word equation converters are byte-exact ports of a C# converter, one file per C# class or reader, kept in
  // that shape so a fix in the reference maps onto one place.
  'core/convert/src/omml/write/proj/projection.rs': 'port of the MathML -> OMML projection class, kept in its shape',
  'core/convert/src/omml/write/proj/converter.rs': 'port of the OMML passes after the projection, kept in its shape',
  'core/convert/src/omml/write/prep/xlinq.rs': 'the System.Xml.Linq reader and writer the MathML passes rely on, kept in its shape',
  'core/convert/src/omml/write/prep/prepasses.rs': 'port of the MathML passes before the projection, kept in their shape',
  'core/convert/src/omml/read/omml_mathml/projection.rs': 'port of the OMML -> MathML projection class, kept in its shape',
  'core/convert/src/omml/read/omml_mathml/transform.rs': 'port of the OMML -> MathML recovery passes, kept in their shape',
  'core/convert/src/omml/read/mathml_latex/converter.rs': 'port of the MathML -> LaTeX converter class, kept in its shape',
  'core/convert/src/omml/read/mathml_latex/unit_tests.rs': 'the C# converter\'s unit tests, ported one to one',
  'core/convert/src/omml/dotnet/unicode_tables.rs': 'generated Unicode 15.0 data tables',
  // The OCR engine is kept as written where it was ported from, so fixes can be carried both ways
  // (core/mathcraft/README.md).
  'core/mathcraft/src/cjk.rs': 'the ported OCR engine, kept as written',
  'core/mathcraft/src/formula_lines.rs': 'the ported OCR engine, kept as written',
  'core/mathcraft/src/layout.rs': 'the ported OCR engine, kept as written',
};
const PRODUCT_DIRS = ['core/', 'app/', 'ui/', 'hosts/', 'legacy-import/'];
for (const file of allFiles) {
  const path = rel(file);
  if (!PRODUCT_DIRS.some((prefix) => path.startsWith(prefix))) continue;
  if (path.endsWith('.py')) fail('language', `${path}: the product ships no Python`);
  if (SOURCE.test(path)) {
    const lines = read(file).split('\n').length;
    if (lines > MAX_LINES && !(path in LARGE_FILES)) {
      fail('size', `${path} has ${lines} lines: split it along a real seam, or name it in LARGE_FILES with a reason`);
    }
    if (lines <= MAX_LINES && path in LARGE_FILES) {
      fail('size', `${path} has ${lines} lines: remove it from LARGE_FILES`);
    }
  }
}
for (const path of Object.keys(LARGE_FILES)) {
  if (!existsSync(join(root, path))) fail('size', `LARGE_FILES names ${path}, which does not exist`);
}

// ---- Rule 8: every part says what it owns. -----------------------------------
for (const crate of dirs(join(root, 'core'))) {
  const lib = join(root, 'core', crate, 'src', 'lib.rs');
  if (!existsSync(lib) || !read(lib).startsWith('//!')) {
    fail('ownership', `core/${crate}/src/lib.rs must start with a //! statement of what it owns`);
  }
}
for (const file of allFiles) {
  const path = rel(file);
  if (path.startsWith('app/src/') && path.endsWith('.rs') && !read(file).startsWith('//!')) {
    fail('ownership', `${path} must start with a //! statement of what it owns`);
  }
}
for (const parent of ['ui', 'hosts/windows', 'hosts/macos', 'resources', 'installer', 'testing']) {
  for (const name of dirs(join(root, parent))) {
    const readme = join(root, parent, name, 'README.md');
    if (!existsSync(readme)) {
      if (parent === 'hosts/macos' || parent === 'hosts/windows' || parent === 'ui') {
        fail('ownership', `${parent}/${name} has no README.md`);
      }
      continue;
    }
    const text = read(readme);
    if (!text.includes('**Owns**') || !text.includes('**Limits**')) {
      fail('ownership', `${parent}/${name}/README.md must state **Owns** and **Limits**`);
    }
  }
}

// ---- Rule 9: the windows' look and texts, defined once. ------------------------------------------------
// Literal colours only in theme/palette.h; SVG drawings only through controls/icons.cpp; floating windows and
// shadows only in controls/floating_box.cpp; corners square; no Qt style sheets (the controls paint themselves);
// font sizes by their names in theme/roles.h; buttons, the chosen one's brackets and a label's colour only in
// controls/; tr() only in texts.cpp, and no visible string handed to a widget elsewhere; the translation file complete.
{
  const WINDOW = 'ui/window/';
  const PALETTE = 'ui/window/src/theme/palette.h';
  const CPP_ICONS = 'ui/window/src/controls/icons.cpp';
  const CPP_BOX = 'ui/window/src/controls/floating_box.cpp';
  const TEXTS = 'ui/window/src/texts.cpp';
  const cppColour = /\bQColor\s*\(\s*(?:0x|\d|u?"#|QStringLiteral\("#)|\bqRgba?\(|\bQt::(?:red|green|blue|black|white|gray|darkGray|lightGray|yellow|cyan|magenta)\b/;
  const visible = /\b(?:setText|setToolTip|setWindowTitle|setPlaceholderText|setStatusTip|addAction|addMenu)\(\s*(?:QStringLiteral\(|u?")|\bQ(?:Label|PushButton|Action|Menu)\(\s*(?:QStringLiteral\(|u?")/;
  for (const file of allFiles) {
    const path = rel(file);
    if (!path.startsWith(WINDOW) || !/\.(cpp|h)$/.test(path)) continue;
    const text = read(file).replace(/^\s*\/\/.*$/gm, '');
    if (path !== PALETTE && cppColour.test(text)) fail('look', `${path} writes a literal colour: colours live in ${PALETTE}`);
    if (path !== CPP_ICONS && /\bQSvg(?:Renderer|Widget)\b/.test(text)) fail('look', `${path} draws an icon of its own: icons come from ${CPP_ICONS}`);
    if (path !== CPP_BOX && /\bQt::(?:Popup|ToolTip)\b|\bQGraphicsDropShadowEffect\b/.test(text)) fail('look', `${path} floats something of its own: every floating box is ${CPP_BOX}`);
    if (/\b(?:drawRoundedRect|addRoundedRect)\b/.test(text)) fail('look', `${path} rounds a corner: corners are square`);
    if (/\bsetStyleSheet\b/.test(text)) fail('look', `${path} uses a style sheet: the controls paint themselves from the roles`);
    const inTheme = path.startsWith('ui/window/src/theme/');
    const inControls = path.startsWith('ui/window/src/controls/');
    if (!inTheme && /\b(?:uiFont|codeFont)\(\s*[^,()]+,\s*[\d.]/.test(text)) fail('look', `${path} writes a font size: sizes are named in theme/roles.h`);
    if (!inTheme && !inControls && /\bMarkArm\b/.test(text)) fail('look', `${path} draws the chosen one's brackets: controls::paintBrackets draws them`);
    if (!inControls && /\bpublic\s+QAbstractButton\b/.test(text)) fail('look', `${path} makes a button of its own: buttons are controls::Button`);
    if (!inControls && /\bsetColor\(\s*QPalette::WindowText\b/.test(text)) fail('look', `${path} colours a label itself: controls::label does`);
    if (path !== TEXTS && /\btr\(|\b(?:QCoreApplication|QObject)::(?:translate|tr)\(/.test(text)) fail('texts', `${path} translates a text: texts live in ${TEXTS}`);
    if (path.startsWith('ui/window/src/') && path !== TEXTS && visible.test(text)) fail('texts', `${path} hands a widget a visible text: texts live in ${TEXTS}`);
  }
  for (const file of allFiles) {
    const path = rel(file);
    if (path.startsWith('ui/window/translations/') && path.endsWith('.ts') && /type="(?:unfinished|vanished|obsolete)"/.test(read(file))) {
      fail('texts', `${path} has an unfinished or vanished entry: translate it in Qt Linguist, or remove it`);
    }
  }
}

if (problems.length) {
  console.error(problems.join('\n'));
  console.error(`\n${problems.length} structure problem(s).`);
  process.exit(1);
}
console.log('structure: ok');

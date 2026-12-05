# Architecture

The requirements are in `REQUIREMENTS.md`; the formula format and the conversion interface in `FORMULA-FORMAT.md`; decisions and open questions are in `DECISIONS.md`; where each part's
first code comes from is in `SOURCES.md`.

Guiding rule (requirement D3): simple first. A part exists because the product needs it, never because one of the
two earlier projects had it. When in doubt, the part is left out and added when a feature needs it.

## The parts

```text
product.toml          the product's name and technical identifiers
core/                 Rust. What both platforms need. No windows, no Office calls.
  formula-format        the TexType formula format (docs/FORMULA-FORMAT.md)
  convert               the one conversion interface: Word equations, MathType objects, SVG -> EMF / PNG, all through the record
  settings              the one settings store; three scopes; presets
  protocol              messages between app and add-ins; product identifiers
  mathcraft             OCR engine and model downloads (the partner's engine, unchanged)
  editing               the editing core: the formula being edited, caret stops, moves, selection, clicks, restore
                        (ui/kernel/EDITING.md; ported from ui/kernel/src, proven by recorded sessions)
  typeset               the formula engine: LaTeX -> atoms -> TeX's math typesetting -> the list of things to draw
                        (view: SVG pictures and the Qt windows draw it), LaTeX -> MathML for Word and MathType
                        equations, and the editor's geometry (caret stops, markers, regions)
legacy-import/        TEMPORARY, outside core: reads formulas of the two earlier products for the one-click
                      conversion. Used only by app/src/legacy.rs, behind the optional feature `legacy-import`.
ui/                   TypeScript. The interface inside the app's windows, and how a formula is drawn. Not a web version.
  kernel                formula model and editing, the layout engine the editor still uses
  editor                the formula editor (in the main window and for one formula of an add-in)
  app-ui                main window, recognition screens, settings and status screens
  window                C++ on Qt Widgets: the windows that replace the TypeScript ones (docs/EDITOR.md); today
                        the theme, the shared controls, the icons and the translations
app/                  Rust (+ Tauri for the windows until the Qt switch). One program: main application and service;
                      its library (src/lib.rs) is what the Qt windows link
  src/ffi               the C interface the Qt windows call (header written by cbindgen, app/cbindgen.toml)
  src/shell             window, tray, shortcuts
  src/editor_window     opens the editor for the user or for one formula of an add-in
  src/render            headless drawing and MathML for the add-ins (core/typeset)
  src/recognition       recognition jobs, engines, models
  src/sessions          one add-in request from start to finish
  src/automation        the door for AI agents (MCP)
  src/install           installing and repairing add-ins; the MathType font step
  src/platform          what differs between Windows and macOS
hosts/                What runs inside Office and WPS. Object-model calls only.
  windows/              C# + C++
    Word                  Word and WPS Writer
    PowerPoint            PowerPoint and WPS Presentation
    Shared                connection to the app, dispatcher, ribbon icons
    OleObject             the registered formula object (C++)
  macos/
    office-vba            Word and PowerPoint add-ins
    wps-js                WPS add-in (TypeScript compiled to JavaScript)
resources/            fonts; symbol and template catalogues (data)
installer/            windows, macos
testing/              corpus (reference results), fixtures (real documents), e2e runs across hosts
tools/                check-structure.mjs and build tooling (Node); qt/build-qt.ps1 builds the pinned Qt
docs/
```

## How the parts talk

```text
Word / PowerPoint / WPS (Windows)        Word / PowerPoint (Mac)     WPS (Mac)
  C# add-in                                VBA add-in                  JS add-in
       | named pipe                             | AppleScriptTask + files  | loopback HTTP
       +----------------+-----------------------+--------------------------+
                  app (Rust): sessions -> editor_window / render / recognition / settings
                        |                               |
                  core crates (Rust)              ui packages (TypeScript, in the app's windows)
  OLE object (C++, Windows): stores the formula record and previews, draws the preview; double-click is caught by the add-in
```

There is one path: an add-in asks the app. The app answers with what the add-in puts into the document (TexType OLE
object data and previews, pictures, OMML, MathType object bytes). Every message is defined once in `core/protocol`;
the three channels (named pipe on Windows, AppleScriptTask with files for Word and PowerPoint on the Mac, loopback
HTTP for WPS on the Mac, as VisualTeX does today) carry the same messages. The app starts at login (Windows Run
entry, Mac LaunchAgent, as VisualTeX does); an add-in that finds it not running starts it.

## Typesetting: three engines, one job each

| What is being drawn | Engine | Where |
|---|---|---|
| The formula in the editor, and every picture in our own look (OLE object preview, Word and presentation picture formulas, exported images) | Our own layout engine: TeX's algorithm, checked against real LaTeX | `core/typeset` for pictures; `ui/kernel` in the editor until it moves to the core |
| A native Word equation (OMML) | Word itself | — (we write OMML in `core/convert`) |
| The picture of a MathType equation | Our own lightweight engine that follows MathType's rules, with MathType's fonts; checked against genuine MathType pictures | `core/convert` |

- The same engine draws the editor and the inserted picture, so what the user edits is what lands in the document.
- `core/typeset` also writes the MathML that feeds `core/convert` (Word and MathType equations), from the same parse
  and command table as the pictures, so a formula reads the same in a picture and in Word (docs/MATHML.md). A command
  our engine does not know is shown as its text in the editor; a picture or equation for a document is refused with
  an error that names the command, as in VisualTeX.
- For the add-ins, the app draws pictures and writes MathML with `core/typeset`, which measures text in installed
  fonts (Chinese in `\text`) with `core/convert`'s fonts. No web view takes part.
- `core/typeset` is a port of the kernel's parser and layout engine, proven by identical output: every stored picture
  (testing/corpus/tex-layout/svg-*.jsonl) and every case of the comparison with LaTeX; while both exist,
  `tools/typeset-compare` dumps the TypeScript engine's results for the Rust tests.
- A MathType equation opened in our editor is shown in our own look while it is edited; in the document its picture
  is drawn by MathType's rules.

## Languages

| Part | Language | Why this one |
|---|---|---|
| `core/`, `app/` | Rust | One implementation for Windows and macOS; the OCR engine is already Rust |
| `ui/` (but `ui/window`) | TypeScript | The editing kernel and layout engine exist in TypeScript; replaced by `ui/window` and the Rust core (docs/EDITOR.md) |
| `ui/window` | C++ on Qt Widgets 6.12.1 (LGPLv3, built by `tools/qt/build-qt.ps1`) | A mature toolkit for text input, text editing and exact glyph drawing, on Windows and the Mac (decision 2026-12-05) |
| `hosts/windows` | C# (.NET Framework), C++ for the OLE object | Required by Office and WPS on Windows |
| `hosts/macos/office-vba` | VBA | Required by Word and PowerPoint add-in files on macOS |
| `hosts/macos/wps-js` | TypeScript compiled to JavaScript | Required by WPS on macOS |
| `tools/` | Node scripts | One tooling language on both machines |

Not in the product: Python, Java, Go, any MathType program or library.

## Separation rules

These rules keep a change in one place. `node tools/check-structure.mjs` checks the ones marked ✔.

| No. | Rule | Checked |
|---|---|---|
| S1 | One owner. Every part states what it owns and what it must not do (`//!` header or `README.md`). A behaviour is changed in the part that owns it. | ✔ the statement exists |
| S2 | The core depends only on the core. It has no window library and no host library. | ✔ |
| S3 | Interface packages form one chain: `kernel` <- `editor` <- `app-ui`. No relative import leaves a package. | ✔ |
| S4 | Add-ins make object-model calls. Formats, conversions and settings come from the app. | review |
| S5 | One definition. Settings, messages and the formula record are defined once in the core. | review |
| S6 | One name. The product's technical identifiers are in `product.toml` only. The earlier products' names appear only in `docs/` and `legacy-import/`. | ✔ |
| S7 | The old-format reader is removable. It is outside `core/`, depends only on core crates, and only `app/src/legacy.rs` uses it, behind the optional feature `legacy-import`. The app builds without it (`cargo build -p app --no-default-features`, part of `npm run check`). Removing it = deleting `legacy-import/`, `app/src/legacy.rs`, and its dependency and feature lines in `app/Cargo.toml`. | ✔ |
| S8 | No compatibility layers. A stored record with an unsupported schema version is refused with a clear message; formats are not migrated silently. The one-click conversion of old formulas (B2) is started by the user and is not a migration in this sense. | review |
| S9 | A file holds one responsibility. A source file over 1,000 lines is split along a real seam, or named in the check with the reason it stays whole (code taken over from MathLive or mhchem keeps its shape). | ✔ |
| S10 | No Python in the product. | ✔ |
| S11 | Nothing is added for symmetry. A new part needs a feature that requires it. | review |
| S12 | Window styles in layers, each with one job. (1) The palette, in `ui/editor/src/styles/tokens.css`: the only place a literal colour, gradient or colour mix is written; a colour scheme is a palette. (2) The roles, in the same file: what each colour, pattern, line and size is for (surface, text, line, the hover dot screen, the on hatch, the chosen-mark, the box frame, rule and shadow); components read roles only. (3) `styles/base.css`: elements only (`@layer base`). (4) The shared pieces in `ui/editor/src/controls`: `Button` (every button and its states), `Box` (every floating box), `MenuItem` (rows in a box), `icons.tsx` (the one icon family). (5) Every other stylesheet is a `*.module.css` beside the one component that imports it (`@layer components`), for arrangement and spacing; looks come from the roles and the shared pieces. A component sets only its own `--local-*` properties inline. No `!important`, no `:global`. The Qt windows (`ui/window`) have the same layers in C++: `src/theme/palette.h`, `src/theme/roles.h`, the controls in `src/controls`; the controls paint themselves, no Qt style sheets. | ✔ |
| S13 | One look. Corners are square (or a circle), shadows are roles, nothing floats except through `Box`, every icon comes from `controls/icons.tsx` (no outside icon set), and only the colours a formula is given (data, in two named files) are written in code. No style layer from outside the components. In `ui/window`: literal colours only in `palette.h`, icons only through `controls/icons.cpp`, floating windows and shadows only in `controls/floating_box.cpp`. | ✔ |
| S14 | One place for the windows' texts. In `ui/window` every visible text is written in English in `src/texts.cpp` through `tr()` and translated in `translations/window_zh_CN.ts`; no other file translates or hands a widget a visible text, and the translation file has no unfinished entry. | ✔ |

### Where does a change go?

| The change is about | It goes to |
|---|---|
| What is stored with a formula | `core/formula-format` |
| How a formula looks | `ui/kernel` |
| A control or panel in the editor | `ui/editor` (a new control is a module of `ui/editor/src/layout`); in the Qt windows, `ui/window` |
| A text a Qt window shows, or its Chinese | `ui/window/src/texts.cpp`, `ui/window/translations/window_zh_CN.ts` |
| Where a window's modules may go, editing the layout | `ui/editor/src/layout` (`layoutRules.ts`: defaults, checks, moves) |
| A setting | defined in `core/settings`, shown in `ui/app-ui` |
| How Word or WPS Writer is told to do something, numbering and references included | `hosts/windows/Word` (and `hosts/macos`) |
| The same for PowerPoint or WPS Presentation | `hosts/windows/PowerPoint` (and `hosts/macos`) |
| A conversion between formula formats | `core/convert` |
| MathType's fields and numbers in a document | `hosts/windows/Word` |
| Old formulas of the earlier products | `legacy-import/` only |

If a change seems to need edits in two parts that do not own it, the boundary is wrong: move the boundary first,
in its own change, then make the change.

## Settings

One file, defined in `core/settings`, edited in the app, read by the add-ins through the app.

1. User defaults: the settings file. Exportable as presets. Includes the inline and display formula sizes (VisualTeX
   keeps these per user today).
2. Document preferences: stored in the document: the equation number format, in MathType's custom document property
   `MTEquationNumber2` (so MathType's Insert Number follows it); the user's setting only for a document without it.
3. One formula's own style: stored with the formula (OLE payload, picture tags). Word's native equations follow
   the document.

A narrower scope wins over a wider one.

The file also keeps each window's layout (`layouts`, by window name): where the user put its modules. The module
ids and the default layout belong to the window (`ui/editor/src/layout`); a stored id the window no longer has is
dropped there, and a new module goes to its default place.

## MathType

- Equation data: written and read by `core/convert`, exactly in MathType's format, for MathType 6 and 7. The code is
  ported from VisualTeX's C# codec.
- Picture: always drawn by our own lightweight engine in `core/convert`, by MathType's rules; the picture names
  MathType's fonts as MathType does. MathType itself is never used to draw, also not when it is installed.
- Structures the engine does not cover yet: drawn by our TeX engine in its Times setting for now, or not insertable as
  MathType until covered. Open question 5 in `DECISIONS.md`; the first option does not meet requirement C2.
- Fonts: MathType's fonts are bundled in the installer and installed by `app/src/install.rs`, on Windows and macOS.
- Numbering and document settings are MathType's own, for Word equations too: fields (MTPlaceRef, MTEqn, MTChap,
  MTSec), the hidden chapter / section breaks (MACROBUTTON MTEditEquationSection2 in the character style
  MTEquationSection), ZEqnNum bookmarks, and the document properties MTEquationNumber2 and MTEqnNumsOnRight. A Word
  equation's number is Word's own numbered form whose chapter and section are MathType's counters (requirement A13).
  Two limits come from Word itself: a reference made with Word's own Cross-reference dialog to a Word equation's
  number shows the whole equation, as the number is inside the equation (TexType's Insert Reference shows the number
  alone); and Word's Insert Caption numbers without the chapter, as its "include chapter number" reads only
  list-numbered headings.
- Insertion (Windows): the object is packed into a Word or PowerPoint package and inserted from there, so no
  MathType program is needed. Both products do this today: VisualTeX `MathTypeWordOpenXml.cs` (Word) and a staged
  presentation in `PowerPointFormulaService.MathType.cs` (PowerPoint); LaTeXSnipper `MathTypeWordPackage.cs` and
  `MathTypePowerPointPackage.cs`.
- Double-click: a MathType equation opens in TexType's editor, as in VisualTeX. A setting in `core/settings` lets
  MathType open it instead while MathType is installed; without MathType, TexType's editor always opens.
- MathType objects are inserted on Windows only. They cannot be inserted on the Mac. On the Mac, MathType equations
  in a document are only displayed, with the bundled fonts; they are not read, edited or converted there.

## Presentations

- A PowerPoint equation goes into text (the caret's text box, placeholder or table cell) or, without a caret, into a
  new text box. The app writes it in PowerPoint's form (`core/convert` `omml::presentation_omml`: DrawingML run
  properties, an aligned block as an equation array with alignment marks); the add-in packs it into PowerPoint's own
  clipboard package and pastes it. A table cell takes an equation only as typed text, so it gets PowerPoint's linear
  format of it, built up by PowerPoint's own commands (colours and run fonts are lost there).
- A MathType object is always a shape of its own: a text box holds only text and PowerPoint equations. So it is
  neither inline nor display: while MathType is the insert format the ribbon has one insert button instead of the
  two, and every new object is a display equation (an edited one keeps its form). It is made in
  a windowless staging presentation as package markup and copied in; an edit or a conversion replaces a shape in its
  place, keeping what belongs to it (stacking order, animations, actions, tags, connectors).
- Equations are read back from a saved copy of the presentation (the object model exports none).
- WPS Presentation has no math zones and no paste of PowerPoint's clipboard package: its equations are located by
  matching its saved text to its live text, and written by pasting its own copy of one imported into a windowless
  scratch presentation. Its table cells take no equation. Proving a write there means saving a copy of the whole
  presentation, so a conversion proves all its writes in one copy at its end (each text's equations counted before and
  after). WPS stamps a new time into an OLE object's storage each time it saves it, so a MathType object is compared
  without its times.

## Commands

```bash
node tools/check-structure.mjs      # the separation rules
cargo test --workspace              # Rust tests
powershell -ExecutionPolicy Bypass -File tools\qt\build-qt.ps1   # Windows: Qt 6.12.1 from source, once (C:\TexTypeQt)
node tools/check-window.mjs         # Windows: build and test the Qt windows (CMake preset windows; needs cbindgen:
                                    # cargo install cbindgen --locked --version 0.29.4)
MATHCRAFT_MODELS=<dir> cargo test -p mathcraft --test parity   # OCR against the reference results
cargo run -p app -- ocr <image> --models <dir>                 # recognise one image
```

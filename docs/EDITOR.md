# The formula editor on Qt Widgets

Plan for rebuilding the formula editor with the editing core in Rust and the window in C++ on Qt Widgets, replacing
the TypeScript editor and its Tauri window. Measured on `gpui-migration` at e3b801e (2026-12-04). It builds on the
decisions in `DECISIONS.md` (2026-12-02: the editor's look, the LaTeX source, the matrix picker, modules, one command
table; 2026-12-05: Qt Widgets, free LGPL Qt pinned to 6.12.1); the editing rules are `ui/kernel/EDITING.md`.

## 1. What the editor does today

**M**: must work as today after the move. **D**: the owner decided how it is (2026-12-02 rows), built that way.
**X**: dropped.

### 1.1 Editing a formula (`ui/kernel`)

| Feature | Where today | |
|---|---|---|
| Caret stops, one structure table (slot order, vertical, atomic macros, empty-slot kind, Backspace rule), a big operator's operand with caret levels | `stops` `structures` `navigation`, EDITING.md §3-4 | M |
| L-shaped caret, empty-slot marker, selection highlight, tint of the structure holding the caret | `layout/editor-geometry.ts`, `painter.ts`, §5 | M |
| Keys: Left/Right, word moves, Home/End, Tab/Shift+Tab (last cell adds a row), Up/Down, Space exit, Enter, Shift+Enter, Escape | `navigation` `keys`, MathLive keybindings (132), §6.1-6.5, 6.11 | M |
| Mouse: AxMath rectangle hit, double/triple click, drag select, Shift+click; dragging a selection to move it (Ctrl: copy), edge scrolling | `rectHit` `pointer` `selection-drag`, §6.9, 6.12 | M |
| Backspace/Delete at structure edges, empty slots (marker or drop), caret restore after a rewrite | `editor-model/delete.ts`, `restore`, §6.7, 6.8, 6.10 | M |
| Text and math mode at text runs | `text.ts`, §6.6 | M |
| Typing: `\` starts a command (LaTeX mode), smart mode, paired delimiters, leaving scripts/accents/wrappers by typing, upright function names and differentials, input shortcuts | `editor-mathfield` (keyboard-input, mode editors, smartmode), `typing/` | M |
| Candidates under the caret: ranked by frequency (and use), numbered, side by side in cells, ←/→, Tab, number keys | `autocomplete`, `suggestion-popover`, `resources/symbols` | D |
| Bold (bm), italic (Ctrl+click: typing mode), text and background colour on the selection or for what is typed next | `styling`, `FormulaFormattingControls` | D |
| Ctrl+G then a letter: Greek letter (Shift: capital) | `shortcuts/greekLetterHotkeys.ts` | M |
| Undo/redo, in a formula and across rows | `editor/undo.ts`, `history/` | M |
| Chinese input inline; composition committed when focus leaves | today the web view; Qt commits on focus change (IMM32) | M |
| Speakable text, accessibility, keyboard layout tables, macOS text input, MathLive web component API | `formats/atom-to-speakable-text`, `editor/a11y`, `keyboard-layouts`, `public/` | X |

### 1.2 The window (`ui/editor`; on Qt the formula panel, `app/src/panel.rs`)

| Feature | Where today | |
|---|---|---|
| Formula rows: Enter splits, Up/Down between rows, selection and drag across rows, alignment left/centre/right, zoom, scrolling | `editor/row*`, `MathEditor`, `rowsDrag` | M |
| Every control is a module; layout button (Escape ends), drag to any edge, tray removes, reset; the actions (Insert) and the layout button cannot be removed; one dock per edge | `layout/` (`layoutRules.ts` + test) | D |
| Size: Chinese sizes and points; a column shows the short name | `office/EditorWindow`, `fontSizes.ts` | X (2026-12-07: the panel has no size box; a new formula has the text's size at the caret) |
| Formatting: alignment, B, I, colour split buttons (Automatic, nine colours as "A" samples five a row, system picker) | `workspace/FormulaFormattingControls`, `FormulaColorPopover` | D |
| Symbol panel: 12 groups (常用 结构 微积分 矩阵 关系 运算 集合与逻辑 几何 希腊字母 箭头 物理 字体, regrouped 2026-12-07: font commands out of 矩阵, operators and geometry out of 关系), each tab drawn as two symbols of its group with its name as the tooltip, the tabs across the whole width in even rows (12, 6 or 4), symbols and templates at one size at every width; templates drawn by the engine, every card one cell (物理's long expressions two), packed with no gap; rows that scroll sideways on top/bottom | `toolbar/`, `resources/symbols/command-catalogue.json` | D |
| LaTeX source: live apply, preview of an incomplete draft, "LaTeX 环境未闭合", ink-shade colouring, line numbers, bracket pair, completion; Ctrl+\ moves focus; opens where its button is | `source-editor/` (CodeMirror), `EditorWorkspace` | D |
| Right-click menu: Insert matrix, borders then a 5 × 5 grid | `FormulaContextMenu`, `MatrixBuilder` | D |
| Undo/redo module; Cancel and Insert (Ctrl+S; "更新公式" for an edited formula); a message box with the app's reason when an insert fails | `office/EditorWindow` | D (2026-12-07: the panel's inline/display switch, Insert (Enter, Shift+Enter a new line since 2026-12-08; Update for an equation of the document) and close, the numbering toggle right of the LaTeX button for a display formula; Esc back to the document; the reason at the panel's foot) |
| Clipboard: copy/cut as LaTeX (plain text, `application/x-latex`, the multi-row type), paste LaTeX (`$..$`, `\[..\]`, environments, Chinese normalised), copy as MathML | `clipboard/`, `useRowsPointer`, `FormulaField` | M |
| Office round trip: formula in (LaTeX, display, size), inserted rows (several rows joined into `aligned`) or cancel; the window stays open while the app converts; closing with the title bar inserts a changed formula | `editor_window.rs`, `bridge.ts` | D (2026-12-07: the panel follows the caret and shows what it is at; an insert is written by the add-in, which answers how it went; DECISIONS 2026-12-07) |
| Layout kept in the settings file (`layouts["editor"]`: edges, start/end, removed) | `app/src/layouts.rs`, `core/settings` | M, same JSON (the panel's under `layouts["panel"]`) |
| Font profile, Chinese font, exam-zh sign spelling, fraction order | settings and editor store defaults | M |
| Chinese and English texts | `editorStore.language` | D (12-04: the system language, or set by hand) |

### 1.3 Look

| Feature | |
|---|---|
| Layers: palette → roles → elements → shared controls (Button, Box, MenuItem, icons) → one style file per component (rules S12, S13) | D |
| One icon family: 20 icons on a 24-unit grid in `controls/icons.tsx`, LaTeX logo from LM Roman | D |
| States: hover dot screen, on/pressed hatch, the chosen one between brackets; one Box (paper, ink frame, 2 px top rule, square, hard grey offset shadow) | D |
| The source in shades of ink, ruled like the formula rows | D |

Since step 8 the main window is the editor with Copy; after it came recognition and the settings (§3), shown inside the main window since 2026-12-08.

## 2. Size of the work

TypeScript lines today (`ui/kernel/src` 57.0k, `ui/editor/src` 13.9k):

| Part | Lines | What happens |
|---|---|---|
| Parser, atoms, command definitions, mhchem (`kernel/core`, `atoms`, `latex-commands`) | ~13.4k | already Rust (`core/typeset/src/parse`, the command table) |
| Layout engine, render (`layout` minus editor parts, `render`) | ~11.9k | already Rust (`core/typeset`) |
| `latex/` macros and rewrites | 1.3k | already replaced by the command table; exam-zh spelling (77) moves |
| Editing model (`editor-model`: move, delete, arrays, styling) | 4.4k | port |
| Mathfield logic (`editor-mathfield` without its DOM parts) | ~5.0k of 7.0k | port |
| Commands, keybindings, undo (`kernel/editor`) | ~1.1k of 3.6k | port; keyboard layouts, a11y, DOM keys dropped |
| TexType's editing core (`src/*.ts`) | 1.7k | port |
| Smart typing (`typing/`) | 1.6k | port |
| Caret geometry, painter (`layout/editor-geometry.ts`, `painter.ts`) | 0.85k | port into `core/typeset` |
| Formats, web component API, MathLive CSS | 7.0k | dropped (MathML from the Rust writer) |
| Editor window UI (rows 6.4k, clipboard 1.4k, workspace 1.2k, source 1.1k, layout 0.9k, history 0.8k, rest 2.1k) | 13.9k | rows, clipboard and history logic into `core/editing` (Rust); the window rewritten in C++ on Qt Widgets, ~6k lines; clipboard scanning shrinks (the Rust parser reads LaTeX) |

So about 14.6k lines of editing logic are ported (~12k Rust) and the window is rewritten. The Rust `Tree` is
already a literal port of MathLive's atom class (`core/typeset/src/parse/atom.rs`: branches, `first` atoms, parent
links) and writes LaTeX back (`serialize.rs`, `tests/round_trip.rs`), so the model ports onto it without a new data
structure. TexType has almost no editing tests today (`ui/kernel/test` holds engine tests; `ui/editor/test` one
layout test); the regression scripts EDITING.md names were VisualTeX's.

## 3. Architecture

```text
core/typeset     + caret geometry and hit rectangles from the layout (port of editor-geometry.ts, painter.ts)
core/editing     NEW. The editing core, no window: the rows document, caret, selection, keys -> commands,
                 typing, candidates, undo, clipboard text, the display list to draw. Depends on core/typeset.
                 EDITING.md moves here.
app              The Rust side of the app as a library (staticlib): the add-ins' pipe, sessions, conversions,
                 settings, layouts, and the C interface the windows call (app/src/ffi; header written by
                 cbindgen). Tauri leaves at step 8.
ui/window        NEW (README with Owns/Limits). The program: C++ on Qt Widgets, built by CMake. main(), tray,
                 the windows (the editor, the main window, the settings), theme, shared controls, icons,
                 translations.
                 Calls the core only through app's C interface.
CMakeLists.txt   NEW, top level. Builds ui/window and links the Rust app library through Corrosion.
```

- **Editing core.** A literal port first, as the engine was: MathLive's model with its offsets on `Tree`, the mode
  editors, smart mode, TexType's core (`stops`, `structures`, `navigation`, `selection`, `rectHit`, `restore`).
  The window only sends events (`key`, `text`, `pointer`, `command`) and draws what the core returns (layout,
  caret, marker, selection rectangles, candidates). Nothing in `core/editing` knows Qt, so layer 1 tests run it
  directly. Restructuring (e.g. dropping MathLive's offsets) comes after it is proven, with the tests as the net.
- **The C interface.** Narrow and owned by `app/src/ffi`: start and stop the app (the pipe runs on Rust threads),
  an editor handle (new, event in, view out, LaTeX out), the settings and layouts read and written, and the add-in
  requests that need a window (open the editor for a formula, its outcome back). Coarse messages are UTF-8 JSON
  through `core/protocol`'s types; the view is flat C structs (glyph runs: font, glyph, position, size, colour;
  rules; outline paths; caret, marker, selection rectangles; candidates), so a frame copies no strings. Memory
  crosses one way: Rust owns what it returns until the window releases it. Calls from Rust threads reach the window
  by `QMetaObject::invokeMethod` (queued); Qt owns the main thread.
- **Command table.** The catalogue (`command-catalogue.json`: 494 rows, 439 commands; frequencies; previews) moves
  into `Command::editor` (already in the table's design, empty today). The candidates, the symbol panel tabs and
  templates, the source completion and colouring, and the Ctrl+G letters all read the table. Which tab shows
  what in which order (the common and calculus lists) stays the window's arrangement. The JSON files are deleted
  at the switch; until then they are generated from the table so the TypeScript editor keeps working.
- **Theme.** `ui/window/src/theme/palette.h` is the only place a literal colour is written (today's light palette
  from `tokens.css`); `roles.h` names what each colour, pattern, line and size is for; components read roles only.
  `controls/`: `Button` (every state), `FloatingBox` (everything that floats), `MenuItem`, `Icons`. The controls
  paint themselves with `QPainter` (the dot screen and the hatch as brush patterns, the hard offset shadow, square
  corners); no Qt style sheets. Standard widgets that remain (the source text box, scroll bars) use the Fusion style
  with our palette, the same on Windows and the Mac. `tools/check-structure.mjs` checks the C++ form of S12/S13:
  literal colours only in `palette.h`, SVG icons only through `Icons`, shadows and floating windows only in
  `FloatingBox`, no `setStyleSheet`.
- **Language** (decision 2026-12-04: windows, add-ins and messages follow the system language, or the language set
  by hand: follow the system, Chinese, English). `core/settings` has `language` (`system` | `zh` | `en`, default
  `system`, written only when set). The windows' texts are written in English in the code, each through `tr()`;
  `lupdate` collects them into `ui/window/translations/textype_zh_CN.ts`, edited with Qt Linguist, and `lrelease`
  builds the `.qm` file the program loads with `QTranslator`, together with Qt's own translations (`qtbase_zh_CN`)
  for the standard texts. The program loads Chinese for `zh`, none for `en`, and for `system` Chinese when Windows
  shows Chinese. Checks: no visible string literal outside `tr()` in `ui/window`, and no unfinished entry in the
  `.ts` file. `app/src/sessions/reasons.rs` takes the resolved language. The add-ins (`hosts/windows/Shared/Texts.cs`)
  read it from the settings the app sends them (`GetSettings`); their ribbon asks for its texts (getLabel,
  getScreentip, getTitle), so a change shows as soon as the add-in has the settings. The setting is changed in the
  settings' general section; it applies when the program starts again.
- **Main window.** The editor with Copy, without the size (an add-in's: the size the formula goes into the document
  at), and two modules more: recognition (`ui/window/src/recognition`, in the formula panel too since 2026-12-07: a screen
  region picked over every screen's picture, an image file, the clipboard's image or an image pasted into the
  formula; the rows recognised go in at the caret as a paste of rows; while it runs the button is off, with no message) and
  the settings button. Recognition runs in the app (`app/src/recognition.rs`, `core/mathcraft`) on its threads; the answer comes back queued. Without the
  models it says so and opens the settings at recognition. The program has one recognizer, one recognition at a time; its answer goes to the window that asked. The settings (`ui/window/src/settings`) show in the main window in the formula's place (Back brings the formula
  again) and write each choice to the settings file at once, reading the file again first; the program hands the input
  switches (the Input section's two rows: what is converted as typed, what the caret leaves by itself) to both windows
  at once; its add-ins page (Windows) shows the
  registration of each host's add-in (Word, PowerPoint, WPS Writer, WPS Presentation) and repairs one host at a time
  with the code the installer runs (`app/src/install.rs`). The main window
  keeps its own layout (`main`), the add-ins' window its own (`editor`).
- **Icons.** The 20 icons' path data is copied once from `icons.tsx` into `ui/window/assets/icons/*.svg` (24-unit
  viewBox, one solid fill), compiled into the program as Qt resources and drawn with `QSvgRenderer`, tinted by a
  role. A colour icon's bar is a second shape tinted with the colour it applies. Bold, italic and the two colours are
  type rather than icons (changed 2026-12-07 at the owner's request): Garamond letters (EB Garamond outlines), the font
  colour's A over a thin rule in its colour, the background's A on a solid chip in its colour (a faint tint of the ink
  when none is chosen; on a dark chip the A takes the paper's colour); the background colours' menu shows chips. They
  are narrower than the square icons (18 by 24 units), so their buttons sit closer.
- **Formula field.** A `QWidget` that paints the core's view (`core/typeset/src/view.rs`, the list the SVG pictures
  are written from too) in `paintEvent`: every glyph as its outline from the engine's outline tables (a
  `QPainterPath` per outline, read once), rules with `fillRect`, Chinese and other system-font text with `QFont`,
  contour ovals; caret geometry from `core/typeset/src/geometry.rs`. Outlines rather than font files: the field and
  the pictures are one drawing, and no font file or font name is involved.
  Keys and input methods through `keyPressEvent`, `inputMethodEvent` and `inputMethodQuery` (the candidate window
  follows the caret rectangle). On a focus change Qt commits the composition on Windows; on the Mac it drops it,
  so the Mac build adds the commit.
- **LaTeX source.** `QTextEdit` (undo, selection, input methods, scrolling; not `QPlainTextEdit`, which ignores
  a fixed line height) with a `QSyntaxHighlighter` in shades of the ink, line numbers painted beside the code as in
  Qt's Code Editor example (no rules between the lines, no indentation guides, no line beside the numbers: they
  crossed the code; changed 2026-12-06 at the owner's request), the bracket pair as extra selections, the completion
  list in a `FloatingBox`. Reading the source back, a draft's completeness and preview, the completions and the
  indentation are `core/editing/src/source`.
- **Clipboard.** `QMimeData` with plain text, `application/x-latex`, the multi-row type and MathML; Qt registers
  the custom formats with Windows.
- **The panel for the add-ins** (2026-12-07, replacing the window opened per formula). What it does beyond the
  decision: the switch is preset from the caret (display in an empty paragraph, inline elsewhere; the
  numbered-equation button presets display and numbered), display chosen again keeps the number and inline has none;
  on an equation of the document it shows that equation to edit, with neither control (a caret at a Word equation's
  start or end is on it where Word types into the equation there, which Word tells by its own Insert Equation command
  being off; WPS tells nothing, so there it is in the text), and the user's own formula comes back when the caret leaves it; a written new formula empties it; an inline Word equation stays inline also
  alone in its paragraph (WPS makes it display, its rule kept); Esc, a written insert and the shortcut in the panel
  give the document the focus back; a press on its empty places moves it, its edges resize it (it has no frame of the
  system's: they answer Windows' hit test, `src/controls/window_edges.cpp`). Hidden at start; an add-in's
  `panel` request shows it for that host window: owned by it (a transient parent over the foreign window), placed
  in physical pixels under the caret's line (above it near the screen's foot; under the window's middle when the host
  gives no caret position) when it appears, brought to the front when the user opened it (briefly topmost; Win32
  calls on `winId()`). While open, each caret move the add-in sends shows what the caret is at, and moves the panel
  only when the caret's line is under it: then just under that line (above it near the screen's foot), its left edge
  kept. A move without a caret position (the caret out of view) leaves it; a panel off the host window is never in
  the way. Scrolling is no caret move, so the panel stays while the user scrolls; a jump (Page Down, Ctrl+End, a
  click elsewhere) moves it only when the new line is under it. Measured 2026-12-07: WPS tells a selection change
  while the user types (about two per burst) and none for scrolling; Word tells none for typing, so its add-in reads
  where the caret is in the text every 150 ms while the panel is open (`PanelSession`'s caret watch); Word's system
  caret is not used, as it moves when the document scrolls. Both give the caret's line (Window.GetPoint, WPS 12.1
  too). A move after 150 ms without one (a click) is followed at once, moves closer together (typing, a drag) once the
  caret rests 150 ms; the panel's requests (in order) and the inserts' `writeFormula` take turns on one connection the add-in keeps open. Measured 2026-12-07 in
  Word: from the selection change to the panel painted 26-37 ms (before: about 320 ms, the rest and the watch telling
  the same click again); Word's export of the equation (WordOpenXML) is 13-21 ms of it. An insert, from Insert pressed to the panel told it is written: Word equation
  59-76 ms, numbered 135 ms, MathType object 53-91 ms (before: 78-230 ms; a connection opened per insert and the
  target released in a call of its own behind Word's redrawing). The rest is Word's: InsertXML 28-36 ms, the caret
  moved out of an inline equation about 25 ms, a numbered one's break check and number update 75 ms, the page setup
  a MathType display equation reads 21 ms. Each add-in keeps one `panelWait` open on its own connection; Insert, Esc and the
  close button answer the wait of the host the panel works for, and the add-in writes the insert and says how it
  went with its next wait. Esc, a written insert and the shortcut in the panel give the host window the foreground
  back (TexType hands it on; the add-in cannot take it while TexType is in front). The shortcut is registered with Windows only while a host window or the panel is in front
  (a foreground hook; the host by its process, or by its program: WPS runs its add-ins in another process;
  `src/program/hotkey.cpp`).
- **Qt itself.** Qt 6.12.1 (LGPLv3), modules Core, Gui, Widgets, Svg, and Linguist's tools for the build; built from
  the source archives (SHA-256 pinned) by `tools/qt/build-qt.ps1`, shared libraries, release. Patches to Qt, if any,
  live in `tools/qt/patches/` and are applied by that script. Packaging ships the Qt DLLs and plugins it needs
  (Core, Gui, Widgets, Svg, the Windows platform plugin, the SVG image plugin; about 8 MB compressed) beside the
  program, never pinned by hash, with Qt's licence and notices and the offer of the exact source (the archives,
  the patches, the build script). The licence agreement allows replacing and reverse engineering the Qt parts
  (written with the installer). No QML, Qt Quick, or GPL-only or paid parts.
- **Build.** `cmake --preset windows` then `cmake --build`; CMake finds Qt by `CMAKE_PREFIX_PATH`, builds the Rust
  `app` library through Corrosion (Cargo underneath, the same workspace, lock file and toolchain 1.96.0), and the
  C header through cbindgen. `npm run check` adds the C++ build and its tests on Windows. Cargo alone still builds
  and tests the core crates on every platform.
- **Tauri and the web UI.** Removed at step 8: the program is `ui/window` (TexType.exe), the app's service its
  library. `ui/kernel`, `ui/editor`, `ui/app-ui`, Vite, React, CodeMirror, `@tauri-apps/cli`, `tauri`, WebView2,
  `tools/typeset-compare` and the recording tools went with it; the engine's data moved to `core/typeset/data` and
  `core/editing/data`, and the sessions recorded from the TypeScript editor stay in `testing/corpus` as expected
  results. Packaging is the packaging folder (`npm run package`: the program, the Qt libraries, the C++ runtime,
  the notices, the bundled fonts, ONNX Runtime and the add-ins) and the NSIS installer made from it
  (`npm run installer`, installer/windows).

## 4. Steps

Each step ends with a build in `claude-work\textype-editor\` the owner can open (the standalone editor window,
with a box to open any LaTeX) and a page in `claude-work\TexType-review\` comparing it with today's editor.

| Step | Work | The owner sees | Checks |
|---|---|---|---|
| 0 | Qt 6.12.1 built from source; top-level CMake and the GitHub check with a cached Qt; `ui/window` with theme, `Button`, `FloatingBox`, `MenuItem`, the 20 icons; translations with `tr()`; the `language` setting, read by `reasons.rs` and the add-ins | a window with every control in every state, in Chinese and English; `editor-step0.html` beside today's | `npm run check` with the C++ build; C++ S12/S13 and `tr()` checks; QtTest (offscreen): every icon and state draws |
| 1 | Formula field, read only: corpus formulas in both font profiles; caret geometry ported into `core/typeset`; the C interface (Corrosion, cbindgen) with the view | `editor-1.html`: Qt field next to today's editor, cm and newtx, 100 % and 150 % | the view matches `render_engine_svg`; caret geometry equals the TypeScript engine's (dumped by `tools/typeset-compare`) on every corpus formula; offscreen pictures of the field |
| 2 | `core/editing` A: model, stops, structures, navigation, selection, hit test, restore; recording tool | a build to click and arrow through any formula with the L caret and selection | EDITING.md §8 invariants on all corpus formulas; recorded caret walks and clicks replay identically |
| 3 | `core/editing` B: typing, LaTeX mode, smart mode, smart typing, delete, arrays, styling, undo; input methods | a build to type formulas (Chinese in `\text` too) | recorded typing sessions replay identically (LaTeX, selection, caret after every event); generated random sessions; QtTest input-method events (preedit, commit, focus change) |
| 4 | Catalogue into the command table; candidates box; Ctrl+G letters | candidates as decided (cells, numbers, ←/→); a page of candidate lists, today vs now | every catalogue row's template parses and draws; candidate lists for all recorded prefixes identical |
| 5 | Rows: split, join, Up/Down, selection and drag across rows, alignment, zoom, scrolling; clipboard; history | the full formula area | recorded row sessions replay; clipboard round trips (copy then paste gives the same rows); MathML copy from the Rust writer |
| 6 | Modules and docking (`layoutRules` port with its test), layout editing, tray, reset; size, alignment, formatting with colour menus, undo/redo, Cancel/Insert, symbol panel (one painted grid), right-click menu with the matrix picker | the complete window; `editor-6.html`: every module on every edge, menus open, next to today's | QtTest: drags, tray, reset, persistence round trip with today's `layouts` JSON; menus; insert outcome |
| 7 | LaTeX source dock: colouring, line numbers, bracket pair, completion from the table, live apply, draft preview, Ctrl+\, placement rule | the source dock as decided | QtTest: live apply, draft states, completion lists, placement on each edge |
| 8 | The program on Qt: tray, single instance, editor window for the add-ins, layouts; test door; Office e2e off CDP; packaging folder with the Qt libraries and notices; remove Tauri and the web UI; docs (ARCHITECTURE, SOURCES, README files, zh) | TexType in Word, PowerPoint, WPS with the new editor; owner tries Chinese input | all Office e2e (Word full, mathtype, convert, types, budgets; PowerPoint; WPS); screenshots cm/newtx at display scale; open-to-first-frame in budgets |

Steps 2 and 3 are the port of the editing core. Where today's editor has a bug the owner wants fixed, or the
port follows LaTeX or a decision instead, the replay lists the session as a known difference with its reason, and
the owner sees it on a page before the expected result changes (as with the command table).

Mac: Qt 6.12 runs on macOS 14.4 and later; the Mac build (input-method commit on focus change, clipboard formats,
window activation, Office hosts) follows after Windows passes step 8; it is not in the estimate.

## 5. Tests

**Layer 1, no window** (`cargo test -p typeset -p editing`):

- *Recorded sessions.* `tools/editing-record` (Node, built-in modules) runs today's editor page (built with a stub
  bridge) in headless Edge on the PC or Chromium on the VPS, feeds key, text and pointer events through the
  DevTools protocol (test tooling only), and stores after every event the rows' LaTeX, the selection (MathLive
  offsets: the Rust tree has the same atoms in the same order, as the parser's checkpoint compared), the caret
  geometry, the mode and the candidates shown: `testing/corpus/editing/*.jsonl`. Sessions: one script per
  EDITING.md rule (§6.1-6.12), walks of every stop and a click on every caret of the corpus formulas
  (`testing/corpus/tex-layout`), typing at every stop, and generated random sessions from a fixed seed. The Rust
  core replays each session and must match after every event. Once the TypeScript editor is removed the stored
  sessions stay as expected results, as the 2,264 pictures did.
- *Invariants* of EDITING.md §8 on every corpus formula, written as Rust tests.
- *Table data*: every editor entry's template parses and draws; previews; candidate ranking.
- *Clipboard text*: copied rows read back as the same rows; pasted wrappers.

**Layer 2, Qt windows without a screen** (QtTest, `QT_QPA_PLATFORM=offscreen`, run by CTest). Open the window with
a formula; `QTest::keyClicks`, `QTest::mouseClick` at positions from the core's geometry, `QInputMethodEvent` for
preedit, commit and focus change. Assert on the core's state, on widget geometry (modules per edge, a drag into the
tray, reset, layout saved and read again, menus opening and closing, the matrix picker inserting, the source dock's
place, Insert sending the outcome, the message for a refused insert) and, because the offscreen platform draws,
on pictures (`QWidget::grab`) where looks matter; the window opened in Chinese and in English. Only the program's
own events, never global input.

**Layer 3, real windows, at milestones** (steps 0, 1, 6, 8):

- Screenshots of the release build in both font profiles at 100 % and at the display's scale, captured from our
  own window only (`PrintWindow`), put on a review page next to today's.
- Chinese input by the owner: Microsoft Pinyin, focus moved mid-composition.
- Office e2e (`hosts/windows/tests/Office`). Today `editor-page.mjs` drives the WebView2 page through CDP. After the
  switch: a **test door on the app's pipe**. `core/protocol` gets editor test messages (state: the open formula,
  the rows' LaTeX, caret; keys: a keystroke string; text; press: a module or button by id; close). The app serves
  them only when started with `--test-door` (the e2e runner starts it so); the window performs them through its
  own event path (the key events, the input-method event, the button's action), the same path a real key or click
  takes. `editor-page.mjs` becomes a pipe client with the same methods (`type`, `key`, `end`, `enter`, `down`,
  `value`, `openFormula`, `button`), so `e2e.mjs`, `e2e-slides.mjs` and `budgets.mjs` barely change.

## 6. Estimate

At the pace of phase 1 and phase 2 (the owner reviewing pages), working days:

| Step | 0 | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Total |
|---|---|---|---|---|---|---|---|---|---|---|
| Days | 3-5 | 1-2 | 3-4 | 3-5 | 2-3 | 2-3 | 3-4 | 1-3 | 2-3 | 22-33 (5-7 weeks) |

Steps 2-3 and 4 can overlap with 0-1 (core work needs no window). Steps 0 and 1 carry the one-time setup (Qt build,
CMake, the translation flow; Corrosion and the C interface). The window steps (6, 7) depend most on the owner's looks.

## 7. Risks

- Two languages: the window in C++, the core in Rust. The C interface is kept narrow and owned in one file on each
  side; the core never calls Qt.
- Qt is frozen at 6.12.1: after its free fixes end (about April 2027) a Qt fix we need is ours to port into
  `tools/qt/patches/`. Its source must then be offered with the patch.
- Windows input methods: Qt commits on focus change (IMM32; TSF input methods through CUAS). An unconfirmed report
  blames Qt's IME context handling for third-party Chinese TSF input methods stopping now and then; only Microsoft
  Pinyin is tested here.
- The dot screen, the hatch and the hard offset shadow are painted by our controls (`QBrush` patterns); proven in
  step 0.
- The recorded sessions follow today's editor, its bugs included; the known-differences list keeps them visible.
  Timer-based repairs of the web page (focus guards, frame delays) have no counterpart; sessions record only the
  settled state after each event.
- The arena `Tree` only grows; edits rebuild or compact it. A 30-row aligned formula parses in 2.0 ms and lays out
  in 5.9 ms, so a relayout per edit stays well under a frame.
- No step between: Office uses the old editor until step 8, and then the new one.
- The build needs Visual Studio 2022, CMake and Ninja (from Visual Studio) and the Qt build on each build machine;
  the GitHub checks get a cached Qt build.

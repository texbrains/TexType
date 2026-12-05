# The formula editor on GPUI

Plan for rebuilding the formula editor in Rust on GPUI, replacing the TypeScript editor and its Tauri window.
Measured on `gpui-migration` at e3b801e (2026-12-04). It builds on the decisions of 2026-12-02 in `DECISIONS.md`
(GPUI, the editor's look, the LaTeX source, the matrix picker, modules, one command table); the editing rules are
`ui/kernel/EDITING.md`.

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
| Chinese input inline; composition ended when focus leaves | GPUI field + `ime.rs` fix (prototype, 12-04) | M |
| Speakable text, accessibility, keyboard layout tables, macOS text input, MathLive web component API | `formats/atom-to-speakable-text`, `editor/a11y`, `keyboard-layouts`, `public/` | X |

### 1.2 The window (`ui/editor`, `app/src/editor_window.rs`)

| Feature | Where today | |
|---|---|---|
| Formula rows: Enter splits, Up/Down between rows, selection and drag across rows, alignment left/centre/right, zoom, scrolling | `editor/row*`, `MathEditor`, `rowsDrag` | M |
| Every control is a module; layout button (Escape ends), drag to any edge, tray removes, reset; Insert and the layout button cannot be removed; one dock per edge | `layout/` (`layoutRules.ts` + test) | D |
| Size: Chinese sizes and points; a column shows the short name | `office/EditorWindow`, `fontSizes.ts` | M |
| Formatting: alignment, B, I, colour split buttons (Automatic, nine colours as "A" samples five a row, system picker) | `workspace/FormulaFormattingControls`, `FormulaColorPopover` | D |
| Symbol panel: 9 tabs (常用 结构 微积分 矩阵 关系 希腊字母 箭头 物理常用 集合与逻辑), templates drawn by the engine, 35 px buttons, rows that scroll sideways on top/bottom | `toolbar/`, `resources/symbols/command-catalogue.json` | D |
| LaTeX source: live apply, preview of an incomplete draft, "LaTeX 环境未闭合", ink-shade colouring, line numbers, bracket pair, completion; Ctrl+\ moves focus; opens where its button is | `source-editor/` (CodeMirror), `EditorWorkspace` | D |
| Right-click menu: Insert matrix, borders then a 5 × 5 grid | `FormulaContextMenu`, `MatrixBuilder` | D |
| Undo/redo module; Cancel and Insert (Ctrl+S; "更新公式" for an edited formula); a message box with the app's reason when an insert fails | `office/EditorWindow` | M |
| Clipboard: copy/cut as LaTeX (plain text, `application/x-latex`, the multi-row type), paste LaTeX (`$..$`, `\[..\]`, environments, Chinese normalised), copy as MathML | `clipboard/`, `useRowsPointer`, `FormulaField` | M |
| Office round trip: formula in (LaTeX, display, size), inserted rows (several rows joined into `aligned`) or cancel; the window stays open while the app converts; closing with the title bar inserts a changed formula | `editor_window.rs`, `bridge.ts` | M |
| Layout kept in the settings file (`layouts["editor"]`: edges, start/end, removed) | `app/src/layouts.rs`, `core/settings` | M, same JSON |
| Font profile, Chinese font, exam-zh sign spelling, fraction order | settings and editor store defaults | M |
| Chinese and English texts | `editorStore.language` | D (12-04: the system language, or set by hand) |

### 1.3 Look

| Feature | |
|---|---|
| Layers: palette → roles → elements → shared controls (Button, Box, MenuItem, icons) → one style file per component (rules S12, S13) | D |
| One icon family: 20 icons on a 24-unit grid in `controls/icons.tsx`, LaTeX logo from LM Roman | D |
| States: hover dot screen, on/pressed hatch, the chosen one between brackets; one Box (paper, ink frame, 2 px top rule, square, hard grey offset shadow) | D |
| The source in shades of ink, ruled like the formula rows | D |

Tauri hosts only two pages today: the editor window and an empty main window (`ui/app-ui/src/index.ts` writes
"TexType"). There are no recognition or settings screens yet.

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
| Editor window UI (rows 6.4k, clipboard 1.4k, workspace 1.2k, source 1.1k, layout 0.9k, history 0.8k, rest 2.1k) | 13.9k | rewrite in GPUI, ~8k Rust; clipboard scanning shrinks (the Rust parser reads LaTeX) |

So about 14.6k lines of editing logic are ported (~12k Rust) and the window is rewritten. The Rust `Tree` is
already a literal port of MathLive's atom class (`core/typeset/src/parse/atom.rs`: branches, `first` atoms, parent
links) and writes LaTeX back (`serialize.rs`, `tests/round_trip.rs`), so the model ports onto it without a new data
structure. TexType has almost no editing tests today (`ui/kernel/test` holds engine tests; `ui/editor/test` one
layout test); the regression scripts EDITING.md names were VisualTeX's.

## 3. Architecture

```text
core/typeset     + caret geometry and hit rectangles from the layout (port of editor-geometry.ts, painter.ts)
core/editing     NEW. The editing core, no window: the rows document, caret, selection, keys -> commands,
                 typing, candidates, undo, clipboard text. Depends on core/typeset only.
                 EDITING.md moves here.
ui/window        NEW (README with Owns/Limits). The app's windows on GPUI: theme, shared controls,
                 texts, module layout, the editor window (later the main window).
                 Depends on core/editing, core/typeset, core/settings, core/protocol.
app              opens ui/window; shell.rs and editor_window.rs become GPUI; Tauri leaves.
```

- **Editing core.** A literal port first, as the engine was: MathLive's model with its offsets on `Tree`, the mode
  editors, smart mode, TexType's core (`stops`, `structures`, `navigation`, `selection`, `rectHit`, `restore`).
  The window only sends events (`key`, `text`, `pointer`, `command`) and draws what the core returns (layout,
  caret, marker, selection rectangles, candidates). Nothing in `core/editing` knows GPUI, so layer 1 tests run it
  directly. Restructuring (e.g. dropping MathLive's offsets) comes after it is proven, with the tests as the net.
- **Command table.** The catalogue (`command-catalogue.json`: 494 rows, 439 commands; frequencies; previews) moves
  into `Command::editor` (already in the table's design, empty today). The candidates, the symbol panel tabs and
  templates, the source completion and colouring, and the Ctrl+G letters all read the table. Which tab shows
  what in which order (the common and calculus lists) stays the window's arrangement. The JSON files are deleted
  at the switch; until then they are generated from the table so the TypeScript editor keeps working.
- **Theme.** `ui/window/src/theme/palette.rs` is the only place a literal colour is written (today's light palette
  from `tokens.css`); `roles.rs` names what each colour, pattern, line and size is for; components read roles only.
  `controls/`: `Button` (every state), `Box` (everything that floats), `MenuItem`, `icons`. The dot screen and the
  hatch are painted by the controls. `tools/check-structure.mjs` gets the Rust form of S12/S13: literal colours only
  in `palette.rs`, SVG icons only through `icons.rs`, floating layers only through `Box`.
- **Language** (decision 2026-12-04: windows, add-ins and messages follow the system language, or the language set
  by hand: follow the system, Chinese, English). `core/settings` gets `language` (`system` | `zh` | `en`, default
  `system`). The app resolves it once per request or window (`system`: Windows' UI language, as `reasons.rs` reads it
  today) and hands the result on. The GPUI window has its texts in both languages from the start, in one place
  (`ui/window/src/texts.rs`, one entry per text with its Chinese and English, as the add-ins' `Texts.cs`); no other
  file writes a visible text (a structure check). `app/src/sessions/reasons.rs` takes the resolved language instead
  of asking Windows. The add-ins (`hosts/windows/Shared/Texts.cs`, today `CurrentUICulture`) read it from the
  settings the app already sends them (`GetSettings`); `system` keeps Windows' UI language there; a changed
  language reaches the ribbon when Office loads it next. The setting
  is changed in the settings screen (GPUI, built with the main window); until that exists, in the settings file.
- **Icons.** The 20 icons' path data is copied once from `icons.tsx` into `ui/window/assets/icons/*.svg` (24-unit
  viewBox, one solid fill) and drawn with GPUI's `svg()`, tinted by a role. A colour icon's bar is a second shape
  tinted with the colour it applies.
- **Formula field.** A GPUI element that paints the engine's shipped layout (glyphs from our fonts, rules, outline
  paths), as the prototype does, with the caret geometry from `core/typeset`, and takes keys and IME through
  `EntityInputHandler` (prototype `src/ime.rs`: composition completed on blur).
- **LaTeX source.** First choice gpui-component's code editor (prototype: works with syntect), coloured from our own
  tokenizer and the table, not a TeX grammar. If it cannot draw the ruled lines, the bracket frame or our completion
  box, our own element (a multi-line field on the same input handler).
- **Opening it for an add-in.** `editor_window::edit(input, accept)` keeps its signature, so `sessions` does not
  change. GPUI owns the main thread; the pipe's tokio runtime runs on a thread of its own and asks the window
  through a channel. The window is made hidden at start, shown for a formula, brought to the front (briefly
  topmost, after the add-in's AllowSetForegroundWindow, as today), hidden after insert or cancel. A failed insert
  shows the app's reason; closing with the title bar inserts a changed formula (a direct call now, no 5 s wait).
- **Toolchain.** gpui-kit 0.12 needs Rust ≥ 1.97; TexType pins 1.96.0. The whole workspace moves to 1.100.1 (the
  prototype's), in one commit with whatever new Clippy lints ask. One toolchain and one lock file; a second
  workspace only for the window would split builds and tests.
- **GPUI itself.** `gpui-kit = "=0.12.0"` (Apache-2.0; gpui-pre 0.3.15 and gpui-component), exact versions,
  upgraded on purpose. No Zed GPL crates. The prototype's GPUI patch (software rendering and scale switches) is a
  test aid and stays out of the product.
- **Tauri and the web UI.** The TypeScript editor stays the one Office uses until step 8: one process cannot run
  Tauri's and GPUI's event loops together. At step 8 the app runs GPUI only and `ui/kernel`, `ui/editor`,
  `ui/app-ui`, Vite, React, CodeMirror, `@tauri-apps/cli`, `tauri`, WebView2, `tools/typeset-compare` and the
  recording tool's page build are removed. The main window, recognition and settings screens are built in GPUI
  when their turn comes; nothing new is built in Tauri. Packaging (Tauri's NSIS/DMG bundler) is replaced when the
  installer is made; until then builds are a folder with the exe and its assets.

## 4. Steps

Each step ends with a build in `claude-work\textype-editor\` the owner can open (the standalone editor window,
with a box to open any LaTeX) and a page in `claude-work\TexType-review\` comparing it with today's editor.

| Step | Work | The owner sees | Checks |
|---|---|---|---|
| 0 | Rust 1.100.1 for the workspace; `ui/window` crate with gpui-kit; theme, `Button`, `Box`, `MenuItem`, the 20 icons; `texts.rs`; the `language` setting, read by `reasons.rs` and the add-ins | a window with every control in every state, in Chinese and English; `gpui-style.html` beside today's | `npm run check`; Rust S12/S13 checks; headless: every icon and state draws |
| 1 | Formula field, read only: corpus formulas in both font profiles; caret geometry ported into `core/typeset` | `editor-1.html`: GPUI field next to today's editor, cm and newtx, 100 % and 150 % | the field's display list matches `render_engine_svg`; caret geometry equals the TypeScript engine's (dumped by `tools/typeset-compare`) on every corpus formula |
| 2 | `core/editing` A: model, stops, structures, navigation, selection, hit test, restore; recording tool | a build to click and arrow through any formula with the L caret and selection | EDITING.md §8 invariants on all corpus formulas; recorded caret walks and clicks replay identically |
| 3 | `core/editing` B: typing, LaTeX mode, smart mode, smart typing, delete, arrays, styling, undo; IME | a build to type formulas (Chinese in `\text` too) | recorded typing sessions replay identically (LaTeX, selection, caret after every event); generated random sessions |
| 4 | Catalogue into the command table; candidates box; Ctrl+G letters | candidates as decided (cells, numbers, ←/→); a page of candidate lists, today vs now | every catalogue row's template parses and draws; candidate lists for all recorded prefixes identical |
| 5 | Rows: split, join, Up/Down, selection and drag across rows, alignment, zoom, scrolling; clipboard; history | the full formula area | recorded row sessions replay; clipboard round trips (copy then paste gives the same rows); MathML copy from the Rust writer |
| 6 | Modules and docking (`layoutRules` port with its test), layout editing, tray, reset; size, alignment, formatting with colour menus, undo/redo, Cancel/Insert, symbol panel, right-click menu with the matrix picker | the complete window; `editor-6.html`: every module on every edge, menus open, next to today's | headless window tests: drags, tray, reset, persistence round trip with today's `layouts` JSON; menus; insert outcome |
| 7 | LaTeX source dock: colouring, line numbers, bracket pair, completion from the table, live apply, draft preview, Ctrl+\, placement rule | the source dock as decided | headless: live apply, draft states, completion lists, placement on each edge |
| 8 | App on GPUI: `shell.rs`, `editor_window.rs`, `layouts.rs`; test door; Office e2e off CDP; remove Tauri and the web UI; docs (ARCHITECTURE, SOURCES, README files, zh) | TexType in Word, PowerPoint, WPS with the new editor; owner tries Chinese input | all Office e2e (Word full, mathtype, convert, types, budgets; PowerPoint; WPS); screenshots cm/newtx at display scale; open-to-first-frame in budgets |

Steps 2 and 3 are the port of the editing core. Where today's editor has a bug the owner wants fixed, or the
port follows LaTeX or a decision instead, the replay lists the session as a known difference with its reason, and
the owner sees it on a page before the expected result changes (as with the command table).

Mac: GPUI runs there, but the Mac build (IME, clipboard formats, window activation, Office hosts) follows after
Windows passes step 8; it is not in the estimate.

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

**Layer 2, GPUI headless windows** (`cargo test -p window`, gpui-pre's `test-support`: `TestAppContext`,
`VisualTestContext`). Most editor checks: open the window with a formula, `simulate_keystrokes`, `simulate_input`,
`simulate_click` at positions from the core's geometry, IME through the window's input handler (mark, commit,
focus change). Assert on the core's state and on element bounds: modules per edge, a drag into the tray, reset,
layout saved and read again, menus opening and closing, the matrix picker inserting, the source dock's place,
Insert sending the outcome, the message for a refused insert; the window opened in Chinese and in English (every
text entry has both). Only the app's own events, never global input. On
Windows GPUI's test platform draws no pixels (its screenshot platform is macOS only), so looks belong to layer 3.

**Layer 3, real windows, at milestones** (steps 0, 1, 6, 8):

- Screenshots of the release build in both font profiles at 100 % and at the display's scale, captured from our
  own window only (`PrintWindow`, the prototype's `tools/capture.ps1`), put on a review page next to today's.
- Chinese input by the owner: Microsoft Pinyin (and Sogou if installed), focus moved mid-composition.
- Office e2e (`hosts/windows/tests/Office`). Today `editor-page.mjs` drives the WebView2 page through CDP. After the
  switch: a **test door on the app's pipe**. `core/protocol` gets editor test messages (state: the open formula,
  the rows' LaTeX, caret; keys: a keystroke string; text; press: a module or button by id; close). The app serves
  them only when started with `--test-door` (the e2e runner starts it so); the window performs them through its
  own dispatch (`dispatch_keystroke`, the input handler, the button's action), the same path a real key or click
  takes. `editor-page.mjs` becomes a pipe client with the same methods (`type`, `key`, `end`, `enter`, `down`,
  `value`, `openFormula`, `button`), so `e2e.mjs`, `e2e-slides.mjs` and `budgets.mjs` barely change.

## 6. Estimate

At the pace of phase 1 and phase 2 (agents in parallel, the owner reviewing pages), working days:

| Step | 0 | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Total |
|---|---|---|---|---|---|---|---|---|---|---|
| Days | 1-2 | 1 | 3-4 | 3-5 | 2-3 | 2-3 | 3-4 | 2-4 | 2-3 | 19-29 (4-6 weeks) |

Steps 2-3 and 4 can overlap with 0-1 (core work needs no window). The window steps (6, 7) depend most on the
owner's looks and are the least certain. The earlier estimate for the same work (phases 3, 4 and 6 of the GPUI
plan, one person) was 12-17 weeks.

## 7. Risks

- GPUI is pre-1.0 (gpui-pre releases weekly). Exact versions; an upgrade is its own change.
- Windows IME: zed#56327 (keys reaching the app during composition) did not occur with Microsoft Pinyin; other
  input methods are untested. The focus-loss fix is ours.
- The source editor: gpui-component's editor may not take our ruled look and completion box; then our own element
  (+2-3 days in step 7).
- The dot screen, the hatch and the hard offset shadow have no CSS here; the controls paint them (proven in step 0).
- The recorded sessions follow today's editor, its bugs included; the known-differences list keeps them visible.
  Timer-based repairs of the web page (focus guards, frame delays) have no counterpart; sessions record only the
  settled state after each event.
- The arena `Tree` only grows; edits rebuild or compact it. A 30-row aligned formula parses in 2.0 ms and lays out
  in 5.9 ms, so a relayout per edit stays well under a frame.
- No step between: Office uses the old editor until step 8, and then the new one.
- Custom clipboard formats (MathML, the multi-row type) need Win32 calls beside GPUI's text clipboard.
- DirectWrite reads "Italic"/"Bold" in our font family names as styles; the field resolves faces by style or the
  fonts are renamed (step 1).

## 8. Decisions for the owner

1. Toolchain and dependency: the whole repository moves to Rust 1.100.1, and gpui-kit 0.12 (Apache-2.0) is added
   (`ui/window`). Yes / no.
2. The editing core is ported literally first and proven by sessions recorded from today's editor; behaviour
   changes come after, each shown on a page first. Yes / no.
3. The switch is one step (8): Office keeps today's editor until the new one is complete, then Tauri and the web UI
   are removed. Standalone builds before that. Yes / no.
4. The main window after the switch: the same editor with Copy instead of Insert, or an empty window until the
   main window is planned?

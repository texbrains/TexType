# The windows (Qt Widgets)

**Owns**

- the app's windows, written in C++ on Qt Widgets (docs/EDITOR.md): the theme, the shared controls, the icons,
  the texts, the formula field (read only: it draws the engine's view), the formula rows being edited (core/editing's
  rows: caret, markers, selection, candidates, the mouse, the clipboard; `src/formula`), the module layer
  (`src/layout`), the editor (the formula panel and the main window) and its controls (`src/editor`), the LaTeX source dock (`src/source`: a
  `QTextEdit`, as the plain text box ignores a fixed line height)
- the program (`program/main.cpp`, `src/program`): TexType.exe starts the app's service behind the add-ins, keeps one
  copy per user, lives in the tray, shows the main window (the editor with Copy, recognition and the settings
  button), the settings window and the formula panel the add-ins share (owned by the host window, under its caret;
  its shortcut registered while a host window is in front, `src/program/hotkey.cpp`); with `--background` it starts
  in the tray only (the login entry), with `--test-door` the Office runs drive the panel through the app's pipe
  (`src/program/test_door.cpp`); `--register` and `--unregister` (Windows) run the install's registration for the
  installer and end
- recognition in the main window (`src/recognition`: the screen region capture, the module, the answers of the app's
  engine on the program's thread) and the settings window with its pages (`src/settings`)
- the packaging folder's contents (`npm run package`): the program, the Qt libraries it needs, `program/qt.conf`,
  the C++ runtime and `notices/` (Qt's licence and the offer of its source); `tools/package.mjs` adds ONNX Runtime
  and the add-ins
- the look, in layers (tools/check-structure.mjs, rule 9): `src/theme/palette.h` (the only literal colours),
  `src/theme/roles.h` (what each colour, pattern, line and size is for), the shared controls in `src/controls`
  (`Button`, `FloatingBox`, `MenuItem`, the icons), then the windows, which read roles and use the controls only.
  The controls paint themselves; no Qt style sheets
- the icon family as SVG files in `assets/icons`, and the program's icon (`assets/app`), compiled into the program as
  resources
- every text a window shows: written in English in `src/texts.cpp` through `tr()`, translated in
  `translations/window_zh_CN.ts` (edit with Qt Linguist; `cmake --build --preset windows --target update_translations`
  collects new texts)

**Limits**

- C++ and Qt only; the core is reached through the app's C interface only (`app/src/ffi`, header `app_ffi.h`)
- no editing logic (that is `core/editing`), no Office or add-in calls
- the language is chosen by the app from the settings; a window is shown in Chinese or English
- Qt 6.12.1 as `tools/qt/build-qt.ps1` builds it: Core, Gui, Widgets, Svg (LGPLv3), nothing GPL-only

Build and test on Windows: `npm run check:window` (CMake preset `windows`, QtTest without a screen); the packaging
folder: `npm run package`. The gallery
shows every control in every state: `target\cmake\windows\ui\window\gallery.exe --lang zh` (or `en`; `--shot
file.png` saves it and quits). The standalone window edits any typed LaTeX in rows: `standalone.exe` (`--pictures list.txt
--out dir` draws a list of formulas into pictures).

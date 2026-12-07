# Windows installer

**Owns**

- one installer for the current user (no administrator rights): the program, ONNX Runtime (CPU) for
  recognition, the four add-ins (Word, PowerPoint, WPS Writer,
  WPS Presentation; 32-bit and 64-bit), the bundled fonts, the login entry
- clean upgrade (the old folder is replaced whole) and clean removal (the settings file stays)

**Limits**

- no behaviour hidden in install scripts: registration and its removal are `TexType.exe --register` and
  `--unregister` (app/src/install.rs); the main window's add-ins page repairs one host at a time with the same code
- unsigned; no licence page (the product is open source, its notices are in `notices/` beside the program)
- the recognition models are not in it: the program downloads them or installs a model pack file

First version of this code: see `docs/SOURCES.md`.

## Build

On Windows, after `npm run package`:

```powershell
npm run installer
```

`tools/installer.mjs` takes NSIS 3.11 from its official release (size and SHA-256 pinned, kept in `target/tools`) and
writes `target/installer/TexType-<version>-setup.exe`. It installs into `%LOCALAPPDATA%\Programs\TexType`, adds a
Start menu entry and an entry under Apps (uninstall). A running TexType is ended before files are replaced or removed.

# TexType

A formula editor for Word, PowerPoint and WPS on Windows and macOS, with a light main application, formula
recognition and MathType-compatible output. A desktop product; there is no web version. Written from scratch
from two earlier products.

Start here:

- `docs/REQUIREMENTS.md`: what the product must be
- `docs/ARCHITECTURE.md`: the parts, how they talk, and the separation rules
- `docs/FORMULA-FORMAT.md`: the TexType formula format and the conversion interface
- `docs/DECISIONS.md`: what is decided, what is proposed, what must be tested
- `docs/SOURCES.md`: which existing code each part starts from
- `docs/zh/架构说明.md`: the architecture in Chinese, for readers new to the project

```text
core/        Rust: formula format, conversions, settings, messages, OCR, the formula engine and editing core; no windows
ui/          C++ on Qt Widgets: the program TexType.exe and its windows (ui/window)
app/         Rust: the service behind the add-ins, linked into the program, and the command line
hosts/       what runs inside Office and WPS (C#, C++, VBA, JavaScript)
resources/   fonts, symbol and template catalogues
installer/   Windows and macOS installers
testing/     corpora, test documents, end-to-end kits
tools/       structure check and build tooling
```

```bash
node tools/check-structure.mjs   # separation rules
cargo test --workspace           # Rust tests
npm run check                    # everything the pull request checks run (Windows: the Qt program too)
npm run package                  # Windows: the packaging folder target/package/TexType
```

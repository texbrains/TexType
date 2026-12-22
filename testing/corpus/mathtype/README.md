# MathType equation data

Reference rows for `core/convert/src/mathtype`. MathType itself is the judge: what MathType writes is the writer's
reference, and equations MathType saved are the reader's. The C# MathType codec TexType started from
(docs/SOURCES.md) is only a comparison.

- `import.jsonl`: `{source, latex, display, mathml, native}`, **the writer's reference**. For every formula of the
  other corpora (Word equations, layout cases, chemistry), the kernel's LaTeX -> MathML given to MathType 7.9.1's own
  MathML import (`MTSetEqnFromLangStr` on a blank MathType equation in Word), and `native` the Equation Native
  stream (base64) MathType stored. Where MathType's import refused or hung, `error` says so instead of `native`.
- `symbols.jsonl`: `{source, latex, display, mathml, native}`, **the writer's reference for single characters**
  (`core/convert/tests/mathtype_symbols.rs`): MathType 6.9b's own MathML import (the test PC's install, 2026-12-08)
  of every math symbol of the command table (`symbol-...`, from `cargo run -p convert --example
  mathtype_symbol_inputs`), of identifier forms of Symbol, Euclid and MT Extra characters, upright, italic and bold
  (`probe-...`), and of bracket pairs and arrows in a formula (`fence-...`). Where MathType stores its placeholder
  (U+FFFD) it has no glyph for the character: drawn by MathType through its API, such a character stored in the
  far-east font, in Times New Roman or in a font of its own (Cambria Math, Segoe UI Symbol) is its placeholder too
  (`cargo run -p convert --example mtef_font_probe`). Its import also has no glyph for some characters MathType's
  fonts do hold (⟨ ⟩, Euclid Math Two's ⪇ ⫅, the bracket templates); the writer writes those in MathType's fonts.
- `read.jsonl`: `{source, native, mathml}`, equations and what the C# codec reads from them:
  - `genuine/...`: equations saved by MathType, from https://github.com/jure/mathtype
    (`spec/fixtures/input/mathtype5`, MIT, Copyright (c) 2015 Jure Triglav), the Equation Native stream of each;
  - `mathtype69/...`, `mathtype7/...`: equations opened in Word by MathType 6.9b and 7.9.1, changed and changed back,
    and saved by MathType with its own data;
  - `codec/...`: the C# codec's own output (comparison only).
- `pictures.jsonl`: `{source, mtef, picture}`, **the picture engine's reference**
  (`core/convert/tests/mathtype_picture.rs`): MathType 6.9b's own picture of each equation, read from its WMF as the
  frame, the units per inch and the drawn items (an item drawn in a colour other than black has it as `color`,
  `#rrggbb`; added to the rows on 2026-11-28 from the same pictures). `writer/...` and `edited/...` are formulas of the corpora above,
  `genuine/...` MathType's saved equations, `probe/...` and `probe-pc/...` equations that vary one thing at a time.
  Drawn from 2026-11-25 to 2026-11-27 by a clean MathType 6.9b install in Windows Sandbox (`probe-pc/...` by the test
  PC's install, which draws the same). `misdrawn.txt` lists the pictures MathType draws wrongly itself; the test
  leaves them out.

  MathType 7.9.1 check (2026-12-01, clean install in Windows Sandbox, all 1941 rows): 1880 draw the same (1850
  item by item, 30 with the text runs grouped or ordered differently), 6 are in `misdrawn.txt`. 38 differ only where
  regular Euclid Math One, Euclid Fraktur and Euclid Symbol glyphs take no room, the state of a broken font
  registration seen on the test PC on 2026-11-25 (that Sandbox showed duplicate unreadable Euclid font files);
  1 MathType 5 equation (`genuine/mathtype5_frac_sub`) sets the space after "=" narrower. 16 were not drawn
  (MathType's API crashed the drawing process), among them simple formulas MathType 7 drew on the test PC on
  2026-11-25. The rows stay MathType 6.9b's.
- `numbers.jsonl`: `{format, code, shown, dialog, simple}`, **the reference for equation numbers**
  (`hosts/windows/tests/Numbering`, `core/convert/src/omml/number_tests.rs`): 30 formats as MathType keeps them in
  the document property `MTEquationNumber2`; `code`, the field MathType 6.9b's Insert Equation Number writes for each
  (U+0013 and U+0015 around the fields in it); `shown`, four of its numbers: two equations of one chapter, one after a
  section break, one after a chapter break; `dialog`, the format MathType's Format Equation Numbers dialog shows for the
  document, `simple` when it shows its simple format. Made on 2026-12-10 in Word 16; the macros of MathType 7.9.1 for
  this are the same code.

Made with a test kit outside the repository on 2026-11-25 (MathType 6.9b and 7.9.1 on Windows, Word 16).

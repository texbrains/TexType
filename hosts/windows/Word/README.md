# Word and WPS Writer add-in

**Owns**

- inserting, editing, converting and formatting formulas in a document
- equation numbers, references, chapter and section breaks, as Word fields
- MathType objects and MathType's numbering fields and document properties
- the ribbon
- WPS Writer through the same code; a difference is handled at the one call where it occurs
- every change to a document goes through one `DocumentWrite`: one undo entry, everything it needs read before it,
  the selection on the range it writes
- every formula is written by `FormulaWriter`'s core step: one Word equation, MathType object or LaTeX text into one
  target (a package of that alone imported: `EquationWriter`, `MathTypeWriter`, `TextWriter`), with the layout rules
  of its shape; a command says only where, what, how it is placed and the undo entry's name. One formula takes the
  single path (`FormulaWriter.WriteOne`: insert, edit, join); many take `FormulaBatch` (conversions, LaTeX to
  formulas): read first, written from the end backwards, each under a guard that puts a failed one back and goes on

**Limits**

- one area per file (insertion, numbering, references, MathType, ...)
- nothing PowerPoint needs too: that is `Shared`

First version of this code: see `docs/SOURCES.md`.

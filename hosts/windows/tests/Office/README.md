# Tests in real Word and WPS Writer

**Owns**

- end-to-end runs of the Word / WPS Writer add-in: its Ribbon buttons, the app's editor window and the document as
  the host wrote it

**Limits**

- drives the hosts without global input: COM for the document, UI Automation and window messages for the Ribbon,
  the Chrome DevTools Protocol for the editor page
- each run writes its own documents; nothing here is a stored fixture

## Run

1. Build the add-in and the app, and register the add-in (see `hosts/windows/README.md`). Close Word and WPS.
2. Run one mode in one host. Word quits at the end; WPS is closed before the run (only a newly started WPS reads the
   add-in registration) and at the end.

```powershell
node hosts/windows/tests/Office/e2e.mjs word full
node hosts/windows/tests/Office/e2e.mjs wps inserts
```

Each run starts `target/debug/app.exe` with a debug port for its editor page (9341) and works in
`target/office-tests/<host>-<mode>-<time>/`: the document, `e2e.log`, `app.log`, and on a failure screenshots of the
host and the editor. It stops at the first failure and ends with `RESULT: PASSED` or `RESULT: FAILED`.

| Mode | Checks |
| --- | --- |
| `full` | insert inline and display, edit, Undo/Redo, save and reopen, five edits in a row, Cancel, edit the display equation |
| `inserts` | inline at a paragraph's end, display after an inline equation, inside text, at a paragraph's start, in a table cell, inside an equation (joined), in an empty paragraph (the host makes it display) |
| `edge` | inside a hyperlink (insert and edit), at the start of its text and in front of it, inside a content control, a fraction and a join in its numerator, with Track Changes on |
| `source` | the LaTeX source view's completion and command colours; an unknown command keeps the window open with the reason |
| `file-undo` | an equation written in the file, edited and undone |
| `convert` | Word only: LaTeX in the text to Word equations (a display formula in running text gets its own paragraph) and, with MathType chosen, to MathType objects; the whole document to MathType, back to Word equations and to LaTeX; the selection to LaTeX and back; formulas failing in the middle of a batch (one the app cannot convert, one in a locked content control) are listed and stay, the others are written, one Undo |
| `mathtype` | Word only: the Ribbon's "Insert as" menu, an inline and a display MathType object (lowered onto the baseline; the display one in an MTDisplayEquation paragraph after a tab), edits of both, save and reopen, Word equations again after switching back |
| `numbering` | Word only: numbered equations in chapters (chapter 1 before the first heading and continuing into it, a hidden break after the second), every number moving on after an insert, update numbers after a deletion, an edit keeping its number, a MathType number, the five formats, removing and numbering the selection, numbering the document, references to a Word equation and a MathType number following a format change, the whole document to MathType and back with numbers and references kept, an insert right after a heading without its break, a break the user put on a heading not doubled by an update, a display equation after a heading in a body paragraph, save and reopen |

Every insert, edit and conversion in `inserts`, `edge`, `mathtype`, `convert` and `numbering` is followed by one Undo, which must give back exactly the
document before, and one Redo, which must give back exactly the result. `mathtype` changes the app's insert format
and sets it back to Word equations at its end.

## What the hosts need

- WPS: out-of-process COM sees no equations, so the document is saved and its XML read (`document.ps1 xstate`).
  Its large Ribbon buttons have no UI Automation name: they are found by their order on the tab (`WPS_BUTTONS` in
  `e2e.mjs`, `ribbon.ps1 -Wps -Nth`) and get a click posted to their centre (WPS centres the groups, so places move
  with the window size and the tab's contents). The add-in must be registered for WPS's bitness
  (`dev-register.ps1 -Platform x86` for a 32-bit WPS).
- Word: quitting can ask about Document Recovery files; `word-recovery-keep.ps1` keeps them.

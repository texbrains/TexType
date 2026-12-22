# Tests in real Word, PowerPoint and WPS

**Owns**

- end-to-end runs of the Word / WPS Writer add-in: its Ribbon buttons, the app's formula panel and the document as
  the host wrote it

**Limits**

- drives the hosts without global input: COM for the document, UI Automation and window messages for the Ribbon,
  the app's test door for the formula panel (`editor-page.mjs`: keys through the panel's own key path, its buttons
  clicked by the panel, its state read back)
- each run writes its own documents; nothing here is a stored fixture

## Run

1. Build the add-in and register it (see `hosts/windows/README.md`), and make the app's packaging folder
   (`npm run package`). Close Word and WPS, and TexType if it runs.
2. Run one mode in one host. Word quits at the end; WPS is closed before the run (only a newly started WPS reads the
   add-in registration) and at the end.

```powershell
node hosts/windows/tests/Office/e2e.mjs word full
node hosts/windows/tests/Office/e2e.mjs wps inserts
```

Each run starts `target/package/TexType/TexType.exe --test-door` and works in
`target/office-tests/<host>-<mode>-<time>/`: the document, `e2e.log`, `app.log`, and on a failure screenshots of the
host and the panel. It stops at the first failure and ends with `RESULT: PASSED` or `RESULT: FAILED`. A run in Word also
checks that Word starts next time with the view it had: field codes and hidden text shown or not, as before the run.

| Mode | Checks |
| --- | --- |
| `full` | insert inline and display, edit, Undo/Redo, save and reopen, five edits in a row, Esc without inserting, edit the display equation |
| `inserts` | inline at a paragraph's end, display after an inline equation, inside text, at a paragraph's start, in a table cell, the caret inside an equation (the panel edits it), in an empty paragraph (the mark says display; set to inline, it stays inline in Word; WPS makes it display, its own rule), Word in front again after the insert and text typed right after an inserted equation going after it (Word) |
| `edge` | inside a hyperlink (insert and edit), at the start of its text and in front of it, inside a content control, a fraction, in a heading with its own indents, spacing and alignment (its formatting kept), with Track Changes on |
| `source` | the LaTeX source view's completion; an unknown command keeps the window open with the reason |
| `file-undo` | an equation written in the file, edited and undone |
| `convert` | LaTeX in the text to Word equations (a display formula in running text gets its own paragraph) and, with MathType chosen, to MathType objects; the whole document to MathType, back to Word equations and to LaTeX; the selection to LaTeX and back; formulas failing in the middle of a batch (one the app cannot convert, one in a locked content control) are listed and stay, the others are written, one Undo |
| `mathtype` | the Ribbon's "Insert as" menu, an inline and a display MathType object (lowered onto the baseline; the display one in an MTDisplayEquation paragraph after a tab), edits of both, save and reopen, resizing with the handles (a corner in proportion; a side: Word stretches one way, WPS keeps the proportions; kept through save and reopen, normal size again after an edit), Word equations again after switching back |
| `numbering` | numbered equations in chapters (chapter 1 before the first heading and continuing into it, a hidden break after the second), every number moving on after an insert, update numbers after a deletion, an edit keeping its number, a MathType number, the five formats, removing and numbering the selection, numbering the document, references to a Word equation and a MathType number following a format change, the whole document to MathType and back with numbers and references kept, an insert right after a heading without its break, a break the user put on a heading not doubled by an update, a display equation after a heading in a body paragraph, a numbered equation at the end of a heading with its break (written after the break: no second break, no extra chapter), save and reopen; WPS: numbers updated by themselves after a deletion by hand (two Undos bring the equation back, a Redo updates again), numbers saved by Word, in a document opened meanwhile, shown and saved right with nothing to undo |

| `formats` | a document with a number format of its own (`【附#CA-#E1】`, set as MathType's dialog sets it): Word equations and MathType numbers in it, references with its brackets, a format change they follow, an edit and both conversions keeping the numbers, save and reopen; MathType's default by section alone kept, with one break at the document's start; the box for the user's own format, which says why one cannot be used; three Word equations with roots, a fraction and a matrix whose numbers change together, their formulas untouched |
| `breaks` | formulas beside hidden chapter breaks, with hidden text not shown (Word then counts a break and the paragraph after it as one) and shown: a MathType display equation right after a break converted without touching the break, a numbered equation at the end of a heading with its break, the user's break on a heading, a paragraph typed under a heading (its break pushed down: no extra chapter, and put back under the heading once a number stands between them), a display and an inline equation at the end of a heading |
| `appendix` | an appendix begun at its heading: Word equations and MathType numbers from there on count from A, the main text's stay; its format following the main text's until it has its own, from the menu and from the box; references to both kinds, a new equation, an edit and both conversions there; an equation moved into it put right by Update Numbers, numbers in a third format left alone; a third chapter; save and reopen; the appendix begun elsewhere instead, and cancelled; one Undo and one Redo each |
| `types` | every formula type of `formulas.mjs` inline, display and numbered, as Word equations and as MathType objects: written as that kind, read back by the panel as written (or as the host writes it) |
| `places` | each kind in a list item, in the last paragraph, before a table, before a heading, in a table cell (a numbered one is refused there) and with Track Changes on, in both formats: one Undo and one Redo each, every paragraph's XML as before apart from the formula |
| `paste` | numbered equations copied and pasted, cut and pasted elsewhere (the user's clipboard is kept in files and put back); update numbers puts every number in order and a reference follows its equation |
| `budgets` | the commands timed on a generated thesis (631 formulas, 8 chapters) and on a 200-formula document, from the click to the host's last change, each against its budget in `budgets.mjs` (about twice the time measured on the development PC); `THESIS=<docx>` uses a thesis numbered in an earlier run, `ONLY=<regex>` times only the matching commands |

Every mode starts with "Insert as" set to Word equations (the app keeps the format chosen last).

PowerPoint runs (`e2e-slides.mjs`, the deck through `slides.ps1`; PowerPoint is quit through COM before and after, as a
killed PowerPoint asks about its safe mode on the next start, which the run answers with No):

```powershell
node hosts/windows/tests/Office/e2e-slides.mjs powerpoint full
node hosts/windows/tests/Office/e2e-slides.mjs wpp full
```

WPS Presentation (`wpp`) runs the same modes on a deck made in PowerPoint and opened in WPS (closed at the end, WPS
left running; its presentation process ends with its last deck, so a new build of the add-in loads on the next run).
There a table cell is refused with TexType's message, a new box's equation has no size of its own (WPS writes none
where the text has the box's own size), and Undo and Redo are not checked (WPS ignores them through COM). "TexType
(WPS)" must be ticked once in WPS Presentation's COM add-ins dialog (WPS keeps a newly found COM add-in off in each of
its programs).

| Mode | Checks |
| --- | --- |
| `full` | an inline equation in a text box's text (the spaces around it kept, the text's size), a display one in a centred paragraph of its own, one in a table cell (three Undo steps: PowerPoint records its own Insert Equation and Professional commands as steps), one without a caret in a new text box at 18 pt, an edit in place, Esc without inserting, save and reopen |
| `convert` | LaTeX in two text boxes to PowerPoint equations (inline in its text, display alone in its box), the whole presentation to MathType (the equation alone in its box becomes an object in its place; the one sharing its box with text stays and the summary says so), back to PowerPoint equations, and to LaTeX text; one Undo and one Redo for each |
| `types` | every formula type of `formulas.mjs` inline and display as PowerPoint equations, and as MathType objects, each without a caret (its own box or object): written as that kind, read back by the panel as written (or as the host writes it); `ONLY=<regex>` runs the matching cases |
| `places` | in a title placeholder (inline), in a bulleted list item of a content placeholder (display: the item is split, the equation and the text after it without a bullet), a MathType object with the caret in a placeholder (its own shape); one Undo and one Redo each; LaTeX in a group is left by a conversion |
| `budgets` | the whole presentation's conversions timed on a deck of `SLIDES` (30) slides of 10 formulas: LaTeX to PowerPoint equations, to MathType, back to PowerPoint equations, to LaTeX, each against its budget in `e2e-slides.mjs` (about twice the time measured on the development PC) |
| `mathtype` | with "Insert as" MathType (one insert button): a MathType object in the middle of the slide, another with the caret in text (its own shape, the text untouched), an edit of an animated object (in place at the same scale, the animation moved to it, one Undo and one Redo), save and reopen |

The double-click on a formula is not run: Windows hands the add-in's mouse hook only real input, and the runs post no
global input.

Each write is followed by Undo and Redo, which must give back exactly the slide before and after (its saved XML;
neighbouring runs of the same formatting count as one, as PowerPoint's undo leaves a run split where it was cut, and a
table's modification counter and an object's VML id are left out). A redo is compared without the spaces of text runs:
PowerPoint's own Redo of an equation pasted into text drops a space right after it.

Every insert, edit and conversion in `inserts`, `edge`, `mathtype`, `convert` and `numbering` is followed by one Undo, which must give back exactly the
document before, and one Redo, which must give back exactly the result. `mathtype` changes the app's insert format
and sets it back to Word equations at its end.

## What the hosts need

- WPS: out-of-process COM sees no equations, so the document is saved and its XML read (`document.ps1 xstate`,
  `xnumbers`; `select-math` and `delete-math` find an equation's paragraph there). WPS writes the results of fields
  nested in a field's code (MathType's number) as instruction text, and an instruction inside an equation as math
  text; `xnumbers` reads both. Its Ribbon buttons and menus have no UI Automation name: they are found by their
  order on the tab (`WPS_BUTTONS` and `WPS_MENUS` in `e2e.mjs`, `ribbon.ps1 -Wps -Nth`) and get a click posted to
  their centre (WPS centres the groups, so places move with the window size and the tab's contents); a menu's items
  have no name either, so the item is chosen with arrow keys and Enter posted to the open menu's window
  (`ribbon.ps1 -Wps -Nth <menu> -Down <item>`). The menu's label (the insert format) cannot be read. Closing the last
  document ends the add-in's connection: `reopen` connects it again. The add-in must be registered for WPS's
  bitness (`dev-register.ps1 -Platform x86` for a 32-bit WPS).
- WPS Presentation: a deck's frame is wpp.exe's window inside WPS's main window, and the add-in runs in wpp.exe (its
  message boxes are wpp's windows). The frame's Ribbon is missing from UI Automation's descendant search, so
  `ribbon.ps1` walks the control view to find the tab and its buttons (`WPP_BUTTONS` and `WPP_MENUS` in
  `harness.mjs`); the clicks are posted to the frame.
- Word: quitting can ask about Document Recovery files; `word-recovery-keep.ps1` keeps them.
- WPS: at its start it asks to be made the default office program and refuses every call until that window is gone;
  `wps-start-prompt.ps1` closes it, unanswered.

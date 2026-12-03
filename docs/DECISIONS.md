# Decisions

What the owner decided, what is proposed and still needs the owner's yes, and what must be tested before it is
relied on. A proposal becomes a decision only when the owner says yes; it then keeps its number and gets a date.

## Decided by the owner

| Date | Decision |
|---|---|
| 2026-11-22 | The project is a merger with LaTeXSnipper's author. |
| 2026-11-22 | The new product has a new name, not VisualTeX. |
| 2026-11-22 | Formulas of the two earlier products get a one-click conversion only, removed once the product is mature. No format compatibility. |
| 2026-11-22 | The product may go from open source to closed source. |
| 2026-11-22 | OCR is the partner's own MathCraft engine; it may be brought into this repository. |
| 2026-11-22 | There is a light main application like MathType whose settings the add-ins share. |
| 2026-11-23 | Users must not have to configure anything to insert formulas. |
| 2026-11-23 | MathType requirements C1–C5 (see `REQUIREMENTS.md`): native editing by MathType users, same glyphs, native reading, shared numbering and settings without loss, MathType 6.0 and 7.0. |
| 2026-11-23 | The full MathType runtime is not used; at most its fonts. |
| 2026-11-23 | The project is built from scratch with every part clearly separated. |
| 2026-11-23 | Simple and easy to use comes first. Nothing is added just to fit both earlier projects. |
| 2026-11-23 | The product is called TexType. |
| 2026-11-23 | MathType's typesetting engine is not used at all, also not a copy installed on the user's PC. Only its fonts are used; the typesetting of MathType pictures is our own, lightweight. |
| 2026-11-23 | No web version. |
| 2026-11-23 | MathType objects cannot be inserted on the Mac. TexType inserts MathType objects on Windows only. |
| 2026-11-23 | One conversion interface for all formula formats. TexType's own OLE formula gets a complete, mature data format (`FORMULA-FORMAT.md`). |
| 2026-11-24 | MathType's fonts (the 18 Design Science fonts, not the optional Tiger fonts) are bundled in the installer. There is no online download. |
| 2026-11-24 | MathType's equation data and the engine that draws MathType pictures are both Rust, in `core/convert`. (Ported from VisualTeX's C# codec: replaced on 2026-11-25, below.) |
| 2026-11-24 | On the Mac, MathType equations in a document are only displayed (with the bundled fonts). They are not read, edited or converted there. |
| 2026-11-24 | Double-clicking a MathType equation works as in VisualTeX: TexType's editor opens. A setting lets MathType open it instead while MathType is installed; without MathType, TexType's editor always opens. |
| 2026-11-24 | MathType 6 is tested as well as MathType 7 (test T4). |
| 2026-11-24 | The app draws pictures for the add-ins by running the TeX engine in a hidden web view, as VisualTeX does. |
| 2026-11-25 | The MathType equation data code is TexType's own, designed from the MTEF format, not a port. MathType itself is the reference: its own records for the same formula (from its MathML import), its own MathML export, and MathType 6 and 7 opening what TexType writes. VisualTeX's C# codec is read for facts only (glyph positions, code pages). Where MathType's import loses something, TexType writes what MathType's editor makes. |
| 2026-11-25 | MathType tests run on MathType 6.9, which stays installed on the test PC: 6.9 and 7 behaved the same in every test (the same data, the same drawings for normal formulas, the same limits). MathType 7 is checked once at milestones: before step 6 is committed and before a release. |
| 2026-11-25 | TexType draws a MathType equation's picture itself, as MathType does: glyph measures from the font files, layout from the MTEF and its preferences, a placeable WMF. MathType 6.9's own pictures are the reference, drawn by a clean install in Windows Sandbox (the test PC's MathType cannot measure its MT Extra and Euclid fonts; owner's choice, 2026-11-25). A picture passes when it has the same texts in the same fonts and sizes, every position within a pixel at 100 % (24 units), and the same size. Windows first; the Mac's Word picture format is checked before the Mac is built. |
| 2026-11-26 | A stretched glyph's font width (a wide tilde, hat or arc MathType stretches sideways) may differ from MathType's by one unit and still pass: the difference is invisible even at 1200 dpi. Unstretched texts keep exact font widths. |
| 2026-11-26 | On Windows the MathType picture engine measures glyphs with Windows' own rasterizer (GDI GetGlyphOutline at 64 ppem, through `windows-sys`), as MathType does: Windows hints some glyphs a pixel apart from other TrueType interpreters. Other systems keep TexType's own hinting and raster. |
| 2026-11-27 | A MathType picture also passes when its characters are grouped into texts differently from MathType's, as long as every character has the same font, size and position as MathType's (within a pixel): the grouping is not visible. |
| 2026-11-28 | The Word and WPS Writer ribbon keeps one button each for inline, display and edit; the format a new equation is inserted in (the host's own equation or MathType) is chosen in one "Insert as" menu and kept in the settings (`insertFormat`). |
| 2026-11-28 | Two ribbon menus, each for the selection or the whole document: one converts equations between Word equations and MathType; the other holds both LaTeX directions, LaTeX in the text to equations (in the "Insert as" format) and equations to LaTeX text. |
| 2026-11-28 | VisualTeX's formula size boxes, OMML font menu, bulk import and repair buttons are not part of the Word add-in for now. |
| 2026-11-28 | Chapter and section numbers of equations follow separators: hidden chapter breaks in MathType's own form, which TexType places at every paragraph of outline level 1 (chapter) or 2 (section), whatever its style; the user can add or remove one, and updating the numbers checks them again. Word section breaks are not used. Chapters start from 1: equations before the first chapter heading count as chapter 1 and continue into it. |
| 2026-11-28 | A display formula inside a table cell is never numbered: numbering all skips it, LaTeX to formulas writes it unnumbered, and the summary says how many were skipped (as VisualTeX). The centre and number tab stops of every other display formula come from the column the line is in (VisualTeX's rule: table cell, single column, equal columns, else the column under the paragraph). |
| 2026-11-28 | Newspaper columns of different widths get no special handling: Word's own numbered equation keeps Word's layout there, and a tab-laid display equation takes the narrowest column's width (no layout query). |
| 2026-11-28 | Numbering has one ribbon group, 编号: large buttons 编号公式 (a new numbered display formula in the "Insert as" format), 插入引用 and 更新编号, and a menu 编号 with numbering the selection or the document, removing a number, the five formats and the chapter / section breaks. The editor window has no numbering control: it edits the formula only, and a numbered formula keeps its number. |
| 2026-11-28 | Reference targets are bookmarks named `TexTypeEq_...` (in `product.toml`). |
| 2026-11-29 | The document's equation number format is kept only in MathType's custom document property `MTEquationNumber2` (no product document variable: it only duplicated the property). Word-equation numbers and MathType numbers count separately (their own series), by design. A document without numbers starts with the format the user chose last in the numbering menu (remembered in the settings). MathType number formats other than the five are not read or kept. |
| 2026-11-30 | The Office add-ins ship no library but TexType's own: Office loads every COM add-in into one shared space, where a library name is loaded once, so a library another add-in also ships breaks one of them (measured: with TexType's System.Text.Json 10 loaded, VisualTeX 1.3.2's MathType insert failed). The protocol's JSON is TexType's own code (`hosts/windows/Shared/Json.cs`, `MessageJson.cs`), checked against the stored messages by `tests/ProtocolCorpus`; the add-in's library loader answers only for TexType's own files. |
| 2026-12-01 | The PowerPoint and WPS Presentation add-in works as the Word add-in: the same ribbon (inline, display, edit, "Insert as" PowerPoint equation or MathType, the two conversion menus for the selection or the whole presentation; no numbering, no size boxes). A PowerPoint equation goes into the text at the caret (display: a centred paragraph of its own), into a table cell (through PowerPoint's linear format; WPS cannot), or without a caret into a new text box in the middle of the slide at 18 pt. A MathType object is always its own shape (a text box holds only text and PowerPoint equations). Double-clicking a formula opens TexType's editor through a mouse hook on PowerPoint's own thread, as VisualTeX does. |
| 2026-12-01 | The step 6 MathType 7 milestone check is done: MathType 7.9.1 draws the picture corpus as MathType 6.9b does (testing/corpus/mathtype/README.md); the differences come from that Sandbox's font state, not from TexType's data. No second run. |
| 2026-12-02 | The editor's formatting buttons: bold and italic (Ctrl+click: a typing mode), the background colour (a paint roller) and the font colour. There is no format brush. Each colour is a split button: the icon applies the colour it shows at once (on the selection, else on or off for what is typed next), the arrow beside it opens the colours: Automatic, nine colours of the light scheme as "A" samples five a row (text colours, or the matching pale backgrounds), and any other colour through the system picker. No titles in the menu. |
| 2026-12-02 | The editor's look is its own code, not a layer over it. One palette (light, after Notion: paper, page, ink, muted, hairline; a second scheme later is a second palette, the dark theme is gone until then) and roles over it. One icon family (the TeXBrains sheet: solid ink on a 24-unit grid; bars and tools are straight solid shapes with square ends, as the alignment and layout icons are; bold, italic (a slanted B and I between two speed bars) and the colour icons (a flat-topped A, a paint roller, each over a bar showing the colour it applies) are traced from the owner's drawings; the formatting row's icons (alignment, B, I, colours) share one frame on the grid, top 4.4 and foot 21.2, a colour bar where the alignment icons' last bar is; every icon button has the same room round its drawing, a colour's pointer sits against its icon and the next icon keeps the row's rhythm, and the rules between modules stand in the middle of what shows between them; the LaTeX logo is an LM Roman outline, GUST Font License). One box for everything that floats (paper, ink frame with a 2 px top rule, square, hard grey offset shadow, hairline rows): menus, colour menus, the matrix picker, the candidates, the source completions, the layout tray, a dragged module, messages. One set of states: hover a dot screen, on / pressed / current a hatch, the chosen one of a group between brackets (in solid ink where the group's own content is brackets or bars: the matrix borders). Docked panels (symbols, source) have no frame: a dock's lines are one hairline on the formula's side (the divider that sizes it) and one between its tools and its panel. The candidates stand side by side in cells of one size (the number in the corner, the drawing in a fixed area, the command under it on up to two lines); the current one stands between brackets, as a chosen tab does; ← and → move along them while they show. The LaTeX source is ruled as the formula rows are: paper, a hairline under every line, the line numbers in an icon-wide column closed off by a hairline; the code in shades of the ink only (commands strongest, comments faintest, no hues), the bracket pair at the caret bold in a hairline frame. |
| 2026-12-02 | The LaTeX source opens where its button is: in the panel place of the LaTeX button's edge, outward of that edge's tools (a band on the top or bottom, a column on a side, resizable), in place of the symbols when they share the edge (at their size, so nothing moves). Without the button (in the tray) it opens on the symbols' edge, else at the bottom. It is not shown while the layout is edited. |
| 2026-12-02 | A matrix of any size is inserted from the formula's right-click menu ("Insert matrix": the borders, then a 5 × 5 grid; a click on a cell inserts at the caret), not from the symbol panel. The symbol panel's templates are two thirds of the earlier size (35 px buttons). |
| 2026-12-02 | Every control of the editor window is a module: the layout button, the size, the alignment, the formatting, the LaTeX source toggle, undo / redo, Cancel and Insert (one module), and the symbol panel. The layout button turns layout editing on and off (Escape also ends it). While editing, a module is dragged as a whole to any place on any edge: a row on the top or bottom, an icon column on the left or right (the size shows its short name, Cancel and Insert become icons). The symbol panel goes on any edge: on the top or bottom it is horizontal (one row of tabs, the templates in rows that scroll sideways). Tools and the symbol panel on one edge form one dock: from the formula outward, the divider that sizes it, the tools, the panel. When the LaTeX button shares the top or bottom dock with the symbols, opening the source shows it in place of the symbols, as VisualTeX's bottom dock does. Otherwise the source opens under the formula rows: a side panel is too narrow for it, and a panel on another edge is away from the button. The symbol panel shows a tab's templates at once (no entrance animation). A module dropped in the tray is removed, and dragged out again it is back. The tray's reset button restores the default layout. Insert and the layout button cannot be removed. The layout is kept per window in the settings file (`layouts`). |
| 2026-12-02 | The windows are to move from Tauri's web views to GPUI (Rust, drawn on the GPU), Windows first, the Mac later; accessibility is not needed. The prototype (outside the repository) passed on Windows: TeX glyphs and outlines drawn as the editor draws them, Chinese input with Microsoft Pinyin, a LaTeX source editor, about 0.25 s to the first frame, one process. The first step, needed with any window toolkit, is the formula engine in the Rust core (`core/typeset`), proven by identical output. |
| 2026-12-02 | One command, one definition: the command registry becomes TexType's single command table (how a command is read, what it is, how it is laid out, its LaTeX, MathML and Word forms, the editor's data). A new or completed command is one entry, never a patch elsewhere: the compatibility macros become entries defined by other LaTeX, and command-name checks leave the parser and the layout. Done right after the port proves identical output, before the GPUI editor. Commands to add then: `\nequiv` with `\notequiv` as a second name, and the package shortcuts such as the derivative commands (physics and derivative packages; their two `\pdv` differ, to be decided). |

## Earlier proposals, decided by the owner on 2026-11-24

| No. | Decision | Alternative not taken | Why |
|---|---|---|---|
| P1 | Rust for the core and the app. | Go. | Existing Rust code (OCR engine, OMML converters), Tauri. |
| P2 | Editing and typesetting are VisualTeX's kernel and its own TeX layout engine, which draws the editor and every picture in our own look. MathJax converts LaTeX to MathML and draws nothing. A command the engine does not know is shown as its text in the editor; a picture for a document is refused with an error that names the command, as in VisualTeX. | LaTeXSnipper's way: stock MathLive for editing, MathJax for drawing. | One engine draws both the editor and the inserted picture; it is checked against real LaTeX; it already handles font choices and spacing settings. |
| P3 | The Windows add-in is built on VisualTeX's add-in: the same shape (Word, PowerPoint, Shared), Office called through the typed object model. | LaTeXSnipper's shape: adapter interfaces and late-bound calls. | It is the mature one, it already runs in WPS, and its speed work is in how it calls Word. What changes is its size: conversions leave C#, and files are split by area. |
| P4 | Numbering and references stay in the add-ins, as today. | Shared numbering rules in the core. | The hard part is how Word lays the number out, which is add-in work anyway. |
| P5 | Word and PowerPoint for Mac stay add-in files in VBA. | Office.js add-in with a local host, as LaTeXSnipper has. | Full object model, proven numbering speed; VisualTeX retired Office.js once. |
| P6 | Word's native equations stay pure Word (no hidden variables or controls); the LaTeX is re-derived when read. | Store exact LaTeX in document variables and content controls, as LaTeXSnipper does. | Survives copying between documents and editing by others; nothing of ours is left in the document. |
| P7 | Our own OLE object and picture formulas carry the full formula record (`FORMULA-FORMAT.md`). | — | Exact source and style where the format allows it. |
| P8 | MathType pictures: genuine records that name MathType's fonts, always. | Draw our own outlines for symbols from MathType-only fonts. | Requirement C2. |
| P10 | One path between add-ins and app: a named pipe on Windows. | Local HTTPS server with a certificate, as both projects have today; or an extra in-process library for speed. | No certificate and no fixed port on Windows, nothing to repair; a second path is added only if a measurement asks for it. The Mac keeps VisualTeX's channels (AppleScriptTask, loopback HTTP for WPS). |
| P11 | A source file holds one responsibility. More than 1,000 lines is a signal to check, not a limit: such a file is split along a real seam, or named in `tools/check-structure.mjs` with a one-line reason. Code taken over from outside projects (MathLive, mhchem) keeps its shape unless it is reworked. (Changed on 2026-11-24 from a hard limit of 1,000 lines.) | A hard limit; no rule. | Requirement D2: large files are where patches pile up; but a split made only for a number adds indirection and makes carrying fixes over from VisualTeX and MathLive harder. |
| P12 | The first release targets Windows (Word, PowerPoint, WPS Writer, WPS Presentation); macOS follows. | Both at once. | Largest code and test effort is on Windows. |

## Proposed, waiting for the owner's yes

None.

## Left out until the owner asks for them

Features of the earlier products that have no part in the tree yet.

| Feature | Had it |
|---|---|
| PDF recognition, handwriting recognition, mixed text-and-formula recognition | LaTeXSnipper |
| Recognition history and favourites | LaTeXSnipper |
| External recognition services (OpenAI-compatible) | both |
| Document parsing (MinerU) | LaTeXSnipper |
| HTTP job API for scripts and other devices | LaTeXSnipper |
| Export through Pandoc | LaTeXSnipper |
| Linux build of the main app | LaTeXSnipper Lite |
| Document mode, input method | VisualTeX (stay in the full VisualTeX application) |

## Open questions for the owner

1. Does the full VisualTeX application (documents, input method) continue beside this product, and does it share the settings file?
2. The vendor name and the identifiers in `product.toml` (the name TexType is decided; the other values are placeholders derived from it).
3. Who must agree before the repository is closed (every past contributor of code brought in). The repository's licence file is AGPL-3.0 (chosen when the GitHub repository texbrains/TexType was created). `core/mathcraft` still carries the partner's licence line (GPL-3.0-only) and licence file as it came. The TeX engine's fonts (from VisualTeX `apps/shared/tex-layout/data`) include GPL fonts (txfonts and newtx math, in the Times profile) and two sets marked "to confirm before distribution" (RSFS, stmaryrd); these matter for a closed release. The MathCraft model files are byte-identical to Pix2Text's public models on Hugging Face (formula recognition = `breezedeus/pix2text-mfr`, MIT; formula detection = `breezedeus/pix2text-mfd-1.5`, MIT on Hugging Face, but the file's own metadata says it is an Ultralytics YOLO11m model under AGPL-3.0); text detection and recognition are PP-OCRv5 (Apache-2.0). Formula-only recognition needs only the recognition model.
4. Which of the left-out features above belong in the first release, if any?
5. Structures the MathType engine does not cover yet: draw them with the TeX engine for now (preview differs from MathType's), or do not allow inserting them as MathType until covered?
6. Word picture formulas keep the record in the picture's title and alternative text, as VisualTeX does, so screen readers read encoded data. Keep that, or put readable text (the LaTeX) in the alternative text and the record in the title only (its length limit is part of test T7)?

## To test before relying on it

| No. | Test | Affects |
|---|---|---|
| T1 | OCR accuracy of MathCraft against the model VisualTeX ships today, on VisualTeX's formula-OCR metrics. | A9 |
| T2 | The OLE object as an in-process library versus a separate server program, in Word and WPS at both bitnesses. | `hosts/windows/OleObject` |
| T3 | The MathType engine trial: simplest structures first, count how many genuine MathType pictures come out identical. | C2, P8 |
| T4 | Real MathType 6.9 and 7.x installs: each reads and edits our equations; we read theirs. Needs a machine with both versions installed. | C5 |
| T5 | A per-user install of the bundled MathType fonts against Office's own older font of the same name, inside Word. | A6 |
| T6 | Editing a MathType equation that carries MathType-only details (nudged positions, per-character fonts) without losing them. | C4 |
| T7 | The longest shape-tag value PowerPoint and WPS Presentation keep, and whether they keep upper and lower case in it; the longest title and alternative text Word keeps on a picture. (VisualTeX uses one tag and also writes the alternative text; LaTeXSnipper writes uppercase hexadecimal in 200-character chunks.) | `FORMULA-FORMAT.md` §5 |
| T8 | Word placement of OLE formulas computed from baseline and ink bounds, against VisualTeX's stored placement values and its Word tests. | `FORMULA-FORMAT.md` §3 |

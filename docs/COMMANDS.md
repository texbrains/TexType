# Commands

How TexType knows LaTeX commands: one table, one entry per command (decided 2026-12-02, `DECISIONS.md`, "One
command, one definition"). This is the plan; steps 0 to 6 are done (section 4). Counts were measured on
`gpui-migration` at 851b700, from the built registry where possible.

## 1. Where command knowledge lives today

| Place (`core/typeset/src/...`) | What it holds | Count |
|---|---|---|
| `expand/table.rs` `MACROS` | text rewrites run before the parser (`expand::for_layout`) | 192; 104 applied on the picture path, 88 skipped because the name is also a package command |
| `expand/braket.rs` | `\braket` rewritten by its form (physics or braket.sty) | 1 |
| `expand/table.rs` `PACKAGE_COMMANDS` | names the package reader takes | 122 |
| `parse/macros.rs` `DEFAULT_MACROS` | macros every parse knows (texvc, amsmath, mathtools, braket, physics, own) | 317 |
| `parse/commands/*.rs` -> `Registry.functions` | commands with arguments, switches | 401 names, 153 distinct definitions |
| `Registry.symbols`, `registry.rs` `TEXT_SYMBOLS` | symbols: code point, class, variant | 664 (578 commands, 86 characters); 54 text |
| `Registry.environments` | environments | 47 |
| `parse/commands/kernel_packages*.rs`, `kernel_siunitx.rs`, `kernel_xparse.rs` | package reader (physics, braket.sty, bbm, siunitx): `read()` matches the name | about 1,850 lines; 5 argument writers |
| `parse/unicode.rs`, `parse/delimiters.rs` | character -> command; delimiter names | 45, 26 |
| `parse/parser/*`, `parse/atoms/*` | name checks, listed below | 12 sites |
| `layout/*.rs` | dispatch by command name | 437 distinct command literals in 13 files; about 58 `==` tests and 19 `match`es on the name |
| `layout/symbols.rs`, `layout/tables.rs`, `layout/math.rs` | stmaryrd 103 (+ delimiters, 6 composites), upgreek 40; extensible arrows 21, over arrows 6, harpoon pairs 2, dots 6, amsmath `\rightdelim@` tokens 15, alphabets 10; exam-zh signs 2 (+2 negated) | |
| `ui/kernel/data` (recorded from real LaTeX, per profile) | `latex-meanings.json` (`\meaning`, mathcode, delcode), `latex-templates.json` (math list of `$\cmd$`), `latex-onearg.json` (of `$\cmd{x}$`) | cm 1,157 meanings (438 undefined), 679 templates, 92 one-argument; ntx 1,192 / 702 / 91 |

1,315 distinct names in all; 201 are defined in two or more places, 18 in four (the 16 physics matrix shorthands,
`\qq`, `\qqtext`). The layout also draws 32 (cm) and 62 (ntx) commands that no definition names, only because the
recorded data knows them (`knows_command`), for example `\idotsint`, and in ntx `\nequiv`.

Name checks in the parser: `\placeholder`; `\setlength`/`\def` with 5 array lengths and `\arraystretch`;
`\newcommand` and kin; no stored source for `\llap \rlap \class \cssId \htmlData`; `scan_macro` skips the 16 physics
matrix shorthands, `\substack`, `\qq`, `\qqtext`; the optional `[t|b|c]` of `aligned gathered alignedat`; text cells
in `tabular`; the text column of `cases* dcases* rcases* drcases*` (twice: parser and `atoms/array.rs`); 11 table
rules (`\hline` ...) and 3 cell wrappers (`\multicolumn \multirow \hdotsfor`); the `MULTILINE` list (15
environments); `\kernelmacroarg` written by the macro expansion; `defined_serialize` for wrapped macros.

How the layout uses the recorded data: a symbol is drawn from its recorded `\mathchar` (or `\delimiter`) meaning,
else from its recorded math list; an accent from the one-argument list; amsmath's dots, `\not` in newtxmath and the
wide accents read the recorded macro meanings. The data was made with tools that are not in the repository
(`texoracle.py`, `texprofile.py`, `docs/SOURCES.md`); the reference preambles are written down nowhere. TeX Live
2025 is installed on the PC (`pdflatex` 1.40.28; `physics`, `derivative`, `stmaryrd`, `upgreek`, `newtxmath`,
`braket`, `siunitx`, `mathtools`, `esint` found by `kpsewhich`).

Outside `core/typeset`:

| Place | Knows commands as | Count |
|---|---|---|
| (removed in phase 2) `ui/kernel/src/mathml` + `src/latex/compatibility.ts` (MathJax; Word and MathType went through it; `core/typeset/src/mathml` writes their MathML from the table now) | MathJax macros: generated parity list + handwritten; six rewrite passes (derivatives, matrix quantities, `\qty`, siunitx, braket, delimiters), extended integrals, tensor indices, 5 upright constants | 177 + 148 macros |
| `resources/symbols/command-catalogue.json` (toolbar, completion, source colours) | rows: tab, template, preview, names, words, priority | 494 rows, 439 commands; 447 frequencies, 360 previews |
| `ui/kernel/src/kernel/latex-commands/completion.ts` | the catalogue + the TypeScript registry + own name sets | 12 delimiters, 9 operators, `\partial` |
| `ui/kernel` (TypeScript registry, `data/kernel/default-macros.json`) | the live editor's own copy (MathLive-derived) | as the Rust port |
| `core/convert/src/omml/read` | MathML -> LaTeX when a Word equation is read back | about 150 command literals |

MathType conversion works from MathML and knows no LaTeX command.

What the spread costs today (each found while measuring):

- `\bold` is `\mathbfit` in pictures and `\mathbf` in Word. `\nicefrac` has two different definitions in the Rust
  engine (rewrite table and default macros). `\pmqty` has four.
- The rewrite runs only for pictures, not in the live editor. `\sideset`, `\pod`, `\substack` and `\dots` are
  rewritten (`{}_a\sum^b`, `\quad(n)`, `array{c}`, `\ldots`), so the layout's amsmath code for them never runs in
  a picture. In the editor it does, so the editor and the picture differ.
- Drawn through the whole path (source -> parser -> layout), the LaTeX comparison cases match LaTeX in 428 of 446
  (cm) and 468 of 492 (ntx). Among the differences are `\sideset`, `\pod` and `\substack`, all caused by the rewrite.

## 2. The table

`core/typeset/src/commands/`: one file per package, plus `mod.rs` (lookup), `args.rs` (signatures) and `kinds.rs`
(the structure kinds). The code that reads and lays out a kind stays in `parse/` and `layout/` (`parse/commands/`
becomes `parse/kinds/`). Every reader asks the table; no reader compares a command name.

```rust
pub struct Command {
    /// without the backslash; [0] is the name TexType writes and looks recorded data up by, the rest are aliases
    pub names: &'static [&'static str],
    pub package: Package,
    pub mode: Mode,                      // Math | Text | Both
    /// xparse letters: s, o, m, g, t<token>, d<open><close>, e{chars}; a slot kind after `:` (m:text, m:si-number,
    /// o:position, m:matrix(pmatrix)); a kind checks its argument and writes an edited slot back
    pub args: &'static str,
    pub what: What,
    pub replaces: Option<Package>,       // the one other package that also defines a name of this entry
    pub latex: Latex,                    // what TexType writes back: AsWritten | Canonical
    pub mathml: Option<MathMl>,          // phase 2 (LaTeX -> MathML in Rust)
    pub word: Option<Word>,              // phase 3 (only where MathML -> OMML is not enough)
    pub editor: &'static [Editor],       // catalogue rows: tab, template, preview, names, words, priority
    pub samples: &'static [&'static str],
    pub piece: bool,                     // a piece other commands are built of (\joinrel): never offered while typing
}

pub enum What {
    /// One character: laid out from the profile's recorded meaning of names[0], else from `fallback` (LaTeX).
    Symbol { class: Class, char: Option<char>, fallback: Option<&'static str> },
    /// Defined by other LaTeX: `#1`..`#9`, `\IfValueTF`, `\IfNoValueTF`, `\IfBooleanTF` (and their T, F forms);
    /// laid out as its expansion.
    Defined(&'static str),
    /// Readings of one name, the first whose arguments match the input (`\qty`, `\braket`).
    Forms(&'static [Form]),              // Form { args, body }
    /// One of the closed set of structure kinds, its parameters here.
    Structure(Structure),
    Environment(Environment),
    /// Laid out from LaTeX's recorded math list for names[0]; TexType models nothing more.
    Recorded,
}
```

How an entry is laid out, never by its name: `Symbol` and `Recorded` from the recorded data; `Defined` and `Forms`
from the expansion (the recorded data of the name is not used, so a definition decides); `Structure` and
`Environment` by their kind.

Structure kinds (from today's 153 definitions and the layout's name branches): fraction (style, bar, delimiters,
continued), radical, accent, over/under line, brace, bracket, over arrow (fill, under), extensible arrow (kerns,
fill, label spaces), stack (over, under, both, `\stackrel`), fence, sized delimiter, operator (limits, name), math
class, math style, alphabet (family role, bbm), bold, size, colour, colour box, text box (`\mbox \fbox \framebox
\boxed \hbox`), phantom, smash, lap, space, rule, negation, dots, primes, modulo (`\pmod \pod \mod`), sideset,
substack, text, annotation, invisible (`\label \notag`), tag, intertext, cancel, cancel-to, tensor, indices,
mhchem, placeholder, slot (`\kernelmacroarg`), table rule, cell wrapper, length setting, macro definition, siunitx
number / unit / angle / list / range, physics matrix generator, derivative. A new kind is a design change; a new
command is an entry.

`Environment` holds the rows kind (matrix with delimiters, small, starred; cases with side, display, text column;
align family; gather; multline; split; array; subarray; tabular; lines), the cell mode, the optional position
argument and whether rows are display lines.

TeX syntax stays in the parser, in one list: `{ } ^ _ & \\ \cr`, `\left \middle \right` (and `\mleft \mright`),
`\begin \end`, `\limits \nolimits \displaylimits`, `\relax \bgroup \egroup \csname \noexpand \string`. These are
not commands of the table.

Files, aliases, conflicts:

- One file per package: `latex`, `amsmath`, `amssymb`, `mathtools`, `bm`, `xcolor`, `mathrsfs`, `stmaryrd`,
  `upgreek`, `esint`, `cancel`, `physics`, `braket`, `bbm`, `siunitx`, `derivative`, `mhchem`, `tensor`, `newtx`,
  `exam_zh`, `unicode_math` (`\symbf` ...), `texvc` (`\R \Alpha \lang` ...), `input` (spellings no package defines,
  e.g. `\bold`), `own` (`\placeholder \kernelmacroarg \imaginaryI` ...).
- Aliases are further names of one entry (`\dv` = `\derivative`). Recorded data is looked up by names[0], so an
  alias draws as its first name in every profile.
- The table is built in a fixed package order, as a preamble loads packages. A name in two packages is an error
  unless the later entry says `replaces: Some(that package)`; so every conflict is one visible line in one entry.
  Readings that TexType tells apart by their arguments (`\qty`: siunitx or physics; `\braket`: physics or
  braket.sty) are one entry with `Forms`.
- User macros (`\newcommand` in a formula, `ParseOptions.macros`) are entries made at run time, looked up first.

Testing one entry:

- Table tests: names unique after `replaces`; every signature and body parses; every sample parses with no unknown
  command and draws in both profiles.
- LaTeX check: `tools/latex-record` (new, Node, runs TeX Live) records each sample as a LaTeX comparison case
  (`testing/corpus/tex-layout/cases/<package>/`, both profiles) and records the meaning, `$\cmd$` list and
  `$\cmd{x}$` list of new names into the profile data. `tests/latex_path.rs` draws each case's source through the
  whole path and compares glyphs and rules with LaTeX's, minus a listed known-differences file.
- Pictures: once a sample matches LaTeX, its two pictures are stored (`svg-cm.jsonl`, `svg-ntx.jsonl`) and
  `tests/pictures.rs` keeps them.

TeX is only needed to record; the tests read the stored files.

## 3. Where each special case goes

| Today | Goes to |
|---|---|
| `expand` `MACROS` (core aliases, physics, braced forms, `\nicefrac`, unicode-math, input aliases) | `Defined` entries in their package file |
| `expand/braket.rs` | the `\braket` entry's `Forms` (physics two-group, braket.sty bar form, physics one-group) |
| `PACKAGE_COMMANDS` | gone: an entry with a signature is read with it |
| package reader `read()` (physics, braket.sty, bbm) | signature + `Defined`/`Forms` body per entry |
| siunitx reader, number and unit formatting | siunitx structure kinds; the unit table stays data in `kinds` |
| physics matrix generators | one structure kind |
| argument writers (matrix, text, number, unit, angle) | slot kinds in signatures |
| `\qty` siunitx/physics test | `Forms`, siunitx first (its number slot rejects a non-number) |
| `Registry.functions` | `Structure` entries |
| `Registry.symbols`, `TEXT_SYMBOLS` | `Symbol` entries (mode Text for text symbols) |
| `unicode.rs`, `delimiters.rs`, first-symbol-of-a-code-point rule | index built from `Symbol.char`; delimiter = class Open/Close/Delimiter |
| `Registry.environments` | `Environment` entries |
| `DEFAULT_MACROS` | `Defined` entries (texvc, mathtools colons, braket, amsmath, own) |
| physics matrix wrappers (parser const, environments.rs, two macro tables, reader) | the 16 physics entries |
| no stored source for `\llap \rlap \class \cssId \htmlData` | property of the lap and annotation kinds |
| `scan_macro` skip list | gone (one entry per name) |
| `[t|b|c]` of `aligned gathered alignedat` | slot kind `o:position` |
| `tabular` text cells; `cases*` text column; `MULTILINE` | `Environment` fields |
| table rules, cell wrappers | table-rule and cell-wrapper kinds with their signatures |
| `\placeholder`, `\setlength`/`\def` array lengths, `\newcommand` kin | own and latex entries of the placeholder, length-setting and macro-definition kinds |
| `\kernelmacroarg` | own entry, slot kind |
| `defined_serialize` | `latex` of the physics matrix entries and `\substack` |
| serializer: alphabets, sizes, `\textcolor`, `\bm` (and the layout's copy in `alphabet_command`) | index from the alphabet, size and colour entries |
| layout `command_atom`: math styles, `\overline \underline`, 8 class commands, `\not`, `\operatorname`, 8 annotations, `\rule`, `\label \notag \nonumber`, `\tag`, `\intertext`, dots, `\mbox`, primes | their kinds |
| layout `macro_`: `\pmod \pod \mod`, `\sideset`, `\vcentcolon`, `\substack`, `\mathbbm` | modulo, sideset, math class, substack, alphabet kinds |
| `layout/packages.rs` (`\overbracket` ... `\tensor`, mhchem arrows) | their kinds |
| `over_arrow`, `ext_arrow`, `ext_harpoons`, `smart_dots`, `Roles::alphabet`, matrix delimiters | parameters in the entries |
| `RIGHT_DELIM_TOKENS` | a flag on those entries (amsmath's list) |
| stmaryrd, upgreek tables | `Symbol` entries; recorded once the preamble loads these packages |
| exam-zh signs, rare integrals, bbm letters (outline data) | `Symbol` entries whose recording is the outline set; negation via the negation kind |
| newtxmath `\not=` -> `\ne`, `<`, `>` | recorded with the ntx profile |
| `\|` = `\Vert` in `meaning()` | alias |
| `knows_command` (32 cm / 62 ntx recorded-only names) | explicit `Recorded` or `Symbol` entries |
| MathJax macros and rewrite passes | `mathml` (phase 2, done: removed) |
| catalogue rows | `editor`; until the editor reads the table, the catalogue file is generated from it |
| the candidates offered while a command is typed | the table's math commands, but not what only a table or document has (rules, spanning cells, definitions, lengths), not a `piece` |
| command frequencies | stay measured data keyed by name |

## 4. Migration

Each step keeps `tests/oracle.rs` and `tests/pictures.rs` green; a step may be split by package file.

| Step | Change | Tests |
|---|---|---|
| 0 | Baselines, no engine change: add `tests/latex_path.rs` (known differences today: 18 cm, 24 ntx). Store the 2,264 extra pictures (now compared with the TypeScript from `target/`) as `svg-extra-cm.jsonl` and `svg-extra-ntx.jsonl`, written by the Rust engine, which the TypeScript comparison proves identical. | new product truth |
| 1 | `commands/` with the schema; symbols and environments become entries; the registry reads them. | `parse.rs` proves no tree changed |
| 2 | Functions become `Structure` entries; the 153 definitions become kinds. | same |
| 3 | Default macros and package commands become entries; `PACKAGE_COMMANDS`, the reader's `read()`, the writers and the parser's name checks read entries. | same |
| 4 | Layout dispatch by kind; layout tables move into entries; recorded-only names get entries; `knows_command` goes. | pictures, `latex_path` |
| 5 | Retire the port proofs that cannot follow deliberate change: `parse.rs`, the TypeScript extra-pictures test, `tools/typeset-compare/parse*` and `pictures-extra.ts`. | stored extra pictures take over |
| 6 | Remove `expand/`: its rewrites become `Defined` entries laid out from their body. `expand.rs` and `tools/typeset-compare/expand.ts` go with it (replaced functionality). Trees change here on purpose (a macro atom instead of rewritten text). | pictures unchanged; any change is shown to the owner first |
| 7 | Entries that follow LaTeX instead of the old rewrite, one owner decision each (section 6). | changed pictures shown as differences, re-stored only when approved; `latex_path` known differences shrink |
| 8 | Physics, braket.sty and bbm readers become signatures and bodies. | stored extra pictures |
| 9 | `tools/latex-record`; first it must reproduce existing cases and data exactly. Then the new commands; the MathJax macros and the catalogue file are generated from the table until phase 2 and the editor read it. | per-entry checks |

Done: step 0. `tests/latex_path.rs` draws every case's source through `render::layout_formula` (new: the picture
path up to shipout, split out of `render_engine_svg` without change) and compares box, glyphs and rules as
`oracle.rs` does: 428 of 446 (cm) and 468 of 492 (ntx) match, as measured above. The 18 and 24 differences are listed
in `testing/corpus/tex-layout/latex-path-known-differences-cm.json` and `-ntx.json` (`file`, `source`, `reason`;
reason "today: <first problem>", the rewrite named for `\sideset`, `\pod`, `\substack`);
`TYPESET_LATEX_PATH_WRITE=1` writes them anew. The extra pictures are stored as `svg-extra-cm.jsonl` and
`svg-extra-ntx.jsonl` (1,132 lines each, 2,264 in all; 20 formula/style pairs occur twice, as in the TypeScript dump):
`source`, `style`, then the picture or `error`, the options fixed as for the other stored pictures (16 px, black, id
prefix `f`, system Chinese font). They were written by the Rust engine (`TYPESET_PICTURES_STORE=1 cargo test
--test pictures`) and are byte for byte the TypeScript dump without its `letter` field; `pictures.rs` checks them.

Done: step 1. `src/commands/`: `mod.rs` (schema, table order, table tests), `args.rs` (signatures, so far `m` and
`o` with a slot kind), `kinds.rs` (`Environment`, `Rows`), and `latex`, `amsmath`, `amssymb`, `mathtools`,
`stmaryrd`, `upgreek`, `unicode_math`, `texvc`, `input`. 700 symbol entries (646 math, 36 text, 18 both) and 47
environments; the registry builds its symbol, text-symbol and environment maps and the index of typed characters
from them. `parse/commands/symbols.rs` is now `spacing.rs` (only the spacing functions); `TEXT_SYMBOLS`, the
symbol and environment registrations and the stmaryrd and upgreek lists of `kernel_commands.rs` are gone. Proof:
`parse.rs` 1,604 of 1,604 (strict), all other tests unchanged, and a one-off dump of the registry before and after
(664 symbols, the LaTeX of every code point below U+30000 in math and text, 55,770 parse trees with their LaTeX of
every symbol, character and environment in several forms): identical. Deviations from section 2:

- `What::Character(Symbol)` beside `What::Symbol(Symbol)`: characters (`+`, `(`, `A`, text `''`) are their own
  namespace, as `\/` and `/`, `\|` and `|`, `\~` and `~` differ. A name is unique per kind and mode; `'` and `-`
  are a math and a text character with different code points.
- `Symbol` has two more fields: `ams` (drawn from the AMS fonts in the editor; part of the parse tree) and
  `preferred`. Built in package order, the first-symbol-of-a-code-point rule would read typed U+2248, U+223C,
  U+2322, U+2323, U+22A8, U+221D and U+2907 as `\approx`, `\sim`, ... instead of `\thickapprox`, `\thicksim`,
  ... (the editor registered amssymb first), so those entries (and `\lparen`, `\rparen`) say `preferred`.
- No aliases yet: `\le`/`\leq`, `\to`/`\rightarrow` ... are separate entries. Names[0] decides the recorded data,
  so grouping them can change pictures; it belongs to step 4.
- `What` has only the variants implemented (`Symbol`, `Character`, `Environment`); `Defined`, `Forms`,
  `Structure`, `Recorded` come with their steps. `mathml` and `word` are empty placeholder types; `editor` holds
  the catalogue rows (step 9).
- The package of a symbol is a first attribution (the editor's "ams" variant, then lists); spellings no package
  defines are in `input`. `unicode.rs` `UNICODE_TO_LATEX` still comes first in the typed-character index (it also
  maps characters to non-symbols such as `\frac{1}{4}`).
- `Environment`: `rows` (`One`, `Equation`, `Multline`, `Split`, `Gather`, `Align`, `Eqnarray`, `Matrix`, `Cases`,
  `Subarray`, `Array`), `cells` (text for `tabular`), `root_only`, `display_lines`. The written-back arguments come
  from the signature (`string` and `position` slots), the position argument is the slot kind `o:position`. The
  parser and `atoms/array.rs` read cell mode, text column, display lines and column specification from the entry;
  the only environment name left in `parse/` is `lines` (the rows of `\displaylines`, a function). The layout still
  dispatches on environment names (`layout/arrays.rs`, step 4).

Done: step 2. Every function is a `Structure` entry: 397 entries, 401 names. Aliases share an entry only where one
package spells one command twice: `\ne \neq`, `\class \htmlClass`, `\cssId \htmlId`, `\style \htmlStyle`; every
other name has its own entry (names in one old definition often meant different commands, `\fbox` and `\hbox`).
Entries by package: `latex` 207, `input` 35, `amsmath` 33, `texvc` 26, `mathtools` 22, `unicode_math` 20, `physics`
18, `own` 8, `amssymb` 6, `esint` 5, and the new files `xcolor` 4, `cancel` 4, `tensor` 4, `mhchem` 2, `bm`,
`mathrsfs`, `siunitx` 1 each. `commands/kinds.rs` `Structure` has 62 kinds: Operator, BigOperator, MathOperator,
OperatorName, MathClass, Radical, Fraction (forms Command, Continued, Infix, InfixDelims, Above, General, Partial),
Middle, SizedDelimiter, Space (Named, Value, Root), Negation, Style, Size, FontSetting, Bold, Color, ColorBox,
FrameColorBox, BBox, Boxed, Text, TextBox, MathStyle, Emphasis, Wrapped, Tooltip, Annotation, MathChoice, CharCode,
Rule, Line, Stack (Over, Under, Both, Class), Phantom, Smash, Strut, Lap, Raise, Slot, Accent, WideAccent, Arc,
UnderTilde, TextAccent, Enclose, Cancel, CancelTo, OverArrow, ExtensibleArrow, Bracket, Register, Indices, Tensor,
Chemistry, ChemArrow, ChemLap, DisplayLines, Wrapper, Substack, Tag, Label, NoTag, Intertext. `parse/commands/` is
`parse/kinds/`: `mod.rs` maps a kind and its parameters to what the parser does, one file per family (operators,
fractions, styles, boxes, stacks, accents, enclose, packages, lines); the environments' atoms and the package
readers moved along unchanged. The registry builds its functions from the entries: the parameters from the
signature (`m`, `o` and slot kinds; they give exactly the old parameter templates), the mode restriction from
`mode`. Where a definition compared the command name, the entry has a parameter now (`\frac` and its forms, `\bigl`
..., the sizes, `\liminf`, `\Re`, `\ce`/`\pu`, `\stackrel`/`\stackbin`, `\operatorname*`, `\mathbin` ..., `\over`
/`\atop`/`\choose`, the physics matrices). Still taken from the name: the picture of the over arrows, arrows with
labels and wide accents, and the text of operator names. The parser's skip list in `scan_macro` asks the table
(Wrapper and Substack entries); `KERNEL_PHYSICS_MATRIX_WRAPPERS` is gone, its brackets are in the physics entries.
Proof: `parse.rs` 1,604 of 1,604 (strict), all other tests unchanged, and the registry dump of step 1 extended by
the 401 functions (parameters, infix, mode, applied mode, which parts they define) and about 32,000 parse trees with
their LaTeX (as written and without styles) of every function in 27 forms, in math, in text and inside `\text`:
identical but for two intended differences: `\~` is no longer in the symbol map (below), and `FunctionDef`'s
`is_function`, which nothing read, is gone. Deviations from section 2:

- A structure takes its name in both modes: the registry finds it before any symbol, and in a mode it does not work
  in the name means nothing. The uniqueness test counts it so. Two symbols had the name of a structure: `\~` (input,
  math) and `\!` (latex, text). Both are kept as `write_only` symbols, used only to write a character back: a typed
  `~` (U+007E) in math is written `\~`, a text `!` is written `\!`, and both read back as the structure (the text
  accent, the negative thin space). This is today's behaviour, kept unchanged; it wants an owner decision.
- Kinds hold the parameters the parser reads. What only the layout tells apart (the math style of `\displaystyle`
  ..., `\overline` and `\underline`, the frame of `\fbox`) it still reads by name (step 4).
- A kind that reads its own arguments (`\genfrac`, the text accents, `\tensor`, `\indices`, the wrappers) keeps the
  signature it had as a parameter template; the parser does not use it.
- The package of an entry is a first attribution, as for the symbols.

Step 3 starts from: the package reader (`kernel_packages.rs` `read()` with `crate::expand::package_commands()`)
still runs before the table in `scan_macro` and takes `\ang` and `\qty` before their entries; the argument writers are
registered by kind name in the registry; `parse/macros.rs` still defines the physics matrix and `\substack` macros
that the Wrapper and Substack entries shadow. Found while testing, not changed: parsing `\sbmqty[x]{a}{b}{c}` (a
physics matrix with a size that is not a number) does not finish; memory grows until the process is killed.

Done: step 3. The 317 default macros and the 122 package commands are entries; `parse/macros.rs` keeps only the
normalization of user macros. New `What` variants: `Defined` (body, `without_last` for a last `g`, `expand`,
`capture`), `Read(Reading)` (a package reading) and `Forms(&[Form])` (`Form { args, what }`, tried in order).
298 macros remain: 238 `Defined` entries (`texvc` 68, `physics` 47, `input` 35, `amsmath` 33, `own` 23,
`mathtools` 20, `latex` 6, `amssymb` 3, `braket` 2, `mhchem` 1) and 60 plain definitions that are the second form
of a package command (57 physics, `\Braket \Set \set`); used in text mode, or where the input is no form of the
package, as before. The 122 package commands: 46 `Read` entries (physics 34, siunitx 11, bbm 1), 60 `Forms` with a
plain definition, and 16 other `Forms`: `\qty` (siunitx `NumberUnit { strict }`, then physics `Quantity`) and the 15
LaTeX functions physics redefines (`\sin` ... `\ln`: physics `Trig`, then LaTeX's operator; in `physics.rs` with
`replaces: Latex`). `\braket` is `Forms`: braket.sty's bar form (`BraketBar`), physics' `InnerProduct`, the plain
definition. `commands/kinds.rs` `Reading` has 32 kinds (physics, braket.sty and bbm 24, siunitx 8); the reader functions
match the kind, not the name (`kernel_packages.rs` tries the entry's readings in order; a star left over still
rejects the command). `PACKAGE_COMMANDS` is gone; `expand::package_commands()` lists the entries with a reading.
The argument writers are found by the slot kind of the signature (`m:matrix(pmatrix)`, `m:text`, `m:si-number`,
`m:si-unit`, `m:si-angle`; `parse::kinds::slot_writer`); `Registry.package_scanner` and `argument_writers` are
gone. Signatures take `s`, `g`, `t<token>`, `d<open><close>`; a slot kind must be known (table test). New files
`braket`, `bbm`, and for the parser's own kinds `booktabs`, `arydshln`, `multirow` (three packages added).

Parser name checks now read entries: `\placeholder` (kind `Placeholder`, own), `\setlength` (`LengthSetting`
with its 5 lengths), `\def \newcommand \renewcommand \providecommand` (`MacroDefinition`, `\def` with
`\arraystretch`), the 11 table rules (`TableRule`, arguments from the signature: `\cmidrule` `o d() m`) and 3 cell
commands (`Cell`), the source kept by `\llap \rlap \class \cssId \htmlData` (a `verbatim` parameter of `Lap`
and `Annotation`; so `\htmlClass` and `\htmlId` are their own entries, as they behaved differently), the
`scan_macro` skip list (gone: no macro has a structure's name), `\kernelmacroarg` (the name of the `Slot` entry),
`\enclose` in the serializer and the serializer's size commands (from the `Size` entries). These kinds are not
functions of the registry (`Structure::read_by_parser`). Left: the syntax list, `\tabularnewline` and `\global`;
the delimiter names and `\prime` in `delims.rs`; an error atom `\hline` taken as a rule in `atoms/array.rs`; the
serializer's alphabets, `\textcolor`, `\colorbox`, `\bm`/`\mathbf` (with the layout's copy, step 4); the
`lines` environment.

Removed because no input reached them (each name was always read by its macro or reading first): the 18 `Wrapper`
structures (physics matrices, `\qq`, `\qqtext`) and kind `Wrapper`, their 18 macros and `\substack`'s macro;
the structures `\ang`, `\arccsc`, `\arcsec` (the reading always takes them), `\doublecap`, `\doublecup`,
`\liminf`, `\limsup`, `\mathstrut` (and kind `Strut`), `\mod` (the macro took them). Five names are both a
symbol and a definition: `\coloneq`, `\coloneqq`, `\colonequals`, `\restriction`, `\sslash` read as the
definition, their typed character as the symbol. Kept so (`Symbol.typed`, skipped by the uniqueness test); it
wants an owner decision, like `\~` and `\!`.

Proof: `TYPESET_PARSE_STRICT=1 cargo test -p typeset --release` green (parse.rs 1,604 of 1,604, pictures, oracle,
latex_path with the same 18/24 known differences, svg_cases, expand, mhchem); the step 2 dump extended by the
default macros (definition, arguments, flags), the package command list, every macro and package command name in
the 27 forms (719 names, 113,894 trees, and a few trees with user macros): every tree identical; the registry
differs only by the 27 removed functions and the 19 removed macros. `parse.rs`'s test against the TypeScript with
the same definitions stays skipped (its file is for the registry of step 1). One change for user macros: a user
macro named `\substack` (or a physics matrix in text mode) is no longer ignored.

Fixed: `\sbmqty[x]{a}{b}{c}` never finished. The `[` taken as the matrix's argument starts the column
specification of the small matrix, which runs past the group's end; the environment then met the `}` of its group
before any content, and the table-rule check (`scan_table_mark`) reset the parser's count of steps without progress
on every turn, so its guard never ended the loop. Backing out of that check now leaves the count as it was: the
environment ends at its group's brace, as `{\begin{matrix}a}` always did (unbalanced environment, the rest of the
formula is not read; the LaTeX written back is the input). physics.sty would print a small bracket matrix of `[`
followed by `x]{a}{b}{c}`; reading `[` as a cell instead of a column specification changes the trees of the
matrices that end today (`\pmqty[x]`), so it is left. A test parses the four bracket forms of six matrix commands
in a thread with a time limit.

Notes for step 4: the layout still dispatches by name on the atoms of defined and read commands (`MacroAtom`s
named `\pmod`, `\mathbbm` ...); `name_of(Structure)` gives a kind's first name. Readings keep their signatures as
documentation (the reader code reads the arguments); step 8 turns them into bodies.

Done: step 4. The layout lays out an atom by its entry, never by its name: `commands::lookup` finds the entry of a
name as written (a command with its backslash, or a character), `commands::symbol_named` its symbol (also the
`typed` and `write_only` ones: a symbol atom of such a name is that symbol), `commands::environment_of` an
environment, and `layout::structure_of` the kind an entry is laid out as (its structure, its structure form, or the
new `Defined::layout` of a defined command). Recorded data is looked up by `commands::recorded_name`: names[0], or a
symbol's `recorded` name (LaTeX's `\|` is `\Vert`). What moved into the entries:

- Kind parameters: `MathStyle(Display|Text|Script|ScriptScript)`, `Line { under }`, `TextBox { frame }`, `Lap { math }`,
  `Bracket { under }`, `Indices { star }`, `Tensor { star }`, `Tag { parens }`, `Intertext { short }`, `Bold { written }`,
  `Color { argument }`, `Space(Muskip | NoBreak | Value { mu } | Root { up })`, `Fraction::Infix { genfrac }` (`\brace`,
  `\brack`), `BigOperator { oval }` (`\oiiint`: `\iiint` with a contour oval), `OverArrow { picture: Brace |
  Arrow(fill) | None }`, `ExtensibleArrow(One(ExtArrow { kerns, fill, space }) | Pair(..) | None)` (the 21 arrows and 2
  harpoon pairs; the 9 others stay undrawn), `TableRule(Full | Columns | Booktabs(..) | CMid | MoreCMid)`, and
  `Style { alphabet: Some(Alphabet { family, written }) }` on the 13 alphabet entries (the family role, and the styles
  written back as the command). New kinds: `ChemSpace` (`\vtxceminispace`); for defined commands only (`Defined::layout`):
  `Modulo { parens, word }` (`\pmod \pod \mod`), `Sideset`, `Dots(..)` (the six `\dots...`), `CenteredColon`
  (`\vcentcolon`). `Reading::Style { bbm }` (`\mathbbm`). The arrow fills are data in `kinds::fills`
  (`FillPiece::Bar` is amsmath's `\relbar`/`\Relbar`).
- Environment rows: `One { display }`, `Equation { display }` (`subequations`), `Align { columns }` (`alignat`),
  `Matrix { starred }`. The layout uses the entry's matrix delimiters (`\vert`, `\Vert`): its own copy (`\lvert`,
  `\lVert`) had the same delimiter codes in both profiles, so the copy is gone.
- Symbol fields: `draw` (`Recorded`; `Glyph { font, class, code, large }` for stmaryrd's 53 symbols, two of them
  delimiters, and upgreek's 40; `Parts` for stmaryrd's six two-symbol arrows; `Outline` for exam-zh's `\backcong`,
  `\backsim`; `Dots` for `\cdots`; `Primes` for `\doubleprime`), `recorded` (`\|`), `delimiter` (`Like`: `\lparen`,
  `\rparen`, `\{`, `\}`; `Fontmath`: `\arrowvert`, `\Arrowvert`, `\bracevert`) and `right_delim` (amsmath's
  `\rightdelim@`: `)`, `]`, `\}`, `\rbrace`, `\rbrack`, `\rangle`, `\rceil`, `\rfloor`, `\rgroup`, `\rmoustache`; the sized
  closing delimiters by their kind). `newtx.rs`: newtxmath's `\not` before `=`, `<`, `>`.
- The layout tables are gone: stmaryrd and upgreek (now read from the entries; the 55 stmaryrd names of the old table
  that are no entry were never drawn, as an unknown command is "Unsupported LaTeX", and are dropped but for the three
  `*char` pieces, now part glyphs), over and extensible arrows, harpoon pairs, smart dots, `RIGHT_DELIM_TOKENS`,
  `Roles::alphabet` (now `Roles::family`), the matrix delimiters, the exam-zh signs, `\not=` -> `\ne`, `\|` = `\Vert`.
- `What::Recorded`: 63 entries (latex 17: fontmath.ltx's pieces `\relbar` ..., `\mathsterling` ...; amsmath 2: `\AmS`,
  `\idotsint`; esint 7; stmaryrd 2; newtx 35: `\nequiv` ...), the names drawn only because a profile records them
  (28 in cm, 56 in ntx). `knows_command` is gone: `Adapter::recorded` asks the entry and the profile's data, and the
  "Unsupported LaTeX" check asks it. The parser does not read `Recorded` entries yet (an unknown command that keeps
  its name, as before), so no tree changed.
- The serializer writes alphabets, `\mathbf`, `\bm`, `\textcolor` and `\colorbox` from the entries
  (`commands::alphabet_written`, `alphabet_of`, `name_of`); `serialize::alphabet_key` is shared with the layout.
- Aliases grouped where the recorded data of both names is identical in both profiles: `\rightarrow \to`, `\leftarrow
  \gets`, `\land \wedge`, `\lor \vee`, `\le \leq`, `\ge \geq`, `\ni \owns`, `\lnot \neg`, `\lll \llless`, `\ggg \gggtr`,
  `\doteqdot \Doteq`, `\square \Box`, `\coppa \koppa`, `\Coppa \Koppa`. The other 13 pairs of equal symbols differ in their
  recorded data and stay apart.
- `latex_text.rs`: LaTeX's text accents, split from `latex.rs` (over 1,000 lines); still package `latex`.
  `latex_structures.rs` (2026-12-05): LaTeX's environments and commands with arguments, split from `latex.rs` when the
  catalogue rows came; it follows `latex` in the table, so the order is unchanged.

Left as string literals in `layout/`: TeX syntax (`\right` at the end of a left-right body, `.` and `\.` as the null
delimiter); TeX's internal names looked up in the recorded data (`\n@tch@r`, `\downbracefill`, `\br@cext`, `\braceld`
..., `\,`), prefixes of recorded meanings (`\mathchar"`, `\delimiter`, `\DOTSB` ...); the lists the dots end as (`\ldots`,
`\cdots`, `\dotsi`); the `\hat` an accent atom without a command is drawn as; amsmath's own LaTeX for cases (`\lbrace`,
the preamble `@{}l@{\quad}l@{}` and its `\quad`); newtxmath's `\not<name>`/`\n<name>` rule; `RIGHT_FENCE`, the editor's
matching fence for a side typed `?` (it pairs `{` and `}` too, which are no command).

Proof: `TYPESET_PARSE_STRICT=1 cargo test -p typeset --release` green (as for step 3); a one-off dump of 163,092
sources (every name of the table, of the old layout literals and of the recorded data, 1,707 + table names, in 46
forms; every environment in 7 forms; 73 formulas for the moved tables; each also without the `expand` rewrite, as the
editor parses) in both profiles, display and inline: 652,368 pictures, every one byte-identical (SVG, box and missing
glyphs); and their 326,184 parse trees with the LaTeX written back (as written and without styles, math and text
mode): identical, but for one intended change. Fixed: a macro whose last argument is `\def` (or `\newcommand` ...)
at the end of the input panicked (`\sideset{_a}{^b}\def` without the rewrite: the parser read one token past the end,
and slicing the source there failed); `Parser::source_from` now clamps as JavaScript's `slice` did. The 16 pictures
and 8 trees of the four such sources in the dump were a panic before. Found, not changed: `smallmatrix*`,
`subequations` and `math` are drawn as a plain matrix.

Notes for steps 5-6: `delims.rs` still lists the delimiter names `\left` takes beyond open and close symbols, and the
parser writes `\prime`/`\doubleprime` for `'`; the `?` fence pairs stay in the layout. Step 6 lays out the rewritten
`\sideset`, `\pod`, `\substack`, `\dots...` by their kinds (already there).

`svg_cases.rs` (SVG writer against the TypeScript) and `mhchem.rs` (mhchem text against the TypeScript) know no
command; they stay until `ui/kernel` is removed.

Why parse trees and expansions are retired, not re-baselined: their reference is the TypeScript engine, which will
not follow. The stored pictures and the LaTeX cases are TexType's truth.

Done: step 5 (2026-12-03). Retired: `tests/parse.rs` (1,604 trees equal to the TypeScript atoms' JSON, last green
at step 4), the extra pictures' comparison with the TypeScript engine in `tests/pictures.rs`, and their tools
(`tools/typeset-compare/parse*`, `pictures-extra.ts`, `render-build.mjs`, `render-entry.ts`). The stored pictures
(3,262, `svg-extra-*` included), `latex_path.rs` and `oracle.rs` are the truth from here. `svg_cases.rs`,
`mhchem.rs` and `expand.rs` stay (`expand.rs` until step 6).

Done: step 6 (2026-12-03). `src/expand/` is gone, with `tests/expand.rs` and `tools/typeset-compare/expand.ts`;
`render_engine_svg` hands the source to the parser (after the app's custom symbols, the one text step left). Each of
the 104 rewrites the picture path applied is an entry marked `Defined::inline`: read as if its body stood in its
place, as the rewrite did. Its arguments are put in as written (no slots); it is laid out from its body even where
the profile records the name; its macro atom is left out of the list it stands in (style runs, the token amsmath's
dots look at), and scripts and `\limits` after it go to its body's last atom. Where it is read as an argument (an
unbraced argument, a delimiter), or when one of its own arguments is no item by itself (`\bf\vec{v}`, `\Bbb_1`),
its body replaces it in the input. `\name*` reads as the name and `*`. The `\braket` rewrite never ran on the
picture path (`\braket` is a package command); `expand::package_commands()` had no other user.

- New entries for names that had none: `\rm \sf \tt \cal \boldmath` (latex), `\pmb` (amsmath), the 17 `\sym...`
  (unicode_math), `\simbfit` (input).
- Entries changed to today's picture (step-7 candidates, marked in their files): `\bf \it \bfseries` (were switches),
  `\bold` (the Bold kind), `\substack` (the Substack kind), `\dots \dotsc \dotso \dotsb \dotsm \dotsi` (the Dots
  kinds), `\pod` (Modulo), `\sideset` (Sideset), `\nicefrac` (its other definition, `^{#1}\!\!/\!_{#2}`), and `\Bbb
  \frak` (alphabet structures; same pictures). The kinds stay in the layout for step 7.

Proof: `cargo test -p typeset --release` green (pictures 3,262 and 60 mhchem unchanged, `latex_path` the same 18/24
known differences, oracle, svg_cases, mhchem, table tests). A one-off dump before and after (the step 4 sources, 1,104
more for the new names and 93 typical formulas; 82,670 sources, both profiles, display and inline, 330,680
pictures): 172 sources differ, all inputs LaTeX rejects. 108: a former rewrite name without its arguments that had
no entry ("Unsupported LaTeX" before, now its body with an empty argument). 50: an argument missing at the end (or a
closing brace), where the parser read the old entry. 14: `%`, `\bgroup`, `\csname`, `\string`, `^`, `&` or `}` taken
as an argument, `\"` `\.` `\=` `\string` reading `\dots` raw, and mhchem's error naming `\dots` instead of
`\ldots`. Trees change as planned (a macro atom for the name).

For step 7: `target/command-table/step7.html` draws each candidate as today, as its entry following LaTeX would, and
LaTeX where a comparison case exists. Stored pictures each would change (both profiles), `latex_path` known
differences cm / ntx: `\sideset` 6, 18 -> 16 / 24 -> 22; `\pod` 6, 16 / 22; `\substack` 14, 16 / 20; the `\dots` family
6, but 20 / 26: the Dots kind draws `\dots` at the end of a formula unlike LaTeX, fix it first; `\bf \it \rm \sf \tt
\cal \bfseries` (switches) 8; `\bold` (`\mathbf`) 2; `\nicefrac` (the editor's definition) 2; `\boldmath` (nothing in
math) 0; `\pmb` 0 (an overprint kind is missing; previewed as `\boldsymbol`); `\varparallel \parallelslant` 0 (ntx
draws newtxmath's); `\diagdown` 0 (amssymb's); `\sslash` 0 (same picture, one definition to drop). Checked, no
change: `\thinspace` and kin (the recorded lists draw the same). A candidate that takes its LaTeX kind drops
`.inline()`.

Done: step 7 (2026-12-03). The owner took LaTeX's behaviour for every candidate; each entry dropped `.inline()`.

- `\sideset` (Sideset), `\pod` (Modulo), `\substack` (the Substack structure again), the six `\dots...` (Dots).
  Fixed first: the Dots kinds read the end of the formula as the LaTeX cases do (a case's source is followed by
  `\showlists`, so amsmath's `\extra@` adds no `\,`); `\dots` alone draws `\ldots` as LaTeX does (wide/089). The
  symbol `\cdots` still reads the end as `$` (with `\,`), as its stored pictures do, though amsmath has `\let\dotsb
  \cdots`: open, for the owner (an inline formula in a document ends with `$`, which gives the `\,`).
- `\bf \it \rm \sf \tt \cal` (now in `latex_text.rs`): latex.ltx's `\DeclareOldFontCommand` switches, to the end of
  the group: in text `\normalfont` and the font, in math the alphabet (`\mathbf`, `\mathit` ...); `\cal` only in
  math. `\bfseries` sets the text series in any mode (in math only a later `\text` shows it). The sheet's preview
  drew `\bf` and `\it` in math as italic (the entries before step 6); LaTeX draws `\mathbf` and `\mathit`, which
  is taken.
- `\bold` is `\mathbf{#1}` (bold upright); `\nicefrac` is `^{#1}\!\!/\!_{#2}` (the editor's definition, now the only
  one); `\boldmath` draws nothing (LaTeX: invalid in math mode); `\varparallel`, `\parallelslant` and `\diagdown`
  draw the profile's recording where it has one (newtxmath's `\varparallel` in ntx, amssymb's `\diagdown`);
  `\sslash` is stmaryrd's symbol only (the definition in `input.rs` is gone, the symbol is no longer `typed`).
- `\pmb`: new kind `Pmb`, amsbsy's `\pmb@`: the argument boxed in the style, three copies at -.8mu, -.4mu (raised
  .5mu) and 0, as `\binrel@` classes the argument.
- `tests/pictures.rs`: `TYPESET_PICTURES_STORE=1` writes every stored file anew (case lines keep their `file`); run
  at step 6's state it rewrote all five files byte for byte.

Stored pictures changed (30, all of candidates): `\sideset` 6 (wide/129 display and text, `\sideset{_a}{_b}\sum`;
both profiles), `\pod` 6 (wide/085, `\pod{x}`), `\substack` 14 (wide/128, ntx/014, `\substack{a\\b}`,
`\substack{a\\b\\c}`, `\sum_{\substack{i<n\\j<m}} x`, `\substack x`), `\bold{x}` 2, `\nicefrac{1}{2}` 2. The sheet's
other 14 stay: `\dots` (wide/089) after the fix, and the 8 of the switches, which LaTeX draws as they were.
`latex_path` known differences: cm 18 -> 12, ntx 24 -> 16 (the cases of `\sideset`, `\pod`, `\substack` match
LaTeX now; none added).

Checked against LaTeX on the whole path (texoracle runs of the cm and ntx preambles, not stored as cases): `\pmb{x}+
\pmb{\alpha}`, `a\pmb{+}b`, `x^{\pmb{y}}_{\pmb{A}}`, `\pmb{=}`, `{\bf x y}+z`, `\bf A^T B`, `{\rm d}x`, `{\rm
Re}\,z`, `x_{\rm max}`, `\cal L = T - V`, `\cal ABC`, `{\it ab}\,{\tt x}\,{\sf y}`, `\it x\rm y`, `\text{\bf bold}
x`, `\bfseries x\text{y}`, `\text{\rm x \sf y \tt z}`, `a\diagdown b`, `a\varparallel b` (ntx), `a\pod{m}`,
`\sum_{\substack{i<n\\ j<m}} a_{ij}`, `a_1+\dots+a_n`, `(a,\dots)`, `\int\dots\int f`: identical in both profiles.

Proof: `cargo test -p typeset --release` green after re-storing (pictures, `latex_path`, oracle, svg_cases, mhchem,
table tests); `cargo test --workspace` (213 passed), `cargo fmt --all --check`, `cargo clippy --workspace
--all-targets -- -D warnings`, `node tools/check-structure.mjs` green. The step 6 dump before and after (82,670
sources, both profiles, display and inline): 2,905 sources (11,204 pictures) differ, each holds a candidate name:
`\sideset` 1,616, `\pod` 42, `\substack` 31, the `\dots` family 958 (amsmath's choice by the next token), the
switches 108, `\bold` 19, `\pmb` 37, `\nicefrac` 37, `\boldmath` 20, `\sslash` 7, `\varparallel \parallelslant` 44,
`\diagdown` 40 (56 sources hold two of them); none without one.

Found, not changed: a switch with a rest argument inside `[...]` reads past the `]` (`\sqrt[\bf 3]{x}`, as
`\sqrt[\rmfamily 3]{x}` and `\sqrt[\em 3]{x}` already do); text italics (`\text{a {\it b} c}`) draw no glyph without
the app's measure hook, as before; the 17 `\sym...` (unicode_math) are still former rewrites marked as candidates.

Done: step 7b (2026-12-03, awaiting the owner's look; not committed). The sheet is `target/command-table/step7b.html`
(today, after, LaTeX from real runs made for it: pdfLaTeX with the cm or ntx preamble plus the package named, display as
`\[...\]`, text as `$...$` in a paragraph; item 7 XeLaTeX + unicode-math).

- One meaning per name: `Symbol.typed` and `Symbol.write_only` are gone. `\coloneq`, `\coloneqq` are only mathtools'
  definitions; a typed U+2254 reads as `\coloneq` (`Defined.typed`, `commands::typed_command`; unicode-math's name of the
  character): in cm the typed character drew nothing, now mathtools' sign; in ntx newtxmath's recorded glyph as before
  (newtxmath defines `\coloneq` before mathtools' `\providecommand`). `\restriction` is an alias of `\upharpoonright`
  (amssymb's `\let`); a typed U+21BE is `\upharpoonright`. `\colonequals` keeps its definition (`\coloneq`); only its
  typed symbol is gone. Open, for the owner: colonequals.sty defines `\colonequals` differently (no -1.2mu kern) and its
  other names are mathtools' and newtxmath's too. Other names of two meanings: none left; `\qty`, `\braket`, physics'
  trigonometric functions and plain second forms are forms told apart by their arguments (decided).
- Physics matrices: a first `[` of the content is a cell's (`\pmqty[x]{a}` draws physics.sty's matrix of `[`, then
  `x]a`). Found with it and fixed: physics.sty sets `\pmqty`, `\bmqty`, `\vmqty`, `\Pmqty`, `\mdet`, `\sPmqty` as their
  `\left...\right` (inner) and `\spmqty`, `\sbmqty`, `\svmqty`, `\smdet` inside `\pqty`/`\bqty`/`\vqty` (a group); the
  reader's `\mathord` is gone for them (`Reading::Matrix { braces }`).
- `smallmatrix*`: mathtools' small matrix with one alignment (`o:string`, `[l|c|r]`); `subequations`: its content laid out
  as it stands; `math`: its content in text style. None is a plain matrix any more.
- LaTeX written back: a typed `~` in math is written `~` (TeX's tie, what it draws), a text `!` is written `!`.
  `tests/round_trip.rs`: every symbol and character entry by each name and its typed character (1,411 forms) is written
  as for an edited formula and read again: a name reads back as the same tree, a typed character draws the same picture
  as its LaTeX in both profiles, the LaTeX reads back as itself.
- Dots at the end: real documents add amsmath's `\,` after `\dots`, `\cdots`, `\dotsb`, `\dotsc`, `\dotsm`, `\dotso` at the
  end of an inline formula (`$` follows) and not in a display (`\]`, a macro; `$$` would add it); `\ldots`, `\dotsi` never.
  The Dots kinds and the symbol `\cdots` now read the end so. The comparison cases misrepresent inline formulas there:
  they are recorded with `\showlists` before `$`; affected: `wide/089-text` (cm, ntx), now a known difference with that
  reason (cm 12 -> 13, ntx 16 -> 17). The corpus is not rewritten.
- A switch inside `[...]` ends at its `]` (`Parser::in_optional_argument`): `\sqrt[\bf 3]{x}`, `\rmfamily`, `\em`.
- The 17 `\sym...`: not changed; the sheet compares them with unicode-math and proposes one kind that maps each letter by its
  class as unicode-math does (bold-style=TeX), onto the profile's fonts, the nearest where a font is missing.

Stored pictures changed (10): `wide/089-text` (`\dots`, cm and ntx), and in both extra files `\cdots`, `\begin{math}x\end{math}`,
`\begin{subequations}x\end{subequations}`, `\begin{smallmatrix*}a&b\end{smallmatrix*}` (display). The step 6 dump before and after
(its 82,670 sources and 52 for these items, both profiles, display and inline): 408 sources (1,116 pictures) differ,
each holding a name of an item (10 hold two): colon names 6, physics matrices 120, the environments 24, dots 263 (at the
formula's end, or before a command that adds nothing there), switches in `[...]` 5; none without one.

Found, not changed: dots at the end of an alphabet or colour group (`\mathbf{\cdots}`, `\textcolor{blue}{\cdots}`) read the
formula's end, where LaTeX meets the group's `}`; the text accent `\~` falls back to an acute accent for letters it does not
know (MathLive's table); a typed character in text is a text atom, its LaTeX (`\ss`) a symbol atom (same picture).

Done: the 17 `\sym...` (2026-12-03). The owner took the proposal of the step 7b sheet. One kind,
`Structure::UnicodeAlphabet`, with the face of each kind of character: Latin capitals, Latin small letters, Greek
capitals, Greek small letters, digits (other characters stay). A `Face` is a `Letter` (`Kept`, `Alphabet(family)`,
`Bbm`, `Symbol(package)`: upgreek's upright letter) and `bold` (bm's bold symbols); the 17 entries in `unicode_math.rs`
differ only in these. The atom keeps the command and its argument (written back as `\symbf{...}`). The layout draws
each character by its kind from the context at the command (`Ctx::unicode`), a run of one face as the pdfLaTeX alphabet
it stands for (`\mathbf{...}` a group, bm's bold symbols none); an alphabet set inside the argument wins. `\simbfit`
(input) stays `\symbfit{#1}`. The pictures equal the sheet's proposal (17 commands, both profiles). Kept from the
proposal where XeLaTeX differs beyond the font: `\symbfit` Γ regular italic, digits bold; `\symbfup` α upgreek's,
regular weight; `\symbb` Γ not double-struck; `\symcal`, `\symscr` small letters italic; `\symbfcal`, `\symbfscr`,
`\symbffrak` Greek and digits bold; `\symsfup`, `\symsfit`, `\symtt` Γ sans or typewriter, `\symsfit` digits sans;
`\symbfsfup`, `\symbfsfit` α bold serif italic, `\symbfsfit` digits bold.

Stored pictures changed: none (none holds a `\sym...`); `latex_path` the same. The step 7b dump before and after (its
82,667 sources and 34 for the alphabets, both profiles, display and inline): 351 sources (1,332 pictures) differ, each
holding a `\sym...` name (8 only `\simbfit`); none without one. 34 of them (136 pictures) are now errors, as for
`\mathbf`: `\symbf*{x}` and `\symbf\limits_a^b` (inputs LaTeX rejects).

Done: step 8 (2026-12-03). physics.sty, braket.sty and bbm.sty commands are signatures and bodies: a `Defined`
entry or form with `xparse` is read in math mode by its whole signature (`parse/kinds/kernel_body.rs`), its body
expanded with the arguments as slots, as the reader code did. 109 bodies: physics 107 (34 entries, 73 forms beside a
plain definition or LaTeX's operator), siunitx's `\qty` (physics' `\quantity` as its second form), bbm's `\mathbbm`
(`.layout(Structure::Bbm)`, the new layout-only kind of its outline letters). `Reading` keeps 9 kinds: braket.sty's
`Bars` (`\Braket \Set \set`: braket.sty makes `|` active, the argument is split at its bars) and the 8 siunitx ones;
the 23 others and their reader code (`kernel_packages_physics.rs`, now `kernel_braket.rs` with the bars only) are gone.
Adding a physics command is an entry: a signature and a body after physics.sty.

- Bodies: `#n` is argument n by its place in the signature: its slot where it first appears, a copy after; inside
  `\vphantom` a copy only; `#+n` a slot again (the power of `\dv`, editable in numerator and denominator as before);
  a `t` gives its token (`#1l(` is `\bigl(`). xparse's `\IfBooleanTF`, `\IfValueTF`, `\IfNoValueTF` and their `T`/`F`
  forms. `\begin{<matrix>}#n\end{<matrix>}` makes the slot the matrix (physics' generators `\imat` ... written out,
  the slot kind `matrix:<matrix>`), `\text{#n}` the text (`\qq`). Repeated bodies are written once as `macro_rules!`
  in `physics.rs` (physics' own helpers: `\braces`, `\fbraces`, `\fractype` ...).
- Signature reader: `G{<default>}` (a group, else an argument with the default: `\bra{a}\ket` has an empty slot); `t`
  with several tokens (one of them: `t\big\Big\bigg\Bigg`); `?n` / `?!n` after a letter (read only when argument n
  is / is not given: physics' `l` is `s t\big\Big\bigg\Bigg?!1`, `\dv` reads no `(..)` after a function, `\eval`
  reads one of `{..}`, `[..|`, `(..|`); a `t` command right before an `s` takes the stars written after it (`\ket*`).
  Checks of a form: `:given` (its opening token comes next: LaTeX's `\sin` is physics' only as `\sin[2](x)`),
  `:none` (not given), `:bar` (a `|` of its own: braket.sty's `\braket{\phi|\psi}`). The slot kinds
  `matrix(<environment>)` (the body decides now) and `m:text` on `\qq` are gone from the signatures.
- These signatures are what TexType reads, which is not always physics.sty's: physics.sty reads `s t\big t\Big t\bigg
  t\Bigg`, so `\abs*\big{x}` would take both; TexType takes the star and reads `\big` as the argument, as before.

Proof: `cargo test -p typeset --release` green (pictures, `latex_path` with the same 13/17 known differences, oracle,
round_trip, svg_cases, mhchem, table tests). A dump before and after of every physics, braket, bbm and siunitx name
(171 names, with aliases) in 178 forms (stars, optional arguments, one to six groups, parentheses, brackets, bars,
sizes, `\ket` after `\bra`, matrix generators, nested, missing and unclosed arguments, in text and inside other
commands; 30,438 sources): the pictures in both profiles, display and inline, and the trees with the LaTeX written
back (as written, expanded, and both for an edited formula) in math, inline and text mode: identical.

Done: step 9 (first new commands, 2026-12-03).

- `\nequiv`, `\notequiv` (`newtx.rs`): one `Symbol` entry, a relation, U+2262 (typing ≢ gives `\nequiv`), written
  back as typed. In ntx its recorded meaning draws newtxmath's glyph (`\mathchar"362E`, for both names). In cm no
  font has it: `Symbol.fallback` (`\not\equiv`, now drawn: its commands in a row, each from the profile's
  recording, `layout/math.rs` `fallback_row`) gives what LaTeX draws for `\not\equiv`. Before, `\nequiv` drew only
  in ntx and `\notequiv` nowhere.
- Physics derivatives compared with physics.sty 1.3 (`\derivative \partialderivative \functionalderivative
  \differential \variation` and their short names): one difference. physics reads `d()` always; after the
  two-group form (`\dv{f}{x}(y)`, `\pdv{f}{x}{y}(z)`) the `(..)` is read and dropped. The signatures were
  `d()?!4` (not read, drawn after the fraction); now `d()`, the bodies already leave it out. The written LaTeX
  keeps it. The order, the one-group operator form, the mixed partial (order not used), the star (`\flatfrac`),
  `(..)` after the variable, spaces before optional arguments and `\dd`/`\var` with and without order, group and
  parentheses already matched LaTeX.
- Guarded by LaTeX comparison cases: `cases/physics`, `profiles/ntx/cases/physics` (65 forms recorded with
  `\usepackage{physics}`), `cases/nequiv`, `profiles/ntx/cases/nequiv` (5 forms; cm with `\newcommand\nequiv{\not\equiv}`
  and `\notequiv` alike, ntx with `\notequiv` as `\nequiv`), display and text, made by the texoracle recorder (the
  Python tooling outside the repository, as the other cases; `tools/latex-record` is still to come). All match on the
  whole path and in `oracle.rs`; their pictures are stored (`svg-cm.jsonl`, `svg-ntx.jsonl`, 140 lines each).
  `latex_path` known differences unchanged (13 cm, 17 ntx).
- Dump before and after (15 names in 68 forms, 24 `\not`/`\nequiv` sources, 1,042 in all; both profiles, display and inline,
  trees and LaTeX written back): 161 sources differ, each a derivative with `(..)` after the two-group form, a
  `\nequiv` (cm pictures; ntx unchanged), a `\notequiv` or a typed ≢.

Done: step 9, the catalogue (2026-12-05). The 494 rows of `command-catalogue.json` are `Command::editor` rows
(`commands/catalogue/`, one file per toolbar tab of an entry's first row; `Editor` with `row(tab, priority, name,
name_en, words)` and setters for what does not follow from the entry: command, template, preview, id, variant). A row
belongs to the entry of its command's first name (`\begin{x}` the environment, `\left(` the delimiter); a command
the table lacks (a search alias such as `\dashint`) to its template's first command; the 11 script templates
(`x^{}`, `{}_{}x` ...) are syntax and a list of their own. `commands::catalogue()` gives the rows, the script
templates first, then in table order; the file is generated from it (`tests/catalogue.rs`, `TYPESET_CATALOGUE_WRITE=1`)
and every template and preview draws. The toolbar's arrangement moved out of the file's order into
`resources/symbols/toolbar-tabs.json`. Proof: the rows equal the old file's field for field; today's editor offers
the same candidates for all 2,152 recorded prefixes with the file in table order.

## 5. Sketches

`\nequiv`, `\notequiv`:

```rust
Command { names: &["nequiv", "notequiv"], package: Newtx, mode: Math, args: "",
    what: Symbol { class: Rel, char: Some('≢'), fallback: Some(r"\not\equiv") },
    replaces: None, latex: AsWritten, mathml: None, word: None,
    editor: &[Editor::relation("不恒等于", "Not equivalent", r"a\nequiv b")],
    samples: &[r"a\nequiv b", r"a\notequiv b"] }
```

In ntx the recorded meaning of `\nequiv` (`\mathchar"362E`) draws newtxmath's glyph, for both names. In cm no
package of the preamble defines it, so it is `\not\equiv` as LaTeX draws that. Today `\nequiv` draws only in ntx
(recorded-only) and `\notequiv` nowhere.

Physics derivatives (a sketch; bodies follow `physics.sty`):

```rust
// \derivative{s o m g d()}: \fractype is \frac, or \flatfrac when starred
defined(&["derivative", "dv"], Physics, "s o m g d()", r"\IfBooleanTF{#1}{\flatfrac}{\frac}
    {\mathrm{d}\IfValueT{#2}{^{#2}}\IfValueT{#4}{ #3}}
    {\mathrm{d}\IfNoValueTF{#4}{#3}{#4}\IfValueT{#2}{^{#2}}}\IfNoValueT{#4}{\IfValueT{#5}{\left(#5\right)}}"),
// \partialderivative{s o m g g d()}: two variables give \partial^2 #3 over \partial #4 \partial #5
defined(&["partialderivative", "pderivative", "pdv"], Physics, "s o m g g d()", r"..."),
defined(&["functionalderivative", "fderivative", "fdv"], Physics, "s o m g d()", r"..."),
defined(&["differential", "dd"], Physics, "o g d()", r"..."),
defined(&["variation", "var"], Physics, "o g d()", r"..."),
```

The optional order, the one-argument operator form (`\dv{x}`), the mixed partial (`\pdv{f}{x}{y}`) and the
argument in parentheses are signature letters, not code. The reader already follows these rules; step 8 moves them
into the bodies. One difference to settle: `physics.sty` also reads `(...)` after the two-group form and drops it;
the port does not read it.

Derivative package (`derivative.sty` 1.4: `\DeclareDerivative{\odv}{\mathrm{d}}`, signature `s o m t/ t! m
e{_^}`):

```rust
structure(&["odv"], Derivative, "s o m t/ t! m e{_^}", Structure::Derivative { d: r"\mathrm{d}", rules: Ordinary }),
structure(&["mdv"], Derivative, "s o m t/ t! m e{_^}", Structure::Derivative { d: r"\mathrm{D}", rules: Ordinary }),
structure(&["adv"], Derivative, "s o m t/ t! m e{_^}", Structure::Derivative { d: r"\Delta", rules: Ordinary }),
structure(&["jdv"], Derivative, "s o m t/ t! m e{_^}", Structure::Derivative { d: r"\partial", rules: Jacobian }),
structure(&["pdv"], Derivative, ..., Structure::Derivative { d: r"\partial", rules: Partial }) // see 6.1
structure(&["odif"], Derivative, "o m", Structure::Differential { d: r"\mathrm{d}" }), // \mdif \pdif \fdif \adif \jdif alike
```

The derivative kind does the argument work `derivative.sty` does: the variable list split at commas, the order in
`[..]` per variable, the total order summed, `*` (function after the fraction), `/` (slash), `!` (compact), `_`/`^`
(evaluation). Its result is LaTeX, laid out as an expansion. `\derivset` options are not read; the package defaults
apply.

## 6. Decisions for the owner

Decided 2026-12-02 (docs/DECISIONS.md): 1 and 2: physics only, the derivative package is not followed (no
conflicts; `\odif` unchanged; the derivative sketches in section 5 are dropped); 3 as written (`latex: AsWritten`); 4 LaTeX for
every name, each changed picture shown first; 6 yes; 7 Rust source. 5 stays as proposed: the preamble of the
packages TexType already follows (physics included), and a package is added when its commands are asked for and it
conflicts with none.

1. `\pdv` (and `\fdv`): physics reads `s o m g g d()` (third group = mixed partial, one group = operator, `*` =
   slash fraction); derivative reads `s o m t/ t! m e{_^}` (comma list of variables, two groups always, `*` =
   function after the fraction). Options: (a) physics, as today, and derivative's other commands added; (b)
   derivative, existing physics formulas change; (c) tell them apart by form like `\qty`, where `*` must take one
   meaning. A document cannot load both packages, so this also decides what TexType's LaTeX assumes.
2. `\odif`: today an own macro for upright d without argument; derivative's `\odif{x}` takes the variable.
3. `\nequiv` in Computer Modern drawn as `\not\equiv`? And does copied LaTeX keep `\nequiv`/`\notequiv` as typed
   (a document needs newtxmath or a definition) or write `\not\equiv`? The same question for every package command
   (`latex: AsWritten | Canonical`).
4. Old rewrite or LaTeX, name by name (step 7): `\sideset`, `\pod`, `\substack` (14 stored pictures, both profiles,
   differ from LaTeX today because of the rewrite; how close they come to LaTeX without it is still to measure); `\dots \dotsb \dotsc \dotsi \dotsm \dotso` (always `\ldots` / `\cdots` today, amsmath chooses by the next
   token); `\bf \rm \it \sf \tt \cal` (one argument today, `\bf x y` bolds only x; in LaTeX a switch to the group's
   end); `\bold` (pictures bold italic, Word bold); `\pmb`; `\nicefrac` (pick one definition); `\sslash`
   (`\mathbin{⫽}` or stmaryrd's glyph).
5. The reference preambles for recording: confirm the packages (today implied: amsmath, amssymb, mathtools,
   mathrsfs, bm, xcolor, stmaryrd, upgreek, esint, cancel; newtxmath for ntx). Physics and derivative clash, so
   their samples need separate preambles.
6. Retire `parse.rs` and `expand.rs` and store the 2,264 extra pictures as new expected results (step 0, step 5).
7. Entries as Rust source (no new dependency, checked by the compiler) or as data files read at build time (TOML
   needs a new dependency).

## 7. Open questions and risks

- Step 6 can change pictures at the edges: arguments are read by the parser instead of the rewrite's scanner, a
  macro atom keeps its own boundaries, and a recorded list must not take over from the body. The stored pictures
  (998 + 2,264) catch it; every change goes to the owner.
- Step 2 is the largest: 153 definitions merged into about 50 kinds. It must finish while `parse.rs` still proves
  that no tree changed.
- The live editor keeps the TypeScript registry until the GPUI editor reads the table. Names changed in step 7, and
  new commands, look different there (new commands show as text) until then. For the rewritten names the editor and
  the picture already differ today.
- Since phase 2 a new command reaches Word and MathType through the table itself (`core/typeset/src/mathml`); a new
  structure kind does not compile without its MathML.
- `tools/latex-record` must be written from scratch (the recording tools were Python and stayed outside). TeX Live
  2025 may record different numbers than the data was made with, so it records only new names, after it has
  reproduced existing cases exactly.
- The app's custom symbols are still a text rewrite in front of the parser (`render::set_custom_symbols`). They are
  user data; they could become run-time entries like user macros. Not part of this plan.
- `\boxed`, `\colorbox`, `\fcolorbox`, `\hline` in `array` and `\hat{\hat{x}}` differ from LaTeX on the whole path
  for reasons other than commands; they stay known differences of `latex_path.rs`.

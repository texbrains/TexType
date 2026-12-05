# LaTeX to MathML in Rust (phase 2)

Plan for moving LaTeX -> MathML out of the hidden web view into `core/typeset`, so Word and MathType equations come
from the same command table as the pictures. Measured on `gpui-migration` at 97f0030 (2026-12-03). The study's
scripts and outputs are in `target/mathml-study/` (not committed).

## 1. The path today

```
app/src/sessions.rs (insert, edit), sessions/conversions.rs (LaTeX in text, conversions)
  -> sessions/formulas.rs produce(latex, display)          display: Wanted.display, or a new MathType object on a slide
  -> app/src/render.rs mathml()                             waits for the hidden web view (30 s timeout, first start included)
  -> ui/app-ui/render.html -> ui/kernel/src/render/page.ts
  -> ui/kernel/src/mathml/latex-to-mathml.ts latexToMathMl(latex, display)
  -> core/convert: omml::mathml_to_omml (+ numbered_equation, insertion_omml, presentation_omml on slides)
                   or mathtype::equation::new / edited (MTEF + picture)
```

`latexToMathMl` in order:

| Stage | What it does |
|---|---|
| text passes | CR/LF; `\tensor`/`\indices` as staggered scripts; `normalizePackageLatexCommands`: siunitx options dropped, `\left\llbracket` unscaled, `\braket` forms, `\qty` (siunitx or physics), `\bar`/`\square` inside units, physics matrix shorthands, `\dv \pdv \fdv`, then the fixed macros (up to 12 passes); Unicode integrals as commands; 5 upright constants (`\differentialD` ...); empty and placeholder checks; `\[..\]` unwrapped; several rows -> `aligned`; custom symbols -> their `ommlFallback` |
| MathJax 3.2.2 | TeX input with all 35 packages except `noundefined` and `noerrors`, plus TexType's `kernel-explicit-math-font`; `macros` = `KERNEL_MATHML_MACROS`, about 472 names: 177 generated parity macros, 33 extended integrals, 148 handwritten (which include 143 package-layer macros: 22 core aliases, 103 physics, 18 others; 29 of them redefined by the handwritten ones). Display is MathJax's `display` option (`display="block"`). An unknown command is an error naming it. |
| after MathJax | operator glyphs in math alphabets set to the variant MathJax's SVG font really uses; each big operator's operand wrapped in one `mrow` (the editor's operand rule); `data-mjx-texclass="OP"` kept on `mi`; no `merror` allowed |

The macro layer is a second command table, and it disagrees with the Rust one. Measured on today's build:

| Input | Word gets today | The table (pictures) |
|---|---|---|
| `a\nequiv b` | error: MathJax does not know `\nequiv` | ≢ (step 9) |
| `\vb{x}` | bold italic x (`\boldsymbol`) | upright bold (physics) |
| `\abs*{x}` | `|∗|` then x outside the bars | bars round x, not sized |
| `\pdv{f}{x}{y}` | ∂f/∂x followed by y | mixed partial |
| `\SI{1e3}{\meter\per\second}` | 1 e 3, then m / s (options and formatting dropped) | the siunitx reading (number and unit formatted) |
| `\textsc{Abc}`, `\widecheck{AB}` | plain text; a narrow ˇ | small caps; a wide check |
| `\sideset`, `\pod`, `\substack`, `\dots`... | still the old rewrites (core aliases) | LaTeX's (step 7) |

Of the 3,313 corpus formulas below, 291 (9%) pass through a TexType macro or rewrite pass; the rest is plain MathJax.

## 2. What pins the MathML today

| Oracle | Rows | Compares | Today |
|---|---|---|---|
| `testing/corpus/omml/latex-to-mathml.jsonl` (`ui/kernel/test/latex-mathml.test.mjs`) | 178 | LaTeX -> MathML text, exact | 178 same |
| `testing/corpus/omml/mathml-to-omml.json` (`core/convert` omml tests) | 236 (178 share a source with the row above) | MathML -> OMML (C# writer), exact | green |
| full C# writer corpus, outside the repo (VPS `visualtex-mac-port/v2/forward.json`, 2026-10-16) | 3,176, of them 1,760 with LaTeX | LaTeX, MathML, OMML | MathML: 970 same, 790 differ only by the operand `mrow` (added later); Rust OMML of the stored MathML = C# OMML in 1,760 of 1,760 |
| `testing/corpus/mathtype/import.jsonl` (`core/convert/tests/mathtype.rs`) | 662 (632 with MathType's records, 30 refused by MathType) | MathML (today's kernel output) -> MTEF against MathType 7.9's own import | MathML 662 same |
| `testing/corpus/mathtype/read.jsonl`, `pictures.jsonl` | 768, 4,659 | MTEF -> MathML; MathType pictures | not LaTeX -> MathML |
| `testing/corpus/omml/omml-to-latex.json` | 136 | Word -> LaTeX (read direction) | not affected |
| `testing/corpus/tex-layout/mathml-cm.jsonl` (`ui/kernel/test/mathml.test.mjs`) | 446 | the editor's own MathML (MathLive's writer, copy as MathML), not the Word path | unchanged |
| Office e2e (`hosts/windows/tests/Office/e2e.mjs`, `e2e-slides.mjs`, `budgets.mjs`) | flows | insert, edit, read back, convert, speed in Word, PowerPoint, WPS | the final check |

`core/formula-format` records carry a `mathml` field; nothing in the app fills it yet.

## 3. Measured differences

All corpus formulas, unique by (LaTeX, display): 3,313 (forward 1,760, latex-to-mathml 178, import 662, LaTeX
comparison cases 446, extra pictures 1,118). Each went through MathJax (today's path), the Rust engine
(`render::layout_formula`), and as a stand-in for "MathML from the atom tree", the kernel's existing atom writer
(MathLive's `atom-to-math-ml.ts`, on the TypeScript atoms the Rust parser reproduced until step 5). Both MathMLs
went through the Rust OMML writer.

Who accepts what:

| | MathJax accepts | MathJax refuses |
|---|---|---|
| engine accepts | 3,062 | 211: 106 malformed input the engine draws leniently (`x^`, `\hspace` without unit, unbalanced braces), 103 commands MathJax lacks (`tabular`, `\intertext`, booktabs, `\multicolumn`, `\hdotsfor`, `\cline`, siunitx lists, `\xmat`, `\tensor` forms ...), 2 placeholders; all from the extra pictures |
| engine refuses | 12: `\def`/`\newcommand`/`\DeclareMathOperator` definitions, `\verb`, `CD`, `\pu{\degree C}`, `\abs**`, `\textsl` (no cmsl10 metrics) | 28 |

Atom MathML (MathLive's writer) against MathJax's, as Word OMML, 3,074 rows MathJax converts:

| Result | Rows |
|---|---|
| identical OMML | 578 (19%) |
| same text, other properties or structure (invisible-times runs, no operand grouping, no `m:func`) | 725 (24%) |
| text differs only in invisible characters | 88 (3%) |
| text differs (ℝ as a character instead of R with double-struck; ∣ for `|`; raw LaTeX for atoms the writer skips) | 1,567 (51%) |
| the OMML writer fails on that MathML | 116 (4%) |

The atom tree holds everything needed; MathLive's writer just writes another dialect. `core/convert`'s passes are
ports of a C# converter tuned on MathJax's MathML, so the new writer must write MathJax's shapes. That set is small:
MathJax used 25 elements in the corpus, and the OMML writer reads about 20 attributes (`data-mjx-texclass`,
`data-mjx-pseudoscript`, `stretchy`, `fence`, `symmetric`, `mathvariant`, `accent`, `accentunder`,
`linethickness`, `scriptlevel`, `width`/`height`/`depth`, `mathcolor`, `columnalign`, `columnlines`, `rowlines`,
`frame`, `notation`, `bevelled`). `data-mjx-variant`, `-alternate`, `-auto-op`, `form`, `movablelimits`,
`displaystyle`, spacing and size attributes are not read and need not be written.

## 4. Options

| | (A) port MathJax to Rust | (B) MathML from TexType's atom tree | (C) hybrid |
|---|---|---|---|
| What | TeX input (35 packages, about 21,000 lines of TypeScript), MmlTree (7,500), operator dictionary, the 472 macros and the rewrite passes | one writer in `core/typeset` that walks the atoms the layout walks and writes each kind once | (B), with MathJax kept for formulas using kinds not yet written |
| Command tables | two, forever (MathJax's plus ours); against DECISIONS 2026-12-02 | one | one at the end, two meanwhile |
| Word vs pictures | still differ (table above) | same reading | same once done |
| Yardstick | MathML text, byte for byte | OMML and MTEF, with reviewed differences | as (B) |
| Effort | 3 to 6 weeks | about 4 days (writer 2,500 to 3,500 lines) | (B) plus the switch logic; keeps the web view longer |

Recommendation: **(B)**. (C) only if the long tail stalls after step M2; it is not planned.

## 5. Design (B)

`core/typeset/src/mathml/`:

| File | Holds |
|---|---|
| `mod.rs` | `latex_to_mathml(latex, display) -> Result<String, String>`: the same parse and the same unknown-command error as `render::layout_formula`, then the writer; the custom-symbol hook as for pictures (their `ommlFallback`) |
| `atoms.rs` | one function per `AtomKind` (the kinds the layout handles): groups, scripts, fractions, radicals, `\left..\right`, sized delimiters, spacing, boxes, arrays |
| `kinds.rs` | one exhaustive `match` over `Structure` and `Rows`, parameters from the entry, as `layout/` dispatches: a new kind does not compile without its MathML; a new command of an existing kind needs nothing |
| `tokens.rs` | `mi`/`mo`/`mn`/`mtext` as MathJax makes them: digits and decimal point into one `mn`, multi-letter `mi`, classes as `data-mjx-texclass`, fences `stretchy`/`fence`/`symmetric`, `mathvariant` from style and alphabet |
| `operands.rs` | the n-ary operand `mrow` (port of `operands.ts` and `layout/operand-scope.ts`, 160 lines) |
| `variants.rs` | the operator fallback in math alphabets, as a table read once from MathJax's font data (replaces `operator-variants.ts`) |

How an entry gets its MathML: `Symbol`/`Character` from `char` and `class`; `Defined`, `Forms`, `Read` from
their expansion, as laid out; `Structure`, `Environment` from their kind. The `mathml` field stays `None` except
where that is not enough:

```rust
pub enum MathMl {
    /// one token for a symbol without a code point or one Word must see as another character
    Token { element: Token /* Mi | Mo | Mn | Mtext */, text: &'static str },
    /// write this LaTeX instead (as Word's form of a picture-only construct)
    As(&'static str),
}
```

Table test: every `Recorded` entry (no `char`) has `mathml`, so every command the engine draws reaches Word.

Checking:

- **Truth** (step M0): today's results frozen before any change, `testing/corpus/mathml/word.jsonl`: `source`,
  `latex`, `display`, `omml` (`mathml_to_omml` of MathJax's MathML), `mtef` (the Equation Native the MathType
  writer makes from it), or `error`; all 3,313 formulas, the forward corpus's LaTeX rows included (about 7 MB).
  MathJax's MathML text is kept beside it for diagnosis only.
- **Test** `core/convert/tests/mathml.rs` (`typeset` as a dev-dependency): for every row, OMML and
  MTEF from the new MathML must equal the stored ones, minus `testing/corpus/mathml/known-differences.json`
  (`source`, `reason`). Different MathML with the same OMML and MTEF is fine and never listed.
- **Reasons**: `meaning` (the table reads the command as LaTeX does, the macro did not: `\vb`, `\sideset`), `fixed`
  (today's result is wrong: `\abs*`, `\pdv` mixed, `\nequiv`), `accepted` (MathJax refused, the engine draws it),
  `accepted-shape` (same meaning, other OMML on a stress string, reviewed by group: not a writer mistake), `shape`
  (same meaning, other OMML: to be fixed, not accepted; the test fails while one is listed).
- **Owner review**: per batch, in `claude-work\TexType-review\`: `mathml-<step>.docx` (a table: LaTeX, today's
  Word equation, the new one, as native equations, so Word itself draws both) and `mathml-<step>.html` (the same
  rows with TexType's picture and the first OMML difference). Approved rows are re-stored, as pictures are.

## 6. Steps

| Step | Change | Verified by |
|---|---|---|
| M0 | `word.jsonl` from today's path (a one-off tool beside `tools/typeset-compare`, removed at M5) | it reproduces `latex-to-mathml.jsonl` 178/178 and `import.jsonl`'s MathML 662/662 (both measured) |
| M1 | writer for tokens, scripts, fractions, radicals, fences, spaces, text, styles, alphabets, accents, arrays; contract written in `mod.rs` | `core/convert/tests/mathml.rs`: count of identical rows; aim 90% |
| M2 | every `Structure` and `Rows` kind (physics, siunitx, mhchem, tensor, cancel, tables, tags); `mathml` for recorded-only entries | every row identical or listed with a reason; no `shape` left |
| M3 | review sheet to the owner; approved rows re-stored | owner |
| M4 | `produce` calls `typeset::mathml::latex_to_mathml`; `app equation` runs without a web view | Office e2e: Word full, mathtype, convert; PowerPoint and WPS slides; budgets |
| M5 | remove `ui/kernel/src/mathml`, `render/page.ts`, `ui/app-ui/render.html`, the page code in `app/src/render.rs`, the MathJax-only macro maps and passes, `mathjax-full`, `latex-mathml.test.mjs` and `latex-to-mathml.jsonl` (superseded); COMMANDS.md, ARCHITECTURE.md, zh, SOURCES.md | `npm run check` |

Done (M0, 2026-12-04): `testing/corpus/mathml/word.jsonl`, 3,313 rows (`source`, `latex`, `display`, then `omml`
without the root's namespace declarations and `mtef` base64, or `error`), 9.7 MB: 3,074 converted, 239 refused by
MathJax, 104 of the converted have no MathType data (`mtefError`, a character MathType cannot draw). The forward
corpus's 1,760 LaTeX rows are in it (`source` `forward:...`; a source in both displays ends in `@display`/`@inline`).
`tools/mathml-truth/mathjax.mjs` makes `target/mathml-truth/mathjax.jsonl` (MathJax's MathML, kept there for
diagnosis) and checks it against the oracles: `latex-to-mathml.jsonl` 178 of 178 and `import.jsonl` 662 of 662 the
same MathML; `MATHML_TRUTH_STORE=1 cargo test -p convert --test mathml` stores `word.jsonl` from it.

Done (M1, M2, 2026-12-04): `core/typeset/src/mathml/` (`mod.rs` contract and lists, `tokens.rs`, `atoms.rs`,
`kinds.rs` one exhaustive match over `Structure`, `arrays.rs` one over `Rows`, `operands.rs`, `tables.rs`).
`latex_to_mathml(latex, &EngineSvgOptions)` runs inside the picture path's layout (same parse, custom symbols and
errors). Two facts the atoms had lost are kept by the parser, outside the atom JSON: `Tree::arguments` (the argument
of a style or mode command: `\mathbf{A}\mathbf{B}` is two groups) and `Tree::typed` (a character typed as itself).
Operator limits come from LaTeX's recorded list (`\sup` has limits, `\sin` not). `Command::mathml`
(`commands/mathml.rs`) is set for the 62 recorded-only entries and `\limsup`, `\liminf`, `\injlim`, `\projlim`,
`\bmod`. Tests: `core/typeset/tests/mathml.rs` (every recorded-only entry has its MathML; every entry the engine
draws gives MathML with content) and `core/convert/tests/mathml.rs` (`typeset` a dev-dependency): of the 3,313 rows
2,089 give the same OMML and MathType data, 28 are refused by both; the rest are listed in
`testing/corpus/mathml/differences.json` with a reason and a note: `meaning` 730 (of them 397 only because x² is now
read as x^{2}), `fixed` 50, `accepted` 211, `refused` 12 (MathJax converted them, the engine draws none: `\def`,
`\verb`, `CD`, ...; owner decision), `shape` 193 (188 of them generated fuzz formulas; still to be fixed).

Shape fixes (2026-12-04): `\mathop`/`\operatorname*` limits move beside the name outside display style (MathJax's
movable limits; `\operatorname*` is `\displaylimits` in LaTeX too), a style argument inside `\operatorname` is one
ordinary group, accents take their math alphabet, typed characters outside MathJax's operator ranges (`×`) are
identifiers, `\text` white space as MathJax's textmacros, `\bbox` padding alone is written; 24 rows identical now
(`import:layout-wide-0380` was wrongly `fixed`), `c!{\vrule}c` `fixed`, typed U+00A0 in text `meaning` (the tokenizer
reads it as a space); `meaning` 734, `fixed` 51, `accepted` 211, `refused` 12, `shape` 164 (all long stress strings).

Engine fixes found on the way (stored pictures re-stored, 10 per profile, `svg-extra-*.jsonl`; review page
`claude-work\TexType-review\engine-fixes.html`): a run of Unicode super- or subscript characters is one script
(`x²³` is `x^{23}`, as unicode-math reads it; the parser drew a literal caret); xcolor's colour model
(`\textcolor[rgb]{1,0,0}{x}`, models rgb, RGB, HTML, gray, cmyk, cmy); extpfeil's and mhchem's arrow pairs
(`\xtofrom`, `\xleftrightarrows`, `\longrightleftharpoons` ...) are drawn; `\renewcommand\name{..}` without
braces. Review files for M3: `word-equations.docx` and `word-equations.html` (every non-`shape` row; the HTML starts
with a summary per reason; nothing accepted).

Shape triage (2026-12-04): the 164 `shape` rows (82 stress strings, display and inline) grouped by their first
OMML difference (against MathJax's result with x² written as x^{2}, spaces in text folded). Fixed, general rules:
a trailing cell written empty is a cell (`\begin{matrix}a&\end{matrix}` stays a 1x2 matrix; padding cells, the
least columns and display lines still are none), an empty cell of an alignment gets no `{}`, a character of an
upright range (CJK) in `\mathit` stays upright; 10 rows identical, 36 now only the x² reading (`meaning`). Accepted
(`accepted-shape`, 122 rows, the note names the group): typed U+00A0 in text read as a space (16, owner decision
pending), empty or one-character style groups splitting MathJax's runs (24), a script after an empty style group
taking the atom before as base, as the picture does (18), aligned's `{}` by column as amsmath puts it where MathJax
puts it before a leading operator (22), a symbol in a math alphabet styled otherwise (10), a big operator's operand
not ending in a space (10), n-ary objects of operators with empty or odd scripts or joined typed operators (12),
`{}_{..}^{..}` as prescripts (4), function application after a letter (4), `\underline` over `\underset` (2).
`shape` 0. Found on the way: `~` in text was a literal tilde (picture and Word); it is TeX's no-break space now
(`\text{a~~b}` gives Word two U+00A0; the picture folds them into one space, as it folds typed U+00A0). Counts:
`meaning` 766, `fixed` 51, `accepted` 211, `accepted-shape` 122, `refused` 12.

Done (M3, 2026-12-04): the owner approved every reviewed difference. `word.jsonl` holds the Rust path's results now
(same row format; the 40 formulas the engine refuses, the 12 `refused` among them, store the engine's error), and
`core/convert/tests/mathml.rs` fails on any change to a row; `MATHML_STORE=1` stores them after a review.
`differences.json` and the MathJax results are gone from the tree (git history, 36a31f9, keeps both).

Space fixes (2026-12-04, owner-approved): a typed U+00A0 is a fixed space, as `~` (never folded with the white
space beside it, in math and text), and `\ ` in text is a space, as in LaTeX (it drew a backslash); a fixed space
in text takes no space factor, as TeX's `\ `. Changed: 156 Word rows (150 of them stress strings with U+00A0 in
`\text`), no earlier stored picture; 7 formulas per profile added to `svg-extra-*.jsonl` and 14 rows to
`word.jsonl` (`space:*`) as their test. Review page `claude-work\TexType-review\space-fixes.html`.

Done (M4, 2026-12-04): `produce` (app/src/sessions/formulas.rs) takes its MathML from `render::mathml`, which calls
`typeset::mathml::latex_to_mathml` with the pictures' options and the app's measuring of installed fonts; an error is
the engine's (`Unsupported LaTeX: \name`), worded for the user in `app/src/sessions/reasons.rs` (Chinese when
Windows shows Chinese, as the add-ins' texts; the conversion summaries and the editor window show the same words).
`app equation` runs without starting the windows. The editor window joins several rows into one `aligned` itself
(`latexOf`), which the MathJax path did. The letter and Chinese fonts are the user's (`style.fontProfile` "cm" or
"ntx", `style.cjkFont`; `render::FormulaFonts`), read from the settings with each request: a Word equation follows
the document and a MathType object holds no style of ours, so no narrower scope applies. `app render` and
`app equation` draw in the defaults (`app render --times` in newtx).

Done (M5, 2026-12-04): removed the render page (`ui/kernel/src/render/page.ts`, `ui/app-ui/render.html` and
`src/render.ts`, the page code and commands in `app/src/render.rs` and `shell.rs`, `app/capabilities/render.json`),
`ui/kernel/src/mathml`, the MathJax macro maps and passes (`parity-macros.generated.ts`, `tensor-index.ts`, the
macro maps, rewrite passes and checks of `compatibility.ts`, the MathML and SVG maps of `extended-integrals.ts`,
`unwrapSingleLatexDisplayMath`, `expandCustomSymbolsForMathMl`), `mathjax-full`, `tools/mathml-truth`,
`latex-mathml.test.mjs` and `testing/corpus/omml/latex-to-mathml.jsonl` (superseded by `word.jsonl`).
Kept until the GPUI editor replaces the TypeScript one: `physics-macros.ts`, `package-macros.ts`, `kernel-macros.ts`
with `compatibility.ts`'s `\braket` reading (the live editor and its clipboard checks read them) and
`mathml-cm.jsonl` (the editor's copy as MathML, MathLive's writer); after that the Rust writer also serves
copy-as-MathML. The editor's own display is not changed by the space fixes (it is the TypeScript engine).

## 7. Owner decisions

1. (B): Word and MathType follow the table; their result changes where the old macros differed (section 1),
   each change shown first.
2. Malformed input the engine draws (106 corpus rows): a Word equation as well (one parser, the picture and Word
   agree), or refused as today?
3. The MathML text is no longer MathJax's; the truth is the Word and MathType result (`word.jsonl`). The
   forward corpus's 1,760 LaTeX rows enter the repository as part of it.

## 8. Risks

- `core/convert`'s OMML passes and the MathType writer were tuned on MathJax's shapes; an unseen shape can break
  them (MathLive's MathML failed in 116 rows). The 3,313-row comparison of OMML and MTEF catches it.
- Small MathJax habits change OMML (texclass on `mrow`, `mstyle` round spaces, `data-mjx-pseudoscript` primes,
  accent flags, digit grouping); the test prints the first difference per row.
- The corpus has few custom symbols and no user macros; both go through the same hooks as pictures.
- Word -> LaTeX (`core/convert/src/omml/read`, about 150 command literals) remains a separate list (phase 3
  candidate).

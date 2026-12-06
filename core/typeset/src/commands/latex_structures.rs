//! LaTeX's own environments and commands with arguments (fontmath.ltx, latex.ltx): operators, fractions, roots,
//! delimiters, spaces, styles, sizes, fonts, boxes, over and under, accents. Its characters and symbols are `latex`.

use super::catalogue::{calculus, common, matrix, relation, structure};
use super::kinds::{
    big_operator, fills, integral, rows, style,
    Cell::Multicolumn,
    Family,
    Fraction::{Above, InfixDelims},
    Limits::{Adjacent, OverUnder},
    MathStyle::{Display, Script, ScriptScript},
    OverPicture,
    Rows::{Array, Eqnarray, Equation, One},
    Space::{Named, NoBreak, Value},
    Stack::Class,
    Structure::{self, *},
    TableRule::{Columns, Full},
    FUNCTION_NAME,
};
use super::Class::{Bin, Close, Inner, Open, Ord, Punct, Rel};
use super::{
    mi, mo, named_operator, recorded, Command, MathMl,
    Mode::{Both, Text},
    Package,
};

use super::latex::{
    d, e, f, font, fraction, fraktur_operator, genfrac_infix, infix, math_alphabet, operator, over,
    phantom, sized, text, under, ARRAY_LENGTHS, CAL, MUSKIP, SF, TT, UP, WITH_DELIMS,
};

pub const COMMANDS: &[Command] = &[
    // environments
    // the older \(...\) and \[...\]
    e(
        &["math"],
        "",
        rows(One {
            center: false,
            display: false,
        })
        .root(),
    ),
    e(
        &["displaymath"],
        "",
        rows(One {
            center: false,
            display: true,
        })
        .root(),
    ),
    // a text environment, here with math content too
    e(
        &["center"],
        "",
        rows(One {
            center: true,
            display: false,
        })
        .root(),
    ),
    e(&["equation"], "", rows(Equation { display: true })),
    e(&["eqnarray"], "", rows(Eqnarray).root().lines()),
    e(&["eqnarray*"], "", rows(Eqnarray).root().lines()),
    e(&["array"], "m:colspec", rows(Array)).editor(matrix::AUGMENTED_MATRIX),
    // LaTeX's tabular (\text{\begin{tabular}{|l|r|}...}): its cells are text
    e(&["tabular"], "m:colspec", rows(Array).text()),
    // commands with arguments, switches
    // operator names
    f(&["arg"], "", FUNCTION_NAME),
    f(&["deg"], "", FUNCTION_NAME),
    f(&["dim"], "", FUNCTION_NAME),
    f(&["exp"], "", FUNCTION_NAME).editor(calculus::EXP),
    f(&["gcd"], "", FUNCTION_NAME),
    f(&["hom"], "", FUNCTION_NAME),
    f(&["inf"], "", FUNCTION_NAME),
    f(&["ker"], "", FUNCTION_NAME),
    f(&["lg"], "", FUNCTION_NAME),
    f(&["Pr"], "", FUNCTION_NAME),
    f(&["sup"], "", FUNCTION_NAME),
    f(&["lim"], "", operator(None, OverUnder, false)).editor(calculus::LIM),
    // with limits
    f(&["det"], "", operator(None, OverUnder, true)).editor(matrix::DET),
    f(&["max"], "", operator(None, OverUnder, true)).editor(calculus::MAX),
    f(&["min"], "", operator(None, OverUnder, true)).editor(calculus::MIN),
    f(&["Re"], "", fraktur_operator("\u{211c}")),
    f(&["Im"], "", fraktur_operator("\u{2111}")),
    // big operators with limits
    f(&["sum"], "", big_operator('\u{2211}')).editor(calculus::SUM),
    f(&["prod"], "", big_operator('\u{220f}')).editor(calculus::PROD),
    f(&["bigcup"], "", big_operator('\u{22c3}')).editor(calculus::BIGCUP_LIMITS),
    f(&["bigcap"], "", big_operator('\u{22c2}')).editor(calculus::BIGCAP_LIMITS),
    f(&["coprod"], "", big_operator('\u{2210}')).editor(calculus::COPRODUCT),
    f(&["bigvee"], "", big_operator('\u{22c1}')).editor(calculus::BIGVEE_LIMITS),
    f(&["bigwedge"], "", big_operator('\u{22c0}')).editor(calculus::BIGWEDGE_LIMITS),
    f(&["biguplus"], "", big_operator('\u{2a04}')).editor(calculus::BIGUPLUS_LIMITS),
    f(&["bigotimes"], "", big_operator('\u{2a02}')).editor(calculus::BIGOTIMES_LIMITS),
    f(&["bigoplus"], "", big_operator('\u{2a01}')).editor(calculus::BIGOPLUS_LIMITS),
    f(&["bigodot"], "", big_operator('\u{2a00}')).editor(calculus::BIGODOT_LIMITS),
    f(&["bigsqcup"], "", big_operator('\u{2a06}')).editor(calculus::BIGSQCUP_LIMITS),
    f(&["intop"], "", big_operator('\u{222b}')),
    // a symbol that does not grow
    f(
        &["smallint"],
        "",
        operator(Some("\u{222b}"), Adjacent, false),
    ),
    // no limits (larger in display style, centered on the axis)
    f(&["int"], "", integral('\u{222b}', false)).editor(calculus::INT),
    f(&["oint"], "", integral('\u{222e}', false)).editor(calculus::OINT),
    f(&["sqcup"], "", integral('\u{2294}', false)),
    f(&["sqcap"], "", integral('\u{2293}', false)),
    f(&["uplus"], "", integral('\u{228e}', false)),
    f(&["wr"], "", integral('\u{2240}', false)),
    f(&["amalg"], "", integral('\u{2a3f}', false)),
    f(&["mathop"], "m", MathOperator)
        .mode(Both)
        .editor(matrix::MATH_OPERATOR),
    f(&["mathbin"], "m", MathClass(Bin))
        .mode(Both)
        .editor(structure::CORE_MATHBIN),
    f(&["mathrel"], "m", MathClass(Rel))
        .mode(Both)
        .editor(relation::CORE_MATHREL),
    f(&["mathopen"], "m", MathClass(Open)).mode(Both),
    f(&["mathclose"], "m", MathClass(Close)).mode(Both),
    f(&["mathpunct"], "m", MathClass(Punct)).mode(Both),
    f(&["mathord"], "m", MathClass(Ord)).mode(Both),
    f(&["mathinner"], "m", MathClass(Inner)).mode(Both),
    // roots, fractions
    f(&["sqrt"], "o m:expression", Radical).editor(structure::SQRT),
    f(
        &["frac"],
        "m:expression m:expression",
        fraction(true, None, None),
    )
    .editor(structure::FRAC),
    f(&["over"], "", infix(true, None)).mode(Both),
    f(&["atop"], "", infix(false, None)).mode(Both),
    f(&["choose"], "", infix(false, Some(("(", ")")))).mode(Both),
    f(&["brace"], "", genfrac_infix(("\\lbrace", "\\rbrace"))).mode(Both),
    f(&["brack"], "", genfrac_infix(("\\lbrack", "\\rbrack"))).mode(Both),
    f(
        &["overwithdelims"],
        WITH_DELIMS,
        Fraction(InfixDelims { bar: true }),
    )
    .mode(Both),
    f(
        &["atopwithdelims"],
        WITH_DELIMS,
        Fraction(InfixDelims { bar: false }),
    )
    .mode(Both),
    f(&["above"], "m m m:value", Fraction(Above { delims: false })).mode(Both),
    f(
        &["abovewithdelims"],
        "m m m:delim m:delim m:value",
        Fraction(Above { delims: true }),
    )
    .mode(Both),
    // delimiters
    f(&["middle"], "m:delim", Middle),
    f(&["bigl"], "m:delim", sized(Open, 1)).mode(Both),
    f(&["Bigl"], "m:delim", sized(Open, 2)).mode(Both),
    f(&["biggl"], "m:delim", sized(Open, 3)).mode(Both),
    f(&["Biggl"], "m:delim", sized(Open, 4)).mode(Both),
    f(&["bigr"], "m:delim", sized(Close, 1)).mode(Both),
    f(&["Bigr"], "m:delim", sized(Close, 2)).mode(Both),
    f(&["biggr"], "m:delim", sized(Close, 3)).mode(Both),
    f(&["Biggr"], "m:delim", sized(Close, 4)).mode(Both),
    f(&["bigm"], "m:delim", sized(Rel, 1)).mode(Both),
    f(&["Bigm"], "m:delim", sized(Rel, 2)).mode(Both),
    f(&["biggm"], "m:delim", sized(Rel, 3)).mode(Both),
    f(&["Biggm"], "m:delim", sized(Rel, 4)).mode(Both),
    f(&["big"], "m:delim", sized(Ord, 1)).mode(Both),
    f(&["Big"], "m:delim", sized(Ord, 2)).mode(Both),
    f(&["bigg"], "m:delim", sized(Ord, 3)).mode(Both),
    f(&["Bigg"], "m:delim", sized(Ord, 4)).mode(Both),
    // spaces
    f(&["!"], "", MUSKIP).mode(Both),
    f(&[","], "", MUSKIP).mode(Both),
    f(&[":"], "", MUSKIP).mode(Both),
    f(&[";"], "", MUSKIP).mode(Both),
    f(&[">"], "", Structure::Space(Named)).mode(Both),
    f(&["enskip"], "", Structure::Space(Named)).mode(Both),
    f(&["enspace"], "", Structure::Space(Named)).mode(Both),
    f(&["quad"], "", Structure::Space(Named))
        .mode(Both)
        .editor(common::QUAD_SPACE),
    f(&["qquad"], "", Structure::Space(Named))
        .mode(Both)
        .editor(common::QQUAD_SPACE),
    f(&["space"], "", Structure::Space(Named)).mode(Both),
    // \nobreak (\penalty10000): nothing visible
    f(&["nobreak"], "", Structure::Space(NoBreak)).mode(Both),
    // in any units, braced or not; \hspace* is the same without line breaking
    f(
        &["hspace"],
        "m:value",
        Structure::Space(Value { mu: false }),
    )
    .mode(Both),
    f(
        &["hspace*"],
        "m:value",
        Structure::Space(Value { mu: false }),
    )
    .mode(Both),
    f(&["kern"], "m:value", Structure::Space(Value { mu: false })).mode(Both),
    f(&["mkern"], "m:value", Structure::Space(Value { mu: true })).mode(Both),
    f(&["mskip"], "m:value", Structure::Space(Value { mu: true })).mode(Both),
    f(&["hskip"], "m:value", Structure::Space(Value { mu: false })).mode(Both),
    f(&["not"], "m:math", Negation { equals: false }).mode(Both),
    f(&["ne", "neq"], "", Negation { equals: true })
        .mode(Both)
        .editor(relation::NEQ),
    // math styles: \displaystyle and \textstyle keep the size but change the layout
    f(&["displaystyle"], "m:rest", MathStyle(Display)).mode(Both),
    f(
        &["textstyle"],
        "m:rest",
        MathStyle(super::kinds::MathStyle::Text),
    )
    .mode(Both),
    f(&["scriptstyle"], "m:rest", MathStyle(Script)).mode(Both),
    f(&["scriptscriptstyle"], "m:rest", MathStyle(ScriptScript)).mode(Both),
    f(&["mathchoice"], "m:math m:math m:math m:math", MathChoice).mode(Both),
    // the sizes are absolute: \Large\Large x is not twice as large; allowed in math and text mode
    f(&["tiny"], "", Size(1)).mode(Both),
    f(&["scriptsize"], "", Size(2)).mode(Both),
    f(&["footnotesize"], "", Size(3)).mode(Both),
    f(&["small"], "", Size(4)).mode(Both),
    f(&["normalsize"], "", Size(5)).mode(Both),
    f(&["large"], "", Size(6)).mode(Both),
    f(&["Large"], "", Size(7)).mode(Both),
    f(&["LARGE"], "", Size(8)).mode(Both),
    f(&["huge"], "", Size(9)).mode(Both),
    f(&["Huge"], "", Size(10)).mode(Both),
    // fonts: \fontseries, \fontshape, \fontfamily and \selectfont only work in text mode; the font commands
    // take effect at once, so \selectfont does nothing
    f(&["fontseries"], "m:string", font("fontSeries", "auto")).mode(Text),
    f(&["fontshape"], "m:string", font("fontShape", "auto")).mode(Text),
    f(&["fontfamily"], "m:string", font("fontFamily", "roman")).mode(Text),
    f(&["selectfont"], "", style(None, &[])).mode(Text),
    // \boldmath selects the bold math version outside math; in math LaTeX ignores it
    d(&["boldmath"], "", "")
        .mode(Both)
        .editor(matrix::LEGACY_BOLDMATH),
    // \rmfamily, \sffamily and \ttfamily do nothing in math mode in LaTeX
    f(
        &["rmfamily"],
        "m:rest*",
        style(None, &[("fontFamily", "roman")]),
    )
    .mode(Both),
    f(
        &["sffamily"],
        "m:rest*",
        style(None, &[("fontFamily", "sans-serif")]),
    )
    .mode(Both),
    f(
        &["ttfamily"],
        "m:rest*",
        style(None, &[("fontFamily", "monospace")]),
    )
    .mode(Both),
    // a text font switch; in math it changes only the font of a later \text
    f(
        &["bfseries"],
        "m:rest*",
        style(None, &[("fontSeries", "b")]),
    )
    .mode(Both)
    .editor(matrix::LEGACY_BFSERIES),
    f(&["mdseries"], "m:rest*", text(&[("fontSeries", "m")])).mode(Both),
    f(&["upshape"], "m:rest*", text(&[("fontShape", "n")])).mode(Both),
    f(&["slshape"], "m:rest*", text(&[("fontShape", "sl")])).mode(Both),
    f(&["scshape"], "m:rest*", text(&[("fontShape", "sc")])).mode(Both),
    f(&["textbf"], "m:text*", text(&[("fontSeries", "b")])).mode(Both),
    f(&["textmd"], "m:text*", text(&[("fontSeries", "m")])).mode(Both),
    f(&["textup"], "m:text*", text(&[("fontShape", "n")])).mode(Both),
    // the normal font of the body text, not necessarily roman
    f(
        &["textnormal"],
        "m:text*",
        text(&[("fontShape", "n"), ("fontSeries", "m")]),
    )
    .mode(Both),
    f(&["textsl"], "m:text*", text(&[("fontShape", "sl")])).mode(Both),
    f(&["textit"], "m:text*", text(&[("fontShape", "it")])).mode(Both),
    f(&["textsc"], "m:text*", text(&[("fontShape", "sc")])).mode(Both),
    f(&["textrm"], "m:text*", text(&[("fontFamily", "roman")])).mode(Both),
    f(
        &["textsf"],
        "m:text*",
        text(&[("fontFamily", "sans-serif")]),
    )
    .mode(Both),
    f(&["texttt"], "m:text*", text(&[("fontFamily", "monospace")])).mode(Both),
    // \mathbf does nothing in text mode; \mathnormal has the italic correction, \mathit not
    f(
        &["mathbf"],
        "m:math*",
        math_alphabet(
            &[("variant", "normal"), ("variantStyle", "bold")],
            Family::Bf,
            &[],
        ),
    )
    .mode(Both)
    .editor(matrix::BOLDSYMBOL),
    f(
        &["mathit"],
        "m:math*",
        math_alphabet(
            &[("variant", "main"), ("variantStyle", "italic")],
            Family::It,
            &["ams-italic", "main-italic"],
        ),
    )
    .mode(Both)
    .editor(matrix::MATH_ITALIC),
    f(
        &["mathnormal"],
        "m:math*",
        math_alphabet(
            &[("variant", "normal"), ("variantStyle", "italic")],
            Family::Mi,
            &["normal-italic"],
        ),
    )
    .mode(Both)
    .editor(matrix::MATH_NORMAL),
    f(
        &["mathrm"],
        "m:math*",
        math_alphabet(UP, Family::Rm, &["normal-up", "ams-up", "main-up"]),
    )
    .mode(Both)
    .editor(matrix::MATH_ROMAN),
    f(
        &["mathsf"],
        "m:math*",
        math_alphabet(SF, Family::Sf, &["sans-serif", "sans-serif-uo"]),
    )
    .mode(Both)
    .editor(matrix::MATH_SANS),
    f(
        &["mathtt"],
        "m:math*",
        math_alphabet(TT, Family::Tt, &["monospace", "monospace-uo"]),
    )
    .mode(Both)
    .editor(matrix::MATH_TYPEWRITER),
    // \mathcal is upright in LaTeX (it does nothing in text mode); \bm makes it bold
    f(
        &["mathcal"],
        "m:math*",
        super::kinds::alphabet(None, CAL, Family::Cal, &["calligraphic", "calligraphic-uo"]),
    )
    .mode(Both)
    .editor(matrix::MATH_CALLIGRAPHIC),
    f(&["em"], "m:rest", Emphasis { switch: true }).mode(Both),
    f(&["emph"], "m", Emphasis { switch: false }).mode(Both),
    f(&["ensuremath"], "m:math", Wrapped { math: true }).mode(Both),
    // boxes: \mbox is a rough synonym of \text, the font of the running text
    f(
        &["mbox"],
        "m:text",
        TextBox {
            options: false,
            frame: false,
        },
    ),
    f(
        &["fbox"],
        "m:text",
        TextBox {
            options: false,
            frame: true,
        },
    ),
    f(
        &["hbox"],
        "m:text",
        TextBox {
            options: false,
            frame: false,
        },
    ),
    f(
        &["framebox"],
        "o:value o:string m:text",
        TextBox {
            options: true,
            frame: true,
        },
    ),
    f(&["raisebox"], "m:value m:text", Raise { lower: false }).mode(Both),
    f(&["raise"], "m:value m", Raise { lower: false }).mode(Both),
    f(&["lower"], "m:value m", Raise { lower: true }).mode(Both),
    // the atom keeps no source of its own
    f(
        &["rlap"],
        "m",
        Lap {
            align: "right",
            verbatim: false,
            math: false,
        },
    )
    .mode(Both),
    f(
        &["llap"],
        "m",
        Lap {
            align: "left",
            verbatim: false,
            math: false,
        },
    )
    .mode(Both),
    f(&["smash"], "o:string m", Smash).mode(Both),
    f(&["vphantom"], "m", phantom(true, false, false)).mode(Both),
    f(&["hphantom"], "m", phantom(false, true, true)).mode(Both),
    f(&["phantom"], "m", phantom(false, false, false)).mode(Both),
    f(&["rule"], "o:value m:value m:value", Rule).mode(Both),
    f(&["char"], "m:value", CharCode).mode(Both),
    f(&["the"], "m:value", Register).mode(Both),
    // over and under the body
    f(&["overline"], "m", Line { under: false })
        .mode(Both)
        .editor(structure::OVERLINE),
    f(&["underline"], "m", Line { under: true })
        .mode(Both)
        .editor(structure::UNDERLINE),
    f(&["stackrel"], "o m m", Stack(Class("rel")))
        .mode(Both)
        .editor(structure::STACKREL),
    f(
        &["overrightarrow"],
        "m",
        over(Rel, OverPicture::Arrow(fills::RIGHT)),
    )
    .mode(Both)
    .editor(structure::OVERRIGHTARROW),
    f(
        &["overleftarrow"],
        "m",
        over(Rel, OverPicture::Arrow(fills::LEFT)),
    )
    .mode(Both)
    .editor(structure::OVERLEFTARROW),
    f(&["overbrace"], "m", over(Ord, OverPicture::Brace))
        .mode(Both)
        .editor(structure::OVERBRACE),
    f(&["underbrace"], "m", under(Ord, OverPicture::Brace))
        .mode(Both)
        .editor(structure::UNDERBRACE),
    // accents
    f(&["acute"], "m", Accent { char: '\u{02ca}' })
        .mode(Both)
        .editor(structure::ACUTEACCENT),
    f(&["grave"], "m", Accent { char: '\u{02cb}' })
        .mode(Both)
        .editor(structure::GRAVEACCENT),
    f(&["dot"], "m", Accent { char: '\u{02d9}' })
        .mode(Both)
        .editor(structure::DOTACCENT),
    f(&["ddot"], "m", Accent { char: '\u{00a8}' })
        .mode(Both)
        .editor(structure::DDOTACCENT),
    f(&["mathring"], "m", Accent { char: '\u{02da}' })
        .mode(Both)
        .editor(structure::RINGACCENT),
    f(&["tilde"], "m", Accent { char: '\u{007e}' })
        .mode(Both)
        .editor(structure::TILDE),
    f(&["bar"], "m", Accent { char: '\u{02c9}' })
        .mode(Both)
        .editor(structure::BAR_ACCENT),
    f(&["breve"], "m", Accent { char: '\u{02d8}' })
        .mode(Both)
        .editor(structure::BREVEACCENT),
    f(&["check"], "m", Accent { char: '\u{02c7}' })
        .mode(Both)
        .editor(structure::CHECKACCENT),
    f(&["hat"], "m", Accent { char: '\u{005e}' })
        .mode(Both)
        .editor(structure::HAT),
    f(&["vec"], "m", Accent { char: '\u{20d7}' })
        .mode(Both)
        .editor(structure::VECTOR),
    f(&["widehat"], "m", WideAccent)
        .mode(Both)
        .editor(structure::WIDEHAT),
    f(&["widetilde"], "m", WideAccent)
        .mode(Both)
        .editor(structure::WIDETILDE),
    // plain TeX's \displaylines: its content as the rows of one column
    f(&["displaylines"], "", DisplayLines).mode(Both),
    f(&["label"], "m:string", Label),
    f(&["nonumber"], "", NoTag),
    d(&["thinspace"], "", "\\,")
        .inline()
        .editor(common::CORE_ALIAS_THINSPACE),
    d(&["negthinspace"], "", "\\!")
        .inline()
        .editor(common::CORE_ALIAS_NEGTHINSPACE),
    d(
        &["strut"],
        "",
        "\\phantom{\\rule[0.3\\baselineskip]{0}{0.7\\baselineskip}}",
    )
    .expand()
    .capture(),
    d(&["mathstrut"], "", "\\vphantom{(}").expand().capture(),
    d(&["liminf"], "", "\\operatorname*{lim\\,inf}")
        .expand()
        .capture()
        .mathml(named_operator("lim\u{2006}inf")),
    d(&["limsup"], "", "\\operatorname*{lim\\,sup}")
        .expand()
        .capture()
        .mathml(named_operator("lim\u{2006}sup")),
    // read by the parser: table rules and cells, settings kept as written
    f(&["hline"], "", TableRule(Full { dashed: false })),
    f(&["cline"], "m", TableRule(Columns { dashed: false })),
    f(&["multicolumn"], "m m", Cell(Multicolumn)),
    f(
        &["setlength"],
        "m m",
        LengthSetting {
            lengths: ARRAY_LENGTHS,
        },
    ),
    f(
        &["def"],
        "m m",
        MacroDefinition {
            lengths: &["\\arraystretch"],
        },
    ),
    f(&["newcommand"], "m m", MacroDefinition { lengths: &[] }),
    f(&["renewcommand"], "m m", MacroDefinition { lengths: &[] }),
    f(&["providecommand"], "m m", MacroDefinition { lengths: &[] }),
    // drawn only from the recorded data (fontmath.ltx's pieces and symbols, latex.ltx's \mathsterling ...)
    r(&["relbar"], mo("−")).piece(),
    r(&["Relbar"], mo("=")).piece(),
    r(&["joinrel"], MathMl::As("\\mkern-3mu")).piece(),
    r(&["lhook"], mo("↪")).piece(),
    r(&["rhook"], mo("↩")).piece(),
    r(&["mapstochar"], mo("|")).piece(),
    r(&["braceld"], mo("⎩")).piece(),
    r(&["bracelu"], mo("⎧")).piece(),
    r(&["bracerd"], mo("⎭")).piece(),
    r(&["braceru"], mo("⎫")).piece(),
    r(&["ointop"], mo("∮")).piece(),
    r(&["sqrtsign"], mo("√")).piece(),
    r(&["mathdollar"], mi("$")),
    r(&["mathparagraph"], mi("¶")),
    r(&["mathsection"], mi("§")),
    r(&["mathsterling"], mi("£")),
    r(&["mathunderscore"], mi("_")),
];

/// A command only the recorded data draws, with its MathML.
const fn r(names: &'static [&'static str], mathml: MathMl) -> Command {
    recorded(Package::Latex, names).mathml(mathml)
}

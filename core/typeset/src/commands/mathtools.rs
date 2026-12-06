//! mathtools: its symbol commands and its environments (starred matrices, the cases family).

use super::kinds::{rows, Environment, Rows::Matrix};
use super::Class::{Close, Open};
use super::{environment, symbol, Command, Delimiter, Package};

use super::catalogue::structure;
use super::kinds::{
    ext_arrow, fills, ArrowFill, ExtArrow, ExtArrows, LabelSpace,
    Structure::{self, *},
};
use super::structure;
use super::Mode::Both;

const fn f(names: &'static [&'static str], args: &'static str, s: Structure) -> Command {
    structure(Package::Mathtools, names, args, s)
}

const fn s(names: &'static [&'static str], class: super::Class, char: char) -> Command {
    symbol(Package::Mathtools, names, class, char)
}

const fn e(names: &'static [&'static str], args: &'static str, env: Environment) -> Command {
    environment(Package::Mathtools, names, args, env)
}

const fn matrix(left: &'static str, right: &'static str) -> super::Rows {
    super::Rows::Matrix {
        delims: Some((left, right)),
        starred: true,
    }
}

/// cases: the brace on the right, display style, the second column text
const fn cases(right: bool, display: bool, text_column: bool) -> super::Rows {
    super::Rows::Cases {
        right,
        display,
        text_column,
    }
}

/// One arrow of mathtools' harpoon pairs.
const fn arrow(kerns: [i64; 4], fill: ArrowFill) -> ExtArrow {
    ExtArrow {
        kerns,
        fill,
        space: LabelSpace::None,
    }
}

/// An arrow whose labels mathtools passes a control space.
const fn spaced(kerns: [i64; 4], fill: ArrowFill, space: LabelSpace) -> ExtArrows {
    ExtArrows::One(ExtArrow { kerns, fill, space })
}

const fn d(names: &'static [&'static str], args: &'static str, body: &'static str) -> Command {
    super::defined(Package::Mathtools, names, args, body)
}

pub const COMMANDS: &[Command] = &[
    // `preferred`: the LaTeX of the code points of ( and ) (a typed ( or ) is still LaTeX's character)
    s(&["lparen"], Open, '(')
        .preferred()
        .delimiter(Delimiter::Like("(")),
    s(&["rparen"], Close, ')')
        .preferred()
        .delimiter(Delimiter::Like(")")),
    // the starred matrices take one alignment for every column, not a column specification
    e(&["matrix*"], "o:string", rows(matrix(".", "."))),
    e(&["pmatrix*"], "o:string", rows(matrix("(", ")"))),
    e(&["bmatrix*"], "o:string", rows(matrix("[", "]"))),
    e(
        &["Bmatrix*"],
        "o:string",
        rows(matrix("\\lbrace", "\\rbrace")),
    ),
    e(&["vmatrix*"], "o:string", rows(matrix("\\vert", "\\vert"))),
    e(&["Vmatrix*"], "o:string", rows(matrix("\\Vert", "\\Vert"))),
    e(
        &["smallmatrix*"],
        "o:string",
        rows(Matrix {
            delims: None,
            starred: true,
        }),
    ),
    e(&["dcases"], "", rows(cases(false, true, false))),
    e(&["rcases"], "", rows(cases(true, false, false))),
    e(&["drcases"], "", rows(cases(true, true, false))),
    // the starred cases set their second column as text
    e(&["cases*"], "", rows(cases(false, false, true))),
    e(&["dcases*"], "", rows(cases(false, true, true))),
    e(&["rcases*"], "", rows(cases(true, false, true))),
    e(&["drcases*"], "", rows(cases(true, true, true))),
    // commands with arguments
    f(
        &["clap"],
        "m",
        Lap {
            align: "center",
            verbatim: true,
            math: false,
        },
    )
    .mode(Both),
    f(
        &["mathrlap"],
        "m:math",
        Lap {
            align: "right",
            verbatim: true,
            math: true,
        },
    )
    .mode(Both),
    f(
        &["mathllap"],
        "m:math",
        Lap {
            align: "left",
            verbatim: true,
            math: true,
        },
    )
    .mode(Both),
    f(
        &["mathclap"],
        "m:math",
        Lap {
            align: "center",
            verbatim: true,
            math: true,
        },
    )
    .mode(Both),
    // \overbracket[rule thickness][bracket height]{arg}
    f(
        &["overbracket"],
        "o:value o:value m",
        Bracket { under: false },
    ),
    f(
        &["underbracket"],
        "o:value o:value m",
        Bracket { under: true },
    ),
    f(&["shortintertext"], "m:text", Intertext { short: true }),
    f(
        &["xRightarrow"],
        "o m",
        ExtensibleArrow(spaced([0, 0, 5, 5], fills::RIGHT2, LabelSpace::Post)),
    )
    .mode(Both),
    f(
        &["xLeftarrow"],
        "o m",
        ExtensibleArrow(spaced([0, 0, 5, 5], fills::LEFT2, LabelSpace::Pre)),
    )
    .mode(Both),
    f(
        &["xleftharpoonup"],
        "o m",
        ExtensibleArrow(ext_arrow([3, 0, 9, 5], fills::LHU)),
    )
    .mode(Both),
    f(
        &["xleftharpoondown"],
        "o m",
        ExtensibleArrow(ext_arrow([3, 0, 9, 5], fills::LHD)),
    )
    .mode(Both),
    f(
        &["xrightharpoonup"],
        "o m",
        ExtensibleArrow(ext_arrow([0, 3, 5, 9], fills::RHU)),
    )
    .mode(Both),
    f(
        &["xrightharpoondown"],
        "o m",
        ExtensibleArrow(ext_arrow([0, 3, 5, 9], fills::RHD)),
    )
    .mode(Both),
    f(
        &["xtwoheadleftarrow"],
        "o m",
        ExtensibleArrow(ext_arrow([5, 0, 0, 40], fills::TWOHEADLEFT)),
    )
    .mode(Both),
    f(
        &["xtwoheadrightarrow"],
        "o m",
        ExtensibleArrow(ext_arrow([0, 5, 40, 0], fills::TWOHEADRIGHT)),
    )
    .mode(Both),
    f(
        &["xleftrightarrow"],
        "o m",
        ExtensibleArrow(ext_arrow([3, 0, 9, 5], fills::LEFTRIGHT)),
    )
    .mode(Both),
    f(
        &["xLeftrightarrow"],
        "o m",
        ExtensibleArrow(spaced([0, 0, 5, 5], fills::LEFTRIGHT2, LabelSpace::Both)),
    )
    .mode(Both),
    f(
        &["xrightleftharpoons"],
        "o m",
        ExtensibleArrow(ExtArrows::Pair(
            arrow([0, 3, 5, 9], fills::RHU),
            arrow([3, 0, 9, 5], fills::LHD),
        )),
    )
    .mode(Both),
    f(
        &["xleftrightharpoons"],
        "o m",
        ExtensibleArrow(ExtArrows::Pair(
            arrow([3, 0, 9, 5], fills::LHU),
            arrow([0, 3, 5, 9], fills::RHD),
        )),
    )
    .mode(Both),
    f(
        &["xhookleftarrow"],
        "o m",
        ExtensibleArrow(ext_arrow([3, 0, 9, 5], fills::HOOKLEFT)),
    )
    .mode(Both),
    f(
        &["xhookrightarrow"],
        "o m",
        ExtensibleArrow(ext_arrow([3, 0, 9, 5], fills::HOOKRIGHT)),
    )
    .mode(Both),
    f(
        &["xmapsto"],
        "o m",
        ExtensibleArrow(ext_arrow([0, 3, 9, 5], fills::MAPSTO)),
    )
    .mode(Both),
    d(&["prescript"], "m m m", "{}^{#1}_{#2}#3")
        .inline()
        .editor(structure::CORE_PRESCRIPT),
    d(&["ordinarycolon"], "", ":").capture(),
    d(&["vcentcolon"], "", "\\mathrel{\\mathop\\ordinarycolon}")
        .capture()
        .layout(CenteredColon),
    d(
        &["dblcolon"],
        "",
        "\\vcentcolon\\mathrel{\\mkern-.9mu}\\vcentcolon",
    )
    .capture(),
    d(&["coloneqq"], "", "\\vcentcolon\\mathrel{\\mkern-1.2mu}=").capture(),
    d(&["Coloneqq"], "", "\\dblcolon\\mathrel{\\mkern-1.2mu}=").capture(),
    // a typed U+2254 is \coloneq (unicode-math's name of the character)
    d(&["coloneq"], "", "\\vcentcolon\\mathrel{\\mkern-1.2mu}=")
        .capture()
        .typed('\u{2254}'),
    d(&["Coloneq"], "", "\\dblcolon\\mathrel{\\mkern-1.2mu}=").capture(),
    d(&["eqqcolon"], "", "=\\mathrel{\\mkern-1.2mu}\\vcentcolon").capture(),
    d(&["Eqqcolon"], "", "=\\mathrel{\\mkern-1.2mu}\\dblcolon").capture(),
    d(&["eqcolon"], "", "=\\mathrel{\\mkern-1.2mu}\\vcentcolon").capture(),
    d(&["Eqcolon"], "", "=\\mathrel{\\mkern-1.2mu}\\dblcolon").capture(),
    d(
        &["colonapprox"],
        "",
        "\\vcentcolon\\mathrel{\\mkern-1.2mu}\\approx",
    )
    .capture(),
    d(
        &["Colonapprox"],
        "",
        "\\dblcolon\\mathrel{\\mkern-1.2mu}\\approx",
    )
    .capture(),
    d(
        &["colonsim"],
        "",
        "\\vcentcolon\\mathrel{\\mkern-1.2mu}\\sim",
    )
    .capture(),
    d(&["Colonsim"], "", "\\dblcolon\\mathrel{\\mkern-1.2mu}\\sim").capture(),
    d(
        &["colondash"],
        "",
        "\\mathrel{\\vcentcolon\\mathrel{\\mkern-1.2mu}\\mathrel{-}}",
    )
    .capture(),
    d(
        &["Colondash"],
        "",
        "\\mathrel{\\dblcolon\\mathrel{\\mkern-1.2mu}\\mathrel{-}}",
    )
    .capture(),
    d(
        &["dashcolon"],
        "",
        "\\mathrel{\\mathrel{-}\\mathrel{\\mkern-1.2mu}\\vcentcolon}",
    )
    .capture(),
    d(
        &["Dashcolon"],
        "",
        "\\mathrel{\\mathrel{-}\\mathrel{\\mkern-1.2mu}\\dblcolon}",
    )
    .capture(),
];

//! Spellings no package defines, kept because formulas use them.

use super::Class::{Bin, Ord, Rel};
use super::{symbol, Command, Mode::Both, Package};

use super::catalogue::{common, matrix, relation, structure};
use super::kinds::{
    fills, ExtArrows,
    Stack::Both as Three,
    Structure::{self, *},
    FUNCTION_NAME,
};
use super::structure;

/// An arrow with labels of one arrow.
const fn one(kerns: [i64; 4], fill: super::kinds::ArrowFill) -> ExtArrows {
    super::kinds::ext_arrow(kerns, fill)
}

/// An arrow with labels of two arrows, the upper one pointing right (the kerns of mathtools' harpoon pairs).
const fn pair(upper: super::kinds::ArrowFill, lower: super::kinds::ArrowFill) -> ExtArrows {
    use super::kinds::{ExtArrow, LabelSpace};
    ExtArrows::Pair(
        ExtArrow {
            kerns: [0, 3, 5, 9],
            fill: upper,
            space: LabelSpace::None,
        },
        ExtArrow {
            kerns: [3, 0, 9, 5],
            fill: lower,
            space: LabelSpace::None,
        },
    )
}

const fn f(names: &'static [&'static str], args: &'static str, s: Structure) -> Command {
    structure(Package::Input, names, args, s)
}

const fn s(names: &'static [&'static str], class: super::Class, char: char) -> Command {
    symbol(Package::Input, names, class, char)
}

const fn d(names: &'static [&'static str], args: &'static str, body: &'static str) -> Command {
    super::defined(Package::Input, names, args, body)
}

pub const COMMANDS: &[Command] = &[
    // `preferred`: a typed U+2907 is read as \MapsTo, not as stmaryrd's \Mapsto
    s(&["parallelogram"], Ord, '\u{25b1}'),
    s(&["euro"], Ord, '\u{20ac}').mode(Both),
    s(&["biconditional"], Rel, '\u{27f7}'),
    s(&["originalof"], Rel, '\u{22b6}'),
    s(&["laplace"], Rel, '\u{22b6}'),
    s(&["Laplace"], Rel, '\u{22b7}'),
    s(&["MapsTo"], Rel, '\u{2907}').preferred(),
    s(&["mVert"], Ord, '\u{2225}'),
    s(&["divides"], Bin, '\u{2223}'),
    s(&["nor"], Bin, '\u{22bb}').ams(),
    s(&["doubleprime"], Ord, '\u{2033}').draw(super::Draw::Primes(2)),
    s(&["omicron"], Ord, 'o'),
    s(&["coppa", "koppa"], Ord, '\u{03d9}').ams(),
    s(&["Coppa", "Koppa"], Ord, '\u{03d8}').ams(),
    s(&["sampi"], Ord, '\u{03e1}').ams(),
    s(&["Sampi"], Ord, '\u{03e0}').ams(),
    s(&["differencedelta"], Rel, '\u{2206}'),
    s(&["mvert"], Rel, '\u{2223}'),
    s(&["backdoubleprime"], Ord, '\u{2036}').ams(),
    s(&["degree"], Ord, '\u{00b0}').mode(Both),
    // operator names of MathLive
    f(&["arctg"], "", FUNCTION_NAME),
    f(&["arcctg"], "", FUNCTION_NAME),
    f(&["ch"], "", FUNCTION_NAME),
    f(&["cotg"], "", FUNCTION_NAME),
    f(&["ctg"], "", FUNCTION_NAME),
    f(&["cth"], "", FUNCTION_NAME),
    f(&["cosec"], "", FUNCTION_NAME),
    f(&["lb"], "", FUNCTION_NAME),
    f(&["sh"], "", FUNCTION_NAME),
    f(&["tg"], "", FUNCTION_NAME),
    f(&["th"], "", FUNCTION_NAME),
    f(&["arsinh"], "", FUNCTION_NAME),
    f(&["arcosh"], "", FUNCTION_NAME),
    f(&["artanh"], "", FUNCTION_NAME),
    f(&["arcsech"], "", FUNCTION_NAME),
    f(&["arccsch"], "", FUNCTION_NAME),
    // bold upright, as Word and MathJax read it
    d(&["bold"], "m", "\\mathbf{#1}")
        .mode(Both)
        .expand()
        .editor(matrix::LEGACY_BOLD),
    f(&["overunderset"], "m m m", Stack(Three))
        .mode(Both)
        .editor(structure::OVERUNDERSET),
    // mhchem's and extarrows' arrows
    f(
        &["xlongequal"],
        "o m",
        ExtensibleArrow(one([0, 0, 9, 9], fills::EQUAL)),
    )
    .mode(Both),
    // extpfeil's and mhchem's arrow pairs: the label above may be left out
    f(
        &["xtofrom"],
        "o m",
        ExtensibleArrow(pair(fills::RIGHT, fills::LEFT)),
    )
    .mode(Both),
    f(
        &["longrightleftharpoons"],
        "o m",
        ExtensibleArrow(pair(fills::RHU, fills::LHD)),
    )
    .mode(Both),
    f(
        &["xleftrightarrows"],
        "o m",
        ExtensibleArrow(pair(fills::LEFT, fills::RIGHT)),
    )
    .mode(Both),
    f(
        &["longleftrightarrows"],
        "o m",
        ExtensibleArrow(pair(fills::LEFT, fills::RIGHT)),
    )
    .mode(Both),
    f(
        &["xRightleftharpoons"],
        "o m",
        ExtensibleArrow(pair(fills::RHU, fills::LHD)),
    )
    .mode(Both),
    f(
        &["longRightleftharpoons"],
        "o m",
        ExtensibleArrow(pair(fills::RHU, fills::LHD)),
    )
    .mode(Both),
    f(
        &["xLeftrightharpoons"],
        "o m",
        ExtensibleArrow(pair(fills::LHU, fills::RHD)),
    )
    .mode(Both),
    f(
        &["longLeftrightharpoons"],
        "o m",
        ExtensibleArrow(pair(fills::LHU, fills::RHD)),
    )
    .mode(Both),
    f(
        &["xlongrightarrow"],
        "o m",
        ExtensibleArrow(one([0, 3, 5, 9], fills::LONGRIGHT)),
    )
    .mode(Both),
    f(
        &["xlongleftarrow"],
        "o m",
        ExtensibleArrow(one([3, 0, 9, 5], fills::LONGLEFT)),
    )
    .mode(Both),
    f(
        &["xLongrightarrow"],
        "o m",
        ExtensibleArrow(one([0, 0, 9, 9], fills::LONGRIGHT2)),
    )
    .mode(Both),
    f(
        &["xLongleftarrow"],
        "o m",
        ExtensibleArrow(one([0, 0, 9, 9], fills::LONGLEFT2)),
    )
    .mode(Both),
    f(
        &["xlongleftrightarrow"],
        "o m",
        ExtensibleArrow(one([0, 0, 9, 9], fills::LONGLEFTRIGHT)),
    )
    .mode(Both),
    f(
        &["xLongleftrightarrow"],
        "o m",
        ExtensibleArrow(one([0, 0, 9, 9], fills::LONGLEFTRIGHT2)),
    )
    .mode(Both),
    d(&["ratio"], "", "\\vcentcolon").expand().capture(),
    d(&["coloncolon"], "", "\\dblcolon").expand().capture(),
    d(&["colonequals"], "", "\\coloneq").expand().capture(),
    d(&["coloncolonequals"], "", "\\Coloneq").expand().capture(),
    d(&["equalscolon"], "", "\\eqcolon").expand().capture(),
    d(&["equalscoloncolon"], "", "\\Eqcolon").expand().capture(),
    d(&["colonminus"], "", "\\colondash").expand().capture(),
    d(&["coloncolonminus"], "", "\\Colondash")
        .expand()
        .capture(),
    d(&["minuscolon"], "", "\\dashcolon").expand().capture(),
    d(&["minuscoloncolon"], "", "\\Dashcolon")
        .expand()
        .capture(),
    d(&["coloncolonapprox"], "", "\\Colonapprox")
        .expand()
        .capture(),
    d(&["coloncolonsim"], "", "\\Colonsim").expand().capture(),
    d(
        &["simcolon"],
        "",
        "\\mathrel{\\sim\\mathrel{\\mkern-1.2mu}\\vcentcolon}",
    )
    .expand()
    .capture(),
    d(
        &["Simcolon"],
        "",
        "\\mathrel{\\sim\\mathrel{\\mkern-1.2mu}\\dblcolon}",
    )
    .expand()
    .capture(),
    d(
        &["simcoloncolon"],
        "",
        "\\mathrel{\\sim\\mathrel{\\mkern-1.2mu}\\dblcolon}",
    )
    .expand()
    .capture(),
    d(
        &["approxcolon"],
        "",
        "\\mathrel{\\approx\\mathrel{\\mkern-1.2mu}\\vcentcolon}",
    )
    .expand()
    .capture(),
    d(
        &["Approxcolon"],
        "",
        "\\mathrel{\\approx\\mathrel{\\mkern-1.2mu}\\dblcolon}",
    )
    .expand()
    .capture(),
    d(
        &["approxcoloncolon"],
        "",
        "\\mathrel{\\approx\\mathrel{\\mkern-1.2mu}\\dblcolon}",
    )
    .expand()
    .capture(),
    // newtxmath's \varparallel and amssymb's \diagdown where the profile records them
    d(&["varparallel"], "", "\\mathrel{⫽}").editor(relation::CORE_ALIAS_VARPARALLEL),
    d(&["parallelslant"], "", "\\mathrel{⫽}").editor(relation::CORE_ALIAS_PARALLELSLANT),
    d(&["diagdown"], "", "\\backslash").editor(common::CORE_ALIAS_DIAGDOWN),
    d(&["qed"], "", "\\square")
        .inline()
        .editor(common::CORE_ALIAS_QED),
    d(&["qedsymbol"], "", "\\square")
        .inline()
        .editor(common::CORE_ALIAS_QEDSYMBOL),
    d(&["nicefrac"], "m m", "^{#1}\\!\\!/\\!_{#2}")
        .expand()
        .capture()
        .editor(structure::SKEWED_FRACTION),
    d(&["simbfit"], "m", "\\symbfit{#1}")
        .inline()
        .editor(matrix::SYM_BFIT_TYPO),
    d(&["phase"], "m", "\\enclose{phasorangle}{#1}").expand(),
    d(&["notni"], "", "\\mathrel{\\char`∌}").expand().capture(),
    d(&["plim"], "", "\\mathop{\\operatorname{plim}}\\limits")
        .expand()
        .capture(),
    d(&["argmin"], "", "\\operatorname*{arg\\,min}")
        .expand()
        .capture(),
    d(&["argmax"], "", "\\operatorname*{arg\\,max}")
        .expand()
        .capture(),
    d(&["angl"], "m", "\\enclose{actuarial}{#1}")
        .expand()
        .capture(),
    d(&["angln"], "", "\\enclose{actuarial}{n}")
        .expand()
        .capture(),
    d(&["anglr"], "", "\\enclose{actuarial}{r}")
        .expand()
        .capture(),
    d(&["anglk"], "", "\\enclose{actuarial}{k}")
        .expand()
        .capture(),
    d(&["anticomm"], "m m", "\\left\\{#1,#2\\right\\}").inline(),
];

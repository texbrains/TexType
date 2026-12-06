//! unicode-math spellings of symbols the other packages do not have.

use super::Class::Rel;
use super::{symbol, Command, Package};

use super::catalogue::{calculus, matrix};
use super::kinds::Family::{Bb, Bf, Cal, Frak, Mi, Rm, Scr, Sf, Tt};
use super::kinds::{integral, Face, Family, Letter, Structure, UnicodeAlphabet};
use super::structure;
use super::Mode::{self, Both};

const fn f(names: &'static [&'static str], args: &'static str, s: Structure) -> Command {
    structure(Package::UnicodeMath, names, args, s)
}

const fn s(names: &'static [&'static str], class: super::Class, char: char) -> Command {
    symbol(Package::UnicodeMath, names, class, char)
}

const KEPT: Face = Face {
    letter: Letter::Kept,
    bold: false,
};
const BBM: Face = Face {
    letter: Letter::Bbm,
    bold: false,
};
/// upgreek's upright letter
const UPRIGHT: Face = Face {
    letter: Letter::Symbol(Package::Upgreek),
    bold: false,
};

/// In the family of a math alphabet.
const fn of(family: Family) -> Face {
    Face {
        letter: Letter::Alphabet(family),
        bold: false,
    }
}

/// In bold symbols (bm).
const fn bold(face: Face) -> Face {
    Face {
        letter: face.letter,
        bold: true,
    }
}

/// In the family of a math alphabet, in bold symbols (`\boldsymbol{\mathcal{A}}`).
const fn bm(family: Family) -> Face {
    bold(of(family))
}

const BOLD: Face = bold(KEPT);
const BOLD_UPRIGHT: Face = bold(UPRIGHT);

/// An alphabet: the faces of Latin capitals, Latin small letters, Greek capitals, Greek small letters, digits.
const fn a(
    names: &'static [&'static str],
    latin_upper: Face,
    latin_lower: Face,
    greek_upper: Face,
    greek_lower: Face,
    digit: Face,
) -> Command {
    let alphabet = UnicodeAlphabet {
        latin_upper,
        latin_lower,
        greek_upper,
        greek_lower,
        digit,
    };
    f(names, "m:math", Structure::UnicodeAlphabet(alphabet))
}

pub const COMMANDS: &[Command] = &[
    s(&["imageof"], Rel, '\u{22b7}'),
    s(&["twoheadrightarrowtail"], Rel, '\u{2916}').ams(),
    s(&["nvrightarrow"], Rel, '\u{21f8}').ams(),
    s(&["nvtwoheadrightarrow"], Rel, '\u{2900}').ams(),
    s(&["nvrightarrowtail"], Rel, '\u{2914}').ams(),
    s(&["nvtwoheadrightarrowtail"], Rel, '\u{2917}').ams(),
    s(&["measeq"], Rel, '\u{225d}'),
    s(&["eqdef"], Rel, '\u{225e}'),
    s(&["questeq"], Rel, '\u{225f}'),
    s(&["Colon"], Rel, '\u{2237}'),
    s(&["roundimplies"], Rel, '\u{2970}'),
    s(&["nsubset"], Rel, '\u{2284}').ams(),
    s(&["nsupset"], Rel, '\u{2285}').ams(),
    // commands with arguments
    f(
        &["mathbfit"],
        "m:math*",
        super::kinds::alphabet(
            Some(Mode::Math),
            &[("variant", "main"), ("variantStyle", "bolditalic")],
            super::kinds::Family::Bm,
            &["normal-bolditalic", "ams-bolditalic", "main-bolditalic"],
        ),
    )
    .mode(Both)
    .editor(matrix::MATH_BOLD_ITALIC),
    // the uncommon integrals (ui/kernel/data/kernel/rare-integral-symbols.json)
    f(&["sumint"], "", integral('\u{2a0b}', false)),
    f(&["intbar"], "", integral('\u{2a0d}', false)).editor(calculus::DASHINT),
    f(&["intBar"], "", integral('\u{2a0e}', false)).editor(calculus::DDASHINT),
    f(&["cirfnint"], "", integral('\u{2a10}', false)),
    f(&["awint"], "", integral('\u{2a11}', false)),
    f(&["rppolint"], "", integral('\u{2a12}', false)),
    f(&["scpolint"], "", integral('\u{2a13}', false)),
    f(&["npolint"], "", integral('\u{2a14}', false)),
    f(&["pointint"], "", integral('\u{2a15}', false)),
    f(&["quatint"], "", integral('\u{2a16}', false)),
    f(&["intlarhk"], "", integral('\u{2a17}', false)),
    f(&["intx"], "", integral('\u{2a18}', false)),
    f(&["intcap"], "", integral('\u{2a19}', false)),
    f(&["intcup"], "", integral('\u{2a1a}', false)),
    f(&["upint"], "", integral('\u{2a1b}', false)),
    f(&["lowint"], "", integral('\u{2a1c}', false)),
    // drawn as \iiint with a contour oval when the profile has no recording of it
    f(
        &["oiiint"],
        "",
        Structure::BigOperator {
            char: '\u{2230}',
            limits: super::kinds::Limits::Adjacent,
            variant: None,
            oval: Some("\\iiint"),
        },
    )
    .editor(calculus::OIIINT_BARE),
    f(&["intclockwise"], "", integral('\u{2231}', false)),
    f(&["intctrclockwise"], "", integral('\u{2a11}', false)),
    // the alphabets: latin upper, latin lower, greek upper, greek lower, digits, as unicode-math maps them
    // (bold-style=TeX, checked against XeLaTeX); the nearest font only where the profile has none (script small
    // letters, double-struck Greek, bold upright and bold sans Greek)
    a(&["symup"], of(Rm), of(Rm), of(Rm), UPRIGHT, of(Rm)).editor(matrix::SYM_UP),
    a(&["symit"], KEPT, KEPT, of(Mi), KEPT, KEPT).editor(matrix::SYM_IT),
    a(&["symbf"], of(Bf), of(Bf), of(Bf), BOLD, of(Bf)).editor(matrix::SYM_BF),
    a(&["symbfup"], of(Bf), of(Bf), of(Bf), BOLD_UPRIGHT, of(Bf)).editor(matrix::SYM_BFUP),
    a(&["symbfit"], BOLD, BOLD, bm(Mi), BOLD, KEPT).editor(matrix::SYM_BFIT),
    a(&["symbb"], of(Bb), BBM, KEPT, KEPT, BBM).editor(matrix::SYM_BB),
    a(&["symcal"], of(Cal), KEPT, KEPT, KEPT, KEPT).editor(matrix::SYM_CAL),
    a(&["symscr"], of(Scr), KEPT, KEPT, KEPT, KEPT).editor(matrix::SYM_SCR),
    a(&["symbfcal"], bm(Cal), BOLD, KEPT, KEPT, KEPT).editor(matrix::SYM_BFCAL),
    a(&["symbfscr"], bm(Scr), BOLD, KEPT, KEPT, KEPT).editor(matrix::SYM_BFSCR),
    a(&["symfrak"], of(Frak), of(Frak), KEPT, KEPT, KEPT).editor(matrix::SYM_FRAK),
    a(&["symbffrak"], bm(Frak), bm(Frak), KEPT, KEPT, KEPT).editor(matrix::SYM_BFFRAK),
    a(&["symsfup"], of(Sf), of(Sf), KEPT, KEPT, of(Sf)).editor(matrix::SYM_SFUP),
    a(&["symsfit"], of(Sf), of(Sf), KEPT, KEPT, KEPT).editor(matrix::SYM_SFIT),
    a(&["symbfsfup"], bm(Sf), bm(Sf), bm(Sf), BOLD, of(Bf)).editor(matrix::SYM_BFSFUP),
    a(&["symbfsfit"], bm(Sf), bm(Sf), bm(Sf), BOLD, KEPT).editor(matrix::SYM_BFSFIT),
    a(&["symtt"], of(Tt), of(Tt), KEPT, KEPT, of(Tt)).editor(matrix::SYM_TT),
];

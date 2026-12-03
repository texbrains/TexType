//! unicode-math spellings of symbols the other packages do not have.

use super::Class::Rel;
use super::{symbol, Command, Package};

use super::kinds::{integral, Structure};
use super::structure;
use super::Mode::{self, Both};

const fn f(names: &'static [&'static str], args: &'static str, s: Structure) -> Command {
    structure(Package::UnicodeMath, names, args, s)
}

const fn s(names: &'static [&'static str], class: super::Class, char: char) -> Command {
    symbol(Package::UnicodeMath, names, class, char)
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
    .mode(Both),
    // the uncommon integrals (ui/kernel/data/kernel/rare-integral-symbols.json)
    f(&["sumint"], "", integral('\u{2a0b}', false)),
    f(&["intbar"], "", integral('\u{2a0d}', false)),
    f(&["intBar"], "", integral('\u{2a0e}', false)),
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
    ),
    f(&["intclockwise"], "", integral('\u{2231}', false)),
    f(&["intctrclockwise"], "", integral('\u{2a11}', false)),
];

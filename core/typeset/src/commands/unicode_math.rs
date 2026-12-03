//! unicode-math spellings of symbols the other packages do not have.

use super::Class::Rel;
use super::{symbol, Command, Package};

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
];

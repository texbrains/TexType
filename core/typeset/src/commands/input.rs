//! Spellings no package defines, kept because formulas use them.

use super::Class::{Bin, Ord, Rel};
use super::{symbol, Command, Mode::Both, Package};

const fn s(names: &'static [&'static str], class: super::Class, char: char) -> Command {
    symbol(Package::Input, names, class, char)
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
    s(&["doubleprime"], Ord, '\u{2033}'),
    s(&["omicron"], Ord, 'o'),
    s(&["coppa"], Ord, '\u{03d9}').ams(),
    s(&["koppa"], Ord, '\u{03d9}').ams(),
    s(&["Coppa"], Ord, '\u{03d8}').ams(),
    s(&["Koppa"], Ord, '\u{03d8}').ams(),
    s(&["sampi"], Ord, '\u{03e1}').ams(),
    s(&["Sampi"], Ord, '\u{03e0}').ams(),
    s(&["colonequals"], Rel, '\u{2254}'),
    s(&["~"], Rel, '~'),
    s(&["differencedelta"], Rel, '\u{2206}'),
    s(&["mvert"], Rel, '\u{2223}'),
    s(&["backdoubleprime"], Ord, '\u{2036}').ams(),
    s(&["degree"], Ord, '\u{00b0}').mode(Both),
];

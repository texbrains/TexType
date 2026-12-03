//! Spellings no package defines, kept because formulas use them.

use super::Class::{Bin, Ord, Rel};
use super::{symbol, Command, Mode::Both, Package};

use super::kinds::{
    Stack::Both as Three,
    Structure::{self, *},
    FUNCTION_NAME,
};
use super::structure;

const fn f(names: &'static [&'static str], args: &'static str, s: Structure) -> Command {
    structure(Package::Input, names, args, s)
}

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
    // a typed `~` (U+007E) in math is written `\~`, which reads back as the text accent
    s(&["~"], Rel, '~').write_only(),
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
    f(&["arcsec"], "", FUNCTION_NAME),
    f(&["arccsc"], "", FUNCTION_NAME),
    f(&["arsinh"], "", FUNCTION_NAME),
    f(&["arcosh"], "", FUNCTION_NAME),
    f(&["artanh"], "", FUNCTION_NAME),
    f(&["arcsech"], "", FUNCTION_NAME),
    f(&["arccsch"], "", FUNCTION_NAME),
    f(&["bold"], "m:math*", Bold).mode(Both),
    f(&["overunderset"], "m m m", Stack(Three)).mode(Both),
    // mhchem's and extarrows' arrows
    f(&["xlongequal"], "o m", ExtensibleArrow).mode(Both),
    // the label above may be left out
    f(&["xtofrom"], "o m", ExtensibleArrow).mode(Both),
    f(&["longrightleftharpoons"], "o m", ExtensibleArrow).mode(Both),
    f(&["xleftrightarrows"], "o m", ExtensibleArrow).mode(Both),
    f(&["longleftrightarrows"], "o m", ExtensibleArrow).mode(Both),
    f(&["xRightleftharpoons"], "o m", ExtensibleArrow).mode(Both),
    f(&["longRightleftharpoons"], "o m", ExtensibleArrow).mode(Both),
    f(&["xLeftrightharpoons"], "o m", ExtensibleArrow).mode(Both),
    f(&["longLeftrightharpoons"], "o m", ExtensibleArrow).mode(Both),
    f(&["xlongrightarrow"], "o m", ExtensibleArrow).mode(Both),
    f(&["xlongleftarrow"], "o m", ExtensibleArrow).mode(Both),
    f(&["xLongrightarrow"], "o m", ExtensibleArrow).mode(Both),
    f(&["xLongleftarrow"], "o m", ExtensibleArrow).mode(Both),
    f(&["xlongleftrightarrow"], "o m", ExtensibleArrow).mode(Both),
    f(&["xLongleftrightarrow"], "o m", ExtensibleArrow).mode(Both),
];

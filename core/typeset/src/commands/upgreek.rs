//! upgreek (its default Euler option): upright Greek letters.

use super::Class::Ord;
use super::{symbol, Command, Draw, Font, Package};

/// A letter of Euler Roman, its position.
const fn euler(code: u8) -> Draw {
    Draw::Glyph {
        font: Font::Euler,
        class: 0,
        code,
        large: None,
    }
}

const fn s(names: &'static [&'static str], class: super::Class, char: char) -> Command {
    symbol(Package::Upgreek, names, class, char)
}

pub const COMMANDS: &[Command] = &[
    s(&["upalpha"], Ord, '\u{03b1}').draw(euler(0xb)),
    s(&["upbeta"], Ord, '\u{03b2}').draw(euler(0xc)),
    s(&["upgamma"], Ord, '\u{03b3}').draw(euler(0xd)),
    s(&["updelta"], Ord, '\u{03b4}').draw(euler(0xe)),
    s(&["upepsilon"], Ord, '\u{03f5}').draw(euler(0xf)),
    s(&["upvarepsilon"], Ord, '\u{03b5}').draw(euler(0x22)),
    s(&["upzeta"], Ord, '\u{03b6}').draw(euler(0x10)),
    s(&["upeta"], Ord, '\u{03b7}').draw(euler(0x11)),
    s(&["uptheta"], Ord, '\u{03b8}').draw(euler(0x12)),
    s(&["upvartheta"], Ord, '\u{03d1}').draw(euler(0x23)),
    s(&["upiota"], Ord, '\u{03b9}').draw(euler(0x13)),
    s(&["upkappa"], Ord, '\u{03ba}').draw(euler(0x14)),
    s(&["uplambda"], Ord, '\u{03bb}').draw(euler(0x15)),
    s(&["upmu"], Ord, '\u{03bc}').draw(euler(0x16)),
    s(&["upnu"], Ord, '\u{03bd}').draw(euler(0x17)),
    s(&["upxi"], Ord, '\u{03be}').draw(euler(0x18)),
    s(&["uppi"], Ord, '\u{03c0}').draw(euler(0x19)),
    s(&["upvarpi"], Ord, '\u{03d6}').draw(euler(0x24)),
    s(&["uprho"], Ord, '\u{03c1}').draw(euler(0x1a)),
    s(&["upvarrho"], Ord, '\u{03f1}').draw(euler(0x1a)),
    s(&["upsigma"], Ord, '\u{03c3}').draw(euler(0x1b)),
    s(&["upvarsigma"], Ord, '\u{03c2}').draw(euler(0x1b)),
    s(&["uptau"], Ord, '\u{03c4}').draw(euler(0x1c)),
    s(&["upupsilon"], Ord, '\u{03c5}').draw(euler(0x1d)),
    s(&["upphi"], Ord, '\u{03d5}').draw(euler(0x1e)),
    s(&["upvarphi"], Ord, '\u{03c6}').draw(euler(0x27)),
    s(&["upchi"], Ord, '\u{03c7}').draw(euler(0x1f)),
    s(&["uppsi"], Ord, '\u{03c8}').draw(euler(0x20)),
    s(&["upomega"], Ord, '\u{03c9}').draw(euler(0x21)),
    s(&["Upgamma"], Ord, '\u{0393}').draw(euler(0x0)),
    s(&["Updelta"], Ord, '\u{0394}').draw(euler(0x1)),
    s(&["Uptheta"], Ord, '\u{0398}').draw(euler(0x2)),
    s(&["Uplambda"], Ord, '\u{039b}').draw(euler(0x3)),
    s(&["Upxi"], Ord, '\u{039e}').draw(euler(0x4)),
    s(&["Uppi"], Ord, '\u{03a0}').draw(euler(0x5)),
    s(&["Upsigma"], Ord, '\u{03a3}').draw(euler(0x6)),
    s(&["Upupsilon"], Ord, '\u{03a5}').draw(euler(0x7)),
    s(&["Upphi"], Ord, '\u{03a6}').draw(euler(0x8)),
    s(&["Uppsi"], Ord, '\u{03a8}').draw(euler(0x9)),
    s(&["Upomega"], Ord, '\u{03a9}').draw(euler(0xa)),
];

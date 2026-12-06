//! stmaryrd: the symbols of the St Mary Road font.

use super::catalogue::common;
use super::Class::{Bin, Close, Op, Open, Ord, Rel};
use super::{mo, recorded, symbol, Command, Draw, Font::Stmaryrd, Package, Part};

/// A glyph of stmaryrd's font: its class and position (\DeclareMathSymbol).
const fn glyph(class: u8, code: u8) -> Draw {
    Draw::Glyph {
        font: Stmaryrd,
        class,
        code,
        large: None,
    }
}

/// A delimiter of stmaryrd's font: class, small and large position (\DeclareMathDelimiter).
const fn delim(class: u8, code: u8, large: u8) -> Draw {
    Draw::Glyph {
        font: Stmaryrd,
        class,
        code,
        large: Some(large),
    }
}

/// A part of stmaryrd's arrows made of two symbols: a recorded symbol, else this \mathchar of its font.
const fn part(name: &'static str, glyph: Option<u16>) -> Part {
    Part { name, glyph }
}

const fn s(names: &'static [&'static str], class: super::Class, char: char) -> Command {
    symbol(Package::Stmaryrd, names, class, char)
}

pub const COMMANDS: &[Command] = &[
    s(&["mapsfrom"], Rel, '\u{21a4}').draw(Draw::Parts(
        Stmaryrd,
        &[
            part("\\leftarrow", None),
            part("\\mapsfromchar", Some(0x35b)),
        ],
    )),
    s(&["Mapsfrom"], Rel, '\u{2906}').draw(Draw::Parts(
        Stmaryrd,
        &[
            part("\\Leftarrow", None),
            part("\\Mapsfromchar", Some(0x35c)),
        ],
    )),
    s(&["Yup"], Ord, '\u{2144}').draw(glyph(0x2, 0x4)),
    s(&["lightning"], Rel, '\u{21af}').draw(glyph(0x0, 0x20)),
    s(&["leftarrowtriangle"], Rel, '\u{21fd}').draw(glyph(0x3, 0x5e)),
    s(&["rightarrowtriangle"], Rel, '\u{21fe}').draw(glyph(0x3, 0x5f)),
    s(&["leftrightarrowtriangle"], Rel, '\u{21ff}').draw(glyph(0x3, 0x5d)),
    s(&["boxbar"], Bin, '\u{25eb}').draw(glyph(0x2, 0x19)),
    s(&["Lbag"], Open, '\u{27c5}').draw(glyph(0x4, 0x48)),
    s(&["Rbag"], Close, '\u{27c6}').draw(glyph(0x5, 0x49)),
    s(&["llbracket"], Open, '\u{27e6}').draw(delim(0x4, 0x4a, 0x71)),
    s(&["rrbracket"], Close, '\u{27e7}').draw(delim(0x5, 0x4b, 0x79)),
    s(&["longmapsfrom"], Rel, '\u{27fb}').draw(Draw::Parts(
        Stmaryrd,
        &[
            part("\\longleftarrow", None),
            part("\\mapsfromchar", Some(0x35b)),
        ],
    )),
    s(&["Longmapsfrom"], Rel, '\u{27fd}').draw(Draw::Parts(
        Stmaryrd,
        &[
            part("\\Longleftarrow", None),
            part("\\Mapsfromchar", Some(0x35c)),
        ],
    )),
    s(&["Longmapsto"], Rel, '\u{27fe}').draw(Draw::Parts(
        Stmaryrd,
        &[
            part("\\Mapstochar", Some(0x35a)),
            part("\\Longrightarrow", None),
        ],
    )),
    s(&["boxslash"], Bin, '\u{29c4}').draw(glyph(0x2, 0x1b)),
    s(&["boxbslash"], Bin, '\u{29c5}').draw(glyph(0x2, 0x1c)),
    s(&["boxast"], Bin, '\u{29c6}').draw(glyph(0x2, 0x18)),
    s(&["boxcircle"], Bin, '\u{29c7}').draw(glyph(0x2, 0x1d)),
    s(&["boxbox"], Bin, '\u{29c8}').draw(glyph(0x2, 0x1e)),
    s(&["fatsemi"], Op, '\u{2a1f}').draw(glyph(0x2, 0x23)),
    s(&["leftslice"], Rel, '\u{2aa6}').draw(glyph(0x2, 0x32)),
    s(&["rightslice"], Rel, '\u{2aa7}').draw(glyph(0x2, 0x33)),
    s(&["interleave"], Bin, '\u{2af4}').draw(glyph(0x2, 0x39)),
    s(&["biginterleave"], Op, '\u{2afc}').draw(glyph(0x1, 0x67)),
    s(&["sslash"], Bin, '\u{2afd}')
        .draw(glyph(0x2, 0xc))
        .editor(common::CORE_ALIAS_SSLASH),
    s(&["talloblong"], Bin, '\u{2afe}').draw(glyph(0x2, 0x38)),
    s(&["llparenthesis"], Open, '\u{2987}').draw(glyph(0x4, 0x4c)),
    s(&["rrparenthesis"], Close, '\u{2988}').draw(glyph(0x5, 0x4d)),
    s(&["varcurlyvee"], Bin, '\u{22ce}').draw(glyph(0x2, 0x8)),
    s(&["varcurlywedge"], Bin, '\u{22cf}').draw(glyph(0x2, 0x9)),
    s(&["shortleftarrow"], Rel, '\u{2190}').draw(glyph(0x3, 0x0)),
    s(&["shortrightarrow"], Rel, '\u{2192}').draw(glyph(0x3, 0x1)),
    s(&["shortuparrow"], Rel, '\u{2191}').draw(glyph(0x3, 0x2)),
    s(&["shortdownarrow"], Rel, '\u{2193}').draw(glyph(0x3, 0x3)),
    s(&["varoplus"], Bin, '\u{2295}').draw(glyph(0x2, 0x16)),
    s(&["varominus"], Bin, '\u{2296}').draw(glyph(0x2, 0x17)),
    s(&["varotimes"], Bin, '\u{2297}').draw(glyph(0x2, 0xf)),
    s(&["varoslash"], Bin, '\u{2298}').draw(glyph(0x2, 0x13)),
    s(&["varodot"], Bin, '\u{2299}').draw(glyph(0x2, 0x12)),
    s(&["varocircle"], Bin, '\u{229a}').draw(glyph(0x2, 0x15)),
    s(&["varobslash"], Bin, '\u{29b8}').draw(glyph(0x2, 0x14)),
    s(&["obslash"], Bin, '\u{29b8}').draw(glyph(0x2, 0x3b)),
    s(&["obar"], Bin, '\u{233d}').draw(glyph(0x2, 0x3a)),
    s(&["olessthan"], Bin, '\u{29c0}').draw(glyph(0x2, 0x3c)),
    s(&["ogreaterthan"], Bin, '\u{29c1}').draw(glyph(0x2, 0x3d)),
    s(&["boxempty"], Bin, '\u{25a1}').draw(glyph(0x2, 0x1f)),
    s(&["Mapsto"], Rel, '\u{2907}').draw(Draw::Parts(
        Stmaryrd,
        &[
            part("\\Mapstochar", Some(0x35a)),
            part("\\Rightarrow", None),
        ],
    )),
    s(&["llfloor"], Open, '\u{230a}').draw(glyph(0x4, 0x54)),
    s(&["rrfloor"], Close, '\u{230b}').draw(glyph(0x5, 0x55)),
    s(&["llceil"], Open, '\u{2308}').draw(glyph(0x4, 0x56)),
    s(&["rrceil"], Close, '\u{2309}').draw(glyph(0x5, 0x57)),
    s(&["bigsqcap"], Op, '\u{2a05}').draw(glyph(0x1, 0x64)),
    // drawn only from the recorded data
    recorded(Package::Stmaryrd, &["varbigtriangledown"]).mathml(mo("▽")),
    recorded(Package::Stmaryrd, &["varbigtriangleup"]).mathml(mo("△")),
];

//! LaTeX's text accents (plain.tex's `\'`, `\^`, `\"` ...) and LaTeX 2.09's font switches, part of the latex
//! package.

use super::catalogue::{matrix, structure};
use super::kinds::{style, AccentFallback, Structure, Structure::TextAccent};
use super::{structure, Command, Mode::Both, Package};

const fn f(names: &'static [&'static str], args: &'static str, s: Structure) -> Command {
    structure(Package::Latex, names, args, s)
}

/// The letters the accents of plain.tex know.
const VOWELS: &[&str] = &["a", "e", "i", "o", "u", "A", "E", "I", "O", "U"];

const fn accent(
    letters: &'static [&'static str],
    accented: &'static [&'static str],
    fallback: AccentFallback,
) -> Structure {
    TextAccent {
        letters,
        accented,
        fallback,
    }
}

// LaTeX 2.09's font switches (latex.ltx \DeclareOldFontCommand), to the end of the group: in text \normalfont and
// the font, in math the alphabet (\mathbf ...); \cal only in math
const BF: &[(&str, &str)] = &[
    ("fontSeries", "b"),
    ("fontShape", "n"),
    ("fontFamily", "roman"),
    ("variant", "normal"),
    ("variantStyle", "bold"),
];
const IT: &[(&str, &str)] = &[
    ("fontSeries", "m"),
    ("fontShape", "it"),
    ("fontFamily", "roman"),
    ("variant", "main"),
    ("variantStyle", "italic"),
];
const RM: &[(&str, &str)] = &[
    ("fontSeries", "m"),
    ("fontShape", "n"),
    ("fontFamily", "roman"),
    ("variant", "normal"),
    ("variantStyle", "up"),
];
const SF: &[(&str, &str)] = &[
    ("fontSeries", "m"),
    ("fontShape", "n"),
    ("fontFamily", "sans-serif"),
    ("variant", "sans-serif"),
    ("variantStyle", "up"),
];
const TT: &[(&str, &str)] = &[
    ("fontSeries", "m"),
    ("fontShape", "n"),
    ("fontFamily", "monospace"),
    ("variant", "monospace"),
    ("variantStyle", "up"),
];

pub const COMMANDS: &[Command] = &[
    f(&["bf"], "m:rest*", style(None, BF))
        .mode(Both)
        .editor(matrix::LEGACY_BF),
    f(&["it"], "m:rest*", style(None, IT))
        .mode(Both)
        .editor(matrix::LEGACY_IT),
    f(&["rm"], "m:rest*", style(None, RM))
        .mode(Both)
        .editor(matrix::LEGACY_RM),
    f(&["sf"], "m:rest*", style(None, SF))
        .mode(Both)
        .editor(matrix::LEGACY_SF),
    f(&["tt"], "m:rest*", style(None, TT))
        .mode(Both)
        .editor(matrix::LEGACY_TT),
    f(&["cal"], "m:rest*", style(None, super::latex::CAL))
        .mode(Both)
        .editor(matrix::LEGACY_CAL),
    // the text accents of plain.tex
    f(
        &["^"],
        "m:string",
        accent(
            VOWELS,
            &[
                "\u{e2}", "\u{ea}", "\u{ee}", "\u{f4}", "\u{fb}", "\u{c2}", "\u{ca}", "\u{ce}",
                "\u{d4}", "\u{db}",
            ],
            AccentFallback::Text("^"),
        ),
    )
    .mode(Both),
    f(
        &["`"],
        "m:string",
        accent(
            VOWELS,
            &[
                "\u{e0}", "\u{e8}", "\u{ec}", "\u{f2}", "\u{f9}", "\u{c0}", "\u{c8}", "\u{cc}",
                "\u{d2}", "\u{d9}",
            ],
            AccentFallback::Text("`"),
        ),
    )
    .mode(Both),
    f(
        &["'"],
        "m:string",
        accent(
            VOWELS,
            &[
                "\u{e1}", "\u{e9}", "\u{ed}", "\u{f3}", "\u{fa}", "\u{c1}", "\u{c9}", "\u{cd}",
                "\u{d3}", "\u{da}",
            ],
            AccentFallback::Text("'"),
        ),
    )
    .mode(Both),
    // (the original has \"I give \"E's letter)
    f(
        &["\""],
        "m:string",
        accent(
            VOWELS,
            &[
                "\u{e4}", "\u{eb}", "\u{ef}", "\u{f6}", "\u{fc}", "\u{c4}", "\u{cb}", "\u{cb}",
                "\u{d6}", "\u{dc}",
            ],
            AccentFallback::Before("\""),
        ),
    )
    .mode(Both),
    // a single dot above; i, u and U take a combining dot before the letter
    f(
        &["."],
        "m:string",
        accent(
            VOWELS,
            &[
                "\u{227}",
                "\u{117}",
                "\u{307}\u{69}",
                "\u{22f}",
                "\u{307}\u{75}",
                "\u{226}",
                "\u{116}",
                "\u{130}",
                "\u{22e}",
                "\u{307}\u{55}",
            ],
            AccentFallback::Before("."),
        ),
    )
    .mode(Both),
    // a macron
    f(
        &["="],
        "m:string",
        accent(
            VOWELS,
            &[
                "\u{101}", "\u{113}", "\u{12b}", "\u{14d}", "\u{16b}", "\u{100}", "\u{112}",
                "\u{12a}", "\u{14c}", "\u{16a}",
            ],
            AccentFallback::Before("="),
        ),
    )
    .mode(Both),
    f(
        &["~"],
        "m:string",
        accent(
            &["n", "N", "a", "o", "A", "O"],
            &["\u{f1}", "\u{d1}", "\u{e3}", "\u{f5}", "\u{c3}", "\u{d5}"],
            AccentFallback::Text("\u{b4}"),
        ),
    )
    .mode(Both),
    f(
        &["c"],
        "m:string",
        accent(&["c", "C"], &["\u{e7}", "\u{c7}"], AccentFallback::Text("")),
    )
    .mode(Both)
    .editor(structure::CEDILLA_ACCENT),
];

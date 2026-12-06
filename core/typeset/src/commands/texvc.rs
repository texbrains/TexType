//! Spellings of MathJax and texvc.

use super::Class::Rel;
use super::{symbol, Command, Package};

use super::catalogue::{matrix, structure};
use super::kinds::{
    Space::Value,
    Stack::Class,
    Structure::{self, *},
};
use super::structure;
use super::Mode::Both;

const fn f(names: &'static [&'static str], args: &'static str, s: Structure) -> Command {
    structure(Package::Texvc, names, args, s)
}

const fn over(under: bool) -> Structure {
    OverArrow {
        under,
        class: super::Class::Rel,
        picture: super::kinds::OverPicture::None,
    }
}

const fn s(names: &'static [&'static str], class: super::Class, char: char) -> Command {
    symbol(Package::Texvc, names, class, char)
}

const fn d(names: &'static [&'static str], args: &'static str, body: &'static str) -> Command {
    super::defined(Package::Texvc, names, args, body)
}

pub const COMMANDS: &[Command] = &[
    s(&["lt"], Rel, '<'),
    s(&["gt"], Rel, '>'),
    // commands with arguments
    d(&["Bbb"], "m", "\\mathbb{#1}")
        .mode(Both)
        .inline()
        .editor(matrix::LEGACY_BBB),
    d(&["frak"], "m", "\\mathfrak{#1}")
        .mode(Both)
        .inline()
        .editor(matrix::LEGACY_FRAK),
    // a class (MathJax \class, KaTeX \htmlClass), an id (\cssId, \htmlId), data (\htmlData), CSS (\style,
    // \htmlStyle), a link
    // MathJax's \\class, \\cssId and KaTeX's \\htmlData keep no source of their own
    f(
        &["class"],
        "m:string m:auto*",
        Annotation {
            written: true,
            verbatim: false,
        },
    )
    .mode(Both),
    f(
        &["htmlClass"],
        "m:string m:auto*",
        Annotation {
            written: true,
            verbatim: true,
        },
    )
    .mode(Both),
    f(
        &["cssId"],
        "m:string m:auto*",
        Annotation {
            written: true,
            verbatim: false,
        },
    )
    .mode(Both),
    f(
        &["htmlId"],
        "m:string m:auto*",
        Annotation {
            written: true,
            verbatim: true,
        },
    )
    .mode(Both),
    f(
        &["htmlData"],
        "m:string m:auto*",
        Annotation {
            written: true,
            verbatim: false,
        },
    )
    .mode(Both),
    f(
        &["style", "htmlStyle"],
        "m:string m:auto*",
        Annotation {
            written: true,
            verbatim: true,
        },
    )
    .mode(Both),
    f(
        &["href"],
        "m:string m:auto*",
        Annotation {
            written: false,
            verbatim: true,
        },
    )
    .mode(Both),
    // \bbox[background, padding, border:style]{body}
    f(&["bbox"], "o:bbox m", BBox).mode(Both),
    // the notations (comma or space separated, as menclose's), then an optional style
    f(&["enclose"], "m:string o:string m", Enclose).mode(Both),
    f(&["unicode"], "m:value", CharCode).mode(Both),
    f(&["mspace"], "m:value", Space(Value { mu: true })).mode(Both),
    // \stackbin gives the class of the result
    f(&["stackbin"], "o m m", Stack(Class("bin")))
        .mode(Both)
        .editor(structure::STACKBIN),
    f(&["widecheck"], "m", WideAccent).mode(Both),
    f(&["overarc"], "m", Arc { under: false })
        .mode(Both)
        .editor(structure::OVERARC),
    f(&["overparen"], "m", Arc { under: false })
        .mode(Both)
        .editor(structure::OVERPAREN),
    f(&["wideparen"], "m", Arc { under: false }).mode(Both),
    f(&["underarc"], "m", Arc { under: true })
        .mode(Both)
        .editor(structure::UNDERARC),
    f(&["underparen"], "m", Arc { under: true })
        .mode(Both)
        .editor(structure::UNDERPAREN),
    f(&["utilde"], "m", UnderTilde).mode(Both),
    f(&["Overrightarrow"], "m", over(false)).mode(Both),
    f(&["overleftharpoon"], "m", over(false))
        .mode(Both)
        .editor(structure::OVERLEFTHARPOON),
    f(&["overrightharpoon"], "m", over(false))
        .mode(Both)
        .editor(structure::OVERRIGHTHARPOON),
    f(&["overlinesegment"], "m", over(false))
        .mode(Both)
        .editor(structure::OVERLINESEGMENT),
    f(&["overgroup"], "m", over(false))
        .mode(Both)
        .editor(structure::OVERGROUP),
    f(&["underlinesegment"], "m", over(true))
        .mode(Both)
        .editor(structure::UNDERLINESEGMENT),
    f(&["undergroup"], "m", over(true))
        .mode(Both)
        .editor(structure::UNDERGROUP),
    d(&["darr"], "", "\\downarrow").expand().capture(),
    d(&["dArr"], "", "\\Downarrow").expand().capture(),
    d(&["Darr"], "", "\\Downarrow").expand().capture(),
    d(&["lang"], "", "\\langle").expand().capture(),
    d(&["rang"], "", "\\rangle").expand().capture(),
    d(&["uarr"], "", "\\uparrow").expand().capture(),
    d(&["uArr"], "", "\\Uparrow").expand().capture(),
    d(&["Uarr"], "", "\\Uparrow").expand().capture(),
    d(&["C"], "", "\\mathbb{C}").expand().capture(),
    d(&["H"], "", "\\mathbb{H}").expand().capture(),
    d(&["N"], "", "\\mathbb{N}").expand().capture(),
    d(&["Q"], "", "\\mathbb{Q}").expand().capture(),
    d(&["R"], "", "\\mathbb{R}").expand().capture(),
    d(&["Z"], "", "\\mathbb{Z}").expand().capture(),
    d(&["alef"], "", "\\aleph").expand().capture(),
    d(&["alefsym"], "", "\\aleph").expand().capture(),
    d(&["Alpha"], "", "\\mathrm{A}").expand().capture(),
    d(&["Beta"], "", "\\mathrm{B}").expand().capture(),
    d(&["bull"], "", "\\bullet").expand().capture(),
    d(&["Chi"], "", "\\mathrm{X}").expand().capture(),
    d(&["clubs"], "", "\\clubsuit").expand().capture(),
    d(&["cnums"], "", "\\mathbb{C}").expand().capture(),
    d(&["Complex"], "", "\\mathbb{C}").expand().capture(),
    d(&["Dagger"], "", "\\ddagger").expand().capture(),
    d(&["diamonds"], "", "\\diamondsuit").expand().capture(),
    d(&["empty"], "", "\\emptyset").expand().capture(),
    d(&["Epsilon"], "", "\\mathrm{E}").expand().capture(),
    d(&["Eta"], "", "\\mathrm{H}").expand().capture(),
    d(&["exist"], "", "\\exists").expand().capture(),
    d(&["hArr"], "", "\\Leftrightarrow").expand().capture(),
    d(&["harr"], "", "\\leftrightarrow").expand().capture(),
    d(&["Harr"], "", "\\Leftrightarrow").expand().capture(),
    d(&["hearts"], "", "\\heartsuit").expand().capture(),
    d(&["image"], "", "\\Im").expand().capture(),
    d(&["infin"], "", "\\infty").expand().capture(),
    d(&["Iota"], "", "\\mathrm{I}").expand().capture(),
    d(&["isin"], "", "\\in").expand().capture(),
    d(&["Kappa"], "", "\\mathrm{K}").expand().capture(),
    d(&["larr"], "", "\\leftarrow").expand().capture(),
    d(&["Larr"], "", "\\Leftarrow").expand().capture(),
    d(&["lArr"], "", "\\Leftarrow").expand().capture(),
    d(&["lrarr"], "", "\\leftrightarrow").expand().capture(),
    d(&["Lrarr"], "", "\\Leftrightarrow").expand().capture(),
    d(&["lrArr"], "", "\\Leftrightarrow").expand().capture(),
    d(&["Mu"], "", "\\mathrm{M}").expand().capture(),
    d(&["natnums"], "", "\\mathbb{N}").expand().capture(),
    d(&["Nu"], "", "\\mathrm{N}").expand().capture(),
    d(&["Omicron"], "", "\\mathrm{O}").expand().capture(),
    d(&["part"], "", "\\partial").expand().capture(),
    d(&["plusmn"], "", "\\pm").expand().capture(),
    d(&["rarr"], "", "\\rightarrow").expand().capture(),
    d(&["Rarr"], "", "\\Rightarrow").expand().capture(),
    d(&["rArr"], "", "\\Rightarrow").expand().capture(),
    d(&["real"], "", "\\Re").expand().capture(),
    d(&["reals"], "", "\\mathbb{R}").expand().capture(),
    d(&["Reals"], "", "\\mathbb{R}").expand().capture(),
    d(&["Rho"], "", "\\mathrm{P}").expand().capture(),
    d(&["sdot"], "", "\\cdot").expand().capture(),
    d(&["sect"], "", "\\S").expand().capture(),
    d(&["spades"], "", "\\spadesuit").expand().capture(),
    d(&["sub"], "", "\\subset").expand().capture(),
    d(&["sube"], "", "\\subseteq").expand().capture(),
    d(&["supe"], "", "\\supseteq").expand().capture(),
    d(&["Tau"], "", "\\mathrm{T}").expand().capture(),
    d(&["thetasym"], "", "\\vartheta").expand().capture(),
    d(&["varcoppa"], "", "\\coppa").expand().capture(),
    d(&["weierp"], "", "\\wp").expand().capture(),
    d(&["Zeta"], "", "\\mathrm{Z}").expand().capture(),
];

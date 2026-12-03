//! mathtools: its symbol commands and its environments (starred matrices, the cases family).

use super::kinds::{rows, Environment, Rows::Matrix};
use super::Class::{Close, Open, Rel};
use super::{environment, symbol, Command, Package};

use super::kinds::Structure::{self, *};
use super::structure;
use super::Mode::Both;

const fn f(names: &'static [&'static str], args: &'static str, s: Structure) -> Command {
    structure(Package::Mathtools, names, args, s)
}

const fn s(names: &'static [&'static str], class: super::Class, char: char) -> Command {
    symbol(Package::Mathtools, names, class, char)
}

const fn e(names: &'static [&'static str], args: &'static str, env: Environment) -> Command {
    environment(Package::Mathtools, names, args, env)
}

const fn matrix(left: &'static str, right: &'static str) -> super::Rows {
    super::Rows::Matrix {
        delims: Some((left, right)),
    }
}

/// cases: the brace on the right, display style, the second column text
const fn cases(right: bool, display: bool, text_column: bool) -> super::Rows {
    super::Rows::Cases {
        right,
        display,
        text_column,
    }
}

pub const COMMANDS: &[Command] = &[
    // `preferred`: the LaTeX of the code points of ( and ) (a typed ( or ) is still LaTeX's character)
    s(&["lparen"], Open, '(').preferred(),
    s(&["rparen"], Close, ')').preferred(),
    s(&["coloneq"], Rel, '\u{2254}'),
    s(&["coloneqq"], Rel, '\u{2254}'),
    // the starred matrices take one alignment for every column, not a column specification
    e(&["matrix*"], "o:string", rows(matrix(".", "."))),
    e(&["pmatrix*"], "o:string", rows(matrix("(", ")"))),
    e(&["bmatrix*"], "o:string", rows(matrix("[", "]"))),
    e(
        &["Bmatrix*"],
        "o:string",
        rows(matrix("\\lbrace", "\\rbrace")),
    ),
    e(&["vmatrix*"], "o:string", rows(matrix("\\vert", "\\vert"))),
    e(&["Vmatrix*"], "o:string", rows(matrix("\\Vert", "\\Vert"))),
    e(
        &["smallmatrix*"],
        "o:colspec",
        rows(Matrix { delims: None }),
    ),
    e(&["dcases"], "", rows(cases(false, true, false))),
    e(&["rcases"], "", rows(cases(true, false, false))),
    e(&["drcases"], "", rows(cases(true, true, false))),
    // the starred cases set their second column as text
    e(&["cases*"], "", rows(cases(false, false, true))),
    e(&["dcases*"], "", rows(cases(false, true, true))),
    e(&["rcases*"], "", rows(cases(true, false, true))),
    e(&["drcases*"], "", rows(cases(true, true, true))),
    // commands with arguments
    f(&["clap"], "m", Lap { align: "center" }).mode(Both),
    f(&["mathrlap"], "m:math", Lap { align: "right" }).mode(Both),
    f(&["mathllap"], "m:math", Lap { align: "left" }).mode(Both),
    f(&["mathclap"], "m:math", Lap { align: "center" }).mode(Both),
    // \overbracket[rule thickness][bracket height]{arg}
    f(&["overbracket"], "o:value o:value m", Bracket),
    f(&["underbracket"], "o:value o:value m", Bracket),
    f(&["shortintertext"], "m:text", Intertext),
    f(&["xRightarrow"], "o m", ExtensibleArrow).mode(Both),
    f(&["xLeftarrow"], "o m", ExtensibleArrow).mode(Both),
    f(&["xleftharpoonup"], "o m", ExtensibleArrow).mode(Both),
    f(&["xleftharpoondown"], "o m", ExtensibleArrow).mode(Both),
    f(&["xrightharpoonup"], "o m", ExtensibleArrow).mode(Both),
    f(&["xrightharpoondown"], "o m", ExtensibleArrow).mode(Both),
    f(&["xtwoheadleftarrow"], "o m", ExtensibleArrow).mode(Both),
    f(&["xtwoheadrightarrow"], "o m", ExtensibleArrow).mode(Both),
    f(&["xleftrightarrow"], "o m", ExtensibleArrow).mode(Both),
    f(&["xLeftrightarrow"], "o m", ExtensibleArrow).mode(Both),
    f(&["xrightleftharpoons"], "o m", ExtensibleArrow).mode(Both),
    f(&["xleftrightharpoons"], "o m", ExtensibleArrow).mode(Both),
    f(&["xhookleftarrow"], "o m", ExtensibleArrow).mode(Both),
    f(&["xhookrightarrow"], "o m", ExtensibleArrow).mode(Both),
    f(&["xmapsto"], "o m", ExtensibleArrow).mode(Both),
];

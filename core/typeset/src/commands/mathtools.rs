//! mathtools: its symbol commands and its environments (starred matrices, the cases family).

use super::kinds::{rows, Environment, Rows::Matrix};
use super::Class::{Close, Open, Rel};
use super::{environment, symbol, Command, Package};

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
];

//! amsmath: its symbol commands and its environments (alignments, gathers, matrices, cases).

use super::kinds::{
    rows, Environment,
    Rows::{Equation, Gather, Matrix, Multline, Split, Subarray},
};
use super::Class::{Bin, Close, Open, Rel};
use super::{environment, symbol, Command, Package};

const fn s(names: &'static [&'static str], class: super::Class, char: char) -> Command {
    symbol(Package::Amsmath, names, class, char)
}

const fn e(names: &'static [&'static str], args: &'static str, env: Environment) -> Command {
    environment(Package::Amsmath, names, args, env)
}

const fn matrix(left: &'static str, right: &'static str) -> super::Rows {
    super::Rows::Matrix {
        delims: Some((left, right)),
    }
}

const ALIGN: super::Rows = super::Rows::Align {
    inner: false,
    full_width: false,
};
const ALIGNED: super::Rows = super::Rows::Align {
    inner: true,
    full_width: false,
};
const FLALIGN: super::Rows = super::Rows::Align {
    inner: false,
    full_width: true,
};

/// cases: the brace on the right, display style, the second column text
const fn cases(right: bool, display: bool, text_column: bool) -> super::Rows {
    super::Rows::Cases {
        right,
        display,
        text_column,
    }
}

pub const COMMANDS: &[Command] = &[
    s(&["implies"], Rel, '\u{27f9}'),
    s(&["impliedby"], Rel, '\u{27f8}'),
    s(&["lvert"], Open, '\u{2223}'),
    s(&["rvert"], Close, '\u{2223}'),
    s(&["lVert"], Open, '\u{2225}'),
    s(&["rVert"], Close, '\u{2225}'),
    s(&["And"], Bin, '&'),
    e(&["equation*"], "", rows(Equation)),
    e(&["subequations"], "", rows(Equation)),
    // long formulas: the first line left, the last right, the others centered
    e(&["multline"], "", rows(Multline).lines()),
    e(&["multline*"], "", rows(Multline).lines()),
    e(&["split"], "", rows(Split).lines()),
    e(&["gather"], "", rows(Gather { inner: false }).lines()),
    e(&["gather*"], "", rows(Gather { inner: false }).lines()),
    // gathered, aligned and alignedat take amsmath's vertical position [t], [b] or [c]
    e(
        &["gathered"],
        "o:position",
        rows(Gather { inner: true }).lines(),
    ),
    e(&["align"], "", rows(ALIGN).root().lines()),
    e(&["align*"], "", rows(ALIGN).root().lines()),
    e(&["aligned"], "o:position", rows(ALIGNED)),
    e(&["flalign"], "", rows(FLALIGN).root().lines()),
    e(&["flalign*"], "", rows(FLALIGN).root().lines()),
    // alignat's argument is its number of column pairs
    e(&["alignat"], "m:string", rows(ALIGN).root().lines()),
    e(&["alignat*"], "m:string", rows(ALIGN).root().lines()),
    e(&["alignedat"], "o:position m:string", rows(ALIGNED)),
    e(&["matrix"], "o:colspec", rows(matrix(".", "."))),
    e(&["pmatrix"], "o:colspec", rows(matrix("(", ")"))),
    e(&["bmatrix"], "o:colspec", rows(matrix("[", "]"))),
    e(
        &["Bmatrix"],
        "o:colspec",
        rows(matrix("\\lbrace", "\\rbrace")),
    ),
    e(&["vmatrix"], "o:colspec", rows(matrix("\\vert", "\\vert"))),
    e(&["Vmatrix"], "o:colspec", rows(matrix("\\Vert", "\\Vert"))),
    e(&["smallmatrix"], "o:colspec", rows(Matrix { delims: None })),
    e(&["cases"], "", rows(cases(false, false, false))),
    e(&["subarray"], "m:colspec", rows(Subarray)),
];

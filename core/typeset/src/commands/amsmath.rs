//! amsmath: its symbol commands and its environments (alignments, gathers, matrices, cases).

use super::kinds::{
    rows, Environment,
    Rows::{Equation, Gather, Matrix, Multline, Split, Subarray},
};
use super::Class::{Bin, Close, Open, Rel};
use super::{environment, symbol, Command, Package};

use super::kinds::{
    integral,
    Fraction::{Command as Frac, Continued, General},
    Limits::{Adjacent, OverUnder},
    Space::Root,
    Stack::{Over, Under},
    Structure::{self, *},
};
use super::structure;
use super::Mode::Both;

const fn f(names: &'static [&'static str], args: &'static str, s: Structure) -> Command {
    structure(Package::Amsmath, names, args, s)
}

const FRACTION: &str = "m:expression m:expression";
const PARENS: Option<(&str, &str)> = Some(("(", ")"));

const fn fraction(
    bar: bool,
    delims: Option<(&'static str, &'static str)>,
    style: Option<&'static str>,
) -> Structure {
    Fraction(Frac { bar, delims, style })
}

const fn arrow(under: bool) -> Structure {
    OverArrow {
        under,
        class: super::Class::Rel,
    }
}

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

const fn d(names: &'static [&'static str], args: &'static str, body: &'static str) -> Command {
    super::defined(Package::Amsmath, names, args, body)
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
    // commands with arguments, switches
    f(
        &["dfrac"],
        FRACTION,
        fraction(true, None, Some("displaystyle")),
    ),
    f(
        &["tfrac"],
        FRACTION,
        fraction(true, None, Some("textstyle")),
    ),
    f(&["binom"], FRACTION, fraction(false, PARENS, None)),
    f(
        &["dbinom"],
        FRACTION,
        fraction(false, PARENS, Some("displaystyle")),
    ),
    f(
        &["tbinom"],
        FRACTION,
        fraction(false, PARENS, Some("textstyle")),
    ),
    f(
        &["cfrac"],
        "o:string m:expression m:expression",
        Fraction(Continued),
    ),
    // \genfrac{left}{right}{thickness}{style}{num}{den}
    f(&["genfrac"], "", Fraction(General)),
    f(&["iint"], "", integral('\u{222c}', false)),
    f(&["iiint"], "", integral('\u{222d}', false)),
    f(&["iiiint"], "", integral('\u{2a0c}', false)),
    // amsmath's \operatorname sets ":.'-/*" as in text mode (not the space), upright unless styled
    f(
        &["operatorname"],
        "m:math",
        OperatorName { limits: Adjacent },
    )
    .mode(Both),
    f(
        &["operatorname*"],
        "m:math",
        OperatorName { limits: OverUnder },
    )
    .mode(Both),
    // \boldsymbol does not keep the kerning between characters
    f(&["boldsymbol"], "m:math*", Bold).mode(Both),
    f(&["text"], "m:text", Text),
    f(&["boxed"], "m:math", Boxed).mode(Both),
    f(&["overset"], "m m", Stack(Over)).mode(Both),
    f(&["underset"], "m m", Stack(Under)).mode(Both),
    f(&["dddot"], "m", Accent { char: '\u{20db}' }).mode(Both),
    f(&["ddddot"], "m", Accent { char: '\u{20dc}' }).mode(Both),
    f(&["overleftrightarrow"], "m", arrow(false)).mode(Both),
    f(&["underrightarrow"], "m", arrow(true)).mode(Both),
    f(&["underleftarrow"], "m", arrow(true)).mode(Both),
    f(&["underleftrightarrow"], "m", arrow(true)).mode(Both),
    f(&["xrightarrow"], "o m", ExtensibleArrow).mode(Both),
    f(&["xleftarrow"], "o m", ExtensibleArrow).mode(Both),
    // \leftroot{n} and \uproot{n}, inside the index of \sqrt[...]{...}
    f(&["leftroot"], "m:value", Space(Root)),
    f(&["uproot"], "m:value", Space(Root)),
    // its argument slot holds the real array, so its rows can be reached
    f(&["substack"], "", Substack),
    // \tag{x} draws "(x)", \tag*{x} "x" (text); \notag draws nothing and is kept for saving
    f(&["tag"], "m:text", Tag),
    f(&["tag*"], "m:text", Tag),
    f(&["notag"], "", NoTag),
    // a line of text between the rows of an alignment
    f(&["intertext"], "m:text", Intertext),
    d(&["dots"], "", "\\ldots"),
    d(&["dotsc"], "", "\\ldots"),
    d(&["dotso"], "", "\\ldots"),
    d(&["dotsb"], "", "\\cdots"),
    d(&["dotsm"], "", "\\cdots"),
    d(&["dotsi"], "", "\\cdots"),
    d(&["medspace"], "", "\\:"),
    d(&["negmedspace"], "", "\\mkern-4mu"),
    d(&["thickspace"], "", "\\;"),
    d(&["negthickspace"], "", "\\mkern-5mu"),
    d(&["pod"], "m", "\\quad(#1)"),
    d(&["sideset"], "m m m", "{}#1#3#2"),
    d(&["iff"], "", "\\;\\Longleftrightarrow\\;")
        .expand()
        .capture(),
    d(&["injlim"], "", "\\operatorname*{inj\\,lim}")
        .expand()
        .capture(),
    d(&["projlim"], "", "\\operatorname*{proj\\,lim}")
        .expand()
        .capture(),
    d(&["varlimsup"], "", "\\operatorname*{\\overline{lim}}")
        .expand()
        .capture(),
    d(&["varliminf"], "", "\\operatorname*{\\underline{lim}}")
        .expand()
        .capture(),
    d(
        &["varinjlim"],
        "",
        "\\operatorname*{\\underrightarrow{lim}}",
    )
    .expand()
    .capture(),
    d(
        &["varprojlim"],
        "",
        "\\operatorname*{\\underleftarrow{lim}}",
    )
    .expand()
    .capture(),
    d(&["varGamma"], "", "\\mathit{\\Gamma}").capture(),
    d(&["varDelta"], "", "\\mathit{\\Delta}").capture(),
    d(&["varTheta"], "", "\\mathit{\\Theta}").capture(),
    d(&["varLambda"], "", "\\mathit{\\Lambda}").capture(),
    d(&["varXi"], "", "\\mathit{\\Xi}").capture(),
    d(&["varPi"], "", "\\mathit{\\Pi}").capture(),
    d(&["varSigma"], "", "\\mathit{\\Sigma}").capture(),
    d(&["varUpsilon"], "", "\\mathit{\\Upsilon}").capture(),
    d(&["varPhi"], "", "\\mathit{\\Phi}").capture(),
    d(&["varPsi"], "", "\\mathit{\\Psi}").capture(),
    d(&["varOmega"], "", "\\mathit{\\Omega}").capture(),
    d(&["pmod"], "m", "\\quad(\\operatorname{mod}\\ #1)"),
    d(&["mod"], "m", "\\quad\\operatorname{mod}\\,\\,#1").capture(),
    d(&["bmod"], "", "\\;\\mathbin{\\operatorname{mod }}").capture(),
    // read by the parser: a cell of dots across columns
    f(&["hdotsfor"], "o m", Cell(super::kinds::Cell::Hdotsfor)),
];

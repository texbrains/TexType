//! physics.sty (1.3): its commands as the package defines them, each a signature and a body (read in math mode,
//! parse/kinds/kernel_body.rs), and the plain definitions they have where the package's form does not apply
//! (text mode, another form).

use super::catalogue::{calculus, matrix, physics, structure};
use super::kinds::FUNCTION_NAME;
use super::{defined, definition_form, forms, xparse, xparse_form, Command, Form, Package, What};

const fn x(names: &'static [&'static str], args: &'static str, body: &'static str) -> Command {
    xparse(Package::Physics, names, args, body)
}

const fn forms_of(names: &'static [&'static str], f: &'static [Form]) -> Command {
    forms(Package::Physics, names, f)
}

const fn d(names: &'static [&'static str], args: &'static str, body: &'static str) -> Command {
    defined(Package::Physics, names, args, body)
}

/// A plain definition, as a form.
const fn plain(args: &'static str, body: &'static str) -> Form {
    definition_form(args, body, None, false, false)
}

/// LaTeX's operator name, where the package's form does not apply.
const FUNCTION: Form = Form {
    args: "",
    what: What::Structure(FUNCTION_NAME),
};

/// physics' `l`: a star (no resizing), else a size.
const SIZE_M: &str = "s t\\big\\Big\\bigg\\Bigg?!1 m";
const SIZE_M_M: &str = "s t\\big\\Big\\bigg\\Bigg?!1 m m";
/// physics \quantity (and siunitx's `\qty` when it is no quantity).
pub(super) const QUANTITY: &str = "t\\big\\Big\\bigg\\Bigg g o d() d||";
const MATRIX_QUANTITY: &str = "s g o d() d||";

/// physics' \braces after `l m` (#1 star, #2 size, #3 the argument): `\left..\right` in a group; starred, the
/// argument smashed beside its phantom; with a size, `\bigl..\bigr`.
#[rustfmt::skip]
macro_rules! braces {
    ($open:literal, $close:literal, $body:literal) => {
        concat!(
            "\\IfBooleanTF{#1}{{\\left", $open, "\\smash{", $body, "}\\right", $close, "\\vphantom{", $body, "}}}",
            "{\\IfBooleanTF{#2}{{#2l", $open, "{", $body, "}#2r", $close, "}}",
            "{{\\left", $open, "{", $body, "}\\right", $close, "}}}"
        )
    };
}

/// physics' \ltag and \rtag: `\left`, `\right`, or the size's `l` and `r` forms.
macro_rules! left {
    () => {
        "\\IfBooleanTF{#1}{#1l}{\\left}"
    };
}
macro_rules! right {
    () => {
        "\\IfBooleanTF{#1}{#1r}{\\right}"
    };
}

/// physics \quantity: the first of `{..}`, `[..]`, `(..)`, `|..|` in delimiters, the later ones as written; none: `()`.
#[rustfmt::skip]
pub(super) const QUANTITY_BODY: &str = concat!(
    "{\\IfValueTF{#2}{", left!(), "\\lbrace #2", right!(), "\\rbrace \\IfValueT{#3}{[#3]}\\IfValueT{#4}{(#4)}\\IfValueT{#5}{|#5|}}",
    "{\\IfValueTF{#3}{", left!(), "[#3", right!(), "] \\IfValueT{#4}{(#4)}\\IfValueT{#5}{|#5|}}",
    "{\\IfValueTF{#4}{", left!(), "(#4", right!(), ") \\IfValueT{#5}{|#5|}}",
    "{\\IfValueTF{#5}{", left!(), "\\lvert{#5}", right!(), "\\rvert }{()}}}}}"
);

/// physics \evaluated after its star (#1): the argument `n` after `open`, the bar as tall as a \int at least.
#[rustfmt::skip]
macro_rules! evaluated {
    ($open:literal, $n:literal) => {
        concat!(
            "\\IfBooleanTF{#1}{\\vphantom{", $n, "}\\left", $open, "\\smash{", $n, "}\\vphantom{\\int}\\right\\rvert }",
            "{\\left", $open, $n, "\\vphantom{\\int}\\right\\rvert }"
        )
    };
}

#[rustfmt::skip]
const EVALUATED: &str = concat!(
    "\\IfValueTF{#2}{", evaluated!(".", "#2"), "}{\\IfValueTF{#3}{", evaluated!("[", "#3"), "}",
    "{\\IfValueTF{#4}{", evaluated!("(", "#4"), "}{\\mathopen{}\\mathclose{\\left.\\vphantom{\\int}\\right\\rvert}}}}"
);

/// The later optional arguments of a matrix quantity, as written.
macro_rules! after {
    (3) => {
        "\\IfValueT{#3}{[#3]}\\IfValueT{#4}{(#4)}\\IfValueT{#5}{|#5|}"
    };
    (4) => {
        "\\IfValueT{#4}{(#4)}\\IfValueT{#5}{|#5|}"
    };
    (5) => {
        "\\IfValueT{#5}{|#5|}"
    };
}

/// physics \matrixquantity: `{..}` a matrix, `[..]` \bmqty, `(..)` \pmqty (starred \Pmqty), `|..|` \vmqty; an ord.
#[rustfmt::skip]
const MATRIX_QUANTITY_BODY: &str = concat!(
    "\\mathord{\\IfValueTF{#2}{\\begin{matrix}#2\\end{matrix}", after!(3), "}",
    "{\\IfValueTF{#3}{\\begin{bmatrix}#3\\end{bmatrix}", after!(4), "}",
    "{\\IfValueTF{#4}{\\IfBooleanTF{#1}{\\left\\lgroup \\begin{matrix}#4\\end{matrix}\\right\\rgroup }",
    "{\\begin{pmatrix}#4\\end{pmatrix}}", after!(5), "}",
    "{\\IfValueTF{#5}{\\begin{vmatrix}#5\\end{vmatrix}}{()}}}}}"
);

/// physics \smallmatrixquantity: the same with small matrices in \pqty, \bqty, \vqty.
#[rustfmt::skip]
const SMALL_MATRIX_QUANTITY_BODY: &str = concat!(
    "\\mathord{\\IfValueTF{#2}{\\begin{smallmatrix}#2\\end{smallmatrix}", after!(3), "}",
    "{\\IfValueTF{#3}{{\\left[{\\begin{smallmatrix}#3\\end{smallmatrix}}\\right]}", after!(4), "}",
    "{\\IfValueTF{#4}{\\IfBooleanTF{#1}{\\left\\lgroup \\begin{smallmatrix}#4\\end{smallmatrix}\\right\\rgroup }",
    "{{\\left({\\begin{smallmatrix}#4\\end{smallmatrix}}\\right)}}", after!(5), "}",
    "{\\IfValueTF{#5}{{\\left\\lvert{\\begin{smallmatrix}#5\\end{smallmatrix}}\\right\\rvert}}{()}}}}}"
);

/// physics \gradient and \laplacian (`g o d()`): the operator, then `{..}` as written, `[..]` or `(..)` in
/// \fbraces.
#[rustfmt::skip]
macro_rules! fbraced_operator {
    ($op:literal) => {
        concat!(
            "\\IfValueTF{#1}{", $op, " #1\\IfValueT{#2}{[#2]}\\IfValueT{#3}{(#3)}}",
            "{\\IfValueTF{#2}{", $op, "\\mathopen{}\\mathclose{\\left[{#2}\\right]}\\IfValueT{#3}{(#3)}}",
            "{\\IfValueTF{#3}{", $op, "\\mathopen{}\\mathclose{\\left({#3}\\right)}}{", $op, "}}}"
        )
    };
}

const GRADIENT: &str = fbraced_operator!("\\boldsymbol{\\nabla}");
const LAPLACIAN: &str = fbraced_operator!("\\nabla^2");
/// physics \curl: \vnabla\cross, then `{..}` as written, `[..]` or `(..)` in \quantity.
#[rustfmt::skip]
const CURL: &str = concat!(
    "\\IfValueTF{#1}{\\boldsymbol{\\nabla}\\boldsymbol{\\times} #1\\IfValueT{#2}{[#2]}\\IfValueT{#3}{(#3)}}",
    "{\\IfValueTF{#2}{\\boldsymbol{\\nabla}\\boldsymbol{\\times}{\\left[#2\\right]}\\IfValueT{#3}{(#3)}}",
    "{\\IfValueTF{#3}{\\boldsymbol{\\nabla}\\boldsymbol{\\times}{\\left(#3\\right)}}",
    "{\\boldsymbol{\\nabla}\\boldsymbol{\\times}}}}"
);

/// physics \opbraces (`g o d()`): the operator, then its argument in \fbraces: braces, brackets or parentheses.
#[rustfmt::skip]
macro_rules! op_braces {
    ($op:literal) => {
        concat!(
            "\\IfValueTF{#1}{", $op, "\\mathopen{}\\mathclose{\\left\\lbrace{#1}\\right\\rbrace}\\IfValueT{#2}{[#2]}\\IfValueT{#3}{(#3)}}",
            "{\\IfValueTF{#2}{", $op, "\\mathopen{}\\mathclose{\\left[{#2}\\right]}\\IfValueT{#3}{(#3)}}",
            "{\\IfValueTF{#3}{", $op, "\\mathopen{}\\mathclose{\\left({#3}\\right)}}{", $op, "}}}"
        )
    };
}

/// physics \principalvalue: the sign, the argument as an ord.
#[rustfmt::skip]
macro_rules! principal_value {
    ($sign:literal) => {
        concat!("\\IfValueTF{#1}{", $sign, "\\mathord{#1}}{", $sign, "}")
    };
}

/// physics \trigbraces (`o d()`): `#1^{power}\argopen(..\argclose)`, else the power in brackets as written.
#[rustfmt::skip]
macro_rules! trig {
    ($op:literal) => {
        concat!(
            "\\IfValueTF{#2}{", $op, "\\IfValueT{#1}{^{#1}}\\mathopen{}\\mathclose{\\left(#2\\right)}}",
            "{", $op, "\\IfValueT{#1}{[#1]}}"
        )
    };
}

/// physics trigonometry where LaTeX defines the name: only the form with a power and an argument
/// (`\sin[2](x)`), else LaTeX's operator (`\sin(x)`).
const LATEX_TRIG: &str = "o:given d():given";

/// physics \differential (`o g d()`): the sign with its power, `{..}` and `(..)` after it in an inner atom.
#[rustfmt::skip]
macro_rules! differential {
    ($d:literal) => {
        concat!(
            "\\IfValueTF{#2}{\\mathinner{", $d, "\\IfValueT{#1}{^{#1}}#2}\\IfValueT{#3}{(#3)}}",
            "{\\IfValueTF{#3}{\\mathinner{", $d, "\\IfValueT{#1}{^{#1}}\\mathopen{}\\mathclose{\\left(#3\\right)}}}",
            "{", $d, "\\IfValueT{#1}{^{#1}}}}"
        )
    };
}

/// The power of a derivative: in the numerator, and again (a slot too) in the denominator.
macro_rules! power {
    () => {
        "\\IfValueT{#2}{^{#2}}"
    };
    (again) => {
        "\\IfValueT{#2}{^{#+2}}"
    };
}

/// physics' \fractype: `\frac`, starred `\flatfrac`.
#[rustfmt::skip]
macro_rules! fraction {
    ($($num:expr),*; $($den:expr),*) => {
        concat!(
            "\\IfBooleanTF{#1}{\\left.", $($num,)* "\\middle/", $($den,)* "\\right.}",
            "{\\frac{", $($num,)* "}{", $($den,)* "}}"
        )
    };
}

/// physics \derivative (`s o m g d()`): with a function `d^n f / d x^n` (a `(..)` after it is read and dropped),
/// else `d^n / d x^n` and `(..)` after it.
#[rustfmt::skip]
macro_rules! derivative {
    ($d:literal) => {
        concat!(
            "\\IfValueTF{#4}{", fraction!($d, power!(), " #3"; $d, "#4", power!(again)), "}",
            "{", fraction!($d, power!(); $d, "#3", power!(again)),
            "\\IfValueT{#5}{\\mathopen{}\\mathclose{\\left(#5\\right)}}}"
        )
    };
}

/// physics \partialderivative (`s o m g g d()`): with two variables the mixed derivative (the order is not used);
/// with a function a `(..)` after it is read and dropped.
#[rustfmt::skip]
const PARTIAL: &str = concat!(
    "\\IfValueTF{#5}{", fraction!("\\partial^2 #3"; "\\partial #4 \\partial #5"), "}",
    "{\\IfValueTF{#4}{", fraction!("\\partial", power!(), " #3"; "\\partial #4", power!(again)), "}",
    "{", fraction!("\\partial", power!(); "\\partial #3", power!(again)),
    "\\IfValueT{#6}{\\mathopen{}\\mathclose{\\left(#6\\right)}}}}"
);

/// physics' inner product of `x` and `y`; starred nothing resizes.
#[rustfmt::skip]
macro_rules! inner_starred {
    ($x:literal, $y:literal) => {
        concat!(
            "\\vphantom{", $x, $y, "}\\left\\langle\\smash{", $x, "}\\middle\\vert\\smash{", $y, "}\\right\\rangle "
        )
    };
}
#[rustfmt::skip]
macro_rules! inner {
    ($x:literal, $y:literal) => {
        concat!(
            "\\IfBooleanTF{#1}{", inner_starred!($x, $y), "}",
            "{\\left\\langle{", $x, "}\\middle\\vert{", $y, "}\\right\\rangle }"
        )
    };
}

/// physics \innerproduct (`s m g`): \braket{#2}{#3}, #3 = #2 when absent.
#[rustfmt::skip]
pub(super) const INNER_PRODUCT: &str = concat!(
    "\\IfValueTF{#3}{", inner!("#2", "#3"), "}{", inner!("#2", "#2"), "}"
);

/// physics \bra (`s m t\ket s G{}`): followed by \ket their inner product (starred if either is).
#[rustfmt::skip]
const BRA: &str = concat!(
    "\\IfBooleanTF{#3}{\\IfBooleanTF{#4}{", inner_starred!("#2", "#5"), "}{", inner!("#2", "#5"), "}}",
    "{\\IfBooleanTF{#1}{\\vphantom{#2}\\left\\langle\\smash{#2}\\right\\rvert }{\\left\\langle{#2}\\right\\rvert }}"
);

/// physics \ket (`s m`).
#[rustfmt::skip]
const KET: &str =
    "\\IfBooleanTF{#1}{\\vphantom{#2}\\left\\lvert\\smash{#2}\\right\\rangle }{\\left\\lvert{#2}\\right\\rangle }";

/// physics' outer product of `x` and `y`.
#[rustfmt::skip]
macro_rules! outer {
    ($x:literal, $y:literal) => {
        concat!(
            "\\IfBooleanTF{#1}{\\vphantom{", $x, $y, "}\\left\\lvert\\smash{", $x, "}\\middle\\rangle\\!\\middle\\langle\\smash{", $y, "}\\right\\rvert }",
            "{\\left\\lvert{", $x, "}\\middle\\rangle\\!\\middle\\langle{", $y, "}\\right\\rvert }"
        )
    };
}

/// physics \outerproduct (`s m g`): #3 = #2 when absent.
#[rustfmt::skip]
const OUTER_PRODUCT: &str = concat!(
    "\\IfValueTF{#3}{", outer!("#2", "#3"), "}{", outer!("#2", "#2"), "}"
);

/// physics \expectationvalue (`s s m g`): <#3>; with a state <#4|#3|#4>, the operator smashed beside its phantom
/// (`*` nothing resizes, `**` everything does).
#[rustfmt::skip]
const EXPECTATION_VALUE: &str = concat!(
    "\\IfValueTF{#4}{\\IfBooleanTF{#2}{\\left\\langle{#4}\\middle\\vert{#3}\\middle\\vert{#4}\\right\\rangle }",
    "{\\IfBooleanTF{#1}{\\vphantom{#3#4}\\left\\langle\\smash{#4}\\middle\\vert\\smash{#3}\\middle\\vert\\smash{#4}\\right\\rangle }",
    "{\\vphantom{#3}\\left\\langle{#4}\\middle\\vert\\smash{#3}\\middle\\vert{#4}\\right\\rangle }}}",
    "{\\IfBooleanTF{#1}{\\vphantom{#3}\\left\\langle\\smash{#3}\\right\\rangle }{\\left\\langle{#3}\\right\\rangle }}"
);

/// physics \matrixelement (`s s m m m`).
#[rustfmt::skip]
const MATRIX_ELEMENT: &str = concat!(
    "\\IfBooleanTF{#2}{\\left\\langle{#3}\\middle\\vert{#4}\\middle\\vert{#5}\\right\\rangle }",
    "{\\IfBooleanTF{#1}{\\vphantom{#3#4#5}\\left\\langle\\smash{#3}\\middle\\vert\\smash{#4}\\middle\\vert\\smash{#5}\\right\\rangle }",
    "{\\vphantom{#4}\\left\\langle{#3}\\middle\\vert\\smash{#4}\\middle\\vert{#5}\\right\\rangle }}"
);

/// physics \vev: \expectationvalue{#1}{0}.
#[rustfmt::skip]
const VEV: &str =
    "\\vphantom{#1}\\left\\langle{0}\\middle\\vert\\smash{#1}\\middle\\vert{0}\\right\\rangle ";

const VB: &str = "\\IfBooleanTF{#1}{\\boldsymbol{#2}}{\\mathbf{#2}}";
const VA: &str = "\\IfBooleanTF{#1}{\\vec{\\boldsymbol{#2}}}{\\vec{\\mathbf{#2}}}";
const VU: &str = "\\IfBooleanTF{#1}{\\boldsymbol{\\hat{#2}}}{\\mathbf{\\hat{#2}}}";
const DIFFERENTIAL: &str = differential!("\\mathrm{d}");
const VARIATION: &str = differential!("\\delta");
const DERIVATIVE: &str = derivative!("\\mathrm{d}");
const FUNCTIONAL_DERIVATIVE: &str = derivative!("\\delta");
const QQ: &str = "\\quad\\text{#1}\\quad ";

#[rustfmt::skip]
pub const COMMANDS: &[Command] = &[
    // brackets and braces
    forms_of(&["quantity"], &[xparse_form(QUANTITY, QUANTITY_BODY), plain("m", "\\left\\{#1\\right\\}")]).editor(physics::PHYSICS_QUANTITY),
    forms_of(&["pqty"], &[xparse_form(SIZE_M, braces!("(", ")", "#3")), plain("m", "\\left(#1\\right)")]).editor(physics::PHYSICS_PQTY),
    forms_of(&["bqty"], &[xparse_form(SIZE_M, braces!("[", "]", "#3")), plain("m", "\\left[#1\\right]")]).editor(physics::PHYSICS_BQTY),
    forms_of(&["Bqty"], &[xparse_form(SIZE_M, braces!("\\lbrace", "\\rbrace", "#3")), plain("m", "\\left\\{#1\\right\\}")]),
    forms_of(&["vqty"], &[xparse_form(SIZE_M, braces!("\\lvert", "\\rvert", "#3")), plain("m", "\\left\\lvert #1\\right\\rvert")]).editor(physics::PHYSICS_VQTY),
    forms_of(
        &["absolutevalue"],
        &[
            xparse_form(SIZE_M, braces!("\\lvert", "\\rvert", "#3")),
            plain("m", "\\left\\lvert #1\\right\\rvert"),
        ],
    ),
    x(&["abs"], SIZE_M, braces!("\\lvert", "\\rvert", "#3")).editor(structure::SHORTCUT_ABS),
    x(&["norm"], SIZE_M, braces!("\\lVert", "\\rVert", "#3")).editor(matrix::SHORTCUT_NORM),
    forms_of(
        &["order"],
        &[
            // \fbraces after \mathcal{O}
            xparse_form(
                SIZE_M,
                concat!(
                    "\\IfBooleanTF{#1}{\\mathcal{O}\\mathopen{}\\mathclose{\\left(\\smash{#3}\\right)}\\vphantom{#3}}",
                    "{\\IfBooleanTF{#2}{\\mathcal{O}\\mathopen{}\\mathclose{#2l({#3}}#2r)}",
                    "{\\mathcal{O}\\mathopen{}\\mathclose{\\left({#3}\\right)}}}"
                ),
            ),
            plain("m", "\\mathcal{O}\\left(#1\\right)"),
        ],
    ).editor(physics::PHYSICS_ORDER),
    forms_of(&["evaluated"], &[xparse_form("s g d[|?!2 d(|?!2?!3", EVALUATED), plain("m", "\\left.#1\\right\\rvert")]),
    forms_of(&["eval"], &[xparse_form("s g d[|?!2 d(|?!2?!3", EVALUATED), plain("m", "\\left.#1\\right\\rvert")]).editor(physics::PHYSICS_EVAL),
    forms_of(
        &["commutator"],
        &[
            xparse_form(SIZE_M_M, braces!("[", "]", "#3,#4")),
            plain("m m", "\\left[#1,#2\\right]"),
        ],
    ),
    x(&["comm"], SIZE_M_M, braces!("[", "]", "#3,#4")).editor(physics::SHORTCUT_COMM),
    forms_of(
        &["anticommutator"],
        &[
            xparse_form(SIZE_M_M, braces!("\\lbrace", "\\rbrace", "#3,#4")),
            plain("m m", "\\left\\{#1,#2\\right\\}"),
        ],
    ),
    forms_of(
        &["acommutator"],
        &[
            xparse_form(SIZE_M_M, braces!("\\lbrace", "\\rbrace", "#3,#4")),
            plain("m m", "\\left\\{#1,#2\\right\\}"),
        ],
    ),
    x(&["acomm"], SIZE_M_M, braces!("\\lbrace", "\\rbrace", "#3,#4")).editor(physics::SHORTCUT_ACOMM),
    forms_of(
        &["poissonbracket"],
        &[
            xparse_form(SIZE_M_M, braces!("\\lbrace", "\\rbrace", "#3,#4")),
            plain("m m", "\\left\\{#1,#2\\right\\}"),
        ],
    ),
    x(&["pb"], SIZE_M_M, braces!("\\lbrace", "\\rbrace", "#3,#4")).editor(physics::SHORTCUT_PB),
    // matrices (\imat, \pmat, \xmat, \zmat in the content written out)
    x(&["matrixquantity"], MATRIX_QUANTITY, MATRIX_QUANTITY_BODY),
    x(&["mqty"], MATRIX_QUANTITY, MATRIX_QUANTITY_BODY),
    x(&["smallmatrixquantity"], MATRIX_QUANTITY, SMALL_MATRIX_QUANTITY_BODY),
    x(&["smqty"], MATRIX_QUANTITY, SMALL_MATRIX_QUANTITY_BODY),
    // the matrix's own \left..\right (an inner atom); the small ones in \pqty, \bqty, \vqty (a group)
    x(&["pmqty"], "m", "\\begin{pmatrix}#1\\end{pmatrix}").editor(physics::PHYSICS_PMQTY),
    x(&["Pmqty"], "m", "\\left\\lgroup{\\begin{matrix}#1\\end{matrix}}\\right\\rgroup"),
    x(&["bmqty"], "m", "\\begin{bmatrix}#1\\end{bmatrix}").editor(physics::PHYSICS_BMQTY),
    x(&["vmqty"], "m", "\\begin{vmatrix}#1\\end{vmatrix}").editor(physics::PHYSICS_VMQTY),
    x(&["matrixdeterminant"], "m", "\\begin{vmatrix}#1\\end{vmatrix}"),
    x(&["mdet"], "m", "\\begin{vmatrix}#1\\end{vmatrix}"),
    x(&["spmqty"], "m", "{\\left({\\begin{smallmatrix}#1\\end{smallmatrix}}\\right)}").editor(physics::PHYSICS_SPMQTY),
    x(&["sPmqty"], "m", "\\left\\lgroup{\\begin{smallmatrix}#1\\end{smallmatrix}}\\right\\rgroup"),
    x(&["sbmqty"], "m", "{\\left[{\\begin{smallmatrix}#1\\end{smallmatrix}}\\right]}").editor(physics::PHYSICS_SBMQTY),
    x(&["svmqty"], "m", "{\\left\\lvert{\\begin{smallmatrix}#1\\end{smallmatrix}}\\right\\rvert}"),
    x(&["smallmatrixdeterminant"], "m", "{\\left\\lvert{\\begin{smallmatrix}#1\\end{smallmatrix}}\\right\\rvert}"),
    x(&["smdet"], "m", "{\\left\\lvert{\\begin{smallmatrix}#1\\end{smallmatrix}}\\right\\rvert}"),
    // a text between quads
    x(&["qq"], "m", QQ),
    x(&["qqtext"], "m", QQ),
    // vectors
    forms_of(&["vectorbold"], &[xparse_form("s m", VB), plain("m", "\\mathbf{#1}")]),
    x(&["vb"], "s m", VB).editor(physics::SHORTCUT_VB),
    forms_of(&["vectorarrow"], &[xparse_form("s m", VA), plain("m", "\\vec{\\mathbf{#1}}")]),
    x(&["va"], "s m", VA).editor(physics::SHORTCUT_VA),
    forms_of(&["vectorunit"], &[xparse_form("s m", VU), plain("m", "\\mathbf{\\hat{#1}}")]),
    x(&["vu"], "s m", VU).editor(physics::SHORTCUT_VU),
    forms_of(&["gradient"], &[xparse_form("g o d()", GRADIENT), plain("", "\\boldsymbol{\\nabla}")]),
    forms_of(&["grad"], &[xparse_form("g o d()", GRADIENT), plain("", "\\boldsymbol{\\nabla}")]),
    forms_of(&["curl"], &[xparse_form("g o d()", CURL), plain("", "\\boldsymbol{\\nabla}\\boldsymbol{\\times}")]),
    forms_of(&["laplacian"], &[xparse_form("g o d()", LAPLACIAN), plain("", "\\nabla^{2}")]),
    // operators and functions
    forms_of(&["tr"], &[xparse_form("g o d()", op_braces!("\\operatorname{tr}")), plain("", "\\operatorname{tr}")]),
    forms_of(&["Tr"], &[xparse_form("g o d()", op_braces!("\\operatorname{Tr}")), plain("", "\\operatorname{Tr}")]),
    forms_of(&["Res"], &[xparse_form("g o d()", op_braces!("\\operatorname{Res}")), plain("", "\\operatorname{Res}")]),
    forms_of(&["principalvalue"], &[xparse_form("g", principal_value!("\\mathcal{P}")), plain("", "\\mathcal{P}")]).editor(physics::PHYSICS_PRINCIPALVALUE),
    forms_of(&["pv"], &[xparse_form("g", principal_value!("\\mathcal{P}")), plain("", "\\mathcal{P}")]),
    forms_of(&["PV"], &[xparse_form("g", principal_value!("\\mathrm{P.V.}")), plain("", "\\mathrm{P.V.}")]),
    x(&["arccsc"], "o d()", trig!("\\operatorname{arccsc}")),
    x(&["arcsec"], "o d()", trig!("\\operatorname{arcsec}")),
    forms_of(&["arccot"], &[xparse_form("o d()", trig!("\\operatorname{arccot}")), plain("", "\\operatorname{arccot}")]),
    forms_of(&["asin"], &[xparse_form("o d()", trig!("\\operatorname{asin}")), plain("", "\\operatorname{asin}")]),
    forms_of(&["acos"], &[xparse_form("o d()", trig!("\\operatorname{acos}")), plain("", "\\operatorname{acos}")]),
    forms_of(&["atan"], &[xparse_form("o d()", trig!("\\operatorname{atan}")), plain("", "\\operatorname{atan}")]),
    forms_of(&["acsc"], &[xparse_form("o d()", trig!("\\operatorname{acsc}")), plain("", "\\operatorname{acsc}")]),
    forms_of(&["asec"], &[xparse_form("o d()", trig!("\\operatorname{asec}")), plain("", "\\operatorname{asec}")]),
    forms_of(&["acot"], &[xparse_form("o d()", trig!("\\operatorname{acot}")), plain("", "\\operatorname{acot}")]),
    forms_of(&["csch"], &[xparse_form("o d()", trig!("\\operatorname{csch}")), plain("", "\\operatorname{csch}")]),
    forms_of(&["sech"], &[xparse_form("o d()", trig!("\\operatorname{sech}")), plain("", "\\operatorname{sech}")]),
    // LaTeX defines these: physics' form only with a power and an argument (\sin[2](x))
    forms_of(&["sin"], &[xparse_form(LATEX_TRIG, trig!("\\sin")), FUNCTION]).replaces(Package::Latex).editor(calculus::SIN),
    forms_of(&["cos"], &[xparse_form(LATEX_TRIG, trig!("\\cos")), FUNCTION]).replaces(Package::Latex).editor(calculus::COS),
    forms_of(&["tan"], &[xparse_form(LATEX_TRIG, trig!("\\tan")), FUNCTION]).replaces(Package::Latex).editor(calculus::TAN),
    forms_of(&["csc"], &[xparse_form(LATEX_TRIG, trig!("\\csc")), FUNCTION]).replaces(Package::Latex),
    forms_of(&["sec"], &[xparse_form(LATEX_TRIG, trig!("\\sec")), FUNCTION]).replaces(Package::Latex),
    forms_of(&["cot"], &[xparse_form(LATEX_TRIG, trig!("\\cot")), FUNCTION]).replaces(Package::Latex),
    forms_of(&["arcsin"], &[xparse_form(LATEX_TRIG, trig!("\\arcsin")), FUNCTION]).replaces(Package::Latex).editor(calculus::ARCSIN),
    forms_of(&["arccos"], &[xparse_form(LATEX_TRIG, trig!("\\arccos")), FUNCTION]).replaces(Package::Latex).editor(calculus::ARCCOS),
    forms_of(&["arctan"], &[xparse_form(LATEX_TRIG, trig!("\\arctan")), FUNCTION]).replaces(Package::Latex).editor(calculus::ARCTAN),
    forms_of(&["sinh"], &[xparse_form(LATEX_TRIG, trig!("\\sinh")), FUNCTION]).replaces(Package::Latex),
    forms_of(&["cosh"], &[xparse_form(LATEX_TRIG, trig!("\\cosh")), FUNCTION]).replaces(Package::Latex),
    forms_of(&["tanh"], &[xparse_form(LATEX_TRIG, trig!("\\tanh")), FUNCTION]).replaces(Package::Latex),
    forms_of(&["coth"], &[xparse_form(LATEX_TRIG, trig!("\\coth")), FUNCTION]).replaces(Package::Latex),
    forms_of(&["log"], &[xparse_form(LATEX_TRIG, trig!("\\log")), FUNCTION]).replaces(Package::Latex).editor(calculus::LOG),
    forms_of(&["ln"], &[xparse_form(LATEX_TRIG, trig!("\\ln")), FUNCTION]).replaces(Package::Latex).editor(calculus::LN),
    // derivatives
    forms_of(&["differential"], &[xparse_form("o g d()", DIFFERENTIAL), plain("", "\\mathrm{d}")]),
    x(&["dd"], "o g d()", DIFFERENTIAL).editor(calculus::SHORTCUT_DD),
    forms_of(&["variation"], &[xparse_form("o g d()", VARIATION), plain("", "\\delta")]).editor(physics::PHYSICS_VARIATION),
    forms_of(&["var"], &[xparse_form("o g d()", VARIATION), plain("", "\\delta")]),
    forms_of(
        &["derivative"],
        &[
            xparse_form("s o m g d()", DERIVATIVE),
            plain("m m", "\\frac{\\mathrm{d}#1}{\\mathrm{d}#2}"),
        ],
    ).editor(physics::PHYSICS_DERIVATIVE),
    x(&["dv"], "s o m g d()", DERIVATIVE).editor(calculus::SHORTCUT_DV),
    forms_of(
        &["partialderivative"],
        &[
            xparse_form("s o m g g d()", PARTIAL),
            plain("m m", "\\frac{\\partial #1}{\\partial #2}"),
        ],
    ).editor(physics::PHYSICS_PARTIALDERIVATIVE),
    forms_of(
        &["pderivative"],
        &[
            xparse_form("s o m g g d()", PARTIAL),
            plain("m m", "\\frac{\\partial #1}{\\partial #2}"),
        ],
    ),
    x(&["pdv"], "s o m g g d()", PARTIAL).editor(calculus::SHORTCUT_PDV),
    forms_of(
        &["functionalderivative"],
        &[
            xparse_form("s o m g d()", FUNCTIONAL_DERIVATIVE),
            plain("m m", "\\frac{\\delta #1}{\\delta #2}"),
        ],
    ).editor(physics::PHYSICS_FUNCTIONALDERIVATIVE),
    forms_of(
        &["fderivative"],
        &[
            xparse_form("s o m g d()", FUNCTIONAL_DERIVATIVE),
            plain("m m", "\\frac{\\delta #1}{\\delta #2}"),
        ],
    ),
    forms_of(
        &["fdv"],
        &[
            xparse_form("s o m g d()", FUNCTIONAL_DERIVATIVE),
            plain("m m", "\\frac{\\delta #1}{\\delta #2}"),
        ],
    ),
    // Dirac notation; the plain definitions are braket.sty's
    forms_of(
        &["bra"],
        &[
            xparse_form("s m t\\ket s?3 G{}?3", BRA),
            definition_form("m", "\\mathinner{\\langle{#1}|}", None, true, false),
        ],
    ).editor(physics::SHORTCUT_BRA),
    forms_of(&["ket"], &[xparse_form("s m", KET), definition_form("m", "\\mathinner{|{#1}\\rangle}", None, true, false)]).editor(physics::SHORTCUT_KET),
    forms_of(
        &["innerproduct"],
        &[
            xparse_form("s m g", INNER_PRODUCT),
            plain("m m", "\\left\\langle #1\\middle\\vert #2\\right\\rangle"),
        ],
    ),
    forms_of(
        &["ip"],
        &[
            xparse_form("s m g", INNER_PRODUCT),
            plain("m m", "\\left\\langle #1\\middle\\vert #2\\right\\rangle"),
        ],
    ),
    // braket.sty's one argument with its own bar, else physics' inner product
    forms_of(
        &["braket"],
        &[
            xparse_form("s:none m:bar g:none", "\\mathinner{\\langle{#2}\\rangle}"),
            xparse_form("s m g", INNER_PRODUCT),
            definition_form(
                "m g",
                "\\left\\langle #1\\middle\\vert #2\\right\\rangle",
                Some("\\mathinner{\\langle{#1}\\rangle}"),
                false,
                false,
            ),
        ],
    ).editor(physics::SHORTCUT_BRAKET),
    forms_of(
        &["outerproduct"],
        &[
            xparse_form("s m g", OUTER_PRODUCT),
            plain("m m", "\\left\\lvert #1\\right\\rangle\\!\\left\\langle #2\\right\\rvert"),
        ],
    ),
    forms_of(
        &["dyad"],
        &[
            xparse_form("s m g", OUTER_PRODUCT),
            plain("m m", "\\left\\lvert #1\\right\\rangle\\!\\left\\langle #2\\right\\rvert"),
        ],
    ),
    x(&["ketbra"], "s m g", OUTER_PRODUCT).editor(physics::SHORTCUT_KETBRA),
    forms_of(
        &["op"],
        &[
            xparse_form("s m g", OUTER_PRODUCT),
            plain("m m", "\\left\\lvert #1\\right\\rangle\\!\\left\\langle #2\\right\\rvert"),
        ],
    ),
    forms_of(
        &["expectationvalue"],
        &[
            xparse_form("s s m g", EXPECTATION_VALUE),
            plain("m m", "\\left\\langle #2\\middle\\vert #1\\middle\\vert #2\\right\\rangle"),
        ],
    ),
    x(&["expval"], "s s m g", EXPECTATION_VALUE).editor(physics::SHORTCUT_EXPVAL),
    forms_of(&["ev"], &[xparse_form("s s m g", EXPECTATION_VALUE), plain("m", "\\left\\langle #1\\right\\rangle")]),
    forms_of(
        &["vev"],
        &[
            xparse_form("m", VEV),
            plain("m", "\\left\\langle 0\\middle\\vert #1\\middle\\vert 0\\right\\rangle"),
        ],
    ).editor(physics::PHYSICS_VEV),
    forms_of(
        &["matrixelement"],
        &[
            xparse_form("s s m m m", MATRIX_ELEMENT),
            plain("m m m", "\\left\\langle #1\\middle\\vert #2\\middle\\vert #3\\right\\rangle"),
        ],
    ),
    forms_of(
        &["matrixel"],
        &[
            xparse_form("s s m m m", MATRIX_ELEMENT),
            plain("m m m", "\\left\\langle #1\\middle\\vert #2\\middle\\vert #3\\right\\rangle"),
        ],
    ),
    x(&["mel"], "s s m m m", MATRIX_ELEMENT).editor(physics::SHORTCUT_MEL),
    // defined in terms of other commands
    d(&["dotproduct"], "", "\\boldsymbol{\\cdot}").inline().editor(physics::PHYSICS_DOTPRODUCT),
    d(&["vdot"], "", "\\boldsymbol{\\cdot}").inline(),
    d(&["crossproduct"], "", "\\boldsymbol{\\times}").inline().editor(physics::PHYSICS_CROSSPRODUCT),
    d(&["cross"], "", "\\boldsymbol{\\times}").inline(),
    d(&["cp"], "", "\\boldsymbol{\\times}").inline(),
    d(&["vnabla"], "", "\\boldsymbol{\\nabla}").inline().editor(physics::PHYSICS_VNABLA),
    d(&["divergence"], "", "\\boldsymbol{\\nabla}\\boldsymbol{\\cdot}").inline(),
    d(&["trace"], "", "\\operatorname{tr}").inline(),
    d(&["Trace"], "", "\\operatorname{Tr}").inline().editor(physics::PHYSICS_TRACE),
    d(&["rank"], "", "\\operatorname{rank}").inline(),
    d(&["erf"], "", "\\operatorname{erf}").inline().editor(physics::PHYSICS_ERF),
    d(&["Residue"], "", "\\operatorname{Res}").inline().editor(physics::PHYSICS_RESIDUE),
    d(&["imaginary"], "", "\\Im").inline(),
    d(&["arccosecant"], "", "\\operatorname{arccsc}").inline(),
    d(&["arcsecant"], "", "\\operatorname{arcsec}").inline(),
    d(&["arccotangent"], "", "\\operatorname{arccot}").inline(),
    d(&["asine"], "", "\\operatorname{asin}").inline(),
    d(&["acosine"], "", "\\operatorname{acos}").inline(),
    d(&["atangent"], "", "\\operatorname{atan}").inline(),
    d(&["acosecant"], "", "\\operatorname{acsc}").inline(),
    d(&["asecant"], "", "\\operatorname{asec}").inline(),
    d(&["acotangent"], "", "\\operatorname{acot}").inline(),
    d(&["hypcosecant"], "", "\\operatorname{csch}").inline(),
    d(&["hypsecant"], "", "\\operatorname{sech}").inline(),
    d(&["qcomma"], "", ",\\quad").inline(),
    d(&["qc"], "", ",\\quad").inline(),
    d(&["qif"], "", "\\quad\\text{if}\\quad").inline(),
    d(&["qthen"], "", "\\quad\\text{then}\\quad").inline(),
    d(&["qelse"], "", "\\quad\\text{else}\\quad").inline(),
    d(&["qotherwise"], "", "\\quad\\text{otherwise}\\quad").inline(),
    d(&["qunless"], "", "\\quad\\text{unless}\\quad").inline(),
    d(&["qgiven"], "", "\\quad\\text{given}\\quad").inline(),
    d(&["qusing"], "", "\\quad\\text{using}\\quad").inline(),
    d(&["qassume"], "", "\\quad\\text{assume}\\quad").inline(),
    d(&["qsince"], "", "\\quad\\text{since}\\quad").inline(),
    d(&["qlet"], "", "\\quad\\text{let}\\quad").inline(),
    d(&["qfor"], "", "\\quad\\text{for}\\quad").inline(),
    d(&["qall"], "", "\\quad\\text{all}\\quad").inline(),
    d(&["qeven"], "", "\\quad\\text{even}\\quad").inline(),
    d(&["qodd"], "", "\\quad\\text{odd}\\quad").inline(),
    d(&["qinteger"], "", "\\quad\\text{integer}\\quad").inline(),
    d(&["qand"], "", "\\quad\\text{and}\\quad").inline(),
    d(&["qor"], "", "\\quad\\text{or}\\quad").inline(),
    d(&["qas"], "", "\\quad\\text{as}\\quad").inline(),
    d(&["qin"], "", "\\quad\\text{in}\\quad").inline(),
    d(&["qcc"], "", "\\quad\\text{c.c.}\\quad").inline(),
    d(&["flatfrac"], "m m", "\\left.#1\\middle/#2\\right.").inline().editor(physics::PHYSICS_FLATFRAC),
];

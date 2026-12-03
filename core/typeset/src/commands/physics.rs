//! physics.sty (1.3): its commands as the package reads them (parse/kinds/kernel_packages_physics.rs), and the
//! plain definitions they have where the package's reading does not apply (text mode, another form).

use super::kinds::{
    Reading::{self, *},
    FUNCTION_NAME,
};
use super::{defined, definition_form, form, forms, Command, Form, Package, What};

const fn read(names: &'static [&'static str], args: &'static str, r: Reading) -> Command {
    super::read(Package::Physics, names, args, r)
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

const fn braces(open: &'static str, close: &'static str) -> Reading {
    Braces {
        open,
        close,
        function: None,
    }
}

const fn matrix(environment: &'static str, open: &'static str, close: &'static str) -> Reading {
    Matrix {
        environment,
        open,
        close,
        braces: false,
    }
}

/// A small matrix in physics' `\pqty`, `\bqty` or `\vqty` (a group).
const fn braced(open: &'static str, close: &'static str) -> Reading {
    Matrix {
        environment: "smallmatrix",
        open,
        close,
        braces: true,
    }
}

const fn style(plain: &'static str, starred: &'static str) -> Reading {
    Style {
        plain,
        starred: Some(starred),
        bbm: false,
    }
}

const fn trig(op: &'static str) -> Reading {
    Trig {
        op,
        latex_defines: false,
    }
}

const fn latex_trig(op: &'static str) -> Form {
    form(
        "o d()",
        Trig {
            op,
            latex_defines: true,
        },
    )
}

/// LaTeX's operator name, where the package's form does not apply.
const FUNCTION: Form = Form {
    args: "",
    what: What::Structure(FUNCTION_NAME),
};

/// physics' `l`: a star (no resizing) or a size.
const SIZE_M: &str = "s t\\big t\\Big t\\bigg t\\Bigg m";
const SIZE_M_M: &str = "s t\\big t\\Big t\\bigg t\\Bigg m m";
const QUANTITY: &str = "t\\big t\\Big t\\bigg t\\Bigg g o d() d||";
const VNABLA: &str = "\\boldsymbol{\\nabla}";
const CURL: &str = "\\boldsymbol{\\nabla}\\boldsymbol{\\times}";

#[rustfmt::skip]
pub const COMMANDS: &[Command] = &[
    // brackets and braces
    forms_of(&["quantity"], &[form(QUANTITY, Quantity), plain("m", "\\left\\{#1\\right\\}")]),
    forms_of(&["pqty"], &[form(SIZE_M, braces("(", ")")), plain("m", "\\left(#1\\right)")]),
    forms_of(&["bqty"], &[form(SIZE_M, braces("[", "]")), plain("m", "\\left[#1\\right]")]),
    forms_of(&["Bqty"], &[form(SIZE_M, braces("\\lbrace", "\\rbrace")), plain("m", "\\left\\{#1\\right\\}")]),
    forms_of(&["vqty"], &[form(SIZE_M, braces("\\lvert", "\\rvert")), plain("m", "\\left\\lvert #1\\right\\rvert")]),
    forms_of(
        &["absolutevalue"],
        &[
            form(SIZE_M, braces("\\lvert", "\\rvert")),
            plain("m", "\\left\\lvert #1\\right\\rvert"),
        ],
    ),
    read(&["abs"], SIZE_M, braces("\\lvert", "\\rvert")),
    read(&["norm"], SIZE_M, braces("\\lVert", "\\rVert")),
    forms_of(
        &["order"],
        &[
            form(SIZE_M, Braces { open: "(", close: ")", function: Some("\\mathcal{O}") }),
            plain("m", "\\mathcal{O}\\left(#1\\right)"),
        ],
    ),
    forms_of(&["evaluated"], &[form("s g d[| d(|", Evaluated), plain("m", "\\left.#1\\right\\rvert")]),
    forms_of(&["eval"], &[form("s g d[| d(|", Evaluated), plain("m", "\\left.#1\\right\\rvert")]),
    forms_of(
        &["commutator"],
        &[
            form(SIZE_M_M, Bracket { open: "[", close: "]" }),
            plain("m m", "\\left[#1,#2\\right]"),
        ],
    ),
    read(&["comm"], SIZE_M_M, Bracket { open: "[", close: "]" }),
    forms_of(
        &["anticommutator"],
        &[
            form(SIZE_M_M, Bracket { open: "\\lbrace", close: "\\rbrace" }),
            plain("m m", "\\left\\{#1,#2\\right\\}"),
        ],
    ),
    forms_of(
        &["acommutator"],
        &[
            form(SIZE_M_M, Bracket { open: "\\lbrace", close: "\\rbrace" }),
            plain("m m", "\\left\\{#1,#2\\right\\}"),
        ],
    ),
    read(&["acomm"], SIZE_M_M, Bracket { open: "\\lbrace", close: "\\rbrace" }),
    forms_of(
        &["poissonbracket"],
        &[
            form(SIZE_M_M, Bracket { open: "\\lbrace", close: "\\rbrace" }),
            plain("m m", "\\left\\{#1,#2\\right\\}"),
        ],
    ),
    read(&["pb"], SIZE_M_M, Bracket { open: "\\lbrace", close: "\\rbrace" }),
    // matrices (\imat, \pmat, \xmat, \zmat in the content written out)
    read(&["matrixquantity"], "s g o d() d||", MatrixQuantity { small: false }),
    read(&["mqty"], "s g o d() d||", MatrixQuantity { small: false }),
    read(&["smallmatrixquantity"], "s g o d() d||", MatrixQuantity { small: true }),
    read(&["smqty"], "s g o d() d||", MatrixQuantity { small: true }),
    read(&["pmqty"], "m:matrix(pmatrix)", matrix("pmatrix", "", "")),
    read(&["Pmqty"], "m:matrix(matrix)", matrix("matrix", "\\lgroup", "\\rgroup")),
    read(&["bmqty"], "m:matrix(bmatrix)", matrix("bmatrix", "", "")),
    read(&["vmqty"], "m:matrix(vmatrix)", matrix("vmatrix", "", "")),
    read(&["matrixdeterminant"], "m:matrix(vmatrix)", matrix("vmatrix", "", "")),
    read(&["mdet"], "m:matrix(vmatrix)", matrix("vmatrix", "", "")),
    read(&["spmqty"], "m:matrix(smallmatrix)", braced("(", ")")),
    read(&["sPmqty"], "m:matrix(smallmatrix)", matrix("smallmatrix", "\\lgroup", "\\rgroup")),
    read(&["sbmqty"], "m:matrix(smallmatrix)", braced("[", "]")),
    read(&["svmqty"], "m:matrix(smallmatrix)", braced("\\lvert", "\\rvert")),
    read(&["smallmatrixdeterminant"], "m:matrix(smallmatrix)", braced("\\lvert", "\\rvert")),
    read(&["smdet"], "m:matrix(smallmatrix)", braced("\\lvert", "\\rvert")),
    // a text between quads
    read(&["qq"], "m:text", QuadText),
    read(&["qqtext"], "m:text", QuadText),
    // vectors
    forms_of(&["vectorbold"], &[form("s m", style("\\mathbf{#}", "\\boldsymbol{#}")), plain("m", "\\mathbf{#1}")]),
    read(&["vb"], "s m", style("\\mathbf{#}", "\\boldsymbol{#}")),
    forms_of(
        &["vectorarrow"],
        &[
            form("s m", style("\\vec{\\mathbf{#}}", "\\vec{\\boldsymbol{#}}")),
            plain("m", "\\vec{\\mathbf{#1}}"),
        ],
    ),
    read(&["va"], "s m", style("\\vec{\\mathbf{#}}", "\\vec{\\boldsymbol{#}}")),
    forms_of(
        &["vectorunit"],
        &[
            form("s m", style("\\mathbf{\\hat{#}}", "\\boldsymbol{\\hat{#}}")),
            plain("m", "\\mathbf{\\hat{#1}}"),
        ],
    ),
    read(&["vu"], "s m", style("\\mathbf{\\hat{#}}", "\\boldsymbol{\\hat{#}}")),
    forms_of(
        &["gradient"],
        &[
            form("g o d()", VectorOperator { op: VNABLA, fbraced: true }),
            plain("", "\\boldsymbol{\\nabla}"),
        ],
    ),
    forms_of(
        &["grad"],
        &[
            form("g o d()", VectorOperator { op: VNABLA, fbraced: true }),
            plain("", "\\boldsymbol{\\nabla}"),
        ],
    ),
    forms_of(
        &["curl"],
        &[
            form("g o d()", VectorOperator { op: CURL, fbraced: false }),
            plain("", "\\boldsymbol{\\nabla}\\boldsymbol{\\times}"),
        ],
    ),
    forms_of(
        &["laplacian"],
        &[
            form("g o d()", VectorOperator { op: "\\nabla^2", fbraced: true }),
            plain("", "\\nabla^{2}"),
        ],
    ),
    // operators and functions
    forms_of(&["tr"], &[form("g o d()", OpBraces { op: "\\operatorname{tr}" }), plain("", "\\operatorname{tr}")]),
    forms_of(&["Tr"], &[form("g o d()", OpBraces { op: "\\operatorname{Tr}" }), plain("", "\\operatorname{Tr}")]),
    forms_of(&["Res"], &[form("g o d()", OpBraces { op: "\\operatorname{Res}" }), plain("", "\\operatorname{Res}")]),
    forms_of(&["principalvalue"], &[form("g", PrincipalValue { sign: "\\mathcal{P}" }), plain("", "\\mathcal{P}")]),
    forms_of(&["pv"], &[form("g", PrincipalValue { sign: "\\mathcal{P}" }), plain("", "\\mathcal{P}")]),
    forms_of(&["PV"], &[form("g", PrincipalValue { sign: "\\mathrm{P.V.}" }), plain("", "\\mathrm{P.V.}")]),
    read(&["arccsc"], "o d()", trig("\\operatorname{arccsc}")),
    read(&["arcsec"], "o d()", trig("\\operatorname{arcsec}")),
    forms_of(&["arccot"], &[form("o d()", trig("\\operatorname{arccot}")), plain("", "\\operatorname{arccot}")]),
    forms_of(&["asin"], &[form("o d()", trig("\\operatorname{asin}")), plain("", "\\operatorname{asin}")]),
    forms_of(&["acos"], &[form("o d()", trig("\\operatorname{acos}")), plain("", "\\operatorname{acos}")]),
    forms_of(&["atan"], &[form("o d()", trig("\\operatorname{atan}")), plain("", "\\operatorname{atan}")]),
    forms_of(&["acsc"], &[form("o d()", trig("\\operatorname{acsc}")), plain("", "\\operatorname{acsc}")]),
    forms_of(&["asec"], &[form("o d()", trig("\\operatorname{asec}")), plain("", "\\operatorname{asec}")]),
    forms_of(&["acot"], &[form("o d()", trig("\\operatorname{acot}")), plain("", "\\operatorname{acot}")]),
    forms_of(&["csch"], &[form("o d()", trig("\\operatorname{csch}")), plain("", "\\operatorname{csch}")]),
    forms_of(&["sech"], &[form("o d()", trig("\\operatorname{sech}")), plain("", "\\operatorname{sech}")]),
    // LaTeX defines these: physics reads only the form with a power and an argument (\sin[2](x))
    forms_of(&["sin"], &[latex_trig("\\sin"), FUNCTION]).replaces(Package::Latex),
    forms_of(&["cos"], &[latex_trig("\\cos"), FUNCTION]).replaces(Package::Latex),
    forms_of(&["tan"], &[latex_trig("\\tan"), FUNCTION]).replaces(Package::Latex),
    forms_of(&["csc"], &[latex_trig("\\csc"), FUNCTION]).replaces(Package::Latex),
    forms_of(&["sec"], &[latex_trig("\\sec"), FUNCTION]).replaces(Package::Latex),
    forms_of(&["cot"], &[latex_trig("\\cot"), FUNCTION]).replaces(Package::Latex),
    forms_of(&["arcsin"], &[latex_trig("\\arcsin"), FUNCTION]).replaces(Package::Latex),
    forms_of(&["arccos"], &[latex_trig("\\arccos"), FUNCTION]).replaces(Package::Latex),
    forms_of(&["arctan"], &[latex_trig("\\arctan"), FUNCTION]).replaces(Package::Latex),
    forms_of(&["sinh"], &[latex_trig("\\sinh"), FUNCTION]).replaces(Package::Latex),
    forms_of(&["cosh"], &[latex_trig("\\cosh"), FUNCTION]).replaces(Package::Latex),
    forms_of(&["tanh"], &[latex_trig("\\tanh"), FUNCTION]).replaces(Package::Latex),
    forms_of(&["coth"], &[latex_trig("\\coth"), FUNCTION]).replaces(Package::Latex),
    forms_of(&["log"], &[latex_trig("\\log"), FUNCTION]).replaces(Package::Latex),
    forms_of(&["ln"], &[latex_trig("\\ln"), FUNCTION]).replaces(Package::Latex),
    // derivatives
    forms_of(&["differential"], &[form("o g d()", Differential { d: "\\mathrm{d}" }), plain("", "\\mathrm{d}")]),
    read(&["dd"], "o g d()", Differential { d: "\\mathrm{d}" }),
    forms_of(&["variation"], &[form("o g d()", Differential { d: "\\delta" }), plain("", "\\delta")]),
    forms_of(&["var"], &[form("o g d()", Differential { d: "\\delta" }), plain("", "\\delta")]),
    forms_of(
        &["derivative"],
        &[
            form("s o m g d()", Derivative { d: "\\mathrm{d}" }),
            plain("m m", "\\frac{\\mathrm{d}#1}{\\mathrm{d}#2}"),
        ],
    ),
    read(&["dv"], "s o m g d()", Derivative { d: "\\mathrm{d}" }),
    forms_of(
        &["partialderivative"],
        &[
            form("s o m g g d()", PartialDerivative),
            plain("m m", "\\frac{\\partial #1}{\\partial #2}"),
        ],
    ),
    forms_of(
        &["pderivative"],
        &[
            form("s o m g g d()", PartialDerivative),
            plain("m m", "\\frac{\\partial #1}{\\partial #2}"),
        ],
    ),
    read(&["pdv"], "s o m g g d()", PartialDerivative),
    forms_of(
        &["functionalderivative"],
        &[
            form("s o m g d()", Derivative { d: "\\delta" }),
            plain("m m", "\\frac{\\delta #1}{\\delta #2}"),
        ],
    ),
    forms_of(
        &["fderivative"],
        &[
            form("s o m g d()", Derivative { d: "\\delta" }),
            plain("m m", "\\frac{\\delta #1}{\\delta #2}"),
        ],
    ),
    forms_of(
        &["fdv"],
        &[
            form("s o m g d()", Derivative { d: "\\delta" }),
            plain("m m", "\\frac{\\delta #1}{\\delta #2}"),
        ],
    ),
    // Dirac notation; the plain definitions are braket.sty's
    forms_of(
        &["bra"],
        &[
            form("s m t\\ket s g", Bra),
            definition_form("m", "\\mathinner{\\langle{#1}|}", None, true, false),
        ],
    ),
    forms_of(&["ket"], &[form("s m", Ket), definition_form("m", "\\mathinner{|{#1}\\rangle}", None, true, false)]),
    forms_of(
        &["innerproduct"],
        &[
            form("s m g", InnerProduct),
            plain("m m", "\\left\\langle #1\\middle\\vert #2\\right\\rangle"),
        ],
    ),
    forms_of(
        &["ip"],
        &[
            form("s m g", InnerProduct),
            plain("m m", "\\left\\langle #1\\middle\\vert #2\\right\\rangle"),
        ],
    ),
    // braket.sty's one argument with its own bar, else physics' inner product
    forms_of(
        &["braket"],
        &[
            form("m", BraketBar),
            form("s m g", InnerProduct),
            definition_form(
                "m g",
                "\\left\\langle #1\\middle\\vert #2\\right\\rangle",
                Some("\\mathinner{\\langle{#1}\\rangle}"),
                false,
                false,
            ),
        ],
    ),
    forms_of(
        &["outerproduct"],
        &[
            form("s m g", OuterProduct),
            plain("m m", "\\left\\lvert #1\\right\\rangle\\!\\left\\langle #2\\right\\rvert"),
        ],
    ),
    forms_of(
        &["dyad"],
        &[
            form("s m g", OuterProduct),
            plain("m m", "\\left\\lvert #1\\right\\rangle\\!\\left\\langle #2\\right\\rvert"),
        ],
    ),
    read(&["ketbra"], "s m g", OuterProduct),
    forms_of(
        &["op"],
        &[
            form("s m g", OuterProduct),
            plain("m m", "\\left\\lvert #1\\right\\rangle\\!\\left\\langle #2\\right\\rvert"),
        ],
    ),
    forms_of(
        &["expectationvalue"],
        &[
            form("s s m g", ExpectationValue),
            plain("m m", "\\left\\langle #2\\middle\\vert #1\\middle\\vert #2\\right\\rangle"),
        ],
    ),
    read(&["expval"], "s s m g", ExpectationValue),
    forms_of(&["ev"], &[form("s s m g", ExpectationValue), plain("m", "\\left\\langle #1\\right\\rangle")]),
    forms_of(
        &["vev"],
        &[
            form("m", VacuumExpectationValue),
            plain("m", "\\left\\langle 0\\middle\\vert #1\\middle\\vert 0\\right\\rangle"),
        ],
    ),
    forms_of(
        &["matrixelement"],
        &[
            form("s s m m m", MatrixElement),
            plain("m m m", "\\left\\langle #1\\middle\\vert #2\\middle\\vert #3\\right\\rangle"),
        ],
    ),
    forms_of(
        &["matrixel"],
        &[
            form("s s m m m", MatrixElement),
            plain("m m m", "\\left\\langle #1\\middle\\vert #2\\middle\\vert #3\\right\\rangle"),
        ],
    ),
    read(&["mel"], "s s m m m", MatrixElement),
    // defined in terms of other commands
    d(&["dotproduct"], "", "\\boldsymbol{\\cdot}").inline(),
    d(&["vdot"], "", "\\boldsymbol{\\cdot}").inline(),
    d(&["crossproduct"], "", "\\boldsymbol{\\times}").inline(),
    d(&["cross"], "", "\\boldsymbol{\\times}").inline(),
    d(&["cp"], "", "\\boldsymbol{\\times}").inline(),
    d(&["vnabla"], "", "\\boldsymbol{\\nabla}").inline(),
    d(&["divergence"], "", "\\boldsymbol{\\nabla}\\boldsymbol{\\cdot}").inline(),
    d(&["trace"], "", "\\operatorname{tr}").inline(),
    d(&["Trace"], "", "\\operatorname{Tr}").inline(),
    d(&["rank"], "", "\\operatorname{rank}").inline(),
    d(&["erf"], "", "\\operatorname{erf}").inline(),
    d(&["Residue"], "", "\\operatorname{Res}").inline(),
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
    d(&["flatfrac"], "m m", "\\left.#1\\middle/#2\\right.").inline(),
];

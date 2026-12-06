//! TexType's own commands, and MathLive's that TexType keeps.

use super::catalogue::physics;
use super::kinds::{
    Fraction::Partial,
    Structure::{self, *},
};
use super::Mode::{self, Both};
use super::{structure, Command, Package};

const fn f(names: &'static [&'static str], args: &'static str, s: Structure) -> Command {
    structure(Package::Own, names, args, s)
}

const fn d(names: &'static [&'static str], args: &'static str, body: &'static str) -> Command {
    super::defined(Package::Own, names, args, body)
}

pub const COMMANDS: &[Command] = &[
    f(&["pdiff"], "m m", Fraction(Partial)),
    f(
        &["mathtip"],
        "m m:math",
        Tooltip {
            content: Mode::Math,
        },
    )
    .mode(Both),
    f(
        &["texttip"],
        "m m:text",
        Tooltip {
            content: Mode::Text,
        },
    )
    .mode(Both),
    f(&["error"], "m:math", Wrapped { math: false }).mode(Both),
    // a macro's argument inside its expansion, kept as a slot (the parser writes it when it expands a macro);
    // written as its body
    f(&["kernelmacroarg"], "m:string m", Slot).mode(Both),
    // internal to \ce (mhchem writes them; a chem atom keeps its own source): mhchem.sty v4's arrows, the
    // prescripts' \llap in the current style and \mhchem@minispace
    f(&["vtxcearrow"], "m:string m:math m:math", ChemArrow),
    f(&["vtxcellap"], "m:math", ChemLap),
    f(&["vtxceminispace"], "", ChemSpace),
    d(&["varE"], "", "\\mathcal{E}")
        .inline()
        .editor(physics::PHYSICS_VARE),
    d(&["ordersymbol"], "", "\\mathcal{O}")
        .inline()
        .editor(physics::PHYSICS_ORDERSYMBOL),
    d(&["divisionsymbol"], "", "\\div").inline(),
    d(&["rd"], "", "\\mathrm{d}").expand().capture(),
    d(&["rD"], "", "\\mathrm{D}").expand().capture(),
    d(&["odif"], "", "\\mathrm{d}").expand().capture(),
    d(&["doubleStruckCapitalN"], "", "\\mathbb{N}")
        .expand()
        .capture(),
    d(&["doubleStruckCapitalR"], "", "\\mathbb{R}")
        .expand()
        .capture(),
    d(&["doubleStruckCapitalQ"], "", "\\mathbb{Q}")
        .expand()
        .capture(),
    d(&["doubleStruckCapitalZ"], "", "\\mathbb{Z}")
        .expand()
        .capture(),
    d(&["doubleStruckCapitalP"], "", "\\mathbb{P}")
        .expand()
        .capture(),
    d(&["scriptCapitalE"], "", "\\mathscr{E}")
        .expand()
        .capture(),
    d(&["scriptCapitalH"], "", "\\mathscr{H}")
        .expand()
        .capture(),
    d(&["scriptCapitalL"], "", "\\mathscr{L}")
        .expand()
        .capture(),
    d(&["gothicCapitalC"], "", "\\mathfrak{C}")
        .expand()
        .capture(),
    d(&["gothicCapitalH"], "", "\\mathfrak{H}")
        .expand()
        .capture(),
    d(&["gothicCapitalI"], "", "\\mathfrak{I}")
        .expand()
        .capture(),
    d(&["gothicCapitalR"], "", "\\mathfrak{R}")
        .expand()
        .capture(),
    d(&["imaginaryI"], "", "\\mathrm{i}").expand().capture(),
    d(&["imaginaryJ"], "", "\\mathrm{j}").expand().capture(),
    d(&["exponentialE"], "", "\\mathrm{e}").expand().capture(),
    d(&["differentialD"], "", "\\mathrm{d}").expand().capture(),
    d(&["capitalDifferentialD"], "", "\\mathrm{D}")
        .expand()
        .capture(),
    // read by the parser
    f(&["placeholder"], "o:string o:math o:string m", Placeholder).mode(Both),
];

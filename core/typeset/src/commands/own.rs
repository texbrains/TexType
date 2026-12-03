//! TexType's own commands, and MathLive's that TexType keeps.

use super::kinds::{
    Fraction::Partial,
    Space::Named,
    Structure::{self, *},
};
use super::Mode::{self, Both};
use super::{structure, Command, Package};

const fn f(names: &'static [&'static str], args: &'static str, s: Structure) -> Command {
    structure(Package::Own, names, args, s)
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
    f(&["vtxceminispace"], "", Space(Named)),
];

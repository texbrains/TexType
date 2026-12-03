//! tensor.sty: indices and tensors.

use super::kinds::Structure::{self, *};
use super::{structure, Command, Package};

const fn f(names: &'static [&'static str], args: &'static str, s: Structure) -> Command {
    structure(Package::Tensor, names, args, s)
}

pub const COMMANDS: &[Command] = &[
    // \indices{^a_b} (scripts of the atom before it), \tensor[^a_b]{T}{^c_d}
    f(&["indices"], "", Indices { star: false }),
    f(&["indices*"], "", Indices { star: true }),
    f(&["tensor"], "", Tensor { star: false }),
    f(&["tensor*"], "", Tensor { star: true }),
];

//! mhchem: chemical formulas (crate::mhchem).

use super::kinds::Structure::{self, *};
use super::Mode::Both;
use super::{structure, Command, Package};

const fn f(names: &'static [&'static str], args: &'static str, s: Structure) -> Command {
    structure(Package::Mhchem, names, args, s)
}

pub const COMMANDS: &[Command] = &[
    f(&["ce"], "m:balanced-string", Chemistry { units: false }).mode(Both),
    f(&["pu"], "m:balanced-string", Chemistry { units: true }).mode(Both),
];

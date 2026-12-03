//! mhchem: chemical formulas (crate::mhchem).

use super::kinds::Structure::{self, *};
use super::Mode::Both;
use super::{structure, Command, Package};

const fn f(names: &'static [&'static str], args: &'static str, s: Structure) -> Command {
    structure(Package::Mhchem, names, args, s)
}

const fn d(names: &'static [&'static str], args: &'static str, body: &'static str) -> Command {
    super::defined(Package::Mhchem, names, args, body)
}

pub const COMMANDS: &[Command] = &[
    f(&["ce"], "m:balanced-string", Chemistry { units: false }).mode(Both),
    f(&["pu"], "m:balanced-string", Chemistry { units: true }).mode(Both),
    // the dashes of mhchem's triple bond
    d(&["tripledash"], "", "\\vphantom{-}\\raise{4mu}{\\mkern1.5mu\\rule{2mu}{1.5mu}\\mkern{2.25mu}\\rule{2mu}{1.5mu}\\mkern{2.25mu}\\rule{2mu}{1.5mu}\\mkern{2mu}}").expand().capture(),
];

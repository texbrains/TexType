//! siunitx: what is not read by the package reader yet (parse/kinds/kernel_siunitx.rs).

use super::kinds::Structure::{self, *};
use super::{structure, Command, Package};

const fn f(names: &'static [&'static str], args: &'static str, s: Structure) -> Command {
    structure(Package::Siunitx, names, args, s)
}

pub const COMMANDS: &[Command] = &[
    // the package reader takes \ang first; this is its plain form
    f(&["ang"], "m:math", Wrapped { math: false }),
];

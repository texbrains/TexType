//! mathrsfs: the script alphabet.

use super::kinds::{style, Structure};
use super::Mode::Both;
use super::{structure, Command, Package};

const fn f(names: &'static [&'static str], args: &'static str, s: Structure) -> Command {
    structure(Package::Mathrsfs, names, args, s)
}

pub const COMMANDS: &[Command] = &[f(
    &["mathscr"],
    "m:math*",
    style(None, &[("variant", "script"), ("variantStyle", "up")]),
)
.mode(Both)];

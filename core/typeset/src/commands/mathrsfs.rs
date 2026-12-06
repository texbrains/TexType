//! mathrsfs: the script alphabet.

use super::catalogue::matrix;
use super::kinds::{alphabet, Family, Structure};
use super::Mode::Both;
use super::{structure, Command, Package};

const fn f(names: &'static [&'static str], args: &'static str, s: Structure) -> Command {
    structure(Package::Mathrsfs, names, args, s)
}

pub const COMMANDS: &[Command] = &[f(
    &["mathscr"],
    "m:math*",
    alphabet(
        None,
        &[("variant", "script"), ("variantStyle", "up")],
        Family::Scr,
        &["script", "script-uo"],
    ),
)
.mode(Both)
.editor(matrix::MATH_SCRIPT)];

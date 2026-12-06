//! bm: bold symbols.

use super::catalogue::matrix;
use super::kinds::Structure::{self, *};
use super::Mode::Both;
use super::{structure, Command, Package};

const fn f(names: &'static [&'static str], args: &'static str, s: Structure) -> Command {
    structure(Package::Bm, names, args, s)
}

pub const COMMANDS: &[Command] = &[f(&["bm"], "m:math*", Bold { written: true })
    .mode(Both)
    .editor(matrix::BM_BOLD_SYMBOL)];

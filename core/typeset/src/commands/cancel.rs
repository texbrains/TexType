//! cancel.sty: strikes through a formula.

use super::kinds::Structure::{self, *};
use super::Mode::Both;
use super::{structure, Command, Package};

const fn f(names: &'static [&'static str], args: &'static str, s: Structure) -> Command {
    structure(Package::Cancel, names, args, s)
}

pub const COMMANDS: &[Command] = &[
    f(
        &["cancel"],
        "m",
        Cancel {
            notations: &["updiagonalstrike"],
        },
    )
    .mode(Both),
    f(
        &["bcancel"],
        "m",
        Cancel {
            notations: &["downdiagonalstrike"],
        },
    )
    .mode(Both),
    f(
        &["xcancel"],
        "m",
        Cancel {
            notations: &["updiagonalstrike", "downdiagonalstrike"],
        },
    )
    .mode(Both),
    f(&["cancelto"], "m m", CancelTo),
];

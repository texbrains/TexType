//! esint: integrals.

use super::kinds::{integral, Structure};
use super::{structure, Command, Package};

const fn f(names: &'static [&'static str], args: &'static str, s: Structure) -> Command {
    structure(Package::Esint, names, args, s)
}

pub const COMMANDS: &[Command] = &[
    f(&["oiint"], "", integral('\u{222f}', false)),
    f(&["varointclockwise"], "", integral('\u{2232}', false)),
    f(&["varointctrclockwise"], "", integral('\u{2233}', false)),
    f(&["ointctrclockwise"], "", integral('\u{2233}', false)),
    f(&["fint"], "", integral('\u{2a0f}', false)),
];

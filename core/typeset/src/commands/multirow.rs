//! multirow: a cell over several rows, read by the parser (its content is text).

use super::kinds::{Cell::Multirow, Structure::Cell};
use super::{structure, Command, Package};

pub const COMMANDS: &[Command] = &[structure(
    Package::Multirow,
    &["multirow"],
    "o m o m o",
    Cell(Multirow),
)];

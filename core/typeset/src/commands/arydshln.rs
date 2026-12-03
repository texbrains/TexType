//! arydshln: dashed rules of a table row, read by the parser.

use super::kinds::{
    Structure::TableRule,
    TableRule::{Columns, Full},
};
use super::{structure, Command, Package};

pub const COMMANDS: &[Command] = &[
    structure(
        Package::Arydshln,
        &["hdashline"],
        "o",
        TableRule(Full { dashed: true }),
    ),
    structure(
        Package::Arydshln,
        &["cdashline"],
        "m o",
        TableRule(Columns { dashed: true }),
    ),
];

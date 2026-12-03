//! arydshln: dashed rules of a table row, read by the parser.

use super::kinds::Structure::TableRule;
use super::{structure, Command, Package};

pub const COMMANDS: &[Command] = &[
    structure(Package::Arydshln, &["hdashline"], "o", TableRule),
    structure(Package::Arydshln, &["cdashline"], "m o", TableRule),
];

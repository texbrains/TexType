//! booktabs: the rules of a table row, read by the parser (`\cmidrule(lr){1-2}`).

use super::kinds::Structure::{self, TableRule};
use super::{structure, Command, Package};

const fn f(names: &'static [&'static str], args: &'static str, s: Structure) -> Command {
    structure(Package::Booktabs, names, args, s)
}

pub const COMMANDS: &[Command] = &[
    f(&["toprule"], "o", TableRule),
    f(&["midrule"], "o", TableRule),
    f(&["bottomrule"], "o", TableRule),
    f(&["cmidrule"], "o d() m", TableRule),
    f(&["addlinespace"], "o", TableRule),
    f(&["specialrule"], "m m m", TableRule),
    f(&["morecmidrules"], "", TableRule),
];

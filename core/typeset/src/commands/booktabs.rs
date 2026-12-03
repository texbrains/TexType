//! booktabs: the rules of a table row, read by the parser (`\cmidrule(lr){1-2}`).

use super::kinds::{
    Booktabs::{AddSpace, Bottom, Mid, Special, Top},
    Structure::{self, TableRule},
    TableRule::{Booktabs, CMid, MoreCMid},
};
use super::{structure, Command, Package};

const fn f(names: &'static [&'static str], args: &'static str, s: Structure) -> Command {
    structure(Package::Booktabs, names, args, s)
}

pub const COMMANDS: &[Command] = &[
    f(&["toprule"], "o", TableRule(Booktabs(Top))),
    f(&["midrule"], "o", TableRule(Booktabs(Mid))),
    f(&["bottomrule"], "o", TableRule(Booktabs(Bottom))),
    f(&["cmidrule"], "o d() m", TableRule(CMid)),
    f(&["addlinespace"], "o", TableRule(Booktabs(AddSpace))),
    f(&["specialrule"], "m m m", TableRule(Booktabs(Special))),
    f(&["morecmidrules"], "", TableRule(MoreCMid)),
];

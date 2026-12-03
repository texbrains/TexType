//! upgreek (its default Euler option): upright Greek letters.

use super::Class::Ord;
use super::{symbol, Command, Package};

const fn s(names: &'static [&'static str], class: super::Class, char: char) -> Command {
    symbol(Package::Upgreek, names, class, char)
}

pub const COMMANDS: &[Command] = &[
    s(&["upalpha"], Ord, '\u{03b1}'),
    s(&["upbeta"], Ord, '\u{03b2}'),
    s(&["upgamma"], Ord, '\u{03b3}'),
    s(&["updelta"], Ord, '\u{03b4}'),
    s(&["upepsilon"], Ord, '\u{03f5}'),
    s(&["upvarepsilon"], Ord, '\u{03b5}'),
    s(&["upzeta"], Ord, '\u{03b6}'),
    s(&["upeta"], Ord, '\u{03b7}'),
    s(&["uptheta"], Ord, '\u{03b8}'),
    s(&["upvartheta"], Ord, '\u{03d1}'),
    s(&["upiota"], Ord, '\u{03b9}'),
    s(&["upkappa"], Ord, '\u{03ba}'),
    s(&["uplambda"], Ord, '\u{03bb}'),
    s(&["upmu"], Ord, '\u{03bc}'),
    s(&["upnu"], Ord, '\u{03bd}'),
    s(&["upxi"], Ord, '\u{03be}'),
    s(&["uppi"], Ord, '\u{03c0}'),
    s(&["upvarpi"], Ord, '\u{03d6}'),
    s(&["uprho"], Ord, '\u{03c1}'),
    s(&["upvarrho"], Ord, '\u{03f1}'),
    s(&["upsigma"], Ord, '\u{03c3}'),
    s(&["upvarsigma"], Ord, '\u{03c2}'),
    s(&["uptau"], Ord, '\u{03c4}'),
    s(&["upupsilon"], Ord, '\u{03c5}'),
    s(&["upphi"], Ord, '\u{03d5}'),
    s(&["upvarphi"], Ord, '\u{03c6}'),
    s(&["upchi"], Ord, '\u{03c7}'),
    s(&["uppsi"], Ord, '\u{03c8}'),
    s(&["upomega"], Ord, '\u{03c9}'),
    s(&["Upgamma"], Ord, '\u{0393}'),
    s(&["Updelta"], Ord, '\u{0394}'),
    s(&["Uptheta"], Ord, '\u{0398}'),
    s(&["Uplambda"], Ord, '\u{039b}'),
    s(&["Upxi"], Ord, '\u{039e}'),
    s(&["Uppi"], Ord, '\u{03a0}'),
    s(&["Upsigma"], Ord, '\u{03a3}'),
    s(&["Upupsilon"], Ord, '\u{03a5}'),
    s(&["Upphi"], Ord, '\u{03a6}'),
    s(&["Uppsi"], Ord, '\u{03a8}'),
    s(&["Upomega"], Ord, '\u{03a9}'),
];

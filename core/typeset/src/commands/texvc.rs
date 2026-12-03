//! Spellings of MathJax and texvc.

use super::Class::Rel;
use super::{symbol, Command, Package};

const fn s(names: &'static [&'static str], class: super::Class, char: char) -> Command {
    symbol(Package::Texvc, names, class, char)
}

pub const COMMANDS: &[Command] = &[s(&["lt"], Rel, '<'), s(&["gt"], Rel, '>')];

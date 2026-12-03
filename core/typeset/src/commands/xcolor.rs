//! xcolor: colours of the text and of boxes.

use super::kinds::Structure::{self, *};
use super::Mode::Both;
use super::{structure, Command, Package};

const fn f(names: &'static [&'static str], args: &'static str, s: Structure) -> Command {
    structure(Package::Xcolor, names, args, s)
}

pub const COMMANDS: &[Command] = &[
    // \textcolor does not set text mode
    f(&["color"], "m:value", Color { argument: false }).mode(Both),
    f(&["textcolor"], "m:value m:auto*", Color { argument: true }).mode(Both),
    // the background as a style, so that the background menu edits it
    f(&["colorbox"], "m:value m:text*", ColorBox).mode(Both),
    f(&["fcolorbox"], "m:value m:value m:text", FrameColorBox).mode(Both),
];

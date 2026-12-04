//! xcolor: colours of the text and of boxes.

use super::kinds::Structure::{self, *};
use super::Mode::Both;
use super::{structure, Command, Package};

const fn f(names: &'static [&'static str], args: &'static str, s: Structure) -> Command {
    structure(Package::Xcolor, names, args, s)
}

pub const COMMANDS: &[Command] = &[
    // \textcolor does not set text mode
    // each with xcolor's colour model first (`[rgb]{1,0,0}`)
    f(&["color"], "o:string m:string", Color { argument: false }).mode(Both),
    f(
        &["textcolor"],
        "o:string m:string m:auto*",
        Color { argument: true },
    )
    .mode(Both),
    // the background as a style, so that the background menu edits it
    f(&["colorbox"], "o:string m:string m:text*", ColorBox).mode(Both),
    f(
        &["fcolorbox"],
        "o:string m:string m:string m:text",
        FrameColorBox,
    )
    .mode(Both),
];

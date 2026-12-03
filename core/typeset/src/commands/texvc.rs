//! Spellings of MathJax and texvc.

use super::Class::Rel;
use super::{symbol, Command, Package};

use super::kinds::{
    style,
    Space::Value,
    Stack::Class,
    Structure::{self, *},
};
use super::structure;
use super::Mode::Both;

const fn f(names: &'static [&'static str], args: &'static str, s: Structure) -> Command {
    structure(Package::Texvc, names, args, s)
}

const fn over(under: bool) -> Structure {
    OverArrow {
        under,
        class: super::Class::Rel,
    }
}

const fn s(names: &'static [&'static str], class: super::Class, char: char) -> Command {
    symbol(Package::Texvc, names, class, char)
}

pub const COMMANDS: &[Command] = &[
    s(&["lt"], Rel, '<'),
    s(&["gt"], Rel, '>'),
    // commands with arguments
    f(
        &["Bbb"],
        "m:math*",
        style(
            None,
            &[("variant", "double-struck"), ("variantStyle", "up")],
        ),
    )
    .mode(Both),
    f(
        &["frak"],
        "m:math*",
        style(None, &[("variant", "fraktur"), ("variantStyle", "up")]),
    )
    .mode(Both),
    // a class (MathJax \class, KaTeX \htmlClass), an id (\cssId, \htmlId), data (\htmlData), CSS (\style,
    // \htmlStyle), a link
    f(
        &["class", "htmlClass"],
        "m:string m:auto*",
        Annotation { written: true },
    )
    .mode(Both),
    f(
        &["cssId", "htmlId"],
        "m:string m:auto*",
        Annotation { written: true },
    )
    .mode(Both),
    f(
        &["htmlData"],
        "m:string m:auto*",
        Annotation { written: true },
    )
    .mode(Both),
    f(
        &["style", "htmlStyle"],
        "m:string m:auto*",
        Annotation { written: true },
    )
    .mode(Both),
    f(&["href"], "m:string m:auto*", Annotation { written: false }).mode(Both),
    // \bbox[background, padding, border:style]{body}
    f(&["bbox"], "o:bbox m", BBox).mode(Both),
    // the notations (comma or space separated, as menclose's), then an optional style
    f(&["enclose"], "m:string o:string m", Enclose).mode(Both),
    f(&["unicode"], "m:value", CharCode).mode(Both),
    f(&["mspace"], "m:value", Space(Value)).mode(Both),
    // \stackbin gives the class of the result
    f(&["stackbin"], "o m m", Stack(Class("bin"))).mode(Both),
    f(&["widecheck"], "m", WideAccent).mode(Both),
    f(&["overarc"], "m", Arc { under: false }).mode(Both),
    f(&["overparen"], "m", Arc { under: false }).mode(Both),
    f(&["wideparen"], "m", Arc { under: false }).mode(Both),
    f(&["underarc"], "m", Arc { under: true }).mode(Both),
    f(&["underparen"], "m", Arc { under: true }).mode(Both),
    f(&["utilde"], "m", UnderTilde).mode(Both),
    f(&["Overrightarrow"], "m", over(false)).mode(Both),
    f(&["overleftharpoon"], "m", over(false)).mode(Both),
    f(&["overrightharpoon"], "m", over(false)).mode(Both),
    f(&["overlinesegment"], "m", over(false)).mode(Both),
    f(&["overgroup"], "m", over(false)).mode(Both),
    f(&["underlinesegment"], "m", over(true)).mode(Both),
    f(&["undergroup"], "m", over(true)).mode(Both),
];

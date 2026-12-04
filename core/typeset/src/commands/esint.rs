//! esint: integrals.

use super::kinds::{integral, Structure};
use super::{mo, recorded, structure, Command, MathMl, Package};

const fn f(names: &'static [&'static str], args: &'static str, s: Structure) -> Command {
    structure(Package::Esint, names, args, s)
}

pub const COMMANDS: &[Command] = &[
    f(&["oiint"], "", integral('\u{222f}', false)),
    f(&["varointclockwise"], "", integral('\u{2232}', false)),
    f(&["varointctrclockwise"], "", integral('\u{2233}', false)),
    f(&["ointctrclockwise"], "", integral('\u{2233}', false)),
    f(&["fint"], "", integral('\u{2a0f}', false)),
    // drawn only from the recorded data
    recorded(Package::Esint, &["dotsint"]).mathml(MathMl::As("\\int\\!\\cdots\\!\\int")),
    recorded(Package::Esint, &["landdownint"]).mathml(mo("⨜")),
    recorded(Package::Esint, &["landupint"]).mathml(mo("⨛")),
    recorded(Package::Esint, &["ointclockwise"]).mathml(mo("∱")),
    recorded(Package::Esint, &["sqiint"]).mathml(MathMl::As("\\sqint\\sqint")),
    recorded(Package::Esint, &["sqint"]).mathml(mo("⨖")),
    recorded(Package::Esint, &["varoiint"]).mathml(mo("∯")),
];

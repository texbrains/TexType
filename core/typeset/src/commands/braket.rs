//! braket.sty: `\Braket`, `\Set`, `\set` split their argument at its bars (parse/kinds/kernel_packages_physics.rs),
//! and the plain definitions where that does not apply. Its `\bra`, `\ket` and `\braket` are forms of the physics
//! entries.

use super::kinds::{Bars, Reading};
use super::{defined, definition_form, form, forms, Command, Form, Package};

const fn forms_of(names: &'static [&'static str], f: &'static [Form]) -> Command {
    forms(Package::Braket, names, f)
}

const fn d(names: &'static [&'static str], args: &'static str, body: &'static str) -> Command {
    defined(Package::Braket, names, args, body)
}

pub const COMMANDS: &[Command] = &[
    forms_of(
        &["Braket"],
        &[
            form("m", Reading::Bars(Bars::Braket)),
            definition_form("m", "\\left\\langle{#1}\\right\\rangle", None, true, false),
        ],
    ),
    forms_of(
        &["Set"],
        &[
            form("m", Reading::Bars(Bars::BigSet)),
            definition_form("m", "\\left\\lbrace #1 \\right\\rbrace", None, true, false),
        ],
    ),
    forms_of(
        &["set"],
        &[
            form("m", Reading::Bars(Bars::SmallSet)),
            definition_form("m", "\\mathinner{\\lbrace #1 \\rbrace}", None, true, false),
        ],
    ),
    d(&["Bra"], "m", "\\left\\langle #1\\right|").expand(),
    d(&["Ket"], "m", "\\left|#1\\right\\rangle").expand(),
];

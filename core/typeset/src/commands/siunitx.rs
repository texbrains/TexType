//! siunitx (v3): numbers, units and quantities as the package reads and prints them with its default options
//! (parse/kinds/kernel_siunitx.rs).

use super::kinds::Reading::{self, *};
use super::physics::{QUANTITY, QUANTITY_BODY};
use super::{form, forms, read, xparse_form, Command, Package};

const fn r(names: &'static [&'static str], args: &'static str, reading: Reading) -> Command {
    read(Package::Siunitx, names, args, reading)
}

pub const COMMANDS: &[Command] = &[
    r(&["num"], "o m:si-number", Number),
    // a number and a unit, else physics' \quantity (\qty is physics' short name of it)
    forms(
        Package::Siunitx,
        &["qty"],
        &[
            form("o m:si-number o m:si-unit", NumberUnit { strict: true }),
            xparse_form(QUANTITY, QUANTITY_BODY),
        ],
    )
    .replaces(Package::Physics),
    // v2, with its unit before the number
    r(
        &["SI"],
        "o m:si-number o m:si-unit",
        NumberUnit { strict: false },
    ),
    r(&["unit"], "o m:si-unit", Unit),
    r(&["si"], "o m:si-unit", Unit),
    r(&["ang"], "o m:si-angle", Angle),
    r(&["numlist"], "o m:si-number", NumberList),
    r(&["qtylist"], "o m:si-number m:si-unit", NumberUnitList),
    r(&["SIlist"], "o m:si-number m:si-unit", NumberUnitList),
    r(&["numrange"], "o m:si-number m:si-number", NumberRange),
    r(
        &["qtyrange"],
        "o m:si-number m:si-number m:si-unit",
        NumberUnitRange,
    ),
    r(
        &["SIrange"],
        "o m:si-number m:si-number m:si-unit",
        NumberUnitRange,
    ),
];

//! newtxmath (the Times profile): its negated relations, drawn only from the profile's recorded data, and how its
//! `\not` reads a character.

use super::{recorded, symbol, Class, Command, Package};

const fn r(names: &'static [&'static str]) -> Command {
    recorded(Package::Newtx, names)
}

/// newtxmath's `\not` before these characters gives these commands (`\not=` is `\ne`).
pub const NOT_CHARACTERS: &[(&str, &str)] = &[("=", "\\ne"), ("<", "\\nless"), (">", "\\ngtr")];

pub const COMMANDS: &[Command] = &[
    r(&["nBumpeq"]),
    r(&["nSubset"]),
    r(&["nSupset"]),
    r(&["napprox"]),
    r(&["napproxeq"]),
    r(&["nasymp"]),
    r(&["nbacksim"]),
    r(&["nbacksimeq"]),
    r(&["nbumpeq"]),
    // newtxmath's glyph; where no font has it (Computer Modern), LaTeX's \not\equiv
    symbol(
        Package::Newtx,
        &["nequiv", "notequiv"],
        Class::Rel,
        '\u{2262}',
    )
    .fallback("\\not\\equiv"),
    r(&["ngg"]),
    r(&["ngtrapprox"]),
    r(&["ngtrless"]),
    r(&["ngtrsim"]),
    r(&["nlessapprox"]),
    r(&["nlessgtr"]),
    r(&["nlesssim"]),
    r(&["nll"]),
    r(&["nni"]),
    r(&["notowns"]),
    r(&["nprecapprox"]),
    r(&["npreccurlyeq"]),
    r(&["nprecsim"]),
    r(&["nsimeq"]),
    r(&["nsqsubset"]),
    r(&["nsqsubseteq"]),
    r(&["nsqsupset"]),
    r(&["nsqsupseteq"]),
    r(&["nsuccapprox"]),
    r(&["nsucccurlyeq"]),
    r(&["nsuccsim"]),
    r(&["nthickapprox"]),
    r(&["ntwoheadleftarrow"]),
    r(&["ntwoheadrightarrow"]),
    r(&["nvarparallel"]),
];

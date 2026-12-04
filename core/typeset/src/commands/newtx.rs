//! newtxmath (the Times profile): its negated relations, drawn only from the profile's recorded data, and how its
//! `\not` reads a character.

use super::{mo, recorded, symbol, Class, Command, Package};

/// A negated relation only the Times profile records; Word gets its Unicode character.
const fn r(names: &'static [&'static str], text: &'static str) -> Command {
    recorded(Package::Newtx, names).mathml(mo(text))
}

/// newtxmath's `\not` before these characters gives these commands (`\not=` is `\ne`).
pub const NOT_CHARACTERS: &[(&str, &str)] = &[("=", "\\ne"), ("<", "\\nless"), (">", "\\ngtr")];

pub const COMMANDS: &[Command] = &[
    r(&["nBumpeq"], "≎\u{338}"),
    r(&["nSubset"], "⋐\u{338}"),
    r(&["nSupset"], "⋑\u{338}"),
    r(&["napprox"], "≉"),
    r(&["napproxeq"], "≊\u{338}"),
    r(&["nasymp"], "≭"),
    r(&["nbacksim"], "∽\u{338}"),
    r(&["nbacksimeq"], "⋍\u{338}"),
    r(&["nbumpeq"], "≏\u{338}"),
    // newtxmath's glyph; where no font has it (Computer Modern), LaTeX's \not\equiv
    symbol(
        Package::Newtx,
        &["nequiv", "notequiv"],
        Class::Rel,
        '\u{2262}',
    )
    .fallback("\\not\\equiv"),
    r(&["ngg"], "≫\u{338}"),
    r(&["ngtrapprox"], "⪆\u{338}"),
    r(&["ngtrless"], "≹"),
    r(&["ngtrsim"], "≵"),
    r(&["nlessapprox"], "⪅\u{338}"),
    r(&["nlessgtr"], "≸"),
    r(&["nlesssim"], "≴"),
    r(&["nll"], "≪\u{338}"),
    r(&["nni"], "∌"),
    r(&["notowns"], "∌"),
    r(&["nprecapprox"], "⪷\u{338}"),
    r(&["npreccurlyeq"], "⋠"),
    r(&["nprecsim"], "≾\u{338}"),
    r(&["nsimeq"], "≄"),
    r(&["nsqsubset"], "⊏\u{338}"),
    r(&["nsqsubseteq"], "⋢"),
    r(&["nsqsupset"], "⊐\u{338}"),
    r(&["nsqsupseteq"], "⋣"),
    r(&["nsuccapprox"], "⪸\u{338}"),
    r(&["nsucccurlyeq"], "⋡"),
    r(&["nsuccsim"], "≿\u{338}"),
    r(&["nthickapprox"], "≉"),
    r(&["ntwoheadleftarrow"], "⬴"),
    r(&["ntwoheadrightarrow"], "⤀"),
    r(&["nvarparallel"], "∦"),
];

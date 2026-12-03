//! bbm.sty: `\mathbbm`, read with its argument as a slot (the layout draws bbm's own double-struck letters; other
//! renderers show the expansion's `\mathbb`).

use super::kinds::Reading::Style;
use super::{read, Command, Package};

pub const COMMANDS: &[Command] = &[read(
    Package::Bbm,
    &["mathbbm"],
    "m",
    Style {
        plain: "\\mathbb{#}",
        starred: None,
        bbm: true,
    },
)];

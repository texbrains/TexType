//! bbm.sty: `\mathbbm`, its argument a slot; laid out in bbm's own double-struck letters (other renderers show the
//! expansion's `\mathbb`).

use super::kinds::Structure;
use super::{xparse, Command, Package};

pub const COMMANDS: &[Command] =
    &[xparse(Package::Bbm, &["mathbbm"], "m", "\\mathbb{#1}").layout(Structure::Bbm)];

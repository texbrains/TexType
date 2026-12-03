//! The atom of a character or symbol in a mode (Mode.createAtom of the math, text and LaTeX modes).
//! Ported from ui/kernel/src/kernel/core/modes-math.ts, modes-text.ts and modes-latex.ts.

use super::atom::{AtomId, AtomOptions, Tree};
use super::atoms::{new_latex, new_text};
use super::registry::{get_definition, Definition};
use super::types::{AtomType, ParseMode, Style};

fn from_cp(cp: u32) -> String {
    char::from_u32(cp).map(String::from).unwrap_or_default()
}

/// Mode.createAtom: the atom of `command` (a character or symbol) in `mode`, or None.
pub fn create_atom(
    tree: &mut Tree,
    mode: ParseMode,
    command: &str,
    style: Style,
) -> Option<AtomId> {
    let info = get_definition(command, mode);
    match mode {
        ParseMode::Math => Some(math_atom(tree, command, info, style)),
        ParseMode::Text => match info {
            Some(Definition::Symbol { def, .. }) => {
                Some(new_text(tree, command, &from_cp(def.codepoint), &style))
            }
            _ => None,
        },
        ParseMode::Latex => Some(new_latex(tree, command, false)),
    }
}

fn math_atom(tree: &mut Tree, command: &str, info: Option<Definition>, style: Style) -> AtomId {
    let Some(info) = info else {
        return tree.new_atom(AtomOptions {
            type_: Some(AtomType::Mord),
            mode: Some(ParseMode::Math),
            command: Some(command.into()),
            value: Some(command.into()),
            style: Some(style),
            ..Default::default()
        });
    };
    let cmd = info.command().unwrap_or(command).to_string();
    let id = match &info {
        Definition::Symbol { def, .. } => tree.new_atom(AtomOptions {
            type_: Some(def.type_),
            mode: Some(ParseMode::Math),
            command: Some(cmd),
            value: Some(from_cp(def.codepoint)),
            style: Some(style),
            ..Default::default()
        }),
        _ => tree.new_atom(AtomOptions {
            type_: Some(AtomType::Mord),
            mode: Some(ParseMode::Math),
            command: Some(cmd),
            value: Some(command.into()),
            style: Some(style),
            ..Default::default()
        }),
    };
    if command.starts_with('\\') {
        tree.atom_mut(id).verbatim_latex = Some(command.into());
    }
    id
}

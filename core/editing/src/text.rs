//! Text runs (ui/kernel/EDITING.md §6.6). \text{...} is a run of text-mode siblings. The caret is in the text only
//! between two of its characters; at either edge it is in math.

use crate::model::{Mode, Model};
use crate::structures::{mode_is_text, right_sibling};
use typeset::parse::ParseMode;

/// Whether the caret at a stop stands inside a text run: between two of its characters.
pub fn in_text_run(model: &Model, offset: usize) -> bool {
    let tree = &model.tree;
    model.at(offset).is_some_and(|left| {
        mode_is_text(tree, left) && right_sibling(tree, left).is_some_and(|r| mode_is_text(tree, r))
    })
}

/// The input mode at a stop: text inside a text run, else the mode of the material there.
pub fn caret_mode(model: &Model, offset: usize) -> Mode {
    let tree = &model.tree;
    let Some(left) = model.at(offset) else {
        return Mode::Math;
    };
    match tree.atom(left).mode {
        ParseMode::Text if in_text_run(model, offset) => Mode::Text,
        ParseMode::Text | ParseMode::Math => Mode::Math,
        ParseMode::Latex => Mode::Latex,
    }
}

/// Whether the caret at a stop touches a text run (at its start, inside or at its end).
pub fn beside_text_run(model: &Model, offset: usize) -> bool {
    let tree = &model.tree;
    model.at(offset).is_some_and(|left| {
        mode_is_text(tree, left) || right_sibling(tree, left).is_some_and(|r| mode_is_text(tree, r))
    })
}

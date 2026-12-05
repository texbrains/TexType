//! Caret stops (ui/kernel/EDITING.md §3): the one rule for which offsets the caret may stand at; keys, Tab, extension
//! and clicks only ever produce these.

use crate::model::Model;
use crate::structures::{
    in_index_list, in_macro_internals, is_empty_slot, is_first_sibling, is_last_sibling,
    is_placeholder, slot_of,
};
use typeset::parse::{AtomId, AtomType, Tree};

/// The start of an empty slot (its only item, if any, is a placeholder).
fn is_empty_slot_start(tree: &Tree, atom: AtomId) -> bool {
    tree.is(atom, AtomType::First)
        && slot_of(tree, atom).is_some_and(|slot| is_empty_slot(tree, slot))
}

/// A structure that captures the selection but whose body is still edited in place: accents and \mathop.
fn has_editable_body(tree: &Tree, atom: AtomId) -> bool {
    tree.is(atom, AtomType::Accent) || tree.atom(atom).command == "\\mathop"
}

pub fn is_allowed_stop(model: &Model, offset: usize) -> bool {
    let tree = &model.tree;
    let Some(atom) = model.at(offset) else {
        return false;
    };
    // a placeholder is reached from the stop before it: an empty slot has one stop
    if is_placeholder(tree, atom) || tree.is(atom, AtomType::Prompt) {
        return false;
    }
    // a macro (\ket, \braket, ...) is one structure: only its arguments have stops
    if tree.is(atom, AtomType::MacroArgument) || in_macro_internals(tree, atom) {
        return false;
    }
    // structures that capture the selection (\not, boxes, phantoms, ...) have no inner stops. Not counted: an accent or
    // \mathop, whose body is a slot as any structure's, and what a macro's own expansion wraps around one of its
    // arguments (\mel's \smash, \va's \vec): its arguments are its slots and always reachable
    let mut in_expansion = false;
    let mut p = tree.atom(atom).parent;
    while let Some(x) = p {
        if tree.is(x, AtomType::MacroArgument) {
            in_expansion = true;
        } else if tree.is(x, AtomType::Macro) {
            in_expansion = false;
        } else if tree.atom(x).capture_selection && !in_expansion && !has_editable_body(tree, x) {
            return false;
        }
        p = tree.atom(x).parent;
    }
    // structures that skip their inner boundaries still have the one stop of an empty slot (an accent's or an
    // over/under's body, \underarc's, has all its stops)
    if let Some(parent) = tree.atom(atom).parent {
        if tree.atom(parent).skip_boundary
            && !tree.is(parent, AtomType::Accent)
            && !tree.is(parent, AtomType::Overunder)
            && !is_empty_slot_start(tree, atom)
        {
            if !is_first_sibling(tree, atom) && is_last_sibling(tree, atom) {
                return false;
            }
            if tree.is(atom, AtomType::First) {
                return false;
            }
        }
    }
    // amsmath's \leftroot and \uproot draw nothing: no stop after them in a root's index
    if matches!(tree.atom(atom).command.as_str(), "\\leftroot" | "\\uproot") {
        return false;
    }
    // a tensor index string has stops only in its indices (an empty one keeps its slot's stop)
    if in_index_list(tree, atom) && !is_empty_slot_start(tree, atom) {
        return false;
    }
    true
}

/// Every allowed stop, in keyboard order (the model's offset order follows the slot order).
pub fn allowed_stops(model: &Model) -> Vec<usize> {
    (0..=model.last_offset())
        .filter(|&o| is_allowed_stop(model, o))
        .collect()
}

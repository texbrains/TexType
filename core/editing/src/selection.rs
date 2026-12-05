//! Selection (ui/kernel/EDITING.md §6.9). A selection is a run of siblings in one slot: extending it past the slot's
//! edge selects the whole structure (a script with its base, a macro as a whole). Shift+arrows, Shift+click, mouse
//! drags and double/triple clicks all go through `select`.

use crate::model::{Model, Started};
use crate::navigation::{go_to, Direction, Outcome};
use crate::stops::allowed_stops;
use crate::structures::{
    enclosing_macro, has_named_branches, is_digit, is_macro_internal_slot, is_placeholder,
    left_sibling, right_sibling, slot_atoms, slot_of, Slot,
};
use typeset::parse::atoms::array::array_data;
use typeset::parse::{AtomId, AtomType, Branch, ParseMode};

/// A selection: anchor and focus offsets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SelectionRange {
    pub anchor: usize,
    pub focus: usize,
}

struct Level {
    atom: AtomId,
    slot: Slot,
}

/// An atom and its ancestors, each with the slot it is an item of (innermost first).
fn levels(model: &Model, atom: AtomId) -> Vec<Level> {
    let mut out = Vec::new();
    let mut a = Some(atom);
    while let Some(x) = a {
        let Some(slot) = slot_of(&model.tree, x) else {
            break;
        };
        out.push(Level { atom: x, slot });
        a = model.tree.atom(x).parent;
    }
    out
}

/// The selection within one slot between the anchor side and the focus side: a side is a stop of the slot itself
/// (direct) or the item holding the stop. Boundaries are indexes into the slot's atoms (k = after atom k, 0 = the
/// slot's start), so an item k spans k-1..k.
fn in_slot(
    model: &Model,
    slot: Slot,
    item_a: AtomId,
    direct_a: bool,
    item_f: AtomId,
    direct_f: bool,
    forward: bool,
) -> SelectionRange {
    let tree = &model.tree;
    // a macro's expansion is not a slot of its own: the macro is the item
    if is_macro_internal_slot(tree, slot) {
        let mac = if tree.is(slot.owner, AtomType::Macro) {
            Some(slot.owner)
        } else {
            enclosing_macro(tree, slot.owner)
        };
        if let Some(m) = mac {
            return whole(model, m, forward);
        }
    }
    let atoms = slot_atoms(tree, slot);
    let ia = atoms
        .iter()
        .position(|&x| x == item_a)
        .expect("the anchor's item is in its slot") as isize;
    let jf = atoms
        .iter()
        .position(|&x| x == item_f)
        .expect("the focus's item is in its slot") as isize;
    let lo = (if direct_a { ia } else { ia - 1 }).min(if direct_f { jf } else { jf - 1 });
    let mut hi = ia.max(jf);
    // a base takes its scripts along (the scripts alone can be selected)
    if hi > lo
        && atoms
            .get(hi as usize + 1)
            .is_some_and(|&n| tree.is(n, AtomType::Subsup))
    {
        hi += 1;
    }
    let start = model
        .offset_of(atoms[lo as usize])
        .expect("an atom of the model");
    let end = model
        .offset_of(atoms[hi as usize])
        .expect("an atom of the model");
    if forward {
        SelectionRange {
            anchor: start,
            focus: end,
        }
    } else {
        SelectionRange {
            anchor: end,
            focus: start,
        }
    }
}

/// The selection of one whole item.
fn whole(model: &Model, item: AtomId, forward: bool) -> SelectionRange {
    match slot_of(&model.tree, item) {
        Some(slot) => in_slot(model, slot, item, false, item, false, forward),
        None => SelectionRange {
            anchor: 0,
            focus: 0,
        },
    }
}

/// A run of matrix cells: each end stays in its cell, at the edge of the item holding it.
fn across_cells(
    model: &Model,
    a: &Level,
    direct_a: bool,
    anchor: usize,
    f: &Level,
    direct_f: bool,
    focus: usize,
) -> SelectionRange {
    let forward = anchor < focus;
    let edge = |level: &Level, direct: bool, stop: usize, left: bool| -> usize {
        if direct {
            return stop;
        }
        match left_sibling(&model.tree, level.atom).filter(|_| left) {
            Some(l) => model.offset_of(l),
            None => model.offset_of(level.atom),
        }
        .expect("an atom of the model")
    };
    SelectionRange {
        anchor: edge(a, direct_a, anchor, forward),
        focus: edge(f, direct_f, focus, !forward),
    }
}

/// The selection between two stops: the run of siblings of their innermost common slot that holds both.
pub fn selection_range(model: &Model, anchor: usize, focus: usize) -> SelectionRange {
    let (Some(a), Some(f)) = (model.at(anchor), model.at(focus)) else {
        return SelectionRange {
            anchor: focus,
            focus,
        };
    };
    if anchor == focus {
        return SelectionRange {
            anchor: focus,
            focus,
        };
    }
    let la = levels(model, a);
    let lf = levels(model, f);
    let forward = anchor < focus;
    for (i, x) in la.iter().enumerate() {
        for (j, y) in lf.iter().enumerate() {
            let owner = x.slot.owner;
            if owner != y.slot.owner {
                continue;
            }
            if x.slot.key == y.slot.key {
                return in_slot(model, x.slot, x.atom, i == 0, y.atom, j == 0, forward);
            }
            if array_data(&model.tree, owner).is_some()
                && matches!(x.slot.key, Branch::Cell(..))
                && matches!(y.slot.key, Branch::Cell(..))
            {
                return across_cells(model, x, i == 0, anchor, y, j == 0, focus);
            }
            // two slots of one structure (numerator and denominator, ...): the structure
            return whole(model, owner, forward);
        }
    }
    SelectionRange { anchor, focus }
}

/// The stop the current selection grows from.
pub fn selection_anchor(model: &Model) -> usize {
    if model.selection_is_placeholder() {
        return model.position().max(model.anchor()) - 1;
    }
    if model.selection_is_collapsed() {
        return model.position();
    }
    let (lo, hi) = model.range();
    match model.started {
        Some(s) if s.lo == lo && s.hi == hi && s.anchor <= model.last_offset() => s.anchor,
        _ => model.anchor(),
    }
}

/// Select from one stop to another, widened to a run of siblings.
pub fn select(model: &mut Model, anchor: usize, focus: usize) -> Outcome {
    let range = selection_range(model, anchor, focus);
    if range.anchor == range.focus {
        model.started = None;
        return go_to(model, range.focus, 0);
    }
    model.set_selection(range.anchor, range.focus);
    let (lo, hi) = model.range();
    model.started = Some(Started { anchor, lo, hi });
    Outcome::Moved
}

/// Shift+Left/Right: the focus moves to the next stop that changes the selection.
pub fn extend(model: &mut Model, direction: Direction) -> Outcome {
    let anchor = selection_anchor(model);
    let ranged = !model.selection_is_collapsed() && !model.selection_is_placeholder();
    let focus = if ranged { model.position() } else { anchor };
    let (lo, hi) = if ranged {
        model.range()
    } else {
        (anchor, anchor)
    };
    let stops = allowed_stops(model);
    let ahead: Vec<usize> = match direction {
        Direction::Forward => stops.into_iter().filter(|&s| s > focus).collect(),
        Direction::Back => stops.into_iter().filter(|&s| s < focus).rev().collect(),
    };
    for stop in ahead {
        let range = selection_range(model, anchor, stop);
        if range.anchor.min(range.focus) != lo || range.anchor.max(range.focus) != hi {
            return select(model, anchor, stop);
        }
    }
    Outcome::Plonk
}

/// Extend the selection from its anchor to a stop (Shift+click, drags, Shift+Home/End, word steps).
pub fn extend_to(model: &mut Model, focus: usize) -> Outcome {
    let anchor = selection_anchor(model);
    select(model, anchor, focus)
}

fn is_word_character(text: &str) -> bool {
    let mut chars = text.chars();
    matches!((chars.next(), chars.next()), (Some(c), None) if c.is_ascii_digit() || c.is_alphabetic())
}

/// Select an item: a run of text letters and digits, a number, or the item itself (a math letter is a variable, not
/// part of a word; a structure is selected whole).
pub fn select_item(model: &mut Model, item: AtomId) -> Outcome {
    let tree = &model.tree;
    let Some(before) = left_sibling(tree, item) else {
        return Outcome::Plonk;
    };
    if is_placeholder(tree, item) {
        let b = model.offset_of(before).expect("an atom of the model");
        return go_to(model, b, 0);
    }
    let mode = tree.atom(item).mode;
    let in_run = |x: AtomId| -> bool {
        if tree.atom(x).mode != mode || has_named_branches(tree, x) || array_data(tree, x).is_some()
        {
            return false;
        }
        if mode == ParseMode::Text {
            is_word_character(tree.atom(x).value.as_deref().unwrap_or(""))
        } else {
            is_digit(tree, x)
        }
    };
    let (mut first, mut last) = (item, item);
    if in_run(item) {
        while let Some(l) = left_sibling(tree, first).filter(|&l| in_run(l)) {
            first = l;
        }
        while let Some(r) = right_sibling(tree, last).filter(|&r| in_run(r)) {
            last = r;
        }
    }
    let from = left_sibling(tree, first).unwrap_or(before);
    let (from, to) = (
        model.offset_of(from).expect("an atom of the model"),
        model.offset_of(last).expect("an atom of the model"),
    );
    select(model, from, to)
}

/// Select the whole slot a stop is in (an empty slot: its stop).
pub fn select_slot(model: &mut Model, stop: usize) -> Outcome {
    let Some(slot) = model.at(stop).and_then(|a| slot_of(&model.tree, a)) else {
        return Outcome::Plonk;
    };
    let atoms = slot_atoms(&model.tree, slot).to_vec();
    let start = model.offset_of(atoms[0]).expect("an atom of the model");
    let items = &atoms[1..];
    if items.is_empty() || (items.len() == 1 && is_placeholder(&model.tree, items[0])) {
        return go_to(model, start, 0);
    }
    let end = model
        .offset_of(*atoms.last().expect("atoms"))
        .expect("an atom of the model");
    select(model, start, end)
}

/// The selectGroup command: the item at the caret.
pub fn select_group(model: &mut Model) -> Outcome {
    let at = if model.selection_is_collapsed() {
        model.position()
    } else {
        model.position().min(model.anchor()) + 1
    };
    let mut atom = model.at(at);
    if let Some(a) = atom.filter(|&a| model.tree.is(a, AtomType::First)) {
        atom = right_sibling(&model.tree, a);
    }
    match atom {
        Some(a) => select_item(model, a),
        None => Outcome::Plonk,
    }
}

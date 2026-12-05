//! Caret movement (ui/kernel/EDITING.md §6.1-6.4): Left/Right, Home/End, Tab/Shift+Tab and Up/Down, all over the
//! allowed stops of `stops` and the slot order of `structures`.

use crate::model::{Mode, Model};
use crate::selection::extend_to;
use crate::stops::{allowed_stops, is_allowed_stop};
use crate::structures::{
    children, is_empty_slot, is_last_sibling, is_placeholder, left_sibling, logical_slots,
    logical_structure, mode_is_text, right_sibling, slot_atoms, slot_items, slot_of, Slot,
};
use typeset::parse::atoms::array::array_data;
use typeset::parse::{AtomId, AtomType, Branch, BranchName, Tree};

/// Which way a key moves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    Back,
    Forward,
}

impl Direction {
    fn step(self) -> isize {
        match self {
            Direction::Back => -1,
            Direction::Forward => 1,
        }
    }
}

/// What a key did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Moved,
    /// nothing to move to (the window may sound it)
    Plonk,
    /// at the formula's edge: the window may leave the formula (another row, the text beside a document's formula)
    Exit(Direction),
}

/// The stop the caret moves from: the slot start in an empty slot, the moving edge of a range.
fn origin_stop(model: &Model, direction: Direction) -> usize {
    if model.selection_is_collapsed() {
        return model.position();
    }
    if model.selection_is_placeholder() {
        return model.position().max(model.anchor()) - 1;
    }
    match direction {
        Direction::Forward => model.position().max(model.anchor()),
        Direction::Back => model.position().min(model.anchor()),
    }
}

/// The level a caret arrives at: coming from the right, outside every operand that ends there; else inside.
fn arrival_level(model: &Model, offset: usize, direction: Direction) -> usize {
    match direction {
        Direction::Back => model.level_count(offset) - 1,
        Direction::Forward => 0,
    }
}

/// Put the caret at a stop (at one of its levels); a placeholder right after it is selected (the caret in its empty
/// slot).
pub fn go_to(model: &mut Model, offset: usize, level: usize) -> Outcome {
    let next = model.at(offset).and_then(|a| right_sibling(&model.tree, a));
    if next.is_some_and(|n| is_placeholder(&model.tree, n)) {
        model.set_selection(offset, offset + 1);
    } else {
        model.set_selection(offset, offset);
    }
    model.caret_level = Some((offset, level));
    Outcome::Moved
}

/// Enter an offset as the caret: the offset of a placeholder means the placeholder's empty slot (one stop), which is
/// shown selected.
pub fn go_to_stop(model: &mut Model, offset: usize) -> Outcome {
    let atom = model.at(offset);
    if offset > 0 && atom.is_some_and(|a| is_placeholder(&model.tree, a)) {
        return go_to(model, offset - 1, 0);
    }
    go_to(model, offset, 0)
}

/// Where the caret goes after inserting `atoms`: their first empty slot, in keyboard order.
pub fn first_empty_slot_stop(model: &Model, atoms: &[AtomId]) -> Option<usize> {
    empty_slot_stops(model, atoms).first().copied()
}

// ------------------------------------------------------------- Left/Right --

pub fn move_horizontal(model: &mut Model, direction: Direction) -> Outcome {
    // A range collapses to its edge first (an empty slot is not a range).
    if !model.selection_is_collapsed() && !model.selection_is_placeholder() {
        let edge = origin_stop(model, direction);
        if is_allowed_stop(model, edge) {
            return go_to(model, edge, 0);
        }
    }
    let stops = allowed_stops(model);
    let from = origin_stop(model, direction);
    // At the end of an operand the caret has more than one way of standing at its place: the key steps through them
    if model.selection_is_collapsed() {
        let ways = model.level_count(from);
        let level = model.caret_level();
        if direction == Direction::Forward && level + 1 < ways {
            return go_to(model, from, level + 1);
        }
        if direction == Direction::Back && level > 0 {
            return go_to(model, from, level - 1);
        }
    }
    let next = match direction {
        Direction::Forward => stops.iter().copied().find(|&s| s > from),
        Direction::Back => stops.iter().rev().copied().find(|&s| s < from),
    };
    match next {
        Some(next) => {
            let level = arrival_level(model, next, direction);
            go_to(model, next, level)
        }
        // at the formula's edge: the window may leave the formula (a document's in-line formula)
        None => Outcome::Exit(direction),
    }
}

// --------------------------------------------------------------- Home/End --

/// Start (End: end) of the caret's slot; at that edge already, of the whole formula.
pub fn move_to_slot_edge(model: &mut Model, direction: Direction, then_formula: bool) -> Outcome {
    let from = origin_stop(model, direction);
    let stops = allowed_stops(model);
    if let Some(slot) = model.at(from).and_then(|a| slot_of(&model.tree, a)) {
        let atoms = slot_atoms(&model.tree, slot);
        let edge_atom = match direction {
            Direction::Back => atoms.first(),
            Direction::Forward => atoms.last(),
        };
        if let Some(edge) = edge_atom.and_then(|&a| model.offset_of(a)) {
            if edge != from && is_allowed_stop(model, edge) {
                let level = if direction == Direction::Forward {
                    model.level_count(edge) - 1
                } else {
                    0
                };
                return go_to(model, edge, level);
            }
        }
    }
    if !then_formula {
        return Outcome::Plonk;
    }
    let target = match direction {
        Direction::Back => stops.first(),
        Direction::Forward => stops.last(),
    };
    match target {
        Some(&t) if t != from => {
            let level = if direction == Direction::Forward {
                model.level_count(t) - 1
            } else {
                0
            };
            go_to(model, t, level)
        }
        _ => Outcome::Plonk,
    }
}

// -------------------------------------------------------------------- Tab --

/// The stops at which Tab stops in an empty slot within `atoms` (in keyboard order).
fn empty_slot_stops(model: &Model, atoms: &[AtomId]) -> Vec<usize> {
    let tree = &model.tree;
    let mut out: Vec<usize> = Vec::new();
    for &a in atoms {
        let mut all = children(tree, a, model.fraction_order);
        all.push(a);
        for d in all {
            let offset = if is_placeholder(tree, d) {
                left_sibling(tree, d).and_then(|b| model.offset_of(b))
            } else if tree.is(d, AtomType::First)
                && is_last_sibling(tree, d)
                && tree
                    .atom(d)
                    .parent
                    .is_some_and(|p| tree.atom(p).parent.is_some())
            {
                // a branch holding nothing at all
                model.offset_of(d)
            } else {
                None
            };
            if let Some(o) = offset.filter(|&o| is_allowed_stop(model, o)) {
                if !out.contains(&o) {
                    out.push(o);
                }
            }
        }
    }
    out
}

/// Enter a slot: at its first (Shift+Tab: last) empty slot, else at its end.
pub fn enter_slot(model: &mut Model, slot: Slot, direction: Direction) -> Outcome {
    let items = slot_items(&model.tree, slot);
    let empties = empty_slot_stops(model, &items);
    if is_empty_slot(&model.tree, slot) {
        return match slot_atoms(&model.tree, slot)
            .first()
            .and_then(|&f| model.offset_of(f))
        {
            Some(first) => go_to(model, first, 0),
            None => Outcome::Plonk,
        };
    }
    let target = match direction {
        Direction::Forward => empties.first(),
        Direction::Back => empties.last(),
    };
    if let Some(&t) = target {
        return go_to(model, t, 0);
    }
    let last = items
        .last()
        .and_then(|&a| model.offset_of(a))
        .expect("a slot that is not empty has items");
    go_to(model, last, 0)
}

/// Rows that are lines of a formula rather than rows of a table: the multi-line environments, and an array of one
/// column (what a pasted \begin{array}{r} of lines is).
fn is_line_block(tree: &Tree, structure: AtomId) -> bool {
    let Some(data) = array_data(tree, structure) else {
        return false;
    };
    let name = data.environment_name.as_str();
    let base = name.strip_suffix('*').unwrap_or(name);
    matches!(
        name,
        "lines"
            | "aligned"
            | "alignedat"
            | "gathered"
            | "split"
            | "multlined"
            | "subarray"
            | "substack"
    ) || matches!(
        base,
        "align" | "flalign" | "alignat" | "gather" | "multline" | "eqnarray"
    ) || (name == "array" && data.rows.first().map_or(0, Vec::len) <= 1)
}

/// Tab (Forward) or Shift+Tab (Back). `add_row`: add a row after the caret's row of the array the caret is in (the
/// caret goes into it); true if added.
pub fn tab(
    model: &mut Model,
    direction: Direction,
    add_row: &mut dyn FnMut(&mut Model) -> bool,
) -> Outcome {
    if model.mode == Mode::Latex {
        return Outcome::Plonk;
    }
    let from = origin_stop(model, direction);
    let Some(atom) = model.at(from) else {
        return Outcome::Plonk;
    };
    // Text inside a formula is a run of siblings, not a structure: first go to the end (Shift+Tab: start) of the
    // run, then continue as math.
    if mode_is_text(&model.tree, atom) {
        let tree = &model.tree;
        let mut edge = atom;
        match direction {
            Direction::Forward => {
                while let Some(r) = right_sibling(tree, edge).filter(|&r| mode_is_text(tree, r)) {
                    edge = r;
                }
            }
            Direction::Back => {
                while mode_is_text(tree, edge) {
                    match left_sibling(tree, edge) {
                        Some(l) => edge = l,
                        None => break,
                    }
                }
            }
        }
        if edge != atom || !model.selection_is_collapsed() {
            let target = model.offset_of(edge).expect("a sibling has an offset");
            go_to(model, target, 0);
            model.mode = Mode::Math;
            return Outcome::Moved;
        }
        model.mode = Mode::Math;
    }
    let Some(slot) = slot_of(&model.tree, atom) else {
        return Outcome::Plonk;
    };
    let structure = logical_structure(&model.tree, slot);
    // 1. An empty slot still ahead (behind) in the current slot.
    let items = slot_items(&model.tree, slot);
    let index = if model.tree.is(atom, AtomType::First) {
        None
    } else {
        items.iter().position(|&x| x == atom)
    };
    let ahead: Vec<AtomId> = match (direction, index) {
        (Direction::Forward, None) => items.clone(),
        (Direction::Forward, Some(i)) => items[i + 1..].to_vec(),
        (Direction::Back, None) => Vec::new(),
        (Direction::Back, Some(i)) => items[..=i].to_vec(),
    };
    let empties: Vec<usize> = empty_slot_stops(model, &ahead)
        .into_iter()
        .filter(|&s| s != from)
        .collect();
    let near = match direction {
        Direction::Forward => empties.first(),
        Direction::Back => empties.last(),
    };
    if let Some(&n) = near {
        return go_to(model, n, 0);
    }
    // 2. The next (previous) slot of the same structure.
    let tree = &model.tree;
    let is_root = tree.is(structure, AtomType::Root);
    let slots = if is_root {
        Vec::new()
    } else {
        logical_slots(tree, structure, model.fraction_order)
    };
    let current = slots
        .iter()
        .position(|s| s.owner == slot.owner && s.key == slot.key);
    let next = current.and_then(|c| {
        let i = c as isize + direction.step();
        (i >= 0).then(|| slots.get(i as usize).copied()).flatten()
    });
    let in_last_cell = array_data(tree, structure).is_some()
        && matches!(slot.key, Branch::Cell(..))
        && next.is_none()
        && direction == Direction::Forward;
    if let Some(next) = next {
        return enter_slot(model, next, direction);
    }
    // 3. The last cell of a matrix or cases: a new row (the caret goes into it). A block of lines does not grow with
    // Tab: its lines are made with Enter.
    let lines = is_line_block(tree, structure);
    if in_last_cell && !lines && add_row(model) {
        return Outcome::Moved;
    }
    // 4. Out of the structure, one level. At the top level the window may leave the formula forward.
    let tree = &model.tree;
    let parent = tree.atom(structure).parent;
    if parent.is_none() || tree.is(structure, AtomType::Root) {
        return if direction == Direction::Forward {
            Outcome::Exit(Direction::Forward)
        } else {
            Outcome::Plonk
        };
    }
    // A block of lines that ends the formula is the formula's end: Tab leaves a document's formula from its last line
    // (the caret goes after the block, where it stays when the window does not leave the formula)
    let ends_formula = direction == Direction::Forward
        && in_last_cell
        && lines
        && parent.is_some_and(|p| tree.is(p, AtomType::Root))
        && right_sibling(tree, structure).is_none();
    // (after it; a placeholder right after it is selected by go_to)
    if direction == Direction::Forward {
        let after = model
            .offset_of(structure)
            .expect("a structure has an offset");
        go_to(model, after, 0);
        return if ends_formula {
            Outcome::Exit(Direction::Forward)
        } else {
            Outcome::Moved
        };
    }
    match left_sibling(tree, structure).and_then(|b| model.offset_of(b)) {
        Some(before) => go_to(model, before, 0),
        None => Outcome::Plonk,
    }
}

// ---------------------------------------------------------------- Up/Down --

fn stops_in_branch(model: &Model, owner: AtomId, key: Branch) -> Vec<usize> {
    let tree = &model.tree;
    let atoms = slot_atoms(tree, Slot { owner, key });
    let (Some(&first), Some(&last)) = (atoms.first(), atoms.last()) else {
        return Vec::new();
    };
    let (Some(first), Some(last)) = (model.offset_of(first), model.offset_of(last)) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for offset in first..=last {
        // keep offsets inside this branch (not after it)
        let mut a = model.at(offset);
        while let Some(x) = a {
            if tree.atom(x).parent == Some(owner) {
                break;
            }
            a = tree.atom(x).parent;
        }
        let Some(x) = a else { continue };
        if tree.atom(x).parent_branch != Some(key) {
            continue;
        }
        if is_allowed_stop(model, offset) {
            out.push(offset);
        }
    }
    out
}

/// The stop of a branch nearest the caret horizontally (the editor's geometry).
fn nearest_stop(model: &Model, candidates: &[usize], from_x: Option<f64>) -> Option<usize> {
    let first = *candidates.first()?;
    let (Some(geometry), Some(from_x)) = (&model.geometry, from_x) else {
        return Some(first);
    };
    let mut best = first;
    let mut best_distance = f64::INFINITY;
    for &offset in candidates {
        let Some(Some(c)) = geometry.stops.get(offset) else {
            continue;
        };
        let distance = (c.x - from_x).abs();
        if distance < best_distance {
            best = offset;
            best_distance = distance;
        }
    }
    Some(best)
}

/// Up (Back) or Down (Forward); `extend`: Shift held, the selection grows to the stop.
pub fn vertical(model: &mut Model, direction: Direction, extend: bool) -> Outcome {
    let from = if extend {
        model.position()
    } else {
        origin_stop(model, direction)
    };
    let Some(source) = model.at(from) else {
        return Outcome::Plonk;
    };
    let from_x = model
        .geometry
        .as_ref()
        .and_then(|g| g.stops.get(from)?.as_ref().map(|c| c.x));
    let down = direction == Direction::Forward;
    let target = {
        let tree = &model.tree;
        let try_branch = |owner: AtomId, key: Branch| -> Option<usize> {
            let target = nearest_stop(model, &stops_in_branch(model, owner, key), from_x)?;
            (target != from).then_some(target)
        };
        let named = |owner: AtomId, n: BranchName| try_branch(owner, Branch::Named(n));
        let has = |owner: AtomId, n: BranchName| tree.branch(owner, n).is_some();
        let mut found = None;
        // From the innermost structure outward: a script inside a numerator visits its sibling script before the
        // denominator.
        let mut child = source;
        while let Some(owner) = tree.atom(child).parent {
            let branch = tree.atom(child).parent_branch;
            found = match branch {
                Some(Branch::Cell(r, c)) if array_data(tree, owner).is_some() => {
                    let row = r as isize + direction.step();
                    let rows = array_data(tree, owner).map_or(0, |d| d.rows.len()) as isize;
                    (row >= 0 && row < rows)
                        .then(|| try_branch(owner, Branch::Cell(row as usize, c)))
                        .flatten()
                }
                Some(Branch::Named(b @ (BranchName::Superscript | BranchName::Subscript))) => {
                    let sup = b == BranchName::Superscript;
                    let toward_other = (sup && down) || (!sup && !down);
                    let other = if sup {
                        BranchName::Subscript
                    } else {
                        BranchName::Superscript
                    };
                    let mut f = None;
                    if toward_other && has(owner, other) {
                        f = named(owner, other);
                    }
                    // braces and other annotated over/under atoms: the label and the base
                    if f.is_none() && tree.is(owner, AtomType::Overunder) && toward_other {
                        f = named(owner, BranchName::Body);
                    }
                    // a lone script returns to its baseline (it never creates the other script)
                    if f.is_none() && tree.is(owner, AtomType::Subsup) && toward_other {
                        if let Some(base) =
                            left_sibling(tree, owner).and_then(|l| model.offset_of(l))
                        {
                            if base != from && is_allowed_stop(model, base) {
                                f = Some(base);
                            }
                        }
                    }
                    f
                }
                Some(Branch::Named(BranchName::Above)) if down => {
                    let mut f = None;
                    if tree.is(owner, AtomType::Overunder) || tree.is(owner, AtomType::Surd) {
                        f = named(owner, BranchName::Body);
                    }
                    if f.is_none() && has(owner, BranchName::Below) {
                        f = named(owner, BranchName::Below);
                    }
                    f
                }
                Some(Branch::Named(BranchName::Below)) if !down => {
                    let mut f = None;
                    if tree.is(owner, AtomType::Overunder) && has(owner, BranchName::Body) {
                        f = named(owner, BranchName::Body);
                    }
                    if f.is_none() && has(owner, BranchName::Above) {
                        f = named(owner, BranchName::Above);
                    }
                    f
                }
                Some(Branch::Named(BranchName::Body)) => {
                    let mut f = None;
                    if let Some(attached) =
                        right_sibling(tree, child).filter(|&a| tree.is(a, AtomType::Subsup))
                    {
                        f = named(
                            attached,
                            if down {
                                BranchName::Subscript
                            } else {
                                BranchName::Superscript
                            },
                        );
                    }
                    if f.is_none() && tree.is(owner, AtomType::Surd) && !down {
                        f = named(owner, BranchName::Above);
                    }
                    if f.is_none() && tree.is(owner, AtomType::Overunder) {
                        f = named(
                            owner,
                            if down {
                                BranchName::Below
                            } else {
                                BranchName::Above
                            },
                        )
                        .or_else(|| {
                            named(
                                owner,
                                if down {
                                    BranchName::Subscript
                                } else {
                                    BranchName::Superscript
                                },
                            )
                        });
                    }
                    f
                }
                _ => None,
            };
            if found.is_some() {
                break;
            }
            child = owner;
        }
        found
    };
    match target {
        Some(t) if extend => {
            extend_to(model, t);
            Outcome::Moved
        }
        Some(t) => go_to(model, t, 0),
        // nothing above (below) inside the formula: the window may move to another row
        None if !extend => Outcome::Exit(direction),
        None => Outcome::Plonk,
    }
}

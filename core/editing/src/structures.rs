//! Structures and slots (ui/kernel/EDITING.md §3-4). The keyboard order of every structure's slots is defined here and
//! nowhere else: the model's atom order (and so arrows, Tab, Backspace and offsets) is derived from it.

use typeset::parse::atoms::array::array_data;
use typeset::parse::{AtomId, AtomType, Branch, BranchName, ParseMode, Tree};

/// A slot: an editable list in a structure (or the formula's top level).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Slot {
    pub owner: AtomId,
    pub key: Branch,
}

/// The order of a fraction's slots (the user's setting).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FractionOrder {
    #[default]
    NumeratorDenominator,
    DenominatorNumerator,
}

const GENERIC_ORDER: [BranchName; 5] = [
    BranchName::Body,
    BranchName::Above,
    BranchName::Below,
    BranchName::Subscript,
    BranchName::Superscript,
];

/// Over/under commands whose slots are navigated in argument order.
fn argument_order(command: &str) -> Option<&'static [BranchName]> {
    use BranchName::*;
    Some(match command {
        "\\overset" | "\\stackrel" | "\\stackbin" => &[Above, Body],
        "\\underset" => &[Below, Body],
        "\\overunderset" => &[Above, Below, Body],
        _ => return None,
    })
}

/// tensor.sty's \tensor and \indices: their index strings are lists of one-script items.
fn is_index_owner(tree: &Tree, atom: AtomId) -> bool {
    matches!(
        tree.atom(atom).command.as_str(),
        "\\tensor" | "\\tensor*" | "\\indices" | "\\indices*"
    )
}

pub fn has_branch(tree: &Tree, atom: AtomId, name: BranchName) -> bool {
    tree.branch(atom, name).is_some()
}

/// Whether an atom has named branches (MathLive's `_branches`).
pub fn has_named_branches(tree: &Tree, atom: AtomId) -> bool {
    BranchName::ALL.iter().any(|&n| has_branch(tree, atom, n))
}

/// The keyboard order of an atom's slots: reading order, a lower script or limit before the upper one, a root's index
/// before its radicand, matrix cells row by row, and fractions in the user's fraction order.
pub fn slot_order(tree: &Tree, atom: AtomId, fraction_order: FractionOrder) -> Vec<Branch> {
    use BranchName::*;
    let has = |n: BranchName| has_branch(tree, atom, n);
    let named = |list: &[BranchName]| -> Vec<Branch> {
        list.iter()
            .copied()
            .filter(|&n| has(n))
            .map(Branch::Named)
            .collect()
    };
    if let Some(data) = array_data(tree, atom) {
        // cells row by row, then any scripts attached to the matrix
        let mut keys = Vec::new();
        for (r, row) in data.rows.iter().enumerate() {
            for (c, cell) in row.iter().enumerate() {
                if cell.is_some() {
                    keys.push(Branch::Cell(r, c));
                }
            }
        }
        keys.extend(named(&GENERIC_ORDER));
        return keys;
    }
    let at = tree.atom(atom);
    if tree.is(atom, AtomType::Genfrac) {
        return match fraction_order {
            FractionOrder::DenominatorNumerator => named(&[Below, Above]),
            FractionOrder::NumeratorDenominator => named(&[Above, Below]),
        };
    }
    if tree.is(atom, AtomType::Surd) {
        return named(&[Above, Body]);
    }
    // \overset{A}{B} and its kin: the arguments in the order they are written
    if let Some(order) = argument_order(&at.command).filter(|_| tree.is(atom, AtomType::Overunder))
    {
        let rest: Vec<BranchName> = GENERIC_ORDER
            .iter()
            .copied()
            .filter(|b| !order.contains(b))
            .collect();
        return named(&[order, &rest].concat());
    }
    // tensor.sty \tensor[pre]{T}{post}: prescripts, nucleus, indices, as written and drawn
    if is_index_owner(tree, atom) && at.command != "\\indices" && at.command != "\\indices*" {
        return named(&[Above, Body, Below]);
    }
    named(&GENERIC_ORDER)
}

/// The atoms of a slot, its start atom ("first") included.
pub fn slot_atoms(tree: &Tree, slot: Slot) -> &[AtomId] {
    typeset::geometry::slot(tree, slot.owner, slot.key)
}

/// The items of a slot (without its leading "first" atom).
pub fn slot_items(tree: &Tree, slot: Slot) -> Vec<AtomId> {
    slot_atoms(tree, slot)
        .iter()
        .copied()
        .filter(|&a| !tree.is(a, AtomType::First))
        .collect()
}

/// The slot an atom sits in.
pub fn slot_of(tree: &Tree, atom: AtomId) -> Option<Slot> {
    let at = tree.atom(atom);
    Some(Slot {
        owner: at.parent?,
        key: at.parent_branch?,
    })
}

pub fn is_placeholder(tree: &Tree, atom: AtomId) -> bool {
    tree.is(atom, AtomType::Placeholder)
}

/// An empty slot: no items, or only a placeholder (its persistence form).
pub fn is_empty_slot(tree: &Tree, slot: Slot) -> bool {
    let items = slot_items(tree, slot);
    items.is_empty() || (items.len() == 1 && is_placeholder(tree, items[0]))
}

/// The atoms of the slot an atom sits in (its start included); none for the root.
pub fn siblings(tree: &Tree, atom: AtomId) -> &[AtomId] {
    match slot_of(tree, atom) {
        Some(slot) => slot_atoms(tree, slot),
        None => &[],
    }
}

fn sibling_at(tree: &Tree, atom: AtomId, step: isize) -> Option<AtomId> {
    let s = siblings(tree, atom);
    let i = s.iter().position(|&x| x == atom)? as isize + step;
    (i >= 0).then(|| s.get(i as usize).copied()).flatten()
}

pub fn left_sibling(tree: &Tree, atom: AtomId) -> Option<AtomId> {
    sibling_at(tree, atom, -1)
}

pub fn right_sibling(tree: &Tree, atom: AtomId) -> Option<AtomId> {
    sibling_at(tree, atom, 1)
}

pub fn is_first_sibling(tree: &Tree, atom: AtomId) -> bool {
    siblings(tree, atom).first() == Some(&atom)
}

pub fn is_last_sibling(tree: &Tree, atom: AtomId) -> bool {
    siblings(tree, atom).last() == Some(&atom)
}

/// The atom's descendants in keyboard order, each after its own descendants (the model's offset order below it).
pub fn children(tree: &Tree, atom: AtomId, fraction_order: FractionOrder) -> Vec<AtomId> {
    let mut out = Vec::new();
    for key in slot_order(tree, atom, fraction_order) {
        for &x in slot_atoms(tree, Slot { owner: atom, key }) {
            out.extend(children(tree, x, fraction_order));
            out.push(x);
        }
    }
    out
}

pub fn mode_is_text(tree: &Tree, atom: AtomId) -> bool {
    tree.atom(atom).mode == ParseMode::Text
}

/// A digit, or a decimal point, or a French decimal `{,}`.
pub fn is_digit(tree: &Tree, atom: AtomId) -> bool {
    let at = tree.atom(atom);
    if tree.is(atom, AtomType::Mord) {
        if let Some(v) = &at.value {
            let mut chars = v.chars();
            return matches!((chars.next(), chars.next()), (Some(c), None) if c.is_ascii_digit() || c == ',' || c == '.');
        }
        return false;
    }
    if tree.is(atom, AtomType::Group) {
        if let Some(body) = tree.branch(atom, BranchName::Body) {
            return body.len() == 2
                && tree.is(body[0], AtomType::First)
                && tree.atom(body[1]).value.as_deref() == Some(",");
        }
    }
    false
}

/// The macro whose expansion contains `atom`, if any.
pub fn enclosing_macro(tree: &Tree, atom: AtomId) -> Option<AtomId> {
    let mut p = tree.atom(atom).parent;
    while let Some(x) = p {
        if tree.is(x, AtomType::Macro) {
            return Some(x);
        }
        p = tree.atom(x).parent;
    }
    None
}

/// Whether `atom` lies in a macro's expansion outside every argument.
pub fn in_macro_internals(tree: &Tree, atom: AtomId) -> bool {
    if enclosing_macro(tree, atom).is_none() {
        return false;
    }
    let mut a = Some(atom);
    while let Some(x) = a {
        if tree.is(x, AtomType::Macro) {
            break;
        }
        if tree
            .atom(x)
            .parent
            .is_some_and(|p| tree.is(p, AtomType::MacroArgument))
        {
            return false;
        }
        a = tree.atom(x).parent;
    }
    true
}

/// Whether a slot is a macro's own expansion (not one of its arguments): the macro is one item there.
pub fn is_macro_internal_slot(tree: &Tree, slot: Slot) -> bool {
    tree.is(slot.owner, AtomType::Macro)
        || (!tree.is(slot.owner, AtomType::MacroArgument) && in_macro_internals(tree, slot.owner))
}

/// The structure a slot belongs to for the user: a macro such as \ket is one structure whose slots are its arguments.
pub fn logical_structure(tree: &Tree, slot: Slot) -> AtomId {
    if tree.is(slot.owner, AtomType::MacroArgument) {
        return enclosing_macro(tree, slot.owner).unwrap_or(slot.owner);
    }
    slot.owner
}

/// The slots of a structure, in keyboard order.
pub fn logical_slots(tree: &Tree, structure: AtomId, fraction_order: FractionOrder) -> Vec<Slot> {
    if tree.is(structure, AtomType::Macro) {
        return children(tree, structure, fraction_order)
            .into_iter()
            .filter(|&a| {
                tree.is(a, AtomType::MacroArgument) && enclosing_macro(tree, a) == Some(structure)
            })
            .map(|a| Slot {
                owner: a,
                key: Branch::Named(BranchName::Body),
            })
            .collect();
    }
    slot_order(tree, structure, fraction_order)
        .into_iter()
        .map(|key| Slot {
            owner: structure,
            key,
        })
        .collect()
}

/// Whether an atom is an item (or the start) of a tensor index string (\tensor's prescripts and indices, \indices'
/// argument): only the indices themselves are edited there.
pub fn in_index_list(tree: &Tree, atom: AtomId) -> bool {
    let Some(owner) = tree.atom(atom).parent else {
        return false;
    };
    if is_index_owner(tree, owner) {
        let key = tree.atom(atom).parent_branch;
        let command = tree.atom(owner).command.as_str();
        return if command == "\\indices" || command == "\\indices*" {
            key == Some(Branch::Named(BranchName::Body))
        } else {
            key == Some(Branch::Named(BranchName::Above))
                || key == Some(Branch::Named(BranchName::Below))
        };
    }
    false
}

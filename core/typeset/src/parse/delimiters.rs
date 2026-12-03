//! Matching delimiters, and the box type TeX gives an atom. Ported from ui/kernel/src/kernel/core/delimiters.ts
//! and core/box.ts.

use super::atom::{AtomId, Tree};
use super::types::{AtomType, BoxType};

pub const RIGHT_DELIM: &[(&str, &str)] = &[
    ("(", ")"),
    ("{", "}"),
    ("[", "]"),
    ("|", "|"),
    ("\\lbrace", "\\rbrace"),
    ("\\lparen", "\\rparen"),
    ("\\{", "\\}"),
    ("\\langle", "\\rangle"),
    ("\\lfloor", "\\rfloor"),
    ("\\lceil", "\\rceil"),
    ("\\vert", "\\vert"),
    ("\\lvert", "\\rvert"),
    ("\\Vert", "\\Vert"),
    ("\\lVert", "\\rVert"),
    ("\\lbrack", "\\rbrack"),
    ("\\ulcorner", "\\urcorner"),
    ("\\llcorner", "\\lrcorner"),
    ("\\lgroup", "\\rgroup"),
    ("\\lmoustache", "\\rmoustache"),
];

/// The closing delimiter matching an opening one.
pub fn right_delim_of(left: &str) -> Option<&'static str> {
    RIGHT_DELIM
        .iter()
        .find(|(l, _)| *l == left)
        .map(|(_, r)| *r)
}

/// The opening delimiter matching a closing one (the last pair wins, as Object.fromEntries does).
pub fn left_delim_of(right: &str) -> Option<&'static str> {
    RIGHT_DELIM
        .iter()
        .rev()
        .find(|(_, r)| *r == right)
        .map(|(l, _)| *l)
}

/// The box type of an atom type (box.ts boxType).
pub fn box_type(t: Option<AtomType>) -> Option<BoxType> {
    Some(match t? {
        AtomType::Mord => "ord",
        AtomType::Mbin => "bin",
        AtomType::Mop => "op",
        AtomType::Mrel => "rel",
        AtomType::Mopen => "open",
        AtomType::Mclose => "close",
        AtomType::Mpunct => "punct",
        AtomType::Minner => "inner",
        AtomType::Spacing => "ignore",
        AtomType::Latex => "latex",
        AtomType::Composition => "inner",
        AtomType::Error => "inner",
        AtomType::Placeholder => "ord",
        _ => return None,
    })
}

/// The box type of a list of atoms: its first and last atoms' if they agree, else 'ord'.
pub fn atoms_box_type(tree: &Tree, atoms: &[AtomId]) -> BoxType {
    let (Some(&first), Some(&last)) = (atoms.first(), atoms.last()) else {
        return "ord";
    };
    match (box_type(tree.type_of(first)), box_type(tree.type_of(last))) {
        (Some(a), Some(b)) if a == b => a,
        _ => "ord",
    }
}

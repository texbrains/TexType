//! The formula's content as the editing model reads and changes it (ui/kernel/src/kernel/editor-model/model-private.ts):
//! the atoms of a range, their LaTeX, removing them. After a change the offsets are read again.

use crate::model::Model;
use typeset::parse::serialize::{serialize_atoms, ToLatexOptions};
use typeset::parse::{AtomId, AtomType};

impl Model {
    /// The atom's descendants without their `first` atoms, first and last in offset order.
    fn non_first_children(&self, atom: AtomId) -> Option<(usize, usize)> {
        let kids: Vec<AtomId> = crate::structures::children(&self.tree, atom, self.fraction_order)
            .into_iter()
            .filter(|&c| !self.tree.is(c, AtomType::First))
            .collect();
        Some((
            self.offset_of(*kids.first()?)?,
            self.offset_of(*kids.last()?)?,
        ))
    }

    /// Whether an atom lies within [first, last] (an atom with children only when its children do).
    fn atom_is_in_range(&self, atom: AtomId, first: usize, last: usize) -> bool {
        let Some(offset) = self.offset_of(atom) else {
            return false;
        };
        if offset < first || offset > last {
            return false;
        }
        let has_children =
            !crate::structures::children(&self.tree, atom, self.fraction_order).is_empty();
        if !has_children {
            return true;
        }
        // an atom whose children are all `first` atoms (an empty structure) is in the range as a whole
        match self.non_first_children(atom) {
            None => true,
            Some((f, l)) => f >= first && f <= last && l >= first && l <= last,
        }
    }

    /// getAtoms(range): the outermost atoms of a range (position `start` to `end`); the whole formula is the root.
    pub fn atoms_in(&self, start: usize, end: usize) -> Vec<AtomId> {
        let (lo, hi) = (start.min(end), start.max(end));
        let first = if lo == 0 { 0 } else { lo + 1 };
        let last = hi;
        if first == 1 && last == self.last_offset() {
            return vec![self.root];
        }
        let found: Vec<AtomId> = (first..=last)
            .filter_map(|i| self.at(i))
            .filter(|&a| self.atom_is_in_range(a, first, last))
            .collect();
        found
            .iter()
            .copied()
            .filter(|&a| {
                let mut p = self.tree.atom(a).parent;
                while let Some(x) = p {
                    if self.atom_is_in_range(x, first, last) {
                        return false;
                    }
                    p = self.tree.atom(x).parent;
                }
                true
            })
            .collect()
    }

    /// The LaTeX of a range (`styles`: with the atoms' styles).
    pub fn latex_of(&self, start: usize, end: usize, styles: bool) -> String {
        let atoms = self.atoms_in(start, end);
        let options = ToLatexOptions {
            skip_styles: !styles,
            ..ToLatexOptions::new("math")
        };
        serialize_atoms(&self.tree, &atoms, &options)
    }

    /// The whole formula's LaTeX (getValue()).
    pub fn latex(&self) -> String {
        serialize_atoms(&self.tree, &[self.root], &ToLatexOptions::new("math"))
    }

    /// extractAtoms: remove the atoms of a range from the tree (the root stays: its children go).
    pub fn extract_atoms(&mut self, start: usize, end: usize) -> Vec<AtomId> {
        let mut result = self.atoms_in(start, end);
        if result.len() == 1
            && self.tree.atom(result[0]).parent.is_none()
            && self.tree.atom(result[0]).is_root
        {
            let root = result[0];
            result = match typeset::parse::atoms::array::array_data(&self.tree, root) {
                Some(data) => data
                    .rows
                    .iter()
                    .flatten()
                    .flatten()
                    .flatten()
                    .copied()
                    .collect(),
                None => self
                    .tree
                    .branch(root, typeset::parse::BranchName::Body)
                    .cloned()
                    .unwrap_or_else(|| {
                        crate::structures::children(&self.tree, root, self.fraction_order)
                    }),
            };
            result.retain(|&x| !self.tree.is(x, AtomType::First));
        }
        for &child in &result {
            if let Some(parent) = self.tree.atom(child).parent {
                self.tree.remove_child(parent, child);
            }
        }
        self.refresh_offsets();
        result
    }

    /// deleteAtoms: remove a range; the caret goes to its start.
    pub fn delete_atoms(&mut self, start: usize, end: usize) {
        self.extract_atoms(start, end);
        let at = start.min(self.last_offset());
        self.set_selection(at, at);
    }
}

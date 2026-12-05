//! Deleting a range as the user does (ui/kernel/src/kernel/editor-model/delete.ts, deleteRange and deleteRangeOnce): an
//! emptied slot keeps its placeholder, a structure whose content went entirely goes, a fraction or box left half empty
//! gives up its rest.

use crate::delete::retains_placeholder;
use crate::editor::Editor;
use crate::structures::{is_placeholder, left_sibling, right_sibling};
use typeset::parse::{AtomId, AtomType, Branch, BranchName, Tree};

impl Editor {
    /// Delete a range as a user's action (deleteRange): an emptied slot keeps its placeholder, a structure whose
    /// content went entirely goes, a fraction or box left half empty gives up its rest.
    pub fn delete_range(&mut self, lo: usize, hi: usize) {
        let result = self.model.atoms_in(lo, hi);
        let tree = &self.model.tree;
        let branch_parent = result.first().and_then(|&a| tree.atom(a).parent);
        let selected_branch = result.first().and_then(|&a| tree.atom(a).parent_branch);
        let slot = result.iter().find_map(|&a| self.live_slot(Some(a)));
        let real = result.iter().any(|&a| {
            !tree.is(a, AtomType::First)
                && !tree.is(a, AtomType::Placeholder)
                && !tree.is(a, AtomType::Prompt)
        });
        if real {
            if let Some(s) = slot {
                self.model.delete_atoms(lo, hi);
                if !self.slot_still_occupied(s.parent, s.branch, s) {
                    self.restore_placeholder(
                        Some(s.parent),
                        Some(s.branch),
                        s.after,
                        true,
                        Some(s),
                    );
                }
                return;
            }
            let all_of_slot = branch_parent.is_some_and(|p| {
                result.iter().all(|&a| {
                    tree.atom(a).parent == Some(p) && tree.atom(a).parent_branch == selected_branch
                }) && typeset::geometry::slot(tree, p, selected_branch.expect("in a slot"))
                    .iter()
                    .all(|&a| tree.is(a, AtomType::First) || result.contains(&a))
            });
            if retains_placeholder(tree, branch_parent, selected_branch) && all_of_slot {
                self.model.delete_atoms(lo, hi);
                self.restore_placeholder(branch_parent, selected_branch, None, false, None);
                return;
            }
        }
        let mut range = (lo, hi);
        if let Some(&first_result) = result.first().filter(|&&a| tree.atom(a).parent.is_some()) {
            let parent = tree.atom(first_result).parent.expect("checked");
            let kids = typeset::geometry::slot(
                tree,
                parent,
                tree.atom(first_result).parent_branch.expect("in a slot"),
            )
            .to_vec();
            let first_child = kids.iter().copied().find(|&a| !tree.is(a, AtomType::First));
            let last_child = *kids.last().expect("atoms");
            let first_selected = if tree.is(first_result, AtomType::First) {
                right_sibling(tree, first_result)
            } else {
                Some(first_result)
            };
            let last_selected = *result.last().expect("atoms");
            // all the children deleted: the structure goes too
            if first_selected == first_child
                && Some(last_selected) == Some(last_child)
                && tree.atom(parent).parent.is_some()
                && !tree.is(parent, AtomType::Prompt)
                && !tree.is(parent, AtomType::MacroArgument)
            {
                let before = left_sibling(tree, parent).and_then(|b| self.model.offset_of(b));
                if let (Some(b), Some(p)) = (before, self.model.offset_of(parent)) {
                    range = (b, p);
                }
            }
            // a placeholder denominator selected: the numerator stays
            if result.len() == 1
                && is_placeholder(tree, first_result)
                && tree.is(parent, AtomType::Genfrac)
            {
                let genfrac = parent;
                let keep = if tree.atom(first_result).parent_branch
                    == Some(Branch::Named(BranchName::Below))
                {
                    BranchName::Above
                } else {
                    BranchName::Below
                };
                let before = left_sibling(tree, genfrac).expect("an item follows an atom");
                let pos = self.offset(before);
                let tree = &mut self.model.tree;
                let numer = tree.remove_branch(genfrac, keep);
                let gp = tree.atom(genfrac).parent.expect("in a slot");
                if !(numer.len() == 1 && tree.is(numer[0], AtomType::Placeholder)) {
                    let last = tree.add_children_after(gp, &numer, genfrac);
                    tree.remove_child(gp, genfrac);
                    let o = self.offset(last.expect("atoms"));
                    self.go(o);
                } else {
                    tree.remove_child(gp, genfrac);
                    self.go(pos);
                }
                return;
            }
        }
        // the structures the deletion reaches into
        let special = |tree: &Tree, p: AtomId| {
            matches!(
                tree.atom(p).type_,
                Some(
                    AtomType::Surd
                        | AtomType::Box
                        | AtomType::Enclose
                        | AtomType::LeftRight
                        | AtomType::Genfrac
                        | AtomType::Overunder
                )
            ) && tree.atom(p).parent.is_some()
        };
        let tree = &self.model.tree;
        let ancestors = |a: AtomId| {
            let mut out = Vec::new();
            let mut p = tree.atom(a).parent;
            while let Some(x) = p {
                if special(tree, x) {
                    out.push(x);
                }
                p = tree.atom(x).parent;
            }
            out
        };
        let mut info: Vec<(AtomId, bool, bool)> = Vec::new();
        if let (Some(&start), Some(&end)) = (result.first(), result.last()) {
            let (sa, ea) = (ancestors(start), ancestors(end));
            for &a in &result {
                let mut p = tree.atom(a).parent;
                while let Some(x) = p {
                    if special(tree, x) {
                        if !info.iter().any(|(s, _, _)| *s == x) {
                            info.push((x, sa.contains(&x), ea.contains(&x)));
                        }
                        break;
                    }
                    p = tree.atom(x).parent;
                }
            }
        }
        let start_pos = range.0.min(range.1);
        self.model.delete_atoms(range.0, range.1);
        for (atom, contains_start, contains_end) in info.clone() {
            let tree = &self.model.tree;
            let Some(parent) = tree.atom(atom).parent else {
                continue;
            };
            let crossing = contains_start != contains_end;
            let empty = |b: BranchName| {
                tree.branch(atom, b).is_none_or(|l| {
                    l.is_empty() || (l.len() == 1 && tree.is(l[0], AtomType::Placeholder))
                })
            };
            let remove_hoisting = |e: &mut Editor, hoist: Option<BranchName>| {
                let before = left_sibling(&e.model.tree, atom).expect("an item follows an atom");
                let pos = e.offset(before);
                if let Some(b) = hoist {
                    let content = e.model.tree.remove_branch(atom, b);
                    if !content.is_empty() {
                        e.model.tree.add_children_after(parent, &content, atom);
                    }
                }
                e.model.tree.remove_child(parent, atom);
                e.go(pos);
            };
            if matches!(
                tree.atom(atom).type_,
                Some(AtomType::Surd | AtomType::Box | AtomType::Enclose | AtomType::LeftRight)
            ) {
                let body = tree.branch(atom, BranchName::Body);
                let body_empty = body.is_none_or(|b| {
                    b.is_empty() || (b.len() == 1 && tree.is(b[0], AtomType::Placeholder))
                });
                if body_empty {
                    remove_hoisting(self, None);
                } else if crossing && !contains_start && contains_end {
                    remove_hoisting(self, Some(BranchName::Body));
                }
                continue;
            }
            if tree.is(atom, AtomType::Genfrac) {
                let (above, below) = (empty(BranchName::Above), empty(BranchName::Below));
                if above && below {
                    remove_hoisting(self, None);
                } else if above {
                    remove_hoisting(self, Some(BranchName::Below));
                } else if below || (crossing && !contains_start && contains_end) {
                    remove_hoisting(self, Some(BranchName::Above));
                }
            }
        }
        if info.is_empty() {
            self.go(start_pos);
        }
    }
}

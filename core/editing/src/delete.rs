//! Backspace and Delete (ui/kernel/src/kernel/editor-model/delete.ts): one item, or the rule of the structure at the
//! caret (a fraction, a root, a fence, a box, scripts, a big operator's limits), or the selection; a slot emptied by a
//! deletion keeps its empty slot.

use crate::editor::{is_accent_source, Editor};
use crate::navigation::go_to_stop;
use crate::structures::{is_first_sibling, is_last_sibling, left_sibling, right_sibling};
use typeset::parse::atoms::placeholder::new_placeholder;
use typeset::parse::{AtomId, AtomKind, AtomType, Branch, BranchName, Tree};

/// Which way a deletion goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Toward {
    Back,
    Forward,
}

/// The slot an inserted structure fills, and the atom it follows there (KernelStructuralSlot).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StructuralSlot {
    pub parent: AtomId,
    pub branch: Branch,
    pub after: Option<AtomId>,
}

/// The slot an atom stands in, after its left neighbour (kernelFreshStructuralSlot).
pub(crate) fn fresh_slot(tree: &Tree, atom: AtomId) -> Option<StructuralSlot> {
    let a = tree.atom(atom);
    Some(StructuralSlot {
        parent: a.parent?,
        branch: a.parent_branch?,
        after: left_sibling(tree, atom),
    })
}

fn named(tree: &Tree, atom: AtomId, b: BranchName) -> Option<Vec<AtomId>> {
    tree.branch(atom, b).cloned()
}

pub(crate) fn branch_is_empty(tree: &Tree, atom: AtomId, branch: Branch) -> bool {
    match branch {
        Branch::Named(b) => tree.has_empty_branch(atom, b),
        Branch::Cell(..) => typeset::geometry::slot(tree, atom, branch).len() <= 1,
    }
}

fn has_children(tree: &Tree, atom: AtomId) -> bool {
    BranchName::ALL
        .iter()
        .any(|&b| tree.branch(atom, b).is_some_and(|l| !l.is_empty()))
}

/// The slots of a structure where an emptied slot keeps its empty-slot marker (kernelShouldRetainStructuralPlaceholder).
pub fn retains_placeholder(tree: &Tree, parent: Option<AtomId>, branch: Option<Branch>) -> bool {
    let (Some(parent), Some(branch)) = (parent, branch) else {
        return false;
    };
    if tree.is(parent, AtomType::Root) {
        return false;
    }
    let t = tree.atom(parent).type_;
    match branch {
        Branch::Cell(..) => t == Some(AtomType::Array),
        Branch::Named(BranchName::Superscript | BranchName::Subscript) => true,
        Branch::Named(BranchName::Body) => {
            matches!(
                t,
                Some(
                    AtomType::Surd
                        | AtomType::Accent
                        | AtomType::Box
                        | AtomType::Enclose
                        | AtomType::LeftRight
                        | AtomType::Overunder
                        | AtomType::MacroArgument
                )
            ) || is_accent_source(&tree.atom(parent).command)
        }
        Branch::Named(BranchName::Above | BranchName::Below) => {
            matches!(
                t,
                Some(AtomType::Genfrac | AtomType::Overunder | AtomType::Surd)
            )
        }
    }
}

/// A big operator whose limits belong to it (kernelOwnsScriptStructure).
fn owns_scripts(tree: &Tree, atom: Option<AtomId>) -> bool {
    let Some(atom) = atom else { return false };
    if tree.atom(atom).parent.is_none() {
        return false;
    }
    if tree.is(atom, AtomType::ExtensibleSymbol) {
        return true;
    }
    tree.is(atom, AtomType::Operator)
        && tree.atom(atom).subsup_placement != Some(typeset::parse::types::Limits::Adjacent)
}

/// A limit holding nothing the user typed (a template's `=` is not content).
fn script_blank(tree: &Tree, atom: AtomId, b: BranchName) -> bool {
    tree.branch(atom, b).is_none_or(|l| {
        l.iter().all(|&c| {
            tree.is(c, AtomType::First)
                || tree.is(c, AtomType::Placeholder)
                || (tree.is(c, AtomType::Mrel) && tree.atom(c).value.as_deref() == Some("="))
        })
    })
}

fn scripts_blank(tree: &Tree, atom: AtomId) -> bool {
    script_blank(tree, atom, BranchName::Subscript)
        && script_blank(tree, atom, BranchName::Superscript)
}

/// A typed accent with content and no scripts (kernelFilledAccent).
fn filled_accent(tree: &Tree, atom: AtomId) -> bool {
    if !is_accent_source(&tree.atom(atom).command) {
        return false;
    }
    if !tree.has_empty_branch(atom, BranchName::Superscript)
        || !tree.has_empty_branch(atom, BranchName::Subscript)
    {
        return false;
    }
    tree.branch(atom, BranchName::Body).is_some_and(|b| {
        b.iter()
            .any(|&i| !tree.is(i, AtomType::First) && !tree.is(i, AtomType::Placeholder))
    })
}

fn delims(tree: &Tree, atom: AtomId) -> Option<(Option<String>, Option<String>)> {
    match &tree.atom(atom).kind {
        AtomKind::LeftRight {
            left_delim,
            right_delim,
            ..
        } => Some((left_delim.clone(), right_delim.clone())),
        _ => None,
    }
}

impl Editor {
    pub(crate) fn go(&mut self, offset: usize) {
        self.model.refresh_offsets();
        let o = offset.min(self.model.last_offset());
        self.model.set_selection(o, o);
    }

    pub(crate) fn offset(&mut self, atom: AtomId) -> usize {
        self.model.refresh_offsets();
        self.model.offset_of(atom).expect("an atom of the model")
    }

    /// The slot an atom was inserted into, while it is still there (kernelLiveStructuralSlot).
    pub(crate) fn live_slot(&self, atom: Option<AtomId>) -> Option<StructuralSlot> {
        let atom = atom?;
        let slot = *self.slots.get(&atom)?;
        let at = self.model.tree.atom(atom);
        (at.parent == Some(slot.parent) && at.parent_branch == Some(slot.branch)).then_some(slot)
    }

    pub(crate) fn slot_still_occupied(
        &self,
        parent: AtomId,
        branch: Branch,
        slot: StructuralSlot,
    ) -> bool {
        typeset::geometry::slot(&self.model.tree, parent, branch)
            .iter()
            .any(|&a| {
                !self.model.tree.is(a, AtomType::First) && self.live_slot(Some(a)) == Some(slot)
            })
    }

    /// An emptied slot gets its placeholder back, the caret in it (kernelRestoreStructuralPlaceholder).
    pub(crate) fn restore_placeholder(
        &mut self,
        parent: Option<AtomId>,
        branch: Option<Branch>,
        after: Option<AtomId>,
        force: bool,
        slot: Option<StructuralSlot>,
    ) -> bool {
        if !force && !retains_placeholder(&self.model.tree, parent, branch) {
            return false;
        }
        let (Some(parent), Some(branch)) = (parent, branch) else {
            return false;
        };
        if !force && !branch_is_empty(&self.model.tree, parent, branch) {
            return false;
        }
        let placeholder = new_placeholder(&mut self.model.tree, None, None);
        if let Some(s) = slot {
            self.slots.insert(placeholder, s);
        }
        let tree = &mut self.model.tree;
        match after.filter(|&a| tree.atom(a).parent == Some(parent)) {
            Some(a) => {
                tree.add_children_after(parent, &[placeholder], a);
            }
            None => match branch {
                Branch::Named(b) => tree.add_child(parent, placeholder, b),
                Branch::Cell(..) => {
                    let first = typeset::geometry::slot(tree, parent, branch)[0];
                    tree.add_children_after(parent, &[placeholder], first);
                }
            },
        }
        let o = self.offset(placeholder);
        go_to_stop(&mut self.model, o);
        true
    }

    fn remove_script_structure(&mut self, atom: AtomId) {
        let tree = &mut self.model.tree;
        let parent = tree.atom(atom).parent.expect("in a slot");
        let branch = tree.atom(atom).parent_branch;
        let previous = left_sibling(tree, atom).expect("an item follows an atom");
        let body = right_sibling(tree, atom);
        tree.remove_child(parent, atom);
        if let Some(b) = body.filter(|&b| tree.is(b, AtomType::Placeholder)) {
            tree.remove_child(parent, b);
        }
        let o = self.offset(previous);
        self.go(o);
        self.restore_placeholder(Some(parent), branch, None, false, None);
    }

    /// The big operator Backspace removes at once (kernelScriptStructureToRemove).
    fn script_structure_to_remove(&self) -> Option<AtomId> {
        let m = &self.model;
        let (start, end) = m.range();
        let selected = m.at(end)?;
        if end != start
            && owns_scripts(&m.tree, Some(selected))
            && left_sibling(&m.tree, selected).and_then(|l| m.offset_of(l)) == Some(start)
        {
            return Some(selected);
        }
        if end != start && !(end == start + 1 && m.tree.is(selected, AtomType::Placeholder)) {
            return None;
        }
        let owner = m.tree.atom(selected).parent;
        if !matches!(
            m.tree.atom(selected).parent_branch,
            Some(Branch::Named(
                BranchName::Subscript | BranchName::Superscript
            ))
        ) {
            return None;
        }
        if !owns_scripts(&m.tree, owner) || !scripts_blank(&m.tree, owner?) {
            return None;
        }
        owner
    }

    /// A filled big operator whose first slot of a limit holds the selected placeholder (kernelScriptStructureToSelect).
    fn script_structure_to_select(&self) -> Option<AtomId> {
        let m = &self.model;
        let (start, end) = m.range();
        let node = m.at(end)?;
        if end != start + 1
            || !m.tree.is(node, AtomType::Placeholder)
            || !left_sibling(&m.tree, node).is_some_and(|l| m.tree.is(l, AtomType::First))
        {
            return None;
        }
        if !matches!(
            m.tree.atom(node).parent_branch,
            Some(Branch::Named(
                BranchName::Subscript | BranchName::Superscript
            ))
        ) {
            return None;
        }
        let parent = m.tree.atom(node).parent;
        owns_scripts(&m.tree, parent).then_some(parent?)
    }

    fn delete_selected_script_structure(&mut self) -> bool {
        let structure = self.script_structure_to_remove();
        let filled = if structure.is_some() {
            None
        } else {
            self.script_structure_to_select()
        };
        if let Some(f) = filled {
            let before = left_sibling(&self.model.tree, f).expect("an item follows an atom");
            let (b, a) = (self.offset(before), self.offset(f));
            self.model.set_selection(b, a);
            return true;
        }
        let Some(s) = structure else { return false };
        self.remove_script_structure(s);
        true
    }

    fn take_back_accent_content(&mut self, accent: AtomId, toward: Toward) {
        let tree = &mut self.model.tree;
        let items = tree.branch_atoms(accent, BranchName::Body);
        let item = if toward == Toward::Back {
            *items.last().expect("content")
        } else {
            items[0]
        };
        tree.remove_child(accent, item);
        let target = if items.len() == 1 {
            tree.branch(accent, BranchName::Body).expect("a body")[0]
        } else if toward == Toward::Back {
            accent
        } else {
            left_sibling(tree, accent).expect("an item follows an atom")
        };
        let o = self.offset(target);
        self.go(o);
    }

    /// The rule of a structure at the caret (onDelete); `branch`: deleting at the edge of that slot of `atom`.
    fn on_delete(&mut self, toward: Toward, atom: AtomId, branch: Option<Branch>) -> bool {
        let back = toward == Toward::Back;
        let forward = !back;
        let tree = &self.model.tree;
        let parent = tree.atom(atom).parent;
        let body = Some(Branch::Named(BranchName::Body));
        // \left...\right
        if let (Some(parent), Some((left, right))) = (parent, delims(tree, atom)) {
            let at_start = (branch.is_none() && forward) || (branch == body && back);
            let edge = if at_start {
                *tree
                    .branch(atom, BranchName::Body)
                    .expect("a body")
                    .first()
                    .expect("atoms")
            } else {
                *tree
                    .branch(atom, BranchName::Body)
                    .expect("a body")
                    .last()
                    .expect("atoms")
            };
            let mut pos = self.offset(edge);
            let tree = &mut self.model.tree;
            let other_open = |d: &Option<String>| matches!(d.as_deref(), Some("?") | Some("."));
            let set = |tree: &mut Tree, left_side: bool| {
                if let AtomKind::LeftRight {
                    left_delim,
                    right_delim,
                    ..
                } = &mut tree.atom_mut(atom).kind
                {
                    if left_side {
                        *left_delim = Some(".".into());
                    } else {
                        *right_delim = Some(".".into());
                    }
                }
                tree.set_dirty(atom);
            };
            let keep = if at_start {
                !other_open(&right)
            } else {
                !other_open(&left)
            };
            if keep {
                set(tree, at_start);
            } else {
                let content = tree.remove_branch(atom, BranchName::Body);
                tree.add_children_after(parent, &content, atom);
                tree.remove_child(parent, atom);
                pos = pos.saturating_sub(1);
            }
            self.go(pos);
            return true;
        }
        // a square root
        if let Some(parent) = parent.filter(|_| tree.is(atom, AtomType::Surd)) {
            if (forward && branch.is_none()) || (back && branch == body) {
                let before = left_sibling(tree, atom).expect("an item follows an atom");
                let tree = &mut self.model.tree;
                if has_children(tree, atom) {
                    let content = tree.remove_branch(atom, BranchName::Body);
                    tree.add_children_after(parent, &content, atom);
                }
                tree.remove_child(parent, atom);
                let o = self.offset(before);
                self.go(o);
            } else if forward && branch == body {
                let o = self.offset(atom);
                self.go(o);
            } else if branch.is_none() && back {
                if has_children(tree, atom) {
                    let last = *crate::structures::children(tree, atom, self.model.fraction_order)
                        .last()
                        .expect("children");
                    let o = self.offset(last);
                    self.go(o);
                } else {
                    let o = self.offset(atom).saturating_sub(1);
                    self.model.tree.remove_child(parent, atom);
                    self.go(o);
                }
            } else if branch == Some(Branch::Named(BranchName::Above)) {
                if self.model.tree.has_empty_branch(atom, BranchName::Above) {
                    self.model.tree.remove_branch(atom, BranchName::Above);
                }
                if back {
                    let before =
                        left_sibling(&self.model.tree, atom).expect("an item follows an atom");
                    let o = self.offset(before);
                    self.go(o);
                } else {
                    let first = self
                        .model
                        .tree
                        .branch(atom, BranchName::Body)
                        .expect("a body")[0];
                    let o = self.offset(first);
                    self.go(o);
                }
            }
            return true;
        }
        // \boxed, \fbox, \cancel: the content stays, the box goes
        if let Some(parent) =
            parent.filter(|_| tree.is(atom, AtomType::Box) || tree.is(atom, AtomType::Enclose))
        {
            let pos = if (branch.is_some() && back) || (branch.is_none() && forward) {
                left_sibling(tree, atom).expect("an item follows an atom")
            } else {
                *crate::structures::children(tree, atom, self.model.fraction_order)
                    .last()
                    .unwrap_or(&atom)
            };
            let tree = &mut self.model.tree;
            let content = tree.remove_branch(atom, BranchName::Body);
            tree.add_children_after(parent, &content, atom);
            tree.remove_child(parent, atom);
            let o = self.offset(pos);
            self.go(o);
            return true;
        }
        // fractions and over/under
        if tree.is(atom, AtomType::Genfrac) || tree.is(atom, AtomType::Overunder) {
            let Some(branch) = branch else {
                if tree.is(atom, AtomType::Overunder)
                    && tree.has_empty_branch(atom, BranchName::Body)
                {
                    return false;
                }
                if tree.is(atom, AtomType::Genfrac)
                    && tree.has_empty_branch(atom, BranchName::Below)
                    && tree.has_empty_branch(atom, BranchName::Above)
                {
                    return false;
                }
                let kids = crate::structures::children(tree, atom, self.model.fraction_order);
                let target = if forward {
                    kids[0]
                } else {
                    *kids.last().expect("children")
                };
                let o = self.offset(target);
                self.go(o);
                return true;
            };
            let first_branch = match self.model.fraction_order {
                crate::structures::FractionOrder::NumeratorDenominator => BranchName::Above,
                crate::structures::FractionOrder::DenominatorNumerator => BranchName::Below,
            };
            let second_branch = if first_branch == BranchName::Above {
                BranchName::Below
            } else {
                BranchName::Above
            };
            if let Some(parent) = parent {
                if (forward && branch == Branch::Named(first_branch))
                    || (back && branch == Branch::Named(second_branch))
                {
                    let tree = &mut self.model.tree;
                    let first = tree.remove_branch(atom, first_branch);
                    let second = tree.remove_branch(atom, second_branch);
                    let all: Vec<AtomId> = first.iter().chain(&second).copied().collect();
                    tree.add_children_after(parent, &all, atom);
                    tree.remove_child(parent, atom);
                    let target = if let Some(&l) = first.last() {
                        l
                    } else {
                        second[0]
                    };
                    let o = self.offset(target);
                    self.go(o);
                    return true;
                }
            }
            let target = if back {
                left_sibling(&self.model.tree, atom).expect("an item follows an atom")
            } else {
                atom
            };
            let o = self.offset(target);
            self.go(o);
            return true;
        }
        if tree.is(atom, AtomType::ExtensibleSymbol)
            || tree.is(atom, AtomType::Subsup)
            || tree.is(atom, AtomType::Operator)
        {
            let sub = named(tree, atom, BranchName::Subscript);
            let sup = named(tree, atom, BranchName::Superscript);
            let Some(branch) = branch else {
                if forward {
                    return false;
                }
                if sub.is_some() || sup.is_some() {
                    let pos = sup
                        .as_ref()
                        .and_then(|s| s.last().copied())
                        .or_else(|| sub.as_ref().and_then(|s| s.last().copied()));
                    if let Some(p) = pos {
                        let o = self.offset(p);
                        self.go(o);
                    }
                    return true;
                }
                return false;
            };
            if back
                && owns_scripts(tree, Some(atom))
                && (branch == Branch::Named(BranchName::Subscript)
                    || (branch == Branch::Named(BranchName::Superscript) && sub.is_none()))
            {
                if scripts_blank(tree, atom) {
                    self.remove_script_structure(atom);
                    return true;
                }
                let before = left_sibling(tree, atom).expect("an item follows an atom");
                let (b, a) = (self.offset(before), self.offset(atom));
                self.model.set_selection(b, a);
                return true;
            }
            let first_child_offset = |e: &mut Editor| {
                let kids = crate::structures::children(&e.model.tree, atom, e.model.fraction_order);
                e.offset(kids[0])
            };
            if !has_children(tree, atom) && tree.is(atom, AtomType::Subsup) {
                let at = self.offset(atom);
                let pos = if forward { at } else { at.saturating_sub(1) };
                let p = self.model.tree.atom(atom).parent.expect("in a slot");
                self.model.tree.remove_child(p, atom);
                self.go(pos);
                return true;
            }
            if branch_is_empty(tree, atom, branch) {
                if let Branch::Named(b) = branch {
                    self.model.tree.remove_branch(atom, b);
                }
                let tree = &self.model.tree;
                let sub = named(tree, atom, BranchName::Subscript);
                let sup = named(tree, atom, BranchName::Superscript);
                if tree.is(atom, AtomType::Subsup) && sub.is_none() && sup.is_none() {
                    let at = self.offset(atom);
                    let pos = if forward { at } else { at.saturating_sub(1) };
                    let p = self.model.tree.atom(atom).parent.expect("in a slot");
                    self.model.tree.remove_child(p, atom);
                    self.go(pos);
                    return true;
                }
                // an operator left without limits keeps the caret right after it
                if !tree.is(atom, AtomType::Subsup) && sub.is_none() && sup.is_none() {
                    let o = self.offset(atom);
                    self.go(o);
                    return true;
                }
                let o = if branch == Branch::Named(BranchName::Subscript) && back {
                    first_child_offset(self) - 1
                } else if branch == Branch::Named(BranchName::Superscript) && back {
                    match sub.as_ref().and_then(|s| s.last().copied()) {
                        Some(l) => self.offset(l),
                        None => first_child_offset(self) - 1,
                    }
                } else {
                    self.offset(atom)
                };
                self.go(o);
                return true;
            }
            let o = match branch {
                Branch::Named(BranchName::Subscript) => {
                    if back {
                        first_child_offset(self) - 1
                    } else if let Some(s) = sup {
                        self.offset(s[0])
                    } else {
                        self.offset(atom)
                    }
                }
                Branch::Named(BranchName::Superscript) => {
                    if back {
                        match sub.as_ref().and_then(|s| s.last().copied()) {
                            Some(l) => self.offset(l),
                            None => first_child_offset(self) - 1,
                        }
                    } else {
                        self.offset(atom)
                    }
                }
                _ => return true,
            };
            self.go(o);
            return true;
        }
        let tree = &self.model.tree;
        // deleting the content of a numerator or denominator leaves its empty slot
        if let Some(p) = parent.filter(|&p| tree.is(p, AtomType::Genfrac)) {
            if branch.is_none() && !tree.is(atom, AtomType::First) {
                if !tree.is(atom, AtomType::Placeholder) && !tree.is(atom, AtomType::Prompt) {
                    let target_branch = tree.atom(atom).parent_branch;
                    let previous = left_sibling(tree, atom).expect("an item follows an atom");
                    self.model.tree.remove_child(p, atom);
                    let o = self.offset(previous);
                    self.go(o);
                    self.restore_placeholder(Some(p), target_branch, None, false, None);
                    return true;
                }
                let previous = left_sibling(tree, atom).expect("an item follows an atom");
                let mut pos = self.offset(previous);
                self.model.tree.remove_child(p, atom);
                let tree = &self.model.tree;
                if tree.has_empty_branch(p, BranchName::Above)
                    && tree.has_empty_branch(p, BranchName::Below)
                {
                    let before = left_sibling(tree, p).expect("an item follows an atom");
                    pos = self.offset(before);
                    let gp = self
                        .model
                        .tree
                        .atom(p)
                        .parent
                        .expect("a fraction in a slot");
                    self.model.tree.remove_child(gp, p);
                }
                self.go(pos);
                return true;
            }
        }
        // in the scripts of \ln or \log: removing one removes the function
        if back
            && parent.is_some_and(|p| matches!(tree.atom(p).command.as_str(), "\\ln" | "\\log"))
            && tree.atom(atom).parent_branch != body
        {
            let p = parent.expect("checked");
            let before = left_sibling(tree, p).expect("an item follows an atom");
            let pos = self.offset(before);
            let gp = self.model.tree.atom(p).parent.expect("in a slot");
            self.model.tree.remove_child(gp, p);
            self.go(pos);
            return true;
        }
        false
    }

    /// After an item was removed from a slot: an emptied LaTeX group goes, an emptied slot gets its placeholder.
    fn after_removal(
        &mut self,
        target: AtomId,
        parent: AtomId,
        branch: Option<Branch>,
        left: Option<AtomId>,
        slot: Option<StructuralSlot>,
    ) {
        let tree = &self.model.tree;
        let placeholder_like =
            tree.is(target, AtomType::Placeholder) || tree.is(target, AtomType::Prompt);
        if tree.is(parent, AtomType::LatexGroup) && tree.has_empty_branch(parent, BranchName::Body)
        {
            let structural_parent = tree.atom(parent).parent;
            let structural_branch = tree.atom(parent).parent_branch;
            let before = left_sibling(tree, parent).expect("a group follows an atom");
            let pos = self.offset(before);
            if let Some(sp) = structural_parent {
                self.model.tree.remove_child(sp, parent);
            }
            self.go(pos);
            if !placeholder_like {
                self.restore_placeholder(structural_parent, structural_branch, None, false, None);
            }
        } else if !placeholder_like && slot.is_some() {
            let s = slot.expect("checked");
            if !self.slot_still_occupied(parent, branch.expect("in a slot"), s) {
                self.restore_placeholder(Some(parent), branch, left, true, Some(s));
            }
        } else if !placeholder_like {
            self.restore_placeholder(Some(parent), branch, None, false, None);
        }
    }

    /// An empty source shell (`\hat{}` with the caret between its braces) goes whole (kernelDeleteEmptySourceShell).
    fn delete_empty_shell(&mut self) -> bool {
        if self.source_wrapper.is_none()
            || !self.model.selection_is_collapsed()
            || !self.caret_in_wrapper()
        {
            return false;
        }
        if self.wrapper_content().as_deref() != Some("") {
            return false;
        }
        self.cancel_source_wrapper(false)
    }

    /// Backspace (deleteBackward): an empty shell or an empty row goes whole; a typed accent emptied by the deletion
    /// opens as its shell again.
    pub fn delete_backward(&mut self) {
        if self.delete_empty_shell() || crate::arrays::delete_empty_row(&mut self.model, false) {
            self.relayout();
            return;
        }
        self.delete_backward_once();
        self.reopen_emptied_wrapper();
        self.relayout();
    }

    /// Delete (deleteForward), with the same rules.
    pub fn delete_forward(&mut self) {
        if self.delete_empty_shell() || crate::arrays::delete_empty_row(&mut self.model, true) {
            self.relayout();
            return;
        }
        self.delete_forward_once();
        self.reopen_emptied_wrapper();
        self.relayout();
    }

    fn delete_backward_once(&mut self) {
        if !self.model.selection_is_collapsed() {
            if !self.delete_selected_script_structure() {
                let (lo, hi) = self.model.range();
                self.delete_range(lo, hi);
            }
            self.relayout();
            return;
        }
        if let Some(s) = self.script_structure_to_remove() {
            self.remove_script_structure(s);
            self.relayout();
            return;
        }
        let mut target = self.model.at(self.model.position());
        if let Some(t) = target.filter(|&t| filled_accent(&self.model.tree, t)) {
            self.take_back_accent_content(t, Toward::Back);
            self.relayout();
            return;
        }
        if let Some(t) = target {
            if self.on_delete(Toward::Back, t, None) {
                self.relayout();
                return;
            }
        }
        if let Some(t) = target.filter(|&t| is_first_sibling(&self.model.tree, t)) {
            let at = self.model.tree.atom(t);
            if let (Some(p), Some(b)) = (at.parent, at.parent_branch) {
                if self.on_delete(Toward::Back, p, Some(b)) {
                    self.relayout();
                    return;
                }
            }
            target = None;
        }
        let Some(target) = target else { return };
        let tree = &self.model.tree;
        let parent = tree.atom(target).parent.expect("in a slot");
        let branch = tree.atom(target).parent_branch;
        let left = left_sibling(tree, target);
        let slot = self.live_slot(Some(target));
        let o = self.offset(left.expect("an item follows an atom"));
        self.model.tree.remove_child(parent, target);
        self.go(o);
        self.after_removal(target, parent, branch, left, slot);
        self.relayout();
    }

    fn delete_forward_once(&mut self) {
        if !self.model.selection_is_collapsed() {
            let (lo, hi) = self.model.range();
            self.delete_range(lo, hi);
            self.relayout();
            return;
        }
        let here = self.model.at(self.model.position()).expect("an atom");
        let target = right_sibling(&self.model.tree, here);
        if let Some(t) = target.filter(|&t| filled_accent(&self.model.tree, t)) {
            self.take_back_accent_content(t, Toward::Forward);
            self.relayout();
            return;
        }
        if let Some(t) = target {
            if self.on_delete(Toward::Forward, t, None) {
                self.relayout();
                return;
            }
        }
        let tree = &self.model.tree;
        // at the end of a slot: the rule of the structure it belongs to
        if target.is_none() && is_last_sibling(tree, here) {
            let at = tree.atom(here);
            if let (Some(p), Some(b)) = (at.parent, at.parent_branch) {
                if self.on_delete(Toward::Forward, p, Some(b)) {
                    self.relayout();
                    return;
                }
            }
        }
        let Some(target) = target else { return };
        if self.model.position() == self.model.last_offset() {
            return;
        }
        let tree = &self.model.tree;
        let parent = tree.atom(target).parent.expect("in a slot");
        let branch = tree.atom(target).parent_branch;
        let left = left_sibling(tree, target);
        let slot = self.live_slot(Some(target));
        self.model.tree.remove_child(parent, target);
        self.model.refresh_offsets();
        // scripts of the removed atom go with it
        loop {
            let here = self.model.at(self.model.position());
            let sibling = here
                .and_then(|h| right_sibling(&self.model.tree, h))
                .filter(|&s| self.model.tree.is(s, AtomType::Subsup));
            let Some(s) = sibling else { break };
            let p = self.model.tree.atom(s).parent.expect("in a slot");
            self.model.tree.remove_child(p, s);
            self.model.refresh_offsets();
        }
        self.after_removal(target, parent, branch, left, slot);
        self.relayout();
    }
}

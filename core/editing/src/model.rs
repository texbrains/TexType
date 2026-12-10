//! The formula being edited: its atoms in offset order, the selection and the caret's level, and the geometry of its
//! last layout. A stop is an offset: the place after the atom at that offset (a slot's start is the offset of its
//! "first" atom). The selection is the editing model's (ui/kernel/src/kernel/editor-model/model-private.ts): an anchor
//! and a position, normalised to a range that takes a base's attached scripts along.

use crate::structures::{self, FractionOrder};
use typeset::geometry::{build_editor_geometry, EditorGeometry, GeometryModel};
use typeset::parse::{AtomId, AtomType, BranchName, Tree};
use typeset::render::{editor_layout_tree, parse_for_editor, EngineSvgOptions};
use typeset::view::View;

/// The input mode at the caret.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Math,
    Text,
    /// a command being typed in the LaTeX box
    Latex,
}

/// A selection that grew from a stop to a whole structure shrinks back into the slot it started in: the stop it
/// started from, kept while the selection is the one set from it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Started {
    pub anchor: usize,
    pub lo: usize,
    pub hi: usize,
}

/// The content and selection to come back to (getState): an inline shortcut's start, an undo step.
#[derive(Clone)]
pub struct State {
    tree: Tree,
    root: AtomId,
    anchor: usize,
    position: usize,
}

pub struct Model {
    pub tree: Tree,
    /// the model's root: the formula's root atom, or a root environment (align, gather, ...) itself
    pub root: AtomId,
    atoms: Vec<AtomId>,
    anchor: usize,
    position: usize,
    /// the selection's range, lowest offset first
    range: (usize, usize),
    pub fraction_order: FractionOrder,
    /// the way of standing at the caret's stop (CaretGeometry::levels), for the offset it was set at
    pub(crate) caret_level: Option<(usize, usize)>,
    pub(crate) started: Option<Started>,
    /// the geometry of the last layout
    pub geometry: Option<EditorGeometry>,
    /// what the last layout draws
    pub view: Option<View>,
    /// the x (sp) of the explicit alignment markers on the formula's main row, in the last layout
    pub align_markers: Vec<f64>,
    /// which tree this is: a new one whenever the tree is replaced (a new model, a state come back to), so an atom
    /// kept from before is only looked up in the tree it came from
    pub(crate) generation: u64,
}

/// A generation no other tree has had.
fn next_generation() -> u64 {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}

impl GeometryModel for Model {
    fn at(&self, offset: usize) -> Option<AtomId> {
        self.atoms.get(offset).copied()
    }
    fn last_offset(&self) -> usize {
        self.last_offset()
    }
}

impl Model {
    /// The model of a parsed formula (core/typeset's parse): a formula that is one root environment is that
    /// environment, as the editor's field takes it.
    pub fn new(mut tree: Tree, fraction_order: FractionOrder) -> Model {
        let body: Vec<AtomId> = tree
            .branch(tree.root, BranchName::Body)
            .map(|b| {
                b.iter()
                    .copied()
                    .filter(|&a| !tree.is(a, AtomType::First))
                    .collect()
            })
            .unwrap_or_default();
        let mut root = tree.root;
        if body.len() == 1 && tree.atom(body[0]).is_root {
            root = body[0];
            tree.atom_mut(root).parent = None;
            tree.atom_mut(root).parent_branch = None;
            tree.root = root;
        }
        let atoms = structures::children(&tree, root, fraction_order);
        Model {
            tree,
            root,
            atoms,
            anchor: 0,
            position: 0,
            range: (0, 0),
            fraction_order,
            caret_level: None,
            started: None,
            geometry: None,
            view: None,
            align_markers: Vec::new(),
            generation: next_generation(),
        }
    }

    /// The model of a formula's LaTeX, read as an editor's field reads it.
    pub fn from_latex(latex: &str, fraction_order: FractionOrder) -> Result<Model, String> {
        Ok(Model::new(parse_for_editor(latex)?, fraction_order))
    }

    /// Lay the formula out as the editor does and keep its geometry (caret stops, markers, regions).
    pub fn lay_out(&mut self, opts: &EngineSvgOptions) -> Result<(), String> {
        let (geometry, view, markers) = editor_layout_tree(&self.tree, opts, |laid| {
            let geometry = build_editor_geometry(
                self,
                &laid.geometry,
                laid.caret,
                laid.align_markers.is_empty(),
            );
            (geometry, laid.view.clone(), laid.align_markers.clone())
        })?;
        self.geometry = Some(geometry);
        self.view = Some(view);
        self.align_markers = markers;
        Ok(())
    }

    /// Read the atoms' order again (after the formula changed).
    pub fn state(&self) -> State {
        State {
            tree: self.tree.clone(),
            root: self.root,
            anchor: self.anchor,
            position: self.position,
        }
    }

    /// Come back to a state (setState).
    pub fn set_state(&mut self, state: &State) {
        self.tree = state.tree.clone();
        self.root = state.root;
        self.generation = next_generation();
        self.refresh_offsets();
        self.set_selection(state.anchor, state.position);
    }

    /// The input mode, read from where the caret is (never stored, so it cannot disagree with the caret): a command
    /// while the caret is in one being typed, text between two characters of a text run, math elsewhere. Over a
    /// selection, the mode of what is selected (typing replaces it): text or a command when all of it is, else math.
    pub fn mode(&self) -> Mode {
        if self.selection_is_collapsed() {
            return crate::text::caret_mode(self, self.position);
        }
        let (lo, hi) = self.range;
        let all = |mode: typeset::parse::ParseMode| {
            (lo + 1..=hi).all(|o| self.at(o).is_some_and(|a| self.tree.atom(a).mode == mode))
        };
        if all(typeset::parse::ParseMode::Text) {
            Mode::Text
        } else if all(typeset::parse::ParseMode::Latex) {
            Mode::Latex
        } else {
            Mode::Math
        }
    }

    pub fn refresh_offsets(&mut self) {
        self.atoms = structures::children(&self.tree, self.root, self.fraction_order);
        let last = self.last_offset();
        self.anchor = self.anchor.min(last);
        self.position = self.position.min(last);
        self.range = (self.range.0.min(last), self.range.1.min(last));
    }

    pub fn last_offset(&self) -> usize {
        self.atoms.len().saturating_sub(1)
    }

    pub fn at(&self, offset: usize) -> Option<AtomId> {
        self.atoms.get(offset).copied()
    }

    pub fn offset_of(&self, atom: AtomId) -> Option<usize> {
        self.atoms.iter().position(|&a| a == atom)
    }

    pub fn position(&self) -> usize {
        self.position
    }

    pub fn anchor(&self) -> usize {
        self.anchor
    }

    /// The selection's range, lowest offset first.
    pub fn range(&self) -> (usize, usize) {
        self.range
    }

    pub fn selection_is_collapsed(&self) -> bool {
        self.anchor == self.position
    }

    /// The caret is in an empty slot: its placeholder is selected.
    pub fn selection_is_placeholder(&self) -> bool {
        self.anchor.abs_diff(self.position) == 1
            && self
                .at(self.anchor.max(self.position))
                .is_some_and(|a| self.tree.is(a, AtomType::Placeholder))
    }

    /// Select from `anchor` to `focus` as the editing model does: the range is normalised, and a base's scripts come
    /// along when the base is selected.
    pub fn set_selection(&mut self, anchor: usize, focus: usize) {
        let last = self.last_offset();
        let (a, f) = (anchor.min(last), focus.min(last));
        if a == f {
            self.anchor = a;
            self.position = a;
            self.range = (a, a);
            return;
        }
        let backward = f < a;
        let (lo, hi) = self.include_attached_subsup(a.min(f), a.max(f));
        if backward {
            (self.position, self.anchor) = (lo, hi);
        } else {
            (self.anchor, self.position) = (lo, hi);
        }
        self.range = (lo, hi);
    }

    /// Collapse a range to its start (backward) or end (forward); false when it was collapsed.
    pub fn collapse_selection(&mut self, forward: bool) -> bool {
        if self.anchor == self.position {
            return false;
        }
        let to = if forward {
            self.anchor.max(self.position)
        } else {
            self.anchor.min(self.position)
        };
        self.set_selection(to, to);
        true
    }

    fn include_attached_subsup(&self, start: usize, end: usize) -> (usize, usize) {
        let Some(candidate) = self.at(end + 1) else {
            return (start, end);
        };
        if !self.tree.is(candidate, AtomType::Subsup)
            || !self.children_in_range(candidate, start, end)
        {
            return (start, end);
        }
        let Some(base) = structures::left_sibling(&self.tree, candidate) else {
            return (start, end);
        };
        match self.offset_of(base) {
            Some(b) if b > start && b <= end => (start, end + 1),
            _ => (start, end),
        }
    }

    fn children_in_range(&self, atom: AtomId, start: usize, end: usize) -> bool {
        let kids: Vec<AtomId> = structures::children(&self.tree, atom, self.fraction_order)
            .into_iter()
            .filter(|&c| !self.tree.is(c, AtomType::First))
            .collect();
        let (Some(&first), Some(&last)) = (kids.first(), kids.last()) else {
            return false;
        };
        let (Some(first), Some(last)) = (self.offset_of(first), self.offset_of(last)) else {
            return false;
        };
        first >= start && first <= end && last >= first && last <= end
    }

    /// The way of standing at the caret's stop (0: the first).
    pub fn caret_level(&self) -> usize {
        match self.caret_level {
            Some((offset, level)) if offset == self.position => level,
            _ => 0,
        }
    }

    /// How many ways there are of standing at a stop (1: one).
    pub fn level_count(&self, offset: usize) -> usize {
        self.geometry
            .as_ref()
            .and_then(|g| g.stops.get(offset)?.as_ref()?.levels.as_ref().map(Vec::len))
            .unwrap_or(1)
    }
}

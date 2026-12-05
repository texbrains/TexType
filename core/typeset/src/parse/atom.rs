//! The atom tree: an arena of atoms with parent links, and the tree operations of the original Atom class
//! (branches with their `first` atoms, children, styles, the dirty flag that drops verbatim LaTeX).
//! Ported from ui/kernel/src/kernel/core/atom-class.ts.

use std::collections::HashMap;

use super::atoms::array::{ArrayData, CellWrapper};
use super::types::{
    Args, AtomType, Branch, BranchName, LatexValue, Limits, ParseMode, SVal, Style,
};

/// An atom's index in its tree; also the tag the layout puts on the nodes the atom makes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct AtomId(pub u32);

/// The named branches of an atom; each branch, when present, starts with a `first` atom.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Branches {
    pub body: Option<Vec<AtomId>>,
    pub above: Option<Vec<AtomId>>,
    pub below: Option<Vec<AtomId>>,
    pub superscript: Option<Vec<AtomId>>,
    pub subscript: Option<Vec<AtomId>>,
}

impl Branches {
    pub fn get(&self, name: BranchName) -> Option<&Vec<AtomId>> {
        match name {
            BranchName::Body => self.body.as_ref(),
            BranchName::Above => self.above.as_ref(),
            BranchName::Below => self.below.as_ref(),
            BranchName::Superscript => self.superscript.as_ref(),
            BranchName::Subscript => self.subscript.as_ref(),
        }
    }
    pub fn slot(&mut self, name: BranchName) -> &mut Option<Vec<AtomId>> {
        match name {
            BranchName::Body => &mut self.body,
            BranchName::Above => &mut self.above,
            BranchName::Below => &mut self.below,
            BranchName::Superscript => &mut self.superscript,
            BranchName::Subscript => &mut self.subscript,
        }
    }
}

/// The data of the atom classes beyond the common fields.
#[derive(Clone, Debug, PartialEq)]
pub enum AtomKind {
    Plain,
    Accent {
        accent: Option<u32>,
        svg_accent: Option<String>,
    },
    Array(Box<ArrayData>),
    Box(Box<BoxData>),
    /// mhchem's \ce and \pu: the argument and the fixed verbatim LaTeX
    Chem {
        arg: String,
    },
    Composition,
    MiddleDelim {
        size: u8,
    },
    SizedDelim {
        delim_type: String,
        size: u8,
    },
    Enclose(Box<EncloseData>),
    Error,
    ExtensibleSymbol {
        variant: Option<String>,
    },
    Genfrac(Box<GenfracData>),
    Group,
    Latex {
        is_suggestion: bool,
        is_error: bool,
    },
    /// a raw LaTeX editing zone; `source_wrapper`: an editor's source wrapper (a command typed around its argument),
    /// written as typed
    LatexGroup {
        source_wrapper: bool,
    },
    LeftRight {
        variant: String,
        left_delim: Option<String>,
        right_delim: Option<String>,
    },
    Macro(Box<MacroData>),
    MacroArgument {
        argument_index: f64,
    },
    Operator {
        variant: Option<String>,
        variant_style: Option<String>,
    },
    Overlap {
        align: Option<String>,
        box_type: Option<String>,
    },
    Overunder(Box<OverunderData>),
    Phantom {
        is_invisible: bool,
        smash_height: bool,
        smash_depth: bool,
        smash_width: bool,
    },
    Placeholder,
    Prompt {
        placeholder_id: Option<String>,
        correctness: Option<String>,
        locked: bool,
    },
    Spacing {
        width: Option<LatexValue>,
        braced: bool,
    },
    Subsup,
    Surd,
    /// a rule or cell wrapper met at the start of a tabular row or cell (array.ts TableMarkAtom)
    TableMark {
        rule: Option<String>,
        wrapper: Option<CellWrapper>,
    },
    Text,
    /// the tooltip's own tree: a root atom outside the branches
    Tooltip {
        tooltip: AtomId,
    },
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct BoxData {
    pub framecolor: Option<LatexValue>,
    pub backgroundcolor: Option<LatexValue>,
    pub padding: Option<LatexValue>,
    pub offset: Option<LatexValue>,
    pub border: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct EncloseData {
    /// the notations in insertion order (an object of booleans)
    pub notation: Vec<(String, bool)>,
    pub backgroundcolor: Option<String>,
    pub shadow: Option<String>,
    pub stroke_width: Option<String>,
    pub stroke_style: Option<String>,
    pub svg_stroke_style: Option<String>,
    pub stroke_color: Option<String>,
    pub border_style: Option<String>,
    pub padding: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct GenfracData {
    pub has_bar_line: bool,
    pub left_delim: Option<String>,
    pub right_delim: Option<String>,
    pub continuous_fraction: bool,
    pub align: String,
    pub numer_prefix: Option<String>,
    pub denom_prefix: Option<String>,
    pub mathstyle_name: Option<String>,
    pub bar_thickness: Option<LatexValue>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct MacroData {
    pub macro_args: Option<String>,
    pub argument_count: usize,
    pub expand: bool,
    pub argument_template: Option<Vec<TemplatePart>>,
    pub argument_sources: Option<Vec<String>>,
    pub argument_kinds: Option<Vec<String>>,
    pub argument_displays: Option<Vec<String>>,
    /// made by a command definition whose serialize writes it (the original set `_serialize` on such atoms)
    pub defined_serialize: bool,
}

/// A part of a package command's source template: literal text or an argument number.
#[derive(Clone, Debug, PartialEq)]
pub enum TemplatePart {
    Text(String),
    Arg(usize),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct OverunderData {
    pub svg_above: Option<String>,
    pub svg_below: Option<String>,
    pub svg_body: Option<String>,
    pub box_type: String,
    pub padded_body: bool,
    pub padded_labels: bool,
}

/// An atom: the common fields of the original Atom class and its class data.
#[derive(Clone, Debug, PartialEq)]
pub struct Atom {
    pub kind: AtomKind,
    pub type_: Option<AtomType>,
    pub value: Option<String>,
    pub command: String,
    pub mode: ParseMode,
    pub style: Style,
    pub verbatim_latex: Option<String>,
    /// set for atoms whose verbatim LaTeX cannot change (ChemAtom)
    pub verbatim_locked: bool,
    pub args: Option<Args>,
    pub subsup_placement: Option<Limits>,
    pub explicit_subsup_placement: bool,
    pub is_function: bool,
    pub is_root: bool,
    pub skip_boundary: bool,
    pub capture_selection: bool,
    pub display_contains_highlight: bool,
    pub parent: Option<AtomId>,
    pub parent_branch: Option<Branch>,
    pub branches: Branches,
}

/// The options of the Atom constructor (core/types.ts AtomOptions).
#[derive(Clone, Debug, Default)]
pub struct AtomOptions {
    pub type_: Option<AtomType>,
    pub value: Option<String>,
    pub command: Option<String>,
    pub mode: Option<ParseMode>,
    pub style: Option<Style>,
    pub verbatim_latex: Option<String>,
    pub args: Option<Args>,
    pub body: Option<Vec<AtomId>>,
    pub is_function: bool,
    pub is_root: bool,
    pub limits: Option<Limits>,
    pub display_contains_highlight: Option<bool>,
    pub capture_selection: Option<bool>,
    pub skip_boundary: Option<bool>,
}

impl AtomOptions {
    pub fn typed(type_: AtomType) -> AtomOptions {
        AtomOptions {
            type_: Some(type_),
            ..Default::default()
        }
    }
}

/// A formula: the arena of its atoms and the root.
#[derive(Clone, Debug, Default)]
pub struct Tree {
    pub atoms: Vec<Atom>,
    pub root: AtomId,
    /// the wrappers (\multicolumn, \multirow, \hdotsfor) of array cells, by the cell's `first` atom
    pub cell_wrappers: HashMap<AtomId, Vec<CellWrapper>>,
    /// the argument of a style or mode command (`\mathbf{AB}`, `\text{..}`) each atom was read in, numbered: the
    /// atoms keep the style, the group of the source is kept here (MathML writes one group per argument)
    pub arguments: HashMap<AtomId, u32>,
    /// the number of the next argument group (`mark_argument`)
    next_argument: u32,
    /// the atoms read from a character typed as itself (`∂`, not `\partial`): MathML writes what was typed
    pub typed: std::collections::HashSet<AtomId>,
}

impl Tree {
    pub fn new() -> Tree {
        Tree::default()
    }

    /// Mark atoms as one argument of a style or mode command (`arguments`).
    pub fn mark_argument(&mut self, atoms: &[AtomId]) {
        // one more than the largest group given, kept rather than searched for in `arguments` each time
        let group = self.next_argument;
        for &a in atoms {
            self.arguments.insert(a, group);
            self.next_argument = group + 1;
        }
    }

    pub fn atom(&self, id: AtomId) -> &Atom {
        &self.atoms[id.0 as usize]
    }

    pub fn atom_mut(&mut self, id: AtomId) -> &mut Atom {
        &mut self.atoms[id.0 as usize]
    }

    pub fn type_of(&self, id: AtomId) -> Option<AtomType> {
        self.atom(id).type_
    }

    pub fn is(&self, id: AtomId, t: AtomType) -> bool {
        self.atom(id).type_ == Some(t)
    }

    /// The Atom constructor.
    pub fn new_atom(&mut self, options: AtomOptions) -> AtomId {
        self.new_atom_kind(options, AtomKind::Plain)
    }

    /// The Atom constructor for an atom of a class.
    pub fn new_atom_kind(&mut self, o: AtomOptions, kind: AtomKind) -> AtomId {
        let mode = o.mode.unwrap_or(ParseMode::Math);
        let command = o
            .command
            .clone()
            .or_else(|| o.value.clone())
            .unwrap_or_default();
        let atom = Atom {
            kind,
            type_: o.type_,
            value: o.value,
            command,
            mode,
            style: o.style.unwrap_or_default(),
            verbatim_latex: o.verbatim_latex,
            verbatim_locked: false,
            args: o.args,
            subsup_placement: o.limits,
            explicit_subsup_placement: false,
            is_function: o.is_function,
            is_root: o.is_root || o.type_ == Some(AtomType::Root),
            skip_boundary: o.skip_boundary.unwrap_or(false),
            capture_selection: o.capture_selection.unwrap_or(false),
            display_contains_highlight: o.display_contains_highlight.unwrap_or(false),
            parent: None,
            parent_branch: None,
            branches: Branches::default(),
        };
        let id = AtomId(self.atoms.len() as u32);
        self.atoms.push(atom);
        if let Some(body) = o.body {
            self.set_children(id, Some(&body), BranchName::Body);
        }
        id
    }

    /// The `isDirty = true` of the original: the atom and its ancestors lose their verbatim LaTeX.
    pub fn set_dirty(&mut self, id: AtomId) {
        let mut cur = Some(id);
        while let Some(c) = cur {
            let a = self.atom_mut(c);
            if !a.verbatim_locked {
                a.verbatim_latex = None;
            }
            cur = a.parent;
        }
    }

    /// The atoms of a named branch, `first` atom included (an array has none).
    pub fn branch(&self, id: AtomId, name: BranchName) -> Option<&Vec<AtomId>> {
        if matches!(self.atom(id).kind, AtomKind::Array(_)) {
            return None;
        }
        self.atom(id).branches.get(name)
    }

    /// The atoms of a branch without its `first` atom (empty if the branch does not exist).
    pub fn branch_atoms(&self, id: AtomId, name: BranchName) -> Vec<AtomId> {
        self.branch(id, name)
            .map(|b| {
                b.iter()
                    .copied()
                    .filter(|&x| !self.is(x, AtomType::First))
                    .collect()
            })
            .unwrap_or_default()
    }

    pub fn has_empty_branch(&self, id: AtomId, name: BranchName) -> bool {
        self.branch(id, name).is_none_or(|b| b.len() == 1)
    }

    pub fn make_first_atom(&mut self, parent: AtomId, branch: Branch) -> AtomId {
        let mode = self.atom(parent).mode;
        let first = self.new_atom(AtomOptions {
            type_: Some(AtomType::First),
            mode: Some(mode),
            ..Default::default()
        });
        let a = self.atom_mut(first);
        a.parent = Some(parent);
        a.parent_branch = Some(branch);
        first
    }

    /// Set a named branch: `None` does nothing, an empty list makes an empty branch; a `first` atom is added.
    pub fn set_children(&mut self, id: AtomId, children: Option<&[AtomId]>, branch: BranchName) {
        let Some(children) = children else { return };
        let new_branch: Vec<AtomId> = if children
            .first()
            .is_some_and(|&c| self.is(c, AtomType::First))
        {
            children.to_vec()
        } else {
            let first = self.make_first_atom(id, Branch::Named(branch));
            std::iter::once(first)
                .chain(children.iter().copied())
                .collect()
        };
        *self.atom_mut(id).branches.slot(branch) = Some(new_branch);
        for &child in children {
            let c = self.atom_mut(child);
            c.parent = Some(id);
            c.parent_branch = Some(Branch::Named(branch));
        }
        self.set_dirty(id);
    }

    /// Create a named branch if it does not exist. An array has no named branches: what is added to one is lost.
    pub fn create_branch(&mut self, id: AtomId, name: BranchName) -> bool {
        if matches!(self.atom(id).kind, AtomKind::Array(_)) {
            self.set_dirty(id);
            return false;
        }
        if self.atom(id).branches.get(name).is_none() {
            let first = self.make_first_atom(id, Branch::Named(name));
            *self.atom_mut(id).branches.slot(name) = Some(vec![first]);
        }
        self.set_dirty(id);
        true
    }

    pub fn add_child(&mut self, id: AtomId, child: AtomId, branch: BranchName) {
        if self.create_branch(id, branch) {
            if let Some(b) = self.atom_mut(id).branches.slot(branch) {
                b.push(child);
            }
        }
        self.set_dirty(id);
        let c = self.atom_mut(child);
        c.parent = Some(id);
        c.parent_branch = Some(Branch::Named(branch));
    }

    pub fn add_children(&mut self, id: AtomId, children: &[AtomId], branch: BranchName) {
        let real = self.create_branch(id, branch);
        for &child in children {
            let c = self.atom_mut(child);
            c.parent = Some(id);
            c.parent_branch = Some(Branch::Named(branch));
            if real {
                if let Some(b) = self.atom_mut(id).branches.slot(branch) {
                    b.push(child);
                }
            }
        }
        self.set_dirty(id);
    }

    /// The atoms of a branch, named or an array's cell, to change; a missing named branch is made (with its `first`
    /// atom). None for a cell that does not exist.
    fn slot_mut(&mut self, id: AtomId, branch: Branch) -> Option<&mut Vec<AtomId>> {
        match branch {
            Branch::Named(name) => {
                if !self.create_branch(id, name) {
                    return None;
                }
                self.atom_mut(id).branches.slot(name).as_mut()
            }
            Branch::Cell(r, c) => match &mut self.atom_mut(id).kind {
                AtomKind::Array(a) => a.rows.get_mut(r)?.get_mut(c)?.as_mut(),
                _ => None,
            },
        }
    }

    fn adopt(&mut self, id: AtomId, child: AtomId, branch: Branch) {
        let c = self.atom_mut(child);
        c.parent = Some(id);
        c.parent_branch = Some(branch);
    }

    /// Atom.addChildrenAfter: `children` go into `after`'s branch right after it; the last of them.
    pub fn add_children_after(
        &mut self,
        id: AtomId,
        children: &[AtomId],
        after: AtomId,
    ) -> Option<AtomId> {
        let branch = self
            .atom(after)
            .parent_branch
            .expect("a child has a branch");
        if let Some(list) = self.slot_mut(id, branch) {
            let at = list
                .iter()
                .position(|&x| x == after)
                .map_or(list.len(), |i| i + 1);
            list.splice(at..at, children.iter().copied());
        }
        self.set_dirty(id);
        for &child in children {
            self.adopt(id, child, branch);
        }
        children.last().copied()
    }

    /// Atom.addChildAfter.
    pub fn add_child_after(&mut self, id: AtomId, child: AtomId, after: AtomId) {
        self.add_children_after(id, &[child], after);
    }

    /// Atom.addChildBefore.
    pub fn add_child_before(&mut self, id: AtomId, child: AtomId, before: AtomId) {
        let branch = self
            .atom(before)
            .parent_branch
            .expect("a child has a branch");
        if let Some(list) = self.slot_mut(id, branch) {
            let at = list.iter().position(|&x| x == before).unwrap_or(0);
            list.insert(at, child);
        }
        self.set_dirty(id);
        self.adopt(id, child, branch);
    }

    /// Atom.removeChild: a `first` atom stays.
    pub fn remove_child(&mut self, id: AtomId, child: AtomId) {
        if self.is(child, AtomType::First) {
            return;
        }
        let branch = self
            .atom(child)
            .parent_branch
            .expect("a child has a branch");
        if let Some(list) = self.slot_mut(id, branch) {
            list.retain(|&x| x != child);
        }
        self.set_dirty(id);
        let c = self.atom_mut(child);
        c.parent = None;
        c.parent_branch = None;
    }

    /// Atom.removeBranch: the branch's atoms without its `first` atom, detached.
    pub fn remove_branch(&mut self, id: AtomId, name: BranchName) -> Vec<AtomId> {
        let Some(children) = self.atom_mut(id).branches.slot(name).take() else {
            return Vec::new();
        };
        for &child in &children {
            let c = self.atom_mut(child);
            c.parent = None;
            c.parent_branch = None;
        }
        self.set_dirty(id);
        children.into_iter().skip(1).collect()
    }

    /// The children in keyboard order, each after its own descendants (the getter `children` without an editing
    /// core: named branches only).
    pub fn children(&self, id: AtomId) -> Vec<AtomId> {
        let mut result = Vec::new();
        for name in BranchName::NAVIGATION {
            if let Some(atoms) = self.atom(id).branches.get(name) {
                for &x in atoms {
                    result.extend(self.children(x));
                    result.push(x);
                }
            }
        }
        result
    }

    /// Atom.applyStyle (MacroAtom keeps only the colors).
    pub fn apply_style(&mut self, id: AtomId, style: &Style, unstyled_only: bool) {
        let style = if matches!(self.atom(id).kind, AtomKind::Macro(_)) {
            let mut allowed = Style::new();
            if style.truthy("color") {
                allowed.set(
                    "color",
                    style.get("color").cloned().unwrap_or(SVal::Undefined),
                );
            }
            if style.truthy("backgroundColor") {
                allowed.set(
                    "backgroundColor",
                    style
                        .get("backgroundColor")
                        .cloned()
                        .unwrap_or(SVal::Undefined),
                );
            }
            allowed
        } else {
            style.clone()
        };
        self.set_dirty(id);
        {
            let s = &mut self.atom_mut(id).style;
            if unstyled_only {
                for key in [
                    "color",
                    "backgroundColor",
                    "fontFamily",
                    "fontShape",
                    "fontSeries",
                    "fontSize",
                    "variant",
                    "variantStyle",
                ] {
                    if style.truthy(key) && !s.truthy(key) {
                        s.set(key, style.get(key).cloned().unwrap_or(SVal::Undefined));
                    }
                }
            } else {
                *s = s.merged(&style);
            }
            if s.str("fontFamily") == Some("none") {
                s.remove("fontFamily");
            }
            if s.str("fontShape") == Some("auto") {
                s.remove("fontShape");
            }
            if s.str("fontSeries") == Some("auto") {
                s.remove("fontSeries");
            }
            if s.str("color") == Some("none") {
                s.remove("color");
                s.remove("verbatimColor");
            }
            if s.str("backgroundColor") == Some("none") {
                s.remove("backgroundColor");
                s.remove("verbatimBackgroundColor");
            }
            if s.str("fontSize") == Some("auto") {
                s.remove("fontSize");
            }
        }
        for child in self.children(id) {
            self.apply_style(child, &style, unstyled_only);
        }
    }

    /// The last atom of a branch's base (Atom.getFinalBaseElement).
    pub fn final_base_element(&self, id: AtomId) -> AtomId {
        if self.has_empty_branch(id, BranchName::Body) {
            return id;
        }
        let body = self
            .branch(id, BranchName::Body)
            .cloned()
            .unwrap_or_default();
        self.final_base_element(*body.last().unwrap_or(&id))
    }

    /// Atom.isCharacterBox
    pub fn is_character_box(&self, id: AtomId) -> bool {
        if matches!(
            self.type_of(id),
            Some(AtomType::LeftRight)
                | Some(AtomType::Genfrac)
                | Some(AtomType::Subsup)
                | Some(AtomType::Delim)
                | Some(AtomType::Array)
                | Some(AtomType::Surd)
        ) {
            return false;
        }
        self.is(self.final_base_element(id), AtomType::Mord)
    }
}

/// argAtoms of definitions-utils.ts: the atoms of an argument (none for other arguments).
pub fn arg_atoms(arg: Option<&super::types::Argument>) -> Vec<AtomId> {
    match arg {
        Some(super::types::Argument::Atoms(a)) | Some(super::types::Argument::Group(a)) => {
            a.clone()
        }
        _ => Vec::new(),
    }
}

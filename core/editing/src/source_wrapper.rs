//! The source wrapper (ui/kernel/src/kernel/editor-mathfield/keyboard-input.ts, kernel*SourceWrapper): a variant or
//! accent command (\mathbf, \bar) is typed as its LaTeX with the caret between its braces, `\bar{|}`, and becomes the
//! structure when it is committed: by its argument's one character (when the setting leaves it automatically), Enter,
//! Space after a simple command, or the caret leaving it. Emptied by deletion, a typed accent opens as its shell again.

use crate::delete::StructuralSlot;
use crate::editor::{wrapper_command, wrapper_kind, Editor};
use crate::model::Mode;
use crate::structures::{left_sibling, right_sibling};
use typeset::parse::parser::{parse_latex, ParseLatexOptions};
use typeset::parse::{AtomId, AtomKind, AtomType, BranchName, Context, ParseMode};

/// An open wrapper: its command and kind, its LaTeX group, the slot it fills.
#[derive(Debug, Clone)]
pub struct SourceWrapper {
    pub command: String,
    pub kind: String,
    pub group: AtomId,
    pub slot: Option<StructuralSlot>,
}

/// The wrapper an inserted template stands for (`\cmd{\placeholder{}}` of a wrapper command).
pub(crate) fn wrapper_template(input: &str) -> Option<String> {
    let name = input
        .strip_prefix('\\')?
        .strip_suffix("{\\placeholder{}}")?;
    if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphabetic()) {
        return None;
    }
    wrapper_command(&format!("\\{name}"))
}

/// The selection outside the wrapper the caret moved to, by its atoms.
type ExitSelection = Option<(AtomId, AtomId)>;

impl Editor {
    fn group_alive(&self, group: AtomId) -> bool {
        self.model.offset_of(group).is_some() && self.model.tree.atom(group).parent.is_some()
    }

    /// The wrapper's LaTeX as typed (without the candidates' suggestion).
    fn wrapper_raw(&self) -> Option<String> {
        let w = self.source_wrapper.as_ref()?;
        if !self.group_alive(w.group) {
            return None;
        }
        Some(
            self.model
                .tree
                .branch_atoms(w.group, BranchName::Body)
                .into_iter()
                .filter(|&a| {
                    self.model.tree.is(a, AtomType::Latex)
                        && !matches!(
                            self.model.tree.atom(a).kind,
                            AtomKind::Latex {
                                is_suggestion: true,
                                ..
                            }
                        )
                })
                .map(|a| self.model.tree.atom(a).value.clone().unwrap_or_default())
                .collect(),
        )
    }

    /// What is typed between the wrapper's braces.
    pub(crate) fn wrapper_content(&self) -> Option<String> {
        let w = self.source_wrapper.as_ref()?;
        let raw = self.wrapper_raw()?;
        raw.strip_prefix(&format!("{}{{", w.command))?
            .strip_suffix('}')
            .map(str::to_string)
    }

    /// The wrapper's commit when its argument is typed is on (the accent setting, the wrapper setting).
    pub(crate) fn wrapper_auto_exit(&self) -> bool {
        match &self.source_wrapper {
            Some(w) if w.kind == "accent" => self.auto_exit_accent,
            Some(_) => self.auto_exit_wrapper,
            None => false,
        }
    }

    pub(crate) fn caret_in_wrapper(&self) -> bool {
        let Some(w) = &self.source_wrapper else {
            return false;
        };
        let current = self.model.at(self.model.position());
        self.group_alive(w.group)
            && current
                .is_some_and(|c| c == w.group || self.model.tree.atom(c).parent == Some(w.group))
    }

    fn owned_by_wrapper(&self, atom: Option<AtomId>) -> bool {
        let Some(w) = &self.source_wrapper else {
            return false;
        };
        self.group_alive(w.group)
            && atom.is_some_and(|a| self.model.tree.atom(a).parent == Some(w.group))
    }

    fn capture_exit_selection(&self) -> ExitSelection {
        let w = self.source_wrapper.as_ref()?;
        let anchor = self.model.at(self.model.anchor())?;
        let position = self.model.at(self.model.position())?;
        if anchor == w.group
            || position == w.group
            || self.owned_by_wrapper(Some(anchor))
            || self.owned_by_wrapper(Some(position))
        {
            return None;
        }
        Some((anchor, position))
    }

    fn restore_exit_selection(&mut self, selection: ExitSelection) {
        let Some((anchor, position)) = selection else {
            return;
        };
        self.model.refresh_offsets();
        if let (Some(a), Some(p)) = (self.model.offset_of(anchor), self.model.offset_of(position)) {
            self.model.set_selection(a, p);
        }
    }

    /// Open a wrapper for a template at the caret (kernelStartSourceWrapper): its shell `\cmd{}` with the caret
    /// before the closing brace.
    pub(crate) fn start_source_wrapper(
        &mut self,
        input: &str,
        slot: Option<StructuralSlot>,
    ) -> bool {
        // a wrapper left behind by the caret is finished before a new one starts
        if self.source_wrapper.is_some() {
            self.finalize_wrapper_on_exit();
            if self.source_wrapper.is_some() {
                return false;
            }
        }
        let Some(command) = wrapper_template(input) else {
            return false;
        };
        let kind = wrapper_kind(&command).expect("a wrapper command");
        let shell = format!("{command}{{}}");
        let m = &mut self.model;
        let cursor = m.at(m.position()).expect("an atom");
        let Some(parent) = m.tree.atom(cursor).parent else {
            return false;
        };
        let group = typeset::parse::atoms::simple::new_latex_group(&mut m.tree, &shell);
        typeset::parse::atoms::simple::mark_source_wrapper(&mut m.tree, group);
        m.tree.add_child_after(parent, group, cursor);
        m.refresh_offsets();
        let latex: Vec<AtomId> = m
            .tree
            .branch_atoms(group, BranchName::Body)
            .into_iter()
            .filter(|&a| m.tree.is(a, AtomType::Latex))
            .collect();
        let before_close = latex.last().and_then(|&c| left_sibling(&m.tree, c));
        let Some(before_close) = before_close else {
            m.tree.remove_child(parent, group);
            m.refresh_offsets();
            return false;
        };
        self.source_wrapper = Some(SourceWrapper {
            command,
            kind,
            group,
            slot,
        });
        if let Some(s) = slot {
            self.slots.insert(group, s);
        }
        let m = &mut self.model;
        m.mode = Mode::Latex;
        let o = m.offset_of(before_close).expect("an atom");
        m.set_selection(o, o);
        true
    }

    /// Drop the wrapper and what it holds (kernelCancelSourceWrapper); its slot gets its placeholder back.
    pub(crate) fn cancel_source_wrapper(&mut self, preserve_selection: bool) -> bool {
        let Some(w) = self.source_wrapper.clone() else {
            return false;
        };
        if !self.group_alive(w.group) {
            self.source_wrapper = None;
            return false;
        }
        let preserved = if preserve_selection {
            self.capture_exit_selection()
        } else {
            None
        };
        let tree = &self.model.tree;
        let parent = tree.atom(w.group).parent.expect("checked");
        let branch = tree.atom(w.group).parent_branch;
        let left = left_sibling(tree, w.group);
        self.model.tree.remove_child(parent, w.group);
        self.model.mode = Mode::Math;
        self.model.refresh_offsets();
        let o = left.and_then(|l| self.model.offset_of(l)).unwrap_or(0);
        self.model.set_selection(o, o);
        self.source_wrapper = None;
        match w.slot {
            Some(s) if !self.slot_still_occupied(s.parent, s.branch, s) => {
                self.restore_placeholder(Some(s.parent), Some(s.branch), s.after, true, Some(s));
            }
            _ => {
                if crate::delete::retains_placeholder(&self.model.tree, Some(parent), branch)
                    && branch.is_some_and(|b| {
                        crate::delete::branch_is_empty(&self.model.tree, parent, b)
                    })
                {
                    self.restore_placeholder(Some(parent), branch, left, false, None);
                }
            }
        }
        self.restore_exit_selection(preserved);
        true
    }

    /// A simple command: a symbol, or a command with no required argument (kernelSourceWrapperSimpleCommand).
    pub(crate) fn simple_command(content: &str) -> bool {
        let name = content
            .strip_prefix('\\')
            .map(|n| n.strip_suffix('*').unwrap_or(n))
            .unwrap_or("");
        if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphabetic()) {
            return false;
        }
        match typeset::parse::registry::registry().get_definition(content, ParseMode::Math) {
            Some(typeset::parse::registry::Definition::Symbol { .. }) => true,
            Some(typeset::parse::registry::Definition::Function { def, .. }) => {
                def.params.iter().all(|p| p.is_optional)
            }
            _ => false,
        }
    }

    /// Make the wrapper its structure (kernelCommitSourceWrapper): `\cmd{content}` in its place.
    pub(crate) fn commit_source_wrapper(
        &mut self,
        require_complete: bool,
        preserve_selection: bool,
    ) -> bool {
        let Some(w) = self.source_wrapper.clone() else {
            return false;
        };
        if !self.group_alive(w.group) {
            self.source_wrapper = None;
            return false;
        }
        let Some(content) = self.wrapper_content().filter(|c| !c.is_empty()) else {
            return false;
        };
        if require_complete && content.chars().count() != 1 && !Self::simple_command(&content) {
            return false;
        }
        let preserved = if preserve_selection {
            self.capture_exit_selection()
        } else {
            None
        };
        let mut command = w.command.clone();
        if command == "\\mathcal"
            && content.len() == 1
            && content.as_bytes()[0].is_ascii_lowercase()
        {
            command = "\\mathscr".into();
        }
        let latex = format!("{command}{{{content}}}");
        let m = &mut self.model;
        let tree = std::mem::take(&mut m.tree);
        let (tree, parsed) = parse_latex(
            tree,
            &latex,
            ParseLatexOptions {
                context: Some(Context::default_context()),
                parse_mode: ParseMode::Math,
                ..Default::default()
            },
        );
        m.tree = tree;
        if parsed.is_empty() {
            return false;
        }
        let parent = m.tree.atom(w.group).parent.expect("checked");
        let left = left_sibling(&m.tree, w.group).expect("a group follows an atom");
        m.tree.remove_child(parent, w.group);
        let last = m
            .tree
            .add_children_after(parent, &parsed, left)
            .expect("atoms");
        if let Some(s) = w.slot {
            for &a in &parsed {
                self.slots.insert(a, s);
            }
        }
        let m = &mut self.model;
        m.mode = Mode::Math;
        m.refresh_offsets();
        let o = m.offset_of(last).expect("an atom");
        m.set_selection(o, o);
        self.source_wrapper = None;
        if !preserve_selection && !self.model.selection_is_placeholder() {
            if let Some(s) = w.slot {
                self.auto_exit_after_composition(s);
            }
        }
        self.restore_exit_selection(preserved);
        true
    }

    /// Commit the wrapper, or cancel an empty one.
    pub(crate) fn finalize_source_wrapper(&mut self, preserve_selection: bool) -> bool {
        let Some(w) = &self.source_wrapper else {
            return false;
        };
        if !self.group_alive(w.group) {
            self.source_wrapper = None;
            return false;
        }
        match self.wrapper_content() {
            Some(c) if !c.is_empty() => self.commit_source_wrapper(false, preserve_selection),
            _ => self.cancel_source_wrapper(preserve_selection),
        }
    }

    /// The caret left the wrapper: it is finished where it is.
    pub(crate) fn finalize_wrapper_on_exit(&mut self) -> bool {
        if self.source_wrapper.is_none() || self.caret_in_wrapper() {
            return false;
        }
        self.finalize_source_wrapper(true)
    }

    /// After a character typed into the wrapper: one character commits it (when its setting leaves it).
    pub(crate) fn maybe_auto_commit_wrapper(&mut self) -> bool {
        if self.source_wrapper.is_none() || !self.caret_in_wrapper() || !self.wrapper_auto_exit() {
            return false;
        }
        match self.wrapper_content() {
            Some(c) if c.chars().count() == 1 && c != "\\" => {
                self.commit_source_wrapper(true, false)
            }
            _ => false,
        }
    }

    /// Space in the wrapper while candidates show: the candidate replaces the command typed in it
    /// (kernelAcceptSourceWrapperCompletion).
    pub(crate) fn accept_wrapper_completion(&mut self) -> bool {
        let Some(w) = self.source_wrapper.clone() else {
            return false;
        };
        if !self.group_alive(w.group) {
            return false;
        }
        let Some((group, candidates)) = &self.completion else {
            return false;
        };
        if *group != w.group {
            return false;
        }
        let Some(selected) = candidates.get(self.suggestion_index).cloned() else {
            return false;
        };
        let source = if selected.command.starts_with('\\') {
            &selected.command
        } else {
            &selected.latex
        };
        let token: String = {
            let rest: String = source
                .chars()
                .skip(1)
                .take_while(|c| c.is_ascii_alphabetic())
                .collect();
            if rest.is_empty() {
                return false;
            }
            let star = source.chars().nth(1 + rest.chars().count()) == Some('*');
            format!("\\{rest}{}", if star { "*" } else { "" })
        };
        let m = &self.model;
        let command_letter = |a: AtomId| {
            m.tree.is(a, AtomType::Latex)
                && m.tree.atom(a).value.as_deref().is_some_and(|v| {
                    v.len() == 1 && (v.as_bytes()[0].is_ascii_alphabetic() || v == "*")
                })
        };
        let mut atom = m.at(m.position());
        while let Some(a) = atom.filter(|&a| command_letter(a)) {
            atom = left_sibling(&m.tree, a);
        }
        let Some(first) = atom.filter(|&a| {
            m.tree.is(a, AtomType::Latex)
                && m.tree.atom(a).value.as_deref() == Some("\\")
                && m.tree.atom(a).parent == Some(w.group)
        }) else {
            return false;
        };
        let mut command_atoms = vec![first];
        let mut next = right_sibling(&m.tree, first);
        while let Some(n) = next.filter(|&n| command_letter(n)) {
            command_atoms.push(n);
            next = right_sibling(&m.tree, n);
        }
        let Some(left) = left_sibling(&m.tree, first) else {
            return false;
        };
        let template = if selected.latex.starts_with(&token) {
            selected.latex.clone()
        } else {
            token
        };
        let source = template.replace("\\placeholder{}", "");
        let m = &mut self.model;
        for a in command_atoms {
            m.tree.remove_child(w.group, a);
        }
        let replacement: Vec<AtomId> = source
            .chars()
            .map(|c| typeset::parse::atoms::simple::new_latex(&mut m.tree, &c.to_string(), false))
            .collect();
        let last = m
            .tree
            .add_children_after(w.group, &replacement, left)
            .expect("atoms");
        let caret = source
            .find("{}")
            .map(|byte| source[..byte].chars().count())
            .map_or(last, |i| replacement[i]);
        m.refresh_offsets();
        let o = m.offset_of(caret).expect("an atom");
        m.set_selection(o, o);
        self.completion = None;
        true
    }

    /// A typed accent a deletion emptied goes back to its shell `\hat{|}` (kernelReopenEmptiedSourceWrapper); one with
    /// scripts keeps its placeholder.
    pub(crate) fn reopen_emptied_wrapper(&mut self) -> bool {
        if self.source_wrapper.is_some() {
            return false;
        }
        let m = &self.model;
        let Some(at) = m.at(m.position()) else {
            return false;
        };
        let Some(owner) = m.tree.atom(at).parent else {
            return false;
        };
        let command = m.tree.atom(owner).command.clone();
        if m.tree.atom(owner).parent.is_none()
            || m.tree.atom(at).parent_branch
                != Some(typeset::parse::Branch::Named(BranchName::Body))
            || command.is_empty()
            || !crate::editor::is_accent_source(&command)
        {
            return false;
        }
        let body = m
            .tree
            .branch(owner, BranchName::Body)
            .cloned()
            .unwrap_or_default();
        if body
            .iter()
            .any(|&a| !m.tree.is(a, AtomType::First) && !m.tree.is(a, AtomType::Placeholder))
        {
            return false;
        }
        if !m.tree.has_empty_branch(owner, BranchName::Superscript)
            || !m.tree.has_empty_branch(owner, BranchName::Subscript)
        {
            return false;
        }
        let parent = m.tree.atom(owner).parent.expect("checked");
        let left = left_sibling(&m.tree, owner).expect("an item follows an atom");
        let slot = self.live_slot(Some(owner));
        let shell = format!("{command}{{}}");
        let m = &mut self.model;
        m.tree.remove_child(parent, owner);
        let group = typeset::parse::atoms::simple::new_latex_group(&mut m.tree, &shell);
        typeset::parse::atoms::simple::mark_source_wrapper(&mut m.tree, group);
        m.tree.add_child_after(parent, group, left);
        m.refresh_offsets();
        let latex: Vec<AtomId> = m
            .tree
            .branch_atoms(group, BranchName::Body)
            .into_iter()
            .filter(|&a| m.tree.is(a, AtomType::Latex))
            .collect();
        let Some(before_close) = latex.last().and_then(|&c| left_sibling(&m.tree, c)) else {
            return false;
        };
        self.source_wrapper = Some(SourceWrapper {
            command,
            kind: "accent".into(),
            group,
            slot,
        });
        if let Some(s) = slot {
            self.slots.insert(group, s);
        }
        self.model.mode = Mode::Latex;
        let o = self.model.offset_of(before_close).expect("an atom");
        self.model.set_selection(o, o);
        true
    }

    /// After a composition filled a slot: an accent's body is left (kernelAutoExitAfterComposition), as is a script.
    pub(crate) fn auto_exit_after_composition(&mut self, slot: StructuralSlot) -> bool {
        let tree = &self.model.tree;
        let parent = slot.parent;
        if tree.is(parent, AtomType::Accent)
            && slot.branch == typeset::parse::Branch::Named(BranchName::Body)
            && self.auto_exit_accent
            && crate::editor::is_accent_source(&tree.atom(parent).command)
        {
            let previous = self.model.position();
            if let Some(target) = self.model.offset_of(parent).filter(|&t| t != previous) {
                self.model.set_selection(target, target);
                return true;
            }
        }
        self.auto_exit_script_slot(slot)
    }

    /// A composition that filled a script leaves it: a big operator's lower limit for its upper one, else after the
    /// structure.
    fn auto_exit_script_slot(&mut self, slot: StructuralSlot) -> bool {
        use typeset::parse::Branch;
        let parent = slot.parent;
        let Branch::Named(branch @ (BranchName::Superscript | BranchName::Subscript)) = slot.branch
        else {
            return false;
        };
        if self.model.tree.atom(parent).parent.is_none() {
            return false;
        }
        if crate::editor::is_bounded_operator(&self.model.tree, parent)
            && branch == BranchName::Subscript
        {
            let upper = self
                .model
                .tree
                .branch_atoms(parent, BranchName::Superscript);
            return match upper
                .iter()
                .find(|&&a| crate::structures::is_placeholder(&self.model.tree, a))
            {
                Some(&p) => {
                    let o = self.model.offset_of(p).expect("an atom");
                    self.model.set_selection(o - 1, o);
                    true
                }
                None => false,
            };
        }
        let previous = self.model.position();
        match self.model.offset_of(parent).filter(|&t| t != previous) {
            Some(target) => {
                self.model.set_selection(target, target);
                true
            }
            None => false,
        }
    }
}

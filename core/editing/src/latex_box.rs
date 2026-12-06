//! The LaTeX box (ui/kernel/src/kernel/editor-mathfield: switchMode, the LaTeX mode editor, autocomplete): `\\` opens it
//! at the caret, a command is typed into it with its candidates, and it is completed (the candidate or what was typed)
//! or dropped.

use crate::editor::*;
use crate::model::Mode;
use crate::structures::{is_placeholder, left_sibling, right_sibling};
use typeset::parse::{AtomId, AtomType, BranchName, ParseMode};

impl Editor {
    /// The typed command has all its required arguments, each closed (the `}` that closes the last one accepts it).
    pub(crate) fn command_arguments_closed(&self) -> bool {
        let latex: String = self
            .latex_group_body(true)
            .iter()
            .map(|&a| self.model.tree.atom(a).value.clone().unwrap_or_default())
            .collect();
        let name: String = latex
            .strip_prefix('\\')
            .map(|r| r.chars().take_while(|c| c.is_ascii_alphabetic()).collect())
            .unwrap_or_default();
        if name.is_empty() {
            return false;
        }
        let Some(typeset::parse::registry::Definition::Function { def, .. }) =
            typeset::parse::registry::registry()
                .get_definition(&format!("\\{name}"), ParseMode::Math)
        else {
            return false;
        };
        let required = def.params.iter().filter(|p| !p.is_optional).count();
        if required == 0 {
            return false;
        }
        let (mut depth, mut closed, mut in_name) = (0i32, 0usize, true);
        for c in latex.chars() {
            if in_name {
                if c == '\\' || c.is_ascii_alphabetic() {
                    continue;
                }
                in_name = false;
            }
            if c == '{' {
                depth += 1;
            } else if c == '}' {
                depth -= 1;
                if depth == 0 {
                    closed += 1;
                }
            }
        }
        depth == 0 && closed == required
    }

    pub(crate) fn candidates_showing(&self) -> bool {
        self.completion.as_ref().is_some_and(|(_, c)| !c.is_empty())
    }

    /// The next or previous candidate (nextSuggestion), going round.
    pub(crate) fn step_suggestion(&mut self, next: bool) {
        let Some((_, candidates)) = &self.completion else {
            return;
        };
        let n = candidates.len();
        if n == 0 {
            return;
        }
        self.suggestion_index = if next {
            (self.suggestion_index + 1) % n
        } else {
            (self.suggestion_index + n - 1) % n
        };
    }

    /// Switch to typing a command (switchMode('latex', '', suffix)): a LaTeX group at the caret holding `suffix`, or
    /// the selection's LaTeX.
    /// The slot a command typed now fills: the placeholder selected or at the caret, else the caret's live slot.
    fn command_slot(&self) -> Option<crate::delete::StructuralSlot> {
        let m = &self.model;
        if m.selection_is_placeholder() {
            let selected = m.at(m.range().1).expect("the placeholder");
            return m
                .tree
                .is(selected, AtomType::Placeholder)
                .then(|| crate::delete::fresh_slot(&m.tree, selected))
                .flatten();
        }
        if !m.selection_is_collapsed() {
            return None;
        }
        let at = m.at(m.position()).expect("an atom");
        let placeholder = if is_placeholder(&m.tree, at) {
            Some(at)
        } else {
            right_sibling(&m.tree, at).filter(|&r| is_placeholder(&m.tree, r))
        };
        match placeholder {
            Some(p) => crate::delete::fresh_slot(&m.tree, p),
            None => self.live_slot(Some(at)),
        }
    }

    pub(crate) fn switch_to_latex(&mut self, suffix: &str) {
        if !self.model.selection_is_collapsed() && !self.model.selection_is_placeholder() {
            self.model.collapse_selection(true);
        }
        // the command will fill the slot of the placeholder it replaces (or the caret's live slot)
        if let Some(slot) = self.command_slot() {
            self.pending_command_slot = Some(slot);
        }
        let m = &mut self.model;
        if m.selection_is_collapsed() {
            let at = m.at(m.position()).expect("an atom");
            let placeholder = if is_placeholder(&m.tree, at) {
                Some(at)
            } else {
                right_sibling(&m.tree, at).filter(|&r| is_placeholder(&m.tree, r))
            };
            if let Some(p) = placeholder {
                let before = left_sibling(&m.tree, p)
                    .and_then(|b| m.offset_of(b))
                    .expect("a placeholder follows an atom");
                let o = m.offset_of(p).expect("an atom");
                m.set_selection(before, o);
            }
        }
        if m.selection_is_collapsed() {
            let cursor = m.at(m.position()).expect("an atom");
            let group = typeset::parse::atoms::simple::new_latex_group(&mut m.tree, suffix);
            let parent = m.tree.atom(cursor).parent.unwrap_or(m.root);
            m.tree.add_child_after(parent, group, cursor);
            m.refresh_offsets();
            let last = *m
                .tree
                .branch(group, BranchName::Body)
                .expect("a group has a body")
                .last()
                .expect("atoms");
            let o = m.offset_of(last).expect("an atom");
            m.set_selection(o, o);
        } else {
            let (lo, hi) = m.range();
            let mut content = m.latex_of(lo, hi, true);
            let atoms = m.extract_atoms(lo, hi);
            let replacing_placeholder = atoms.len() == 1 && is_placeholder(&m.tree, atoms[0]);
            if replacing_placeholder {
                content = suffix.to_string();
            }
            let cursor = m.at(lo).expect("an atom");
            let group = typeset::parse::atoms::simple::new_latex_group(&mut m.tree, &content);
            let parent = m.tree.atom(cursor).parent.unwrap_or(m.root);
            m.tree.add_child_after(parent, group, cursor);
            m.refresh_offsets();
            let body = m
                .tree
                .branch(group, BranchName::Body)
                .cloned()
                .expect("a group has a body");
            let (first, last) = (
                m.offset_of(body[0]).expect("an atom"),
                m.offset_of(*body.last().expect("atoms")).expect("an atom"),
            );
            if replacing_placeholder {
                m.set_selection(last, last);
            } else {
                m.set_selection(first, last);
            }
        }
        m.mode = Mode::Latex;
        self.relayout();
    }

    /// The LaTeX group being typed.
    pub(crate) fn latex_group(&self) -> Option<AtomId> {
        (0..=self.model.last_offset())
            .filter_map(|o| self.model.at(o))
            .find(|&a| self.model.tree.is(a, AtomType::LatexGroup))
    }

    /// The group's characters (`typed`: without the suggestion shown after them).
    pub(crate) fn latex_group_body(&self, typed: bool) -> Vec<AtomId> {
        let Some(group) = self.latex_group() else {
            return Vec::new();
        };
        self.model
            .tree
            .branch_atoms(group, BranchName::Body)
            .into_iter()
            .filter(|&a| {
                self.model.tree.is(a, AtomType::Latex)
                    && !(typed
                        && matches!(
                            self.model.tree.atom(a).kind,
                            typeset::parse::AtomKind::Latex {
                                is_suggestion: true,
                                ..
                            }
                        ))
            })
            .collect()
    }

    pub(crate) fn remove_suggestions(&mut self) {
        let group: Vec<AtomId> = self
            .latex_group_body(false)
            .into_iter()
            .filter(|&a| {
                matches!(
                    self.model.tree.atom(a).kind,
                    typeset::parse::AtomKind::Latex {
                        is_suggestion: true,
                        ..
                    }
                )
            })
            .collect();
        let Some(&first) = group.first() else { return };
        let m = &mut self.model;
        let before = left_sibling(&m.tree, first)
            .and_then(|b| m.offset_of(b))
            .expect("a suggestion follows an atom");
        for a in group {
            let parent = m.tree.atom(a).parent.expect("in the group");
            m.tree.remove_child(parent, a);
        }
        m.refresh_offsets();
        m.set_selection(before, before);
    }

    /// A character typed into the command (LatexModeEditor.insert).
    pub(crate) fn latex_insert(&mut self, c: char) {
        let m = &mut self.model;
        if !m.selection_is_collapsed() {
            let (lo, hi) = m.range();
            m.delete_atoms(lo, hi);
        }
        let allowed =
            c.is_alphanumeric() || c == '_' || "!@*()-=+{}[]\\';:?/.,~<>`|$%#&^\" ".contains(c);
        if !allowed {
            return;
        }
        let atom = typeset::parse::atoms::simple::new_latex(&mut m.tree, &c.to_string(), false);
        let mut cursor = m.at(m.position()).expect("an atom");
        if m.tree.is(cursor, AtomType::LatexGroup) {
            cursor = *m
                .tree
                .branch(cursor, BranchName::Body)
                .expect("a body")
                .last()
                .expect("atoms");
        }
        let in_group = m
            .tree
            .atom(cursor)
            .parent
            .is_some_and(|p| m.tree.is(p, AtomType::LatexGroup));
        if !in_group {
            let group = typeset::parse::atoms::simple::new_latex_group(&mut m.tree, "");
            let parent = m.tree.atom(cursor).parent.unwrap_or(m.root);
            m.tree.add_child_after(parent, group, cursor);
            cursor = m.tree.branch(group, BranchName::Body).expect("a body")[0];
        }
        let parent = m.tree.atom(cursor).parent.expect("in the group");
        m.tree.add_child_after(parent, atom, cursor);
        m.refresh_offsets();
        let o = m.offset_of(atom).expect("an atom");
        m.set_selection(o, o);
        self.relayout();
    }

    /// The candidates of the command at the caret (updateAutocomplete).
    pub(crate) fn update_completion(&mut self) {
        self.remove_suggestions();
        let m = &self.model;
        if !m.selection_is_collapsed() {
            self.completion = None;
            return;
        }
        let is_letter = |a: AtomId| {
            m.tree.is(a, AtomType::Latex)
                && m.tree.atom(a).value.as_deref().is_some_and(|v| {
                    v.len() == 1 && (v.as_bytes()[0].is_ascii_alphabetic() || v == "*")
                })
        };
        let mut atom = m.at(m.position());
        while let Some(a) = atom.filter(|&a| is_letter(a)) {
            atom = left_sibling(&m.tree, a);
        }
        let mut command = String::new();
        if let Some(start) = atom.filter(|&a| {
            m.tree.is(a, AtomType::Latex) && m.tree.atom(a).value.as_deref() == Some("\\")
        }) {
            command.push('\\');
            let mut next = right_sibling(&m.tree, start);
            while let Some(n) = next.filter(|&n| is_letter(n)) {
                command.push_str(m.tree.atom(n).value.as_deref().unwrap_or(""));
                next = right_sibling(&m.tree, n);
            }
        }
        let suggestions =
            crate::completion::suggest(&command, self.candidate_count, &self.personal, now_ms());
        if suggestions.is_empty() {
            self.completion = None;
            return;
        }
        self.suggestion_index = 0;
        self.completion = self.latex_group().map(|g| (g, suggestions));
    }

    /// Leave typing a command (complete): accept the candidate (or what was typed), or drop it.
    pub(crate) fn complete(&mut self, how: Completion) -> bool {
        let Some(group) = self.latex_group() else {
            return false;
        };
        // a wrapper's LaTeX box completes through the wrapper
        if self
            .source_wrapper
            .as_ref()
            .is_some_and(|w| w.group == group)
        {
            return how == Completion::Reject && self.cancel_source_wrapper(false);
        }
        let selected = self
            .completion
            .as_ref()
            .filter(|(g, _)| *g == group)
            .and_then(|(_, s)| s.get(self.suggestion_index).cloned());
        let semantic = how == Completion::AcceptAll && selected.is_some();
        let wrapper_slot = self.pending_command_slot;
        let typed: String = self
            .latex_group_body(true)
            .iter()
            .map(|&a| self.model.tree.atom(a).value.clone().unwrap_or_default())
            .collect();
        // an accepted candidate is a use of it
        if let Some(c) = selected.as_ref().filter(|_| semantic) {
            self.personal.record(&c.id, now_ms());
        }
        let latex = if semantic {
            selected.as_ref().expect("checked").latex.clone()
        } else {
            typed
        };
        self.completion = None;
        let m = &mut self.model;
        let before = left_sibling(&m.tree, group).expect("a group follows an atom");
        let parent = m.tree.atom(group).parent.expect("in a slot");
        m.tree.remove_child(parent, group);
        m.refresh_offsets();
        let o = m.offset_of(before).expect("an atom");
        m.set_selection(o, o);
        m.mode = Mode::Math;
        if how == Completion::Reject {
            self.pending_command_slot = None;
            self.relayout();
            return true;
        }
        // a variant or an accent is typed as a wrapper: its LaTeX box stays open around its argument
        if let Some(command) = selected
            .filter(|_| semantic)
            .and_then(|c| wrapper_command(&c.command))
        {
            let started =
                self.start_source_wrapper(&format!("{command}{{\\placeholder{{}}}}"), wrapper_slot);
            self.relayout();
            if started {
                return true;
            }
        }
        let style = self.char_style(&latex);
        self.insert(
            &latex,
            Insertion::ReplaceSelection,
            After::Placeholder,
            Styled::Typed(style),
        );
        self.model.mode = Mode::Math;
        true
    }

    /// The candidates showing (they show while a command is typed and has some): the list, the current one, and the
    /// first of the page of nine the number keys pick from.
    pub fn candidates(&self) -> Option<(&[crate::completion::Candidate], usize, usize)> {
        let (_, list) = self
            .completion
            .as_ref()
            .filter(|(_, l)| !l.is_empty() && self.model.mode == Mode::Latex)?;
        let current = self.suggestion_index;
        Some((list, current, current - current % 9))
    }

    /// A click on a candidate: it is accepted.
    pub fn pick_candidate(&mut self, index: usize) {
        if self
            .candidates()
            .is_some_and(|(list, ..)| index < list.len())
        {
            self.suggestion_index = index;
            let before = self.snapshot();
            self.complete(Completion::AcceptAll);
            self.record(before, crate::history::EditKind::Replace);
            self.relayout();
        }
    }
}

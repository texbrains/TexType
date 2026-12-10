//! Typing into the formula (ui/kernel/src/kernel/editor-mathfield: insertMathModeChar, the math and text mode editors,
//! the inline shortcut buffer): characters in math and text, symbol sequences, Space, scripts, and inserting LaTeX
//! with the caret's rule and the typed style.

use crate::editor::*;
use crate::model::Mode;
use crate::navigation::{self, go_to_stop};
use crate::structures::{is_last_sibling, is_placeholder, right_sibling};
use std::collections::HashMap;
use std::rc::Rc;
use typeset::parse::parser::{parse_latex, ParseLatexOptions};
use typeset::parse::tokenizer::MacroArgs;
use typeset::parse::{AtomId, AtomType, Branch, BranchName, Context, ParseMode};

impl Editor {
    /// A printable key in math joins the keys typed before it; a symbol sequence they end with (`+-`, `->`) is
    /// replaced by its command, from the state before its first key.
    pub(crate) fn inline_shortcut(&mut self, c: char) -> bool {
        if self.model.selection_is_placeholder() || !self.shortcut_run_holds() {
            self.shortcut_buffer.clear();
        }
        let mut keys = self
            .shortcut_buffer
            .last()
            .map(|(_, k)| k.clone())
            .unwrap_or_default();
        keys.push(c);
        self.shortcut_buffer
            .push((self.model.state(), keys.clone()));
        let found = (0..keys.len()).find_map(|start| {
            let candidate: String = keys[start..].iter().collect();
            crate::judgment::dictionary::symbol_sequence(&candidate).map(|s| (start, s))
        });
        let Some((start, shortcut)) = found else {
            // Space ends a run of keys
            if c == ' ' {
                self.shortcut_buffer.clear();
            }
            return false;
        };
        let state = self.shortcut_buffer[self.shortcut_buffer.len() - (keys.len() - start)]
            .0
            .clone();
        self.model.set_state(&state);
        let style = self.insert_style();
        self.insert(
            shortcut,
            Insertion::ReplaceSelection,
            After::Placeholder,
            Styled::Typed(style),
        );
        self.remove_isolated_space();
        if !self.model.selection_is_collapsed() {
            self.shortcut_buffer.clear();
        }
        true
    }

    /// A text-mode space between math before the converted shortcut goes (removeIsolatedSpace; as in today's
    /// editor, the math atom before the space is what is removed).
    pub(crate) fn remove_isolated_space(&mut self) {
        let m = &mut self.model;
        let mut i = m.position();
        while i > 0
            && m.at(i - 1)
                .is_some_and(|a| m.tree.atom(a).mode == ParseMode::Math)
        {
            i -= 1;
        }
        let Some(i) = i.checked_sub(1) else { return };
        let (Some(space), Some(before)) = (m.at(i), i.checked_sub(1).and_then(|b| m.at(b))) else {
            return;
        };
        if m.tree.atom(space).mode == ParseMode::Text
            && m.tree.atom(space).value.as_deref() == Some(" ")
            && m.tree.atom(before).mode == ParseMode::Math
        {
            let parent = m.tree.atom(before).parent.expect("in a slot");
            m.tree.remove_child(parent, before);
            m.refresh_offsets();
            let p = m.position() - 1;
            m.set_selection(p, p);
            self.relayout();
        }
    }

    /// Text typed (onInput): in math each character as its own key.
    pub fn text(&mut self, text: &str) {
        match self.model.mode() {
            Mode::Math => {
                for c in text.chars() {
                    self.insert_math_char(c);
                }
            }
            Mode::Latex => {
                self.remove_suggestions();
                for c in text.chars() {
                    self.latex_insert(c);
                    // one character typed into a wrapper commits it
                    if self.maybe_auto_commit_wrapper() {
                        self.relayout();
                        return;
                    }
                }
                self.update_completion();
            }
            Mode::Text => {
                // the selection's style, or the caret's neighbour's, under the field's own
                let style = {
                    let m = &self.model;
                    let source = if m.selection_is_collapsed() {
                        m.at(m.position())
                    } else {
                        m.at(m.range().0 + 1)
                    };
                    source
                        .map(|a| m.tree.atom(a).style.clone())
                        .unwrap_or_default()
                        .merged(&self.default_style)
                };
                for c in text.chars() {
                    self.insert_text_char(c, &style);
                }
            }
        }
    }

    /// A character typed in text (TextModeEditor.insert): TeX's special characters as their text commands.
    pub(crate) fn insert_text_char(&mut self, c: char, style: &typeset::parse::types::Style) {
        let escaped = match c {
            '\\' => "\\textbackslash ".to_string(),
            '#' => "\\#".to_string(),
            '%' => "\\%".to_string(),
            '&' => "\\&".to_string(),
            '_' => "\\_".to_string(),
            '{' => "\\textbraceleft ".to_string(),
            '}' => "\\textbraceright ".to_string(),
            '^' => "\\textasciicircum ".to_string(),
            '~' => "\\textasciitilde ".to_string(),
            '£' => "\\textsterling ".to_string(),
            '$' => "\\$".to_string(),
            c => c.to_string(),
        };
        let m = &mut self.model;
        if !m.selection_is_collapsed() {
            let (lo, hi) = m.range();
            m.delete_atoms(lo, hi);
        }
        let tree = std::mem::take(&mut m.tree);
        let (tree, new_atoms) = parse_latex(
            tree,
            &escaped,
            ParseLatexOptions {
                context: Some(Context::default_context()),
                parse_mode: ParseMode::Text,
                ..ParseLatexOptions::default()
            },
        );
        m.tree = tree;
        if new_atoms.is_empty() {
            return;
        }
        for &a in &new_atoms {
            m.tree.apply_style(a, style, true);
        }
        self.apply_typing_style(&new_atoms);
        let m = &mut self.model;
        let cursor = m.at(m.position()).expect("the caret is at an atom");
        let parent = m.tree.atom(cursor).parent.unwrap_or(m.root);
        let last = m
            .tree
            .add_children_after(parent, &new_atoms, cursor)
            .expect("atoms");
        m.refresh_offsets();
        let o = m.offset_of(last).expect("an atom");
        m.set_selection(o, o);
        self.relayout();
    }

    /// A character typed in math (insertMathModeChar).
    pub(crate) fn insert_math_char(&mut self, c: char) {
        match c {
            // moving into a script is a command: it ends a run of keys
            '^' | '_' => {
                self.shortcut_buffer.clear();
                let branch = if c == '^' {
                    BranchName::Superscript
                } else {
                    BranchName::Subscript
                };
                return self.move_to_script(branch);
            }
            ' ' => return self.space(),
            _ => {}
        }
        let was_placeholder = self.model.selection_is_placeholder();
        let input = match c {
            '{' => "\\lbrace".to_string(),
            '}' => "\\rbrace".to_string(),
            '&' => "\\&".to_string(),
            '#' => "\\#".to_string(),
            '$' => "\\$".to_string(),
            '%' => "\\%".to_string(),
            '~' => "\\~".to_string(),
            '\\' => "\\backslash".to_string(),
            c => c.to_string(),
        };
        let after = if was_placeholder {
            After::After
        } else {
            After::Placeholder
        };
        let mut style = self.char_style(&c.to_string());
        // a letter or digit replacing a placeholder takes its style (a font command's empty slot)
        if was_placeholder && c.is_ascii_alphanumeric() {
            let (lo, hi) = self.model.range();
            let placeholder = self.model.at(lo.max(hi)).expect("the placeholder");
            style = style.merged(&self.model.tree.atom(placeholder).style);
        }
        if !self.insert(
            &input,
            Insertion::ReplaceSelection,
            after,
            Styled::Typed(style),
        ) {
            return;
        }
        let inserted = self.model.at(self.model.position());
        if !self.auto_exit_accent(inserted) {
            self.auto_exit_script(inserted);
        }
    }

    /// `^` or `_`: into the atom's script (a new one; an atom that takes no scripts gets a subsup beside it).
    pub(crate) fn move_to_script(&mut self, branch: BranchName) {
        let m = &mut self.model;
        m.collapse_selection(true);
        let mut target = m.at(m.position()).expect("the caret is at an atom");
        if m.tree.atom(target).subsup_placement.is_none() {
            let next = right_sibling(&m.tree, target).filter(|&n| m.tree.is(n, AtomType::Subsup));
            target = match next {
                Some(n) => n,
                None => {
                    let style = m.tree.atom(target).style.clone();
                    let subsup =
                        typeset::parse::atoms::simple::new_subsup(&mut m.tree, Some(style));
                    let parent = m
                        .tree
                        .atom(target)
                        .parent
                        .expect("a typed atom has a parent");
                    m.tree.add_child_after(parent, subsup, target);
                    subsup
                }
            };
        }
        m.tree.create_branch(target, branch);
        m.refresh_offsets();
        let list = m.tree.branch(target, branch).cloned().expect("made above");
        let (first, last) = (
            m.offset_of(list[0]).expect("an atom"),
            m.offset_of(*list.last().expect("atoms")).expect("an atom"),
        );
        m.set_selection(first, last);
        self.relayout();
    }

    /// Space: beside a text run a word space of that text, anywhere else a visible space (\ ).
    pub(crate) fn space(&mut self) {
        // beside a text run the space is the text's (a word space)
        if self.model.selection_is_collapsed()
            && crate::text::beside_text_run(&self.model, self.model.position())
        {
            self.insert_text_char(' ', &typeset::parse::types::Style::new());
            return;
        }
        self.insert(
            "\\ ",
            Insertion::ReplaceSelection,
            After::After,
            Styled::Plain,
        );
    }

    /// After a character typed into an accent's body (typed as a wrapper), the caret leaves the accent.
    pub(crate) fn auto_exit_accent(&mut self, atom: Option<AtomId>) -> bool {
        let Some(atom) = atom else { return false };
        let m = &mut self.model;
        if m.tree.is(atom, AtomType::Accent) && is_accent_source(&m.tree.atom(atom).command) {
            let target = m.offset_of(atom).expect("an atom");
            if target != m.position() {
                m.set_selection(target, target);
                return true;
            }
        }
        let mut current = atom;
        while let Some(parent) = m.tree.atom(current).parent {
            if m.tree.is(parent, AtomType::Accent) {
                if !is_accent_source(&m.tree.atom(parent).command) || current != atom {
                    return false;
                }
                let target = m.offset_of(parent).expect("an atom");
                if target == m.position() {
                    return false;
                }
                m.set_selection(target, target);
                return true;
            }
            current = parent;
        }
        false
    }

    /// After the first character typed into a superscript or subscript, the caret leaves the script (once per
    /// script; the still empty other script of the pair is filled first), when the settings say so for that script.
    pub(crate) fn auto_exit_script(&mut self, atom: Option<AtomId>) -> bool {
        let Some(atom) = atom else { return false };
        let Some(Branch::Named(branch @ (BranchName::Superscript | BranchName::Subscript))) =
            self.model.tree.atom(atom).parent_branch
        else {
            return false;
        };
        if !self.script_exits(branch) {
            return false;
        }
        let m = &mut self.model;
        let Some(parent) = m.tree.atom(atom).parent else {
            return false;
        };
        if is_bounded_operator(&m.tree, parent) {
            return false;
        }
        let key = m
            .tree
            .branch(parent, branch)
            .and_then(|b| b.first().copied())
            .unwrap_or(parent);
        if self.exited_scripts.contains(&key) {
            return false;
        }
        self.exited_scripts.push(key);
        if m.tree.atom(parent).parent.is_none() {
            return false;
        }
        let sibling = if branch == BranchName::Subscript {
            BranchName::Superscript
        } else {
            BranchName::Subscript
        };
        let others = m.tree.branch_atoms(parent, sibling);
        if others.len() == 1 && is_placeholder(&m.tree, others[0]) {
            let p = m.offset_of(others[0]).expect("an atom");
            m.set_selection(p - 1, p);
            return true;
        }
        let target = m.offset_of(parent).expect("an atom");
        if target == m.position() {
            return false;
        }
        m.set_selection(target, target);
        true
    }

    /// Whether a superscript (or subscript) is left by itself once typed in (the settings).
    pub(crate) fn script_exits(&self, branch: BranchName) -> bool {
        if branch == BranchName::Subscript {
            self.auto_exit_subscript
        } else {
            self.auto_exit_superscript
        }
    }

    /// Insert LaTeX at the caret (MathModeEditor.insert).
    pub fn insert(
        &mut self,
        input: &str,
        insertion: Insertion,
        after: After,
        styled: Styled,
    ) -> bool {
        // the slot the inserted atoms fill: the selected placeholder's, a command's typed over a placeholder, or the
        // slot of the atom they follow
        let slot = self.insertion_slot();
        self.pending_command_slot = None;
        // a variant or accent template opens as its source wrapper
        if crate::source_wrapper::wrapper_template(input).is_some() {
            let m = &mut self.model;
            match insertion {
                Insertion::ReplaceSelection if !m.selection_is_collapsed() => {
                    let (lo, hi) = m.range();
                    m.delete_atoms(lo, hi);
                }
                Insertion::InsertBefore => {
                    m.collapse_selection(false);
                }
                Insertion::InsertAfter => {
                    m.collapse_selection(true);
                }
                _ => {}
            }
            if self.start_source_wrapper(input, slot) {
                self.relayout();
                return true;
            }
        }
        let m = &mut self.model;
        // 1. the selection's LaTeX is the argument #0; the selection goes
        let selected = m.latex_of(m.range().0, m.range().1, false);
        match insertion {
            Insertion::ReplaceSelection => {
                let (lo, hi) = m.range();
                m.delete_atoms(lo, hi);
            }
            Insertion::InsertBefore => {
                m.collapse_selection(false);
            }
            Insertion::InsertAfter => {
                m.collapse_selection(true);
            }
        }
        // a placeholder right after or before the caret goes
        let pos = m.position();
        let current = m.at(pos);
        if current.is_some_and(|a| !is_last_sibling(&m.tree, a))
            && m.at(pos + 1).is_some_and(|a| is_placeholder(&m.tree, a))
        {
            m.delete_atoms(pos, pos + 1);
        } else if current.is_some_and(|a| is_placeholder(&m.tree, a)) && pos > 0 {
            m.delete_atoms(pos - 1, pos);
        }
        // 2. the atoms of the input
        let placeholder = "\\placeholder{}".to_string();
        let mut args = HashMap::new();
        args.insert("?".to_string(), placeholder.clone());
        args.insert(
            "@".to_string(),
            if selected.is_empty() {
                placeholder.clone()
            } else {
                selected.clone()
            },
        );
        args.insert(
            "0".to_string(),
            if selected.is_empty() {
                placeholder
            } else {
                selected
            },
        );
        let tree = std::mem::take(&mut m.tree);
        let (tree, new_atoms) = parse_latex(
            tree,
            input,
            ParseLatexOptions {
                context: Some(Context::default_context()),
                parse_mode: ParseMode::Math,
                args: Some(Rc::new(MacroArgs(args))),
                ..ParseLatexOptions::default()
            },
        );
        m.tree = tree;
        if new_atoms.is_empty() {
            return false;
        }
        // the style: the typed style on atoms that have none, then the typing style on new glyphs (not on what the
        // selection brought back as an argument)
        if let Styled::Typed(style) = &styled {
            for &a in &new_atoms {
                m.tree.apply_style(a, style, true);
            }
        }
        let used_argument = ["#0", "#@", "#?"].iter().any(|a| input.contains(a));
        if styled != Styled::Preserve && !used_argument {
            self.apply_typing_style(&new_atoms);
        }
        if let Some(s) = slot {
            for &a in &new_atoms {
                self.slots.insert(a, s);
            }
        }
        let m = &mut self.model;
        // 3. into the tree after the caret
        let cursor = m.at(m.position()).expect("the caret is at an atom");
        let parent = m.tree.atom(cursor).parent.unwrap_or(m.root);
        m.tree.add_children_after(parent, &new_atoms, cursor);
        m.refresh_offsets();
        // 4. the caret
        let last = *new_atoms.last().expect("atoms");
        match after {
            After::Placeholder => {
                if let Some(slot) = navigation::first_empty_slot_stop(m, &new_atoms) {
                    go_to_stop(m, slot);
                } else {
                    let body = m.tree.branch(last, BranchName::Body).cloned();
                    match body.filter(|b| b.len() == 1) {
                        Some(b) => {
                            let start = m.offset_of(b[0]).expect("an atom");
                            m.set_selection(start, start + 1);
                        }
                        None => {
                            let o = m.offset_of(last).expect("an atom");
                            m.set_selection(o, o);
                        }
                    }
                }
            }
            After::After => {
                let o = m.offset_of(last).expect("an atom");
                m.set_selection(o, o);
            }
            After::Before => {}
            After::Item => {
                let (a, o) = (m.anchor(), m.offset_of(last).expect("an atom"));
                m.set_selection(a, o);
            }
        }
        self.relayout();
        true
    }

    /// Where inserted atoms land structurally (MathModeEditor.insert): the selected placeholder's slot, the slot of the
    /// placeholder a command typed in the LaTeX box replaced (moved to the caret's slot if it left it), or the live
    /// slot of the atom at the caret.
    pub(crate) fn insertion_slot(&self) -> Option<crate::delete::StructuralSlot> {
        let m = &self.model;
        let anchor = m.at(m.position());
        if m.selection_is_placeholder() {
            let selected = m.at(m.range().1).expect("the placeholder");
            if m.tree.is(selected, typeset::parse::AtomType::Placeholder) {
                return crate::delete::fresh_slot(&m.tree, selected);
            }
        }
        if let Some(pending) = self.pending_command_slot {
            return Some(
                match anchor.map(|a| (m.tree.atom(a).parent, m.tree.atom(a).parent_branch)) {
                    Some((Some(parent), Some(branch))) if parent != pending.parent => {
                        crate::delete::StructuralSlot {
                            parent,
                            branch,
                            after: anchor,
                        }
                    }
                    _ => pending,
                },
            );
        }
        self.live_slot(anchor)
    }
}

//! The keys and edits as the rows take them (rowKeys.ts, rowEdits.ts): Select All, leaving or deleting a selection
//! across rows, undo and redo, the row-level Backspace, then the active row's formula; what its key asks of the rows
//! (split the row, the alignment marker, the next row) is done here. An edit on a selection across rows replaces all
//! of it.

use super::Rows;
use crate::editor::{After, Editor, HostAction, Insertion, Key, Modifiers, Styled};

/// The marker of an explicit alignment point at a row's top level (alignmentMarkers.ts): written `&` in an align
/// environment, a zero-width atom in the formula.
pub const ALIGNMENT_MARKER: &str = "\\class{kernel-align-marker}{\\kern0pt}";

impl Rows {
    /// A key (a character key is `Key::Char`).
    pub fn key(&mut self, key: Key, m: Modifiers) {
        let plain = !m.shift && !m.ctrl && !m.alt;
        if m.ctrl && !m.shift && !m.alt && matches!(key, Key::Char('a' | 'A')) {
            self.select_all();
            return;
        }
        // Ctrl+Z undoes, Ctrl+Y and Ctrl+Shift+Z redo
        if m.ctrl && !m.alt {
            match key {
                Key::Char('z' | 'Z') if !m.shift => {
                    self.clear_across();
                    self.undo();
                    return;
                }
                Key::Char('z' | 'Z' | 'y' | 'Y') => {
                    self.clear_across();
                    self.redo();
                    return;
                }
                _ => {}
            }
        }
        let moves = matches!(
            key,
            Key::Left | Key::Right | Key::Up | Key::Down | Key::Home | Key::End
        );
        // a move ends the edit being grouped (the next edit is a step of its own)
        if moves {
            self.history.commit();
        }
        // one row selected as the rows select: an edit is the formula's own, then the selection ends at the caret
        // (Shift with a move grows the formula's own selection)
        if self.across.is_some_and(|a| a.anchor.row == a.focus.row)
            && (!moves || m.shift)
            && key != Key::Escape
        {
            self.across = None;
            self.formula_key(key, m);
            if !moves {
                self.collapse_active();
            }
            return;
        }
        if self.across.is_some() {
            match key {
                Key::Left
                | Key::Right
                | Key::Up
                | Key::Down
                | Key::Home
                | Key::End
                | Key::Escape
                    if !m.shift =>
                {
                    let backwards = matches!(key, Key::Left | Key::Up | Key::Home);
                    self.collapse_across(backwards, key == Key::Escape);
                    return;
                }
                Key::Backspace | Key::Delete if plain => {
                    self.delete_across();
                    return;
                }
                Key::Char(_) | Key::Enter if !m.ctrl && !m.alt => {
                    self.replace_across(|rows| rows.formula_key(key, m));
                    return;
                }
                // other keys (Shift with a move, Tab) start from the selection's end
                _ => self.collapse_across(false, false),
            }
        }
        if key == Key::Backspace && plain {
            let e = self.active_editor();
            if e.model.selection_is_collapsed() && e.latex_group().is_none() {
                if e.model.latex().trim().is_empty() && self.rows.len() > 1 {
                    self.remove_empty_row();
                    return;
                }
                if e.model.position() == 0 && self.active > 0 {
                    self.join_previous();
                    return;
                }
            }
        }
        self.formula_key(key, m);
    }

    /// The key in the active row's formula, and what it asks of the rows.
    fn formula_key(&mut self, key: Key, m: Modifiers) {
        let (action, exit) = self.in_active(true, |e| {
            e.vertical_exit = None;
            let action = e.key(key, m);
            (action, e.vertical_exit.take())
        });
        match action {
            Some(HostAction::SplitRow) => self.split_row(),
            Some(HostAction::AlignmentMarker) => {
                self.edit(|e| {
                    e.insert(
                        ALIGNMENT_MARKER,
                        Insertion::ReplaceSelection,
                        After::After,
                        Styled::Plain,
                    )
                });
            }
            None => {}
        }
        if let Some(direction) = exit {
            self.move_vertical(direction);
        }
    }

    /// Text an input method committed: typed in the active row (over a selection across rows, replacing it). Windows'
    /// input methods hand some keys over as committed text (`\`, punctuation, letters in their English mode): a
    /// character a key types is that key, so `\` starts a command whichever way it came; the rest is typed as it is.
    pub fn commit_text(&mut self, text: &str) {
        let mut rest = String::new();
        for c in text.chars() {
            if c.is_ascii_graphic() || c == ' ' {
                if !rest.is_empty() {
                    let typed = std::mem::take(&mut rest);
                    self.edit(|e| e.commit_text(&typed));
                }
                self.key(Key::Char(c), Modifiers::default());
            } else {
                rest.push(c);
            }
        }
        if !rest.is_empty() {
            self.edit(|e| e.commit_text(&rest));
        }
    }

    /// An edit of the active row's formula from outside the keys (a toolbar button, a candidate picked, a style):
    /// one step of the history; on a selection across rows it replaces the selection.
    pub fn edit<R>(&mut self, f: impl FnOnce(&mut Editor) -> R) -> R {
        let one_row = self.across.is_some_and(|a| a.anchor.row == a.focus.row);
        if one_row {
            self.across = None;
        }
        if self.across.is_some() {
            return self.replace_across(|rows| rows.in_active(true, f));
        }
        self.history.commit();
        let before = self.state();
        let result = self.in_active(false, f);
        if one_row {
            self.collapse_active();
        }
        self.push(before);
        result
    }

    /// The active row's selection ends at its caret (clearMultiLineSelection).
    fn collapse_active(&mut self) {
        let m = &mut self.rows[self.active].editor.model;
        if !m.selection_is_collapsed() {
            let p = m.position().min(m.last_offset());
            m.set_selection(p, p);
        }
    }

    /// A style button: on a selection across rows every row's part is styled (one step), else the active row's
    /// selection.
    pub fn style(&mut self, style: crate::styling::SelectionStyle) -> bool {
        let Some((start, end)) = self.across_range() else {
            return self.edit(|e| e.style_selection(style));
        };
        self.history.commit();
        let before = self.state();
        let active = self.active;
        let mut changed = false;
        for row in start.row..=end.row {
            self.active = row;
            changed |= self.in_active(false, |e| e.style_selection(style.clone()));
        }
        self.active = active;
        self.push(before);
        changed
    }

    /// The style for what is typed next (None: off); it goes with the caret from row to row.
    pub fn set_typing_style(&mut self, style: Option<crate::styling::TypingStyle>) {
        self.typing_style = style;
    }
}

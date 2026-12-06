//! The selection across rows (rowsSelection.ts, AxMath): made with the mouse, Shift+press or Select All. Across rows
//! each end stands at the top level of its formula (an end inside a structure takes the whole structure); every row
//! it covers holds its part as its own selection. Deleting it joins its first and last rows; an edit replaces all of
//! it.

use super::{Point, Rows};
use crate::model::Model;

/// The two ends of a selection across rows, as made (each row holds its part of it).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Across {
    pub anchor: Point,
    pub focus: Point,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Side {
    Start,
    End,
}

/// A stop at the top level of the formula (topLevelStop): a stop inside a structure becomes the stop before the
/// structure (the selection's start) or after it (its end).
pub(crate) fn top_level_stop(model: &Model, offset: usize, side: Side) -> usize {
    let tree = &model.tree;
    let Some(mut atom) = model.at(offset) else {
        return offset;
    };
    if tree.atom(atom).parent == Some(model.root) || atom == model.root {
        return offset;
    }
    while let Some(parent) = tree.atom(atom).parent {
        if parent == model.root {
            break;
        }
        atom = parent;
    }
    match side {
        Side::End => model.offset_of(atom).expect("an atom of the formula"),
        Side::Start => crate::structures::left_sibling(tree, atom)
            .and_then(|s| model.offset_of(s))
            .unwrap_or(0),
    }
}

impl Rows {
    /// The selection from `anchor` to `focus` (selectRowsBetween): across rows the rows', in one row the formula's
    /// own.
    pub fn select_rows(&mut self, anchor: Point, focus: Point) {
        if anchor.row != focus.row {
            self.select_across(anchor, focus);
            return;
        }
        self.clear_across();
        self.activate(focus.row);
        let m = &mut self.rows[focus.row].editor.model;
        crate::selection::select(m, anchor.offset, focus.offset);
    }

    /// A selection across rows (applyMultiLineSelection): each row it covers selects its part; the rows it leaves
    /// keep only their caret. The focus's row is the active one.
    pub(crate) fn select_across(&mut self, anchor: Point, focus: Point) {
        let forward = (anchor.row, anchor.offset) <= (focus.row, focus.offset);
        let (start, end) = if forward {
            (anchor, focus)
        } else {
            (focus, anchor)
        };
        let across = start.row != end.row;
        let start_offset = if across {
            top_level_stop(
                &self.rows[start.row].editor.model,
                start.offset,
                Side::Start,
            )
        } else {
            start.offset
        };
        let end_offset = if across {
            top_level_stop(&self.rows[end.row].editor.model, end.offset, Side::End)
        } else {
            end.offset
        };
        for (i, row) in self.rows.iter_mut().enumerate() {
            let m = &mut row.editor.model;
            let last = m.last_offset();
            if i < start.row || i > end.row {
                let p = m.position().min(last);
                m.set_selection(p, p);
                continue;
            }
            let lo = if i == start.row { start_offset } else { 0 };
            let hi = if i == end.row { end_offset } else { last };
            let (lo, hi) = (lo.min(hi), lo.max(hi));
            if forward {
                m.set_selection(lo, hi);
            } else {
                m.set_selection(hi, lo);
            }
        }
        if self.active != focus.row {
            self.activate(focus.row);
        }
        self.across = Some(Across { anchor, focus });
    }

    /// The selection across rows ends: its rows keep their caret.
    pub(crate) fn clear_across(&mut self) {
        if self.across.take().is_none() {
            return;
        }
        for row in &mut self.rows {
            let m = &mut row.editor.model;
            if !m.selection_is_collapsed() {
                let p = m.position().min(m.last_offset());
                m.set_selection(p, p);
            }
        }
    }

    /// The selection across rows as its rows hold it: its first row's start and its last row's end.
    pub fn across_range(&self) -> Option<(Point, Point)> {
        let a = self.across?;
        let (first, last) = (a.anchor.row.min(a.focus.row), a.anchor.row.max(a.focus.row));
        Some((
            Point {
                row: first,
                offset: self.rows[first].editor.model.range().0,
            },
            Point {
                row: last,
                offset: self.rows[last].editor.model.range().1,
            },
        ))
    }

    /// Ctrl+A: every row selected. One row too is selected as the rows select (an arrow leaves it at its start or
    /// end), though an edit there is the formula's own.
    pub(crate) fn select_all(&mut self) {
        self.history.commit();
        let last_row = self.rows.len() - 1;
        let end = self.rows[last_row].editor.model.last_offset();
        self.select_across(
            Point { row: 0, offset: 0 },
            Point {
                row: last_row,
                offset: end,
            },
        );
    }

    /// An arrow, Home, End or Escape without Shift on a selection across rows: the caret at its start (Left, Up,
    /// Home), its end (Right, Down, End), or where the active row's part ends (Escape).
    pub(crate) fn collapse_across(&mut self, backwards: bool, escape: bool) {
        let Some((start, end)) = self.across_range() else {
            return;
        };
        let target = if escape {
            Point {
                row: self.active,
                offset: self.rows[self.active].editor.model.range().1,
            }
        } else if backwards {
            start
        } else {
            end
        };
        self.clear_across();
        self.activate(target.row);
        self.caret_at(target.offset);
    }

    /// The rows of the selection across rows joined: the first row's text before it and the last row's after it
    /// meet at the caret, the rows between go (deleteMultiLineSelection). Not a step of the history by itself.
    fn join_across(&mut self) {
        let Some((start, end)) = self.across_range() else {
            return;
        };
        let suffix = {
            let m = &self.rows[end.row].editor.model;
            m.latex_of(end.offset, m.last_offset(), true)
        };
        self.across = None;
        self.active = start.row;
        self.rows.drain(start.row + 1..=end.row);
        self.in_active(false, |e| {
            if !e.model.selection_is_collapsed() {
                let (lo, hi) = e.model.range();
                e.model.delete_atoms(lo, hi);
            }
            let caret = e.model.position();
            if !suffix.is_empty() {
                let last = e.model.last_offset();
                e.model.set_selection(last, last);
                e.insert(
                    &suffix,
                    crate::editor::Insertion::ReplaceSelection,
                    crate::editor::After::After,
                    crate::editor::Styled::Preserve,
                );
            }
            e.model.set_selection(caret, caret);
            e.model.mode = crate::text::caret_mode(&e.model, caret);
            e.relayout();
        });
    }

    /// Backspace, Delete or Cut on a selection across rows: its rows joined, one step of the history.
    pub(crate) fn delete_across(&mut self) {
        self.history.commit();
        let before = self.state();
        self.join_across();
        self.push(before);
    }

    /// An edit on a selection across rows (finishRowsSelectionEdit): the selection's rows joined, then the edit
    /// done where they meet; one step of the history.
    pub(crate) fn replace_across<R>(&mut self, edit: impl FnOnce(&mut Rows) -> R) -> R {
        self.history.commit();
        let before = self.state();
        self.join_across();
        self.batch = true;
        let result = edit(self);
        self.batch = false;
        self.push(before);
        result
    }
}

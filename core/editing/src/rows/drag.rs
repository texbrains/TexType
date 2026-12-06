//! Dragging a selection (rowsDrag.ts, selection-drag.ts; ui/kernel/EDITING.md §6.12): a press on a selection's
//! highlight drags it, before Shift is looked at. The drag starts when the pointer leaves the device pixel it was
//! pressed in, or when the window says the press was held (MFC's 200 ms). Letting go on the selection itself (or its
//! edges), or before the drag started, is a click there; elsewhere the selection moves there, or is copied (Ctrl at
//! the release), and the dropped part is selected. Within one formula the move is one edit of it; between rows, and
//! for a selection across rows, one step of the rows. Below every row the last place stays.

use super::structure::join_latex;
use super::{DisplayStyle, Point, Row, RowMode, Rows};

/// What is dragged: a formula's own selection, or a selection across rows (its first row's start, its last row's end).
#[derive(Debug, Clone, Copy)]
enum Source {
    Formula {
        row: usize,
        start: usize,
        end: usize,
    },
    Rows {
        start: Point,
        end: Point,
    },
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Drag {
    source: Source,
    /// the device pixel pressed
    from: (i64, i64),
    started: bool,
    target: Option<Point>,
}

/// A row of the rows after a drop: one kept (by its old index) or a new one, with its LaTeX.
struct Planned {
    keep: Option<usize>,
    latex: String,
    mode: RowMode,
    display: DisplayStyle,
}

impl Rows {
    fn device(&self, x: f64, y: f64) -> (i64, i64) {
        let s = self.metrics.device_pixel_ratio;
        ((x * s).trunc() as i64, (y * s).trunc() as i64)
    }

    /// A press on a selection's highlight starts dragging it (true).
    pub(crate) fn press_on_selection(&mut self, x: f64, y: f64) -> bool {
        let frames = self.frames();
        let on = |rows: &Rows, row: usize| {
            let fx = super::pointer::formula_x(&frames, row, x);
            rows.rows[row]
                .editor
                .point_on_selection(&rows.pointer_frame(&frames, row), fx, y)
        };
        let source = match self.across_range().filter(|(s, e)| s.row != e.row) {
            Some((start, end)) => (start.row..=end.row)
                .any(|row| on(self, row))
                .then_some(Source::Rows { start, end }),
            None => on(self, self.active).then(|| {
                let (start, end) = self.active_editor().model.range();
                Source::Formula {
                    row: self.active,
                    start,
                    end,
                }
            }),
        };
        let Some(source) = source else {
            return false;
        };
        self.drag = Some(Drag {
            source,
            from: self.device(x, y),
            started: false,
            target: None,
        });
        true
    }

    /// The pointer moved during a drag (false: no drag).
    pub(crate) fn drag_to(&mut self, x: f64, y: f64) -> bool {
        let Some(mut drag) = self.drag else {
            return false;
        };
        if !drag.started && self.device(x, y) == drag.from {
            return true;
        }
        drag.started = true;
        let frames = self.frames();
        if let Some(point) = self.point_at(&frames, x, y, None) {
            drag.target = Some(point);
        }
        self.drag = Some(drag);
        true
    }

    /// The press was held long enough: the drag starts where it was pressed.
    pub fn hold(&mut self, x: f64, y: f64) {
        if self.drag.is_some_and(|d| !d.started) {
            let from = self.drag.map(|d| d.from);
            self.drag_to(x, y);
            if let (Some(d), Some(from)) = (self.drag.as_mut(), from) {
                d.from = from;
                d.started = true;
            }
        }
    }

    /// The pointer is outside the editor's visible area: no place to drop.
    pub fn drag_outside(&mut self) {
        if let Some(d) = self.drag.as_mut() {
            d.started = true;
            d.target = None;
        }
    }

    /// Esc, the right button, a release outside the editor: the drag ends, nothing dropped.
    pub fn cancel_drag(&mut self) {
        self.drag = None;
    }

    /// Where a drag would drop now (the window draws its caret there).
    pub fn drop_target(&self) -> Option<Point> {
        self.drag.filter(|d| d.started).and_then(|d| d.target)
    }

    /// Whether a drag is on (the window keeps the pointer's moves coming).
    pub fn dragging(&self) -> bool {
        self.drag.is_some()
    }

    /// The button let go during a drag (false: no drag).
    pub(crate) fn drop_at(&mut self, x: f64, y: f64, copy: bool) -> bool {
        let Some(mut drag) = self.drag.take() else {
            return false;
        };
        if drag.started {
            let frames = self.frames();
            if let Some(point) = self.point_at(&frames, x, y, None) {
                drag.target = Some(point);
            }
        }
        let Some(target) = drag.target.filter(|_| drag.started) else {
            if !drag.started {
                self.click_at(x, y);
            }
            return true;
        };
        let inside = match drag.source {
            Source::Formula { row, start, end } => {
                target.row == row && target.offset >= start && target.offset <= end
            }
            Source::Rows { start, end } => {
                (target.row > start.row && target.row < end.row)
                    || (target.row == start.row && target.offset >= start.offset)
                    || (target.row == end.row && target.offset <= end.offset)
            }
        };
        if !copy && inside {
            self.click_at(x, y);
            return true;
        }
        match drag.source {
            Source::Formula { row, start, end } if row == target.row => {
                self.history.commit();
                self.in_active(true, |e| e.drop_within(start, end, target.offset, copy));
                self.history.commit();
            }
            Source::Formula { row, start, end } => {
                self.drop_into_row(row, start, end, target, copy)
            }
            Source::Rows { start, end } => self.drop_rows(start, end, target, copy),
        }
        true
    }

    /// A click where a drag ended without dropping: the caret there.
    fn click_at(&mut self, x: f64, y: f64) {
        let frames = self.frames();
        let Some(point) = self.point_at(&frames, x, y, None) else {
            return;
        };
        self.clear_across();
        self.activate(point.row);
        self.caret_at(point.offset);
    }

    /// Something done to a row's formula that is part of a step of the rows (its own edits are not recorded).
    fn quietly<R>(&mut self, row: usize, f: impl FnOnce(&mut crate::editor::Editor) -> R) -> R {
        let e = &mut self.rows[row].editor;
        let result = f(e);
        e.relayout();
        e.outbox
            .as_mut()
            .expect("a row's editor has an outbox")
            .clear();
        result
    }

    /// A formula's selection dropped into another row (dropFormulaSelection): one step of the rows.
    fn drop_into_row(&mut self, row: usize, start: usize, end: usize, target: Point, copy: bool) {
        self.history.commit();
        let before = self.state();
        let latex = self.rows[row].editor.model.latex_of(start, end, true);
        let (lo, hi) = self.quietly(target.row, |e| e.drop_insert(target.offset, &latex));
        if !copy {
            self.quietly(row, |e| {
                e.drop_remove(start, end);
                e.model.set_selection(0, 0);
            });
        }
        self.clear_across();
        self.active = target.row;
        self.rows[target.row].editor.model.set_selection(lo, hi);
        self.push(before);
    }

    /// A formula worked on apart from the rows: its LaTeX and last offset after `f`.
    fn scratch<R>(
        &self,
        latex: &str,
        f: impl FnOnce(&mut crate::editor::Editor) -> R,
    ) -> (String, usize, R) {
        let mut e = self.new_editor(latex).expect("the rows' LaTeX parses");
        let result = f(&mut e);
        (e.model.latex(), e.model.last_offset(), result)
    }

    /// A selection across rows dropped at a stop (dropRows, AxMath): at the top level of a row its rows stay rows (the
    /// first part joins the row before the stop, the last part the row after it, the rows between come along); inside a
    /// structure its parts go in as one. Moved, the rows it leaves are joined as Delete joins them.
    fn drop_rows(&mut self, start: Point, end: Point, target: Point, copy: bool) {
        self.history.commit();
        let before = self.state();
        let part = |rows: &Rows, row: usize, a: usize, b: usize| {
            rows.rows[row].editor.model.latex_of(a, b, true)
        };
        let last_of = |rows: &Rows, row: usize| rows.rows[row].editor.model.last_offset();
        // what moves: the first row's end, the rows between, the last row's start
        let mut parts = vec![part(
            self,
            start.row,
            start.offset,
            last_of(self, start.row),
        )];
        for row in start.row + 1..end.row {
            parts.push(self.rows[row].editor.model.latex());
        }
        parts.push(part(self, end.row, 0, end.offset));
        // what stays of the rows it leaves, joined into the first of them
        let head = part(self, start.row, 0, start.offset);
        let tail = part(self, end.row, end.offset, last_of(self, end.row));
        let joined = join_latex(&head, &tail);
        // a move into the rows it leaves lands in the joined row
        let into_joined = !copy && (target.row == start.row || target.row == end.row);
        let joined_stop = if into_joined && target.row == end.row {
            start.offset + (target.offset - end.offset)
        } else {
            target.offset
        };
        let drop_row = if into_joined { start.row } else { target.row };
        let top_level = {
            let m = &self.rows[target.row].editor.model;
            m.at(target.offset)
                .is_none_or(|a| m.tree.atom(a).parent == Some(m.root))
        };
        let like = |rows: &Rows, row: usize, keep: Option<usize>, latex: String| Planned {
            keep,
            latex,
            mode: rows.rows[row].mode,
            display: rows.rows[row].display,
        };
        let mut dropped: Vec<Planned> = Vec::new();
        let selection = if !top_level {
            let flat = parts
                .iter()
                .skip(1)
                .fold(parts[0].clone(), |acc, p| join_latex(&acc, p));
            let base = if into_joined {
                joined.clone()
            } else {
                self.rows[target.row].editor.model.latex()
            };
            let (latex, _, range) = self.scratch(&base, |e| e.drop_insert(joined_stop, &flat));
            dropped.push(like(self, drop_row, Some(drop_row), latex));
            (
                Point {
                    row: 0,
                    offset: range.0,
                },
                Point {
                    row: 0,
                    offset: range.1,
                },
            )
        } else {
            let (lead, rest) = if into_joined && target.row == start.row {
                (
                    part(self, start.row, 0, target.offset),
                    join_latex(&part(self, start.row, target.offset, start.offset), &tail),
                )
            } else if into_joined {
                (
                    join_latex(&head, &part(self, end.row, end.offset, target.offset)),
                    part(self, end.row, target.offset, last_of(self, end.row)),
                )
            } else {
                (
                    part(self, target.row, 0, target.offset),
                    part(self, target.row, target.offset, last_of(self, target.row)),
                )
            };
            let last_part = parts.last().expect("a last part").clone();
            let (_, last_part_end, ()) = self.scratch(&last_part, |_| ());
            dropped.push(like(
                self,
                drop_row,
                Some(drop_row),
                join_latex(&lead, &parts[0]),
            ));
            for (k, row) in (start.row + 1..end.row).enumerate() {
                let keep = (!copy).then_some(row);
                dropped.push(like(self, row, keep, parts[k + 1].clone()));
            }
            dropped.push(like(self, drop_row, None, join_latex(&last_part, &rest)));
            (
                Point {
                    row: 0,
                    offset: joined_stop,
                },
                Point {
                    row: dropped.len() - 1,
                    offset: last_part_end,
                },
            )
        };
        // the rows after the drop
        let mut plan: Vec<Planned> = Vec::new();
        let mut drop_index = 0;
        let mut dropped = Some(dropped);
        for row in 0..self.rows.len() {
            if !copy && row > start.row && row <= end.row {
                continue;
            }
            if row == drop_row {
                drop_index = plan.len();
                plan.extend(dropped.take().expect("one drop row"));
            } else if !copy && row == start.row {
                plan.push(like(self, row, Some(row), joined.clone()));
            } else {
                let latex = self.rows[row].editor.model.latex();
                plan.push(like(self, row, Some(row), latex));
            }
        }
        self.apply_plan(plan);
        self.across = None;
        let anchor = Point {
            row: drop_index + selection.0.row,
            offset: selection.0.offset,
        };
        let focus = Point {
            row: drop_index + selection.1.row,
            offset: selection.1.offset,
        };
        self.active = focus.row;
        if anchor.row == focus.row {
            self.rows[anchor.row]
                .editor
                .model
                .set_selection(anchor.offset, focus.offset);
        } else {
            self.select_across(anchor, focus);
        }
        self.push(before);
    }

    /// The rows made as planned: kept rows keep their id (their formula set again where it changed), the others are
    /// new; every caret at its formula's start.
    fn apply_plan(&mut self, plan: Vec<Planned>) {
        let mut old: Vec<Option<Row>> = std::mem::take(&mut self.rows)
            .into_iter()
            .map(Some)
            .collect();
        for p in plan {
            let row = match p.keep.and_then(|i| old[i].take()) {
                Some(mut row) => {
                    if row.editor.model.latex() != p.latex {
                        row.editor
                            .replace_value(&p.latex)
                            .expect("a dropped part parses");
                    }
                    row
                }
                None => Row {
                    id: self.new_id(),
                    editor: self.new_editor(&p.latex).expect("a dropped part parses"),
                    mode: p.mode,
                    display: p.display,
                },
            };
            self.rows.push(row);
        }
        for row in &mut self.rows {
            row.editor.model.set_selection(0, 0);
        }
    }
}
